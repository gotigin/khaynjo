//! Printing proved without a printer (2026-11-28).
//!
//! Nothing in this file may reach a real device — the KOT printer that keeps
//! throwing paper until its roll is empty is the reason (docs/PRINTER.md,
//! "Testing printing without a printer"). Three kinds of stand-in are used:
//!
//! * a **loopback ESC/POS device**: a TCP listener on `127.0.0.1` that reads
//!   the job the way a thermal head would and decodes it ([`decode_escpos`]):
//!   how many dots across, how many rows, how many feeds and cuts, and — the
//!   one that matters for paper — whether a single byte was left over that a
//!   real head would have printed as text;
//! * a **simulated queue** (`__sim_*` printer names): [`simulated_device`] is
//!   asked by `send_to_printer` before anything else, so a test can make a
//!   device slow, failing, panicking or merely counting;
//! * the `lp` / `lpr` / `xdg-open` stubs of `scripts/check-tests-never-print.sh`,
//!   which fail the run if anything reached them.
//!
//! The `__sim_` prefix is the only name `simulated_device` answers, so no
//! saved printer of a user can ever be mistaken for one.

use super::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

// ---------------------------------------------------------------------------
// Simulated queues
// ---------------------------------------------------------------------------

pub(super) type Sim = Arc<dyn Fn(&PrintDest, u32) -> Result<(), String> + Send + Sync>;

static SIMS: Mutex<Option<HashMap<String, Sim>>> = Mutex::new(None);

/// The simulated device for this target, if it is a `__sim_*` queue.
pub(super) fn simulated_device(target: &PrinterTarget) -> Option<Sim> {
    let PrinterTarget::Named(name) = target else {
        return None;
    };
    if !name.starts_with("__sim_") {
        return None;
    }
    lock_or_recover(&SIMS).as_ref()?.get(name).cloned()
}

/// A simulated queue called `name` (unique per test) and its target.
fn sim(name: &str, f: impl Fn(&PrintDest, u32) -> Result<(), String> + Send + Sync + 'static) -> PrinterTarget {
    let full = format!("__sim_{name}");
    lock_or_recover(&SIMS).get_or_insert_with(Default::default).insert(full.clone(), Arc::new(f));
    PrinterTarget::Named(full)
}

fn dest(target: PrinterTarget) -> PrintDest {
    PrintDest {
        target,
        format: PrintFormat { document: false, delivery: DELIVERY_ESCPOS.into(), ..PrintFormat::kot() },
        delivery: DELIVERY_ESCPOS.into(),
        virtual_paper: None,
        head_dots: None,
    }
}

fn job(dests: Vec<PrintDest>, mode: RoutePrintMode, text: &str) -> (Job, mpsc::Receiver<Vec<String>>) {
    let (tx, rx) = mpsc::channel();
    (
        Job { dests, mode, path: PathBuf::new(), text: text.into(), copies: 1, done: Some(tx) },
        rx,
    )
}

const WAIT: Duration = Duration::from_secs(20);

// ---------------------------------------------------------------------------
// A thermal head, decoded
// ---------------------------------------------------------------------------

/// What an ESC/POS head would do with the bytes it was sent.
#[derive(Debug, Default)]
struct Paper {
    /// `ESC @`.
    resets: usize,
    /// Width in bytes of each `GS v 0` band.
    band_widths: Vec<usize>,
    /// Dot rows printed, top to bottom (each `band_widths` bytes wide).
    rows: Vec<Vec<u8>>,
    /// `LF`s.
    feeds: usize,
    /// `GS V 0`.
    cuts: usize,
    /// Bytes that are none of the above — a real head prints these as text or
    /// obeys them as unknown commands. Must stay empty.
    stray: Vec<u8>,
}

