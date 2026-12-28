//! "Start with this computer": the shop's server PC comes back after a power
//! cut or a restart without anyone opening the app — devices depend on it.
//! Per user, no admin: the Windows Run key (the Microsoft Store / MSIX
//! package's own startup task when packaged), a Linux autostart entry, or a
//! macOS LaunchAgent (written as Apple documents it; no Mac to try it on yet).

/// The name the entry is kept under.
#[cfg(any(windows, target_os = "linux"))]
const ENTRY: &str = "Kumkaj Khaynjo";

/// Passed by the startup entry: serve devices at once, before anyone
/// unlocks the screen.
pub const SERVE_ARG: &str = "--serve";

/// This run was started by the computer, not by a person.
pub fn launched_at_boot() -> bool {
    std::env::args().any(|a| a == SERVE_ARG)
}

/// This system lets the app start with it.
pub fn supported() -> bool {
    cfg!(any(windows, target_os = "linux", target_os = "macos"))
}

/// Windows: the Run-key answer, found by a worker. 0 = not asked yet,
/// 1 = asking, 2 = off, 3 = on.
#[cfg(windows)]
static WIN_STATE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
#[cfg(windows)]
static WIN_NOTIFY: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// Wake the UI when the Windows answer lands so Settings repaints the label.
pub fn set_notify(f: fn()) {
    #[cfg(windows)]
    {
        let _ = WIN_NOTIFY.set(f);
    }
    #[cfg(not(windows))]
    {
        let _ = f;
    }
}

/// The Windows answer, asked off the UI thread.
#[cfg(windows)]
fn query_windows_run_key() -> bool {
    if win::packaged() {
        win::task_on().unwrap_or(false)
    } else {
        win::run_key_on()
    }
}

/// Returned by [`set`] when Windows itself keeps the startup task off (the
/// person turned it off in Startup apps / Task Manager): only they can turn
/// it back on there. The caller shows the translated message for this key.
pub const BLOCKED_BY_WINDOWS: &str = "autostart_off_in_windows";

/// The app starts with this computer now. Never blocks: Settings paints this
/// on every chrome sync, and on Windows the answer (once a `reg` process that
/// froze every sync on the UI thread; now the registry or the package's
/// startup task) is still asked on a worker.
/// Windows asks once on a worker and says "off" until the answer lands.
pub fn is_on() -> bool {
    #[cfg(windows)]
    {
        use std::sync::atomic::Ordering;
        match WIN_STATE.load(Ordering::Acquire) {
            3 => return true,
            1 | 2 => return false,
            _ => {}
        }
        if WIN_STATE
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            let spawned = std::thread::Builder::new()
                .name("startup-query".into())
                .spawn(|| {
                    let on = query_windows_run_key();
                    WIN_STATE.store(if on { 3 } else { 2 }, Ordering::Release);
                    if let Some(notify) = WIN_NOTIFY.get() {
                        notify();
                    }
                });
            if spawned.is_err() {
                WIN_STATE.store(0, Ordering::Release);
            }
        }
        false
    }
    #[cfg(target_os = "linux")]
    {
        linux_entry().is_some_and(|p| p.exists())
    }
    #[cfg(target_os = "macos")]
    {
        mac_agent().is_some_and(|p| p.exists())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        false
    }
}

/// Turn starting with this computer on or off.
pub fn set(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let now_on = if win::packaged() {
            // A packaged app's HKCU writes go to its private copy of the
            // registry, which Windows never reads at sign-in.
            win::set_task(on)?
        } else {
            win::set_run_key(on, &exe)?;
            on
        };
        WIN_STATE.store(if now_on { 3 } else { 2 }, std::sync::atomic::Ordering::Release);
        if on && !now_on {
            return Err(BLOCKED_BY_WINDOWS.into());
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let entry = linux_entry().ok_or("No autostart folder on this system")?;
        set_linux_entry(&entry, on, &exe)
    }
    #[cfg(target_os = "macos")]
    {
        let agent = mac_agent().ok_or("No home folder on this system")?;
        if !on {
            let _ = std::fs::remove_file(&agent);
            return Ok(());
        }
        if let Some(dir) = agent.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&agent, launch_agent_plist(&mac_label(), &exe.display().to_string())).map_err(|e| e.to_string())
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = (on, exe);
        Err("Starting with this computer is not available here".into())
    }
}

/// Windows: the Run key (installer / portable builds) and the startup task
/// of the Microsoft Store package. Straight Win32 / WinRT calls, no `reg`
/// or other helper program.
/// Running from an MSIX package (Microsoft Store or sideloaded).
#[cfg(windows)]
pub fn is_packaged() -> bool {
    win::packaged()
}

