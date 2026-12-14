//! Stock in the cloud diary: "stock on hand = sum of movements"
//! (`docs/KHAYNJO_SYNC_SPEC.md`). Review 2026-12-06, item 45.
//!
//! Every change of a count leaves a `stock_movements` row, and that row is
//! what travels:
//! - a sale carries the rows it wrote — each counted item on the bill, and
//!   what each dish's recipe used — inside its own `sale.finalize` event
//!   (`stock_moves`);
//! - every other row is a `stock.move` event of its own: goods received, a
//!   count, waste, a transfer, and a bill undone, voided, refunded or
//!   amended with what its recipes put back or took.
//!
//! A device that pulls them writes the same rows (the same ids) and moves
//! its counts by them, once: a row already here — its own, or pulled
//! before — changes nothing. As at the till, an item not counted here keeps
//! no count, and a count never goes below 0: a pulled sale already happened
//! and is never refused, and below 0 would read as "not counted".
//!
//! A sale written by a build from before this carries no rows: it is taken
//! off by the same code as a sale made here ([`take_sale_stock`]), recipes
//! included.
//!
//! Until 2026-12-06 a sale lowered stock here but reached the cloud as a
//! sale alone, and a pulled sale changed no stock: a book rebuilt from the
//! cloud (Clear history with "Keep cloud · restore", or a new device) never
//! took a sale off.

use super::recipes;
use super::Store;
use crate::domain::{new_id, EventTimes, Sale};
use chrono::Local;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

/// One `stock_movements` row, as it travels in the cloud diary. The shape of
/// the `stock.move` payload since it was first sent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct StockMove {
    pub id: String,
    pub branch_id: String,
    pub product_id: String,
    pub delta_qty: i64,
    pub reason: String,
    pub note: String,
    pub actor_id: String,
    pub actor_name: String,
    pub ref_id: String,
    pub user_at: String,
    pub device_at: String,
}

impl StockMove {
    /// A row made here now, `at` its books time.
    pub(super) fn here(
        product_id: &str,
        delta_qty: i64,
        reason: &str,
        note: &str,
        who: (&str, &str),
        refs: (&str, &str, &str),
    ) -> Self {
        let (ref_id, branch_id, at) = refs;
        let (actor_id, actor_name) = who;
        Self {
            id: new_id(),
            branch_id: branch_id.to_string(),
            product_id: product_id.to_string(),
            delta_qty,
            reason: reason.to_string(),
            note: note.to_string(),
            actor_id: actor_id.to_string(),
            actor_name: actor_name.to_string(),
            ref_id: ref_id.to_string(),
            user_at: at.to_string(),
            device_at: at.to_string(),
        }
    }
}

