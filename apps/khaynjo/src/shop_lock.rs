//! One window per shop on a computer.
//!
//! Two copies of Khaynjo on one computer (the Microsoft Store app and an
//! installer copy, both started with Windows; or the app opened twice) could
//! open the same shop's books at once. Both would then act as that shop's
//! server: answer the tablets on the same port, run the daily backup, sync the
//! cloud and send bill messages twice. The copy that opens a shop as its
//! server holds an OS file lock on `open.lock` beside the books; another copy
//! is told the shop is already open and stays on the device screen. The lock
//! goes away with the process, also after a crash or a power cut.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const LOCK_FILE: &str = "open.lock";

/// The shop this process holds, and the open lock file that holds it.
static HELD: Mutex<Option<(PathBuf, File)>> = Mutex::new(None);

/// Another copy of the app has this shop open.
#[derive(Debug, PartialEq, Eq)]
pub struct OpenElsewhere;

/// Hold the shop whose books live in `shop_dir` for this process, letting go
/// of any other shop held so far. `Err` only when another process holds it:
/// a lock that can't be made at all (read-only disk, no locking there) never
/// keeps the owner out of their shop.
pub fn claim(shop_dir: &Path) -> Result<(), OpenElsewhere> {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_some_and(|(dir, _)| dir == shop_dir) {
        return Ok(());
    }
    let file = match OpenOptions::new().create(true).truncate(false).write(true).open(shop_dir.join(LOCK_FILE)) {
        Ok(f) => f,
        Err(_) => {
            *held = None;
            return Ok(());
        }
    };
    match file.try_lock() {
        Ok(()) => {
            *held = Some((shop_dir.to_path_buf(), file));
            Ok(())
        }
        Err(std::fs::TryLockError::WouldBlock) => Err(OpenElsewhere),
        Err(std::fs::TryLockError::Error(_)) => {
            *held = None;
            Ok(())
        }
    }
}

/// Let go of `shop_dir` if this process holds it (before deleting it: Windows
/// won't remove a folder with an open file in it).
pub fn release(shop_dir: &Path) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_some_and(|(dir, _)| dir == shop_dir) {
        *held = None;
    }
}

/// Let go of whatever shop this process holds (the device became an extra
/// till).
pub fn release_all() {
    *HELD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second holder in the same process stands in for a second copy of
    /// the app: OS file locks are per open file, so it is refused the same way.
    #[test]
    fn a_second_holder_is_refused_until_the_first_lets_go() {
        let dir = crate::test_dirs::run_root().join("shop-lock");
        std::fs::create_dir_all(&dir).unwrap();
        claim(&dir).unwrap();
        let other = OpenOptions::new().write(true).open(dir.join(LOCK_FILE)).unwrap();
        assert!(matches!(other.try_lock(), Err(std::fs::TryLockError::WouldBlock)));
        // Claiming the same shop again is fine.
        assert_eq!(claim(&dir), Ok(()));
        release(&dir);
        other.try_lock().expect("free after release");
        drop(other);
        let _ = std::fs::remove_dir_all(&dir);
        // (One test: HELD is shared by the whole process.) A shop folder that
        // can't hold a lock file still opens.
        assert_eq!(claim(Path::new("/nonexistent/khaynjo/shop")), Ok(()));
    }
}
