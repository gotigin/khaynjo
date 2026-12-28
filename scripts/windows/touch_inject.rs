//! Real touch input for testing on a Windows PC or VM that has no touch screen.
//!
//! Windows' own touch injection (`InjectTouchInput`) produces the same
//! `WM_POINTER` touch messages a touch screen does, so the app under test, the
//! touch keyboard and Windows' gesture handling all see a finger, not a mouse.
//! A mouse click in a VM proves nothing about touch.
//!
//! Build (from Linux, no crates needed):
//!   rustc --edition 2021 -O --target x86_64-pc-windows-gnu -C linker=x86_64-w64-mingw32-gcc \
//!     scripts/windows/touch_inject.rs -o touch-inject.exe
//!
//! Run on Windows:  touch-inject.exe steps.txt [log.txt]
//!            or:  touch-inject.exe --watch DIR   (runs each DIR\next.txt as it appears)
//! One step per line (screen pixels; `#` starts a comment):
//!   sleep MS                       wait
//!   tap X Y                        finger down and up (60 ms)
//!   hold X Y MS                    finger held still for MS, then up
//!   drag X1 Y1 X2 Y2 MS            slow drag, then a still pause before lifting
//!   fling X1 Y1 X2 Y2 MS           fast swipe that lifts while still moving
//!   pinch CX CY R1 R2 MS           two fingers, distance R1 → R2 (zoom in if R2 > R1)
//!   kbd                            log whether the touch keyboard is on screen, and where
//!   focus TITLE                    bring the window whose title contains TITLE to the front
//!   quit                           end watch mode
//! Every step is logged with its time to the log file (default touch-inject.log
//! next to the steps file).
#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

use std::ffi::c_void;
use std::io::Write;

