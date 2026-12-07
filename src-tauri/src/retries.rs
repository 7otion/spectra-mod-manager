use std::time::Duration;

use crate::error::AppError;

const WAITS: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

#[derive(Default)]
pub struct Retries {
    used: usize,
}

impl Retries {
    pub fn limit() -> usize {
        WAITS.len()
    }

    pub fn used(&self) -> usize {
        self.used
    }

    pub fn next_wait(&mut self, error: &AppError) -> Option<Duration> {
        if !error.is_transient() {
            return None;
        }
        let wait = *WAITS.get(self.used)?;
        self.used += 1;
        Some(wait)
    }

    pub fn reset(&mut self) {
        self.used = 0;
    }
}
