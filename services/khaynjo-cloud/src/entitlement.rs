//! Per-shop cloud entitlement (docs/CLOUD_PLANS.md §1 and §5).
//!
//! Sync follows the shop's subscribed configuration, keyed by `books_id`.
//! Free forever and dedicated support-only do not include live sync. The
//! paid live-cloud floor (any `includes_live_cloud` configuration, minimum
//! 10 GB + 2.5 Mbps) does. There is no unpaid sync allowance.
//!
//! After `ends_at`: one calendar month of grace (still live), then one
//! calendar month retrieve-only (pull; no new uploads or writer lease).
//! Past that, sync is closed. An open-ended live row (`ends_at` null, used
//! for custom) stays live.
//!
//! The date rule is `coverage` and nothing else: the sync gate, the state a
//! client reads and the messaging rule all ask it.

use chrono::{DateTime, Duration, Months, Utc};
use uuid::Uuid;

use crate::api::code;

pub const MSG_NO_ENTITLEMENT: &str = "shop has no live cloud entitlement";
pub const MSG_NO_LIVE_SYNC: &str = "shop entitlement does not include live sync";
pub const MSG_ENDED: &str = "shop live cloud entitlement has ended";
pub const MSG_RETRIEVE_ONLY: &str = "shop cloud is in retrieve-only window; new uploads are closed";
pub const MSG_SIBLING_OVERWRITE: &str = "refusing to overwrite a sibling shop entitlement";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOp {
    Push,
    Pull,
    Lease,
}

/// Why the gate said no: the status, the stable code and the sentence, made
/// in one place so the three cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Denial {
    pub http_status: u16,
    pub code: &'static str,
    pub message: &'static str,
}

/// Nothing was bought for this shop (or what it has is not live cloud and
/// is not active).
pub const NO_ENTITLEMENT: Denial = Denial {
    http_status: 402,
    code: code::NO_ENTITLEMENT,
    message: MSG_NO_ENTITLEMENT,
};
/// Live cloud was bought and is over: past the retrieve window, or closed.
pub const ENDED: Denial = Denial {
    http_status: 402,
    code: code::ENDED,
    message: MSG_ENDED,
};
/// The shop's plan (support only) has no live sync in it.
pub const NO_LIVE_SYNC: Denial = Denial {
    http_status: 403,
    code: code::NO_LIVE_SYNC,
    message: MSG_NO_LIVE_SYNC,
};
/// The second month after the end: the books can be fetched, nothing new
/// goes up.
pub const RETRIEVE_ONLY: Denial = Denial {
    http_status: 402,
    code: code::RETRIEVE_ONLY,
    message: MSG_RETRIEVE_ONLY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncGate {
    Allow,
    Deny(Denial),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntitlementSnap {
    pub includes_live_cloud: bool,
    pub status: String,
    pub ends_at: Option<DateTime<Utc>>,
}

/// Where `now` sits relative to the end of the term. Also the `state` a
/// client reads for its shop (`as_str`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// Inside the paid term, or an open-ended one.
    Live,
    /// The month after the end: still treated as covered.
    Grace,
    RetrieveOnly,
    Ended,
}

impl Coverage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Grace => "grace",
            Self::RetrieveOnly => "retrieve_only",
            Self::Ended => "ended",
        }
    }

    /// Paid term or grace: "covered cloud" (CLOUD_PLANS §5).
    pub fn is_covered(self) -> bool {
        matches!(self, Self::Live | Self::Grace)
    }
}

fn add_months(t: DateTime<Utc>, months: u32) -> DateTime<Utc> {
    t.checked_add_months(Months::new(months))
        .unwrap_or_else(|| t + Duration::days(30 * i64::from(months)))
}

