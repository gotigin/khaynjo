//! A table's running order: KOT now, more KOTs, print the bill, settle.
//!
//! Petpooja's core loop (and every restaurant's): the waiter punches items
//! and sends a KOT; more KOTs follow; the counter prints the bill and then
//! settles it. Until 2026-10-23 Khaynjo kept only a KOT *summary* and cleared
//! the cart on send, so the counter had nothing to bill. The open order now
//! lives here, on the Server, line by line (`BUSINESS_BOOKS.md` § Open orders
//! are not books yet): cancelled and complimentary lines are kept with reason
//! and approver (vision §18), moves keep the same order id, and finalize
//! closes the order with its sale.
//!
//! Child module of `store` so it shares the connection and private helpers
//! without growing `store.rs` further.

use super::{kot_line_label, Store};
use crate::domain::{
    new_id, DiningTable, KotStatus, Money, Right, RightLevel, RunningLine, RunningOrder,
    RunningOrderStatus, SaleDraft, StaffMember, TableStatus,
};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};

/// What the target table must be when an order with no table goes to one
/// ([`Store::counter_order_to_table`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CounterSeat {
    /// The whole order, to a free table (Move here).
    Move,
    /// The whole order, onto a running table's bill (Merge into it).
    Merge,
    /// One dish, to any table (the dish's Move).
    Line,
}

/// Sort key that puts `D2` before `D10` (owners number tables, not spell them).
pub(crate) fn natural_key(name: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();
    for ch in name.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push((std::mem::take(&mut text).to_lowercase(), digits.parse().unwrap_or(0)));
                digits.clear();
            }
            text.push(ch);
        }
    }
    out.push((text.to_lowercase(), digits.parse().unwrap_or(0)));
    out
}

/// Match a draft kitchen override to a seated running line (product alone is
/// wrong when two identical dishes go to different stations).
/// A pending line that a pick of `product_id` adds to: the dish with no
/// note, not complimentary. (`bump_pending_product` looks only at lines
/// not on Hold.) A note or options come onto the line from the ticket
/// at Send.
fn is_pick_line(line: &RunningLine, product_id: &str) -> bool {
    line.product_id == product_id && line.note.is_empty() && !line.complimentary
}

fn kot_station_override_key(product_id: &str, note: &str, complimentary: bool) -> String {
    format!("{product_id}\n{note}\n{}", complimentary as u8)
}

