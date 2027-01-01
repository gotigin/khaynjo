//! Shop setup files in the books: save a shop's configuration, plan what a
//! file would change here, apply what the owner ticked, and undo it.
//!
//! Rules (owner, 2026-12-24; `docs/SHOP_SETUP_FILES.md`):
//!
//! - Only configuration moves, never trading: no bill, open order, due,
//!   stock quantity, PIN, password, username or the Owner is ever read
//!   from or written by a setup file.
//! - Records are matched by id first (a copy sent from this shop), then by
//!   name (or an alias, or a customer's phone), compared without case or
//!   extra spaces. Names that are only similar, or that fit two records
//!   here, are never matched by the app: the owner chooses.
//! - A Changes file carries each field's value as it was sent out. A field
//!   only the helper changed is offered; one only the shop changed stays;
//!   one both changed differently is a conflict that keeps the shop's value
//!   unless the owner picks the helper's.
//! - Nothing missing from a file is ever taken away. A removal the helper
//!   made on purpose is offered unticked, and only archives or deactivates.
//! - Access and money (staff rights, UPI, pay methods, ₹0 bills, a tax
//!   rate's percent, offers switched on or changed, prices more than 20%
//!   lower) need the owner's separate yes.
//! - One transaction: everything ticked lands, or nothing does. Each field
//!   written is remembered so the import can be undone field by field,
//!   later sales untouched.
//! - Writes go through the same rows as the screens: the SQLite triggers
//!   queue each setup row for the cloud (`store_rows`), dishes and recipes
//!   queue `product.upsert` / `recipe.set`, photos land beside the others
//!   and go up with the next photo round, and extra tills see the change by
//!   `data_version` like any other write.

use super::Store;
use crate::domain::{new_id, Right, RightLevel, StaffFeatures, StaffMember, StaffRole};
pub use crate::setup_file::{SetupFile, SetupKind, SetupRecord, PHOTO_PREFIX};
use rusqlite::{params, params_from_iter, types::ValueRef, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

/// Where a photo field's files live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhotoDir {
    Items,
    Brand,
}

/// One kind of record a setup file carries.
struct Spec {
    kind: &'static str,
    table: &'static str,
    /// Columns carried, in the order they are shown.
    fields: &'static [&'static str],
    /// Columns holding another record's id: (column, that record's kind).
    refs: &'static [(&'static str, &'static str)],
    /// Columns holding a photo key (`custom:<file>`).
    photos: &'static [&'static str],
    /// The table has `branch_id`: rows of the active branch (or none) count,
    /// and a new row gets the active branch.
    branch: bool,
    /// Which rows are configuration (SQL on the table's own columns).
    filter: &'static str,
    /// Columns that together name the record, for matching by name.
    name: &'static [&'static str],
    /// A JSON list of other names (aliases) that also match.
    aliases: Option<&'static str>,
}

const SPECS: &[Spec] = &[
    Spec {
        kind: "unit",
        table: "units",
        fields: &["code", "name", "picker_enabled"],
        refs: &[],
        photos: &[],
        branch: false,
        filter: "builtin = 0",
        name: &["code"],
        aliases: None,
    },
    Spec {
        kind: "conversion",
        table: "unit_conversions",
        fields: &["from_code", "to_code", "factor_milli"],
        refs: &[],
        photos: &[],
        branch: false,
        filter: "1",
        name: &["from_code", "to_code"],
        aliases: None,
    },
    Spec {
        kind: "tax_rate",
        table: "tax_rates",
        fields: &["name", "code", "bps", "active"],
        refs: &[],
        photos: &[],
        branch: true,
        filter: "1",
        name: &["name"],
        aliases: None,
    },
    Spec {
        kind: "station",
        table: "kitchen_stations",
        fields: &["name", "sort_order"],
        refs: &[],
        photos: &[],
        branch: true,
        filter: "1",
        name: &["name"],
        aliases: None,
    },
    Spec {
        kind: "category",
        table: "categories",
        fields: &["name", "sort_order", "image_key", "aliases_json"],
        refs: &[],
        photos: &["image_key"],
        branch: true,
        filter: "1",
        name: &["name"],
        aliases: Some("aliases_json"),
    },
    Spec {
        kind: "area",
        table: "floor_areas",
        fields: &["name", "picker_enabled"],
        refs: &[],
        photos: &[],
        branch: false,
        filter: "1",
        name: &["name"],
        aliases: None,
    },
    Spec {
        kind: "table",
        table: "tables_dining",
        fields: &["name", "area"],
        refs: &[],
        photos: &[],
        branch: true,
        filter: "1",
        name: &["area", "name"],
        aliases: None,
    },
    Spec {
        kind: "offer",
        table: "schemes",
        fields: &["name", "kind", "trigger_json", "reward_json", "active"],
        refs: &[],
        photos: &[],
        branch: false,
        filter: "1",
        name: &["name"],
        aliases: None,
    },
    Spec {
        kind: "dish",
        table: "products",
        fields: &[
            "name",
            "price_paise",
            "category_id",
            "image_key",
            "available",
            "station_id",
            "tax_rate_id",
            "tax_bps",
            "aliases_json",
            "unit_label",
            "group_name",
            "kind",
            "modifiers_json",
            "area_prices_json",
            "schedule_json",
            "allergens",
        ],
        refs: &[("category_id", "category"), ("station_id", "station"), ("tax_rate_id", "tax_rate")],
        photos: &["image_key"],
        branch: true,
        filter: "archived = 0",
        name: &["name"],
        aliases: Some("aliases_json"),
    },
    Spec {
        kind: "staff",
        table: "staff",
        fields: &["name", "role", "role_title", "features_json"],
        refs: &[],
        photos: &[],
        branch: false,
        filter: "role <> 'owner' AND active = 1",
        name: &["name"],
        aliases: None,
    },
    Spec {
        kind: "customer",
        table: "customers",
        fields: &["name", "phone", "note", "kind_label"],
        refs: &[],
        photos: &[],
        branch: true,
        filter: "active = 1",
        name: &["phone"],
        aliases: None,
    },
];

/// Dish fields that are not columns of `products`.
const DISH_RECIPE: &str = "recipe";
const DISH_TRACK: &str = "track_stock";

/// The kind of the shop's settings; a record per meta key, its one field
/// is `value`.
pub const SETTING: &str = "setting";

/// Shop settings a setup file carries: the shop's own keys (the ones the
/// cloud also carries, `store_rows`), never this device's.
const SETTING_KEYS: &[&str] = &[
    "allow_zero_sales",
    "bill_footer",
    "bill_header",
    "bill_logo_key",
    "bill_slip_format",
    "business_day_mode",
    "business_id_label",
    "business_tax_id",
    "country_code",
    "credit_label",
    "currency",
    "decimal_sep",
    "digital_pay_label",
    "entity_template",
    "fssai_no",
    "history_retention",
    "history_retention_hours",
    "kot_auto_print",
    "kot_slip_compact_v1",
    "kot_slip_format",
    "kot_slip_type_v2",
    "lane_declared_label",
    "lane_owner_label",
    "org_name",
    "pay_methods",
    "payment_qr_key",
    "print_stamp_key",
    "qty_unit_hint",
    "service_charge_bps",
    "show_tax_chrome",
    "show_tax_invoice",
    "show_today_bar",
    "standard_print_em",
    "tax_label",
    "tax_pricing",
    "thousands_sep",
    "time_format",
    "upi_payee",
    "upi_vpa",
    "venue_icon_key",
    "venue_mode",
    "venue_title",
    "ui_nav_hidden",
    "ui_nav_order",
    "frequent_days",
    "frequent_limit",
    "whatsapp_slip_format",
    "sms_bill_text",
];

/// Settings that are photos (in the brand folder).
const SETTING_PHOTOS: &[&str] = &["bill_logo_key", "payment_qr_key", "print_stamp_key", "venue_icon_key"];

/// Settings that move money or decide how it is taken.
const SETTING_SENSITIVE: &[&str] = &["upi_vpa", "upi_payee", "payment_qr_key", "pay_methods", "allow_zero_sales"];

/// A price lower than this share of the old one needs the separate yes
/// (owner, 2026-12-24: more than 20% lower).
const PRICE_DROP_PERCENT: i64 = 20;

fn spec(kind: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.kind == kind)
}

/// The order kinds are applied in: what others point at first.
fn kind_rank(kind: &str) -> usize {
    SPECS
        .iter()
        .position(|s| s.kind == kind)
        .unwrap_or(if kind == SETTING { SPECS.len() } else { SPECS.len() + 1 })
}

// ------------------------------------------------------------------ plan types

/// What becomes of one record of the file here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordTarget {
    /// The same record here (by id or name).
    Existing(String),
    /// Added as a new record.
    New,
    /// Two or more here fit, or one only looks similar: the owner chooses.
    Undecided,
    /// A record the helper changed that this shop has since removed.
    Gone,
}

/// The owner's answer for an undecided record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordChoice {
    Same(String),
    New,
}

#[derive(Clone, Debug)]
pub struct PlannedRecord {
    pub kind: String,
    /// The record's id in the file.
    pub file_id: String,
    /// The record's name as typed (shown as is, never translated).
    pub label: String,
    pub target: RecordTarget,
    /// For an undecided record: the records here it may be (id, name).
    pub candidates: Vec<(String, String)>,
    /// Only similar names, not equal ones (shown as "maybe the same?").
    pub similar: bool,
}

