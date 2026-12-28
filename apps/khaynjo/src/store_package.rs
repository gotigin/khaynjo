//! The Microsoft Store (MSIX) build on Windows: where its files really are.
//!
//! Microsoft (Windows 10 1903 and later): "newly created files and folders in
//! the user's AppData folder are written to a private per-user, per-app
//! location; but merged at runtime to appear in the real AppData location."
//! That private folder is `%LOCALAPPDATA%\Packages\<package family
//! name>\LocalCache\Roaming\…` (or `…\LocalCache\Local\…`), and Windows
//! deletes it when the app is uninstalled.
//!
//! Seen on Windows 10 19045 (owner's final test, 2026-12-26): when the app's
//! folder (`%APPDATA%\com.khaynjo`) already existed from an installer (MSI)
//! copy, the Store app kept writing there, backups included, and nothing went
//! to LocalCache. So the app looks in its private folder: if the path is
//! there, that is where it is (and an uninstall removes it); otherwise it is
//! in the normal folder and stays after an uninstall.

use std::path::{Path, PathBuf};

/// Where a file or folder of the app really is.
pub struct Kept {
    pub path: PathBuf,
    /// In the Store package's own folder: an uninstall deletes it.
    pub removed_on_uninstall: bool,
}

/// Where Windows really keeps `path` (a file or folder under AppData that the
/// app uses). Any other path, or a build that is not the Store package, is
/// returned as it is.
pub fn where_kept(path: &Path) -> Kept {
    #[cfg(windows)]
    {
        if let Some(family) = win::family_name() {
            let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            if let Some(local) = local {
                let private = package_cache_path(path, roaming.as_deref(), &local, &family);
                // The package's folder is not redirected, so this asks the
                // disk itself, not the merged view the app sees elsewhere. It
                // asks about the app's top folder: a sub-folder not made yet
                // (a restored shop's backups) goes where that folder is.
                let root = package_root_of(&private, &local, &family).unwrap_or_else(|| private.clone());
                return pick(path, private, |_| root.exists());
            }
        }
    }
    Kept { path: path.to_path_buf(), removed_on_uninstall: false }
}

/// The private copy when it exists, else the normal path.
pub fn pick(path: &Path, private: PathBuf, exists: impl Fn(&Path) -> bool) -> Kept {
    if private != path && exists(&private) {
        Kept { path: private, removed_on_uninstall: true }
    } else {
        Kept { path: path.to_path_buf(), removed_on_uninstall: false }
    }
}

/// The app's own top folder inside the package (`…\LocalCache\Roaming\com.khaynjo`)
/// for a path in the package's LocalCache. Windows keeps everything under that
/// folder in one place: in the package when Windows made it there, else in the
/// normal AppData folder.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn package_root_of(private: &Path, local: &Path, family: &str) -> Option<PathBuf> {
    let cache = local.join("Packages").join(family).join("LocalCache");
    let rest = private.strip_prefix(&cache).ok()?;
    let mut parts = rest.components();
    let (area, app) = (parts.next()?, parts.next()?);
    Some(cache.join(area).join(app))
}