type HWND = isize;
type BOOL = i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINTER_INFO {
    pointerType: u32,
    pointerId: u32,
    frameId: u32,
    pointerFlags: u32,
    sourceDevice: isize,
    hwndTarget: HWND,
    ptPixelLocation: POINT,
    ptHimetricLocation: POINT,
    ptPixelLocationRaw: POINT,
    ptHimetricLocationRaw: POINT,
    dwTime: u32,
    historyCount: u32,
    InputData: i32,
    dwKeyStates: u32,
    PerformanceCount: u64,
    ButtonChangeType: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct POINTER_TOUCH_INFO {
    pointerInfo: POINTER_INFO,
    touchFlags: u32,
    touchMask: u32,
    rcContact: RECT,
    rcContactRaw: RECT,
    orientation: u32,
    pressure: u32,
}

const PT_TOUCH: u32 = 2;
const POINTER_FLAG_INRANGE: u32 = 0x0002;
const POINTER_FLAG_INCONTACT: u32 = 0x0004;
const POINTER_FLAG_DOWN: u32 = 0x10000;
const POINTER_FLAG_UPDATE: u32 = 0x20000;
const POINTER_FLAG_UP: u32 = 0x40000;
const TOUCH_MASK_CONTACTAREA: u32 = 0x1;
const TOUCH_MASK_ORIENTATION: u32 = 0x2;
const TOUCH_MASK_PRESSURE: u32 = 0x4;
const TOUCH_FEEDBACK_DEFAULT: u32 = 0x1;
const DWMWA_CLOAKED: u32 = 14;

#[link(name = "user32")]
extern "system" {
    fn InitializeTouchInjection(maxCount: u32, dwMode: u32) -> BOOL;
    fn InjectTouchInput(count: u32, contacts: *const POINTER_TOUCH_INFO) -> BOOL;
    fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    fn FindWindowW(class: *const u16, title: *const u16) -> HWND;
    fn IsWindowVisible(hwnd: HWND) -> BOOL;
    fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    fn EnumWindows(cb: extern "system" fn(HWND, isize) -> BOOL, lparam: isize) -> BOOL;
    fn GetWindowTextW(hwnd: HWND, buf: *mut u16, len: i32) -> i32;
    fn GetClassNameW(hwnd: HWND, buf: *mut u16, len: i32) -> i32;
    fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    fn GetSystemMetrics(index: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLastError() -> u32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoCreateInstance(
        clsid: *const GUID,
        outer: *mut c_void,
        ctx: u32,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> i32;
}

#[repr(C)]
struct GUID(u32, u16, u16, [u8; 8]);

/// IFrameworkInputPane::Location: the touch keyboard's rectangle on screen
/// (empty when hidden), Windows 8 and later.
fn framework_input_pane() -> Option<RECT> {
    const CLSID: GUID = GUID(
        0xD5120AA3,
        0x46BA,
        0x44C5,
        [0x82, 0x2D, 0xCA, 0x80, 0x92, 0xC1, 0xFC, 0x72],
    );
    const IID: GUID = GUID(
        0x5752238B,
        0x24F0,
        0x495A,
        [0x82, 0xF1, 0x2F, 0xD5, 0x93, 0x05, 0x67, 0x96],
    );
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), 2);
        let mut p: *mut c_void = std::ptr::null_mut();
        if CoCreateInstance(&CLSID, std::ptr::null_mut(), 0x17, &IID, &mut p) < 0 || p.is_null() {
            return None;
        }
        let vtbl = *(p as *const *const usize);
        let location: extern "system" fn(*mut c_void, *mut RECT) -> i32 =
            std::mem::transmute(*vtbl.add(6));
        let release: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
        let mut r = RECT::default();
        let hr = location(p, &mut r);
        release(p);
        (hr >= 0).then_some(r)
    }
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(hwnd: HWND, attr: u32, out: *mut c_void, size: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn contact(id: u32, x: i32, y: i32, flags: u32) -> POINTER_TOUCH_INFO {
    let mut c = POINTER_TOUCH_INFO::default();
    c.pointerInfo.pointerType = PT_TOUCH;
    c.pointerInfo.pointerId = id;
    c.pointerInfo.ptPixelLocation = POINT { x, y };
    c.pointerInfo.pointerFlags = flags;
    c.touchMask = TOUCH_MASK_CONTACTAREA | TOUCH_MASK_ORIENTATION | TOUCH_MASK_PRESSURE;
    c.rcContact = RECT {
        left: x - 4,
        top: y - 4,
        right: x + 4,
        bottom: y + 4,
    };
    c.orientation = 90;
    c.pressure = 512; // 0..1024; more is "invalid parameter"
    c
}

struct Injector {
    log: std::fs::File,
    start: std::time::Instant,
}

const DOWN: u32 = POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
const MOVE: u32 = POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT;
const UP: u32 = POINTER_FLAG_UP;
/// One frame at 60 Hz: how often a held finger reports. Windows cancels a
/// contact that stays silent for long.
const FRAME_MS: u64 = 16;

impl Injector {
    fn note(&mut self, line: &str) {
        let t = self.start.elapsed().as_secs_f64();
        let _ = writeln!(self.log, "{t:8.3}  {line}");
        let _ = self.log.flush();
    }

    fn send(&mut self, contacts: &[POINTER_TOUCH_INFO]) {
        let ok = unsafe { InjectTouchInput(contacts.len() as u32, contacts.as_ptr()) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            self.note(&format!("InjectTouchInput failed, error {err}"));
        }
    }

    fn one(&mut self, x: i32, y: i32, flags: u32) {
        self.send(&[contact(0, x, y, flags)]);
    }

    fn sleep(ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    /// Finger held at (x, y) for `ms`, reporting every frame like a screen does.
    fn still(&mut self, x: i32, y: i32, ms: u64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(FRAME_MS);
            Self::sleep(step);
            left -= step;
            self.one(x, y, MOVE);
        }
    }

    fn path(&mut self, a: (i32, i32), b: (i32, i32), ms: u64) {
        let frames = (ms / FRAME_MS).max(2);
        for i in 1..=frames {
            let t = i as f64 / frames as f64;
            let x = a.0 + ((b.0 - a.0) as f64 * t).round() as i32;
            let y = a.1 + ((b.1 - a.1) as f64 * t).round() as i32;
            Self::sleep(FRAME_MS);
            self.one(x, y, MOVE);
        }
    }

    fn tap(&mut self, x: i32, y: i32) {
        self.one(x, y, DOWN);
        self.still(x, y, 60);
        self.one(x, y, UP);
    }

    fn hold(&mut self, x: i32, y: i32, ms: u64) {
        self.one(x, y, DOWN);
        self.still(x, y, ms);
        self.one(x, y, UP);
    }

    fn drag(&mut self, a: (i32, i32), b: (i32, i32), ms: u64) {
        self.one(a.0, a.1, DOWN);
        self.path(a, b, ms);
        self.still(b.0, b.1, 150);
        self.one(b.0, b.1, UP);
    }

    fn fling(&mut self, a: (i32, i32), b: (i32, i32), ms: u64) {
        self.one(a.0, a.1, DOWN);
        self.path(a, b, ms);
        self.one(b.0, b.1, UP);
    }

    fn pinch(&mut self, cx: i32, cy: i32, r1: i32, r2: i32, ms: u64) {
        let at = |r: i32| ((cx - r, cy), (cx + r, cy));
        let (p, q) = at(r1);
        self.send(&[contact(0, p.0, p.1, DOWN), contact(1, q.0, q.1, DOWN)]);
        let frames = (ms / FRAME_MS).max(2);
        for i in 1..=frames {
            let r = r1 + ((r2 - r1) as f64 * i as f64 / frames as f64).round() as i32;
            let (p, q) = at(r);
            Self::sleep(FRAME_MS);
            self.send(&[contact(0, p.0, p.1, MOVE), contact(1, q.0, q.1, MOVE)]);
        }
        let (p, q) = at(r2);
        self.send(&[contact(0, p.0, p.1, UP), contact(1, q.0, q.1, UP)]);
    }
}

fn window_text(hwnd: HWND, class: bool) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe {
        if class {
            GetClassNameW(hwnd, buf.as_mut_ptr(), 256)
        } else {
            GetWindowTextW(hwnd, buf.as_mut_ptr(), 256)
        }
    };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn cloaked(hwnd: HWND) -> bool {
    let mut v: u32 = 0;
    let hr =
        unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut v as *mut u32 as *mut c_void, 4) };
    hr == 0 && v != 0
}

