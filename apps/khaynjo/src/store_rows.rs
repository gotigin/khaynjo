//! The rest of the shop to and from the cloud: `row.put` / `row.del`.
//!
//! Sales, menu items, stock and recipes travel as their own diary events
//! (`docs/KHAYNJO_SYNC_SPEC.md`). Everything else a restore needs — the
//! floor, categories, stations, tax rates, units, customers and their
//! ledger, suppliers' ledger, expenses, purchases, staff (their PIN's hash,
//! which the cloud keeps sealed; never a sign-in password), shop settings, the audit log — travels here, one event per
//! changed row, written by SQLite triggers so no write path can forget it.
//!
//! - **Put**: the whole row as it now is (minus the columns kept on the
//!   device). An update that changes only those columns (a table going
//!   busy) sends nothing.
//! - **Del**: only for setup tables, where removing a row is an owner's
//!   choice. Ledgers and history are never deleted through sync.
//! - **Quiet**: work that must not travel (pulled rows being applied, a
//!   local wipe, history clean-up) runs inside [`Store::quietly`]; the
//!   triggers see its row in `sync_quiet` and send nothing. The row lives
//!   only inside that transaction, so another connection never sees it.
//! - **Apply**: last change wins in the cloud's order; this device's own
//!   changes coming back are skipped (the row here is as new or newer).
//!   Columns this build does not know are ignored; columns the sender did
//!   not know keep their default.
//! - **Owner**: a shop has one Owner. A pulled Owner row with another id
//!   (a restore made its own) gives its name and setup to the Owner here
//!   and keeps this device's id and PIN (while a restored shop's Owner
//!   has not chosen a PIN yet, the cloud's PIN comes with it).
//! - **Restore**: a fresh device has seeded rows (default floor, Owner).
//!   [`Store::forget_seed_for_restore`] notes them; once the cloud's rows
//!   for a table have arrived, the seeded ones of that table go, so the
//!   restored shop is the cloud's copy and not the two side by side.

use super::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const ROW_PUT: &str = "row.put";
pub const ROW_DEL: &str = "row.del";

/// Meta flag: every row has been put in the outbox once
/// ([`Store::queue_all_rows_once`]).
const META_ROWS_QUEUED: &str = "cloud_rows_queued_v1";
/// Meta: seeded rows of a restore, waiting for the cloud's own (JSON).
const META_RESTORE_SEED: &str = "cloud_restore_seed_v1";
/// Meta flag: tables added to the rows after a shop's first upload have
/// gone up once too (`stock_levels`, 2026-12-24).
const META_ROWS_ADDED_QUEUED: &str = "cloud_rows_added_v3";
/// Tables synced as rows since after `cloud_rows_queued_v1`.
/// `staff` again: since 2026-12-24 its rows carry the PIN's hash.
/// `entry_attachments` since 2026-12-27 (v3): notes and the records of
/// attached files, so a restore brings them back with their files.
const ADDED_LATER: &[&str] = &["stock_levels", "staff", "entry_attachments"];
const PIN_FIELD: &str = "pin_hash";
/// Meta flag: a restore brought the Owner's PIN back; until the Owner opens
/// the shop, either that PIN or a new one is taken.
pub(super) const META_OWNER_PIN_BACK: &str = "owner_pin_from_cloud";

/// One synced table.
struct Spec {
    table: &'static str,
    /// Removing a row is an owner's choice and travels.
    deletes: bool,
    /// Columns that stay on this device, with the value a new row gets.
    local: &'static [(&'static str, &'static str)],
    /// Extra condition on the row (`r.` is the row), or "".
    only: &'static str,
}

const NONE: &[(&str, &str)] = &[];

