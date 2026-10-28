use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager};
use tracing_appender::rolling::{RollingFileAppender, RollingWriter, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::{self, MakeWriter};
use tracing_subscriber::prelude::*;

use crate::error::AppError;

pub mod log_frontend_error;
pub mod open_logs_folder;

const FOLDER: &str = "logs";
const FILE_PREFIX: &str = "spectra";
const FILE_SUFFIX: &str = "log";
const KEPT_FILES: usize = 7;
const SECONDS_PER_DAY: u64 = 86_400;

pub struct LogFile {
    appender: RollingFileAppender,
    header: String,
    header_day: AtomicU64,
}

pub fn init(app: &AppHandle) -> Result<(), AppError> {
    let folder = folder(app)?;
    let default_filter = if cfg!(debug_assertions) {
        "info,app_lib=debug"
    } else {
        "info"
    };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));
    tracing_subscriber::registry()
        .with(filter)
        .with(
            fmt::layer()
                .with_target(true)
                .with_file(true)
                .with_line_number(true),
        )
        .with(
            fmt::layer()
                .with_ansi(false)
                .with_target(true)
                .with_file(true)
                .with_line_number(true)
                .with_writer(LogFile::open(&folder, header(app))?),
        )
        .init();

    std::thread::spawn(move || trash_old_files(&folder));
    Ok(())
}

pub fn folder(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app.path().app_data_dir()?.join(FOLDER))
}

impl LogFile {
    fn open(folder: &Path, header: String) -> Result<Self, AppError> {
        let appender = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix(FILE_PREFIX)
            .filename_suffix(FILE_SUFFIX)
            .build(folder)?;
        Ok(Self {
            appender,
            header,
            header_day: AtomicU64::new(0),
        })
    }
}

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = RollingWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        let today = utc_day();
        if self.header_day.swap(today, Ordering::AcqRel) != today {
            let mut writer = self.appender.make_writer();
            let _ = writeln!(writer, "{}", self.header);
        }
        self.appender.make_writer()
    }
}

fn header(app: &AppHandle) -> String {
    let package = app.package_info();
    let webview = tauri::webview_version().unwrap_or_else(|error| format!("unknown ({error})"));
    format!(
        "{} {} · {} {} · WebView {webview}",
        package.name,
        package.version,
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn utc_day() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs() / SECONDS_PER_DAY)
}

fn trash_old_files(folder: &Path) {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!(folder = %folder.display(), "couldn't read the logs folder: {error}");
            return;
        }
    };
    let prefix = format!("{FILE_PREFIX}.");
    let suffix = format!(".{FILE_SUFFIX}");
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&prefix) && name.ends_with(&suffix) {
            files.push(entry.path());
        }
    }
    files.sort();

    let surplus = files.len().saturating_sub(KEPT_FILES);
    for file in &files[..surplus] {
        if let Err(error) = trash::delete(file) {
            tracing::warn!(file = %file.display(), "couldn't move an old log to the Recycle Bin: {error}");
        }
    }
}
