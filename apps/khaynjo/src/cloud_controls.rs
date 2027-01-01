//! The owner's three actions on the cloud copy (owner plan 2026-12-21,
//! step 9). Each one changes only the cloud: the books on this device stay
//! as they are. The screen asks for the Owner PIN and a typed word first
//! ([`check_owner`]); these run on the shop's Server, signed in.
//!
//! - **Clear history before a date**: sales, ledgers, expenses, stock moves
//!   and the rest of the period go; opening balances at the cut-off keep
//!   stock and dues right (`store_cloud_clear`).
//! - **Delete photos**: every photo goes from the cloud; they stay here and
//!   go up again only when one changes.
//! - **Delete the cloud shop**: the whole cloud copy goes, and this shop is
//!   signed out of the cloud, so nothing is sent again by itself. Signing
//!   in again starts a new backup from then on; the paid year stays with the
//!   shop.

use crate::cloud_api;
use crate::store::{CloudClearPlan, Store};
use serde_json::json;

/// The words typed to confirm each action.
pub const CONFIRM_CLEAR: &str = "CLEAR CLOUD";
pub const CONFIRM_PHOTOS: &str = "DELETE PHOTOS";
pub const CONFIRM_SHOP: &str = "DELETE CLOUD SHOP";

const MSG_SERVER_ONLY: &str = "Only the shop's Server can change its cloud copy.";
const MSG_PIN: &str = "Enter the Owner PIN to change the cloud copy.";
const MSG_BUSY: &str = "Another device is writing this shop's cloud copy, or changes are still on their way. Try again in a minute.";

/// Ids sent in one clear call (the cloud takes 5,000).
const IDS_PER_CALL: usize = 4_000;

/// Only the Owner, with the Owner PIN and the action's word typed.
pub fn check_owner(store: &Store, pin: &str, typed: &str, word: &str) -> Result<(), String> {
    if store.is_client_device()? {
        return Err(MSG_SERVER_ONLY.into());
    }
    if pin.trim().is_empty() || store.authenticate_owner_pin(pin.trim())?.is_none() {
        return Err(MSG_PIN.into());
    }
    if typed.trim() != word {
        return Err(format!("Type {word} to confirm."));
    }
    Ok(())
}

