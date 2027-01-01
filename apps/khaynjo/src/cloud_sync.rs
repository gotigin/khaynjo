//! Bilateral cloud sync — catch-up by diary events, never whole-file wipe.
//!
//! Safety first:
//! - Empty local never uploads over non-empty cloud.
//! - Push and pull both run (mutual incompleteness is normal).
//! - Freshness never claims "up to date" while unsent or unapplied &gt; 0.
//! - A change the cloud sets aside (quarantines) is held on the till, said,
//!   and never holds back newer changes ([`settle_push`]).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cloud_api::{self, CloudFingerprint, PushEventBody, PushResult, PullResponse};
use crate::store::{LocalBooksFingerprint, Store, SyncFreshness};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrientAction {
    /// Both empty or already aligned enough to catch up.
    BilateralCatchUp,
    /// Local empty, cloud has history — restore only (never push wipe).
    RestoreFromCloud,
    /// Local has data, cloud empty — seed after owner confirm.
    SeedCloudNeedsConfirm,
    /// Both have data — union via bilateral (default).
    BilateralUnion,
}

#[derive(Clone, Debug)]
pub struct OrientDecision {
    pub action: OrientAction,
    pub local: LocalBooksFingerprint,
    pub cloud_has_data: bool,
    pub cloud_event_count: i64,
    pub cloud_head_seq: i64,
}

/// Decide how to connect without destroying either side.
pub fn orient(local: &LocalBooksFingerprint, cloud: &CloudFingerprint) -> OrientDecision {
    let cloud_has = cloud.has_data || cloud.event_count > 0;
    let action = match (local.has_data, cloud_has) {
        (false, true) => OrientAction::RestoreFromCloud,
        (true, false) => OrientAction::SeedCloudNeedsConfirm,
        (true, true) => OrientAction::BilateralUnion,
        (false, false) => OrientAction::BilateralCatchUp,
    };
    OrientDecision {
        action,
        local: local.clone(),
        cloud_has_data: cloud_has,
        cloud_event_count: cloud.event_count,
        cloud_head_seq: cloud.head_seq,
    }
}

#[derive(Clone, Debug, Default)]
pub struct CatchUpReport {
    pub pushed: usize,
    pub push_duplicates: usize,
    pub push_quarantined: usize,
    /// Changes of this push the cloud set aside and the till now holds
    /// ([`settle_push`]). Said once, when it happens.
    pub push_held: usize,
    pub pulled: usize,
    pub applied: usize,
    pub head_seq: i64,
    pub blocked_reason: Option<String>,
    /// Set when the cloud refused because this shop has no live cloud.
    pub not_entitled: Option<NotEntitled>,
    /// Set when the cloud keeps this shop under another account (409
    /// `books_other_account` when the shop registers): nothing was sent or
    /// fetched. The cloud's own sentence, for a screen that already showed
    /// the refusal; the sync loop shows nothing new for it.
    pub other_account: Option<String>,
    /// The shop was linked to the account this round spoke for, and the
    /// cloud keeps it under another: the link and the session beside the
    /// books were dropped (`drop_link_the_cloud_refused`). Said once.
    pub link_dropped: bool,
    pub freshness: Option<SyncFreshness>,
    /// Photos sent, deleted and fetched this round (`cloud_photos`).
    pub photos: crate::cloud_photos::PhotoReport,
}

impl CatchUpReport {
    /// The cloud will not sync this shop as things stand — no live cloud
    /// for it, or it is kept under another account: a state, not a fault.
    /// Asking every 20 seconds does not change it; the loop asks again in a
    /// quarter of an hour.
    pub fn ask_again_later(&self) -> bool {
        self.not_entitled.is_some() || self.other_account.is_some()
    }
}

/// Why the cloud will not sync this shop, read from its refusal. Not an
/// error: the till works as before. It is a state to say once, and a reason
/// to ask the cloud much less often.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotEntitled {
    /// No live cloud bought for this shop.
    NoPlan,
    /// The paid term and its two months after are over.
    Ended,
    /// The shop's plan is support only.
    SupportOnly,
    /// The term is over; the cloud copy can still be fetched for a while,
    /// nothing new is taken.
    RetrieveOnly,
}

impl NotEntitled {
    /// One line for the status bar (English, like the other sync lines).
    pub fn note(self) -> &'static str {
        match self {
            Self::NoPlan => "This shop has no live cloud plan — nothing is backed up to the cloud. The till works as before.",
            Self::Ended => "This shop's cloud plan has ended — nothing is backed up to the cloud. The till works as before.",
            Self::SupportOnly => "This shop's plan is support only — cloud backup is not part of it.",
            Self::RetrieveOnly => "This shop's cloud plan has ended. Its cloud copy can still be fetched; new changes are not backed up.",
        }
    }
}

/// Read a cloud refusal. The server names the reason by a stable code; an
/// older server sends none, and only its 402 is unambiguous (its 403 is also
/// "device revoked", so that one is not guessed).
pub fn not_entitled(err: &cloud_api::CloudError) -> Option<NotEntitled> {
    match err.code.as_str() {
        "no_entitlement" => Some(NotEntitled::NoPlan),
        "ended" => Some(NotEntitled::Ended),
        "no_live_sync" => Some(NotEntitled::SupportOnly),
        "retrieve_only" => Some(NotEntitled::RetrieveOnly),
        "" if err.http == 402 => Some(NotEntitled::NoPlan),
        _ => None,
    }
}

/// The cloud keeps this shop under another account: its registration was
/// refused with 409 `books_other_account` (`services/khaynjo-cloud/README.md`
/// § Error codes). Relinking the shop locally does not move it there.
pub fn other_account(err: &cloud_api::CloudError) -> bool {
    err.http == 409 && err.code == "books_other_account"
}

/// The shop's link was dropped because its cloud copy is another account's
/// (`msg_cloud_link_dropped`).
pub const MSG_LINK_DROPPED: &str = "This shop's cloud copy belongs to another Khaynjo account, so the shop was unlinked from {user}. Nothing in the shop was changed.";
/// What a sync round says when the cloud keeps the shop under another
/// account and the link stays (`msg_cloud_other_accounts_copy`).
pub const MSG_OTHER_ACCOUNTS_COPY: &str = "This shop's cloud copy belongs to another Khaynjo account, so nothing was backed up.";

/// The cloud refused this shop to the account `id_token` speaks for (409
/// `books_other_account`). Note the refusal beside the books, so that
/// account cannot link the shop again (`cloud_auth::ShopOwnership`), and
/// when the shop is linked to that very account — an older build relinked
/// a shop when another account signed in at its lock screen — drop the
/// link and its session: nothing more is sent or fetched under it, and the
/// account the cloud keeps the shop under can put the link back. The
/// shop's own data is never touched.
fn drop_link_the_cloud_refused(store: &Store, id_token: &str, report: &mut CatchUpReport) -> Result<(), String> {
    let Some((uid, email)) = crate::cloud_auth::token_identity(id_token) else {
        report.other_account = Some(MSG_OTHER_ACCOUNTS_COPY.into());
        return Ok(());
    };
    store.note_cloud_refusal(&uid)?;
    let linked = store.cloud_firebase_uid()?.unwrap_or_default();
    if linked.trim() != uid {
        report.other_account = Some(MSG_OTHER_ACCOUNTS_COPY.into());
        return Ok(());
    }
    let user = email
        .or(store.cloud_email()?)
        .or(store.cloud_username()?)
        .unwrap_or_else(|| uid.clone());
    crate::cloud_auth::clear_session(store.db_path());
    store.clear_cloud_account_meta()?;
    report.link_dropped = true;
    report.other_account = Some(MSG_LINK_DROPPED.replace("{user}", &user));
    Ok(())
}