fn rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) };
    r
}

static mut FOUND: Vec<(HWND, String, String)> = Vec::new();

extern "system" fn collect(hwnd: HWND, _: isize) -> BOOL {
    let class = window_text(hwnd, true);
    let title = window_text(hwnd, false);
    unsafe { (*std::ptr::addr_of_mut!(FOUND)).push((hwnd, class, title)) };
    1
}

fn all_windows() -> Vec<(HWND, String, String)> {
    unsafe {
        (*std::ptr::addr_of_mut!(FOUND)).clear();
        EnumWindows(collect, 0);
        (*std::ptr::addr_of_mut!(FOUND)).clone()
    }
}

/// The touch keyboard is IPTip_Main_Window on older Windows 10 and a
/// CoreWindow named "Microsoft Text Input Application" (cloaked when hidden)
/// on newer Windows 10 and Windows 11.
fn keyboard_state() -> String {
    let mut out = Vec::new();
    match framework_input_pane() {
        Some(r) => out.push(format!(
            "FrameworkInputPane ({},{})-({},{})",
            r.left, r.top, r.right, r.bottom
        )),
        None => out.push("FrameworkInputPane unavailable".to_string()),
    }
    let tip = unsafe { FindWindowW(wide("IPTip_Main_Window").as_ptr(), std::ptr::null()) };
    if tip != 0 {
        let r = rect(tip);
        let shown = unsafe { IsWindowVisible(tip) } != 0;
        out.push(format!(
            "IPTip_Main_Window visible={shown} rect=({},{})-({},{})",
            r.left, r.top, r.right, r.bottom
        ));
    }
    for (hwnd, class, title) in all_windows() {
        if class == "Windows.UI.Core.CoreWindow" && title.contains("Text Input") {
            let r = rect(hwnd);
            let shown = unsafe { IsWindowVisible(hwnd) } != 0 && !cloaked(hwnd);
            out.push(format!(
                "TextInput CoreWindow shown={shown} rect=({},{})-({},{})",
                r.left, r.top, r.right, r.bottom
            ));
        }
    }
    if out.is_empty() {
        "no touch keyboard window".to_string()
    } else {
        out.join("; ")
    }
}

