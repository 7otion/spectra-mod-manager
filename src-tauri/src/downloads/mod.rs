use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::{BoxFuture, Either, FutureExt, Shared, select};
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::{Response, StatusCode};
use serde::Serialize;
use tauri::async_runtime::{Receiver, Sender, channel};
use tauri::{AppHandle, Emitter, Manager};

use crate::error::AppError;
use crate::file_changes::FileChanges;
use crate::files;
use crate::progress::ProgressReporter;
use crate::retries::Retries;

pub mod discard_download_file;
pub mod pause_download;
pub mod start_download;

const PROGRESS_EVENT: &str = "download-progress";
const DONE_EVENT: &str = "download-done";
const FAILED_EVENT: &str = "download-failed";
const PAUSED_EVENT: &str = "download-paused";
const RETRYING_EVENT: &str = "download-retrying";
const PART_SUFFIX: &str = ".part";
const UNSATISFIED_RANGE_PREFIX: &str = "bytes */";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(60);

type Stopped = Shared<BoxFuture<'static, ()>>;

#[derive(Default)]
pub struct Downloads {
    active: Mutex<Option<ActiveTransfer>>,
}

struct ActiveTransfer {
    id: i64,
    target: PathBuf,
    stop: Sender<()>,
    stopped: Stopped,
}

#[derive(Clone, Serialize)]
struct TransferProgress {
    id: i64,
    received: u64,
    total: Option<u64>,
}

#[derive(Clone, Serialize)]
struct Done {
    id: i64,
    received: u64,
}

#[derive(Clone, Serialize)]
struct Failed {
    id: i64,
    error: String,
}

#[derive(Clone, Serialize)]
struct Paused {
    id: i64,
    received: u64,
}

#[derive(Clone, Serialize)]
struct Retrying {
    id: i64,
    attempt: usize,
    attempts: usize,
    wait_secs: u64,
    error: String,
}

enum Outcome {
    Done { received: u64 },
    Paused { received: u64 },
}

pub struct Transfer {
    app: AppHandle,
    id: i64,
    url: String,
    target: PathBuf,
    stop: Receiver<()>,
}

impl Downloads {
    pub fn begin(
        &self,
        app: AppHandle,
        id: i64,
        url: String,
        target: PathBuf,
    ) -> Result<(), AppError> {
        let mut active = self.lock();
        if active.is_some() {
            return Err(AppError::Custom(
                "Another download is still running.".to_owned(),
            ));
        }
        let (stop, stop_signal) = channel(1);
        let transfer = Transfer {
            app,
            id,
            url,
            target: target.clone(),
            stop: stop_signal,
        };
        let task = tauri::async_runtime::spawn(transfer.finish());
        *active = Some(ActiveTransfer {
            id,
            target,
            stop,
            stopped: task.map(drop).boxed().shared(),
        });
        Ok(())
    }

    pub async fn pause(&self, id: i64) -> bool {
        let Some(stopped) = self.stop_where(|transfer| transfer.id == id) else {
            return false;
        };
        stopped.await;
        true
    }

    pub async fn stop_writing(&self, target: &Path) {
        if let Some(stopped) = self.stop_where(|transfer| transfer.target == target) {
            stopped.await;
        }
    }

    fn stop_where(&self, matches: impl Fn(&ActiveTransfer) -> bool) -> Option<Stopped> {
        let active = self.lock();
        let transfer = active.as_ref().filter(|transfer| matches(transfer))?;
        if transfer.stop.try_send(()).is_err() {
            tracing::debug!(id = transfer.id, "the download was already told to stop");
        }
        Some(transfer.stopped.clone())
    }