/// What one change does.
#[derive(Clone, Debug, PartialEq)]
pub enum ChangeAction {
    /// A new record with all its fields.
    Add,
    /// One field of a record here: its value here now, the file's, and (a
    /// Changes file) what it was when the copy was sent out.
    Field { field: String, old: Value, new: Value, base: Option<Value> },
    /// Archive or deactivate a record the helper took away.
    Remove,
    /// The owner must say which record this is (see [`PlannedRecord`]).
    Choose,
}

#[derive(Clone, Debug)]
pub struct SetupChange {
    /// Stable across re-plans: `kind/file id/field` (`+` add, `-` remove,
    /// `?` choose).
    pub key: String,
    pub kind: String,
    /// Index into [`SetupPlan::records`].
    pub record: usize,
    pub action: ChangeAction,
    /// Needs the owner's separate yes.
    pub sensitive: bool,
    /// Both sides changed the field differently.
    pub conflict: bool,
    /// Ticked when the review opens.
    pub ticked: bool,
}

/// What a file would change here.
#[derive(Clone, Debug)]
pub struct SetupPlan {
    pub file_id: String,
    pub kind: SetupKind,
    pub shop_name: String,
    pub prepared_by: String,
    pub made_at: String,
    /// When this shop loaded the same file before.
    pub loaded_before: Option<String>,
    pub records: Vec<PlannedRecord>,
    pub changes: Vec<SetupChange>,
    /// Changed records this shop no longer has.
    pub gone: usize,
    /// Orders open now (a tax rate's percent waits for none).
    pub open_orders: usize,
    /// A brand-new shop: the file's setup replaces the starter rows.
    pub fresh: bool,
}

impl SetupPlan {
    pub fn ticked_keys(&self) -> HashSet<String> {
        self.changes.iter().filter(|c| c.ticked).map(|c| c.key.clone()).collect()
    }
}

/// What a setup copy refuses (English; `msg_*` keys translate them).
pub const MSG_COPY_NO_BILLS: &str = "This is a setup copy: it can't take bills. Save your changes as a file and send it to the shop.";
pub const MSG_COPY_NO_TILLS: &str = "A setup copy can't have extra tills.";
pub const MSG_UNKNOWN_KIND: &str = "This setup file holds something this Khaynjo does not know. Update the app first.";
pub const MSG_PHOTO_DAMAGED: &str = "A photo in the setup file is damaged. Ask for the file again.";
pub const MSG_COPY_NO_CLOUD: &str = "A setup copy stays on this device and never goes to the cloud.";

/// Why a file may not load here (English; `msg_*` keys translate them).
pub const ERR_WRONG_SHOP: &str = "These changes were made for another shop.";
pub const ERR_IS_COPY: &str = "This file is a shop's copy for setup help. Open it as a setup copy on a helper's device.";
pub const ERR_NOT_COPY: &str = "Only a setup copy can save its changes as a file.";
pub const ERR_NEEDS_YES: &str = "Some changes need your separate yes first.";
pub const ERR_OPEN_ORDERS: &str = "Finish the open orders first: tax rates can't change while orders are open.";
pub const ERR_NOT_FRESH: &str = "This shop already has bills, so it can't load as a new shop.";
pub const ERR_UNDONE: &str = "This import was already undone.";

/// One field written by an import, to undo it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Written {
    kind: String,
    table: String,
    id: String,
    /// Column, `+` a row added, `-` a row archived/deactivated/removed.
    field: String,
    old: Value,
    new: Value,
}

/// An import as the shop remembers it.
#[derive(Clone, Debug)]
pub struct SetupImport {
    pub id: String,
    pub file_id: String,
    pub at: String,
    pub prepared_by: String,
    pub changes: usize,
    pub undone_at: Option<String>,
}

/// What [`Store::undo_setup_import`] did.
#[derive(Clone, Debug, Default)]
pub struct UndoReport {
    pub restored: usize,
    /// Fields changed again since the import: kept as they are now.
    pub kept: Vec<String>,
}

// ------------------------------------------------------------------ helpers

/// Names compared without case, surrounding or repeated spaces, or
/// invisible characters.
pub fn normalize_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| !matches!(c, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}' | '\u{00AD}'))
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A phone as its last ten digits, or nothing when it has fewer than 7.
fn phone_key(s: &str) -> Option<String> {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 {
        return None;
    }
    Some(digits[digits.len().saturating_sub(10)..].to_string())
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Names close enough to ask "the same?": a typo or two, never equal.
fn similar(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let len = a.chars().count().min(b.chars().count());
    let d = levenshtein(a, b);
    (len >= 6 && d <= 2) || (len >= 3 && d <= 1)
}

fn json_list(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => serde_json::from_str::<Vec<Value>>(s)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|x| x.as_str().map(str::to_string).or_else(|| x.get("name").and_then(Value::as_str).map(str::to_string)))
            .collect(),
        _ => Vec::new(),
    }
}

/// The names a record answers to.
fn record_keys(spec: &Spec, fields: &BTreeMap<String, Value>) -> Vec<String> {
    let text = |c: &str| fields.get(c).and_then(Value::as_str).unwrap_or("").to_string();
    if spec.kind == "customer" {
        if let Some(p) = phone_key(&text("phone")) {
            return vec![format!("tel:{p}")];
        }
        let n = normalize_name(&text("name"));
        return if n.is_empty() { vec![] } else { vec![n] };
    }
    let main = spec.name.iter().map(|c| normalize_name(&text(c))).collect::<Vec<_>>().join("/");
    let mut keys = Vec::new();
    if !main.trim_matches('/').is_empty() {
        keys.push(main);
    }
    if let Some(col) = spec.aliases {
        for a in fields.get(col).map(json_list).unwrap_or_default() {
            let a = normalize_name(&a);
            if !a.is_empty() && !keys.contains(&a) {
                keys.push(a);
            }
        }
    }
    keys
}

fn record_label(kind: &str, id: &str, fields: &BTreeMap<String, Value>) -> String {
    let text = |c: &str| fields.get(c).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let label = match kind {
        "conversion" => format!("{} → {}", text("from_code"), text("to_code")),
        "table" if !text("area").is_empty() => format!("{} · {}", text("area"), text("name")),
        "unit" => text("code"),
        SETTING => id.to_string(),
        _ => text("name"),
    };
    if label.is_empty() { id.to_string() } else { label }
}

fn value_to_sql(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as Sql;
    match v {
        Value::Null => Sql::Null,
        Value::Bool(b) => Sql::Integer(i64::from(*b)),
        Value::Number(n) => n.as_i64().map(Sql::Integer).unwrap_or_else(|| Sql::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => Sql::Text(s.clone()),
        other => Sql::Text(other.to_string()),
    }
}

fn sql_to_value(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null),
        ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(_) => Value::Null,
    }
}

/// Values compared the way a person sees them: `1`/`true`, `"5"`/`5` and
/// a missing value/`""` are each the same.
fn same(a: &Value, b: &Value) -> bool {
    fn norm(v: &Value) -> Value {
        match v {
            Value::Bool(b) => Value::from(i64::from(*b)),
            Value::Null => Value::from(""),
            Value::Number(n) if n.as_f64().is_some_and(|f| f.fract() == 0.0) => {
                Value::from(n.as_i64().unwrap_or(n.as_f64().unwrap_or(0.0) as i64))
            }
            Value::String(s) if s.trim().parse::<i64>().is_ok() => Value::from(s.trim().parse::<i64>().unwrap()),
            Value::String(s) if s.trim().starts_with('[') || s.trim().starts_with('{') => {
                serde_json::from_str::<Value>(s).unwrap_or_else(|_| Value::from(s.clone()))
            }
            other => other.clone(),
        }
    }
    norm(a) == norm(b)
}

