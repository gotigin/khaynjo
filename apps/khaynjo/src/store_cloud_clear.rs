//! Clear history from the cloud copy before a date (owner plan 2026-12-21,
//! step 9). The books on this device are never changed: only the cloud's
//! copy loses the period, and gets opening balances at the cut-off so stock
//! on hand and every customer's and supplier's dues stay right there.
//!
//! What goes is worked out here, from these books, by id: the cloud does not
//! read dates. Only what these books hold is named, so history this device
//! never had (or cleared itself) is never touched, and the openings sum
//! exactly what is named:
//! - each item's stock movements in the period → one `stock.move` of their
//!   sum (reason [`CLOUD_OPENING`]);
//! - each customer's credit rows → one `credit_ledger` row of their sum
//!   (kind `opening`), and each supplier's payable rows the same.
//!
//! Openings go to the cloud only (straight into the outbox, not into these
//! books, which still hold the rows they sum). Pulled back here they change
//! nothing: a row of this device's is its own echo, and an opening move of
//! this device is skipped ([`Store::is_own_cloud_opening`]).
//!
//! Each clear starts where the last ended (`cloud_cleared_before`), so an
//! opening never counts a period twice. Openings sent but the delete not yet
//! done (`cloud_clear_pending`): the next try finishes that clear first.

use super::rows;
use super::Store;
use crate::domain::new_id;
use rusqlite::params;
use serde_json::{json, Value};

/// `reason` of an opening stock movement.
pub const CLOUD_OPENING: &str = "cloud_opening";
const META_CLEARED: &str = "cloud_cleared_before";
const META_PENDING: &str = "cloud_clear_pending";

/// What a clear sends: openings to push first, then what the cloud deletes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CloudClearPlan {
    /// RFC 3339: history before this goes.
    pub before: String,
    pub sale_ids: Vec<String>,
    pub move_ids: Vec<String>,
    /// (table, column, values).
    pub rows: Vec<(String, String, Vec<String>)>,
    /// (event type, payload) to push before the delete.
    pub openings: Vec<(String, String)>,
}

impl CloudClearPlan {
    pub fn named(&self) -> usize {
        self.sale_ids.len() + self.move_ids.len() + self.rows.iter().map(|r| r.2.len()).sum::<usize>()
    }
}

impl Store {
    /// Where the cloud copy's history now starts ("" = never cleared).
    pub fn cloud_cleared_before(&self) -> Result<String, String> {
        Ok(self.meta_get(META_CLEARED)?.unwrap_or_default())
    }

    /// A clear whose openings went up but whose delete did not finish.
    pub fn cloud_clear_pending(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get(META_PENDING)?.filter(|s| !s.is_empty()))
    }

    /// What clearing the cloud copy before `before` (RFC 3339) sends.
    pub fn cloud_clear_plan(&self, before: &str) -> Result<CloudClearPlan, String> {
        let from = self.cloud_cleared_before()?;
        if !from.is_empty() && before <= from.as_str() {
            return Err("The cloud copy is already cleared up to that date.".into());
        }
        let list = |sql: &str| -> Result<Vec<String>, String> {
            let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![from, before], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        };
        let sums = |sql: &str| -> Result<Vec<(String, i64)>, String> {
            let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![from, before], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
        };
        let mut plan = CloudClearPlan {
            before: before.to_string(),
            sale_ids: list("SELECT id FROM sales WHERE created_at >= ?1 AND created_at < ?2")?,
            move_ids: list("SELECT id FROM stock_movements WHERE created_at >= ?1 AND created_at < ?2")?,
            rows: rows::history_rows_in(&self.conn, &from, before)?,
            openings: Vec::new(),
        };
        // An opening is dated just before the cut-off, so it sorts first of
        // what stays.
        let at = before.to_string();
        let branch = self.active_branch_id()?;
        let note = "Opening balance: cloud history cleared before this date";
        for (product_id, delta) in sums(
            "SELECT product_id, SUM(delta_qty) FROM stock_movements
             WHERE created_at >= ?1 AND created_at < ?2 GROUP BY product_id HAVING SUM(delta_qty) <> 0",
        )? {
            let mv = json!({
                "id": new_id(), "branch_id": branch, "product_id": product_id, "delta_qty": delta,
                "reason": CLOUD_OPENING, "note": note, "actor_id": "", "actor_name": "",
                "ref_id": "", "user_at": at, "device_at": at,
            });
            plan.openings.push(("stock.move".into(), mv.to_string()));
        }
        for (table, party) in [("credit_ledger", "customer_id"), ("payable_ledger", "party_id")] {
            let extra = if table == "credit_ledger" { " AND kind <> 'void'" } else { "" };
            for (who, amount) in sums(&format!(
                "SELECT {party}, SUM(amount_paise) FROM {table}
                 WHERE created_at >= ?1 AND created_at < ?2{extra} GROUP BY {party} HAVING SUM(amount_paise) <> 0"
            ))? {
                let mut row = serde_json::Map::new();
                for (k, v) in [
                    ("id", Value::from(new_id())),
                    (party, Value::from(who)),
                    ("created_at", Value::from(at.clone())),
                    ("kind", Value::from("opening")),
                    ("amount_paise", Value::from(amount)),
                    ("actor_id", Value::from("")),
                    ("actor_name", Value::from("")),
                    ("detail", Value::from(note)),
                    ("user_at", Value::from(at.clone())),
                    ("device_at", Value::from(at.clone())),
                    ("server_at", Value::from("")),
                ] {
                    row.insert(k.to_string(), v);
                }
                plan.openings.push((rows::ROW_PUT.into(), json!({ "t": table, "row": row }).to_string()));
            }
        }
        Ok(plan)
    }

    /// Put a plan's openings in the outbox and mark the clear pending: from
    /// here the clear is finished, not planned again.
    pub fn queue_cloud_clear_openings(&self, plan: &CloudClearPlan) -> Result<(), String> {
        self.in_transaction(|| {
            for (ty, payload) in &plan.openings {
                self.enqueue_outbox(ty, payload)?;
            }
            self.meta_set(META_PENDING, &plan.before)
        })
    }

    /// The cloud deleted what the plan named: the cloud copy now starts at
    /// its cut-off.
    pub fn finish_cloud_clear(&self, before: &str) -> Result<(), String> {
        self.in_transaction(|| {
            self.meta_set(META_CLEARED, before)?;
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_PENDING])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    /// The owner deleted the whole cloud copy (and signed the shop out of
    /// it): a later sign-in starts a new copy, with the shop's rows and
    /// photos, from nothing.
    pub fn forget_cloud_copy(&self) -> Result<(), String> {
        self.in_transaction(|| {
            self.conn.execute("DELETE FROM sync_inbox", []).map_err(|e| e.to_string())?;
            self.set_cloud_pull_cursor(0)?;
            self.queue_all_rows_again()?;
            self.forget_all_photos_sent()?;
            self.forget_cloud_clears()
        })
    }

    /// The cloud copy was deleted whole: nothing of it is cleared any more.
    pub(super) fn forget_cloud_clears(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM meta WHERE key IN (?1, ?2)", params![META_CLEARED, META_PENDING])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// An opening stock movement this device sent, pulled back: these books
    /// still hold the movements it sums.
    pub(super) fn is_own_cloud_opening(payload_json: &str, own: bool) -> bool {
        own && serde_json::from_str::<Value>(payload_json)
            .ok()
            .and_then(|v| v.get("reason").and_then(Value::as_str).map(|r| r == CLOUD_OPENING))
            .unwrap_or(false)
    }
}