/// End a round on a cloud refusal: "this shop has no live cloud" and "this
/// shop is another account's" are reports with nothing sent; anything else
/// is the error it was.
fn refused(
    store: &Store,
    mut report: CatchUpReport,
    err: cloud_api::CloudError,
) -> Result<CatchUpReport, String> {
    if other_account(&err) {
        // No line of its own: the loop says nothing new, it only asks again
        // later (`CatchUpReport::ask_again_later`).
        report.other_account = Some(err.into());
        report.freshness = Some(store.sync_freshness()?);
        return Ok(report);
    }
    match not_entitled(&err) {
        Some(why) => {
            report.not_entitled = Some(why);
            report.blocked_reason = Some(why.note().into());
            report.freshness = Some(store.sync_freshness()?);
            Ok(report)
        }
        None => Err(err.into()),
    }
}

/// Ensure cloud book + device row, then bilateral push/pull per orientation.
///
/// `allow_seed_empty_cloud`: owner confirmed seeding when cloud is empty.
/// `steal_lease`: take writer lease from another device (after UI warn).
pub fn bilateral_catch_up(
    store: &Store,
    id_token: &str,
    allow_seed_empty_cloud: bool,
    steal_lease: bool,
) -> Result<CatchUpReport, String> {
    store.ensure_sync_identity()?;
    let mut report = CatchUpReport::default();

    // History cleared with "Delete cloud too": the cloud copy goes first,
    // then sync starts again from nothing. Until it has gone nothing is
    // pulled — that would bring back the history just cleared.
    delete_cloud_copy_if_asked(store, id_token)?;

    // Pause blocks pull/apply. Duress pause must not tip off (no special copy).
    if store.cloud_sync_paused()? {
        report.freshness = Some(store.sync_freshness()?);
        if store.cloud_sync_pause_reason()? != "duress" {
            report.blocked_reason = Some(
                "Cloud sync paused after wipe. Use Backup → Restore from cloud or Start fresh."
                    .into(),
            );
        }
        return Ok(report);
    }

    // A setup copy is the agent's scratch: it never reaches any cloud.
    if store.is_setup_copy() {
        report.freshness = Some(store.sync_freshness()?);
        report.blocked_reason = Some(crate::store::setup::MSG_COPY_NO_CLOUD.into());
        return Ok(report);
    }

    let books_id = store.books_id()?;
    let device_id = store.device_id()?;
    let local = store.local_books_fingerprint()?;

    // Register lineage on the hub.
    // The shop's name goes along, so the account's list of shops is not a
    // list of bare ids.
    let name = store.org_name().unwrap_or_default();
    let name = Some(name.trim()).filter(|n| !n.is_empty());
    // Another account's shop is refused here, every round, until the owner
    // settles it: a state, asked again later (review 2026-12-06, item 47).
    let ensured = match cloud_api::sync_ensure_book(id_token, &books_id, name) {
        Ok(ensured) => ensured,
        Err(e) if other_account(&e) => {
            let mut report = refused(store, report, e)?;
            drop_link_the_cloud_refused(store, id_token, &mut report)?;
            return Ok(report);
        }
        Err(e) => return refused(store, report, e),
    };
    // The cloud keeps the shop under this account: no other account may
    // link it here (`cloud_auth::ShopOwnership`).
    if let Some((uid, email)) = crate::cloud_auth::token_identity(id_token) {
        store.note_cloud_owner(&uid, email.as_deref())?;
    }
    let books_id = ensured.books_id;
    cloud_api::sync_register_device(id_token, &books_id, &device_id, None)?;

    // The first gated call: an unpaid shop is refused here.
    let fp = match cloud_api::sync_fingerprint(id_token, &books_id) {
        Ok(fp) => fp,
        Err(e) => return refused(store, report, e),
    };
    let decision = orient(&local, &fp);
    // A first pull (a restore, a new till of the shop) fetches the cloud's
    // photos too, once its rows are in.
    if store.cloud_pull_cursor()? == 0 {
        store.set_photos_fetch_wanted(true)?;
    }

    match decision.action {
        OrientAction::RestoreFromCloud => {
            // First pull into books with no trading of their own: their
            // setup is a new shop's seed, replaced by the cloud's rows.
            if store.cloud_pull_cursor()? == 0 {
                store.forget_seed_for_restore()?;
            }
            // Pull only — never push empty over cloud.
            pull_and_apply(store, id_token, &books_id, &mut report)?;
            crate::cloud_photos::fetch_missing(store, id_token, &books_id, &mut report.photos)?;
        }
        OrientAction::SeedCloudNeedsConfirm if !allow_seed_empty_cloud => {
            report.blocked_reason = Some(
                "Cloud has no history for this shop yet. Confirm once to start backing up."
                    .into(),
            );
            report.freshness = Some(store.sync_freshness()?);
            return Ok(report);
        }
        OrientAction::SeedCloudNeedsConfirm
        | OrientAction::BilateralCatchUp
        | OrientAction::BilateralUnion => {
            let lease = match cloud_api::sync_acquire_lease(id_token, &books_id, &device_id, steal_lease) {
                Ok(lease) => lease,
                // The term is over but the cloud copy may still be fetched: a
                // till that has its books pulls, and sends nothing. (It used
                // to stop at this refusal and never pull.)
                Err(e) if not_entitled(&e) == Some(NotEntitled::RetrieveOnly) => {
                    report.not_entitled = Some(NotEntitled::RetrieveOnly);
                    report.blocked_reason = Some(NotEntitled::RetrieveOnly.note().into());
                    pull_and_apply(store, id_token, &books_id, &mut report)?;
                    report.freshness = Some(store.sync_freshness()?);
                    return Ok(report);
                }
                Err(e) => return refused(store, report, e),
            };
            if !lease.ok {
                // Fork / dual-writer guard: never auto-steal; never pick live.
                report.blocked_reason = Some(format!(
                    "Another device is writing ({}). This till will only pull — do not steal the lease without checking unsent work on that device.",
                    lease.holder_device_id
                ));
                // Still pull so this device can catch up read-only.
                pull_and_apply(store, id_token, &books_id, &mut report)?;
                report.freshness = Some(store.sync_freshness()?);
                return Ok(report);
            }
            push_outbox(store, id_token, &books_id, &device_id, &mut report)?;
            // Automatic history clearing: what went here goes from the cloud
            // copy too (retried next round when it fails).
            let _ = crate::cloud_controls::send_auto_clear(store, id_token, &books_id, &device_id);
            pull_and_apply(store, id_token, &books_id, &mut report)?;
            crate::cloud_photos::fetch_missing(store, id_token, &books_id, &mut report.photos)?;
            crate::cloud_photos::send_changes(store, id_token, &books_id, &device_id, &mut report.photos)?;
        }
    }

    report.freshness = Some(store.sync_freshness()?);
    Ok(report)
}