/// Runs one block of steps. False when a `quit` step ends watch mode.
fn run_steps(inj: &mut Injector, text: &str) -> bool {
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace();
        let cmd = words.next().unwrap_or("");
        let rest: Vec<&str> = words.collect();
        let n: Vec<i64> = rest.iter().filter_map(|w| w.parse().ok()).collect();
        let i = |k: usize| n.get(k).copied().unwrap_or(0) as i32;
        let ms = |k: usize| n.get(k).copied().unwrap_or(0).max(0) as u64;
        inj.note(line);
        match cmd {
            "sleep" => Injector::sleep(ms(0)),
            "tap" => inj.tap(i(0), i(1)),
            "hold" => inj.hold(i(0), i(1), ms(2)),
            "drag" => inj.drag((i(0), i(1)), (i(2), i(3)), ms(4)),
            "fling" => inj.fling((i(0), i(1)), (i(2), i(3)), ms(4)),
            "pinch" => inj.pinch(i(0), i(1), i(2), i(3), ms(4)),
            "kbd" => {
                let s = keyboard_state();
                inj.note(&format!("  keyboard: {s}"));
            }
            "focus" => {
                let want = rest.join(" ");
                let hit = all_windows()
                    .into_iter()
                    .find(|(h, _, t)| t.contains(&want) && unsafe { IsWindowVisible(*h) } != 0);
                match hit {
                    Some((h, _, t)) => {
                        unsafe { SetForegroundWindow(h) };
                        inj.note(&format!("  focused \"{t}\""));
                    }
                    None => inj.note(&format!("  no window titled like \"{want}\"")),
                }
            }
            "wins" => {
                for (h, class, title) in all_windows() {
                    if unsafe { IsWindowVisible(h) } == 0 {
                        continue;
                    }
                    let r = rect(h);
                    inj.note(&format!(
                        "  window {h:#x} class=\"{class}\" title=\"{title}\" cloaked={} rect=({},{})-({},{})",
                        cloaked(h), r.left, r.top, r.right, r.bottom
                    ));
                }
            }
            "quit" => return false,
            other => inj.note(&format!("  unknown step \"{other}\"")),
        }
    }
    true
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Watch mode: `touch-inject.exe --watch DIR` stays running and runs each
    // DIR\next.txt it finds (then deletes it), logging to DIR\touch-inject.log.
    // Starting the tool takes key presses (Run box) that close the touch
    // keyboard and move focus; a watcher started once does not.
    let watch = args.get(1).map(|a| a == "--watch").unwrap_or(false);
    let (steps_path, log_path) = if watch {
        let dir = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_else(|| ".".into()));
        (dir.join("next.txt"), dir.join("touch-inject.log"))
    } else {
        let steps =
            std::path::PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "steps.txt".into()));
        let log = args
            .get(2)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| steps.with_file_name("touch-inject.log"));
        (steps, log)
    };
    let log = std::fs::File::create(&log_path).expect("cannot write the log file");
    let mut inj = Injector {
        log,
        start: std::time::Instant::now(),
    };
    // Per-monitor DPI aware: step coordinates are real screen pixels.
    unsafe { SetProcessDpiAwarenessContext(-4) };
    let screen = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
    inj.note(&format!("screen {}x{}", screen.0, screen.1));
    if unsafe { InitializeTouchInjection(2, TOUCH_FEEDBACK_DEFAULT) } == 0 {
        let err = unsafe { GetLastError() };
        inj.note(&format!("InitializeTouchInjection failed, error {err}"));
        std::process::exit(1);
    }
    if !watch {
        let text = std::fs::read_to_string(&steps_path).expect("cannot read the steps file");
        run_steps(&mut inj, &text);
        inj.note("done");
        return;
    }
    inj.note("watching");
    loop {
        if let Ok(text) = std::fs::read_to_string(&steps_path) {
            let _ = std::fs::remove_file(&steps_path);
            if let Ok(log) = std::fs::File::create(&log_path) {
                inj.log = log;
            }
            let more = run_steps(&mut inj, &text);
            inj.note("done");
            if !more {
                return;
            }
        }
        Injector::sleep(100);
    }
}