/// This device writes the shop's cloud copy now, with nothing waiting to
/// go up: a clear computed from these books is then exactly the cloud's.
fn take_writer_turn(store: &Store, id_token: &str) -> Result<(String, String), String> {
    store.ensure_sync_identity()?;
    let books_id = store.books_id()?;
    let device_id = store.device_id()?;
    let lease = cloud_api::sync_acquire_lease(id_token, &books_id, &device_id, false)?;
    if !lease.ok {
        return Err(MSG_BUSY.into());
    }
    let mut report = crate::cloud_sync::CatchUpReport::default();
    crate::cloud_sync::push_outbox(store, id_token, &books_id, &device_id, &mut report)?;
    if store.sync_freshness()?.unsent_outbox > 0 {
        return Err(MSG_BUSY.into());
    }
    Ok((books_id, device_id))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClearOutcome {
    pub deleted: i64,
    pub freed_bytes: i64,
    pub before: String,
}

/// Clear the cloud copy's history before `before` (RFC 3339, the cut-off).
/// A clear left half done is finished first, and its outcome returned.
pub fn clear_history_before(store: &Store, id_token: &str, before: &str) -> Result<ClearOutcome, String> {
    let (books_id, device_id) = take_writer_turn(store, id_token)?;
    // A clear whose openings went up: finish it (same cut-off, no new
    // openings), whatever date was asked now.
    let plan = match store.cloud_clear_pending()? {
        Some(pending) => {
            let mut plan = store.cloud_clear_plan(&pending)?;
            plan.openings.clear();
            plan
        }
        None => {
            let plan = store.cloud_clear_plan(before)?;
            store.queue_cloud_clear_openings(&plan)?;
            // The openings go up before anything is deleted.
            let mut report = crate::cloud_sync::CatchUpReport::default();
            crate::cloud_sync::push_outbox(store, id_token, &books_id, &device_id, &mut report)?;
            if store.sync_freshness()?.unsent_outbox > 0 {
                return Err(MSG_BUSY.into());
            }
            plan
        }
    };
    let mut outcome = ClearOutcome { before: plan.before.clone(), ..Default::default() };
    for body in clear_calls(&plan, &device_id) {
        let answer = cloud_api::sync_clear(id_token, &books_id, &body)?;
        outcome.deleted += answer.get("deleted").and_then(|v| v.as_i64()).unwrap_or(0);
        outcome.freed_bytes += answer.get("freed_bytes").and_then(|v| v.as_i64()).unwrap_or(0);
    }
    store.finish_cloud_clear(&plan.before)?;
    Ok(outcome)
}

/// The plan's ids, a call's worth at a time.
fn clear_calls(plan: &CloudClearPlan, device_id: &str) -> Vec<serde_json::Value> {
    let mut calls = Vec::new();
    let mut body = json!({ "device_id": device_id, "sale_ids": [], "move_ids": [], "rows": [] });
    let mut n = 0usize;
    let flush = |body: &mut serde_json::Value, n: &mut usize, calls: &mut Vec<serde_json::Value>| {
        if *n > 0 {
            calls.push(body.clone());
            *body = json!({ "device_id": device_id, "sale_ids": [], "move_ids": [], "rows": [] });
            *n = 0;
        }
    };
    for (list, ids) in [("sale_ids", &plan.sale_ids), ("move_ids", &plan.move_ids)] {
        for id in ids {
            if n == IDS_PER_CALL {
                flush(&mut body, &mut n, &mut calls);
            }
            body[list].as_array_mut().unwrap().push(json!(id));
            n += 1;
        }
    }
    for (t, key, ids) in &plan.rows {
        for part in ids.chunks(IDS_PER_CALL) {
            if n + part.len() > IDS_PER_CALL {
                flush(&mut body, &mut n, &mut calls);
            }
            body["rows"].as_array_mut().unwrap().push(json!({ "t": t, "key": key, "ids": part }));
            n += part.len();
        }
    }
    flush(&mut body, &mut n, &mut calls);
    calls
}

/// The cut-off for a date the owner typed (`YYYY-MM-DD`): that day's
/// start, local time.
pub fn cutoff_of(typed: &str) -> Result<String, String> {
    use chrono::TimeZone;
    let day = chrono::NaiveDate::parse_from_str(typed.trim(), "%Y-%m-%d")
        .map_err(|_| "Enter the date as YYYY-MM-DD.".to_string())?;
    let start = day.and_hms_opt(0, 0, 0).expect("midnight");
    chrono::Local
        .from_local_datetime(&start)
        .earliest()
        .map(|t| t.to_rfc3339())
        .ok_or_else(|| "Enter the date as YYYY-MM-DD.".to_string())
}

/// What the owner reads after a clear.
pub fn clear_done_message(day: &str, o: &ClearOutcome) -> String {
    let mb = format!("{:.1}", o.freed_bytes as f64 / 1_048_576.0);
    if o.deleted == 1 {
        format!("Cloud history before {day} cleared: 1 entry removed, {mb} MB freed. This device keeps all of it.")
    } else {
        format!(
            "Cloud history before {day} cleared: {} entries removed, {mb} MB freed. This device keeps all of it.",
            o.deleted
        )
    }
}

pub fn photos_done_message(n: i64) -> String {
    if n == 1 {
        "1 photo deleted from the cloud. It stays on this device.".to_string()
    } else {
        format!("{n} photos deleted from the cloud. They stay on this device.")
    }
}

pub const MSG_SHOP_DONE: &str =
    "Cloud shop deleted. This shop is signed out of the cloud and keeps its books here.";

/// Delete every photo of the shop from the cloud. Returns how many went.
pub fn delete_photos(store: &Store, id_token: &str) -> Result<i64, String> {
    let (books_id, device_id) = take_writer_turn(store, id_token)?;
    let answer = cloud_api::sync_delete_all_photos(id_token, &books_id, &device_id)?;
    Ok(answer.get("deleted").and_then(|v| v.as_i64()).unwrap_or(0))
}

/// Delete the whole cloud copy of the shop, then sign this shop out of the
/// cloud so nothing goes up again by itself.
pub fn delete_cloud_shop(store: &Store, id_token: &str) -> Result<(), String> {
    store.ensure_sync_identity()?;
    let books_id = store.books_id()?;
    cloud_api::sync_destroy_book(id_token, &books_id)?;
    store.forget_cloud_copy()?;
    crate::cloud_auth::clear_session(store.db_path());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_clear_goes_in_calls_of_at_most_4000_ids() {
        let ids = |p: &str, n: usize| (0..n).map(|i| format!("{p}{i}")).collect::<Vec<_>>();
        let plan = CloudClearPlan {
            before: "2026-01-01".into(),
            sale_ids: ids("s", 5_000),
            move_ids: ids("m", 100),
            rows: vec![("credit_ledger".into(), "id".into(), ids("c", 3_000))],
            openings: vec![],
        };
        let calls = clear_calls(&plan, "dev");
        let count = |b: &serde_json::Value| {
            b["sale_ids"].as_array().unwrap().len()
                + b["move_ids"].as_array().unwrap().len()
                + b["rows"].as_array().unwrap().iter().map(|r| r["ids"].as_array().unwrap().len()).sum::<usize>()
        };
        assert!(calls.iter().all(|b| count(b) <= IDS_PER_CALL && b["device_id"] == "dev"));
        assert_eq!(calls.iter().map(count).sum::<usize>(), 8_100);
        assert!(clear_calls(&CloudClearPlan::default(), "dev").is_empty());
    }
}

/// Send what automatic history clearing deleted here to the cloud copy
/// (`store_auto_clear`). Runs in a sync round that holds the writer turn,
/// after the outbox went up: only then can nothing sent later bring a
/// cleared bill back. What fails is sent again next round.
pub fn send_auto_clear(store: &Store, id_token: &str, books_id: &str, device_id: &str) -> Result<usize, String> {
    let waiting = store.auto_clear_cloud_plan()?;
    if waiting.is_empty() || store.sync_freshness()?.unsent_outbox > 0 {
        return Ok(0);
    }
    let plan = CloudClearPlan {
        before: String::new(),
        sale_ids: waiting.sale_ids.clone(),
        move_ids: Vec::new(),
        rows: waiting.rows.clone(),
        openings: Vec::new(),
    };
    for body in clear_calls(&plan, device_id) {
        cloud_api::sync_clear(id_token, books_id, &body).map_err(|e| e.to_string())?;
    }
    store.auto_clear_cloud_sent(&waiting)?;
    Ok(plan.named())
}
