//! USB host ESC/POS write (`usb:VID:PID` or `usb:VID:PID:serial`).

// File::write_all on Linux usblp paths only — Windows goes through print_win
// (the device's own queue, or the device itself).
#[cfg(target_os = "linux")]
use std::io::Write;

/// Parsed USB printer identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsbId {
    pub vid: u16,
    pub pid: u16,
    pub serial: Option<String>,
}

/// Parse `usb:04b8:0e15` or `usb:04b8:0e15:SERIAL`.
pub fn parse_id(raw: &str) -> Result<UsbId, String> {
    let s = raw
        .trim()
        .strip_prefix("usb:")
        .or_else(|| raw.trim().strip_prefix("USB:"))
        .unwrap_or(raw.trim());
    let mut parts = s.split(':');
    let vid = u16::from_str_radix(parts.next().unwrap_or(""), 16)
        .map_err(|_| format!("bad USB id {raw} — use usb:VID:PID"))?;
    let pid = u16::from_str_radix(parts.next().unwrap_or(""), 16)
        .map_err(|_| format!("bad USB id {raw} — use usb:VID:PID"))?;
    let serial = parts.next().map(|x| x.to_string()).filter(|x| !x.is_empty());
    Ok(UsbId { vid, pid, serial })
}

pub fn format_id(id: &UsbId) -> String {
    match &id.serial {
        Some(s) => format!("usb:{:04x}:{:04x}:{s}", id.vid, id.pid),
        None => format!("usb:{:04x}:{:04x}", id.vid, id.pid),
    }
}

/// Attached USB printer candidates for Find.
pub fn list_printers() -> Vec<String> {
    #[cfg(target_os = "android")]
    {
        return crate::print_android::list_usb();
    }
    #[cfg(target_os = "linux")]
    {
        return list_linux();
    }
    #[cfg(target_os = "windows")]
    {
        return list_windows();
    }
    #[cfg(target_os = "macos")]
    {
        return list_macos();
    }
    #[cfg(not(any(
        target_os = "android",
        target_os = "linux",
        target_os = "windows",
        target_os = "macos"
    )))]
    {
        Vec::new()
    }
}

pub fn write_bytes(target: &str, bytes: &[u8]) -> Result<(), String> {
    let id = parse_id(target)?;
    #[cfg(target_os = "android")]
    {
        return crate::print_android::write_usb(id.vid, id.pid, id.serial.as_deref(), bytes);
    }
    #[cfg(target_os = "linux")]
    {
        return write_linux(&id, bytes);
    }
    #[cfg(target_os = "windows")]
    {
        return write_windows(&id, bytes);
    }
    #[cfg(target_os = "macos")]
    {
        return write_macos(&id, bytes);
    }
    #[cfg(not(any(
        target_os = "android",
        target_os = "linux",
        target_os = "windows",
        target_os = "macos"
    )))]
    {
        let _ = (id, bytes);
        Err("USB printing is not supported on this system".into())
    }
}