/// Where `now` sits relative to subscription end. `None` is an open term.
pub fn coverage(now: DateTime<Utc>, ends_at: Option<DateTime<Utc>>) -> Coverage {
    let Some(ends) = ends_at else {
        return Coverage::Live;
    };
    if now <= ends {
        return Coverage::Live;
    }
    if now <= add_months(ends, 1) {
        return Coverage::Grace;
    }
    if now <= add_months(ends, 2) {
        return Coverage::RetrieveOnly;
    }
    Coverage::Ended
}

pub fn gate_sync(now: DateTime<Utc>, snap: Option<&EntitlementSnap>, op: SyncOp) -> SyncGate {
    let Some(snap) = snap else {
        return SyncGate::Deny(NO_ENTITLEMENT);
    };
    if snap.status != "active" {
        return SyncGate::Deny(if snap.includes_live_cloud {
            ENDED
        } else {
            NO_ENTITLEMENT
        });
    }
    if !snap.includes_live_cloud {
        return SyncGate::Deny(NO_LIVE_SYNC);
    }
    match coverage(now, snap.ends_at) {
        Coverage::Live | Coverage::Grace => SyncGate::Allow,
        Coverage::RetrieveOnly => match op {
            SyncOp::Pull => SyncGate::Allow,
            SyncOp::Push | SyncOp::Lease => SyncGate::Deny(RETRIEVE_ONLY),
        },
        Coverage::Ended => SyncGate::Deny(ENDED),
    }
}

/// The state of a shop's term as its owner reads it (`entitlement.state` of
/// `GET /v1/sync/books` and `…/status`). For a live-cloud row it says what
/// the sync gate does: `live` and `grace` sync, `retrieve_only` pulls,
/// `ended` is closed. The grace and retrieve windows belong to cloud data
/// (CLOUD_PLANS §5); a support-only year has neither — it is `live` until
/// its end and `ended` after, as checkout already treats it.
pub fn term_state(now: DateTime<Utc>, snap: &EntitlementSnap) -> Coverage {
    if snap.status != "active" {
        return Coverage::Ended;
    }
    match coverage(now, snap.ends_at) {
        Coverage::Live => Coverage::Live,
        _ if !snap.includes_live_cloud => Coverage::Ended,
        later => later,
    }
}

/// Whether paid messaging — WhatsApp through Wadhu Connect, Cloud SMS — may
/// be sent for this shop. `whatsapp.rs` asks it before every link and bill;
/// Cloud SMS is not built.
///
/// CLOUD_PLANS §6: paid add-ons need live cloud (any configuration) or
/// Custom — both are `includes_live_cloud` plans — and support-only does not
/// unlock them. §5: grace is still covered cloud. In the retrieve window and
/// after, with no row, or with a row that is not active: no.
pub fn messaging_allowed(now: DateTime<Utc>, snap: Option<&EntitlementSnap>) -> bool {
    let Some(snap) = snap else {
        return false;
    };
    snap.status == "active"
        && snap.includes_live_cloud
        && coverage(now, snap.ends_at).is_covered()
}

/// A shop upsert may refresh `target` only. Any other `books_id` in the
/// write set is a sibling overwrite and must be refused.
pub fn assert_shop_write_isolated(target: Uuid, touched: &[Uuid]) -> Result<(), &'static str> {
    if touched.iter().any(|id| *id != target) {
        Err(MSG_SIBLING_OVERWRITE)
    } else {
        Ok(())
    }
}

