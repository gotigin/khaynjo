//! The library's `Mutex`: std's, except a lock is never reported poisoned.
//!
//! The shell's `include!`d files already use the same type (`main.rs`). The
//! library modules shared with background threads (print queues, LAN sync,
//! phone link, thumbnails, the paper cache) kept std's, so a panic on a
//! worker while it held one of those locks — even a panic `catch_unwind`
//! contained — poisoned it, and the UI thread's next `.lock().unwrap()`
//! crashed the app. The values behind these locks stay usable after a panic
//! (whole fields rewritten, queues of independent jobs), so the guard is
//! handed back instead. Condvar waits on these guards recover the same way
//! (`unwrap_or_else(PoisonError::into_inner)`).

use std::sync::{LockResult, MutexGuard, PoisonError, TryLockError, TryLockResult};

#[derive(Default)]
pub struct Mutex<T: ?Sized>(std::sync::Mutex<T>);

impl<T> Mutex<T> {
    pub const fn new(value: T) -> Self {
        Self(std::sync::Mutex::new(value))
    }
}

impl<T: ?Sized> Mutex<T> {
    /// Always `Ok`: a poisoned lock hands back its guard.
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `Err` only when another thread holds the lock (`WouldBlock`).
    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        match self.0.try_lock() {
            Err(TryLockError::Poisoned(poisoned)) => Ok(poisoned.into_inner()),
            other => other,
        }
    }
}

impl<T: ?Sized + std::fmt::Debug> std::fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
mod tests {
    use super::Mutex;

    #[test]
    fn a_panic_while_holding_the_lock_does_not_poison_it() {
        static M: Mutex<u32> = Mutex::new(1);
        let _ = std::thread::spawn(|| {
            let mut g = M.lock().unwrap();
            *g = 2;
            panic!("worker fails while holding the lock");
        })
        .join();
        assert_eq!(*M.lock().unwrap(), 2, "the guard comes back with the value");
        assert!(M.try_lock().is_ok());
    }
}