    fn clear(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> MutexGuard<'_, Option<ActiveTransfer>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Transfer {
    pub fn part_path(target: &Path) -> PathBuf {
        let mut name = target.file_name().unwrap_or_default().to_os_string();
        name.push(PART_SUFFIX);
        target.with_file_name(name)
    }

    async fn finish(mut self) {
        let outcome = self.run_with_retries().await;
        self.app.state::<Downloads>().clear();
        let result = match outcome {
            Ok(Outcome::Done { received }) => self.app.emit(
                DONE_EVENT,
                Done {
                    id: self.id,
                    received,
                },
            ),
            Ok(Outcome::Paused { received }) => self.app.emit(
                PAUSED_EVENT,
                Paused {
                    id: self.id,
                    received,
                },
            ),
            Err(error) => self.app.emit(
                FAILED_EVENT,
                Failed {
                    id: self.id,
                    error: error.to_string(),
                },
            ),
        };
        if let Err(error) = result {
            tracing::warn!("couldn't report the download outcome: {error}");
        }
    }

    async fn run_with_retries(&mut self) -> Result<Outcome, AppError> {
        let mut retries = Retries::default();
        let mut received = self.received();
        loop {
            let error = match self.run().await {
                Err(error) => error,
                outcome => return outcome,
            };
            let now = self.received();
            if now > received {
                retries.reset();
                received = now;
            }
            let Some(wait) = retries.next_wait(&error) else {
                return Err(error);
            };
            self.report_retry(&retries, wait, &error);
            if self.is_stopped_within(wait).await {
                return Ok(Outcome::Paused {
                    received: self.received(),
                });
            }
        }
    }

    fn received(&self) -> u64 {
        fs::metadata(Self::part_path(&self.target)).map_or(0, |meta| meta.len())
    }

    fn report_retry(&self, retries: &Retries, wait: Duration, error: &AppError) {
        let retrying = Retrying {
            id: self.id,
            attempt: retries.used(),
            attempts: Retries::limit(),
            wait_secs: wait.as_secs(),
            error: error.to_string(),
        };
        if let Err(error) = self.app.emit(RETRYING_EVENT, retrying) {
            tracing::warn!("couldn't report the download retry: {error}");
        }
    }

    async fn is_stopped_within(&mut self, wait: Duration) -> bool {
        let sleep = pin!(tokio::time::sleep(wait));
        let stop = pin!(async {
            if self.stop.recv().await.is_none() {
                std::future::pending::<()>().await;
            }
        });
        matches!(select(sleep, stop).await, Either::Right(_))
    }

    async fn run(&mut self) -> Result<Outcome, AppError> {
        if let Some(folder) = self.target.parent() {
            fs::create_dir_all(folder)?;
        }
        let part = Self::part_path(&self.target);
        let mut received = fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0);
        let client = reqwest::Client::builder()
            .user_agent(concat!("SpectraModManager/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(READ_TIMEOUT)
            .build()?;
        let mut request = client.get(&self.url);
        if received > 0 {
            request = request.header(RANGE, format!("bytes={received}-"));
        }
        let response = request.send().await?;
        let status = response.status();
        if received > 0
            && status == StatusCode::RANGE_NOT_SATISFIABLE
            && complete_length(&response) == Some(received)
        {
            return self.complete(&part, received);
        }
        if received > 0 && status != StatusCode::PARTIAL_CONTENT {
            received = 0;
        }
        if !status.is_success() {
            return Err(AppError::from_status(
                status,
                format!("The download server answered {status}."),
            ));
        }
        let total = response.content_length().map(|length| length + received);
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .append(received > 0)
            .truncate(received == 0)
            .open(&part)?;
        let (id, base) = (self.id, received);
        let progress = ProgressReporter::new(self.app.clone(), PROGRESS_EVENT);
        let stop = &mut self.stop;
        let downloaded = files::download_to(
            response,
            file,
            async move {
                if stop.recv().await.is_none() {
                    std::future::pending::<()>().await;
                }
            },
            |bytes| {
                progress.report(TransferProgress {
                    id,
                    received: base + bytes,
                    total,
                })
            },
        )
        .await?;
        received = base + downloaded.bytes;
        if downloaded.is_stopped && total != Some(received) {
            return Ok(Outcome::Paused { received });
        }
        if total.is_some_and(|total| received < total) {
            return Err(AppError::Transient(
                "The download ended before the file was complete.".to_owned(),
            ));
        }
        self.complete(&part, received)
    }

    fn complete(&self, part: &Path, received: u64) -> Result<Outcome, AppError> {
        let mut changes = FileChanges::new();
        changes.set_aside(&self.target)?;
        changes.rename(part, &self.target)?;
        changes.commit()?;
        Ok(Outcome::Done { received })
    }
}

fn complete_length(response: &Response) -> Option<u64> {
    response
        .headers()
        .get(CONTENT_RANGE)?
        .to_str()
        .ok()?
        .strip_prefix(UNSATISFIED_RANGE_PREFIX)?
        .trim()
        .parse()
        .ok()
}