/// Batches one round may send: a shop's first upload of its rows (an older
/// shop's whole ledger) goes in a few rounds, not one batch every 20 s.
const PUSH_BATCHES_PER_ROUND: usize = 20;

pub(crate) fn push_outbox(
    store: &Store,
    id_token: &str,
    books_id: &str,
    device_id: &str,
    report: &mut CatchUpReport,
) -> Result<(), String> {
    for _ in 0..PUSH_BATCHES_PER_ROUND {
        let before = (report.pushed, report.push_duplicates);
        if !push_batch(store, id_token, books_id, device_id, report)? {
            break;
        }
        // A batch the cloud did not take whole stays waiting: try next round.
        if (report.pushed, report.push_duplicates) == before {
            break;
        }
    }
    Ok(())
}

/// One batch. `false`: nothing was waiting, or the batch stays pending.
fn push_batch(
    store: &Store,
    id_token: &str,
    books_id: &str,
    device_id: &str,
    report: &mut CatchUpReport,
) -> Result<bool, String> {
    let pending = store.list_pending_outbox(100)?;
    if pending.is_empty() {
        return Ok(false);
    }
    let mut events = Vec::with_capacity(pending.len());
    let mut ids = Vec::with_capacity(pending.len());
    for (id, branch_id, event_type, payload_json) in &pending {
        let payload: Value = serde_json::from_str(payload_json).unwrap_or(Value::Null);
        events.push(PushEventBody {
            event_id: id.clone(),
            branch_id: Some(branch_id.clone()),
            event_type: event_type.clone(),
            schema_ver: Some(1),
            hlc: Some(String::new()),
            payload,
        });
        ids.push(id.clone());
    }
    let result: PushResult =
        cloud_api::sync_push_events(id_token, books_id, device_id, &events)?;
    report.pushed += result.accepted;
    report.push_duplicates += result.duplicates;
    report.push_quarantined += result.quarantined;
    report.head_seq = result.head_seq;
    let held = settle_push(store, &ids, &result)?;
    report.push_held += held;
    let settled = result.accepted + result.duplicates + held == ids.len();
    Ok(settled)
}

/// Settle the outbox rows `ids` the cloud just answered for. Every row
/// stored (accepted, or a duplicate of what it holds): all are sent. Some
/// set aside (quarantined) and named in `quarantined_ids`: those are held on
/// the till ([`crate::store::OUTBOX_HELD`], kept in the books, never marked
/// backed up) and the rest are sent — so one change the cloud will not take
/// no longer stops every newer change from backing up. An answer that does
/// not account for each row (a cloud that does not name what it set aside)
/// leaves the whole batch pending, to be pushed again, as before.
/// Returns how many rows were held.
fn settle_push(store: &Store, ids: &[String], result: &PushResult) -> Result<usize, String> {
    let landed = result.accepted + result.duplicates;
    if result.quarantined == 0 {
        if landed == ids.len() {
            store.in_transaction(|| ids.iter().try_for_each(|id| store.mark_outbox_synced(id)))?;
        }
        return Ok(0);
    }
    let named: HashSet<&str> = result.quarantined_ids.iter().map(String::as_str).collect();
    let in_batch: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let accounted = landed + result.quarantined == ids.len()
        && named.len() == result.quarantined
        && result.quarantined_ids.len() == result.quarantined
        && named.is_subset(&in_batch);
    if !accounted {
        return Ok(0);
    }
    store.in_transaction(|| {
        for id in ids.iter().filter(|id| !named.contains(id.as_str())) {
            store.mark_outbox_synced(id)?;
        }
        store.hold_outbox_rows(&result.quarantined_ids)
    })
}

/// The line while the till holds changes the cloud set aside
/// (`msg_cloud_changes_held`).
pub fn changes_held_message(n: i64) -> String {
    format!("{n} change(s) could not be backed up: Khaynjo Cloud set them aside. They stay on this device; newer changes back up as usual.")
}

/// `GET /v1/sync/books/{id}/status`, the part the till shows.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ShopStatus {
    #[serde(default)]
    pub entitlement: Option<ShopEntitlement>,
    /// What the shop stores and was sent this year (cloud `usage`).
    #[serde(default)]
    pub usage: Option<ShopUsage>,
}

/// The cloud's metering of this shop: storage against the quota, and full
/// downloads of older history against the year's allowance.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ShopUsage {
    #[serde(default)]
    pub stored_bytes: i64,
    #[serde(default)]
    pub quota_bytes: i64,
    /// 0, 80 or 100.
    #[serde(default)]
    pub storage_level: i64,
    #[serde(default)]
    pub copies_slowed: bool,
}

/// The owner's notices about this shop's limits (`msg_cloud_storage_*`,
/// `msg_cloud_copies_slowed`): storage at 80% or full, and full downloads
/// slowed for the rest of the year. Nothing is refused either way.
pub fn usage_lines(usage: Option<&ShopUsage>) -> Vec<String> {
    let Some(u) = usage else { return Vec::new() };
    let gb = |b: i64| format!("{:.1}", b as f64 / (1u64 << 30) as f64);
    let mut lines = Vec::new();
    if u.storage_level >= 100 {
        lines.push(format!(
            "This shop's cloud storage is full ({} of {} GB). Backups go on; please buy more GB on Cloud shop.",
            gb(u.stored_bytes),
            gb(u.quota_bytes)
        ));
    } else if u.storage_level >= 80 {
        lines.push(format!(
            "This shop's cloud storage is almost full ({} of {} GB). Buy more GB on Cloud shop before it fills up.",
            gb(u.stored_bytes),
            gb(u.quota_bytes)
        ));
    }
    if u.copies_slowed {
        lines.push(
            "This year's full downloads of this shop from the cloud are used up: further full downloads are slower until the plan renews. Normal syncing is not affected."
                .to_string(),
        );
    }
    lines
}

/// What was bought for this shop (the cloud's `entitlement` object).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ShopEntitlement {
    #[serde(default)]
    pub includes_live_cloud: bool,
    /// `live`, `grace`, `retrieve_only` or `ended`.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default)]
    pub quota_gb: Option<i32>,
    #[serde(default)]
    pub speed_mbps: Option<f64>,
}

/// The line that says whether this shop's cloud is paid, and until when
/// (`msg_cloud_plan_*`). `None` when there is nothing to add: no live cloud
/// on the shop, its retrieve window or its end. The round's own refusal line
/// says those (`NotEntitled::note`).
pub fn plan_line(ent: Option<&ShopEntitlement>) -> Option<String> {
    let ent = ent.filter(|e| e.includes_live_cloud)?;
    // Quota only: speed is not sold since 2026-12-21 (older rows still
    // carry one; it is not shown).
    let plan = match ent.quota_gb {
        Some(gb) => format!("Live cloud · {gb} GB"),
        None => "Live cloud".to_string(),
    };
    let date = ent
        .ends_at
        .as_deref()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string());
    match (ent.state.as_str(), date) {
        ("live", Some(date)) => Some(format!("This shop's cloud plan: {plan}, paid until {date}.")),
        ("live", None) => Some(format!("This shop's cloud plan: {plan}.")),
        ("grace", Some(date)) => Some(format!(
            "This shop's cloud plan ended on {date}. It still backs up for a short time; renew it from Cloud shop."
        )),
        _ => None,
    }
}