/// "Nothing filled in": a file made from scratch never clears what the
/// shop has (owner, 2026-12-24).
fn is_blank(field: &str, v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => {
            let t = s.trim();
            t.is_empty() || t == "[]" || t == "{}"
        }
        Value::Number(n) => field == "price_paise" && n.as_i64() == Some(0),
        Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

fn staff_of(role: &str, features_json: &str) -> StaffMember {
    let role = StaffRole::parse(role).unwrap_or(StaffRole::Cashier);
    let features = if features_json.trim().is_empty() {
        StaffFeatures::for_role(role)
    } else {
        StaffFeatures::from_json(features_json)
    };
    StaffMember {
        id: String::new(),
        name: String::new(),
        role_title: String::new(),
        role,
        pin_hash: String::new(),
        active: true,
        login_id: String::new(),
        password_hash: String::new(),
        features,
    }
}

fn role_rank(role: StaffRole) -> u8 {
    match role {
        StaffRole::Owner => 5,
        StaffRole::Admin => 4,
        StaffRole::Manager => 3,
        StaffRole::Cashier => 2,
        StaffRole::Waiter | StaffRole::Kitchen => 1,
    }
}

/// Everything a person may do, as numbers (a higher number may do more).
fn powers(s: &StaffMember) -> Vec<u8> {
    let mut v = vec![role_rank(s.role)];
    v.extend(Right::ALL.iter().map(|r| s.rights().level(*r).privilege_rank()));
    v.extend(
        [
            s.can_access_sell(),
            s.can_access_items(),
            s.can_access_sales(),
            s.can_access_credit(),
            s.can_access_floor(),
            s.can_access_kitchen(),
            s.can_access_team(),
            s.can_access_backup(),
            s.can_access_inventory(),
            s.can_access_branches(),
            s.can_access_settings(),
        ]
        .map(u8::from),
    );
    v
}

/// May touch money or the team: settle, give away, discount, cancel what
/// the kitchen has, see sales or dues, manage people or backups.
fn handles_money(s: &StaffMember) -> bool {
    let r = s.rights();
    [Right::Settle, Right::Complimentary, Right::Discount, Right::CancelSentItem]
        .iter()
        .any(|x| r.level(*x) == RightLevel::Allowed)
        || s.can_access_sales()
        || s.can_access_credit()
        || s.can_access_team()
        || s.can_access_backup()
        || matches!(s.role, StaffRole::Admin)
}

fn text_of(fields: &BTreeMap<String, Value>, f: &str) -> String {
    match fields.get(f) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

fn int_of(v: &Value) -> i64 {
    match v {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::Bool(b) => i64::from(*b),
        Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// A row as read here: its columns, photos as `photo:<sha>`.
type Row = BTreeMap<String, Value>;

// ------------------------------------------------------------------ the store

impl Store {
    fn ensure_setup_schema(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS setup_imports (
                    id TEXT PRIMARY KEY,
                    file_id TEXT NOT NULL,
                    kind TEXT NOT NULL DEFAULT '',
                    at TEXT NOT NULL,
                    actor TEXT NOT NULL DEFAULT '',
                    prepared_by TEXT NOT NULL DEFAULT '',
                    written_json TEXT NOT NULL DEFAULT '[]',
                    undone_at TEXT
                );",
            )
            .map_err(|e| e.to_string())
    }

    fn setup_photo_dir(&self, dir: PhotoDir) -> Result<PathBuf, String> {
        match dir {
            PhotoDir::Items => self.item_images_dir(),
            PhotoDir::Brand => self.brand_images_dir(),
        }
    }

    /// The file of a `custom:` photo key here.
    fn photo_file(&self, dir: PhotoDir, key: &str) -> Option<PathBuf> {
        let name = key.strip_prefix("custom:")?;
        if name.is_empty() || name.contains('/') || name.contains('\\') || name.starts_with('.') {
            return None;
        }
        let path = self.setup_photo_dir(dir).ok()?.join(name);
        path.is_file().then_some(path)
    }

    /// A photo key as a comparable value: `photo:<sha>` of its bytes, "" for none.
    fn photo_value(&self, dir: PhotoDir, key: &str, file: Option<&mut SetupFile>) -> Value {
        let Some(path) = self.photo_file(dir, key) else {
            return Value::from("");
        };
        let Ok(bytes) = std::fs::read(&path) else {
            return Value::from("");
        };
        if bytes.len() > crate::setup_file::MAX_PHOTO {
            return Value::from("");
        }
        match file {
            Some(f) => Value::from(f.add_photo(&bytes)),
            None => Value::from(format!("{PHOTO_PREFIX}{}", crate::setup_file::sha_hex(&bytes))),
        }
    }

    /// Rows of one kind here, by id. `all` = every row (for finding a record
    /// by id); otherwise only configuration rows of the active branch.
    fn setup_rows(&self, spec: &Spec, all: bool, mut file: Option<&mut SetupFile>) -> Result<Vec<(String, Row)>, String> {
        let branch = self.active_branch_id()?;
        let mut cond = String::from("1");
        if !all {
            cond = format!("({})", spec.filter);
            if spec.branch {
                cond.push_str(" AND (branch_id = ?1 OR branch_id = '')");
            }
        }
        if spec.kind == "staff" {
            cond.push_str(" AND role <> 'owner'");
        }
        let cols = spec
            .fields
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!("SELECT CAST(id AS TEXT), {cols} FROM {} WHERE {cond} ORDER BY rowid", spec.table);
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let n_params = stmt.parameter_count();
        let mut raw: Vec<(String, Row)> = Vec::new();
        let mut rows = if n_params == 1 { stmt.query(params![branch.as_str()]) } else { stmt.query([]) }.map_err(|e| e.to_string())?;
        while let Some(r) = rows.next().map_err(|e| e.to_string())? {
            let id: String = r.get(0).map_err(|e| e.to_string())?;
            let mut row = Row::new();
            for (i, c) in spec.fields.iter().enumerate() {
                row.insert((*c).to_string(), sql_to_value(r.get_ref(i + 1).map_err(|e| e.to_string())?));
            }
            raw.push((id, row));
        }
        drop(rows);
        drop(stmt);
        for (id, row) in raw.iter_mut() {
            for p in spec.photos {
                let key = row.get(*p).and_then(Value::as_str).unwrap_or("").to_string();
                let v = self.photo_value(PhotoDir::Items, &key, file.as_deref_mut());
                row.insert((*p).to_string(), v);
            }
            if spec.kind == "dish" {
                let lines = self.recipe_value(id)?;
                row.insert(DISH_RECIPE.into(), lines);
                let qty: i64 = self
                    .conn
                    .query_row("SELECT COALESCE(stock_qty, -1) FROM products WHERE id = ?1", params![id.as_str()], |r| r.get(0))
                    .unwrap_or(-1);
                row.insert(DISH_TRACK.into(), Value::from(qty >= 0));
            }
        }
        Ok(raw)
    }

    /// A dish's recipe as a sorted JSON text `[[item id, thousandths], …]`.
    fn recipe_value(&self, dish_id: &str) -> Result<Value, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT item_id, qty_milli FROM recipe_lines WHERE dish_id = ?1 ORDER BY item_id")
            .map_err(|e| e.to_string())?;
        let lines: Vec<(String, i64)> = stmt
            .query_map(params![dish_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())?;
        Ok(Value::from(serde_json::to_string(&lines).unwrap_or_else(|_| "[]".into())))
    }

    fn setting_rows(&self, mut file: Option<&mut SetupFile>) -> Result<Vec<(String, Row)>, String> {
        let mut out = Vec::new();
        for key in SETTING_KEYS {
            let Some(v) = self.meta_get(key)? else { continue };
            let value = if SETTING_PHOTOS.contains(key) {
                self.photo_value(PhotoDir::Brand, &v, file.as_deref_mut())
            } else {
                Value::from(v)
            };
            out.push(((*key).to_string(), [("value".to_string(), value)].into_iter().collect()));
        }
        for (key, value) in self.print_format_rows() {
            out.push((key, [("value".to_string(), value)].into_iter().collect()));
        }
        Ok(out)
    }

    /// This shop's configuration as a setup file. A Copy leaves customers out
    /// (their names and phones are not the helper's business).
    pub fn export_setup(&self, kind: SetupKind, prepared_by: &str) -> Result<SetupFile, String> {
        self.ensure_setup_schema()?;
        let shop_name = self.listing_name()?;
        let mut file = SetupFile::new(kind, &self.books_id()?, shop_name.trim(), prepared_by.trim());
        for spec in SPECS {
            if spec.kind == "customer" && kind != SetupKind::Setup {
                continue;
            }
            for (id, fields) in self.setup_rows(spec, false, Some(&mut file))? {
                file.records.push(SetupRecord { kind: spec.kind.into(), id, fields, ..Default::default() });
            }
        }
        for (id, fields) in self.setting_rows(Some(&mut file))? {
            file.records.push(SetupRecord { kind: SETTING.into(), id, fields, ..Default::default() });
        }
        Ok(file)
    }

    // -------------------------------------------------------------- planning

    /// What `file` would change here. `choices` answers undecided records
    /// (by the record's id in the file). `fresh` = this shop was created a
    /// moment ago and the file's setup is to replace its starter rows.
    pub fn plan_setup(
        &self,
        file: &SetupFile,
        choices: &HashMap<String, RecordChoice>,
        fresh: bool,
    ) -> Result<SetupPlan, String> {
        self.ensure_setup_schema()?;
        match file.kind {
            SetupKind::Copy if !fresh => return Err(ERR_IS_COPY.into()),
            SetupKind::Changes if file.shop_id != self.books_id()? => return Err(ERR_WRONG_SHOP.into()),
            _ => {}
        }
        if fresh && self.has_trading()? {
            return Err(ERR_NOT_FRESH.into());
        }
        let loaded_before: Option<String> = self
            .conn
            .query_row(
                "SELECT at FROM setup_imports WHERE file_id = ?1 AND undone_at IS NULL ORDER BY at DESC LIMIT 1",
                params![file.file_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let mut plan = SetupPlan {
            file_id: file.file_id.clone(),
            kind: file.kind,
            shop_name: file.shop_name.clone(),
            prepared_by: file.prepared_by.clone(),
            made_at: file.made_at.clone(),
            loaded_before,
            records: Vec::new(),
            changes: Vec::new(),
            gone: 0,
            open_orders: self.open_order_count()?,
            fresh,
        };

        // Kinds in apply order, records of each in file order.
        let mut order: Vec<usize> = (0..file.records.len()).collect();
        order.sort_by_key(|&i| kind_rank(&file.records[i].kind));

        // Pass 1: where each record goes.
        let mut here_all: HashMap<&str, HashMap<String, Row>> = HashMap::new();
        let mut here_named: HashMap<&str, Vec<(String, Row)>> = HashMap::new();
        for spec in SPECS {
            here_all.insert(spec.kind, self.setup_rows(spec, true, None)?.into_iter().collect());
            here_named.insert(spec.kind, self.setup_rows(spec, false, None)?);
        }
        let settings_here: HashMap<String, Row> = self.setting_rows(None)?.into_iter().collect();
        // A record here is claimed by one record of the file at most.
        let mut claimed: HashSet<(String, String)> = HashSet::new();
        // File ids → ids here, for references.
        let mut map: HashMap<(String, String), String> = HashMap::new();
        let mut rec_index: HashMap<usize, usize> = HashMap::new();

        for &i in &order {
            let rec = &file.records[i];
            if rec.kind == SETTING {
                if !is_setting_key(&rec.id) {
                    continue;
                }
                rec_index.insert(i, plan.records.len());
                plan.records.push(PlannedRecord {
                    kind: SETTING.into(),
                    file_id: rec.id.clone(),
                    label: rec.id.clone(),
                    target: RecordTarget::Existing(rec.id.clone()),
                    candidates: vec![],
                    similar: false,
                });
                continue;
            }
            let Some(spec) = spec(&rec.kind) else { continue };
            if rec.kind == "customer" && file.kind != SetupKind::Setup {
                continue;
            }
            // A Changes record holds only what changed: its name may be in `base`.
            let mut named = rec.base.clone().unwrap_or_default();
            named.extend(rec.fields.clone());
            let label = record_label(&rec.kind, &rec.id, &named);
            let mut planned = PlannedRecord {
                kind: rec.kind.clone(),
                file_id: rec.id.clone(),
                label,
                target: RecordTarget::New,
                candidates: vec![],
                similar: false,
            };
            let all = &here_all[spec.kind];
            let by_id = all.contains_key(&rec.id) && !claimed.contains(&(rec.kind.clone(), rec.id.clone()));
            if by_id {
                planned.target = RecordTarget::Existing(rec.id.clone());
                // Shown by its name here (a Changes record may not carry it).
                planned.label = record_label(spec.kind, &rec.id, &all[&rec.id]);
            } else if rec.base.is_some() || rec.removed {
                // Changed or removed by the helper, gone from this shop since.
                planned.target = RecordTarget::Gone;
            } else {
                let keys = record_keys(spec, &rec.fields);
                let named = &here_named[spec.kind];
                let fits: Vec<&(String, Row)> = named
                    .iter()
                    .filter(|(id, row)| {
                        !claimed.contains(&(rec.kind.clone(), id.clone()))
                            && record_keys(spec, row).iter().any(|k| keys.contains(k))
                    })
                    .collect();
                let choice = choices.get(&rec.id);
                match (choice, fits.len()) {
                    (Some(RecordChoice::New), _) => planned.target = RecordTarget::New,
                    (Some(RecordChoice::Same(id)), _) if all.contains_key(id) => {
                        planned.target = RecordTarget::Existing(id.clone())
                    }
                    (_, 1) => planned.target = RecordTarget::Existing(fits[0].0.clone()),
                    (_, 0) => {
                        // Only similar names are asked about, never matched.
                        let main = keys.first().cloned().unwrap_or_default();
                        let near: Vec<(String, String)> = named
                            .iter()
                            .filter(|(id, row)| {
                                !claimed.contains(&(rec.kind.clone(), id.clone()))
                                    && !main.is_empty()
                                    && record_keys(spec, row).iter().any(|k| similar(&main, k))
                            })
                            .map(|(id, row)| (id.clone(), record_label(spec.kind, id, row)))
                            .collect();
                        if near.is_empty() || spec.kind == "customer" {
                            planned.target = RecordTarget::New;
                        } else {
                            planned.target = RecordTarget::Undecided;
                            planned.similar = true;
                            planned.candidates = near;
                        }
                    }
                    (_, _) => {
                        planned.target = RecordTarget::Undecided;
                        planned.candidates = fits
                            .iter()
                            .map(|(id, row)| (id.clone(), record_label(spec.kind, id, row)))
                            .collect();
                    }
                }
            }
            if let RecordTarget::Existing(id) = &planned.target {
                claimed.insert((rec.kind.clone(), id.clone()));
                map.insert((rec.kind.clone(), rec.id.clone()), id.clone());
            } else if planned.target == RecordTarget::New {
                map.insert((rec.kind.clone(), rec.id.clone()), rec.id.clone());
            }
            if planned.target == RecordTarget::Gone {
                plan.gone += 1;
            }
            rec_index.insert(i, plan.records.len());
            plan.records.push(planned);
        }

        // Pass 2: the changes.
        for &i in &order {
            let Some(&r) = rec_index.get(&i) else { continue };
            let rec = &file.records[i];
            let planned = plan.records[r].clone();
            let key = |what: &str| format!("{}/{}/{}", rec.kind, rec.id, what);
            match &planned.target {
                RecordTarget::Gone => continue,
                RecordTarget::Undecided => {
                    plan.changes.push(SetupChange {
                        key: key("?"),
                        kind: rec.kind.clone(),
                        record: r,
                        action: ChangeAction::Choose,
                        sensitive: false,
                        conflict: false,
                        ticked: false,
                    });
                    continue;
                }
                RecordTarget::New => {
                    if rec.removed || rec.kind == SETTING {
                        continue;
                    }
                    let sensitive = self.add_is_sensitive(&rec.kind, &rec.fields);
                    plan.changes.push(SetupChange {
                        key: key("+"),
                        kind: rec.kind.clone(),
                        record: r,
                        action: ChangeAction::Add,
                        sensitive,
                        conflict: false,
                        ticked: !sensitive,
                    });
                    continue;
                }
                RecordTarget::Existing(here_id) => {
                    if rec.removed {
                        plan.changes.push(SetupChange {
                            key: key("-"),
                            kind: rec.kind.clone(),
                            record: r,
                            action: ChangeAction::Remove,
                            sensitive: false,
                            conflict: false,
                            ticked: false,
                        });
                        continue;
                    }
                    if rec.kind == "customer" {
                        // A phone already here keeps its customer as is.
                        continue;
                    }
                    let current: Row = if rec.kind == SETTING {
                        settings_here.get(here_id).cloned().unwrap_or_default()
                    } else {
                        here_all[spec(&rec.kind).map(|s| s.kind).unwrap_or("")]
                            .get(here_id)
                            .cloned()
                            .unwrap_or_default()
                    };
                    let refs: &[(&str, &str)] = spec(&rec.kind).map(|s| s.refs).unwrap_or(&[]);
                    for (field, value) in &rec.fields {
                        let allowed = rec.kind == SETTING && field == "value"
                            || spec(&rec.kind).is_some_and(|s| s.fields.contains(&field.as_str()))
                            || rec.kind == "dish" && (field == DISH_RECIPE || field == DISH_TRACK);
                        if !allowed {
                            continue;
                        }
                        // References and recipes in this shop's ids.
                        let Some(new) = map_value(&rec.kind, field, value, refs, &map) else {
                            continue;
                        };
                        let base = rec
                            .base
                            .as_ref()
                            .and_then(|b| b.get(field))
                            .and_then(|b| map_value(&rec.kind, field, b, refs, &map));
                        let old = current.get(field).cloned().unwrap_or(Value::Null);
                        if same(&old, &new) {
                            continue;
                        }
                        // Tracking stock is turned on, never off (that would
                        // lose the count).
                        if field == DISH_TRACK && !new.as_bool().unwrap_or(false) {
                            continue;
                        }
                        let mut conflict = false;
                        match (&rec.base, &base) {
                            (Some(_), Some(b)) => {
                                if same(b, &new) {
                                    continue; // the helper did not change it
                                }
                                if !same(b, &old) {
                                    conflict = true; // both changed it
                                }
                            }
                            (Some(_), None) => {}
                            (None, _) => {
                                if file.kind == SetupKind::Setup && is_blank(field, &new) && !fresh {
                                    continue; // a scratch file never clears what is here
                                }
                            }
                        }
                        let sensitive = if rec.kind == SETTING {
                            SETTING_SENSITIVE.contains(&rec.id.as_str())
                        } else {
                            self.field_is_sensitive(&rec.kind, field, &old, &new, &current)
                        };
                        let ask = rec.kind == "conversion" && field == "factor_milli";
                        plan.changes.push(SetupChange {
                            key: key(field),
                            kind: rec.kind.clone(),
                            record: r,
                            action: ChangeAction::Field { field: field.clone(), old, new, base },
                            sensitive,
                            conflict,
                            ticked: !conflict && !sensitive && !ask,
                        });
                    }
                }
            }
        }

        // A brand-new shop: its starter rows that the file does not have go,
        // for the kinds the file brings.
        if fresh {
            let brought: HashSet<&str> = file.records.iter().map(|r| r.kind.as_str()).collect();
            for spec in SPECS.iter().filter(|s| brought.contains(s.kind) && s.kind != "customer") {
                for (id, row) in &here_named[spec.kind] {
                    if claimed.contains(&(spec.kind.to_string(), id.clone())) {
                        continue;
                    }
                    plan.records.push(PlannedRecord {
                        kind: spec.kind.into(),
                        file_id: format!("here:{id}"),
                        label: record_label(spec.kind, id, row),
                        target: RecordTarget::Existing(id.clone()),
                        candidates: vec![],
                        similar: false,
                    });
                    plan.changes.push(SetupChange {
                        key: format!("{}/here:{id}/-", spec.kind),
                        kind: spec.kind.into(),
                        record: plan.records.len() - 1,
                        action: ChangeAction::Remove,
                        sensitive: false,
                        conflict: false,
                        ticked: true,
                    });
                }
            }
        }
        Ok(plan)
    }

    fn add_is_sensitive(&self, kind: &str, fields: &BTreeMap<String, Value>) -> bool {
        match kind {
            "staff" => handles_money(&staff_of(&text_of(fields, "role"), &text_of(fields, "features_json"))),
            "offer" => fields.get("active").map(int_of).unwrap_or(1) != 0,
            _ => false,
        }
    }

    fn field_is_sensitive(&self, kind: &str, field: &str, old: &Value, new: &Value, current: &Row) -> bool {
        match (kind, field) {
            (SETTING, _) => false,
            ("tax_rate", "bps") => true,
            ("offer", "active") => int_of(new) != 0,
            ("offer", "reward_json" | "trigger_json") => true,
            ("dish", "price_paise") => {
                let (o, n) = (int_of(old), int_of(new));
                o > 0 && n < o && (o - n) * 100 > o * PRICE_DROP_PERCENT
            }
            ("staff", "role" | "features_json") => {
                let role_old = text_of(current, "role");
                let feat_old = text_of(current, "features_json");
                let (role_new, feat_new) = if field == "role" {
                    (new.as_str().unwrap_or("").to_string(), feat_old.clone())
                } else {
                    (role_old.clone(), new.as_str().unwrap_or("").to_string())
                };
                let before = powers(&staff_of(&role_old, &feat_old));
                let after = powers(&staff_of(&role_new, &feat_new));
                after.iter().zip(before.iter()).any(|(a, b)| a > b)
            }
            _ => false,
        }
    }

    fn has_trading(&self) -> Result<bool, String> {
        let n: i64 = self
            .conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM sales) + (SELECT COUNT(*) FROM running_orders)",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(n > 0)
    }

    fn open_order_count(&self) -> Result<usize, String> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM running_orders WHERE closed_at = ''", [], |r| r.get(0))
            .unwrap_or(0);
        Ok(n.max(0) as usize)
    }

    // -------------------------------------------------------------- applying

    /// Apply the ticked changes of `plan` (made from `file`), all or nothing.
    /// `sensitive_yes` is the owner's separate yes for the sensitive ones
    /// among them. Returns the import's id (for undo) and how many changes.
    pub fn apply_setup(
        &self,
        file: &SetupFile,
        plan: &SetupPlan,
        ticked: &HashSet<String>,
        sensitive_yes: bool,
        actor: &StaffMember,
    ) -> Result<(String, usize), String> {
        self.assert_server_writer("Load a setup file")?;
        self.ensure_setup_schema()?;
        let chosen: Vec<&SetupChange> = plan
            .changes
            .iter()
            .filter(|c| ticked.contains(&c.key) && c.action != ChangeAction::Choose)
            .collect();
        if chosen.iter().any(|c| c.sensitive) && !sensitive_yes {
            return Err(ERR_NEEDS_YES.into());
        }
        let tax_rate_change = chosen
            .iter()
            .any(|c| c.kind == "tax_rate" && matches!(&c.action, ChangeAction::Field { field, .. } if field == "bps"));
        if tax_rate_change && self.open_order_count()? > 0 {
            return Err(ERR_OPEN_ORDERS.into());
        }
        if plan.fresh && self.has_trading()? {
            return Err(ERR_NOT_FRESH.into());
        }
        let records: HashMap<(String, String), &SetupRecord> = file
            .records
            .iter()
            .map(|r| ((r.kind.clone(), r.id.clone()), r))
            .collect();
        let branch = self.active_branch_id()?;
        // File ids → ids here: matched records, and new ones being added.
        let mut map: HashMap<(String, String), String> = HashMap::new();
        for c in &chosen {
            let pr = &plan.records[c.record];
            match (&pr.target, &c.action) {
                (RecordTarget::Existing(id), _) => {
                    map.insert((pr.kind.clone(), pr.file_id.clone()), id.clone());
                }
                (RecordTarget::New, ChangeAction::Add) => {
                    map.insert((pr.kind.clone(), pr.file_id.clone()), pr.file_id.clone());
                }
                _ => {}
            }
        }
        for pr in &plan.records {
            if let RecordTarget::Existing(id) = &pr.target {
                map.entry((pr.kind.clone(), pr.file_id.clone())).or_insert_with(|| id.clone());
            }
        }
        let mut written: Vec<Written> = Vec::new();
        let mut dishes_touched: Vec<String> = Vec::new();
        let mut recipes_touched: Vec<String> = Vec::new();
        let import_id = new_id();
        let now = chrono::Utc::now().to_rfc3339();
        // Print layouts go to the printers file once the books have committed.
        let mut formats_out: Vec<(String, String)> = Vec::new();

        let result = self.in_transaction(|| {
            // A new shop's starter rows go first (their names are free then),
            // what others point at last.
            let mut starters: Vec<&&SetupChange> = chosen
                .iter()
                .filter(|c| c.action == ChangeAction::Remove && plan.records[c.record].file_id.starts_with("here:"))
                .collect();
            starters.sort_by_key(|c| std::cmp::Reverse(kind_rank(&c.kind)));
            for c in starters {
                let pr = &plan.records[c.record];
                let RecordTarget::Existing(here) = &pr.target else { continue };
                let spec = spec(&pr.kind).ok_or(MSG_UNKNOWN_KIND)?;
                if let Some(w) = self.remove_setup_row(spec, here)? {
                    written.push(w);
                }
            }
            // Then adds (kinds in order), fields, recipes, and removals.
            let mut adds: Vec<&&SetupChange> = chosen.iter().filter(|c| c.action == ChangeAction::Add).collect();
            adds.sort_by_key(|c| kind_rank(&c.kind));
            for c in adds {
                let pr = &plan.records[c.record];
                let Some(rec) = records.get(&(pr.kind.clone(), pr.file_id.clone())) else { continue };
                let spec = spec(&pr.kind).ok_or(MSG_UNKNOWN_KIND)?;
                let id = self.add_setup_row(spec, file, rec, &map, &branch)?;
                if spec.kind == "dish" {
                    dishes_touched.push(id.clone());
                    if rec.fields.contains_key(DISH_RECIPE) {
                        recipes_touched.push(id.clone());
                    }
                }
                written.push(Written {
                    kind: spec.kind.into(),
                    table: spec.table.into(),
                    id,
                    field: "+".into(),
                    old: Value::Null,
                    new: Value::Null,
                });
            }
            for c in chosen.iter() {
                let ChangeAction::Field { field, new, .. } = &c.action else { continue };
                let pr = &plan.records[c.record];
                let RecordTarget::Existing(here) = &pr.target else { continue };
                let Some(rec) = records.get(&(pr.kind.clone(), pr.file_id.clone())) else { continue };
                // Re-map now that the new records of this import have ids.
                let refs = spec(&pr.kind).map(|s| s.refs).unwrap_or(&[]);
                let raw = rec.fields.get(field).cloned().unwrap_or_else(|| new.clone());
                let Some(value) = map_value(&pr.kind, field, &raw, refs, &map) else { continue };
                if pr.kind == SETTING {
                    if print_format_id(here).is_some() {
                        let old = self.print_format_value(here);
                        let stored = Value::from(text_value(&value));
                        formats_out.push((here.clone(), text_value(&value)));
                        written.push(Written {
                            kind: SETTING.into(),
                            table: "printers".into(),
                            id: here.clone(),
                            field: "value".into(),
                            old,
                            new: stored,
                        });
                        continue;
                    }
                    let old = self.meta_get(here)?.map(Value::from).unwrap_or(Value::from(""));
                    let stored = if SETTING_PHOTOS.contains(&here.as_str()) {
                        Value::from(self.write_setup_photo(file, PhotoDir::Brand, here, value.as_str().unwrap_or(""))?)
                    } else {
                        Value::from(text_value(&value))
                    };
                    self.meta_set(here, stored.as_str().unwrap_or(""))?;
                    written.push(Written {
                        kind: SETTING.into(),
                        table: "meta".into(),
                        id: here.clone(),
                        field: "value".into(),
                        old,
                        new: stored,
                    });
                    continue;
                }
                let spec = spec(&pr.kind).ok_or(MSG_UNKNOWN_KIND)?;
                if spec.kind == "dish" && field == DISH_RECIPE {
                    let old = self.recipe_value(here)?;
                    self.write_recipe(here, &value)?;
                    recipes_touched.push(here.clone());
                    written.push(Written {
                        kind: "dish".into(),
                        table: "recipe_lines".into(),
                        id: here.clone(),
                        field: DISH_RECIPE.into(),
                        old,
                        new: value,
                    });
                    continue;
                }
                if spec.kind == "dish" && field == DISH_TRACK {
                    let n = self
                        .conn
                        .execute("UPDATE products SET stock_qty = 0 WHERE id = ?1 AND stock_qty < 0", params![here])
                        .map_err(|e| e.to_string())?;
                    if n > 0 {
                        dishes_touched.push(here.clone());
                        written.push(Written {
                            kind: "dish".into(),
                            table: "products".into(),
                            id: here.clone(),
                            field: "stock_qty".into(),
                            old: Value::from(-1),
                            new: Value::from(0),
                        });
                    }
                    continue;
                }
                let old: Value = self
                    .conn
                    .query_row(
                        &format!("SELECT \"{field}\" FROM {} WHERE id = ?1", spec.table),
                        params![here],
                        |r| Ok(sql_to_value(r.get_ref(0)?)),
                    )
                    .map_err(|e| e.to_string())?;
                let stored = if spec.photos.contains(&field.as_str()) {
                    Value::from(self.write_setup_photo(file, PhotoDir::Items, here, value.as_str().unwrap_or(""))?)
                } else if spec.kind == "staff" && field == "features_json" {
                    Value::from(text_value(&value))
                } else {
                    value
                };
                self.conn
                    .execute(
                        &format!("UPDATE {} SET \"{field}\" = ?1 WHERE id = ?2", spec.table),
                        params![value_to_sql(&stored), here],
                    )
                    .map_err(|e| e.to_string())?;
                if spec.kind == "dish" {
                    dishes_touched.push(here.clone());
                }
                written.push(Written {
                    kind: spec.kind.into(),
                    table: spec.table.into(),
                    id: here.clone(),
                    field: field.clone(),
                    old,
                    new: stored,
                });
            }
            for c in chosen
                .iter()
                .filter(|c| c.action == ChangeAction::Remove && !plan.records[c.record].file_id.starts_with("here:"))
            {
                let pr = &plan.records[c.record];
                let RecordTarget::Existing(here) = &pr.target else { continue };
                let spec = spec(&pr.kind).ok_or(MSG_UNKNOWN_KIND)?;
                if let Some(w) = self.remove_setup_row(spec, here)? {
                    if spec.kind == "dish" {
                        dishes_touched.push(here.clone());
                    }
                    written.push(w);
                }
            }
            // The cloud's diary for dishes and recipes, once each.
            dishes_touched.sort();
            dishes_touched.dedup();
            for id in &dishes_touched {
                if let Some(p) = self.get_product(id)?
                    && let Ok(json) = serde_json::to_string(&p)
                {
                    self.enqueue_outbox("product.upsert", &json)?;
                }
            }
            recipes_touched.sort();
            recipes_touched.dedup();
            for id in &recipes_touched {
                self.queue_recipe(id, &branch)?;
            }
            let json = serde_json::to_string(&written).map_err(|e| e.to_string())?;
            self.conn
                .execute(
                    "INSERT INTO setup_imports(id, file_id, kind, at, actor, prepared_by, written_json)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        import_id,
                        file.file_id,
                        format!("{:?}", file.kind).to_lowercase(),
                        now,
                        actor.id,
                        file.prepared_by,
                        json
                    ],
                )
                .map_err(|e| e.to_string())?;
            Ok(written.len())
        });
        let n = result?;
        self.write_print_formats(&formats_out)?;
        let who = if file.prepared_by.trim().is_empty() { "-" } else { file.prepared_by.trim() };
        self.audit(actor, "setup.import", &format!("{} · {who} · {n}", file.file_id))?;
        Ok((import_id, n))
    }

    /// Insert a new record with the file's id (or a fresh one if taken).
    fn add_setup_row(
        &self,
        spec: &Spec,
        file: &SetupFile,
        rec: &SetupRecord,
        map: &HashMap<(String, String), String>,
        branch: &str,
    ) -> Result<String, String> {
        let taken: bool = self
            .conn
            .query_row(&format!("SELECT 1 FROM {} WHERE id = ?1", spec.table), params![rec.id], |_| Ok(()))
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        let id = if taken || rec.id.trim().is_empty() { new_id() } else { rec.id.clone() };
        let mut cols: Vec<String> = vec!["id".into()];
        let mut vals: Vec<rusqlite::types::Value> = vec![rusqlite::types::Value::Text(id.clone())];
        for f in spec.fields {
            let Some(raw) = rec.fields.get(*f) else { continue };
            let Some(mut v) = map_value(spec.kind, f, raw, spec.refs, map) else {
                // A reference to something not added: none.
                cols.push((*f).to_string());
                vals.push(rusqlite::types::Value::Text(String::new()));
                continue;
            };
            if spec.photos.contains(f) {
                v = Value::from(self.write_setup_photo(file, PhotoDir::Items, &id, v.as_str().unwrap_or(""))?);
            }
            if spec.kind == "staff" && *f == "features_json" {
                v = Value::from(text_value(&v));
            }
            cols.push((*f).to_string());
            vals.push(value_to_sql(&v));
        }
        if spec.branch {
            cols.push("branch_id".into());
            vals.push(rusqlite::types::Value::Text(if spec.kind == "dish" { String::new() } else { branch.to_string() }));
        }
        match spec.kind {
            "table" => {
                cols.push("status".into());
                vals.push(rusqlite::types::Value::Text("available".into()));
            }
            "customer" => {
                cols.push("created_at".into());
                // The shop's own clock, like a customer added on Parties.
                vals.push(rusqlite::types::Value::Text(chrono::Local::now().to_rfc3339()));
            }
            "staff" => {
                // No PIN: the Owner gives a first one in Team.
                cols.push("pin_hash".into());
                vals.push(rusqlite::types::Value::Text(String::new()));
            }
            "dish" => {
                let track = rec.fields.get(DISH_TRACK).and_then(Value::as_bool).unwrap_or(false);
                cols.push("stock_qty".into());
                vals.push(rusqlite::types::Value::Integer(if track { 0 } else { -1 }));
            }
            _ => {}
        }
        let sql = format!(
            "INSERT INTO {}({}) VALUES({})",
            spec.table,
            cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
            (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
        );
        self.conn.execute(&sql, params_from_iter(vals.iter())).map_err(|e| e.to_string())?;
        if spec.kind == "dish"
            && let Some(raw) = rec.fields.get(DISH_RECIPE)
            && let Some(v) = map_value("dish", DISH_RECIPE, raw, &[], map)
        {
            self.write_recipe(&id, &v)?;
        }
        Ok(id)
    }

    /// Archive, deactivate or (when nothing uses it) delete a record.
    fn remove_setup_row(&self, spec: &Spec, id: &str) -> Result<Option<Written>, String> {
        let w = |field: &str, old: Value, new: Value| Written {
            kind: spec.kind.into(),
            table: spec.table.into(),
            id: id.into(),
            field: field.into(),
            old,
            new,
        };
        let exec = |sql: &str| -> Result<usize, String> { self.conn.execute(sql, params![id]).map_err(|e| e.to_string()) };
        match spec.kind {
            "dish" => {
                exec("UPDATE products SET archived = 1 WHERE id = ?1")?;
                Ok(Some(w("archived", Value::from(0), Value::from(1))))
            }
            "staff" => {
                exec("UPDATE staff SET active = 0 WHERE id = ?1 AND role <> 'owner'")?;
                Ok(Some(w("active", Value::from(1), Value::from(0))))
            }
            "offer" => {
                exec("UPDATE schemes SET active = 0 WHERE id = ?1")?;
                Ok(Some(w("active", Value::from(1), Value::from(0))))
            }
            "customer" => Ok(None),
            _ => {
                let used: bool = match spec.kind {
                    "category" => self.exists("SELECT 1 FROM products WHERE category_id = ?1 AND archived = 0", id)?,
                    "station" => self.exists("SELECT 1 FROM products WHERE station_id = ?1 AND archived = 0", id)?,
                    "tax_rate" => self.exists("SELECT 1 FROM products WHERE tax_rate_id = ?1 AND archived = 0", id)?,
                    "table" => self.exists(
                        "SELECT 1 FROM tables_dining WHERE id = ?1 AND (status <> 'available' OR active_sale_id IS NOT NULL)",
                        id,
                    )?,
                    "area" => self.exists(
                        "SELECT 1 FROM tables_dining t JOIN floor_areas a ON a.name = t.area WHERE a.id = ?1",
                        id,
                    )?,
                    "unit" => self.exists(
                        "SELECT 1 FROM products p JOIN units u ON u.code = p.unit_label WHERE u.id = ?1",
                        id,
                    )?,
                    _ => false,
                };
                if used {
                    return Ok(None);
                }
                let row: Row = self
                    .setup_rows(spec, true, None)?
                    .into_iter()
                    .find(|(rid, _)| rid == id)
                    .map(|(_, r)| r)
                    .unwrap_or_default();
                // The row's photo keys as stored, to put it back on undo.
                let mut raw = row.clone();
                for p in spec.photos {
                    let key: String = self
                        .conn
                        .query_row(&format!("SELECT COALESCE(\"{p}\", '') FROM {} WHERE id = ?1", spec.table), params![id], |r| r.get(0))
                        .unwrap_or_default();
                    raw.insert((*p).to_string(), Value::from(key));
                }
                if spec.kind == "table" {
                    raw.insert("status".into(), Value::from("available"));
                }
                if spec.branch {
                    let b: String = self
                        .conn
                        .query_row(&format!("SELECT COALESCE(branch_id, '') FROM {} WHERE id = ?1", spec.table), params![id], |r| r.get(0))
                        .unwrap_or_default();
                    raw.insert("branch_id".into(), Value::from(b));
                }
                exec(&format!("DELETE FROM {} WHERE id = ?1", spec.table))?;
                Ok(Some(w("-", serde_json::to_value(&raw).unwrap_or(Value::Null), Value::Null)))
            }
        }
    }

    fn exists(&self, sql: &str, id: &str) -> Result<bool, String> {
        Ok(self
            .conn
            .query_row(sql, params![id], |_| Ok(()))
            .optional()
            .map_err(|e| e.to_string())?
            .is_some())
    }

    /// Write a photo of the file beside the shop's own under a name of its
    /// own (the old file stays, for undo). Returns the key to store.
    fn write_setup_photo(&self, file: &SetupFile, dir: PhotoDir, owner_id: &str, value: &str) -> Result<String, String> {
        if value.trim().is_empty() {
            return Ok(String::new());
        }
        let bytes = file.photo_bytes(value).ok_or(MSG_PHOTO_DAMAGED)?;
        let sha = value.trim_start_matches(PHOTO_PREFIX);
        let stem: String = owner_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(48)
            .collect();
        let name = format!("{stem}-{}.webp", &sha[..sha.len().min(12)]);
        let path = self.setup_photo_dir(dir)?.join(&name);
        if !path.is_file() {
            let tmp = path.with_extension("webp.part");
            std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        }
        Ok(format!("custom:{name}"))
    }

    fn write_recipe(&self, dish_id: &str, lines: &Value) -> Result<(), String> {
        let parsed: Vec<(String, i64)> = serde_json::from_str(&text_value(lines)).unwrap_or_default();
        self.conn
            .execute("DELETE FROM recipe_lines WHERE dish_id = ?1", params![dish_id])
            .map_err(|e| e.to_string())?;
        for (item, milli) in parsed {
            if milli <= 0 || item.is_empty() {
                continue;
            }
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO recipe_lines(dish_id, item_id, qty_milli) VALUES(?1, ?2, ?3)",
                    params![dish_id, item, milli],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn queue_recipe(&self, dish_id: &str, branch: &str) -> Result<(), String> {
        let lines: Vec<(String, i64)> = serde_json::from_str(&text_value(&self.recipe_value(dish_id)?)).unwrap_or_default();
        let payload = serde_json::json!({ "dish_id": dish_id, "lines": lines });
        super::sync_money::enqueue_outbox_on(&self.conn, branch, super::recipes::RECIPE_SET, &payload.to_string())?;
        Ok(())
    }

    // -------------------------------------------------------------- history and undo

    pub fn list_setup_imports(&self) -> Result<Vec<SetupImport>, String> {
        self.ensure_setup_schema()?;
        let mut stmt = self
            .conn
            .prepare("SELECT id, file_id, at, prepared_by, written_json, undone_at FROM setup_imports ORDER BY at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let json: String = r.get(4)?;
                let n = serde_json::from_str::<Vec<Value>>(&json).map(|v| v.len()).unwrap_or(0);
                Ok(SetupImport {
                    id: r.get(0)?,
                    file_id: r.get(1)?,
                    at: r.get(2)?,
                    prepared_by: r.get(3)?,
                    changes: n,
                    undone_at: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// Put back every field an import wrote, unless it was changed again
    /// since (those stay as they are and are listed). Sales made after the
    /// import are never touched: undo is field by field, not a restore.
    pub fn undo_setup_import(&self, import_id: &str, actor: &StaffMember) -> Result<UndoReport, String> {
        self.assert_server_writer("Undo a setup import")?;
        self.ensure_setup_schema()?;
        let (json, undone): (String, Option<String>) = self
            .conn
            .query_row(
                "SELECT written_json, undone_at FROM setup_imports WHERE id = ?1",
                params![import_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        if undone.is_some() {
            return Err(ERR_UNDONE.into());
        }
        let written: Vec<Written> = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let branch = self.active_branch_id()?;
        let mut report = UndoReport::default();
        let mut dishes: Vec<String> = Vec::new();
        let mut recipes: Vec<String> = Vec::new();
        self.in_transaction(|| {
            for w in written.iter().rev() {
                let changed_again = |now: &Value| !same(now, &w.new);
                match (w.table.as_str(), w.field.as_str()) {
                    ("printers", _) => {
                        if changed_again(&self.print_format_value(&w.id)) {
                            report.kept.push(w.id.clone());
                            continue;
                        }
                        self.write_print_formats(&[(w.id.clone(), w.old.as_str().unwrap_or("").to_string())])?;
                    }
                    ("meta", _) => {
                        let now = self.meta_get(&w.id)?.map(Value::from).unwrap_or(Value::from(""));
                        if changed_again(&now) {
                            report.kept.push(w.id.clone());
                            continue;
                        }
                        self.meta_set(&w.id, w.old.as_str().unwrap_or(""))?;
                    }
                    ("recipe_lines", _) => {
                        let now = self.recipe_value(&w.id)?;
                        if changed_again(&now) {
                            report.kept.push(format!("{} recipe", w.id));
                            continue;
                        }
                        self.write_recipe(&w.id, &w.old)?;
                        recipes.push(w.id.clone());
                    }
                    (table, "+") => {
                        // A record this import added.
                        match w.kind.as_str() {
                            "dish" => {
                                // Sold or not, a dish is archived: past bills point at it.
                                self.conn
                                    .execute("UPDATE products SET archived = 1 WHERE id = ?1", params![w.id])
                                    .map_err(|e| e.to_string())?;
                                dishes.push(w.id.clone());
                            }
                            "staff" => {
                                self.conn
                                    .execute("UPDATE staff SET active = 0 WHERE id = ?1", params![w.id])
                                    .map_err(|e| e.to_string())?;
                            }
                            "customer" => {
                                let used = self.exists("SELECT 1 FROM sales WHERE customer_id = ?1", &w.id)?
                                    || self.exists("SELECT 1 FROM credit_ledger WHERE customer_id = ?1", &w.id)?;
                                if used {
                                    report.kept.push(w.id.clone());
                                } else {
                                    self.conn
                                        .execute("DELETE FROM customers WHERE id = ?1", params![w.id])
                                        .map_err(|e| e.to_string())?;
                                }
                            }
                            _ => {
                                if let Some(spec) = spec(&w.kind)
                                    && self.remove_setup_row(spec, &w.id)?.is_none()
                                    && spec.kind != "customer"
                                {
                                    report.kept.push(w.id.clone());
                                    continue;
                                }
                                let _ = table;
                            }
                        }
                    }
                    (table, "-") => {
                        // A record this import deleted: back with its values.
                        let Value::Object(row) = &w.old else { continue };
                        let mut cols = vec!["id".to_string()];
                        let mut vals = vec![rusqlite::types::Value::Text(w.id.clone())];
                        for (k, v) in row {
                            if k == DISH_RECIPE || k == DISH_TRACK {
                                continue;
                            }
                            cols.push(k.clone());
                            vals.push(value_to_sql(v));
                        }
                        let sql = format!(
                            "INSERT OR IGNORE INTO {table}({}) VALUES({})",
                            cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", "),
                            (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
                        );
                        self.conn.execute(&sql, params_from_iter(vals.iter())).map_err(|e| e.to_string())?;
                    }
                    (table, field) => {
                        let now: Value = self
                            .conn
                            .query_row(&format!("SELECT \"{field}\" FROM {table} WHERE id = ?1"), params![w.id], |r| {
                                Ok(sql_to_value(r.get_ref(0)?))
                            })
                            .optional()
                            .map_err(|e| e.to_string())?
                            .unwrap_or(Value::Null);
                        if changed_again(&now) {
                            report.kept.push(format!("{} {field}", w.id));
                            continue;
                        }
                        self.conn
                            .execute(&format!("UPDATE {table} SET \"{field}\" = ?1 WHERE id = ?2"), params![value_to_sql(&w.old), w.id])
                            .map_err(|e| e.to_string())?;
                        if table == "products" {
                            dishes.push(w.id.clone());
                        }
                    }
                }
                report.restored += 1;
            }
            dishes.sort();
            dishes.dedup();
            for id in &dishes {
                if let Some(p) = self.get_product(id)?
                    && let Ok(json) = serde_json::to_string(&p)
                {
                    self.enqueue_outbox("product.upsert", &json)?;
                }
            }
            recipes.sort();
            recipes.dedup();
            for id in &recipes {
                self.queue_recipe(id, &branch)?;
            }
            self.conn
                .execute(
                    "UPDATE setup_imports SET undone_at = ?1 WHERE id = ?2",
                    params![chrono::Utc::now().to_rfc3339(), import_id],
                )
                .map_err(|e| e.to_string())?;
            Ok(())
        })?;
        self.audit(actor, "setup.undo", &format!("{import_id} · {}", report.restored))?;
        Ok(report)
    }

    // -------------------------------------------------------------- setup copies

    /// This device holds a setup copy (a shop's configuration sent out for
    /// help): no billing, no cloud, no extra tills.
    pub fn is_setup_copy(&self) -> bool {
        self.meta_get("setup_copy_of").ok().flatten().is_some_and(|s| !s.trim().is_empty())
    }

    /// The name of the shop this setup copy came from.
    pub fn setup_copy_shop_name(&self) -> Option<String> {
        self.is_setup_copy().then(|| self.meta_get("setup_copy_name").ok().flatten().unwrap_or_default())
    }

    fn setup_copy_base_path(&self) -> PathBuf {
        self.path.with_extension("setup-base")
    }

    /// Make these (just created, empty) books the setup copy of `file`: the
    /// file's configuration exactly, its ids kept, and the file kept beside
    /// the books as the base to compare with.
    pub fn open_setup_copy(&self, file: &SetupFile, actor: &StaffMember) -> Result<(), String> {
        if file.kind != SetupKind::Copy {
            return Err(ERR_NOT_COPY.into());
        }
        // A fresh shop, every record added with its own id: the copy's ids
        // are what the Changes file is matched by later.
        let choices: HashMap<String, RecordChoice> = file
            .records
            .iter()
            .filter(|r| r.kind != SETTING)
            .map(|r| (r.id.clone(), RecordChoice::New))
            .collect();
        let plan = self.plan_setup(file, &choices, true)?;
        let all: HashSet<String> = plan
            .changes
            .iter()
            .filter(|c| c.action != ChangeAction::Choose)
            .map(|c| c.key.clone())
            .collect();
        self.apply_setup(file, &plan, &all, true, actor)?;
        // Every setting as the shop has it (even ones equal to this device's defaults).
        for rec in file.records.iter().filter(|r| r.kind == SETTING && SETTING_KEYS.contains(&r.id.as_str())) {
            if SETTING_PHOTOS.contains(&rec.id.as_str()) {
                continue;
            }
            if let Some(v) = rec.fields.get("value") {
                self.meta_set(&rec.id, &text_value(v))?;
            }
        }
        let formats: Vec<(String, String)> = file
            .records
            .iter()
            .filter(|r| r.kind == SETTING && print_format_id(&r.id).is_some())
            .filter_map(|r| r.fields.get("value").map(|v| (r.id.clone(), text_value(v))))
            .collect();
        self.write_print_formats(&formats)?;
        std::fs::write(self.setup_copy_base_path(), file.to_bytes()?).map_err(|e| e.to_string())?;
        self.meta_set("setup_copy_of", &file.shop_id)?;
        self.meta_set("setup_copy_name", &file.shop_name)?;
        Ok(())
    }

    /// What was changed in this setup copy since it was opened, as a Changes
    /// file for the shop it came from.
    pub fn export_setup_changes(&self, prepared_by: &str) -> Result<SetupFile, String> {
        if !self.is_setup_copy() {
            return Err(ERR_NOT_COPY.into());
        }
        let base_bytes = std::fs::read(self.setup_copy_base_path()).map_err(|e| e.to_string())?;
        let base = SetupFile::from_bytes(&base_bytes).map_err(|e| e.message().to_string())?;
        let mut now = self.export_setup(SetupKind::Copy, prepared_by)?;
        let mut out = SetupFile::new(SetupKind::Changes, &base.shop_id, &base.shop_name, prepared_by);
        let base_of: HashMap<(String, String), &SetupRecord> =
            base.records.iter().map(|r| ((r.kind.clone(), r.id.clone()), r)).collect();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let records = std::mem::take(&mut now.records);
        for rec in records {
            let k = (rec.kind.clone(), rec.id.clone());
            seen.insert(k.clone());
            match base_of.get(&k) {
                Some(b) => {
                    let mut fields = BTreeMap::new();
                    let mut was = BTreeMap::new();
                    for (f, v) in &rec.fields {
                        let old = b.fields.get(f).cloned().unwrap_or(Value::Null);
                        if !same(&old, v) {
                            fields.insert(f.clone(), v.clone());
                            was.insert(f.clone(), old);
                        }
                    }
                    if !fields.is_empty() {
                        copy_photos(&now, &mut out, &fields);
                        out.records.push(SetupRecord { kind: rec.kind, id: rec.id, fields, base: Some(was), removed: false });
                    }
                }
                None => {
                    copy_photos(&now, &mut out, &rec.fields);
                    out.records.push(SetupRecord { kind: rec.kind, id: rec.id, fields: rec.fields, base: None, removed: false });
                }
            }
        }
        for b in &base.records {
            if b.kind == SETTING || seen.contains(&(b.kind.clone(), b.id.clone())) {
                continue;
            }
            out.records.push(SetupRecord {
                kind: b.kind.clone(),
                id: b.id.clone(),
                fields: BTreeMap::new(),
                base: Some(b.fields.clone()),
                removed: true,
            });
        }
        Ok(out)
    }
}

/// Photos the given fields hold, from one file into another.
fn copy_photos(from: &SetupFile, to: &mut SetupFile, fields: &BTreeMap<String, Value>) {
    for v in fields.values() {
        if let Some(s) = v.as_str()
            && let Some(sha) = s.strip_prefix(PHOTO_PREFIX)
            && let Some(b) = from.photos.get(sha)
        {
            to.photos.insert(sha.to_string(), b.clone());
        }
    }
}

/// A value as the text a TEXT column holds.
fn text_value(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A file's value in this shop's ids: references and recipe items mapped,
/// staff's station list mapped. `None` when it names a record that is not
/// (yet) here.
fn map_value(
    kind: &str,
    field: &str,
    value: &Value,
    refs: &[(&str, &str)],
    map: &HashMap<(String, String), String>,
) -> Option<Value> {
    if let Some((_, to)) = refs.iter().find(|(f, _)| *f == field) {
        let id = value.as_str().unwrap_or("");
        if id.is_empty() {
            return Some(Value::from(""));
        }
        return map.get(&(to.to_string(), id.to_string())).map(|x| Value::from(x.clone()));
    }
    if kind == "dish" && field == DISH_RECIPE {
        let lines: Vec<(String, i64)> = serde_json::from_str(&text_value(value)).unwrap_or_default();
        let mut out: Vec<(String, i64)> = Vec::new();
        for (item, qty) in lines {
            let here = map.get(&("dish".to_string(), item.clone()))?;
            out.push((here.clone(), qty));
        }
        out.sort();
        return Some(Value::from(serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())));
    }
    if kind == "staff" && field == "features_json" {
        let text = text_value(value);
        let Ok(mut f) = serde_json::from_str::<Value>(&text) else {
            return Some(value.clone());
        };
        if let Some(list) = f.get_mut("kot_stations").and_then(Value::as_array_mut) {
            let mapped: Vec<Value> = list
                .iter()
                .filter_map(|s| s.as_str())
                .filter_map(|s| map.get(&("station".to_string(), s.to_string())).map(|x| Value::from(x.clone())))
                .collect();
            *list = mapped;
        }
        return Some(Value::from(f.to_string()));
    }
    Some(value.clone())
}

#[cfg(test)]
#[path = "store_setup_tests.rs"]
mod tests;

/// A print layout (Settings → Bill & KOT format, each printer's config) goes
/// in a setup file as the setting `print_format.<id>`: its look and send
/// path, never a real printer (owner, 2027-01-01: printers change, the
/// formats stay). They live in the shop's printers file, not in `meta`.
const PRINT_FORMAT_PREFIX: &str = "print_format.";

fn print_format_id(key: &str) -> Option<&str> {
    key.strip_prefix(PRINT_FORMAT_PREFIX).filter(|id| !id.trim().is_empty())
}

/// A setting a setup file may carry.
fn is_setting_key(key: &str) -> bool {
    SETTING_KEYS.contains(&key) || print_format_id(key).is_some()
}

impl Store {
    fn printers_here(&self) -> crate::print_share::DevicePrinters {
        crate::print_share::load_device_printers(&crate::print_share::printers_dir_for_books(self.db_path()))
    }

    /// `print_format.<id>` settings as this shop has them.
    fn print_format_rows(&self) -> Vec<(String, Value)> {
        self.printers_here()
            .formats
            .iter()
            .filter_map(|f| serde_json::to_string(f).ok().map(|j| (format!("{PRINT_FORMAT_PREFIX}{}", f.id), Value::from(j))))
            .collect()
    }

    /// The value of a `print_format.<id>` setting here ("" when missing).
    fn print_format_value(&self, key: &str) -> Value {
        let id = print_format_id(key).unwrap_or("");
        self.print_format_rows()
            .into_iter()
            .find(|(k, _)| print_format_id(k) == Some(id))
            .map(|(_, v)| v)
            .unwrap_or(Value::from(""))
    }

    /// Write print layouts (key, JSON) into this shop's printers file: same
    /// id replaced, a new one added, printers and routes kept. An empty
    /// value (undo of one this file added) removes it unless it is built in
    /// or a route uses it.
    fn write_print_formats(&self, items: &[(String, String)]) -> Result<(), String> {
        if items.is_empty() {
            return Ok(());
        }
        let base = crate::print_share::printers_dir_for_books(self.db_path());
        let mut printers = crate::print_share::load_device_printers(&base);
        for (key, json) in items {
            let Some(id) = print_format_id(key) else { continue };
            if json.trim().is_empty() {
                let used = printers.routes.bill_format == id || printers.routes.kot_format.values().any(|f| f == id);
                if !used && !crate::print_share::is_builtin_format(id) {
                    printers.formats.retain(|f| f.id != id);
                }
                continue;
            }
            let Ok(mut f) = serde_json::from_str::<crate::print_share::PrintFormat>(json) else { continue };
            f.id = id.to_string();
            match printers.formats.iter_mut().find(|x| x.id == f.id) {
                Some(slot) => *slot = f,
                None => printers.formats.push(f),
            }
        }
        crate::print_share::save_device_printers(&base, &printers)
    }
}