#[cfg(windows)]
mod win {
    use super::{ENTRY, SERVE_ARG};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    /// HKCU\Software\Microsoft\Windows\CurrentVersion\Run
    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// The startup task's TaskId in AppxManifest.xml (scripts/msix/pack_msix.sh),
    /// which starts the app with `--serve` (uap10:Parameters).
    pub const STARTUP_TASK_ID: &str = "KhaynjoStartup";
    const APPMODEL_ERROR_NO_PACKAGE: u32 = 15700;
    const ERROR_FILE_NOT_FOUND: u32 = 2;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Running from an MSIX package (Microsoft Store or sideloaded).
    pub fn packaged() -> bool {
        use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let mut len = 0u32;
        // SAFETY: a null buffer with length 0 only asks for the size.
        let rc = unsafe { GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) };
        rc != APPMODEL_ERROR_NO_PACKAGE
    }

    pub fn run_key_on() -> bool {
        let (key, value) = (wide(RUN_SUBKEY), wide(ENTRY));
        let mut size = 0u32;
        // SAFETY: NUL-terminated strings; a null data buffer only asks for the size.
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        rc == 0
    }

    pub fn set_run_key(on: bool, exe: &std::path::Path) -> Result<(), String> {
        let (key, value) = (wide(RUN_SUBKEY), wide(ENTRY));
        let rc = if on {
            let data = wide(&format!("\"{}\" {SERVE_ARG}", exe.display()));
            // SAFETY: `data` is NUL-terminated UTF-16 and its byte length is passed.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    value.as_ptr(),
                    REG_SZ,
                    data.as_ptr().cast(),
                    (data.len() * 2) as u32,
                )
            }
        } else {
            // SAFETY: NUL-terminated strings.
            let rc = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
            if rc == ERROR_FILE_NOT_FOUND { 0 } else { rc }
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::from_raw_os_error(rc as i32).to_string())
        }
    }

    /// The package's startup task, asked on a thread of its own: WinRT's
    /// blocking `join` must not wait on the UI thread's apartment.
    fn with_task<T: Send + 'static>(
        f: impl FnOnce(windows::ApplicationModel::StartupTask) -> windows::core::Result<T> + Send + 'static,
    ) -> Result<T, String> {
        std::thread::spawn(move || {
            let task = windows::ApplicationModel::StartupTask::GetAsync(&windows::core::HSTRING::from(STARTUP_TASK_ID))?
                .join()?;
            f(task)
        })
        .join()
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::Other).to_string())?
        .map_err(|e| e.message().to_string())
    }

    fn enabled(state: windows::ApplicationModel::StartupTaskState) -> bool {
        use windows::ApplicationModel::StartupTaskState;
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }

    pub fn task_on() -> Result<bool, String> {
        with_task(|task| Ok(enabled(task.State()?)))
    }

    /// Turn the task on or off; the answer is whether it is on now (Windows
    /// keeps it off when the person turned it off in Startup apps).
    pub fn set_task(on: bool) -> Result<bool, String> {
        with_task(move |task| {
            if on {
                Ok(enabled(task.RequestEnableAsync()?.join()?))
            } else {
                task.Disable()?;
                Ok(enabled(task.State()?))
            }
        })
    }
}

/// Write (or remove) the desktop's autostart entry at `entry`.
#[cfg(target_os = "linux")]
fn set_linux_entry(entry: &std::path::Path, on: bool, exe: &std::path::Path) -> Result<(), String> {
    if !on {
        let _ = std::fs::remove_file(entry);
        return Ok(());
    }
    if let Some(dir) = entry.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName={ENTRY}\nExec=\"{}\" {SERVE_ARG}\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    std::fs::write(entry, desktop).map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
fn linux_entry() -> Option<std::path::PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))?;
    Some(config.join("autostart").join("kumkaj-khaynjo.desktop"))
}

/// The LaunchAgent's label: the app id, so dev and production never clash.
#[cfg(any(target_os = "macos", test))]
fn mac_label() -> String {
    format!("{}.startup", crate::store::APP_ID)
}

#[cfg(target_os = "macos")]
fn mac_agent() -> Option<std::path::PathBuf> {
    Some(dirs::home_dir()?.join("Library").join("LaunchAgents").join(format!("{}.plist", mac_label())))
}

/// A per-user LaunchAgent that opens the app at login with `--serve`.
#[cfg(any(target_os = "macos", test))]
fn launch_agent_plist(label: &str, exe: &str) -> String {
    let xml = |s: &str| {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \t<key>Label</key><string>{}</string>\n\
         \t<key>ProgramArguments</key>\n\t<array><string>{}</string><string>{SERVE_ARG}</string></array>\n\
         \t<key>RunAtLoad</key><true/>\n\
         </dict>\n</plist>\n",
        xml(label),
        xml(exe),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The macOS LaunchAgent names the app by its id and passes `--serve`;
    /// a path with odd characters stays valid XML.
    #[test]
    fn the_mac_launch_agent_starts_the_server_at_login() {
        let plist = launch_agent_plist(&mac_label(), "/Applications/Khaynjo & Co.app/Contents/MacOS/kumkaj-khaynjo");
        assert!(plist.contains(&format!("<string>{}.startup</string>", crate::store::APP_ID)));
        assert!(plist.contains("<string>/Applications/Khaynjo &amp; Co.app/Contents/MacOS/kumkaj-khaynjo</string>"));
        assert!(plist.contains("<string>--serve</string>"));
        assert!(plist.contains("<key>RunAtLoad</key><true/>"));
    }

    /// The Linux autostart entry is written with `--serve` and removed again.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_linux_autostart_entry_comes_and_goes() {
        let dir = crate::test_dirs::run_root().join(format!("khaynjo-autostart-{}", crate::domain::new_id()));
        let entry = dir.join("autostart").join("kumkaj-khaynjo.desktop");
        set_linux_entry(&entry, true, std::path::Path::new("/opt/khaynjo/kumkaj-khaynjo")).unwrap();
        let text = std::fs::read_to_string(&entry).unwrap();
        assert!(text.contains("Exec=\"/opt/khaynjo/kumkaj-khaynjo\" --serve"), "{text}");
        assert!(text.contains("X-GNOME-Autostart-enabled=true"));
        set_linux_entry(&entry, false, std::path::Path::new("/opt/khaynjo/kumkaj-khaynjo")).unwrap();
        assert!(!entry.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