/// `path` under `roaming` (or `local`) mapped into the package's LocalCache.
/// Windows paths compare without regard to letter case.
pub fn package_cache_path(path: &Path, roaming: Option<&Path>, local: &Path, family: &str) -> PathBuf {
    let cache = local.join("Packages").join(family).join("LocalCache");
    let under = |base: &Path| -> Option<PathBuf> {
        let mut rest = path.components();
        for want in base.components() {
            let got = rest.next()?;
            if !got.as_os_str().to_string_lossy().eq_ignore_ascii_case(&want.as_os_str().to_string_lossy()) {
                return None;
            }
        }
        Some(rest.as_path().to_path_buf())
    };
    // The package's own folder is already the real place.
    if under(&local.join("Packages")).is_some() {
        return path.to_path_buf();
    }
    if let Some(rest) = roaming.and_then(under) {
        return cache.join("Roaming").join(rest);
    }
    if let Some(rest) = under(local) {
        return cache.join("Local").join(rest);
    }
    path.to_path_buf()
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;

    /// The package family name, e.g. `MearajBhagad.Khaynjo_xxxxxxxxxxxxx`;
    /// `None` when the app does not run from a package.
    pub fn family_name() -> Option<String> {
        let mut len = 0u32;
        // SAFETY: a null buffer with length 0 only asks for the size.
        unsafe { GetCurrentPackageFamilyName(&mut len, std::ptr::null_mut()) };
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` holds `len` UTF-16 units, as Windows asked.
        let rc = unsafe { GetCurrentPackageFamilyName(&mut len, buf.as_mut_ptr()) };
        if rc != 0 {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let name = String::from_utf16_lossy(&buf[..end]);
        (!name.is_empty()).then_some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::{package_cache_path, package_root_of, pick};
    use std::path::{Path, PathBuf};

    const FAMILY: &str = "MearajBhagad.Khaynjo_abc123";

    fn win_path(s: &str) -> PathBuf {
        // Components split on '/' on every host so the test runs on Linux too.
        PathBuf::from(s.replace('\\', "/"))
    }

    #[test]
    fn roaming_maps_into_local_cache() {
        let got = package_cache_path(
            &win_path(r"/Users/Ann/AppData/Roaming/com.khaynjo/servers/x/backups"),
            Some(&win_path("/Users/Ann/AppData/Roaming")),
            &win_path("/Users/Ann/AppData/Local"),
            FAMILY,
        );
        assert_eq!(
            got,
            win_path("/Users/Ann/AppData/Local/Packages/MearajBhagad.Khaynjo_abc123/LocalCache/Roaming/com.khaynjo/servers/x/backups")
        );
    }

    #[test]
    fn letter_case_does_not_matter() {
        let got = package_cache_path(
            &win_path("/users/ann/appdata/roaming/com.khaynjo"),
            Some(&win_path("/Users/Ann/AppData/Roaming")),
            &win_path("/Users/Ann/AppData/Local"),
            FAMILY,
        );
        assert!(got.ends_with("LocalCache/Roaming/com.khaynjo"), "{got:?}");
    }

    #[test]
    fn local_maps_into_local_cache() {
        let got = package_cache_path(
            &win_path("/Users/Ann/AppData/Local/com.khaynjo/backups"),
            Some(&win_path("/Users/Ann/AppData/Roaming")),
            &win_path("/Users/Ann/AppData/Local"),
            FAMILY,
        );
        assert!(got.ends_with("LocalCache/Local/com.khaynjo/backups"), "{got:?}");
    }

    #[test]
    fn other_folders_stay_as_they_are() {
        for p in ["/Users/Ann/Documents/Khaynjo backups", "/D/backups", "/Users/Ann/AppData/Local/Packages/X/LocalState"] {
            let got = package_cache_path(
                Path::new(p),
                Some(&win_path("/Users/Ann/AppData/Roaming")),
                &win_path("/Users/Ann/AppData/Local"),
                FAMILY,
            );
            assert_eq!(got, Path::new(p));
        }
    }

    #[test]
    fn a_folder_not_made_yet_goes_where_the_app_folder_is() {
        let local = win_path("/Users/Ann/AppData/Local");
        let private = win_path("/Users/Ann/AppData/Local/Packages/F/LocalCache/Roaming/com.khaynjo/servers/x/backups");
        assert_eq!(
            package_root_of(&private, &local, "F"),
            Some(win_path("/Users/Ann/AppData/Local/Packages/F/LocalCache/Roaming/com.khaynjo"))
        );
        assert_eq!(package_root_of(&win_path("/Users/Ann/Documents/x"), &local, "F"), None);
    }

    #[test]
    fn private_copy_wins_only_when_it_is_there() {
        let normal = win_path("/Users/Ann/AppData/Roaming/com.khaynjo/servers/x/backups");
        let private = win_path("/Users/Ann/AppData/Local/Packages/F/LocalCache/Roaming/com.khaynjo/servers/x/backups");
        // Fresh Store install: Windows made the folder in the package.
        let k = pick(&normal, private.clone(), |_| true);
        assert_eq!(k.path, private);
        assert!(k.removed_on_uninstall);
        // The folder already existed from an installer copy: it stays there.
        let k = pick(&normal, private, |_| false);
        assert_eq!(k.path, normal);
        assert!(!k.removed_on_uninstall);
        // A folder outside AppData maps to itself: never "removed".
        let k = pick(&normal, normal.clone(), |_| true);
        assert!(!k.removed_on_uninstall);
    }
}
