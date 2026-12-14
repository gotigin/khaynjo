//! Compensating money diary events for cloud sync (`docs/KHAYNJO_SYNC_SPEC.md` § Money).
//!
//! Finalize is immutable. Void / refund / undo / amend travel as **new** events.
//! Import updates the sale (and credit / KOT) but **must not** move stock —
//! those rows already travel as `stock.move`.

use crate::domain::{new_id, Sale};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

/// Cloud event types for money that is not a first finalize.
pub const SALE_VOID: &str = "sale.void";
pub const SALE_REFUND: &str = "sale.refund";
pub const SALE_UNDO: &str = "sale.undo";
pub const SALE_AMEND: &str = "sale.amend";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CreditReversal {
    pub id: String,
    pub customer_id: String,
    pub amount_paise: i64,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaleMoneyComp {
    pub sale_id: String,
    /// `voided` or `refunded`.
    pub status: String,
    pub reason: String,
    pub actor_id: String,
    pub actor_name: String,
    pub at: String,
    #[serde(default)]
    pub credit: Vec<CreditReversal>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaleAmendComp {
    pub sale: Sale,
    pub reason: String,
    pub actor_id: String,
    pub actor_name: String,
    pub at: String,
    #[serde(default)]
    pub revision_id: String,
    #[serde(default)]
    pub previous: Option<Sale>,
}

pub(super) fn enqueue_outbox_on(
    conn: &Connection,
    branch_id: &str,
    event_type: &str,
    payload_json: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO sync_outbox(
            id, branch_id, created_at, event_type, payload_json, synced_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, '')",
        params![
            new_id(),
            branch_id,
            chrono::Local::now().to_rfc3339(),
            event_type,
            payload_json
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Collect credit rows that a void/refund/undo will reverse (kinds sale/apply).
pub(super) fn credit_to_reverse(
    conn: &Connection,
    sale_id: &str,
) -> Result<Vec<(String, String, i64)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT customer_id, kind, amount_paise FROM credit_ledger
             WHERE sale_id = ?1 AND kind IN ('sale', 'apply')",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![sale_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())
}

/// Build credit reversal rows (same ids go into the ledger and the diary).
pub(super) fn build_credit_reversals(
    sale_id: &str,
    reason: &str,
    credit_src: &[(String, String, i64)],
    detail_prefix: &str,
) -> Vec<CreditReversal> {
    credit_src
        .iter()
        .map(|(cid, kind, amount)| CreditReversal {
            id: new_id(),
            customer_id: cid.clone(),
            amount_paise: -amount,
            detail: format!("{detail_prefix} {kind} {sale_id}: {reason}"),
        })
        .collect()
}

pub(super) fn insert_credit_reversals(
    conn: &Connection,
    sale_id: &str,
    actor_id: &str,
    actor_name: &str,
    at: &str,
    credit: &[CreditReversal],
) -> Result<(), String> {
    for row in credit {
        conn.execute(
            "INSERT INTO credit_ledger(
                id, customer_id, created_at, kind, amount_paise,
                sale_id, pay_method, actor_id, actor_name, detail
             ) VALUES(?1, ?2, ?3, 'void', ?4, ?5, NULL, ?6, ?7, ?8)",
            params![
                row.id,
                row.customer_id,
                at,
                row.amount_paise,
                sale_id,
                actor_id,
                actor_name,
                row.detail
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn enqueue_sale_money_comp(
    conn: &Connection,
    branch_id: &str,
    event_type: &str,
    sale_id: &str,
    status: &str,
    reason: &str,
    actor_id: &str,
    actor_name: &str,
    at: &str,
    credit: Vec<CreditReversal>,
) -> Result<(), String> {
    let payload = SaleMoneyComp {
        sale_id: sale_id.into(),
        status: status.into(),
        reason: reason.into(),
        actor_id: actor_id.into(),
        actor_name: actor_name.into(),
        at: at.into(),
        credit,
    };
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    enqueue_outbox_on(conn, branch_id, event_type, &json)
}

pub(super) fn enqueue_sale_amend(
    conn: &Connection,
    branch_id: &str,
    sale: &Sale,
    reason: &str,
    actor_id: &str,
    actor_name: &str,
    at: &str,
    revision_id: &str,
    previous: &Sale,
) -> Result<(), String> {
    let payload = SaleAmendComp {
        sale: sale.clone(),
        reason: reason.into(),
        actor_id: actor_id.into(),
        actor_name: actor_name.into(),
        at: at.into(),
        revision_id: revision_id.into(),
        previous: Some(previous.clone()),
    };
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    enqueue_outbox_on(conn, branch_id, SALE_AMEND, &json)
}

/// Apply void / refund / undo. `Ok(true)` = applied (or already there);
/// `Ok(false)` = sale not here yet — leave the inbox row for a later pass.
pub(super) fn import_sale_money_comp(
    conn: &Connection,
    event_type: &str,
    payload_json: &str,
) -> Result<bool, String> {
    let comp: SaleMoneyComp = serde_json::from_str(payload_json)
        .map_err(|e| format!("{event_type} payload: {e}"))?;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sales WHERE id = ?1)",
            params![comp.sale_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !exists {
        return Ok(false);
    }
    let current: String = conn
        .query_row(
            "SELECT status FROM sales WHERE id = ?1",
            params![comp.sale_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current == comp.status {
        // Already applied (this device or a prior pull).
        return Ok(true);
    }
    // Only move from completed → voided/refunded (never invent a sale).
    let updated = conn
        .execute(
            "UPDATE sales SET status = ?1 WHERE id = ?2 AND status = 'completed'",
            params![comp.status, comp.sale_id],
        )
        .map_err(|e| e.to_string())?;
    if updated == 0 {
        // Already voided/refunded to a different status — treat as done.
        return Ok(true);
    }
    for row in &comp.credit {
        let here: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM credit_ledger WHERE id = ?1)",
                params![row.id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if here {
            continue;
        }
        conn.execute(
            "INSERT INTO credit_ledger(
                id, customer_id, created_at, kind, amount_paise,
                sale_id, pay_method, actor_id, actor_name, detail
             ) VALUES(?1, ?2, ?3, 'void', ?4, ?5, NULL, ?6, ?7, ?8)",
            params![
                row.id,
                row.customer_id,
                comp.at,
                row.amount_paise,
                comp.sale_id,
                comp.actor_id,
                comp.actor_name,
                row.detail
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    if matches!(event_type, SALE_VOID | SALE_UNDO) {
        let _ = conn.execute(
            "UPDATE kot_tickets SET status = 'cancelled'
             WHERE sale_id = ?1 AND status IN ('new', 'preparing', 'ready')",
            params![comp.sale_id],
        );
    }
    let _ = event_type; // refund skips KOT cancel locally too for open tickets? local refund doesn't cancel KOT
    Ok(true)
}

/// Apply amend. `Ok(false)` = sale missing — defer.
pub(super) fn import_sale_amend(conn: &Connection, payload_json: &str) -> Result<bool, String> {
    let comp: SaleAmendComp =
        serde_json::from_str(payload_json).map_err(|e| format!("sale.amend payload: {e}"))?;
    let sale = &comp.sale;
    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sales WHERE id = ?1)",
            params![sale.id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !exists {
        return Ok(false);
    }
    // Revision history (idempotent by revision id when present).
    if !comp.revision_id.trim().is_empty() {
        let rev_here: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sale_revisions WHERE id = ?1)",
                params![comp.revision_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !rev_here {
            if let Some(prev) = &comp.previous {
                let previous_json = serde_json::to_string(prev).map_err(|e| e.to_string())?;
                conn.execute(
                    "INSERT INTO sale_revisions(
                        id, sale_id, revised_at, actor_id, actor_name, reason, previous_json
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        comp.revision_id,
                        sale.id,
                        comp.at,
                        comp.actor_id,
                        comp.actor_name,
                        comp.reason,
                        previous_json
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    conn.execute(
        "UPDATE sales SET
            total_paise = ?1, lines_total_paise = ?2, rounding_paise = ?3,
            pay_method = ?4, tax_paise = ?5, tax_pricing = ?6, tax_label = ?7,
            net_paise = ?8, service_paise = ?9, money_lane = ?10, extras_json = ?11
         WHERE id = ?12",
        params![
            sale.total_paise,
            sale.lines_total_paise,
            sale.rounding_paise,
            sale.pay_method,
            sale.tax_paise,
            sale.tax_pricing,
            sale.tax_label,
            sale.net_paise,
            sale.service_paise,
            sale.money_lane,
            if sale.extras_json.trim().is_empty() {
                "[]".into()
            } else {
                sale.extras_json.clone()
            },
            sale.id
        ],
    )
    .map_err(|e| e.to_string())?;
    conn.execute("DELETE FROM sale_lines WHERE sale_id = ?1", params![sale.id])
        .map_err(|e| e.to_string())?;
    for line in &sale.lines {
        conn.execute(
            "INSERT INTO sale_lines(sale_id, product_id, name, unit_price_paise, qty, line_total_paise, note, qty_milli, unit_label, modifiers_json)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                sale.id,
                line.product_id,
                line.name,
                line.unit_price_paise,
                line.qty,
                line.line_total_paise,
                line.note,
                if line.qty_milli > 0 {
                    line.qty_milli
                } else {
                    line.qty.saturating_mul(1000)
                },
                line.unit_label,
                if line.modifiers_json.trim().is_empty() {
                    "[]".into()
                } else {
                    line.modifiers_json.clone()
                },
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    // Same credit adjust as local amend — stock is not touched here.
    let prev_pay = comp
        .previous
        .as_ref()
        .map(|p| p.pay_method.as_str())
        .unwrap_or("");
    if prev_pay == "credit" {
        if sale.pay_method == "credit" {
            conn.execute(
                "UPDATE credit_ledger SET amount_paise = ?1
                 WHERE sale_id = ?2 AND kind = 'sale'",
                params![sale.total_paise, sale.id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM credit_ledger WHERE sale_id = ?1 AND kind = 'sale'",
                params![sale.id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    Ok(true)
}