/// The message while a "Delete cloud too" wipe waits for the cloud
/// (`msg_cloud_delete_pending`).
pub fn cloud_delete_pending_message(why: &str) -> String {
    format!("The cloud backup is not deleted yet ({why}). Cloud sync stays off until it is; Khaynjo keeps trying.")
}

/// After a "Delete cloud too" wipe (`store::CLOUD_DELETE_PENDING`): ask the
/// cloud to delete this shop's copy, and only once it has, turn sync back on
/// (`Store::finish_cloud_delete`). `Ok(true)`: deleted now. `Ok(false)`:
/// nothing was waiting. An error leaves sync off; the next round asks again
/// (deleting twice is harmless: the cloud keeps the shop, empties its copy).
pub fn delete_cloud_copy_if_asked(store: &Store, id_token: &str) -> Result<bool, String> {
    if !store.cloud_sync_paused()? || store.cloud_sync_pause_reason()? != crate::store::CLOUD_DELETE_PENDING {
        return Ok(false);
    }
    let books_id = store.books_id()?;
    cloud_api::sync_destroy_book(id_token, &books_id).map_err(|e| cloud_delete_pending_message(&e.message))?;
    store.finish_cloud_delete()
}

fn pull_and_apply(
    store: &Store,
    id_token: &str,
    books_id: &str,
    report: &mut CatchUpReport,
) -> Result<(), String> {
    let mut after = store.cloud_pull_cursor()?;
    loop {
        let page: PullResponse = cloud_api::sync_pull_events(id_token, books_id, after, 100)?;
        if page.events.is_empty() {
            report.head_seq = page.head_seq;
            break;
        }
        // A page is kept only while sync is still on: the owner may have
        // cleared the history (and paused sync) while it was on its way.
        let kept = store.in_transaction(|| {
            if store.cloud_sync_paused()? {
                return Ok(false);
            }
            for ev in &page.events {
                let payload = serde_json::to_string(&ev.payload).unwrap_or_else(|_| "{}".into());
                store.upsert_sync_inbox(crate::store::SyncInboxEvent {
                    event_id: &ev.event_id,
                    seq: ev.seq,
                    books_id,
                    device_id: &ev.device_id,
                    branch_id: &ev.branch_id,
                    event_type: &ev.event_type,
                    schema_ver: ev.schema_ver,
                    hlc: &ev.hlc,
                    payload_json: &payload,
                    received_at: &ev.received_at,
                })?;
                after = after.max(ev.seq);
                report.pulled += 1;
            }
            store.set_cloud_pull_cursor(after)?;
            Ok(true)
        })?;
        if !kept {
            return Ok(());
        }
        report.head_seq = page.head_seq;
        if !page.has_more {
            break;
        }
    }
    if store.cloud_sync_paused()? {
        return Ok(());
    }
    report.applied = store.apply_pending_sync_inbox(500)?;
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncStatusView {
    pub books_id: String,
    pub unsent: i64,
    pub unapplied: i64,
    pub pull_cursor: i64,
    /// Changes the cloud set aside, held on this till.
    #[serde(default)]
    pub held: i64,
    pub claim_up_to_date: bool,
    pub note: String,
}

impl SyncStatusView {
    pub fn from_store(store: &Store) -> Result<Self, String> {
        let f = store.sync_freshness()?;
        let claim = f.fully_caught_up;
        let note = if f.paused {
            if store.cloud_sync_pause_reason().unwrap_or_default() == "duress" {
                // Tip-off safe: look idle, not "wiped".
                "Ready.".into()
            } else {
                "Sync paused after wipe — Restore or Start fresh in Backup.".into()
            }
        } else if f.held_outbox > 0 {
            // Lasting, and never "Caught up": these changes are not backed up.
            changes_held_message(f.held_outbox)
        } else if claim {
            "Caught up with cloud.".into()
        } else if f.unsent_outbox > 0 && f.unapplied_inbox > 0 {
            format!(
                "{} unsent locally, {} waiting to apply from cloud.",
                f.unsent_outbox, f.unapplied_inbox
            )
        } else if f.unsent_outbox > 0 {
            if f.unsent_outbox == 1 {
                "1 change not yet backed up.".to_string()
            } else {
                format!("{} changes not yet backed up.", f.unsent_outbox)
            }
        } else if f.unapplied_inbox > 0 {
            if f.unapplied_inbox == 1 {
                "1 cloud change waiting to apply.".to_string()
            } else {
                format!("{} cloud changes waiting to apply.", f.unapplied_inbox)
            }
        } else {
            "Sync in progress…".into()
        };
        Ok(Self {
            books_id: f.books_id,
            unsent: f.unsent_outbox,
            unapplied: f.unapplied_inbox,
            pull_cursor: f.pull_cursor,
            held: f.held_outbox,
            claim_up_to_date: claim,
            note,
        })
    }
}

/// Owner-visible restore after Backup policy-1 pause (never from duress unlock chrome).
pub fn restore_from_cloud_after_pause(
    store: &Store,
    id_token: &str,
) -> Result<CatchUpReport, String> {
    store.clear_cloud_sync_pause_for_restore()?;
    bilateral_catch_up(store, id_token, true, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_api::CloudFingerprint;

    #[test]
    fn empty_local_never_seeds_over_cloud() {
        let local = LocalBooksFingerprint {
            books_id: "b".into(),
            device_id: "d".into(),
            sale_count: 0,
            product_count: 0,
            unsent_outbox: 0,
            has_data: false,
        };
        let cloud = CloudFingerprint {
            books_id: "b".into(),
            event_count: 12,
            head_seq: 12,
            head_event_id: Some("e".into()),
            has_data: true,
        };
        assert_eq!(orient(&local, &cloud).action, OrientAction::RestoreFromCloud);
    }

    #[test]
    fn both_sides_data_is_bilateral_union() {
        let local = LocalBooksFingerprint {
            books_id: "b".into(),
            device_id: "d".into(),
            sale_count: 3,
            product_count: 1,
            unsent_outbox: 1,
            has_data: true,
        };
        let cloud = CloudFingerprint {
            books_id: "b".into(),
            event_count: 5,
            head_seq: 5,
            head_event_id: None,
            has_data: true,
        };
        assert_eq!(orient(&local, &cloud).action, OrientAction::BilateralUnion);
    }

    #[test]
    fn local_data_empty_cloud_needs_confirm() {
        let local = LocalBooksFingerprint {
            books_id: "b".into(),
            device_id: "d".into(),
            sale_count: 1,
            product_count: 0,
            unsent_outbox: 0,
            has_data: true,
        };
        let cloud = CloudFingerprint {
            books_id: "b".into(),
            event_count: 0,
            head_seq: 0,
            head_event_id: None,
            has_data: false,
        };
        assert_eq!(
            orient(&local, &cloud).action,
            OrientAction::SeedCloudNeedsConfirm
        );
    }
}

#[cfg(test)]
mod not_entitled_tests {
    use super::*;
    use crate::cloud_api::cloud_error_from_status;

    /// The cloud names why it will not sync a shop; the app reads the code,
    /// not the sentence. "Not paid" is a state, never an error that stops
    /// the till or is retried every few seconds.
    #[test]
    fn the_clouds_refusal_codes_are_read() {
        let refusal = |http: u16, code: &str| {
            cloud_error_from_status(http, &format!(r#"{{"error":"some sentence","code":"{code}"}}"#))
        };
        assert_eq!(not_entitled(&refusal(402, "no_entitlement")), Some(NotEntitled::NoPlan));
        assert_eq!(not_entitled(&refusal(402, "ended")), Some(NotEntitled::Ended));
        assert_eq!(not_entitled(&refusal(403, "no_live_sync")), Some(NotEntitled::SupportOnly));
        assert_eq!(not_entitled(&refusal(402, "retrieve_only")), Some(NotEntitled::RetrieveOnly));
        // Other refusals stay errors.
        for (http, code) in [(403, "device_revoked"), (409, "books_other_account"), (404, "books_not_found"), (500, "internal")] {
            assert_eq!(not_entitled(&refusal(http, code)), None, "{code}");
        }
    }

    /// A server from before the codes answers plain text. Its 402 can only
    /// mean "no plan"; its 403 may also be a revoked device and is not guessed.
    #[test]
    fn an_older_server_without_codes_is_still_understood() {
        let plain = cloud_error_from_status(402, "shop has no live cloud entitlement");
        assert_eq!(plain.code, "");
        assert_eq!(plain.message, "Cloud HTTP 402");
        assert_eq!(not_entitled(&plain), Some(NotEntitled::NoPlan));
        assert_eq!(not_entitled(&cloud_error_from_status(403, "device revoked")), None);
    }

    /// A shop the cloud keeps under another account (review 2026-12-06,
    /// item 47) is a state like "not paid": the round ends with nothing sent
    /// and no line of its own, and the loop asks again in a quarter of an
    /// hour. It used to be an error, asked again every 20 seconds for good.
    #[test]
    fn a_shop_kept_under_another_account_is_asked_again_later() {
        let path = crate::test_dirs::run_root()
            .join(format!("khaynjo-other-account-{}.sqlite3", crate::domain::new_id()));
        let store = Store::open_path(&path).unwrap();
        let fresh = CatchUpReport::default;
        let refusal = |http: u16, code: &str| {
            cloud_error_from_status(http, &format!(r#"{{"error":"the cloud's sentence","code":"{code}"}}"#))
        };
        let report = refused(&store, fresh(), refusal(409, "books_other_account"))
            .expect("another account's shop is a state, not an error");
        assert_eq!(report.other_account.as_deref(), Some("the cloud's sentence"));
        assert_eq!(report.blocked_reason, None, "a line of its own on the status bar");
        assert_eq!((report.pushed, report.pulled, report.applied), (0, 0, 0));
        assert!(report.ask_again_later(), "asked again every round");
        // "Not paid" is asked again later too; nothing else is.
        assert!(refused(&store, fresh(), refusal(402, "no_entitlement")).unwrap().ask_again_later());
        assert!(!fresh().ask_again_later());
        for (http, code) in [(500, "internal"), (409, "lease_held"), (403, "device_revoked")] {
            assert!(refused(&store, fresh(), refusal(http, code)).is_err(), "{code}");
        }
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    /// 2026-12-22: an older build linked the first account's shop to a
    /// second account. The cloud refuses the second account (409); the round
    /// drops that wrong link and its session and notes the refusal, so the
    /// second account cannot link it again — and touches nothing else. A
    /// refusal for an account the shop is not linked to leaves the link.
    #[test]
    fn a_link_the_cloud_refuses_is_dropped_and_the_shop_kept() {
        let path = crate::test_dirs::run_root()
            .join(format!("khaynjo-wrong-link-{}.sqlite3", crate::domain::new_id()));
        let store = Store::open_path(&path).unwrap();
        let items = store.list_products(false).unwrap().len();
        let books_id = store.books_id().unwrap();
        store.save_cloud_account_meta("acc-2", "second", "second-uid", Some("second@example.test")).unwrap();
        let session = crate::cloud_auth::AuthSession {
            local_id: "second-uid".into(),
            email: Some("second@example.test".into()),
            display_name: None,
            id_token: "dev:second-uid:second@example.test".into(),
            refresh_token: "r".into(),
            expires_at: u64::MAX,
            origin: String::new(),
        };
        crate::cloud_auth::save_session(&path, &session).unwrap();

        // A refusal for some third account: the link stays.
        let mut report = CatchUpReport::default();
        drop_link_the_cloud_refused(&store, "dev:third-uid:third@example.test", &mut report).unwrap();
        assert!(!report.link_dropped);
        assert_eq!(report.other_account.as_deref(), Some(MSG_OTHER_ACCOUNTS_COPY));
        assert_eq!(store.cloud_firebase_uid().unwrap().as_deref(), Some("second-uid"));
        assert!(store.cloud_refused("third-uid").unwrap());

        // The refusal for the account it is linked to: link and session go.
        let mut report = CatchUpReport::default();
        drop_link_the_cloud_refused(&store, &session.id_token, &mut report).unwrap();
        assert!(report.link_dropped);
        assert_eq!(
            report.other_account.as_deref(),
            Some(MSG_LINK_DROPPED.replace("{user}", "second@example.test").as_str())
        );
        assert_eq!(store.cloud_firebase_uid().unwrap(), None, "the wrong link stayed");
        assert!(crate::cloud_auth::load_session(&path).is_none(), "the wrong session stayed");
        assert!(store.cloud_refused("second-uid").unwrap());
        // Nothing of the shop changed.
        assert_eq!(store.books_id().unwrap(), books_id);
        assert_eq!(store.list_products(false).unwrap().len(), items);

        // The cloud takes the shop from its own account: that account is
        // noted as the owner, and a refusal of it would be forgotten.
        store.note_cloud_refusal("first-uid").unwrap();
        store.note_cloud_owner("first-uid", Some("first@example.test")).unwrap();
        assert_eq!(store.cloud_owner().unwrap(), Some(("first-uid".into(), Some("first@example.test".into()))));
        assert!(!store.cloud_refused("first-uid").unwrap());
        assert!(store.cloud_refused("second-uid").unwrap(), "the second account's refusal was forgotten");
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_json_refusal_keeps_the_servers_sentence_and_code() {
        let e = cloud_error_from_status(409, r#"{"error":"books_id owned by another account","code":"books_other_account"}"#);
        assert_eq!((e.http, e.code.as_str()), (409, "books_other_account"));
        assert_eq!(String::from(e), "books_id owned by another account");
        // An older JSON body without a code still gives its sentence.
        let e = cloud_error_from_status(400, r#"{"error":"invalid books_id"}"#);
        assert_eq!((e.code.as_str(), e.message.as_str()), ("", "invalid books_id"));
    }

    #[test]
    fn the_shop_link_names_the_shop() {
        use crate::cloud_auth::shop_url_for_books;
        // This build's shop page: production, or the local site.
        let shop = crate::endpoints::shop_url();
        assert!(shop.ends_with("/shop"), "{shop}");
        assert_eq!(
            shop_url_for_books(" 3f2c9a10-1111-4222-8333-abcdefabcdef "),
            format!("{shop}?books=3f2c9a10-1111-4222-8333-abcdefabcdef")
        );
        assert_eq!(shop_url_for_books(""), shop);
        // Nothing but an id's own letters reaches the link.
        assert_eq!(shop_url_for_books("abc&x=1#frag"), format!("{shop}?books=abc1fa"));
    }
}

/// One change the cloud will not take (it quarantines it) used to keep the
/// whole batch pending: every round pushed the same 100 oldest changes
/// again, and nothing newer was ever backed up (W22).
#[cfg(test)]
mod held_change_tests {
    use super::*;
    use crate::domain::{Cart, Money, PayMethod, Product};

    struct Books {
        store: Store,
        path: std::path::PathBuf,
        sale_id: String,
    }

    impl Drop for Books {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// Books with one sale (its `sale.finalize`) and two more changes waiting.
    fn books() -> Books {
        let path = crate::test_dirs::run_root()
            .join(format!("khaynjo-held-{}.sqlite3", crate::domain::new_id()));
        let store = Store::open_path(&path).unwrap();
        // The new shop's own setup rows went up already: only these changes wait.
        for (id, ..) in store.list_pending_outbox(10_000).unwrap() {
            store.mark_outbox_synced(&id).unwrap();
        }
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&Product::new_basic("idli", "Idli", Money::from_rupees(40))).unwrap();
        let idli = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&idli);
        let sale = store.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        store.enqueue_outbox("day.note", r#"{"n":1}"#).unwrap();
        store.enqueue_outbox("day.note", r#"{"n":2}"#).unwrap();
        Books { store, path, sale_id: sale.id }
    }

    fn pending(store: &Store) -> Vec<String> {
        store.list_pending_outbox(100).unwrap().into_iter().map(|(id, ..)| id).collect()
    }

    fn sale_finalize(store: &Store) -> String {
        store
            .list_pending_outbox(100)
            .unwrap()
            .into_iter()
            .find(|(_, _, ty, _)| ty == "sale.finalize")
            .map(|(id, ..)| id)
            .expect("the sale's change waits")
    }

    fn answer(accepted: usize, duplicates: usize, held: &[&str]) -> PushResult {
        PushResult {
            accepted,
            duplicates,
            quarantined: held.len(),
            quarantined_ids: held.iter().map(|s| s.to_string()).collect(),
            head_seq: 7,
        }
    }

    #[test]
    fn a_change_the_cloud_sets_aside_is_held_and_newer_changes_back_up() {
        let b = books();
        let store = &b.store;
        let batch = pending(store);
        assert!(batch.len() >= 3, "{batch:?}");
        let sale = sale_finalize(store);

        // The cloud set the sale's change aside and stored the rest.
        let held = settle_push(store, &batch, &answer(batch.len() - 1, 0, &[&sale])).unwrap();
        assert_eq!(held, 1);
        assert!(pending(store).is_empty(), "the batch would be pushed again: {:?}", pending(store));
        assert_eq!(store.held_outbox_count().unwrap(), 1);
        // Held, not backed up: the sale has no cloud time, and the till
        // does not say it is caught up.
        let sale_row = store.get_sale(&b.sale_id).unwrap().unwrap();
        assert!(sale_row.server_at.is_empty(), "a held sale reads as backed up: {}", sale_row.server_at);
        let view = SyncStatusView::from_store(store).unwrap();
        assert!(!view.claim_up_to_date);
        assert_eq!((view.unsent, view.held), (0, 1));
        assert_eq!(view.note, changes_held_message(1));

        // A newer change is the only one the next round sends.
        let newer = store.enqueue_outbox("day.note", r#"{"n":3}"#).unwrap();
        assert_eq!(pending(store), vec![newer.clone()]);
        assert_eq!(settle_push(store, &[newer], &answer(1, 0, &[])).unwrap(), 0);
        assert!(pending(store).is_empty());
        // Still held, and still said.
        assert_eq!(store.held_outbox_count().unwrap(), 1);
        assert_eq!(SyncStatusView::from_store(store).unwrap().note, changes_held_message(1));
        // Holding again changes nothing; a change already sent is not held.
        assert_eq!(store.hold_outbox_rows(&[sale.clone(), batch[0].clone()]).unwrap(), 0);
        assert_eq!(store.held_outbox_count().unwrap(), 1);
    }

    #[test]
    fn an_answer_that_does_not_name_each_set_aside_change_keeps_the_batch() {
        let b = books();
        let store = &b.store;
        let batch = pending(store);
        let n = batch.len();
        let sale = sale_finalize(store);
        let stranger = crate::domain::new_id();
        let refusals = [
            // A cloud from before `quarantined_ids` names none.
            PushResult { quarantined_ids: Vec::new(), ..answer(n - 1, 0, &[&sale]) },
            // It names a change this batch did not send.
            answer(n - 1, 0, &[&stranger]),
            // Its counts leave a change unaccounted for.
            answer(n - 2, 0, &[&sale]),
            // It names one change twice.
            answer(n - 2, 0, &[&sale, &sale]),
            // It names fewer changes than it counts.
            PushResult { quarantined: 2, ..answer(n - 2, 0, &[&sale]) },
            // Nothing set aside, but not every change stored.
            answer(n - 1, 0, &[]),
        ];
        for result in refusals {
            assert_eq!(settle_push(store, &batch, &result).unwrap(), 0, "{result:?}");
            assert_eq!(pending(store), batch, "{result:?}");
            assert_eq!(store.held_outbox_count().unwrap(), 0, "{result:?}");
        }
        // Every change stored (some already there): all sent, caught up.
        assert_eq!(settle_push(store, &batch, &answer(n - 1, 1, &[])).unwrap(), 0);
        assert!(pending(store).is_empty());
        let view = SyncStatusView::from_store(store).unwrap();
        assert!(view.claim_up_to_date, "{view:?}");
        assert_eq!(view.note, "Caught up with cloud.");
        let sale_row = store.get_sale(&b.sale_id).unwrap().unwrap();
        assert!(!sale_row.server_at.is_empty(), "a sent sale gets its cloud time");
    }

    /// The line reads in the person's language and is a warning that stays
    /// (red), not a passing note.
    #[test]
    fn the_held_line_reads_in_the_persons_language() {
        let msg = changes_held_message(3);
        let shown = crate::locale::shown_message("hi", &msg);
        assert_eq!(shown.english, msg);
        assert_eq!(shown.text, crate::locale::t("hi", "msg_cloud_changes_held").replace("{n}", "3"));
        assert_ne!(shown.text, msg, "left in English");
        assert_eq!(crate::snack::classify(&shown.english), crate::snack::SnackKind::Error);
    }
}

/// The app's sync round against a real (local) cloud API — the two ends
/// talking over HTTP, not each against its own idea of the other.
///
/// Needs an isolated API on this machine (`docs/MULTI_SERVER_MESSAGING_WAVE.md`
/// § How to continue: throwaway Postgres, debug build, mock billing,
/// `DEV_AUTH_BYPASS=1`) and its address in `KHAYNJO_CLOUD_API_BASE`, for
/// example `KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:18180 cargo test -p
/// kumkaj-khaynjo --lib -- --ignored against_a_local_cloud`. It refuses any
/// address that is not on this machine, and runs only when the address is
/// given: a development build's own default is the dev stack's API, whose
/// database is the owner's dev database — never this test's.
#[cfg(test)]
mod local_cloud_tests {
    use super::*;
    use crate::domain::{Money, Product};

    fn local_api() -> String {
        let given = std::env::var(crate::endpoints::CLOUD_API_BASE_ENV).unwrap_or_default();
        let base = cloud_api::api_base();
        assert!(
            !given.trim().is_empty()
                && (base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:")),
            "set KHAYNJO_CLOUD_API_BASE to an isolated API on this machine (got {base})"
        );
        base
    }

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    fn on_hand(store: &Store, name: &str) -> Option<i64> {
        store
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|p| p.name == name)
            .map(|p| p.stock_qty)
    }

    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn the_sync_round_against_a_local_cloud() {
        local_api();
        let n = nanos();
        // A dev token (the API runs with DEV_AUTH_BYPASS=1): one new account.
        let token = format!("dev:app-{n}:app-{n}@example.test");
        let path = crate::test_dirs::run_root().join(format!("khaynjo-cloud-round-{n}.sqlite3"));
        let store = Store::open_path(&path).unwrap();
        let mut tea = Product::new_basic(format!("tea-{n}"), "Tea", Money::from_rupees(10));
        tea.stock_qty = 10;
        store.upsert_product(&tea).unwrap();
        let books_id = store.books_id().unwrap();

        // 1. Not paid: a state, not an error — and nothing leaves the till.
        let unpaid = bilateral_catch_up(&store, &token, true, false).expect("an unpaid shop is not an error");
        assert_eq!(unpaid.not_entitled, Some(NotEntitled::NoPlan));
        assert_eq!(unpaid.pushed, 0);
        assert!(store.sync_freshness().unwrap().unsent_outbox > 0);

        // 2. The shop is known to the cloud now, so it can be bought for:
        //    the checkout names it.
        let checkout = cloud_api::start_checkout_configure(
            &token,
            "live_cloud",
            "mock",
            Some(10),
            Some(2.5),
            Some(&books_id),
        )
        .expect("a checkout for this shop");
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).expect("mock payment");

        // 3. Paid: the round sends what waited and is caught up.
        let paid = bilateral_catch_up(&store, &token, true, false).expect("a paid shop syncs");
        assert_eq!(paid.not_entitled, None);
        assert!(paid.pushed >= 1, "nothing was sent: {paid:?}");
        assert_eq!(store.sync_freshness().unwrap().unsent_outbox, 0);

        // 4. Rename the item, then two are sold. The next rounds push the
        //    rename and pull it back: the count on hand must stay 8.
        let mut renamed = store.list_products(false).unwrap().remove(0);
        renamed.name = "Masala tea".into();
        store.upsert_product(&renamed).unwrap();
        store.set_stock_for_tests(&renamed.id, 8);
        for _ in 0..2 {
            bilateral_catch_up(&store, &token, true, false).expect("a later round");
        }
        assert_eq!(on_hand(&store, "Masala tea"), Some(8), "the echo of the rename reset the stock");
        assert_eq!(store.sync_freshness().unwrap().unapplied_inbox, 0);

        // 5. Another account cannot use this shop's id.
        let stranger = format!("dev:stranger-{n}:stranger-{n}@example.test");
        let err = cloud_api::sync_ensure_book(&stranger, &books_id, None).expect_err("another account took the shop");
        assert_eq!(err.http, 409);
        let _ = std::fs::remove_file(path);
    }

    /// A change the cloud will not store (here one with no event type) is
    /// set aside by the cloud and held by the till; everything else in the
    /// batch, and every newer change, still backs up (W22). Before, the
    /// batch stayed pending and was pushed again every round, for good.
    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn a_change_the_cloud_will_not_take_does_not_stop_backup() {
        local_api();
        let n = nanos();
        let token = format!("dev:held-{n}:held-{n}@example.test");
        let path = crate::test_dirs::run_root().join(format!("khaynjo-cloud-held-{n}.sqlite3"));
        let store = Store::open_path(&path).unwrap();
        store
            .upsert_product(&Product::new_basic(format!("vada-{n}"), "Vada", Money::from_rupees(30)))
            .unwrap();
        let books_id = store.books_id().unwrap();
        bilateral_catch_up(&store, &token, true, false).expect("the shop is known to the cloud");
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
                .expect("a checkout for this shop");
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).expect("mock payment");

        let bad = store.enqueue_outbox("", "{}").unwrap();
        let waiting: Vec<String> = store.list_pending_outbox(10_000).unwrap().into_iter().map(|(id, ..)| id).collect();
        assert!(waiting.len() >= 2 && waiting.contains(&bad), "{waiting:?}");
        let round = bilateral_catch_up(&store, &token, true, false).expect("a paid shop syncs");
        assert_eq!((round.push_quarantined, round.push_held), (1, 1), "{round:?}");
        assert_eq!(round.pushed + round.push_duplicates, waiting.len() - 1, "{round:?}");
        let f = store.sync_freshness().unwrap();
        assert_eq!((f.unsent_outbox, f.held_outbox), (0, 1), "the batch is still pending");
        assert!(!f.fully_caught_up, "a held change reads as backed up");

        // A newer change backs up on the next round; the held one is not sent again.
        let mut renamed = store.list_products(false).unwrap().remove(0);
        renamed.name = "Medu vada".into();
        store.upsert_product(&renamed).unwrap();
        let newer: Vec<String> = store.list_pending_outbox(100).unwrap().into_iter().map(|(id, ..)| id).collect();
        assert!(!newer.is_empty() && !newer.contains(&bad));
        let next = bilateral_catch_up(&store, &token, true, false).expect("the next round");
        assert_eq!((next.push_quarantined, next.push_held), (0, 0), "{next:?}");
        assert_eq!(next.pushed, newer.len(), "{next:?}");
        assert_eq!(store.sync_freshness().unwrap().held_outbox, 1);

        // The cloud's diary has every change but the held one.
        let diary: Vec<String> = cloud_api::sync_pull_events(&token, &books_id, 0, 500)
            .expect("the owner reads the diary")
            .events
            .into_iter()
            .map(|e| e.event_id)
            .collect();
        for id in waiting.iter().chain(&newer).filter(|id| **id != bad) {
            assert!(diary.contains(id), "{id} is not backed up");
        }
        assert!(!diary.contains(&bad));
        let _ = std::fs::remove_file(path);
    }

    /// Clear history with "Delete cloud too": the history must not come back
    /// from the cloud. It did: sync went on before the cloud copy was
    /// deleted, and a failed delete left it on for good.
    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn history_cleared_with_its_cloud_copy_stays_cleared() {
        use crate::domain::{Cart, PayMethod};
        use crate::store::CloudWipePolicy;
        local_api();
        let n = nanos();
        let token = format!("dev:wipe-{n}:wipe-{n}@example.test");
        let path = crate::test_dirs::run_root().join(format!("khaynjo-cloud-wipe-{n}.sqlite3"));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .upsert_product(&Product::new_basic(format!("idli-{n}"), "Idli", Money::from_rupees(40)))
            .unwrap();
        let idli = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&idli);
        store.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        let books_id = store.books_id().unwrap();
        bilateral_catch_up(&store, &token, true, false).expect("the shop is known to the cloud");
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
                .expect("a checkout for this shop");
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).expect("mock payment");
        bilateral_catch_up(&store, &token, true, false).expect("the sale goes up");
        let sales_in_cloud = |token: &str| {
            cloud_api::sync_pull_events(token, &books_id, 0, 100)
                .expect("the owner reads the diary")
                .events
                .iter()
                .filter(|e| e.event_type.starts_with("sale."))
                .count()
        };
        assert_eq!(sales_in_cloud(&token), 1);

        store.set_cloud_wipe_policy(CloudWipePolicy::DeleteCloud).unwrap();
        store.apply_intentional_trading_wipe(Some("DELETE CLOUD")).unwrap();
        assert_eq!(store.today_totals().unwrap().sale_count, 0);

        // The delete fails (here: a sign-in the cloud will not take for
        // this shop). Nothing is pulled, sync stays off, the owner is told.
        let stranger = format!("dev:other-{n}:other-{n}@example.test");
        let err = bilateral_catch_up(&store, &stranger, true, false).expect_err("the cloud copy was not deleted");
        assert!(err.starts_with("The cloud backup is not deleted yet ("), "{err}");
        assert!(store.cloud_sync_paused().unwrap());
        assert_eq!(store.today_totals().unwrap().sale_count, 0, "the cleared sale came back");
        assert_eq!(sales_in_cloud(&token), 1);

        // The next round deletes it, then syncs from nothing.
        let round = bilateral_catch_up(&store, &token, true, false).expect("deleted, then synced");
        assert!(!store.cloud_sync_paused().unwrap());
        // Only the shop's setup goes up again (its rows); no sale comes back.
        assert_eq!(sales_in_cloud(&token), 0, "{round:?}");
        bilateral_catch_up(&store, &token, true, false).expect("a later round");
        assert_eq!(store.today_totals().unwrap().sale_count, 0, "the cleared sale came back");
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod plan_line_tests {
    use super::*;

    /// The owner reads when storage is almost full or full, and when full
    /// downloads are slowed, in their language.
    #[test]
    fn the_usage_lines_warn_and_read_in_the_persons_language() {
        let gb = 1i64 << 30;
        let u = |level: i64, stored: i64, slowed: bool| ShopUsage {
            stored_bytes: stored,
            quota_bytes: 10 * gb,
            storage_level: level,
            copies_slowed: slowed,
        };
        assert!(usage_lines(None).is_empty());
        assert!(usage_lines(Some(&u(0, gb, false))).is_empty());
        let near = usage_lines(Some(&u(80, 8 * gb + gb / 2, false)));
        assert_eq!(
            near,
            ["This shop's cloud storage is almost full (8.5 of 10.0 GB). Buy more GB on Cloud shop before it fills up."]
        );
        let full = usage_lines(Some(&u(100, 11 * gb, true)));
        assert_eq!(full.len(), 2);
        assert!(full[0].starts_with("This shop's cloud storage is full (11.0 of 10.0 GB)."));
        for (line, key) in [
            (&near[0], "msg_cloud_storage_near"),
            (&full[0], "msg_cloud_storage_full"),
            (&full[1], "msg_cloud_copies_slowed"),
        ] {
            let shown = crate::locale::shown_message("hi", line);
            assert_ne!(&shown.text, line, "{key} not read in Hindi");
            let hi = crate::locale::t("hi", key);
            let stem: String = hi.split('{').next().unwrap().to_string();
            assert!(shown.text.starts_with(&stem), "{key}: {} vs {hi}", shown.text);
        }
        // The status the cloud sends parses.
        let status: ShopStatus = serde_json::from_str(
            r#"{"entitlement":null,"usage":{"stored_bytes":5,"quota_bytes":10737418240,"storage_level":0,"copy_bytes":0,"copy_allowance_bytes":1,"copy_level":0,"copies_slowed":false,"period_started_at":null}}"#,
        )
        .unwrap();
        assert_eq!(status.usage.unwrap().stored_bytes, 5);
    }

    fn ent(state: &str, ends_at: Option<&str>) -> ShopEntitlement {
        ShopEntitlement {
            includes_live_cloud: true,
            state: state.into(),
            ends_at: ends_at.map(str::to_string),
            quota_gb: Some(20),
            speed_mbps: Some(2.5),
        }
    }

    /// W6: the till says whether its shop is paid, until when, and reads it
    /// in the person's language.
    #[test]
    fn the_plan_line_says_whether_this_shop_is_paid_and_until_when() {
        let noon = "2027-03-01T12:00:00Z";
        let day = chrono::DateTime::parse_from_rfc3339(noon)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d")
            .to_string();
        assert_eq!(
            plan_line(Some(&ent("live", Some(noon)))).unwrap(),
            format!("This shop's cloud plan: Live cloud · 20 GB, paid until {day}.")
        );
        assert_eq!(
            plan_line(Some(&ent("live", None))).unwrap(),
            "This shop's cloud plan: Live cloud · 20 GB."
        );
        assert!(plan_line(Some(&ent("grace", Some(noon)))).unwrap().starts_with(&format!(
            "This shop's cloud plan ended on {day}. It still backs up"
        )));
        for quiet in ["retrieve_only", "ended"] {
            assert_eq!(plan_line(Some(&ent(quiet, Some(noon)))), None, "{quiet}: the round's refusal says it");
        }
        assert_eq!(plan_line(None), None, "nothing bought");
        let support = ShopEntitlement { includes_live_cloud: false, ..ent("live", Some(noon)) };
        assert_eq!(plan_line(Some(&support)), None, "no live cloud on it");
        let no_size = ShopEntitlement { quota_gb: None, ..ent("live", None) };
        assert_eq!(plan_line(Some(&no_size)).unwrap(), "This shop's cloud plan: Live cloud.");

        // In Hindi, the plan inside the line too.
        let line = plan_line(Some(&ent("live", Some(noon)))).unwrap();
        let shown = crate::locale::shown_message("hi", &line);
        let plan_hi = crate::locale::t("hi", "msg_cloud_plan_live_size")
            .replace("{gb}", "20");
        assert_eq!(
            shown.text,
            crate::locale::t("hi", "msg_cloud_plan_paid_until")
                .replace("{plan}", &plan_hi)
                .replace("{date}", &day)
        );
    }

    /// The lines a sync round leaves in Settings read in the person's
    /// language, not English (L6).
    #[test]
    fn the_sync_lines_read_in_the_persons_language() {
        for english in [
            NotEntitled::NoPlan.note().to_string(),
            NotEntitled::Ended.note().to_string(),
            NotEntitled::SupportOnly.note().to_string(),
            NotEntitled::RetrieveOnly.note().to_string(),
            "Caught up with cloud.".to_string(),
            "Sync in progress…".to_string(),
            "Sync paused after wipe — Restore or Start fresh in Backup.".to_string(),
            "3 changes not yet backed up.".to_string(),
            "4 cloud changes waiting to apply.".to_string(),
            "3 unsent locally, 4 waiting to apply from cloud.".to_string(),
            "Cloud sync: sent 3 · received 4 · Caught up with cloud.".to_string(),
        ] {
            let shown = crate::locale::shown_message("hi", &english);
            assert_ne!(shown.text, english, "still English in Hindi: {english}");
        }
    }
}