const SPECS: &[Spec] = &[
    // Setup: removing one is the owner's choice.
    Spec { table: "branches", deletes: false, local: NONE, only: "" },
    Spec { table: "categories", deletes: true, local: NONE, only: "" },
    Spec { table: "floor_areas", deletes: true, local: NONE, only: "" },
    Spec {
        table: "tables_dining",
        deletes: true,
        // Who sits where is the floor's live state, not the shop's setup.
        local: &[
            ("status", "'available'"),
            ("active_sale_id", "NULL"),
            ("occupied_at", "''"),
            ("paid_at", "''"),
            ("waiter_staff_id", "''"),
        ],
        only: "",
    },
    Spec { table: "kitchen_stations", deletes: true, local: NONE, only: "" },
    Spec { table: "tax_rates", deletes: true, local: NONE, only: "" },
    Spec { table: "units", deletes: true, local: NONE, only: "" },
    Spec { table: "unit_conversions", deletes: true, local: NONE, only: "" },
    Spec { table: "schemes", deletes: true, local: NONE, only: "" },
    // When an item counts as low: the owner's setting per item (2026-12-24;
    // before, a restored shop lost every reorder level).
    Spec { table: "stock_levels", deletes: true, local: NONE, only: "" },
    Spec {
        table: "staff",
        deletes: true,
        // The PIN's hash goes (user, 2026-12-24: a restore brings the
        // team's PINs back; the cloud keeps it sealed). A sign-in
        // password's hash never leaves the device.
        local: &[("password_hash", "''")],
        only: "",
    },
    Spec { table: "customers", deletes: true, local: NONE, only: "" },
    // Notes and attached files on sales, parties, expenses and purchases
    // (2026-12-27). Removing one is the owner's choice and travels; the
    // file itself goes to the cloud with the photos (`cloud_photos`).
    Spec { table: "entry_attachments", deletes: true, local: NONE, only: "" },
    Spec { table: "gift_vouchers", deletes: false, local: NONE, only: "" },
    // Ledgers and history: added to, never deleted through sync.
    // A void's credit reversal travels with its `sale.void`.
    Spec { table: "credit_ledger", deletes: false, local: NONE, only: "r.kind <> 'void'" },
    Spec { table: "payable_ledger", deletes: false, local: NONE, only: "" },
    Spec { table: "expenses", deletes: false, local: NONE, only: "" },
    Spec { table: "expense_payments", deletes: false, local: NONE, only: "" },
    Spec { table: "purchases", deletes: false, local: NONE, only: "" },
    Spec { table: "purchase_lines", deletes: false, local: NONE, only: "" },
    Spec { table: "purchase_orders", deletes: false, local: NONE, only: "" },
    Spec { table: "purchase_order_lines", deletes: false, local: NONE, only: "" },
    Spec { table: "money_movements", deletes: false, local: NONE, only: "" },
    Spec { table: "sale_payments", deletes: false, local: NONE, only: "" },
    Spec { table: "sale_delivery", deletes: false, local: NONE, only: "" },
    Spec { table: "shift_closes", deletes: false, local: NONE, only: "" },
    Spec { table: "time_clock", deletes: false, local: NONE, only: "" },
    Spec { table: "stock_counts", deletes: false, local: NONE, only: "" },
    Spec { table: "stock_count_lines", deletes: false, local: NONE, only: "" },
    Spec { table: "reservations", deletes: false, local: NONE, only: "" },
    Spec { table: "feedback", deletes: false, local: NONE, only: "" },
    Spec { table: "audit_events", deletes: false, local: NONE, only: "" },
    Spec { table: "meta", deletes: false, local: NONE, only: META_ONLY },
];

/// Shop settings among the meta keys. The rest (this device's role,
/// language, sign-in, sync cursor, screen layout) stay here.
const META_ONLY: &str = "r.key IN (
    'allow_zero_sales','bill_footer','bill_header','bill_logo_key','bill_slip_format',
    'business_day_mode','business_id_label','business_tax_id','country_code','credit_label',
    'currency','decimal_sep','digital_pay_label','entity_template','fssai_no',
    'history_retention','history_retention_hours','kot_auto_print','kot_slip_compact_v1',
    'kot_slip_format','kot_slip_type_v2','lane_declared_label','lane_owner_label','org_name',
    'pay_methods','payment_qr_key','print_stamp_key','qty_unit_hint','service_charge_bps',
    'show_tax_chrome','show_tax_invoice','show_today_bar','standard_print_em','tax_label',
    'tax_pricing','thousands_sep','time_format','upi_payee','upi_vpa','venue_icon_key',
    'venue_mode','venue_title','whatsapp_slip_format','sms_bill_text')";

fn spec(table: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.table == table)
}

/// (column, is part of the primary key) in table order; empty when the
/// table is not in these books.
fn columns(conn: &Connection, table: &str) -> Result<Vec<(String, bool)>, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(5)? > 0)))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// Parent tables whose rows a child row belongs to, by its column.
const PARENTS: &[(&str, &str)] = &[
    ("sale_id", "sales"),
    ("expense_id", "expenses"),
    ("purchase_id", "purchases"),
    ("purchase_order_id", "purchase_orders"),
    ("stock_count_id", "stock_counts"),
];

