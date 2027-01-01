//! Automatic history clearing (Settings → Backup → Trading history).
//!
//! Owner, 2027-01-02: a shop may have its history cleared by itself every
//! 24 hours, or after a number of hours of its choice, on this device AND
//! in the cloud copy ("otherwise it would be meaningless"), and chooses:
//!
//! - **Also delete from the cloud** (on by default). A shop that already
//!   cleared automatically before this option existed is not switched to
//!   cloud deletes by an update: it stays off until the owner ticks it.
//! - **Keep customer balances** (on by default): what customers owe and
//!   what is owed to suppliers stay, with the credit and payment entries
//!   behind them and the bills those entries point at.
//!
//! Never cleared: open table orders and their KOTs, tickets the kitchen has
//! not finished, menu, staff, customers and settings.
//!
//! The cloud part names exactly what was deleted here. It is worked out in
//! the same transaction as the local delete and kept until the cloud has
//! taken it ([`Store::auto_clear_cloud_plan`]), so a clear made offline is
//! sent later and cleared bills never stay in the cloud copy.

use super::*;

const META_CLOUD: &str = "history_clear_cloud";
const META_KEEP: &str = "history_keep_balances";
/// What the cloud still has to delete: JSON of [`AutoClearPlan`].
const META_PLAN: &str = "auto_clear_cloud_plan";

/// What the cloud copy still has to delete after automatic clears here.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AutoClearPlan {
    pub sale_ids: Vec<String>,
    /// (table, key column, ids).
    pub rows: Vec<(String, String, Vec<String>)>,
}

impl AutoClearPlan {
    pub fn is_empty(&self) -> bool {
        self.sale_ids.is_empty() && self.rows.iter().all(|r| r.2.is_empty())
    }

    fn add_rows(&mut self, table: &str, key: &str, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        match self.rows.iter_mut().find(|r| r.0 == table && r.1 == key) {
            Some(r) => r.2.extend(ids),
            None => self.rows.push((table.into(), key.into(), ids)),
        }
    }

    fn merge(&mut self, other: AutoClearPlan) {
        self.sale_ids.extend(other.sale_ids);
        for (t, k, ids) in other.rows {
            self.add_rows(&t, &k, ids);
        }
    }
}

/// Bills kept because a customer still owes on them (Keep customer
/// balances): a credit entry points at them and its customer's balance is
/// not zero.
const OWED_SALES: &str = "SELECT sale_id FROM credit_ledger
     WHERE sale_id IS NOT NULL AND sale_id <> '' AND customer_id IN (
         SELECT customer_id FROM credit_ledger WHERE kind <> 'void'
         GROUP BY customer_id HAVING SUM(amount_paise) <> 0)";

impl Store {
    /// "Also delete from the cloud": `None` = never chosen.
    pub fn history_clear_cloud(&self) -> Result<Option<bool>, String> {
        Ok(self.meta_get(META_CLOUD)?.map(|v| v.trim() == "1"))
    }

    pub fn set_history_clear_cloud(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change history retention")?;
        self.meta_set(META_CLOUD, if on { "1" } else { "0" })
    }

    /// "Keep customer balances": on unless the owner turned it off.
    pub fn history_keep_balances(&self) -> Result<bool, String> {
        Ok(self.meta_get(META_KEEP)?.map(|v| v.trim() != "0").unwrap_or(true))
    }

    pub fn set_history_keep_balances(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change history retention")?;
        self.meta_set(META_KEEP, if on { "1" } else { "0" })
    }

