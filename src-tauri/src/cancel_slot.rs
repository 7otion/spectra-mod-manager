use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone)]
pub struct CancelFlag {
    is_cancelled: Arc<AtomicBool>,
}

pub struct CancelSlot<K> {
    running: Mutex<Option<RunningJob<K>>>,
}

struct RunningJob<K> {
    key: K,
    flag: CancelFlag,
}

impl CancelFlag {
    fn new() -> Self {
        Self {
            is_cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::SeqCst)
    }

    fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::SeqCst);
    }

    fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.is_cancelled, &other.is_cancelled)
    }
}

impl<K> Default for CancelSlot<K> {
    fn default() -> Self {
        Self {
            running: Mutex::new(None),
        }
    }
}

impl<K: PartialEq> CancelSlot<K> {
    pub fn start(&self, key: K) -> CancelFlag {
        let flag = CancelFlag::new();
        let previous = self.lock().replace(RunningJob {
            key,
            flag: flag.clone(),
        });
        if let Some(previous) = previous {
            previous.flag.cancel();
        }
        flag
    }

    pub fn cancel(&self, key: &K) {
        if let Some(job) = self.lock().as_ref().filter(|job| job.key == *key) {
            job.flag.cancel();
        }
    }

    pub fn finish(&self, flag: &CancelFlag) {
        let mut running = self.lock();
        if running.as_ref().is_some_and(|job| job.flag.is_same(flag)) {
            *running = None;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<RunningJob<K>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CancelSlot<()> {
    pub fn start_one(&self) -> CancelFlag {
        self.start(())
    }

    pub fn cancel_running(&self) {
        self.cancel(&());
    }
}