#[cfg(target_os = "linux")]
fn list_linux() -> Vec<String> {
    let mut out = Vec::new();
    // usblp nodes — common for ESC/POS.
    if let Ok(rd) = std::fs::read_dir("/dev/usb") {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("lp") {
                if let Some(id) = sysfs_usb_id_for_usblp(&name) {
                    let t = format_id(&id);
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
        }
    }
    // Also walk /sys/bus/usb/devices for printer class (7).
    if let Ok(rd) = std::fs::read_dir("/sys/bus/usb/devices") {
        for e in rd.flatten() {
            let path = e.path();
            let class = std::fs::read_to_string(path.join("bInterfaceClass"))
                .or_else(|_| {
                    // device dir — check interfaces
                    Err(std::io::Error::other("skip"))
                })
                .unwrap_or_default();
            let _ = class;
            let vid = read_hex_u16(&path.join("idVendor"));
            let pid = read_hex_u16(&path.join("idProduct"));
            if let (Some(vid), Some(pid)) = (vid, pid) {
                // Prefer devices that look like printers: usblp child or class 7 iface.
                let is_printer = path.join("bDeviceClass").exists()
                    && (has_iface_class(&path, 0x07) || usblp_bound(&path));
                if is_printer {
                    let serial = std::fs::read_to_string(path.join("serial"))
                        .ok()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    let id = UsbId { vid, pid, serial };
                    let t = format_id(&id);
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(target_os = "linux")]
fn read_hex_u16(path: &std::path::Path) -> Option<u16> {
    let s = std::fs::read_to_string(path).ok()?;
    u16::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok()
}

#[cfg(target_os = "linux")]
fn has_iface_class(dev: &std::path::Path, class: u8) -> bool {
    let Ok(rd) = std::fs::read_dir(dev) else {
        return false;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.contains(':') {
            continue;
        }
        if let Ok(c) = std::fs::read_to_string(e.path().join("bInterfaceClass")) {
            if u8::from_str_radix(c.trim(), 16).ok() == Some(class) {
                return true;
            }
        }
    }
    false
}

#[cfg(target_os = "linux")]
fn usblp_bound(dev: &std::path::Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dev) else {
        return false;
    };
    rd.flatten().any(|e| {
        let p = e.path().join("driver");
        std::fs::read_link(p)
            .ok()
            .map(|l| l.to_string_lossy().contains("usblp"))
            .unwrap_or(false)
    })
}

#[cfg(target_os = "linux")]
fn sysfs_usb_id_for_usblp(lp_name: &str) -> Option<UsbId> {
    usb_id_for_usblp_in(std::path::Path::new("/sys/class"), lp_name)
}

/// The USB device behind a usblp node (`lp0`) under `sys_class`. Kernels
/// list usblp under `usbmisc` (old ones under `usb`), and the `device` link
/// is relative (`../../../7-3:1.0`): it is resolved before walking up to the
/// device that carries idVendor. Reading `usb` and walking the bare link
/// matched nothing, so a `usb:VID:PID:serial` printer was always "the first
/// /dev/usb/lp*" (found 2026-11-14).
#[cfg(target_os = "linux")]
fn usb_id_for_usblp_in(sys_class: &std::path::Path, lp_name: &str) -> Option<UsbId> {
    let mut cur = ["usbmisc", "usb"]
        .iter()
        .find_map(|class| std::fs::canonicalize(sys_class.join(class).join(lp_name).join("device")).ok())?;
    // Walk up until idVendor appears.
    for _ in 0..8 {
        if let (Some(vid), Some(pid)) = (
            read_hex_u16(&cur.join("idVendor")),
            read_hex_u16(&cur.join("idProduct")),
        ) {
            let serial = std::fs::read_to_string(cur.join("serial"))
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some(UsbId { vid, pid, serial });
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn write_linux(id: &UsbId, bytes: &[u8]) -> Result<(), String> {
    // Path-style leftover from discovery.
    if id.vid == 0 && id.pid == 0 {
        return Err("bad USB id".into());
    }
    // Direct path target: usb:/dev/usb/lp0 stored oddly — handle via target string in caller.
    if let Some(path) = find_usblp_path(id) {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .map_err(|e| {
                format!(
                    "cannot open {}: {e} — check cable / permissions (dialout group)",
                    path.display()
                )
            })?;
        // The whole job in one write (no pieces, no pauses).
        f.write_all(bytes).map_err(|e| e.to_string())?;
        return f.flush().map_err(|e| e.to_string());
    }
    // The printer that was picked is not here: say so. Never write the job
    // to whichever /dev/usb/lp* comes first — that is another printer.
    Err(format!(
        "USB printer {:04x}:{:04x} not found — plug it in (OTG/host) or use host:9100",
        id.vid, id.pid
    ))
}




#[cfg(target_os = "linux")]
fn find_usblp_path(id: &UsbId) -> Option<std::path::PathBuf> {
    let rd = std::fs::read_dir("/dev/usb").ok()?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("lp") {
            continue;
        }
        if let Some(found) = sysfs_usb_id_for_usblp(&name) {
            if found.vid == id.vid && found.pid == id.pid {
                if id.serial.is_none() || id.serial == found.serial {
                    return Some(e.path());
                }
            }
        }
    }
    None
}

/// The printers Windows' own USB printer-class driver runs — the same list
/// the kernel gives on Linux, with no guess from a device's name.
#[cfg(target_os = "windows")]
fn list_windows() -> Vec<String> {
    let mut out: Vec<String> = crate::print_win::usb_printers()
        .into_iter()
        .map(|p| format_id(&UsbId { vid: p.vid, pid: p.pid, serial: p.serial }))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The printer that was picked, or an error: never whichever USB printer
/// comes first (print_win::usb_write).
#[cfg(target_os = "windows")]
fn write_windows(id: &UsbId, bytes: &[u8]) -> Result<(), String> {
    crate::print_win::usb_write(id.vid, id.pid, id.serial.as_deref(), "KUMKAJ", bytes)
}

#[cfg(target_os = "macos")]
fn list_macos() -> Vec<String> {
    use std::process::Command;
    let out = Command::new("system_profiler")
        .args(["SPUSBDataType", "-json"])
        .output()
        .ok()
        .filter(|o| o.status.success());
    let Some(out) = out else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    fn walk(v: &serde_json::Value, out: &mut Vec<String>) {
        match v {
            serde_json::Value::Object(map) => {
                let vid = map
                    .get("vendor_id")
                    .and_then(|x| x.as_str())
                    .and_then(parse_apple_hex);
                let pid = map
                    .get("product_id")
                    .and_then(|x| x.as_str())
                    .and_then(parse_apple_hex);
                if let (Some(vid), Some(pid)) = (vid, pid) {
                    let name = map
                        .get("_name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if name.contains("print")
                        || name.contains("pos")
                        || name.contains("receipt")
                        || name.contains("epson")
                        || name.contains("star")
                        || map.get("bInterfaceClass").and_then(|x| x.as_str()) == Some("0x07")
                    {
                        let t = format!("usb:{vid:04x}:{pid:04x}");
                        if !out.contains(&t) {
                            out.push(t);
                        }
                    }
                }
                for val in map.values() {
                    walk(val, out);
                }
            }
            serde_json::Value::Array(a) => {
                for val in a {
                    walk(val, out);
                }
            }
            _ => {}
        }
    }
    walk(&v, &mut found);
    found
}

#[cfg(target_os = "macos")]
fn parse_apple_hex(s: &str) -> Option<u16> {
    let s = s.split_whitespace().next()?.trim_start_matches("0x");
    u16::from_str_radix(s, 16).ok()
}

#[cfg(target_os = "macos")]
fn write_macos(id: &UsbId, bytes: &[u8]) -> Result<(), String> {
    // Prefer CUPS raw queue whose URI contains the USB VID/PID, else lp to USB.
    use std::process::Command;
    let vid = format!("{:04x}", id.vid);
    let pid = format!("{:04x}", id.pid);
    let lpstat = Command::new("lpstat").args(["-v"]).output().ok();
    let queue = lpstat.and_then(|o| {
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .find(|l| {
                let l = l.to_ascii_lowercase();
                l.contains(&vid) && l.contains(&pid)
            })
            .and_then(|l| l.split_whitespace().nth(2).map(|s| s.trim_end_matches(':').to_string()))
    });
    // The picked printer has no queue: say so. With no `-d` the job went to
    // the computer's default printer — another printer, which printed the
    // ESC/POS bytes as pages of characters (docs/PRINTER.md lessons 9, 14).
    let Some(queue) = queue else {
        return Err(format!(
            "USB {:04x}:{:04x} has no CUPS queue — add the printer in System Settings → Printers, or use host:9100",
            id.vid, id.pid
        ));
    };
    let dir = std::env::temp_dir().join("kumkaj-usb-raw");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.bin", uuid::Uuid::new_v4()));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let mut cmd = Command::new("lp");
    cmd.args(["-o", "raw", "-d", &queue]);
    cmd.arg("--").arg(&path);
    let result = match cmd.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let detail = String::from_utf8_lossy(&out.stderr);
            let line = detail
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .unwrap_or("lp raw failed");
            Err(format!(
                "{line} — USB {:04x}:{:04x} needs a CUPS raw queue or use host:9100",
                id.vid, id.pid
            ))
        }
        Err(e) => Err(format!("lp did not start ({e})")),
    };
    let _ = std::fs::remove_file(&path);
    result
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// A sysfs tree laid out like this kernel's: `class/usbmisc/lp0/device`
    /// is a relative link to the interface, whose parent is the device.
    #[test]
    fn a_usblp_node_is_traced_to_its_usb_device_through_usbmisc() {
        let root = crate::test_dirs::run_root().join(format!("khaynjo-sysfs-{}", uuid::Uuid::new_v4()));
        let dev = root.join("devices/usb7/7-3");
        let iface = dev.join("7-3:1.0");
        std::fs::create_dir_all(&iface).unwrap();
        std::fs::write(dev.join("idVendor"), "1a2b\n").unwrap();
        std::fs::write(dev.join("idProduct"), "3c4d\n").unwrap();
        std::fs::write(dev.join("serial"), "SN0001TEST\n").unwrap();
        let node = root.join("class/usbmisc/lp0");
        std::fs::create_dir_all(&node).unwrap();
        std::os::unix::fs::symlink("../../../devices/usb7/7-3/7-3:1.0", node.join("device")).unwrap();
        let id = usb_id_for_usblp_in(&root.join("class"), "lp0").expect("traced");
        assert_eq!(
            id,
            UsbId { vid: 0x1a2b, pid: 0x3c4d, serial: Some("SN0001TEST".into()) }
        );
        assert_eq!(format_id(&id), "usb:1a2b:3c4d:SN0001TEST");
        assert!(usb_id_for_usblp_in(&root.join("class"), "lp1").is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
