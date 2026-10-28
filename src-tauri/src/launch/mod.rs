use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager};

use crate::process::is_running;

pub mod force_quit_game;
pub mod launch_game;
pub mod watch_game;

const EXITED_EVENT: &str = "game-exited";
const POLL: Duration = Duration::from_secs(2);
const START_GRACE: Duration = Duration::from_secs(90);

#[derive(Default)]
pub struct WatchedGames {
    app_ids: Mutex<HashSet<u32>>,
}

pub struct Watcher {
    app: AppHandle,
    app_id: u32,
    process_name: &'static str,
    expects_start: bool,
}

impl Watcher {
    pub fn start(app: AppHandle, app_id: u32, process_name: &'static str, expects_start: bool) {
        if !app.state::<WatchedGames>().add(app_id) {
            return;
        }
        let watcher = Self {
            app,
            app_id,
            process_name,
            expects_start,
        };
        thread::spawn(move || watcher.run());
    }

    fn run(self) {
        let started = Instant::now();
        let mut seen = !self.expects_start;
        let mut is_failing = false;
        loop {
            thread::sleep(POLL);
            match is_running(self.process_name) {
                Ok(true) => {
                    seen = true;
                    is_failing = false;
                    continue;
                }
                Ok(false) => is_failing = false,
                Err(error) => {
                    if !is_failing {
                        tracing::warn!("couldn't check whether the game still runs: {error}");
                    }
                    is_failing = true;
                    continue;
                }
            }
            if seen || started.elapsed() > START_GRACE {
                break;
            }
        }
        self.app.state::<WatchedGames>().remove(self.app_id);
        if let Err(error) = self.app.emit(EXITED_EVENT, self.app_id) {
            tracing::warn!("couldn't report the game exit: {error}");
        }
    }
}

impl WatchedGames {
    fn add(&self, app_id: u32) -> bool {
        self.app_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(app_id)
    }

    fn remove(&self, app_id: u32) {
        self.app_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&app_id);
    }
}
