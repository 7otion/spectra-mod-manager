use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

const REPORT_EVERY: Duration = Duration::from_millis(250);

pub struct ProgressReporter {
    app: AppHandle,
    event: &'static str,
    last_report: Mutex<Option<Instant>>,
    has_failed: AtomicBool,
}

impl ProgressReporter {
    pub fn new(app: AppHandle, event: &'static str) -> Self {
        Self {
            app,
            event,
            last_report: Mutex::new(None),
            has_failed: AtomicBool::new(false),
        }
    }

    pub fn report(&self, payload: impl Serialize + Clone) {
        {
            let mut last_report = self
                .last_report
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if last_report.is_some_and(|at| at.elapsed() < REPORT_EVERY) {
                return;
            }
            *last_report = Some(Instant::now());
        }
        self.emit(payload);
    }

    pub fn emit(&self, payload: impl Serialize + Clone) {
        if let Err(error) = self.app.emit(self.event, payload)
            && !self.has_failed.swap(true, Ordering::Relaxed)
        {
            tracing::warn!(event = self.event, "couldn't report progress: {error}");
        }
    }
}