/// Write `mv` to `stock_movements`. `server_at`: when the cloud took it —
/// empty for a row made here.
pub(super) fn write_stock_move(conn: &Connection, mv: &StockMove, server_at: &str) -> Result<(), String> {
    let created_at = if mv.user_at.trim().is_empty() {
        Local::now().to_rfc3339()
    } else {
        mv.user_at.clone()
    };
    conn.execute(
        "INSERT INTO stock_movements(
            id, branch_id, product_id, created_at, delta_qty,
            reason, note, actor_id, actor_name, ref_id,
            user_at, device_at, server_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            mv.id,
            mv.branch_id,
            mv.product_id,
            created_at,
            mv.delta_qty,
            mv.reason,
            mv.note,
            mv.actor_id,
            mv.actor_name,
            mv.ref_id,
            mv.user_at,
            mv.device_at,
            server_at
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Queue rows for the cloud, each a `stock.move` event — in the caller's
/// unit of work, so a row and its event land together or not at all.
pub(super) fn send_stock_moves(conn: &Connection, moves: &[StockMove]) -> Result<(), String> {
    for mv in moves {
        let payload = serde_json::to_string(mv).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO sync_outbox(
                id, branch_id, created_at, event_type, payload_json, synced_at
             ) VALUES(?1, ?2, ?3, 'stock.move', ?4, '')",
            params![new_id(), mv.branch_id, Local::now().to_rfc3339(), payload],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Apply a row pulled from the cloud as the device that made it did: the
/// same row (same id), once — a row already here changes nothing. A counted
/// item's count moves by it and stops at 0; an item not counted here (or
/// not here at all) keeps no count, as at the till.
pub(super) fn apply_pulled_move(conn: &Connection, mv: &StockMove) -> Result<(), String> {
    if mv.id.trim().is_empty() {
        return Err("stock.move missing id".into());
    }
    let here: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM stock_movements WHERE id = ?1)",
            params![mv.id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if here {
        return Ok(());
    }
    write_stock_move(conn, mv, &Local::now().to_rfc3339())?;
    if !mv.product_id.is_empty() && mv.delta_qty != 0 {
        conn.execute(
            "UPDATE products SET stock_qty = MAX(0, stock_qty + ?1)
             WHERE id = ?2 AND stock_qty >= 0",
            params![mv.delta_qty, mv.product_id],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether a sale may take more of an item than is on hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shelf {
    /// A sale made here: refused — selling stock the shop does not have
    /// would leave the count lying.
    Refuse,
    /// A sale that already happened (pulled from the cloud): never refused;
    /// the count stops at 0.
    Clamp,
}

/// What a sale takes off the shelf: each counted item on its `lines`
/// (product id, whole units), then what each dish's recipe uses. Returns the
/// rows written. Items not counted, or not in the catalogue, are skipped.
pub(super) fn take_sale_stock(
    tx: &Connection,
    sale_id: &str,
    lines: &[(String, i64)],
    branch_id: &str,
    who: (&str, &str),
    times: &EventTimes,
    shelf: Shelf,
) -> Result<Vec<StockMove>, String> {
    // Two lines of one item come off as one: they share one count.
    let mut hits: Vec<(String, i64)> = Vec::new();
    for (product_id, qty) in lines.iter().filter(|(_, qty)| *qty > 0) {
        match hits.iter_mut().find(|(id, _)| id == product_id) {
            Some((_, sum)) => *sum = sum.saturating_add(*qty),
            None => hits.push((product_id.clone(), *qty)),
        }
    }
    let mut moves = Vec::new();
    for (product_id, qty) in &hits {
        let on_hand: Option<i64> = tx
            .query_row(
                "SELECT stock_qty FROM products WHERE id = ?1",
                params![product_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(on_hand) = on_hand.filter(|q| *q >= 0) else {
            continue;
        };
        let delta = match shelf {
            Shelf::Refuse => {
                // The `stock_qty >= ?1` guard makes the caller's check
                // race-proof: a second till that took the last unit first
                // leaves 0 rows updated here.
                let moved = tx
                    .execute(
                        "UPDATE products SET stock_qty = stock_qty - ?1
                         WHERE id = ?2 AND stock_qty >= ?1",
                        params![qty, product_id],
                    )
                    .map_err(|e| e.to_string())?;
                if moved == 0 {
                    return Err(format!("Stock ran out while charging {product_id}"));
                }
                -qty
            }
            Shelf::Clamp => {
                let after = (on_hand - qty).max(0);
                if after == on_hand {
                    continue;
                }
                tx.execute(
                    "UPDATE products SET stock_qty = ?1 WHERE id = ?2",
                    params![after, product_id],
                )
                .map_err(|e| e.to_string())?;
                after - on_hand
            }
        };
        let mut mv = StockMove::here(
            product_id,
            delta,
            "sale",
            "",
            who,
            (sale_id, branch_id, &times.user_at),
        );
        mv.device_at = times.device_at.clone();
        write_stock_move(tx, &mv, &times.server_at)?;
        moves.push(mv);
    }
    // What each dish used from the shelf (its recipe).
    moves.extend(recipes::apply_recipe_usage(tx, lines, "recipe", sale_id, branch_id, who, &times.user_at)?);
    Ok(moves)
}

impl Store {
    /// The stock of a sale pulled from the cloud that was not here. It
    /// carries the rows the device that sold wrote (`stock_moves`): the same
    /// rows are written and applied here. A sale from a build before that
    /// carries none: it is taken off by the code of a sale made here.
    pub(super) fn take_pulled_sale_stock(
        &self,
        sale: &Sale,
        branch_id: &str,
        carried: Option<&serde_json::Value>,
    ) -> Result<(), String> {
        match carried {
            Some(rows) => {
                let moves: Vec<StockMove> = serde_json::from_value(rows.clone())
                    .map_err(|e| format!("sale.finalize payload: {e}"))?;
                for mut mv in moves {
                    if mv.branch_id.trim().is_empty() {
                        mv.branch_id = branch_id.to_string();
                    }
                    apply_pulled_move(&self.conn, &mv)?;
                }
            }
            None => {
                let lines: Vec<(String, i64)> =
                    sale.lines.iter().map(|l| (l.product_id.clone(), l.qty)).collect();
                let user_at = if sale.user_at.trim().is_empty() {
                    sale.created_at.clone()
                } else {
                    sale.user_at.clone()
                };
                let times = EventTimes {
                    device_at: if sale.device_at.trim().is_empty() { user_at.clone() } else { sale.device_at.clone() },
                    user_at,
                    server_at: Local::now().to_rfc3339(),
                };
                let who = (sale.created_by_id.as_str(), sale.created_by_name.as_str());
                take_sale_stock(&self.conn, &sale.id, &lines, branch_id, who, &times, Shelf::Clamp)?;
            }
        }
        Ok(())
    }

    /// Apply a pulled `stock.move`.
    pub(super) fn import_stock_move_if_absent(&self, payload_json: &str) -> Result<(), String> {
        let mut mv: StockMove =
            serde_json::from_str(payload_json).map_err(|e| format!("stock.move payload: {e}"))?;
        if mv.reason.trim().is_empty() {
            mv.reason = "sync".into();
        }
        if mv.branch_id.trim().is_empty() {
            mv.branch_id = self.active_branch_id().unwrap_or_default();
        }
        if mv.device_at.trim().is_empty() {
            mv.device_at = mv.user_at.clone();
        }
        apply_pulled_move(&self.conn, &mv)
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::domain::{Cart, Money, PayMethod, Product, StaffMember};

    /// One shop's cloud diary: what its devices pushed, in order. Push and
    /// pull do what `cloud_sync` does over HTTP, without the network.
    #[derive(Default)]
    struct Diary {
        /// (seq, event id, device id, event type, payload)
        events: Vec<(i64, String, String, String, String)>,
    }

    impl Diary {
        /// The device sends what waits in its outbox.
        fn push(&mut self, store: &Store) {
            let device = store.device_id().unwrap();
            for (id, _branch, ty, payload) in store.list_pending_outbox(10_000).unwrap() {
                let seq = self.events.len() as i64 + 1;
                self.events.push((seq, id.clone(), device.clone(), ty, payload));
                store.mark_outbox_synced(&id).unwrap();
            }
        }

        /// The device's next sync round: it fetches what it has not seen
        /// and applies it.
        fn pull(&self, store: &Store) -> usize {
            let after = store.cloud_pull_cursor().unwrap();
            let books = store.books_id().unwrap();
            for (seq, id, device, ty, payload) in self.events.iter().filter(|e| e.0 > after) {
                store
                    .upsert_sync_inbox(crate::store::SyncInboxEvent {
                        event_id: id,
                        seq: *seq,
                        books_id: &books,
                        device_id: device,
                        branch_id: "",
                        event_type: ty,
                        schema_ver: 1,
                        hlc: "",
                        payload_json: payload,
                        received_at: "2026-12-06T10:00:00Z",
                    })
                    .unwrap();
                store.set_cloud_pull_cursor(*seq).unwrap();
            }
            store.apply_pending_sync_inbox(10_000).unwrap()
        }

        /// The sales in the diary as a build from before 2026-12-06 wrote
        /// them: the sale alone, nothing about the stock it moved.
        fn as_an_older_build_wrote_it(&mut self) {
            for event in self.events.iter_mut().filter(|e| e.3 == "sale.finalize") {
                let mut payload: serde_json::Value = serde_json::from_str(&event.4).unwrap();
                if let Some(fields) = payload.as_object_mut() {
                    fields.remove("stock_moves");
                }
                event.4 = payload.to_string();
            }
        }
    }

    struct Device {
        store: Store,
        path: PathBuf,
        owner: StaffMember,
    }

    impl Drop for Device {
        fn drop(&mut self) {
            let _ = crate::print_share::take_captured();
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn device() -> Device {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-stock-sync-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        Device { store, path, owner }
    }

    impl Device {
        /// A counted item, none on hand.
        fn counted(&self, name: &str) -> Product {
            let mut item = Product::new_basic(new_id(), name, Money::from_rupees(10));
            item.stock_qty = 0;
            self.store.upsert_product(&item).unwrap();
            item
        }

        fn receive(&self, item: &Product, qty: i64) {
            self.store
                .record_purchase("Supplier", &[(item.id.clone(), qty * 1000, 500)], "", &self.owner)
                .unwrap();
        }

        fn sell(&self, item: &Product, qty: i64) -> Sale {
            self.store
                .finalize_sale(&draft(item, qty), PayMethod::Cash, None, None, &self.owner)
                .unwrap()
        }

        fn on_hand(&self, item: &Product) -> i64 {
            self.store.get_product(&item.id).unwrap().expect("item here").stock_qty
        }

        /// Settings → Backup → Clear history now, with "Keep cloud · restore".
        fn clear_history_keep_cloud(&self) {
            self.store.set_cloud_wipe_policy(CloudWipePolicy::AutoRestore).unwrap();
            let next = self.store.apply_intentional_trading_wipe(None).unwrap();
            assert_eq!(next, BackupWipeFollowUp::WillAutoRestore);
        }
    }

    fn draft(item: &Product, qty: i64) -> SaleDraft {
        let mut cart = Cart::default();
        cart.add_or_bump(item);
        cart.set_qty_milli(0, qty * 1000);
        cart.to_sale_draft().unwrap()
    }

    /// The review's scenario: Tea is counted, 50 come in, 30 are sold — 20
    /// on hand. Clear history with "Keep cloud · restore": the next round
    /// rebuilds the books from the cloud, and Tea must be 20 again. It was
    /// 50: the sales came back and took nothing off.
    #[test]
    fn a_cleared_book_rebuilt_from_the_cloud_takes_its_sales_off() {
        let shop = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        shop.sell(&tea, 30);
        assert_eq!(shop.on_hand(&tea), 20);
        diary.push(&shop.store);

        shop.clear_history_keep_cloud();
        assert_eq!(shop.on_hand(&tea), 0);
        diary.pull(&shop.store);
        assert_eq!(shop.on_hand(&tea), 20, "the rebuilt count");
        assert_eq!(diary.pull(&shop.store), 0, "a second round applied something");
        assert_eq!(shop.on_hand(&tea), 20);
    }

    /// A new device that restores the shop from the cloud ends with the
    /// count of the device that sold.
    #[test]
    fn a_new_device_restoring_has_the_count_of_the_device_that_sold() {
        let shop = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        shop.sell(&tea, 30);
        diary.push(&shop.store);

        let new_device = device();
        diary.pull(&new_device.store);
        assert_eq!(new_device.on_hand(&tea), shop.on_hand(&tea));
        assert_eq!(new_device.on_hand(&tea), 20);
    }

    /// Another device's sale, pulled here, takes its stock off here — once;
    /// and a device's own sale coming back takes nothing off again.
    #[test]
    fn another_devices_sale_takes_its_stock_off_here_once() {
        let shop = device();
        let other = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        diary.push(&shop.store);
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&tea), 50);

        let sale = shop.sell(&tea, 30);
        diary.push(&shop.store);
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&tea), 20, "another device's sale took nothing off");
        // Everything again, from the start: nothing is counted twice.
        other.store.set_cloud_pull_cursor(0).unwrap();
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&tea), 20, "pulled twice, counted twice");
        // The device that sold gets its own sale back: nothing more comes off.
        diary.pull(&shop.store);
        assert_eq!(shop.on_hand(&tea), 20);
        // The same row on both: the sale's movement, once, with one id.
        let moves = |store: &Store| -> Vec<(String, i64)> {
            let mut stmt = store
                .conn
                .prepare("SELECT id, delta_qty FROM stock_movements WHERE ref_id = ?1 AND reason = 'sale'")
                .unwrap();
            let rows = stmt.query_map(params![sale.id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(moves(&shop.store).len(), 1);
        assert_eq!(moves(&other.store), moves(&shop.store), "not the same movement row");
    }

    /// What a dish used from the shelf (its recipe) comes off on every
    /// device — the sale's stock moves carry the usage even before the
    /// recipe itself arrives; once `recipe.set` travels, the recipe is here
    /// too (W8).
    #[test]
    fn what_a_dish_used_comes_off_on_every_device() {
        let shop = device();
        let mut diary = Diary::default();
        let rice = Product::new_raw_material("Rice", "kg");
        shop.store.upsert_product(&rice).unwrap();
        shop.store.adjust_stock(&rice.id, 5, "count", "", &shop.owner).unwrap();
        let pulao = Product::new_basic(new_id(), "Pulao", Money::from_rupees(120));
        shop.store.upsert_product(&pulao).unwrap();
        shop.store.set_recipe_from_text(&pulao.id, "Rice=0.5", &shop.owner).unwrap();
        shop.sell(&pulao, 4);
        assert_eq!(shop.on_hand(&rice), 3);
        diary.push(&shop.store);

        let new_device = device();
        diary.pull(&new_device.store);
        assert_eq!(
            new_device.store.recipe(&pulao.id).unwrap().len(),
            1,
            "recipe.set travelled"
        );
        assert_eq!(new_device.on_hand(&rice), 3, "stock moves took the usage");
        shop.clear_history_keep_cloud();
        diary.pull(&shop.store);
        assert_eq!(shop.on_hand(&rice), 3, "the rebuilt book");
        assert_eq!(shop.store.recipe(&pulao.id).unwrap().len(), 1);
    }

    /// Void / refund / undo / amend status (and credit) land on every device;
    /// stock still moves only via `stock.move` (W8).
    #[test]
    fn void_refund_undo_amend_status_travels_everywhere() {
        let shop = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        let amended = shop.sell(&tea, 10);
        let voided = shop.sell(&tea, 5);
        let refunded = shop.sell(&tea, 15);
        let undone = shop.sell(&tea, 2);
        shop.store.quick_undo_sale(&undone.id, &shop.owner).unwrap();
        shop.store.void_sale(&voided.id, "wrong table", &shop.owner).unwrap();
        shop.store
            .refund_sale(&refunded.id, "guest returned it", &shop.owner)
            .unwrap();
        shop.store
            .amend_sale(&amended.id, &draft(&tea, 4), PayMethod::Cash, "fewer", &shop.owner)
            .unwrap();
        diary.push(&shop.store);

        let new_device = device();
        diary.pull(&new_device.store);
        assert_eq!(
            new_device.store.get_sale(&voided.id).unwrap().unwrap().status,
            "voided"
        );
        assert_eq!(
            new_device.store.get_sale(&refunded.id).unwrap().unwrap().status,
            "refunded"
        );
        assert_eq!(
            new_device.store.get_sale(&undone.id).unwrap().unwrap().status,
            "voided"
        );
        assert_eq!(
            new_device.store.get_sale(&amended.id).unwrap().unwrap().lines[0].qty,
            4
        );
        assert_eq!(new_device.on_hand(&tea), 46);
    }

    /// Reorder level and fractional stock_carry travel with the diary (W8).
    #[test]
    fn reorder_level_and_stock_carry_travel() {
        let shop = device();
        let mut diary = Diary::default();
        let rice = Product::new_raw_material("Rice", "kg");
        shop.store.upsert_product(&rice).unwrap();
        shop.store.adjust_stock(&rice.id, 5, "count", "", &shop.owner).unwrap();
        shop.store.set_reorder_level(&rice.id, 2, &shop.owner).unwrap();
        let pulao = Product::new_basic(new_id(), "Pulao", Money::from_rupees(120));
        shop.store.upsert_product(&pulao).unwrap();
        shop.store.set_recipe_from_text(&pulao.id, "Rice=0.4", &shop.owner).unwrap();
        // 0.4 × 2 = 0.8 → carry 800 milli, no whole unit yet.
        shop.sell(&pulao, 2);
        assert_eq!(shop.on_hand(&rice), 5);
        diary.push(&shop.store);

        let new_device = device();
        diary.pull(&new_device.store);
        assert_eq!(new_device.store.reorder_level(&rice.id).unwrap(), 2);
        let carry: i64 = new_device
            .store
            .conn
            .query_row(
                "SELECT used_milli FROM stock_carry WHERE product_id = ?1",
                params![rice.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(carry, 800);
    }

    /// A bill undone, voided, refunded or amended puts back (or takes) the
    /// same stock on every device as on the one where it happened.
    #[test]
    fn a_bill_undone_voided_refunded_or_amended_moves_stock_the_same_everywhere() {
        let shop = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        let amended = shop.sell(&tea, 10);
        let voided = shop.sell(&tea, 5);
        let refunded = shop.sell(&tea, 15);
        let undone = shop.sell(&tea, 2);
        shop.store.quick_undo_sale(&undone.id, &shop.owner).unwrap();
        shop.store.void_sale(&voided.id, "wrong table", &shop.owner).unwrap();
        shop.store.refund_sale(&refunded.id, "guest returned it", &shop.owner).unwrap();
        shop.store
            .amend_sale(&amended.id, &draft(&tea, 4), PayMethod::Cash, "fewer", &shop.owner)
            .unwrap();
        // 50 in; 4 stay sold.
        assert_eq!(shop.on_hand(&tea), 46);
        diary.push(&shop.store);

        let new_device = device();
        diary.pull(&new_device.store);
        assert_eq!(new_device.on_hand(&tea), 46, "a new device");
        shop.clear_history_keep_cloud();
        diary.pull(&shop.store);
        assert_eq!(shop.on_hand(&tea), 46, "the rebuilt book");
    }

    /// An item that starts being counted here is counted on every device;
    /// an item that is not counted keeps no count on any (a bought crate of
    /// it changes nothing), as at the till.
    #[test]
    fn counting_an_item_or_not_is_the_same_on_every_device() {
        let shop = device();
        let other = device();
        let mut diary = Diary::default();
        let coke = Product::new_basic(new_id(), "Coke", Money::from_rupees(40));
        shop.store.upsert_product(&coke).unwrap();
        let samosa = Product::new_basic(new_id(), "Samosa", Money::from_rupees(15));
        shop.store.upsert_product(&samosa).unwrap();
        diary.push(&shop.store);
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&coke), STOCK_UNTRACKED);

        // Inventory → count 12 Coke (`BooksOp::AdjustStock`): it is counted
        // from now on. A crate of Samosa is bought; Samosa is not counted.
        shop.store.set_product_stock_qty(&coke.id, 0).unwrap();
        shop.store.adjust_stock(&coke.id, 12, "count", "", &shop.owner).unwrap();
        shop.receive(&samosa, 24);
        assert_eq!((shop.on_hand(&coke), shop.on_hand(&samosa)), (12, STOCK_UNTRACKED));
        diary.push(&shop.store);
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&coke), 12, "counted on the other device");
        assert_eq!(other.on_hand(&samosa), STOCK_UNTRACKED, "a bought crate started a count");
    }

    /// A sale written by an older build carries nothing about its stock: it
    /// is taken off by the same code as a sale made here, a dish's recipe
    /// included.
    #[test]
    fn a_sale_an_older_build_wrote_comes_off_like_one_made_here() {
        let shop = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 50);
        let rice = Product::new_raw_material("Rice", "kg");
        shop.store.upsert_product(&rice).unwrap();
        shop.store.adjust_stock(&rice.id, 5, "count", "", &shop.owner).unwrap();
        let pulao = Product::new_basic(new_id(), "Pulao", Money::from_rupees(120));
        shop.store.upsert_product(&pulao).unwrap();
        shop.store.set_recipe_from_text(&pulao.id, "Rice=0.5", &shop.owner).unwrap();
        shop.sell(&tea, 30);
        shop.sell(&pulao, 4);
        diary.push(&shop.store);
        diary.as_an_older_build_wrote_it();

        shop.clear_history_keep_cloud();
        diary.pull(&shop.store);
        assert_eq!((shop.on_hand(&tea), shop.on_hand(&rice)), (20, 3));
        assert_eq!(diary.pull(&shop.store), 0);
        assert_eq!((shop.on_hand(&tea), shop.on_hand(&rice)), (20, 3), "counted twice");
    }

    /// A count that moved apart here (counted lower by hand) never goes
    /// below 0 when another device's sale or waste comes in: an imported
    /// sale already happened and is never refused, and below 0 reads as "not
    /// counted" (−1).
    #[test]
    fn a_pulled_sale_or_move_never_takes_a_count_below_zero() {
        let shop = device();
        let other = device();
        let mut diary = Diary::default();
        let tea = shop.counted("Tea");
        shop.receive(&tea, 10);
        diary.push(&shop.store);
        diary.pull(&other.store);
        other.store.adjust_stock(&tea.id, -8, "count", "", &other.owner).unwrap();
        assert_eq!(other.on_hand(&tea), 2);

        shop.sell(&tea, 5);
        shop.store.adjust_stock(&tea.id, -3, "wastage", "", &shop.owner).unwrap();
        diary.push(&shop.store);
        diary.pull(&other.store);
        assert_eq!(other.on_hand(&tea), 0, "below zero, or the sale took nothing");
        assert!(other.store.get_product(&tea.id).unwrap().unwrap().tracks_stock());
    }
}