fn decode_escpos(bytes: &[u8]) -> Paper {
    let mut p = Paper::default();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i..] {
            [0x1B, 0x40, ..] => {
                p.resets += 1;
                i += 2;
            }
            [0x1D, 0x76, 0x30, 0x00, xl, xh, yl, yh, ..] => {
                let w = xl as usize + ((xh as usize) << 8);
                let h = yl as usize + ((yh as usize) << 8);
                let data = &bytes[i + 8..];
                if data.len() < w * h {
                    // A truncated band: the head would wait for the rest and
                    // read the next command as picture data.
                    p.stray.extend_from_slice(&bytes[i..]);
                    return p;
                }
                p.band_widths.push(w);
                for r in 0..h {
                    p.rows.push(data[r * w..(r + 1) * w].to_vec());
                }
                i += 8 + w * h;
            }
            [0x0A, ..] => {
                p.feeds += 1;
                i += 1;
            }
            [0x1D, 0x56, 0x00, ..] => {
                p.cuts += 1;
                i += 3;
            }
            _ => {
                p.stray.push(bytes[i]);
                i += 1;
            }
        }
    }
    p
}

/// A printer on `127.0.0.1` that records what each connection sent, like a
/// thermal printer's port 9100.
struct LoopbackPrinter {
    addr: String,
    jobs: Arc<Mutex<Vec<Vec<u8>>>>,
    stop: Arc<AtomicBool>,
}

