//! Bring a shop back from Khaynjo Cloud onto an install that does not have
//! it: the app was uninstalled and installed again, or the shop moves to a
//! new device.
//!
//! The cloud keeps each shop by its id (`books_id`), and a fresh install
//! makes a new shop with a new id, so on its own it never meets the old
//! shop's history. Here the owner signs in before any shop exists, sees the
//! account's shops in the cloud ([`cloud_api::sync_list_books`]) and picks
//! one. A new, empty books file takes that shop's id
//! ([`Store::adopt_cloud_books_id`]) and the usual sync round restores it:
//! an empty till and a cloud with history orient to "restore, never upload
//! the empty side" (`cloud_sync::orient`, `docs/KHAYNJO_SYNC_SPEC.md`
//! § Orientation matrix). The paid year stays with the shop id, so it comes
//! back with the shop.
//!
//! Every way this can end is said in words (the `MSG_*` sentences, each a
//! `msg_cloud_restore_*` key in every pack). A download that does not finish
//! leaves nothing behind: the half-made shop is removed, the cloud copy is
//! untouched, and the owner can try again.

use std::collections::HashSet;
use std::path::Path;

use crate::cloud_api::{self, CloudShop, MeResponse};
use crate::cloud_auth::{self, AuthSession};
use crate::cloud_sync::{self, NotEntitled};
use crate::local_servers::{self, LocalServerInfo};
use crate::store::Store;

/// The account has no shop in the cloud (`msg_cloud_restore_no_shops`).
pub const MSG_NO_SHOPS: &str = "This Khaynjo account has no shops in the cloud. Sign in with the account the shop was linked to.";
/// The picked shop is already on this install (`msg_cloud_restore_already_here`).
pub const MSG_ALREADY_HERE: &str = "This shop is already on this device. Open it from the list of shops.";
/// Nothing was ever bought for the shop (`msg_cloud_restore_no_plan`).
pub const MSG_NO_PLAN: &str = "This shop has no cloud plan, so the cloud keeps none of its data. Create a new shop instead.";
/// The paid term and the months after it are over (`msg_cloud_restore_ended`).
pub const MSG_ENDED: &str = "This shop's cloud plan has ended, so its data can no longer be downloaded. Renew it in Cloud shop, then try again.";
/// The shop's plan is support only (`msg_cloud_restore_support_only`).
pub const MSG_SUPPORT_ONLY: &str = "This shop's plan is support only, so the cloud keeps none of its data.";
/// The download stopped part-way (`msg_cloud_restore_failed`).
pub const MSG_FAILED: &str = "The download stopped before it finished ({why}). Nothing was kept on this device and the shop's data is safe in the cloud. Try again.";
/// Restored (`msg_cloud_restore_done`).
pub const MSG_DONE: &str = "The shop is back from Khaynjo Cloud: {n} change(s) downloaded. Enter your Owner PIN, or choose a new one, to open it.";
/// Restored while another device still writes to the shop
/// (`msg_cloud_restore_other_device`).
pub const MSG_OTHER_DEVICE: &str = "This shop is still open on another device. Until that device stops, this one only receives its changes.";
/// While the shop's history downloads (`msg_cloud_restore_downloading`).
pub const MSG_DOWNLOADING: &str = "Downloading the shop from Khaynjo Cloud…";
/// A books file that already holds a shop takes no other shop's id
/// (`msg_cloud_restore_has_books`).
pub const MSG_HAS_BOOKS: &str = "This shop already has its own books here, so another shop cannot be restored into it.";

/// Where a shop in the account's list stands for a restore here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopState {
    /// Paid; `ends_at` says until when.
    Live,
    /// Live with no end (a custom, open-ended row).
    LiveOpenEnded,
    /// The term ended; it still syncs for a short time.
    Grace,
    /// The term ended; its data can still be downloaded, nothing new is kept.
    RetrieveOnly,
    Ended,
    NoPlan,
    SupportOnly,
    /// A shop on this install already has this id.
    OnThisDevice,
}

impl ShopState {
    /// May this shop be brought back here now?
    pub fn restorable(self) -> bool {
        matches!(self, Self::Live | Self::LiveOpenEnded | Self::Grace | Self::RetrieveOnly)
    }

    /// Why it may not: the sentence the till says (English; translated on
    /// its way to the screen like every `msg_*`).
    pub fn refusal(self) -> Option<&'static str> {
        match self {
            Self::Ended => Some(MSG_ENDED),
            Self::NoPlan => Some(MSG_NO_PLAN),
            Self::SupportOnly => Some(MSG_SUPPORT_ONLY),
            Self::OnThisDevice => Some(MSG_ALREADY_HERE),
            _ => None,
        }
    }

    /// The pack key of the few words a list row says about it.
    pub fn row_key(self) -> &'static str {
        match self {
            Self::Live => "cloud_shop_paid_until",
            Self::LiveOpenEnded => "cloud_shop_live",
            Self::Grace | Self::RetrieveOnly => "cloud_shop_ended_ok",
            Self::Ended | Self::NoPlan | Self::SupportOnly => "cloud_shop_cannot",
            Self::OnThisDevice => "cloud_shop_on_device",
        }
    }
}

/// The shop ids of every shop on this install.
pub fn books_ids_on_install(base: &Path) -> HashSet<String> {
    local_servers::list_local_servers(base)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| {
            let path = local_servers::server_db_path(base, &row.id);
            if !path.is_file() {
                return None;
            }
            Store::open_path(&path).ok()?.books_id().ok()
        })
        .collect()
}

/// Where `shop` stands, from the cloud's own entitlement words
/// (`entitlement::term_state` on the cloud) and this install's shops.
pub fn shop_state(shop: &CloudShop, on_this_device: &HashSet<String>) -> ShopState {
    if on_this_device.contains(shop.books_id.trim()) {
        return ShopState::OnThisDevice;
    }
    let Some(ent) = shop.entitlement.as_ref() else {
        return ShopState::NoPlan;
    };
    if !ent.includes_live_cloud {
        return ShopState::SupportOnly;
    }
    match ent.state.as_str() {
        "live" if ent.ends_at.is_none() => ShopState::LiveOpenEnded,
        "live" => ShopState::Live,
        "grace" => ShopState::Grace,
        "retrieve_only" => ShopState::RetrieveOnly,
        _ => ShopState::Ended,
    }
}

/// The first eight characters of a shop id: what the website, the cart and
/// the lock screen show to tell shops apart.
pub fn short_id(books_id: &str) -> String {
    books_id.trim().chars().take(8).collect()
}

/// One row of the list: the shop's own name (as typed, never translated),
/// its short id, and where it stands. `t` reads a pack key in the person's
/// language.
pub fn shop_row_line(shop: &CloudShop, state: ShopState, t: impl Fn(&str) -> String) -> String {
    let id = short_id(&shop.books_id);
    let name = shop
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| t("cloud_shop_unnamed").replace("{id}", &id));
    let date = shop
        .entitlement
        .as_ref()
        .and_then(|e| e.ends_at.as_deref())
        .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
        .map(|at| at.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let said = t(state.row_key()).replace("{date}", &date);
    format!("{name} · {id} · {said}")
}