    /// What the cloud still has to delete (empty when nothing waits).
    pub fn auto_clear_cloud_plan(&self) -> Result<AutoClearPlan, String> {
        Ok(self
            .meta_get(META_PLAN)?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// The cloud took `sent`: only what came after it still waits.
    pub fn auto_clear_cloud_sent(&self, sent: &AutoClearPlan) -> Result<(), String> {
        self.in_transaction(|| {
            let mut now = self.auto_clear_cloud_plan()?;
            now.sale_ids.retain(|id| !sent.sale_ids.contains(id));
            for (t, k, ids) in now.rows.iter_mut() {
                if let Some((_, _, gone)) = sent.rows.iter().find(|r| &r.0 == t && &r.1 == k) {
                    ids.retain(|id| !gone.contains(id));
                }
            }
            now.rows.retain(|r| !r.2.is_empty());
            if now.is_empty() {
                self.conn
                    .execute("DELETE FROM meta WHERE key = ?1", params![META_PLAN])
                    .map_err(|e| e.to_string())?;
                Ok(())
            } else {
                self.meta_set(META_PLAN, &serde_json::to_string(&now).map_err(|e| e.to_string())?)
            }
        })
    }

    /// Clear trading history from before `cutoff` (RFC 3339) on this
    /// device, keeping what the rules above keep, and queue the same for the
    /// cloud copy when the owner chose so. Returns how many rows went.
    pub fn purge_trading_before(&self, cutoff: &str) -> Result<usize, String> {
        self.assert_server_writer("Clear old history")?;
        let keep = self.history_keep_balances()?;
        let cloud = self.history_clear_cloud()? == Some(true) && self.has_cloud_copy()?;
        // A local wipe is not a change to back up (`store_rows`).
        self.quietly(|| {
            self.in_transaction(|| {
                let mut plan = AutoClearPlan::default();
                let mut n = 0usize;
                let ids = |sql: &str| -> Result<Vec<String>, String> {
                    let mut stmt = match self.conn.prepare(sql) {
                        Ok(s) => s,
                        Err(e) if e.to_string().contains("no such") => return Ok(Vec::new()),
                        Err(e) => return Err(e.to_string()),
                    };
                    let rows = stmt.query_map(params![cutoff], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
                    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
                };
                let owed = if keep { format!(" AND id NOT IN ({OWED_SALES})") } else { String::new() };
                let sales = ids(&format!(
                    "SELECT id FROM sales WHERE created_at < ?1
                     AND id NOT IN (SELECT id FROM running_orders){owed}"
                ))?;
                // Children of the bills, then the bills.
                for (table, key) in [
                    ("sale_payments", "id"),
                    ("sale_delivery", "sale_id"),
                    ("sale_loyalty", "sale_id"),
                    ("sale_lines", "sale_id"),
                    ("sale_revisions", "sale_id"),
                ] {
                    let gone = self.delete_where_in(table, "sale_id", key, &sales)?;
                    n += gone.len();
                    if table == "sale_payments" {
                        plan.add_rows(table, key, gone);
                    } else if table == "sale_delivery" {
                        plan.add_rows(table, "sale_id", gone);
                    }
                }
                n += self.delete_where_in("sales", "id", "id", &sales)?.len();
                plan.sale_ids.extend(sales);

                // Kitchen tickets (not synced): never an open table's, never one
                // the kitchen is still on within the last 12 hours; otherwise a
                // finished one, or one of a bill cleared above.
                let recent = (Local::now() - chrono::Duration::hours(12)).to_rfc3339();
                let kots: Vec<String> = ids(&format!(
                    "SELECT id FROM kot_tickets WHERE created_at < ?1
                     AND sale_id NOT IN (SELECT id FROM running_orders)
                     AND NOT (status IN ('new', 'preparing', 'ready') AND created_at >= '{recent}')
                     AND (status NOT IN ('new', 'preparing', 'ready') OR sale_id NOT IN (SELECT id FROM sales))"
                ))?;
                n += self.delete_where_in("kot_tickets", "id", "id", &kots)?.len();

                let expenses = ids("SELECT id FROM expenses WHERE created_at < ?1")?;
                let pays = self.delete_where_in("expense_payments", "expense_id", "id", &expenses)?;
                n += pays.len();
                plan.add_rows("expense_payments", "id", pays);
                n += expenses.len();
                plan.add_rows("expenses", "id", self.delete_where_in("expenses", "id", "id", &expenses)?);

                let mut dated = vec!["money_movements", "audit_events"];
                if !keep {
                    dated.extend(["credit_ledger", "payable_ledger"]);
                }
                for table in dated {
                    let found = ids(&format!("SELECT id FROM {table} WHERE created_at < ?1"))?;
                    let gone = self.delete_where_in(table, "id", "id", &found)?;
                    n += gone.len();
                    plan.add_rows(table, "id", gone);
                }

                if cloud && !plan.is_empty() {
                    let mut waiting = self.auto_clear_cloud_plan()?;
                    waiting.merge(plan);
                    self.meta_set(META_PLAN, &serde_json::to_string(&waiting).map_err(|e| e.to_string())?)?;
                }
                Ok(n)
            })
        })
    }

    /// Delete rows of `table` whose `col` is one of `values`; returns the
    /// `key` of each row deleted. A table this build doesn't have is empty.
    fn delete_where_in(&self, table: &str, col: &str, key: &str, values: &[String]) -> Result<Vec<String>, String> {
        let mut gone = Vec::new();
        for part in values.chunks(400) {
            let marks = vec!["?"; part.len()].join(",");
            let sql = format!("SELECT CAST({key} AS TEXT) FROM {table} WHERE {col} IN ({marks})");
            let mut stmt = match self.conn.prepare(&sql) {
                Ok(s) => s,
                Err(e) if e.to_string().contains("no such") => return Ok(gone),
                Err(e) => return Err(e.to_string()),
            };
            let found: Vec<String> = stmt
                .query_map(rusqlite::params_from_iter(part.iter()), |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?;
            self.conn
                .execute(&format!("DELETE FROM {table} WHERE {col} IN ({marks})"), rusqlite::params_from_iter(part.iter()))
                .map_err(|e| e.to_string())?;
            gone.extend(found);
        }
        Ok(gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{new_id, Cart, Money, PayMethod, Product};

    fn shop() -> (Store, crate::domain::StaffMember, Product) {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-autoclear-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        store.upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200))).unwrap();
        let thali = store.list_products(false).unwrap().remove(0);
        (store, owner, thali)
    }

    fn sell(store: &Store, owner: &crate::domain::StaffMember, p: &Product, how: PayMethod, who: Option<&str>) {
        let mut cart = Cart::default();
        cart.add_or_bump(p);
        store.finalize_sale(&cart.to_sale_draft().unwrap(), how, None, who, owner).unwrap();
    }

    fn count(store: &Store, sql: &str) -> i64 {
        store.conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn later() -> String {
        (Local::now() + chrono::Duration::minutes(5)).to_rfc3339()
    }

    /// Paid bills go; what a customer still owes stays with its bill and
    /// entries; open orders and unfinished KOTs stay (owner, 2027-01-02).
    #[test]
    fn clearing_keeps_balances_open_orders_and_unfinished_kots() {
        let (store, owner, thali) = shop();
        let party = store.add_customer_kind("Sharma Family", "", "Customer").unwrap();
        sell(&store, &owner, &thali, PayMethod::Cash, None);
        sell(&store, &owner, &thali, PayMethod::Credit, Some(&party.id));
        let at = Local::now().to_rfc3339();
        store
            .conn
            .execute_batch(&format!(
                "INSERT INTO running_orders(id, table_id, status, opened_at) VALUES('ro1', 't1', 'running', '{at}');
                 INSERT INTO kot_tickets(id, sale_id, created_at, status, summary) VALUES('k-open', 'ro1', '{at}', 'printed', '');
                 INSERT INTO kot_tickets(id, sale_id, created_at, status, summary) VALUES('k-cooking', 'x', '{at}', 'preparing', '');
                 INSERT INTO kot_tickets(id, sale_id, created_at, status, summary) VALUES('k-done', 'x', '{at}', 'served', '');"
            ))
            .unwrap();
        let owed_before = count(&store, "SELECT SUM(amount_paise) FROM credit_ledger");
        assert!(owed_before > 0);

        store.purge_trading_before(&later()).unwrap();
        assert_eq!(count(&store, "SELECT COUNT(*) FROM sales"), 1, "only the bill still owed stays");
        assert_eq!(count(&store, "SELECT SUM(amount_paise) FROM credit_ledger"), owed_before);
        assert_eq!(count(&store, "SELECT COUNT(*) FROM running_orders"), 1);
        let kots: Vec<String> = {
            let mut s = store.conn.prepare("SELECT id FROM kot_tickets ORDER BY id").unwrap();
            s.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
        };
        assert!(kots.contains(&"k-cooking".to_string()) && kots.contains(&"k-open".to_string()));
        assert!(!kots.contains(&"k-done".to_string()));

        // Balances off: the owed bill and its entries go too.
        store.set_history_keep_balances(false).unwrap();
        store.purge_trading_before(&later()).unwrap();
        assert_eq!(count(&store, "SELECT COUNT(*) FROM sales"), 0);
        assert_eq!(count(&store, "SELECT COUNT(*) FROM credit_ledger"), 0);
    }

    /// What goes here is queued for the cloud only when the owner chose
    /// it (a shop that never answered is not switched on by an update), and
    /// stays queued until the cloud took it.
    #[test]
    fn the_cloud_gets_exactly_what_was_cleared_here() {
        let (store, owner, thali) = shop();
        store.meta_set_for_test("cloud_firebase_uid", Some("uid-1"));
        sell(&store, &owner, &thali, PayMethod::Cash, None);
        let sale: String = store.conn.query_row("SELECT id FROM sales", [], |r| r.get(0)).unwrap();

        // Never answered (cleared before the option existed): local only.
        assert_eq!(store.history_clear_cloud().unwrap(), None);
        store.purge_trading_before(&later()).unwrap();
        assert!(store.auto_clear_cloud_plan().unwrap().is_empty());

        store.set_history_clear_cloud(true).unwrap();
        sell(&store, &owner, &thali, PayMethod::Cash, None);
        let sale2: String = store.conn.query_row("SELECT id FROM sales", [], |r| r.get(0)).unwrap();
        assert_ne!(sale, sale2);
        store.purge_trading_before(&later()).unwrap();
        let plan = store.auto_clear_cloud_plan().unwrap();
        assert_eq!(plan.sale_ids, vec![sale2.clone()]);
        assert!(plan.rows.iter().any(|(t, _, ids)| t == "sale_payments" && !ids.is_empty()));

        // A later clear adds to what still waits; a sent part leaves it.
        sell(&store, &owner, &thali, PayMethod::Cash, None);
        store.purge_trading_before(&later()).unwrap();
        let both = store.auto_clear_cloud_plan().unwrap();
        assert_eq!(both.sale_ids.len(), 2);
        store.auto_clear_cloud_sent(&plan).unwrap();
        let left = store.auto_clear_cloud_plan().unwrap();
        assert_eq!(left.sale_ids.len(), 1);
        assert!(!left.sale_ids.contains(&sale2));
        store.auto_clear_cloud_sent(&left).unwrap();
        assert!(store.auto_clear_cloud_plan().unwrap().is_empty());
    }

    /// No 168 hour limit any more (owner, 2027-01-02).
    #[test]
    fn hours_have_no_small_upper_limit() {
        use crate::business_day::HistoryRetention;
        assert_eq!(HistoryRetention::parse("after_hours", 8760), HistoryRetention::AfterHours(8760));
        assert_eq!(
            HistoryRetention::parse("after_hours", u32::MAX),
            HistoryRetention::AfterHours(crate::business_day::HISTORY_MAX_HOURS)
        );
        let (store, _, _) = shop();
        store.set_history_retention(HistoryRetention::AfterHours(720)).unwrap();
        assert_eq!(store.history_retention().unwrap(), HistoryRetention::AfterHours(720));
        // A huge time clears nothing recent.
        assert_eq!(store.purge_trading_older_than_hours(crate::business_day::HISTORY_MAX_HOURS).unwrap(), 0);
    }
}
