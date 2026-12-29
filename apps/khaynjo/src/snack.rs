//! Standard snackbar kinds — privacy-safe brief feedback above chrome.
//!
//! Duplicated per app (no shared product crate). UI chrome lives in `main.rs`;
//! this module owns classification, priority, and durations.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SnackKind {
    #[default]
    Info,
    Success,
    Warn,
    Error,
}

impl SnackKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    /// Higher wins when a new snack arrives while one is showing.
    pub fn priority(self) -> u8 {
        match self {
            Self::Info => 1,
            Self::Success => 2,
            Self::Warn => 3,
            Self::Error => 4,
        }
    }

    /// Default auto-dismiss when the user has not set a preference.
    pub const DEFAULT_SECS: f64 = 10.0;

    /// Clamp a typed preference into a sane range.
    pub fn clamp_secs(secs: f64) -> f64 {
        if !secs.is_finite() {
            return Self::DEFAULT_SECS;
        }
        secs.clamp(3.0, 60.0)
    }

    /// Auto-dismiss seconds from the signed-in user's preference (same for every kind).
    pub fn duration_secs(self, user_secs: f64) -> f64 {
        let _ = self;
        Self::clamp_secs(user_secs)
    }
}

/// A warning that a job did not print because this device has no printer
/// for it: its snack gets a Find printers button (the Printers sheet), so
/// the fix is right there — not "go to Settings → Printers" (owner
/// 2026-11-14). The caller shows it only while no printer is saved.
pub fn wants_find_printers(msg: &str) -> bool {
    let m = msg.to_lowercase();
    [
        "no printer",
        "no bill printer",
        "no label printer",
        "no awb label printer",
        "no receipt printer",
        "printer in settings",
        "settings → printers",
    ]
    .iter()
    .any(|k| m.contains(k))
}

/// Guess kind from a status string so existing `set_status` call sites get a
/// sensible face without rewriting every `Err` branch.
pub fn classify(msg: &str) -> SnackKind {
    let m = msg.trim().to_ascii_lowercase();
    if m.is_empty() {
        return SnackKind::Info;
    }
    const ERR: &[&str] = &[
        "error",
        "fail",
        "failed",
        "refused",
        "denied",
        "not allowed",
        "not ready",
        "gone",
        "invalid",
        // Lock / ClientPair: "Wrong PIN…", "Wrong pairing code…" (must Error —
        // Info snacks are suppressed while locked, so the bar never appeared).
        "wrong",
        "unable",
        "could not",
        "couldn't",
        "cannot",
        "can't",
        "blocked",
        "timeout",
        "timed out",
        "storage error",
        "no store",
        "nothing to",
        "missing",
        "not found",
        "required",
        "not enough",
        "adjust the amounts",
        "share blocked",
    ];
    for w in ERR {
        if m.contains(w) {
            return SnackKind::Error;
        }
    }
    const WARN: &[&str] = &[
        "warning",
        "overdue",
        "read-only",
        "offline",
        "retry",
        "waiting",
        "still",
        "partial",
        // Print route empty — must beat OK "printed" inside "not printed".
        "not printed",
        "no printer",
        "kitchen place",
        "shop device",
        "client mode",
        // A refusal that only asks for a different input ("already exists").
        "already exists",
    ];
    for w in WARN {
        if m.contains(w) {
            return SnackKind::Warn;
        }
    }
    const OK: &[&str] = &[
        "saved",
        "done",
        "ready",
        "recorded",
        "posted",
        "copied",
        "undone",
        "restored",
        "imported",
        "exported",
        "cleared",
        "approved",
        "paired",
        "connected",
        "printed",
        "sent",
        "ok —",
        "shop ready",
        // A thing made or changed as asked — success, even with a next step
        // after the dash ("Station Tandoor added — attach its printers: …").
        "added",
        "created",
        "removed",
        "updated",
        "applied",
    ];
    for w in OK {
        // Empty-route / failed-print notes must never look like success.
        if *w == "printed" && (m.contains("not printed") || m.contains("no printer")) {
            continue;
        }
        if m.contains(w) {
            return SnackKind::Success;
        }
    }
    SnackKind::Info
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_errors() {
        assert_eq!(classify("Not allowed for your role"), SnackKind::Error);
        assert_eq!(classify("Storage error: disk full"), SnackKind::Error);
        assert_eq!(classify("Share blocked: approve first"), SnackKind::Error);
        assert_eq!(
            classify("Wrong pairing code — check it on the shop device"),
            SnackKind::Error
        );
        assert_eq!(
            classify("Wrong PIN for Ahmed · Cashier · #abc12345 — 4 tries left"),
            SnackKind::Error
        );
        // Not green: "voided" alone reads as done.
        assert_eq!(classify("Sale not found or already voided"), SnackKind::Error);
        assert_eq!(classify("Not enough stock for Gas cylinder: 2 on hand"), SnackKind::Error);
        assert_eq!(
            classify("Parts add to ₹200.00 but bill is ₹250.00 — adjust the amounts"),
            SnackKind::Error
        );
    }

    #[test]
    fn classify_success_and_warn() {
        assert_eq!(classify("Menu order saved"), SnackKind::Success);
        assert_eq!(
            classify("Station Tandoor added — attach its printers: Kitchen → Kitchen stations → Printers for this station"),
            SnackKind::Success
        );
        assert_eq!(classify("Sale undone — cart restored"), SnackKind::Success);
        assert_eq!(classify("Read-only on this extra till"), SnackKind::Warn);
        assert_eq!(
            classify(crate::print_share::NO_KOT_PRINTER),
            SnackKind::Warn
        );
        assert_eq!(
            classify("Print again (2) for T1 sent — kitchen prints at the Server"),
            SnackKind::Success
        );
        assert_eq!(classify("2 KOT(s) → Kitchen · printed"), SnackKind::Success);
    }

    #[test]
    fn priority_error_beats_info() {
        assert!(SnackKind::Error.priority() > SnackKind::Info.priority());
        assert!(SnackKind::Warn.priority() > SnackKind::Success.priority());
    }

    #[test]
    fn durations_use_user_preference() {
        assert!((SnackKind::Info.duration_secs(10.0) - 10.0).abs() < f64::EPSILON);
        assert!((SnackKind::Error.duration_secs(10.0) - 10.0).abs() < f64::EPSILON);
        assert!((SnackKind::clamp_secs(1.0) - 3.0).abs() < f64::EPSILON);
        assert!((SnackKind::clamp_secs(99.0) - 60.0).abs() < f64::EPSILON);
    }
    #[test]
    fn no_printer_warnings_offer_find_printers() {
        assert!(wants_find_printers("Bill not printed — no bill printer. Settings → Bill format"));
        assert!(wants_find_printers("No printer for that job — choose one on this screen"));
        assert!(wants_find_printers("Label saved: AWB 12 — set an AWB label printer in Settings → Printers"));
        assert!(!wants_find_printers("Printed on Counter printer"));
        assert!(!wants_find_printers("Sale recorded"));
    }

}