/// What a finished restore brought.
pub struct Restored {
    pub info: LocalServerInfo,
    pub store: Store,
    /// Changes downloaded from the cloud.
    pub downloaded: usize,
    /// The line the owner reads (`MSG_DONE`).
    pub status: String,
    /// Said after it, each read on its own: another device still writes the
    /// shop (`MSG_OTHER_DEVICE`), or its plan is retrieve-only.
    pub note: Option<&'static str>,
}

impl std::fmt::Debug for Restored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Restored")
            .field("server", &self.info.id)
            .field("downloaded", &self.downloaded)
            .field("status", &self.status)
            .field("note", &self.note)
            .finish()
    }
}

/// Make a new shop on this install from `shop` in the cloud: its id, its
/// history and (through the id) its paid year. `session` is the owner's
/// sign-in; it is kept with the shop so sync goes on after the restore.
/// `me` is the account it belongs to (`/v1/me`). `cancelled` is asked
/// between steps; a cancelled or failed restore leaves no shop behind.
pub fn restore_cloud_shop(
    base: &Path,
    session: &AuthSession,
    me: &MeResponse,
    shop: &CloudShop,
    cancelled: &dyn Fn() -> bool,
) -> Result<Restored, String> {
    let state = shop_state(shop, &books_ids_on_install(base));
    if let Some(why) = state.refusal() {
        return Err(why.into());
    }
    let name = shop.display_name.as_deref().unwrap_or("").trim().to_string();
    let (info, store) = local_servers::create_local_server(base, &name)?;
    match fill_from_cloud(&store, session, me, shop, cancelled) {
        Ok((downloaded, status, note)) => Ok(Restored {
            info,
            store,
            downloaded,
            status,
            note,
        }),
        Err(e) => {
            // Nothing half-made stays: a shop with part of its history would
            // look restored, and a retry would find its id already here.
            drop(store);
            let _ = local_servers::delete_local_server(base, &info.id);
            Err(e)
        }
    }
}

/// The restore proper, into the empty books just made.
fn fill_from_cloud(
    store: &Store,
    session: &AuthSession,
    me: &MeResponse,
    shop: &CloudShop,
    cancelled: &dyn Fn() -> bool,
) -> Result<(usize, String, Option<&'static str>), String> {
    let stop = || -> Result<(), String> {
        if cancelled() {
            Err("Cancelled".into())
        } else {
            Ok(())
        }
    };
    store.adopt_cloud_books_id(&shop.books_id)?;
    // The branch the history was written under (`adopt_cloud_branch_id`).
    // The round below asks again, and says why, if this page is refused.
    if let Ok(page) = cloud_api::sync_pull_events(&session.id_token, &shop.books_id, 0, 200)
        && let Some(branch) = history_branch(&page.events)
    {
        store.adopt_cloud_branch_id(&branch)?;
    }
    // Its menu comes from the cloud: no starter template on top of it.
    store.set_app_template_offer_done()?;
    store.save_cloud_account_meta(
        &me.account_id,
        &me.username,
        &session.local_id,
        me.email.as_deref().or(session.email.as_deref()),
    )?;
    stop()?;
    // The usual round: an empty till and a cloud with history restore.
    let report = cloud_sync::bilateral_catch_up(store, &session.id_token, false, false)
        .map_err(|why| failed(&why))?;
    if let Some(why) = report.other_account.as_ref() {
        return Err(why.clone());
    }
    match report.not_entitled {
        None | Some(NotEntitled::RetrieveOnly) => {}
        Some(NotEntitled::NoPlan) => return Err(MSG_NO_PLAN.into()),
        Some(NotEntitled::Ended) => return Err(MSG_ENDED.into()),
        Some(NotEntitled::SupportOnly) => return Err(MSG_SUPPORT_ONLY.into()),
    }
    stop()?;
    // All of it, not one round's worth: what is still waiting after this
    // is waiting for something that has not come (`apply_pending_sync_inbox`).
    while store.apply_pending_sync_inbox(500)? > 0 {
        stop()?;
    }
    // Every change the cloud named was fetched, or this is not a restore.
    let cursor = store.cloud_pull_cursor()?;
    if cursor < report.head_seq || cursor < shop.head_seq {
        return Err(failed(&format!("{cursor} of {} received", report.head_seq.max(shop.head_seq))));
    }
    // Keep the sign-in with the shop last: until here, nothing syncs it.
    cloud_auth::save_session(store.db_path(), session)?;
    let status = MSG_DONE.replace("{n}", &report.pulled.to_string());
    let note = writer_note(store, &session.id_token, report.not_entitled);
    // Attached files that are neither here nor in the cloud never come back:
    // the restore says how many once it is open.
    let lost = crate::cloud_photos::attachments_not_in_cloud(store, &session.id_token, &shop.books_id);
    store.note_files_missing_after_cloud_restore(lost)?;
    Ok((report.pulled, status, note))
}

/// Does another device still write this shop? A device that wrote in the
/// last 90 seconds holds the cloud's writer lease. Asked without taking it
/// from anyone; held here, it simply runs out.
fn writer_note(store: &Store, id_token: &str, not_entitled: Option<NotEntitled>) -> Option<&'static str> {
    if not_entitled == Some(NotEntitled::RetrieveOnly) {
        return Some(NotEntitled::RetrieveOnly.note());
    }
    let books_id = store.books_id().ok()?;
    let device_id = store.device_id().ok()?;
    match cloud_api::sync_acquire_lease(id_token, &books_id, &device_id, false) {
        Ok(lease) if !lease.ok => Some(MSG_OTHER_DEVICE),
        _ => None,
    }
}

/// The branch most of the shop's first changes were written under: the
/// shop device's own (an extra till's sale names the shop device's branch).
fn history_branch(events: &[cloud_api::PullEvent]) -> Option<String> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    for ev in events {
        let branch = ev.branch_id.trim();
        if branch.is_empty() {
            continue;
        }
        match seen.iter_mut().find(|(b, _)| b == branch) {
            Some((_, n)) => *n += 1,
            None => seen.push((branch.to_string(), 1)),
        }
    }
    // The first one wins a tie: the shop's oldest change.
    seen.iter().rev().max_by_key(|(_, n)| *n).map(|(b, _)| b.clone())
}