fn row_to_line(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunningLine> {
    Ok(RunningLine {
        id: row.get(0)?,
        order_id: row.get(1)?,
        kot_id: row.get(2)?,
        product_id: row.get(3)?,
        name: row.get(4)?,
        unit_price_paise: row.get(5)?,
        line_total_paise: row.get::<_, i64>(6).unwrap_or(-1),
        qty_milli: row.get(7)?,
        unit_label: row.get(8)?,
        note: row.get(9)?,
        cancelled: row.get::<_, i64>(10)? != 0,
        complimentary: row.get::<_, i64>(11)? != 0,
        reason: row.get(12)?,
        prepared: row.get::<_, i64>(13)? != 0,
        changed_by: row.get(14)?,
        approved_by: row.get(15)?,
        created_at: row.get(16)?,
        created_by: row.get(17)?,
        seat_no: row.get::<_, i64>(18).unwrap_or(0),
        held: row.get::<_, i64>(19).unwrap_or(0) != 0,
        course_no: row.get::<_, i64>(20).unwrap_or(0),
        station_id: row.get::<_, String>(21).unwrap_or_default(),
    })
}

const LINE_COLUMNS: &str = "id, order_id, kot_id, product_id, name, unit_price_paise,
    line_total_paise, qty_milli, unit_label, note, cancelled, complimentary, reason, prepared,
    changed_by, approved_by, created_at, created_by,
    COALESCE(seat_no, 0), COALESCE(held, 0), COALESCE(course_no, 0),
    COALESCE(station_id, '')";

const LINE_INSERT_COLUMNS: &str = "id, order_id, kot_id, product_id, name, unit_price_paise,
    line_total_paise, qty_milli, unit_label, note, cancelled, complimentary, reason, prepared,
    changed_by, approved_by, created_at, created_by, seat_no, held, course_no, station_id";

impl Store {
    /// May `actor` do `right`? `Allowed` passes; `WithApproval` needs an
    /// Owner/Manager PIN now (the approver is returned so the action can
    /// record them); `Denied` is refused. Enforced here, on the Server, so a
    /// paired terminal or a skipped screen cannot bypass it (vision §17).
    pub fn check_right(
        &self,
        actor: &StaffMember,
        right: Right,
        approval_pin: Option<&str>,
    ) -> Result<Option<StaffMember>, String> {
        match actor.rights().level(right) {
            RightLevel::Allowed => Ok(None),
            RightLevel::WithApproval => {
                let pin = approval_pin.map(str::trim).unwrap_or_default();
                if pin.is_empty() {
                    return Err(format!(
                        "{} needs a manager's approval — enter an Owner or Manager PIN",
                        right_words(right)
                    ));
                }
                Ok(Some(self.verify_approval_pin(pin)?))
            }
            RightLevel::Denied => Err(format!(
                "{} is not allowed for {} — ask the owner or a manager",
                right_words(right),
                actor.name
            )),
        }
    }

    /// Open (running or printed) order by id, with lines.
    pub fn running_order_by_id(&self, order_id: &str) -> Result<Option<RunningOrder>, String> {
        let order = self
            .conn
            .query_row(
                "SELECT id, table_id, status, opened_at, opened_by, printed_at
                   FROM running_orders
                  WHERE id = ?1 AND status IN ('running', 'printed')",
                params![order_id],
                |r| {
                    Ok(RunningOrder {
                        id: r.get(0)?,
                        table_id: r.get(1)?,
                        status: RunningOrderStatus::parse(&r.get::<_, String>(2)?),
                        opened_at: r.get(3)?,
                        opened_by: r.get(4)?,
                        printed_at: r.get(5)?,
                        lines: Vec::new(),
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(mut order) = order else {
            return Ok(None);
        };
        order.lines = self.running_lines(&order.id)?;
        Ok(Some(order))
    }

    /// The open (running or printed) order on a table, with all its lines —
    /// cancelled and complimentary ones included.
    pub fn running_order(&self, table_id: &str) -> Result<Option<RunningOrder>, String> {
        let order = self
            .conn
            .query_row(
                "SELECT id, table_id, status, opened_at, opened_by, printed_at
                   FROM running_orders
                  WHERE table_id = ?1 AND status IN ('running', 'printed')
                  ORDER BY opened_at DESC LIMIT 1",
                params![table_id],
                |r| {
                    Ok(RunningOrder {
                        id: r.get(0)?,
                        table_id: r.get(1)?,
                        status: RunningOrderStatus::parse(&r.get::<_, String>(2)?),
                        opened_at: r.get(3)?,
                        opened_by: r.get(4)?,
                        printed_at: r.get(5)?,
                        lines: Vec::new(),
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(mut order) = order else {
            return Ok(None);
        };
        order.lines = self.running_lines(&order.id)?;
        Ok(Some(order))
    }

    fn running_lines(&self, order_id: &str) -> Result<Vec<RunningLine>, String> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {LINE_COLUMNS} FROM running_lines WHERE order_id = ?1
                  ORDER BY seq, created_at"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![order_id], row_to_line)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    fn running_line(&self, line_id: &str) -> Result<RunningLine, String> {
        self.find_running_line(line_id)?
            .ok_or_else(|| "That item is no longer on the order".to_string())
    }

    /// The order line `line_id` names, wherever it is now: on any table's
    /// order, open or paid, sent or not, cancelled or not. None once it is
    /// off the books (a dish taken off with − before it was sent).
    fn find_running_line(&self, line_id: &str) -> Result<Option<RunningLine>, String> {
        self.conn
            .query_row(
                &format!("SELECT {LINE_COLUMNS} FROM running_lines WHERE id = ?1"),
                params![line_id],
                row_to_line,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    /// Refuse a bill for `table_id` that is not the table's order as the
    /// books have it now: the same dishes in the same quantities. Another
    /// till can add a dish to the table, cancel one, move one to another
    /// table or take the table's payment while this bill is on a screen
    /// (an extra till's payment can also wait in its outbox). Paying a bill
    /// closes the whole order, so charged as it stood the new dish was never
    /// billed, a cancelled or moved dish was charged, and a table already
    /// paid was paid twice.
    ///
    /// A bill line is matched to the order line it names
    /// (`SaleLine::running_line_id`); one that names a line the books have
    /// anywhere else (cancelled, on another table, on a paid order) is not
    /// this order's. Lines that name none the books know (dishes on their
    /// way from an extra till, or a till from before bills named them) are
    /// matched by dish and quantity against what is left. Prices are not
    /// compared: an offer or a price typed at payment is the till's to make.
    /// A table with no open order takes a bill that names none of its lines:
    /// a dine-in sale needs no order behind it.
    pub fn check_table_bill(&self, table_id: &str, draft: &SaleDraft) -> Result<(), String> {
        let changed = || Err("This table's order has changed — check it, then Take payment".to_string());
        let order = self.running_order(table_id)?;
        let mut left: Vec<&RunningLine> = order.iter().flat_map(|o| o.live_lines()).collect();
        let mut by_dish = Vec::new();
        for line in &draft.lines {
            let named = line.running_line_id.as_str();
            if let Some(at) = left.iter().position(|l| !named.is_empty() && l.id == named) {
                if left[at].qty_milli != line.qty_milli {
                    return changed();
                }
                left.swap_remove(at);
            } else if !named.is_empty() && self.find_running_line(named)?.is_some() {
                return changed();
            } else {
                by_dish.push(line);
            }
        }
        if order.is_none() {
            return Ok(());
        }
        let dish = |product_id: &str, name: &str| {
            if product_id.is_empty() {
                format!("name:{}", name.trim())
            } else {
                product_id.to_string()
            }
        };
        let mut owed: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
        for l in &left {
            *owed.entry(dish(&l.product_id, &l.name)).or_default() += l.qty_milli;
        }
        for l in &by_dish {
            *owed.entry(dish(&l.product_id, &l.name)).or_default() -= l.qty_milli;
        }
        if owed.values().any(|qty| *qty != 0) {
            return changed();
        }
        Ok(())
    }

    /// Every open order (for a waiter's tablet: it shows what each table has).
    pub fn list_running_orders(&self) -> Result<Vec<RunningOrder>, String> {
        let table_ids: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT DISTINCT table_id FROM running_orders
                      WHERE status IN ('running', 'printed')",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
        };
        let mut out = Vec::new();
        for tid in table_ids {
            if let Some(order) = self.running_order(&tid)? {
                out.push(order);
            }
        }
        Ok(out)
    }

    /// A Client's copy of the Server's open orders (sole writer: the Server).
    pub fn replace_running_from_sync(&self, orders: &[RunningOrder]) -> Result<(), String> {
        self.conn
            .execute_batch("DELETE FROM running_lines; DELETE FROM running_orders;")
            .map_err(|e| e.to_string())?;
        for order in orders {
            self.conn
                .execute(
                    "INSERT INTO running_orders(id, table_id, status, opened_at, opened_by, printed_at)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        order.id,
                        order.table_id,
                        order.status.as_str(),
                        order.opened_at,
                        order.opened_by,
                        order.printed_at
                    ],
                )
                .map_err(|e| e.to_string())?;
            for (seq, line) in order.lines.iter().enumerate() {
                self.insert_running_line(line, seq as i64)?;
            }
        }
        Ok(())
    }

    fn insert_running_line(&self, l: &RunningLine, seq: i64) -> Result<(), String> {
        self.conn
            .execute(
                &format!(
                    "INSERT INTO running_lines({LINE_INSERT_COLUMNS}, seq)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)"
                ),
                params![
                    l.id,
                    l.order_id,
                    l.kot_id,
                    l.product_id,
                    l.name,
                    l.unit_price_paise,
                    l.line_total_paise,
                    l.qty_milli,
                    l.unit_label,
                    l.note,
                    l.cancelled as i64,
                    l.complimentary as i64,
                    l.reason,
                    l.prepared as i64,
                    l.changed_by,
                    l.approved_by,
                    l.created_at,
                    l.created_by,
                    l.seat_no,
                    l.held as i64,
                    l.course_no,
                    l.station_id,
                    seq
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn next_line_seq(&self, order_id: &str) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COALESCE(MAX(seq), -1) + 1 FROM running_lines WHERE order_id = ?1",
                params![order_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Live lines not yet on a KOT (empty `kot_id`) — the punched, unsent ticket.
    /// Held lines are excluded (coursing / combo components wait for Fire).
    fn pending_live_lines(&self, order_id: &str) -> Result<Vec<RunningLine>, String> {
        self.pending_live_lines_filtered(order_id, None, true)
    }

    fn pending_live_lines_filtered(
        &self,
        order_id: &str,
        course: Option<i64>,
        skip_held: bool,
    ) -> Result<Vec<RunningLine>, String> {
        Ok(self
            .running_lines(order_id)?
            .into_iter()
            .filter(|l| l.is_live() && l.kot_id.is_empty())
            .filter(|l| !skip_held || !l.held)
            .filter(|l| course.map(|c| l.course_no == c).unwrap_or(true))
            .collect())
    }

    /// Add or bump a pending (not yet KOT'd) line on the table's open order.
    /// Negative `delta_milli` removes quantity; at 0 the pending row is deleted
    /// (never kitchen-told, so no cancel record).
    pub fn bump_pending_product(
        &self,
        table_id: &str,
        product: &crate::domain::Product,
        delta_milli: i64,
        area: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change the table's order")?;
        if delta_milli == 0 {
            return Ok(());
        }
        if !product.available || product.archived {
            return Err(format!("{} is marked sold out", product.name));
        }
        let unit_price = product.price_in_area(area);
        if unit_price.paise() < 0 {
            return Err(format!("{} has a negative price — fix it in Menu & items", product.name));
        }
        let order_id = self.ensure_running_order(table_id, actor)?;
        let pending = self.pending_live_lines(&order_id)?;
        let existing = pending.iter().find(|l| is_pick_line(l, &product.id));
        if let Some(line) = existing {
            let new_qty = line.qty_milli + delta_milli;
            if new_qty <= 0 {
                self.conn
                    .execute("DELETE FROM running_lines WHERE id = ?1 AND kot_id = ''", params![line.id])
                    .map_err(|e| e.to_string())?;
                self.release_if_empty(table_id, actor)?;
            } else {
                // An Applied total is for the quantity it was typed for: the
                // ticket drops it on + and − (`Cart::bump_qty`), and so does
                // the order, or the bill charged it for the new quantity.
                self.conn
                    .execute(
                        "UPDATE running_lines SET qty_milli = ?2, line_total_paise = -1
                          WHERE id = ?1 AND kot_id = ''",
                        params![line.id, new_qty],
                    )
                    .map_err(|e| e.to_string())?;
            }
        } else if delta_milli > 0 {
            let seq = self.next_line_seq(&order_id)?;
            self.insert_running_line(
                &RunningLine {
                    id: new_id(),
                    order_id: order_id.clone(),
                    product_id: product.id.clone(),
                    name: product.name.clone(),
                    unit_price_paise: unit_price.paise(),
                    qty_milli: delta_milli,
                    unit_label: product.unit_label.clone(),
                    created_at: Local::now().to_rfc3339(),
                    created_by: actor.name.clone(),
                    station_id: product.station_id.clone(),
                    ..Default::default()
                },
                seq,
            )?;
        }
        Ok(())
    }

    /// The pending line a pick of `product_id` on this table goes onto (see
    /// [`Store::bump_pending_product`]), if there is one. After a pick, the
    /// till's ticket line takes this id, as a reload would give it.
    pub fn pick_line_id(&self, table_id: &str, product_id: &str) -> Result<Option<String>, String> {
        let Some(order) = self.running_order(table_id)? else {
            return Ok(None);
        };
        Ok(self
            .pending_live_lines(&order.id)?
            .into_iter()
            .find(|l| is_pick_line(l, product_id))
            .map(|l| l.id))
    }

    /// Move not-yet-KOT'd lines from one table to another. Sent lines stay.
    /// Order UI **Change table** does not call this (it only opens the other
    /// ticket). Prefer Move / merge for relocating a party.
    pub fn reseat_pending(
        &self,
        from_table_id: &str,
        to_table_id: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Move pending lines")?;
        if from_table_id == to_table_id {
            return Ok(());
        }
        let Some(order) = self.running_order(from_table_id)? else {
            return Ok(());
        };
        let ids: Vec<String> = order
            .live_lines()
            .filter(|l| l.kot_id.is_empty())
            .map(|l| l.id.clone())
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        self.move_lines(&ids, to_table_id, actor)?;
        Ok(())
    }

    /// Write unsent cart lines onto the table as pending (seat / change-table).
    pub fn seat_unsent_lines(
        &self,
        table_id: &str,
        lines: &[crate::domain::CartLine],
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Seat items on a table")?;
        let order_id = self.ensure_running_order(table_id, actor)?;
        for line in lines.iter().filter(|l| !l.is_sent() && l.qty_milli > 0) {
            let pending = self.pending_live_lines(&order_id)?;
            if let Some(existing) = pending.iter().find(|l| {
                l.product_id == line.product_id
                    && l.note == line.note
                    && l.complimentary == line.complimentary
            }) {
                // Keep a cart Hold when seating onto an existing pending line.
                let held = existing.held || line.hold_send;
                self.conn
                    .execute(
                        "UPDATE running_lines
                            SET qty_milli = qty_milli + ?2, unit_price_paise = ?3, held = ?4,
                                line_total_paise = -1
                          WHERE id = ?1 AND kot_id = ''",
                        params![existing.id, line.qty_milli, line.unit_price.paise(), held as i64],
                    )
                    .map_err(|e| e.to_string())?;
            } else {
                let seq = self.next_line_seq(&order_id)?;
                let applied = line.applied_total().paise();
                let actual = line.actual_total().paise();
                self.insert_running_line(
                    &RunningLine {
                        id: if line.running_line_id.is_empty() {
                            new_id()
                        } else {
                            line.running_line_id.clone()
                        },
                        order_id: order_id.clone(),
                        product_id: line.product_id.clone(),
                        name: line.name.clone(),
                        unit_price_paise: line.unit_price.paise(),
                        line_total_paise: if line.complimentary {
                            -1
                        } else if applied != actual {
                            applied
                        } else {
                            -1
                        },
                        qty_milli: line.qty_milli,
                        unit_label: line.unit_label.clone(),
                        note: line.note.clone(),
                        complimentary: line.complimentary,
                        created_at: Local::now().to_rfc3339(),
                        created_by: actor.name.clone(),
                        held: line.hold_send,
                        // Menu / dropdown kitchen on the order — empty means
                        // "Kitchen (no station)", not "look up the menu later".
                        station_id: line.station_id.clone(),
                        ..Default::default()
                    },
                    seq,
                )?;
            }
        }
        Ok(())
    }

    /// The open order on this table, opening one (and seating the table) if
    /// there is none.
    fn ensure_running_order(&self, table_id: &str, actor: &StaffMember) -> Result<String, String> {
        if let Some(order) = self.running_order(table_id)? {
            return Ok(order.id);
        }
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM tables_dining WHERE id = ?1",
                params![table_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            return Err("Table not found".into());
        }
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO running_orders(id, table_id, status, opened_at, opened_by)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    id,
                    table_id,
                    RunningOrderStatus::Running.as_str(),
                    Local::now().to_rfc3339(),
                    actor.name
                ],
            )
            .map_err(|e| e.to_string())?;
        self.occupy_table(table_id)?;
        Ok(id)
    }

    /// KOT number, send time, and kitchen station for each ticket — order
    /// headers ("KOT 3 · 20:40") and reprint routing after the cart reloads
    /// (running lines do not store station_id; the ticket does).
    pub fn kot_heads(
        &self,
        kot_ids: &[String],
    ) -> Result<Vec<(String, i64, String, String)>, String> {
        let mut out = Vec::new();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, COALESCE(kot_no, 0), created_at, COALESCE(station_id, '')
                 FROM kot_tickets WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        for id in kot_ids {
            if let Ok(row) = stmt.query_row(params![id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            }) {
                out.push(row);
            }
        }
        Ok(out)
    }

    /// Kitchen station this KOT was sent to (empty = unassigned / default).
    ///
    /// **Paper rule:** `"Kitchen (no station)"` (empty station id) never gets
    /// a slip while the shop has kitchens. That is the Order desk meaning of
    /// no station — not a printer Settings override. Named kitchens still
    /// print on whatever device the owner mapped in Settings → Printers
    /// (bill printer for Grill, KOT device for the counter bill, etc.).
    /// A shop with no stations at all keeps paper on the unassigned/`kot:`
    /// route (else the bill printer), or it would get no KOT paper at all.
    pub fn station_gets_kot_paper(&self, station_id: &str) -> bool {
        !station_id.trim().is_empty()
            || self.list_stations().map(|s| s.is_empty()).unwrap_or(true)
    }

    /// [`Self::station_gets_kot_paper`] for a stored kitchen ticket.
    pub fn kot_gets_paper(&self, kot_id: &str) -> bool {
        let sid = self.station_id_for_kot(kot_id).unwrap_or_default();
        self.station_gets_kot_paper(&sid)
    }

    pub fn station_id_for_kot(&self, kot_id: &str) -> Result<String, String> {
        self.conn
            .query_row(
                "SELECT COALESCE(station_id, '') FROM kot_tickets WHERE id = ?1",
                params![kot_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Recovery print payload from the **stored** KOT — kitchen + dish lines +
    /// table label. Refuses unknown ids. Dish text comes from `running_lines`
    /// when present, otherwise from the ticket summary (counter KOTs). When
    /// `line_ids` is non-empty, only those running-line rows are printed (no
    /// summary fallback — the person picked specific dishes). Never trust the
    /// client for dish text or table name.
    pub fn kot_reprint_payload(
        &self,
        kot_id: &str,
        line_ids: &[String],
    ) -> Result<(String, i64, String, Vec<String>), String> {
        let id = kot_id.trim();
        if id.is_empty() {
            return Err("Missing KOT id".into());
        }
        let (station_id, summary, kot_no, table_id): (String, String, i64, String) = self
            .conn
            .query_row(
                "SELECT COALESCE(station_id, ''), COALESCE(summary, ''),
                        COALESCE(kot_no, 0), COALESCE(table_id, '')
                   FROM kot_tickets WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Unknown KOT: {id}"))?;
        let table_label = if table_id.is_empty() {
            String::new()
        } else {
            self.table_label(&table_id).unwrap_or_default()
        };
        let filter: Vec<&str> = line_ids
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        let mut items: Vec<String> = Vec::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT l.id, l.name, l.qty_milli, l.unit_label, l.note,
                            COALESCE(p.allergens, '')
                       FROM running_lines l
                       LEFT JOIN products p ON p.id = l.product_id
                      WHERE l.kot_id = ?1 AND l.cancelled = 0
                      ORDER BY l.seq, l.created_at",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (line_id, name, qty_milli, unit_label, note, allergens) =
                    row.map_err(|e| e.to_string())?;
                if !filter.is_empty() && !filter.iter().any(|want| *want == line_id) {
                    continue;
                }
                let qty = crate::domain::format_kot_qty(
                    qty_milli,
                    crate::domain::milli_to_whole_qty(qty_milli),
                    &unit_label,
                );
                let mut label = name;
                if !note.trim().is_empty() {
                    label.push_str(&format!(" ({})", note.trim()));
                }
                // The cook must see a dish's allergens on the ticket itself
                // (the old summary line carried them; the item rows did not).
                if !allergens.trim().is_empty() {
                    label.push_str(&format!(" [allergen: {}]", allergens.trim()));
                }
                items.push(format!("{label}|{qty}"));
            }
        }
        // Summary fallback only when the person did not pick specific dishes
        // (legacy / counter KOTs with no running_lines).
        if items.is_empty() && filter.is_empty() {
            let station_name = self
                .list_stations()
                .ok()
                .and_then(|ss| {
                    ss.into_iter()
                        .find(|s| s.id == station_id)
                        .map(|s| s.name)
                })
                .unwrap_or_default();
            items = super::kot_print_item_lines(&summary, &table_label, &station_name)
                .into_iter()
                .map(|l| super::kot_line_to_name_qty(&l))
                .collect();
        }
        Ok((station_id, kot_no, table_label, items))
    }

    /// Next KOT number for today (kitchens call tickets by number).
    fn next_kot_no(&self) -> Result<i64, String> {
        let key = format!("kot_seq_{}", Local::now().format("%Y-%m-%d"));
        let next = self
            .meta_get(&key)?
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0)
            + 1;
        self.meta_set(&key, &next.to_string())?;
        Ok(next)
    }

    fn insert_kot(
        &self,
        summary: &str,
        place: (&str, &str, &str),
        total_paise: i64,
        kind: &str,
        actor: &StaffMember,
    ) -> Result<String, String> {
        let (station_id, table_id, order_id) = place;
        let kot_id = new_id();
        self.conn
            .execute(
                "INSERT INTO kot_tickets(
                    id, sale_id, created_at, status, summary, branch_id, station_id,
                    table_id, total_paise, order_id, kot_no, kind, created_by
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    kot_id,
                    format!("prepay:{}", actor.id),
                    Local::now().to_rfc3339(),
                    KotStatus::New.as_str(),
                    summary,
                    self.active_branch_id()?,
                    station_id,
                    table_id,
                    total_paise,
                    order_id,
                    self.next_kot_no()?,
                    kind,
                    actor.name
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(kot_id)
    }

    pub(crate) fn table_label(&self, table_id: &str) -> Result<String, String> {
        Ok(self
            .conn
            .query_row(
                "SELECT name FROM tables_dining WHERE id = ?1",
                params![table_id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or_default())
    }

    pub(crate) fn table_area_label(&self, table_id: &str) -> Result<String, String> {
        Ok(self
            .conn
            .query_row(
                "SELECT COALESCE(area, '') FROM tables_dining WHERE id = ?1",
                params![table_id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or_default())
    }

    /// Send new lines to the kitchen: one KOT per station. With a table,
    /// promotes **pending** running lines (empty `kot_id`) onto KOTs — the
    /// ticket is already the Server order. Without a table (counter), only
    /// kitchen tickets are written from the draft. Held lines are skipped.
    /// Returns KOT ids to print. One unit of work: two devices sending to
    /// the same table take turns, so neither sends the other's lines nor
    /// finds "nothing new" because the other just sent them.
    pub fn send_kot(
        &self,
        draft: &SaleDraft,
        table_id: Option<&str>,
        actor: &StaffMember,
    ) -> Result<Vec<String>, String> {
        let table_id = table_id.filter(|t| !t.is_empty());
        // Person rights: refuse kitchens outside this user's allowed stations.
        // Empty station_id is "Kitchen (no station)" — no rights check, no paper.
        let feats = actor.effective_features();
        for line in draft.lines.iter().filter(|l| !l.kot_sent) {
            let sid = line.station_id.trim();
            if !sid.is_empty() && !feats.allows_kot_station(sid) {
                let name = self
                    .list_stations()
                    .ok()
                    .and_then(|ss| ss.into_iter().find(|s| s.id == sid).map(|s| s.name))
                    .unwrap_or_else(|| sid.to_string());
                return Err(format!("Not allowed to use kitchen: {name}"));
            }
        }
        self.in_transaction(|| {
            if let Some(tid) = table_id {
                let elsewhere = self.seat_draft_unsent(tid, draft, actor)?;
                // Dishes this ticket shows not sent that the books have
                // already, and nothing else on the table to send: answer
                // without a KOT, and without opening an order on the table.
                if !elsewhere.is_empty() {
                    let open = self.running_order(tid)?;
                    let waiting = match &open {
                        Some(order) => {
                            !self.pending_live_lines_filtered(&order.id, None, true)?.is_empty()
                        }
                        None => false,
                    };
                    if !waiting {
                        // Sent onto this order from another till: the kitchen
                        // has them, which is what this Send was for.
                        let in_kitchen = |l: &RunningLine| {
                            open.as_ref().is_some_and(|o| o.id == l.order_id)
                                && l.is_live()
                                && !l.kot_id.is_empty()
                        };
                        return if elsewhere.iter().all(in_kitchen) {
                            Ok(Vec::new())
                        } else {
                            Err("That item is no longer on the order".into())
                        };
                    }
                }
                // Key by product+note+comp — not product alone (two same dishes
                // to different kitchens must not collapse to the last pick).
                // Always record the cart's station — including "" when the
                // waiter put the dish on "Kitchen (no station)". Omitting
                // empty used to let send_kot_filtered fall back to the menu
                // station and print paper behind the Order button's back.
                let mut station_by_line = std::collections::HashMap::<String, String>::new();
                for line in draft.lines.iter().filter(|l| !l.kot_sent) {
                    station_by_line.insert(
                        kot_station_override_key(
                            &line.product_id,
                            &line.note,
                            line.line_total_paise == 0 && line.unit_price_paise > 0,
                        ),
                        line.station_id.trim().to_string(),
                    );
                }
                self.send_kot_filtered(tid, actor, None, true, &station_by_line)
            } else {
                self.send_kot_counter(draft, actor)
            }
        })
    }

    /// Before a table's KOT, put each dish on the ticket onto the order once.
    ///
    /// A pick puts the dish on the order straight away, with no note. Its
    /// note and options are written on the ticket afterwards, and reach the
    /// order only here. The ticket's lines were matched to the order's by
    /// dish and note alone, so a dish with a note matched nothing and was
    /// seated again: both went to the kitchen and onto the bill.
    ///
    /// Each ticket line now goes onto the line it already is, in three passes:
    /// 1. By id: the line the ticket names (loaded from the books, or named
    ///    after a pick on the shop device).
    /// 2. By dish and note: a line the ticket does not name yet; its note
    ///    and typed Unit @ go onto the matching pending line.
    /// 3. By its pick: the order's line of that dish with no note, which a
    ///    ticket that has not caught up does not name yet (an extra till
    ///    whose pick is still on its way back).
    ///
    /// The ticket's note, options and price go onto the line found (see
    /// [`Store::write_ticket_onto`]) in every pass. A ticket line found by
    /// none of these is seated as a new line.
    ///
    /// A line the ticket names that no longer waits on this table is not
    /// seated again: the books have it, sent first from another till (or
    /// the shop device), moved to another table, cancelled, or paid for.
    /// Seated as a new line, it was cooked and billed twice. Those lines
    /// come back as the books have them now. Only a named line that is off
    /// the books (taken off with − on another till) is looked for as one
    /// the ticket does not name: a dish is never left off a KOT for its id.
    fn seat_draft_unsent(
        &self,
        tid: &str,
        draft: &SaleDraft,
        actor: &StaffMember,
    ) -> Result<Vec<RunningLine>, String> {
        let unsent: Vec<(&str, crate::domain::CartLine)> = draft
            .lines
            .iter()
            .filter(|l| !l.kot_sent)
            .map(|l| {
                let qty_milli = if l.qty_milli > 0 {
                    l.qty_milli
                } else {
                    l.qty * 1000
                };
                let line = crate::domain::CartLine {
                    product_id: l.product_id.clone(),
                    name: l.name.clone(),
                    unit_price: Money(l.unit_price_paise),
                    qty: l.qty,
                    qty_milli,
                    unit_label: l.unit_label.clone(),
                    note: l.note.clone(),
                    base_unit_paise: l.unit_price_paise,
                    complimentary: l.line_total_paise == 0 && l.unit_price_paise > 0,
                    station_id: l.station_id.clone(),
                    ..Default::default()
                };
                (l.running_line_id.as_str(), line)
            })
            .collect();
        if unsent.is_empty() {
            return Ok(Vec::new());
        }
        // The table's open order, if it has one. Only a dish to seat opens
        // one (`seat_unsent_lines`): a ticket whose dishes all went another
        // way leaves a paid table free.
        let pending = match self.running_order(tid)? {
            Some(order) => self.pending_live_lines_filtered(&order.id, None, false)?,
            None => Vec::new(),
        };
        let mut claimed = std::collections::HashSet::<&str>::new();
        let mut to_seat = Vec::new();
        let mut elsewhere = Vec::new();
        // 1. By id.
        let mut unnamed = Vec::new();
        for (line_id, line) in unsent {
            if line_id.is_empty() {
                unnamed.push(line);
            } else if let Some(p) = pending.iter().find(|p| p.id == line_id) {
                claimed.insert(p.id.as_str());
                self.write_ticket_onto(p, line, &mut to_seat)?;
            } else if let Some(there) = self.find_running_line(line_id)? {
                elsewhere.push(there);
            } else {
                unnamed.push(line);
            }
        }
        // 2. By dish and note (same write as by id / by pick: a typed Unit @
        // on an unnamed extra-till line must reach the books, not only a note).
        let mut unmatched = Vec::new();
        for line in unnamed {
            let same = pending.iter().find(|p| {
                !claimed.contains(p.id.as_str())
                    && p.product_id == line.product_id
                    && p.note == line.note
                    && p.complimentary == line.complimentary
            });
            match same {
                Some(p) => {
                    claimed.insert(p.id.as_str());
                    self.write_ticket_onto(p, line, &mut to_seat)?;
                }
                None => unmatched.push(line),
            }
        }
        // 3. By its pick.
        for line in unmatched {
            let picked = pending.iter().find(|p| {
                !claimed.contains(p.id.as_str())
                    && !p.held
                    && !line.complimentary
                    && is_pick_line(p, &line.product_id)
            });
            match picked {
                Some(p) => {
                    claimed.insert(p.id.as_str());
                    self.write_ticket_onto(p, line, &mut to_seat)?;
                }
                None => to_seat.push(line),
            }
        }
        if !to_seat.is_empty() {
            self.seat_unsent_lines(tid, &to_seat, actor)?;
        }
        Ok(elsewhere)
    }

    /// The ticket's note (with its options) and unit price onto `pending`,
    /// the order's line that ticket line is. The quantity stays as the books
    /// have it: every + and − on a table's ticket went onto the order as it
    /// was pressed. If the order's line holds more than the ticket line
    /// (another till picked the same dish too), only the ticket line's
    /// quantity takes the new note and price: it goes to `to_seat` as a line
    /// of its own, and the rest stays as it was picked.
    fn write_ticket_onto(
        &self,
        pending: &RunningLine,
        ticket: crate::domain::CartLine,
        to_seat: &mut Vec<crate::domain::CartLine>,
    ) -> Result<(), String> {
        if pending.note == ticket.note && pending.unit_price_paise == ticket.unit_price.paise() {
            return Ok(());
        }
        if pending.qty_milli > ticket.qty_milli {
            self.conn
                .execute(
                    "UPDATE running_lines SET qty_milli = qty_milli - ?2, line_total_paise = -1
                      WHERE id = ?1 AND kot_id = ''",
                    params![pending.id, ticket.qty_milli],
                )
                .map_err(|e| e.to_string())?;
            to_seat.push(ticket);
            return Ok(());
        }
        self.conn
            .execute(
                "UPDATE running_lines SET note = ?2, unit_price_paise = ?3
                  WHERE id = ?1 AND kot_id = ''",
                params![pending.id, ticket.note, ticket.unit_price.paise()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn send_kot_counter(
        &self,
        draft: &SaleDraft,
        actor: &StaffMember,
    ) -> Result<Vec<String>, String> {
        self.assert_server_writer("Send a KOT")?;
        let stations = self.list_stations()?;
        let lines: Vec<_> = draft.lines.iter().filter(|l| !l.kot_sent).collect();
        if lines.is_empty() {
            return Err("Nothing new to send — tap items first".into());
        }
        let feats = actor.effective_features();
        let mut by_station: Vec<(String, Vec<&crate::domain::SaleLine>)> = Vec::new();
        for line in &lines {
            // Cart/draft station only — empty means "Kitchen (no station)",
            // not "look up the menu again" (that reprinted after Don't use).
            let station_id = line.station_id.trim().to_string();
            if !station_id.is_empty() && !feats.allows_kot_station(&station_id) {
                let name = stations
                    .iter()
                    .find(|s| s.id == station_id)
                    .map(|s| s.name.as_str())
                    .unwrap_or(station_id.as_str());
                return Err(format!("Not allowed to use kitchen: {name}"));
            }
            match by_station.iter_mut().find(|(sid, _)| *sid == station_id) {
                Some((_, items)) => items.push(line),
                None => by_station.push((station_id, vec![line])),
            }
        }
        let mut kot_ids = Vec::new();
        for (station_id, items) in &by_station {
            let head = stations
                .iter()
                .find(|s| s.id == *station_id)
                .map(|s| format!("[{}] ", s.name))
                .unwrap_or_default();
            let summary = items.iter().map(|l| kot_line_label(l)).collect::<Vec<_>>().join(", ");
            let total: i64 = items.iter().map(|l| l.line_total_paise).sum();
            let kot_id = self.insert_kot(
                &format!("{head}{summary}"),
                (station_id, "", ""),
                total,
                "kot",
                actor,
            )?;
            kot_ids.push(kot_id);
        }
        self.audit(actor, "kot.send", &format!("{} ticket(s)", kot_ids.len()))?;
        Ok(kot_ids)
    }

    /// Seat a fixed-combo parent at combo price and held component lines
    /// (they print only when the combo KOT fires).
    pub fn seat_fixed_combo(
        &self,
        table_id: &str,
        parent_product_id: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Seat combo")?;
        let schemes = self.list_schemes()?;
        let scheme = schemes
            .iter()
            .find(|s| {
                s.active
                    && s.kind == crate::schemes::SchemeKind::Combo
                    && s.trigger_json.contains(parent_product_id)
            })
            .ok_or_else(|| "No fixed combo scheme for that item".to_string())?;
        let trigger: crate::schemes::ComboTrigger =
            serde_json::from_str(&scheme.trigger_json).unwrap_or_default();
        let reward: crate::schemes::ComboReward =
            serde_json::from_str(&scheme.reward_json).unwrap_or_default();
        let parent = self
            .get_product(parent_product_id)?
            .ok_or_else(|| "Combo item not found".to_string())?;
        let order_id = self.ensure_running_order(table_id, actor)?;
        let parent_id = new_id();
        let price = if reward.price_paise > 0 {
            reward.price_paise
        } else {
            parent.price.paise()
        };
        let seq = self.next_line_seq(&order_id)?;
        self.insert_running_line(
            &RunningLine {
                id: parent_id.clone(),
                order_id: order_id.clone(),
                product_id: parent.id.clone(),
                name: parent.name.clone(),
                unit_price_paise: price,
                qty_milli: 1000,
                unit_label: parent.unit_label.clone(),
                note: format!("Scheme: {}", scheme.name),
                created_at: Local::now().to_rfc3339(),
                created_by: actor.name.clone(),
                ..Default::default()
            },
            seq,
        )?;
        let mut seq = seq + 1;
        for comp in &trigger.components {
            let Some(p) = self.get_product(&comp.product_id)? else {
                continue;
            };
            self.insert_running_line(
                &RunningLine {
                    id: new_id(),
                    order_id: order_id.clone(),
                    product_id: p.id.clone(),
                    name: p.name.clone(),
                    unit_price_paise: p.price.paise(),
                    qty_milli: comp.qty.max(1) * 1000,
                    unit_label: p.unit_label.clone(),
                    note: format!("combo:{parent_id}"),
                    complimentary: true,
                    held: true,
                    created_at: Local::now().to_rfc3339(),
                    created_by: actor.name.clone(),
                    ..Default::default()
                },
                seq,
            )?;
            seq += 1;
        }
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?1 WHERE id = ?2",
                params![TableStatus::Occupied.as_str(), table_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Send pending lines; optionally only one course. When sending a combo
    /// parent, its held `combo:<parent>` components are unheld and included.
    pub fn send_kot_filtered(
        &self,
        table_id: &str,
        actor: &StaffMember,
        course: Option<i64>,
        skip_held: bool,
        // Overrides keyed by `kot_station_override_key` (not bare product id).
        station_by_line: &std::collections::HashMap<String, String>,
    ) -> Result<Vec<String>, String> {
        self.assert_server_writer("Send a KOT")?;
        let tid = table_id.trim();
        if tid.is_empty() {
            return Err("Nothing new to send — tap items first".into());
        }
        let order_id = self.ensure_running_order(tid, actor)?;
        // Fire combo components that belong to parents about to send.
        let parents: Vec<String> = self
            .pending_live_lines_filtered(&order_id, course, skip_held)?
            .into_iter()
            .map(|l| l.id)
            .collect();
        for pid in &parents {
            self.conn
                .execute(
                    "UPDATE running_lines SET held = 0
                      WHERE order_id = ?1 AND kot_id = '' AND held = 1
                        AND note = ?2",
                    params![order_id, format!("combo:{pid}")],
                )
                .map_err(|e| e.to_string())?;
        }
        let mut pending = self.pending_live_lines_filtered(&order_id, course, skip_held)?;
        // Include just-unheld combo components even when skip_held (they match note).
        if skip_held {
            let have: std::collections::HashSet<_> = pending.iter().map(|l| l.id.clone()).collect();
            let extra: Vec<_> = self
                .running_lines(&order_id)?
                .into_iter()
                .filter(|l| {
                    l.is_live()
                        && l.kot_id.is_empty()
                        && !l.held
                        && parents.iter().any(|p| l.note == format!("combo:{p}"))
                        && !have.contains(&l.id)
                })
                .collect();
            pending.extend(extra);
        }
        if pending.is_empty() {
            return Err("Nothing new to send — tap items first".into());
        }
        let table_prefix = format!("{} · ", self.table_label(tid)?);
        let stations = self.list_stations()?;
        let mut by_station: Vec<(String, Vec<RunningLine>)> = Vec::new();
        for line in pending {
            let key = kot_station_override_key(
                &line.product_id,
                &line.note,
                line.complimentary,
            );
            // Key present (even with "") wins — that is the Order desk pick.
            // Missing key → menu station (Fire course / paths without a draft).
            let station_id = if let Some(sid) = station_by_line.get(&key) {
                sid.clone()
            } else {
                self.get_product(&line.product_id)
                    .ok()
                    .flatten()
                    .map(|p| p.station_id)
                    .unwrap_or_default()
            };
            if !station_id.is_empty()
                && !actor.effective_features().allows_kot_station(&station_id)
            {
                let name = stations
                    .iter()
                    .find(|s| s.id == station_id)
                    .map(|s| s.name.as_str())
                    .unwrap_or(station_id.as_str());
                return Err(format!("Not allowed to use kitchen: {name}"));
            }
            match by_station.iter_mut().find(|(sid, _)| *sid == station_id) {
                Some((_, items)) => items.push(line),
                None => by_station.push((station_id, vec![line])),
            }
        }
        let mut kot_ids = Vec::new();
        for (station_id, items) in &by_station {
            let head = stations
                .iter()
                .find(|s| s.id == *station_id)
                .map(|s| format!("[{}] ", s.name))
                .unwrap_or_default();
            let summary = items
                .iter()
                .map(|l| {
                    let qty = crate::domain::format_kot_qty(l.qty_milli, 0, &l.unit_label);
                    let allergens = self
                        .product_allergens(&l.product_id)
                        .unwrap_or_default();
                    let mut s = if l.note.is_empty() || l.note.starts_with("combo:") || l.note.starts_with("Scheme:")
                    {
                        format!("{qty}× {}", l.name)
                    } else {
                        format!("{qty}× {} ({})", l.name, l.note)
                    };
                    if !allergens.is_empty() {
                        s.push_str(&format!(" [allergen: {allergens}]"));
                    }
                    s
                })
                .collect::<Vec<_>>()
                .join(", ");
            let total: i64 = items.iter().map(|l| l.billed_paise()).sum();
            let kot_id = self.insert_kot(
                &format!("{table_prefix}{head}{summary}"),
                (station_id, tid, &order_id),
                total,
                "kot",
                actor,
            )?;
            for l in items {
                self.conn
                    .execute(
                        "UPDATE running_lines SET kot_id = ?2, held = 0 WHERE id = ?1 AND kot_id = ''",
                        params![l.id, kot_id],
                    )
                    .map_err(|e| e.to_string())?;
            }
            kot_ids.push(kot_id);
        }
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'running', printed_at = ''
                  WHERE id = ?1 AND status = 'printed'",
                params![order_id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?1 WHERE id = ?2",
                params![TableStatus::Occupied.as_str(), tid],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "kot.send",
            &format!("{table_prefix}{} ticket(s)", kot_ids.len()),
        )?;
        Ok(kot_ids)
    }

    /// Cancel a line the kitchen already has — all of it, or `qty_milli` of
    /// it. Nothing is deleted: the cancelled quantity stays on the order with
    /// the reason, whether the kitchen had already cooked it (wastage), who
    /// asked and who approved; the kitchen gets a cancellation ticket.
    /// Returns that ticket's id (for printing).
    pub fn cancel_running_line(
        &self,
        line_id: &str,
        qty_milli: Option<i64>,
        reason: &str,
        prepared: bool,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<String, String> {
        self.assert_server_writer("Cancel an item")?;
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Say why it is cancelled (e.g. guest changed mind, out of stock)".into());
        }
        let approver = self.check_right(actor, Right::CancelSentItem, approval_pin)?;
        let line = self.running_line(line_id)?;
        if line.cancelled {
            return Err("Already cancelled".into());
        }
        let cancel_qty = qty_milli.unwrap_or(line.qty_milli);
        if cancel_qty <= 0 || cancel_qty > line.qty_milli {
            return Err("Cancel between 1 and the quantity sent".into());
        }
        let approved_by = approver.as_ref().map(|a| a.name.clone()).unwrap_or_default();
        let now = Local::now().to_rfc3339();
        // Line mark + cancel ticket are one unit: a failed insert must not
        // leave the dish cancelled with no kitchen slip.
        self.in_transaction(|| {
            let cancelled_id = if cancel_qty == line.qty_milli {
                self.conn
                    .execute(
                        "UPDATE running_lines
                            SET cancelled = 1, reason = ?2, prepared = ?3, changed_by = ?4,
                                approved_by = ?5
                          WHERE id = ?1",
                        params![line.id, reason, prepared as i64, actor.name, approved_by],
                    )
                    .map_err(|e| e.to_string())?;
                line.id.clone()
            } else {
                // Part of a line: the rest keeps cooking, the cancelled part
                // becomes its own (cancelled) line right after it. An Applied
                // total typed for the whole line goes: it was for the old
                // quantity, and kept, the rest was billed at it.
                self.conn
                    .execute(
                        "UPDATE running_lines SET qty_milli = qty_milli - ?2, line_total_paise = -1
                          WHERE id = ?1",
                        params![line.id, cancel_qty],
                    )
                    .map_err(|e| e.to_string())?;
                let seq: i64 = self
                    .conn
                    .query_row(
                        "SELECT seq FROM running_lines WHERE id = ?1",
                        params![line.id],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                let part = RunningLine {
                    id: new_id(),
                    qty_milli: cancel_qty,
                    cancelled: true,
                    reason: reason.to_string(),
                    prepared,
                    changed_by: actor.name.clone(),
                    approved_by: approved_by.clone(),
                    created_at: now.clone(),
                    ..line.clone()
                };
                self.insert_running_line(&part, seq)?;
                part.id
            };
            let (table_id, station_id): (String, String) = self
                .conn
                .query_row(
                    "SELECT o.table_id, COALESCE(k.station_id, '')
                       FROM running_orders o
                       LEFT JOIN kot_tickets k ON k.id = ?2
                      WHERE o.id = ?1",
                    params![line.order_id, line.kot_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|e| e.to_string())?;
            let qty = crate::domain::format_qty_display(
                cancel_qty,
                crate::domain::milli_to_whole_qty(cancel_qty),
                &line.unit_label,
            );
            let kot_id = self.insert_kot(
                &format!(
                    "{} · CANCEL {qty} {} — {reason}",
                    self.table_label(&table_id)?,
                    line.name
                ),
                (&station_id, &table_id, &line.order_id),
                0,
                "cancel",
                actor,
            )?;
            self.audit(
                actor,
                "kot.cancel_item",
                &format!(
                    "{qty} {} · {reason} · {} · approved by {}",
                    line.name,
                    if prepared {
                        "already cooked (wastage)"
                    } else {
                        "not cooked"
                    },
                    if approved_by.is_empty() {
                        actor.name.as_str()
                    } else {
                        approved_by.as_str()
                    }
                ),
            )?;
            let _ = cancelled_id;
            // Everything sent is cancelled: no food, no bill — the table frees
            // instead of staying "Eating" with an empty order.
            if let Some(order) = self.running_order(&table_id)?
                && order.live_lines().next().is_none()
            {
                self.close_order_without_sale(&order, actor, "table.release_all_cancelled")?;
            }
            Ok(kot_id)
        })
    }

    /// Cancel several sent lines in one go — one approval, one cancel slip per
    /// kitchen (not one slip per dish). Full-line cancel only (no partial qty).
    /// Returns the cancelled rows shaped like [`Self::cancelled_kot_lines`] for
    /// the batch print path.
    pub fn cancel_running_lines_batch(
        &self,
        line_ids: &[String],
        reason: &str,
        prepared: bool,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<Vec<(String, String, String, String)>, String> {
        self.assert_server_writer("Cancel items")?;
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Say why it is cancelled (e.g. guest changed mind, out of stock)".into());
        }
        if line_ids.is_empty() {
            return Err("Mark one or more sent dishes first".into());
        }
        let mut unique: Vec<String> = Vec::new();
        for id in line_ids {
            let id = id.trim();
            if id.is_empty() {
                continue;
            }
            if !unique.iter().any(|u| u == id) {
                unique.push(id.to_string());
            }
        }
        if unique.is_empty() {
            return Err("Mark one or more sent dishes first".into());
        }
        let approver = self.check_right(actor, Right::CancelSentItem, approval_pin)?;
        let approved_by = approver.as_ref().map(|a| a.name.clone()).unwrap_or_default();
        self.in_transaction(|| {
            let mut order_id = String::new();
            let mut table_id = String::new();
            let mut area_label = String::new();
            // station_id → item display lines
            let mut by_station: Vec<(String, Vec<String>)> = Vec::new();
            let mut printed_rows: Vec<(String, String, String, String)> = Vec::new();
            for line_id in &unique {
                let line = self.running_line(line_id)?;
                if line.cancelled {
                    return Err(format!("{} is already cancelled", line.name));
                }
                if order_id.is_empty() {
                    order_id = line.order_id.clone();
                } else if line.order_id != order_id {
                    return Err("Marked dishes must be on the same open order".into());
                }
                self.conn
                    .execute(
                        "UPDATE running_lines
                            SET cancelled = 1, reason = ?2, prepared = ?3, changed_by = ?4,
                                approved_by = ?5
                          WHERE id = ?1",
                        params![line.id, reason, prepared as i64, actor.name, approved_by],
                    )
                    .map_err(|e| e.to_string())?;
                let (tid, station_id, area): (String, String, String) = self
                    .conn
                    .query_row(
                        "SELECT o.table_id, COALESCE(k.station_id, ''), COALESCE(t.area, '')
                           FROM running_orders o
                           LEFT JOIN kot_tickets k ON k.id = ?2
                           LEFT JOIN tables_dining t ON t.id = o.table_id
                          WHERE o.id = ?1",
                        params![line.order_id, line.kot_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .map_err(|e| e.to_string())?;
                if table_id.is_empty() {
                    table_id = tid.clone();
                }
                if area_label.is_empty() && !area.is_empty() {
                    area_label = area.clone();
                }
                // Same `name|qty` shape as cancelled_kot_lines / kot_reprint —
                // so KotSlipFormat can split Item and Qty into columns.
                let qty = crate::domain::format_kot_qty(
                    line.qty_milli,
                    crate::domain::milli_to_whole_qty(line.qty_milli),
                    &line.unit_label,
                );
                let note = line.note.trim();
                let item = if note.is_empty()
                    || note.starts_with("combo:")
                    || note.starts_with("Scheme:")
                {
                    format!("{}|{qty}", line.name)
                } else {
                    format!("{} ({note})|{qty}", line.name)
                };
                match by_station.iter_mut().find(|(sid, _)| sid == &station_id) {
                    Some((_, items)) => items.push(item.clone()),
                    None => by_station.push((station_id.clone(), vec![item.clone()])),
                }
                printed_rows.push((station_id, item, tid, area));
                self.audit(
                    actor,
                    "kot.cancel_item",
                    &format!(
                        "{qty} {} · {reason} · {} · approved by {} · batch",
                        line.name,
                        if prepared {
                            "already cooked (wastage)"
                        } else {
                            "not cooked"
                        },
                        if approved_by.is_empty() {
                            actor.name.as_str()
                        } else {
                            approved_by.as_str()
                        }
                    ),
                )?;
            }
            let place = self.table_label(&table_id)?;
            for (station_id, items) in &by_station {
                let summary = format!(
                    "{} · CANCEL {} — {reason}",
                    place,
                    items.join(" · ")
                );
                let _ = self.insert_kot(
                    &summary,
                    (station_id, &table_id, &order_id),
                    0,
                    "cancel",
                    actor,
                )?;
            }
            if let Some(order) = self.running_order(&table_id)?
                && order.live_lines().next().is_none()
            {
                self.close_order_without_sale(&order, actor, "table.release_all_cancelled")?;
            }
            Ok(printed_rows)
        })
    }

    /// Cancelled dishes still on this open order (kept for audit; not on the bill).
    /// Each row: `(station_id, name|qty line, table_id, area_label)`.
    pub fn cancelled_kot_lines(
        &self,
        order_id: &str,
    ) -> Result<Vec<(String, String, String, String)>, String> {
        let oid = order_id.trim();
        if oid.is_empty() {
            return Ok(Vec::new());
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT l.name, l.qty_milli, l.unit_label, l.note,
                        COALESCE(k.station_id, ''), COALESCE(o.table_id, ''),
                        COALESCE(t.area, '')
                   FROM running_lines l
                   JOIN running_orders o ON o.id = l.order_id
                   LEFT JOIN kot_tickets k ON k.id = l.kot_id
                   LEFT JOIN tables_dining t ON t.id = o.table_id
                  WHERE l.order_id = ?1 AND l.cancelled = 1
                  ORDER BY l.seq, l.created_at",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![oid], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (name, qty_milli, unit_label, note, station_id, table_id, area) =
                row.map_err(|e| e.to_string())?;
            let qty = crate::domain::format_kot_qty(
                qty_milli,
                crate::domain::milli_to_whole_qty(qty_milli),
                &unit_label,
            );
            let labeled = if note.is_empty()
                || note.starts_with("combo:")
                || note.starts_with("Scheme:")
            {
                format!("{name}|{qty}")
            } else {
                format!("{name} ({note})|{qty}")
            };
            out.push((station_id, labeled, table_id, area));
        }
        Ok(out)
    }

    /// Persist unit @ and Applied for an open table line (survives Print bill).
    pub fn set_running_line_pricing(
        &self,
        line_id: &str,
        unit_price_paise: i64,
        line_total_paise: i64,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change a bill")?;
        if unit_price_paise < 0 {
            return Err("Unit price cannot be negative".into());
        }
        if line_total_paise < -1 {
            return Err("Invalid line total".into());
        }
        let line = self.running_line(line_id)?;
        if line.cancelled {
            return Err("A cancelled item is not on the bill".into());
        }
        self.conn
            .execute(
                "UPDATE running_lines
                    SET unit_price_paise = ?2, line_total_paise = ?3
                  WHERE id = ?1",
                params![line_id, unit_price_paise, line_total_paise],
            )
            .map_err(|e| e.to_string())?;
        let currency = self.locale_settings()?.currency;
        let applied = if line_total_paise >= 0 {
            crate::locale::format_money(line_total_paise, &currency)
        } else {
            "unit×qty".into()
        };
        self.audit(
            actor,
            "bill.line_pricing",
            &format!(
                "{} @{} · applied {}",
                line.name,
                crate::locale::format_money(unit_price_paise, &currency),
                applied
            ),
        )?;
        Ok(())
    }

    /// Give a sent line free (NC) or charge it again. Kept at its real item,
    /// quantity and value so reports show what was given away.
    pub fn set_running_line_complimentary(
        &self,
        line_id: &str,
        on: bool,
        reason: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Change a bill")?;
        let reason = reason.trim();
        if on && reason.is_empty() {
            return Err("Say why it is complimentary (e.g. owner's guest, late food)".into());
        }
        let approver = self.check_right(actor, Right::Complimentary, approval_pin)?;
        let line = self.running_line(line_id)?;
        if line.cancelled {
            return Err("A cancelled item is not on the bill".into());
        }
        let approved_by = approver.map(|a| a.name).unwrap_or_default();
        self.conn
            .execute(
                "UPDATE running_lines
                    SET complimentary = ?2, reason = ?3, changed_by = ?4, approved_by = ?5
                  WHERE id = ?1",
                params![
                    line.id,
                    on as i64,
                    if on { reason } else { "" },
                    actor.name,
                    approved_by
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            if on { "bill.complimentary" } else { "bill.charge_again" },
            &format!(
                "{} · {} · value {}{}",
                line.name,
                reason,
                crate::locale::format_money(line.value_paise(), &self.locale_settings()?.currency),
                if approved_by.is_empty() { String::new() } else { format!(" · approved by {approved_by}") }
            ),
        )?;
        Ok(())
    }

    // —— Orders with no table (Counter, Takeaway, Delivery) ——
    //
    // Such an order lives in the till's cart until it is paid (it has no
    // running order). What a table's order gets from its running lines —
    // cancel after KOT with a kitchen slip, NC, moving to a table — is
    // written here so the books, the kitchen and the reports see it the
    // same way. Cancelled and NC dishes are kept as running lines on a
    // closed record order with no table, so "Cancelled after KOT" and
    // "Complimentary (NC)" count them like a table's.

    /// A closed order with no table that only holds cancel / NC records.
    fn counter_record_order(&self, actor: &StaffMember) -> Result<String, String> {
        let id = new_id();
        let now = Local::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO running_orders(id, table_id, status, opened_at, opened_by, closed_at)
                 VALUES(?1, '', 'closed', ?2, ?3, ?2)",
                params![id, now, actor.name],
            )
            .map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// Cancel dishes of an order with no table that the kitchen already
    /// has. `lines` are the till's lines with the quantity to cancel; `place`
    /// names the order on the slip ("Counter", "Takeaway"). One cancel slip
    /// per kitchen. Returns the slips' KOT ids, for printing.
    pub fn cancel_counter_lines(
        &self,
        lines: &[RunningLine],
        reason: &str,
        prepared: bool,
        place: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<Vec<String>, String> {
        self.assert_server_writer("Cancel an item")?;
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Say why it is cancelled (e.g. guest changed mind, out of stock)".into());
        }
        if lines.is_empty() {
            return Err("Pick an item first".into());
        }
        if lines.iter().any(|l| l.qty_milli <= 0 || l.kot_id.trim().is_empty()) {
            return Err("Cancel between 1 and the quantity sent".into());
        }
        let approver = self.check_right(actor, Right::CancelSentItem, approval_pin)?;
        let approved_by = approver.as_ref().map(|a| a.name.clone()).unwrap_or_default();
        let now = Local::now().to_rfc3339();
        self.in_transaction(|| {
            let order_id = self.counter_record_order(actor)?;
            let mut by_station: Vec<(String, Vec<String>)> = Vec::new();
            for (seq, line) in lines.iter().enumerate() {
                self.insert_running_line(
                    &RunningLine {
                        id: new_id(),
                        order_id: order_id.clone(),
                        cancelled: true,
                        complimentary: false,
                        reason: reason.to_string(),
                        prepared,
                        changed_by: actor.name.clone(),
                        approved_by: approved_by.clone(),
                        created_at: now.clone(),
                        created_by: actor.name.clone(),
                        held: false,
                        ..line.clone()
                    },
                    seq as i64,
                )?;
                let qty = crate::domain::format_qty_display(
                    line.qty_milli,
                    crate::domain::milli_to_whole_qty(line.qty_milli),
                    &line.unit_label,
                );
                let item = format!("{qty} {}", line.name);
                let station = line.station_id.trim().to_string();
                match by_station.iter_mut().find(|(s, _)| *s == station) {
                    Some((_, items)) => items.push(item.clone()),
                    None => by_station.push((station, vec![item.clone()])),
                }
                self.audit(
                    actor,
                    "kot.cancel_item",
                    &format!(
                        "{item} · {place} · {reason} · {} · approved by {}",
                        if prepared {
                            "already cooked (wastage)"
                        } else {
                            "not cooked"
                        },
                        if approved_by.is_empty() {
                            actor.name.as_str()
                        } else {
                            approved_by.as_str()
                        }
                    ),
                )?;
            }
            let mut kots = Vec::new();
            for (station, items) in &by_station {
                kots.push(self.insert_kot(
                    &format!("{place} · CANCEL {} — {reason}", items.join(", ")),
                    (station, "", ""),
                    0,
                    "cancel",
                    actor,
                )?);
            }
            Ok(kots)
        })
    }

    /// Make a dish of an order with no table complimentary (NC), or charge
    /// it again. The till marks its own line; this checks the right, keeps
    /// the record for the NC report and the audit.
    pub fn set_counter_line_complimentary(
        &self,
        line: &RunningLine,
        on: bool,
        reason: &str,
        place: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Change a bill")?;
        let reason = reason.trim();
        if on && reason.is_empty() {
            return Err("Say why it is complimentary (e.g. owner's guest, late food)".into());
        }
        let approver = self.check_right(actor, Right::Complimentary, approval_pin)?;
        let approved_by = approver.map(|a| a.name).unwrap_or_default();
        self.in_transaction(|| {
            if on {
                let order_id = self.counter_record_order(actor)?;
                self.insert_running_line(
                    &RunningLine {
                        id: new_id(),
                        order_id,
                        cancelled: false,
                        complimentary: true,
                        reason: reason.to_string(),
                        changed_by: actor.name.clone(),
                        approved_by: approved_by.clone(),
                        created_at: Local::now().to_rfc3339(),
                        created_by: actor.name.clone(),
                        held: false,
                        ..line.clone()
                    },
                    0,
                )?;
            } else {
                // Charged again: the NC record goes, as a table line's flag would.
                self.conn
                    .execute(
                        "DELETE FROM running_lines WHERE id = (
                             SELECT l.id FROM running_lines l
                               JOIN running_orders o ON o.id = l.order_id
                              WHERE o.table_id = '' AND o.status = 'closed'
                                AND l.complimentary = 1 AND l.cancelled = 0
                                AND l.kot_id = ?1 AND l.product_id = ?2
                              ORDER BY l.created_at DESC LIMIT 1)",
                        params![line.kot_id, line.product_id],
                    )
                    .map_err(|e| e.to_string())?;
            }
            self.audit(
                actor,
                if on { "bill.complimentary" } else { "bill.charge_again" },
                &format!(
                    "{} · {place} · {} · value {}{}",
                    line.name,
                    reason,
                    crate::locale::format_money(line.value_paise(), &self.locale_settings()?.currency),
                    if approved_by.is_empty() {
                        String::new()
                    } else {
                        format!(" · approved by {approved_by}")
                    }
                ),
            )?;
            Ok(())
        })
    }

    /// An order with no table goes to a table (the guests sat down, or one
    /// dish belongs to a table). `mode` says what the target must be, as
    /// Move / merge does for a table: [`CounterSeat::Move`] needs a free
    /// table, [`CounterSeat::Merge`] a running one, [`CounterSeat::Line`]
    /// (one dish) either. Sent dishes keep their KOT; new ones wait on the
    /// table for Send KOT. A whole order's kitchen tickets follow it, and
    /// its parked draft (if it was one) closes.
    pub fn counter_order_to_table(
        &self,
        table_id: &str,
        lines: &[crate::domain::CartLine],
        mode: CounterSeat,
        draft_id: Option<&str>,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Move items")?;
        self.check_right(actor, Right::MoveTable, approval_pin)?;
        let lines: Vec<_> = lines.iter().filter(|l| l.qty_milli > 0).collect();
        if lines.is_empty() {
            return Err("Pick the items to move".into());
        }
        if let Some(l) = lines.iter().find(|l| l.is_sent() && l.kot_id == "queued") {
            return Err(format!("{} is waiting to send — it can be changed once the kitchen has it", l.name));
        }
        let label = self.table_label(table_id)?;
        if label.is_empty() {
            return Err("Table not found".into());
        }
        let busy = self.running_order(table_id)?;
        match mode {
            CounterSeat::Move if busy.is_some() => {
                return Err("That table is running — use Merge into it to join two tables".into());
            }
            CounterSeat::Merge if busy.is_none() => {
                return Err(
                    "That table is free — use Move here, or Merge into it on a running table".into(),
                );
            }
            _ => {}
        }
        self.in_transaction(|| {
            let order_id = self.ensure_running_order(table_id, actor)?;
            let now = Local::now().to_rfc3339();
            let mut kot_ids: Vec<String> = Vec::new();
            for line in lines.iter().filter(|l| l.is_sent()) {
                let seq = self.next_line_seq(&order_id)?;
                let applied = line.applied_total().paise();
                let actual = line.actual_total().paise();
                self.insert_running_line(
                    &RunningLine {
                        id: new_id(),
                        order_id: order_id.clone(),
                        kot_id: line.kot_id.clone(),
                        product_id: line.product_id.clone(),
                        name: line.name.clone(),
                        unit_price_paise: line.unit_price.paise(),
                        line_total_paise: if line.complimentary || applied == actual {
                            -1
                        } else {
                            applied
                        },
                        qty_milli: line.qty_milli,
                        unit_label: line.unit_label.clone(),
                        note: line.kitchen_note(),
                        complimentary: line.complimentary,
                        created_at: now.clone(),
                        created_by: actor.name.clone(),
                        station_id: line.station_id.clone(),
                        ..Default::default()
                    },
                    seq,
                )?;
                if !kot_ids.contains(&line.kot_id) {
                    kot_ids.push(line.kot_id.clone());
                }
            }
            let unsent: Vec<crate::domain::CartLine> =
                lines.iter().filter(|l| !l.is_sent()).map(|l| (*l).clone()).collect();
            if !unsent.is_empty() {
                self.seat_unsent_lines(table_id, &unsent, actor)?;
            }
            if mode != CounterSeat::Line {
                // The kitchen sees the table on the order's tickets now.
                for kot in &kot_ids {
                    self.conn
                        .execute(
                            "UPDATE kot_tickets SET table_id = ?2, order_id = ?3
                              WHERE id = ?1 AND COALESCE(order_id, '') = ''",
                            params![kot, table_id, order_id],
                        )
                        .map_err(|e| e.to_string())?;
                }
            }
            // More on the bill: a printed bill needs printing again.
            self.conn
                .execute(
                    "UPDATE running_orders SET status = 'running', printed_at = '' WHERE id = ?1",
                    params![order_id],
                )
                .map_err(|e| e.to_string())?;
            if busy.is_some() {
                self.conn
                    .execute(
                        "UPDATE tables_dining SET status = ?2 WHERE id = ?1",
                        params![table_id, TableStatus::Occupied.as_str()],
                    )
                    .map_err(|e| e.to_string())?;
            }
            if let Some(id) = draft_id.filter(|id| !id.trim().is_empty()) {
                // Already gone is fine: the order is on the table either way.
                let _ = self.discard_counter_draft(id, actor);
            }
            self.audit(
                actor,
                if mode == CounterSeat::Line { "table.move_items" } else { "table.move" },
                &format!("{} item(s) · no table → {label}", lines.len()),
            )?;
            Ok(())
        })
    }

    /// Move some sent lines to another table's order (guest moved, wrong
    /// table punched). The kitchen tickets stay as they were.
    pub fn move_running_lines(
        &self,
        line_ids: &[String],
        to_table_id: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Move items")?;
        if line_ids.is_empty() {
            return Err("Pick the items to move".into());
        }
        self.check_right(actor, Right::MoveTable, approval_pin)?;
        self.move_lines(line_ids, to_table_id, actor)
    }

    /// The move itself, after the caller decided it may happen.
    fn move_lines(&self, line_ids: &[String], to_table_id: &str, actor: &StaffMember) -> Result<(), String> {
        let first = self.running_line(&line_ids[0])?;
        let from_table: String = self
            .conn
            .query_row(
                "SELECT table_id FROM running_orders WHERE id = ?1",
                params![first.order_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if from_table == to_table_id {
            return Err("Pick a different table".into());
        }
        let to_order = self.ensure_running_order(to_table_id, actor)?;
        let start_seq = self.next_line_seq(&to_order)?;
        for (offset, id) in line_ids.iter().enumerate() {
            let line = self.running_line(id)?;
            if line.order_id != first.order_id {
                return Err("Move items from one table at a time".into());
            }
            self.conn
                .execute(
                    "UPDATE running_lines SET order_id = ?2, seq = ?3 WHERE id = ?1",
                    params![id, to_order, start_seq + offset as i64],
                )
                .map_err(|e| e.to_string())?;
        }
        self.release_if_empty(&from_table, actor)?;
        self.audit(
            actor,
            "table.move_items",
            &format!(
                "{} item(s) {} → {}",
                line_ids.len(),
                self.table_label(&from_table)?,
                self.table_label(to_table_id)?
            ),
        )?;
        Ok(())
    }

    /// The kitchen's all-day view: how much of each dish is still to cook
    /// over every ticket not yet ready (tables' running orders and counter
    /// orders), most first. Quantities in thousandths.
    pub fn kitchen_all_day(&self) -> Result<Vec<(String, i64)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT name, SUM(q) FROM (
                     SELECT name, qty_milli AS q FROM running_lines
                      WHERE cancelled = 0 AND kot_id IN (
                            SELECT id FROM kot_tickets
                             WHERE status IN ('new', 'preparing') AND kind = 'kot')
                     UNION ALL
                     SELECT name, qty_milli AS q FROM sale_lines
                      WHERE sale_id IN (
                            SELECT DISTINCT sale_id FROM kot_tickets
                             WHERE status IN ('new', 'preparing') AND kind = 'kot'
                               AND COALESCE(order_id, '') = '')
                 ) GROUP BY name ORDER BY SUM(q) DESC, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    /// Split a table's bill: the picked lines (what one guest pays for) go
    /// to a separate bill on a companion table beside it — "D3/2" in D3's
    /// area — which is printed and paid on its own and disappears once paid
    /// ([`Self::tidy_split_tables`]). Nothing changes for the kitchen or the
    /// money, so no right is needed. Returns the companion table.
    pub fn split_running_lines(&self, line_ids: &[String], actor: &StaffMember) -> Result<DiningTable, String> {
        self.assert_server_writer("Split the bill")?;
        if line_ids.is_empty() {
            return Err("Pick the items for the separate bill".into());
        }
        let first = self.running_line(&line_ids[0])?;
        let from_table: String = self
            .conn
            .query_row(
                "SELECT table_id FROM running_orders WHERE id = ?1",
                params![first.order_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let order = self.running_order(&from_table)?.ok_or("That table has no open bill")?;
        let live = order.live_lines().count();
        if line_ids.len() >= live {
            return Err("Leave at least one item on this bill".into());
        }
        let tables = self.list_tables()?;
        let from = tables.iter().find(|t| t.id == from_table).ok_or("Table not found")?;
        let base = from.name.split('/').next().unwrap_or(&from.name).trim().to_string();
        let name = (2..)
            .map(|i| format!("{base}/{i}"))
            .find(|n| !tables.iter().any(|t| t.name.eq_ignore_ascii_case(n)))
            .unwrap_or_default();
        let companion = self.add_table_in_area(&name, &from.area)?;
        self.conn
            .execute(
                "INSERT INTO split_tables(table_id, parent_id) VALUES(?1, ?2)",
                params![companion.id, from_table],
            )
            .map_err(|e| e.to_string())?;
        self.move_lines(line_ids, &companion.id, actor)?;
        self.audit(actor, "table.split", &format!("{} item(s) {} → {}", line_ids.len(), from.name, name))?;
        Ok(companion)
    }

    /// Remove companion tables from a split once their bill is closed.
    pub fn tidy_split_tables(&self) -> Result<(), String> {
        let ids: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT table_id FROM split_tables")
                .map_err(|e| e.to_string())?;
            let rows = stmt.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?;
            rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        for id in ids {
            if self.running_order(&id)?.is_some() {
                continue;
            }
            let _ = self.conn.execute("DELETE FROM tables_dining WHERE id = ?1", params![id]);
            self.conn
                .execute("DELETE FROM split_tables WHERE table_id = ?1", params![id])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// The whole party moves to a free table: same order, new table.
    pub fn move_table(
        &self,
        from_table_id: &str,
        to_table_id: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Move a table")?;
        self.check_right(actor, Right::MoveTable, approval_pin)?;
        if from_table_id == to_table_id {
            return Err("Pick a different table".into());
        }
        let order = self
            .running_order(from_table_id)?
            .ok_or_else(|| "That table has no running order".to_string())?;
        if self.running_order(to_table_id)?.is_some() {
            return Err("That table is running — use Merge into it to join two tables".into());
        }
        let (status, occupied_at): (String, String) = self
            .conn
            .query_row(
                "SELECT status, COALESCE(occupied_at, '') FROM tables_dining WHERE id = ?1",
                params![from_table_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE running_orders SET table_id = ?2 WHERE id = ?1",
                params![order.id, to_table_id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE kot_tickets SET table_id = ?2 WHERE order_id = ?1",
                params![order.id, to_table_id],
            )
            .map_err(|e| e.to_string())?;
        // The seating keeps its clock: minutes seated travel with the guests.
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2, occupied_at = ?3, active_sale_id = NULL
                  WHERE id = ?1",
                params![to_table_id, status, occupied_at],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2, occupied_at = '', active_sale_id = NULL
                  WHERE id = ?1",
                params![from_table_id, TableStatus::Available.as_str()],
            )
            .map_err(|e| e.to_string())?;
        self.move_waiter_calls(from_table_id, to_table_id)?;
        self.audit(
            actor,
            "table.move",
            &format!("{} → {}", self.table_label(from_table_id)?, self.table_label(to_table_id)?),
        )?;
        Ok(())
    }

    /// Two tables become one bill: `from`'s lines join `into`'s order, `from`
    /// is freed. The merged order is kept (status merged) for the record.
    pub fn merge_tables(
        &self,
        from_table_id: &str,
        into_table_id: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Merge tables")?;
        self.check_right(actor, Right::MoveTable, approval_pin)?;
        if from_table_id == into_table_id {
            return Err("Pick a different table".into());
        }
        let from = self
            .running_order(from_table_id)?
            .ok_or_else(|| "That table has no running order".to_string())?;
        let into = self
            .running_order(into_table_id)?
            .ok_or_else(|| "That table is free — use Move here, or Merge into it on a running table".to_string())?;
        let start_seq = self.next_line_seq(&into.id)?;
        for (offset, line) in from.lines.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE running_lines SET order_id = ?2, seq = ?3 WHERE id = ?1",
                    params![line.id, into.id, start_seq + offset as i64],
                )
                .map_err(|e| e.to_string())?;
        }
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'merged', merged_into = ?2, closed_at = ?3
                  WHERE id = ?1",
                params![from.id, into.id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE kot_tickets SET table_id = ?2, order_id = ?3 WHERE order_id = ?1",
                params![from.id, into_table_id, into.id],
            )
            .map_err(|e| e.to_string())?;
        // Merged bill needs a fresh print.
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'running', printed_at = '' WHERE id = ?1",
                params![into.id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2 WHERE id = ?1",
                params![into_table_id, TableStatus::Occupied.as_str()],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2, occupied_at = '', active_sale_id = NULL
                  WHERE id = ?1",
                params![from_table_id, TableStatus::Available.as_str()],
            )
            .map_err(|e| e.to_string())?;
        self.move_waiter_calls(from_table_id, into_table_id)?;
        self.audit(
            actor,
            "table.merge",
            &format!("{} + {}", self.table_label(into_table_id)?, self.table_label(from_table_id)?),
        )?;
        Ok(())
    }

    /// A table whose order has nothing live left (everything moved or
    /// cancelled) is released; its order closes with no sale.
    fn release_if_empty(&self, table_id: &str, actor: &StaffMember) -> Result<(), String> {
        let Some(order) = self.running_order(table_id)? else {
            return Ok(());
        };
        if order.live_lines().next().is_some() {
            return Ok(());
        }
        self.close_order_without_sale(&order, actor, "table.release_empty")
    }

    fn close_order_without_sale(
        &self,
        order: &RunningOrder,
        actor: &StaffMember,
        audit_action: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'settled', closed_at = ?2 WHERE id = ?1",
                params![order.id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2, occupied_at = '', active_sale_id = NULL
                  WHERE id = ?1",
                params![order.table_id, TableStatus::Available.as_str()],
            )
            .map_err(|e| e.to_string())?;
        self.audit(actor, audit_action, &self.table_label(&order.table_id)?)?;
        Ok(())
    }

    /// Free a table whose open order charges nothing (all complimentary or
    /// cancelled) — there is no bill to settle, so release is the close.
    pub fn release_free_order(&self, table_id: &str, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Release a table")?;
        let order = self
            .running_order(table_id)?
            .ok_or_else(|| "That table has no running order".to_string())?;
        if order.total_paise() > 0 {
            return Err("This table has an open bill — settle it first".into());
        }
        self.close_order_without_sale(&order, actor, "table.release_no_charge")
    }

    /// Accidental Print bill: put the table back to open (Occupied) so staff
    /// can keep ordering or free it — not stuck on "Bill printed".
    /// Same [`Right::Reprint`] gate as printing a bill again (PIN when
    /// WithApproval) so undoing a printed bill cannot bypass reprint rights.
    pub fn undo_bill_print(
        &self,
        table_id: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Undo bill print")?;
        self.check_right(actor, Right::Reprint, approval_pin)?;
        let Some(order) = self.running_order(table_id)? else {
            // Ghost "Bill printed" with no order — just free the tile.
            self.conn
                .execute(
                    "UPDATE tables_dining
                        SET status = ?1, active_sale_id = NULL, occupied_at = '', paid_at = ''
                      WHERE id = ?2",
                    params![TableStatus::Available.as_str(), table_id],
                )
                .map_err(|e| e.to_string())?;
            self.audit(actor, "bill.undo_print", &self.table_label(table_id)?)?;
            return Ok(());
        };
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'running', printed_at = '' WHERE id = ?1",
                params![order.id],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2 WHERE id = ?1",
                params![table_id, TableStatus::Occupied.as_str()],
            )
            .map_err(|e| e.to_string())?;
        if order.live_lines().next().is_none() {
            self.close_order_without_sale(&order, actor, "bill.undo_print_empty")?;
        } else if order.total_paise() == 0 {
            self.release_free_order(table_id, actor)?;
        } else {
            self.audit(actor, "bill.undo_print", &self.table_label(table_id)?)?;
        }
        Ok(())
    }

    /// Print the bill for the guests (before payment). The table turns
    /// "Printed" on every device. Printing again needs the reprint right.
    /// Returns the bill text.
    pub fn print_running_bill(
        &self,
        table_id: &str,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<String, String> {
        self.assert_server_writer("Print the bill")?;
        let order = self
            .running_order(table_id)?
            .ok_or_else(|| "That table has no running order".to_string())?;
        if order.live_lines().next().is_none() {
            return Err("Nothing on this table's bill".into());
        }
        // Same rule as the Order desk, enforced where the books are: a
        // Floor print icon or a tablet must not bill dishes the kitchen was
        // never told about (punched or held, no KOT yet).
        let unsent = order.live_lines().filter(|l| l.kot_id.is_empty()).count();
        if unsent > 0 {
            return Err(format!(
                "{unsent} dish(es) on this table are not with the kitchen yet — send them (or Fire course, or remove them), then Print bill"
            ));
        }
        if order.status == RunningOrderStatus::Printed {
            self.check_right(actor, Right::Reprint, approval_pin)?;
        }
        // Cashier on the slip = who is issuing this bill document (the
        // unlocked staff pressing Print). Not every line's punch author —
        // the full story stays in the books; one name on paper.
        // Assign INV-… here so the paper has a number (and Settle reuses it).
        let invoice = self.ensure_running_invoice(&order.id)?;
        let fmt = self.bill_slip_format().unwrap_or_default();
        let text = self.format_bill_text_at(
            &order,
            actor.name.trim(),
            None,
            Some(invoice.as_str()),
            &fmt,
        )?;
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'printed', printed_at = ?2 WHERE id = ?1",
                params![order.id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?2 WHERE id = ?1",
                params![table_id, TableStatus::PaymentPending.as_str()],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            if order.status == RunningOrderStatus::Printed { "bill.reprint" } else { "bill.print" },
            &self.table_label(table_id)?,
        )?;
        Ok(text)
    }

    /// The guest's bill for an open order: live lines, NC shown at ₹0 with
    /// its value, totals with the shop's tax wording. Cancelled lines are
    /// not on the guest's bill (they are on the order and in reports).
    ///
    /// `cashier_name` is the single staff name on the slip (Cashier: …) —
    /// the person issuing this bill, not the full punch history.
    pub fn format_running_bill_text(
        &self,
        order: &RunningOrder,
        cashier_name: &str,
    ) -> Result<String, String> {
        let fmt = self.bill_slip_format().unwrap_or_default();
        self.format_running_bill_text_as(order, cashier_name, &fmt)
    }

    /// Same as [`Self::format_running_bill_text`] with an explicit slip format
    /// (Settings preview uses the draft before Save).
    pub fn format_running_bill_text_as(
        &self,
        order: &RunningOrder,
        cashier_name: &str,
        fmt: &crate::print_share::BillSlipFormat,
    ) -> Result<String, String> {
        let inv = self.peek_running_invoice(&order.id)?;
        self.format_bill_text_at(order, cashier_name, None, inv.as_deref(), fmt)
    }

    /// Print the bill of an order with no table (Counter, Takeaway,
    /// Delivery) — the same step and the same bill as a table's
    /// [`Self::print_running_bill`]: every dish must be with the kitchen,
    /// and printing again needs the Reprint right. `place` is the order
    /// type ("Counter"), printed where a table's name goes. The order stays
    /// on the till; the books get the audit row.
    pub fn print_counter_bill(
        &self,
        lines: &[crate::domain::RunningLine],
        place: &str,
        reprint: bool,
        actor: &StaffMember,
        approval_pin: Option<&str>,
    ) -> Result<String, String> {
        self.assert_server_writer("Print the bill")?;
        let order = RunningOrder {
            id: String::new(),
            table_id: String::new(),
            status: RunningOrderStatus::Running,
            opened_at: Local::now().to_rfc3339(),
            opened_by: String::new(),
            printed_at: String::new(),
            lines: lines.to_vec(),
        };
        if order.live_lines().next().is_none() {
            return Err("Nothing on this bill".into());
        }
        let unsent = order.live_lines().filter(|l| l.kot_id.is_empty()).count();
        if unsent > 0 {
            return Err(format!(
                "{unsent} dish(es) on this order are not with the kitchen yet — send them (or remove them), then Print bill"
            ));
        }
        if reprint {
            self.check_right(actor, Right::Reprint, approval_pin)?;
        }
        // Counter has no lasting order id — still put a real INV on the paper.
        let invoice = {
            let code = self.active_branch()?.code;
            super::reserve_invoice_no(&self.conn, &code)?
        };
        let fmt = self.bill_slip_format().unwrap_or_default();
        let text = self.format_bill_text_at(
            &order,
            actor.name.trim(),
            Some(place),
            Some(invoice.as_str()),
            &fmt,
        )?;
        self.audit(actor, if reprint { "bill.reprint" } else { "bill.print" }, place)?;
        Ok(text)
    }

    /// Invoice assigned at first Print bill for this running order (meta), so
    /// the paper and the settled sale share one number.
    fn running_invoice_key(order_id: &str) -> String {
        format!("running_invoice_{order_id}")
    }

    fn peek_running_invoice(&self, order_id: &str) -> Result<Option<String>, String> {
        if order_id.trim().is_empty() {
            return Ok(None);
        }
        Ok(self
            .meta_get(&Self::running_invoice_key(order_id))?
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()))
    }

    fn ensure_running_invoice(&self, order_id: &str) -> Result<String, String> {
        if let Some(existing) = self.peek_running_invoice(order_id)? {
            return Ok(existing);
        }
        if order_id.trim().is_empty() {
            return Err("No running order to number".into());
        }
        let code = self.active_branch()?.code;
        let inv = super::reserve_invoice_no(&self.conn, &code)?;
        self.meta_set(&Self::running_invoice_key(order_id), &inv)?;
        Ok(inv)
    }

    /// [`Self::format_running_bill_text`]; `place` replaces the table line
    /// for an order with no table. `invoice` is the INV-… for the paper —
    /// pass `Some` from Print; preview peeks a prior print or shows an em dash.
    fn format_bill_text_at(
        &self,
        order: &RunningOrder,
        cashier_name: &str,
        place: Option<&str>,
        invoice: Option<&str>,
        fmt: &crate::print_share::BillSlipFormat,
    ) -> Result<String, String> {
        let fiscal = self.fiscal_settings()?;
        let locale = self.locale_settings()?;
        let currency = locale.currency;
        // Built-in words in the shop's language; what the shop typed stays.
        let lang = locale.language;
        let word = |key: &str, vars: &[(&str, &str)]| crate::locale::bill_word(&lang, key, vars);
        let fmt = &crate::print_share::bill_in_language(fmt, &lang);
        let money = |p: i64| Money(p).format_localized(&currency, &fiscal);
        let rtl = self.bill_rtl();
        let _bill_stage = crate::print_share::BillStage::begin();
        let mut out = String::new();
        let venue = self.venue_title()?;
        crate::print_share::append_bill_field(&mut out, fmt, crate::print_share::BillStyleField::Shop, venue.trim(), rtl);
        crate::print_share::append_bill_field(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Header,
            &self.bill_header()?,
            rtl,
        );
        if !fmt.fssai.trim().is_empty() {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Fssai,
                &word("bw_fssai", &[("no", fmt.fssai.trim())]),
                rtl,
            );
        }
        let title = if fmt.title.trim().is_empty() { word("bw_cash_memo", &[]) } else { fmt.title.trim().to_string() };
        crate::print_share::append_bill_field(&mut out, fmt, crate::print_share::BillStyleField::Title, &title, rtl);
        if let Some(line) =
            fmt.format_meta_line(crate::print_share::BillStyleField::Customer, "")
        {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Customer,
                &line,
                rtl,
            );
        }
        let when = self
            .fiscal_settings()
            .map(|f| f.format_now())
            .unwrap_or_else(|_| Local::now().format("%d/%m/%Y %H:%M").to_string());
        if let Some(line) =
            fmt.format_meta_line(crate::print_share::BillStyleField::Time, &when)
        {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Time,
                &line,
                rtl,
            );
        }
        let place = match place {
            Some(p) => p.to_string(),
            None => {
                let table = self.table_label(&order.table_id)?;
                let area = self
                    .table_area_label(&order.table_id)
                    .unwrap_or_default();
                if area.trim().is_empty() {
                    format!(
                        "{}: {table}",
                        fmt.meta_label(crate::print_share::BillStyleField::Table)
                    )
                } else {
                    format!("{area}: {table}")
                }
            }
        };
        if let Some(line) =
            fmt.format_meta_line(crate::print_share::BillStyleField::Table, &place)
        {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Table,
                &line,
                rtl,
            );
        }
        if let Some(line) = fmt.format_meta_line(
            crate::print_share::BillStyleField::Cashier,
            cashier_name,
        ) {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Cashier,
                &line,
                rtl,
            );
        }
        let bill_no = invoice.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("");
        if let Some(line) =
            fmt.format_meta_line(crate::print_share::BillStyleField::BillNo, bill_no)
        {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::BillNo,
                &line,
                rtl,
            );
        }
        crate::print_share::append_bill_like(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Items,
            "--------------------------------",
            rtl,
        );
        let item_header = crate::print_share::format_bill_item_header(fmt);
        if !item_header.is_empty() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Items,
                &item_header,
                rtl,
            );
        }
        let mut total_qty_milli: i64 = 0;
        for line in order.bill_print_lines() {
            // Piece qty from format_qty_display is "x4"; strip the leading
            // x so the qty column reads "4", not "x4".
            let qty_raw = crate::domain::format_qty_display(
                line.qty_milli,
                crate::domain::milli_to_whole_qty(line.qty_milli),
                &line.unit_label,
            );
            let qty = qty_raw.strip_prefix('x').unwrap_or(qty_raw.as_str());
            total_qty_milli = total_qty_milli.saturating_add(line.qty_milli);
            let unit = money(line.unit_price_paise);
            let amount = if line.complimentary {
                format!("{} ({}) {}", word("bw_nc", &[]), money(line.value_paise()), money(0))
            } else {
                money(line.billed_paise())
            };
            let row = crate::print_share::format_bill_item_block(
                fmt,
                crate::print_share::BillItemPieces {
                    name: &line.name,
                    qty,
                    price: &unit,
                    amount: &amount,
                    note: line.note.trim(),
                },
            );
            if !row.is_empty() {
                crate::print_share::append_bill_field(
                    &mut out,
                    fmt,
                    crate::print_share::BillStyleField::Items,
                    &row,
                    rtl,
                );
            }
        }
        crate::print_share::append_bill_like(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Items,
            "--------------------------------",
            rtl,
        );
        let subtotal = order.total_paise();
        // Each total where the owner placed it: its own line, or under the
        // item columns (print_share::BillTotalRows).
        use crate::print_share::BillTotalKind;
        let mut totals = crate::print_share::BillTotalRows::new(fmt);
        if fmt.total_show_qty {
            let qty_label = crate::domain::format_qty_display(total_qty_milli, 0, "");
            let qty_n = qty_label.strip_prefix('x').unwrap_or(qty_label.as_str());
            let caption = fmt.caption_total_qty();
            totals.total(BillTotalKind::Qty, &caption, qty_n, &format!("{caption}: {qty_n}"));
        }
        if fmt.total_show_subtotal {
            let (caption, amount) = (fmt.caption_subtotal(), money(subtotal));
            totals.total(BillTotalKind::Subtotal, &caption, &amount, &format!("{caption}: {amount}"));
        }
        let (draft, scheme_notes) = self.order_bill_draft_schemed(order);
        for name in &scheme_notes {
            totals.words(&word("bw_scheme", &[("name", name.as_str())]));
        }
        let grand = match draft {
            Some(draft) => {
                let total = self.preview_sale_total(&draft)?;
                if total != subtotal {
                    // A sentence about the tax, not a caption: its own line.
                    totals.words(&format!(
                        "{}: {}",
                        if fiscal.tax_pricing.is_inside_price() {
                            word("bw_tax_in_total", &[("tax", fiscal.tax_label())])
                        } else {
                            word("bw_tax_plus_charges", &[("tax", fiscal.tax_label())])
                        },
                        money(total - subtotal)
                    ));
                }
                total
            }
            None => 0,
        };
        if fmt.total_show_grand {
            let (caption, amount) = (fmt.caption_grand_total(), money(grand));
            totals.total(BillTotalKind::Grand, &caption, &amount, &format!("{caption}: {amount}"));
        }
        for line in totals.finish() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Total,
                &line,
                rtl,
            );
        }
        crate::print_share::append_bill_field(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Footer,
            &fmt.footer,
            rtl,
        );
        if self.print_stamp_path()?.is_some() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Footer,
                "[Stamp]",
                rtl,
            );
        }
        if self.payment_qr_path()?.is_some() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Upi,
                "[Payment QR]",
                rtl,
            );
        } else if !fmt.upi_vpa.trim().is_empty() {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Upi,
                &word("bw_upi", &[("vpa", fmt.upi_vpa.trim())]),
                rtl,
            );
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Upi,
                &fmt.upi_payee,
                rtl,
            );
        }
        out.push_str(&crate::print_share::bill_stage_finish(fmt, rtl));
        Ok(out)
    }

    /// Raw bill header text (address / phone lines), without the FSSAI line.
    pub fn bill_header(&self) -> Result<String, String> {
        Ok(self.meta_get("bill_header")?.unwrap_or_default())
    }

    /// Lines printed under the restaurant's name on every bill: address,
    /// tax id, food licence — whatever the owner typed (one per line).
    pub fn bill_header_lines(&self) -> Result<Vec<String>, String> {
        let mut lines: Vec<String> = self
            .bill_header()?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
        let fssai = self.meta_get("fssai_no")?.unwrap_or_default();
        if !fssai.trim().is_empty() {
            lines.push(format!("FSSAI Lic. No: {}", fssai.trim()));
        }
        Ok(lines)
    }

    pub fn bill_footer(&self) -> Result<String, String> {
        Ok(self.meta_get("bill_footer")?.unwrap_or_default())
    }

    pub fn fssai_no(&self) -> Result<String, String> {
        Ok(self.meta_get("fssai_no")?.unwrap_or_default())
    }

    /// Owner's bill format: header lines (address, phone…), India's FSSAI
    /// food-licence number, and a footer ("Thank you, visit again").
    pub fn set_bill_format(&self, header: &str, fssai_no: &str, footer: &str) -> Result<(), String> {
        self.set_bill_format_ex(header, fssai_no, footer, None, None)
    }

    /// Bill format plus optional UPI VPA / payee for the customer-facing QR.
    pub fn set_bill_format_ex(
        &self,
        header: &str,
        fssai_no: &str,
        footer: &str,
        upi_vpa: Option<&str>,
        upi_payee: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Change the bill format")?;
        self.meta_set("bill_header", header.trim())?;
        self.meta_set("fssai_no", fssai_no.trim())?;
        self.meta_set("bill_footer", footer.trim())?;
        if let Some(v) = upi_vpa {
            self.meta_set("upi_vpa", v.trim())?;
        }
        if let Some(p) = upi_payee {
            self.meta_set("upi_payee", p.trim())?;
        }
        Ok(())
    }

    /// Field show / size / weight / align, plus the typed title. Address,
    /// FSSAI, footer, and UPI stay in their own columns and are copied in.
    pub fn bill_slip_format(&self) -> Result<crate::print_share::BillSlipFormat, String> {
        let raw = self.meta_get("bill_slip_format")?.unwrap_or_default();
        let mut fmt = crate::print_share::BillSlipFormat::parse(&raw);
        let header = self
            .bill_header()?
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" | ");
        fmt.header = header;
        fmt.fssai = self.fssai_no()?;
        // Keep product default footer ("Thanks") when the shop has not set one.
        let meta_footer = self.bill_footer()?;
        if !meta_footer.trim().is_empty() {
            fmt.footer = meta_footer;
        }
        fmt.upi_vpa = self.upi_vpa()?;
        fmt.upi_payee = self.upi_payee()?;
        fmt.logo_image = self.bill_logo_image().ok().flatten();
        Ok(fmt.clamped())
    }

    pub fn set_bill_slip_format(
        &self,
        fmt: &crate::print_share::BillSlipFormat,
    ) -> Result<(), String> {
        let fmt = fmt.clone().clamped();
        self.set_bill_format_ex(
            &fmt.header_lines(),
            &fmt.fssai,
            &fmt.footer,
            Some(&fmt.upi_vpa),
            Some(&fmt.upi_payee),
        )?;
        self.meta_set("bill_slip_format", &fmt.to_json())?;
        // Sync bill wrap onto Standard formats only — KOT keeps its own width.
        if let Some(base) = self.path.parent() {
            let mut printers = crate::print_share::load_device_printers(base);
            printers.set_bill_content_line(crate::print_share::wrap_cols_for_paper_mm(
                fmt.shown_content_width_mm(),
            ));
            for f in printers.formats.iter_mut() {
                if crate::print_share::is_standard_document(&f.id) {
                    fmt.apply_to_print_format(f);
                }
            }
            crate::print_share::save_device_printers(base, &printers)?;
        }
        Ok(())
    }

    pub(crate) fn bill_rtl(&self) -> bool {
        self.locale_settings()
            .map(|l| crate::locale::is_rtl(&l.language))
            .unwrap_or(false)
    }

    /// Client cache after a sync snapshot carries the Server's bill face.
    pub fn set_bill_format_from_sync(
        &self,
        header: &str,
        fssai_no: &str,
        footer: &str,
        upi_vpa: &str,
        upi_payee: &str,
    ) -> Result<(), String> {
        self.meta_set("bill_header", header.trim())?;
        self.meta_set("fssai_no", fssai_no.trim())?;
        self.meta_set("bill_footer", footer.trim())?;
        self.meta_set("upi_vpa", upi_vpa.trim())?;
        self.meta_set("upi_payee", upi_payee.trim())?;
        Ok(())
    }

    pub fn upi_vpa(&self) -> Result<String, String> {
        Ok(self.meta_get("upi_vpa")?.unwrap_or_default())
    }

    pub fn upi_payee(&self) -> Result<String, String> {
        Ok(self.meta_get("upi_payee")?.unwrap_or_default())
    }

    /// Settle & Save details on a sale: cash the guest handed over, change
    /// returned, and a tip (owed to staff — not revenue, BUSINESS_BOOKS.md §
    /// Shift and day-end cash).
    pub fn record_settlement(
        &self,
        sale_id: &str,
        tendered_paise: i64,
        change_paise: i64,
        tip_paise: i64,
        tip_method: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        if tendered_paise < 0 || change_paise < 0 || tip_paise < 0 {
            return Err("Amounts cannot be negative".into());
        }
        self.conn
            .execute(
                "UPDATE sales SET tendered_paise = ?2, change_paise = ?3, tip_paise = ?4,
                        tip_method = ?5
                  WHERE id = ?1",
                params![sale_id, tendered_paise, change_paise, tip_paise, tip_method],
            )
            .map_err(|e| e.to_string())?;
        if tip_paise > 0 {
            let currency = self.locale_settings()?.currency;
            self.audit(
                actor,
                "bill.tip",
                &format!("{sale_id} · {}", crate::locale::format_money(tip_paise, &currency)),
            )?;
        }
        Ok(())
    }

    /// Tips taken today (paise) — shown on the day close, kept out of sales.
    pub fn today_tips_paise(&self) -> Result<i64, String> {
        let win = self.current_business_day_window()?;
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(tip_paise), 0) FROM sales
                  WHERE created_at >= ?1 AND created_at < ?2
                    AND status NOT IN ('voided', 'refunded')",
                params![win.start, win.end],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Close the table's running order with the sale that paid it. Called
    /// inside finalize's transaction.
    pub(crate) fn settle_running_order_tx(
        tx: &Connection,
        table_id: &str,
        sale_id: &str,
    ) -> Result<(), String> {
        // Drop the Print-bill invoice key so the next seating starts clean.
        if let Ok(order_id) = tx.query_row(
            "SELECT id FROM running_orders
              WHERE table_id = ?1 AND status IN ('running', 'printed')
              ORDER BY opened_at DESC LIMIT 1",
            params![table_id],
            |r| r.get::<_, String>(0),
        ) {
            let _ = tx.execute(
                "DELETE FROM meta WHERE key = ?1",
                params![format!("running_invoice_{order_id}")],
            );
        }
        tx.execute(
            "UPDATE running_orders SET status = 'settled', sale_id = ?2, closed_at = ?3
              WHERE table_id = ?1 AND status IN ('running', 'printed')",
            params![table_id, sale_id, Local::now().to_rfc3339()],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    // ---- Floor areas -----------------------------------------------------

    /// Add a table in a floor area ("Dine In", "Parcel", "AC" …).
    pub fn add_table_in_area(&self, name: &str, area: &str) -> Result<DiningTable, String> {
        let mut table = self.add_table(name)?;
        let area = area.trim();
        if !area.is_empty() {
            self.set_table_area(&table.id, area)?;
            table.area = area.to_string();
        }
        Ok(table)
    }

    /// Add `prefix{from}..=prefix{to}` in one go (D1–D20, P1–P20) — how
    /// restaurants number their floor. Names already on the floor are skipped.
    pub fn add_tables_range(&self, prefix: &str, from: u32, to: u32, area: &str) -> Result<usize, String> {
        self.assert_server_writer("Add tables")?;
        if from == 0 || to < from {
            return Err("Use numbers like 1 to 20".into());
        }
        if to - from >= 200 {
            return Err("Add at most 200 tables at a time".into());
        }
        let existing: Vec<String> = self
            .list_tables()?
            .into_iter()
            .map(|t| t.name.trim().to_lowercase())
            .collect();
        let mut added = 0;
        for n in from..=to {
            let name = format!("{}{n}", prefix.trim());
            if existing.contains(&name.to_lowercase()) {
                continue;
            }
            self.add_table_in_area(&name, area)?;
            added += 1;
        }
        Ok(added)
    }

    pub fn set_table_area(&self, table_id: &str, area: &str) -> Result<(), String> {
        self.assert_server_writer("Change tables")?;
        let area = area.trim();
        if !area.is_empty() {
            self.ensure_floor_area(area)?;
        }
        self.conn
            .execute(
                "UPDATE tables_dining SET area = ?2 WHERE id = ?1",
                params![table_id, area],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Floor areas in use, in first-seen order of the sorted floor.
    pub fn list_areas(&self) -> Result<Vec<String>, String> {
        let mut out: Vec<String> = Vec::new();
        for t in self.list_tables()? {
            if !out.contains(&t.area) {
                out.push(t.area);
            }
        }
        Ok(out)
    }

    // ---- Reports -----------------------------------------------------------

    /// Today's cancelled-after-KOT and complimentary lines, for the owner:
    /// what, how much, why, cooked or not, who and who approved.
    pub fn cancellations_and_nc_text(&self) -> Result<String, String> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {LINE_COLUMNS} FROM running_lines
                  WHERE (cancelled = 1 OR complimentary = 1)
                    AND created_at >= ?1 AND created_at < ?1 || 'Z'
                  ORDER BY created_at"
            ))
            .map_err(|e| e.to_string())?;
        let lines = stmt
            .query_map(params![today], row_to_line)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let fiscal = self.fiscal_settings()?;
        let currency = self.locale_settings()?.currency;
        let money = |p: i64| Money(p).format_localized(&currency, &fiscal);
        let (cancelled, nc): (Vec<_>, Vec<_>) = lines.iter().partition(|l| l.cancelled);
        let wastage: i64 = cancelled.iter().filter(|l| l.prepared).map(|l| l.value_paise()).sum();
        let mut out = format!(
            "Cancelled after KOT: {} (wastage {})\nComplimentary (NC): {} (value {})\n",
            cancelled.len(),
            money(wastage),
            nc.len(),
            money(nc.iter().map(|l| l.value_paise()).sum())
        );
        for l in &lines {
            let qty = crate::domain::format_qty_display(
                l.qty_milli,
                crate::domain::milli_to_whole_qty(l.qty_milli),
                &l.unit_label,
            );
            let who = if l.approved_by.is_empty() {
                l.changed_by.clone()
            } else {
                format!("{} (approved {})", l.changed_by, l.approved_by)
            };
            out.push_str(&format!(
                "- {} {qty} {} {} · {} · {who}{}\n",
                if l.cancelled { "CANCEL" } else { "NC" },
                l.name,
                money(l.value_paise()),
                l.reason,
                if l.cancelled && l.prepared { " · cooked" } else { "" }
            ));
        }
        Ok(out)
    }
}

impl Store {
    /// Bill draft with active schemes applied (ticket "Scheme: …" + settle total).
    pub fn order_bill_draft_schemed(
        &self,
        order: &RunningOrder,
    ) -> (Option<SaleDraft>, Vec<String>) {
        let mut cart = crate::domain::Cart {
            lines: order.to_cart_lines(),
            ..Default::default()
        };
        let notes = self.apply_schemes_to_cart(&mut cart).unwrap_or_default();
        (cart.to_sale_draft().ok(), notes)
    }
}

fn right_words(right: Right) -> &'static str {
    match right {
        Right::Settle => "Taking payment",
        Right::CancelSentItem => "Cancelling an item the kitchen has",
        Right::Complimentary => "Giving an item free (NC)",
        Right::MoveTable => "Moving or merging tables",
        Right::Reprint => "Printing the bill again",
        Right::Discount => "Giving a discount",
    }
}

#[cfg(test)]
mod tests {
    use super::natural_key;
    use crate::domain::{
        new_id, Cart, ModifierOption, Money, PayMethod, Product, RightLevel, RunningOrderStatus, StaffMember,
        StaffRole, TableStatus,
    };
    use crate::store::Store;

    #[test]
    fn tables_sort_by_number_not_text() {
        let mut names = vec!["D10", "D2", "P1", "D1", "AC 12", "AC 3"];
        names.sort_by_key(|n| natural_key(n));
        assert_eq!(names, vec!["AC 3", "AC 12", "D1", "D2", "D10", "P1"]);
    }

    struct Shop {
        store: Store,
        path: std::path::PathBuf,
        owner: StaffMember,
        cashier: StaffMember,
        waiter: StaffMember,
        thali: Product,
        chaas: Product,
    }

    impl Drop for Shop {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    /// A restaurant with an owner, a manager (PIN 9999), a cashier, a
    /// waiter, two dishes, Dine In D1–D3, and the seeded Parcel P1–P24.
    fn shop() -> Shop {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-running-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.add_staff("Mona", StaffRole::Manager, "Manager", "9999", &owner).unwrap();
        store.add_staff("Cash", StaffRole::Cashier, "Cashier", "1111", &owner).unwrap();
        store.add_staff("Wasim", StaffRole::Waiter, "Captain", "2222", &owner).unwrap();
        let staff = store.list_staff().unwrap();
        let find = |n: &str| staff.iter().find(|s| s.name == n).unwrap().clone();
        for (name, rupees) in [("Thali", 200), ("Chaas", 30)] {
            store
                .upsert_product(&Product::new_basic(new_id(), name, Money::from_rupees(rupees)))
                .unwrap();
        }
        let products = store.list_products(false).unwrap();
        let product = |n: &str| products.iter().find(|p| p.name == n).unwrap().clone();
        store.add_tables_range("D", 1, 3, "Dine In").unwrap();
        // Parcel P1–P24 arrive from `seed_parcel_slots_once` on open.
        Shop {
            cashier: find("Cash"),
            waiter: find("Wasim"),
            thali: product("Thali"),
            chaas: product("Chaas"),
            owner,
            store,
            path,
        }
    }

    impl Shop {
        fn table(&self, name: &str) -> crate::domain::DiningTable {
            self.store
                .list_tables()
                .unwrap()
                .into_iter()
                .find(|t| t.name == name)
                .unwrap()
        }

        /// Waiter punches `items` on `table` and sends the KOT.
        fn kot(&self, table: &str, items: &[(&Product, usize)]) -> Vec<String> {
            let mut cart = Cart::default();
            for (p, n) in items {
                for _ in 0..*n {
                    cart.add_or_bump(p);
                }
            }
            let draft = cart.to_kot_draft().unwrap();
            self.store
                .send_kot(&draft, Some(&self.table(table).id), &self.waiter)
                .unwrap()
        }

        /// The counter opens the table: its running order as a cart.
        fn bill_cart(&self, table: &str) -> Cart {
            let order = self.store.running_order(&self.table(table).id).unwrap().unwrap();
            Cart {
                lines: order.to_cart_lines(),
                ..Default::default()
            }
        }
    }

    #[test]
    fn set_running_line_pricing_survives_reload() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 2)]);
        let order = shop
            .store
            .running_order(&shop.table("D1").id)
            .unwrap()
            .unwrap();
        let line_id = order.lines[0].id.clone();
        shop.store
            .set_running_line_pricing(&line_id, 18_000, 35_000, &shop.owner)
            .unwrap();
        let again = shop.store.running_line(&line_id).unwrap();
        assert_eq!(again.unit_price_paise, 18_000);
        assert_eq!(again.line_total_paise, 35_000);
        let cart = shop.bill_cart("D1");
        let line = cart
            .lines
            .iter()
            .find(|l| l.running_line_id == line_id)
            .unwrap();
        assert_eq!(line.line_total_override, Some(Money(35_000)));
    }

    /// Guest bill: columnar Item|Qty|Price|Amount by default; KOT splits of
    /// the same dish collapse (2 then 3 Thali → one row with qty 5).
    #[test]
    fn running_bill_aggregates_kot_splits_as_item_columns() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 2)]);
        shop.kot("D1", &[(&shop.thali, 3), (&shop.chaas, 1)]);
        let order = shop
            .store
            .running_order(&shop.table("D1").id)
            .unwrap()
            .unwrap();
        assert_eq!(
            order.live_lines().filter(|l| l.name == "Thali").count(),
            2,
            "order still keeps per-KOT rows"
        );
        assert_eq!(order.bill_print_lines().iter().filter(|l| l.name == "Thali").count(), 1);
        assert_eq!(
            order
                .bill_print_lines()
                .iter()
                .find(|l| l.name == "Thali")
                .unwrap()
                .qty_milli,
            5000
        );
        let text = crate::print_share::strip_kot_style_marks(
            &shop
                .store
                .format_running_bill_text(&order, &shop.cashier.name)
                .unwrap(),
        );
        assert!(
            text.contains("Item\tQty.\tPrice\tAmount"),
            "column header under the rule, got:\n{text}"
        );
        assert!(
            text.contains("Thali\t5\t₹200.00\t₹1,000.00"),
            "columnar Thali once as qty 5, got:\n{text}"
        );
        assert!(
            text.contains("Chaas\t1\t₹30.00\t₹30.00"),
            "expected Chaas as columns, got:\n{text}"
        );
        assert!(text.contains("Total Qty"), "total qty line, got:\n{text}");
        assert!(text.contains("Grand Total"), "grand total, got:\n{text}");
    }

    /// The owner's ask (2026-11-17): Total Qty in the Qty column and Grand
    /// Total in the Amount column, in a single row — on the real bill.
    #[test]
    fn the_running_bill_prints_its_totals_where_the_owner_placed_them() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 2), (&shop.chaas, 1)]);
        let mut fmt = shop.store.bill_slip_format().unwrap();
        fmt.total_show_subtotal = false;
        fmt.total_qty_place.set_number_col(Some(crate::print_share::BillItemCol::Qty));
        fmt.total_qty_place.set_caption_place(crate::print_share::BillTotalCaption::Hidden);
        fmt.total_grand_place.set_number_col(Some(crate::print_share::BillItemCol::Amount));
        fmt.total_grand_place
            .set_caption_place(crate::print_share::BillTotalCaption::Under(crate::print_share::BillItemCol::Name));
        shop.store.set_bill_slip_format(&fmt).unwrap();
        let order = shop.store.running_order(&shop.table("D1").id).unwrap().unwrap();
        let text = crate::print_share::strip_kot_style_marks(
            &shop.store.format_running_bill_text(&order, &shop.cashier.name).unwrap(),
        );
        // Item | Qty | Price | Amount: one row, each number under its column.
        assert!(
            text.lines().any(|l| l == "Grand Total\t3\t\t₹430.00"),
            "the totals row, got:\n{text}"
        );
        assert!(!text.contains("Total Qty"), "no caption was asked for:\n{text}");
        // Back on their own lines: word for word as before.
        fmt.total_qty_place = Default::default();
        fmt.total_grand_place = Default::default();
        shop.store.set_bill_slip_format(&fmt).unwrap();
        let text = crate::print_share::strip_kot_style_marks(
            &shop.store.format_running_bill_text(&order, &shop.cashier.name).unwrap(),
        );
        assert!(text.lines().any(|l| l == "Total Qty: 3"), "{text}");
        assert!(text.lines().any(|l| l == "Grand Total: ₹430.00"), "{text}");
    }

    /// Punch pending on D1, open D2, reopen D1 — pending still there; Send KOT
    /// promotes; clearing the last pending frees the table.
    #[test]
    fn pending_lines_survive_table_bounce_and_clear_frees_the_table() {
        let shop = shop();
        let d1 = shop.table("D1");
        let waiter = shop.waiter.clone();
        shop.store
            .bump_pending_product(&d1.id, &shop.thali, 2000, "", &waiter)
            .unwrap();
        shop.store
            .bump_pending_product(&d1.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        assert_eq!(shop.table("D1").status, TableStatus::Occupied);
        assert_eq!(
            shop.table("D1").running_total_paise,
            Money::from_rupees(430).paise()
        );
        // Open D2 (another table) — D1's pending stays on the Server.
        shop.store
            .bump_pending_product(&shop.table("D2").id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        let order = shop.store.running_order(&d1.id).unwrap().unwrap();
        let pending: Vec<_> = order.live_lines().filter(|l| l.kot_id.is_empty()).collect();
        assert_eq!(pending.len(), 2);
        assert!(pending.iter().all(|l| l.kot_id.is_empty()));

        // No bill for dishes the kitchen was never told about — from the
        // Floor's print icon or a tablet, not only the Order desk.
        let refused = shop.store.print_running_bill(&d1.id, &shop.owner, None).unwrap_err();
        assert!(refused.contains("not with the kitchen yet"), "{refused}");
        assert_eq!(
            shop.store.running_order(&d1.id).unwrap().unwrap().status,
            RunningOrderStatus::Running,
            "a refused print leaves the table open"
        );

        // Send KOT promotes pending → kot_id set; no duplicate unsent rows.
        let cart = Cart {
            lines: order.to_cart_lines(),
            ..Default::default()
        };
        let draft = cart.to_kot_draft().unwrap();
        shop.store.send_kot(&draft, Some(&d1.id), &waiter).unwrap();
        let order = shop.store.running_order(&d1.id).unwrap().unwrap();
        assert!(order.live_lines().all(|l| !l.kot_id.is_empty()));
        assert_eq!(order.live_lines().count(), 2);
        shop.store.print_running_bill(&d1.id, &shop.owner, None).unwrap();

        // Fresh pending then remove it — table frees when nothing live remains
        // only after settle; dropping the last *pending-only* order frees via
        // release_if_empty when qty goes to zero before any KOT.
        let d3 = shop.table("D3");
        shop.store
            .bump_pending_product(&d3.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        assert_eq!(shop.table("D3").status, TableStatus::Occupied);
        shop.store
            .bump_pending_product(&d3.id, &shop.chaas, -1000, "", &waiter)
            .unwrap();
        assert!(shop.store.running_order(&d3.id).unwrap().is_none());
        assert_eq!(shop.table("D3").status, TableStatus::Available);
    }

    /// Petpooja's core loop: KOT, another KOT, bill — the counter bills
    /// exactly what the waiter sent, and the kitchen is not told twice.
    #[test]
    fn table_runs_kot_by_kot_and_the_counter_bills_what_was_sent() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 2)]);
        shop.kot("D1", &[(&shop.chaas, 1)]);
        let d1 = shop.table("D1");
        assert_eq!(d1.status, TableStatus::Occupied);
        assert_eq!(d1.area, "Dine In");
        assert_eq!(d1.running_total_paise, Money::from_rupees(430).paise());
        assert_eq!(shop.store.list_open_kots().unwrap().len(), 2);
        let kots_sent = |shop: &Shop| {
            shop.store.list_audit(1000).unwrap().into_iter().filter(|a| a.action == "kot.send").count()
        };
        let kots_before = kots_sent(&shop);

        // A new tap on a sent dish is a new line, never a bump of history.
        let mut cart = shop.bill_cart("D1");
        cart.add_or_bump(&shop.thali);
        assert_eq!(cart.lines.len(), 3);
        cart.bump_qty(0, -1); // a sent line does not shrink without a reason
        assert_eq!(cart.lines[0].qty, 2);
        cart.lines.pop();

        let draft = cart.to_sale_draft().unwrap();
        assert!(draft.lines.iter().all(|l| l.kot_sent));
        let owner = shop.owner.clone();
        let sale = shop
            .store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d1.id), None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(430).paise());
        assert_eq!(kots_sent(&shop), kots_before, "no second KOT");
        // Paid: the kitchen's open tickets for this seating close with it.
        assert!(shop.store.list_open_kots().unwrap().is_empty());
        let d1 = shop.table("D1");
        assert_eq!(d1.status, TableStatus::Available);
        assert!(shop.store.running_order(&d1.id).unwrap().is_none());
    }

    /// The kitchen sees how much of each dish is still to cook, over every
    /// open ticket; a ready ticket drops out.
    #[test]
    fn the_kitchen_counts_each_dish_still_to_cook() {
        let shop = shop();
        let first = shop.kot("D1", &[(&shop.thali, 2)]);
        shop.kot("D2", &[(&shop.thali, 1), (&shop.chaas, 3)]);
        let counts = shop.store.kitchen_all_day().unwrap();
        assert_eq!(counts, vec![("Chaas".to_string(), 3000), ("Thali".to_string(), 3000)]);
        let owner = shop.owner.clone();
        shop.store.advance_kot(&first[0], &owner).unwrap(); // preparing: still to cook
        shop.store.advance_kot(&first[0], &owner).unwrap(); // ready: done cooking
        let counts = shop.store.kitchen_all_day().unwrap();
        assert!(counts.contains(&("Thali".to_string(), 1000)), "{counts:?}");
    }

    /// Two guests on D1 pay separately: the chaas goes to a separate bill on
    /// D1/2 (same area), each bill is paid on its own, and D1/2 goes away
    /// once paid.
    #[test]
    fn a_split_bill_is_paid_separately_and_its_companion_table_goes() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 2), (&shop.chaas, 1)]);
        let d1 = shop.table("D1");
        let order = shop.store.running_order(&d1.id).unwrap().unwrap();
        let all: Vec<String> = order.live_lines().map(|l| l.id.clone()).collect();
        let owner = shop.owner.clone();
        assert!(shop.store.split_running_lines(&all, &owner).is_err(), "something stays on D1");
        let chaas: Vec<String> = order.live_lines().filter(|l| l.name == "Chaas").map(|l| l.id.clone()).collect();
        let companion = shop.store.split_running_lines(&chaas, &owner).unwrap();
        assert_eq!(companion.name, "D1/2");
        assert_eq!(companion.area, "Dine In");
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(400).paise());
        assert_eq!(shop.table("D1/2").running_total_paise, Money::from_rupees(30).paise());

        let cart = shop.bill_cart("D1/2");
        let sale = shop
            .store
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Upi, Some(&companion.id), None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(30).paise());
        shop.store.tidy_split_tables().unwrap();
        assert!(shop.store.list_tables().unwrap().iter().all(|t| t.name != "D1/2"));
        // D1's own bill is untouched and still open.
        assert!(shop.store.running_order(&d1.id).unwrap().is_some());
        let _ = crate::print_share::take_captured();
    }

    /// Guests sit before any dish is punched: Free → Seated (no order) →
    /// In kitchen on first KOT; an empty seated table frees again.
    #[test]
    fn seating_marks_occupied_without_an_order_then_frees_or_cooks() {
        use crate::domain::FloorState;
        let shop = shop();
        let d2 = shop.table("D2");
        assert_eq!(d2.floor_state, FloorState::Free);
        shop.store.seat_table(&d2.id, &shop.owner).unwrap();
        let d2 = shop.table("D2");
        assert_eq!(d2.status, TableStatus::Occupied);
        assert_eq!(d2.floor_state, FloorState::Seated);
        assert!(shop.store.running_order(&d2.id).unwrap().is_none());
        // Leave without ordering.
        shop.store.free_table(&d2.id).unwrap();
        assert_eq!(shop.table("D2").floor_state, FloorState::Free);
        // Sit again, then send a KOT — Seated becomes In kitchen.
        let d2 = shop.table("D2");
        shop.store.seat_table(&d2.id, &shop.owner).unwrap();
        assert_eq!(shop.table("D2").floor_state, FloorState::Seated);
        shop.kot("D2", &[(&shop.thali, 1)]);
        assert_eq!(shop.table("D2").floor_state, FloorState::InKitchen);
        assert!(shop.store.running_order(&shop.table("D2").id).unwrap().is_some());
    }

    /// The floor follows the guests' visit, the same on every device:
    /// free → in kitchen → food ready → eating → bill printed → paid → free.
    #[test]
    fn the_floor_follows_the_visit_from_free_to_paid_and_back() {
        use crate::domain::FloorState;
        let shop = shop();
        let state = |shop: &Shop| shop.table("D2").floor_state;
        assert_eq!(state(&shop), FloorState::Free);
        let kots = shop.kot("D2", &[(&shop.thali, 1)]);
        assert_eq!(state(&shop), FloorState::InKitchen);
        let owner = shop.owner.clone();
        shop.store.advance_kot(&kots[0], &owner).unwrap(); // preparing
        assert_eq!(state(&shop), FloorState::InKitchen);
        shop.store.advance_kot(&kots[0], &owner).unwrap(); // ready
        assert_eq!(state(&shop), FloorState::FoodReady);
        shop.store.advance_kot(&kots[0], &owner).unwrap(); // served
        assert_eq!(state(&shop), FloorState::Eating);
        let d2 = shop.table("D2");
        let bill_text = crate::print_share::strip_kot_style_marks(
            &shop.store.print_running_bill(&d2.id, &owner, None).unwrap(),
        );
        let printed_inv = bill_text
            .lines()
            .find_map(|l| {
                l.split('\t').find_map(|cell| {
                    cell.strip_prefix("Bill No.: ")
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != "—")
                })
            })
            .expect("running bill must print Bill No.: <value>");
        assert!(
            printed_inv.starts_with("INV-"),
            "expected INV-… on paper, got {printed_inv:?} in:\n{bill_text}"
        );
        assert_eq!(state(&shop), FloorState::BillPrinted);
        let draft = shop.bill_cart("D2").to_sale_draft().unwrap();
        let sale = shop
            .store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d2.id), None, &owner)
            .unwrap();
        assert_eq!(
            sale.invoice_no, printed_inv,
            "settled sale must keep the number already on the printed bill"
        );
        // Payment frees the table at once — no stuck Paid / Ready step.
        assert_eq!(state(&shop), FloorState::Free);
        // …and seating new guests on a paid table starts a fresh visit.
        shop.kot("D2", &[(&shop.chaas, 1)]);
        let d2 = shop.table("D2");
        let draft = shop.bill_cart("D2").to_sale_draft().unwrap();
        shop.store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d2.id), None, &owner)
            .unwrap();
        shop.kot("D2", &[(&shop.thali, 1)]);
        let d2 = shop.table("D2");
        assert_eq!(d2.floor_state, FloorState::InKitchen);
        assert_eq!(d2.running_total_paise, Money::from_rupees(200).paise(), "only the new visit");
        // Accidental Print bill can be undone; empty bill-print frees.
        let d3 = shop.table("D3");
        shop.kot("D3", &[(&shop.chaas, 1)]);
        shop.store
            .print_running_bill(&d3.id, &owner, None)
            .unwrap();
        assert_eq!(shop.table("D3").floor_state, FloorState::BillPrinted);
        shop.store.undo_bill_print(&d3.id, &owner, None).unwrap();
        // KOT still open in the kitchen — back to In kitchen, not stuck Bill printed.
        assert_eq!(shop.table("D3").floor_state, FloorState::InKitchen);
        shop.store
            .print_running_bill(&d3.id, &owner, None)
            .unwrap();
        let line = shop
            .store
            .running_order(&d3.id)
            .unwrap()
            .unwrap()
            .live_lines()
            .next()
            .unwrap()
            .id
            .clone();
        shop.store
            .cancel_running_line(&line, None, "Mistake", false, &owner, None)
            .unwrap();
        assert_eq!(shop.table("D3").floor_state, FloorState::Free);
    }

    #[test]
    fn a_waiter_takes_orders_but_does_not_settle() {
        let shop = shop();
        shop.kot("D2", &[(&shop.thali, 1)]);
        let d2 = shop.table("D2");
        let draft = shop.bill_cart("D2").to_sale_draft().unwrap();
        let waiter = shop.waiter.clone();
        let err = shop
            .store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d2.id), None, &waiter)
            .unwrap_err();
        assert!(err.contains("not allowed"), "{err}");
        let cashier = shop.cashier.clone();
        shop.store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d2.id), None, &cashier)
            .unwrap();
    }

    /// Paying (or freeing) a table must not leave open KOTs that paint the
    /// *next* seating as "In kitchen" with nothing on the ticket.
    #[test]
    fn paying_clears_in_kitchen_so_the_next_guests_start_free() {
        use crate::domain::FloorState;
        let shop = shop();
        shop.kot("D2", &[(&shop.thali, 1)]);
        assert_eq!(shop.table("D2").floor_state, FloorState::InKitchen);
        let d2 = shop.table("D2");
        let draft = shop.bill_cart("D2").to_sale_draft().unwrap();
        let owner = shop.owner.clone();
        shop.store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d2.id), None, &owner)
            .unwrap();
        assert_eq!(shop.table("D2").floor_state, FloorState::Free);
        assert!(
            shop.store
                .list_open_kots()
                .unwrap()
                .iter()
                .all(|k| k.table_id != d2.id),
            "no open KOT may still name the freed table"
        );
        // Next guests sit with no order — must be Seated, not In kitchen.
        shop.store.seat_table(&d2.id, &owner).unwrap();
        assert_eq!(shop.table("D2").floor_state, FloorState::Seated);
        shop.store.free_table(&d2.id).unwrap();
        assert_eq!(shop.table("D2").floor_state, FloorState::Free);
    }

    /// A cashier can bump a kitchen ticket (one-device shops clear "In kitchen"
    /// without a Kitchen role login).
    #[test]
    fn a_cashier_can_advance_a_kitchen_ticket() {
        let shop = shop();
        let kots = shop.kot("D1", &[(&shop.thali, 1)]);
        shop.store
            .advance_kot(&kots[0], &shop.cashier)
            .expect("cashier advances New → Preparing");
    }

    /// Cancel after KOT: needs a reason and (for a cashier) a manager's PIN;
    /// part of a line can go; the kitchen gets a cancel slip; nothing is
    /// deleted and the report shows the wastage.
    #[test]
    fn cancelling_a_sent_item_is_reasoned_approved_and_kept() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 3)]);
        let d1 = shop.table("D1");
        let line = shop.store.running_order(&d1.id).unwrap().unwrap().lines[0].clone();
        let s = &shop.store;
        assert!(s.cancel_running_line(&line.id, Some(1000), "", true, &shop.cashier, None).is_err());
        let err = s
            .cancel_running_line(&line.id, Some(1000), "Guest changed mind", true, &shop.cashier, None)
            .unwrap_err();
        assert!(err.contains("approval"), "{err}");
        assert!(s
            .cancel_running_line(&line.id, Some(1000), "Guest changed mind", true, &shop.cashier, Some("1111"))
            .is_err(), "a cashier cannot approve");
        let slip = s
            .cancel_running_line(&line.id, Some(1000), "Guest changed mind", true, &shop.cashier, Some("9999"))
            .unwrap();
        let order = s.running_order(&d1.id).unwrap().unwrap();
        assert_eq!(order.lines.len(), 2, "the cancelled part is its own kept line");
        assert_eq!(order.lines[0].qty_milli, 2000);
        assert!(order.lines[1].cancelled && order.lines[1].prepared);
        assert_eq!(order.lines[1].approved_by, "Mona");
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(400).paise());
        let text = s.format_kot_text(&slip).unwrap();
        assert!(text.contains("CANCEL") && text.contains("Thali"), "{text}");
        let report = s.cancellations_and_nc_text().unwrap();
        assert!(report.contains("Guest changed mind") && report.contains("cooked"), "{report}");
    }

    /// An order with no table gets what a table's order gets (owner,
    /// 2026-12-26): cancel after KOT with a slip and a record, NC and
    /// charge again, and going to a table with its KOTs.
    #[test]
    fn an_order_with_no_table_cancels_gives_free_and_sits_down() {
        use crate::domain::{CounterEdit, OrderType};
        use crate::store::CounterSeat;
        let shop = shop();
        let s = &shop.store;
        let mut cart = Cart::default();
        cart.set_order_type(OrderType::Takeaway);
        cart.add_or_bump(&shop.thali);
        cart.add_or_bump(&shop.thali);
        cart.add_or_bump(&shop.chaas);
        let kots = s.send_kot(&cart.to_kot_draft().unwrap(), None, &shop.cashier).unwrap();
        cart.mark_new_lines_sent(&kots[0]);
        let thali = cart.lines.iter().position(|l| l.name == "Thali").unwrap();
        let chaas = cart.lines.iter().position(|l| l.name == "Chaas").unwrap();

        // Cancel one Thali: a reason, the right (a cashier needs approval).
        let mut one = cart.lines[thali].to_bill_line();
        one.qty_milli = 1000;
        assert!(s.cancel_counter_lines(&[one.clone()], "", false, "Takeaway", &shop.owner, None).is_err());
        let err = s
            .cancel_counter_lines(&[one.clone()], "Changed mind", false, "Takeaway", &shop.cashier, None)
            .unwrap_err();
        assert!(err.contains("approval"), "{err}");
        let slips = s
            .cancel_counter_lines(&[one], "Changed mind", true, "Takeaway", &shop.cashier, Some("9999"))
            .unwrap();
        assert_eq!(slips.len(), 1);
        let text = s.format_kot_text(&slips[0]).unwrap();
        assert!(text.contains("CANCEL") && text.contains("Thali") && text.contains("Takeaway"), "{text}");
        cart.apply_counter_edit(&CounterEdit::Drop(cart.counter_pick(thali, Some(1000)).into_iter().collect()));
        assert_eq!(cart.lines[thali].qty_milli, 1000, "one Thali left on the ticket");
        let report = s.cancellations_and_nc_text().unwrap();
        assert!(report.contains("Cancelled after KOT: 1") && report.contains("Changed mind"), "{report}");
        assert!(s.list_running_orders().unwrap().is_empty(), "the record is no open order");

        // NC the Chaas, then charge it again.
        let chaas_line = cart.lines[chaas].to_bill_line();
        assert!(s
            .set_counter_line_complimentary(&chaas_line, true, "Regular", "Takeaway", &shop.waiter, Some("9999"))
            .is_err(), "a waiter may not give food away");
        s.set_counter_line_complimentary(&chaas_line, true, "Regular", "Takeaway", &shop.owner, None)
            .unwrap();
        assert!(s.cancellations_and_nc_text().unwrap().contains("Complimentary (NC): 1"));
        s.set_counter_line_complimentary(&chaas_line, false, "", "Takeaway", &shop.owner, None)
            .unwrap();
        assert!(s.cancellations_and_nc_text().unwrap().contains("Complimentary (NC): 0"));

        // Sit down: Move needs a free table, Merge a running one.
        shop.kot("D2", &[(&shop.chaas, 1)]);
        let d1 = shop.table("D1");
        let d2 = shop.table("D2");
        assert!(s
            .counter_order_to_table(&d2.id, &cart.lines, CounterSeat::Move, None, &shop.owner, None)
            .is_err());
        assert!(s
            .counter_order_to_table(&d1.id, &cart.lines, CounterSeat::Merge, None, &shop.owner, None)
            .is_err());
        s.counter_order_to_table(&d1.id, &cart.lines, CounterSeat::Move, None, &shop.owner, None)
            .unwrap();
        let order = s.running_order(&d1.id).unwrap().unwrap();
        assert_eq!(order.live_lines().count(), 2);
        assert!(order.lines.iter().all(|l| l.kot_id == kots[0]), "sent dishes keep their KOT");
        let kot_table: String = s
            .conn
            .query_row("SELECT table_id FROM kot_tickets WHERE id = ?1", rusqlite::params![kots[0]], |r| r.get(0))
            .unwrap();
        assert_eq!(kot_table, d1.id, "the kitchen sees the table");
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(230).paise());
        // And a whole order merges onto a running table's bill.
        let mut more = Cart::default();
        more.add_or_bump(&shop.thali);
        s.counter_order_to_table(&d2.id, &more.lines, CounterSeat::Merge, None, &shop.owner, None)
            .unwrap();
        assert_eq!(shop.table("D2").running_total_paise, Money::from_rupees(230).paise());
    }

    #[test]
    fn complimentary_items_are_free_on_the_bill_and_visible_in_reports() {
        let shop = shop();
        shop.kot("D3", &[(&shop.thali, 1), (&shop.chaas, 2)]);
        let d3 = shop.table("D3");
        let chaas = shop
            .store
            .running_order(&d3.id)
            .unwrap()
            .unwrap()
            .lines
            .into_iter()
            .find(|l| l.name == "Chaas")
            .unwrap();
        let waiter = shop.waiter.clone();
        assert!(shop
            .store
            .set_running_line_complimentary(&chaas.id, true, "Regular guest", &waiter, Some("9999"))
            .is_err(), "a waiter may not give food away, even with a PIN");
        let owner = shop.owner.clone();
        shop.store
            .set_running_line_complimentary(&chaas.id, true, "Regular guest", &owner, None)
            .unwrap();
        assert_eq!(shop.table("D3").running_total_paise, Money::from_rupees(200).paise());
        let bill = shop
            .store
            .print_running_bill(&d3.id, &owner, None)
            .unwrap();
        assert!(bill.contains("NC") && bill.contains("Chaas"), "{bill}");
        let draft = shop.bill_cart("D3").to_sale_draft().unwrap();
        let sale = shop
            .store
            .finalize_sale(&draft, PayMethod::Upi, Some(&d3.id), None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(200).paise());
        let report = shop.store.cancellations_and_nc_text().unwrap();
        assert!(report.contains("Regular guest"), "{report}");
    }

    #[test]
    fn a_printed_bill_with_nothing_to_charge_still_frees_the_table() {
        // A dish still at ₹0 (fresh from the template) or an all-NC order:
        // Pay cannot close a zero sale, so list_tables heals Bill-printed
        // with nothing to collect (same end as Ready on the Floor).
        let shop = shop();
        let water = Product::new_basic(new_id(), "Water", Money(0));
        shop.store.upsert_product(&water).unwrap();
        shop.kot("D2", &[(&water, 1)]);
        let d2 = shop.table("D2");
        shop.store.print_running_bill(&d2.id, &shop.owner, None).unwrap();
        assert_eq!(shop.table("D2").status, TableStatus::Available);
        assert!(shop.store.running_order(&d2.id).unwrap().is_none());
    }

    #[test]
    fn cancelling_everything_sent_frees_the_table() {
        let shop = shop();
        shop.kot("D3", &[(&shop.thali, 1)]);
        let d3 = shop.table("D3");
        let line = shop.store.running_order(&d3.id).unwrap().unwrap().live_lines().next().unwrap().id.clone();
        shop.store
            .cancel_running_line(&line, None, "Guest left", false, &shop.owner, None)
            .unwrap();
        // Nothing left to cook or to bill: the table is free again, not
        // "Eating" (or "Bill printed") with an empty order.
        assert_eq!(shop.table("D3").status, TableStatus::Available);
        assert!(shop.store.running_order(&d3.id).unwrap().is_none());
    }

    #[test]
    fn printing_the_bill_marks_the_table_and_reprint_is_a_right() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 1)]);
        let d1 = shop.table("D1");
        shop.store.print_running_bill(&d1.id, &shop.cashier, None).unwrap();
        assert_eq!(shop.table("D1").status, TableStatus::PaymentPending);
        assert_eq!(
            shop.store.running_order(&d1.id).unwrap().unwrap().status,
            RunningOrderStatus::Printed
        );
        // Waiter preset: Reprint Allowed (guest bill / KOT again; settle stays Denied).
        shop.store
            .print_running_bill(&d1.id, &shop.waiter, None)
            .unwrap();
        shop.store.print_running_bill(&d1.id, &shop.cashier, None).unwrap();
        // More food after the print: back to running, bill must print again.
        shop.kot("D1", &[(&shop.chaas, 1)]);
        assert_eq!(shop.table("D1").status, TableStatus::Occupied);
        // Leaving is not paying.
        assert!(shop.store.free_table(&d1.id).is_err());
    }

    /// An order with no table takes the table's Print bill step (owner,
    /// 2026-11-15): refused while a dish is not with the kitchen, then the
    /// same bill with the order type where a table's name goes, and printing
    /// again needs the Reprint right.
    #[test]
    fn a_counter_order_prints_its_bill_like_a_table() {
        let shop = shop();
        let mut cart = Cart::default();
        cart.add_or_bump(&shop.thali);
        cart.add_or_bump(&shop.thali);
        cart.add_or_bump(&shop.chaas);
        let refused = shop
            .store
            .print_counter_bill(&cart.to_bill_lines(), "Counter", false, &shop.cashier, None)
            .unwrap_err();
        assert!(refused.contains("not with the kitchen"), "{refused}");
        let kots = shop.store.send_kot(&cart.to_kot_draft().unwrap(), None, &shop.waiter).unwrap();
        cart.mark_new_lines_sent(&kots[0]);
        let bill = shop
            .store
            .print_counter_bill(&cart.to_bill_lines(), "Counter", false, &shop.cashier, None)
            .unwrap();
        let plain = crate::print_share::strip_kot_style_marks(&bill);
        assert!(plain.contains("Counter"), "the order type stands for the table:\n{plain}");
        assert!(plain.contains("Thali") && plain.contains("Chaas"), "{plain}");
        assert!(plain.contains("430"), "total of 2 Thali + 1 Chaas:\n{plain}");
        assert!(plain.contains("Cashier: Cash"), "{plain}");
        assert!(
            plain.lines().any(|l| l.starts_with("Bill No.: INV-")),
            "counter bill must print an invoice number, got:\n{plain}"
        );
        // Printing again is a reprint: the kitchen's preset may not.
        shop.store
            .add_staff("Raju", StaffRole::Kitchen, "Cook", "3333", &shop.owner)
            .unwrap();
        let cook = shop
            .store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.name == "Raju")
            .unwrap();
        assert!(shop
            .store
            .print_counter_bill(&cart.to_bill_lines(), "Counter", true, &cook, None)
            .is_err());
        shop.store
            .print_counter_bill(&cart.to_bill_lines(), "Counter", true, &shop.cashier, None)
            .unwrap();
    }

    #[test]
    fn moving_and_merging_keeps_one_order_and_frees_the_old_table() {
        let shop = shop();
        shop.kot("D1", &[(&shop.thali, 1)]);
        let (d1, d2, d3) = (shop.table("D1"), shop.table("D2"), shop.table("D3"));
        let order_id = shop.store.running_order(&d1.id).unwrap().unwrap().id;
        let s = &shop.store;
        s.move_table(&d1.id, &d2.id, &shop.waiter, None).unwrap();
        assert_eq!(shop.table("D1").status, TableStatus::Available);
        let moved = s.running_order(&d2.id).unwrap().unwrap();
        assert_eq!(moved.id, order_id, "same order, new table");
        assert_eq!(shop.table("D2").occupied_at, d1.occupied_at, "minutes travel");

        shop.kot("D3", &[(&shop.chaas, 2)]);
        assert!(s.move_table(&d3.id, &d2.id, &shop.waiter, None).is_err(), "busy: merge instead");
        s.merge_tables(&d3.id, &d2.id, &shop.waiter, None).unwrap();
        assert_eq!(shop.table("D3").status, TableStatus::Available);
        assert_eq!(
            shop.table("D2").running_total_paise,
            Money::from_rupees(260).paise()
        );

        // Move one item to a parcel: the parcel opens, D2 keeps the rest.
        let thali = s.running_order(&d2.id).unwrap().unwrap().lines[0].id.clone();
        let p1 = shop.table("P1");
        s.move_running_lines(&[thali], &p1.id, &shop.waiter, None).unwrap();
        assert_eq!(shop.table("P1").running_total_paise, Money::from_rupees(200).paise());
        assert_eq!(shop.table("D2").running_total_paise, Money::from_rupees(60).paise());
    }

    /// "Call waiter" on D1: every device's Floor shows the call on D1 until
    /// someone answers it. It goes with the guests when they move or join
    /// another table, and never outlives them: once they pay, the next
    /// guests at that table start with no call.
    #[test]
    fn a_waiter_call_shows_on_its_table_until_answered_and_leaves_with_the_guests() {
        let shop = shop();
        let s = &shop.store;
        shop.kot("D1", &[(&shop.thali, 1)]);
        let d1 = shop.table("D1");
        assert!(d1.waiter_called_at.is_empty(), "nobody called yet");
        let call = s.queue_waiter_call(&d1.id, "service", &shop.waiter).unwrap();
        assert_eq!(shop.table("D1").waiter_called_at, call.created_at);
        assert!(shop.table("D2").waiter_called_at.is_empty(), "only the table that called");

        // Answered: the tile drops it. A second device answering a moment
        // later changes nothing and is not an error.
        assert_eq!(s.clear_waiter_calls(&d1.id, &shop.waiter).unwrap(), 1);
        assert!(shop.table("D1").waiter_called_at.is_empty());
        assert_eq!(s.clear_waiter_calls(&d1.id, &shop.waiter).unwrap(), 0);
        assert!(s.list_open_waiter_calls().unwrap().is_empty());
        let answered = s
            .list_audit(100)
            .unwrap()
            .into_iter()
            .filter(|a| a.action == "waiter.clear")
            .count();
        assert_eq!(answered, 1, "one answer, kept once in the audit");

        // Called twice: the tile counts from the first; one answer clears both.
        let first = s.queue_waiter_call(&d1.id, "service", &shop.waiter).unwrap();
        s.queue_waiter_call(&d1.id, "service", &shop.waiter).unwrap();
        assert_eq!(shop.table("D1").waiter_called_at, first.created_at);

        // The guests move to D2: their call moves with them.
        let d2 = shop.table("D2");
        s.move_table(&d1.id, &d2.id, &shop.waiter, None).unwrap();
        assert!(shop.table("D1").waiter_called_at.is_empty());
        assert_eq!(shop.table("D2").waiter_called_at, first.created_at);

        // They join D3, seated after they called: still waiting, still shown.
        shop.kot("D3", &[(&shop.chaas, 1)]);
        let d3 = shop.table("D3");
        assert!(d3.occupied_at > first.created_at, "D3 sat down after the call");
        s.merge_tables(&d2.id, &d3.id, &shop.waiter, None).unwrap();
        assert!(shop.table("D2").waiter_called_at.is_empty());
        assert_eq!(shop.table("D3").waiter_called_at, d3.occupied_at);
        assert_eq!(s.list_open_waiter_calls().unwrap().len(), 2);

        // They pay and leave without anyone answering: no call is left for
        // the next guests at D3.
        let draft = shop.bill_cart("D3").to_sale_draft().unwrap();
        s.finalize_sale(&draft, PayMethod::Cash, Some(&d3.id), None, &shop.owner)
            .unwrap();
        assert!(shop.table("D3").waiter_called_at.is_empty());
        s.seat_table(&d3.id, &shop.owner).unwrap();
        assert!(shop.table("D3").waiter_called_at.is_empty(), "a call from the last guests");
        assert!(s.list_open_waiter_calls().unwrap().is_empty());
    }

    #[test]
    fn a_table_with_nothing_to_charge_releases_without_a_bill() {
        let shop = shop();
        shop.kot("D1", &[(&shop.chaas, 1)]);
        let d1 = shop.table("D1");
        let line = shop.store.running_order(&d1.id).unwrap().unwrap().lines[0].id.clone();
        shop.store
            .set_running_line_complimentary(&line, true, "Water for driver", &shop.owner, None)
            .unwrap();
        shop.store.free_table(&d1.id).unwrap();
        assert_eq!(shop.table("D1").status, TableStatus::Available);
        assert!(shop.store.running_order(&d1.id).unwrap().is_none());
    }

    /// Each variant is an item of its own (UUID, price, station, stock);
    /// quick entry makes them, the group only labels them; an AC table pays
    /// the AC price.
    #[test]
    fn variants_are_items_of_their_own_and_area_prices_price_the_line() {
        use crate::domain::ModifierOption;
        let shop = shop();
        let mut base = Product::new_basic(new_id(), "Paneer Tikka", Money::from_rupees(200));
        base.set_area_prices(&[ModifierOption { name: "AC".into(), price_paise: Money::from_rupees(150).paise() , group: String::new() }]);
        let owner = shop.owner.clone();
        let made = shop
            .store
            .add_variant_items(
                &base,
                &[
                    ModifierOption { name: "Half".into(), price_paise: Money::from_rupees(120).paise() , group: String::new() },
                    ModifierOption { name: "Full".into(), price_paise: Money::from_rupees(200).paise() , group: String::new() },
                ],
                None,
                &owner,
            )
            .unwrap();
        assert_eq!(made.len(), 2);
        assert_ne!(made[0].id, made[1].id, "each variant has its own UUID");
        assert!(made.iter().all(|p| p.id != base.id));
        let half = shop.store.get_product(&made[0].id).unwrap().unwrap();
        let full = shop.store.get_product(&made[1].id).unwrap().unwrap();
        assert_eq!((half.name.as_str(), half.price), ("Paneer Tikka (Half)", Money::from_rupees(120)));
        assert_eq!(full.group_name, "Paneer Tikka");
        // Each variant is edited on its own: sold out Full leaves Half on sale.
        shop.store.set_product_available(&full.id, false).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump_in_stock(&half).unwrap();
        cart.add_or_bump_in_stock(&half).unwrap();
        let full = shop.store.get_product(&full.id).unwrap().unwrap();
        assert!(cart.add_or_bump_in_stock(&full).is_err());
        // The base's AC price was for the full dish — it is not copied; each
        // variant gets its own area prices.
        assert_eq!(half.price_in_area("ac"), Money::from_rupees(120));
        assert!(half.aliases().is_empty());
        assert_eq!(cart.lines.len(), 1);
        assert_eq!(cart.applied_total(), Money::from_rupees(240));
        let d1 = shop.table("D1");
        let draft = cart.to_sale_draft().unwrap();
        shop.store
            .finalize_sale(&draft, PayMethod::Cash, Some(&d1.id), None, &owner)
            .unwrap();
        let report = shop.store.restaurant_day_report_text().unwrap();
        assert!(report.contains("By dish group") && report.contains("Paneer Tikka · ×2"), "{report}");
    }

    #[test]
    fn owner_set_rights_override_the_role_preset() {
        let shop = shop();
        let mut features = shop.waiter.features.clone();
        let mut rights = shop.waiter.rights();
        rights.settle = RightLevel::Allowed;
        features.rights = Some(rights);
        shop.store
            .set_staff_features(&shop.waiter.id, &features, &shop.owner)
            .unwrap();
        let waiter = shop
            .store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.name == "Wasim")
            .unwrap();
        assert!(shop.store.check_right(&waiter, crate::domain::Right::Settle, None).is_ok());
    }

    #[test]
    fn floor_ranges_skip_existing_tables_and_settlement_keeps_tips_apart() {
        let shop = shop();
        assert_eq!(shop.store.add_tables_range("D", 1, 5, "Dine In").unwrap(), 2);
        // Fresh shops seed T1–T24 (unnamed) + Parcel P1–P24; shop() adds Dine In.
        assert_eq!(shop.store.list_areas().unwrap(), vec!["", "Dine In", "Parcel"]);
        let names: Vec<String> = shop
            .store
            .list_tables()
            .unwrap()
            .into_iter()
            .filter(|t| !t.area.is_empty())
            .map(|t| t.name)
            .collect();
        let mut want: Vec<String> = (1..=5).map(|n| format!("D{n}")).collect();
        want.extend((1..=24).map(|n| format!("P{n}")));
        assert_eq!(names, want);

        shop.kot("P1", &[(&shop.thali, 1)]);
        let p1 = shop.table("P1");
        let draft = shop.bill_cart("P1").to_sale_draft().unwrap();
        let owner = shop.owner.clone();
        let sale = shop
            .store
            .finalize_sale(&draft, PayMethod::Cash, Some(&p1.id), None, &owner)
            .unwrap();
        shop.store
            .record_settlement(&sale.id, Money::from_rupees(500).paise(), Money::from_rupees(250).paise(), Money::from_rupees(50).paise(), "cash", &owner)
            .unwrap();
        assert_eq!(shop.store.today_tips_paise().unwrap(), Money::from_rupees(50).paise());
        assert_eq!(shop.store.today_totals().unwrap().revenue_paise, Money::from_rupees(200).paise());
    }

    /// Punch without Send KOT, open another table, come back — pending still
    /// on D1. Send KOT promotes; clearing the last pending frees the table.
    #[test]
    fn pending_ticket_bounces_promotes_and_frees_when_empty() {
        let shop = shop();
        let d1 = shop.table("D1");
        let waiter = shop.waiter.clone();
        shop.store
            .bump_pending_product(&d1.id, &shop.thali, 1000, "", &waiter)
            .unwrap();
        shop.store
            .bump_pending_product(&d1.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        assert_eq!(shop.table("D1").status, TableStatus::Occupied);
        assert_eq!(
            shop.table("D1").running_total_paise,
            Money::from_rupees(230).paise()
        );
        // Bounce: look at D2, then D1 again — pending still there.
        assert!(shop.store.running_order(&shop.table("D2").id).unwrap().is_none());
        let order = shop.store.running_order(&d1.id).unwrap().unwrap();
        let cart = Cart {
            lines: order.to_cart_lines(),
            ..Default::default()
        };
        assert_eq!(cart.lines.len(), 2);
        assert!(cart.lines.iter().all(|l| !l.is_sent()));

        let draft = cart.to_kot_draft().unwrap();
        shop.store.send_kot(&draft, Some(&d1.id), &waiter).unwrap();
        let order = shop.store.running_order(&d1.id).unwrap().unwrap();
        assert!(order.live_lines().all(|l| !l.kot_id.is_empty()));
        let cart2 = Cart {
            lines: order.to_cart_lines(),
            ..Default::default()
        };
        assert!(cart2.lines.iter().all(|l| l.is_sent()));

        // Fresh pending only, then remove — table frees.
        let d2 = shop.table("D2");
        shop.store
            .bump_pending_product(&d2.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        assert_eq!(shop.table("D2").status, TableStatus::Occupied);
        shop.store
            .bump_pending_product(&d2.id, &shop.chaas, -1000, "", &waiter)
            .unwrap();
        assert_eq!(shop.table("D2").status, TableStatus::Available);
        assert!(shop.store.running_order(&d2.id).unwrap().is_none());
    }

    /// The table's live lines as (dish, note, qty) once its KOT is sent,
    /// with a check that every one of them did go to the kitchen.
    fn sent_lines(shop: &Shop, table: &str) -> Vec<(String, String, i64)> {
        let tid = shop.table(table).id;
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let mut lines: Vec<_> = order
            .live_lines()
            .map(|l| {
                assert!(!l.kot_id.is_empty(), "{table}: {} {:?} was not sent", l.name, l.note);
                (l.name.clone(), l.note.clone(), l.qty_milli)
            })
            .collect();
        lines.sort();
        lines
    }

    fn raita() -> ModifierOption {
        ModifierOption {
            name: "Extra raita".into(),
            price_paise: Money::from_rupees(40).paise(),
            group: String::new(),
        }
    }

    /// A note written on a picked dish goes to the kitchen with the dish,
    /// once. A pick puts the dish on the order (pending, no note); the note
    /// is written on the ticket afterwards. Send matched the ticket's lines
    /// to the order's by dish and note, so the noted line found none and
    /// was seated again: both went to the kitchen and onto the bill, a
    /// second dish nobody ordered. The ticket names its line (loaded from
    /// the books); from an extra till it reaches the shop device as JSON.
    #[test]
    fn a_note_on_a_picked_dish_sends_it_once_with_its_note() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        for (table, over_the_wifi) in [("D1", false), ("D2", true)] {
            let tid = shop.table(table).id;
            shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
            shop.store.bump_pending_product(&tid, &shop.chaas, 1000, "", &waiter).unwrap();
            let order = shop.store.running_order(&tid).unwrap().unwrap();
            let mut cart = Cart { lines: order.to_cart_lines(), ..Default::default() };
            let thali = cart.lines.iter().position(|l| l.product_id == shop.thali.id).unwrap();
            cart.set_note(thali, "less oil, no onion").unwrap();
            let mut draft = cart.to_kot_draft().unwrap();
            if over_the_wifi {
                draft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
            }
            shop.store.send_kot(&draft, Some(&tid), &waiter).unwrap();
            assert_eq!(
                sent_lines(&shop, table),
                [
                    ("Chaas".into(), "".into(), 1000),
                    ("Thali".into(), "less oil, no onion".into(), 1000),
                ],
                "{table}"
            );
            assert_eq!(
                shop.table(table).running_total_paise,
                Money::from_rupees(230).paise(),
                "{table}"
            );
        }
    }

    /// Options chosen on a picked dish go with it, once: the kitchen reads
    /// them in its note and the bill charges them in its price. The dish
    /// used to go twice, once bare at the menu price.
    #[test]
    fn options_on_a_picked_dish_send_it_once_at_its_price() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let mut cart = Cart { lines: order.to_cart_lines(), ..Default::default() };
        assert!(cart.toggle_modifier(0, &raita()).unwrap());
        assert_eq!(cart.lines[0].unit_price, Money::from_rupees(240));
        shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        assert_eq!(sent_lines(&shop, "D1"), [("Thali".into(), "Extra raita".into(), 1000)]);
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(240).paise());
    }

    /// A ticket that has not caught up with its picks names no line on the
    /// order: an extra till whose pick is still on its way back (or a
    /// ticket from before tickets named their lines). Send finds each dish
    /// by its pick, and a dish with a note and options still goes once, at
    /// its price with options.
    #[test]
    fn a_ticket_that_has_not_caught_up_still_sends_each_dish_once() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        let mut cart = Cart::default();
        for dish in [&shop.thali, &shop.chaas] {
            shop.store.bump_pending_product(&tid, dish, 1000, "", &waiter).unwrap();
            cart.add_or_bump(dish);
        }
        assert!(cart.lines.iter().all(|l| l.running_line_id.is_empty()));
        cart.set_note(0, "less oil").unwrap();
        assert!(cart.toggle_modifier(0, &raita()).unwrap());
        shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        assert_eq!(
            sent_lines(&shop, "D1"),
            [
                ("Chaas".into(), "".into(), 1000),
                ("Thali".into(), "Extra raita, less oil".into(), 1000),
            ]
        );
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(270).paise());
    }

    /// An extra till's ticket that has not caught up still has no line id.
    /// Its Unit @ (same empty note as the pick) matched by dish and note,
    /// but Send only claimed the line and never wrote the price: the bill
    /// kept the menu ₹200. The typed ₹180 now reaches the order.
    #[test]
    fn an_unnamed_ticket_line_sends_its_typed_unit_price() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&shop.thali);
        assert!(cart.lines[0].running_line_id.is_empty());
        cart.set_unit_price(0, Money::from_rupees(180)).unwrap();
        shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let line = order.live_lines().next().unwrap();
        assert_eq!(line.unit_price_paise, Money::from_rupees(180).paise());
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(180).paise());
        assert_eq!(sent_lines(&shop, "D1"), [("Thali".into(), "".into(), 1000)]);
    }

    /// Two tills pick the same dish for one table before either sends: the
    /// order holds both on one line. A note written on one till's ticket
    /// goes on that till's dish only, whether its ticket names the line or
    /// not; the other dish goes as it was picked. Both go, once each.
    #[test]
    fn a_note_on_one_tills_pick_leaves_the_other_tills_pick_alone() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        for (table, named) in [("D1", true), ("D2", false)] {
            let tid = shop.table(table).id;
            shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
            let mut cart = Cart::default();
            cart.add_or_bump(&shop.thali);
            if named {
                cart.lines[0].running_line_id =
                    shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().unwrap();
            }
            // The other till's pick, before this one sends.
            shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
            cart.set_note(0, "less oil").unwrap();
            shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
            assert_eq!(
                sent_lines(&shop, table),
                [("Thali".into(), "".into(), 1000), ("Thali".into(), "less oil".into(), 1000)],
                "{table}"
            );
            assert_eq!(
                shop.table(table).running_total_paise,
                Money::from_rupees(400).paise(),
                "{table}"
            );
        }
    }

    /// A dish rung up on the counter with a note, then given a table, is on
    /// the order with that note. Its note changed on the table's ticket
    /// goes onto that line: found by dish and note, the changed note found
    /// nothing and the dish was seated a second time.
    #[test]
    fn a_changed_note_on_a_seated_dish_sends_it_once() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        let mut counter = Cart::default();
        counter.add_or_bump(&shop.thali);
        counter.set_note(0, "less oil").unwrap();
        shop.store.seat_unsent_lines(&tid, &counter.lines, &waiter).unwrap();
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let mut cart = Cart { lines: order.to_cart_lines(), ..Default::default() };
        cart.set_note(0, "no oil").unwrap();
        shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        assert_eq!(sent_lines(&shop, "D1"), [("Thali".into(), "no oil".into(), 1000)]);
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(200).paise());
    }

    /// How many kitchen tickets `table` has open.
    fn kots_on(shop: &Shop, table: &str) -> usize {
        let tid = shop.table(table).id;
        shop.store.list_open_kots().unwrap().iter().filter(|k| k.table_id == tid).count()
    }

    /// Two tills show a table's dishes not sent yet, and both press Send,
    /// one a moment after the other. The later ticket names the order's
    /// lines, which the first Send has just sent: the shop device seated
    /// each again as a new dish, so the kitchen cooked it twice and the
    /// bill charged it twice (₹460 for ₹230). The later Send now finds them
    /// sent and sends nothing new. Over the wifi (an extra till's KOT, or
    /// one that waited in its outbox) the same.
    #[test]
    fn a_dish_another_till_sent_first_is_not_sent_again() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        for (table, over_the_wifi) in [("D1", false), ("D2", true)] {
            let tid = shop.table(table).id;
            shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
            shop.store.bump_pending_product(&tid, &shop.chaas, 1000, "", &waiter).unwrap();
            let late = shop.bill_cart(table);
            let first = shop.bill_cart(table).to_kot_draft().unwrap();
            assert_eq!(shop.store.send_kot(&first, Some(&tid), &waiter).unwrap().len(), 1);
            let mut draft = late.to_kot_draft().unwrap();
            if over_the_wifi {
                draft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
            }
            let sent = shop.store.send_kot(&draft, Some(&tid), &waiter).unwrap();
            assert_eq!(sent, Vec::<String>::new(), "{table}");
            assert_eq!(
                sent_lines(&shop, table),
                [("Chaas".into(), "".into(), 1000), ("Thali".into(), "".into(), 1000)],
                "{table}"
            );
            assert_eq!(
                shop.table(table).running_total_paise,
                Money::from_rupees(230).paise(),
                "{table}"
            );
            assert_eq!(kots_on(&shop, table), 1, "{table}");
        }
    }

    /// The later ticket also has a dish of its own, picked after the first
    /// Send: that dish goes, and the one already sent does not go again.
    #[test]
    fn a_late_ticket_sends_only_its_new_dishes() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let mut late = shop.bill_cart("D1");
        let first = shop.bill_cart("D1").to_kot_draft().unwrap();
        shop.store.send_kot(&first, Some(&tid), &waiter).unwrap();
        // This till's own pick, on a ticket that has not caught up.
        shop.store.bump_pending_product(&tid, &shop.chaas, 1000, "", &waiter).unwrap();
        late.add_or_bump(&shop.chaas);
        let sent = shop.store.send_kot(&late.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(
            sent_lines(&shop, "D1"),
            [("Chaas".into(), "".into(), 1000), ("Thali".into(), "".into(), 1000)]
        );
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(230).paise());
        assert_eq!(kots_on(&shop, "D1"), 2);
    }

    /// A later Send whose dish left the table meanwhile: moved to another
    /// table, cancelled, or paid for. The shop device seated it again as a
    /// new dish: a second Thali for the kitchen, and on a table just paid
    /// a new order nobody asked for. It now says the item is no longer on
    /// the order, and the books stay as they were.
    #[test]
    fn a_late_send_of_a_dish_moved_cancelled_or_paid_changes_nothing() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let owner = shop.owner.clone();
        let gone = Err("That item is no longer on the order".to_string());
        // A Thali picked on `table`, and a ticket showing it not sent.
        let late_ticket = |table: &str| {
            let tid = shop.table(table).id;
            shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
            (tid, shop.bill_cart(table))
        };
        let send_now = |table: &str| {
            let draft = shop.bill_cart(table).to_kot_draft().unwrap();
            shop.store.send_kot(&draft, Some(&shop.table(table).id), &waiter).unwrap();
        };

        // Moved to D2 before anyone sent it: it waits for D2's own Send.
        let (d1, late) = late_ticket("D1");
        let d2 = shop.table("D2").id;
        let thali = late.lines[0].running_line_id.clone();
        shop.store.move_running_lines(&[thali], &d2, &owner, None).unwrap();
        assert_eq!(shop.store.send_kot(&late.to_kot_draft().unwrap(), Some(&d1), &waiter), gone);
        assert!(shop.store.running_order(&d1).unwrap().is_none());
        assert_eq!(shop.table("D1").status, TableStatus::Available);
        let on_d2 = shop.store.running_order(&d2).unwrap().unwrap();
        assert!(on_d2.live_lines().all(|l| l.kot_id.is_empty()));
        assert_eq!(shop.table("D2").running_total_paise, Money::from_rupees(200).paise());

        // Sent with a Chaas, then cancelled: the Chaas stays, sent once.
        let (d3, _) = late_ticket("D3");
        shop.store.bump_pending_product(&d3, &shop.chaas, 1000, "", &waiter).unwrap();
        let late = shop.bill_cart("D3");
        send_now("D3");
        let thali = late.lines.iter().find(|l| l.product_id == shop.thali.id).unwrap();
        let thali = thali.running_line_id.clone();
        shop.store.cancel_running_line(&thali, None, "guest left", false, &owner, None).unwrap();
        assert_eq!(shop.store.send_kot(&late.to_kot_draft().unwrap(), Some(&d3), &waiter), gone);
        assert_eq!(sent_lines(&shop, "D3"), [("Chaas".into(), "".into(), 1000)]);
        assert_eq!(shop.table("D3").running_total_paise, Money::from_rupees(30).paise());

        // Sent, then paid: the table is free, and stays free.
        let (p1, late) = late_ticket("P1");
        send_now("P1");
        let bill = shop.bill_cart("P1").to_sale_draft().unwrap();
        shop.store.finalize_sale(&bill, PayMethod::Cash, Some(&p1), None, &owner).unwrap();
        assert_eq!(shop.store.send_kot(&late.to_kot_draft().unwrap(), Some(&p1), &waiter), gone);
        assert!(shop.store.running_order(&p1).unwrap().is_none());
        assert_eq!(shop.table("P1").status, TableStatus::Available);
    }

    const ORDER_CHANGED: &str = "This table's order has changed — check it, then Take payment";

    /// Sales the books hold for `table`.
    fn sales_on(shop: &Shop, table: &str) -> Vec<i64> {
        let tid = shop.table(table).id;
        let mut totals: Vec<i64> = shop
            .store
            .recent_sales(500)
            .unwrap()
            .into_iter()
            .filter(|s| s.table_id.as_deref() == Some(tid.as_str()))
            .map(|s| s.total_paise)
            .collect();
        totals.sort();
        totals
    }

    /// The bill on one till's screen while another till changes the table:
    /// a dish added and sent, one cancelled (or part of one), one moved to
    /// another table. Charged as it stood, the payment closed the whole
    /// order: the new dish was never billed, and a cancelled or moved dish
    /// was charged. The books now refuse a bill that is not the table's
    /// order and change nothing; the bill as the order is now is taken.
    #[test]
    fn a_bill_the_order_has_moved_on_from_is_not_charged() {
        let shop = shop();
        let owner = shop.owner.clone();
        let changed = Err(ORDER_CHANGED.to_string());
        let pay = |bill: &crate::domain::SaleDraft, table: &str| {
            shop.store
                .finalize_sale(bill, PayMethod::Cash, Some(&shop.table(table).id), None, &owner)
                .map(|s| s.total_paise)
        };
        let rupees = |r: i64| Money::from_rupees(r).paise();

        // Another till sends a Chaas while D1's ₹200 bill is on the screen.
        shop.kot("D1", &[(&shop.thali, 1)]);
        let stale = shop.bill_cart("D1").to_sale_draft().unwrap();
        shop.kot("D1", &[(&shop.chaas, 1)]);
        assert_eq!(pay(&stale, "D1"), changed);
        assert_eq!(sent_lines(&shop, "D1").len(), 2);
        assert_eq!(shop.table("D1").running_total_paise, rupees(230));
        assert_eq!(sales_on(&shop, "D1"), Vec::<i64>::new());
        assert_eq!(pay(&shop.bill_cart("D1").to_sale_draft().unwrap(), "D1"), Ok(rupees(230)));
        assert!(shop.store.running_order(&shop.table("D1").id).unwrap().is_none());

        // D2's Chaas cancelled, and one of D3's two Thali.
        shop.kot("D2", &[(&shop.thali, 1), (&shop.chaas, 1)]);
        shop.kot("D3", &[(&shop.thali, 2)]);
        for (table, dish, part, left) in [("D2", &shop.chaas, None, 200), ("D3", &shop.thali, Some(1000), 200)] {
            let stale = shop.bill_cart(table).to_sale_draft().unwrap();
            let line = shop.bill_cart(table).lines.into_iter().find(|l| l.product_id == dish.id).unwrap();
            shop.store
                .cancel_running_line(&line.running_line_id, part, "guest changed mind", false, &owner, None)
                .unwrap();
            assert_eq!(pay(&stale, table), changed, "{table}");
            assert_eq!(shop.table(table).running_total_paise, rupees(left), "{table}");
            assert_eq!(pay(&shop.bill_cart(table).to_sale_draft().unwrap(), table), Ok(rupees(left)), "{table}");
        }

        // P2's Chaas moved to P3: P2 pays its Thali, P3 still owes the Chaas.
        shop.kot("P2", &[(&shop.thali, 1), (&shop.chaas, 1)]);
        let stale = shop.bill_cart("P2").to_sale_draft().unwrap();
        let chaas = shop.bill_cart("P2").lines.into_iter().find(|l| l.product_id == shop.chaas.id).unwrap();
        shop.store
            .move_running_lines(&[chaas.running_line_id], &shop.table("P3").id, &owner, None)
            .unwrap();
        assert_eq!(pay(&stale, "P2"), changed);
        assert_eq!(pay(&shop.bill_cart("P2").to_sale_draft().unwrap(), "P2"), Ok(rupees(200)));
        assert_eq!(shop.table("P3").running_total_paise, rupees(30));
    }

    /// Two tills take payment for the same table, one after the other (an
    /// extra till's payment can wait in its outbox while the counter takes
    /// it). The second payment wrote a second sale: ₹400 in the books for a
    /// ₹200 table. It is refused now, also once the next guests sit down.
    #[test]
    fn a_table_already_paid_is_not_paid_again() {
        let shop = shop();
        let owner = shop.owner.clone();
        let p1 = shop.table("P1").id;
        shop.kot("P1", &[(&shop.thali, 1)]);
        let counter = shop.bill_cart("P1").to_sale_draft().unwrap();
        let till: crate::domain::SaleDraft =
            serde_json::from_str(&serde_json::to_string(&counter).unwrap()).unwrap();
        shop.store.finalize_sale(&counter, PayMethod::Cash, Some(&p1), None, &owner).unwrap();
        let again = shop.store.finalize_sale(&till, PayMethod::Upi, Some(&p1), None, &owner);
        assert_eq!(again.map(|s| s.total_paise), Err(ORDER_CHANGED.to_string()));
        assert_eq!(sales_on(&shop, "P1"), [Money::from_rupees(200).paise()]);
        assert_eq!(shop.table("P1").status, TableStatus::Available);
        // The next guests' order is not theirs either.
        shop.kot("P1", &[(&shop.chaas, 1)]);
        let again = shop.store.finalize_sale(&till, PayMethod::Upi, Some(&p1), None, &owner);
        assert_eq!(again.map(|s| s.total_paise), Err(ORDER_CHANGED.to_string()));
        assert_eq!(shop.table("P1").running_total_paise, Money::from_rupees(30).paise());
    }

    /// What is compared is which dishes and how many, not their price: an
    /// offer or a typed price at payment is the till's to make. A bill that
    /// names no order line (an extra till's dishes still on their way, or a
    /// till from before bills named them) is compared dish by dish.
    #[test]
    fn a_bill_of_the_same_dishes_is_charged_at_its_own_price() {
        let shop = shop();
        let owner = shop.owner.clone();
        shop.kot("D1", &[(&shop.thali, 2), (&shop.chaas, 1)]);
        let mut cart = shop.bill_cart("D1");
        let thali = cart.lines.iter().position(|l| l.product_id == shop.thali.id).unwrap();
        cart.lines[thali].line_total_override = Some(Money::from_rupees(350));
        let bill = cart.to_sale_draft().unwrap();
        let sale = shop
            .store
            .finalize_sale(&bill, PayMethod::Cash, Some(&shop.table("D1").id), None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(380).paise());

        for (table, marker) in [("D2", ""), ("D3", "queued:job-7")] {
            shop.kot(table, &[(&shop.thali, 1), (&shop.chaas, 1)]);
            let mut bill = shop.bill_cart(table).to_sale_draft().unwrap();
            for line in &mut bill.lines {
                line.running_line_id = marker.to_string();
            }
            let tid = shop.table(table).id;
            let mut stale = bill.clone();
            stale.lines.retain(|l| l.product_id == shop.thali.id);
            stale.lines_total_paise = stale.lines.iter().map(|l| l.line_total_paise).sum();
            stale.total_paise = stale.lines_total_paise;
            let refused = shop.store.finalize_sale(&stale, PayMethod::Cash, Some(&tid), None, &owner);
            assert_eq!(refused.map(|s| s.total_paise), Err(ORDER_CHANGED.to_string()), "{table}");
            let sale = shop.store.finalize_sale(&bill, PayMethod::Cash, Some(&tid), None, &owner).unwrap();
            assert_eq!(sale.total_paise, Money::from_rupees(230).paise(), "{table}");
        }
    }

    /// An Applied total is for the quantity it was typed for. A pick of one
    /// more, or a − on the ticket, changes the quantity on the order, and
    /// the ticket drops its Applied total then; the order kept it, so the
    /// bill charged ₹350 for three Thali the ticket showed at ₹600.
    #[test]
    fn a_new_quantity_drops_the_applied_total_typed_for_the_old_one() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let owner = shop.owner.clone();
        let tid = shop.table("D1").id;
        shop.store.bump_pending_product(&tid, &shop.thali, 2000, "", &waiter).unwrap();
        let line_id = shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().unwrap();
        let thali = Money::from_rupees(200).paise();
        shop.store
            .set_running_line_pricing(&line_id, thali, Money::from_rupees(350).paise(), &owner)
            .unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(350).paise());
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(600).paise());
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let cart = Cart { lines: order.to_cart_lines(), ..Default::default() };
        assert_eq!(cart.lines[0].line_total_override, None);
        assert_eq!(cart.lines[0].applied_total(), Money::from_rupees(600));
        shop.store.bump_pending_product(&tid, &shop.thali, -1000, "", &waiter).unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(400).paise());
        // Seated onto the same line (a till's ticket from the counter).
        shop.store
            .set_running_line_pricing(&line_id, thali, Money::from_rupees(350).paise(), &owner)
            .unwrap();
        let mut counter = Cart::default();
        counter.add_or_bump(&shop.thali);
        shop.store.seat_unsent_lines(&tid, &counter.lines, &waiter).unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(600).paise());
    }

    /// Part of a sent line cancelled: the rest is billed at its own price,
    /// not at the Applied total typed for the whole line (₹350 for one
    /// Thali left of two).
    #[test]
    fn a_part_cancel_drops_the_applied_total_typed_for_the_whole_line() {
        let shop = shop();
        let owner = shop.owner.clone();
        let tid = shop.table("D1").id;
        shop.kot("D1", &[(&shop.thali, 2)]);
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let line_id = order.live_lines().next().unwrap().id.clone();
        let thali = Money::from_rupees(200).paise();
        shop.store
            .set_running_line_pricing(&line_id, thali, Money::from_rupees(350).paise(), &owner)
            .unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(350).paise());
        shop.store
            .cancel_running_line(&line_id, Some(1000), "guest changed mind", false, &owner, None)
            .unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(200).paise());
    }

    /// Two tills picked Thali onto one line, and a total was typed for the
    /// two. One till sends its own Thali with a note: it goes to the
    /// kitchen with the note at its own price, and the one left is not
    /// billed at the total typed for both (₹350 for one Thali).
    #[test]
    fn a_note_on_part_of_a_line_drops_the_applied_total_typed_for_all_of_it() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let owner = shop.owner.clone();
        let tid = shop.table("D1").id;
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let line_id = shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&shop.thali);
        cart.lines[0].running_line_id = line_id.clone();
        // The other till's pick, and a total typed for the two.
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        shop.store
            .set_running_line_pricing(
                &line_id,
                Money::from_rupees(200).paise(),
                Money::from_rupees(350).paise(),
                &owner,
            )
            .unwrap();
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(350).paise());
        cart.set_note(0, "less oil").unwrap();
        shop.store.send_kot(&cart.to_kot_draft().unwrap(), Some(&tid), &waiter).unwrap();
        assert_eq!(
            sent_lines(&shop, "D1"),
            [("Thali".into(), "".into(), 1000), ("Thali".into(), "less oil".into(), 1000)]
        );
        assert_eq!(shop.table("D1").running_total_paise, Money::from_rupees(400).paise());
    }

    /// A pick goes onto the dish's line with no note, not on Hold; the till
    /// asks for that line by the same rule, so its ticket line names the
    /// line the pick went onto.
    #[test]
    fn a_pick_line_is_the_line_the_pick_went_onto() {
        let shop = shop();
        let waiter = shop.waiter.clone();
        let tid = shop.table("D1").id;
        assert_eq!(shop.store.pick_line_id(&tid, &shop.thali.id).unwrap(), None);
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let first = shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().unwrap();
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        assert_eq!(shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().as_ref(), Some(&first));
        // Held, it waits for a later Send: the next pick starts a line.
        shop.store.set_line_held(&first, true, &waiter).unwrap();
        shop.store.bump_pending_product(&tid, &shop.thali, 1000, "", &waiter).unwrap();
        let next = shop.store.pick_line_id(&tid, &shop.thali.id).unwrap().unwrap();
        assert_ne!(next, first);
        let order = shop.store.running_order(&tid).unwrap().unwrap();
        let qty = |id: &str| order.lines.iter().find(|l| l.id == id).unwrap().qty_milli;
        assert_eq!((qty(&first), qty(&next)), (2000, 1000));
    }

    /// Switching tickets without reseat leaves each table's lines alone
    /// (Order Change table / Floor open = load only, never silent move).
    #[test]
    fn opening_another_table_does_not_move_pending() {
        let shop = shop();
        let d1 = shop.table("D1");
        let d2 = shop.table("D2");
        let waiter = shop.waiter.clone();
        shop.kot("D1", &[(&shop.thali, 1)]);
        shop.store
            .bump_pending_product(&d1.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        // "Open D2" without reseat — D1 must still hold Thali + Chaas.
        assert!(shop.store.running_order(&d2.id).unwrap().is_none());
        let on_d1 = shop.store.running_order(&d1.id).unwrap().unwrap();
        assert_eq!(on_d1.live_lines().count(), 2);
        assert!(shop.store.running_order(&d2.id).unwrap().is_none());
    }

    /// reseat_pending still moves unsent and leaves sent (explicit tool only).
    #[test]
    fn reseat_pending_moves_unsent_and_leaves_sent() {
        let shop = shop();
        let d1 = shop.table("D1");
        let d2 = shop.table("D2");
        let waiter = shop.waiter.clone();
        shop.kot("D1", &[(&shop.thali, 1)]);
        shop.store
            .bump_pending_product(&d1.id, &shop.chaas, 1000, "", &waiter)
            .unwrap();
        shop.store
            .reseat_pending(&d1.id, &d2.id, &waiter)
            .unwrap();
        let on_d1 = shop.store.running_order(&d1.id).unwrap().unwrap();
        assert_eq!(on_d1.live_lines().count(), 1);
        assert!(on_d1.live_lines().all(|l| !l.kot_id.is_empty() && l.name == "Thali"));
        let on_d2 = shop.store.running_order(&d2.id).unwrap().unwrap();
        assert_eq!(on_d2.live_lines().count(), 1);
        assert!(on_d2.live_lines().all(|l| l.kot_id.is_empty() && l.name == "Chaas"));
        assert_eq!(shop.table("D2").status, TableStatus::Occupied);
    }
}