/// History rows dated in `[from, to)`, for clearing them from the cloud
/// copy: `(table, column, values)` — the rows of `table` whose `column` is
/// one of `values`. A row with its own date goes by it (`created_at`, or a
/// shift's `ended_at`); a row without one goes with its parent (a sale's
/// payments, a purchase's lines). Setup tables, branches, vouchers and
/// settings are never history.
pub(super) fn history_rows_in(
    conn: &Connection,
    from: &str,
    to: &str,
) -> Result<Vec<(String, String, Vec<String>)>, String> {
    let ids = |sql: &str| -> Result<Vec<String>, String> {
        let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params![from, to], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    };
    let mut parents: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    parents.insert("sales", ids("SELECT id FROM sales WHERE created_at >= ?1 AND created_at < ?2")?);
    let mut out = Vec::new();
    // Dated rows first: they are the parents of the rest.
    for pass in [true, false] {
        for s in SPECS.iter().filter(|s| !s.deletes && !matches!(s.table, "branches" | "gift_vouchers" | "meta")) {
            let cols = columns(conn, s.table)?;
            if cols.is_empty() {
                continue;
            }
            let has = |c: &str| cols.iter().any(|(n, _)| n == c);
            let Some(key) = cols.iter().find(|c| c.1).map(|c| c.0.clone()) else { continue };
            let dated = ["created_at", "ended_at"].into_iter().find(|c| has(c));
            match (pass, dated) {
                (true, Some(at)) => {
                    let found = ids(&format!(
                        "SELECT CAST({k} AS TEXT) FROM {t} WHERE {at} >= ?1 AND {at} < ?2",
                        k = q(&key),
                        t = q(s.table),
                        at = q(at)
                    ))?;
                    parents.insert(s.table, found.clone());
                    if !found.is_empty() {
                        out.push((s.table.to_string(), key, found));
                    }
                }
                (false, None) => {
                    if let Some((col, parent)) = PARENTS.iter().find(|(c, _)| has(c)) {
                        let of = parents.get(parent).cloned().unwrap_or_default();
                        if !of.is_empty() {
                            out.push((s.table.to_string(), col.to_string(), of));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(out)
}

fn q(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `json_object('a', p.a, …)` over `cols`, reading the row as `p`.
fn json_of(cols: &[&str], p: &str) -> String {
    let parts: Vec<String> = cols
        .iter()
        .map(|c| format!("'{}', {p}.{}", c.replace('\'', "''"), q(c)))
        .collect();
    format!("json_object({})", parts.join(", "))
}

/// The SQL that queues one outbox event of `kind` with `payload`.
fn queue_sql(kind: &str, payload: &str, from: &str) -> String {
    format!(
        "INSERT INTO sync_outbox(id, branch_id, created_at, event_type, payload_json, synced_at)
         SELECT lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2)
                || '-' || substr('89ab', 1 + (abs(random()) % 4), 1) || substr(hex(randomblob(2)), 2)
                || '-' || hex(randomblob(6))),
                coalesce((SELECT value FROM meta WHERE key = 'active_branch_id'), ''),
                strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now'),
                '{kind}', {payload}, ''{from}"
    )
}

struct Shape {
    sent: Vec<String>,
    keys: Vec<String>,
}

fn shape(conn: &Connection, s: &Spec) -> Result<Option<Shape>, String> {
    let cols = columns(conn, s.table)?;
    if cols.is_empty() {
        return Ok(None);
    }
    let keys: Vec<String> = cols.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
    if keys.is_empty() {
        return Ok(None);
    }
    let sent = cols
        .into_iter()
        .map(|c| c.0)
        .filter(|c| !s.local.iter().any(|(l, _)| l == c))
        .collect();
    Ok(Some(Shape { sent, keys }))
}

fn only(s: &Spec, row: &str) -> String {
    if s.only.is_empty() {
        "1".into()
    } else {
        format!("({})", s.only.replace("r.", &format!("{row}.")))
    }
}

/// (Re)make the triggers for every synced table, from the columns the
/// books have now (so a column added later travels too).
pub(super) fn install_triggers(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS sync_quiet (n INTEGER);
         DELETE FROM sync_quiet;",
    )
    .map_err(|e| e.to_string())?;
    let mut sql = String::new();
    for s in SPECS {
        let t = s.table;
        for what in ["ins", "upd", "del"] {
            sql.push_str(&format!("DROP TRIGGER IF EXISTS khaynjo_sync_{t}_{what};\n"));
        }
        let Some(sh) = shape(conn, s)? else { continue };
        let sent: Vec<&str> = sh.sent.iter().map(String::as_str).collect();
        let keys: Vec<&str> = sh.keys.iter().map(String::as_str).collect();
        // An extra till never talks to the cloud: its books are the shop
        // device's copy, written by LAN sync.
        let quiet = "NOT EXISTS (SELECT 1 FROM sync_quiet)
             AND coalesce((SELECT value FROM meta WHERE key = 'device_role'), '') <> 'client'";
        let put = |row: &str| {
            queue_sql(
                ROW_PUT,
                &format!("json_object('t', '{t}', 'row', {})", json_of(&sent, row)),
                "",
            )
        };
        sql.push_str(&format!(
            "CREATE TRIGGER khaynjo_sync_{t}_ins AFTER INSERT ON {t}
             WHEN {quiet} AND {} BEGIN {}; END;\n",
            only(s, "NEW"),
            put("NEW")
        ));
        let changed: Vec<String> = sent
            .iter()
            .map(|c| format!("NEW.{0} IS NOT OLD.{0}", q(c)))
            .collect();
        sql.push_str(&format!(
            "CREATE TRIGGER khaynjo_sync_{t}_upd AFTER UPDATE ON {t}
             WHEN {quiet} AND {} AND ({}) BEGIN {}; END;\n",
            only(s, "NEW"),
            changed.join(" OR "),
            put("NEW")
        ));
        if s.deletes {
            sql.push_str(&format!(
                "CREATE TRIGGER khaynjo_sync_{t}_del AFTER DELETE ON {t}
                 WHEN {quiet} AND {} BEGIN {}; END;\n",
                only(s, "OLD"),
                queue_sql(
                    ROW_DEL,
                    &format!("json_object('t', '{t}', 'key', {})", json_of(&keys, "OLD")),
                    ""
                )
            ));
        }
    }
    conn.execute_batch(&sql).map_err(|e| e.to_string())
}

/// Put every synced row in the outbox: books from before rows synced, and
/// books whose cloud copy starts again from nothing.
fn queue_all_rows(conn: &Connection) -> Result<usize, String> {
    queue_rows_of(conn, &|_| true)
}

fn queue_rows_of(conn: &Connection, which: &dyn Fn(&str) -> bool) -> Result<usize, String> {
    let mut n = 0;
    for s in SPECS.iter().filter(|s| which(s.table)) {
        let Some(sh) = shape(conn, s)? else { continue };
        let sent: Vec<&str> = sh.sent.iter().map(String::as_str).collect();
        let t = s.table;
        n += conn
            .execute(
                &queue_sql(
                    ROW_PUT,
                    &format!("json_object('t', '{t}', 'row', {})", json_of(&sent, "r")),
                    &format!(" FROM {t} AS r WHERE {}", only(s, "r")),
                ),
                [],
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(n)
}

fn sql_value(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => match n.as_i64() {
            Some(i) => V::Integer(i),
            None => V::Real(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => V::Text(s.clone()),
        other => V::Text(other.to_string()),
    }
}

/// Apply a pulled `row.put`. `own_echo`: this device sent it.
pub(super) fn import_row_put(conn: &Connection, payload_json: &str, own_echo: bool) -> Result<bool, String> {
    if own_echo {
        return Ok(true);
    }
    let payload: Value =
        serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
    let table = payload.get("t").and_then(Value::as_str).unwrap_or("");
    let (Some(s), Some(row)) = (spec(table), payload.get("row").and_then(Value::as_object)) else {
        // A table this build does not sync: nothing to do here.
        return Ok(true);
    };
    let cols = columns(conn, s.table)?;
    if cols.is_empty() {
        return Ok(true);
    }
    let keys: Vec<&str> = cols.iter().filter(|c| c.1).map(|c| c.0.as_str()).collect();
    if keys.is_empty() || keys.iter().any(|k| row.get(*k).is_none_or(Value::is_null)) {
        return Ok(true);
    }
    if s.table == "meta" {
        let key = row.get("key").and_then(Value::as_str).unwrap_or("");
        let allowed: bool = conn
            .query_row(&format!("SELECT {}", only(s, "r").replace("r.key", "?1")), params![key], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        if !allowed {
            return Ok(true);
        }
    }
    if s.table == "staff" && merge_owner(conn, row)? {
        return Ok(true);
    }
    let known: HashSet<&str> = cols.iter().map(|c| c.0.as_str()).collect();
    let mut names: Vec<String> = Vec::new();
    let mut slots: Vec<String> = Vec::new();
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    let mut set: Vec<String> = Vec::new();
    for (name, v) in row {
        if !known.contains(name.as_str()) || s.local.iter().any(|(l, _)| l == name) {
            continue;
        }
        names.push(q(name));
        values.push(sql_value(v));
        slots.push(format!("?{}", values.len()));
        // A PIN that did not come (an older event, or the cloud keeps
        // none) leaves the one here as it is.
        let no_pin = name == PIN_FIELD && v.as_str().is_none_or(str::is_empty);
        if !keys.contains(&name.as_str()) && !no_pin {
            set.push(format!("{0} = excluded.{0}", q(name)));
        }
    }
    if s.table == "staff" && known.contains(PIN_FIELD) && !row.contains_key(PIN_FIELD) {
        names.push(q(PIN_FIELD));
        slots.push("''".into());
    }
    for (name, default) in s.local {
        if known.contains(name) {
            names.push(q(name));
            slots.push((*default).to_string());
        }
    }
    let conflict = keys.iter().map(|k| q(k)).collect::<Vec<_>>().join(", ");
    let on_conflict = if set.is_empty() {
        "DO NOTHING".to_string()
    } else {
        format!("DO UPDATE SET {}", set.join(", "))
    };
    let done = conn.execute(
        &format!(
            "INSERT INTO {}({}) VALUES({}) ON CONFLICT({conflict}) {on_conflict}",
            s.table,
            names.join(", "),
            slots.join(", ")
        ),
        rusqlite::params_from_iter(values),
    );
    match done {
        Ok(_) => Ok(true),
        // Another row here already has this name (two devices each made a
        // "Dine In"): the one here stays, and sync goes on — a stuck change
        // would stop every newer one.
        Err(rusqlite::Error::SqliteFailure(e, _))
            if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            Ok(true)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// A pulled Owner row whose id is not the Owner here: the Owner here takes
/// its name and setup and keeps its own id and PIN. `true` when handled.
fn merge_owner(conn: &Connection, row: &serde_json::Map<String, Value>) -> Result<bool, String> {
    if row.get("role").and_then(Value::as_str) != Some("owner") {
        return Ok(false);
    }
    let id = row.get("id").and_then(Value::as_str).unwrap_or("");
    let here: Option<String> = conn
        .query_row(
            "SELECT id FROM staff WHERE role = 'owner' ORDER BY rowid LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some(here) = here.filter(|h| h != id) else {
        return Ok(false);
    };
    let text = |k: &str| row.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    conn.execute(
        "UPDATE staff SET name = ?2, role_title = ?3, features_json = ?4,
                login_id = CASE WHEN ?5 = '' THEN login_id ELSE ?5 END
         WHERE id = ?1",
        params![here, text("name"), text("role_title"), text("features_json"), text("login_id")],
    )
    .map_err(|e| e.to_string())?;
    // A shop being restored has an Owner whose PIN is not chosen yet: the
    // cloud's comes back, and the Owner may enter it or choose a new one.
    let pin = text(PIN_FIELD);
    let choosing: bool = conn
        .query_row(
            "SELECT coalesce((SELECT value FROM meta WHERE key = 'owner_setup_complete'), '1') = '0'",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if !pin.is_empty() && choosing {
        conn.execute("UPDATE staff SET pin_hash = ?2 WHERE id = ?1", params![here, pin])
            .map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO meta(key, value) VALUES(?1, '1') ON CONFLICT(key) DO UPDATE SET value = '1'",
            params![META_OWNER_PIN_BACK],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(true)
}

/// Apply a pulled `row.del` (setup tables only).
pub(super) fn import_row_del(conn: &Connection, payload_json: &str, own_echo: bool) -> Result<bool, String> {
    if own_echo {
        return Ok(true);
    }
    let payload: Value =
        serde_json::from_str(payload_json).map_err(|e| e.to_string())?;
    let table = payload.get("t").and_then(Value::as_str).unwrap_or("");
    let (Some(s), Some(key)) = (spec(table), payload.get("key").and_then(Value::as_object)) else {
        return Ok(true);
    };
    if !s.deletes || key.is_empty() {
        return Ok(true);
    }
    let cols = columns(conn, s.table)?;
    let keys: Vec<&str> = cols.iter().filter(|c| c.1).map(|c| c.0.as_str()).collect();
    if keys.is_empty() || keys.iter().any(|k| key.get(*k).is_none_or(Value::is_null)) {
        return Ok(true);
    }
    // The Owner is never removed by another device.
    if s.table == "staff" {
        let owner: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM staff WHERE id = ?1 AND role = 'owner')",
                params![key.get("id").and_then(Value::as_str).unwrap_or("")],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if owner {
            return Ok(true);
        }
    }
    let wheres: Vec<String> = keys.iter().enumerate().map(|(i, k)| format!("{} = ?{}", q(k), i + 1)).collect();
    let values: Vec<rusqlite::types::Value> = keys.iter().map(|k| sql_value(&key[*k])).collect();
    conn.execute(
        &format!("DELETE FROM {} WHERE {}", s.table, wheres.join(" AND ")),
        rusqlite::params_from_iter(values),
    )
    .map_err(|e| e.to_string())?;
    Ok(true)
}

impl Store {
    /// Run `f` so that nothing it writes travels to the cloud as rows
    /// (pulled rows applied here, local wipes and clean-ups). One unit of
    /// work: the quiet mark never outlives it or shows to another connection.
    pub fn quietly<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        self.in_transaction(|| {
            self.conn
                .execute("INSERT INTO sync_quiet(n) VALUES(1)", [])
                .map_err(|e| e.to_string())?;
            let id = self.conn.last_insert_rowid();
            let out = f()?;
            self.conn
                .execute("DELETE FROM sync_quiet WHERE rowid = ?1", params![id])
                .map_err(|e| e.to_string())?;
            Ok(out)
        })
    }

    /// Put every synced row in the outbox once (books that existed before
    /// rows synced, and fresh books whose seed went in before the
    /// triggers). Returns how many were queued; 0 once done.
    pub(super) fn queue_all_rows_once(&self) -> Result<usize, String> {
        if self.meta_get("device_role")?.as_deref() == Some("client") {
            return Ok(0);
        }
        if self.meta_get(META_ROWS_QUEUED)?.is_some() {
            // Uploaded before some tables were rows: those go up once.
            if self.meta_get(META_ROWS_ADDED_QUEUED)?.is_some() {
                return Ok(0);
            }
            return self.in_transaction(|| {
                let n = queue_rows_of(&self.conn, &|t| ADDED_LATER.contains(&t))?;
                self.meta_set(META_ROWS_ADDED_QUEUED, "1")?;
                Ok(n)
            });
        }
        self.in_transaction(|| {
            let n = queue_all_rows(&self.conn)?;
            self.meta_set(META_ROWS_QUEUED, "1")?;
            self.meta_set(META_ROWS_ADDED_QUEUED, "1")?;
            Ok(n)
        })
    }

    /// The cloud copy starts again from nothing (deleted, or a new shop
    /// id): every row goes up again on the next open or round.
    pub(super) fn queue_all_rows_again(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM meta WHERE key IN (?1, ?2)", params![META_ROWS_QUEUED, META_ROWS_ADDED_QUEUED])
            .map_err(|e| e.to_string())?;
        self.queue_all_rows_once().map(|_| ())
    }

    /// Unsent changes other than rows: sales, items, stock, day close.
    /// Rows alone (a fresh shop's seed) do not make the books "have data".
    pub fn unsent_trading_count(&self) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE synced_at = ''
                   AND event_type NOT IN (?1, ?2)",
                params![ROW_PUT, ROW_DEL],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// A restore is about to fill these books from the cloud. Their own
    /// setup rows are only the seed of a new shop (default floor, units…):
    /// they are not sent, and they go now, so the cloud's rows land without
    /// meeting a second "Dine In". They are kept aside: a table the cloud
    /// brings nothing for gets its seed back once everything has landed
    /// ([`Self::settle_restore_seed`]). The Owner stays (one Owner a shop).
    pub fn forget_seed_for_restore(&self) -> Result<(), String> {
        self.quietly(|| {
            self.conn
                .execute(
                    "DELETE FROM sync_outbox WHERE synced_at = '' AND event_type IN (?1, ?2)",
                    params![ROW_PUT, ROW_DEL],
                )
                .map_err(|e| e.to_string())?;
            let mut seed: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for s in SPECS.iter().filter(|s| s.deletes) {
                let owned: Vec<String> = columns(&self.conn, s.table)?.into_iter().map(|c| c.0).collect();
                if owned.is_empty() {
                    continue;
                }
                let all: Vec<&str> = owned.iter().map(String::as_str).collect();
                let keep_owner = if s.table == "staff" { " WHERE role <> 'owner'" } else { "" };
                let rows: Vec<String> = {
                    let mut stmt = self
                        .conn
                        .prepare(&format!("SELECT {} FROM {} AS r{keep_owner}", json_of(&all, "r"), s.table))
                        .map_err(|e| e.to_string())?;
                    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
                    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
                };
                if rows.is_empty() {
                    continue;
                }
                self.conn
                    .execute(&format!("DELETE FROM {}{keep_owner}", s.table), [])
                    .map_err(|e| e.to_string())?;
                seed.insert(s.table.to_string(), rows);
            }
            let text = serde_json::to_string(&seed).map_err(|e| e.to_string())?;
            self.meta_set(META_RESTORE_SEED, &text)
        })
    }

    /// Once every pulled change has landed: a table the cloud brought
    /// nothing for gets back the seed [`Self::forget_seed_for_restore`] set
    /// aside — and sends it, since the cloud copy lacks it.
    pub(super) fn settle_restore_seed(&self) -> Result<(), String> {
        let Some(text) = self.meta_get(META_RESTORE_SEED)? else {
            return Ok(());
        };
        let waiting: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sync_inbox WHERE applied_at = ''", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if waiting > 0 {
            return Ok(());
        }
        let seed: BTreeMap<String, Vec<String>> = serde_json::from_str(&text).unwrap_or_default();
        self.in_transaction(|| {
            for (table, rows) in &seed {
                let Some(s) = spec(table) else { continue };
                let empty: bool = self
                    .conn
                    .query_row(
                        &format!(
                            "SELECT NOT EXISTS(SELECT 1 FROM {table}{})",
                            if table == "staff" { " WHERE role <> 'owner'" } else { "" }
                        ),
                        [],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                if !empty {
                    continue;
                }
                for row in rows {
                    let row: Value = serde_json::from_str(row).map_err(|e| e.to_string())?;
                    let Some(row) = row.as_object() else { continue };
                    insert_whole(&self.conn, s.table, row)?;
                }
            }
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_RESTORE_SEED])
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }
}

/// Put back a row exactly as it was (every column, local ones too).
fn insert_whole(conn: &Connection, table: &str, row: &serde_json::Map<String, Value>) -> Result<(), String> {
    let known: HashSet<String> = columns(conn, table)?.into_iter().map(|c| c.0).collect();
    let mut names = Vec::new();
    let mut values = Vec::new();
    for (k, v) in row {
        if known.contains(k) {
            names.push(q(k));
            values.push(sql_value(v));
        }
    }
    let slots: Vec<String> = (1..=values.len()).map(|i| format!("?{i}")).collect();
    conn.execute(
        &format!("INSERT OR IGNORE INTO {table}({}) VALUES({})", names.join(", "), slots.join(", ")),
        rusqlite::params_from_iter(values),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{StaffMember, StaffRole};
    use crate::store::SyncInboxEvent;
    use serde_json::json;
    use std::path::PathBuf;

    fn pin_ok(store: &Store, id: &str, pin: &str) -> bool {
        let hash: String = store
            .conn
            .query_row("SELECT pin_hash FROM staff WHERE id = ?1", params![id], |r| r.get(0))
            .unwrap();
        crate::store::verify_pin(pin, &hash).unwrap()
    }

    struct Books {
        store: Store,
        path: PathBuf,
    }

    impl Drop for Books {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn books() -> Books {
        let path = crate::test_dirs::run_root()
            .join(format!("khaynjo-rows-{}.sqlite3", crate::domain::new_id()));
        let store = Store::open_path(&path).unwrap();
        Books { store, path }
    }

    fn owner(store: &Store) -> StaffMember {
        store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap()
    }

    /// Rows waiting to go: (type, table, payload).
    fn waiting(store: &Store) -> Vec<(String, String, Value)> {
        store
            .list_pending_outbox(100_000)
            .unwrap()
            .into_iter()
            .filter(|(_, _, ty, _)| ty == ROW_PUT || ty == ROW_DEL)
            .map(|(_, _, ty, payload)| {
                let v: Value = serde_json::from_str(&payload).unwrap();
                (ty, v["t"].as_str().unwrap_or("").to_string(), v)
            })
            .collect()
    }

    fn sent_all(store: &Store) {
        for (id, ..) in store.list_pending_outbox(100_000).unwrap() {
            store.mark_outbox_synced(&id).unwrap();
        }
    }

    /// Everything `from` has waiting arrives at `to` as the cloud hands it on.
    fn carry(from: &Store, to: &Store, device: &str, seq: &mut i64) {
        for (id, branch, ty, payload) in from.list_pending_outbox(100_000).unwrap() {
            *seq += 1;
            to.upsert_sync_inbox(SyncInboxEvent {
                event_id: &id,
                seq: *seq,
                books_id: "b",
                device_id: device,
                branch_id: &branch,
                event_type: &ty,
                schema_ver: 1,
                hlc: "",
                payload_json: &payload,
                received_at: "",
            })
            .unwrap();
            from.mark_outbox_synced(&id).unwrap();
        }
        while to.apply_pending_sync_inbox(500).unwrap() > 0 {}
    }

    #[test]
    fn a_new_shop_sends_its_setup_once() {
        let b = books();
        let rows = waiting(&b.store);
        assert!(rows.iter().any(|(_, t, _)| t == "staff"), "the Owner goes up");
        assert!(rows.iter().any(|(_, t, _)| t == "meta"), "shop settings go up");
        // Only shop settings among the meta keys: never this device's own.
        for (_, t, v) in rows.iter().filter(|(_, t, _)| t == "meta") {
            let key = v["row"]["key"].as_str().unwrap();
            assert!(!["device_id", "device_role", "language", "books_id"].contains(&key), "{t} {key}");
        }
        // The PIN goes as its hash (the cloud keeps it sealed); never the
        // PIN itself, never a sign-in password.
        for (_, _, v) in rows.iter().filter(|(_, t, _)| t == "staff") {
            assert!(v["row"]["pin_hash"].as_str().is_some_and(|h| h.starts_with("sha256:")), "{v}");
            assert!(v["row"].get("password_hash").is_none(), "{v}");
        }
        sent_all(&b.store);
        assert_eq!(b.store.queue_all_rows_once().unwrap(), 0, "once is enough");
    }

    #[test]
    fn a_shop_uploaded_before_reorder_levels_synced_sends_them_once() {
        let b = books();
        let actor = owner(&b.store);
        let p = crate::domain::Product::new_basic("onion", "Onion", crate::domain::Money::from_rupees(40));
        b.store.upsert_product(&p).unwrap();
        b.store.set_reorder_level("onion", 5, &actor).unwrap();
        sent_all(&b.store);
        // An older shop: its first upload happened before stock_levels
        // were rows, so the level never went up.
        b.store.conn.execute("DELETE FROM meta WHERE key = ?1", params![META_ROWS_ADDED_QUEUED]).unwrap();
        // The level, and the Owner again (staff rows now carry the PIN).
        assert_eq!(b.store.queue_all_rows_once().unwrap(), 2);
        assert!(waiting(&b.store).iter().any(|(ty, tb, v)| ty == ROW_PUT && tb == "stock_levels" && v["row"]["product_id"] == "onion"));
        sent_all(&b.store);
        assert_eq!(b.store.queue_all_rows_once().unwrap(), 0, "once is enough");
    }

    #[test]
    fn a_change_goes_up_as_its_row_and_live_floor_state_does_not() {
        let b = books();
        sent_all(&b.store);
        let c = b.store.add_customer("Asha", "98450 00000").unwrap();
        let t = b.store.add_table("Patio 1").unwrap();
        let rows = waiting(&b.store);
        assert!(rows.iter().any(|(ty, tb, v)| ty == ROW_PUT && tb == "customers" && v["row"]["id"] == c.id.as_str()));
        assert!(rows.iter().any(|(ty, tb, v)| ty == ROW_PUT && tb == "tables_dining" && v["row"]["id"] == t.id.as_str()));
        sent_all(&b.store);
        // Seating a table is the floor's live state, not the shop's setup.
        b.store.occupy_table(&t.id).unwrap();
        assert!(waiting(&b.store).is_empty(), "{:?}", waiting(&b.store));
        // Removing a setup row travels.
        b.store.delete_table(&t.id).unwrap_or_else(|_| {
            b.store.free_table(&t.id).unwrap();
            b.store.delete_table(&t.id).unwrap()
        });
        assert!(waiting(&b.store).iter().any(|(ty, tb, _)| ty == ROW_DEL && tb == "tables_dining"));
    }

    #[test]
    fn notes_and_attached_files_travel_and_a_removed_one_goes() {
        use crate::domain::AttachmentEntity;
        let a = books();
        let here = books();
        here.store.adopt_cloud_branch_id(&a.store.active_branch_id().unwrap()).unwrap();
        sent_all(&here.store);
        let mut seq = 0;
        let actor = owner(&a.store);
        let note = a.store.add_attachment_note(AttachmentEntity::Sale, "s-1", "Note", "paid by UPI", &actor).unwrap();
        let pdf = crate::test_dirs::run_root().join(format!("bill-{}.pdf", crate::domain::new_id()));
        std::fs::write(&pdf, b"%PDF-1.7 bill").unwrap();
        let file = a.store.add_attachment_file(AttachmentEntity::Expense, "e-1", &pdf, "Bill", &actor).unwrap();
        assert!(waiting(&a.store).iter().any(|(ty, tb, v)| ty == ROW_PUT && tb == "entry_attachments" && v["row"]["id"] == file.id.as_str()));
        carry(&a.store, &here.store, "device-a", &mut seq);
        let notes = here.store.list_attachments(AttachmentEntity::Sale, "s-1").unwrap();
        assert_eq!(notes.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["paid by UPI"]);
        let files = here.store.list_attachments(AttachmentEntity::Expense, "e-1").unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].stored_name, file.stored_name);
        // The record came; its file comes with the photos (`cloud_photos`).
        // Removed there: removed here.
        a.store.delete_attachment(&note.id).unwrap();
        carry(&a.store, &here.store, "device-a", &mut seq);
        assert!(here.store.list_attachments(AttachmentEntity::Sale, "s-1").unwrap().is_empty());
    }

    #[test]
    fn another_devices_rows_land_here_and_own_rows_coming_back_change_nothing() {
        let a = books();
        let here = books();
        // Two devices of one shop write under its branch.
        here.store.adopt_cloud_branch_id(&a.store.active_branch_id().unwrap()).unwrap();
        sent_all(&here.store);
        let mut seq = 0;
        let asha = a.store.add_customer("Asha", "1").unwrap();
        let actor = owner(&a.store);
        a.store.add_expense(12_000, "Gas", "cylinder", &actor).unwrap();
        a.store.add_staff("Ravi", StaffRole::Waiter, "Waiter", "4321", &actor).unwrap();
        carry(&a.store, &here.store, "device-a", &mut seq);
        let customers = here.store.list_customers().unwrap();
        assert!(customers.iter().any(|c| c.id == asha.id && c.name == "Asha"));
        let ravi = here.store.list_staff().unwrap().into_iter().find(|s| s.name == "Ravi").unwrap();
        // Ravi's PIN came with him.
        assert!(pin_ok(&here.store, &ravi.id, "4321"));
        // His PIN changed there: it changes here. Removed there: removed here.
        let ravi_there = a.store.list_staff().unwrap().into_iter().find(|s| s.name == "Ravi").unwrap();
        a.store.set_staff_pin(&ravi.id, "8765", &ravi_there).unwrap();
        carry(&a.store, &here.store, "device-a", &mut seq);
        assert!(pin_ok(&here.store, &ravi.id, "8765"));
        // An event that carries no PIN (sent before PINs travelled) keeps it.
        let mut old = serde_json::Map::new();
        old.insert("id".into(), json!(ravi.id));
        old.insert("name".into(), json!("Ravi K"));
        old.insert("role".into(), json!("waiter"));
        here.store
            .quietly(|| super::import_row_put(&here.store.conn, &json!({"t": "staff", "row": old}).to_string(), false))
            .unwrap();
        assert!(pin_ok(&here.store, &ravi.id, "8765"));
        // One Owner: A's Owner row named the Owner here, it did not add one.
        assert_eq!(here.store.list_staff().unwrap().iter().filter(|s| s.is_owner()).count(), 1);
        let expenses: i64 = here
            .store
            .conn
            .query_row("SELECT COUNT(*) FROM expenses WHERE note = 'cylinder'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(expenses, 1);
        // Applying sent nothing back.
        assert!(waiting(&here.store).is_empty(), "{:?}", waiting(&here.store));

        // A renamed customer here, then A's older row comes back as this
        // device's own: the newer name here stays.
        here.store.conn.execute("UPDATE customers SET name = 'Asha K' WHERE id = ?1", params![asha.id]).unwrap();
        let own = waiting(&here.store);
        assert_eq!(own.len(), 1);
        carry(&here.store, &a.store, "device-here", &mut seq);
        assert!(a.store.list_customers().unwrap().iter().any(|c| c.name == "Asha K"));
    }

    #[test]
    fn a_local_wipe_sends_nothing() {
        let b = books();
        let actor = owner(&b.store);
        b.store.add_customer("Asha", "1").unwrap();
        b.store.add_expense(5_000, "Gas", "", &actor).unwrap();
        sent_all(&b.store);
        b.store.purge_trading_history_keep_setup().unwrap();
        b.store.uninstall_wipe_trading_data().unwrap();
        assert!(waiting(&b.store).is_empty(), "{:?}", waiting(&b.store));
    }

    #[test]
    fn a_restore_takes_the_clouds_setup_not_both() {
        let old = books();
        let actor = owner(&old.store);
        old.store.add_table("Patio 1").unwrap();
        old.store.add_customer("Asha", "1").unwrap();
        old.store.add_staff("Ravi", StaffRole::Waiter, "Waiter", "4321", &actor).unwrap();
        let tables_old: Vec<String> = old.store.list_tables().unwrap().into_iter().map(|t| t.name).collect();

        let new = books();
        new.store.adopt_cloud_branch_id(&old.store.active_branch_id().unwrap()).unwrap();
        let seeded = new.store.list_tables().unwrap().len();
        new.store.forget_seed_for_restore().unwrap();
        assert!(waiting(&new.store).is_empty(), "a new shop's seed is not sent over the cloud's copy");
        let mut seq = 0;
        carry(&old.store, &new.store, "device-old", &mut seq);
        let mut tables_new: Vec<String> = new.store.list_tables().unwrap().into_iter().map(|t| t.name).collect();
        let mut expect = tables_old.clone();
        tables_new.sort();
        expect.sort();
        assert_eq!(tables_new, expect, "seeded {seeded}");
        assert_eq!(new.store.list_staff().unwrap().iter().filter(|s| s.is_owner()).count(), 1);
        assert!(new.store.list_staff().unwrap().iter().any(|s| s.name == "Ravi"));
        assert!(new.store.list_customers().unwrap().iter().any(|c| c.name == "Asha"));
    }

    #[test]
    fn a_restore_from_a_copy_without_rows_keeps_the_seed() {
        let new = books();
        let before: Vec<String> = new.store.list_tables().unwrap().into_iter().map(|t| t.id).collect();
        new.store.forget_seed_for_restore().unwrap();
        // An older shop's copy: a day note, no rows.
        new.store
            .upsert_sync_inbox(SyncInboxEvent {
                event_id: "e1",
                seq: 1,
                books_id: "b",
                device_id: "old",
                branch_id: "",
                event_type: "day.note",
                schema_ver: 1,
                hlc: "",
                payload_json: "{}",
                received_at: "",
            })
            .unwrap();
        while new.store.apply_pending_sync_inbox(500).unwrap() > 0 {}
        let after: Vec<String> = new.store.list_tables().unwrap().into_iter().map(|t| t.id).collect();
        assert_eq!(before, after);
    }
}