/// Support-only credit applies to this shop's own unused support year.
/// An unattached account template credits a live-cloud checkout only when
/// the account has no shop entitlement rows yet (legacy single shop that
/// was not auto-attached). A sibling shop's support is never spent here.
pub fn support_credit_applies(
    this_shop_plan: Option<&str>,
    account_is_support_only: bool,
    shop_entitlement_rows: usize,
) -> bool {
    match this_shop_plan {
        Some("support_only") => true,
        Some(_) => false,
        None => account_is_support_only && shop_entitlement_rows == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(live: bool, status: &str, ends: Option<DateTime<Utc>>) -> EntitlementSnap {
        EntitlementSnap {
            includes_live_cloud: live,
            status: status.to_string(),
            ends_at: ends,
        }
    }

    fn at(rfc: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc)
            .unwrap()
            .with_timezone(&Utc)
    }

    /// Every denial the gate makes.
    const DENIALS: [Denial; 4] = [NO_ENTITLEMENT, ENDED, NO_LIVE_SYNC, RETRIEVE_ONLY];

    /// The denial the tests below name by its status and sentence.
    fn deny(http_status: u16, message: &'static str) -> SyncGate {
        let denial = DENIALS
            .iter()
            .find(|d| d.message == message)
            .expect("a denial the gate makes");
        assert_eq!(denial.http_status, http_status, "{message}");
        SyncGate::Deny(*denial)
    }

    /// A paid year that ended on 1 January 2026, and one instant in each
    /// window around it (boundaries are inclusive).
    const ENDS: &str = "2026-01-01T00:00:00Z";
    const WINDOWS: [(&str, &str); 7] = [
        ("inside the paid term", "2025-06-01T00:00:00Z"),
        ("the last instant of the paid term", "2026-01-01T00:00:00Z"),
        ("grace", "2026-01-15T00:00:00Z"),
        ("the last instant of grace", "2026-02-01T00:00:00Z"),
        ("retrieve-only", "2026-02-15T00:00:00Z"),
        ("the last instant of retrieve-only", "2026-03-01T00:00:00Z"),
        ("after the retrieve window", "2026-03-01T00:00:01Z"),
    ];

    /// Walks everything the gate can be asked — no row, each kind of row,
    /// each window, each call — and checks that every refusal carries the
    /// code that goes with its status and sentence. The app branches on the
    /// code; the status and the sentence are what older builds saw.
    #[test]
    fn every_gate_denial_carries_its_code() {
        let expected = [
            (402, MSG_NO_ENTITLEMENT, "no_entitlement"),
            (402, MSG_ENDED, "ended"),
            (403, MSG_NO_LIVE_SYNC, "no_live_sync"),
            (402, MSG_RETRIEVE_ONLY, "retrieve_only"),
        ];
        let ends = Some(at(ENDS));
        let rows = [
            None,
            Some(snap(true, "active", ends)),
            Some(snap(true, "active", None)),
            Some(snap(false, "active", ends)),
            Some(snap(false, "active", None)),
            Some(snap(true, "cancelled", ends)),
            Some(snap(false, "cancelled", ends)),
            Some(snap(true, "", None)),
        ];
        let mut seen = Vec::new();
        for row in &rows {
            for (window, now) in WINDOWS {
                for op in [SyncOp::Push, SyncOp::Pull, SyncOp::Lease] {
                    let SyncGate::Deny(denial) = gate_sync(at(now), row.as_ref(), op) else {
                        continue;
                    };
                    let code = expected
                        .iter()
                        .find(|(status, message, _)| (*status, *message) == (denial.http_status, denial.message))
                        .map(|(_, _, code)| *code)
                        .unwrap_or_else(|| panic!("{row:?} {window} {op:?}: an unlisted denial {denial:?}"));
                    assert_eq!(denial.code, code, "{row:?} {window} {op:?}: {denial:?}");
                    if !seen.contains(&denial.code) {
                        seen.push(denial.code);
                    }
                }
            }
        }
        for (_, _, code) in expected {
            assert!(seen.contains(&code), "the walk never met `{code}`");
        }
        // And the table itself: four denials, four codes, none shared.
        for (i, denial) in DENIALS.iter().enumerate() {
            assert!(expected.iter().any(|(s, m, c)| (*s, *m, *c) == (denial.http_status, denial.message, denial.code)));
            assert!(DENIALS[..i].iter().all(|d| d.code != denial.code && d.message != denial.message));
        }
    }

    /// The `state` a client reads for a live-cloud shop is exactly what the
    /// gate does with its pushes and pulls — one date rule, not two.
    #[test]
    fn the_state_a_client_reads_is_what_the_gate_allows() {
        let live = snap(true, "active", Some(at(ENDS)));
        let expected = ["live", "live", "grace", "grace", "retrieve_only", "retrieve_only", "ended"];
        for ((window, now), want) in WINDOWS.into_iter().zip(expected) {
            let now = at(now);
            let state = term_state(now, &live);
            assert_eq!(state.as_str(), want, "{window}");
            let push = gate_sync(now, Some(&live), SyncOp::Push);
            let pull = gate_sync(now, Some(&live), SyncOp::Pull);
            let lease = gate_sync(now, Some(&live), SyncOp::Lease);
            let (want_push, want_pull) = match state {
                Coverage::Live | Coverage::Grace => (SyncGate::Allow, SyncGate::Allow),
                Coverage::RetrieveOnly => (SyncGate::Deny(RETRIEVE_ONLY), SyncGate::Allow),
                Coverage::Ended => (SyncGate::Deny(ENDED), SyncGate::Deny(ENDED)),
            };
            assert_eq!((push, pull), (want_push, want_pull), "{window}: state {want}");
            assert_eq!(lease, push, "{window}: the lease follows push");
        }

        // An open-ended term (custom) is live for good.
        let open = snap(true, "active", None);
        assert_eq!(term_state(at("2040-01-01T00:00:00Z"), &open), Coverage::Live);

        // A row that is not active is ended whatever its dates say, and the
        // gate agrees.
        let closed = snap(true, "cancelled", Some(at("2030-01-01T00:00:00Z")));
        let now = at("2026-06-01T00:00:00Z");
        assert_eq!(term_state(now, &closed), Coverage::Ended);
        assert_eq!(gate_sync(now, Some(&closed), SyncOp::Pull), SyncGate::Deny(ENDED));

        // Support only: live until its end, then ended — no grace and no
        // retrieve window (they are about cloud data). Sync is refused
        // either way; `includes_live_cloud: false` is what says why.
        let support = snap(false, "active", Some(at(ENDS)));
        let expected = ["live", "live", "ended", "ended", "ended", "ended", "ended"];
        for ((window, now), want) in WINDOWS.into_iter().zip(expected) {
            assert_eq!(term_state(at(now), &support).as_str(), want, "support only, {window}");
            assert_eq!(
                gate_sync(at(now), Some(&support), SyncOp::Pull),
                SyncGate::Deny(NO_LIVE_SYNC),
                "support only, {window}"
            );
        }
    }

    /// Messaging (WhatsApp through Wadhu Connect, Cloud SMS) needs live
    /// cloud that is in its term or in grace.
    #[test]
    fn messaging_needs_live_cloud_in_term_or_grace() {
        let live = snap(true, "active", Some(at(ENDS)));
        let expected = [true, true, true, true, false, false, false];
        for ((window, now), want) in WINDOWS.into_iter().zip(expected) {
            assert_eq!(messaging_allowed(at(now), Some(&live)), want, "{window}");
        }
        // Custom: an open-ended live row.
        let custom = snap(true, "active", None);
        assert!(messaging_allowed(at("2040-01-01T00:00:00Z"), Some(&custom)));
    }

    #[test]
    fn messaging_is_refused_without_live_cloud() {
        let now = at("2025-06-01T00:00:00Z");
        let ends = Some(at(ENDS));
        // Nothing bought.
        assert!(!messaging_allowed(now, None));
        // Support only does not unlock add-ons, in its term or open-ended.
        assert!(!messaging_allowed(now, Some(&snap(false, "active", ends))));
        assert!(!messaging_allowed(now, Some(&snap(false, "active", None))));
        // A row that is not active, even inside its dates.
        for status in ["cancelled", "past_due", "", "Active"] {
            assert!(!messaging_allowed(now, Some(&snap(true, status, ends))), "status {status:?}");
            assert!(!messaging_allowed(now, Some(&snap(true, status, None))), "status {status:?}");
        }
        // The same row, active: allowed (so the cases above test the status).
        assert!(messaging_allowed(now, Some(&snap(true, "active", ends))));
    }

    #[test]
    fn paid_floor_allows_sync_support_only_does_not() {
        let now = at("2026-06-01T00:00:00Z");
        let ends = at("2027-06-01T00:00:00Z");
        let live = snap(true, "active", Some(ends));
        assert_eq!(gate_sync(now, Some(&live), SyncOp::Push), SyncGate::Allow);
        assert_eq!(gate_sync(now, Some(&live), SyncOp::Pull), SyncGate::Allow);
        assert_eq!(gate_sync(now, Some(&live), SyncOp::Lease), SyncGate::Allow);

        let support = snap(false, "active", Some(ends));
        assert_eq!(
            gate_sync(now, Some(&support), SyncOp::Push),
            deny(403, MSG_NO_LIVE_SYNC)
        );
        assert_eq!(
            gate_sync(now, Some(&support), SyncOp::Pull),
            deny(403, MSG_NO_LIVE_SYNC)
        );
        assert_eq!(
            gate_sync(now, None, SyncOp::Lease),
            deny(402, MSG_NO_ENTITLEMENT)
        );
    }

    #[test]
    fn grace_is_live_then_retrieve_then_closed() {
        let ends = at("2026-01-01T00:00:00Z");
        let live = snap(true, "active", Some(ends));

        assert_eq!(
            gate_sync(ends, Some(&live), SyncOp::Push),
            SyncGate::Allow,
            "last instant of the paid year"
        );
        let grace_end = add_months(ends, 1);
        assert_eq!(
            gate_sync(grace_end, Some(&live), SyncOp::Lease),
            SyncGate::Allow,
            "end of the one-month grace"
        );
        let retrieve = grace_end + Duration::seconds(1);
        assert_eq!(
            gate_sync(retrieve, Some(&live), SyncOp::Pull),
            SyncGate::Allow
        );
        assert_eq!(
            gate_sync(retrieve, Some(&live), SyncOp::Push),
            deny(402, MSG_RETRIEVE_ONLY)
        );
        assert_eq!(
            gate_sync(retrieve, Some(&live), SyncOp::Lease),
            deny(402, MSG_RETRIEVE_ONLY)
        );
        let retrieve_end = add_months(ends, 2);
        assert_eq!(
            gate_sync(retrieve_end, Some(&live), SyncOp::Pull),
            SyncGate::Allow
        );
        let closed = retrieve_end + Duration::seconds(1);
        assert_eq!(
            gate_sync(closed, Some(&live), SyncOp::Pull),
            deny(402, MSG_ENDED)
        );
        assert_eq!(
            gate_sync(closed, Some(&live), SyncOp::Push),
            deny(402, MSG_ENDED)
        );
    }

    #[test]
    fn open_ended_live_custom_stays_live() {
        let row = snap(true, "active", None);
        assert_eq!(
            gate_sync(at("2030-01-01T00:00:00Z"), Some(&row), SyncOp::Push),
            SyncGate::Allow
        );
    }

    #[test]
    fn shop_write_refuses_sibling_books() {
        let shop_a = Uuid::from_u128(1);
        let shop_b = Uuid::from_u128(2);
        assert_eq!(assert_shop_write_isolated(shop_b, &[shop_b]), Ok(()));
        assert_eq!(
            assert_shop_write_isolated(shop_b, &[shop_a]),
            Err(MSG_SIBLING_OVERWRITE)
        );
        assert_eq!(
            assert_shop_write_isolated(shop_b, &[shop_b, shop_a]),
            Err(MSG_SIBLING_OVERWRITE)
        );
    }

    #[test]
    fn support_credit_does_not_cross_shops() {
        assert!(support_credit_applies(Some("support_only"), false, 2));
        assert!(!support_credit_applies(Some("live_cloud"), true, 2));
        assert!(!support_credit_applies(None, true, 2));
        assert!(support_credit_applies(None, true, 0));
        assert!(!support_credit_applies(None, false, 0));
    }
}