/// [`MSG_FAILED`] with what went wrong.
fn failed(why: &str) -> String {
    MSG_FAILED.replace("{why}", why.trim().trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud_sync::ShopEntitlement;

    fn shop(id: &str, name: Option<&str>, ent: Option<(&str, bool, Option<&str>)>) -> CloudShop {
        CloudShop {
            books_id: id.into(),
            display_name: name.map(str::to_string),
            event_count: 3,
            head_seq: 3,
            entitlement: ent.map(|(state, live, ends)| ShopEntitlement {
                includes_live_cloud: live,
                state: state.into(),
                ends_at: ends.map(str::to_string),
                quota_gb: Some(10),
                speed_mbps: Some(2.5),
            }),
        }
    }

    #[test]
    fn each_shop_in_the_list_says_whether_it_can_come_back() {
        let id = "3f2c9a10-0000-4000-8000-000000000001";
        let none = HashSet::new();
        let at = Some("2027-12-01T00:00:00Z");
        let cases = [
            (Some(("live", true, at)), ShopState::Live, true),
            (Some(("live", true, None)), ShopState::LiveOpenEnded, true),
            (Some(("grace", true, at)), ShopState::Grace, true),
            (Some(("retrieve_only", true, at)), ShopState::RetrieveOnly, true),
            (Some(("ended", true, at)), ShopState::Ended, false),
            (Some(("live", false, at)), ShopState::SupportOnly, false),
            (None, ShopState::NoPlan, false),
        ];
        for (ent, want, ok) in cases {
            let got = shop_state(&shop(id, Some("Asha Tea"), ent), &none);
            assert_eq!(got, want);
            assert_eq!(got.restorable(), ok, "{got:?}");
            assert_eq!(got.refusal().is_none(), ok, "{got:?}");
        }
        let here: HashSet<String> = [id.to_string()].into();
        let got = shop_state(&shop(id, None, Some(("live", true, at))), &here);
        assert_eq!(got, ShopState::OnThisDevice);
        assert_eq!(got.refusal(), Some(MSG_ALREADY_HERE));
    }

    #[test]
    fn a_row_keeps_the_typed_name_and_translates_the_rest() {
        let t = |key: &str| crate::locale::t("hi", key);
        let id = "3f2c9a10-0000-4000-8000-000000000001";
        let named = shop(id, Some("  Asha Tea Stall "), Some(("live", true, None)));
        let line = shop_row_line(&named, ShopState::LiveOpenEnded, t);
        assert!(line.starts_with("Asha Tea Stall · 3f2c9a10 · "), "{line}");
        assert!(line.ends_with(&crate::locale::t("hi", "cloud_shop_live")), "{line}");
        assert_ne!(crate::locale::t("hi", "cloud_shop_live"), crate::locale::t("en", "cloud_shop_live"));

        let unnamed = shop(id, None, Some(("live", true, Some("2027-12-01T12:00:00Z"))));
        let line = shop_row_line(&unnamed, ShopState::Live, |k: &str| crate::locale::t("en", k));
        assert!(line.starts_with("Shop 3f2c9a10 · 3f2c9a10 · Paid until 2027-12-"), "{line}");
    }

    #[test]
    fn every_restore_sentence_reads_in_the_persons_language() {
        for msg in [
            MSG_NO_SHOPS.to_string(),
            MSG_ALREADY_HERE.into(),
            MSG_NO_PLAN.into(),
            MSG_ENDED.into(),
            MSG_SUPPORT_ONLY.into(),
            failed("Can't reach Khaynjo Cloud — check the internet connection"),
            MSG_DONE.replace("{n}", "42"),
            MSG_OTHER_DEVICE.into(),
            MSG_DOWNLOADING.into(),
            MSG_HAS_BOOKS.into(),
        ] {
            let shown = crate::locale::shown_message("hi", &msg);
            assert_ne!(shown.text, msg, "not translated: {msg}");
        }
        let done = crate::locale::shown_message("hi", &MSG_DONE.replace("{n}", "42"));
        assert!(done.text.contains("42"), "{}", done.text);
    }

    #[test]
    fn a_shop_that_cannot_come_back_leaves_nothing_on_this_device() {
        let base = crate::test_dirs::run_root().join(format!("cloud-restore-refused-{}", uuid::Uuid::new_v4()));
        let session = AuthSession {
            local_id: "uid".into(),
            email: None,
            display_name: None,
            id_token: "token".into(),
            refresh_token: "refresh".into(),
            expires_at: u64::MAX / 2,
            origin: String::new(),
        };
        let me = MeResponse {
            account_id: "a".into(),
            username: "asha".into(),
            email: None,
            phone: None,
            display_name: None,
            product_code: "khaynjo".into(),
            email_verified_hint: None,
        };
        let id = "3f2c9a10-0000-4000-8000-000000000001";
        for ent in [None, Some(("ended", true, Some("2025-01-01T00:00:00Z"))), Some(("live", false, None))] {
            let err = restore_cloud_shop(&base, &session, &me, &shop(id, Some("Asha"), ent), &|| false).unwrap_err();
            assert!(err.contains("plan"), "{err}");
            assert!(local_servers::list_local_servers(&base).unwrap().is_empty());
        }
        let _ = std::fs::remove_dir_all(base);
    }

    fn event(seq: i64, branch: &str) -> cloud_api::PullEvent {
        cloud_api::PullEvent {
            seq,
            event_id: format!("e{seq}"),
            device_id: "d".into(),
            branch_id: branch.into(),
            event_type: "sale.finalize".into(),
            schema_ver: 1,
            hlc: String::new(),
            payload: serde_json::Value::Null,
            received_at: String::new(),
        }
    }

    #[test]
    fn the_history_branch_is_the_one_most_changes_name() {
        assert_eq!(history_branch(&[]), None);
        assert_eq!(history_branch(&[event(1, " "), event(2, "")]), None);
        let evs = [event(1, "a"), event(2, "b"), event(3, "b"), event(4, "")];
        assert_eq!(history_branch(&evs).as_deref(), Some("b"));
        // A tie goes to the oldest change's branch.
        assert_eq!(history_branch(&[event(1, "a"), event(2, "b")]).as_deref(), Some("a"));
    }

    /// Restored sales name the branch they were written under. A new
    /// install's books start under a branch of their own, and the sales
    /// list, the Day book and the reports read only the active branch: the
    /// restored sales were in the books and never shown.
    #[test]
    fn restored_books_take_the_branch_their_history_was_written_under() {
        use crate::domain::{Cart, Money, PayMethod, Product};
        let base = crate::test_dirs::run_root().join(format!("cloud-restore-branch-{}", uuid::Uuid::new_v4()));
        let (_a, old) = local_servers::create_local_server(&base, "Old").unwrap();
        let owner = old.list_staff().unwrap().into_iter().next().unwrap();
        let tea = Product::new_basic("tea".to_string(), "Tea", Money::from_rupees(10));
        old.upsert_product(&tea).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&old.list_products(false).unwrap()[0]);
        old.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        let branch = old.active_branch_id().unwrap();
        let outbox = old.list_pending_outbox(10_000).unwrap();

        let (_b, new) = local_servers::create_local_server(&base, "New").unwrap();
        assert_ne!(new.active_branch_id().unwrap(), branch);
        new.adopt_cloud_branch_id(&branch).unwrap();
        assert_eq!(new.active_branch_id().unwrap(), branch);
        assert!(new.list_branches().unwrap().iter().any(|b| b.id == branch));
        // The old books' changes arrive as the cloud would hand them over.
        for (i, (id, branch_id, event_type, payload)) in outbox.iter().enumerate() {
            new.upsert_sync_inbox(crate::store::SyncInboxEvent {
                event_id: id,
                seq: i as i64 + 1,
                books_id: "b",
                device_id: "old-device",
                branch_id,
                event_type,
                schema_ver: 1,
                hlc: "",
                payload_json: payload,
                received_at: "",
            })
            .unwrap();
        }
        while new.apply_pending_sync_inbox(500).unwrap() > 0 {}
        assert_eq!(new.recent_sales(10).unwrap().len(), 1, "the restored sale is not shown");
        assert_eq!(new.list_products(false).unwrap().len(), 1);
        // Once it holds books, it keeps its branch.
        assert_eq!(new.adopt_cloud_branch_id("another").unwrap_err(), MSG_HAS_BOOKS);
        drop((old, new));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn an_empty_new_shop_takes_the_cloud_id_and_one_with_books_does_not() {
        use crate::domain::{Money, Product};
        let base = crate::test_dirs::run_root().join(format!("cloud-restore-adopt-{}", uuid::Uuid::new_v4()));
        let (_info, store) = local_servers::create_local_server(&base, "Asha Tea").unwrap();
        let id = "3f2c9a10-0000-4000-8000-000000000001";
        assert!(!store.local_books_fingerprint().unwrap().has_data, "a new shop is not empty");
        store.adopt_cloud_books_id(id).unwrap();
        assert_eq!(store.books_id().unwrap(), id);
        assert_eq!(store.cloud_pull_cursor().unwrap(), 0);
        assert!(store.adopt_cloud_books_id("not an id").is_err());
        store
            .upsert_product(&Product::new_basic("tea".to_string(), "Tea", Money::from_rupees(10)))
            .unwrap();
        let other = "3f2c9a10-0000-4000-8000-000000000002";
        assert!(store.adopt_cloud_books_id(other).is_err());
        assert_eq!(store.books_id().unwrap(), id);
        drop(store);
        let _ = std::fs::remove_dir_all(base);
    }
}

/// Against a real cloud API on this machine: a shop is used, backed up,
/// the app is "reinstalled" (a new, empty data folder) and the shop is
/// brought back from the account's list. Run like the other local-cloud
/// tests (`docs/TESTING.md`, "App ↔ local cloud").
#[cfg(test)]
mod local_cloud_tests {
    use super::*;
    use crate::domain::{Cart, Money, PayMethod, Product};

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    fn local_api() {
        let given = std::env::var(crate::endpoints::CLOUD_API_BASE_ENV).unwrap_or_default();
        let base = cloud_api::api_base();
        assert!(
            !given.trim().is_empty()
                && (base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:")),
            "set KHAYNJO_CLOUD_API_BASE to an isolated API on this machine (got {base})"
        );
    }

    fn session(token: &str) -> AuthSession {
        AuthSession {
            local_id: token.split(':').nth(1).unwrap_or("dev").to_string(),
            id_token: token.to_string(),
            refresh_token: "dev".into(),
            expires_at: u64::MAX / 2,
            email: None,
            display_name: None,
            origin: String::new()
        }
    }

    fn sale_totals(store: &Store) -> Vec<i64> {
        let mut out: Vec<i64> = store
            .recent_sales(100)
            .unwrap()
            .into_iter()
            .map(|s| s.total_paise)
            .collect();
        out.sort();
        out
    }

    /// This app against a cloud from before attached files (today's live
    /// cloud until it is updated): photos and records still sync, the file
    /// is refused once and then left for a day, and a restore says it did
    /// not come back. Run it against the older cloud only:
    /// KHAYNJO_OLD_CLOUD=1 KHAYNJO_CLOUD_API_BASE=… cargo test … -- --ignored
    #[test]
    #[ignore = "needs an isolated cloud API from before attached files: KHAYNJO_OLD_CLOUD=1"]
    fn a_cloud_without_attached_files_still_syncs_the_rest() {
        local_api();
        if std::env::var("KHAYNJO_OLD_CLOUD").as_deref() != Ok("1") {
            return;
        }
        use crate::domain::AttachmentEntity;
        let n = nanos();
        let token = format!("dev:oldcloud-{n}:oldcloud-{n}@example.test");
        let me = cloud_api::fetch_me(&token).expect("the account");
        let first = crate::test_dirs::run_root().join(format!("oldcloud-first-{n}"));
        let (_info, shop) = local_servers::create_local_server(&first, "Old Cloud Cafe").unwrap();
        let mut photo = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        photo.resize(10_000, 9);
        std::fs::write(shop.item_images_dir().unwrap().join("dish.webp"), &photo).unwrap();
        let owner = shop.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        let bill_src = first.join("bill.pdf");
        std::fs::write(&bill_src, b"%PDF-1.7 gas bill").unwrap();
        shop.add_attachment_file(AttachmentEntity::Expense, "e-1", &bill_src, "Gas bill", &owner).unwrap();
        shop.add_attachment_note(AttachmentEntity::Sale, "s-1", "Note", "paid by UPI", &owner).unwrap();
        let books_id = shop.books_id().unwrap();
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("known to the cloud");
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id)).unwrap();
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).unwrap();
        let round = cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("a paid shop syncs");
        // The photo went; the bill was refused once and is resting.
        assert_eq!((round.photos.sent, round.photos.skipped), (1, 1), "{round:?}");
        assert!(round.pushed >= 2, "{round:?}");
        let again = cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("the next round");
        assert_eq!((again.photos.sent, again.photos.skipped), (0, 0), "the bill was tried again at once: {again:?}");
        assert_eq!(crate::cloud_photos::waiting(&shop, &books_id).unwrap(), 0);
        drop(shop);
        let _ = std::fs::remove_dir_all(&first);

        // Restored on a new device: the note and the bill's record come
        // back; the bill PDF cannot, and the restore counts it.
        let second = crate::test_dirs::run_root().join(format!("oldcloud-second-{n}"));
        let shops = cloud_api::sync_list_books(&token).unwrap();
        let paid = shops.iter().find(|s| s.books_id == books_id).unwrap().clone();
        let restored = restore_cloud_shop(&second, &session(&token), &me, &paid, &|| false).expect("restored");
        let store = restored.store;
        assert!(store.item_images_dir().unwrap().join("dish.webp").is_file(), "the photo is not back");
        let notes = store.list_attachments(AttachmentEntity::Sale, "s-1").unwrap();
        assert_eq!(notes.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["paid by UPI"]);
        assert_eq!(store.list_attachments(AttachmentEntity::Expense, "e-1").unwrap().len(), 1);
        assert_eq!(store.take_files_missing_after_cloud_restore().unwrap(), 1);
    }

    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn a_reinstalled_app_brings_the_shop_back_from_the_cloud() {
        local_api();
        let n = nanos();
        let token = format!("dev:reinstall-{n}:reinstall-{n}@example.test");
        let me = cloud_api::fetch_me(&token).expect("the account");

        // 1. The first install: a shop with a menu and two sales, paid for
        //    and backed up.
        let first = crate::test_dirs::run_root().join(format!("reinstall-first-{n}"));
        let (_info, shop) = local_servers::create_local_server(&first, "Asha Tea Stall").unwrap();
        let mut tea = Product::new_basic(format!("tea-{n}"), "Masala tea", Money::from_rupees(20));
        // Photos: the dish's (WebP), the bill logo, and a PNG that stays here.
        let mut photo = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        photo.resize(30_000, 9);
        let photo_name = format!("tea-{n}.webp");
        std::fs::write(shop.item_images_dir().unwrap().join(&photo_name), &photo).unwrap();
        std::fs::write(shop.brand_images_dir().unwrap().join("bill_logo.webp"), &photo[..2_000]).unwrap();
        std::fs::write(shop.item_images_dir().unwrap().join("odd.webp"), b"\x89PNG\r\n\x1a\n not webp").unwrap();
        tea.image_key = Some(format!("custom:{photo_name}"));
        let vada = Product::new_basic(format!("vada-{n}"), "Vada", Money::from_rupees(35));
        shop.upsert_product(&tea).unwrap();
        shop.upsert_product(&vada).unwrap();
        let owner = shop.list_staff().unwrap().into_iter().next().unwrap();
        for (item, qty) in [(&tea, 2), (&vada, 1)] {
            let mut cart = Cart::default();
            for _ in 0..qty {
                cart.add_or_bump(item);
            }
            shop.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        }
        shop.set_org_name("Asha Tea Stall").unwrap();
        // Attached files: a bill PDF on an expense and a note on a sale go
        // to the cloud; a file already lost on this device cannot.
        use crate::domain::AttachmentEntity;
        let bill_src = first.join("bill.pdf");
        let mut bill = b"%PDF-1.7\n".to_vec();
        bill.resize(1_200_000, b"x"[0]);
        std::fs::write(&bill_src, &bill).unwrap();
        let bill_att = shop.add_attachment_file(AttachmentEntity::Expense, "e-1", &bill_src, "Gas bill", &owner).unwrap();
        shop.add_attachment_note(AttachmentEntity::Sale, "s-1", "Note", "paid by UPI", &owner).unwrap();
        let lost = shop.add_attachment_file(AttachmentEntity::Party, "p-1", &bill_src, "Old", &owner).unwrap();
        std::fs::remove_file(shop.attachment_abs_path(&lost).unwrap()).unwrap();
        let books_id = shop.books_id().unwrap();
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("the shop is known to the cloud");
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
                .expect("a checkout for this shop");
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).expect("mock payment");
        let round = cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("a paid shop syncs");
        assert!(round.pushed >= 4, "{round:?}");
        // Two photos and the bill PDF; the PNG stays here.
        assert_eq!((round.photos.sent, round.photos.skipped), (3, 1), "{round:?}");
        let again = cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        assert_eq!(again.photos.sent, 0, "an unchanged photo went up again: {again:?}");
        let products_before: Vec<String> = {
            let mut v: Vec<String> = shop.list_products(false).unwrap().into_iter().map(|p| p.name).collect();
            v.sort();
            v
        };
        let sales_before = sale_totals(&shop);
        assert_eq!(sales_before.len(), 2);

        // 2. Uninstalled: the device is gone. A second shop of the same
        //    account was never paid for.
        drop(shop);
        let _ = std::fs::remove_dir_all(&first);
        let unpaid = Store::open_path(
            &crate::test_dirs::run_root().join(format!("reinstall-unpaid-{n}.sqlite3")),
        )
        .unwrap();
        let unpaid_id = unpaid.books_id().unwrap();
        cloud_sync::bilateral_catch_up(&unpaid, &token, true, false).unwrap();

        // 3. Installed again: nothing on the device; sign in, list the shops.
        let second = crate::test_dirs::run_root().join(format!("reinstall-second-{n}"));
        let shops = cloud_api::sync_list_books(&token).expect("the account's shops");
        let here = books_ids_on_install(&second);
        let paid = shops.iter().find(|s| s.books_id == books_id).expect("the shop is listed").clone();
        assert_eq!(shop_state(&paid, &here), ShopState::Live);
        assert_eq!(paid.display_name.as_deref(), Some("Asha Tea Stall"));
        let never = shops.iter().find(|s| s.books_id == unpaid_id).expect("the unpaid shop is listed").clone();
        assert_eq!(shop_state(&never, &here), ShopState::NoPlan);
        assert_eq!(
            restore_cloud_shop(&second, &session(&token), &me, &never, &|| false).unwrap_err(),
            MSG_NO_PLAN
        );
        assert!(local_servers::list_local_servers(&second).unwrap().is_empty());

        // 4. Restore: the same id, menu and sales; signed in and syncing.
        let restored = restore_cloud_shop(&second, &session(&token), &me, &paid, &|| false).expect("restored");
        assert!(restored.downloaded >= 4, "{}", restored.downloaded);
        let store = restored.store;
        assert_eq!(store.books_id().unwrap(), books_id);
        assert!(restored.status.starts_with("The shop is back from Khaynjo Cloud"), "{}", restored.status);
        // The first install wrote under a minute ago: its writer lease still
        // counts, so the owner is told this device only receives for now.
        assert_eq!(restored.note, Some(MSG_OTHER_DEVICE));
        let products_after: Vec<String> = {
            let mut v: Vec<String> = store.list_products(false).unwrap().into_iter().map(|p| p.name).collect();
            v.sort();
            v
        };
        assert_eq!(products_after, products_before);
        assert_eq!(sale_totals(&store), sales_before);
        // The photos came back with it; the PNG never left the old device.
        let restored_photo = store.item_images_dir().unwrap().join(&photo_name);
        assert_eq!(std::fs::read(&restored_photo).unwrap(), photo, "the dish photo is not back");
        assert_eq!(std::fs::read(store.brand_images_dir().unwrap().join("bill_logo.webp")).unwrap(), &photo[..2_000]);
        assert!(!store.item_images_dir().unwrap().join("odd.webp").exists());
        assert!(!store.photos_fetch_wanted().unwrap(), "photos are still waiting to be fetched");
        // The attached files came back with their records; the one lost on
        // the old device is counted for the owner to be told.
        let bills = store.list_attachments(AttachmentEntity::Expense, "e-1").unwrap();
        assert_eq!(bills.len(), 1, "the bill's record is not back");
        let back = std::fs::read(store.attachment_abs_path(&bills[0]).unwrap()).unwrap();
        assert!(back == bill, "the bill PDF is not back: {} of {} bytes", back.len(), bill.len());
        assert_eq!(bills[0].id, bill_att.id);
        let notes = store.list_attachments(AttachmentEntity::Sale, "s-1").unwrap();
        assert_eq!(notes.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["paid by UPI"]);
        assert_eq!(store.take_files_missing_after_cloud_restore().unwrap(), 1);
        assert_eq!(store.sync_freshness().unwrap().unapplied_inbox, 0);
        assert!(cloud_auth::load_session(store.db_path()).is_some(), "the shop is not signed in");
        assert_eq!(store.cloud_firebase_uid().unwrap().as_deref(), Some(session(&token).local_id.as_str()));
        assert_eq!(local_servers::list_local_servers(&second).unwrap().len(), 1);

        // 5. While the old device's lease counts, this one only receives.
        //    Then (here: taken over, as after its 90 seconds run out) a sale
        //    here backs up under the same shop: nothing is uploaded as a new
        //    shop, and the empty side never won.
        let mut cart = Cart::default();
        cart.add_or_bump(&store.list_products(false).unwrap()[0]);
        let owner = store.list_staff().unwrap().into_iter().next().expect("a staff row to sell as");
        store.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        let waiting = cloud_sync::bilateral_catch_up(&store, &token, true, false).expect("a pull-only round");
        assert_eq!(waiting.pushed, 0, "{waiting:?}");
        assert!(waiting.blocked_reason.as_deref().is_some_and(|r| r.starts_with("Another device is writing")));
        // A photo deleted here is deleted in the cloud once this device writes.
        std::fs::remove_file(&restored_photo).unwrap();
        let next = cloud_sync::bilateral_catch_up(&store, &token, true, true).expect("the next round");
        assert!(next.pushed >= 1, "{next:?}");
        assert_eq!((next.photos.sent, next.photos.deleted), (0, 1), "{next:?}");
        let left: Vec<String> =
            cloud_api::sync_list_photos(&token, &books_id).unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(left, [format!("expense.e-1.{}", bill_att.stored_name), "bill_logo.webp".to_string()]);
        assert_eq!(store.sync_freshness().unwrap().unsent_outbox, 0);
        let fp = cloud_api::sync_fingerprint(&token, &books_id).unwrap();
        assert_eq!(fp.event_count, paid.event_count + next.pushed as i64);

        // 6. Restoring it a second time on the same device is refused.
        let shops = cloud_api::sync_list_books(&token).unwrap();
        let again = shops.iter().find(|s| s.books_id == books_id).unwrap();
        assert_eq!(shop_state(again, &books_ids_on_install(&second)), ShopState::OnThisDevice);
        assert_eq!(
            restore_cloud_shop(&second, &session(&token), &me, again, &|| false).unwrap_err(),
            MSG_ALREADY_HERE
        );

        // 7. A cancelled restore on a third device leaves nothing behind.
        let third = crate::test_dirs::run_root().join(format!("reinstall-third-{n}"));
        let err = restore_cloud_shop(&third, &session(&token), &me, again, &|| true).unwrap_err();
        assert_eq!(err, "Cancelled");
        assert!(local_servers::list_local_servers(&third).unwrap().is_empty());

        // 8. Another account sees none of these shops.
        let stranger = format!("dev:stranger-{n}:stranger-{n}@example.test");
        assert!(cloud_api::sync_list_books(&stranger).unwrap().is_empty());

        // 9. The connection drops before the download: said plainly, and
        //    nothing is left behind to retry over. (Last: it points this
        //    process at a port where nothing answers.)
        let fourth = crate::test_dirs::run_root().join(format!("reinstall-fourth-{n}"));
        let api = cloud_api::api_base();
        unsafe { std::env::set_var(crate::endpoints::CLOUD_API_BASE_ENV, "http://127.0.0.1:9") };
        let err = restore_cloud_shop(&fourth, &session(&token), &me, again, &|| false).unwrap_err();
        unsafe { std::env::set_var(crate::endpoints::CLOUD_API_BASE_ENV, &api) };
        assert!(err.starts_with("The download stopped before it finished (Can't reach Khaynjo Cloud"), "{err}");
        assert!(local_servers::list_local_servers(&fourth).unwrap().is_empty());
        let shown = crate::locale::shown_message("hi", &err);
        assert_ne!(shown.text, err, "the failure reads in English only");
        let _ = std::fs::remove_dir_all(fourth);

        drop(store);
        drop(unpaid);
        for dir in [second, third] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Everything a setup file brings is what the cloud brings back: a
    /// prepared setup loaded into a new shop before it has a cloud year,
    /// the year bought later, an agent's changes loaded into the shop once
    /// it has sales, then the device wiped and the shop restored.
    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn a_shop_set_up_from_a_file_comes_back_whole_from_the_cloud() {
        use crate::setup_file::{SetupFile, SetupKind};
        use crate::store::setup::ChangeAction;
        use serde_json::Value;
        use std::collections::{BTreeMap, HashMap, HashSet};
        local_api();
        let n = nanos();
        let token = format!("dev:setupfile-{n}:setupfile-{n}@example.test");
        let me = cloud_api::fetch_me(&token).expect("the account");
        let webp = |seed: u8, len: usize| {
            let mut b = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
            b.resize(len, seed);
            b
        };

        // The agent prepares the shop on their own device.
        let agent_dir = crate::test_dirs::run_root().join(format!("setupfile-agent-{n}"));
        let (_i, agent) = local_servers::create_local_server(&agent_dir, "Agent desk").unwrap();
        let ao = agent.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        agent.set_org_name("Rajdhani Non-Veg Caterers").unwrap();
        let cat = agent.add_category("Chicken Gravy").unwrap();
        std::fs::write(agent.item_images_dir().unwrap().join("cat-gravy.webp"), webp(3, 4_000)).unwrap();
        agent.set_category_image(&cat.id, "custom:cat-gravy.webp").unwrap();
        let tandoor = agent.add_station("Tandoor").unwrap();
        let gst = agent.add_tax_rate("GST 5", "GST", 500).unwrap();
        let mut masala = Product::new_basic(format!("masala-{n}"), "Chicken Masala", Money::from_rupees(150));
        masala.category_id = cat.id.clone();
        masala.station_id = tandoor.id.clone();
        masala.tax_rate_id = gst.id.clone();
        masala.aliases_json = r#"["ચીકન મસાલા"]"#.into();
        std::fs::write(agent.item_images_dir().unwrap().join(format!("{}.webp", masala.id)), webp(1, 20_000)).unwrap();
        masala.image_key = Some(format!("custom:{}.webp", masala.id));
        agent.upsert_product(&masala).unwrap();
        let chicken = Product::new_raw_material("Chicken", "kg");
        agent.upsert_product(&chicken).unwrap();
        agent.set_recipe_from_text(&masala.id, "Chicken=0.25", &ao).unwrap();
        agent.add_unit_conversion("kg", "g", 1_000_000).ok();
        agent.ensure_floor_area("AC Hall").unwrap();
        let t = agent.add_table("AC 1").unwrap();
        agent.set_table_area(&t.id, "AC Hall").unwrap();
        agent
            .upsert_scheme(&crate::schemes::Scheme {
                id: format!("combo-{n}"),
                name: "Thali combo".into(),
                kind: crate::schemes::SchemeKind::PercentItems,
                trigger_json: "{}".into(),
                reward_json: r#"{"percent":10}"#.into(),
                active: false,
            })
            .unwrap();
        agent.add_staff("Salim", crate::domain::StaffRole::Waiter, "", "1111", &ao).unwrap();
        agent.add_customer("Mehta", "98450 11111").unwrap();
        std::fs::write(agent.brand_images_dir().unwrap().join("bill_logo.webp"), webp(5, 3_000)).unwrap();
        agent.meta_set_for_test("bill_logo_key", Some("custom:bill_logo.webp"));
        agent.meta_set_for_test("bill_footer", Some("Thank you, visit again"));
        let file = SetupFile::from_bytes(&agent.export_setup(SetupKind::Setup, "Imran").unwrap().to_bytes().unwrap()).unwrap();

        // 1. The customer creates the shop and loads the file while creating
        //    it. No cloud year yet: the shop syncs nothing, keeps it all.
        let first = crate::test_dirs::run_root().join(format!("setupfile-first-{n}"));
        let (_info, shop) = local_servers::create_local_server(&first, "Rajdhani").unwrap();
        let plan = shop.plan_setup(&file, &HashMap::new(), true).unwrap();
        let ticked: HashSet<String> = plan.changes.iter().filter(|c| c.action != ChangeAction::Choose).map(|c| c.key.clone()).collect();
        let owner = shop.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        shop.apply_setup(&file, &plan, &ticked, true, &owner).unwrap();
        // The Owner chooses a PIN; the team's first PINs are given.
        let owner = shop.complete_owner_setup("2468").unwrap();
        let salim = shop.list_staff().unwrap().into_iter().find(|s| s.name == "Salim").unwrap();
        shop.set_first_staff_pin(&salim.id, "1111", &owner).unwrap();
        let books_id = shop.books_id().unwrap();
        let unpaid = cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("the shop registers");
        assert_eq!(unpaid.pushed, 0, "nothing goes up before a year is bought: {unpaid:?}");
        assert!(shop.sync_freshness().unwrap().unsent_outbox > 0, "the setup waits in the outbox");

        // 2. The year is bought later: everything that waited goes up.
        let checkout = cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
            .expect("a checkout for this shop");
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).expect("mock payment");
        for _ in 0..5 {
            cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("a paid shop syncs");
        }
        assert_eq!(shop.sync_freshness().unwrap().unsent_outbox, 0);

        // 3. The shop trades, then the agent's changes come in.
        let mut cart = Cart::default();
        cart.add_or_bump(&shop.get_product(&masala.id).unwrap().unwrap());
        shop.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
        shop.set_reorder_level(&masala.id, 7, &owner).unwrap();
        let copy = SetupFile::from_bytes(&shop.export_setup(SetupKind::Copy, "").unwrap().to_bytes().unwrap()).unwrap();
        let helper_dir = crate::test_dirs::run_root().join(format!("setupfile-helper-{n}"));
        let (_h, helper) = local_servers::create_local_server(&helper_dir, "Setup copy").unwrap();
        let ho = helper.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        helper.open_setup_copy(&copy, &ho).unwrap();
        let mut m = helper.get_product(&masala.id).unwrap().unwrap();
        m.price = Money::from_rupees(160);
        std::fs::write(helper.item_images_dir().unwrap().join("new-masala.webp"), webp(9, 25_000)).unwrap();
        m.image_key = Some("custom:new-masala.webp".into());
        helper.upsert_product(&m).unwrap();
        helper.upsert_product(&Product::new_basic(format!("raan-{n}"), "Mutton Raan", Money::from_rupees(1400))).unwrap();
        helper.add_staff("Arif", crate::domain::StaffRole::Waiter, "", "2222", &ho).unwrap();
        let changes = SetupFile::from_bytes(&helper.export_setup_changes("Imran").unwrap().to_bytes().unwrap()).unwrap();
        // No PIN ever travels in a setup file or a copy.
        for f in [&copy, &changes] {
            let text = serde_json::to_string(&f.records).unwrap();
            assert!(!text.contains("sha256:") && !text.contains("pin_hash"), "a PIN in a setup file");
        }
        let plan = shop.plan_setup(&changes, &HashMap::new(), false).unwrap();
        shop.apply_setup(&changes, &plan, &plan.ticked_keys(), false, &owner).unwrap();
        for _ in 0..5 {
            cloud_sync::bilateral_catch_up(&shop, &token, true, false).expect("syncs");
        }
        assert_eq!(shop.sync_freshness().unwrap().unsent_outbox, 0);

        // What the shop holds, and its sales.
        let snapshot = |s: &Store| -> BTreeMap<(String, String), BTreeMap<String, Value>> {
            s.export_setup(SetupKind::Setup, "")
                .unwrap()
                .records
                .into_iter()
                .map(|r| ((r.kind, r.id), r.fields))
                .collect()
        };
        let before = snapshot(&shop);
        let sales_before = sale_totals(&shop);
        assert_eq!(sales_before.len(), 1);

        // 4. The device is wiped; the shop comes back from the cloud.
        drop(shop);
        let _ = std::fs::remove_dir_all(&first);
        let second = crate::test_dirs::run_root().join(format!("setupfile-second-{n}"));
        let shops = cloud_api::sync_list_books(&token).unwrap();
        let listed = shops.iter().find(|s| s.books_id == books_id).expect("listed").clone();
        let restored = restore_cloud_shop(&second, &session(&token), &me, &listed, &|| false).expect("restored");
        let back = restored.store;
        let after = snapshot(&back);
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for (k, _) in before.keys() {
            *kinds.entry(k.clone()).or_default() += 1;
        }
        eprintln!("compared after restore: {kinds:?}");
        for kind in ["dish", "category", "station", "tax_rate", "table", "area", "offer", "staff", "customer", "conversion", "setting"] {
            assert!(kinds.get(kind).copied().unwrap_or(0) > 0, "no {kind} compared");
        }
        let mut missing = Vec::new();
        for (k, fields) in &before {
            match after.get(k) {
                None => missing.push(format!("{k:?} not back")),
                Some(f) => {
                    for (name, v) in fields {
                        if f.get(name) != Some(v) {
                            missing.push(format!("{k:?} {name}: {v} → {:?}", f.get(name)));
                        }
                    }
                }
            }
        }
        for k in after.keys() {
            if !before.contains_key(k) {
                missing.push(format!("{k:?} only after"));
            }
        }
        assert!(missing.is_empty(), "configuration not back from the cloud:\n{}", missing.join("\n"));
        assert_eq!(sale_totals(&back), sales_before);
        assert_eq!(back.reorder_level(&masala.id).unwrap(), 7, "reorder levels come back");
        // The photos too.
        let m = back.get_product(&masala.id).unwrap().unwrap();
        let path = back.item_images_dir().unwrap().join(m.image_key.unwrap().trim_start_matches("custom:"));
        assert_eq!(std::fs::read(path).unwrap(), webp(9, 25_000));
        // PINs came back (user, 2026-12-24): the team's work as before; the
        // Owner enters the old PIN or chooses a new one.
        let pin_of = |name: &str| back.list_staff().unwrap().into_iter().find(|s| s.name == name).unwrap();
        assert!(crate::store::verify_pin("1111", &pin_of("Salim").pin_hash).unwrap(), "Salim's PIN back");
        assert!(!pin_of("Arif").has_pin(), "Arif came by a setup file: no PIN travelled with him");
        assert!(back.owner_pin_came_back());
        let o = back.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        assert!(crate::store::verify_pin("2468", &o.pin_hash).unwrap(), "the Owner's PIN back");
        back.complete_owner_setup("2468").unwrap();
        assert!(!back.owner_pin_came_back());
        drop(back);
        drop(agent);
        drop(helper);
        for dir in [agent_dir, helper_dir, second] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// View on demand (owner plan step 10): another device of the owner
    /// reads the shop's day, one bill and its items from the cloud, without
    /// a shop of its own and without pulling the copy.
    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn another_device_views_the_day_without_pulling_the_copy() {
        local_api();
        let n = nanos();
        let token = format!("dev:view-{n}:view-{n}@example.test");
        let dir = crate::test_dirs::run_root().join(format!("view-shop-{n}"));
        let (_info, shop) = local_servers::create_local_server(&dir, "View Cafe").unwrap();
        let mut tea = Product::new_basic(format!("tea-{n}"), "Tea", Money::from_rupees(10));
        tea.stock_qty = 20;
        shop.upsert_product(&tea).unwrap();
        let owner = shop.list_staff().unwrap().into_iter().next().unwrap();
        let sell = |qty: usize, method: PayMethod| {
            let mut cart = Cart::default();
            for _ in 0..qty {
                cart.add_or_bump(&tea);
            }
            shop.finalize_sale_tenders(&cart.to_sale_draft().unwrap(), &[(method, qty as i64 * 1_000)], None, None, &owner)
                .unwrap()
        };
        sell(3, PayMethod::Cash);
        sell(1, PayMethod::Upi);
        let wrong = sell(2, PayMethod::Cash);
        shop.void_sale(&wrong.id, "wrong table", &owner).unwrap();
        let books_id = shop.books_id().unwrap();
        // Signing in registers the shop; then its year is bought.
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
                .unwrap();
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).unwrap();
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        let tea_here = shop.list_products(false).unwrap().into_iter().find(|p| p.name == "Tea").unwrap().stock_qty;
        let events = cloud_api::sync_fingerprint(&token, &books_id).unwrap().event_count;

        // The other device: only the sign-in.
        let other = session(&token);
        let today = chrono::Local::now().date_naive();
        let about = crate::cloud_view::fetch_shop(&other, &books_id).expect("the shop");
        let day = crate::cloud_view::fetch_day(&other, &books_id, today).expect("the day");
        assert_eq!((day.bills, day.total_paise), (2, 4_000), "{day:?}");
        assert_eq!((day.voided.bills, day.voided.total_paise), (1, 2_000));
        assert_eq!(day.list.len(), 3);
        assert_eq!(day.top_items[0].name, "Tea");
        assert_eq!(day.top_items[0].qty_milli, 4_000);
        let words = |k: &str| crate::locale::t("en", k);
        let text = crate::cloud_view::sales_text(&about, &day, &words);
        assert!(text.contains("2 bills · ₹40.00"), "{text}");
        let rows = crate::cloud_view::bill_rows(&about, &day, &words);
        assert!(rows[0].ends_with("Voided"), "{rows:?}");

        let bill = crate::cloud_view::fetch_bill(&other, &books_id, &wrong.id).expect("the bill");
        assert_eq!(bill.status, "voided");
        assert!(crate::cloud_view::bill_text(&about, &bill, &words).contains("wrong table"));

        let items = crate::cloud_view::fetch_items(&other, &books_id).expect("the items");
        let tea_there = items.items.iter().find(|i| i.name == "Tea").unwrap();
        assert_eq!(tea_there.on_hand, Some(tea_here), "{items:?}");
        assert_eq!(tea_here, 16);

        // The day before has nothing; the copy did not change.
        let before = crate::cloud_view::fetch_day(&other, &books_id, today.pred_opt().unwrap()).unwrap();
        assert_eq!(before.bills, 0);
        assert_eq!(cloud_api::sync_fingerprint(&token, &books_id).unwrap().event_count, events);
        drop(shop);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The owner's cloud controls (plan step 9) against a real cloud:
    /// clearing history before a date keeps stock and dues right in a copy
    /// restored from what is left, changes nothing here, and deleting the
    /// cloud shop empties it and signs the shop out.
    #[test]
    #[ignore = "needs an isolated cloud API: KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>"]
    fn clearing_cloud_history_keeps_stock_and_dues_right() {
        local_api();
        let n = nanos();
        let token = format!("dev:clear-{n}:clear-{n}@example.test");
        let me = cloud_api::fetch_me(&token).expect("the account");
        let first = crate::test_dirs::run_root().join(format!("clear-first-{n}"));
        let (_info, shop) = local_servers::create_local_server(&first, "Clear Cafe").unwrap();
        let mut tea = Product::new_basic(format!("tea-{n}"), "Tea", Money::from_rupees(10));
        tea.stock_qty = 20;
        shop.upsert_product(&tea).unwrap();
        let ravi = shop.add_customer("Ravi", "9800000000").unwrap();
        let owner = shop.list_staff().unwrap().into_iter().next().unwrap();
        let sell = |qty: usize| {
            let mut cart = Cart::default();
            for _ in 0..qty {
                cart.add_or_bump(&tea);
            }
            let total = qty as i64 * 1_000;
            shop.finalize_sale_tenders(
                &cart.to_sale_draft().unwrap(),
                &[(PayMethod::Credit, total)],
                None,
                Some(&ravi.id),
                &owner,
            )
            .unwrap();
        };
        // Before the cut-off: 3 teas on credit, ₹10 paid back.
        sell(3);
        shop.settle_credit(&ravi.id, 1_000, PayMethod::Cash, &owner, "").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let cutoff = chrono::Local::now().to_rfc3339();
        std::thread::sleep(std::time::Duration::from_millis(30));
        // After: 2 more on credit.
        sell(2);
        let books_id = shop.books_id().unwrap();
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        let checkout =
            cloud_api::start_checkout_configure(&token, "live_cloud", "mock", Some(10), Some(2.5), Some(&books_id))
                .unwrap();
        cloud_api::sandbox_complete(&token, &checkout.checkout_id).unwrap();
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        let tea_here = |s: &Store| s.list_products(false).unwrap().into_iter().find(|p| p.name == "Tea").unwrap().stock_qty;
        assert_eq!((tea_here(&shop), shop.customer_balance(&ravi.id).unwrap()), (15, 4_000));
        let events_before = cloud_api::sync_fingerprint(&token, &books_id).unwrap().event_count;

        // Words and PIN first.
        assert!(crate::cloud_controls::check_owner(&shop, "", crate::cloud_controls::CONFIRM_CLEAR, crate::cloud_controls::CONFIRM_CLEAR).is_err());

        let done = crate::cloud_controls::clear_history_before(&shop, &token, &cutoff).expect("cleared");
        assert!(done.deleted >= 3 && done.freed_bytes > 0, "{done:?}");
        let events_after = cloud_api::sync_fingerprint(&token, &books_id).unwrap().event_count;
        assert!(events_after < events_before, "{events_before} -> {events_after}");
        // Nothing changed here, and the openings pulled back change nothing.
        cloud_sync::bilateral_catch_up(&shop, &token, true, false).unwrap();
        assert_eq!((tea_here(&shop), shop.customer_balance(&ravi.id).unwrap()), (15, 4_000));
        assert_eq!(sale_totals(&shop), vec![2_000, 3_000]);
        // The same date again: already cleared.
        assert!(crate::cloud_controls::clear_history_before(&shop, &token, &cutoff).is_err());

        // A copy restored from what is left: the later sale only, the same
        // stock and dues.
        let second = crate::test_dirs::run_root().join(format!("clear-second-{n}"));
        let listed = cloud_api::sync_list_books(&token).unwrap();
        let entry = listed.iter().find(|s| s.books_id == books_id).unwrap().clone();
        let restored = restore_cloud_shop(&second, &session(&token), &me, &entry, &|| false).expect("restored");
        let copy = restored.store;
        assert_eq!(sale_totals(&copy), vec![2_000]);
        assert_eq!(tea_here(&copy), 15);
        assert_eq!(copy.customer_balance(&ravi.id).unwrap(), 4_000);
        drop(copy);

        // Deleting the cloud shop: empty there, signed out here, books kept.
        crate::cloud_controls::delete_cloud_shop(&shop, &token).expect("deleted");
        assert_eq!(cloud_api::sync_fingerprint(&token, &books_id).unwrap().event_count, 0);
        assert!(cloud_auth::load_session(shop.db_path()).is_none());
        assert_eq!(sale_totals(&shop), vec![2_000, 3_000]);
        drop(shop);
        for dir in [first, second] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