impl LoopbackPrinter {
    fn start() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("loopback port");
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let jobs = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (j, s) = (jobs.clone(), stop.clone());
        std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut conn, _)) => {
                        let j = j.clone();
                        std::thread::spawn(move || {
                            let _ = conn.set_nonblocking(false);
                            let mut got = Vec::new();
                            let _ = std::io::Read::read_to_end(&mut conn, &mut got);
                            lock_or_recover(&j).push(got);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Self { addr, jobs, stop }
    }

    /// The `n` jobs it received, waiting for them to arrive.
    fn jobs(&self, n: usize) -> Vec<Vec<u8>> {
        let end = std::time::Instant::now() + WAIT;
        while std::time::Instant::now() < end {
            if lock_or_recover(&self.jobs).len() >= n {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        lock_or_recover(&self.jobs).clone()
    }
}

impl Drop for LoopbackPrinter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn network(addr: &str) -> PrintDest {
    dest(PrinterTarget::Network(addr.into()))
}

// ---------------------------------------------------------------------------
// What goes down the wire
// ---------------------------------------------------------------------------

fn sample_texts() -> Vec<(&'static str, String)> {
    vec![
        ("kot", KotSlipFormat::default().render_sample_kind("Rajdhani", KotSlipKind::Original)),
        ("bill", BillSlipFormat::default().render_sample("Rajdhani", "07/11/2026 12:30")),
        ("plain", "KOT 7\n2 x Thali\n1 x Roti".into()),
        ("gujarati", "KOT\nખીચડી x 2\nછાશ x 1".into()),
        ("hindi", "केओटी\nदाल तड़का x 2".into()),
        ("empty", String::new()),
        ("one long line", "x".repeat(400)),
        ("many lines", (0..300).map(|n| format!("{n} x Item")).collect::<Vec<_>>().join("\n")),
    ]
}

/// The paper-roll guard. Whatever the slip, the width, the place or the head,
/// the device is sent a reset, raster bands of one width that add up to the
/// picture, five line feeds, and a cut — and **nothing else**. A stray byte is
/// printed by the head as text; a band cut short makes the head read the next
/// command as picture. Both mean paper the owner did not ask for.
#[test]
fn every_escpos_job_is_reset_picture_feed_cut_and_nothing_else() {
    for (what, text) in sample_texts() {
        let ((_, picture_height), drawn_w) = {
            let (d, w) = escpos_drawn(&PrintFormat::kot(), &text);
            (d, w)
        };
        for head in [None, Some(384), Some(832), Some(64)] {
            for across in 0..=2u8 {
                for virtual_roll in [None, crate::os_paper::PaperMm::new(58.0, 0.0)] {
                    let mut format = PrintFormat::kot();
                    format.place = crate::os_paper::Place::new(0, across);
                    let who = format!("{what} head={head:?} across={across} roll={virtual_roll:?}");
                    let paper = decode_escpos(&escpos_job_placed(&format, &text, virtual_roll, head));
                    assert!(paper.stray.is_empty(), "{who}: {} stray bytes", paper.stray.len());
                    assert_eq!(paper.resets, 1, "{who}");
                    assert_eq!(paper.cuts, 1, "{who}");
                    assert_eq!(paper.feeds, 5, "{who}");
                    assert!(!paper.rows.is_empty(), "{who}: no picture");
                    let w = paper.band_widths[0];
                    assert!(paper.band_widths.iter().all(|b| *b == w), "{who}: bands differ {:?}", paper.band_widths);
                    // The paper used is the picture's height, no more.
                    assert_eq!(paper.rows.len(), picture_height, "{who}: rows != picture");
                    if let Some(h) = head {
                        let h8 = h & !7;
                        let want = if drawn_w <= h8 && across == 0 { drawn_w / 8 } else { h8 / 8 };
                        assert_eq!(w, want, "{who}: width across");
                    }
                }
            }
        }
    }
}

/// Copies are the same slip back-to-back: N resets, N cuts, N pictures — a
/// reset between slips so each starts clean, and no extra feeds.
#[test]
fn copies_are_whole_slips_back_to_back() {
    let one = escpos_job_placed(&PrintFormat::kot(), "KOT 3\n1 x Chaas", None, None);
    let three = replicate_escpos_copies(&one, 3);
    let paper = decode_escpos(&three);
    assert!(paper.stray.is_empty());
    assert_eq!((paper.resets, paper.cuts, paper.feeds), (3, 3, 15));
    let single = decode_escpos(&one);
    assert_eq!(paper.rows.len(), single.rows.len() * 3);
}

/// A head narrower than the drawn slip cuts it at the head — by the preview's
/// rule: Left keeps the left and cuts the right, Right keeps the right.
#[test]
fn a_slip_wider_than_the_head_is_cut_at_the_head() {
    let mut format = PrintFormat::kot();
    let text = "KOT 9\n2 x Thali\n1 x Roti with a long name that fills the line";
    let drawn_w = escpos_drawn(&format, text).1;
    let whole = decode_escpos(&escpos_job_placed(&format, text, None, None));
    assert_eq!(whole.band_widths[0], drawn_w / 8);
    let head = (drawn_w / 2) & !7;
    let hb = head / 8;
    assert!(hb >= 8);

    format.place = crate::os_paper::Place::new(0, 0);
    let left = decode_escpos(&escpos_job_placed(&format, text, None, Some(head)));
    assert!(left.band_widths.iter().all(|w| *w == hb), "{:?}", left.band_widths);
    for (cut, full) in left.rows.iter().zip(&whole.rows) {
        assert_eq!(cut[..], full[..hb], "left place keeps the left of the slip");
    }

    format.place = crate::os_paper::Place::new(0, 2);
    let right = decode_escpos(&escpos_job_placed(&format, text, None, Some(head)));
    assert!(right.band_widths.iter().all(|w| *w == hb));
    for (cut, full) in right.rows.iter().zip(&whole.rows) {
        let from = full.len() - hb;
        assert_eq!(cut[..], full[from..], "right place keeps the right of the slip");
    }
    assert_eq!(left.rows.len(), whole.rows.len(), "cutting across never changes the length");
}

/// No head set = the job is exactly what it was before the setting existed,
/// and a head at least as wide as the slip, at the left, changes no byte.
#[test]
fn without_a_head_or_with_a_wide_enough_one_the_bytes_are_unchanged() {
    for (what, text) in sample_texts() {
        let format = PrintFormat::kot();
        let plain = escpos_job_format(&format, &text);
        assert_eq!(escpos_job_placed(&format, &text, None, None), plain, "{what}: no roll, no head");
        let wide = escpos_drawn(&format, &text).1;
        assert_eq!(escpos_job_placed(&format, &text, None, Some(wide)), plain, "{what}: head = slip width");
        assert_eq!(escpos_job_placed(&format, &text, None, Some(wide + 256)), plain, "{what}: wider head, left");
        // A virtual roll narrower than the slip, no head: as before, uncut.
        let narrow = crate::os_paper::PaperMm::new(58.0, 0.0);
        assert_eq!(escpos_job_placed(&format, &text, narrow, None), plain, "{what}: virtual paper alone never cuts");
    }
}

/// The head setting is validated, stored whole bytes, saved only when set,
/// read back, and ignored (never changed) when a file holds nonsense.
#[test]
fn the_head_width_setting_is_validated_and_kept() {
    let mut cfg = DevicePrinters::default();
    let id = cfg.add_printer("Kitchen", "192.168.1.50");
    assert_eq!(cfg.printer_by_id(&id).unwrap().head_dots(), None);
    for bad in [1, 63, 2561, 100_000] {
        assert!(!cfg.set_printer_head_dots(&id, bad), "{bad} refused");
        assert_eq!(cfg.printer_by_id(&id).unwrap().head_dots(), None);
    }
    assert!(!cfg.set_printer_head_dots("nobody", 384));
    assert!(cfg.set_printer_head_dots(&id, 384));
    assert_eq!(cfg.printer_by_id(&id).unwrap().head_dots(), Some(384));
    assert!(cfg.set_printer_head_dots(&id, 387), "whole bytes: 387 → 384");
    assert_eq!(cfg.printer_by_id(&id).unwrap().head_dots(), Some(384));

    let json = serde_json::to_string(&cfg).unwrap();
    assert!(json.contains("print_head_dots"));
    let back: DevicePrinters = serde_json::from_str(&json).unwrap();
    assert_eq!(back.printer_by_id(&id).unwrap().head_dots(), Some(384));

    assert!(cfg.set_printer_head_dots(&id, 0), "0 clears");
    let json = serde_json::to_string(&cfg).unwrap();
    assert!(!json.contains("print_head_dots"), "an unset head is not written");

    // A hand-edited file: nonsense is ignored, not turned into another number.
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["printers"][0]["print_head_dots"] = 5.into();
    let back: DevicePrinters = serde_json::from_value(value).unwrap();
    assert_eq!(back.printer_by_id(&id).unwrap().print_head_dots, 5);
    assert_eq!(back.printer_by_id(&id).unwrap().head_dots(), None);
}

/// Two saved rows for one device keep the head width one of them had.
#[test]
fn a_duplicate_printer_row_does_not_lose_the_head_width() {
    let mut cfg = DevicePrinters::default();
    let id = cfg.add_printer("Kitchen", "192.168.1.50");
    let mut twin = cfg.printer_by_id(&id).unwrap().clone();
    twin.id = "twin".into();
    twin.print_head_dots = 576;
    cfg.printers.push(twin);
    cfg.dedupe_printers();
    assert_eq!(cfg.printers.len(), 1);
    assert_eq!(cfg.printers[0].head_dots(), Some(576));
}

// ---------------------------------------------------------------------------
// A network printer, end to end over loopback
// ---------------------------------------------------------------------------

/// The whole path a KOT takes to a thermal printer on the LAN, against a
/// printer that is a socket on this machine: the worker connects, sends the
/// job once, closes — and the bytes the head would print are exactly the
/// picture, copies included, with the head width honoured.
#[test]
fn a_network_printer_receives_exactly_the_slip_picture() {
    let printer = LoopbackPrinter::start();
    let mut d = network(&printer.addr);
    let text = "KOT 12\n3 x Dal Fry\n2 x Jeera Rice";
    d.head_dots = Some(384);
    let (j, done) = {
        let (mut j, rx) = job(vec![d.clone()], RoutePrintMode::First, text);
        j.copies = 2;
        (j, rx)
    };
    queue(j).unwrap();
    assert_eq!(done.recv_timeout(WAIT).unwrap(), Vec::<String>::new());
    let got = printer.jobs(1);
    assert_eq!(got.len(), 1, "one connection for the whole job, copies included");
    let one = escpos_job_placed(&d.format, text, None, Some(384));
    assert_eq!(got[0], replicate_escpos_copies(&one, 2));
    let paper = decode_escpos(&got[0]);
    assert!(paper.stray.is_empty());
    assert_eq!((paper.resets, paper.cuts), (2, 2));
}

/// A name with a port is a printer address, not "not a printer address".
#[test]
fn a_hostname_with_a_port_is_a_printer() {
    let printer = LoopbackPrinter::start();
    let port = printer.addr.rsplit(':').next().unwrap();
    let (j, done) = job(vec![network(&format!("localhost:{port}"))], RoutePrintMode::First, "KOT 1");
    queue(j).unwrap();
    assert!(done.recv_timeout(WAIT).unwrap().is_empty());
    assert_eq!(printer.jobs(1).len(), 1);
}

/// A printer nobody listens on fails fast, is named, and is sent nothing
/// twice — the app never retries (lesson 14).
#[test]
fn a_printer_that_cannot_be_reached_is_named_once() {
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let (j, done) = job(vec![network(&nobody)], RoutePrintMode::First, "KOT 1");
    queue(j).unwrap();
    let said = done.recv_timeout(WAIT).unwrap();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("did not print") && said[0].contains("cannot reach"), "{said:?}");
}

// ---------------------------------------------------------------------------
// One thread per device
// ---------------------------------------------------------------------------

/// A printer that never answers must not hold up another printer: the kitchen
/// does not wait for a bill printer that is out of range.
#[test]
fn a_stuck_printer_does_not_hold_up_the_others() {
    let (release, stuck_gate) = mpsc::channel::<()>();
    let stuck_gate = Mutex::new(stuck_gate);
    let stuck = sim("stuck_a", move |_, _| {
        // Blocks as a device that took the connection and never reads would.
        let _ = lock_or_recover(&stuck_gate).recv_timeout(WAIT);
        Ok(())
    });
    let printed = Arc::new(AtomicUsize::new(0));
    let p = printed.clone();
    let healthy = sim("stuck_b", move |_, _| {
        p.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let (stuck_job, stuck_done) = job(vec![dest(stuck)], RoutePrintMode::First, "bill");
    queue(stuck_job).unwrap();
    let (kot_job, kot_done) = job(vec![dest(healthy)], RoutePrintMode::First, "kot");
    queue(kot_job).unwrap();
    // The kitchen ticket is out while the other device is still stuck.
    assert!(kot_done.recv_timeout(Duration::from_secs(5)).unwrap().is_empty());
    assert_eq!(printed.load(Ordering::SeqCst), 1);
    assert!(stuck_done.try_recv().is_err(), "the stuck job is still waiting");
    release.send(()).unwrap();
    assert!(stuck_done.recv_timeout(WAIT).unwrap().is_empty());
}

/// Jobs for one device print in the order they came and never at once — two
/// connections at once interleave on some printers and print garbage.
/// Two saved printers that point at one device are one device.
#[test]
fn one_device_prints_in_order_one_job_at_a_time() {
    let running = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    let order = Arc::new(Mutex::new(Vec::<String>::new()));
    let (r, m, o) = (running.clone(), most.clone(), order.clone());
    let target = sim("order", move |d, _| {
        let now = r.fetch_add(1, Ordering::SeqCst) + 1;
        m.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(15));
        lock_or_recover(&o).push(format!("{:?}", d.format.id));
        r.fetch_sub(1, Ordering::SeqCst);
        Ok(())
    });
    let mut waits = Vec::new();
    for n in 0..6 {
        let mut d = dest(target.clone());
        d.format.id = format!("job{n}");
        let (j, done) = job(vec![d], RoutePrintMode::First, "x");
        queue(j).unwrap();
        waits.push(done);
    }
    for done in waits {
        assert!(done.recv_timeout(WAIT).unwrap().is_empty());
    }
    assert_eq!(most.load(Ordering::SeqCst), 1, "never two jobs at once on one device");
    let want: Vec<String> = (0..6).map(|n| format!("{:?}", format!("job{n}"))).collect();
    assert_eq!(*lock_or_recover(&order), want, "in the order they came");
}

/// First that works: later printers are tried only after an earlier one
/// failed; the first success stops it; only a total failure is said, and it
/// names the last printer tried (an earlier failure that a later printer made
/// good is not a problem).
#[test]
fn first_that_works_stops_at_the_first_success() {
    let calls = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let make = |name: &'static str, ok: bool| {
        let c = calls.clone();
        sim(&format!("first_{name}"), move |_, _| {
            lock_or_recover(&c).push(name);
            if ok { Ok(()) } else { Err(format!("{name} is off")) }
        })
    };
    let (a, b, c) = (make("a", false), make("b", true), make("c", true));
    let (j, done) = job(vec![dest(a), dest(b), dest(c)], RoutePrintMode::First, "x");
    queue(j).unwrap();
    assert!(done.recv_timeout(WAIT).unwrap().is_empty(), "b took it");
    assert_eq!(*lock_or_recover(&calls), ["a", "b"], "c is never tried");

    lock_or_recover(&calls).clear();
    let (a, b) = (make("a2", false), make("b2", false));
    let (j, done) = job(vec![dest(a), dest(b)], RoutePrintMode::First, "x");
    queue(j).unwrap();
    let said = done.recv_timeout(WAIT).unwrap();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("b2 is off"), "the last printer's failure: {said:?}");
    assert_eq!(*lock_or_recover(&calls), ["a2", "b2"]);
}

/// Print on all: every printer gets the slip, at once; each one that did not
/// take it is named, in the route's order, and the job reports once, after the
/// slowest.
#[test]
fn print_on_all_reaches_every_printer_and_names_each_failure() {
    let hits = Arc::new(AtomicUsize::new(0));
    let ok = |n: &str| {
        let h = hits.clone();
        sim(&format!("all_{n}"), move |_, _| {
            h.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    };
    let slow_fail = {
        let h = hits.clone();
        sim("all_slow_fail", move |_, _| {
            std::thread::sleep(Duration::from_millis(150));
            h.fetch_add(1, Ordering::SeqCst);
            Err("jammed".into())
        })
    };
    let fast_fail = {
        let h = hits.clone();
        sim("all_fast_fail", move |_, _| {
            h.fetch_add(1, Ordering::SeqCst);
            Err("no paper".into())
        })
    };
    // slow_fail comes before fast_fail in the route; it finishes after.
    let (j, done) = job(
        vec![dest(ok("one")), dest(slow_fail), dest(fast_fail), dest(ok("two"))],
        RoutePrintMode::All,
        "x",
    );
    queue(j).unwrap();
    let said = done.recv_timeout(WAIT).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 4, "every printer was asked");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("jammed") && said[1].contains("no paper"), "route order: {said:?}");
    assert!(done.try_recv().is_err(), "said once");
}

/// A failed step is not repeated by the app: a device that took half a job and
/// then answered nothing would print the slip twice — paper, not safety.
#[test]
fn a_failed_print_is_never_sent_again() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let target = sim("noretry", move |_, _| {
        c.fetch_add(1, Ordering::SeqCst);
        Err("write timed out".into())
    });
    let (j, done) = job(vec![dest(target)], RoutePrintMode::First, "x");
    queue(j).unwrap();
    assert_eq!(done.recv_timeout(WAIT).unwrap().len(), 1);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

/// A panic while sending costs that slip only: it is said, and the device's
/// next job still prints on the same queue.
#[test]
fn a_panic_in_one_job_does_not_stop_the_device() {
    let n = Arc::new(AtomicUsize::new(0));
    let c = n.clone();
    let target = sim("panics", move |_, _| {
        if c.fetch_add(1, Ordering::SeqCst) == 0 {
            panic!("simulated driver crash");
        }
        Ok(())
    });
    let (j, done) = job(vec![dest(target.clone())], RoutePrintMode::First, "x");
    queue(j).unwrap();
    let said = done.recv_timeout(WAIT).unwrap();
    assert!(said.iter().any(|s| s.contains("internal error")), "{said:?}");
    let (j, done) = job(vec![dest(target)], RoutePrintMode::First, "x");
    queue(j).unwrap();
    assert!(done.recv_timeout(WAIT).unwrap().is_empty());
}

/// A job with no destination answers at once and says nothing is wrong.
#[test]
fn a_job_with_no_printer_answers_and_is_not_a_failure() {
    for mode in [RoutePrintMode::First, RoutePrintMode::All] {
        let (j, done) = job(vec![], mode, "x");
        queue(j).unwrap();
        assert!(done.recv_timeout(WAIT).unwrap().is_empty());
    }
}

// ---------------------------------------------------------------------------
// The owner's routing: Bill and KOT each on either kind of printer
// ---------------------------------------------------------------------------

/// Either slip may go to either device, by the owner's choice: the KOT on an
/// office (OS document) printer and the Bill on a thermal one, and the other
/// way round. The look is the format's; how it is sent is the printer's.
#[test]
fn bill_and_kot_each_go_to_the_printer_the_owner_chose() {
    for swap in [false, true] {
        let thermal = LoopbackPrinter::start();
        let office_got = Arc::new(Mutex::new(Vec::<(String, String)>::new()));
        let g = office_got.clone();
        let office_target = sim(&format!("office_{swap}"), move |d, _| {
            // What the OS-document path is handed: the delivery and the look.
            assert_eq!(classify_send(&d.target, &d.delivery), SendKind::OsDocument);
            lock_or_recover(&g).push((d.delivery.clone(), d.format.id.clone()));
            Ok(())
        });
        let PrinterTarget::Named(office_name) = &office_target else { unreachable!() };

        let mut cfg = DevicePrinters::default();
        let thermal_id = cfg.add_printer("Thermal", &thermal.addr);
        let office_id = cfg.add_printer("Office", office_name);
        assert!(cfg.set_printer_delivery(&thermal_id, DELIVERY_ESCPOS));
        assert!(cfg.set_printer_delivery(&office_id, DELIVERY_SYSTEM_SPOOLER));
        let (bill_on, kot_on) = if swap { (&office_id, &thermal_id) } else { (&thermal_id, &office_id) };
        cfg.routes.bill = vec![bill_on.clone()];
        *cfg.route_mut(RouteKey::Kot { station_id: "" }) = vec![kot_on.clone()];

        let bill_text = BillSlipFormat::default().render_sample("Rajdhani", "07/11/2026 12:30");
        let kot_text = KotSlipFormat::default().render_sample_kind("Rajdhani", KotSlipKind::Original);
        let confirm = ConfirmPaper::start();
        assert!(dispatch_to_printers(&cfg, PrintKind::Bill, RouteKey::Bill, Path::new(""), &bill_text, 1));
        assert!(dispatch_to_printers(&cfg, PrintKind::Kot, RouteKey::Kot { station_id: "" }, Path::new(""), &kot_text, 1));
        assert_eq!(confirm.finish(WAIT), Vec::<String>::new(), "swap={swap}");

        // The thermal printer got exactly one ESC/POS slip: the bill's or the
        // kitchen ticket's picture, per the route.
        let got = thermal.jobs(1);
        assert_eq!(got.len(), 1, "swap={swap}");
        let paper = decode_escpos(&got[0]);
        assert!(paper.stray.is_empty());
        assert_eq!((paper.resets, paper.cuts), (1, 1));
        let thermal_dest = cfg.destinations_for(if swap { RouteKey::Kot { station_id: "" } } else { RouteKey::Bill }).remove(0);
        let thermal_text = if swap { &kot_text } else { &bill_text };
        assert_eq!(got[0], escpos_job_placed(&thermal_dest.format, thermal_text, thermal_dest.virtual_paper, thermal_dest.head_dots));

        // The office printer got one OS document, never ESC/POS bytes.
        let office = lock_or_recover(&office_got).clone();
        assert_eq!(office.len(), 1, "swap={swap}");
        assert_eq!(office[0].0, DELIVERY_SYSTEM_SPOOLER);
        let want_format = if swap { FORMAT_STANDARD_PORTRAIT } else { FORMAT_KOT };
        assert_eq!(office[0].1, want_format, "swap={swap}");
    }
}

/// A direct thermal device asked for an OS document is refused by name, and
/// nothing is sent to it (OS document needs a system queue).
#[test]
fn an_os_document_for_a_direct_device_is_refused_and_nothing_is_sent() {
    let thermal = LoopbackPrinter::start();
    let mut cfg = DevicePrinters::default();
    let id = cfg.add_printer("Thermal", &thermal.addr);
    assert!(cfg.set_printer_delivery(&id, DELIVERY_SYSTEM_SPOOLER));
    cfg.routes.bill = vec![id];
    let handed = dispatch_to_printers(&cfg, PrintKind::Bill, RouteKey::Bill, Path::new(""), "bill", 1);
    assert!(!handed);
    std::thread::sleep(Duration::from_millis(150));
    assert!(lock_or_recover(&thermal.jobs).is_empty(), "no byte reached the device");
    let d = &cfg.destinations_for(RouteKey::Bill)[0];
    assert!(matches!(classify_send(&d.target, &d.delivery), SendKind::Unsupported(m) if m.contains("OS document")));
}
