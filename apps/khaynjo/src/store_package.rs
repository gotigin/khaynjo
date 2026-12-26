//! The Microsoft Store (MSIX) build on Windows keeps the files it makes in
//! the user's AppData in a folder of its own, while the app still sees the
//! normal path (Microsoft: "newly created files and folders in the user's
//! AppData folder are written to a private per-user, per-app location; but
//! merged at runtime to appear in the real AppData location", Windows 10
//! 1903 and later). That private folder is
//! `%LOCALAPPDATA%\Packages\<package family name>\LocalCache\Roaming\…` (or
//! `…\LocalCache\Local\…`), and Windows deletes it when the app is
//! uninstalled. Settings → Backup shows that folder, so an owner who opens it
//! in File Explorer finds the backups.

use std::path::{Path, PathBuf};

/// Running from an MSIX package (Microsoft Store or sideloaded).
pub fn packaged() -> bool {
    #[cfg(windows)]
    {
        win::family_name().is_some()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Where Windows really keeps a file the packaged app made under AppData.
/// Any other path (or an unpackaged build) is returned as it is.
pub fn real_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(family) = win::family_name() {
            let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            if let Some(local) = local {
                return package_cache_path(path, roaming.as_deref(), &local, &family);
            }
        }
    }
    path.to_path_buf()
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
    use super::package_cache_path;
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
}
