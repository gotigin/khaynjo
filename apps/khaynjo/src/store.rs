//! Local SQLite persistence for Kumkaj (WAL, restart-safe sales).

use crate::domain::{
    format_qty_display, milli_to_whole_qty, new_id, normalize_birthday, normalize_party_roles,
    AttachmentEntity, AttachmentKind, AuditEvent, BooksOverview, Branch, BranchSnapshot, Category,
    CounterDeskSnapshot, CounterDraft, CreditLedgerEntry, Customer, DayTotals, DiningTable,
    EntryAttachment, EventTimes, KitchenStation, KotStatus, KotTicket, Money, MoneyLane,
    MoneyMoveKind, MoneyMovement, OpenBill, OpsReport, OrgConsolidatedReport, Cart,
    PartyAgingRow, PartyPositionRow, PayMethod,
    PeriodBooks, Product, Purchase, PurchaseLine, Sale, SaleDraft, SaleLine, SaleRevision,
    StaffFeatures, StaffMember, StaffRights, StaffRole, StockMovement, TableStatus, TaxRate, UnitConversion,
    UnitDef, VenueMode, STOCK_UNTRACKED,
};
use crate::media;
use crate::entity_template::{self, EntityTemplate};
use crate::fiscal::{self, CountryProfile, FiscalSettings, TaxPricing};
use crate::locale::{self, LanguageSource, LocaleSettings};
use chrono::{Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Store {
    conn: Connection,
    path: PathBuf,
    /// Last field: dropped after `conn` has closed. See [`SidecarSweep`].
    _sidecars: SidecarSweep,
}

/// When the books file is gone by the time the connection closes, removes
/// its `-wal` / `-shm` beside it. SQLite deletes both itself on a clean
/// close, but not when the file was removed while open (the journal has no
/// file left to go back into), and a `-wal` left at that path would be
/// read as the journal of the next books file made there. Tests remove
/// their books while the store is still open; until 2026-11-16 every run
/// left both files behind (~52,000 of them, 67 GB in `/tmp`).
struct SidecarSweep(PathBuf);

impl Drop for SidecarSweep {
    fn drop(&mut self) {
        let gone = matches!(fs::symlink_metadata(&self.0),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        if gone {
            for suffix in ["-wal", "-shm"] {
                let mut side = self.0.clone().into_os_string();
                side.push(suffix);
                let _ = fs::remove_file(side);
            }
        }
    }
}

/// Stable tokens for [`Store::pay_methods_csv`]. Unknown tokens are dropped.
fn parse_pay_methods_csv(csv: &str) -> Vec<String> {
    const KNOWN: &[&str] = &["cash", "upi", "card", "credit", "split"];
    let mut out = Vec::new();
    for part in csv.split(',') {
        let key = part.trim().to_ascii_lowercase();
        if key.is_empty() || !KNOWN.contains(&key.as_str()) {
            continue;
        }
        if !out.iter().any(|m| m == &key) {
            out.push(key);
        }
    }
    if out.is_empty() {
        out.extend(KNOWN.iter().map(|s| (*s).to_string()));
    }
    out
}

/// One unit of work on the books: lands whole or not at all. Outside a
/// transaction it is one (`BEGIN IMMEDIATE`: the write lock is taken up
/// front, so a check made inside it still holds when the write lands);
/// inside one already open on this connection — a device's LAN request
/// runs whole as one — it is a savepoint, so the inner work still rolls
/// back as a whole. Dropped without [`Tx::commit`] it rolls back.
///
/// A unit that opens the transaction first takes its turn at the books
/// ([`crate::write_turns`]): writers from every connection in the app go in
/// arrival order instead of racing in SQLite's busy wait.
pub(crate) struct Tx<'a> {
    conn: &'a Connection,
    nested: bool,
    open: bool,
    // Dropped after the commit or rollback in `Drop` — the next writer
    // starts only once this one is out.
    _turn: Option<crate::write_turns::Turn>,
}

impl<'a> Tx<'a> {
    fn begin(conn: &'a Connection) -> Result<Self, String> {
        let nested = !conn.is_autocommit();
        let turn = if nested {
            None
        } else {
            crate::write_turns::take(conn.path().unwrap_or_default(), crate::write_turns::MAX_TURN_WAIT)
        };
        conn.execute_batch(if nested { "SAVEPOINT kumkaj_unit" } else { "BEGIN IMMEDIATE" })
            .map_err(|e| e.to_string())?;
        Ok(Self { conn, nested, open: true, _turn: turn })
    }

    pub(crate) fn commit(mut self) -> rusqlite::Result<()> {
        self.conn
            .execute_batch(if self.nested { "RELEASE kumkaj_unit" } else { "COMMIT" })?;
        self.open = false;
        Ok(())
    }
}

impl Drop for Tx<'_> {
    fn drop(&mut self) {
        if self.open {
            let _ = self.conn.execute_batch(if self.nested {
                "ROLLBACK TO kumkaj_unit; RELEASE kumkaj_unit"
            } else {
                "ROLLBACK"
            });
        }
    }
}

impl std::ops::Deref for Tx<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
    }
}

/// Books this process already brought up to this build's schema. The LAN
/// server opens the books for every request, and migrating each time took
/// the write lock (even a no-op `UPDATE` does), so every device's read
/// queued behind any write in progress — and failed after the busy wait.
fn migrated_paths() -> &'static crate::locks::Mutex<std::collections::HashSet<PathBuf>> {
    static PATHS: std::sync::OnceLock<crate::locks::Mutex<std::collections::HashSet<PathBuf>>> =
        std::sync::OnceLock::new();
    PATHS.get_or_init(Default::default)
}

/// Published Khaynjo books schema (`meta.schema_version` and `PRAGMA user_version`).
///
/// **Publishing contract:** bump only with a `migrate_N_to_N+1` step, a
/// pre-migrate snapshot, and tests. Never reuse a number, never open a
/// newer schema by "pinning down", never delete a client's books to
/// "fix" an upgrade. See `apps/khaynjo/docs/DATA_COMPAT.md`.
/// Why a message waiting in a restored backup was not sent.
pub const RESTORED_NOT_SENT: &str = "Not sent: the books were restored from a backup";
pub const SCHEMA_VERSION: i64 = 2;

#[path = "store_running.rs"]
mod running;
#[path = "store_service.rs"]
mod service;
#[path = "store_recipes.rs"]
mod recipes;
#[path = "store_stock_sync.rs"]
mod stock_sync;
#[path = "store_sync_money.rs"]
mod sync_money;
#[path = "store_rows.rs"]
mod rows;
#[path = "store_setup.rs"]
pub mod setup;
pub use rows::{ROW_DEL, ROW_PUT};
#[path = "store_photos.rs"]
mod photos;
#[path = "store_backup_files.rs"]
mod backup_files;
pub use backup_files::backup_has_files;
#[path = "store_cloud_clear.rs"]
mod cloud_clear;
pub use cloud_clear::{CloudClearPlan, CLOUD_OPENING};
pub use photos::{
    cloud_file_ok, cloud_photo_name as cloud_photo_name_ok, is_webp_or_avif, max_cloud_bytes, LocalPhoto, SentPhotos,
    MAX_CLOUD_PHOTO_BYTES,
};
#[path = "store_ops.rs"]
mod ops;
#[path = "store_whatsapp.rs"]
mod whatsapp;
#[path = "store_till_customer.rs"]
pub mod till_customer;
#[path = "store_sms.rs"]
mod sms;
#[path = "store_sms_bill.rs"]
pub mod sms_bill;
#[path = "store_counter_drafts.rs"]
mod store_counter_drafts;
pub use recipes::{milli_as_typed, recipe_as_typed, LowStock, RecipeLine, DEFAULT_REORDER_AT};
pub use service::{Reservation, ShiftClose};
pub use ops::{
    whatsapp_bill_url, CrmSegment, GiftVoucher, PurchaseOrder, PurchaseOrderLine,
    StockTransferFile, WaiterCall, WaitlistEntry,
};
use running::natural_key;
pub use running::CounterSeat;

/// Loyalty / wallet / voucher debit applied in the same unit of work as the
/// sale write (see [`Store::write_sale`]). Empty = no redeem.
#[derive(Clone, Debug, Default)]
pub struct SaleRedeem {
    pub loyalty_points: i64,
    pub wallet_paise: i64,
    pub voucher_code: String,
    pub voucher_paise: i64,
}

impl SaleRedeem {
    pub fn is_empty(&self) -> bool {
        self.loyalty_points <= 0 && self.wallet_paise <= 0 && self.voucher_paise <= 0
    }
}

/// Local side of cloud orientation — never treat empty as authority over cloud.
#[derive(Clone, Debug)]
pub struct LocalBooksFingerprint {
    pub books_id: String,
    pub device_id: String,
    pub sale_count: i64,
    pub product_count: i64,
    pub unsent_outbox: i64,
    pub has_data: bool,
}

/// Honest sync health for UI — never claim "up to date" while either side lags.
#[derive(Clone, Debug)]
pub struct SyncFreshness {
    pub books_id: String,
    pub device_id: String,
    pub unsent_outbox: i64,
    pub unapplied_inbox: i64,
    /// Changes the cloud set aside ([`OUTBOX_HELD`]): never backed up.
    pub held_outbox: i64,
    pub pull_cursor: i64,
    pub fully_caught_up: bool,
    /// Sync pull/apply paused (Backup policy 1 or silent duress).
    pub paused: bool,
}

/// One pulled cloud event to park in `sync_inbox` (idempotent on `event_id`).
#[derive(Clone, Copy, Debug)]
pub struct SyncInboxEvent<'a> {
    pub event_id: &'a str,
    pub seq: i64,
    pub books_id: &'a str,
    pub device_id: &'a str,
    pub branch_id: &'a str,
    pub event_type: &'a str,
    pub schema_ver: i32,
    pub hlc: &'a str,
    pub payload_json: &'a str,
    pub received_at: &'a str,
}

/// Owner Settings: what intentional Backup wipe does with cloud.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudWipePolicy {
    /// Keep cloud; pause until Restore / Start fresh.
    Pause,
    /// Keep cloud; next catch-up auto-pulls.
    AutoRestore,
    /// After typed confirm, delete this books_id diary on cloud too.
    DeleteCloud,
}

impl CloudWipePolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pause => "pause",
            Self::AutoRestore => "auto_restore",
            Self::DeleteCloud => "delete_cloud",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim() {
            "auto_restore" => Self::AutoRestore,
            "delete_cloud" => Self::DeleteCloud,
            _ => Self::Pause,
        }
    }
}

/// Pause reason while a "Delete cloud too" wipe waits for the cloud to
/// delete the shop's copy (`Store::finish_cloud_delete`).
pub const CLOUD_DELETE_PENDING: &str = "cloud_delete";

/// `sync_outbox.synced_at` of a change the cloud set aside (quarantined),
/// followed by when: `held:<rfc3339>`. Not pending (it is not pushed again,
/// so newer changes go on backing up), not backed up (no `server_at`, and
/// the till does not say "Caught up"). The change itself stays in the books.
pub const OUTBOX_HELD: &str = "held:";

/// Follow-up after an intentional trading wipe (never used by duress).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackupWipeFollowUp {
    PausedAskRestore,
    WillAutoRestore,
    NeedsCloudDestroy { books_id: String },
    /// The shop never had a cloud copy (never linked, nothing pulled):
    /// nothing to keep, restore or delete, so sync is not paused.
    NoCloudCopy,
}

/// One attachment row insert — photo or file — kept as a bundle so the
/// helper stays under clippy's argument budget without packing tricks.
struct AttachmentInsert<'a> {
    id: &'a str,
    entity: AttachmentEntity,
    entity_id: &'a str,
    times: &'a EventTimes,
    kind: AttachmentKind,
    label: &'a str,
    body: &'a str,
    stored_name: &'a str,
    mime: &'a str,
    bytes: i64,
    actor: &'a StaffMember,
}

/// Sale write inputs shared by finalize paths (tenders, redeem, plain pay).
struct SaleWrite<'a> {
    draft: &'a SaleDraft,
    pay: PayMethod,
    table_id: Option<&'a str>,
    customer_id: Option<&'a str>,
    actor: &'a StaffMember,
    parts: &'a [(PayMethod, i64)],
    redeem: &'a SaleRedeem,
}

/// Everything needed to create one staff member. Kept together so the hire
/// call stays readable instead of an eight-argument list.
pub struct StaffHire<'a> {
    pub name: &'a str,
    pub role: StaffRole,
    pub role_title: &'a str,
    pub pin: &'a str,
    pub login_id: &'a str,
    pub password: &'a str,
    pub features: StaffFeatures,
}

/// Books settings that are the **shop's**, not the device's. A Client
/// mirrors the Server's value for each on every sync
/// (`net::SyncSnapshot::shop_prefs`, live deltas too). Owner rule
/// (2026-11-14): Server and Client differ only in how they connect; what a
/// screen shows comes from the shop's settings and the person's role. A
/// Client that kept its own defaults showed GST wording, Tax invoice,
/// UPI/Card/Credit/Split and sidebar items the shop had turned off.
/// Device-only meta stays out: floor zoom/columns/view, Kitchen station
/// filter, language, lock choices, sync interval, Day book accordions.
pub const SHOP_PREF_KEYS: &[&str] = &[
    "show_tax_chrome",
    "show_tax_invoice",
    "pay_methods",
    "show_today_bar",
    "ui_nav_hidden",
    "ui_nav_order",
    "business_day_mode",
    "history_retention",
    "history_retention_hours",
    "allow_zero_sales",
    "kot_auto_print",
    "frequent_days",
    "frequent_limit",
    "currency",
    // Bills can go on WhatsApp (the shop device's number is connected), so a
    // counter device offers the Yes/No; the shop device sends.
    "whatsapp_bills",
    // Customers who said no to WhatsApp bills (ids, comma-separated), so a
    // counter device does not offer them the Yes/No either.
    "whatsapp_no_parties",
    // The shop's WhatsApp bill format, so a counter device's Settings
    // shows it (the shop device draws and sends the bill).
    "whatsapp_slip_format",
    // A gateway phone is paired with the shop device, so a counter device
    // offers the SMS tick; the shop device queues the SMS.
    "sms_bills",
    // The shop's bill SMS text, for a counter device's Settings.
    "sms_bill_text",
];

impl Store {
    /// Open the active local server DB.
    /// Prefer [`crate::local_servers`] when creating / switching servers.
    pub fn open_default() -> Result<Self, String> {
        crate::local_servers::open_default_server()
    }

    pub fn open_path(path: &Path) -> Result<Self, String> {
        let conn = Self::open_connection(path)?;
        Self::finish_open(path, conn)
    }

    /// Like [`Self::open_path`], but Cancel-friendly for DeviceSetup on Android.
    /// `register_interrupt` receives a handle the UI thread can fire so a long
    /// migrate/seed aborts instead of ignoring Cancel until open returns.
    pub fn open_path_cancellable(
        path: &Path,
        register_interrupt: impl FnOnce(rusqlite::InterruptHandle),
    ) -> Result<Self, String> {
        let conn = Self::open_connection(path)?;
        register_interrupt(conn.get_interrupt_handle());
        Self::finish_open(path, conn)
    }

    fn open_connection(path: &Path) -> Result<Connection, String> {
        let mut conn = Connection::open(path).map_err(|e| e.to_string())?;
        // Take the write lock when a transaction begins, so it waits out
        // another writer (busy_timeout) instead of failing midway in WAL.
        conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
        conn.execute_batch(
            // busy_timeout: the LAN server writes from its own connection
            // per request; a write that meets another waits instead of
            // failing with "database is locked".
            "PRAGMA journal_mode=WAL;
             PRAGMA busy_timeout=5000;
             PRAGMA synchronous=FULL;
             PRAGMA foreign_keys=ON;",
        )
        .map_err(|e| e.to_string())?;
        Ok(conn)
    }

    fn finish_open(path: &Path, conn: Connection) -> Result<Self, String> {
        let mut store = Self {
            conn,
            path: path.to_path_buf(),
            _sidecars: SidecarSweep(path.to_path_buf()),
        };
        let stamp: i64 = store
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap_or(0);
        if stamp != SCHEMA_VERSION || !migrated_paths().lock().unwrap().contains(path) {
            store.bring_up_to_date()?;
        }
        // Books just restored from a backup that carries the shop's files
        // (or restored by an older build that left them in): write them out.
        store.unpack_backup_files()?;
        Ok(store)
    }

    /// Schema and first-run data for this build, then remember the file is
    /// done (see [`migrated_paths`]).
    fn bring_up_to_date(&mut self) -> Result<(), String> {
        // meta must exist before we can read schema_version on a new file.
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            )
            .map_err(|e| e.to_string())?;

        let from = self.schema_version()?;
        if from > SCHEMA_VERSION {
            return Err(format!(
                "These books were written by a newer Khaynjo (schema {from}). \
                 Install that version to open them — this build only opens schema \
                 {SCHEMA_VERSION} and older. Your files were not changed."
            ));
        }
        if from > 0 {
            self.assert_books_intact()?;
        }
        if from > 0 && from < SCHEMA_VERSION {
            self.snapshot_before_migrate(from, SCHEMA_VERSION)?;
        }

        let mut v = from;
        if v < 1 {
            self.migrate()?;
            self.set_schema_version(1)?;
            v = 1;
        } else {
            // Same published version: idempotent ensure (indexes / v1 column
            // repairs for books made during pre-release). New features that
            // need columns go in migrate_N_to_N+1, not here.
            self.migrate()?;
        }
        while v < SCHEMA_VERSION {
            let next = v + 1;
            // One step per bump; each new schema adds its arm, e.g.
            // `1 => self.migrate_1_to_2(),`.
            let step: Result<(), String> = match v {
                1 => self.migrate_1_to_2(),
                other => Err(format!(
                    "Khaynjo build is missing migrate_{other}_to_{next} (SCHEMA_VERSION={SCHEMA_VERSION})"
                )),
            };
            step?;
            self.set_schema_version(next)?;
            v = next;
        }

        // Persist meta.schema_version when missing or stale (never runs for
        // from > SCHEMA_VERSION — those return above without writing).
        match self.meta_get("schema_version")? {
            Some(s) if s.trim() == SCHEMA_VERSION.to_string() => {}
            _ => self.set_schema_version(SCHEMA_VERSION)?,
        }

        self.ensure_seed_data()?;
        self.migrate_rajdhani_till_chrome_if_needed()?;
        // The rest of the shop travels as rows (`store_rows`).
        rows::install_triggers(&self.conn)?;
        photos::install(&self.conn)?;
        self.queue_all_rows_once()?;
        self.conn
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))
            .map_err(|e| e.to_string())?;
        migrated_paths().lock().unwrap().insert(self.path.clone());
        Ok(())
    }

    /// Books schema number on disk (`meta.schema_version`, else `PRAGMA user_version`).
    pub fn schema_version(&self) -> Result<i64, String> {
        if let Some(raw) = self.meta_get("schema_version")? {
            let t = raw.trim();
            if !t.is_empty() {
                return t.parse::<i64>().map_err(|_| {
                    format!("Books meta.schema_version is not a number: {raw:?}")
                });
            }
        }
        self.conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| e.to_string())
    }

    fn set_schema_version(&self, version: i64) -> Result<(), String> {
        self.meta_set("schema_version", &version.to_string())
    }

    /// Fail closed on a damaged SQLite file before any migrate/write.
    fn assert_books_intact(&self) -> Result<(), String> {
        let check: String = self
            .conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|e| format!("Could not check the books: {e}"))?;
        if check != "ok" {
            return Err(format!(
                "These books are damaged ({check}). Restore a backup from Settings → Backup \
                 (or copy a good .sqlite3 into the backups folder). The file was not upgraded."
            ));
        }
        Ok(())
    }

    /// Snapshot before a schema bump so a failed migrate never leaves the
    /// shop with only a half-upgraded file.
    fn snapshot_before_migrate(&self, from: i64, to: i64) -> Result<(), String> {
        let dir = self.auto_backup_dir();
        let stamp = Local::now().format("%Y%m%d-%H%M%S%3f");
        let dest = dir.join(format!("pre-migrate-v{from}-to-v{to}-{stamp}.sqlite3"));
        self.backup_to(&dest).map_err(|e| {
            format!(
                "Could not snapshot the books before upgrading schema v{from}→v{to}: {e}. \
                 Fix backup storage (disk space / permission), then open Khaynjo again."
            )
        })?;
        Ok(())
    }

    pub fn db_path(&self) -> &Path {
        &self.path
    }

    /// Start one unit of work (see [`Tx`]).
    pub(crate) fn begin(&self) -> Result<Tx<'_>, String> {
        Tx::begin(&self.conn)
    }

    /// Run `f` as one unit of work: all of its writes land together or none
    /// do, other connections never see half of them, and the disk is synced
    /// once instead of once per row. Nests (see [`Tx`]).
    pub fn in_transaction<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let tx = self.begin()?;
        let out = f()?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(out)
    }

    /// Cloud sync inbox: durable diary lines pulled from the hub before apply.
    fn migrate_1_to_2(&mut self) -> Result<(), String> {
        self.conn
            .execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS sync_inbox (
                    event_id TEXT PRIMARY KEY,
                    seq INTEGER NOT NULL DEFAULT 0,
                    books_id TEXT NOT NULL DEFAULT '',
                    device_id TEXT NOT NULL DEFAULT '',
                    branch_id TEXT NOT NULL DEFAULT '',
                    event_type TEXT NOT NULL,
                    schema_ver INTEGER NOT NULL DEFAULT 1,
                    hlc TEXT NOT NULL DEFAULT '',
                    payload_json TEXT NOT NULL DEFAULT '',
                    received_at TEXT NOT NULL DEFAULT '',
                    applied_at TEXT NOT NULL DEFAULT ''
                );
                CREATE INDEX IF NOT EXISTS idx_sync_inbox_pending
                    ON sync_inbox(applied_at, seq);
                "#,
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Ensure the published **schema 1** shape (CREATE IF NOT EXISTS + additive
    /// column repairs). New published features that need schema changes go in
    /// `migrate_N_to_N+1`, not as silent alters that skip a version bump.
    fn migrate(&mut self) -> Result<(), String> {
        self.conn
            .execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS products (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    price_paise INTEGER NOT NULL CHECK(price_paise >= 0),
                    available INTEGER NOT NULL DEFAULT 1,
                    archived INTEGER NOT NULL DEFAULT 0,
                    image_key TEXT,
                    stock_qty INTEGER NOT NULL DEFAULT -1,
                    category_id TEXT NOT NULL DEFAULT '',
                    station_id TEXT NOT NULL DEFAULT '',
                    tax_bps INTEGER NOT NULL DEFAULT 0,
                    modifiers_json TEXT NOT NULL DEFAULT '[]',
                    aliases_json TEXT NOT NULL DEFAULT '[]',
                    branch_id TEXT NOT NULL DEFAULT '',
                    tax_rate_id TEXT NOT NULL DEFAULT '',
                    unit_label TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS sales (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    total_paise INTEGER NOT NULL,
                    pay_method TEXT NOT NULL,
                    status TEXT NOT NULL,
                    table_id TEXT,
                    lines_total_paise INTEGER,
                    rounding_paise INTEGER NOT NULL DEFAULT 0,
                    customer_id TEXT,
                    created_by_id TEXT NOT NULL DEFAULT '',
                    created_by_name TEXT NOT NULL DEFAULT '',
                    branch_id TEXT NOT NULL DEFAULT '',
                    order_type TEXT NOT NULL DEFAULT 'counter',
                    tax_paise INTEGER NOT NULL DEFAULT 0,
                    tax_pricing TEXT NOT NULL DEFAULT 'inclusive',
                    tax_label TEXT NOT NULL DEFAULT 'Tax',
                    net_paise INTEGER NOT NULL DEFAULT 0,
                    service_paise INTEGER NOT NULL DEFAULT 0,
                    invoice_no TEXT NOT NULL DEFAULT '',
                    money_lane TEXT NOT NULL DEFAULT 'declared',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS sale_lines (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    sale_id TEXT NOT NULL,
                    product_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    unit_price_paise INTEGER NOT NULL,
                    qty INTEGER NOT NULL,
                    line_total_paise INTEGER NOT NULL,
                    note TEXT NOT NULL DEFAULT '',
                    qty_milli INTEGER NOT NULL DEFAULT 0,
                    unit_label TEXT NOT NULL DEFAULT '',
                    modifiers_json TEXT NOT NULL DEFAULT '[]'
                );
                CREATE TABLE IF NOT EXISTS sale_payments (
                    id TEXT PRIMARY KEY,
                    sale_id TEXT NOT NULL,
                    pay_method TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS expense_payments (
                    id TEXT PRIMARY KEY,
                    expense_id TEXT NOT NULL,
                    pay_method TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS sale_revisions (
                    id TEXT PRIMARY KEY,
                    sale_id TEXT NOT NULL,
                    revised_at TEXT NOT NULL,
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    reason TEXT NOT NULL,
                    previous_json TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS staff (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    role TEXT NOT NULL,
                    pin_hash TEXT NOT NULL,
                    active INTEGER NOT NULL DEFAULT 1,
                    role_title TEXT NOT NULL DEFAULT '',
                    features_json TEXT NOT NULL DEFAULT '',
                    login_id TEXT NOT NULL DEFAULT '',
                    password_hash TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS tables_dining (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    status TEXT NOT NULL,
                    active_sale_id TEXT,
                    branch_id TEXT NOT NULL DEFAULT '',
                    occupied_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS kot_tickets (
                    id TEXT PRIMARY KEY,
                    sale_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    status TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    branch_id TEXT NOT NULL DEFAULT '',
                    station_id TEXT NOT NULL DEFAULT '',
                    table_id TEXT NOT NULL DEFAULT '',
                    total_paise INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS audit_events (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    action TEXT NOT NULL,
                    detail TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS customers (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    phone TEXT NOT NULL DEFAULT '',
                    note TEXT NOT NULL DEFAULT '',
                    active INTEGER NOT NULL DEFAULT 1,
                    created_at TEXT NOT NULL,
                    branch_id TEXT NOT NULL DEFAULT '',
                    kind_label TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS credit_ledger (
                    id TEXT PRIMARY KEY,
                    customer_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL,
                    sale_id TEXT,
                    pay_method TEXT,
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    detail TEXT NOT NULL DEFAULT '',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS expenses (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL,
                    category TEXT NOT NULL DEFAULT 'misc',
                    note TEXT NOT NULL DEFAULT '',
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    branch_id TEXT NOT NULL DEFAULT '',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS branches (
                    id TEXT PRIMARY KEY,
                    org_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    code TEXT NOT NULL DEFAULT '',
                    active INTEGER NOT NULL DEFAULT 1,
                    is_this_device INTEGER NOT NULL DEFAULT 0,
                    last_snapshot_json TEXT NOT NULL DEFAULT '',
                    last_sync_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS categories (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    name TEXT NOT NULL,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    image_key TEXT NOT NULL DEFAULT '',
                    aliases_json TEXT NOT NULL DEFAULT '[]'
                );
                CREATE TABLE IF NOT EXISTS kitchen_stations (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    name TEXT NOT NULL,
                    sort_order INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS stock_movements (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    product_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    delta_qty INTEGER NOT NULL,
                    reason TEXT NOT NULL DEFAULT 'adjust',
                    note TEXT NOT NULL DEFAULT '',
                    actor_id TEXT NOT NULL DEFAULT '',
                    actor_name TEXT NOT NULL DEFAULT '',
                    ref_id TEXT NOT NULL DEFAULT '',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS purchases (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    supplier TEXT NOT NULL DEFAULT '',
                    total_paise INTEGER NOT NULL DEFAULT 0,
                    note TEXT NOT NULL DEFAULT '',
                    actor_id TEXT NOT NULL DEFAULT '',
                    actor_name TEXT NOT NULL DEFAULT '',
                    party_id TEXT NOT NULL DEFAULT '',
                    on_account INTEGER NOT NULL DEFAULT 0,
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS purchase_lines (
                    id TEXT PRIMARY KEY,
                    purchase_id TEXT NOT NULL,
                    product_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    qty INTEGER NOT NULL,
                    unit_cost_paise INTEGER NOT NULL DEFAULT 0,
                    qty_milli INTEGER NOT NULL DEFAULT 0,
                    unit_label TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS sync_outbox (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    event_type TEXT NOT NULL,
                    payload_json TEXT NOT NULL DEFAULT '',
                    synced_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS tax_rates (
                    id TEXT PRIMARY KEY,
                    branch_id TEXT NOT NULL DEFAULT '',
                    name TEXT NOT NULL,
                    code TEXT NOT NULL DEFAULT '',
                    bps INTEGER NOT NULL DEFAULT 0,
                    active INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE IF NOT EXISTS money_movements (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL,
                    note TEXT NOT NULL DEFAULT '',
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    branch_id TEXT NOT NULL DEFAULT '',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS payable_ledger (
                    id TEXT PRIMARY KEY,
                    party_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    amount_paise INTEGER NOT NULL,
                    purchase_id TEXT,
                    pay_method TEXT,
                    actor_id TEXT NOT NULL,
                    actor_name TEXT NOT NULL,
                    detail TEXT NOT NULL DEFAULT '',
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    server_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS units (
                    id TEXT PRIMARY KEY,
                    code TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    builtin INTEGER NOT NULL DEFAULT 0,
                    picker_enabled INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE IF NOT EXISTS unit_conversions (
                    id TEXT PRIMARY KEY,
                    from_code TEXT NOT NULL,
                    to_code TEXT NOT NULL,
                    factor_milli INTEGER NOT NULL,
                    UNIQUE(from_code, to_code)
                );
                CREATE INDEX IF NOT EXISTS idx_stock_movements_created
                    ON stock_movements(created_at);
                CREATE INDEX IF NOT EXISTS idx_sync_outbox_pending
                    ON sync_outbox(synced_at);
                CREATE INDEX IF NOT EXISTS idx_tax_rates_branch ON tax_rates(branch_id);
                CREATE INDEX IF NOT EXISTS idx_money_movements_day
                    ON money_movements(created_at);
                CREATE INDEX IF NOT EXISTS idx_payable_party ON payable_ledger(party_id);
                "#,
            )
            .map_err(|e| e.to_string())?;

        // LAN: phones paired to this Server (one token each, revocable), the
        // staff signed in on them, and the answer to every write a phone
        // sent (so a retry after a lost reply is answered, not done twice).
        // `lan_outbox` is the phone's side: writes waiting for the Server.
        self.conn
            .execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS lan_devices (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL DEFAULT '',
                    token_hash TEXT NOT NULL UNIQUE,
                    paired_at TEXT NOT NULL,
                    last_seen_at TEXT NOT NULL DEFAULT '',
                    revoked_at TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS lan_sessions (
                    token_hash TEXT PRIMARY KEY,
                    device_id TEXT NOT NULL,
                    staff_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    expires_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS lan_replies (
                    request_id TEXT PRIMARY KEY,
                    device_id TEXT NOT NULL,
                    status INTEGER NOT NULL,
                    body TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS counter_drafts (
                    id TEXT PRIMARY KEY,
                    status TEXT NOT NULL,
                    opened_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    opened_by TEXT NOT NULL,
                    title TEXT NOT NULL,
                    payload_json TEXT NOT NULL,
                    sale_id TEXT NOT NULL DEFAULT ''
                );
                CREATE INDEX IF NOT EXISTS idx_counter_drafts_status ON counter_drafts(status, updated_at);
                CREATE TABLE IF NOT EXISTS lan_outbox (
                    id TEXT PRIMARY KEY,
                    seq INTEGER NOT NULL,
                    path TEXT NOT NULL,
                    body TEXT NOT NULL,
                    label TEXT NOT NULL DEFAULT '',
                    table_id TEXT NOT NULL DEFAULT '',
                    staff_id TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    attempts INTEGER NOT NULL DEFAULT 0,
                    last_error TEXT NOT NULL DEFAULT ''
                );
                -- A waiting write the Server turned down when it finally
                -- arrived (the table was settled at the counter meanwhile,
                -- the dish ran out …). Kept, with the Server's words, until
                -- someone has seen it: money taken offline is never dropped
                -- silently.
                CREATE TABLE IF NOT EXISTS lan_refused (
                    id TEXT PRIMARY KEY,
                    path TEXT NOT NULL,
                    body TEXT NOT NULL,
                    label TEXT NOT NULL DEFAULT '',
                    error TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    refused_at TEXT NOT NULL
                );
                "#,
            )
            .map_err(|e| e.to_string())?;
        // schema_version is owned by bring_up_to_date / set_schema_version —
        // never pin a higher (newer-app) version back down to 1 here.
        // Additive column repairs for schema-1 books (no-op when CREATE has them).
        for stmt in [
            "ALTER TABLE sales ADD COLUMN extras_json TEXT NOT NULL DEFAULT '[]'",
            "ALTER TABLE customers ADD COLUMN credit_limit_paise INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE money_movements ADD COLUMN cleared_at TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE categories ADD COLUMN image_key TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE categories ADD COLUMN aliases_json TEXT NOT NULL DEFAULT '[]'",
            "ALTER TABLE tables_dining ADD COLUMN occupied_at TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE kot_tickets ADD COLUMN table_id TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE kot_tickets ADD COLUMN total_paise INTEGER NOT NULL DEFAULT 0",
            // Floor areas (Dine In, Parcel, AC …) and the running order a KOT fed.
            "ALTER TABLE tables_dining ADD COLUMN area TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE tables_dining ADD COLUMN paid_at TEXT NOT NULL DEFAULT ''",
            // Dish group label (Half and Full are items of their own) and
            // per-area prices on an item.
            "ALTER TABLE products ADD COLUMN group_name TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE products ADD COLUMN area_prices_json TEXT NOT NULL DEFAULT '[]'",
            // Dish / resold good / raw material (existing items are dishes).
            "ALTER TABLE products ADD COLUMN kind TEXT NOT NULL DEFAULT 'dish'",
            "ALTER TABLE kot_tickets ADD COLUMN order_id TEXT NOT NULL DEFAULT ''",
            // Kitchen calls tickets by number; a cancel slip is its own kind;
            // the KOT carries who sent it.
            "ALTER TABLE kot_tickets ADD COLUMN kot_no INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE kot_tickets ADD COLUMN kind TEXT NOT NULL DEFAULT 'kot'",
            "ALTER TABLE kot_tickets ADD COLUMN created_by TEXT NOT NULL DEFAULT ''",
            // Settle & Save: what the guest handed over, change returned, tip.
            "ALTER TABLE sales ADD COLUMN tendered_paise INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE sales ADD COLUMN change_paise INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE sales ADD COLUMN tip_paise INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE sales ADD COLUMN tip_method TEXT NOT NULL DEFAULT ''",
            // Bill discount taken off the lines, and why (reports, audit).
            "ALTER TABLE sales ADD COLUMN discount_paise INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE sales ADD COLUMN discount_reason TEXT NOT NULL DEFAULT ''",
            // Shop-narrowed unit pick-lists (disabled units still convert).
            "ALTER TABLE units ADD COLUMN picker_enabled INTEGER NOT NULL DEFAULT 1",
            // Menu timings / happy-hour (Mon=1…Sun=7 windows).
            "ALTER TABLE products ADD COLUMN schedule_json TEXT NOT NULL DEFAULT '[]'",
            // KDS target prep minutes (ageing colours).
            "ALTER TABLE kitchen_stations ADD COLUMN target_prep_mins INTEGER NOT NULL DEFAULT 15",
            // Size / topping choices frozen on the sale line (reports).
            "ALTER TABLE sale_lines ADD COLUMN modifiers_json TEXT NOT NULL DEFAULT '[]'",
            // Order Kitchen dropdown pick on pending lines ("" = no station).
            "ALTER TABLE running_lines ADD COLUMN station_id TEXT NOT NULL DEFAULT ''",
        ] {
            let _ = self.conn.execute(stmt, []);
        }
        // One-shot: open KOTs left on free tables (paid without kitchen Done)
        // stuck the next seating on "In kitchen". Close them.
        let _ = self.conn.execute(
            "UPDATE kot_tickets SET status = 'completed'
              WHERE status NOT IN ('completed', 'cancelled')
                AND table_id != ''
                AND table_id IN (
                    SELECT id FROM tables_dining WHERE status = 'available'
                )",
            [],
        );
        // Combos / BOGO / percent schemes (Local).
        let _ = self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS schemes (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                trigger_json TEXT NOT NULL DEFAULT '{}',
                reward_json TEXT NOT NULL DEFAULT '{}',
                active INTEGER NOT NULL DEFAULT 1
            );
            "#,
        );

        self.conn
            .execute_batch(
                r#"
                -- A table's open order between KOTs and payment
                -- (BUSINESS_BOOKS.md § Open orders are not books yet).
                -- Drawer handovers (BUSINESS_BOOKS.md § Shift and day-end cash).
                CREATE TABLE IF NOT EXISTS shift_closes (
                    id TEXT PRIMARY KEY,
                    started_at TEXT NOT NULL,
                    ended_at TEXT NOT NULL,
                    closed_by TEXT NOT NULL,
                    bills INTEGER NOT NULL,
                    cash_paise INTEGER NOT NULL,
                    upi_paise INTEGER NOT NULL,
                    card_paise INTEGER NOT NULL,
                    cash_tips_paise INTEGER NOT NULL,
                    cash_out_paise INTEGER NOT NULL,
                    float_paise INTEGER NOT NULL,
                    expected_paise INTEGER NOT NULL,
                    counted_paise INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS running_orders (
                    id TEXT PRIMARY KEY,
                    table_id TEXT NOT NULL,
                    status TEXT NOT NULL,
                    opened_at TEXT NOT NULL,
                    opened_by TEXT NOT NULL DEFAULT '',
                    printed_at TEXT NOT NULL DEFAULT '',
                    closed_at TEXT NOT NULL DEFAULT '',
                    sale_id TEXT NOT NULL DEFAULT '',
                    merged_into TEXT NOT NULL DEFAULT ''
                );
                CREATE INDEX IF NOT EXISTS idx_running_orders_table
                    ON running_orders(table_id, status);
                CREATE TABLE IF NOT EXISTS running_lines (
                    id TEXT PRIMARY KEY,
                    order_id TEXT NOT NULL,
                    kot_id TEXT NOT NULL DEFAULT '',
                    product_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    unit_price_paise INTEGER NOT NULL,
                    line_total_paise INTEGER NOT NULL DEFAULT -1,
                    qty_milli INTEGER NOT NULL,
                    unit_label TEXT NOT NULL DEFAULT '',
                    note TEXT NOT NULL DEFAULT '',
                    cancelled INTEGER NOT NULL DEFAULT 0,
                    complimentary INTEGER NOT NULL DEFAULT 0,
                    reason TEXT NOT NULL DEFAULT '',
                    prepared INTEGER NOT NULL DEFAULT 0,
                    changed_by TEXT NOT NULL DEFAULT '',
                    approved_by TEXT NOT NULL DEFAULT '',
                    created_at TEXT NOT NULL,
                    created_by TEXT NOT NULL DEFAULT '',
                    seq INTEGER NOT NULL DEFAULT 0,
                    seat_no INTEGER NOT NULL DEFAULT 0,
                    held INTEGER NOT NULL DEFAULT 0,
                    course_no INTEGER NOT NULL DEFAULT 0,
                    station_id TEXT NOT NULL DEFAULT ''
                );
                CREATE INDEX IF NOT EXISTS idx_running_lines_order
                    ON running_lines(order_id);
                -- Table bookings: who, how many, when; booked → seated / cancelled.
                CREATE TABLE IF NOT EXISTS reservations (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    phone TEXT NOT NULL DEFAULT '',
                    guests INTEGER NOT NULL DEFAULT 0,
                    at TEXT NOT NULL,
                    table_name TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'booked',
                    created_at TEXT NOT NULL,
                    created_by TEXT NOT NULL DEFAULT ''
                );
                -- Who took a delivery order out.
                CREATE TABLE IF NOT EXISTS sale_delivery (
                    sale_id TEXT PRIMARY KEY,
                    delivery_by TEXT NOT NULL
                );
                -- Companion tables made by splitting a bill (removed once paid).
                CREATE TABLE IF NOT EXISTS split_tables (
                    table_id TEXT PRIMARY KEY,
                    parent_id TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS notify_outbox (
                    id TEXT PRIMARY KEY,
                    created_at TEXT NOT NULL,
                    channel TEXT NOT NULL DEFAULT '',
                    to_addr TEXT NOT NULL DEFAULT '',
                    template_key TEXT NOT NULL DEFAULT '',
                    payload_json TEXT NOT NULL DEFAULT '{}',
                    status TEXT NOT NULL DEFAULT 'queued',
                    last_error TEXT NOT NULL DEFAULT ''
                );
                CREATE TABLE IF NOT EXISTS entry_attachments (
                    id TEXT PRIMARY KEY,
                    entity_kind TEXT NOT NULL,
                    entity_id TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    user_at TEXT NOT NULL DEFAULT '',
                    device_at TEXT NOT NULL DEFAULT '',
                    kind TEXT NOT NULL,
                    label TEXT NOT NULL DEFAULT '',
                    body TEXT NOT NULL DEFAULT '',
                    stored_name TEXT NOT NULL DEFAULT '',
                    mime TEXT NOT NULL DEFAULT '',
                    bytes INTEGER NOT NULL DEFAULT 0,
                    actor_id TEXT NOT NULL DEFAULT '',
                    actor_name TEXT NOT NULL DEFAULT ''
                );
                CREATE INDEX IF NOT EXISTS idx_attach_entity
                    ON entry_attachments(entity_kind, entity_id);
                "#,
            )
            .map_err(|e| e.to_string())?;
        self.conn.execute_batch(recipes::SCHEMA).map_err(|e| e.to_string())?;
        // Local/LAN ops tables + column adds on existing books (after CREATE).
        self.migrate_ops()?;
        // Old Waiter preset wrongly included Parties (credit). Strip it once.
        self.migrate_waiter_no_parties()?;
        // Lookups every sync and every screen makes. Without them a year of
        // bills made each device's sync scan every bill line and ledger row
        // (seconds per sync); `a_busy_years_books_still_sync_quickly` guards
        // this. Built once on existing books, then free.
        self.conn
            .execute_batch(
                r#"
                CREATE INDEX IF NOT EXISTS idx_sale_lines_sale ON sale_lines(sale_id);
                CREATE INDEX IF NOT EXISTS idx_sale_payments_sale ON sale_payments(sale_id);
                CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
                CREATE INDEX IF NOT EXISTS idx_sale_revisions_sale ON sale_revisions(sale_id);
                CREATE INDEX IF NOT EXISTS idx_credit_ledger_customer ON credit_ledger(customer_id);
                CREATE INDEX IF NOT EXISTS idx_credit_ledger_created ON credit_ledger(created_at);
                CREATE INDEX IF NOT EXISTS idx_credit_ledger_sale ON credit_ledger(sale_id);
                CREATE INDEX IF NOT EXISTS idx_kot_tickets_table ON kot_tickets(table_id, created_at);
                CREATE INDEX IF NOT EXISTS idx_kot_tickets_open ON kot_tickets(created_at)
                    WHERE status NOT IN ('completed', 'cancelled');
                CREATE INDEX IF NOT EXISTS idx_kot_tickets_sale ON kot_tickets(sale_id);
                CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at);
                CREATE INDEX IF NOT EXISTS idx_expense_payments_expense ON expense_payments(expense_id);
                CREATE INDEX IF NOT EXISTS idx_purchase_lines_purchase ON purchase_lines(purchase_id);
                CREATE INDEX IF NOT EXISTS idx_running_lines_created ON running_lines(created_at);
                -- `created_at LIKE '2026-10-25%'` (a day, a month) can only
                -- use a NOCASE index while LIKE is case-insensitive.
                CREATE INDEX IF NOT EXISTS idx_sales_day ON sales(created_at COLLATE NOCASE);
                CREATE INDEX IF NOT EXISTS idx_expenses_day ON expenses(created_at COLLATE NOCASE);
                CREATE INDEX IF NOT EXISTS idx_money_movements_like ON money_movements(created_at COLLATE NOCASE);
                CREATE INDEX IF NOT EXISTS idx_credit_ledger_day ON credit_ledger(created_at COLLATE NOCASE);
                CREATE INDEX IF NOT EXISTS idx_payable_ledger_day ON payable_ledger(created_at COLLATE NOCASE);
                "#,
            )
            .map_err(|e| e.to_string())?;

        for (key, value) in [
            ("venue_mode", "restaurant"),
            ("onboarding_complete", "0"),
            ("client_paired", "0"),
            ("next_invoice_seq", "1"),
            ("pin_reset_required", "0"),
            ("entity_template", "khaynjo_restaurant"),
            ("app", APP_MARK),
            // Keep Day book going past midnight until Record day close.
            ("business_day_mode", "until_day_close"),
        ] {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO meta(key, value) VALUES(?1, ?2)",
                    params![key, value],
                )
                .map_err(|e| e.to_string())?;
        }

        let org_id = match self.meta_get("org_id")?.filter(|s| !s.trim().is_empty()) {
            Some(id) => id,
            None => {
                let id = new_id();
                self.meta_set("org_id", &id)?;
                id
            }
        };
        // The business name is only ever what the owner typed: nothing is
        // written for them (a stored "My business" read as if they had saved
        // it, and showed in the header as their business).

        let branch_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM branches", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if branch_count == 0 {
            self.conn
                .execute(
                    "INSERT INTO branches(
                        id, org_id, name, code, active, is_this_device,
                        last_snapshot_json, last_sync_at
                     ) VALUES(?1, ?2, 'Main', 'MAIN', 1, 1, '', '')",
                    params![new_id(), org_id],
                )
                .map_err(|e| e.to_string())?;
        }
        let active = self.meta_get("active_branch_id")?.unwrap_or_default();
        let active_ok: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM branches WHERE id = ?1",
                params![active],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if active.trim().is_empty() || active_ok == 0 {
            let fallback: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM branches ORDER BY is_this_device DESC, name LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if let Some(id) = fallback {
                self.meta_set("active_branch_id", &id)?;
            }
        }
        let branch_id = self.meta_get("active_branch_id")?.unwrap_or_default();

        for table in [
            "products",
            "sales",
            "tables_dining",
            "kot_tickets",
            "expenses",
            "customers",
        ] {
            self.conn
                .execute(
                    &format!(
                        "UPDATE {table} SET branch_id = ?1
                         WHERE branch_id IS NULL OR branch_id = ''"
                    ),
                    params![branch_id],
                )
                .map_err(|e| e.to_string())?;
        }

        // Kitchen stations stay empty until the owner adds them — no Hot/Cold seed.

        let country = match self.meta_get("country_code")?.filter(|c| !c.trim().is_empty()) {
            Some(c) => c,
            None => {
                self.meta_set("country_code", fiscal::DEFAULT_COUNTRY)?;
                fiscal::DEFAULT_COUNTRY.to_string()
            }
        };
        let profile = fiscal::country_or_generic(&country);
        for (key, value) in [
            ("tax_pricing", profile.tax_pricing.as_str()),
            ("tax_label", profile.tax_name),
            ("business_tax_id", ""),
            ("business_id_label", profile.business_id_label),
            ("digital_pay_label", profile.digital_pay_label),
            ("credit_label", profile.credit_label),
            ("date_order", profile.date_order),
            ("decimal_sep", profile.decimal_sep),
            ("thousands_sep", profile.thousands_sep),
            ("service_charge_bps", "0"),
        ] {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO meta(key, value) VALUES(?1, ?2)",
                    params![key, value],
                )
                .map_err(|e| e.to_string())?;
        }

        let rate_count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM tax_rates WHERE branch_id = ?1",
                params![branch_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if rate_count == 0 {
            self.seed_tax_rates(&branch_id, profile)?;
        }

        self.seed_builtin_units()?;

        for table in [
            "sales",
            "credit_ledger",
            "payable_ledger",
            "purchases",
            "expenses",
            "money_movements",
            "stock_movements",
        ] {
            self.install_event_times_trigger(table)?;
        }
        Ok(())
    }

    /// Fill blank `user_at` / `device_at` from `created_at` on insert (safety net).
    fn install_event_times_trigger(&self, table: &str) -> Result<(), String> {
        self.conn
            .execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS trg_{table}_event_times
                 AFTER INSERT ON {table}
                 FOR EACH ROW WHEN NEW.user_at = ''
                 BEGIN
                   UPDATE {table} SET
                     user_at = NEW.created_at,
                     device_at = CASE WHEN NEW.device_at = '' THEN NEW.created_at ELSE NEW.device_at END
                   WHERE rowid = NEW.rowid;
                 END;"
            ))
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn seed_builtin_units(&self) -> Result<(), String> {
        let builtins: &[(&str, &str)] = &[
            ("pc", "Piece"),
            ("kg", "Kilogram"),
            ("g", "Gram"),
            ("t", "Tonne"),
            ("lb", "Pound"),
            ("oz", "Ounce"),
            ("l", "Litre"),
            ("ml", "Millilitre"),
            ("m", "Metre"),
            ("cm", "Centimetre"),
            ("mm", "Millimetre"),
            ("in", "Inch"),
            ("ft", "Foot"),
            ("dozen", "Dozen"),
        ];
        for (code, name) in builtins {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO units(id, code, name, builtin) VALUES(?1, ?2, ?3, 1)",
                    params![new_id(), code, name],
                )
                .map_err(|e| e.to_string())?;
        }
        // to_qty_milli = from_qty_milli * factor_milli / 1000
        let convs: &[(&str, &str, i64)] = &[
            ("kg", "g", 1_000_000),    // 1 kg = 1000 g
            ("g", "kg", 1),            // 1000 g → 1 kg (factor 0.001 → milli 1)
            ("l", "ml", 1_000_000),
            ("ml", "l", 1),
            ("m", "cm", 100_000),
            ("cm", "m", 10),
            ("mm", "cm", 100),
            ("cm", "mm", 10_000),
            ("in", "cm", 2_540),
            ("cm", "in", 394),
            ("ft", "cm", 30_480),
            ("cm", "ft", 33),
            ("ft", "in", 12_000),
            ("in", "ft", 83),
            ("t", "kg", 1_000_000),
            ("kg", "t", 1),
            ("lb", "kg", 454),
            ("kg", "lb", 2_205),
            ("oz", "kg", 28),
            ("kg", "oz", 35_274),
            ("lb", "oz", 16_000),
            ("oz", "lb", 63),
            ("dozen", "pc", 12_000),
        ];
        for (from, to, factor) in convs {
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO unit_conversions(id, from_code, to_code, factor_milli)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![new_id(), from, to, factor],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Upsert a country's rates onto a branch **by code**, so re-applying a
    /// pack refreshes the official rates without touching rates the seller
    /// added themselves.
    fn seed_tax_rates(&self, branch_id: &str, profile: &CountryProfile) -> Result<(), String> {
        for seed in profile.default_rates {
            let existing: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM tax_rates WHERE branch_id = ?1 AND code = ?2",
                    params![branch_id, seed.code],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            match existing {
                Some(id) => {
                    self.conn
                        .execute(
                            "UPDATE tax_rates SET name = ?1, bps = ?2, active = 1 WHERE id = ?3",
                            params![seed.name, seed.bps, id],
                        )
                        .map_err(|e| e.to_string())?;
                }
                None => {
                    self.conn
                        .execute(
                            "INSERT INTO tax_rates(id, branch_id, name, code, bps, active)
                             VALUES(?1, ?2, ?3, ?4, ?5, 1)",
                            params![new_id(), branch_id, seed.name, seed.code, seed.bps],
                        )
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(())
    }

    fn ensure_seed_data(&mut self) -> Result<(), String> {
        // Remove placeholder catalogue from earlier prototypes (Item A–E).
        self.conn
            .execute("DELETE FROM products WHERE id LIKE 'seed-item-%'", [])
            .map_err(|e| e.to_string())?;

        // Fresh DB: default UI language from the OS; user confirms on first launch.
        if self.meta_get("language")?.is_none() {
            let code = locale::detect_platform_language();
            self.meta_set("language", &code)?;
        }
        if self.meta_get("currency")?.is_none() {
            self.meta_set("currency", "INR")?;
        }

        // Sync lineage: permanent books_id + this-install device_id.
        // Never rotate books_id quietly — that would orphan cloud history.
        self.ensure_sync_identity()?;

        let staff_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM staff", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if staff_count == 0 {
            let hash = hash_pin("0000")?;
            self.conn
                .execute(
                    "INSERT INTO staff(id, name, role, pin_hash, active, role_title)
                     VALUES(?1, ?2, ?3, ?4, 1, ?5)",
                    params![
                        new_id(),
                        "Owner",
                        StaffRole::Owner.as_str(),
                        hash,
                        StaffRole::Owner.default_title()
                    ],
                )
                .map_err(|e| e.to_string())?;
            // Fresh shop: Owner must choose their PIN before anyone else is created.
            self.meta_set("owner_setup_complete", "0")?;
        } else if self.meta_get("owner_setup_complete")?.is_none() {
            // Existing shops already had an Owner PIN in use.
            self.meta_set("owner_setup_complete", "1")?;
        }

        // Client cache is overwritten by the next Server snapshot — do not
        // seed T1..T24 / P1..P24 here. On Android that seed was a multi-second
        // freeze before ClientPair with Cancel unable to interrupt mid-insert.
        if self.is_client_cache_path() {
            return Ok(());
        }
        // A fresh floor once, ever: a counter shop that removed every table
        // must not find T1..T24 back after the next restart.
        let table_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM tables_dining", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        let floor_seeded = self.meta_get("floor_seeded")?.is_some();
        if !floor_seeded {
            self.meta_set("floor_seeded", "1")?;
        }
        if table_count == 0 && !floor_seeded {
            let branch_id = self.active_branch_id()?;
            // Fresh floor: T1..T24 (matches layout slot cap).
            for n in 1..=24 {
                self.conn
                    .execute(
                        "INSERT INTO tables_dining(id, name, status, active_sale_id, branch_id)
                         VALUES(?1, ?2, ?3, NULL, ?4)",
                        params![
                            new_id(),
                            format!("T{n}"),
                            TableStatus::Available.as_str(),
                            branch_id
                        ],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        // Parcel slots once (same 24-cap as Tables). Skips names already on
        // the floor so a shop with P1..P9 only gets P10..P24; a shop that
        // later clears Parcel does not get them back.
        self.seed_parcel_slots_once()?;
        Ok(())
    }

    /// One-shot P1..P24 in area "Parcel". Idempotent per shop via meta.
    fn seed_parcel_slots_once(&self) -> Result<(), String> {
        if self.meta_get("parcel_seeded")?.is_some() {
            return Ok(());
        }
        self.meta_set("parcel_seeded", "1")?;
        self.ensure_floor_area("Parcel")?;
        let branch_id = self.active_branch_id()?;
        let existing: std::collections::HashSet<String> = self
            .list_tables()?
            .into_iter()
            .map(|t| t.name.trim().to_lowercase())
            .collect();
        for n in 1..=24 {
            let name = format!("P{n}");
            if existing.contains(&name.to_lowercase()) {
                continue;
            }
            self.conn
                .execute(
                    "INSERT INTO tables_dining(id, name, status, active_sale_id, branch_id, area)
                     VALUES(?1, ?2, ?3, NULL, ?4, 'Parcel')",
                    params![
                        new_id(),
                        name,
                        TableStatus::Available.as_str(),
                        branch_id
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// A restore brought the Owner's PIN back from the cloud, and the Owner
    /// has not opened the shop yet: the old PIN works, or a new one may be
    /// chosen ([`Self::complete_owner_setup`] takes either).
    pub fn owner_pin_came_back(&self) -> bool {
        !self.owner_setup_complete().unwrap_or(true)
            && self.meta_get(rows::META_OWNER_PIN_BACK).ok().flatten().is_some_and(|v| v == "1")
    }

    pub fn owner_setup_complete(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("owner_setup_complete")?
            .map(|v| v.trim() == "1")
            .unwrap_or(true))
    }

    /// One-shot DeviceSetup catalogue offer before Owner PIN.
    /// Reads `app_template_offer_done`, falling back to legacy `rajdhani_app_template_done`.
    pub fn app_template_offer_done(&self) -> Result<bool, String> {
        if self
            .meta_get("app_template_offer_done")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false)
        {
            return Ok(true);
        }
        Ok(self
            .meta_get("rajdhani_app_template_done")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false))
    }

    pub fn set_app_template_offer_done(&self) -> Result<(), String> {
        self.meta_set("app_template_offer_done", "1")?;
        // Keep legacy key so older builds / migrations still see "done".
        self.meta_set("rajdhani_app_template_done", "1")
    }

    /// Legacy alias — prefer [`Self::app_template_offer_done`].
    pub fn rajdhani_app_template_done(&self) -> Result<bool, String> {
        self.app_template_offer_done()
    }

    pub fn set_rajdhani_app_template_done(&self) -> Result<(), String> {
        self.set_app_template_offer_done()
    }

    /// Shops that already applied Rajdhani before till-chrome prefs existed get
    /// Cash-only + hidden tax labels once (only when those meta keys are still
    /// unset — Owner changes are never overwritten).
    fn migrate_rajdhani_till_chrome_if_needed(&self) -> Result<(), String> {
        if !self.rajdhani_app_template_done()? {
            return Ok(());
        }
        if self.meta_get("show_tax_chrome")?.is_none() {
            self.meta_set("show_tax_chrome", "0")?;
        }
        if self.meta_get("show_tax_invoice")?.is_none() {
            self.meta_set("show_tax_invoice", "0")?;
        }
        if self.meta_get("pay_methods")?.is_none() {
            self.meta_set("pay_methods", "cash")?;
        }
        Ok(())
    }

    /// First-run on Server: Owner chooses their PIN. Marks setup complete and
    /// returns the Owner so the session can start. Does **not** mark onboarding
    /// complete — that happens after Fresh/Book wizard.
    pub fn complete_owner_setup(&self, pin: &str) -> Result<StaffMember, String> {
        if self.owner_setup_complete()? {
            return Err("Owner PIN is already set".into());
        }
        if !(4..=12).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
            return Err("PIN must be 4–12 digits".into());
        }
        let owner = self
            .list_staff()?
            .into_iter()
            .find(|s| s.is_owner())
            .ok_or_else(|| "Owner account missing".to_string())?;
        let hash = hash_pin(pin)?;
        self.conn
            .execute(
                "UPDATE staff SET pin_hash = ?1 WHERE id = ?2",
                params![hash, owner.id],
            )
            .map_err(|e| e.to_string())?;
        self.meta_set("owner_setup_complete", "1")?;
        self.meta_set(rows::META_OWNER_PIN_BACK, "")?;
        self.meta_set("onboarding_complete", "0")?;
        self.meta_set("pin_reset_required", "0")?;
        self.ensure_server_pairing_code()?;
        self.audit(&owner, "owner.setup", "Owner PIN set on this shop")?;
        self.list_staff()?
            .into_iter()
            .find(|s| s.id == owner.id)
            .ok_or_else(|| "Owner account missing after setup".to_string())
    }

    /// True while a forced PIN reset is still unanswered. The till must not
    /// open on a known fallback PIN while this flag is set.
    pub fn pin_reset_required(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("pin_reset_required")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false))
    }

    /// Owner picks a new PIN after a migration reset. Unlike first-run setup
    /// this runs on a shop that is already trading, so only the Owner's own PIN
    /// moves — staff PINs are re-issued from Team.
    pub fn complete_pin_reset(&self, pin: &str) -> Result<StaffMember, String> {
        if !self.pin_reset_required()? {
            return Err("No PIN reset is pending".into());
        }
        if !(4..=12).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
            return Err("PIN must be 4–12 digits".into());
        }
        if pin == "0000" {
            return Err("Choose a PIN other than 0000".into());
        }
        let owner = self
            .list_staff()?
            .into_iter()
            .find(|s| s.is_owner())
            .ok_or_else(|| "Owner account missing".to_string())?;
        let hash = hash_pin(pin)?;
        self.conn
            .execute(
                "UPDATE staff SET pin_hash = ?1 WHERE id = ?2",
                params![hash, owner.id],
            )
            .map_err(|e| e.to_string())?;
        self.meta_set("pin_reset_required", "0")?;
        self.audit(&owner, "owner.pin_reset", "Owner PIN re-set after upgrade")?;
        self.list_staff()?
            .into_iter()
            .find(|s| s.id == owner.id)
            .ok_or_else(|| "Owner account missing after reset".to_string())
    }

    pub fn onboarding_complete(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("onboarding_complete")?
            .map(|v| v.trim() == "1")
            .unwrap_or(true))
    }

    pub fn complete_onboarding(&self) -> Result<(), String> {
        self.meta_set("onboarding_complete", "1")
    }

    pub fn venue_mode(&self) -> Result<VenueMode, String> {
        Ok(VenueMode::parse(
            &self
                .meta_get("venue_mode")?
                .unwrap_or_else(|| "restaurant".into()),
        ))
    }

    pub fn set_venue_mode(&self, mode: VenueMode) -> Result<(), String> {
        self.meta_set("venue_mode", mode.as_str())
    }

    pub fn entity_template_id(&self) -> Result<String, String> {
        Ok(entity_template::KHAYNJO.id.into())
    }

    pub fn entity_template(&self) -> Result<&'static EntityTemplate, String> {
        Ok(&entity_template::KHAYNJO)
    }

    /// Lock this binary to Khaynjo (ignores other template ids).
    pub fn apply_entity_template(&self, _template_id: &str) -> Result<&'static EntityTemplate, String> {
        self.assert_server_writer("Apply start template")?;
        let tmpl = &entity_template::KHAYNJO;
        self.meta_set("entity_template", tmpl.id)?;
        self.meta_set("qty_unit_hint", tmpl.qty_unit_hint)?;
        self.meta_set("lane_declared_label", tmpl.lane_declared_label)?;
        self.meta_set("lane_owner_label", tmpl.lane_owner_label)?;
        self.set_venue_mode(tmpl.venue_mode)?;
        let _ = self.seed_template_products(tmpl)?;
        let _ = self.seed_template_parties(tmpl)?;
        Ok(tmpl)
    }

    fn seed_template_products(&self, tmpl: &EntityTemplate) -> Result<usize, String> {
        if tmpl.seed_products.is_empty() {
            return Ok(0);
        }
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM products WHERE archived = 0",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if count > 0 {
            return Ok(0);
        }
        for seed in tmpl.seed_products {
            let mut product = Product::new_basic(
                new_id(),
                seed.name,
                entity_template::seed_product_price(seed),
            );
            product.unit_label = seed.unit_label.into();
            self.upsert_product(&product)?;
        }
        Ok(tmpl.seed_products.len())
    }

    fn seed_template_parties(&self, tmpl: &EntityTemplate) -> Result<usize, String> {
        if tmpl.seed_parties.is_empty() {
            return Ok(0);
        }
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM customers WHERE active = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if count > 0 {
            return Ok(0);
        }
        for party in tmpl.seed_parties {
            self.add_customer_kind(party.name, "", party.kind_label)?;
        }
        Ok(tmpl.seed_parties.len())
    }

    /// No sample catalogue — owners add their own rates/items.
    /// Kept as a no-op so older UI/call sites stay harmless.
    pub fn seed_starter_products(&self) -> Result<usize, String> {
        self.assert_server_writer("Seed example items")?;
        Ok(0)
    }

    pub fn client_paired(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("client_paired")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false))
    }

    /// True when this Client cache can skip Find + pairing code and go to Lock.
    /// Half-paired rows (flag set but URL/token missing) are healed to unpaired
    /// so DeviceSetup never traps the till on a broken resume.
    pub fn client_resume_ok(&self) -> Result<bool, String> {
        if !self.client_paired()? {
            return Ok(false);
        }
        let url_ok = self
            .server_url()?
            .map(|u| !u.trim().is_empty())
            .unwrap_or(false);
        let token_ok = self
            .client_device_token()?
            .map(|t| !t.trim().is_empty())
            .unwrap_or(false);
        if url_ok && token_ok {
            return Ok(true);
        }
        let _ = self.clear_client_pairing();
        Ok(false)
    }

    pub fn server_url(&self) -> Result<Option<String>, String> {
        Ok(self
            .meta_get("server_url")?
            .filter(|s| !s.trim().is_empty()))
    }

    pub fn pairing_code(&self) -> Result<String, String> {
        if let Some(code) = self.meta_get("pairing_code")?.filter(|s| !s.trim().is_empty()) {
            return Ok(code);
        }
        self.ensure_server_pairing_code()?;
        self.meta_get("pairing_code")?
            .ok_or_else(|| "pairing code missing".into())
    }

    pub fn ensure_server_pairing_code(&self) -> Result<String, String> {
        if let Some(code) = self.meta_get("pairing_code")?.filter(|s| !s.trim().is_empty()) {
            return Ok(code);
        }
        let mut n = [0u8; 3];
        getrandom_salt(&mut n)?;
        let code = format!("{:06}", (u32::from(n[0]) << 16 | u32::from(n[1]) << 8 | u32::from(n[2])) % 1_000_000);
        self.meta_set("pairing_code", &code)?;
        Ok(code)
    }

    /// Phone side: paired with a device token of its own (the pairing code
    /// is used once, at pairing, and is not kept).
    pub fn set_client_device_pairing(&self, server_url: &str, device_token: &str) -> Result<(), String> {
        let url = server_url.trim().trim_end_matches('/');
        if url.is_empty() {
            return Err("Server address required".into());
        }
        self.meta_set("server_url", url)?;
        self.meta_set("device_token", device_token.trim())?;
        self.meta_set("pairing_code", "")?;
        self.meta_set("client_paired", "1")?;
        Ok(())
    }

    /// Stable id for this install — sent on pair so the shop upserts the same
    /// Other-devices row instead of adding a duplicate after re-pair.
    pub fn lan_client_id(&self) -> Result<String, String> {
        if let Some(id) = self.meta_get("lan_client_id")?.filter(|s| !s.trim().is_empty()) {
            return Ok(id);
        }
        let id = new_id();
        self.meta_set("lan_client_id", &id)?;
        Ok(id)
    }

    pub fn client_device_token(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("device_token")?.filter(|s| !s.trim().is_empty()))
    }

    /// How often (seconds) the phone worker pulls the Server's books.
    pub fn sync_interval_secs(&self) -> Result<u64, String> {
        Ok(self
            .meta_get("sync_interval_secs")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(20))
    }

    pub fn set_sync_interval_secs(&self, secs: u64) -> Result<(), String> {
        self.meta_set("sync_interval_secs", &secs.to_string())
    }

    /// When this device last synced with the Server (RFC3339), kept through a restart.
    pub fn set_device_last_seen(&self, at: &str) -> Result<(), String> {
        self.meta_set("device_last_seen", at)
    }

    pub fn device_last_seen(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("device_last_seen")?.filter(|s| !s.trim().is_empty()))
    }

    pub fn clear_client_pairing(&self) -> Result<(), String> {
        self.meta_set("device_token", "")?;
        self.meta_set("client_paired", "0")?;
        self.meta_set("server_url", "")?;
        self.meta_set("paired_server_id", "")?;
        // Keep `lan_client_id` so re-pair updates the same shop row.
        Ok(())
    }

    /// The shop server this device paired with, by its id — never by its
    /// name or address. How the device finds it again when the address
    /// changes (a new address after a power cut, the books on a new computer).
    pub fn paired_server_id(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("paired_server_id")?.filter(|s| !s.trim().is_empty()))
    }

    pub fn set_paired_server_id(&self, id: &str) -> Result<(), String> {
        self.meta_set("paired_server_id", id.trim())
    }

    /// Drop the previous shop's logo (and LAN dish-photo cache) when this
    /// Client re-pairs to a different Server. Same Server → no-op.
    pub fn prepare_client_for_server(&self, new_server_id: &str) -> Result<(), String> {
        let new_id = new_server_id.trim();
        if new_id.is_empty() {
            return Ok(());
        }
        let old = self.paired_server_id()?.unwrap_or_default();
        if old.is_empty() || old == new_id {
            return Ok(());
        }
        self.clear_venue_brand_cache()?;
        if let Ok(dir) = self.item_images_dir() {
            let lan = dir.join("lan");
            if lan.is_dir() {
                let _ = fs::remove_dir_all(&lan);
            }
        }
        Ok(())
    }

    /// Clear the saved shop mark key and delete `brand_images/venue_icon.webp`.
    pub fn clear_venue_brand_cache(&self) -> Result<(), String> {
        self.set_venue_icon_key(None)?;
        if let Ok(dir) = self.brand_images_dir() {
            let icon = dir.join("venue_icon.webp");
            if icon.is_file() {
                let _ = fs::remove_file(&icon);
            }
        }
        Ok(())
    }

    /// The paired server answered from another address: the pairing stays,
    /// only where to reach it changes.
    pub fn set_server_url(&self, server_url: &str) -> Result<(), String> {
        let url = server_url.trim().trim_end_matches('/');
        if url.is_empty() {
            return Err("Server address required".into());
        }
        self.meta_set("server_url", url)
    }

    /// These books' id on the shop Wi‑Fi, made once and kept in the books:
    /// a backup restored on a new computer is the same server to every
    /// paired device, which finds it again by this id.
    pub fn lan_server_id(&self) -> Result<String, String> {
        if let Some(id) = self.meta_get("lan_server_id")?.filter(|s| !s.trim().is_empty()) {
            return Ok(id);
        }
        // INSERT OR IGNORE: two first callers at once still agree on one id.
        self.conn
            .execute(
                "INSERT OR IGNORE INTO meta(key, value) VALUES('lan_server_id', ?1)",
                params![new_id()],
            )
            .map_err(|e| e.to_string())?;
        self.meta_get("lan_server_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "server id missing".into())
    }

    /// Changes whenever another connection commits to these books (SQLite's
    /// `data_version`) — the cheap "did anything change?" check.
    pub fn data_version(&self) -> Result<i64, String> {
        self.conn
            .query_row("PRAGMA data_version", [], |r| r.get(0))
            .map_err(|e| e.to_string())
    }

    /// Client terminals are not the shop host — skip local Owner/onboarding wizards.
    pub fn prepare_as_client_terminal(&self) -> Result<(), String> {
        self.meta_set("owner_setup_complete", "1")?;
        self.meta_set("onboarding_complete", "1")?;
        Ok(())
    }

    /// Client may sell only when paired; Server always may.
    pub fn can_finalize_on_device(&self) -> Result<bool, String> {
        match self.device_role()?.as_deref() {
            Some("client") => self.client_paired(),
            Some("server") | None => Ok(true),
            Some(_) => Ok(true),
        }
    }

    /// True when this device is a paired-terminal Client rather than the till.
    pub fn is_client_device(&self) -> Result<bool, String> {
        Ok(self.device_role()?.as_deref() == Some("client"))
    }

    /// True when these books are the Client Mode cache (`…/client/khaynjo.sqlite3`),
    /// not shop books under `…/servers/<id>/`. Prefer this over [`Self::is_client_device`]
    /// when deciding Client-only UX — meta can lag after a Server/Client switch.
    pub fn is_client_cache_path(&self) -> bool {
        self.path
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|n| n == "client")
    }

    /// The Server owns every book: catalogue, stock, staff, branches and fiscal
    /// settings. A Client's tables are a sync cache that the next snapshot
    /// overwrites, so writing them locally silently loses the edit. Sell, void,
    /// refund and amend go over LAN instead; everything else is refused here so
    /// no UI path can bypass it.
    ///
    /// The `_from_sync` writers deliberately skip this check — that is the
    /// Server's own data arriving.
    fn assert_server_writer(&self, what: &str) -> Result<(), String> {
        if self.is_client_device()? {
            return Err(format!("{what} on the shop device — this is an extra till"));
        }
        Ok(())
    }

    pub fn outstanding_credit_total(&self) -> Result<i64, String> {
        let customers = self.list_customers()?;
        Ok(customers.iter().map(|c| c.balance_paise.max(0)).sum())
    }

    /// Seed opening credit balance as an explicit ledger entry.
    /// Owner-only, and only while first-run onboarding is still open.
    pub fn seed_opening_credit(
        &self,
        customer_id: &str,
        amount_paise: i64,
        actor: &StaffMember,
    ) -> Result<(), String> {
        if self.onboarding_complete()? {
            return Err("Opening credit is only during setup".into());
        }
        if !actor.is_owner() {
            return Err("Only the Owner can seed opening credit".into());
        }
        if amount_paise <= 0 {
            return Err("Opening balance must be > 0".into());
        }
        let times = EventTimes::capture(None);
        self.conn
            .execute(
                "INSERT INTO credit_ledger(
                    id, customer_id, created_at, kind, amount_paise,
                    sale_id, pay_method, actor_id, actor_name, detail,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, 'opening', ?4, NULL, NULL, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new_id(),
                    customer_id,
                    times.user_at,
                    amount_paise,
                    actor.id,
                    actor.name,
                    "Opening balance from book",
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "credit.opening",
            &format!("{customer_id} {amount_paise}"),
        )?;
        Ok(())
    }

    fn sale_tenders(&self, sale_id: &str) -> Result<Vec<(String, i64)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT pay_method, amount_paise FROM sale_payments
                 WHERE sale_id = ?1 ORDER BY rowid",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![sale_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Tax / account invoice text (same spine as receipt; clearer invoice header).
    pub fn format_invoice_text(&self, sale_id: &str) -> Result<String, String> {
        self.format_receipt_text(sale_id)
    }

    pub fn format_receipt_text(&self, sale_id: &str) -> Result<String, String> {
        let fmt = self.bill_slip_format().unwrap_or_default();
        self.format_receipt_text_as(sale_id, &fmt)
    }

    /// Settled receipt with an explicit slip format (Settings draft preview).
    pub fn format_receipt_text_as(
        &self,
        sale_id: &str,
        fmt: &crate::print_share::BillSlipFormat,
    ) -> Result<String, String> {
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        let lines = self.sale_lines(sale_id)?;
        // The shop's name, else the business name it saved; never a made-up
        // "Your shop" on a customer's bill.
        let venue = self.listing_name()?;
        let venue = venue.trim();
        let locale = self.locale_settings()?;
        let currency = locale.currency;
        // Built-in words in the shop's language; what the shop typed (its
        // labels, names, dishes) stays as typed.
        let lang = locale.language;
        let word = |key: &str, vars: &[(&str, &str)]| crate::locale::bill_word(&lang, key, vars);
        let fmt = &crate::print_share::bill_in_language(fmt, &lang);
        let fiscal_settings = self.fiscal_settings()?;
        let pay = PayMethod::parse(&sale.pay_method);
        let tmpl = self.entity_template()?;
        let lane = MoneyLane::parse(&sale.money_lane);
        let is_invoice = matches!(lane, MoneyLane::Declared);
        let rtl = self.bill_rtl();
        let _bill_stage = crate::print_share::BillStage::begin();
        let mut out = String::new();
        crate::print_share::append_bill_field(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Shop,
            venue,
            rtl,
        );
        crate::print_share::append_bill_field(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Header,
            &self.bill_header()?,
            rtl,
        );
        // Declared (tax) bills always show TAX INVOICE — even when the optional
        // Title field is off (product default hides the CASH MEMO banner).
        if is_invoice {
            let title = if !fmt.title.trim().is_empty() {
                fmt.title.trim().to_string()
            } else {
                word("bw_tax_invoice", &[])
            };
            crate::print_share::append_bill_styled(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Title,
                &title,
                rtl,
            );
        } else {
            let title = if !fmt.title.trim().is_empty() {
                fmt.title.trim().to_string()
            } else {
                word("bw_cash_memo", &[])
            };
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Title,
                &title,
                rtl,
            );
        }
        if !fmt.fssai.trim().is_empty() {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Fssai,
                &word("bw_fssai", &[("no", fmt.fssai.trim())]),
                rtl,
            );
        }
        let business_id = fiscal_settings.business_tax_id.trim();
        if !business_id.is_empty() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Fssai,
                &format!("{} {business_id}", fiscal_settings.business_id_label),
                rtl,
            );
        }
        let bill_no_line = fmt.format_meta_line(
            crate::print_share::BillStyleField::BillNo,
            &sale.bill_no(),
        );
        // The Bill No. line already shows the invoice number (bill_no() is
        // the invoice number when there is one): print it once, not twice.
        if !sale.invoice_no.trim().is_empty() && bill_no_line.is_none() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::BillNo,
                &word("bw_invoice_no", &[("no", sale.invoice_no.trim())]),
                rtl,
            );
        }
        if let Some(line) = bill_no_line {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::BillNo,
                &line,
                rtl,
            );
        }
        if let Some(line) = fmt.format_meta_line(
            crate::print_share::BillStyleField::Time,
            &fiscal_settings.format_datetime(&sale.created_at),
        ) {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Time,
                &line,
                rtl,
            );
        }
        let party_line = if let Some(cid) = sale.customer_id.as_deref().filter(|s| !s.is_empty()) {
            self.get_customer(cid)?.map(|party| {
                let mut who = party.name;
                if !party.kind_label.trim().is_empty() {
                    who.push_str(&format!(" ({})", party.kind_label.trim()));
                }
                let phone = party.phone.trim().to_string();
                (who, phone)
            })
        } else {
            None
        };
        if let Some((who, phone)) = party_line {
            if let Some(line) =
                fmt.format_meta_line(crate::print_share::BillStyleField::Customer, &who)
            {
                crate::print_share::append_bill_field(
                    &mut out,
                    fmt,
                    crate::print_share::BillStyleField::Customer,
                    &line,
                    rtl,
                );
            }
            if !phone.is_empty() {
                crate::print_share::append_bill_like(
                    &mut out,
                    fmt,
                    crate::print_share::BillStyleField::Customer,
                    &word("bw_phone", &[("phone", &phone)]),
                    rtl,
                );
            }
        } else if let Some(line) =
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
        let lane_label = match lane {
            MoneyLane::Declared => tmpl.lane_declared_label,
            MoneyLane::Owner => tmpl.lane_owner_label,
        };
        let lane_label = match lane_label {
            "Tax invoice" => word("bw_lane_tax_invoice", &[]),
            "Cash memo" => word("bw_lane_cash_memo", &[]),
            other => other.to_string(),
        };
        crate::print_share::append_bill_like(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Title,
            &word("bw_type", &[("kind", &lane_label)]),
            rtl,
        );
        {
            let order_kind = crate::domain::OrderType::parse(&sale.order_type);
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Table,
                &word("bw_order", &[("kind", &order_type_word(&lang, order_kind))]),
                rtl,
            );
            if let Some(tid) = sale.table_id.as_deref().filter(|s| !s.is_empty()) {
                let table_name: Option<String> = self
                    .conn
                    .query_row(
                        "SELECT name FROM tables_dining WHERE id = ?1",
                        params![tid],
                        |r| r.get(0),
                    )
                    .optional()
                    .ok()
                    .flatten();
                if let Some(name) = table_name.filter(|s| !s.trim().is_empty()) {
                    let place = format!(
                        "{}: {}",
                        fmt.meta_label(crate::print_share::BillStyleField::Table),
                        name.trim()
                    );
                    if let Some(line) = fmt
                        .format_meta_line(crate::print_share::BillStyleField::Table, &place)
                    {
                        crate::print_share::append_bill_field(
                            &mut out,
                            fmt,
                            crate::print_share::BillStyleField::Table,
                            &line,
                            rtl,
                        );
                    }
                }
            }
        }
        crate::print_share::append_bill_like(
            &mut out,
            fmt,
            crate::print_share::BillStyleField::Items,
            "--------------------",
            rtl,
        );
        // One row per dish+rate (KOT splits collapsed) — guest bill, not kitchen.
        let mut printed: Vec<SaleLine> = Vec::new();
        for line in &lines {
            if let Some(existing) = printed.iter_mut().find(|e| {
                e.product_id == line.product_id
                    && e.unit_price_paise == line.unit_price_paise
                    && e.unit_label.trim() == line.unit_label.trim()
                    && e.note.trim() == line.note.trim()
            }) {
                let add_milli = if line.qty_milli > 0 {
                    line.qty_milli
                } else {
                    line.qty.saturating_mul(1000)
                };
                existing.qty_milli = if existing.qty_milli > 0 {
                    existing.qty_milli
                } else {
                    existing.qty.saturating_mul(1000)
                }
                .saturating_add(add_milli);
                existing.qty = crate::domain::milli_to_whole_qty(existing.qty_milli);
                existing.line_total_paise =
                    existing.line_total_paise.saturating_add(line.line_total_paise);
            } else {
                printed.push(line.clone());
            }
        }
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
        for line in &printed {
            let unit = Money(line.unit_price_paise).format_localized(&currency, &fiscal_settings);
            let total = Money(line.line_total_paise).format_localized(&currency, &fiscal_settings);
            let qty_raw = format_qty_display(line.qty_milli, line.qty, &line.unit_label);
            // Piece qty is "x4" — strip so the qty column reads "4".
            let qty = qty_raw.strip_prefix('x').unwrap_or(qty_raw.as_str());
            total_qty_milli = total_qty_milli.saturating_add(if line.qty_milli > 0 {
                line.qty_milli
            } else {
                line.qty.saturating_mul(1000)
            });
            // Names stay as stored (incl. Gujarati/Hindi). Standard print
            // rasterizes with bundled Noto — never depends on the printer font.
            let row = crate::print_share::format_bill_item_block(
                fmt,
                crate::print_share::BillItemPieces {
                    name: &line.name,
                    qty,
                    price: &unit,
                    amount: &total,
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
            "--------------------",
            rtl,
        );
        // Each total where the owner placed it: its own line, or under the
        // item columns; the other amounts follow Sub total's place
        // (print_share::BillTotalRows).
        use crate::print_share::BillTotalKind;
        let mut totals = crate::print_share::BillTotalRows::new(fmt);
        // A caption and its amount, as the line reads on its own.
        let amount_line = |caption: &str, paise: i64| {
            let amount = Money(paise).format_localized(&currency, &fiscal_settings);
            (format!("{caption} {amount}"), amount)
        };
        if fmt.total_show_qty {
            let qty_label = format_qty_display(total_qty_milli, 0, "");
            let qty_n = qty_label.strip_prefix('x').unwrap_or(qty_label.as_str());
            let caption = fmt.caption_total_qty();
            totals.total(BillTotalKind::Qty, &caption, qty_n, &format!("{caption}: {qty_n}"));
        }
        if sale.rounding_paise != 0 {
            let applied = word("bw_applied", &[]);
            let (joined, amount) = amount_line(&applied, sale.lines_total_paise);
            totals.amount(&applied, &amount, &joined);
            let round = word("bw_round", &[]);
            let (joined, amount) = amount_line(&round, sale.rounding_paise);
            totals.amount(&round, &amount, &joined);
        }
        // Inclusive: Net → tax → Total (same charged total). Exclusive:
        // Subtotal + tax → Total. Components always add to Total.
        let tax_label = sale.tax_label();
        if sale.tax_paise > 0 {
            let base_caption = if sale.tax_pricing().is_inside_price() {
                word("bw_taxable_value", &[])
            } else if fmt.total_show_subtotal {
                fmt.caption_subtotal()
            } else {
                word("bw_subtotal", &[])
            };
            // This is the bill's Sub total line, whatever its caption.
            let net = sale.net().format_localized(&currency, &fiscal_settings);
            totals.total(BillTotalKind::Subtotal, &base_caption, &net, &format!("{base_caption} {net}"));
            let components = fiscal_settings.tax_components(sale.tax_paise);
            for (name, amount) in &components {
                let (joined, amount) = amount_line(name, *amount);
                totals.amount(name, &amount, &joined);
            }
            let (joined, amount) = amount_line(tax_label, sale.tax_paise);
            totals.amount(tax_label, &amount, &joined);
        }
        if sale.service_paise > 0 {
            let service = word("bw_service", &[]);
            let (joined, amount) = amount_line(&service, sale.service_paise);
            totals.amount(&service, &amount, &joined);
        }
        if fmt.total_show_grand {
            let caption = fmt.caption_paid_total();
            let (joined, amount) = amount_line(&caption, sale.total_paise);
            totals.total(BillTotalKind::Grand, &caption, &amount, &joined);
        }
        let tenders = self.sale_tenders(sale_id)?;
        if tenders.len() > 1 {
            for (method, amount) in tenders {
                let label = PayMethod::parse(&method)
                    .map(|p| pay_word(&lang, p, &fiscal_settings))
                    .unwrap_or(method);
                let (joined, amount) = amount_line(&label, amount);
                totals.amount(&label, &amount, &joined);
            }
        } else {
            totals.words(&match pay {
                Some(p) => pay_word(&lang, p, &fiscal_settings),
                None => sale.pay_method.to_uppercase(),
            });
        }
        if sale.tax_paise > 0 && sale.tax_pricing().is_inside_price() {
            totals.words(&word("bw_tax_inclusive", &[("tax", tax_label)]));
        }
        // The totals end here: the cashier and the cash
        // handed over print after them, in the order they always did.
        for line in totals.finish() {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Total,
                &line,
                rtl,
            );
        }
        // The order type is the "Order:" line beside the table; it used to
        // print a second time here (the Table field's lines print together).
        // Settler of this sale — one name on the receipt (not reprint actor,
        // not every waiter who punched a line). Label + empty policy from format.
        if let Some(line) = fmt.format_meta_line(
            crate::print_share::BillStyleField::Cashier,
            sale.created_by_name.trim(),
        ) {
            crate::print_share::append_bill_field(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Cashier,
                &line,
                rtl,
            );
        }
        // Settle & Save: cash handed over, change returned, tip.
        let (tendered, change, tip): (i64, i64, i64) = self
            .conn
            .query_row(
                "SELECT COALESCE(tendered_paise, 0), COALESCE(change_paise, 0),
                        COALESCE(tip_paise, 0)
                   FROM sales WHERE id = ?1",
                params![sale_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| e.to_string())?;
        let m = |p: i64| Money(p).format_localized(&currency, &fiscal_settings);
        let (discount, discount_reason): (i64, String) = self
            .conn
            .query_row(
                "SELECT COALESCE(discount_paise, 0), COALESCE(discount_reason, '') FROM sales WHERE id = ?1",
                params![sale_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        if discount > 0 {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Total,
                &word("bw_discount", &[("amount", &m(discount)), ("reason", &discount_reason)]),
                rtl,
            );
        }
        if tendered > 0 {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Total,
                &word("bw_paid_change", &[("paid", &m(tendered)), ("change", &m(change))]),
                rtl,
            );
        }
        if tip > 0 {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Total,
                &word("bw_tip", &[("amount", &m(tip))]),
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
        if is_invoice {
            crate::print_share::append_bill_like(
                &mut out,
                fmt,
                crate::print_share::BillStyleField::Footer,
                &word("bw_end", &[]),
                rtl,
            );
        }
        out.push_str(&crate::print_share::bill_stage_finish(fmt, rtl));
        let attach = self.attachments_summary_text(AttachmentEntity::Sale, sale_id)?;
        if !attach.is_empty() {
            out.push_str(&attach);
        }
        Ok(out)
    }

    pub fn get_customer(&self, id: &str) -> Result<Option<Customer>, String> {
        let row = self
            .conn
            .query_row(
                "SELECT id, name, phone, note, active, COALESCE(kind_label, ''),
                        COALESCE(credit_limit_paise, 0), COALESCE(birthday, '')
                 FROM customers WHERE id = ?1",
                params![id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, String>(7)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((id, name, phone, note, active, kind_label, credit_limit_paise, birthday)) = row
        else {
            return Ok(None);
        };
        let balance_paise = self.customer_balance(&id)?;
        Ok(Some(Customer {
            id: id.clone(),
            name,
            phone,
            note,
            active: active != 0,
            balance_paise,
            kind_label,
            credit_limit_paise,
            loyalty_points: self.loyalty_points(&id).unwrap_or(0),
            wallet_paise: self.wallet_paise(&id).unwrap_or(0),
            birthday,
        }))
    }

    pub fn day_close_summary(&self) -> Result<String, String> {
        let t = self.today_totals()?;
        let currency = self.locale_settings()?.currency;
        let fiscal_settings = self.fiscal_settings()?;
        let outstanding = self.outstanding_credit_total()?;
        let venue = self.venue_title()?;
        let venue = if venue.trim().is_empty() {
            "Your shop"
        } else {
            venue.trim()
        };
        let tmpl = self.entity_template()?;
        let win = self.current_business_day_window()?;
        let bank_net = self.money_movements_net_between(&win.start, &win.end)?;
        let day_label = win.label_date.clone();
        Ok(format!(
            "{venue} — day close ({day_label})\n\
             Sales: {sales}\n\
             Items total: {lines}\n\
             Cash: {cash}\n\
             {digital}: {upi}\n\
             Card: {card}\n\
             {credit_lbl} sales today: {credit}\n\
             {credit_lbl2} still owed: {owed}\n\
             {lane_d}: {declared}\n\
             {lane_o}: {owner}\n\
             {tax_cap}: {tax}\n\
             Bank net today: {bank_net}\n\
             Bank balance: {bank_bal}\n\
             Cash in hand (till, all recorded): {till}\n\
             Rounding: {round}\n",
            venue = venue,
            day_label = day_label,
            sales = t.sale_count,
            lines = t.lines_total().format_localized(&currency, &fiscal_settings),
            cash = Money(t.cash_paise).format_localized(&currency, &fiscal_settings),
            digital = fiscal_settings.digital_pay_label(),
            upi = Money(t.upi_paise).format_localized(&currency, &fiscal_settings),
            card = Money(t.card_paise).format_localized(&currency, &fiscal_settings),
            credit_lbl = fiscal_settings.credit_label(),
            credit = Money(t.credit_paise).format_localized(&currency, &fiscal_settings),
            credit_lbl2 = fiscal_settings.credit_label(),
            owed = Money(outstanding).format_localized(&currency, &fiscal_settings),
            lane_d = tmpl.lane_declared_label,
            declared = Money(t.declared_paise).format_localized(&currency, &fiscal_settings),
            lane_o = tmpl.lane_owner_label,
            owner = Money(t.owner_lane_paise).format_localized(&currency, &fiscal_settings),
            tax_cap = self.tax_total_caption(&fiscal_settings),
            tax = t.tax().format_localized(&currency, &fiscal_settings),
            bank_net = Money(bank_net).format_localized(&currency, &fiscal_settings),
            bank_bal = Money(self.bank_balance_paise()?).format_localized(&currency, &fiscal_settings),
            till = Money(self.till_balance_paise()?).format_localized(&currency, &fiscal_settings),
            round = Money(t.rounding_paise).format_localized(&currency, &fiscal_settings),
        ))
        .map(|summary| {
            // Restaurant day close also names what was not a sale: tips
            // (staff's money) and what left the kitchen unbilled.
            let tips = self.today_tips_paise().unwrap_or(0);
            let mut out = summary;
            if tips > 0 {
                out.push_str(&format!(
                    "\nTips (staff's, not sales): {}",
                    Money(tips).format_localized(&currency, &fiscal_settings)
                ));
            }
            // Only when something was cancelled or given free today.
            if let Ok(report) = self.cancellations_and_nc_text()
                && report.lines().any(|l| l.starts_with("- "))
            {
                out.push('\n');
                out.push_str(report.trim_end());
            }
            // Who sold, how, when, what — and the discounts given.
            if let Ok(report) = self.restaurant_day_report_text() {
                out.push_str(report.trim_end());
            }
            out
        })
    }

    /// Record that the shop closed the day, and when.
    ///
    /// Deliberately *not* a freeze: a stall that sells one more chai after
    /// cashing up must still be able to ring it, so nothing is locked. What this
    /// buys is a timestamp plus a `day.close` audit line carrying the summary
    /// the owner actually signed off on. Returns the recorded time.
    pub fn commit_day_close(&self, actor: &StaffMember) -> Result<String, String> {
        self.commit_day_close_with_count(actor, None)
    }

    /// `counted_cash_paise`: optional drawer count. Compared to today's cash tender total.
    pub fn commit_day_close_with_count(
        &self,
        actor: &StaffMember,
        counted_cash_paise: Option<i64>,
    ) -> Result<String, String> {
        self.assert_server_writer("Record the day close")?;
        let mut summary = self.day_close_summary()?;
        // Expected drawer movement today: cash tenders in, minus cash
        // that left (cash expenses, cash payable settlements, till→bank).
        // The opening float stays in the drawer and cash tips sit there too
        // (they are the staff's) — both belong in what the drawer should hold.
        let win = self.current_business_day_window()?;
        let expected_cash = self.opening_float_paise()?
            + self.today_totals()?.cash_paise
            + self.today_cash_tips_paise()?
            - self.cash_out_between(&win.start, &win.end)?;
        if let Some(counted) = counted_cash_paise {
            let variance = counted - expected_cash;
            let currency = self.locale_settings()?.currency;
            let fiscal = self.fiscal_settings()?;
            summary.push_str(&format!(
                "Drawer counted: {}\nExpected cash (float + in − out today): {}\nVariance: {}\n",
                Money(counted).format_localized(&currency, &fiscal),
                Money(expected_cash).format_localized(&currency, &fiscal),
                Money(variance).format_localized(&currency, &fiscal),
            ));
            self.meta_set("last_day_close_counted_cash", &counted.to_string())?;
            self.meta_set("last_day_close_cash_variance", &variance.to_string())?;
        }
        let now = Local::now().to_rfc3339();
        self.meta_set("last_day_close_at", &now)?;
        let detail = summary
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        self.audit(actor, "day.close", &detail)?;
        // Retention: wipe trading history after the close is recorded.
        if matches!(
            self.history_retention()?,
            crate::business_day::HistoryRetention::OnDayClose
        ) {
            let _ = self.purge_trading_history_keep_setup();
        }
        Ok(now)
    }

    /// When the day close was last recorded, if ever.
    pub fn last_day_close_at(&self) -> Result<Option<String>, String> {
        Ok(self
            .meta_get("last_day_close_at")?
            .filter(|s| !s.trim().is_empty()))
    }

    pub fn business_day_mode(&self) -> Result<crate::business_day::BusinessDayMode, String> {
        Ok(crate::business_day::BusinessDayMode::parse(
            &self
                .meta_get("business_day_mode")?
                .unwrap_or_default(),
        ))
    }

    pub fn set_business_day_mode(
        &self,
        mode: crate::business_day::BusinessDayMode,
    ) -> Result<(), String> {
        self.assert_server_writer("Change business day")?;
        self.meta_set("business_day_mode", &mode.as_str())
    }

    pub fn history_retention(&self) -> Result<crate::business_day::HistoryRetention, String> {
        let mode = self
            .meta_get("history_retention")?
            .unwrap_or_else(|| "off".into());
        let hours = self
            .meta_get("history_retention_hours")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(12);
        Ok(crate::business_day::HistoryRetention::parse(&mode, hours))
    }

    pub fn set_history_retention(
        &self,
        retention: crate::business_day::HistoryRetention,
    ) -> Result<(), String> {
        self.assert_server_writer("Change history retention")?;
        self.meta_set("history_retention", retention.mode_str())?;
        self.meta_set(
            "history_retention_hours",
            &retention.hours().to_string(),
        )
    }

    /// Global chrome "Today: …" strip. Default off (Rajdhani / quiet counter).
    pub fn show_today_bar(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("show_today_bar")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false))
    }

    pub fn set_show_today_bar(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change today strip")?;
        self.meta_set("show_today_bar", if on { "1" } else { "0" })
    }

    /// Order-desk GST / tax estimate lines and GST-in-price placeholders.
    /// **Default off** — owner decision (2026-11-14): no GST wording on any
    /// shop until the Owner turns it on in Settings → Country & tax. Tax
    /// maths and that Settings section stay; only the till wording hides.
    pub fn show_tax_chrome(&self) -> Result<bool, String> {
        Ok(match self.meta_get("show_tax_chrome")?.as_deref() {
            Some(v) => v.trim() == "1",
            None => false,
        })
    }

    pub fn set_show_tax_chrome(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change tax labels on till")?;
        self.meta_set("show_tax_chrome", if on { "1" } else { "0" })
    }

    /// Order-desk **Tax invoice** chip (Cash memo always stays). **Default
    /// off** (owner decision 2026-11-14, every shop, not only Rajdhani) —
    /// the Owner can Show it in Settings → Country & tax.
    pub fn show_tax_invoice(&self) -> Result<bool, String> {
        Ok(match self.meta_get("show_tax_invoice")?.as_deref() {
            Some(v) => v.trim() == "1",
            None => false,
        })
    }

    /// The shop's settings for a Client to mirror ([`SHOP_PREF_KEYS`]): each
    /// key's stored value, `None` when the shop never set it (same default
    /// on both sides). The till flags go resolved, so a Client on another
    /// app version can never fall back to a different default.
    pub fn shop_prefs_for_sync(&self) -> Result<BTreeMap<String, Option<String>>, String> {
        let mut out = BTreeMap::new();
        for key in SHOP_PREF_KEYS {
            out.insert((*key).to_string(), self.meta_get(key)?);
        }
        let flag = |on: bool| Some(if on { "1" } else { "0" }.to_string());
        out.insert("show_tax_chrome".into(), flag(self.show_tax_chrome()?));
        out.insert("show_tax_invoice".into(), flag(self.show_tax_invoice()?));
        out.insert("show_today_bar".into(), flag(self.show_today_bar()?));
        out.insert("allow_zero_sales".into(), flag(self.allow_zero_sales()?));
        out.insert("kot_auto_print".into(), flag(self.kot_auto_print()));
        out.insert("pay_methods".into(), Some(self.pay_methods_csv()?));
        out.insert("whatsapp_bills".into(), flag(self.whatsapp_cache().connected));
        out.insert("sms_bills".into(), flag(crate::sms_gateway::load_pair(&self.path).is_some()));
        out.insert("whatsapp_no_parties".into(), Some(self.whatsapp_no_parties()?.join(",")));
        Ok(out)
    }

    /// Tests: write or clear one raw meta key.
    #[cfg(test)]
    pub fn meta_set_for_test(&self, key: &str, value: Option<&str>) {
        match value {
            Some(v) => self.meta_set(key, v).unwrap(),
            None => {
                self.conn.execute("DELETE FROM meta WHERE key = ?1", params![key]).unwrap();
            }
        }
    }

    /// Mirror the shop's settings on this Client. Only [`SHOP_PREF_KEYS`]
    /// are taken; a key the shop has not set is removed here too; a key an
    /// older Server does not send is left alone.
    pub fn apply_shop_prefs_from_sync(
        &self,
        prefs: &BTreeMap<String, Option<String>>,
    ) -> Result<(), String> {
        for key in SHOP_PREF_KEYS {
            match prefs.get(*key) {
                Some(Some(v)) => self.meta_set(key, v)?,
                Some(None) => {
                    self.conn
                        .execute("DELETE FROM meta WHERE key = ?1", params![key])
                        .map_err(|e| e.to_string())?;
                }
                None => {}
            }
        }
        Ok(())
    }

    pub fn set_show_tax_invoice(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change Tax invoice on till")?;
        self.meta_set("show_tax_invoice", if on { "1" } else { "0" })
    }

    /// Payment chips on the order desk. CSV of `cash,upi,card,credit,split`.
    /// Default all five. Empty / missing → all. Cash is always kept.
    pub fn pay_methods_csv(&self) -> Result<String, String> {
        Ok(self
            .meta_get("pay_methods")?
            .unwrap_or_else(|| "cash,upi,card,credit,split".into()))
    }

    pub fn set_pay_methods_csv(&self, csv: &str) -> Result<(), String> {
        self.assert_server_writer("Change payment methods")?;
        let mut methods = parse_pay_methods_csv(csv);
        if !methods.iter().any(|m| *m == "cash") {
            methods.insert(0, "cash".into());
        }
        self.meta_set("pay_methods", &methods.join(","))
    }

    pub fn pay_method_enabled(&self, method: &str) -> Result<bool, String> {
        let key = method.trim().to_ascii_lowercase();
        if key == "cash" {
            return Ok(true);
        }
        Ok(parse_pay_methods_csv(&self.pay_methods_csv()?)
            .iter()
            .any(|m| m == &key))
    }

    pub fn current_business_day_window(
        &self,
    ) -> Result<crate::business_day::BusinessDayWindow, String> {
        self.business_day_window_for(self.business_day_mode()?)
    }

    /// Business-day window for an explicit mode (Reports lens may differ from shop meta).
    pub fn business_day_window_for(
        &self,
        mode: crate::business_day::BusinessDayMode,
    ) -> Result<crate::business_day::BusinessDayWindow, String> {
        let last = self.last_day_close_at()?;
        Ok(crate::business_day::business_day_window(
            mode,
            last.as_deref(),
            Local::now(),
        ))
    }

    /// Full trading-history clear → empty books / zero defaults, setup kept.
    ///
    /// Same path for Settings → Backup → **Clear history now**, day-close
    /// retention, and the emergency unlock PIN. Deletes every book entry
    /// (sales, ledgers, expenses, purchases, KOTs, open floor work, audit,
    /// vouchers, outboxes, …), resets tracked stock / loyalty / wallet /
    /// invoice & KOT sequences to starting defaults, and leaves catalogue
    /// structure (menu, prices, parties, tables, staff, settings, schema).
    /// Preserves `last_day_close_at` so the business-day window stays coherent.
    pub fn purge_trading_history_keep_setup(&self) -> Result<(), String> {
        // A local wipe is not a change to back up (`store_rows`).
        self.quietly(|| self.purge_trading_history_keep_setup_here())
    }

    fn purge_trading_history_keep_setup_here(&self) -> Result<(), String> {
        self.assert_server_writer("Clear history")?;
        let last_close = self.last_day_close_at()?;
        let tx = self.begin()?;
        for sql in [
            "DELETE FROM sale_payments",
            "DELETE FROM sale_loyalty",
            "DELETE FROM sale_lines",
            "DELETE FROM sale_revisions",
            "DELETE FROM sale_delivery",
            "DELETE FROM sales",
            "DELETE FROM expense_payments",
            "DELETE FROM expenses",
            "DELETE FROM credit_ledger",
            "DELETE FROM payable_ledger",
            "DELETE FROM money_movements",
            "DELETE FROM stock_movements",
            "DELETE FROM purchase_lines",
            "DELETE FROM purchases",
            "DELETE FROM purchase_order_lines",
            "DELETE FROM purchase_orders",
            "DELETE FROM stock_count_lines",
            "DELETE FROM stock_counts",
            "DELETE FROM stock_levels",
            "DELETE FROM stock_carry",
            "DELETE FROM running_lines",
            "DELETE FROM running_orders",
            "DELETE FROM kot_tickets",
            "DELETE FROM split_tables",
            "DELETE FROM reservations",
            "DELETE FROM waitlist",
            "DELETE FROM waiter_calls",
            "DELETE FROM shift_closes",
            "DELETE FROM time_clock",
            "DELETE FROM gift_vouchers",
            "DELETE FROM feedback",
            "DELETE FROM audit_events",
            "DELETE FROM notify_outbox",
            "DELETE FROM connector_outbox",
            "DELETE FROM entry_attachments",
            "DELETE FROM sync_outbox",
            "DELETE FROM sync_inbox",
            "DELETE FROM lan_outbox",
            "DELETE FROM lan_refused",
            "DELETE FROM lan_replies",
            "DELETE FROM lan_sessions",
            // Parties stay; balances live in ledgers (cleared above).
            "UPDATE customers SET loyalty_points = 0, wallet_paise = 0",
            "UPDATE tables_dining SET status = 'available', active_sale_id = NULL, occupied_at = '', paid_at = ''",
            "UPDATE products SET stock_qty = 0 WHERE stock_qty >= 0",
            "DELETE FROM meta WHERE key LIKE 'table_draft_%'",
            "DELETE FROM meta WHERE key LIKE 'kot_seq_%'",
            "DELETE FROM meta WHERE key IN (
                'opening_float_paise', 'shift_opened_at',
                'shift_opened_by', 'opening_cash_paise',
                'last_day_close_counted_cash', 'last_day_close_cash_variance'
             )",
            "INSERT INTO meta(key, value) VALUES('next_invoice_seq', '1')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        ] {
            match tx.execute(sql, []) {
                Ok(_) => {}
                Err(e) if e.to_string().contains("no such table") => {}
                Err(e) if e.to_string().contains("no such column") => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        if let Some(at) = last_close {
            self.meta_set("last_day_close_at", &at)?;
        }
        Ok(())
    }

    /// Drop rows older than retention hours (Server tick / unlock).
    pub fn purge_trading_older_than_hours(&self, hours: u32) -> Result<(), String> {
        // A local wipe is not a change to back up (`store_rows`).
        self.quietly(|| self.purge_trading_older_than_hours_here(hours))
    }

    fn purge_trading_older_than_hours_here(&self, hours: u32) -> Result<(), String> {
        self.assert_server_writer("Clear old history")?;
        let cutoff = (Local::now() - chrono::Duration::hours(hours as i64)).to_rfc3339();
        let tx = self.begin()?;
        for (sql, params_n) in [
            (
                "DELETE FROM sale_payments WHERE sale_id IN (SELECT id FROM sales WHERE created_at < ?1)",
                true,
            ),
            (
                "DELETE FROM sale_loyalty WHERE sale_id IN (SELECT id FROM sales WHERE created_at < ?1)",
                true,
            ),
            (
                "DELETE FROM sale_lines WHERE sale_id IN (SELECT id FROM sales WHERE created_at < ?1)",
                true,
            ),
            ("DELETE FROM sales WHERE created_at < ?1", true),
            ("DELETE FROM kot_tickets WHERE created_at < ?1", true),
            ("DELETE FROM expenses WHERE created_at < ?1", true),
            ("DELETE FROM money_movements WHERE created_at < ?1", true),
            ("DELETE FROM credit_ledger WHERE created_at < ?1", true),
            ("DELETE FROM payable_ledger WHERE created_at < ?1", true),
            ("DELETE FROM audit_events WHERE created_at < ?1", true),
        ] {
            let _ = params_n;
            match tx.execute(sql, params![cutoff]) {
                Ok(_) => {}
                Err(e) if e.to_string().contains("no such table") => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn maybe_run_history_retention(&self) -> Result<(), String> {
        match self.history_retention()? {
            crate::business_day::HistoryRetention::AfterHours(h) => {
                self.purge_trading_older_than_hours(h)
            }
            _ => Ok(()),
        }
    }

    /// Day-report tax line: inclusive → “GST inclusive in sales”; exclusive
    /// → “VAT exclusive collected” (label from the country pack).
    pub fn tax_total_caption(&self, fiscal_settings: &FiscalSettings) -> String {
        if fiscal_settings.tax_pricing.is_inside_price() {
            format!("{} inclusive in sales", fiscal_settings.tax_label())
        } else {
            format!("{} exclusive collected", fiscal_settings.tax_label())
        }
    }

    /// True when another row of `table` in this branch already has `name`
    /// (any case; `except_id` is the row being renamed). Ids stay the key
    /// everywhere, but kitchen stations and dining tables are told apart **by
    /// name** — on KOT papers, the Floor, bills and pickers — so two with one
    /// name would confuse people (owner, 2026-11-13).
    fn name_taken(&self, table: &str, name: &str, except_id: &str) -> Result<bool, String> {
        debug_assert!(matches!(table, "kitchen_stations" | "tables_dining"));
        // Exact (case-sensitive) after trimming: "Tandoor" and "tandoor" are
        // two names the owner chose on purpose; "Tandoor " is the same one.
        let wanted = name.trim();
        let branch_id = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT id, name FROM {table} WHERE branch_id = ?1"))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, n) = row.map_err(|e| e.to_string())?;
            if id != except_id && n.trim() == wanted {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn add_table(&self, name: &str) -> Result<DiningTable, String> {
        self.assert_server_writer("Add tables")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Table name required".into());
        }
        if self.name_taken("tables_dining", name, "")? {
            return Err(format!("A table named {name} already exists"));
        }
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO tables_dining(id, name, status, active_sale_id, branch_id)
                 VALUES(?1, ?2, ?3, NULL, ?4)",
                params![
                    id,
                    name,
                    TableStatus::Available.as_str(),
                    self.active_branch_id()?
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(DiningTable {
            id,
            name: name.into(),
            status: TableStatus::Available,
            active_sale_id: None,
            occupied_at: String::new(),
            running_total_paise: 0,
            area: String::new(),
            paid_at: String::new(),
            floor_state: crate::domain::FloorState::Free,
            waiter_staff_id: String::new(),
            waiter_called_at: String::new(),
            layout_x: 0.0,
            layout_y: 0.0,
            layout_w: 0.0,
            layout_h: 0.0,
        })
    }

    pub fn rename_table(&self, table_id: &str, name: &str) -> Result<(), String> {
        self.assert_server_writer("Rename tables")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Table name required".into());
        }
        if self.name_taken("tables_dining", name, table_id)? {
            return Err(format!("A table named {name} already exists"));
        }
        let n = self
            .conn
            .execute(
                "UPDATE tables_dining SET name = ?1 WHERE id = ?2",
                params![name, table_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Table not found".into());
        }
        Ok(())
    }

    /// Take tables off the floor by name (any case). One in use (guests
    /// seated, an open order) stays, named in the answer; a name the floor does not have is
    /// skipped. Returns how many went and the busy ones kept.
    pub fn remove_tables_named(&self, names: &[String]) -> Result<(usize, Vec<String>), String> {
        self.assert_server_writer("Remove tables")?;
        self.in_transaction(|| {
            let tables = self.list_tables()?;
            let mut removed = 0;
            let mut busy = Vec::new();
            for name in names {
                let Some(table) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(name.trim())) else {
                    continue;
                };
                // Guests seated (even before any dish) keep their table.
                if table.status != TableStatus::Available || self.running_order(&table.id)?.is_some() {
                    busy.push(table.name.clone());
                    continue;
                }
                self.delete_table(&table.id)?;
                removed += 1;
            }
            Ok((removed, busy))
        })
    }

    pub fn delete_table(&self, table_id: &str) -> Result<(), String> {
        self.assert_server_writer("Delete tables")?;
        // Its open order (dishes, KOTs, money owed) would be left on no table.
        if self.running_order(table_id)?.is_some() {
            return Err("This table has an open order — bill it, move it or free it first".into());
        }
        let n = self
            .conn
            .execute("DELETE FROM tables_dining WHERE id = ?1", params![table_id])
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Table not found".into());
        }
        Ok(())
    }

    /// Apply a remote catalog snapshot (Client cache). Server branch ids mean
    /// nothing here, so cached items are re-tagged to this device's branch.
    pub fn replace_catalog_from_sync(&self, products: &[Product]) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM products", [])
            .map_err(|e| e.to_string())?;
        for p in products {
            let mut local = p.clone();
            local.branch_id = String::new();
            self.write_product_row(&local)?;
        }
        Ok(())
    }

    /// Cache the Server's menu groupings / stations so a Client can route KOTs.
    ///
    /// Always writes both lists when either is present — a Client Order desk
    /// must show the same kitchens as the Server (never only
    /// "Kitchen (no station)" while dishes still carry a station id).
    pub fn replace_menu_meta_from_sync(
        &self,
        categories: &[Category],
        stations: &[KitchenStation],
    ) -> Result<(), String> {
        if categories.is_empty() && stations.is_empty() {
            return Ok(());
        }
        let branch_id = self.active_branch_id()?;
        self.conn
            .execute("DELETE FROM categories WHERE branch_id = ?1", params![branch_id])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM kitchen_stations WHERE branch_id = ?1",
                params![branch_id],
            )
            .map_err(|e| e.to_string())?;
        for c in categories {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO categories(id, branch_id, name, sort_order, image_key, aliases_json)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        c.id,
                        branch_id,
                        c.name,
                        c.sort_order,
                        c.image_key,
                        if c.aliases_json.trim().is_empty() {
                            "[]".to_string()
                        } else {
                            c.aliases_json.clone()
                        }
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        for s in stations {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO kitchen_stations(
                        id, branch_id, name, sort_order, target_prep_mins, picker_enabled
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        s.id,
                        branch_id,
                        s.name,
                        s.sort_order,
                        s.target_prep_mins.max(1),
                        s.picker_enabled as i64
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn replace_customers_from_sync(&self, customers: &[Customer]) -> Result<(), String> {
        // Keep ledger; only refresh customer rows for display. Full ledger sync is future work.
        for c in customers {
            self.conn
                .execute(
                    "INSERT INTO customers(id, name, phone, note, active, created_at, branch_id, kind_label, credit_limit_paise)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(id) DO UPDATE SET
                       name=excluded.name,
                       phone=excluded.phone,
                       note=excluded.note,
                       active=excluded.active,
                       kind_label=excluded.kind_label,
                       credit_limit_paise=excluded.credit_limit_paise",
                    params![
                        c.id,
                        c.name,
                        c.phone,
                        c.note,
                        c.active as i64,
                        Local::now().to_rfc3339(),
                        self.active_branch_id()?,
                        c.kind_label,
                        c.credit_limit_paise
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Upsert a staff row from Server sync (Client cache). Does not touch Owner of this device.
    pub fn upsert_staff_cache(&self, member: &StaffMember) -> Result<(), String> {
        if member.is_owner() {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT INTO staff(id, name, role, pin_hash, active, role_title, features_json, login_id, password_hash)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   name=excluded.name,
                   role=excluded.role,
                   pin_hash=excluded.pin_hash,
                   active=excluded.active,
                   role_title=excluded.role_title,
                   features_json=excluded.features_json,
                   login_id=excluded.login_id,
                   password_hash=excluded.password_hash",
                params![
                    member.id,
                    member.name,
                    member.role.as_str(),
                    member.pin_hash,
                    member.active as i64,
                    member.role_title,
                    member.features.to_json(),
                    member.login_id,
                    member.password_hash
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// One-shot for Clients that already paired under upsert-only staff sync:
    /// drop leftover shop people and force a full `/sync` so Lock only shows
    /// this Server's roster. Returns true when the revision must be forgotten.
    pub fn ensure_staff_cache_replaced(&self) -> Result<bool, String> {
        if !self.client_paired()? {
            return Ok(false);
        }
        if self
            .meta_get("staff_cache_replace_v1")?
            .filter(|v| v.trim() == "1")
            .is_some()
        {
            return Ok(false);
        }
        self.conn
            .execute("DELETE FROM staff WHERE role != 'owner'", [])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "DELETE FROM meta WHERE key LIKE 'lan_pin:%' OR key LIKE 'lan_session:%'",
                [],
            )
            .map_err(|e| e.to_string())?;
        self.meta_set("staff_cache_replace_v1", "1")?;
        Ok(true)
    }

    /// Replace the Client's cached shop people with this Server's roster.
    /// Keeps this device's Owner row. Upsert-only left staff from a previous
    /// shop on Lock (same names, wrong ids → "Wrong PIN" for the right code).
    pub fn replace_staff_cache_from_sync(&self, staff: &[StaffMember]) -> Result<(), String> {
        self.meta_set("staff_cache_replace_v1", "1")?;
        self.conn
            .execute("DELETE FROM staff WHERE role != 'owner'", [])
            .map_err(|e| e.to_string())?;
        for member in staff {
            self.upsert_staff_cache(member)?;
        }
        self.prune_stale_lan_sign_ins()?;
        Ok(())
    }

    /// Drop offline PIN/session meta for people no longer on this Client's
    /// staff list (after a re-pair or roster replace).
    fn prune_stale_lan_sign_ins(&self) -> Result<(), String> {
        let keep: std::collections::HashSet<String> = self
            .list_staff()?
            .into_iter()
            .map(|s| {
                if s.is_owner() {
                    "owner".to_string()
                } else {
                    s.id
                }
            })
            .collect();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT key FROM meta WHERE key LIKE 'lan_pin:%' OR key LIKE 'lan_session:%'",
            )
            .map_err(|e| e.to_string())?;
        let keys: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        for key in keys {
            let id = key
                .strip_prefix("lan_pin:")
                .or_else(|| key.strip_prefix("lan_session:"))
                .unwrap_or("");
            if !id.is_empty() && !keep.contains(id) {
                self.conn
                    .execute("DELETE FROM meta WHERE key = ?1", params![key])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Copy Server Owner PIN hash onto the local Owner so unlock matches the shop.
    pub fn list_all_credit_ledger(&self, limit: i64) -> Result<Vec<CreditLedgerEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, customer_id, created_at, kind, amount_paise,
                        sale_id, pay_method, actor_name, detail,
                        COALESCE(NULLIF(user_at, ''), created_at),
                        COALESCE(NULLIF(device_at, ''), created_at),
                        COALESCE(server_at, '')
                 FROM credit_ledger ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok(CreditLedgerEntry {
                    id: row.get(0)?,
                    customer_id: row.get(1)?,
                    created_at: row.get(2)?,
                    kind: row.get(3)?,
                    amount_paise: row.get(4)?,
                    sale_id: row.get(5)?,
                    pay_method: row.get(6)?,
                    actor_name: row.get(7)?,
                    detail: row.get(8)?,
                    user_at: row.get(9)?,
                    device_at: row.get(10)?,
                    server_at: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn replace_credit_ledger_from_sync(
        &self,
        entries: &[CreditLedgerEntry],
    ) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM credit_ledger", [])
            .map_err(|e| e.to_string())?;
        for e in entries {
            let times = e.event_times();
            self.conn
                .execute(
                    "INSERT INTO credit_ledger(
                        id, customer_id, created_at, kind, amount_paise,
                        sale_id, pay_method, actor_id, actor_name, detail,
                        user_at, device_at, server_at
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, '', ?8, ?9, ?10, ?11, ?12)",
                    params![
                        e.id,
                        e.customer_id,
                        times.user_at,
                        e.kind,
                        e.amount_paise,
                        e.sale_id,
                        e.pay_method,
                        e.actor_name,
                        e.detail,
                        times.user_at,
                        times.device_at,
                        times.server_at
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// The Server's floor, as it is — none included (a counter shop): the
    /// device's own first-run tables must not linger as tables the Server
    /// does not have.
    /// A device's copy of the Server's floor: every table as the Server has
    /// it — its waiter (the Floor's waiter filter), its drawn place, and
    /// the open waiter call it shows (one mirrored call per called table).
    pub fn replace_tables_from_sync(&self, tables: &[DiningTable]) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM tables_dining", [])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM waiter_calls", [])
            .map_err(|e| e.to_string())?;
        let branch = self.active_branch_id()?;
        for t in tables {
            self.conn
                .execute(
                    "INSERT INTO tables_dining(id, name, status, active_sale_id, branch_id, occupied_at, area, paid_at,
                                               waiter_staff_id, layout_x, layout_y, layout_w, layout_h)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    params![
                        t.id,
                        t.name,
                        t.status.as_str(),
                        t.active_sale_id,
                        branch,
                        t.occupied_at,
                        t.area,
                        t.paid_at,
                        t.waiter_staff_id,
                        t.layout_x,
                        t.layout_y,
                        t.layout_w,
                        t.layout_h
                    ],
                )
                .map_err(|e| e.to_string())?;
            if !t.waiter_called_at.is_empty() {
                self.conn
                    .execute(
                        "INSERT INTO waiter_calls(id, table_id, created_at, note)
                         VALUES(?1, ?2, ?3, '')",
                        params![format!("sync-{}", t.id), t.id, t.waiter_called_at],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Cache recent sales (without lines) so Client Sales/today views work after sync.
    pub fn replace_sales_cache_from_sync(&self, sales: &[Sale]) -> Result<(), String> {
        // Keep local structure simple: wipe cached completed sales then insert headers.
        // Do not delete sale_lines for sales we don't have — wipe sales that have no lines first.
        self.conn
            .execute(
                "DELETE FROM sale_lines WHERE sale_id IN (SELECT id FROM sales)",
                [],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM sales", [])
            .map_err(|e| e.to_string())?;
        for s in sales {
            self.conn
                .execute(
                    "INSERT INTO sales(
                        id, created_at, total_paise, lines_total_paise, rounding_paise,
                        pay_method, status, table_id, customer_id, created_by_id, created_by_name,
                        branch_id, order_type, tax_paise, tax_pricing, tax_label, net_paise,
                        service_paise, invoice_no, money_lane
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
                    params![
                        s.id,
                        s.created_at,
                        s.total_paise,
                        s.lines_total_paise,
                        s.rounding_paise,
                        s.pay_method,
                        s.status,
                        s.table_id,
                        s.customer_id,
                        s.created_by_id,
                        s.created_by_name,
                        self.active_branch_id()?,
                        s.order_type().as_str(),
                        s.tax_paise,
                        s.tax_pricing().as_str(),
                        s.tax_label(),
                        s.net().paise(),
                        s.service_paise,
                        s.invoice_no,
                        if s.money_lane.trim().is_empty() { "declared".into() } else { s.money_lane.clone() }
                    ],
                )
                .map_err(|e| e.to_string())?;
            for line in &s.lines {
                self.conn
                    .execute(
                        "INSERT INTO sale_lines(sale_id, product_id, name, unit_price_paise, qty, line_total_paise, note, qty_milli, unit_label, modifiers_json)
                         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                        params![
                            s.id,
                            line.product_id,
                            line.name,
                            line.unit_price_paise,
                            line.qty,
                            line.line_total_paise,
                            line.note,
                            if line.qty_milli > 0 { line.qty_milli } else { line.qty.saturating_mul(1000) },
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
        }
        Ok(())
    }

    pub fn cache_server_day_totals(
        &self,
        totals: &DayTotals,
        outstanding: i64,
    ) -> Result<(), String> {
        let json = serde_json::to_string(totals).map_err(|e| e.to_string())?;
        self.meta_set("cached_today_totals", &json)?;
        self.meta_set("cached_outstanding_credit", &outstanding.to_string())?;
        Ok(())
    }

    pub fn set_product_available(&self, product_id: &str, available: bool) -> Result<(), String> {
        self.assert_server_writer("Mark items sold out")?;
        let n = self
            .conn
            .execute(
                "UPDATE products SET available = ?1 WHERE id = ?2",
                params![available as i64, product_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Product not found".into());
        }
        Ok(())
    }

    /// Legacy meta key cleanup (unsent lines are pending `running_lines` now).
    /// Does not mark Occupied — seating without an order uses [`Self::seat_table`].
    pub fn save_table_draft(&self, table_id: &str, draft_json: &str) -> Result<(), String> {
        self.meta_set(&format!("table_draft_{table_id}"), draft_json)
    }

    pub fn load_table_draft(&self, table_id: &str) -> Result<Option<String>, String> {
        self.meta_get(&format!("table_draft_{table_id}"))
    }

    /// Drop legacy draft meta and clear a leftover `draft:` occupancy marker.
    pub fn clear_table_draft_meta(&self, table_id: &str) -> Result<(), String> {
        self.meta_set(&format!("table_draft_{table_id}"), "")?;
        let active: String = self
            .conn
            .query_row(
                "SELECT COALESCE(active_sale_id, '') FROM tables_dining WHERE id = ?1",
                params![table_id],
                |r| r.get(0),
            )
            .unwrap_or_default();
        if active == format!("draft:{table_id}") {
            self.conn
                .execute(
                    "UPDATE tables_dining SET active_sale_id = NULL WHERE id = ?1",
                    params![table_id],
                )
                .map_err(|e| e.to_string())?;
            // Free only when nothing else holds the table.
            if self.running_order(table_id)?.is_none() {
                let status: String = self
                    .conn
                    .query_row(
                        "SELECT status FROM tables_dining WHERE id = ?1",
                        params![table_id],
                        |r| r.get(0),
                    )
                    .unwrap_or_default();
                if status == TableStatus::Occupied.as_str() {
                    let _ = self.free_table(table_id);
                }
            }
        }
        Ok(())
    }

    pub fn clear_table_draft(&self, table_id: &str) -> Result<(), String> {
        self.assert_server_writer("Clear a table")?;
        self.clear_table_draft_meta(table_id)?;
        if self.running_order(table_id)?.is_none() {
            self.free_table(table_id)?;
        }
        Ok(())
    }

    /// Whether this device prints a KOT the moment one is sent
    /// (Settings → kitchen printing; on by default — paper is how
    /// most kitchens still run).
    /// Legacy whole-floor columns (this device only). Prefer
    /// [`floor_columns_for_area`] — kept as the default when an area has
    /// no entry yet. Unset → **0 = fit the screen** (redesign 2026-11-13: a
    /// fixed 4 cropped tiles off every phone, tablet and 1280 px laptop with
    /// the rail). A number the owner chose is kept.
    pub fn floor_columns(&self) -> usize {
        self.meta_get("ui_floor_columns")
            .ok()
            .flatten()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0)
    }

    pub fn set_floor_columns(&self, cols: usize) -> Result<(), String> {
        self.meta_set("ui_floor_columns", &cols.to_string())
    }

    /// Per-area Columns map on this device (`ui_floor_columns_by_area` JSON).
    fn floor_columns_by_area_map(&self) -> std::collections::HashMap<String, usize> {
        self.meta_get("ui_floor_columns_by_area")
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    /// Columns for one floor area on this device. Falls back to the legacy
    /// whole-floor value when that area has never been set. 0 = fit screen.
    pub fn floor_columns_for_area(&self, area: &str) -> usize {
        let map = self.floor_columns_by_area_map();
        map.get(area).copied().unwrap_or_else(|| self.floor_columns())
    }

    pub fn set_floor_columns_for_area(&self, area: &str, cols: usize) -> Result<(), String> {
        let mut map = self.floor_columns_by_area_map();
        map.insert(area.to_string(), cols);
        let json = serde_json::to_string(&map).map_err(|e| e.to_string())?;
        self.meta_set("ui_floor_columns_by_area", &json)
    }

    /// Floor tile zoom on this device (1.0 = default). Clamped.
    pub fn floor_zoom(&self) -> f64 {
        self.meta_get("ui_floor_zoom")
            .ok()
            .flatten()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.55, 1.75))
            .unwrap_or(1.0)
    }

    pub fn set_floor_zoom(&self, scale: f64) -> Result<(), String> {
        let scale = if scale.is_finite() {
            scale.clamp(0.55, 1.75)
        } else {
            1.0
        };
        self.meta_set("ui_floor_zoom", &format!("{scale:.3}"))
    }

    /// Grow tiles to fill the visible Floor width (this device). Default on.
    pub fn floor_zoom_auto(&self) -> bool {
        self.meta_get("ui_floor_zoom_auto")
            .ok()
            .flatten()
            .map(|s| {
                let t = s.trim();
                t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
            })
            .unwrap_or(true)
    }

    pub fn set_floor_zoom_auto(&self, on: bool) -> Result<(), String> {
        self.meta_set("ui_floor_zoom_auto", if on { "1" } else { "0" })
    }

    pub fn kot_auto_print(&self) -> bool {
        self.meta_get("kot_auto_print")
            .ok()
            .flatten()
            .map(|v| v != "0")
            .unwrap_or(true)
    }

    pub fn set_kot_auto_print(&self, on: bool) -> Result<(), String> {
        self.assert_server_writer("Change KOT auto-print")?;
        self.meta_set("kot_auto_print", if on { "1" } else { "0" })
    }

    /// Client cache after the shop accepted `SetKotAutoPrint` (or a snapshot).
    pub fn set_kot_auto_print_from_sync(&self, on: bool) -> Result<(), String> {
        self.meta_set("kot_auto_print", if on { "1" } else { "0" })
    }

    /// Day KOT number for a ticket id (0 if unknown).
    pub fn kot_no_for(&self, kot_id: &str) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COALESCE(kot_no, 0) FROM kot_tickets WHERE id = ?1",
                params![kot_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Owner's kitchen-slip options (clamped). Always a standard KOT shape.
    /// One-shot: replace the old verbose default (title / shop / waiter /
    /// station) with the compact client sample (time, KOT -, Dine In,
    /// Table No, Item/Qty) so shops are not stuck on the pre-sample layout.
    /// A second one-shot lifts pre-FOH tiny type sizes to Rajdhani-like defaults.
    pub fn kot_slip_format(&self) -> Result<crate::print_share::KotSlipFormat, String> {
        let raw = self.meta_get("kot_slip_format")?.unwrap_or_default();
        let mut fmt = crate::print_share::KotSlipFormat::parse(&raw);
        let migrated = self
            .meta_get("kot_slip_compact_v1")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false);
        if !migrated {
            if raw.trim().is_empty() || fmt.looks_like_legacy_verbose() {
                fmt = crate::print_share::KotSlipFormat::default();
                // Best-effort persist; readers still get the compact shape.
                let _ = self.meta_set("kot_slip_format", &fmt.to_json());
                if let Some(base) = self.path.parent() {
                    let mut printers = crate::print_share::load_device_printers(base);
                    if let Some(f) = printers
                        .formats
                        .iter_mut()
                        .find(|f| f.id == crate::print_share::FORMAT_KOT)
                    {
                        fmt.apply_to_print_format(f);
                    }
                    // File only: this getter runs inside a print. Each job
                    // applies the slip format to its own copy of the setup.
                    let _ = crate::print_share::write_device_printers(base, &printers);
                }
            }
            let _ = self.meta_set("kot_slip_compact_v1", "1");
        }
        let type_migrated = self
            .meta_get("kot_slip_type_v2")?
            .map(|v| v.trim() == "1")
            .unwrap_or(false);
        if !type_migrated {
            if raw.trim().is_empty() || fmt.looks_like_pre_foh_type() {
                fmt.apply_foh_type_defaults();
                let _ = self.meta_set("kot_slip_format", &fmt.to_json());
                if let Some(base) = self.path.parent() {
                    let mut printers = crate::print_share::load_device_printers(base);
                    if let Some(f) = printers
                        .formats
                        .iter_mut()
                        .find(|f| f.id == crate::print_share::FORMAT_KOT)
                    {
                        fmt.apply_to_print_format(f);
                    }
                    let _ = crate::print_share::write_device_printers(base, &printers);
                }
            }
            let _ = self.meta_set("kot_slip_type_v2", "1");
        }
        Ok(fmt.clamped())
    }

    /// Save kitchen-slip options and sync the built-in KOT print metrics
    /// (type size / wrap width) on this device. Does not change bill width.
    pub fn set_kot_slip_format(
        &self,
        fmt: &crate::print_share::KotSlipFormat,
    ) -> Result<crate::print_share::KotSlipFormat, String> {
        self.assert_server_writer("Change the KOT format")?;
        let clamped = fmt.clone().clamped();
        self.meta_set("kot_slip_format", &clamped.to_json())?;
        // A saved format is current by definition: the one-shot upgrades in
        // [`Self::kot_slip_format`] must never rewrite it. Without these, a
        // shop that saved (or imported from an app template) a KOT with its
        // title shown before ever reading the old one got the compact
        // default back on the next read.
        self.meta_set("kot_slip_compact_v1", "1")?;
        self.meta_set("kot_slip_type_v2", "1")?;
        if let Some(base) = self.path.parent() {
            let mut printers = crate::print_share::load_device_printers(base);
            if let Some(f) = printers
                .formats
                .iter_mut()
                .find(|f| f.id == crate::print_share::FORMAT_KOT)
            {
                clamped.apply_to_print_format(f);
            }
            crate::print_share::save_device_printers(base, &printers)?;
        }
        Ok(clamped)
    }

    /// Content width for the kitchen ticket only, in millimetres.
    pub fn set_kot_content_width_mm(&self, mm: u32) -> Result<u32, String> {
        self.assert_server_writer("Change the KOT content width")?;
        let mm = mm.clamp(40, 210);
        let mut fmt = self.kot_slip_format()?;
        fmt.content_width_mm = mm;
        fmt.chars_per_line = crate::print_share::wrap_cols_for_paper_mm(mm);
        let saved = self.set_kot_slip_format(&fmt)?;
        Ok(saved.shown_content_width_mm())
    }

    /// Content width for the bill only, in millimetres.
    pub fn set_bill_content_width_mm(&self, mm: u32) -> Result<u32, String> {
        self.assert_server_writer("Change the bill content width")?;
        let mm = mm.clamp(40, 210);
        let mut fmt = self.bill_slip_format()?;
        fmt.content_width_mm = mm;
        self.set_bill_slip_format(&fmt)?;
        Ok(fmt.shown_content_width_mm())
    }

    /// Saved Standard bill type size (portrait + landscape).
    /// Books meta is the shop source of truth; when empty (Rajdhani / old
    /// saves), fall back to `printers.json` Standard format em, then Normal.
    pub fn standard_print_em(&self) -> Result<f32, String> {
        if let Some(em) = self
            .meta_get("standard_print_em")?
            .and_then(|s| s.trim().parse::<f32>().ok())
        {
            let mut scratch = crate::print_share::DevicePrinters::default();
            scratch.set_standard_em(em);
            return Ok(scratch.standard_em());
        }
        if let Some(base) = self.path.parent() {
            return Ok(crate::print_share::load_device_printers(base).standard_em());
        }
        Ok(crate::print_share::STD_EM_NORMAL)
    }

    /// Save Standard bill type size in books meta and sync shop `printers.json`
    /// (Server only — Clients reach this via `BooksOp::SetStandardEm`).
    pub fn set_standard_print_em(&self, em: f32) -> Result<f32, String> {
        self.assert_server_writer("Change the bill print size")?;
        let mut scratch = crate::print_share::DevicePrinters::default();
        scratch.set_standard_em(em);
        let em = scratch.standard_em();
        self.meta_set("standard_print_em", &format!("{em}"))?;
        if let Some(base) = self.path.parent() {
            let mut printers = crate::print_share::load_device_printers(base);
            printers.set_standard_em(em);
            crate::print_share::save_device_printers(base, &printers)?;
        }
        Ok(em)
    }

    /// Client cache after a sync snapshot carries the Server's bill print size.
    pub fn set_standard_print_em_from_sync(&self, em: f32) -> Result<(), String> {
        let mut scratch = crate::print_share::DevicePrinters::default();
        scratch.set_standard_em(em);
        let em = scratch.standard_em();
        self.meta_set("standard_print_em", &format!("{em}"))
    }

    /// Print a test page on this Server for `route_key` (`bill` / `kot:<id>` / `kot:`).
    pub fn print_test_page_for_route(&self, route_key: &str) -> Result<String, String> {
        self.assert_server_writer("Print a test page")?;
        let key_str = route_key.trim();
        let key = if key_str == "bill" || key_str.is_empty() {
            crate::print_share::RouteKey::Bill
        } else if let Some(rest) = key_str.strip_prefix("kot:") {
            crate::print_share::RouteKey::Kot { station_id: rest }
        } else {
            crate::print_share::RouteKey::Bill
        };
        let kind = match key {
            crate::print_share::RouteKey::Bill => crate::print_share::PrintKind::Bill,
            crate::print_share::RouteKey::Kot { .. } => crate::print_share::PrintKind::Kot,
        };
        let shop = self.venue_title().unwrap_or_default();
        let when = self
            .fiscal_settings()
            .map(|f| f.format_now())
            .unwrap_or_else(|_| chrono::Local::now().format("%d/%m/%Y %H:%M").to_string());
        let cfg = crate::print_share::printers();
        let targets = cfg.targets_for(key);
        if targets.is_empty() {
            return Err("No printer for that place — assign one on the shop device".into());
        }
        let desc = targets
            .first()
            .map(crate::print_share::describe)
            .unwrap_or_else(|| "printer".into());
        let place = match key {
            crate::print_share::RouteKey::Bill => "Bill".to_string(),
            crate::print_share::RouteKey::Kot { station_id: "" } => "Kitchen".to_string(),
            crate::print_share::RouteKey::Kot { station_id } => self
                .list_stations()
                .ok()
                .and_then(|ss| ss.into_iter().find(|s| s.id == station_id).map(|s| s.name))
                .unwrap_or_else(|| "Kitchen".into()),
        };
        let page = format!(
            "{app} - test page\n{shop}\n{place}\n{desc}\n{when}\n\nIf you can read this, printing works here.\n",
            app = APP_LABEL,
            shop = shop.trim(),
        );
        let dir = self.path.parent();
        match crate::print_share::print_route(kind, key, &page, dir) {
            Ok(share) if share.opened => Ok("Test page sent".into()),
            Ok(_) => {
                let notes = crate::print_share::take_problems();
                Err(notes
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| "No printer for that place".into()))
            }
            Err(e) => Err(e),
        }
    }

    /// Recent kitchen tickets for Settings → KOT preview source picker.
    pub fn list_recent_kot_tickets(&self, limit: usize) -> Result<Vec<(String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT k.id, COALESCE(k.kot_no, 0), COALESCE(k.table_id, ''),
                        COALESCE(s.name, '')
                   FROM kot_tickets k
                   LEFT JOIN kitchen_stations s ON s.id = k.station_id
                  ORDER BY k.created_at DESC
                  LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (id, kot_no, table_id, station) = row.map_err(|e| e.to_string())?;
            let place = if table_id.is_empty() {
                String::new()
            } else {
                self.table_label(&table_id).unwrap_or(table_id)
            };
            let mut parts = Vec::new();
            if kot_no > 0 {
                parts.push(format!("KOT {kot_no}"));
            }
            if !place.is_empty() {
                parts.push(place);
            }
            if !station.is_empty() {
                parts.push(station);
            }
            if parts.is_empty() {
                parts.push(id.chars().take(8).collect());
            }
            out.push((id, parts.join(" · ")));
        }
        Ok(out)
    }

    /// Printable KOT text: table, time, station, items — never prices.
    /// Layout follows Settings → Bill & KOT format (clamped options).
    pub fn format_kot_text(&self, kot_id: &str) -> Result<String, String> {
        self.format_kot_text_cols(kot_id, None, None)
    }

    /// Settings preview: real ticket with a draft slip format.
    pub fn format_kot_text_as(
        &self,
        kot_id: &str,
        fmt: &crate::print_share::KotSlipFormat,
    ) -> Result<String, String> {
        self.format_kot_text_cols(kot_id, None, Some(fmt))
    }

    /// `cols` is the virtual printer's content width in characters. `None`
    /// keeps the saved slip width (preview and tests). Print passes the
    /// virtual printer. `fmt_override` uses a draft format instead of the saved one.
    fn format_kot_text_cols(
        &self,
        kot_id: &str,
        cols: Option<u32>,
        fmt_override: Option<&crate::print_share::KotSlipFormat>,
    ) -> Result<String, String> {
        let (created_at, summary, station_name, kot_no, kind, created_by, table_id): (
            String,
            String,
            String,
            i64,
            String,
            String,
            String,
        ) = self
            .conn
            .query_row(
                "SELECT k.created_at, k.summary, COALESCE(s.name, ''),
                        COALESCE(k.kot_no, 0), COALESCE(k.kind, 'kot'),
                        COALESCE(k.created_by, ''), COALESCE(k.table_id, '')
                   FROM kot_tickets k
                   LEFT JOIN kitchen_stations s ON s.id = k.station_id
                  WHERE k.id = ?1",
                params![kot_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .map_err(|e| e.to_string())?;
        let when = self
            .fiscal_settings()
            .map(|f| f.format_datetime(&created_at))
            .unwrap_or_else(|_| created_at.get(..16).unwrap_or(&created_at).replace('T', " "));
        let (table_label, area_label) = if table_id.is_empty() {
            (String::new(), String::new())
        } else {
            let label = self.table_label(&table_id).unwrap_or_default();
            let area = self
                .conn
                .query_row(
                    "SELECT COALESCE(area, '') FROM tables_dining WHERE id = ?1",
                    params![table_id],
                    |r| r.get::<_, String>(0),
                )
                .unwrap_or_default();
            (label, area)
        };
        let shop = self.venue_title().unwrap_or_default();
        // Running lines already are `name|qty`. The summary is only a fallback
        // (`x1× Name` on tickets sent before the count was stored on its own).
        let items = match self.kot_reprint_payload(kot_id, &[]) {
            Ok((_, _, _, lines)) if !lines.is_empty() => lines,
            _ => kot_print_item_lines(&summary, &table_label, &station_name)
                .into_iter()
                .map(|l| kot_line_to_name_qty(&l))
                .collect(),
        };
        let item_refs: Vec<&str> = items.iter().map(String::as_str).collect();
        let mut fmt = match fmt_override {
            Some(f) => f.clone(),
            None => self.kot_slip_format()?,
        };
        if let Some(cols) = cols {
            fmt.chars_per_line = cols;
        }
        let slip_kind = match kind.as_str() {
            "cancel" => crate::print_share::KotSlipKind::Cancelled,
            "modify" | "modified" => crate::print_share::KotSlipKind::Modified,
            "duplicate" | "dup" => crate::print_share::KotSlipKind::Duplicate,
            _ => crate::print_share::KotSlipKind::Original,
        };
        let rtl = self
            .locale_settings()
            .map(|l| crate::locale::is_rtl(&l.language))
            .unwrap_or(false);
        Ok(fmt.render_dir(crate::print_share::KotSlipContent {
            kind: slip_kind,
            cancel: kind == "cancel",
            reprint: false,
            shop_name: &shop,
            kot_no,
            kot_nos_label: None,
            when: &when,
            created_by: &created_by,
            table_label: &table_label,
            station_name: &station_name,
            area_label: &area_label,
            items: &item_refs,
        }, rtl))
    }

    /// Print a KOT on this device (writes the print file and sends it along
    /// this station's printer route — fallback order from Settings). Called
    /// by the server the moment a KOT is sent — from the counter or from a
    /// waiter's paired device — when auto-print is on.
    pub fn print_kot(&self, kot_id: &str) -> Result<std::path::PathBuf, String> {
        // "Kitchen (no station)" never spools — even if Settings still has
        // printers on the blank `kot:` route. Named kitchens still print on
        // whatever device the owner mapped.
        if !self.kot_gets_paper(kot_id) {
            return Err("Kitchen (no station) does not print".into());
        }
        let station_id = self.station_id_for_kot(kot_id).unwrap_or_default();
        let slip = self.kot_slip_format()?;
        // Kitchen ticket width is independent of the bill (default 80 mm).
        let text = self.format_kot_text_cols(kot_id, Some(slip.chars_per_line), None)?;
        let slip_kind = self
            .conn
            .query_row(
                "SELECT COALESCE(kind, 'kot') FROM kot_tickets WHERE id = ?1",
                params![kot_id],
                |r| r.get::<_, String>(0),
            )
            .unwrap_or_else(|_| "kot".into());
        let slip_kind = match slip_kind.as_str() {
            "cancel" => crate::print_share::KotSlipKind::Cancelled,
            "modify" | "modified" => crate::print_share::KotSlipKind::Modified,
            "duplicate" | "dup" => crate::print_share::KotSlipKind::Duplicate,
            _ => crate::print_share::KotSlipKind::Original,
        };
        let live = kot_printers_for_kind(&slip, slip_kind);
        let copies = slip.copies.max(1);
        // One receipt file + one queued job; worker packs N slips into one
        // ESC/POS payload (no N× TCP/`lp` round-trips between copies).
        let share = crate::print_share::print_route_using(
            &live,
            crate::print_share::PrintKind::Kot,
            crate::print_share::RouteKey::Kot {
                station_id: &station_id,
            },
            &text,
            self.path.parent(),
            copies,
        )?;
        if !share.opened {
            return Err(crate::print_share::NO_KOT_PRINTER.into());
        }
        Ok(share.path)
    }

    /// Charge a bill with any mix of Cash / UPI(rail) / Card / Credit.
    /// Parts must sum exactly to the charged (taxed) total. For a ₹0 bill
    /// (when [`Self::allow_zero_sales`]), a single zero tender is fine;
    /// otherwise each part must be positive. Credit portion needs
    /// `customer_id` (rest can be paid now; remainder on khata).
    pub fn finalize_sale_tenders(
        &self,
        draft: &SaleDraft,
        parts: &[(PayMethod, i64)],
        table_id: Option<&str>,
        customer_id: Option<&str>,
        actor: &StaffMember,
    ) -> Result<Sale, String> {
        self.finalize_sale_tenders_redeem(
            draft,
            parts,
            table_id,
            customer_id,
            actor,
            &SaleRedeem::default(),
        )
    }

    /// Like [`Self::finalize_sale_tenders`], with loyalty / wallet / voucher
    /// debits inside the same transaction as the sale.
    pub fn finalize_sale_tenders_redeem(
        &self,
        draft: &SaleDraft,
        parts: &[(PayMethod, i64)],
        table_id: Option<&str>,
        customer_id: Option<&str>,
        actor: &StaffMember,
        redeem: &SaleRedeem,
    ) -> Result<Sale, String> {
        if parts.is_empty() {
            return Err("Enter at least one payment amount".into());
        }
        if parts.iter().any(|(m, _)| m.is_split()) {
            return Err("Do not nest mixed pay".into());
        }
        let mut seen = [false; 4];
        for (m, _) in parts {
            let i = match m {
                PayMethod::Cash => 0,
                PayMethod::Upi => 1,
                PayMethod::Card => 2,
                PayMethod::Credit => 3,
                _ => return Err("Use Cash, UPI, Card, and/or Credit".into()),
            };
            if seen[i] {
                return Err("Each tender can appear only once".into());
            }
            seen[i] = true;
        }
        let credit_part = parts
            .iter()
            .find(|(m, _)| m.is_credit())
            .map(|(_, a)| *a)
            .unwrap_or(0);
        if credit_part > 0 && customer_id.is_none() {
            return Err("Pick a customer for the Credit part".into());
        }
        if !redeem.is_empty() && customer_id.is_none() {
            return Err("Pick a customer to redeem loyalty, wallet or voucher".into());
        }
        let charged = self.preview_sale_total(draft)?;
        let sum: i64 = parts.iter().map(|(_, a)| *a).sum();
        if sum != charged {
            return Err(format!(
                "Payment parts ({sum}) must equal bill ({charged})"
            ));
        }
        if charged == 0 {
            if !self.allow_zero_sales()? {
                return Err("Zero-value sales are turned off in Settings".into());
            }
            if parts.len() != 1 || parts[0].1 != 0 {
                return Err("A ₹0 bill needs one payment way at ₹0".into());
            }
        } else if parts.iter().any(|(_, a)| *a <= 0) {
            return Err("Each payment amount must be > 0".into());
        }
        let pay = if parts.len() == 1 {
            parts[0].0
        } else {
            // Legacy row label; receipt lists each tender from sale_payments.
            PayMethod::Split
        };
        self.write_sale(SaleWrite {
            draft,
            pay,
            table_id,
            customer_id,
            actor,
            parts,
            redeem,
        })
    }

    /// Old name — prefer `finalize_sale_tenders`.
    pub fn finalize_sale_split(
        &self,
        draft: &SaleDraft,
        parts: &[(PayMethod, i64)],
        table_id: Option<&str>,
        actor: &StaffMember,
    ) -> Result<Sale, String> {
        self.finalize_sale_tenders(draft, parts, table_id, None, actor)
    }

    pub fn add_expense(
        &self,
        amount_paise: i64,
        category: &str,
        note: &str,
        actor: &StaffMember,
    ) -> Result<String, String> {
        // Single-tender convenience (all cash — the counter default).
        self.add_expense_tenders(
            amount_paise,
            category,
            note,
            actor,
            &[(PayMethod::Cash, amount_paise)],
        )
    }

    /// Log an expense the way it was actually paid (ground truth,
    /// vision §18): one expense, one or more tender parts summing to
    /// the total — e.g. part bank, part cash. A supporting bill may
    /// cover only part of it; no document is required to save.
    pub fn add_expense_tenders(
        &self,
        amount_paise: i64,
        category: &str,
        note: &str,
        actor: &StaffMember,
        parts: &[(PayMethod, i64)],
    ) -> Result<String, String> {
        self.assert_server_writer("Log expenses")?;
        if amount_paise <= 0 {
            return Err("Expense must be > 0".into());
        }
        if !actor.is_owner() && !actor.role.can_void_refund() {
            return Err("Not allowed to log expenses".into());
        }
        if parts.is_empty() {
            return Err("Say how the expense was paid".into());
        }
        let sum: i64 = parts.iter().map(|(_, a)| *a).sum();
        if sum != amount_paise {
            return Err(format!(
                "Payment parts ({sum}) must equal the expense ({amount_paise})"
            ));
        }
        if parts.iter().any(|(m, a)| *a <= 0 || m.is_credit() || m.is_split()) {
            return Err("Each part must be > 0, paid by cash, bank, UPI/rail, or card".into());
        }
        let cat = {
            let c = category.trim();
            if c.is_empty() {
                "misc"
            } else {
                c
            }
        };
        let times = EventTimes::capture(None);
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO expenses(
                    id, created_at, amount_paise, category, note, actor_id, actor_name, branch_id,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    id,
                    times.user_at,
                    amount_paise,
                    cat,
                    note.trim(),
                    actor.id,
                    actor.name,
                    self.active_branch_id()?,
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        for (method, amt) in parts {
            self.conn
                .execute(
                    "INSERT INTO expense_payments(id, expense_id, pay_method, amount_paise)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![new_id(), id, method.as_str(), amt],
                )
                .map_err(|e| e.to_string())?;
        }
        self.audit(actor, "expense.add", &format!("{cat} {amount_paise}"))?;
        Ok(id)
    }

    /// How an expense was paid, part by part. Empty for expenses logged
    /// before tenders were recorded.
    pub fn expense_payments_for(
        &self,
        expense_id: &str,
    ) -> Result<Vec<(PayMethod, i64)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT pay_method, amount_paise FROM expense_payments
                 WHERE expense_id = ?1 ORDER BY rowid",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![expense_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (m, a) = row.map_err(|e| e.to_string())?;
            if let Some(m) = PayMethod::parse(&m) {
                out.push((m, a));
            }
        }
        Ok(out)
    }

    pub fn today_expenses_total(&self) -> Result<(i64, i64), String> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let prefix = format!("{today}%");
        let branch = self.active_branch_id()?;
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(amount_paise), 0) FROM expenses
                 WHERE created_at LIKE ?1 AND (branch_id = ?2 OR branch_id = '')",
                params![prefix, branch],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())
    }

    pub fn ops_report_today(&self) -> Result<OpsReport, String> {
        let mut day = self.today_totals()?;
        let today = Local::now().format("%Y-%m-%d").to_string();
        let prefix = format!("{today}%");
        let branch = self.active_branch_id()?;
        let mut cash = 0i64;
        let mut upi = 0i64;
        let mut card = 0i64;
        let mut credit = 0i64;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.pay_method, p.amount_paise
                 FROM sale_payments p
                 JOIN sales s ON s.id = p.sale_id
                 WHERE s.status = 'completed' AND s.created_at LIKE ?1
                   AND (s.branch_id = ?2 OR s.branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![prefix, branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut any = false;
        for row in rows {
            let (m, a) = row.map_err(|e| e.to_string())?;
            any = true;
            match PayMethod::parse(&m) {
                Some(PayMethod::Cash) => cash += a,
                Some(PayMethod::Upi) => upi += a,
                Some(PayMethod::Card) => card += a,
                Some(PayMethod::Credit) => credit += a,
                _ => {}
            }
        }
        if any {
            day.cash_paise = cash;
            day.upi_paise = upi;
            day.card_paise = card;
            day.credit_paise = credit;
        }
        let (expense_count, expenses_paise) = self.today_expenses_total()?;
        let mut top_stmt = self
            .conn
            .prepare(
                "SELECT l.name, SUM(l.qty), SUM(l.line_total_paise)
                 FROM sale_lines l
                 JOIN sales s ON s.id = l.sale_id
                 WHERE s.status = 'completed' AND s.created_at LIKE ?1
                   AND (s.branch_id = ?2 OR s.branch_id = '')
                 GROUP BY l.name
                 ORDER BY SUM(l.qty) DESC
                 LIMIT 8",
            )
            .map_err(|e| e.to_string())?;
        let top_items = top_stmt
            .query_map(params![prefix, branch], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let bank_net_paise = self.money_movements_net_for_prefix(&prefix)?;
        Ok(OpsReport {
            day,
            outstanding_credit_paise: self.outstanding_credit_total()?,
            expenses_paise,
            expense_count,
            top_items,
            bank_net_paise,
        })
    }

    /// Post a cashbook / bank movement (generic till↔bank or bank in/out).
    pub fn post_money_movement(
        &self,
        kind: MoneyMoveKind,
        amount_paise: i64,
        note: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Post bank / cashbook movement")?;
        if amount_paise <= 0 {
            return Err("Amount must be > 0".into());
        }
        if !actor.is_owner() && !actor.role.can_void_refund() {
            return Err("Not allowed to post bank movements".into());
        }
        let times = EventTimes::capture(None);
        self.conn
            .execute(
                "INSERT INTO money_movements(
                    id, created_at, kind, amount_paise, note, actor_id, actor_name, branch_id,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    new_id(),
                    times.user_at,
                    kind.as_str(),
                    amount_paise,
                    note.trim(),
                    actor.id,
                    actor.name,
                    self.active_branch_id()?,
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "money.move",
            &format!("{} {amount_paise} {}", kind.as_str(), note.trim()),
        )?;
        Ok(())
    }

    pub fn list_money_movements(&self, limit: i64) -> Result<Vec<MoneyMovement>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, kind, amount_paise, note, actor_name,
                        COALESCE(NULLIF(user_at, ''), created_at),
                        COALESCE(NULLIF(device_at, ''), created_at),
                        COALESCE(server_at, ''), COALESCE(cleared_at, '')
                 FROM money_movements
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch, limit], |row| {
                Ok(MoneyMovement {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    kind: row.get(2)?,
                    amount_paise: row.get(3)?,
                    note: row.get(4)?,
                    actor_name: row.get(5)?,
                    user_at: row.get(6)?,
                    device_at: row.get(7)?,
                    server_at: row.get(8)?,
                    cleared: !row.get::<_, String>(9)?.is_empty(),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Bank book balance: in + till→bank − out − bank→till.
    pub fn bank_balance_paise(&self) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, amount_paise FROM money_movements
                 WHERE branch_id = ?1 OR branch_id = ''",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut bal = 0i64;
        for row in rows {
            let (kind, amount) = row.map_err(|e| e.to_string())?;
            match MoneyMoveKind::parse(&kind) {
                Some(MoneyMoveKind::TillToBank) | Some(MoneyMoveKind::BankIn) => bal += amount,
                Some(MoneyMoveKind::BankToTill) | Some(MoneyMoveKind::BankOut) => bal -= amount,
                None => {}
            }
        }
        Ok(bal)
    }

    /// Tick (or untick) one bank movement against the bank statement
    /// (bank reconciliation). Cleared movements are what the bank has
    /// actually seen; the rest explain book-vs-bank difference.
    pub fn set_money_movement_cleared(
        &self,
        movement_id: &str,
        cleared: bool,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Reconcile bank movements")?;
        if !actor.is_owner() && !actor.can_access_sales() {
            return Err("Not allowed to reconcile bank movements".into());
        }
        let stamp = if cleared {
            Local::now().to_rfc3339()
        } else {
            String::new()
        };
        let n = self
            .conn
            .execute(
                "UPDATE money_movements SET cleared_at = ?1 WHERE id = ?2",
                params![stamp, movement_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Bank movement not found".into());
        }
        self.audit(
            actor,
            if cleared { "bank.clear" } else { "bank.unclear" },
            movement_id,
        )?;
        Ok(())
    }

    /// Balance counting only statement-cleared movements — what the
    /// bank balance should match.
    pub fn bank_cleared_balance_paise(&self) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, amount_paise FROM money_movements
                 WHERE (branch_id = ?1 OR branch_id = '')
                   AND COALESCE(cleared_at, '') <> ''",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut bal = 0i64;
        for row in rows {
            let (kind, amount) = row.map_err(|e| e.to_string())?;
            match MoneyMoveKind::parse(&kind) {
                Some(MoneyMoveKind::TillToBank) | Some(MoneyMoveKind::BankIn) => bal += amount,
                Some(MoneyMoveKind::BankToTill) | Some(MoneyMoveKind::BankOut) => bal -= amount,
                None => {}
            }
        }
        Ok(bal)
    }

    /// (book balance, cleared balance, uncleared count, uncleared net)
    /// — the whole reconciliation story in one line for Reports.
    pub fn bank_reconciliation(&self) -> Result<(i64, i64, i64, i64), String> {
        let book = self.bank_balance_paise()?;
        let cleared = self.bank_cleared_balance_paise()?;
        let branch = self.active_branch_id()?;
        let (count, net): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE kind
                    WHEN 'till_to_bank' THEN amount_paise
                    WHEN 'bank_in' THEN amount_paise
                    WHEN 'bank_to_till' THEN -amount_paise
                    WHEN 'bank_out' THEN -amount_paise ELSE 0 END), 0)
                 FROM money_movements
                 WHERE (branch_id = ?1 OR branch_id = '')
                   AND COALESCE(cleared_at, '') = ''",
                params![branch],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        Ok((book, cleared, count, net))
    }

    // -----------------------------------------------------------------
    // CSV export / import (spreadsheet round-trip; bring-your-book
    // without retyping). Amounts are major units with 2 decimals.
    // -----------------------------------------------------------------

    /// Parties with their receivable / payable position.
    pub fn parties_csv(&self) -> Result<String, String> {
        let mut out = String::from("name,phone,kind,credit_limit,they_owe_us,we_owe_them,net\n");
        for p in self.list_customers()? {
            let ar = p.balance_paise.max(0);
            let ap = self.party_payable_balance(&p.id)?.max(0);
            out.push_str(&format!(
                "{},{},{},{},{},{},{}\n",
                csv_cell(&p.name),
                csv_cell(&p.phone),
                csv_cell(&p.kind_label),
                csv_money(p.credit_limit_paise),
                csv_money(ar),
                csv_money(ap),
                csv_money(ar - ap),
            ));
        }
        Ok(out)
    }

    /// Who owes whom, one row per party with anything open.
    pub fn outstanding_csv(&self) -> Result<String, String> {
        let mut out = String::from("party,kind,they_owe_us,we_owe_them,net,oldest_days\n");
        let days: std::collections::HashMap<String, i64> = self
            .party_aging_report()?
            .into_iter()
            .map(|r| (r.customer_id, r.days))
            .collect();
        for p in self.list_customers()? {
            let ar = p.balance_paise.max(0);
            let ap = self.party_payable_balance(&p.id)?.max(0);
            if ar == 0 && ap == 0 && p.balance_paise >= 0 {
                continue;
            }
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                csv_cell(&p.name),
                csv_cell(&p.kind_label),
                csv_money(ar),
                csv_money(ap),
                csv_money(ar - ap),
                days.get(&p.id).copied().unwrap_or(0),
            ));
        }
        Ok(out)
    }

    /// Catalogue / rate items.
    pub fn items_csv(&self) -> Result<String, String> {
        let mut out = String::from("name,price,unit,available\n");
        for p in self.list_products(false)? {
            out.push_str(&format!(
                "{},{},{},{}\n",
                csv_cell(&p.name),
                csv_money(p.price.0),
                csv_cell(&p.unit_label),
                if p.available { "yes" } else { "no" },
            ));
        }
        Ok(out)
    }

    /// Today's books as metric,amount rows (day book in a spreadsheet).
    pub fn day_book_csv(&self) -> Result<String, String> {
        let t = self.today_totals()?;
        let (ec, exp) = self.today_expenses_total()?;
        let today = Local::now().format("%Y-%m-%d").to_string();
        let m = |v: i64| csv_money(v);
        Ok(format!(
            "metric,amount\nsales_count,{}\nrevenue,{}\ncash,{}\ndigital,{}\ncard,{}\ncredit_sales,{}\nexpenses_count,{}\nexpenses,{}\ncash_out_today,{}\nbank_balance,{}\ntill_cash_in_hand,{}\noutstanding_receivable,{}\n",
            t.sale_count,
            m(t.revenue_paise),
            m(t.cash_paise),
            m(t.upi_paise),
            m(t.card_paise),
            m(t.credit_paise),
            ec,
            m(exp),
            m(self.cash_out_paise(Some(&today))?),
            m(self.bank_balance_paise()?),
            m(self.till_balance_paise()?),
            m(self.outstanding_credit_total()?),
        ))
    }

    /// One party's receivable ledger, oldest first, running balance.
    pub fn party_ledger_csv(&self, customer_id: &str) -> Result<String, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT created_at, kind, detail, COALESCE(pay_method, ''), amount_paise
                 FROM credit_ledger WHERE customer_id = ?1 ORDER BY created_at, rowid",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![customer_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = String::from("date,kind,detail,paid_by,amount,balance\n");
        let mut bal = 0i64;
        for row in rows {
            let (at, kind, detail, pay, amount) = row.map_err(|e| e.to_string())?;
            bal += amount;
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                csv_cell(&at[..at.len().min(10)]),
                csv_cell(&kind),
                csv_cell(&detail),
                csv_cell(&pay),
                csv_money(amount),
                csv_money(bal),
            ));
        }
        Ok(out)
    }

    /// Bring parties in from a spreadsheet export. Header row (with a
    /// `name` column) is honoured in any column order; without a header
    /// the order is name,phone,kind,note. Existing parties are not
    /// duplicated (same name + phone is skipped). Returns
    /// (added, skipped, first few problems).
    pub fn import_parties_csv(
        &self,
        text: &str,
    ) -> Result<(usize, usize, Vec<String>), String> {
        self.assert_server_writer("Import from CSV")?;
        let rows = parse_csv(text);
        let mut added = 0usize;
        let mut skipped = 0usize;
        let mut problems: Vec<String> = Vec::new();
        let col = |names: &[&str], header: &Vec<String>| -> Option<usize> {
            header.iter().position(|h| {
                let h = h.trim().to_ascii_lowercase();
                names.iter().any(|n| *n == h)
            })
        };
        let mut existing: Vec<(String, String)> = self
            .list_customers()?
            .into_iter()
            .map(|p| (p.name.to_ascii_lowercase(), p.phone))
            .collect();
        let mut start = 0usize;
        let mut idx = (0usize, 1usize, 2usize, 3usize);
        if let Some(first) = rows.first() {
            let lower: Vec<String> = first.iter().map(|c| c.to_ascii_lowercase()).collect();
            if lower.iter().any(|c| c.trim() == "name") {
                idx = (
                    col(&["name", "party", "customer"], &lower).unwrap_or(0),
                    col(&["phone", "mobile", "contact"], &lower).unwrap_or(usize::MAX),
                    col(&["kind", "role", "kind_label", "type"], &lower)
                        .unwrap_or(usize::MAX),
                    col(&["note", "notes", "remark"], &lower).unwrap_or(usize::MAX),
                );
                start = 1;
            }
        }
        let get = |row: &Vec<String>, i: usize| -> String {
            if i == usize::MAX {
                String::new()
            } else {
                row.get(i).cloned().unwrap_or_default().trim().to_string()
            }
        };
        for (n, row) in rows.iter().skip(start).enumerate() {
            let name = get(row, idx.0);
            if name.is_empty() {
                continue;
            }
            let phone = get(row, idx.1);
            if existing
                .iter()
                .any(|(en, ep)| *en == name.to_ascii_lowercase() && *ep == phone)
            {
                skipped += 1;
                continue;
            }
            match self.add_customer_kind(&name, &phone, &get(row, idx.2)) {
                Ok(_) => {
                    added += 1;
                    existing.push((name.to_ascii_lowercase(), phone));
                }
                Err(e) => {
                    skipped += 1;
                    if problems.len() < 5 {
                        problems.push(format!("row {}: {e}", n + start + 1));
                    }
                }
            }
        }
        Ok((added, skipped, problems))
    }

    /// Bring catalogue / rate items in from a spreadsheet export.
    /// Columns: name, price (major units, e.g. 250.50), unit. Items
    /// whose name already exists are skipped, never overwritten.
    pub fn import_items_csv(&self, text: &str) -> Result<(usize, usize, Vec<String>), String> {
        self.assert_server_writer("Import from CSV")?;
        let rows = parse_csv(text);
        let mut added = 0usize;
        let mut skipped = 0usize;
        let mut problems: Vec<String> = Vec::new();
        let mut existing: Vec<String> = self
            .list_products(true)?
            .into_iter()
            .map(|p| p.name.to_ascii_lowercase())
            .collect();
        let mut start = 0usize;
        let (mut i_name, mut i_price, mut i_unit) = (0usize, 1usize, 2usize);
        if let Some(first) = rows.first() {
            let lower: Vec<String> = first.iter().map(|c| c.to_ascii_lowercase()).collect();
            if lower.iter().any(|c| c.trim() == "name") {
                let find = |names: &[&str]| {
                    lower.iter().position(|h| names.iter().any(|n| *n == h.trim()))
                };
                i_name = find(&["name", "item", "product"]).unwrap_or(0);
                i_price = find(&["price", "rate", "amount"]).unwrap_or(usize::MAX);
                i_unit = find(&["unit", "unit_label"]).unwrap_or(usize::MAX);
                start = 1;
            }
        }
        let get = |row: &Vec<String>, i: usize| -> String {
            if i == usize::MAX {
                String::new()
            } else {
                row.get(i).cloned().unwrap_or_default().trim().to_string()
            }
        };
        for (n, row) in rows.iter().skip(start).enumerate() {
            let name = get(row, i_name);
            if name.is_empty() {
                continue;
            }
            if existing.iter().any(|e| *e == name.to_ascii_lowercase()) {
                skipped += 1;
                continue;
            }
            let price_major: f64 = get(row, i_price).parse().unwrap_or(0.0);
            let mut product =
                Product::new_basic(new_id(), &name, Money((price_major * 100.0).round() as i64));
            let unit = get(row, i_unit);
            if !unit.is_empty() {
                product.unit_label = unit;
            }
            match self.upsert_product(&product) {
                Ok(()) => {
                    added += 1;
                    existing.push(name.to_ascii_lowercase());
                }
                Err(e) => {
                    skipped += 1;
                    if problems.len() < 5 {
                        problems.push(format!("row {}: {e}", n + start + 1));
                    }
                }
            }
        }
        Ok((added, skipped, problems))
    }

    fn money_movements_net_for_prefix(&self, day_prefix: &str) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, amount_paise FROM money_movements
                 WHERE created_at LIKE ?1 AND (branch_id = ?2 OR branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![day_prefix, branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut net = 0i64;
        for row in rows {
            let (kind, amount) = row.map_err(|e| e.to_string())?;
            match MoneyMoveKind::parse(&kind) {
                Some(MoneyMoveKind::TillToBank) | Some(MoneyMoveKind::BankIn) => net += amount,
                Some(MoneyMoveKind::BankToTill) | Some(MoneyMoveKind::BankOut) => net -= amount,
                None => {}
            }
        }
        Ok(net)
    }

    fn money_movements_net_between(&self, start: &str, end: &str) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, amount_paise FROM money_movements
                 WHERE created_at >= ?1 AND created_at < ?2
                   AND (branch_id = ?3 OR branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![start, end, branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        let mut net = 0i64;
        for row in rows {
            let (kind, amount) = row.map_err(|e| e.to_string())?;
            match MoneyMoveKind::parse(&kind) {
                Some(MoneyMoveKind::TillToBank) | Some(MoneyMoveKind::BankIn) => net += amount,
                Some(MoneyMoveKind::BankToTill) | Some(MoneyMoveKind::BankOut) => net -= amount,
                None => {}
            }
        }
        Ok(net)
    }

    fn cash_out_between(&self, start: &str, end: &str) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let expenses: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(p.amount_paise), 0) FROM expense_payments p
                 JOIN expenses e ON e.id = p.expense_id
                 WHERE p.pay_method = 'cash'
                   AND e.created_at >= ?1 AND e.created_at < ?2
                   AND (e.branch_id = ?3 OR e.branch_id = '')",
                params![start, end, branch],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let payable: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM payable_ledger
                 WHERE kind = 'settle' AND pay_method = 'cash' AND amount_paise < 0
                   AND created_at >= ?1 AND created_at < ?2",
                params![start, end],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let to_bank: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(amount_paise), 0) FROM money_movements
                 WHERE kind = 'till_to_bank'
                   AND created_at >= ?1 AND created_at < ?2
                   AND (branch_id = ?3 OR branch_id = '')",
                params![start, end, branch],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(expenses + payable + to_bank)
    }

    /// Party-wise outstanding with aging buckets (0–7 / 8–30 / 31+ days).
    pub fn party_aging_report(&self) -> Result<Vec<PartyAgingRow>, String> {
        let parties = self.list_customers()?;
        let now = Local::now().date_naive();
        let mut rows = Vec::new();
        for party in parties {
            if party.balance_paise == 0 {
                continue;
            }
            if party.balance_paise < 0 {
                rows.push(PartyAgingRow {
                    customer_id: party.id,
                    name: party.name,
                    kind_label: party.kind_label,
                    balance_paise: party.balance_paise,
                    days: 0,
                    bucket: "advance".into(),
                });
                continue;
            }
            let oldest: Option<String> = self
                .conn
                .query_row(
                    "SELECT MIN(created_at) FROM credit_ledger
                     WHERE customer_id = ?1 AND amount_paise > 0",
                    params![party.id],
                    |r| r.get::<_, Option<String>>(0),
                )
                .map_err(|e| e.to_string())?;
            let days = oldest
                .as_deref()
                .and_then(|ts| NaiveDate::parse_from_str(&ts[..ts.len().min(10)], "%Y-%m-%d").ok())
                .map(|d| (now - d).num_days().max(0))
                .unwrap_or(0);
            let bucket = if days <= 7 {
                "current"
            } else if days <= 30 {
                "due"
            } else {
                "overdue"
            };
            rows.push(PartyAgingRow {
                customer_id: party.id,
                name: party.name,
                kind_label: party.kind_label,
                balance_paise: party.balance_paise,
                days,
                bucket: bucket.into(),
            });
        }
        rows.sort_by(|a, b| {
            b.days
                .cmp(&a.days)
                .then_with(|| b.balance_paise.cmp(&a.balance_paise))
        });
        Ok(rows)
    }

    pub fn party_aging_text(&self) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let rows = self.party_aging_report()?;
        let mut out = String::from("Party outstanding (aging)\n");
        if rows.is_empty() {
            out.push_str("No balances.\n");
            return Ok(out);
        }
        let mut current = 0i64;
        let mut due = 0i64;
        let mut overdue = 0i64;
        let mut advance = 0i64;
        for row in &rows {
            match row.bucket.as_str() {
                "current" => current += row.balance_paise,
                "due" => due += row.balance_paise,
                "overdue" => overdue += row.balance_paise,
                "advance" => advance += row.balance_paise.abs(),
                _ => {}
            }
            let kind = if row.kind_label.trim().is_empty() {
                String::new()
            } else {
                format!(" · {}", row.kind_label.trim())
            };
            let age = if row.bucket == "advance" {
                "advance".into()
            } else {
                format!("{}d · {}", row.days, row.bucket)
            };
            out.push_str(&format!(
                "{}{} · {} · {}\n",
                row.name,
                kind,
                Money(row.balance_paise).format_localized(&currency, &fiscal),
                age
            ));
        }
        out.push_str(&format!(
            "—\n0–7d {} · 8–30d {} · 31+d {}\nAdvances held {}\n",
            Money(current).format_localized(&currency, &fiscal),
            Money(due).format_localized(&currency, &fiscal),
            Money(overdue).format_localized(&currency, &fiscal),
            Money(advance).format_localized(&currency, &fiscal),
        ));
        Ok(out)
    }

    /// Per-party AR + AP + net (one identity; dual-role peers included once).
    ///
    /// `net_paise = ar − ap`: positive → they owe us overall; negative → we owe them.
    pub fn party_position_report(&self) -> Result<Vec<PartyPositionRow>, String> {
        let parties = self.list_customers()?;
        let mut rows = Vec::new();
        for party in parties {
            let ar = party.balance_paise;
            let ap = self.party_payable_balance(&party.id)?;
            if ar == 0 && ap == 0 {
                continue;
            }
            rows.push(PartyPositionRow {
                customer_id: party.id,
                name: party.name,
                kind_label: party.kind_label,
                ar_paise: ar,
                ap_paise: ap,
                net_paise: ar.saturating_sub(ap),
            });
        }
        rows.sort_by(|a, b| {
            b.net_paise
                .abs()
                .cmp(&a.net_paise.abs())
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(rows)
    }

    pub fn party_position_text(&self) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let rows = self.party_position_report()?;
        let mut out = String::from(
            "Party net position\n",
        );
        if rows.is_empty() {
            out.push_str("No AR/AP balances.\n");
            return Ok(out);
        }
        for row in &rows {
            let kind = if row.kind_label.trim().is_empty() {
                String::new()
            } else {
                format!(" · {}", row.kind_label.trim())
            };
            let who = if row.net_paise > 0 {
                "they owe us"
            } else if row.net_paise < 0 {
                "we owe them"
            } else {
                "squared"
            };
            out.push_str(&format!(
                "{}{} · AR {} · AP {} · net {} ({})\n",
                row.name,
                kind,
                Money(row.ar_paise).format_localized(&currency, &fiscal),
                Money(row.ap_paise).format_localized(&currency, &fiscal),
                Money(row.net_paise.abs()).format_localized(&currency, &fiscal),
                who
            ));
        }
        Ok(out)
    }

    /// Items sold (sum of line quantities) for completed sales in an
    /// inclusive day range — the restaurant period-books volume metric.
    pub fn period_items_sold(&self, from_day: &str, to_day: &str) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let from = format!("{from_day}T00:00:00");
        let to = format!("{to_day}T23:59:59.999999999");
        let total: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(l.qty), 0) FROM sale_lines l
                 JOIN sales s ON s.id = l.sale_id
                 WHERE s.status = 'completed'
                   AND s.created_at >= ?1 AND s.created_at <= ?2
                   AND (s.branch_id = ?3 OR s.branch_id = '')",
                params![from, to, branch],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(total)
    }

    /// Debit / credit style pack: AR (debit to parties) vs AP (credit to parties).
    pub fn debit_credit_report_text(&self) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let rows = self.party_position_report()?;
        // Rows say "they owe us" / "we owe them" — no key line (cluster text,
        // owner 2026-11-14).
        let mut out = String::from("Debit / credit (party books)\n");
        if rows.is_empty() {
            out.push_str("No open balances.\n");
            return Ok(out);
        }
        let mut debit_total = 0i64;
        let mut credit_total = 0i64;
        for row in &rows {
            let kind = if row.kind_label.trim().is_empty() {
                String::new()
            } else {
                format!(" · {}", row.kind_label.trim())
            };
            if row.ar_paise != 0 {
                out.push_str(&format!(
                    "Dr {}{} · {}\n",
                    row.name,
                    kind,
                    Money(row.ar_paise).format_localized(&currency, &fiscal)
                ));
                debit_total += row.ar_paise;
            }
            if row.ap_paise != 0 {
                out.push_str(&format!(
                    "Cr {}{} · {}\n",
                    row.name,
                    kind,
                    Money(row.ap_paise).format_localized(&currency, &fiscal)
                ));
                credit_total += row.ap_paise;
            }
        }
        out.push_str(&format!(
            "—\nTotal debit (AR) {} · Total credit (AP) {}\nNet {}\n",
            Money(debit_total).format_localized(&currency, &fiscal),
            Money(credit_total).format_localized(&currency, &fiscal),
            Money(debit_total.saturating_sub(credit_total)).format_localized(&currency, &fiscal),
        ));
        Ok(out)
    }

    /// Operating balance sheet snapshot (not statutory Schedule III).
    ///
    /// Assets: bank + cash in till + debtors (AR). Liabilities:
    /// creditors (AP). Balancing figure is the residual net position.
    pub fn balance_sheet_text(&self) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let bank = self.bank_balance_paise()?;
        let till = self.till_balance_paise()?;
        let ar = self.outstanding_credit_total()?;
        let ap = self.outstanding_payable_total()?;
        let assets = bank.saturating_add(till).saturating_add(ar);
        let liabilities = ap;
        let net = assets.saturating_sub(liabilities);
        let venue = self.venue_title()?;
        let venue = if venue.trim().is_empty() {
            "Your shop"
        } else {
            venue.trim()
        };
        let today = Local::now().format("%Y-%m-%d").to_string();
        Ok(format!(
            "{venue} — balance sheet (operating)\n\
             As of {today}\n\
             Assets\n\
               Bank {}\n\
               Cash in hand (till) {}\n\
               Debtors (they owe us) {}\n\
               Total assets {}\n\
             Liabilities\n\
               Creditors (we owe them) {}\n\
               Total liabilities {}\n\
             Net position (assets − liabilities) {}\n",
            Money(bank).format_localized(&currency, &fiscal),
            Money(till).format_localized(&currency, &fiscal),
            Money(ar).format_localized(&currency, &fiscal),
            Money(assets).format_localized(&currency, &fiscal),
            Money(ap).format_localized(&currency, &fiscal),
            Money(liabilities).format_localized(&currency, &fiscal),
            Money(net).format_localized(&currency, &fiscal),
        ))
    }

    /// Books for an inclusive date range (`YYYY-MM-DD` … `YYYY-MM-DD`).
    pub fn period_books(&self, from_day: &str, to_day: &str) -> Result<PeriodBooks, String> {
        self.period_books_range(
            &format!("{from_day}T00:00:00"),
            &format!("{to_day}T23:59:59.999999999"),
            from_day,
            to_day,
        )
    }

    /// Books for an explicit created_at window (RFC3339 / store timestamps).
    pub fn period_books_range(
        &self,
        from: &str,
        to: &str,
        label_from: &str,
        label_to: &str,
    ) -> Result<PeriodBooks, String> {
        let from_day = label_from;
        let to_day = label_to;
        let branch = self.active_branch_id()?;
        let mut day = DayTotals::default();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT total_paise, COALESCE(tax_paise, 0), COALESCE(money_lane, 'declared')
                 FROM sales
                 WHERE status = 'completed'
                   AND created_at >= ?1 AND created_at <= ?2
                   AND (branch_id = ?3 OR branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let sales = stmt
            .query_map(params![from, to, branch], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in sales {
            let (total, tax, lane) = row.map_err(|e| e.to_string())?;
            day.sale_count += 1;
            day.revenue_paise += total;
            day.tax_paise += tax;
            match MoneyLane::parse(&lane) {
                MoneyLane::Declared => day.declared_paise += total,
                MoneyLane::Owner => day.owner_lane_paise += total,
            }
        }
        let mut pay_stmt = self
            .conn
            .prepare(
                "SELECT p.pay_method, p.amount_paise
                 FROM sale_payments p
                 JOIN sales s ON s.id = p.sale_id
                 WHERE s.status = 'completed'
                   AND s.created_at >= ?1 AND s.created_at <= ?2
                   AND (s.branch_id = ?3 OR s.branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let pays = pay_stmt
            .query_map(params![from, to, branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in pays {
            let (m, a) = row.map_err(|e| e.to_string())?;
            match PayMethod::parse(&m) {
                Some(PayMethod::Cash) => day.cash_paise += a,
                Some(PayMethod::Upi) => day.upi_paise += a,
                Some(PayMethod::Card) => day.card_paise += a,
                Some(PayMethod::Credit) => day.credit_paise += a,
                _ => {}
            }
        }
        let (expense_count, expenses_paise): (i64, i64) = self
            .conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(amount_paise), 0) FROM expenses
                 WHERE created_at >= ?1 AND created_at <= ?2
                   AND (branch_id = ?3 OR branch_id = '')",
                params![from, to, branch],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        let mut bank_in = 0i64;
        let mut bank_out = 0i64;
        let mut mv = self
            .conn
            .prepare(
                "SELECT kind, amount_paise FROM money_movements
                 WHERE created_at >= ?1 AND created_at <= ?2
                   AND (branch_id = ?3 OR branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let mvs = mv
            .query_map(params![from, to, branch], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in mvs {
            let (kind, amount) = row.map_err(|e| e.to_string())?;
            match MoneyMoveKind::parse(&kind) {
                Some(MoneyMoveKind::TillToBank) | Some(MoneyMoveKind::BankIn) => bank_in += amount,
                Some(MoneyMoveKind::BankToTill) | Some(MoneyMoveKind::BankOut) => bank_out += amount,
                None => {}
            }
        }
        let cogs_paise: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(total_paise), 0) FROM purchases
                 WHERE created_at >= ?1 AND created_at <= ?2
                   AND (branch_id = ?3 OR branch_id = '')",
                params![from, to, branch],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(PeriodBooks {
            from_day: from_day.into(),
            to_day: to_day.into(),
            sale_count: day.sale_count,
            revenue_paise: day.revenue_paise,
            declared_paise: day.declared_paise,
            owner_lane_paise: day.owner_lane_paise,
            cash_paise: day.cash_paise,
            upi_paise: day.upi_paise,
            card_paise: day.card_paise,
            credit_paise: day.credit_paise,
            tax_paise: day.tax_paise,
            cogs_paise,
            expenses_paise,
            expense_count,
            bank_in_paise: bank_in,
            bank_out_paise: bank_out,
            outstanding_credit_paise: self.outstanding_credit_total()?,
            outstanding_payable_paise: self.outstanding_payable_total()?,
        })
    }

    pub fn period_books_text(&self, from_day: &str, to_day: &str) -> Result<String, String> {
        let books = self.period_books(from_day, to_day)?;
        self.format_period_books(&books, from_day, to_day)
    }

    fn format_period_books(
        &self,
        books: &PeriodBooks,
        from_day: &str,
        to_day: &str,
    ) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let tmpl = self.entity_template()?;
        let items_sold = self.period_items_sold(from_day, to_day)?;
        Ok(format!(
            "Period books {from_day} → {to_day}\n\
             Bills: {}\n\
             Items sold {}\n\
             Revenue {}\n\
             COGS {}\n\
             Gross (rev − COGS) {}\n\
             {} {}\n\
             {} {}\n\
             Cash {} · {} {} · Card {}\n\
             {} {}\n\
             Expenses {} ({})\n\
             Net (gross − expenses) {}\n\
             Bank in {} · Bank out {}\n\
             Bank balance now {}\n\
             They owe us (debit / AR) {}\n\
             We owe them (credit / AP) {}\n\
             {}\n",
            books.sale_count,
            items_sold,
            Money(books.revenue_paise).format_localized(&currency, &fiscal),
            Money(books.cogs_paise).format_localized(&currency, &fiscal),
            Money(books.gross_paise()).format_localized(&currency, &fiscal),
            tmpl.lane_declared_label,
            Money(books.declared_paise).format_localized(&currency, &fiscal),
            tmpl.lane_owner_label,
            Money(books.owner_lane_paise).format_localized(&currency, &fiscal),
            Money(books.cash_paise).format_localized(&currency, &fiscal),
            fiscal.digital_pay_label(),
            Money(books.upi_paise).format_localized(&currency, &fiscal),
            Money(books.card_paise).format_localized(&currency, &fiscal),
            fiscal.credit_label(),
            Money(books.credit_paise).format_localized(&currency, &fiscal),
            Money(books.expenses_paise).format_localized(&currency, &fiscal),
            books.expense_count,
            Money(books.net_paise()).format_localized(&currency, &fiscal),
            Money(books.bank_in_paise).format_localized(&currency, &fiscal),
            Money(books.bank_out_paise).format_localized(&currency, &fiscal),
            Money(self.bank_balance_paise()?).format_localized(&currency, &fiscal),
            Money(books.outstanding_credit_paise).format_localized(&currency, &fiscal),
            Money(books.outstanding_payable_paise).format_localized(&currency, &fiscal),
            self.tax_total_caption(&fiscal),
        ))
    }

    fn books_report_tail(&self) -> Result<String, String> {
        let mut out = String::new();
        out.push_str(&self.debit_credit_report_text()?);
        out.push('\n');
        out.push_str(&self.party_aging_text()?);
        out.push('\n');
        out.push_str(&self.payable_aging_text()?);
        out.push('\n');
        out.push_str(&self.party_position_text()?);
        out.push('\n');
        out.push_str(&self.balance_sheet_text()?);
        out.push('\n');
        out.push_str("Recent bank / cashbook\n");
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let moves = self.list_money_movements(8)?;
        if moves.is_empty() {
            out.push_str("No bank posts yet.\n");
        } else {
            for m in moves {
                let label = MoneyMoveKind::parse(&m.kind)
                    .map(|k| k.label())
                    .unwrap_or(m.kind.as_str());
                let day = m.created_at.get(..10).unwrap_or(&m.created_at);
                out.push_str(&format!(
                    "{day} {label} {} {}\n",
                    Money(m.amount_paise).format_localized(&currency, &fiscal),
                    m.note
                ));
            }
        }
        Ok(out)
    }

    /// Reports “Today” for an explicit business-day mode (view lens — not shop meta).
    pub fn books_report_today_for_mode(
        &self,
        mode: crate::business_day::BusinessDayMode,
    ) -> Result<String, String> {
        let win = self.business_day_window_for(mode)?;
        let title = match mode {
            crate::business_day::BusinessDayMode::UntilDayClose => "Today (by Day close)",
            _ => "Today (by midnight)",
        };
        let mut out = format!("=== {title} ===\n");
        let books = self.period_books_range(&win.start, &win.end, &win.label_date, &win.label_date)?;
        out.push_str(&self.format_period_books(&books, &win.label_date, &win.label_date)?);
        out.push('\n');
        out.push_str(&self.books_report_tail()?);
        Ok(out)
    }

    /// Full books pack for Reports: ops + aging + recent bank posts.
    pub fn books_report_text(&self, period: &str) -> Result<String, String> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let (from, to, title) = match period {
            "month" => {
                let from = Local::now().format("%Y-%m-01").to_string();
                (from, today.clone(), "This month")
            }
            _ => (today.clone(), today.clone(), "Today"),
        };
        let mut out = format!("=== {title} ===\n");
        out.push_str(&self.period_books_text(&from, &to)?);
        out.push('\n');
        out.push_str(&self.books_report_tail()?);
        Ok(out)
    }

    /// Party outstanding pack: debit/credit + AR aging + AP aging + net.
    pub fn outstanding_pack_text(&self) -> Result<String, String> {
        let mut out = String::from("=== Outstanding / debit–credit ===\n");
        out.push_str(&self.debit_credit_report_text()?);
        out.push('\n');
        out.push_str(&self.party_aging_text()?);
        out.push('\n');
        out.push_str(&self.payable_aging_text()?);
        out.push('\n');
        out.push_str(&self.party_position_text()?);
        Ok(out)
    }

    pub fn replace_kots_from_sync(&self, kots: &[KotTicket]) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM kot_tickets", [])
            .map_err(|e| e.to_string())?;
        for k in kots {
            self.conn
                .execute(
                    "INSERT INTO kot_tickets(
                        id, sale_id, created_at, status, summary, branch_id, station_id,
                        table_id, total_paise, kot_no, kind, created_by
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        k.id,
                        k.sale_id,
                        k.created_at,
                        k.status.as_str(),
                        k.summary,
                        self.active_branch_id()?,
                        k.station_id,
                        k.table_id,
                        k.total_paise,
                        k.kot_no,
                        if k.kind.is_empty() { "kot" } else { k.kind.as_str() },
                        k.created_by
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn list_products(&self, include_archived: bool) -> Result<Vec<Product>, String> {
        let branch = self.active_branch_id()?;
        let sql = format!(
            "SELECT {PRODUCT_COLUMNS} FROM products
             WHERE (branch_id = ?1 OR branch_id = ''){}
             ORDER BY name",
            if include_archived {
                ""
            } else {
                " AND archived = 0"
            }
        );
        let mut stmt = self.conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], row_to_product)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn get_product(&self, id: &str) -> Result<Option<Product>, String> {
        self.conn
            .query_row(
                &format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE id = ?1"),
                params![id],
                row_to_product,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    /// Items in one category (empty id = uncategorised) for big menus.
    pub fn list_products_in_category(&self, category_id: &str) -> Result<Vec<Product>, String> {
        Ok(self
            .list_products(false)?
            .into_iter()
            .filter(|p| p.category_id == category_id)
            .collect())
    }

    pub fn archive_product(&self, product_id: &str) -> Result<(), String> {
        self.assert_server_writer("Remove items")?;
        let n = self
            .conn
            .execute(
                "UPDATE products SET archived = 1 WHERE id = ?1",
                params![product_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Product not found".into());
        }
        Ok(())
    }

    /// Items taken off the menu (archived). Remove is a reversible archive, so
    /// the row keeps everything it had — price, photo, category, station — and
    /// can come back exactly as it was. App-provided dishes (copied from the
    /// bundled shelf) and the owner's own items are restored the same way; the
    /// shelf itself is read-only art that is never deleted.
    pub fn list_removed_products(&self) -> Result<Vec<Product>, String> {
        Ok(self
            .list_products(true)?
            .into_iter()
            .filter(|p| p.archived)
            .collect())
    }

    /// Put a removed item back on the menu, unchanged.
    pub fn restore_product(&self, product_id: &str) -> Result<(), String> {
        self.assert_server_writer("Restore items")?;
        let n = self
            .conn
            .execute(
                "UPDATE products SET archived = 0 WHERE id = ?1",
                params![product_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Product not found".into());
        }
        Ok(())
    }

    pub fn language_source(&self) -> Result<LanguageSource, String> {
        Ok(match self.meta_get("language_source")?.as_deref() {
            Some(raw) => LanguageSource::parse(raw),
            // Existing installs kept a fixed language before this flag existed.
            None => LanguageSource::User,
        })
    }

    pub fn set_language_source(&self, source: LanguageSource) -> Result<(), String> {
        self.meta_set("language_source", source.as_str())
    }

    pub fn locale_settings(&self) -> Result<LocaleSettings, String> {
        let language = match self.language_source()? {
            LanguageSource::Platform => locale::detect_platform_language(),
            LanguageSource::User => self
                .meta_get("language")?
                .unwrap_or_else(|| "en".into()),
        };
        Ok(LocaleSettings {
            language,
            currency: self.meta_get("currency")?.unwrap_or_else(|| "INR".into()),
        })
    }

    /// Format minor units with the shop currency (defaults to INR — India first).
    pub fn money_display(&self, paise: i64) -> String {
        let code = self
            .locale_settings()
            .map(|l| l.currency)
            .unwrap_or_else(|_| "INR".into());
        Money(paise).format_with(&code)
    }

    pub fn set_locale_settings(&self, settings: &LocaleSettings) -> Result<(), String> {
        self.meta_set("language", &settings.language)?;
        self.meta_set("currency", &settings.currency)?;
        Ok(())
    }

    /// True once the first-run language screen has been confirmed (or the
    /// install already had a role / Owner PIN before that screen existed).
    pub fn language_setup_complete(&self) -> Result<bool, String> {
        if self.meta_get("language_setup_complete")?.as_deref() == Some("1") {
            return Ok(true);
        }
        // Existing installs: do not interrupt shops that already started.
        if self.device_role()?.is_some() || self.owner_setup_complete()? {
            self.meta_set("language_setup_complete", "1")?;
            if self.meta_get("language_source")?.is_none() {
                self.meta_set("language_source", LanguageSource::User.as_str())?;
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Ensure a catalogue language is stored before the first-run picker.
    /// Fresh DBs already get the OS default in `ensure_seed_data`; this is a
    /// safety net if meta was wiped mid-setup.
    pub fn seed_platform_language_if_needed(&self) -> Result<String, String> {
        if self.language_setup_complete()? {
            return Ok(self.locale_settings()?.language);
        }
        let platform = locale::detect_platform_language();
        if self.meta_get("language")?.is_none() {
            let settings = LocaleSettings {
                language: platform.clone(),
                currency: self
                    .meta_get("currency")?
                    .unwrap_or_else(|| "INR".into()),
            };
            self.set_locale_settings(&settings)?;
            return Ok(settings.language);
        }
        // While setup is open, keep the provisional pick in sync with OS when
        // the user has not switched to a fixed language yet.
        Ok(self
            .meta_get("language")?
            .unwrap_or(platform))
    }

    /// Finish first-run language: follow the OS, or lock a catalogue language.
    pub fn complete_language_setup(
        &self,
        source: LanguageSource,
        user_language: Option<&str>,
    ) -> Result<LocaleSettings, String> {
        match source {
            LanguageSource::Platform => {
                let code = locale::detect_platform_language();
                let mut settings = self.locale_settings()?;
                // Cache the current OS language; reads still re-detect while
                // source stays Platform.
                settings.language = code;
                self.set_locale_settings(&settings)?;
                self.set_language_source(LanguageSource::Platform)?;
            }
            LanguageSource::User => {
                let code = user_language
                    .map(str::trim)
                    .filter(|c| locale::language_by_code(c).is_some())
                    .unwrap_or("en");
                let mut settings = self.locale_settings()?;
                settings.language = code.into();
                self.set_locale_settings(&settings)?;
                self.set_language_source(LanguageSource::User)?;
            }
        }
        self.meta_set("language_setup_complete", "1")?;
        self.locale_settings()
    }

    /// Switch to a fixed catalogue language (Settings / first-run list).
    pub fn set_user_language(&self, code: &str) -> Result<LocaleSettings, String> {
        let code = if locale::language_by_code(code).is_some() {
            code.trim()
        } else {
            return Err("Unknown language".into());
        };
        let mut settings = self.locale_settings()?;
        settings.language = code.into();
        self.set_locale_settings(&settings)?;
        self.set_language_source(LanguageSource::User)?;
        self.locale_settings()
    }

    /// Follow the device language from now on.
    pub fn set_platform_language(&self) -> Result<LocaleSettings, String> {
        let code = locale::detect_platform_language();
        let mut settings = self.locale_settings()?;
        settings.language = code;
        self.set_locale_settings(&settings)?;
        self.set_language_source(LanguageSource::Platform)?;
        self.locale_settings()
    }

    // ------------------------------------------------------------- fiscal

    /// Country wording + tax mode for this shop. Kept beside `LocaleSettings`
    /// rather than inside it: a seller in Dubai may well want an English UI
    /// with AED prices and the UAE VAT pack, in any combination.
    pub fn fiscal_settings(&self) -> Result<FiscalSettings, String> {
        let country = self
            .meta_get("country_code")?
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| fiscal::DEFAULT_COUNTRY.to_string());
        let profile = fiscal::country_or_generic(&country);
        let or_pack = |key: &str, fallback: &str| -> Result<String, String> {
            Ok(self
                .meta_get(key)?
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| fallback.to_string()))
        };
        Ok(FiscalSettings {
            country_code: profile.code.to_string(),
            tax_pricing: TaxPricing::parse(&or_pack(
                "tax_pricing",
                profile.tax_pricing.as_str(),
            )?),
            tax_label: or_pack("tax_label", profile.tax_name)?,
            business_tax_id: self.meta_get("business_tax_id")?.unwrap_or_default(),
            business_id_label: or_pack("business_id_label", profile.business_id_label)?,
            digital_pay_label: or_pack("digital_pay_label", profile.digital_pay_label)?,
            credit_label: or_pack("credit_label", profile.credit_label)?,
            date_order: fiscal::normalize_date_order(&or_pack(
                "date_order",
                profile.date_order,
            )?)
            .to_string(),
            time_format: fiscal::normalize_time_format(
                &self
                    .meta_get("time_format")?
                    .unwrap_or_else(|| "24h".into()),
            )
            .to_string(),
            decimal_sep: or_pack("decimal_sep", profile.decimal_sep)?,
            // A space and an empty string are both real grouping choices, so
            // this one is read verbatim and only falls back when unset.
            thousands_sep: self
                .meta_get("thousands_sep")?
                .unwrap_or_else(|| profile.thousands_sep.to_string()),
            service_charge_bps: self
                .meta_get("service_charge_bps")?
                .and_then(|v| v.trim().parse::<i64>().ok())
                .unwrap_or(0)
                .clamp(0, 10_000),
        })
    }

    pub fn set_fiscal_settings(&self, settings: &FiscalSettings) -> Result<(), String> {
        self.assert_server_writer("Change tax settings")?;
        self.write_fiscal_settings(settings)
    }

    fn write_fiscal_settings(&self, settings: &FiscalSettings) -> Result<(), String> {
        self.meta_set("country_code", settings.country_code.trim())?;
        self.meta_set("tax_pricing", settings.tax_pricing.as_str())?;
        self.meta_set("tax_label", settings.tax_label.trim())?;
        self.meta_set("business_tax_id", settings.business_tax_id.trim())?;
        self.meta_set("business_id_label", settings.business_id_label.trim())?;
        self.meta_set("digital_pay_label", settings.digital_pay_label.trim())?;
        self.meta_set("credit_label", settings.credit_label.trim())?;
        self.meta_set(
            "date_order",
            fiscal::normalize_date_order(settings.date_order.trim()),
        )?;
        self.meta_set(
            "time_format",
            fiscal::normalize_time_format(settings.time_format.trim()),
        )?;
        self.meta_set("decimal_sep", settings.decimal_sep())?;
        self.meta_set("thousands_sep", settings.thousands_sep())?;
        self.meta_set(
            "service_charge_bps",
            &settings.service_charge_bps.clamp(0, 10_000).to_string(),
        )?;
        Ok(())
    }

    /// Owner-facing date/time appearance (Settings). Internal stamps stay RFC3339.
    pub fn set_datetime_appearance(
        &self,
        date_order: &str,
        time_format: &str,
    ) -> Result<FiscalSettings, String> {
        self.assert_server_writer("Change date and time appearance")?;
        let mut settings = self.fiscal_settings()?;
        settings.date_order = fiscal::normalize_date_order(date_order).to_string();
        settings.time_format = fiscal::normalize_time_format(time_format).to_string();
        self.set_fiscal_settings(&settings)?;
        Ok(settings)
    }

    /// Switch this shop to another country pack.
    ///
    /// Rates are **upserted by code**, so official rates are refreshed in
    /// place. Rates the old pack brought in are retired rather than deleted —
    /// and a rate an item still points at is never retired, so no historical
    /// bill or live menu entry loses its tax. Currency and language move to
    /// the country's defaults too, because a seller changing country is almost
    /// always changing shop, not just tax wording; both stay editable on the
    /// same Settings screen afterwards. The neutral `XX` pack leaves currency
    /// and language alone.
    pub fn apply_country_pack(&self, code: &str) -> Result<FiscalSettings, String> {
        self.assert_server_writer("Change the country pack")?;
        let profile = fiscal::country_by_code(code)
            .ok_or_else(|| format!("Unknown country code \"{}\"", code.trim()))?;
        let business_tax_id = self.meta_get("business_tax_id")?.unwrap_or_default();
        let previous = self.fiscal_settings()?;
        let mut settings = FiscalSettings::from_profile(profile, business_tax_id);
        // A service charge is the house's own rule, so it survives a country
        // switch the way the business id does. Clock appearance (12h/24h) is
        // also a shop preference — date order follows the new country pack.
        settings.service_charge_bps = previous.service_charge_bps;
        settings.time_format = previous.time_format;
        self.set_fiscal_settings(&settings)?;
        if !profile.default_currency.is_empty() {
            let mut locale = self.locale_settings()?;
            locale.currency = profile.default_currency.to_string();
            if !profile.default_language.is_empty() {
                locale.language = profile.default_language.to_string();
            }
            self.set_locale_settings(&locale)?;
        }
        let branch_id = self.active_branch_id()?;
        let keep: Vec<String> = profile
            .default_rates
            .iter()
            .map(|s| s.code.to_string())
            .collect();
        for rate in self.list_tax_rates()? {
            if keep.iter().any(|c| c.eq_ignore_ascii_case(&rate.code)) {
                continue;
            }
            let in_use: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM products WHERE tax_rate_id = ?1",
                    params![rate.id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if in_use == 0 {
                self.conn
                    .execute(
                        "UPDATE tax_rates SET active = 0 WHERE id = ?1",
                        params![rate.id],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        self.seed_tax_rates(&branch_id, profile)?;
        Ok(settings)
    }

    /// Override inclusive/exclusive without leaving the country pack — some
    /// shops price against the local norm (a UK caterer quoting net, say).
    pub fn set_tax_pricing(&self, pricing: TaxPricing) -> Result<(), String> {
        self.assert_server_writer("Change tax pricing")?;
        self.meta_set("tax_pricing", pricing.as_str())
    }

    /// House service charge in basis points (0 turns it off).
    pub fn set_service_charge_bps(&self, bps: i64) -> Result<(), String> {
        self.assert_server_writer("Change the service charge")?;
        self.meta_set("service_charge_bps", &bps.clamp(0, 10_000).to_string())
    }

    pub fn set_business_tax_id(&self, id: &str) -> Result<(), String> {
        self.assert_server_writer("Set the business id")?;
        self.meta_set("business_tax_id", id.trim())
    }

    /// Rates a seller can pick right now. Rates retired by a country switch
    /// stay in the table (old items keep resolving) but drop out of here.
    pub fn list_tax_rates(&self) -> Result<Vec<TaxRate>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, COALESCE(code, ''), bps, active,
                        COALESCE(picker_enabled, 1)
                 FROM tax_rates
                 WHERE (branch_id = ?1 OR branch_id = '') AND active = 1
                 ORDER BY bps, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                Ok(TaxRate {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    code: row.get(2)?,
                    bps: row.get(3)?,
                    active: row.get::<_, i64>(4)? != 0,
                    picker_enabled: row.get::<_, i64>(5).unwrap_or(1) != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn add_tax_rate(&self, name: &str, code: &str, bps: i64) -> Result<TaxRate, String> {
        self.assert_server_writer("Add tax rates")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Tax rate name required".into());
        }
        if !(0..=10_000).contains(&bps) {
            return Err("Tax rate must be between 0% and 100%".into());
        }
        let branch = self.active_branch_id()?;
        let code = code.trim().to_string();
        if !code.is_empty()
            && let Some(existing) = self
                .list_tax_rates()?
                .into_iter()
                .find(|r| r.code.eq_ignore_ascii_case(&code))
            {
                return Ok(existing);
            }
        let rate = TaxRate {
            id: new_id(),
            name: name.to_string(),
            code,
            bps,
            active: true,
            picker_enabled: true,
        };
        self.conn
            .execute(
                "INSERT INTO tax_rates(id, branch_id, name, code, bps, active)
                 VALUES(?1, ?2, ?3, ?4, ?5, 1)",
                params![rate.id, branch, rate.name, rate.code, rate.bps],
            )
            .map_err(|e| e.to_string())?;
        Ok(rate)
    }

    /// Client cache: adopt the Server's rate table and country wording so a
    /// terminal prints the same tax lines as the till it sells through.
    pub fn replace_fiscal_from_sync(
        &self,
        settings: &FiscalSettings,
        rates: &[TaxRate],
    ) -> Result<(), String> {
        self.write_fiscal_settings(settings)?;
        if rates.is_empty() {
            return Ok(());
        }
        let branch = self.active_branch_id()?;
        self.conn
            .execute("DELETE FROM tax_rates WHERE branch_id = ?1", params![branch])
            .map_err(|e| e.to_string())?;
        for r in rates {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO tax_rates(id, branch_id, name, code, bps, active)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                    params![r.id, branch, r.name, r.code, r.bps, r.active as i64],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Point an item at a rate. `tax_bps` is mirrored onto the product row so
    /// selling, reporting and sync never need the rate table to be present.
    pub fn set_product_tax_rate(&self, product_id: &str, rate_id: &str) -> Result<(), String> {
        self.assert_server_writer("Change item tax")?;
        let rate_id = rate_id.trim();
        if rate_id.is_empty() {
            self.conn
                .execute(
                    "UPDATE products SET tax_rate_id = '', tax_bps = 0 WHERE id = ?1",
                    params![product_id],
                )
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let rate = self
            .list_tax_rates()?
            .into_iter()
            .find(|r| r.id == rate_id)
            .ok_or_else(|| "Tax rate not found".to_string())?;
        self.conn
            .execute(
                "UPDATE products SET tax_rate_id = ?1, tax_bps = ?2 WHERE id = ?3",
                params![rate.id, rate.bps, product_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Resolve seller input on the Items screen to a rate: an existing name or
    /// code first, then a typed percent, creating `{n}%` when it is new.
    pub fn resolve_tax_rate(&self, typed: &str) -> Result<Option<TaxRate>, String> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Ok(None);
        }
        let rates = self.list_tax_rates()?;
        // "GST 18%" matches a rate name; "18%" and "18" match its code.
        let bare = typed.trim_end_matches('%').trim();
        if let Some(hit) = rates.iter().find(|r| r.matches(typed) || r.matches(bare)) {
            return Ok(Some(hit.clone()));
        }
        let typed = bare;
        let bps = crate::locale::parse_percent_bps(typed)
            .map_err(|_| format!("No tax rate named \"{typed}\" — type a name or a percent"))?;
        if !(0..=10_000).contains(&bps) {
            return Err("Tax % must be between 0 and 100".into());
        }
        if let Some(hit) = rates.into_iter().find(|r| r.bps == bps) {
            return Ok(Some(hit));
        }
        let label = self.fiscal_settings()?.tax_label().to_string();
        Ok(Some(self.add_tax_rate(
            &format!("{label} {typed}%"),
            typed,
            bps,
        )?))
    }

    /// Tax this draft carries under the shop's current pricing mode, plus the
    /// total that will actually be collected.
    fn resolve_draft_tax(&self, draft: &SaleDraft) -> Result<(i64, i64, FiscalSettings), String> {
        let fiscal_settings = self.fiscal_settings()?;
        let pricing = fiscal_settings.tax_pricing;
        let mut tax_paise = 0i64;
        for line in &draft.lines {
            let bps = self
                .get_product(&line.product_id)?
                .map(|p| p.tax_bps)
                .unwrap_or(0);
            tax_paise =
                tax_paise.saturating_add(fiscal::tax_on_amount(line.line_total_paise, bps, pricing));
        }
        let total_paise = fiscal::gross_with_tax(draft.total_paise, tax_paise, pricing)
            .saturating_add(fiscal_settings.service_on(draft.lines_total_paise));
        Ok((tax_paise, total_paise, fiscal_settings))
    }

    /// What this cart will actually be charged, tax and any house service
    /// charge included. Inclusive shops get the quoted total back; exclusive
    /// shops get it plus tax.
    pub fn preview_sale_total(&self, draft: &SaleDraft) -> Result<i64, String> {
        Ok(self.resolve_draft_tax(draft)?.1)
    }

    /// Staff id kept unlocked across process restarts / hot-reload rebuilds.
    /// Cleared only when the seller explicitly locks the app.
    pub fn set_active_session_staff_id(&self, staff_id: Option<&str>) -> Result<(), String> {
        match staff_id {
            Some(id) if !id.is_empty() => self.meta_set("active_session_staff_id", id),
            _ => self.meta_set("active_session_staff_id", ""),
        }
    }

    fn meta_get(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    fn meta_set(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![key, value],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// `server` (this device holds the books) | `client` (extra till).
    pub fn device_role(&self) -> Result<Option<String>, String> {
        self.meta_get("device_role")
    }

    pub fn set_device_role(&self, role: &str) -> Result<(), String> {
        match role {
            "server" | "client" => self.meta_set("device_role", role),
            _ => Err("device_role must be server or client".into()),
        }
    }

    /// Last Lock chip: Owner vs Staff. `None` = never chosen on this device —
    /// UI defaults Client→Staff, Server→Owner.
    pub fn lock_role_prefer_owner(&self) -> Result<Option<bool>, String> {
        Ok(match self.meta_get("lock_prefer_owner")?.as_deref() {
            Some("1") => Some(true),
            Some("0") => Some(false),
            _ => None,
        })
    }

    pub fn set_lock_role_prefer_owner(&self, as_owner: bool) -> Result<(), String> {
        self.meta_set("lock_prefer_owner", if as_owner { "1" } else { "0" })
    }

    /// Extra tills may pair on LAN. Default off until the owner allows them.
    pub fn extra_tills_allowed(&self) -> Result<bool, String> {
        if self.is_client_device()? {
            return Ok(false);
        }
        Ok(self
            .meta_get("extra_tills_allowed")?
            .as_deref()
            .map(str::trim)
            == Some("1"))
    }

    pub fn set_extra_tills_allowed(
        &self,
        allowed: bool,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change extra tills")?;
        if !actor.is_owner() {
            return Err("Only the Owner can change extra tills".into());
        }
        if allowed && self.is_setup_copy() {
            return Err(setup::MSG_COPY_NO_TILLS.into());
        }
        self.meta_set("extra_tills_allowed", if allowed { "1" } else { "0" })
    }

    /// In-app venue name (lock screen, bills). Empty → neutral "Your shop"
    /// in UI. Does not change OS / Play Store app name. A local server's
    /// generated label ("Server af76697b") is not a restaurant's name: older
    /// books that took it as one read as unnamed.
    pub fn venue_title(&self) -> Result<String, String> {
        let title = self.meta_get("venue_title")?.unwrap_or_default();
        Ok(if is_generated_server_label(&title) { String::new() } else { title })
    }

    /// The name other devices list this restaurant by when they look for
    /// it: its own name, else the business name it saved ("" = neither; the
    /// list then shows the app name and the address).
    pub fn listing_name(&self) -> Result<String, String> {
        let venue = self.venue_title()?;
        if venue.trim().is_empty() {
            self.saved_org_name()
        } else {
            Ok(venue)
        }
    }

    pub fn set_venue_title(&self, title: &str) -> Result<(), String> {
        self.meta_set("venue_title", title.trim())
    }

    /// Optional custom mark: `custom:filename` under brand_images/. None → no in-app icon.
    pub fn venue_icon_key(&self) -> Result<Option<String>, String> {
        Ok(self
            .meta_get("venue_icon_key")?
            .filter(|s| !s.trim().is_empty()))
    }

    pub fn set_venue_icon_key(&self, key: Option<&str>) -> Result<(), String> {
        match key.map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) => self.meta_set("venue_icon_key", k),
            None => self.meta_set("venue_icon_key", ""),
        }
    }

    /// User-arranged sidebar / bottom-bar order (CSV of nav tab keys).
    /// Stored in the books so the arrangement survives reinstall and
    /// follows the shop's data, not one binary install.
    pub fn nav_order_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_nav_order")
    }

    pub fn set_nav_order_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_nav_order", csv)
    }

    /// Floor area tab order on this device (CSV of area names). Empty area
    /// (unnamed tables) is stored as an empty field between commas.
    pub fn floor_area_order_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_floor_area_order")
    }

    pub fn set_floor_area_order_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_floor_area_order", csv)
    }

    /// Nav peers the shop hid from the side rail / bottom bar (CSV of keys).
    pub fn nav_hidden_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_nav_hidden")
    }

    pub fn set_nav_hidden_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_nav_hidden", csv)
    }

    /// Order-desk Kitchen dropdown: station ids in drag priority order (CSV).
    pub fn kot_station_priority_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_kot_station_priority")
    }

    /// Order-desk Kitchen dropdown ↑↓ order. Device-local UI meta — extra
    /// tills must write their own SQLite (assert_server_writer used to make
    /// every Client save fail, so the dropdown forgot the last pick after
    /// Send KOT / reload).
    pub fn set_kot_station_priority_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_kot_station_priority", csv)
    }

    /// Last kitchen station id applied for unassigned dishes (survives next ticket).
    pub fn kot_station_default(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_kot_station_default")
    }

    pub fn set_kot_station_default(&self, station_id: &str) -> Result<(), String> {
        self.meta_set("ui_kot_station_default", station_id.trim())
    }

    /// Checked kitchen stations in the Order Kitchen dropdown (CSV of ids).
    pub fn kot_stations_selected_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_kot_stations_selected")
    }

    pub fn set_kot_stations_selected_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_kot_stations_selected", csv)
    }

    /// Snackbar auto-dismiss seconds for this signed-in user (default 10).
    pub fn snack_secs(&self, user_key: &str) -> Result<f64, String> {
        let raw = self.amount_vis_meta("ui_snack_secs", user_key)?;
        Ok(raw
            .and_then(|s| s.parse::<f64>().ok())
            .map(crate::snack::SnackKind::clamp_secs)
            .unwrap_or(crate::snack::SnackKind::DEFAULT_SECS))
    }

    pub fn set_snack_secs(&self, user_key: &str, secs: f64) -> Result<(), String> {
        let secs = crate::snack::SnackKind::clamp_secs(secs);
        self.meta_set(&format!("ui_snack_secs:{user_key}"), &format!("{secs}"))
    }

    /// The nav item (its key) this person last had selected on this
    /// device — Unlock brings them back to it. `user_key` = `"owner"` or a
    /// staff id; nothing saved = their first unlock here.
    pub fn last_nav_key(&self, user_key: &str) -> Result<Option<String>, String> {
        Ok(self
            .meta_get(&format!("ui_last_nav:{user_key}"))?
            .filter(|k| !k.trim().is_empty()))
    }

    pub fn set_last_nav_key(&self, user_key: &str, key: &str) -> Result<(), String> {
        self.meta_set(&format!("ui_last_nav:{user_key}"), key)
    }

    /// Per-user amount visibility (`user_key` = `"owner"` or a staff id).
    /// Global across screens for that user; not shared with other users.
    fn amount_vis_meta(&self, kind: &str, user_key: &str) -> Result<Option<String>, String> {
        let keyed = self.meta_get(&format!("{kind}:{user_key}"))?;
        if keyed.is_some() {
            return Ok(keyed);
        }
        // One-time legacy fallback (pre–per-user keys).
        self.meta_get(kind)
    }

    /// Figures this user hid while the screen eye is **showing**.
    pub fn amount_keys_hidden_csv(&self, user_key: &str) -> Result<Option<String>, String> {
        self.amount_vis_meta("ui_amount_keys_hidden", user_key)
    }

    pub fn set_amount_keys_hidden_csv(&self, user_key: &str, csv: &str) -> Result<(), String> {
        self.meta_set(&format!("ui_amount_keys_hidden:{user_key}"), csv)
    }

    /// Figures this user keeps **visible** while the screen eye is **hiding**.
    pub fn amount_keys_peek_csv(&self, user_key: &str) -> Result<Option<String>, String> {
        self.amount_vis_meta("ui_amount_keys_peek", user_key)
    }

    pub fn set_amount_keys_peek_csv(&self, user_key: &str, csv: &str) -> Result<(), String> {
        self.meta_set(&format!("ui_amount_keys_peek:{user_key}"), csv)
    }

    /// Screen-level amount eye for this user (applies on every screen).
    /// True → all money values hide except keys in [`Self::amount_keys_peek_csv`].
    /// False → apply [`Self::amount_keys_hidden_csv`] per figure. Missing → false.
    pub fn amounts_screen_hidden(&self, user_key: &str) -> Result<bool, String> {
        Ok(matches!(
            self.amount_vis_meta("ui_amounts_screen_hidden", user_key)?
                .as_deref(),
            Some("1") | Some("true") | Some("yes")
        ))
    }

    pub fn set_amounts_screen_hidden(&self, user_key: &str, hidden: bool) -> Result<(), String> {
        self.meta_set(
            &format!("ui_amounts_screen_hidden:{user_key}"),
            if hidden { "1" } else { "0" },
        )
    }

    /// Books home accordion: CSV of open section keys (`today`, `bills`, …).
    /// Empty / missing → all collapsed.
    pub fn books_sections_csv(&self) -> Result<Option<String>, String> {
        self.meta_get("ui_books_sections")
    }

    pub fn set_books_sections_csv(&self, csv: &str) -> Result<(), String> {
        self.meta_set("ui_books_sections", csv)
    }

    /// Whether ₹0 item prices and ₹0 bills (and a matching ₹0 tender) are
    /// allowed. Default **on** — complimentary / owner-wish free covers, and
    /// free menu items, still write a completed sale so Frequent can rank them.
    pub fn allow_zero_sales(&self) -> Result<bool, String> {
        Ok(!matches!(
            self.meta_get("allow_zero_sales")?.as_deref(),
            Some("0") | Some("false") | Some("off")
        ))
    }

    pub fn set_allow_zero_sales(
        &self,
        allow: bool,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Zero-value sales setting")?;
        if !actor.is_owner() {
            return Err("Only the Owner can change zero-value sales".into());
        }
        self.meta_set("allow_zero_sales", if allow { "1" } else { "0" })?;
        Ok(())
    }

    /// Client cache after the shop accepted `SetZeroSales` (or a snapshot).
    pub fn set_allow_zero_sales_from_sync(&self, allow: bool) -> Result<(), String> {
        self.meta_set("allow_zero_sales", if allow { "1" } else { "0" })
    }

    /// Frequent-items strip: how many calendar days of completed sales to
    /// rank, and how many dishes to show. Defaults: 1 day, 24 items.
    pub fn frequent_config(&self) -> Result<(u32, u32), String> {
        let days = self
            .meta_get("frequent_days")?
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&d| (1..=90).contains(&d))
            .unwrap_or(1);
        let limit = self
            .meta_get("frequent_limit")?
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&n| (1..=100).contains(&n))
            .unwrap_or(24);
        Ok((days, limit))
    }

    pub fn set_frequent_config(
        &self,
        days: u32,
        limit: u32,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Frequent items settings")?;
        if !(1..=90).contains(&days) {
            return Err("Period must be 1–90 days".into());
        }
        if !(1..=100).contains(&limit) {
            return Err("Show between 1 and 100 items".into());
        }
        self.meta_set("frequent_days", &days.to_string())?;
        self.meta_set("frequent_limit", &limit.to_string())?;
        let _ = actor;
        Ok(())
    }

    /// Product ids ranked by quantity sold in completed bills over the last
    /// `days` (including today), capped at `limit`. Most frequent first.
    pub fn frequent_product_ids(&self, days: u32, limit: u32) -> Result<Vec<String>, String> {
        let days = days.max(1);
        let limit = limit.max(1) as i64;
        let start = (Local::now().date_naive() - chrono::Duration::days((days as i64) - 1))
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .earliest()
            .map(|t| t.to_rfc3339())
            .unwrap_or_else(|| Local::now().to_rfc3339());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT sl.product_id,
                        SUM(CASE WHEN sl.qty_milli > 0 THEN sl.qty_milli ELSE sl.qty * 1000 END) AS sold
                   FROM sale_lines sl
                   JOIN sales s ON s.id = sl.sale_id
                  WHERE s.status = 'completed'
                    AND s.created_at >= ?1
                    AND sl.product_id != ''
                  GROUP BY sl.product_id
                  ORDER BY sold DESC
                  LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![start, limit], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn brand_images_dir(&self) -> Result<PathBuf, String> {
        let dir = self
            .path
            .parent()
            .unwrap_or(Path::new("."))
            .join("brand_images");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// Longest edge the shop mark is stored at: it shows small in the app
    /// and on a slip (576 dots across at most).
    pub const VENUE_ICON_MAX_EDGE: u32 = 512;

    /// The shop mark from picture bytes (an app template's logo). Same file
    /// and key as [`Self::import_venue_icon`], so a picked logo replaces it.
    pub fn set_venue_icon_bytes(&self, bytes: &[u8]) -> Result<String, String> {
        let file_name = "venue_icon.webp";
        let dest = self.brand_images_dir()?.join(file_name);
        crate::media::encode_bytes_as_webp_fit(bytes, &dest, Self::VENUE_ICON_MAX_EDGE)?;
        let key = format!("custom:{file_name}");
        self.set_venue_icon_key(Some(&key))?;
        Ok(key)
    }

    pub fn import_venue_icon(&self, source: &Path) -> Result<String, String> {
        let dir = self.brand_images_dir()?;
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp (stored as WebP)".into());
        }
        let file_name = "venue_icon.webp".to_string();
        let dest = dir.join(&file_name);
        media::write_image_as_webp(source, &dest)?;
        let key = format!("custom:{file_name}");
        self.set_venue_icon_key(Some(&key))?;
        Ok(key)
    }

    /// Print-face stamp image key (`custom:print_stamp.webp`). None → no stamp.
    pub fn print_stamp_key(&self) -> Result<Option<String>, String> {
        Ok(self
            .meta_get("print_stamp_key")?
            .filter(|s| !s.trim().is_empty()))
    }

    pub fn set_print_stamp_key(&self, key: Option<&str>) -> Result<(), String> {
        match key.map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) => self.meta_set("print_stamp_key", k),
            None => self.meta_set("print_stamp_key", ""),
        }
    }

    /// Static payment / UPI QR image for bill faces (`custom:payment_qr.webp`).
    /// Complements the dynamic amount QR from Settings → UPI VPA.
    pub fn payment_qr_key(&self) -> Result<Option<String>, String> {
        Ok(self
            .meta_get("payment_qr_key")?
            .filter(|s| !s.trim().is_empty()))
    }

    pub fn set_payment_qr_key(&self, key: Option<&str>) -> Result<(), String> {
        match key.map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) => self.meta_set("payment_qr_key", k),
            None => self.meta_set("payment_qr_key", ""),
        }
    }

    fn brand_image_path_for_key(&self, key: &str) -> Option<PathBuf> {
        let file = key.strip_prefix("custom:")?;
        let path = self.brand_images_dir().ok()?.join(file);
        path.is_file().then_some(path)
    }

    pub fn print_stamp_path(&self) -> Result<Option<PathBuf>, String> {
        Ok(self
            .print_stamp_key()?
            .as_deref()
            .and_then(|k| self.brand_image_path_for_key(k)))
    }

    pub fn payment_qr_path(&self) -> Result<Option<PathBuf>, String> {
        Ok(self
            .payment_qr_key()?
            .as_deref()
            .and_then(|k| self.brand_image_path_for_key(k)))
    }

    fn import_brand_image_named(&self, source: &Path, file_name: &str) -> Result<String, String> {
        let dir = self.brand_images_dir()?;
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp (stored as WebP)".into());
        }
        let dest = dir.join(file_name);
        media::write_image_as_webp(source, &dest)?;
        Ok(format!("custom:{file_name}"))
    }

    /// The bill's Logo picture (`brand_images/bill_logo.webp`, lossless).
    /// `None` when there is none or it does not read as a picture.
    pub fn bill_logo_image(&self) -> Result<Option<crate::print_share::BillLogoImage>, String> {
        let Some(key) = self.meta_get("bill_logo_key")?.filter(|s| !s.trim().is_empty()) else {
            return Ok(None);
        };
        let Some(path) = self.brand_image_path_for_key(&key) else {
            return Ok(None);
        };
        let bytes = fs::read(&path).map_err(|e| e.to_string())?;
        Ok(crate::print_share::BillLogoImage::from_bytes(bytes))
    }

    /// Keep `source` as the bill's Logo picture. Pictures larger than 2048
    /// px on a side are shrunk to it (still 2.6× the widest 210 mm logo
    /// at 7.2 dots per mm); smaller ones are kept as they are.
    pub fn import_bill_logo(&self, source: &Path) -> Result<String, String> {
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp (stored as WebP)".into());
        }
        let dest = self.brand_images_dir()?.join("bill_logo.webp");
        media::write_image_as_webp_fit(source, &dest, 2048)?;
        let key = "custom:bill_logo.webp";
        self.meta_set("bill_logo_key", key)?;
        Ok(key.into())
    }

    /// No Logo picture: the key and the file go.
    pub fn clear_bill_logo(&self) -> Result<(), String> {
        if let Some(path) = self
            .meta_get("bill_logo_key")?
            .and_then(|k| self.brand_image_path_for_key(&k))
        {
            let _ = fs::remove_file(path);
        }
        self.meta_set("bill_logo_key", "")
    }

    pub fn import_print_stamp(&self, source: &Path) -> Result<String, String> {
        let key = self.import_brand_image_named(source, "print_stamp.webp")?;
        self.set_print_stamp_key(Some(&key))?;
        Ok(key)
    }

    pub fn import_payment_qr(&self, source: &Path) -> Result<String, String> {
        let key = self.import_brand_image_named(source, "payment_qr.webp")?;
        self.set_payment_qr_key(Some(&key))?;
        Ok(key)
    }

    /// Data-URI `<img>` blocks for stamp + static payment QR when set (LAN
    /// guest display / HTML bill faces). Empty string when neither is set.
    pub fn print_brand_kit_html(&self) -> Result<String, String> {
        let mut parts = String::new();
        if let Some(path) = self.print_stamp_path()?
            && let Ok(bytes) = fs::read(&path) {
                parts.push_str(&format!(
                    "<p class=\"brand-stamp\"><img alt=\"Stamp\" src=\"data:image/webp;base64,{}\"/></p>",
                    ops::base64_encode(&bytes)
                ));
            }
        if let Some(path) = self.payment_qr_path()?
            && let Ok(bytes) = fs::read(&path) {
                parts.push_str(&format!(
                    "<p class=\"brand-pay-qr\"><img alt=\"Payment QR\" src=\"data:image/webp;base64,{}\"/></p>",
                    ops::base64_encode(&bytes)
                ));
            }
        Ok(parts)
    }

    // ---------------------------------------------------------------- org / branches

    pub fn org_id(&self) -> Result<String, String> {
        Ok(self.meta_get("org_id")?.unwrap_or_default())
    }

    /// The business name for reports and roll-ups: the one the owner saved,
    /// else the shop's own name, else [`DEFAULT_ORG_NAME`].
    pub fn org_name(&self) -> Result<String, String> {
        let saved = self.saved_org_name()?;
        if !saved.is_empty() {
            return Ok(saved);
        }
        let venue = self.venue_title()?;
        Ok(if venue.trim().is_empty() { DEFAULT_ORG_NAME.into() } else { venue })
    }

    /// The business name exactly as the owner saved it ("" = never saved).
    /// Books made before nothing was written for the owner hold
    /// [`DEFAULT_ORG_NAME`] — that was never theirs, so it reads as unsaved.
    pub fn saved_org_name(&self) -> Result<String, String> {
        let name = self.meta_get("org_name")?.unwrap_or_default();
        let name = name.trim();
        Ok(if name.is_empty() || name == DEFAULT_ORG_NAME || is_generated_server_label(name) {
            String::new()
        } else {
            name.to_string()
        })
    }

    pub fn set_org_name(&self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Business name required".into());
        }
        self.meta_set("org_name", name)
    }

    /// Sync / re-pair may clear the business name when the Server has none.
    pub fn set_org_name_from_sync(&self, name: &str) -> Result<(), String> {
        self.meta_set("org_name", name.trim())
    }

    /// Branch this device is selling for. Every row written from here is tagged
    /// with it so one org can hold many shops in one schema.
    pub fn active_branch_id(&self) -> Result<String, String> {
        Ok(self.meta_get("active_branch_id")?.unwrap_or_default())
    }

    pub fn set_active_branch_id(&self, branch_id: &str) -> Result<(), String> {
        self.assert_server_writer("Switch branch")?;
        let branch_id = branch_id.trim();
        let found: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM branches WHERE id = ?1 AND active = 1",
                params![branch_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if found == 0 {
            return Err("Branch not found".into());
        }
        self.meta_set("active_branch_id", branch_id)
    }

    pub fn list_branches(&self) -> Result<Vec<Branch>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, org_id, name, code, active, is_this_device,
                        COALESCE(last_snapshot_json, ''), COALESCE(last_sync_at, '')
                 FROM branches
                 ORDER BY is_this_device DESC, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Branch {
                    id: row.get(0)?,
                    org_id: row.get(1)?,
                    name: row.get(2)?,
                    code: row.get(3)?,
                    active: row.get::<_, i64>(4)? != 0,
                    is_this_device: row.get::<_, i64>(5)? != 0,
                    last_snapshot_json: row.get(6)?,
                    last_sync_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn active_branch(&self) -> Result<Branch, String> {
        let id = self.active_branch_id()?;
        self.list_branches()?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or_else(|| "Active branch missing".to_string())
    }

    /// Add a sibling outlet. `is_this_device` stays 0 — only one branch sells
    /// from this device; others report in via snapshots.
    pub fn add_branch(&self, name: &str, code: &str) -> Result<Branch, String> {
        self.assert_server_writer("Add branches")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Branch name required".into());
        }
        let code = code.trim().to_uppercase();
        let clash: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM branches WHERE lower(name) = lower(?1)",
                params![name],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if clash > 0 {
            return Err("Branch name already used".into());
        }
        let branch = Branch {
            id: new_id(),
            org_id: self.org_id()?,
            name: name.to_string(),
            code,
            active: true,
            is_this_device: false,
            last_snapshot_json: String::new(),
            last_sync_at: String::new(),
        };
        self.conn
            .execute(
                "INSERT INTO branches(
                    id, org_id, name, code, active, is_this_device,
                    last_snapshot_json, last_sync_at
                 ) VALUES(?1, ?2, ?3, ?4, 1, 0, '', '')",
                params![branch.id, branch.org_id, branch.name, branch.code],
            )
            .map_err(|e| e.to_string())?;
        Ok(branch)
    }

    pub fn rename_branch(&self, branch_id: &str, name: &str) -> Result<(), String> {
        self.assert_server_writer("Rename branches")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Branch name required".into());
        }
        let n = self
            .conn
            .execute(
                "UPDATE branches SET name = ?1 WHERE id = ?2",
                params![name, branch_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Branch not found".into());
        }
        Ok(())
    }

    // ------------------------------------------------------- categories / stations

    pub fn list_categories(&self) -> Result<Vec<Category>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, COALESCE(branch_id, ''), name, sort_order,
                        COALESCE(image_key, ''), COALESCE(aliases_json, '[]')
                 FROM categories
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY sort_order, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                Ok(Category {
                    id: row.get(0)?,
                    branch_id: row.get(1)?,
                    name: row.get(2)?,
                    sort_order: row.get(3)?,
                    image_key: row.get(4)?,
                    aliases_json: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Set category aliases when the category has none yet (template import).
    pub fn set_category_aliases_if_empty(
        &self,
        category_id: &str,
        aliases: &[String],
    ) -> Result<(), String> {
        if aliases.is_empty() {
            return Ok(());
        }
        let current: String = self
            .conn
            .query_row(
                "SELECT COALESCE(aliases_json, '[]') FROM categories WHERE id = ?1",
                params![category_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let existing: Vec<String> = serde_json::from_str(&current).unwrap_or_default();
        if existing.iter().any(|a| !a.trim().is_empty()) {
            return Ok(());
        }
        let json = serde_json::to_string(aliases).unwrap_or_else(|_| "[]".into());
        let n = self
            .conn
            .execute(
                "UPDATE categories SET aliases_json = ?1 WHERE id = ?2",
                params![json, category_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Category not found".into());
        }
        Ok(())
    }

    pub fn add_category(&self, name: &str) -> Result<Category, String> {
        self.assert_server_writer("Add categories")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Category name required".into());
        }
        let branch_id = self.active_branch_id()?;
        let next: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM categories WHERE branch_id = ?1",
                params![branch_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let cat = Category {
            id: new_id(),
            branch_id,
            name: name.to_string(),
            sort_order: next,
            image_key: String::new(),
            aliases_json: "[]".into(),
        };
        self.conn
            .execute(
                "INSERT INTO categories(id, branch_id, name, sort_order) VALUES(?1, ?2, ?3, ?4)",
                params![cat.id, cat.branch_id, cat.name, cat.sort_order],
            )
            .map_err(|e| e.to_string())?;
        Ok(cat)
    }

    pub fn set_category_image(&self, category_id: &str, image_key: &str) -> Result<(), String> {
        self.assert_server_writer("Change category photo")?;
        let n = self
            .conn
            .execute(
                "UPDATE categories SET image_key = ?1 WHERE id = ?2",
                params![image_key, category_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Category not found".into());
        }
        Ok(())
    }

    /// Give a dish `source` as its photo only when it has none. Returns
    /// whether it was set; a photo the owner (or an earlier import) chose
    /// is never replaced.
    pub fn set_product_photo_if_missing(&self, product_id: &str, source: &Path) -> Result<bool, String> {
        let mut product = self
            .get_product(product_id)?
            .ok_or_else(|| "Item not found".to_string())?;
        if product.image_key.as_deref().is_some_and(|k| !k.trim().is_empty()) {
            return Ok(false);
        }
        // Encode first, outside any write: never hold a transaction across
        // a WebP encode.
        let key = self.import_item_image(product_id, source)?;
        product.image_key = Some(key);
        self.upsert_product(&product)?;
        Ok(true)
    }

    /// Give a category a photo only if it has none — how a shelf folder
    /// picked as the category brings its photo (the owner's own photo is
    /// never replaced). Returns whether a photo was set.
    pub fn set_category_photo_if_missing(&self, category_id: &str, source: &Path) -> Result<bool, String> {
        let has_photo = !self
            .list_categories()?
            .into_iter()
            .find(|c| c.id == category_id)
            .ok_or_else(|| "Category not found".to_string())?
            .image_key
            .trim().is_empty();
        if has_photo {
            return Ok(false);
        }
        let key = self.import_category_image(category_id, source)?;
        self.set_category_image(category_id, &key)?;
        Ok(true)
    }

    /// Import an owner-picked category photo (stored as WebP next to the
    /// item photos, keyed by the category's UUID — categories are
    /// identified by id everywhere, never by name).
    pub fn import_category_image(
        &self,
        category_id: &str,
        source: &Path,
    ) -> Result<String, String> {
        let dir = self.item_images_dir()?;
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp (stored as WebP)".into());
        }
        let file_name = format!("cat-{category_id}.webp");
        let dest = dir.join(&file_name);
        media::write_image_as_webp_fit(source, &dest, ITEM_PHOTO_EDGE)?;
        Ok(format!("custom:{file_name}"))
    }

    pub fn list_stations(&self) -> Result<Vec<KitchenStation>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, COALESCE(branch_id, ''), name, sort_order,
                        COALESCE(target_prep_mins, 15),
                        COALESCE(picker_enabled, 1)
                 FROM kitchen_stations
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY sort_order, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                Ok(KitchenStation {
                    id: row.get(0)?,
                    branch_id: row.get(1)?,
                    name: row.get(2)?,
                    sort_order: row.get(3)?,
                    target_prep_mins: row.get(4)?,
                    picker_enabled: row.get::<_, i64>(5).unwrap_or(1) != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn add_station(&self, name: &str) -> Result<KitchenStation, String> {
        self.assert_server_writer("Add kitchen stations")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Station name required".into());
        }
        let branch_id = self.active_branch_id()?;
        // One name, one kitchen: two "Tandoor"s cannot be told apart on KOTs,
        // printers or the Kitchen tabs. Case-insensitive, same branch.
        let taken = self.name_taken("kitchen_stations", name, "")?;
        if taken {
            return Err(format!("A kitchen station named {name} already exists"));
        }
        let next: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM kitchen_stations WHERE branch_id = ?1",
                params![branch_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let station = KitchenStation {
            id: new_id(),
            branch_id,
            name: name.to_string(),
            sort_order: next,
            target_prep_mins: 15,
            picker_enabled: true,
        };
        self.conn
            .execute(
                "INSERT INTO kitchen_stations(id, branch_id, name, sort_order, target_prep_mins)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    station.id,
                    station.branch_id,
                    station.name,
                    station.sort_order,
                    station.target_prep_mins
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(station)
    }

    /// Remove a kitchen station. Clears `products.station_id` that pointed here.
    /// Open KOTs keep their station name on the ticket; new dishes stop routing here.
    pub fn remove_station(&self, station_id: &str) -> Result<String, String> {
        self.assert_server_writer("Remove kitchen stations")?;
        let id = station_id.trim();
        if id.is_empty() {
            return Err("Station required".into());
        }
        let name: String = self
            .conn
            .query_row(
                "SELECT name FROM kitchen_stations WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(|_| "Station not found".to_string())?;
        self.conn
            .execute(
                "UPDATE products SET station_id = '' WHERE station_id = ?1",
                params![id],
            )
            .map_err(|e| e.to_string())?;
        let n = self
            .conn
            .execute("DELETE FROM kitchen_stations WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Station not found".into());
        }
        Ok(name)
    }

    // ------------------------------------------------------------------- inventory

    /// Start (or stop, with −1) tracking stock for an item.
    ///
    /// The item goes to the cloud diary as it is now (`product.upsert`): a
    /// device that pulls it starts counting it too, from 0, and the count
    /// that follows comes by movements (`import_product_upsert`). Until
    /// 2026-12-06 only this device knew, and another one kept the item
    /// uncounted while the movements came in.
    pub fn set_product_stock_qty(&self, product_id: &str, qty: i64) -> Result<(), String> {
        self.assert_server_writer("Track stock")?;
        let qty = if qty < 0 { STOCK_UNTRACKED } else { qty };
        let n = self
            .conn
            .execute(
                "UPDATE products SET stock_qty = ?1 WHERE id = ?2",
                params![qty, product_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Product not found".into());
        }
        if let Some(product) = self.get_product(product_id)?
            && let Ok(json) = serde_json::to_string(&product) {
                let _ = self.enqueue_outbox("product.upsert", &json);
            }
        Ok(())
    }

    /// Move stock by `delta_qty` and append the reason to `stock_movements`.
    /// Untracked items (`stock_qty = -1`) still record the movement so the
    /// paper trail is complete, but their on-hand count stays untracked.
    /// Returns the on-hand quantity after the move.
    pub fn adjust_stock(
        &self,
        product_id: &str,
        delta_qty: i64,
        reason: &str,
        note: &str,
        actor: &StaffMember,
    ) -> Result<i64, String> {
        self.assert_server_writer("Adjust stock")?;
        if delta_qty == 0 {
            return Err("Stock change must not be zero".into());
        }
        let product = self
            .get_product(product_id)?
            .ok_or_else(|| "Product not found".to_string())?;
        let mut new_qty = product.stock_qty;
        if product.tracks_stock() {
            new_qty = product.stock_qty.saturating_add(delta_qty);
            if new_qty < 0 {
                return Err(format!(
                    "Not enough stock for {}: {} on hand",
                    product.name, product.stock_qty
                ));
            }
            self.conn
                .execute(
                    "UPDATE products SET stock_qty = ?1 WHERE id = ?2",
                    params![new_qty, product_id],
                )
                .map_err(|e| e.to_string())?;
        }
        let reason = {
            let r = reason.trim();
            if r.is_empty() {
                "adjust"
            } else {
                r
            }
        };
        self.record_stock_movement(product_id, delta_qty, reason, note.trim(), actor, "")?;
        self.audit(
            actor,
            "stock.adjust",
            &format!("{product_id} {delta_qty} {reason}"),
        )?;
        Ok(new_qty)
    }

    fn record_stock_movement(
        &self,
        product_id: &str,
        delta_qty: i64,
        reason: &str,
        note: &str,
        actor: &StaffMember,
        ref_id: &str,
    ) -> Result<(), String> {
        let times = EventTimes::capture(None);
        let id = new_id();
        let branch_id = self.active_branch_id()?;
        self.conn
            .execute(
                "INSERT INTO stock_movements(
                    id, branch_id, product_id, created_at, delta_qty,
                    reason, note, actor_id, actor_name, ref_id,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    branch_id,
                    product_id,
                    times.user_at,
                    delta_qty,
                    reason,
                    note,
                    actor.id,
                    actor.name,
                    ref_id,
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        // Ledger event (delta), never absolute on-hand as truth.
        let payload = serde_json::json!({
            "id": id,
            "branch_id": branch_id,
            "product_id": product_id,
            "delta_qty": delta_qty,
            "reason": reason,
            "note": note,
            "actor_id": actor.id,
            "actor_name": actor.name,
            "ref_id": ref_id,
            "user_at": times.user_at,
            "device_at": times.device_at,
        });
        let _ = self.enqueue_outbox("stock.move", &payload.to_string());
        Ok(())
    }

    /// Goods received: records the bill, raises stock on tracked items and
    /// leaves one `purchase` movement per line.
    ///
    /// `lines` are `(product_id, qty_milli, unit_cost_paise)`.
    /// When `party_id` is set and `on_account`, the total posts to AP (we owe them).
    pub fn record_purchase(
        &self,
        supplier: &str,
        lines: &[(String, i64, i64)],
        note: &str,
        actor: &StaffMember,
    ) -> Result<Purchase, String> {
        self.record_purchase_ex(supplier, "", false, lines, note, actor)
    }

    pub fn record_purchase_ex(
        &self,
        supplier: &str,
        party_id: &str,
        on_account: bool,
        lines: &[(String, i64, i64)],
        note: &str,
        actor: &StaffMember,
    ) -> Result<Purchase, String> {
        self.assert_server_writer("Record purchases")?;
        if lines.is_empty() {
            return Err("Purchase needs at least one item".into());
        }
        if !actor.can_access_inventory() {
            return Err("Not allowed to record purchases".into());
        }
        let party_id = party_id.trim();
        if on_account && party_id.is_empty() {
            return Err("On-account purchase needs a supplier party".into());
        }
        if !party_id.is_empty() {
            let _ = self
                .get_customer(party_id)?
                .ok_or_else(|| "Supplier party not found".to_string())?;
        }
        let branch_id = self.active_branch_id()?;
        let times = EventTimes::capture(None);
        let created_at = times.user_at.clone();
        let purchase_id = new_id();
        let mut built = Vec::with_capacity(lines.len());
        for (product_id, qty_milli, unit_cost_paise) in lines {
            let qty_milli = if *qty_milli > 0 {
                *qty_milli
            } else {
                return Err("Purchase quantity must be > 0".into());
            };
            if *unit_cost_paise < 0 {
                return Err("Unit cost cannot be negative".into());
            }
            let product = self
                .get_product(product_id)?
                .ok_or_else(|| format!("Product not found: {product_id}"))?;
            let qty_whole = milli_to_whole_qty(qty_milli).max(1);
            built.push((
                PurchaseLine {
                    id: new_id(),
                    purchase_id: purchase_id.clone(),
                    product_id: product.id.clone(),
                    name: product.name.clone(),
                    qty: qty_whole,
                    unit_cost_paise: *unit_cost_paise,
                    qty_milli,
                    unit_label: product.unit_label.clone(),
                },
                product.tracks_stock(),
            ));
        }
        let total_paise: i64 = built
            .iter()
            .map(|(l, _)| l.line_cost_paise())
            .fold(0i64, |a, b| a.saturating_add(b));
        let supplier_name = if !party_id.is_empty() {
            self.get_customer(party_id)?
                .map(|c| c.name)
                .unwrap_or_else(|| supplier.trim().to_string())
        } else {
            supplier.trim().to_string()
        };
        self.conn
            .execute(
                "INSERT INTO purchases(
                    id, branch_id, created_at, supplier, total_paise, note, actor_id, actor_name,
                    party_id, on_account, user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    purchase_id,
                    branch_id,
                    created_at,
                    supplier_name,
                    total_paise,
                    note.trim(),
                    actor.id,
                    actor.name,
                    party_id,
                    if on_account { 1 } else { 0 },
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        for (line, tracked) in &built {
            self.conn
                .execute(
                    "INSERT INTO purchase_lines(
                        id, purchase_id, product_id, name, qty, unit_cost_paise, qty_milli, unit_label
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        line.id,
                        line.purchase_id,
                        line.product_id,
                        line.name,
                        line.qty,
                        line.unit_cost_paise,
                        line.qty_milli,
                        line.unit_label
                    ],
                )
                .map_err(|e| e.to_string())?;
            if *tracked {
                self.conn
                    .execute(
                        "UPDATE products SET stock_qty = stock_qty + ?1
                         WHERE id = ?2 AND stock_qty >= 0",
                        params![line.qty, line.product_id],
                    )
                    .map_err(|e| e.to_string())?;
            }
            self.record_stock_movement(
                &line.product_id,
                line.qty,
                "purchase",
                &supplier_name,
                actor,
                &purchase_id,
            )?;
        }
        if on_account && !party_id.is_empty() && total_paise > 0 {
            self.conn
                .execute(
                    "INSERT INTO payable_ledger(
                        id, party_id, created_at, kind, amount_paise, purchase_id,
                        pay_method, actor_id, actor_name, detail,
                        user_at, device_at, server_at
                     ) VALUES(?1, ?2, ?3, 'purchase', ?4, ?5, NULL, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        new_id(),
                        party_id,
                        created_at,
                        total_paise,
                        purchase_id,
                        actor.id,
                        actor.name,
                        format!("Purchase {supplier_name}"),
                        times.user_at,
                        times.device_at,
                        times.server_at
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        self.audit(
            actor,
            "purchase.add",
            &format!("{purchase_id} {supplier_name} {total_paise}"),
        )?;
        Ok(Purchase {
            id: purchase_id,
            branch_id,
            created_at,
            user_at: times.user_at,
            device_at: times.device_at,
            server_at: times.server_at,
            supplier: supplier_name,
            party_id: party_id.to_string(),
            on_account,
            total_paise,
            note: note.trim().to_string(),
            actor_id: actor.id.clone(),
            actor_name: actor.name.clone(),
            lines: built.into_iter().map(|(l, _)| l).collect(),
        })
    }

    /// Tracked items at or below `threshold` (untracked items never appear).
    pub fn list_low_stock(&self, threshold: i64) -> Result<Vec<Product>, String> {
        Ok(self
            .list_products(false)?
            .into_iter()
            .filter(|p| p.tracks_stock() && p.stock_qty <= threshold)
            .collect())
    }

    pub fn list_stock_movements(&self, limit: i64) -> Result<Vec<StockMovement>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT m.id, COALESCE(m.branch_id, ''), m.product_id,
                        COALESCE(p.name, ''), m.created_at, m.delta_qty,
                        m.reason, m.note, m.actor_id, m.actor_name, m.ref_id,
                        COALESCE(NULLIF(m.user_at, ''), m.created_at),
                        COALESCE(NULLIF(m.device_at, ''), m.created_at),
                        COALESCE(m.server_at, '')
                 FROM stock_movements m
                 LEFT JOIN products p ON p.id = m.product_id
                 WHERE m.branch_id = ?1 OR m.branch_id = ''
                 ORDER BY m.created_at DESC, m.rowid DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch, limit], |row| {
                Ok(StockMovement {
                    id: row.get(0)?,
                    branch_id: row.get(1)?,
                    product_id: row.get(2)?,
                    product_name: row.get(3)?,
                    created_at: row.get(4)?,
                    delta_qty: row.get(5)?,
                    reason: row.get(6)?,
                    note: row.get(7)?,
                    actor_id: row.get(8)?,
                    actor_name: row.get(9)?,
                    ref_id: row.get(10)?,
                    user_at: row.get(11)?,
                    device_at: row.get(12)?,
                    server_at: row.get(13)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_purchases(&self, limit: i64) -> Result<Vec<Purchase>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, COALESCE(branch_id, ''), created_at, supplier,
                        total_paise, note, actor_id, actor_name,
                        COALESCE(party_id, ''), COALESCE(on_account, 0),
                        COALESCE(NULLIF(user_at, ''), created_at),
                        COALESCE(NULLIF(device_at, ''), created_at),
                        COALESCE(server_at, '')
                 FROM purchases
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY created_at DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let mut purchases = stmt
            .query_map(params![branch, limit], |row| {
                Ok(Purchase {
                    id: row.get(0)?,
                    branch_id: row.get(1)?,
                    created_at: row.get(2)?,
                    supplier: row.get(3)?,
                    total_paise: row.get(4)?,
                    note: row.get(5)?,
                    actor_id: row.get(6)?,
                    actor_name: row.get(7)?,
                    party_id: row.get(8)?,
                    on_account: row.get::<_, i64>(9)? != 0,
                    user_at: row.get(10)?,
                    device_at: row.get(11)?,
                    server_at: row.get(12)?,
                    lines: Vec::new(),
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        for purchase in &mut purchases {
            purchase.lines = self.purchase_lines(&purchase.id)?;
        }
        Ok(purchases)
    }

    pub fn purchase_lines(&self, purchase_id: &str) -> Result<Vec<PurchaseLine>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, purchase_id, product_id, name, qty, unit_cost_paise,
                        COALESCE(qty_milli, 0), COALESCE(unit_label, '')
                 FROM purchase_lines WHERE purchase_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![purchase_id], |row| {
                Ok(PurchaseLine {
                    id: row.get(0)?,
                    purchase_id: row.get(1)?,
                    product_id: row.get(2)?,
                    name: row.get(3)?,
                    qty: row.get(4)?,
                    unit_cost_paise: row.get(5)?,
                    qty_milli: row.get(6)?,
                    unit_label: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    // ------------------------------------------------------------- cloud sync identity

    /// Ensure `books_id` + `device_id` exist. Safe to call repeatedly.
    pub fn ensure_sync_identity(&self) -> Result<(), String> {
        match self.meta_get("books_id")? {
            Some(s) if !s.trim().is_empty() => {}
            _ => self.meta_set("books_id", &new_id())?,
        }
        match self.meta_get("device_id")? {
            Some(s) if !s.trim().is_empty() => {}
            _ => self.meta_set("device_id", &new_id())?,
        }
        Ok(())
    }

    /// Permanent shop-file lineage (cloud diary key). Never invent a second one
    /// for the same SQLite file.
    pub fn books_id(&self) -> Result<String, String> {
        self.ensure_sync_identity()?;
        self.meta_get("books_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "books_id missing".into())
    }

    /// This install's device id (revocable in cloud).
    pub fn device_id(&self) -> Result<String, String> {
        self.ensure_sync_identity()?;
        self.meta_get("device_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "device_id missing".into())
    }

    /// Last cloud `seq` successfully pulled into the inbox (0 = never).
    pub fn cloud_pull_cursor(&self) -> Result<i64, String> {
        Ok(self
            .meta_get("cloud_pull_cursor")?
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0))
    }

    pub fn set_cloud_pull_cursor(&self, seq: i64) -> Result<(), String> {
        self.meta_set("cloud_pull_cursor", &seq.to_string())
    }

    /// Count of local outbox rows not yet acknowledged by cloud.
    pub fn unsent_outbox_count(&self) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE synced_at = ''",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Local money/activity fingerprint for orientation (never upload empty over cloud).
    pub fn local_books_fingerprint(&self) -> Result<LocalBooksFingerprint, String> {
        let sale_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        // Rows alone (a fresh shop's seed) are not data to protect.
        let pending = self.unsent_trading_count()?;
        let product_count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        Ok(LocalBooksFingerprint {
            books_id: self.books_id()?,
            device_id: self.device_id()?,
            sale_count,
            product_count,
            unsent_outbox: pending,
            has_data: sale_count > 0 || product_count > 0 || pending > 0,
        })
    }

    /// Take a shop id that Khaynjo Cloud already keeps, on a brand-new books
    /// file: a shop brought back after a reinstall or onto a new device
    /// (`crate::cloud_restore`). The next sync round then finds an empty
    /// till and a cloud with history, and restores (`cloud_sync::orient`).
    /// Refused once the books hold anything: two histories under one id
    /// would be merged, and the empty side must never be the one that wins.
    pub fn adopt_cloud_books_id(&self, books_id: &str) -> Result<(), String> {
        let id = books_id.trim();
        uuid::Uuid::parse_str(id).map_err(|e| e.to_string())?;
        if self.local_books_fingerprint()?.has_data {
            return Err(crate::cloud_restore::MSG_HAS_BOOKS.into());
        }
        self.meta_set("books_id", id)?;
        self.meta_set("cloud_pull_cursor", "0")?;
        Ok(())
    }

    /// Take the branch id a shop's history was written under, on a brand-new
    /// books file that is about to receive that history from the cloud
    /// (`crate::cloud_restore`). Sales, menu and the reports read the active
    /// branch; under the new branch a fresh install makes, every restored
    /// sale was there but never shown. The branch row made at open, the
    /// active branch, and every row already tagged with it take the old id.
    /// Refused once the books hold anything, as [`Self::adopt_cloud_books_id`].
    pub fn adopt_cloud_branch_id(&self, branch_id: &str) -> Result<(), String> {
        let new = branch_id.trim();
        let old = self.active_branch_id()?;
        if new.is_empty() || new == old {
            return Ok(());
        }
        if self.local_books_fingerprint()?.has_data {
            return Err(crate::cloud_restore::MSG_HAS_BOOKS.into());
        }
        let tables: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT m.name FROM sqlite_master m, pragma_table_info(m.name) c
                     WHERE m.type = 'table' AND c.name = 'branch_id'",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
            rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        self.in_transaction(|| {
            let known: i64 = self
                .conn
                .query_row("SELECT COUNT(*) FROM branches WHERE id = ?1", params![new], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            if known == 0 {
                self.conn
                    .execute("UPDATE branches SET id = ?1 WHERE id = ?2", params![new, old])
                    .map_err(|e| e.to_string())?;
            }
            for table in &tables {
                self.conn
                    .execute(
                        &format!("UPDATE \"{table}\" SET branch_id = ?1 WHERE branch_id = ?2"),
                        params![new, old],
                    )
                    .map_err(|e| e.to_string())?;
            }
            self.meta_set("active_branch_id", new)
        })
    }

    /// Assign a **new** books_id (clone-as-new-shop). Old cloud lineage stays.
    pub fn clone_as_new_shop_books_id(&self) -> Result<String, String> {
        let id = new_id();
        self.meta_set("books_id", &id)?;
        self.meta_set("cloud_pull_cursor", "0")?;
        Ok(id)
    }

    // ------------------------------------------------------------- cloud outbox

    /// Durable queue of local events for cloud drain. Survives crashes with the sale.
    pub fn enqueue_outbox(&self, event_type: &str, payload_json: &str) -> Result<String, String> {
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO sync_outbox(
                    id, branch_id, created_at, event_type, payload_json, synced_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, '')",
                params![
                    id,
                    self.active_branch_id()?,
                    Local::now().to_rfc3339(),
                    event_type,
                    payload_json
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(id)
    }

    /// (id, branch_id, event_type, payload_json) for events not yet pushed.
    pub fn list_pending_outbox(
        &self,
        limit: i64,
    ) -> Result<Vec<(String, String, String, String)>, String> {
        let mut stmt = self
            .conn
            .prepare(
                // Sales and the rest of trading first: a long queue of rows
                // (an older shop's first upload) never holds a sale back.
                "SELECT id, branch_id, event_type, payload_json FROM sync_outbox
                 WHERE synced_at = ''
                 ORDER BY event_type IN ('row.put', 'row.del'), created_at ASC, rowid ASC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Mark an outbox row synced and stamp `server_at` on the related books row
    /// (sale id from `sale.finalize` payload) when still empty.
    pub fn mark_outbox_synced(&self, id: &str) -> Result<(), String> {
        let server_at = Local::now().to_rfc3339();
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT event_type, payload_json FROM sync_outbox WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "UPDATE sync_outbox SET synced_at = ?1 WHERE id = ?2",
                params![server_at, id],
            )
            .map_err(|e| e.to_string())?;
        if let Some((event_type, payload)) = row
            && event_type == "sale.finalize" {
                let sale_id = serde_json::from_str::<Sale>(&payload)
                    .ok()
                    .map(|s| s.id)
                    .or_else(|| {
                        serde_json::from_str::<serde_json::Value>(&payload)
                            .ok()
                            .and_then(|v| v.get("id")?.as_str().map(str::to_string))
                    });
                if let Some(sale_id) = sale_id {
                    self.conn
                        .execute(
                            "UPDATE sales SET server_at = ?1
                             WHERE id = ?2 AND IFNULL(server_at, '') = ''",
                            params![server_at, sale_id],
                        )
                        .map_err(|e| e.to_string())?;
                }
            }
        Ok(())
    }

    /// Set aside pending outbox rows the cloud would not take
    /// ([`OUTBOX_HELD`]): they are not pushed again, so they no longer hold
    /// back newer changes. Not marked backed up — no `server_at` stamp. A row
    /// already sent or held is left as it is. Returns how many were held.
    pub fn hold_outbox_rows(&self, ids: &[String]) -> Result<usize, String> {
        let held = format!("{OUTBOX_HELD}{}", Local::now().to_rfc3339());
        let mut n = 0;
        for id in ids {
            n += self
                .conn
                .execute(
                    "UPDATE sync_outbox SET synced_at = ?1 WHERE id = ?2 AND synced_at = ''",
                    params![held, id],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(n)
    }

    /// Outbox rows the cloud set aside ([`OUTBOX_HELD`]).
    pub fn held_outbox_count(&self) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE synced_at LIKE ?1",
                params![format!("{OUTBOX_HELD}%")],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    /// Persist a pulled cloud event (idempotent on event_id).
    pub fn upsert_sync_inbox(&self, ev: SyncInboxEvent<'_>) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO sync_inbox(
                    event_id, seq, books_id, device_id, branch_id, event_type,
                    schema_ver, hlc, payload_json, received_at, applied_at
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '')
                 ON CONFLICT(event_id) DO UPDATE SET
                    seq = excluded.seq,
                    payload_json = excluded.payload_json,
                    received_at = excluded.received_at",
                params![
                    ev.event_id,
                    ev.seq,
                    ev.books_id,
                    ev.device_id,
                    ev.branch_id,
                    ev.event_type,
                    ev.schema_ver,
                    ev.hlc,
                    ev.payload_json,
                    ev.received_at
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Apply unapplied inbox rows in seq order. Each row is one unit of
    /// work with its "applied" mark: a sale, its lines and the stock it
    /// moves land together, or not at all and the row is tried again.
    pub fn apply_pending_sync_inbox(&self, limit: i64) -> Result<usize, String> {
        let pending: Vec<_> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT event_id, event_type, schema_ver, payload_json, device_id FROM sync_inbox
                     WHERE applied_at = '' ORDER BY seq ASC LIMIT ?1",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![limit], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i32>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            rows.collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        };

        let this_device = self.device_id()?;
        let mut applied = 0usize;
        for (event_id, event_type, schema_ver, payload, device_id) in pending {
            if schema_ver != 1 {
                // Unknown schema: leave unapplied so we never skip past it.
                break;
            }
            // Quiet: rows written while applying must not travel back.
            let landed = self.quietly(|| {
                // Compensating money / recipe / carry may return false when a
                // prerequisite sale is not here yet — leave the inbox row.
                let landed = match event_type.as_str() {
                    "sale.finalize" => {
                        self.import_sale_finalize_if_absent(&payload)?;
                        true
                    }
                    "product.upsert" => {
                        self.import_product_upsert(&payload, device_id == this_device)?;
                        true
                    }
                    "stock.move" => {
                        if !Self::is_own_cloud_opening(&payload, device_id == this_device) {
                            self.import_stock_move_if_absent(&payload)?;
                        }
                        true
                    }
                    sync_money::SALE_VOID
                    | sync_money::SALE_REFUND
                    | sync_money::SALE_UNDO => {
                        sync_money::import_sale_money_comp(&self.conn, &event_type, &payload)?
                    }
                    sync_money::SALE_AMEND => {
                        sync_money::import_sale_amend(&self.conn, &payload)?
                    }
                    recipes::RECIPE_SET => recipes::import_recipe_set(&self.conn, &payload)?,
                    recipes::STOCK_REORDER_LEVEL => {
                        recipes::import_reorder_level(&self.conn, &payload)?
                    }
                    recipes::STOCK_CARRY => recipes::import_stock_carry(&self.conn, &payload)?,
                    rows::ROW_PUT => rows::import_row_put(&self.conn, &payload, device_id == this_device)?,
                    rows::ROW_DEL => rows::import_row_del(&self.conn, &payload, device_id == this_device)?,
                    // Unknown types: mark applied so catch-up continues; payload
                    // remains in inbox for a future build that understands them.
                    _ => true,
                };
                if landed {
                    let at = Local::now().to_rfc3339();
                    self.conn
                        .execute(
                            "UPDATE sync_inbox SET applied_at = ?1 WHERE event_id = ?2",
                            params![at, event_id],
                        )
                        .map_err(|e| e.to_string())?;
                }
                Ok(landed)
            })?;
            if landed {
                applied += 1;
            }
        }
        if applied > 0 {
            self.settle_restore_seed()?;
        }
        Ok(applied)
    }

    /// Apply a pulled `product.upsert`.
    ///
    /// - The product is not here (a restore): take the row whole.
    /// - It is here and the event is this device's own change coming back:
    ///   nothing to do — the row here is as new or newer.
    /// - It is here and another device changed it: take everything but the
    ///   count on hand, which only moves by stock events and sales
    ///   (`docs/KHAYNJO_SYNC_SPEC.md`: "never sync absolute qty as truth").
    ///   Whether the item is counted is not a count: another device that
    ///   started counting it (Inventory, a resold item) starts it here too,
    ///   from 0 — its count then comes by movements, as there.
    ///
    /// Until 2026-12-06 every pulled upsert rewrote the whole row, own echoes
    /// included: rename an item, sell two of it, and the next sync put the
    /// stock back to what it was at the rename.
    fn import_product_upsert(&self, payload_json: &str, own_echo: bool) -> Result<(), String> {
        let mut product: Product = serde_json::from_str(payload_json)
            .map_err(|e| format!("product.upsert payload: {e}"))?;
        let on_hand: Option<i64> = self
            .conn
            .query_row(
                "SELECT stock_qty FROM products WHERE id = ?1",
                params![product.id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match on_hand {
            None => {}
            Some(_) if own_echo => return Ok(()),
            Some(qty) if qty < 0 && product.tracks_stock() => product.stock_qty = 0,
            Some(qty) => product.stock_qty = qty,
        }
        // write_product_row is idempotent; do not re-enqueue (that would loop).
        self.write_product_row(&product)
    }

    /// Import a sale from a cloud diary payload without double-counting:
    /// a sale here already (this device's own, or pulled before) changes
    /// nothing. One that is not here takes its stock off as it did on the
    /// device that sold (`store_stock_sync`).
    fn import_sale_finalize_if_absent(&self, payload_json: &str) -> Result<(), String> {
        let payload: serde_json::Value = serde_json::from_str(payload_json)
            .map_err(|e| format!("sale.finalize payload: {e}"))?;
        let sale: Sale = serde_json::from_value(payload.clone())
            .map_err(|e| format!("sale.finalize payload: {e}"))?;
        let exists: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sales WHERE id = ?1)",
                params![sale.id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists {
            return Ok(());
        }
        let branch_id = if sale.branch_id.trim().is_empty() {
            self.active_branch_id()?
        } else {
            sale.branch_id.clone()
        };
        let money_lane = if sale.money_lane.trim().is_empty() {
            "declared".into()
        } else {
            sale.money_lane.clone()
        };
        let extras = if sale.extras_json.trim().is_empty() {
            "[]".into()
        } else {
            sale.extras_json.clone()
        };
        self.conn
            .execute(
                "INSERT INTO sales(
                    id, created_at, total_paise, lines_total_paise, rounding_paise,
                    pay_method, status, table_id, customer_id, created_by_id, created_by_name,
                    branch_id, order_type, tax_paise, tax_pricing, tax_label, net_paise,
                    service_paise, invoice_no, money_lane, user_at, device_at, server_at,
                    extras_json
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
                params![
                    sale.id,
                    sale.created_at,
                    sale.total_paise,
                    sale.lines_total_paise,
                    sale.rounding_paise,
                    sale.pay_method,
                    if sale.status.trim().is_empty() {
                        "completed".into()
                    } else {
                        sale.status.clone()
                    },
                    sale.table_id,
                    sale.customer_id,
                    sale.created_by_id,
                    sale.created_by_name,
                    branch_id,
                    sale.order_type,
                    sale.tax_paise,
                    sale.tax_pricing,
                    sale.tax_label,
                    sale.net_paise,
                    sale.service_paise,
                    sale.invoice_no,
                    money_lane,
                    sale.user_at,
                    sale.device_at,
                    if sale.server_at.trim().is_empty() {
                        Local::now().to_rfc3339()
                    } else {
                        sale.server_at.clone()
                    },
                    extras
                ],
            )
            .map_err(|e| e.to_string())?;
        for line in &sale.lines {
            self.conn
                .execute(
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
        self.take_pulled_sale_stock(&sale, &branch_id, payload.get("stock_moves"))
    }

    /// Unsent + unpulled honesty for freshness UI (never claim fully synced if either &gt; 0).
    pub fn sync_freshness(&self) -> Result<SyncFreshness, String> {
        let unsent = self.unsent_outbox_count()?;
        let unapplied: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sync_inbox WHERE applied_at = ''",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let paused = self.cloud_sync_paused()?;
        let held = self.held_outbox_count()?;
        Ok(SyncFreshness {
            books_id: self.books_id()?,
            device_id: self.device_id()?,
            unsent_outbox: unsent,
            unapplied_inbox: unapplied,
            held_outbox: held,
            pull_cursor: self.cloud_pull_cursor()?,
            fully_caught_up: !paused && unsent == 0 && unapplied == 0 && held == 0,
            paused,
        })
    }

    pub fn cloud_wipe_policy(&self) -> Result<CloudWipePolicy, String> {
        Ok(CloudWipePolicy::parse(
            &self.meta_get("cloud_wipe_policy")?.unwrap_or_default(),
        ))
    }

    pub fn set_cloud_wipe_policy(&self, policy: CloudWipePolicy) -> Result<(), String> {
        self.meta_set("cloud_wipe_policy", policy.as_str())
    }

    pub fn cloud_sync_paused(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("cloud_sync_paused")?
            .map(|s| s.trim() == "1")
            .unwrap_or(false))
    }

    /// Internal pause reason (`duress` | `backup` | [`CLOUD_DELETE_PENDING`]) —
    /// never show `duress` in UI.
    pub fn cloud_sync_pause_reason(&self) -> Result<String, String> {
        Ok(self.meta_get("cloud_sync_pause_reason")?.unwrap_or_default())
    }

    fn set_cloud_sync_paused(&self, paused: bool, reason: &str) -> Result<(), String> {
        if paused {
            self.meta_set("cloud_sync_paused", "1")?;
            self.meta_set("cloud_sync_pause_reason", reason)?;
        } else {
            self.meta_set("cloud_sync_paused", "0")?;
            self.meta_set("cloud_sync_pause_reason", "")?;
        }
        Ok(())
    }

    /// Silent aftermath of duress wipe — never tips off; never deletes cloud.
    fn apply_silent_duress_cloud_pause(&self) -> Result<(), String> {
        let _ = self.conn.execute("DELETE FROM sync_inbox", []);
        let _ = self.conn.execute("DELETE FROM sync_outbox", []);
        self.set_cloud_pull_cursor(0)?;
        self.set_cloud_sync_paused(true, "duress")?;
        Ok(())
    }

    /// Intentional Backup / Clear history wipe + Settings policy follow-up.
    /// Never call from duress paths.
    pub fn apply_intentional_trading_wipe(
        &self,
        typed_cloud_confirm: Option<&str>,
    ) -> Result<BackupWipeFollowUp, String> {
        let policy = self.cloud_wipe_policy()?;
        if policy == CloudWipePolicy::DeleteCloud && self.has_cloud_copy()? {
            let confirm = typed_cloud_confirm.unwrap_or("").trim();
            if confirm != "DELETE CLOUD" {
                return Err("Type DELETE CLOUD to wipe the cloud backup too".into());
            }
        }
        // One unit: a sync round on its way must find the history gone and
        // the pause set together, never the history gone and sync still on.
        self.in_transaction(|| {
            self.purge_trading_history_keep_setup()?;
            self.apply_cloud_follow_up_after_trading_wipe(typed_cloud_confirm)
        })
    }

    /// When trading rows were already cleared (e.g. uninstall wipe), only apply
    /// Settings cloud follow-up. Never used by duress.
    pub fn apply_cloud_follow_up_after_trading_wipe(
        &self,
        typed_cloud_confirm: Option<&str>,
    ) -> Result<BackupWipeFollowUp, String> {
        let policy = self.cloud_wipe_policy()?;
        if policy == CloudWipePolicy::DeleteCloud && self.has_cloud_copy()? {
            let confirm = typed_cloud_confirm.unwrap_or("").trim();
            if confirm != "DELETE CLOUD" {
                return Err("Type DELETE CLOUD to wipe the cloud backup too".into());
            }
        }
        // Demo entries cleared before going live, in a shop that never met
        // the cloud: pausing sync until "Start fresh shop" was tapped only
        // confused (2027-01-01). Nothing to keep or delete.
        // "Keep cloud · restore" changes nothing here: it never pauses.
        if policy != CloudWipePolicy::AutoRestore && !self.has_cloud_copy()? {
            return Ok(BackupWipeFollowUp::NoCloudCopy);
        }
        match policy {
            CloudWipePolicy::Pause => {
                self.set_cloud_pull_cursor(0)?;
                self.set_cloud_sync_paused(true, "backup")?;
                Ok(BackupWipeFollowUp::PausedAskRestore)
            }
            CloudWipePolicy::AutoRestore => {
                // The history was just cleared: the pull starts from the
                // beginning again, or there is nothing to restore from.
                self.set_cloud_pull_cursor(0)?;
                self.set_cloud_sync_paused(false, "")?;
                Ok(BackupWipeFollowUp::WillAutoRestore)
            }
            CloudWipePolicy::DeleteCloud => {
                // Sync stays off until the cloud copy is gone: a pull before
                // then would bring back the history just cleared. The sync
                // loop keeps asking the cloud to delete it
                // (`finish_cloud_delete` turns sync back on).
                self.set_cloud_pull_cursor(0)?;
                self.set_cloud_sync_paused(true, CLOUD_DELETE_PENDING)?;
                Ok(BackupWipeFollowUp::NeedsCloudDestroy {
                    books_id: self.books_id()?,
                })
            }
        }
    }

    /// The cloud deleted this shop's copy after a "Delete cloud too" wipe:
    /// sync starts again from nothing. Anything a round still on its way
    /// pulled in the meantime is dropped, not applied. `false` (and nothing
    /// changes) when no such delete was waiting.
    pub fn finish_cloud_delete(&self) -> Result<bool, String> {
        self.in_transaction(|| {
            if !self.cloud_sync_paused()? || self.cloud_sync_pause_reason()? != CLOUD_DELETE_PENDING {
                return Ok(false);
            }
            self.conn.execute("DELETE FROM sync_inbox", []).map_err(|e| e.to_string())?;
            self.set_cloud_pull_cursor(0)?;
            self.set_cloud_sync_paused(false, "")?;
            // The cloud copy starts from nothing: the shop's rows and
            // photos go up again.
            self.queue_all_rows_again()?;
            self.forget_all_photos_sent()?;
            self.forget_cloud_clears()?;
            Ok(true)
        })
    }

    /// Owner chose Restore after policy-1 pause (visible Backup UI only).
    pub fn clear_cloud_sync_pause_for_restore(&self) -> Result<(), String> {
        if self.cloud_sync_pause_reason()? == "duress" {
            // Safe Owner action from Backup UI is allowed once they are alone.
            // Still clear pause so restore can run.
        }
        self.set_cloud_sync_paused(false, "")
    }

    /// Start fresh shop lineage after wipe / pause.
    pub fn start_fresh_shop_after_wipe(&self) -> Result<String, String> {
        let id = self.clone_as_new_shop_books_id()?;
        self.set_cloud_sync_paused(false, "")?;
        let _ = self.conn.execute("DELETE FROM sync_inbox", []);
        let _ = self.conn.execute("DELETE FROM sync_outbox", []);
        // A new shop id: its cloud copy starts with the shop's rows.
        self.queue_all_rows_again()?;
        Ok(id)
    }

    // ------------------------------------------------- branch snapshots / roll-up

    /// This branch's day as a portable payload (file, QR, chat message) so a
    /// multi-branch owner can consolidate without hosting anything.
    pub fn export_branch_snapshot(&self) -> Result<BranchSnapshot, String> {
        let branch = self.active_branch()?;
        let report = self.ops_report_today()?;
        Ok(BranchSnapshot {
            branch_id: branch.id,
            branch_name: branch.name,
            branch_code: branch.code,
            org_id: self.org_id()?,
            org_name: self.org_name()?,
            exported_at: Local::now().to_rfc3339(),
            day: Local::now().format("%Y-%m-%d").to_string(),
            totals: report.day,
            outstanding_credit_paise: report.outstanding_credit_paise,
            expenses_paise: report.expenses_paise,
            expense_count: report.expense_count,
            top_items: report.top_items,
        })
    }

    pub fn export_branch_snapshot_json(&self) -> Result<String, String> {
        Ok(self.export_branch_snapshot()?.to_json())
    }

    /// Store another branch's exported day against its `branches` row, creating
    /// the row when this device has not seen that branch before.
    pub fn import_branch_snapshot(&self, json: &str) -> Result<Branch, String> {
        self.assert_server_writer("Import a branch day")?;
        let snapshot = BranchSnapshot::from_json(json)?;
        if snapshot.branch_id.trim().is_empty() {
            return Err("Snapshot has no branch id".into());
        }
        if snapshot.branch_id == self.active_branch_id()? {
            return Err("That snapshot is from this device's own branch".into());
        }
        let known: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM branches WHERE id = ?1",
                params![snapshot.branch_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let name = if snapshot.branch_name.trim().is_empty() {
            format!("Branch {}", &snapshot.branch_id[..8.min(snapshot.branch_id.len())])
        } else {
            snapshot.branch_name.trim().to_string()
        };
        if known == 0 {
            self.conn
                .execute(
                    "INSERT INTO branches(
                        id, org_id, name, code, active, is_this_device,
                        last_snapshot_json, last_sync_at
                     ) VALUES(?1, ?2, ?3, ?4, 1, 0, '', '')",
                    params![
                        snapshot.branch_id,
                        self.org_id()?,
                        name,
                        snapshot.branch_code.trim()
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        self.conn
            .execute(
                "UPDATE branches SET last_snapshot_json = ?1, last_sync_at = ?2
                 WHERE id = ?3",
                params![
                    snapshot.to_json(),
                    Local::now().to_rfc3339(),
                    snapshot.branch_id
                ],
            )
            .map_err(|e| e.to_string())?;
        self.list_branches()?
            .into_iter()
            .find(|b| b.id == snapshot.branch_id)
            .ok_or_else(|| "Branch missing after import".to_string())
    }

    /// Owner roll-up: this device's live day plus the latest snapshot from every
    /// other branch. Snapshots from an earlier day are still counted and the
    /// branch is flagged so the UI can label it "last known".
    pub fn consolidated_report(&self) -> Result<OrgConsolidatedReport, String> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let active_id = self.active_branch_id()?;
        let mut out = OrgConsolidatedReport {
            org_name: self.org_name()?,
            ..Default::default()
        };
        let local = self.ops_report_today()?;
        for branch in self.list_branches()? {
            if branch.id == active_id {
                out.totals.merge(&local.day);
                out.outstanding_credit_paise += local.outstanding_credit_paise;
                out.expenses_paise += local.expenses_paise;
                out.branches.push((branch.name, local.day.clone()));
                continue;
            }
            match BranchSnapshot::from_json(&branch.last_snapshot_json) {
                Ok(snapshot) => {
                    if snapshot.day != today {
                        out.stale_branches.push(branch.name.clone());
                    }
                    out.totals.merge(&snapshot.totals);
                    out.outstanding_credit_paise += snapshot.outstanding_credit_paise;
                    out.expenses_paise += snapshot.expenses_paise;
                    out.branches.push((branch.name, snapshot.totals));
                }
                Err(_) => {
                    out.missing_branches.push(branch.name.clone());
                    out.branches.push((branch.name, DayTotals::default()));
                }
            }
        }
        Ok(out)
    }

    /// Quick entry for variants: save "Paneer Tikka (Half)", "(Full)" …
    /// as items of their own (fresh UUIDs, own prices) grouped under the
    /// base's name, each with its own copy of `photo` when one is given.
    pub fn add_variant_items(
        &self,
        base: &Product,
        variants: &[crate::domain::ModifierOption],
        photo: Option<&Path>,
        actor: &StaffMember,
    ) -> Result<Vec<Product>, String> {
        self.assert_server_writer("Add items")?;
        if variants.is_empty() {
            return Err("Type the variants, e.g. Half=120, Full=200".into());
        }
        let mut made = Product::variant_items(base, variants);
        for item in made.iter_mut() {
            if let Some(src) = photo {
                item.image_key = Some(self.import_item_image(&item.id, src)?);
            }
            self.upsert_product(item)?;
            self.audit(actor, "menu.add", &item.name)?;
        }
        Ok(made)
    }

    pub fn upsert_product(&self, product: &Product) -> Result<(), String> {
        self.assert_server_writer("Change items")?;
        self.write_product_row(product)?;
        // Diary for cloud — absolute stock_qty is not the stock source of truth;
        // movements sync separately. Catalog shape rides along for restore.
        if let Ok(json) = serde_json::to_string(product) {
            let _ = self.enqueue_outbox("product.upsert", &json);
        }
        Ok(())
    }

    /// Tests only: a product's count on hand, as sales would leave it.
    #[cfg(test)]
    pub(crate) fn set_stock_for_tests(&self, product_id: &str, qty: i64) {
        self.conn
            .execute("UPDATE products SET stock_qty = ?1 WHERE id = ?2", params![qty, product_id])
            .unwrap();
    }

    fn write_product_row(&self, product: &Product) -> Result<(), String> {
        // Empty branch on the incoming product means "this device's branch" —
        // keeps legacy call sites and synced catalogues working.
        let branch_id = if product.branch_id.trim().is_empty() {
            self.active_branch_id()?
        } else {
            product.branch_id.clone()
        };
        let modifiers_json = if product.modifiers_json.trim().is_empty() {
            "[]".to_string()
        } else {
            product.modifiers_json.clone()
        };
        self.conn
            .execute(
                "INSERT INTO products(
                    id, name, price_paise, available, archived, image_key,
                    category_id, station_id, tax_bps, stock_qty, modifiers_json, branch_id,
                    tax_rate_id, aliases_json, unit_label, group_name, area_prices_json, kind,
                    schedule_json, allergens
                 )
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                 ON CONFLICT(id) DO UPDATE SET
                   name=excluded.name,
                   price_paise=excluded.price_paise,
                   available=excluded.available,
                   archived=excluded.archived,
                   image_key=excluded.image_key,
                   category_id=excluded.category_id,
                   station_id=excluded.station_id,
                   tax_bps=excluded.tax_bps,
                   stock_qty=excluded.stock_qty,
                   modifiers_json=excluded.modifiers_json,
                   branch_id=excluded.branch_id,
                   tax_rate_id=excluded.tax_rate_id,
                   aliases_json=excluded.aliases_json,
                   unit_label=excluded.unit_label,
                   group_name=excluded.group_name,
                   area_prices_json=excluded.area_prices_json,
                   kind=excluded.kind,
                   schedule_json=excluded.schedule_json,
                   allergens=excluded.allergens",
                params![
                    product.id,
                    product.name,
                    product.price.paise(),
                    product.available as i64,
                    product.archived as i64,
                    product.image_key,
                    product.category_id,
                    product.station_id,
                    product.tax_bps,
                    product.stock_qty,
                    modifiers_json,
                    branch_id,
                    product.tax_rate_id,
                    if product.aliases_json.trim().is_empty() {
                        "[]".to_string()
                    } else {
                        product.aliases_json.clone()
                    },
                    product.unit_label,
                    product.group_name.trim(),
                    if product.area_prices_json.trim().is_empty() { "[]" } else { product.area_prices_json.as_str() },
                    if product.kind.trim().is_empty() { crate::domain::ITEM_KIND_DISH } else { product.kind.as_str() },
                    if product.schedule_json.trim().is_empty() { "[]" } else { product.schedule_json.as_str() },
                    product.allergens.trim(),
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn item_images_dir(&self) -> Result<PathBuf, String> {
        let dir = self.path.parent().unwrap_or(Path::new(".")).join("item_images");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// Root for entry attachments (notes are DB-only; files land under this tree).
    pub fn attachments_dir(&self) -> Result<PathBuf, String> {
        let dir = self
            .path
            .parent()
            .unwrap_or(Path::new("."))
            .join("attachments");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    fn attachment_entity_dir(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
    ) -> Result<PathBuf, String> {
        let dir = self
            .attachments_dir()?
            .join(entity.as_str())
            .join(entity_id.trim());
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Ok(dir)
    }

    /// Import catalogue photo: JPG/PNG/WebP in → always stored as `.webp`.
    pub fn import_item_image(&self, product_id: &str, source: &Path) -> Result<String, String> {
        let dir = self.item_images_dir()?;
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp (stored as WebP)".into());
        }
        let file_name = format!("{product_id}.webp");
        let dest = dir.join(&file_name);
        media::write_image_as_webp_fit(source, &dest, ITEM_PHOTO_EDGE)?;
        Ok(format!("custom:{file_name}"))
    }

    /// True when a product or category still points at a photo of the
    /// removed template shelf (`shelf:…`), i.e. [`Self::materialize_shelf_photos_with`]
    /// has work to do.
    pub fn has_shelf_photos(&self) -> Result<bool, String> {
        let prefix = crate::menu_images::SHELF_KEY_PREFIX;
        Ok(self
            .list_products(true)?
            .iter()
            .any(|p| p.image_key.as_deref().is_some_and(|k| k.starts_with(prefix)))
            || self
                .list_categories()?
                .iter()
                .any(|c| c.image_key.starts_with(prefix)))
    }

    /// Copy any remaining `shelf:…` product/category photos into `item_images`
    /// as `custom:…`, so they are the shop's own and LAN Clients can fetch
    /// them. Without a fetcher only shelf files still on this device are used.
    pub fn materialize_shelf_photos(&self) -> Result<usize, String> {
        self.materialize_shelf_photos_with(&|_| None)
    }

    /// [`Self::materialize_shelf_photos`], taking a photo that is no longer on
    /// this device from `fetch` (given the shelf path, e.g.
    /// `snacks/paneer-65.webp`; it returns the file's bytes). The shelf left
    /// the app on 2026-12-21: an update that replaced the program's folder
    /// (repo builds, AUR) took the files away from dishes still pointing at
    /// them. Safe to call repeatedly; a photo that cannot be had stays a
    /// `shelf:` key and is tried again on the next run.
    pub fn materialize_shelf_photos_with(
        &self,
        fetch: &dyn Fn(&str) -> Option<Vec<u8>>,
    ) -> Result<usize, String> {
        let prefix = crate::menu_images::SHELF_KEY_PREFIX;
        let mut products = self.list_products(true)?;
        let categories = self.list_categories()?;
        let total = products
            .iter()
            .filter(|p| p.image_key.as_deref().is_some_and(|k| k.starts_with(prefix)))
            .count()
            + categories.iter().filter(|c| c.image_key.starts_with(prefix)).count();
        let total = total.max(1);
        report_import_progress(0, total)?;
        let staging = self.item_images_dir()?.join(".shelf-fetch");
        // A shelf photo as a file on disk: the device's own copy, or one
        // fetched into `staging` (removed again once imported).
        let source = |key: &str| -> Option<(PathBuf, bool)> {
            let local = crate::menu_images::resolve_image_path(Some(key), "", Path::new(""));
            if local.is_file() {
                return Some((local, false));
            }
            let rel = key.trim_start_matches(prefix);
            if !crate::menu_images::is_shelf_rel_path(rel) {
                return None;
            }
            let bytes = fetch(rel)?;
            std::fs::create_dir_all(&staging).ok()?;
            let file = staging.join(rel.replace('/', "__"));
            std::fs::write(&file, bytes).ok()?;
            Some((file, true))
        };
        let mut n = 0usize;
        let mut step = 0usize;
        for p in &mut products {
            import_cancelled()?;
            let Some(key) = p.image_key.clone().filter(|k| k.starts_with(prefix)) else {
                continue;
            };
            step += 1;
            if let Some((src, fetched)) = source(&key) {
                let imported = self.import_item_image(&p.id, &src);
                if fetched {
                    let _ = std::fs::remove_file(&src);
                }
                match imported {
                    Ok(new_key) => {
                        p.image_key = Some(new_key);
                        self.upsert_product(p)?;
                        n += 1;
                    }
                    // A fetched file that is not a photo: leave the key for the next run.
                    Err(_) if fetched => {}
                    Err(e) => return Err(e),
                }
            }
            report_import_progress(step, total)?;
        }
        for c in categories {
            import_cancelled()?;
            if !c.image_key.starts_with(prefix) {
                continue;
            }
            step += 1;
            if let Some((src, fetched)) = source(&c.image_key) {
                let imported = self.import_category_image(&c.id, &src);
                if fetched {
                    let _ = std::fs::remove_file(&src);
                }
                match imported {
                    Ok(new_key) => {
                        self.set_category_image(&c.id, &new_key)?;
                        n += 1;
                    }
                    Err(_) if fetched => {}
                    Err(e) => return Err(e),
                }
            }
            report_import_progress(step, total)?;
        }
        let _ = std::fs::remove_dir(&staging);
        report_import_progress(total, total)?;
        Ok(n)
    }

    pub fn add_attachment_note(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
        label: &str,
        body: &str,
        actor: &StaffMember,
    ) -> Result<EntryAttachment, String> {
        self.assert_server_writer("Add note")?;
        let entity_id = entity_id.trim();
        if entity_id.is_empty() {
            return Err("Select an entry first".into());
        }
        let body = body.trim();
        if body.is_empty() {
            return Err("Note text required".into());
        }
        let times = EventTimes::capture(None);
        let id = new_id();
        let label = if label.trim().is_empty() {
            "Note".into()
        } else {
            label.trim().to_string()
        };
        self.conn
            .execute(
                "INSERT INTO entry_attachments(
                    id, entity_kind, entity_id, created_at, user_at, device_at,
                    kind, label, body, stored_name, mime, bytes, actor_id, actor_name
                 ) VALUES(?1,?2,?3,?4,?5,?6,'note',?7,?8,'','text/plain',0,?9,?10)",
                params![
                    id,
                    entity.as_str(),
                    entity_id,
                    times.user_at,
                    times.user_at,
                    times.device_at,
                    label,
                    body,
                    actor.id,
                    actor.name
                ],
            )
            .map_err(|e| e.to_string())?;
        self.get_attachment(&id)?
            .ok_or_else(|| "Note missing after insert".into())
    }

    /// Photo → always WebP on disk.
    pub fn add_attachment_image(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
        source: &Path,
        label: &str,
        actor: &StaffMember,
    ) -> Result<EntryAttachment, String> {
        self.assert_server_writer("Attach photo")?;
        let entity_id = entity_id.trim();
        if entity_id.is_empty() {
            return Err("Select an entry first".into());
        }
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_image_ext(&ext) {
            return Err("Use jpg, jpeg, png, or webp".into());
        }
        let id = new_id();
        let stored_name = format!("{id}.webp");
        let dest = self.attachment_entity_dir(entity, entity_id)?.join(&stored_name);
        let bytes = media::write_image_as_webp(source, &dest)? as i64;
        let times = EventTimes::capture(None);
        let label = if label.trim().is_empty() {
            source
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Photo")
                .to_string()
        } else {
            label.trim().to_string()
        };
        self.insert_attachment_row(AttachmentInsert {
            id: &id,
            entity,
            entity_id,
            times: &times,
            kind: AttachmentKind::Image,
            label: &label,
            body: "",
            stored_name: &stored_name,
            mime: "image/webp",
            bytes,
            actor,
        })?;
        self.get_attachment(&id)?
            .ok_or_else(|| "Photo missing after insert".into())
    }

    /// PDF / txt copied as-is.
    pub fn add_attachment_file(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
        source: &Path,
        label: &str,
        actor: &StaffMember,
    ) -> Result<EntryAttachment, String> {
        self.assert_server_writer("Attach file")?;
        let entity_id = entity_id.trim();
        if entity_id.is_empty() {
            return Err("Select an entry first".into());
        }
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !media::is_doc_ext(&ext) {
            return Err("Use pdf or txt".into());
        }
        let id = new_id();
        let stored_name = format!("{id}.{ext}");
        let dest = self.attachment_entity_dir(entity, entity_id)?.join(&stored_name);
        fs::copy(source, &dest).map_err(|e| e.to_string())?;
        let bytes = fs::metadata(&dest).map(|m| m.len() as i64).unwrap_or(0);
        let mime = if ext == "pdf" {
            "application/pdf"
        } else {
            "text/plain"
        };
        let times = EventTimes::capture(None);
        let label = if label.trim().is_empty() {
            source
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("Document")
                .to_string()
        } else {
            label.trim().to_string()
        };
        self.insert_attachment_row(AttachmentInsert {
            id: &id,
            entity,
            entity_id,
            times: &times,
            kind: AttachmentKind::File,
            label: &label,
            body: "",
            stored_name: &stored_name,
            mime,
            bytes,
            actor,
        })?;
        self.get_attachment(&id)?
            .ok_or_else(|| "File missing after insert".into())
    }

    fn insert_attachment_row(&self, row: AttachmentInsert<'_>) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO entry_attachments(
                    id, entity_kind, entity_id, created_at, user_at, device_at,
                    kind, label, body, stored_name, mime, bytes, actor_id, actor_name
                 ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
                params![
                    row.id,
                    row.entity.as_str(),
                    row.entity_id,
                    row.times.user_at,
                    row.times.user_at,
                    row.times.device_at,
                    row.kind.as_str(),
                    row.label,
                    row.body,
                    row.stored_name,
                    row.mime,
                    row.bytes,
                    row.actor.id,
                    row.actor.name
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_attachment(&self, id: &str) -> Result<Option<EntryAttachment>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, entity_kind, entity_id, created_at, user_at, device_at,
                        kind, label, body, stored_name, mime, bytes, actor_id, actor_name
                 FROM entry_attachments WHERE id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let row = stmt
            .query_row(params![id], row_to_attachment)
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(row)
    }

    pub fn list_attachments(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
    ) -> Result<Vec<EntryAttachment>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, entity_kind, entity_id, created_at, user_at, device_at,
                        kind, label, body, stored_name, mime, bytes, actor_id, actor_name
                 FROM entry_attachments
                 WHERE entity_kind = ?1 AND entity_id = ?2
                 ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![entity.as_str(), entity_id.trim()], row_to_attachment)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn delete_attachment(&self, id: &str) -> Result<(), String> {
        self.assert_server_writer("Delete attachment")?;
        if let Some(att) = self.get_attachment(id)?
            && !att.stored_name.is_empty()
                && let Some(entity) = AttachmentEntity::parse(&att.entity_kind) {
                    let path = self
                        .attachment_entity_dir(entity, &att.entity_id)?
                        .join(&att.stored_name);
                    let _ = fs::remove_file(path);
                }
        self.conn
            .execute("DELETE FROM entry_attachments WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn attachment_abs_path(&self, att: &EntryAttachment) -> Result<PathBuf, String> {
        let entity = AttachmentEntity::parse(&att.entity_kind)
            .ok_or_else(|| "Unknown attachment entity".to_string())?;
        if att.stored_name.trim().is_empty() {
            return Err("No file on this attachment".into());
        }
        Ok(self
            .attachment_entity_dir(entity, &att.entity_id)?
            .join(&att.stored_name))
    }

    /// Short lines for receipts / reports.
    pub fn attachments_summary_text(
        &self,
        entity: AttachmentEntity,
        entity_id: &str,
    ) -> Result<String, String> {
        let list = self.list_attachments(entity, entity_id)?;
        if list.is_empty() {
            return Ok(String::new());
        }
        let mut out = String::from("Attachments:\n");
        for a in list {
            match a.kind.as_str() {
                "note" => {
                    let preview: String = a.body.chars().take(80).collect();
                    out.push_str(&format!("  note: {preview}\n"));
                }
                "image" => out.push_str(&format!("  image: {} ({})\n", a.label, a.stored_name)),
                _ => out.push_str(&format!("  file: {} ({})\n", a.label, a.stored_name)),
            }
        }
        Ok(out)
    }

    pub fn finalize_sale(
        &self,
        draft: &SaleDraft,
        pay: PayMethod,
        table_id: Option<&str>,
        customer_id: Option<&str>,
        actor: &StaffMember,
    ) -> Result<Sale, String> {
        let redeem = SaleRedeem::default();
        self.write_sale(SaleWrite {
            draft,
            pay,
            table_id,
            customer_id,
            actor,
            parts: &[],
            redeem: &redeem,
        })
    }

    /// Like [`Self::finalize_sale`], with loyalty / wallet / voucher debits
    /// inside the same transaction as the sale.
    pub fn finalize_sale_redeem(
        &self,
        draft: &SaleDraft,
        pay: PayMethod,
        table_id: Option<&str>,
        customer_id: Option<&str>,
        actor: &StaffMember,
        redeem: &SaleRedeem,
    ) -> Result<Sale, String> {
        self.write_sale(SaleWrite {
            draft,
            pay,
            table_id,
            customer_id,
            actor,
            parts: &[],
            redeem,
        })
    }

    /// One sale, whole: every check (rights, stock, the table's order) is
    /// made inside the same unit of work as the write, so a payment from a
    /// tablet and one at the counter cannot both pass a check only one of
    /// them should (the last plate of stock, the same table twice).
    /// Loyalty / wallet / voucher debits (when `redeem` is set) land in the
    /// same transaction — never before it.
    fn write_sale(&self, sale: SaleWrite<'_>) -> Result<Sale, String> {
        self.in_transaction(|| self.write_sale_unit(sale))
    }

    fn write_sale_unit(&self, sale: SaleWrite<'_>) -> Result<Sale, String> {
        let SaleWrite {
            draft,
            pay,
            table_id,
            customer_id,
            actor,
            parts,
            redeem,
        } = sale;
        if self.is_setup_copy() {
            return Err(setup::MSG_COPY_NO_BILLS.into());
        }
        if !self.can_finalize_on_device()? {
            return Err("Client is not paired to a Server — connect first".into());
        }
        if !actor.can_access_sell() {
            return Err("Not allowed to sell".into());
        }
        // Settle is rights-gated (Allowed / WithApproval / Denied). Waiter
        // preset is Denied; owner may allow Take payment on a handheld.
        self.check_right(actor, crate::domain::Right::Settle, None)?;
        // Discretionary cart discount is a right of its own (PIN here on the
        // Server — never trusted from the device). Till redeem (loyalty /
        // wallet / voucher) applies as discount_paise with reason
        // "Till redeem · …" but must not require Right::Discount — a Cashier
        // with Discount Denied may still redeem customer balance.
        let redeem_paise = redeem.loyalty_points.saturating_mul(100)
            + redeem.wallet_paise.max(0)
            + redeem.voucher_paise.max(0);
        // What is redeemed is what the bill takes off, never more: points,
        // wallet or a voucher left from another bill (a parked draft, a
        // moved table, an extra till's last sale) or bigger than this bill
        // were debited in full while the bill came off by less or nothing.
        // And a till-redeem discount is only ever paid for by a redeem.
        let till_redeem_discount = draft.discount_reason.starts_with("Till redeem");
        if redeem_paise > draft.discount_paise.max(0)
            || (till_redeem_discount && redeem_paise != draft.discount_paise)
        {
            return Err(crate::domain::redeem_not_on_bill());
        }
        let discretionary = (draft.discount_paise - redeem_paise).max(0);
        let discount_approver = if discretionary > 0 {
            if draft.discount_reason.trim().is_empty() {
                return Err("Say why the bill is discounted".into());
            }
            let pin = Some(draft.discount_approval_pin.as_str()).filter(|p| !p.trim().is_empty());
            self.check_right(actor, crate::domain::Right::Discount, pin)?
        } else {
            None
        };
        draft.assert_balanced()?;
        // Paying closes the table's whole order: the bill must be that order.
        if let Some(tid) = table_id.filter(|t| !t.trim().is_empty()) {
            self.check_table_bill(tid, draft)?;
        }
        if draft.total_paise == 0 && !self.allow_zero_sales()? {
            return Err("Zero-value sales are turned off in Settings".into());
        }
        let credit_part = parts
            .iter()
            .find(|(m, _)| m.is_credit())
            .map(|(_, a)| *a);
        let credit_amount = credit_part.unwrap_or_else(|| {
            if pay.is_credit() {
                // Taxed total is resolved below; untaxed draft total is enough
                // to know whether any credit is owed for the customer gate.
                draft.total_paise
            } else {
                0
            }
        });
        let needs_customer = credit_amount > 0 || !redeem.is_empty();
        if needs_customer && customer_id.is_none() {
            return Err(if !redeem.is_empty() {
                "Pick a customer to redeem loyalty, wallet or voucher".into()
            } else {
                "Pick a customer for Credit".into()
            });
        }
        // The bill's customer is optional on any bill (picked or typed on
        // the till): kept on the sale whatever the tender, so the bill can go
        // to them on WhatsApp and their visits count. Until 2026-12-22 it was
        // dropped unless the bill had a Credit part or a redeem, and a bill
        // for a customer with a phone then went nowhere.
        if let Some(cid) = customer_id {
            let exists: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM customers WHERE id = ?1 AND active = 1",
                    params![cid],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if exists == 0 {
                return Err("Customer not found".into());
            }
            // Credit limit gate for khata (credit) bills.
            let credit_amount_estimate = credit_part.unwrap_or_else(|| {
                if pay.is_credit() {
                    draft.total_paise
                } else {
                    0
                }
            });
            if credit_amount_estimate > 0 {
                let cust = self
                    .get_customer(cid)?
                    .ok_or_else(|| "Customer not found".to_string())?;
                // Credit limit gate for account sales (0 limit = no limit set).
                if cust.credit_limit_paise > 0
                    && cust.balance_paise.saturating_add(credit_amount_estimate)
                        > cust.credit_limit_paise
                {
                    return Err(format!(
                        "Credit limit exceeded: outstanding {} / limit {} (paise)",
                        cust.balance_paise, cust.credit_limit_paise
                    ));
                }
            }
        }

        let branch_id = self.active_branch_id()?;
        let stations = self.list_stations()?;
        // Person rights: refuse kitchens outside this user's allowed stations
        // before anything is written. Empty station_id is "Kitchen (no
        // station)" — no rights check, no menu fallback (that reprinted).
        let feats = actor.effective_features();
        for line in draft.lines.iter().filter(|l| !l.kot_sent) {
            let sid = line.station_id.trim();
            if !sid.is_empty() && !feats.allows_kot_station(sid) {
                let name = stations
                    .iter()
                    .find(|s| s.id == sid)
                    .map(|s| s.name.as_str())
                    .unwrap_or(sid);
                return Err(format!("Not allowed to use kitchen: {name}"));
            }
        }
        // The country pack decides whether tax is *extracted* from what the
        // seller quoted or *added* on top of it. Stock and kitchen routing come
        // from the same pass over the catalogue.
        let fiscal_settings = self.fiscal_settings()?;
        let pricing = fiscal_settings.tax_pricing;
        let mut tax_paise = 0i64;
        let mut by_station: Vec<(String, Vec<String>)> = Vec::new();
        let mut stock_hits: Vec<(String, i64)> = Vec::new();
        for line in &draft.lines {
            let product = self.get_product(&line.product_id)?;
            let (tax_bps, tracked) = product
                .as_ref()
                .map(|p| (p.tax_bps, p.tracks_stock()))
                .unwrap_or((0, false));
            tax_paise = tax_paise
                .saturating_add(fiscal::tax_on_amount(line.line_total_paise, tax_bps, pricing));
            // Lines the kitchen already has (sent on the table's running
            // order, or a counter KOT before payment) are not fired again.
            // Cart/draft station only — empty stays "Kitchen (no station)".
            if !line.kot_sent {
                let station_id = line.station_id.trim().to_string();
                let label = kot_line_label(line);
                match by_station.iter_mut().find(|(sid, _)| *sid == station_id) {
                    Some((_, items)) => items.push(label),
                    None => by_station.push((station_id, vec![label])),
                }
            }
            if tracked && line.qty > 0 {
                // Aggregate per item: two lines of the same product still have
                // to fit inside one on-hand count.
                match stock_hits.iter_mut().find(|(pid, _)| *pid == line.product_id) {
                    Some((_, qty)) => *qty = qty.saturating_add(line.qty),
                    None => stock_hits.push((line.product_id.clone(), line.qty)),
                }
            }
        }
        // Refuse the oversell before anything is written. The decrement used to
        // clamp at zero, which quietly sold stock the shop did not have and
        // left the count lying about it.
        for (product_id, qty) in &stock_hits {
            let product = self
                .get_product(product_id)?
                .ok_or_else(|| "Product not found".to_string())?;
            if product.stock_qty < *qty {
                return Err(format!(
                    "Not enough stock for {}: {} on hand, {qty} on the bill",
                    product.name, product.stock_qty
                ));
            }
        }
        // Inclusive: the charged total is exactly what the cart quoted.
        // Exclusive: tax lands on top, and that higher figure is what the
        // customer pays, what the credit ledger records, and what the day
        // totals count.
        let service_paise = fiscal_settings.service_on(draft.lines_total_paise);
        let total_paise = fiscal::gross_with_tax(draft.total_paise, tax_paise, pricing)
            .saturating_add(service_paise);
        let net_paise = fiscal::net_of_tax(draft.total_paise, tax_paise, pricing);
        let tax_label = fiscal_settings.tax_label().to_string();

        let sale_id = new_id();
        let branch_code = self.active_branch()?.code;
        let times = EventTimes::capture(draft.user_at.as_deref());
        let created_at = times.user_at.clone(); // books day = user time

        // Debits share this unit of work with the sale write below (outer
        // `in_transaction`). Never redeem before entering write_sale.
        if !redeem.is_empty() {
            let cid = customer_id.ok_or_else(|| {
                "Pick a customer to redeem loyalty, wallet or voucher".to_string()
            })?;
            if redeem.voucher_paise > 0 && !redeem.voucher_code.trim().is_empty() {
                let bal = self.voucher_balance(&redeem.voucher_code)?;
                if bal < redeem.voucher_paise {
                    return Err(
                        "Voucher balance changed — clear redeem and try again".into(),
                    );
                }
            }
            if redeem.loyalty_points > 0 {
                self.redeem_loyalty(cid, redeem.loyalty_points, actor)?;
            }
            if redeem.wallet_paise > 0 {
                self.wallet_spend(cid, redeem.wallet_paise, actor)?;
            }
            if redeem.voucher_paise > 0 && !redeem.voucher_code.trim().is_empty() {
                self.redeem_voucher(&redeem.voucher_code, redeem.voucher_paise, actor)?;
            }
        }
        // What this bill takes from (and earns for) its customer, so a void,
        // refund, undo or amend can put it right.
        if let Some(cid) = customer_id {
            self.record_sale_redeem(&sale_id, cid, redeem)?;
        }

        let tx = self.begin()?;

        // Prefer the INV already printed on the running bill (Print bill), so
        // the guest paper and the books share one number. Otherwise reserve
        // inside this sale's transaction so a crash can never hand the same
        // number to two bills.
        let invoice_no = {
            let reused = table_id
                .filter(|t| !t.trim().is_empty())
                .and_then(|tid| self.running_order(tid).ok().flatten())
                .and_then(|o| self.meta_get(&format!("running_invoice_{}", o.id)).ok().flatten())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            match reused {
                Some(inv) => inv,
                None => reserve_invoice_no(&tx, &branch_code)?,
            }
        };
        let extras_json = if draft.extras_json.trim().is_empty() {
            "[]".into()
        } else {
            draft.extras_json.clone()
        };
        let created_by_name = actor.lock_label();
        tx.execute(
            "INSERT INTO sales(
                id, created_at, total_paise, lines_total_paise, rounding_paise,
                pay_method, status, table_id, customer_id, created_by_id, created_by_name,
                branch_id, order_type, tax_paise, tax_pricing, tax_label, net_paise,
                service_paise, invoice_no, money_lane, user_at, device_at, server_at,
                extras_json
             )
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'completed', ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            params![
                sale_id,
                created_at,
                total_paise,
                draft.lines_total_paise,
                draft.rounding_paise,
                pay.as_str(),
                table_id,
                customer_id,
                actor.id,
                created_by_name,
                branch_id,
                draft.order_type.as_str(),
                tax_paise,
                pricing.as_str(),
                tax_label,
                net_paise,
                service_paise,
                invoice_no,
                draft.money_lane.as_str(),
                times.user_at,
                times.device_at,
                times.server_at,
                extras_json
            ],
        )
        .map_err(|e| e.to_string())?;
        if draft.discount_paise > 0 {
            let reason = match &discount_approver {
                Some(a) => format!("{} (approved by {})", draft.discount_reason.trim(), a.name),
                None => draft.discount_reason.trim().to_string(),
            };
            tx.execute(
                "UPDATE sales SET discount_paise = ?2, discount_reason = ?3 WHERE id = ?1",
                params![sale_id, draft.discount_paise, reason],
            )
            .map_err(|e| e.to_string())?;
        }

        if !draft.notify_phone.trim().is_empty() {
            let row = crate::notify::draft_order_alert(
                draft.notify_phone.trim(),
                &invoice_no,
                &format!("Your bill {invoice_no} is recorded. Thank you!"),
            );
            tx.execute(
                "INSERT INTO notify_outbox(
                    id, created_at, channel, to_addr, template_key, payload_json, status, last_error
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, '')",
                params![
                    row.id,
                    row.created_at,
                    row.channel,
                    row.to_addr,
                    row.template_key,
                    row.payload_json,
                    row.status
                ],
            )
            .map_err(|e| e.to_string())?;
        }

        let tenders: Vec<(&str, i64)> = if parts.is_empty() {
            vec![(pay.as_str(), total_paise)]
        } else {
            let sum: i64 = parts.iter().map(|(_, amount)| *amount).sum();
            if sum != total_paise {
                return Err(format!(
                    "Split parts ({sum}) must equal bill ({total_paise})"
                ));
            }
            parts
                .iter()
                .map(|(method, amount)| (method.as_str(), *amount))
                .collect()
        };
        for (method, amount) in tenders {
            tx.execute(
                "INSERT INTO sale_payments(id, sale_id, pay_method, amount_paise)
                 VALUES(?1, ?2, ?3, ?4)",
                params![new_id(), sale_id, method, amount],
            )
            .map_err(|e| e.to_string())?;
        }

        for line in &draft.lines {
            tx.execute(
                "INSERT INTO sale_lines(sale_id, product_id, name, unit_price_paise, qty, line_total_paise, note, qty_milli, unit_label, modifiers_json)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    sale_id,
                    line.product_id,
                    line.name,
                    line.unit_price_paise,
                    line.qty,
                    line.line_total_paise,
                    line.note,
                    if line.qty_milli > 0 { line.qty_milli } else { line.qty.saturating_mul(1000) },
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

        let table_prefix = match table_id {
            Some(tid) => tx
                .query_row(
                    "SELECT name FROM tables_dining WHERE id = ?1",
                    params![tid],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(|e| e.to_string())?
                .map(|n| format!("{n} · "))
                .unwrap_or_default(),
            None => String::new(),
        };

        // Off the shelf: each counted item on the bill (untracked, −1, stays
        // untracked; refused above when short), then what each dish used
        // (its recipe). The rows travel inside the sale's cloud event below:
        // a device that pulls the sale moves the same stock.
        let portions: Vec<(String, i64)> =
            draft.lines.iter().map(|l| (l.product_id.clone(), l.qty)).collect();
        let stock_moves = stock_sync::take_sale_stock(
            &tx,
            &sale_id,
            &portions,
            &branch_id,
            (&actor.id, &actor.name),
            &times,
            stock_sync::Shelf::Refuse,
        )?;

        if !draft.delivery_by.trim().is_empty() {
            tx.execute(
                "INSERT INTO sale_delivery(sale_id, delivery_by) VALUES(?1, ?2)",
                params![sale_id, draft.delivery_by.trim()],
            )
            .map_err(|e| e.to_string())?;
        }

        // Counter mode: skip kitchen tickets so takeaway cash flow stays quiet.
        let venue_mode = VenueMode::parse(
            &tx.query_row(
                "SELECT value FROM meta WHERE key = 'venue_mode'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or_else(|| "restaurant".into()),
        );

        if table_id.is_none() {
            // The counter order is paid: drop this person's saved unfinished
            // order in the same transaction, so a restart can never bring a
            // paid order back to be charged again.
            tx.execute(
                "DELETE FROM meta WHERE key = ?1",
                params![store_counter_drafts::counter_wip_key(&actor.id)],
            )
            .map_err(|e| e.to_string())?;
        }

        if let Some(tid) = table_id {
            // Close kitchen tickets already sent this visit (and leftovers)
            // *before* any new finalize KOTs, so pay-then-cook tickets stay open
            // and the next seating is not stuck "In kitchen".
            tx.execute(
                "UPDATE kot_tickets SET status = ?1
                  WHERE table_id = ?2 AND status NOT IN ('completed', 'cancelled')",
                params![KotStatus::Completed.as_str(), tid],
            )
            .map_err(|e| e.to_string())?;
        }

        if venue_mode.creates_kot() {
            // One ticket per station on the bill so a big kitchen does not have
            // to read the whole order at every counter. Items with no station
            // land on a single unassigned ticket. Only lines not already sent
            // as a KOT (`kot_sent`) are fired here.
            for (station_id, items) in &by_station {
                let station_name = stations
                    .iter()
                    .find(|s| s.id == *station_id)
                    .map(|s| s.name.clone())
                    .unwrap_or_default();
                let head = if station_name.is_empty() {
                    String::new()
                } else {
                    format!("[{station_name}] ")
                };
                // No table (counter, takeaway, delivery): the bill number
                // stands where the table would, so the cook can call the
                // order out — the ticket used to say only "Kitchen · 1 min".
                let place = if table_prefix.is_empty() && !invoice_no.trim().is_empty() {
                    format!("{} · ", invoice_no.trim())
                } else {
                    table_prefix.clone()
                };
                tx.execute(
                    "INSERT INTO kot_tickets(
                        id, sale_id, created_at, status, summary, branch_id, station_id,
                        table_id, total_paise, created_by
                     ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        new_id(),
                        sale_id,
                        created_at,
                        KotStatus::New.as_str(),
                        format!("{place}{head}{}", items.join(", ")),
                        branch_id,
                        station_id,
                        // Never tie a finalize-time KOT to a table id: the
                        // table is freed on pay, and a leftover open ticket
                        // stuck the next seating on "In kitchen". Counter
                        // tickets (no table) already used an empty id.
                        "",
                        0,
                        // Same name a table's KOT carries (not the
                        // "Name (Role)" lock label).
                        actor.name
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
        }

        if let Some(tid) = table_id {
            // Payment recorded → table is Free for the next guests (no
            // stuck "Paid / Ready" step — that confused every service test).
            tx.execute(
                "UPDATE tables_dining
                    SET status = ?1, active_sale_id = NULL, occupied_at = '', paid_at = ''
                  WHERE id = ?2",
                params![TableStatus::Available.as_str(), tid],
            )
            .map_err(|e| e.to_string())?;
            Store::settle_running_order_tx(&tx, tid, &sale_id)?;
            tx.execute(
                "INSERT INTO meta(key, value) VALUES(?1, '')
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![format!("table_draft_{tid}")],
            )
            .map_err(|e| e.to_string())?;
        }

        // Full Credit bill, or Credit portion of a mixed bill.
        let credit_amount = credit_part.unwrap_or_else(|| {
            if pay.is_credit() {
                total_paise
            } else {
                0
            }
        });
        if credit_amount > 0
            && let Some(cid) = customer_id {
                // Prepaid covers the credit portion first; remainder is new udhaar.
                let bal: i64 = tx
                    .query_row(
                        "SELECT COALESCE(SUM(amount_paise), 0) FROM credit_ledger WHERE customer_id = ?1",
                        params![cid],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                let prepaid = (-bal).max(0);
                let applied = credit_amount.min(prepaid);
                let on_credit = credit_amount - applied;
                if applied > 0 {
                    tx.execute(
                        "INSERT INTO credit_ledger(
                            id, customer_id, created_at, kind, amount_paise,
                            sale_id, pay_method, actor_id, actor_name, detail,
                            user_at, device_at, server_at
                         ) VALUES(?1, ?2, ?3, 'apply', ?4, ?5, NULL, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            new_id(),
                            cid,
                            created_at,
                            applied,
                            sale_id,
                            actor.id,
                            actor.name,
                            format!("Applied advance on sale {sale_id}"),
                            times.user_at,
                            times.device_at,
                            times.server_at
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                }
                if on_credit > 0 {
                    tx.execute(
                        "INSERT INTO credit_ledger(
                            id, customer_id, created_at, kind, amount_paise,
                            sale_id, pay_method, actor_id, actor_name, detail,
                            user_at, device_at, server_at
                         ) VALUES(?1, ?2, ?3, 'sale', ?4, ?5, NULL, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            new_id(),
                            cid,
                            created_at,
                            on_credit,
                            sale_id,
                            actor.id,
                            actor.name,
                            format!("Credit on sale {sale_id}"),
                            times.user_at,
                            times.device_at,
                            times.server_at
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }

        let audit_detail = if draft.rounding_paise != 0 {
            format!(
                "{sale_id} charged={total_paise} lines={} round={} {} cust={}",
                draft.lines_total_paise,
                draft.rounding_paise,
                pay.as_str(),
                customer_id.unwrap_or("-")
            )
        } else {
            format!(
                "{sale_id} {total_paise} {} cust={}",
                pay.as_str(),
                customer_id.unwrap_or("-")
            )
        };
        tx.execute(
            "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
             VALUES(?1, ?2, ?3, ?4, 'sale.finalize', ?5)",
            params![
                new_id(),
                created_at,
                actor.id,
                actor.name,
                audit_detail
            ],
        )
        .map_err(|e| e.to_string())?;

        let sale = Sale {
            id: sale_id.clone(),
            invoice_no,
            created_at: created_at.clone(),
            user_at: times.user_at.clone(),
            device_at: times.device_at.clone(),
            server_at: times.server_at.clone(),
            lines_total_paise: draft.lines_total_paise,
            rounding_paise: draft.rounding_paise,
            total_paise,
            pay_method: pay.as_str().into(),
            status: "completed".into(),
            table_id: table_id.map(|s| s.to_string()),
            customer_id: customer_id.map(|s| s.to_string()),
            created_by_id: actor.id.clone(),
            created_by_name,
            branch_id: branch_id.clone(),
            order_type: draft.order_type.as_str().into(),
            tax_paise,
            tax_pricing: pricing.as_str().into(),
            tax_label,
            net_paise,
            service_paise,
            money_lane: draft.money_lane.as_str().into(),
            extras_json,
            lines: draft.lines.clone(),
        };

        // Durable queue for a future cloud push — committed with the sale so a
        // crash can never lose the event while keeping the sale. The stock
        // rows the sale wrote ride along (`stock_moves`, store_stock_sync).
        let mut payload = serde_json::to_value(&sale).map_err(|e| e.to_string())?;
        payload["stock_moves"] = serde_json::to_value(&stock_moves).map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO sync_outbox(
                id, branch_id, created_at, event_type, payload_json, synced_at
             ) VALUES(?1, ?2, ?3, 'sale.finalize', ?4, '')",
            params![new_id(), branch_id, created_at, payload.to_string()],
        )
        .map_err(|e| e.to_string())?;

        tx.commit().map_err(|e| e.to_string())?;

        // Local loyalty: 1 point per ₹10 paid when a customer is on the bill,
        // noted on the bill so a void, refund or amend takes it back.
        if customer_id.is_some() {
            let _ = self.settle_sale_earned_points(&sale_id, total_paise, actor);
        }

        Ok(sale)
    }

    pub fn get_sale(&self, sale_id: &str) -> Result<Option<Sale>, String> {
        let mut sale = self
            .conn
            .query_row(
                &format!("SELECT {SALE_COLUMNS} FROM sales WHERE id = ?1"),
                params![sale_id],
                row_to_sale,
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(ref mut s) = sale {
            s.lines = self.sale_lines(&s.id)?;
        }
        Ok(sale)
    }

    /// Replace the live sale with a new draft. Previous live state is appended
    /// to `sale_revisions` (who / when / reason / full previous snapshot).
    pub fn amend_sale(
        &self,
        sale_id: &str,
        draft: &SaleDraft,
        pay: PayMethod,
        reason: &str,
        actor: &StaffMember,
    ) -> Result<Sale, String> {
        // A Client's sales table is a sync cache, so amending it locally would
        // be overwritten by the next snapshot. Terminals go through `/amend`.
        self.assert_server_writer("Amend sales")?;
        if !actor.role.can_amend_sale() {
            return Err("Not allowed to amend sales".into());
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Amend reason required".into());
        }
        draft.assert_balanced()?;
        if draft.total_paise == 0 && !self.allow_zero_sales()? {
            return Err("Zero-value sales are turned off in Settings".into());
        }

        let previous = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        if previous.status != "completed" {
            return Err("Only completed sales can be amended".into());
        }

        // Re-price the amended bill through the same country pack the till
        // uses, so an exclusive-tax shop's corrected total still carries tax.
        let (tax_paise, total_paise, fiscal_settings) = self.resolve_draft_tax(draft)?;
        let pricing = fiscal_settings.tax_pricing;
        let service_paise = fiscal_settings.service_on(draft.lines_total_paise);
        let net_paise = fiscal::net_of_tax(draft.total_paise, tax_paise, pricing);
        let tax_label = fiscal_settings.tax_label().to_string();

        // How the amended bill was paid. Every report reads the bill's
        // tenders, so they are rewritten with it; a bill still "in parts"
        // keeps its parts only while they add up to it (Amend has no part
        // amounts to type). Before 1.0.13 the old tenders stayed: the day
        // report, Reports and the receipt said cash after an amend to UPI.
        let old_tenders = self.sale_tenders(sale_id)?;
        let new_tenders: Vec<(String, i64)> = if pay.is_split() {
            let sum: i64 = old_tenders.iter().map(|(_, a)| *a).sum();
            if previous.pay_method != "split" || sum != total_paise {
                return Err(crate::domain::amend_split_needs_way());
            }
            old_tenders.clone()
        } else {
            vec![(pay.as_str().to_string(), total_paise)]
        };
        let credit_of = |t: &[(String, i64)]| -> i64 {
            t.iter()
                .filter(|(m, _)| PayMethod::parse(m).is_some_and(|m| m.is_credit()))
                .map(|(_, a)| *a)
                .sum()
        };
        let new_credit = credit_of(&new_tenders);
        let customer_id = previous
            .customer_id
            .clone()
            .filter(|c| !c.trim().is_empty());
        if new_credit > 0 && customer_id.is_none() {
            return Err(crate::domain::amend_credit_needs_customer());
        }
        // What the customer owes for this bill now (credit rows, an advance
        // it used), to be put right when the credit part changes.
        let old_owed: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(amount_paise), 0) FROM credit_ledger
                  WHERE sale_id = ?1 AND kind IN ('sale', 'apply')",
                params![sale_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        let previous_json =
            serde_json::to_string(&previous).map_err(|e| e.to_string())?;
        let revised_at = Local::now().to_rfc3339();
        let revision_id = new_id();

        let tx = self.begin()?;
        tx.execute(
            "INSERT INTO sale_revisions(
                id, sale_id, revised_at, actor_id, actor_name, reason, previous_json
             ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                revision_id,
                sale_id,
                revised_at,
                actor.id,
                actor.name,
                reason,
                previous_json
            ],
        )
        .map_err(|e| e.to_string())?;

        let updated = tx
            .execute(
                "UPDATE sales SET
                    total_paise = ?1,
                    lines_total_paise = ?2,
                    rounding_paise = ?3,
                    pay_method = ?4,
                    tax_paise = ?5,
                    tax_pricing = ?6,
                    tax_label = ?7,
                    net_paise = ?8,
                    service_paise = ?9
                 WHERE id = ?10 AND status = 'completed'",
                params![
                    total_paise,
                    draft.lines_total_paise,
                    draft.rounding_paise,
                    pay.as_str(),
                    tax_paise,
                    pricing.as_str(),
                    tax_label,
                    net_paise,
                    service_paise,
                    sale_id
                ],
            )
            .map_err(|e| e.to_string())?;
        if updated == 0 {
            return Err("Sale not found or not amendable".into());
        }

        // Correcting a bill corrects the shelf too: a line dropped from 3 to 1
        // puts two back, a line raised takes more out. Refused outright when
        // the correction would book stock the shop does not have.
        apply_amend_stock(&tx, sale_id, &previous, draft, actor, &revised_at)?;

        tx.execute("DELETE FROM sale_lines WHERE sale_id = ?1", params![sale_id])
            .map_err(|e| e.to_string())?;
        for line in &draft.lines {
            tx.execute(
                "INSERT INTO sale_lines(sale_id, product_id, name, unit_price_paise, qty, line_total_paise, note, qty_milli, unit_label, modifiers_json)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    sale_id,
                    line.product_id,
                    line.name,
                    line.unit_price_paise,
                    line.qty,
                    line.line_total_paise,
                    line.note,
                    if line.qty_milli > 0 { line.qty_milli } else { line.qty.saturating_mul(1000) },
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

        if new_tenders != old_tenders {
            tx.execute("DELETE FROM sale_payments WHERE sale_id = ?1", params![sale_id])
                .map_err(|e| e.to_string())?;
            for (method, amount) in &new_tenders {
                tx.execute(
                    "INSERT INTO sale_payments(id, sale_id, pay_method, amount_paise)
                     VALUES(?1, ?2, ?3, ?4)",
                    params![new_id(), sale_id, method, amount],
                )
                .map_err(|e| e.to_string())?;
            }
        }

        // The customer owes what the amended bill puts on credit: cash to
        // credit adds it, credit (or a credit part) to cash takes it off, a
        // new total changes it. An advance the customer had covers it first,
        // as on a new bill.
        if new_credit != old_owed {
            tx.execute(
                "DELETE FROM credit_ledger WHERE sale_id = ?1 AND kind IN ('sale', 'apply')",
                params![sale_id],
            )
            .map_err(|e| e.to_string())?;
            if new_credit > 0
                && let Some(cid) = customer_id.as_deref()
            {
                let bal: i64 = tx
                    .query_row(
                        "SELECT COALESCE(SUM(amount_paise), 0) FROM credit_ledger WHERE customer_id = ?1",
                        params![cid],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?;
                let applied = new_credit.min((-bal).max(0));
                let times = EventTimes::capture(None);
                for (kind, amount, detail) in [
                    ("apply", applied, format!("Applied advance on sale {sale_id}")),
                    ("sale", new_credit - applied, format!("Credit on sale {sale_id}")),
                ] {
                    if amount <= 0 {
                        continue;
                    }
                    tx.execute(
                        "INSERT INTO credit_ledger(
                            id, customer_id, created_at, kind, amount_paise,
                            sale_id, pay_method, actor_id, actor_name, detail,
                            user_at, device_at, server_at
                         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            new_id(),
                            cid,
                            previous.created_at,
                            kind,
                            amount,
                            sale_id,
                            actor.id,
                            actor.name,
                            detail,
                            times.user_at,
                            times.device_at,
                            times.server_at
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
        }

        tx.execute(
            "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
             VALUES(?1, ?2, ?3, ?4, 'sale.amend', ?5)",
            params![
                new_id(),
                revised_at,
                actor.id,
                actor.name,
                format!(
                    "{sale_id}: {reason} · was {} now {total_paise} · rev {revision_id}",
                    previous.total_paise
                )
            ],
        )
        .map_err(|e| e.to_string())?;

        let sale = Sale {
            id: sale_id.to_string(),
            // Amending corrects a bill, it does not issue a new one.
            invoice_no: previous.invoice_no.clone(),
            created_at: previous.created_at.clone(),
            user_at: previous.user_at.clone(),
            device_at: previous.device_at.clone(),
            server_at: previous.server_at.clone(),
            lines_total_paise: draft.lines_total_paise,
            rounding_paise: draft.rounding_paise,
            total_paise,
            pay_method: pay.as_str().into(),
            status: "completed".into(),
            table_id: previous.table_id.clone(),
            customer_id: previous.customer_id.clone(),
            // Authorship is immutable — amend never rewrites who created the sale.
            created_by_id: previous.created_by_id.clone(),
            created_by_name: previous.created_by_name.clone(),
            branch_id: previous.branch_id.clone(),
            order_type: previous.order_type.clone(),
            tax_paise,
            tax_pricing: pricing.as_str().into(),
            tax_label: tax_label.clone(),
            net_paise,
            service_paise,
            money_lane: draft.money_lane.as_str().into(),
            extras_json: previous.extras_json.clone(),
            lines: draft.lines.clone(),
        };
        let branch_id = if sale.branch_id.trim().is_empty() {
            self.active_branch_id()?
        } else {
            sale.branch_id.clone()
        };
        sync_money::enqueue_sale_amend(
            &tx,
            &branch_id,
            sync_money::SaleAmendComp {
                sale: sale.clone(),
                reason: reason.into(),
                actor_id: actor.id.clone(),
                actor_name: actor.name.clone(),
                at: revised_at.clone(),
                revision_id: revision_id.clone(),
                previous: Some(previous),
            },
        )?;

        tx.commit().map_err(|e| e.to_string())?;
        // Points the bill earned follow its new total.
        let _ = self.settle_sale_earned_points(sale_id, total_paise, actor);

        Ok(sale)
    }

    pub fn list_sale_revisions(&self, sale_id: &str) -> Result<Vec<SaleRevision>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, sale_id, revised_at, actor_id, actor_name, reason, previous_json
                 FROM sale_revisions
                 WHERE sale_id = ?1
                 ORDER BY revised_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![sale_id], |row| {
                let previous_json: String = row.get(6)?;
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    previous_json,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (id, sale_id, revised_at, actor_id, actor_name, reason, previous_json) =
                row.map_err(|e| e.to_string())?;
            let previous: Sale =
                serde_json::from_str(&previous_json).map_err(|e| e.to_string())?;
            out.push(SaleRevision {
                id,
                sale_id,
                revised_at,
                actor_id,
                actor_name,
                reason,
                previous,
            });
        }
        Ok(out)
    }

    pub fn void_sale(
        &self,
        sale_id: &str,
        reason: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Void a sale")?;
        if !actor.role.can_void_refund() {
            return Err("Not allowed to void".into());
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Void reason required".into());
        }
        let tx = self.begin()?;
        let updated = tx
            .execute(
                "UPDATE sales SET status = 'voided' WHERE id = ?1 AND status = 'completed'",
                params![sale_id],
            )
            .map_err(|e| e.to_string())?;
        if updated == 0 {
            return Err("Sale not found or already voided".into());
        }
        let now = Local::now().to_rfc3339();
        let branch_id = self.active_branch_id()?;
        // Reverse credit sale debt and any prepaid that was applied. Same
        // row ids ride in the diary (W8) so every device reverses once.
        let credit_src = sync_money::credit_to_reverse(&tx, sale_id)?;
        let credit =
            sync_money::build_credit_reversals(sale_id, reason, &credit_src, "Void");
        sync_money::insert_credit_reversals(
            &tx, sale_id, &actor.id, &actor.name, &now, &credit,
        )?;
        // Same as quick undo: open kitchen tickets for this sale leave the list.
        tx.execute(
            "UPDATE kot_tickets SET status = 'cancelled'
             WHERE sale_id = ?1 AND status IN ('new', 'preparing', 'ready')",
            params![sale_id],
        )
        .map_err(|e| e.to_string())?;
        restore_stock_for_sale(&tx, sale_id, "void", actor, &now)?;
        self.reverse_sale_loyalty(sale_id, actor)?;
        tx.execute(
            "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
             VALUES(?1, ?2, ?3, ?4, 'sale.void', ?5)",
            params![
                new_id(),
                now,
                actor.id,
                actor.name,
                format!("{sale_id}: {reason}")
            ],
        )
        .map_err(|e| e.to_string())?;
        sync_money::enqueue_sale_money_comp(
            &tx,
            &branch_id,
            sync_money::SALE_VOID,
            sync_money::SaleMoneyComp {
                sale_id: sale_id.into(),
                status: "voided".into(),
                reason: reason.into(),
                actor_id: actor.id.clone(),
                actor_name: actor.name.clone(),
                at: now.clone(),
                credit,
            },
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Post-charge snackbar undo: void a just-recorded sale for the seller
    /// who charged it (or Owner/Manager). Fixed reason; no manual reason UI.
    /// Refuses once the sale is older than the snackbar window (max 60s —
    /// same upper bound as `SnackKind::clamp_secs`); void older sales instead.
    /// Age from Server `device_at` (fail closed on parse/empty) — not Client
    /// `created_at`/`user_at`. Window matches snackbar max (~60s).
    pub fn quick_undo_sale(
        &self,
        sale_id: &str,
        actor: &StaffMember,
    ) -> Result<Sale, String> {
        // Matches `SnackKind::clamp_secs` upper bound (UI snackbar window).
        const QUICK_UNDO_SECS: i64 = 60;
        if !actor.role.can_sell() {
            return Err("Not allowed to undo".into());
        }
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        if sale.status != "completed" {
            return Err("Sale already voided".into());
        }
        let device_at = sale.device_at.trim();
        if device_at.is_empty() {
            return Err("Too late to undo — void the sale from Day book instead".into());
        }
        let created = chrono::DateTime::parse_from_rfc3339(device_at).map_err(|_| {
            "Too late to undo — void the sale from Day book instead".to_string()
        })?;
        let age = Local::now().signed_duration_since(created.with_timezone(&Local));
        if age > chrono::Duration::seconds(QUICK_UNDO_SECS) {
            return Err(
                "Too late to undo — void the sale from Day book instead".into(),
            );
        }
        if sale.created_by_id != actor.id && !actor.role.can_void_refund() {
            return Err("Only the seller can undo this sale".into());
        }
        // Reuse void path with a fixed reason; temporarily allow via owner-level
        // by calling the same SQL as void_sale without the manager gate.
        let reason = "Quick undo";
        let tx = self.begin()?;
        let updated = tx
            .execute(
                "UPDATE sales SET status = 'voided' WHERE id = ?1 AND status = 'completed'",
                params![sale_id],
            )
            .map_err(|e| e.to_string())?;
        if updated == 0 {
            return Err("Sale not found or already voided".into());
        }
        let now = Local::now().to_rfc3339();
        let branch_id = self.active_branch_id()?;
        let credit_src = sync_money::credit_to_reverse(&tx, sale_id)?;
        let credit = sync_money::build_credit_reversals(
            sale_id, reason, &credit_src, "Quick undo",
        );
        sync_money::insert_credit_reversals(
            &tx, sale_id, &actor.id, &actor.name, &now, &credit,
        )?;
        // Drop open kitchen tickets for this mistaken charge.
        tx.execute(
            "UPDATE kot_tickets SET status = 'cancelled'
             WHERE sale_id = ?1 AND status IN ('new', 'preparing', 'ready')",
            params![sale_id],
        )
        .map_err(|e| e.to_string())?;
        restore_stock_for_sale(&tx, sale_id, "undo", actor, &now)?;
        self.reverse_sale_loyalty(sale_id, actor)?;
        tx.execute(
            "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
             VALUES(?1, ?2, ?3, ?4, 'sale.quick_undo', ?5)",
            params![
                new_id(),
                now,
                actor.id,
                actor.name,
                format!("{sale_id}: {reason}")
            ],
        )
        .map_err(|e| e.to_string())?;
        sync_money::enqueue_sale_money_comp(
            &tx,
            &branch_id,
            sync_money::SALE_UNDO,
            sync_money::SaleMoneyComp {
                sale_id: sale_id.into(),
                status: "voided".into(),
                reason: reason.into(),
                actor_id: actor.id.clone(),
                actor_name: actor.name.clone(),
                at: now.clone(),
                credit,
            },
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(sale)
    }

    pub fn refund_sale(
        &self,
        sale_id: &str,
        reason: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        if !actor.role.can_void_refund() {
            return Err("Not allowed to refund".into());
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Refund reason required".into());
        }
        let tx = self.begin()?;
        let updated = tx
            .execute(
                "UPDATE sales SET status = 'refunded' WHERE id = ?1 AND status = 'completed'",
                params![sale_id],
            )
            .map_err(|e| e.to_string())?;
        if updated == 0 {
            return Err("Sale not found or not refundable".into());
        }
        let now = Local::now().to_rfc3339();
        let branch_id = self.active_branch_id()?;
        // Same khata reverse as void — a refunded credit bill must clear the
        // party balance, not only leave the day book.
        let credit_src = sync_money::credit_to_reverse(&tx, sale_id)?;
        let credit =
            sync_money::build_credit_reversals(sale_id, reason, &credit_src, "Refund");
        sync_money::insert_credit_reversals(
            &tx, sale_id, &actor.id, &actor.name, &now, &credit,
        )?;
        restore_stock_for_sale(&tx, sale_id, "refund", actor, &now)?;
        self.reverse_sale_loyalty(sale_id, actor)?;
        tx.execute(
            "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
             VALUES(?1, ?2, ?3, ?4, 'sale.refund', ?5)",
            params![
                new_id(),
                now,
                actor.id,
                actor.name,
                format!("{sale_id}: {reason}")
            ],
        )
        .map_err(|e| e.to_string())?;
        sync_money::enqueue_sale_money_comp(
            &tx,
            &branch_id,
            sync_money::SALE_REFUND,
            sync_money::SaleMoneyComp {
                sale_id: sale_id.into(),
                status: "refunded".into(),
                reason: reason.into(),
                actor_id: actor.id.clone(),
                actor_name: actor.name.clone(),
                at: now.clone(),
                credit,
            },
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn today_totals(&self) -> Result<DayTotals, String> {
        let win = self.current_business_day_window()?;
        let start = win.start.as_str();
        let end = win.end.as_str();
        let branch = self.active_branch_id()?;
        let mut totals = DayTotals::default();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT pay_method, total_paise,
                        COALESCE(lines_total_paise, total_paise),
                        COALESCE(rounding_paise, 0),
                        COALESCE(tax_paise, 0),
                        COALESCE(money_lane, 'declared')
                 FROM sales
                 WHERE status = 'completed'
                   AND created_at >= ?1 AND created_at < ?2
                   AND (branch_id = ?3 OR branch_id = '')",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![start, end, branch], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (method, charged, lines_total, rounding, tax, lane) =
                row.map_err(|e| e.to_string())?;
            totals.sale_count += 1;
            totals.revenue_paise += charged;
            totals.lines_total_paise += lines_total;
            totals.rounding_paise += rounding;
            totals.tax_paise += tax;
            match MoneyLane::parse(&lane) {
                MoneyLane::Owner => totals.owner_lane_paise += charged,
                MoneyLane::Declared => totals.declared_paise += charged,
            }
            match PayMethod::parse(&method) {
                Some(PayMethod::Cash) => totals.cash_paise += charged,
                Some(PayMethod::Upi) => totals.upi_paise += charged,
                Some(PayMethod::Card) => totals.card_paise += charged,
                // Bank-tender sales are bank money, like card — counted
                // with card totals in the day view (no separate field).
                Some(PayMethod::Bank) => totals.card_paise += charged,
                Some(PayMethod::Credit) => totals.credit_paise += charged,
                Some(PayMethod::Split) | None => {}
            }
        }
        // Split tenders live in sale_payments (sales.pay_method is just "split").
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT p.pay_method, p.amount_paise
                     FROM sale_payments p
                     JOIN sales s ON s.id = p.sale_id
                     WHERE s.status = 'completed'
                       AND s.created_at >= ?1 AND s.created_at < ?2
                       AND (s.branch_id = ?3 OR s.branch_id = '')
                       AND s.pay_method = 'split'",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![start, end, branch], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (method, amount) = row.map_err(|e| e.to_string())?;
                match PayMethod::parse(&method) {
                    Some(PayMethod::Cash) => totals.cash_paise += amount,
                    Some(PayMethod::Upi) => totals.upi_paise += amount,
                    Some(PayMethod::Card) | Some(PayMethod::Bank) => totals.card_paise += amount,
                    Some(PayMethod::Credit) => totals.credit_paise += amount,
                    _ => {}
                }
            }
        }
        // Settlements and advances are money in today, not sales revenue.
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT pay_method, ABS(amount_paise)
                     FROM credit_ledger
                     WHERE kind IN ('settle', 'advance')
                       AND created_at >= ?1 AND created_at < ?2
                       AND amount_paise < 0
                       AND pay_method IS NOT NULL",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![start, end], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(|e| e.to_string())?;
            for row in rows {
                let (method, amount) = row.map_err(|e| e.to_string())?;
                match PayMethod::parse(&method) {
                    Some(PayMethod::Cash) => totals.cash_paise += amount,
                    Some(PayMethod::Upi) => totals.upi_paise += amount,
                    Some(PayMethod::Card) | Some(PayMethod::Bank) => totals.card_paise += amount,
                    _ => {}
                }
            }
        }
        Ok(totals)
    }

    /// Cash that physically left the till in a period (`None` = all
    /// time): cash parts of expenses, cash payable settlements, and
    /// till → bank moves. Sales-side cash in is in [`Self::today_totals`]
    /// / the till balance below.
    fn cash_out_paise(&self, day_prefix: Option<&str>) -> Result<i64, String> {
        let like = match day_prefix {
            Some(d) => format!("{d}%"),
            None => "%".to_string(),
        };
        let branch = self.active_branch_id()?;
        let one = |sql: &str| -> Result<i64, String> {
            self.conn
                .query_row(sql, params![like, branch], |r| r.get::<_, i64>(0))
                .map_err(|e| e.to_string())
        };
        let expenses = one(
            "SELECT COALESCE(SUM(p.amount_paise), 0) FROM expense_payments p
             JOIN expenses e ON e.id = p.expense_id
             WHERE p.pay_method = 'cash' AND e.created_at LIKE ?1
               AND (e.branch_id = ?2 OR e.branch_id = '')",
        )?;
        // payable_ledger carries no branch column (party-level books).
        let payable: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM payable_ledger
                 WHERE kind = 'settle' AND pay_method = 'cash' AND amount_paise < 0
                   AND created_at LIKE ?1",
                params![like],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())?;
        let to_bank = one(
            "SELECT COALESCE(SUM(amount_paise), 0) FROM money_movements
             WHERE kind = 'till_to_bank' AND created_at LIKE ?1
               AND (branch_id = ?2 OR branch_id = '')",
        )?;
        Ok(expenses + payable + to_bank)
    }

    /// Cash physically in the till right now, from every recorded cash
    /// movement since the books began (perpetual till — vision §18):
    /// cash sales + split cash parts + cash settlements in, minus cash
    /// expenses, cash payable settlements, and till → bank moves, plus
    /// bank → till moves. Only as true as the entries: that is the
    /// point — cash that moved must be recorded to be counted.
    pub fn till_balance_paise(&self) -> Result<i64, String> {
        let branch = self.active_branch_id()?;
        let one = |sql: &str| -> Result<i64, String> {
            self.conn
                .query_row(sql, params![branch], |r| r.get::<_, i64>(0))
                .map_err(|e| e.to_string())
        };
        let cash_sales = one(
            "SELECT COALESCE(SUM(total_paise), 0) FROM sales
             WHERE status = 'completed' AND pay_method = 'cash'
               AND (branch_id = ?1 OR branch_id = '')",
        )?;
        let split_cash = one(
            "SELECT COALESCE(SUM(p.amount_paise), 0) FROM sale_payments p
             JOIN sales s ON s.id = p.sale_id
             WHERE s.status = 'completed' AND s.pay_method = 'split'
               AND p.pay_method = 'cash' AND (s.branch_id = ?1 OR s.branch_id = '')",
        )?;
        // credit_ledger carries no branch column (party-level books).
        let settles_in: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM credit_ledger
                 WHERE kind IN ('settle', 'advance') AND amount_paise < 0
                   AND pay_method = 'cash'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| e.to_string())?;
        let from_bank = one(
            "SELECT COALESCE(SUM(amount_paise), 0) FROM money_movements
             WHERE kind = 'bank_to_till' AND (branch_id = ?1 OR branch_id = '')",
        )?;
        let out = self.cash_out_paise(None)?;
        Ok(cash_sales + split_cash + settles_in + from_bank - out)
    }

    pub fn recent_sales(&self, limit: i64) -> Result<Vec<Sale>, String> {
        let branch = self.active_branch_id()?;
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {SALE_COLUMNS} FROM sales
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY created_at DESC LIMIT ?2"
            ))
            .map_err(|e| e.to_string())?;
        let sales = stmt
            .query_map(params![branch, limit], row_to_sale)
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(sales)
    }

    pub fn sale_lines(&self, sale_id: &str) -> Result<Vec<SaleLine>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT product_id, name, unit_price_paise, qty, line_total_paise,
                        COALESCE(note, ''), COALESCE(qty_milli, 0), COALESCE(unit_label, ''),
                        COALESCE(modifiers_json, '[]')
                 FROM sale_lines WHERE sale_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![sale_id], |row| {
                let qty: i64 = row.get(3)?;
                let mut qty_milli: i64 = row.get(6)?;
                if qty_milli <= 0 {
                    qty_milli = qty.saturating_mul(1000);
                }
                Ok(SaleLine {
                    product_id: row.get(0)?,
                    name: row.get(1)?,
                    unit_price_paise: row.get(2)?,
                    qty,
                    line_total_paise: row.get(4)?,
                    note: row.get(5)?,
                    qty_milli,
                    unit_label: row.get(7)?,
                    kot_sent: false,
                    modifiers_json: row.get(8)?,
                    station_id: String::new(),
                    running_line_id: String::new(),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_staff(&self) -> Result<Vec<StaffMember>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, role, pin_hash, active, role_title,
                        COALESCE(features_json, ''), COALESCE(login_id, ''), COALESCE(password_hash, '')
                 FROM staff WHERE active = 1 ORDER BY
                 CASE role WHEN 'owner' THEN 0 ELSE 1 END, name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let role_s: String = row.get(2)?;
                let role = StaffRole::parse(&role_s).unwrap_or(StaffRole::Cashier);
                let mut role_title: String = row.get(5)?;
                if role_title.trim().is_empty() {
                    role_title = role.default_title().to_string();
                }
                let features_json: String = row.get(6)?;
                let features = if features_json.trim().is_empty() {
                    StaffFeatures::for_role(role)
                } else {
                    StaffFeatures::from_json(&features_json)
                };
                Ok(StaffMember {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    role_title,
                    role,
                    pin_hash: row.get(3)?,
                    active: row.get::<_, i64>(4)? != 0,
                    login_id: row.get(7)?,
                    password_hash: row.get(8)?,
                    features,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_non_owner_staff(&self) -> Result<Vec<StaffMember>, String> {
        Ok(self
            .list_staff()?
            .into_iter()
            .filter(|s| !s.is_owner())
            .collect())
    }

    // ------------------------------------------------------------ LAN: Server

    /// Pair a phone: a fresh token (only its hash is kept here).
    ///
    /// When `client_id` matches an existing row (including forgotten), update
    /// that row in place so Other devices does not grow duplicates on re-pair.
    pub fn pair_lan_device(&self, name: &str, client_id: &str) -> Result<(String, String), String> {
        let token = random_token()?;
        let name = name.trim();
        let name = if name.is_empty() { "Phone" } else { name };
        let now = Local::now().to_rfc3339();
        let client_id = client_id.trim();
        if !client_id.is_empty() {
            let exists: bool = self
                .conn
                .query_row(
                    "SELECT COUNT(1) FROM lan_devices WHERE id = ?1",
                    params![client_id],
                    |r| r.get::<_, i64>(0),
                )
                .map(|n| n > 0)
                .map_err(|e| e.to_string())?;
            if exists {
                self.conn
                    .execute(
                        "UPDATE lan_devices
                            SET name = ?2, token_hash = ?3, paired_at = ?4, last_seen_at = ?4,
                                revoked_at = ''
                          WHERE id = ?1",
                        params![client_id, name, lan_token_hash(&token), now],
                    )
                    .map_err(|e| e.to_string())?;
                let _ = self.conn.execute(
                    "DELETE FROM lan_sessions WHERE device_id = ?1",
                    params![client_id],
                );
                self.audit_as(client_id, name, "lan.pair", "re-paired with the shop's code")?;
                return Ok((client_id.to_string(), token));
            }
            self.conn
                .execute(
                    "INSERT INTO lan_devices(id, name, token_hash, paired_at, last_seen_at)
                     VALUES(?1, ?2, ?3, ?4, ?4)",
                    params![client_id, name, lan_token_hash(&token), now],
                )
                .map_err(|e| e.to_string())?;
            self.audit_as(client_id, name, "lan.pair", "paired with the shop's code")?;
            return Ok((client_id.to_string(), token));
        }
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO lan_devices(id, name, token_hash, paired_at, last_seen_at)
                 VALUES(?1, ?2, ?3, ?4, ?4)",
                params![id, name, lan_token_hash(&token), now],
            )
            .map_err(|e| e.to_string())?;
        // Who joined the shop and when, in the books' own history.
        self.audit_as(&id, name, "lan.pair", "paired with the shop's code")?;
        Ok((id, token))
    }

    /// The paired, not forgotten phone holding `token` (and note it was seen).
    pub fn lan_device_for_token(&self, token: &str) -> Result<Option<LanDevice>, String> {
        if token.trim().is_empty() {
            return Ok(None);
        }
        let device = self
            .conn
            .query_row(
                "SELECT id, name, paired_at, last_seen_at FROM lan_devices
                  WHERE token_hash = ?1 AND revoked_at = ''",
                params![lan_token_hash(token)],
                LanDevice::from_row,
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(d) = &device {
            // Noted at most every half minute: a device asks every few
            // seconds, and each note is a disk write. Judged here, not in
            // the UPDATE's WHERE: even an UPDATE that changes nothing takes
            // the write lock, so every request queued behind any write.
            let now = Local::now();
            let fresh = chrono::DateTime::parse_from_rfc3339(&d.last_seen_at)
                .is_ok_and(|t| now.signed_duration_since(t) < chrono::Duration::seconds(LAN_SEEN_EVERY_SECS));
            if !fresh {
                let _ = self.conn.execute(
                    "UPDATE lan_devices SET last_seen_at = ?2 WHERE id = ?1",
                    params![d.id, now.to_rfc3339()],
                );
            }
        }
        Ok(device)
    }

    /// Phones paired to this Server, most recently seen first.
    pub fn list_lan_devices(&self) -> Result<Vec<LanDevice>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, paired_at, last_seen_at FROM lan_devices
                  WHERE revoked_at = '' ORDER BY last_seen_at DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], LanDevice::from_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// Forget a phone (lost, stolen, staff left): its token and sign-ins
    /// stop working at once; it must pair again with the current code.
    pub fn forget_lan_device(&self, device_id: &str, actor: &StaffMember) -> Result<(), String> {
        if !actor.is_owner() {
            return Err("Only the Owner can forget a paired device".into());
        }
        let name: String = self
            .conn
            .query_row("SELECT name FROM lan_devices WHERE id = ?1", params![device_id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        self.conn
            .execute(
                "UPDATE lan_devices SET revoked_at = ?2 WHERE id = ?1",
                params![device_id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM lan_sessions WHERE device_id = ?1", params![device_id])
            .map_err(|e| e.to_string())?;
        self.audit(actor, "lan.forget", &name)
    }

    /// A new pairing code; phones already paired keep working.
    pub fn new_pairing_code(&self, actor: &StaffMember) -> Result<String, String> {
        if !actor.is_owner() {
            return Err("Only the Owner can change the pairing code".into());
        }
        self.meta_set("pairing_code", "")?;
        let code = self.ensure_server_pairing_code()?;
        self.audit(actor, "lan.new_code", "")?;
        Ok(code)
    }

    /// PIN typed on a phone, checked here: the Owner, or one staff member.
    pub fn authenticate_lan_pin(
        &self,
        staff_id: Option<&str>,
        pin: &str,
    ) -> Result<Option<StaffMember>, String> {
        // Emergency PIN first — wipe + Owner, same as local unlock.
        if let Some(owner) = self.try_duress_unlock(pin)? {
            return Ok(Some(owner));
        }
        match staff_id {
            None => self.authenticate_owner_pin(pin),
            Some(id) => {
                let Some(member) = self.list_staff()?.into_iter().find(|s| s.id == id && s.active) else {
                    return Ok(None);
                };
                Ok(verify_pin(pin, &member.pin_hash)?.then_some(member))
            }
        }
    }

    /// Sign `staff_id` in on a phone for a shift; returns the session token.
    pub fn open_lan_session(&self, device_id: &str, staff_id: &str) -> Result<String, String> {
        let token = random_token()?;
        let now = Local::now();
        self.conn
            .execute("DELETE FROM lan_sessions WHERE expires_at < ?1", params![now.to_rfc3339()])
            .map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "INSERT INTO lan_sessions(token_hash, device_id, staff_id, created_at, expires_at)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![
                    lan_token_hash(&token),
                    device_id,
                    staff_id,
                    now.to_rfc3339(),
                    (now + chrono::Duration::hours(LAN_SESSION_HOURS)).to_rfc3339()
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(token)
    }

    /// Who is signed in with `token` on this phone (None: sign in again).
    pub fn lan_session_staff(&self, device_id: &str, token: &str) -> Result<Option<StaffMember>, String> {
        if token.trim().is_empty() {
            return Ok(None);
        }
        let staff_id: Option<String> = self
            .conn
            .query_row(
                "SELECT staff_id FROM lan_sessions
                  WHERE token_hash = ?1 AND device_id = ?2 AND expires_at > ?3",
                params![lan_token_hash(token), device_id, Local::now().to_rfc3339()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(staff_id) = staff_id else {
            return Ok(None);
        };
        Ok(self.list_staff()?.into_iter().find(|s| s.id == staff_id && s.active))
    }

    /// The answer already given to this request (a phone retrying after a
    /// lost reply gets it again; the write is not done twice).
    pub fn lan_reply(&self, request_id: &str, device_id: &str) -> Result<Option<(u16, String)>, String> {
        self.conn
            .query_row(
                "SELECT status, body FROM lan_replies WHERE request_id = ?1 AND device_id = ?2",
                params![request_id, device_id],
                |r| Ok((r.get::<_, i64>(0)? as u16, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn save_lan_reply(&self, request_id: &str, device_id: &str, status: u16, body: &str) -> Result<(), String> {
        let now = Local::now();
        self.conn
            .execute(
                "INSERT OR REPLACE INTO lan_replies(request_id, device_id, status, body, created_at)
                 VALUES(?1, ?2, ?3, ?4, ?5)",
                params![request_id, device_id, status as i64, body, now.to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        // A week covers any phone that sat offline over a weekend.
        self.conn
            .execute(
                "DELETE FROM lan_replies WHERE created_at < ?1",
                params![(now - chrono::Duration::days(7)).to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The reply already saved for this request, now with what did not
    /// print. Written once the order is in and the paper tried, so it is a
    /// second write for the request: its own short unit, and not flushed to
    /// disk on its own (the next write's flush carries it). A power cut in
    /// that moment loses only the note about the paper, never the order or
    /// its reply record.
    pub fn add_paper_to_lan_reply(&self, request_id: &str, device_id: &str, status: u16, body: &str) -> Result<(), String> {
        self.conn
            .execute_batch("PRAGMA synchronous = NORMAL")
            .map_err(|e| e.to_string())?;
        let saved = self.in_transaction(|| self.save_lan_reply(request_id, device_id, status, body));
        let restored = self.conn.execute_batch("PRAGMA synchronous = FULL").map_err(|e| e.to_string());
        saved.and(restored)
    }

    // ------------------------------------------------------------- LAN: phone

    /// Keep a write for the Server; it goes in `seq` order.
    pub fn enqueue_lan(&self, item: &LanQueued) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO lan_outbox(id, seq, path, body, label, table_id, staff_id, created_at)
                 VALUES(?1, (SELECT COALESCE(MAX(seq), 0) + 1 FROM lan_outbox), ?2, ?3, ?4, ?5, ?6, ?7)",
                params![item.id, item.path, item.body, item.label, item.table_id, item.staff_id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Everything still waiting, oldest first.
    pub fn lan_outbox(&self) -> Result<Vec<LanQueued>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, path, body, label, table_id, staff_id, attempts, last_error
                   FROM lan_outbox ORDER BY seq",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(LanQueued {
                    id: r.get(0)?,
                    path: r.get(1)?,
                    body: r.get(2)?,
                    label: r.get(3)?,
                    table_id: r.get(4)?,
                    staff_id: r.get(5)?,
                    attempts: r.get(6)?,
                    last_error: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn lan_outbox_done(&self, id: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM lan_outbox WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn lan_outbox_retry_later(&self, id: &str, error: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE lan_outbox SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
                params![id, error],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// The Server turned a waiting write down for good: it leaves the queue
    /// (it would be refused forever) and is kept, with the Server's words,
    /// on the "not accepted" list until someone has seen it.
    pub fn lan_outbox_refused(&self, id: &str, error: &str) -> Result<(), String> {
        self.in_transaction(|| {
            self.conn
                .execute(
                    "INSERT OR REPLACE INTO lan_refused(id, path, body, label, error, created_at, refused_at)
                     SELECT id, path, body, label, ?2, created_at, ?3 FROM lan_outbox WHERE id = ?1",
                    params![id, error, Local::now().to_rfc3339()],
                )
                .map_err(|e| e.to_string())?;
            self.lan_outbox_done(id)
        })
    }

    /// Writes the Server would not accept, newest first.
    pub fn lan_refused(&self) -> Result<Vec<LanRefused>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, label, error, created_at, refused_at FROM lan_refused ORDER BY refused_at DESC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(LanRefused {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    error: r.get(2)?,
                    created_at: r.get(3)?,
                    refused_at: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    /// When this device last had the Server's latest books (RFC 3339), kept
    /// across restarts so an offline screen can still say how old it is.
    pub fn lan_synced_at(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("lan_synced_at")?.filter(|s| !s.is_empty()))
    }

    /// Note that the books are current as of `at` — written at most once a
    /// minute (a quiet Server is asked every few seconds).
    pub fn note_lan_synced(&self, at: &chrono::DateTime<Local>) -> Result<(), String> {
        let stamp = at.to_rfc3339();
        let same_minute = self.lan_synced_at()?.is_some_and(|t| t.get(..16) == stamp.get(..16));
        if same_minute { Ok(()) } else { self.meta_set("lan_synced_at", &stamp) }
    }

    /// Someone has seen the "not accepted" list and dealt with it.
    pub fn clear_lan_refused(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM lan_refused", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Remember a staff member's PIN on this phone after the Server accepted
    /// it, with their session: they (and only they) can unlock here while
    /// the Wi‑Fi is down.
    pub fn remember_lan_sign_in(&self, staff: &StaffMember, pin: &str, session: &str) -> Result<(), String> {
        let key = if staff.is_owner() { "owner".to_string() } else { staff.id.clone() };
        self.meta_set(&format!("lan_pin:{key}"), &hash_pin(pin)?)?;
        let member = StaffMember { pin_hash: String::new(), ..staff.clone() };
        let saved = serde_json::json!({ "session": session, "staff": member });
        self.meta_set(&format!("lan_session:{key}"), &saved.to_string())?;
        Ok(())
    }

    /// The session saved for `key` (a staff id, or "owner").
    pub fn saved_lan_session(&self, key: &str) -> Result<Option<String>, String> {
        let Some(saved) = self.meta_get(&format!("lan_session:{key}"))? else {
            return Ok(None);
        };
        let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
        Ok(saved["session"].as_str().map(str::to_string).filter(|s| !s.is_empty()))
    }

    /// Offline unlock: the session saved when this person last signed in
    /// on this phone, if the PIN matches. `staff_id` None = the Owner.
    pub fn offline_lan_sign_in(
        &self,
        staff_id: Option<&str>,
        pin: &str,
    ) -> Result<Option<(StaffMember, String)>, String> {
        let key = staff_id.unwrap_or("owner");
        let Some(hash) = self.meta_get(&format!("lan_pin:{key}"))? else {
            return Ok(None);
        };
        if !verify_pin(pin, &hash)? {
            return Ok(None);
        }
        let Some(saved) = self.meta_get(&format!("lan_session:{key}"))? else {
            return Ok(None);
        };
        let saved: serde_json::Value = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
        let staff: StaffMember =
            serde_json::from_value(saved["staff"].clone()).map_err(|e| e.to_string())?;
        let session = saved["session"].as_str().unwrap_or_default().to_string();
        Ok(Some((staff, session)))
    }

    /// Owner-only emergency unlock PIN (duress). Off by default. When typed at
    /// unlock instead of a real staff PIN, **books entries** are wiped and the
    /// till opens as Owner with empty books — schema, config, menu, prices,
    /// tables, staff and settings stay (vision §17). Does not delete the local
    /// server. The unlock looks like a normal Owner login.
    pub fn duress_pin_configured(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("duress_pin_hash")?
            .filter(|h| !h.trim().is_empty())
            .is_some())
    }

    pub fn set_duress_pin(
        &self,
        pin: &str,
        confirm: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Set emergency unlock PIN")?;
        if !actor.is_owner() {
            return Err("Only the Owner can set the emergency unlock PIN".into());
        }
        let pin = pin.trim();
        let confirm = confirm.trim();
        if pin.is_empty() {
            return self.clear_duress_pin(actor);
        }
        if pin != confirm {
            return Err("The two PINs do not match".into());
        }
        if !(4..=12).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
            return Err("Emergency PIN must be 4–12 digits".into());
        }
        for member in self.list_staff()? {
            if !member.pin_hash.is_empty() && verify_pin(pin, &member.pin_hash)? {
                return Err(
                    "Choose a PIN that is not anyone's unlock PIN (including yours)".into(),
                );
            }
            if !member.password_hash.is_empty() && verify_pin(pin, &member.password_hash)? {
                return Err("Choose a PIN that is not anyone's login password".into());
            }
        }
        let hash = hash_pin(pin)?;
        self.meta_set("duress_pin_hash", &hash)?;
        // Deliberately no audit line that names this feature.
        Ok(())
    }

    pub fn clear_duress_pin(&self, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Clear emergency unlock PIN")?;
        if !actor.is_owner() {
            return Err("Only the Owner can clear the emergency unlock PIN".into());
        }
        self.meta_set("duress_pin_hash", "")?;
        Ok(())
    }

    pub fn matches_duress_pin(&self, pin: &str) -> Result<bool, String> {
        let pin = pin.trim();
        if pin.is_empty() {
            return Ok(false);
        }
        let Some(hash) = self.meta_get("duress_pin_hash")?.filter(|h| !h.trim().is_empty()) else {
            return Ok(false);
        };
        verify_pin(pin, &hash)
    }

    /// If `pin` is the emergency unlock PIN: wipe trading data, return Owner.
    /// Otherwise `Ok(None)` so the normal unlock path runs. Never returns an
    /// error that would tip off a coercer that a wipe PIN was tried.
    pub fn try_duress_unlock(&self, pin: &str) -> Result<Option<StaffMember>, String> {
        if !self.matches_duress_pin(pin)? {
            return Ok(None);
        }
        self.wipe_trading_data_keep_structure()?;
        // Silent — never Settings policy, never cloud delete, never tip-off.
        let _ = self.apply_silent_duress_cloud_pause();
        for member in self.list_staff()? {
            if member.is_owner() && member.active {
                return Ok(Some(member));
            }
        }
        Err("No Owner account after wipe".into())
    }

    /// Secret server username/password (cloud / server connection login).
    /// Same silent wipe as the emergency PIN — no prompt, looks like success.
    pub fn duress_cloud_login_configured(&self) -> Result<bool, String> {
        Ok(self
            .meta_get("duress_cloud_user")?
            .filter(|s| !s.trim().is_empty())
            .is_some()
            && self
                .meta_get("duress_cloud_password_hash")?
                .filter(|s| !s.trim().is_empty())
                .is_some())
    }

    pub fn set_duress_cloud_login(
        &self,
        user: &str,
        password: &str,
        confirm: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Set emergency server login")?;
        if !actor.is_owner() {
            return Err("Only the Owner can set the emergency server login".into());
        }
        let user = user.trim();
        let password = password.trim();
        let confirm = confirm.trim();
        if user.is_empty() && password.is_empty() {
            return self.clear_duress_cloud_login(actor);
        }
        if user.is_empty() {
            return Err("Emergency server login needs a username or email".into());
        }
        if password != confirm {
            return Err("The two passwords do not match".into());
        }
        if password.len() < 6 {
            return Err("Emergency server password must be at least 6 characters".into());
        }
        // Must not equal anyone's staff login password or the Owner PIN digits.
        for member in self.list_staff()? {
            if !member.password_hash.is_empty() && verify_pin(password, &member.password_hash)? {
                return Err("Choose a password that is not anyone's login password".into());
            }
            if !member.pin_hash.is_empty() && verify_pin(password, &member.pin_hash)? {
                return Err("Choose a password that is not anyone's unlock PIN".into());
            }
            if !member.login_id.is_empty()
                && member.login_id.eq_ignore_ascii_case(user)
            {
                return Err("Choose a username that is not anyone's staff login".into());
            }
        }
        if let Some(email) = self.meta_get("cloud_email")?.filter(|s| !s.trim().is_empty())
            && email.eq_ignore_ascii_case(user) {
                return Err("Choose a username that is not your normal cloud email".into());
            }
        let hash = hash_pin(password)?;
        self.meta_set("duress_cloud_user", &user.to_ascii_lowercase())?;
        self.meta_set("duress_cloud_password_hash", &hash)?;
        Ok(())
    }

    pub fn clear_duress_cloud_login(&self, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Clear emergency server login")?;
        if !actor.is_owner() {
            return Err("Only the Owner can clear the emergency server login".into());
        }
        self.meta_set("duress_cloud_user", "")?;
        self.meta_set("duress_cloud_password_hash", "")?;
        Ok(())
    }

    pub fn matches_duress_cloud_login(&self, user: &str, password: &str) -> Result<bool, String> {
        let user = user.trim();
        let password = password.trim();
        if user.is_empty() || password.is_empty() {
            return Ok(false);
        }
        let Some(saved_user) = self
            .meta_get("duress_cloud_user")?
            .filter(|s| !s.trim().is_empty())
        else {
            return Ok(false);
        };
        let Some(hash) = self
            .meta_get("duress_cloud_password_hash")?
            .filter(|s| !s.trim().is_empty())
        else {
            return Ok(false);
        };
        if !saved_user.eq_ignore_ascii_case(user) {
            return Ok(false);
        }
        verify_pin(password, &hash)
    }

    /// Server username/password duress: wipe + silent pause + Owner, or `None`.
    pub fn try_duress_cloud_login(
        &self,
        user: &str,
        password: &str,
    ) -> Result<Option<StaffMember>, String> {
        if !self.matches_duress_cloud_login(user, password)? {
            return Ok(None);
        }
        self.wipe_trading_data_keep_structure()?;
        let _ = self.apply_silent_duress_cloud_pause();
        for member in self.list_staff()? {
            if member.is_owner() && member.active {
                return Ok(Some(member));
            }
        }
        Err("No Owner account after wipe".into())
    }

    /// Emergency unlock wipe — same full clear as Settings → Backup →
    /// **Clear history now** / day-close retention
    /// ([`purge_trading_history_keep_setup`]): entire trading history gone,
    /// balances and stock back to starting defaults, setup kept.
    pub fn wipe_trading_data_keep_structure(&self) -> Result<(), String> {
        self.purge_trading_history_keep_setup()
    }

    /// Uninstall / "Delete books data": wipe trading rows without the live
    /// server-writer gate (the app is quitting; client DBs are wiped too).
    pub fn uninstall_wipe_trading_data(&self) -> Result<(), String> {
        // A local wipe is not a change to back up (`store_rows`).
        self.quietly(|| self.uninstall_wipe_trading_data_here())
    }

    fn uninstall_wipe_trading_data_here(&self) -> Result<(), String> {
        let tx = self.begin()?;
        for sql in [
            "DELETE FROM sale_payments",
            "DELETE FROM sale_loyalty",
            "DELETE FROM sale_lines",
            "DELETE FROM sale_revisions",
            "DELETE FROM sale_delivery",
            "DELETE FROM sales",
            "DELETE FROM expense_payments",
            "DELETE FROM expenses",
            "DELETE FROM credit_ledger",
            "DELETE FROM payable_ledger",
            "DELETE FROM money_movements",
            "DELETE FROM stock_movements",
            "DELETE FROM purchase_lines",
            "DELETE FROM purchases",
            "DELETE FROM purchase_order_lines",
            "DELETE FROM purchase_orders",
            "DELETE FROM stock_count_lines",
            "DELETE FROM stock_counts",
            "DELETE FROM stock_levels",
            "DELETE FROM stock_carry",
            "DELETE FROM running_lines",
            "DELETE FROM running_orders",
            "DELETE FROM kot_tickets",
            "DELETE FROM split_tables",
            "DELETE FROM reservations",
            "DELETE FROM waitlist",
            "DELETE FROM waiter_calls",
            "DELETE FROM shift_closes",
            "DELETE FROM time_clock",
            "DELETE FROM gift_vouchers",
            "DELETE FROM feedback",
            "DELETE FROM customers",
            "DELETE FROM audit_events",
            "DELETE FROM notify_outbox",
            "DELETE FROM connector_outbox",
            "DELETE FROM entry_attachments",
            "DELETE FROM sync_outbox",
            "DELETE FROM sync_inbox",
            "DELETE FROM lan_outbox",
            "DELETE FROM lan_refused",
            "DELETE FROM lan_replies",
            "DELETE FROM lan_sessions",
            "UPDATE tables_dining SET status = 'available', active_sale_id = NULL, occupied_at = '', paid_at = ''",
            "UPDATE products SET stock_qty = 0 WHERE stock_qty >= 0",
            "DELETE FROM meta WHERE key LIKE 'table_draft_%'",
            "DELETE FROM meta WHERE key IN (
                'last_day_close_at', 'opening_float_paise', 'shift_opened_at',
                'shift_opened_by', 'opening_cash_paise'
             )",
            "DELETE FROM meta WHERE key LIKE 'lan_session:%'",
            "INSERT INTO meta(key, value) VALUES('next_invoice_seq', '1')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        ] {
            match tx.execute(sql, []) {
                Ok(_) => {}
                Err(e) if e.to_string().contains("no such table") => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Clear persisted screen preferences stored in books meta (`ui_*`).
    pub fn uninstall_wipe_ui_prefs(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM meta WHERE key LIKE 'ui_%'", [])
            .map_err(|e| e.to_string())?;
        // WhatsApp Cloud sidecar secrets (never in SQLite backups).
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::remove_file(dir.join("whatsapp_cloud.secret"));
            let _ = std::fs::remove_file(dir.join("whatsapp_cloud.key"));
            let _ = std::fs::remove_file(dir.join("cloud_auth.secret"));
            let _ = std::fs::remove_file(dir.join(crate::sms_gateway::PAIR_FILE));
        }
        let _ = self.conn.execute(
            "DELETE FROM meta WHERE key = 'whatsapp_cloud_public' OR key LIKE 'whatsapp_ok:%'",
            [],
        );
        let _ = self.conn.execute(
            "DELETE FROM meta WHERE key IN (
                'cloud_account_id', 'cloud_username', 'cloud_firebase_uid', 'cloud_email'
             )",
            [],
        );
        Ok(())
    }

    /// Persist non-secret cloud account labels after Firebase + `/v1/me`.
    pub fn save_cloud_account_meta(
        &self,
        account_id: &str,
        username: &str,
        firebase_uid: &str,
        email: Option<&str>,
    ) -> Result<(), String> {
        self.meta_set("cloud_account_id", account_id)?;
        self.meta_set("cloud_username", username)?;
        self.meta_set("cloud_firebase_uid", firebase_uid)?;
        if let Some(email) = email.map(str::trim).filter(|s| !s.is_empty()) {
            self.meta_set("cloud_email", email)?;
        }
        Ok(())
    }

    pub fn clear_cloud_account_meta(&self) -> Result<(), String> {
        for key in [
            "cloud_account_id",
            "cloud_username",
            "cloud_firebase_uid",
            "cloud_email",
        ] {
            let _ = self
                .conn
                .execute("DELETE FROM meta WHERE key = ?1", params![key]);
        }
        Ok(())
    }

    pub fn cloud_account_id(&self) -> Result<Option<String>, String> {
        self.meta_get("cloud_account_id")
    }

    /// The email of the account the shop is linked to, when it gave one.
    pub fn cloud_email(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("cloud_email")?.filter(|e| !e.trim().is_empty()))
    }

    pub fn cloud_username(&self) -> Result<Option<String>, String> {
        self.meta_get("cloud_username")
    }

    /// The cloud account this shop is linked to, for its lock screen — the
    /// account's user name and the first letters of the shop's cloud id (the
    /// same eight the website shows in the cart), e.g. `asha42 · 3f2c9a10`.
    /// Empty when the shop is not linked.
    pub fn cloud_link_line(&self) -> String {
        let linked = self
            .cloud_firebase_uid()
            .ok()
            .flatten()
            .is_some_and(|uid| !uid.trim().is_empty());
        if !linked {
            return String::new();
        }
        let user = self.cloud_username().ok().flatten().unwrap_or_default();
        let shop: String = self.books_id().unwrap_or_default().chars().take(8).collect();
        [user.trim(), shop.as_str()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Whether a cloud copy of this shop may exist: it was linked to an
    /// account, the cloud ever took it, or anything was ever pulled. A shop
    /// that never met the cloud has nothing there to keep or delete.
    pub fn has_cloud_copy(&self) -> Result<bool, String> {
        let set = |v: Option<String>| v.is_some_and(|s| !s.trim().is_empty());
        Ok(set(self.cloud_firebase_uid()?)
            || set(self.cloud_account_id()?)
            || self.cloud_owner()?.is_some()
            || self.cloud_pull_cursor()? > 0)
    }

    /// The Firebase user id of the account this shop was linked to (empty: never linked).
    pub fn cloud_firebase_uid(&self) -> Result<Option<String>, String> {
        self.meta_get("cloud_firebase_uid")
    }

    /// The cloud accepted this shop from the account `uid` (its registration
    /// answered 200/201): the cloud keeps the shop under that account, and
    /// no other account may link it here (`cloud_auth::ShopOwnership`).
    /// Kept through Sign out — the cloud copy stays that account's.
    pub fn note_cloud_owner(&self, uid: &str, email: Option<&str>) -> Result<(), String> {
        let uid = uid.trim();
        if uid.is_empty() {
            return Ok(());
        }
        self.meta_set("cloud_owner_uid", uid)?;
        match email.map(str::trim).filter(|e| !e.is_empty()) {
            Some(email) => self.meta_set("cloud_owner_email", email)?,
            None => {
                let _ = self.conn.execute("DELETE FROM meta WHERE key = 'cloud_owner_email'", []);
            }
        }
        // The cloud took this account: a refusal noted earlier is over.
        self.forget_cloud_refusal(uid)
    }

    /// The account the cloud keeps this shop under, when it ever said so
    /// (`note_cloud_owner`): its Firebase id and email.
    pub fn cloud_owner(&self) -> Result<Option<(String, Option<String>)>, String> {
        let Some(uid) = self.meta_get("cloud_owner_uid")?.filter(|u| !u.trim().is_empty()) else {
            return Ok(None);
        };
        Ok(Some((uid, self.meta_get("cloud_owner_email")?.filter(|e| !e.trim().is_empty()))))
    }

    /// The cloud refused this shop to the account `uid` (409
    /// `books_other_account`): it is another account's.
    pub fn note_cloud_refusal(&self, uid: &str) -> Result<(), String> {
        let uid = uid.trim();
        if uid.is_empty() || self.cloud_refused(uid)? {
            return Ok(());
        }
        let mut list = self.refused_uids()?;
        list.push(uid.to_string());
        self.meta_set("cloud_refused_uids", &list.join(","))
    }

    /// Did the cloud refuse this shop to the account `uid`?
    pub fn cloud_refused(&self, uid: &str) -> Result<bool, String> {
        let uid = uid.trim();
        Ok(!uid.is_empty() && self.refused_uids()?.iter().any(|u| u == uid))
    }

    fn forget_cloud_refusal(&self, uid: &str) -> Result<(), String> {
        let list: Vec<String> = self.refused_uids()?.into_iter().filter(|u| u != uid).collect();
        if list.is_empty() {
            let _ = self.conn.execute("DELETE FROM meta WHERE key = 'cloud_refused_uids'", []);
            Ok(())
        } else {
            self.meta_set("cloud_refused_uids", &list.join(","))
        }
    }

    fn refused_uids(&self) -> Result<Vec<String>, String> {
        Ok(self
            .meta_get("cloud_refused_uids")?
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(String::from)
            .collect())
    }

    pub fn authenticate_owner_pin(&self, pin: &str) -> Result<Option<StaffMember>, String> {
        for member in self.list_staff()? {
            if member.is_owner() && verify_pin(pin, &member.pin_hash)? {
                return Ok(Some(member));
            }
        }
        Ok(None)
    }

    /// Unlock as Staff — PIN must match the selected non-owner member.
    pub fn authenticate_staff_pin(
        &self,
        staff_id: &str,
        pin: &str,
    ) -> Result<Option<StaffMember>, String> {
        let Some(member) = self.list_staff()?.into_iter().find(|s| s.id == staff_id) else {
            return Ok(None);
        };
        if member.is_owner() {
            return Err("Pick Staff, not Owner, for this unlock path".into());
        }
        if verify_pin(pin, &member.pin_hash)? {
            Ok(Some(member))
        } else {
            Ok(None)
        }
    }

    /// Owner/Manager override at the till: the PIN of somebody who is allowed
    /// to void, refund or discount, typed so a cashier's action can go through
    /// without handing the device over or logging out mid-queue.
    ///
    /// The approver is returned so it lands in the audit trail as the person who
    /// authorised it. Works on a Client too — sync brings the staff list down.
    pub fn verify_approval_pin(&self, pin: &str) -> Result<StaffMember, String> {
        let pin = pin.trim();
        if pin.is_empty() {
            return Err("Owner, Admin, or Manager PIN required to approve this".into());
        }
        for member in self.list_staff()? {
            if member.role.can_void_refund() && verify_pin(pin, &member.pin_hash)? {
                return Ok(member);
            }
        }
        Err("That PIN is not an Owner, Admin, or Manager PIN".into())
    }

    pub fn add_staff(
        &self,
        name: &str,
        role: StaffRole,
        role_title: &str,
        pin: &str,
        actor: &StaffMember,
    ) -> Result<String, String> {
        // Tests / helpers: derive a free username from the display name.
        let login = self.unique_login_from_name(name)?;
        self.add_staff_with_features(
            &StaffHire {
                name,
                role,
                role_title,
                pin,
                login_id: &login,
                password: "",
                features: StaffFeatures::for_role(role),
            },
            actor,
        )
    }

    /// Lowercase alphanumeric slug from a display name, with a numeric suffix
    /// when that handle is already taken.
    fn unique_login_from_name(&self, name: &str) -> Result<String, String> {
        let base: String = name
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        let base = if base.is_empty() {
            "staff".to_string()
        } else {
            base
        };
        if self.assert_login_id_free(&base, None).is_ok() {
            return Ok(base);
        }
        for n in 2..10_000 {
            let cand = format!("{base}{n}");
            if self.assert_login_id_free(&cand, None).is_ok() {
                return Ok(cand);
            }
        }
        Err("Could not allocate a free username".into())
    }

    pub fn add_staff_with_features(
        &self,
        hire: &StaffHire<'_>,
        actor: &StaffMember,
    ) -> Result<String, String> {
        self.add_staff_inner(hire, actor, false)
    }

    fn add_staff_inner(
        &self,
        hire: &StaffHire<'_>,
        actor: &StaffMember,
        no_pin: bool,
    ) -> Result<String, String> {
        self.assert_server_writer("Add staff")?;
        if !no_pin
            && (!(4..=12).contains(&hire.pin.len()) || !hire.pin.chars().all(|c| c.is_ascii_digit()))
        {
            return Err("PIN must be 4–12 digits".into());
        }
        let name = hire.name.trim();
        if name.is_empty() {
            return Err("Staff name required".into());
        }
        // Refuse screens/rights/stations above the actor (same as set_staff_features) —
        // never silently cap then succeed.
        let features = hire.features.clone();
        let rights = features
            .rights
            .clone()
            .unwrap_or_else(|| StaffRights::for_role(hire.role));
        Self::assert_team_edit_allowed(actor, None, &features, &rights, Some(hire.role))?;
        let title = {
            let t = hire.role_title.trim();
            if t.is_empty() {
                hire.role.default_title().to_string()
            } else {
                t.to_string()
            }
        };
        let hash = if no_pin { String::new() } else { hash_pin(hire.pin)? };
        let password_hash = if hire.password.trim().is_empty() {
            String::new()
        } else {
            hash_pin(hire.password.trim())?
        };
        // Username required + unique (case-insensitive). Display name may repeat.
        let login_id = hire.login_id.trim().to_ascii_lowercase();
        if login_id.is_empty() {
            return Err("Username required".into());
        }
        check_login_chars(&login_id)?;
        self.assert_login_id_free(&login_id, None)?;
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO staff(id, name, role, pin_hash, active, role_title, features_json, login_id, password_hash)
                 VALUES(?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    name,
                    hire.role.as_str(),
                    hash,
                    title,
                    features.to_json(),
                    login_id,
                    password_hash
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "staff.add",
            &format!("{name} as {title} ({})", hire.role.as_str()),
        )?;
        Ok(id)
    }

    /// Username (`login_id`) is the unique human handle. Display `name` may
    /// repeat. Empty skips the check (callers that require a username must
    /// reject empty first). Case-insensitive.
    pub fn assert_login_id_free(
        &self,
        login_id: &str,
        except_staff_id: Option<&str>,
    ) -> Result<(), String> {
        let login_id = login_id.trim();
        if login_id.is_empty() {
            return Ok(());
        }
        for member in self.list_staff()? {
            if !member.active {
                continue;
            }
            if except_staff_id.is_some_and(|id| id == member.id) {
                continue;
            }
            if !member.login_id.is_empty() && member.login_id.eq_ignore_ascii_case(login_id) {
                return Err(format!(
                    "Username \"{login_id}\" is already used — pick another"
                ));
            }
        }
        Ok(())
    }

    /// Team hire/edit gate: refuse self-edit (non-Owner), refuse raising job
    /// above the actor, refuse screens/rights the actor does not hold.
    /// Owner is unlimited. Prefer this over scattered UI checks.
    pub fn assert_team_edit_allowed(
        actor: &StaffMember,
        target_id: Option<&str>,
        new_features: &StaffFeatures,
        new_rights: &StaffRights,
        new_role: Option<StaffRole>,
    ) -> Result<(), String> {
        if !actor.can_manage_team() {
            return Err("Not allowed to manage team".into());
        }
        if let Some(tid) = target_id
            && tid == actor.id && !actor.is_owner() {
                return Err(
                    "You cannot change your own screens or rights — ask the Owner".into(),
                );
            }
        if let Some(role) = new_role
            && role.is_owner() {
                return Err("Cannot create or assign Owner this way".into());
            }
        if actor.is_owner() {
            return Ok(());
        }
        if let Some(role) = new_role
            && !role.is_at_most(actor.role) {
                return Err("Cannot give a job above your own".into());
            }
        let ceiling = actor.effective_features();
        if !new_features.screens_within(&ceiling) || !new_features.stations_within(&ceiling) {
            return Err("Cannot grant screens you do not have".into());
        }
        if !new_rights.is_within(&actor.rights()) {
            return Err("Cannot grant rights you do not have".into());
        }
        Ok(())
    }

    /// Non-Owner actors may only touch targets whose *current* job ranks at
    /// most as high as their own, and whose current screens/rights/stations
    /// sit inside what the actor holds (same gate as [`Self::set_staff_login`]).
    /// Owner target is never editable here. Owner actor is unlimited (aside
    /// from the Owner-target refusal).
    pub fn assert_team_target_rank_ok(
        actor: &StaffMember,
        target: &StaffMember,
    ) -> Result<(), String> {
        if target.is_owner() {
            return Err("Cannot change Owner this way".into());
        }
        if actor.is_owner() {
            return Ok(());
        }
        if !target.role.is_at_most(actor.role) {
            return Err("Only the Owner can change someone above your job".into());
        }
        // X11: current screens/rights/stations must sit inside the actor.
        let feats = target.effective_features();
        let rights = target.rights();
        Self::assert_team_edit_allowed(
            actor,
            Some(target.id.as_str()),
            &feats,
            &rights,
            Some(target.role),
        )?;
        Ok(())
    }

    /// Cap hire/copy *UI defaults* to the actor's ceiling. Owner = uncapped.
    /// Store hire/edit still refuses over-ceiling — never use this to
    /// silent-succeed a crafted request.
    pub fn cap_team_features(
        features: &StaffFeatures,
        role: StaffRole,
        actor: &StaffMember,
    ) -> StaffFeatures {
        if actor.is_owner() {
            return features.clone();
        }
        let ceiling = actor.effective_features();
        let mut out = features.cap_screens_to(&ceiling);
        let want = out
            .rights
            .clone()
            .unwrap_or_else(|| StaffRights::for_role(role));
        out.rights = Some(want.clamp_to(&actor.rights()));
        out
    }

    /// Hire-form preset: [`StaffFeatures::for_role`] capped to the actor
    /// (Owner = uncapped role defaults).
    pub fn features_for_hire(role: StaffRole, actor: &StaffMember) -> StaffFeatures {
        Self::cap_team_features(&StaffFeatures::for_role(role), role, actor)
    }

    pub fn set_staff_features(
        &self,
        staff_id: &str,
        features: &StaffFeatures,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change staff permissions")?;
        let target = self
            .list_staff()?
            .into_iter()
            .find(|s| s.id == staff_id && s.active)
            .ok_or_else(|| "Staff not found".to_string())?;
        if target.is_owner() {
            return Err("Cannot change Owner permissions this way".into());
        }
        Self::assert_team_target_rank_ok(actor, &target)?;
        let rights = features
            .rights
            .clone()
            .unwrap_or_else(|| StaffRights::for_role(target.role));
        Self::assert_team_edit_allowed(actor, Some(staff_id), features, &rights, None)?;
        let n = self
            .conn
            .execute(
                "UPDATE staff SET features_json = ?1 WHERE id = ?2 AND role != 'owner' AND active = 1",
                params![features.to_json(), staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found".into());
        }
        self.audit(actor, "staff.features", staff_id)?;
        Ok(())
    }

    /// Change display name only — staff `id` never moves (IDENTITY_AND_NAMES).
    /// Owner may rename themselves; nobody else may rename the Owner.
    pub fn rename_staff(
        &self,
        staff_id: &str,
        name: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Rename staff")?;
        if !actor.can_manage_team() {
            return Err("Not allowed to manage team".into());
        }
        let name = name.trim();
        if name.is_empty() {
            return Err("Staff name required".into());
        }
        let target = self
            .list_staff()?
            .into_iter()
            .find(|s| s.id == staff_id && s.active)
            .ok_or_else(|| "Staff not found".to_string())?;
        if target.is_owner() {
            if !(actor.is_owner() && actor.id == target.id) {
                return Err("Cannot change Owner this way".into());
            }
        } else {
            Self::assert_team_target_rank_ok(actor, &target)?;
        }
        let n = self
            .conn
            .execute(
                "UPDATE staff SET name = ?1 WHERE id = ?2 AND active = 1",
                params![name, staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found".into());
        }
        self.audit(actor, "staff.rename", &format!("{staff_id} → {name}"))?;
        Ok(())
    }

    /// Copy role + title + feature rights onto an existing non-Owner staff
    /// member. Name, PIN, login, and `id` stay put.
    pub fn apply_staff_config(
        &self,
        staff_id: &str,
        role: StaffRole,
        role_title: &str,
        features: &StaffFeatures,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Copy staff setup")?;
        let target = self
            .list_staff()?
            .into_iter()
            .find(|s| s.id == staff_id && s.active)
            .ok_or_else(|| "Staff not found".to_string())?;
        Self::assert_team_target_rank_ok(actor, &target)?;
        // Refuse screens/rights/stations above the actor — never silently cap then succeed.
        let rights = features
            .rights
            .clone()
            .unwrap_or_else(|| StaffRights::for_role(role));
        Self::assert_team_edit_allowed(actor, Some(staff_id), features, &rights, Some(role))?;
        let title = {
            let t = role_title.trim();
            if t.is_empty() {
                role.default_title().to_string()
            } else {
                t.to_string()
            }
        };
        let n = self
            .conn
            .execute(
                "UPDATE staff SET role = ?1, role_title = ?2, features_json = ?3
                 WHERE id = ?4 AND role != 'owner' AND active = 1",
                params![role.as_str(), title, features.to_json(), staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found or is Owner".into());
        }
        self.audit(
            actor,
            "staff.config",
            &format!("{staff_id} → {title} ({})", role.as_str()),
        )?;
        Ok(())
    }

    /// Role to use when hiring/copying from someone (Owner → Manager).
    /// Callers must still pass features through hire/apply caps so a Team
    /// manager does not inherit Owner screens from an Owner copy source.
    pub fn hire_role_from(source: &StaffMember) -> StaffRole {
        if source.is_owner() {
            StaffRole::Manager
        } else {
            source.role
        }
    }

    /// Hire-copy sources: every active person except Owner (Owner maps via
    /// [`Self::hire_role_from`] + feature caps; listing them invites over-grant).
    pub fn hire_copy_sources(staff: &[StaffMember]) -> Vec<&StaffMember> {
        staff.iter().filter(|s| s.active && !s.is_owner()).collect()
    }

    /// Team managers may set initial login id + password once for others;
    /// afterward only the user can change their own password via
    /// [`Store::set_own_password`]. Self-edit of own login stays allowed.
    /// Non-Owner actors may only set login on peers/juniors whose current
    /// job and screens/rights/stations sit within what the actor holds.
    pub fn set_staff_login(
        &self,
        staff_id: &str,
        login_id: &str,
        password: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change staff logins")?;
        if actor.id != staff_id {
            if !actor.can_manage_team() {
                return Err("Not allowed to manage team".into());
            }
            let target = self
                .list_staff()?
                .into_iter()
                .find(|s| s.id == staff_id && s.active)
                .ok_or_else(|| "Staff not found".to_string())?;
            if target.is_owner() {
                return Err("Cannot change Owner login this way".into());
            }
            Self::assert_team_target_rank_ok(actor, &target)?;
            // X1: current screens/rights/stations must sit inside the actor.
            let feats = target.effective_features();
            let rights = target.rights();
            Self::assert_team_edit_allowed(
                actor,
                Some(staff_id),
                &feats,
                &rights,
                Some(target.role),
            )?;
        }
        let login_id = login_id.trim().to_ascii_lowercase();
        if login_id.is_empty() {
            return Err("Username required".into());
        }
        check_login_chars(&login_id)?;
        self.assert_login_id_free(&login_id, Some(staff_id))?;
        // Password left blank: the username alone changes and any password
        // stays as it is. The password is optional (as on Add); a manager
        // saving a waiter's username with no password used to be refused
        // ("Password must be at least 4 characters"), and Save then kept the
        // starting PIN typed beside it too.
        if password.trim().is_empty() {
            let n = self
                .conn
                .execute(
                    "UPDATE staff SET login_id = ?1 WHERE id = ?2 AND active = 1",
                    params![login_id, staff_id],
                )
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("Staff not found".into());
            }
            self.audit(actor, "staff.login", staff_id)?;
            return Ok(());
        }
        if password.trim().len() < 4 {
            return Err("Password must be at least 4 characters".into());
        }
        // If actor is not the staff member, only allow when password_hash is empty (initial set).
        if actor.id != staff_id {
            let existing: String = self
                .conn
                .query_row(
                    "SELECT COALESCE(password_hash, '') FROM staff WHERE id = ?1",
                    params![staff_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if !existing.is_empty() {
                return Err("Only the user can change their own password".into());
            }
        }
        let password_hash = hash_pin(password.trim())?;
        let n = self
            .conn
            .execute(
                "UPDATE staff SET login_id = ?1, password_hash = ?2 WHERE id = ?3 AND active = 1",
                params![login_id, password_hash, staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found".into());
        }
        self.audit(actor, "staff.login", staff_id)?;
        Ok(())
    }

    pub fn set_own_password(
        &self,
        new_password: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change your password")?;
        if new_password.trim().len() < 4 {
            return Err("Password must be at least 4 characters".into());
        }
        let password_hash = hash_pin(new_password.trim())?;
        self.conn
            .execute(
                "UPDATE staff SET password_hash = ?1 WHERE id = ?2 AND active = 1",
                params![password_hash, actor.id],
            )
            .map_err(|e| e.to_string())?;
        self.audit(actor, "staff.password", "own password updated")?;
        Ok(())
    }

    pub fn authenticate_login(
        &self,
        login_id: &str,
        password: &str,
    ) -> Result<Option<StaffMember>, String> {
        let login_id = login_id.trim();
        if login_id.is_empty() {
            return Ok(None);
        }
        for member in self.list_staff()? {
            if member.login_id.eq_ignore_ascii_case(login_id)
                && !member.password_hash.is_empty()
                && verify_pin(password, &member.password_hash)?
            {
                return Ok(Some(member));
            }
        }
        Ok(None)
    }

    /// Change own PIN only. Owner may create the initial PIN for a new user
    /// via [`Store::add_staff`], but cannot later change anyone else's PIN.
    pub fn set_staff_pin(
        &self,
        staff_id: &str,
        new_pin: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change your PIN")?;
        if !(4..=12).contains(&new_pin.len()) || !new_pin.chars().all(|c| c.is_ascii_digit()) {
            return Err("PIN must be 4–12 digits".into());
        }
        if actor.id != staff_id {
            return Err("Only you can change your own PIN".into());
        }
        let hash = hash_pin(new_pin)?;
        let n = self
            .conn
            .execute(
                "UPDATE staff SET pin_hash = ?1 WHERE id = ?2 AND active = 1",
                params![hash, staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found".into());
        }
        self.audit(actor, "staff.pin", "own PIN updated")?;
        Ok(())
    }

    /// The Owner (or whoever manages the team) gives a person their first
    /// PIN — only while they have none, e.g. after an app template brought
    /// the team in without PINs. Once set, only the person changes it
    /// ([`Self::set_staff_pin`]).
    pub fn set_first_staff_pin(
        &self,
        staff_id: &str,
        pin: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Set a first PIN")?;
        if !actor.can_manage_team() {
            return Err("Not allowed to manage team".into());
        }
        if !(4..=12).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
            return Err("PIN must be 4–12 digits".into());
        }
        let target = self
            .list_staff()?
            .into_iter()
            .find(|s| s.id == staff_id && s.active)
            .ok_or_else(|| "Staff not found".to_string())?;
        if target.has_pin() {
            return Err("Only they can change their own PIN".into());
        }
        Self::assert_team_target_rank_ok(actor, &target)?;
        let hash = hash_pin(pin)?;
        self.conn
            .execute(
                "UPDATE staff SET pin_hash = ?1 WHERE id = ?2 AND active = 1 AND pin_hash = ''",
                params![hash, staff_id],
            )
            .map_err(|e| e.to_string())?;
        self.audit(actor, "staff.first_pin", &target.name)?;
        Ok(())
    }

    pub fn deactivate_staff(
        &self,
        staff_id: &str,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Remove staff")?;
        if !actor.can_manage_team() {
            return Err("Not allowed to manage team".into());
        }
        if staff_id == actor.id {
            return Err("Cannot deactivate yourself".into());
        }
        let target = self
            .list_staff()?
            .into_iter()
            .find(|s| s.id == staff_id && s.active)
            .ok_or_else(|| "Staff not found".to_string())?;
        Self::assert_team_target_rank_ok(actor, &target)?;
        let n = self
            .conn
            .execute(
                // A removed person's PIN goes with them, here and in the cloud.
                "UPDATE staff SET active = 0, pin_hash = '' WHERE id = ?1 AND role != 'owner'",
                params![staff_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Staff not found or is Owner".into());
        }
        self.audit(actor, "staff.deactivate", staff_id)?;
        Ok(())
    }

    pub fn list_tables(&self) -> Result<Vec<DiningTable>, String> {
        let branch = self.active_branch_id()?;
        // A paid table reads "clear the table" for a while, then frees itself
        // so the floor never shows a stale state. Looked for first: an
        // UPDATE takes the write lock even when it changes nothing, and
        // every snapshot and floor refresh reads the tables. Best effort —
        // a busy moment frees it on the next read instead of failing this one.
        let cutoff = (Local::now()
            - chrono::Duration::minutes(crate::domain::PAID_TABLE_CLEARS_AFTER_MIN))
        .to_rfc3339();
        let paid_to_free: bool = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM tables_dining
                  WHERE status = 'paid' AND (paid_at = '' OR paid_at < ?1))",
                params![cutoff],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if paid_to_free {
            let _ = self.conn.execute(
                "UPDATE tables_dining SET status = 'available'
                  WHERE status = 'paid' AND (paid_at = '' OR paid_at < ?1)",
                params![cutoff],
            );
        }
        // Heal "Bill printed" with nothing left to collect (items cancelled /
        // emptied) — never leave a tile stuck with no way out.
        {
            let stuck: Vec<String> = {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id FROM tables_dining
                          WHERE status = 'payment_pending'
                            AND (branch_id = ?1 OR branch_id = '')",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map(params![branch], |r| r.get(0))
                    .map_err(|e| e.to_string())?;
                rows.collect::<Result<Vec<_>, _>>()
                    .map_err(|e| e.to_string())?
            };
            for tid in stuck {
                match self.running_order(&tid)? {
                    None => {
                        let _ = self.conn.execute(
                            "UPDATE tables_dining
                                SET status = 'available', active_sale_id = NULL,
                                    occupied_at = '', paid_at = ''
                              WHERE id = ?1",
                            params![tid],
                        );
                    }
                    Some(order) if order.live_lines().next().is_none() => {
                        let _ = self.conn.execute(
                            "UPDATE running_orders SET status = 'settled', closed_at = ?2 WHERE id = ?1",
                            params![order.id, Local::now().to_rfc3339()],
                        );
                        let _ = self.conn.execute(
                            "UPDATE tables_dining
                                SET status = 'available', active_sale_id = NULL,
                                    occupied_at = '', paid_at = ''
                              WHERE id = ?1",
                            params![tid],
                        );
                    }
                    Some(order) if order.total_paise() == 0 => {
                        let _ = self.conn.execute(
                            "UPDATE running_orders SET status = 'settled', closed_at = ?2 WHERE id = ?1",
                            params![order.id, Local::now().to_rfc3339()],
                        );
                        let _ = self.conn.execute(
                            "UPDATE tables_dining
                                SET status = 'available', active_sale_id = NULL,
                                    occupied_at = '', paid_at = ''
                              WHERE id = ?1",
                            params![tid],
                        );
                    }
                    _ => {}
                }
            }
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, status, active_sale_id,
                        COALESCE(occupied_at, ''),
                        (SELECT COALESCE(SUM(k.total_paise), 0) FROM kot_tickets k
                          WHERE k.table_id = tables_dining.id
                            AND k.status != 'cancelled'
                            AND tables_dining.occupied_at != ''
                            AND k.created_at >= tables_dining.occupied_at),
                        COALESCE(area, ''), COALESCE(paid_at, ''),
                        COALESCE(waiter_staff_id, ''),
                        COALESCE(layout_x, 0), COALESCE(layout_y, 0),
                        COALESCE(layout_w, 0), COALESCE(layout_h, 0)
                 FROM tables_dining
                 WHERE branch_id = ?1 OR branch_id = ''
                 ORDER BY name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch], |row| {
                let status: String = row.get(2)?;
                Ok(DiningTable {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    status: TableStatus::parse(&status),
                    active_sale_id: row.get(3)?,
                    occupied_at: row.get(4)?,
                    running_total_paise: row.get(5)?,
                    area: row.get(6)?,
                    paid_at: row.get(7)?,
                    floor_state: crate::domain::FloorState::Free,
                    waiter_staff_id: row.get(8).unwrap_or_default(),
                    waiter_called_at: String::new(),
                    layout_x: row.get(9).unwrap_or(0.0),
                    layout_y: row.get(10).unwrap_or(0.0),
                    layout_w: row.get(11).unwrap_or(0.0),
                    layout_h: row.get(12).unwrap_or(0.0),
                })
            })
            .map_err(|e| e.to_string())?;
        let mut tables = rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(stmt);
        // The running order is the bill: its live, charged lines are the
        // card's amount (cancelled and complimentary lines add nothing).
        let orders = self.list_running_orders()?;
        for order in &orders {
            if let Some(t) = tables.iter_mut().find(|t| t.id == order.table_id) {
                t.running_total_paise = order.total_paise();
            }
        }
        // Where each visit stands: the table, live order, and open food tickets
        // for *this* seating only. Older open KOTs from a previous visit (left
        // when a bill was paid without the kitchen tapping Done) must not keep
        // the next guests stuck on "In kitchen".
        let kots = self.list_open_kots()?;
        for t in tables.iter_mut() {
            let statuses: Vec<KotStatus> = kots
                .iter()
                .filter(|k| k.table_id == t.id && !k.is_cancel())
                .filter(|k| {
                    t.occupied_at.is_empty() || k.created_at.as_str() >= t.occupied_at.as_str()
                })
                .map(|k| k.status)
                .collect();
            let has_live_order = orders.iter().any(|o| {
                o.table_id == t.id
                    && (o.total_paise() > 0 || o.live_lines().next().is_some())
            }) || t.running_total_paise > 0;
            t.floor_state =
                crate::domain::FloorState::derive(t.status, &statuses, has_live_order);
        }
        // An open waiter call shows on its table (oldest first) until it is
        // cleared or the guests leave.
        for call in self.list_open_waiter_calls()? {
            if let Some(t) = tables
                .iter_mut()
                .find(|t| t.id == call.table_id && t.waiter_called_at.is_empty())
            {
                t.waiter_called_at = call.created_at;
            }
        }
        // Floor order: area by area, then D1, D2 … D10 (not D1, D10, D2).
        tables.sort_by(|a, b| {
            natural_key(&a.area)
                .cmp(&natural_key(&b.area))
                .then_with(|| natural_key(&a.name).cmp(&natural_key(&b.name)))
        });
        Ok(tables)
    }

    pub fn occupy_table(&self, table_id: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE tables_dining
                    SET status = ?1,
                        occupied_at = CASE
                            WHEN status = 'available' OR COALESCE(occupied_at, '') = ''
                            THEN ?3 ELSE occupied_at END
                  WHERE id = ?2",
                params![
                    TableStatus::Occupied.as_str(),
                    table_id,
                    Local::now().to_rfc3339()
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Guests sat down — mark the table busy without opening a running order.
    /// Tap the occupied tile later to punch dishes. Free again if they leave
    /// without ordering.
    pub fn seat_table(&self, table_id: &str, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Seat the table")?;
        let table = self
            .list_tables()?
            .into_iter()
            .find(|t| t.id == table_id)
            .ok_or_else(|| "Table not found".to_string())?;
        match table.status {
            TableStatus::Available => {}
            TableStatus::Occupied if table.floor_state == crate::domain::FloorState::Seated => {
                return Ok(());
            }
            TableStatus::Occupied | TableStatus::PaymentPending | TableStatus::Paid => {
                return Err("Table is already in use".into());
            }
        }
        self.occupy_table(table_id)?;
        self.audit(actor, "table.seated", &table.name)?;
        Ok(())
    }

    /// Guests are done: flag the table Payment pending. The table stays
    /// held — it is released only when payment is recorded (finalize)
    /// or the open bill is otherwise settled.
    pub fn request_billing(&self, table_id: &str, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Ask for the bill")?;
        let table = self
            .list_tables()?
            .into_iter()
            .find(|t| t.id == table_id)
            .ok_or_else(|| "Table not found".to_string())?;
        match table.status {
            TableStatus::Occupied => {}
            TableStatus::PaymentPending => return Ok(()),
            TableStatus::Available | TableStatus::Paid => {
                return Err("Table is not running".into())
            }
        }
        self.conn
            .execute(
                "UPDATE tables_dining SET status = ?1 WHERE id = ?2",
                params![TableStatus::PaymentPending.as_str(), table_id],
            )
            .map_err(|e| e.to_string())?;
        self.audit(actor, "table.billing_requested", &table.name)?;
        Ok(())
    }

    pub fn free_table(&self, table_id: &str) -> Result<(), String> {
        self.assert_server_writer("Free the table")?;
        // Release is gated on the bill: a table with money sent to the
        // kitchen cannot be freed until payment is recorded (finalize
        // frees it) — guests leaving is not the same as guests paying.
        // The running order is the bill. A legacy ticket without one (sent
        // before running orders existed) still counts by its own total.
        let order_paise = self
            .running_order(table_id)?
            .map(|o| o.total_paise())
            .unwrap_or(0);
        let legacy_paise: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(k.total_paise), 0) FROM kot_tickets k
                  JOIN tables_dining t ON t.id = k.table_id
                  WHERE k.table_id = ?1 AND k.status != 'cancelled' AND k.order_id = ''
                    AND t.occupied_at != '' AND k.created_at >= t.occupied_at",
                params![table_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if order_paise > 0 || legacy_paise > 0 {
            return Err(
                "This table has an open bill — record the payment first, then it releases"
                    .into(),
            );
        }
        self.conn
            .execute(
                "UPDATE tables_dining
                    SET status = ?1, active_sale_id = NULL, occupied_at = ''
                  WHERE id = ?2",
                params![TableStatus::Available.as_str(), table_id],
            )
            .map_err(|e| e.to_string())?;
        // Nothing charged (all NC / cancelled): the order closes with no sale.
        self.conn
            .execute(
                "UPDATE running_orders SET status = 'settled', closed_at = ?2
                  WHERE table_id = ?1 AND status IN ('running', 'printed')",
                params![table_id, Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        // Kitchen tickets for this table are no longer cooking for guests —
        // close them so the KDS and the next seating stay clear.
        self.complete_open_kots_for_table(table_id)?;
        Ok(())
    }

    /// Mark every still-open food/cancel ticket on this table Done. Used when
    /// the table is freed or paid so leftover New/Preparing/Ready tickets
    /// cannot paint the next visit as "In kitchen".
    pub(crate) fn complete_open_kots_for_table(&self, table_id: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE kot_tickets SET status = ?1
                  WHERE table_id = ?2 AND status NOT IN ('completed', 'cancelled')",
                params![KotStatus::Completed.as_str(), table_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Kitchen tickets still to cook (not Done, not cancelled) from the last
    /// [`KOT_OPEN_HOURS`]. A kitchen that cooks from the paper KOT never taps
    /// Done, and its tickets used to stay "open" for ever — months of them
    /// in every tablet's sync (2.7 MB at 9,000 bills), on the Kitchen screen
    /// and behind every floor colour.
    pub fn list_open_kots(&self) -> Result<Vec<KotTicket>, String> {
        let branch = self.active_branch_id()?;
        let since = (Local::now() - chrono::Duration::hours(KOT_OPEN_HOURS)).to_rfc3339();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT k.id, k.sale_id, k.created_at, k.status, k.summary,
                        COALESCE(k.station_id, ''), COALESCE(s.name, ''),
                        COALESCE(k.table_id, ''), COALESCE(k.total_paise, 0),
                        COALESCE(k.kot_no, 0), COALESCE(k.kind, 'kot'), COALESCE(k.created_by, '')
                 FROM kot_tickets k
                 LEFT JOIN kitchen_stations s ON s.id = k.station_id
                 WHERE k.status NOT IN ('completed', 'cancelled')
                   AND (k.branch_id = ?1 OR k.branch_id = '')
                   AND k.created_at >= ?2
                 ORDER BY k.created_at ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch, since], |row| {
                let status: String = row.get(3)?;
                Ok(KotTicket {
                    id: row.get(0)?,
                    sale_id: row.get(1)?,
                    created_at: row.get(2)?,
                    status: KotStatus::parse(&status),
                    summary: row.get(4)?,
                    table_id: row.get(7)?,
                    total_paise: row.get(8)?,
                    station_id: row.get(5)?,
                    station_name: row.get(6)?,
                    kot_no: row.get(9)?,
                    kind: row.get(10)?,
                    created_by: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Open tickets for one station (empty id = the unassigned ticket lane).
    pub fn list_open_kots_for_station(&self, station_id: &str) -> Result<Vec<KotTicket>, String> {
        Ok(self
            .list_open_kots()?
            .into_iter()
            .filter(|k| k.station_id == station_id)
            .collect())
    }

    pub fn advance_kot(&self, kot_id: &str, actor: &StaffMember) -> Result<(), String> {
        self.advance_kot_from(kot_id, None, actor).map(|_| ())
    }

    /// Move a ticket on one step — but only from `from` (the status the
    /// tapping device last saw) when given. A kitchen tablet's second tap
    /// while the first is still on the Wi‑Fi then does nothing, instead of
    /// skipping Preparing (New → Ready). `Ok(false)` = it had already moved.
    pub fn advance_kot_from(
        &self,
        kot_id: &str,
        from: Option<KotStatus>,
        actor: &StaffMember,
    ) -> Result<bool, String> {
        self.assert_server_writer("Move a kitchen ticket")?;
        if !actor.role.can_kitchen() {
            return Err("Not allowed for kitchen".into());
        }
        let status_s: String = self
            .conn
            .query_row(
                "SELECT status FROM kot_tickets WHERE id = ?1",
                params![kot_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let status = KotStatus::parse(&status_s);
        let expected = from.unwrap_or(status);
        if expected != status {
            return Ok(false);
        }
        let Some(next) = status.next() else {
            return Err("Ticket already finished".into());
        };
        // One atomic step: a slow writer that still saw New cannot pull a
        // Ready ticket back to Preparing after another tablet moved it.
        let n = self
            .conn
            .execute(
                "UPDATE kot_tickets SET status = ?1 WHERE id = ?2 AND status = ?3",
                params![next.as_str(), kot_id, expected.as_str()],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(false);
        }
        self.audit(
            actor,
            "kot.advance",
            &format!("{kot_id} -> {}", next.as_str()),
        )?;
        Ok(true)
    }

    /// Bring a ticket tapped Done by mistake back to Ready (within
    /// [`KOT_OPEN_HOURS`]). Cancelled tickets stay cancelled.
    pub fn recall_kot(&self, kot_id: &str, actor: &StaffMember) -> Result<(), String> {
        self.assert_server_writer("Recall a kitchen ticket")?;
        if !actor.role.can_kitchen() {
            return Err("Not allowed for kitchen".into());
        }
        let since = (Local::now() - chrono::Duration::hours(KOT_OPEN_HOURS)).to_rfc3339();
        let (status_s, created_at): (String, String) = self
            .conn
            .query_row(
                "SELECT status, created_at FROM kot_tickets WHERE id = ?1",
                params![kot_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| e.to_string())?;
        let status = KotStatus::parse(&status_s);
        if status != KotStatus::Completed {
            return Err("Only a finished ticket can be recalled".into());
        }
        if created_at < since {
            return Err("That ticket is too old to recall".into());
        }
        let Some(prev) = status.prev() else {
            return Err("Cannot recall this ticket".into());
        };
        self.conn
            .execute(
                "UPDATE kot_tickets SET status = ?1 WHERE id = ?2",
                params![prev.as_str(), kot_id],
            )
            .map_err(|e| e.to_string())?;
        self.audit(actor, "kot.recall", &format!("{kot_id} -> {}", prev.as_str()))?;
        Ok(())
    }

    /// Recently completed KOTs today (for the kitchen "Recently done" strip).
    pub fn list_recent_completed_kots(&self, limit: i64) -> Result<Vec<KotTicket>, String> {
        let branch = self.active_branch_id()?;
        let day = Local::now().format("%Y-%m-%d").to_string();
        let mut stmt = self
            .conn
            .prepare(
                "SELECT k.id, k.sale_id, k.created_at, k.status, k.summary,
                        COALESCE(k.station_id, ''), COALESCE(s.name, ''),
                        COALESCE(k.table_id, ''), COALESCE(k.total_paise, 0),
                        COALESCE(k.kot_no, 0), COALESCE(k.kind, 'kot'), COALESCE(k.created_by, '')
                 FROM kot_tickets k
                 LEFT JOIN kitchen_stations s ON s.id = k.station_id
                 WHERE k.status = 'completed'
                   AND (k.branch_id = ?1 OR k.branch_id = '')
                   AND k.created_at >= ?2
                 ORDER BY k.created_at DESC
                 LIMIT ?3",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![branch, day, limit.max(1)], |row| {
                let status: String = row.get(3)?;
                Ok(KotTicket {
                    id: row.get(0)?,
                    sale_id: row.get(1)?,
                    created_at: row.get(2)?,
                    status: KotStatus::parse(&status),
                    summary: row.get(4)?,
                    table_id: row.get(7)?,
                    total_paise: row.get(8)?,
                    station_id: row.get(5)?,
                    station_name: row.get(6)?,
                    kot_no: row.get(9)?,
                    kind: row.get(10)?,
                    created_by: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_schemes(&self) -> Result<Vec<crate::schemes::Scheme>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, kind, trigger_json, reward_json, active FROM schemes
                 ORDER BY name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let kind: String = row.get(2)?;
                Ok(crate::schemes::Scheme {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    kind: crate::schemes::SchemeKind::parse(&kind),
                    trigger_json: row.get(3)?,
                    reward_json: row.get(4)?,
                    active: row.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_scheme(&self, scheme: &crate::schemes::Scheme) -> Result<(), String> {
        self.assert_server_writer("Change schemes")?;
        let name = scheme.name.trim();
        if name.is_empty() {
            return Err("Scheme name required".into());
        }
        self.conn
            .execute(
                "INSERT INTO schemes(id, name, kind, trigger_json, reward_json, active)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   name=excluded.name, kind=excluded.kind,
                   trigger_json=excluded.trigger_json, reward_json=excluded.reward_json,
                   active=excluded.active",
                params![
                    scheme.id,
                    name,
                    scheme.kind.as_str(),
                    if scheme.trigger_json.trim().is_empty() {
                        "{}"
                    } else {
                        scheme.trigger_json.as_str()
                    },
                    if scheme.reward_json.trim().is_empty() {
                        "{}"
                    } else {
                        scheme.reward_json.as_str()
                    },
                    scheme.active as i64,
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Apply active schemes on `cart` (product groups looked up from the menu).
    pub fn apply_schemes_to_cart(&self, cart: &mut Cart) -> Result<Vec<String>, String> {
        let schemes = self.list_schemes()?;
        let products = self.list_products(true)?;
        let group_of = |id: &str| -> String {
            products
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.group_name.clone())
                .unwrap_or_default()
        };
        Ok(crate::schemes::apply_schemes(cart, &schemes, &group_of))
    }

    pub fn add_customer(&self, name: &str, phone: &str) -> Result<Customer, String> {
        self.add_customer_kind(name, phone, "")
    }

    pub fn add_customer_kind(
        &self,
        name: &str,
        phone: &str,
        kind_label: &str,
    ) -> Result<Customer, String> {
        self.assert_server_writer("Add customers")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Customer name required".into());
        }
        // Identity is the UUID (`id`). Names are not unique — duplicate display
        // names are allowed. Dual-role = set both roles on that same id
        // (`set_customer_kind_label` / Both chip), not a merge-by-name.
        let id = new_id();
        let created_at = Local::now().to_rfc3339();
        let phone = phone.trim().to_string();
        let kind_label = normalize_party_roles(kind_label);
        self.conn
            .execute(
                "INSERT INTO customers(id, name, phone, note, active, created_at, branch_id, kind_label)
                 VALUES(?1, ?2, ?3, '', 1, ?4, ?5, ?6)",
                params![
                    id,
                    name,
                    phone,
                    created_at,
                    self.active_branch_id()?,
                    kind_label
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(Customer {
            id,
            name: name.into(),
            phone,
            note: String::new(),
            active: true,
            balance_paise: 0,
            kind_label,
            credit_limit_paise: 0,
            loyalty_points: 0,
            wallet_paise: 0,
            birthday: String::new(),
        })
    }

    /// Rename / re-phone an existing party by id. Identity is the UUID, so
    /// ledgers, bookings and balances are unaffected — display text only.
    pub fn update_customer(
        &self,
        customer_id: &str,
        name: &str,
        phone: &str,
    ) -> Result<(), String> {
        self.update_customer_details(customer_id, name, phone, None)
    }

    /// Update display fields; pass `birthday` as `Some` to set it (`MM-DD` or
    /// `YYYY-MM-DD`), or `None` to leave the stored birthday alone.
    pub fn update_customer_details(
        &self,
        customer_id: &str,
        name: &str,
        phone: &str,
        birthday: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Update party")?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Party name required".into());
        }
        let n = if let Some(bday) = birthday {
            let bday = normalize_birthday(bday)?;
            self.conn
                .execute(
                    "UPDATE customers SET name = ?1, phone = ?2, birthday = ?3 WHERE id = ?4",
                    params![name, phone.trim(), bday, customer_id],
                )
                .map_err(|e| e.to_string())?
        } else {
            self.conn
                .execute(
                    "UPDATE customers SET name = ?1, phone = ?2 WHERE id = ?3",
                    params![name, phone.trim(), customer_id],
                )
                .map_err(|e| e.to_string())?
        };
        if n == 0 {
            return Err("Party not found".into());
        }
        Ok(())
    }

    /// Delete a party by id.
    ///
    /// - Zero balance and no history anywhere: hard-delete the row.
    /// - Zero balance but bookings/ledger history exists: deactivate
    ///   (`active = 0`, hidden from lists) so the books stay intact.
    /// - Any AR/AP balance: refused — settle or write off first.
    pub fn delete_customer(&self, customer_id: &str) -> Result<String, String> {
        self.assert_server_writer("Delete party")?;
        let name: String = self
            .conn
            .query_row(
                "SELECT name FROM customers WHERE id = ?1",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(|_| "Party not found".to_string())?;
        if self.customer_balance(customer_id)? != 0 {
            return Err(format!(
                "{name} has a debtor/advance balance — settle or write it off before deleting"
            ));
        }
        if self.party_payable_balance(customer_id)? != 0 {
            return Err(format!(
                "{name} has a creditor (AP) balance — pay or write it off before deleting"
            ));
        }
        let history: i64 = self
            .conn
            .query_row(
                "SELECT
                   (SELECT COUNT(*) FROM sales WHERE customer_id = ?1) +
                   (SELECT COUNT(*) FROM credit_ledger WHERE customer_id = ?1) +
                   (SELECT COUNT(*) FROM payable_ledger WHERE party_id = ?1) +
                   (SELECT COUNT(*) FROM purchases WHERE party_id = ?1) +
                   (SELECT COUNT(*) FROM entry_attachments WHERE entity_kind = 'party' AND entity_id = ?1)",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if history > 0 {
            self.conn
                .execute(
                    "UPDATE customers SET active = 0 WHERE id = ?1",
                    params![customer_id],
                )
                .map_err(|e| e.to_string())?;
            return Ok(format!(
                "{name} has book history — hidden from party lists (books preserved, not deleted)"
            ));
        }
        self.conn
            .execute(
                "DELETE FROM customers WHERE id = ?1",
                params![customer_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(format!("Deleted party {name}"))
    }

    /// Set role tags on an existing party by id (dual-role: Customer + Supplier on one UUID).
    pub fn set_customer_kind_label(
        &self,
        customer_id: &str,
        kind_label: &str,
    ) -> Result<(), String> {
        self.assert_server_writer("Update party roles")?;
        let kind_label = normalize_party_roles(kind_label);
        let n = self
            .conn
            .execute(
                "UPDATE customers SET kind_label = ?1 WHERE id = ?2",
                params![kind_label, customer_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Party not found".into());
        }
        Ok(())
    }

    pub fn set_customer_credit_limit(
        &self,
        customer_id: &str,
        credit_limit_paise: i64,
    ) -> Result<(), String> {
        self.assert_server_writer("Set credit limit")?;
        let n = self
            .conn
            .execute(
                "UPDATE customers SET credit_limit_paise = ?1 WHERE id = ?2",
                params![credit_limit_paise.max(0), customer_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Customer not found".into());
        }
        Ok(())
    }

    /// Active party by name (case-insensitive, this branch). Does not create.
    pub fn find_customer_by_name(&self, name: &str) -> Result<Option<Customer>, String> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(None);
        }
        let existing: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM customers
                 WHERE active = 1 AND lower(name) = lower(?1)
                   AND (branch_id = ?2 OR branch_id = '')
                 LIMIT 1",
                params![name, self.active_branch_id()?],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match existing {
            Some(id) => self.get_customer(&id),
            None => Ok(None),
        }
    }

    pub fn find_or_create_customer(&self, name: &str) -> Result<Customer, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Customer name required".into());
        }
        if let Some(c) = self.find_customer_by_name(name)? {
            return Ok(c);
        }
        self.add_customer(name, "")
    }

    pub fn customer_balance(&self, customer_id: &str) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(amount_paise), 0) FROM credit_ledger WHERE customer_id = ?1",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    pub fn list_customers(&self) -> Result<Vec<Customer>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, phone, note, active, COALESCE(kind_label, ''),
                        COALESCE(credit_limit_paise, 0), COALESCE(birthday, '')
                 FROM customers
                 WHERE active = 1 AND (branch_id = ?1 OR branch_id = '')
                 ORDER BY name",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![self.active_branch_id()?], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, phone, note, active, kind_label, credit_limit_paise, birthday) =
                row.map_err(|e| e.to_string())?;
            let balance_paise = self.customer_balance(&id)?;
            let loyalty_points = self.loyalty_points(&id).unwrap_or(0);
            let wallet_paise = self.wallet_paise(&id).unwrap_or(0);
            out.push(Customer {
                id,
                name,
                phone,
                note,
                active: active != 0,
                balance_paise,
                kind_label,
                credit_limit_paise,
                loyalty_points,
                wallet_paise,
                birthday,
            });
        }
        // Owe first, then name
        out.sort_by(|a, b| {
            b.balance_paise
                .cmp(&a.balance_paise)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Open bills (bill-wise / open-item view) for one debtor: every
    /// credit sale that still has money open, oldest first. Paid =
    /// settlements linked to the bill plus the FIFO share of unlinked
    /// settlements and write-offs.
    pub fn open_credit_bills(&self, customer_id: &str) -> Result<Vec<OpenBill>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT sale_id, MIN(created_at), SUM(amount_paise) FROM credit_ledger
                 WHERE customer_id = ?1 AND kind IN ('sale', 'apply') AND sale_id IS NOT NULL
                 GROUP BY sale_id ORDER BY MIN(created_at), sale_id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![customer_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut bills: Vec<OpenBill> = Vec::new();
        for row in rows {
            let (bill_id, created_at, billed) = row.map_err(|e| e.to_string())?;
            if billed > 0 {
                bills.push(OpenBill {
                    bill_id,
                    created_at,
                    billed_paise: billed,
                    paid_paise: 0,
                    open_paise: billed,
                });
            }
        }
        // Explicitly linked settlements first.
        for bill in bills.iter_mut() {
            let linked: i64 = self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM credit_ledger
                     WHERE customer_id = ?1 AND kind IN ('settle', 'write_off')
                       AND sale_id = ?2",
                    params![customer_id, bill.bill_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            bill.paid_paise = linked.min(bill.billed_paise);
            bill.open_paise = bill.billed_paise - bill.paid_paise;
        }
        // Unlinked settlements wash over the oldest open bills (FIFO).
        let mut pool: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM credit_ledger
                 WHERE customer_id = ?1 AND kind IN ('settle', 'write_off')
                   AND sale_id IS NULL",
                params![customer_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        for bill in bills.iter_mut() {
            if pool <= 0 {
                break;
            }
            let take = pool.min(bill.open_paise);
            bill.paid_paise += take;
            bill.open_paise -= take;
            pool -= take;
        }
        bills.retain(|b| b.open_paise > 0);
        Ok(bills)
    }

    /// Record money received from a customer against credit.
    ///
    /// - Outstanding debt first (kind `settle`).
    /// - Any excess becomes prepaid advance (kind `advance`, balance goes
    ///   negative = shop holds the customer's money).
    /// - With no debt, the full amount is an advance.
    pub fn settle_credit(
        &self,
        customer_id: &str,
        amount_paise: i64,
        pay: PayMethod,
        actor: &StaffMember,
        detail: &str,
    ) -> Result<(), String> {
        self.settle_credit_against(customer_id, amount_paise, pay, actor, detail, None)
    }

    /// Like [`Self::settle_credit`], but the settlement is allocated to
    /// one chosen open bill (bill-wise): the settle row carries the
    /// bill's sale id, capped at that bill's open amount; any remainder
    /// stays unlinked (FIFO) exactly as a plain settlement would.
    pub fn settle_credit_against(
        &self,
        customer_id: &str,
        amount_paise: i64,
        pay: PayMethod,
        actor: &StaffMember,
        detail: &str,
        against_sale_id: Option<&str>,
    ) -> Result<(), String> {
        self.assert_server_writer("Record credit settle / advance")?;
        if !actor.is_owner() && !actor.can_access_credit() {
            return Err("Not allowed to collect credit".into());
        }
        // Same Take-payment gate as finalize_sale (waiter preset is Denied).
        self.check_right(actor, crate::domain::Right::Settle, None)?;
        if amount_paise <= 0 {
            return Err("Amount must be > 0".into());
        }
        if pay.is_credit() || pay.is_split() {
            return Err("Use Cash, UPI/rail, or Card".into());
        }
        let bal = self.customer_balance(customer_id)?;
        let times = EventTimes::capture(None);
        let detail = if detail.trim().is_empty() {
            pay.as_str().to_string()
        } else {
            detail.trim().to_string()
        };
        let outstanding = bal.max(0);
        let settle_part = amount_paise.min(outstanding);
        let advance_part = amount_paise - settle_part;
        if settle_part > 0 {
            // Bill-wise split: the part that fits the chosen bill is
            // linked to it; the rest stays unlinked (FIFO), as before.
            let mut linked: Vec<(Option<String>, i64)> = Vec::new();
            match against_sale_id {
                Some(sale_id) => {
                    let open = self
                        .open_credit_bills(customer_id)?
                        .into_iter()
                        .find(|b| b.bill_id == sale_id)
                        .map(|b| b.open_paise)
                        .unwrap_or(0);
                    let linked_part = settle_part.min(open);
                    if linked_part > 0 {
                        linked.push((Some(sale_id.to_string()), linked_part));
                    }
                    if settle_part > linked_part {
                        linked.push((None, settle_part - linked_part));
                    }
                }
                None => linked.push((None, settle_part)),
            }
            for (sale_link, part) in linked {
                self.conn
                    .execute(
                        "INSERT INTO credit_ledger(
                            id, customer_id, created_at, kind, amount_paise,
                            sale_id, pay_method, actor_id, actor_name, detail,
                            user_at, device_at, server_at
                         ) VALUES(?1, ?2, ?3, 'settle', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            new_id(),
                            customer_id,
                            times.user_at,
                            -part,
                            sale_link,
                            pay.as_str(),
                            actor.id,
                            actor.name,
                            format!("Settlement {detail}"),
                            times.user_at,
                            times.device_at,
                            times.server_at
                        ],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
        if advance_part > 0 {
            self.conn
                .execute(
                    "INSERT INTO credit_ledger(
                        id, customer_id, created_at, kind, amount_paise,
                        sale_id, pay_method, actor_id, actor_name, detail,
                        user_at, device_at, server_at
                     ) VALUES(?1, ?2, ?3, 'advance', ?4, NULL, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        new_id(),
                        customer_id,
                        times.user_at,
                        -advance_part,
                        pay.as_str(),
                        actor.id,
                        actor.name,
                        format!("Advance {detail}"),
                        times.user_at,
                        times.device_at,
                        times.server_at
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        self.audit(
            actor,
            if advance_part > 0 && settle_part == 0 {
                "credit.advance"
            } else if advance_part > 0 {
                "credit.settle_advance"
            } else {
                "credit.settle"
            },
            &format!("{customer_id} {} {}", amount_paise, pay.as_str()),
        )?;
        Ok(())
    }

    /// Clear AR without collecting cash (write-off / nil balance).
    /// `amount_paise == 0` means write off the full outstanding.
    pub fn write_off_credit(
        &self,
        customer_id: &str,
        amount_paise: i64,
        reason: &str,
        actor: &StaffMember,
    ) -> Result<i64, String> {
        self.assert_server_writer("Write off credit")?;
        if !actor.is_owner() && !actor.role.can_void_refund() {
            return Err("Only Owner/Manager can write off credit".into());
        }
        let bal = self.customer_balance(customer_id)?;
        let outstanding = bal.max(0);
        if outstanding <= 0 {
            return Err("Nothing to write off — balance is already clear".into());
        }
        let write = if amount_paise <= 0 {
            outstanding
        } else {
            amount_paise.min(outstanding)
        };
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Write-off needs a reason".into());
        }
        let times = EventTimes::capture(None);
        self.conn
            .execute(
                "INSERT INTO credit_ledger(
                    id, customer_id, created_at, kind, amount_paise,
                    sale_id, pay_method, actor_id, actor_name, detail,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, 'write_off', ?4, NULL, NULL, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new_id(),
                    customer_id,
                    times.user_at,
                    -write,
                    actor.id,
                    actor.name,
                    reason,
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "credit.write_off",
            &format!("{customer_id} {write} {reason}"),
        )?;
        Ok(write)
    }

    pub fn party_payable_balance(&self, party_id: &str) -> Result<i64, String> {
        self.conn
            .query_row(
                "SELECT COALESCE(SUM(amount_paise), 0) FROM payable_ledger WHERE party_id = ?1",
                params![party_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())
    }

    pub fn outstanding_payable_total(&self) -> Result<i64, String> {
        let parties = self.list_customers()?;
        let mut total = 0i64;
        for p in parties {
            let bal = self.party_payable_balance(&p.id)?;
            if bal > 0 {
                total += bal;
            }
        }
        Ok(total)
    }

    /// Open bills for one creditor (bill-wise AP): every on-account
    /// purchase still open, oldest first. Same allocation rule as AR:
    /// linked settlements first, unlinked wash FIFO.
    pub fn open_payable_bills(&self, party_id: &str) -> Result<Vec<OpenBill>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT purchase_id, MIN(created_at), SUM(amount_paise) FROM payable_ledger
                 WHERE party_id = ?1 AND kind = 'purchase' AND purchase_id IS NOT NULL
                 GROUP BY purchase_id ORDER BY MIN(created_at), purchase_id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![party_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut bills: Vec<OpenBill> = Vec::new();
        for row in rows {
            let (bill_id, created_at, billed) = row.map_err(|e| e.to_string())?;
            if billed > 0 {
                bills.push(OpenBill {
                    bill_id,
                    created_at,
                    billed_paise: billed,
                    paid_paise: 0,
                    open_paise: billed,
                });
            }
        }
        for bill in bills.iter_mut() {
            let linked: i64 = self
                .conn
                .query_row(
                    "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM payable_ledger
                     WHERE party_id = ?1 AND kind IN ('settle', 'write_off')
                       AND purchase_id = ?2",
                    params![party_id, bill.bill_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            bill.paid_paise = linked.min(bill.billed_paise);
            bill.open_paise = bill.billed_paise - bill.paid_paise;
        }
        let mut pool: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(ABS(amount_paise)), 0) FROM payable_ledger
                 WHERE party_id = ?1 AND kind IN ('settle', 'write_off')
                   AND purchase_id IS NULL",
                params![party_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        for bill in bills.iter_mut() {
            if pool <= 0 {
                break;
            }
            let take = pool.min(bill.open_paise);
            bill.paid_paise += take;
            bill.open_paise -= take;
            pool -= take;
        }
        bills.retain(|b| b.open_paise > 0);
        Ok(bills)
    }

    /// Pay down AP (we owed them). Excess is not tracked as receivable here.
    pub fn settle_payable(
        &self,
        party_id: &str,
        amount_paise: i64,
        pay: PayMethod,
        actor: &StaffMember,
        detail: &str,
    ) -> Result<i64, String> {
        self.settle_payable_against(party_id, amount_paise, pay, actor, detail, None)
    }

    /// Like [`Self::settle_payable`], allocated to one chosen open
    /// purchase bill (capped at its open amount; remainder unlinked).
    pub fn settle_payable_against(
        &self,
        party_id: &str,
        amount_paise: i64,
        pay: PayMethod,
        actor: &StaffMember,
        detail: &str,
        against_purchase_id: Option<&str>,
    ) -> Result<i64, String> {
        self.assert_server_writer("Settle payable")?;
        if !actor.is_owner()
            && !actor.can_access_credit()
            && !actor.can_access_inventory()
        {
            return Err("Not allowed to settle payables".into());
        }
        if amount_paise <= 0 {
            return Err("Amount must be > 0".into());
        }
        if pay.is_credit() || pay.is_split() {
            return Err("Use Cash, UPI/rail, or Card".into());
        }
        let owed = self.party_payable_balance(party_id)?.max(0);
        if owed <= 0 {
            return Err("Nothing payable for this party".into());
        }
        let settle = amount_paise.min(owed);
        let times = EventTimes::capture(None);
        let detail = if detail.trim().is_empty() {
            pay.as_str().to_string()
        } else {
            detail.trim().to_string()
        };
        // Bill-wise split, mirroring settle_credit_against.
        let mut linked: Vec<(Option<String>, i64)> = Vec::new();
        match against_purchase_id {
            Some(purchase_id) => {
                let open = self
                    .open_payable_bills(party_id)?
                    .into_iter()
                    .find(|b| b.bill_id == purchase_id)
                    .map(|b| b.open_paise)
                    .unwrap_or(0);
                let linked_part = settle.min(open);
                if linked_part > 0 {
                    linked.push((Some(purchase_id.to_string()), linked_part));
                }
                if settle > linked_part {
                    linked.push((None, settle - linked_part));
                }
            }
            None => linked.push((None, settle)),
        }
        for (purchase_link, part) in linked {
            self.conn
                .execute(
                    "INSERT INTO payable_ledger(
                        id, party_id, created_at, kind, amount_paise, purchase_id,
                        pay_method, actor_id, actor_name, detail,
                        user_at, device_at, server_at
                     ) VALUES(?1, ?2, ?3, 'settle', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        new_id(),
                        party_id,
                        times.user_at,
                        -part,
                        purchase_link,
                        pay.as_str(),
                        actor.id,
                        actor.name,
                        format!("Payable settle {detail}"),
                        times.user_at,
                        times.device_at,
                        times.server_at
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        self.audit(
            actor,
            "payable.settle",
            &format!("{party_id} {settle} {}", pay.as_str()),
        )?;
        Ok(settle)
    }

    pub fn write_off_payable(
        &self,
        party_id: &str,
        amount_paise: i64,
        reason: &str,
        actor: &StaffMember,
    ) -> Result<i64, String> {
        self.assert_server_writer("Write off payable")?;
        if !actor.is_owner() && !actor.role.can_void_refund() {
            return Err("Only Owner/Manager can write off payables".into());
        }
        let owed = self.party_payable_balance(party_id)?.max(0);
        if owed <= 0 {
            return Err("Nothing to write off".into());
        }
        let write = if amount_paise <= 0 {
            owed
        } else {
            amount_paise.min(owed)
        };
        let reason = reason.trim();
        if reason.is_empty() {
            return Err("Write-off needs a reason".into());
        }
        let times = EventTimes::capture(None);
        self.conn
            .execute(
                "INSERT INTO payable_ledger(
                    id, party_id, created_at, kind, amount_paise, purchase_id,
                    pay_method, actor_id, actor_name, detail,
                    user_at, device_at, server_at
                 ) VALUES(?1, ?2, ?3, 'write_off', ?4, NULL, NULL, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    new_id(),
                    party_id,
                    times.user_at,
                    -write,
                    actor.id,
                    actor.name,
                    reason,
                    times.user_at,
                    times.device_at,
                    times.server_at
                ],
            )
            .map_err(|e| e.to_string())?;
        self.audit(
            actor,
            "payable.write_off",
            &format!("{party_id} {write} {reason}"),
        )?;
        Ok(write)
    }

    pub fn payable_aging_text(&self) -> Result<String, String> {
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let mut out = String::from("Whom we owe (AP)\n");
        let mut any = false;
        for party in self.list_customers()? {
            let bal = self.party_payable_balance(&party.id)?;
            if bal <= 0 {
                continue;
            }
            any = true;
            let kind = if party.kind_label.trim().is_empty() {
                String::new()
            } else {
                format!(" · {}", party.kind_label.trim())
            };
            out.push_str(&format!(
                "{}{} — {}\n",
                party.name,
                kind,
                Money(bal).format_localized(&currency, &fiscal)
            ));
        }
        if !any {
            out.push_str("No open payables.\n");
        } else {
            out.push_str(&format!(
                "Total we owe {}\n",
                Money(self.outstanding_payable_total()?).format_localized(&currency, &fiscal)
            ));
        }
        Ok(out)
    }

    pub fn list_units(&self) -> Result<Vec<UnitDef>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, code, name, builtin, picker_enabled FROM units
                 ORDER BY builtin DESC, code",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(UnitDef {
                    id: row.get(0)?,
                    code: row.get(1)?,
                    name: row.get(2)?,
                    builtin: row.get::<_, i64>(3)? != 0,
                    picker_enabled: row.get::<_, i64>(4)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// Units the shop turned on for Buy / Menu / conversion pickers.
    pub fn list_picker_units(&self) -> Result<Vec<UnitDef>, String> {
        Ok(self
            .list_units()?
            .into_iter()
            .filter(|u| u.picker_enabled)
            .collect())
    }

    /// Owner turns a unit on or off for pick-lists. Conversions still use it.
    pub fn set_unit_picker_enabled(
        &self,
        code: &str,
        enabled: bool,
        actor: &StaffMember,
    ) -> Result<(), String> {
        self.assert_server_writer("Change unit pickers")?;
        if !actor.is_owner() {
            return Err("Only the Owner can change which units appear in pickers".into());
        }
        let code = code.trim().to_ascii_lowercase();
        let n = self
            .conn
            .execute(
                "UPDATE units SET picker_enabled = ?1 WHERE code = ?2",
                params![if enabled { 1 } else { 0 }, code],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err(format!("Unknown unit '{code}'"));
        }
        self.audit(
            actor,
            "unit.picker",
            &format!("{code}={}", if enabled { "on" } else { "off" }),
        )?;
        Ok(())
    }

    pub fn add_unit(&self, code: &str, name: &str) -> Result<UnitDef, String> {
        self.assert_server_writer("Add unit")?;
        let code = code.trim().to_ascii_lowercase();
        let name = name.trim();
        if code.is_empty() || name.is_empty() {
            return Err("Unit code and name required".into());
        }
        // Currencies are not units: an exchange rate is a price at a
        // moment in time, not a fixed conversion, so money never enters
        // the unit tables.
        if crate::locale::currency_by_code(&code.to_ascii_uppercase()).is_some() {
            return Err(format!(
                "'{code}' is a currency, not a unit of measure — money is never converted like weight or length"
            ));
        }
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO units(id, code, name, builtin, picker_enabled) VALUES(?1, ?2, ?3, 0, 1)",
                params![id, code, name],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    "Unit code already exists".into()
                } else {
                    e.to_string()
                }
            })?;
        Ok(UnitDef {
            id,
            code,
            name: name.into(),
            builtin: false,
            picker_enabled: true,
        })
    }

    pub fn list_unit_conversions(&self) -> Result<Vec<UnitConversion>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, from_code, to_code, factor_milli FROM unit_conversions
                 ORDER BY from_code, to_code",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(UnitConversion {
                    id: row.get(0)?,
                    from_code: row.get(1)?,
                    to_code: row.get(2)?,
                    factor_milli: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    /// `1 from = (factor_milli/1000) to` in milli-qty space.
    pub fn add_unit_conversion(
        &self,
        from_code: &str,
        to_code: &str,
        factor_milli: i64,
    ) -> Result<UnitConversion, String> {
        self.assert_server_writer("Add unit conversion")?;
        let from_code = from_code.trim().to_ascii_lowercase();
        let to_code = to_code.trim().to_ascii_lowercase();
        if from_code.is_empty() || to_code.is_empty() || from_code == to_code {
            return Err("Need two different unit codes".into());
        }
        if factor_milli <= 0 {
            return Err("Conversion factor must be > 0".into());
        }
        // A conversion links two known units of the same kind of
        // measure, and the link must keep every chain ending at a
        // standard unit — no dangling cross-family links, no loops.
        for code in [&from_code, &to_code] {
            let known: bool = self
                .conn
                .query_row("SELECT 1 FROM units WHERE code = ?1", params![code], |_| {
                    Ok(true)
                })
                .optional()
                .map_err(|e| e.to_string())?
                .unwrap_or(false);
            if !known {
                return Err(format!(
                    "Unit '{code}' does not exist — add the unit first"
                ));
            }
        }
        if crate::domain::standard_unit_family(&from_code).is_some() {
            return Err(format!(
                "'{from_code}' is a standard unit — its conversions are fixed and automatic. Define the other unit instead (e.g. 1 bag = 25 kg)"
            ));
        }
        let from_family = self.resolve_unit(&from_code).map(|(family, _)| family);
        let to_family = self.resolve_unit(&to_code).map(|(family, _)| family);
        if let (Some(a), Some(b)) = (&from_family, &to_family)
            && a != b {
                return Err(format!(
                    "Cannot link {from_code} ({a}) to {to_code} ({b}) — different kinds of measure"
                ));
            }
        if self.unit_reaches(&to_code, &from_code) {
            return Err(format!(
                "That would make a loop — '{to_code}' already leads back to '{from_code}'"
            ));
        }
        let id = new_id();
        self.conn
            .execute(
                "INSERT INTO unit_conversions(id, from_code, to_code, factor_milli)
                 VALUES(?1, ?2, ?3, ?4)",
                params![id, from_code, to_code, factor_milli],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    "Conversion already exists".into()
                } else {
                    e.to_string()
                }
            })?;
        Ok(UnitConversion {
            id,
            from_code,
            to_code,
            factor_milli,
        })
    }

    /// Convert between two units of the same family by way of the
    /// family anchor (`qty × factor(from) ÷ factor(to)`), so chains and
    /// reverse directions work without hand-entered reverse rows and
    /// never drift on rounded factors.
    pub fn convert_qty_milli(
        &self,
        qty_milli: i64,
        from_code: &str,
        to_code: &str,
    ) -> Result<i64, String> {
        use rust_decimal::prelude::ToPrimitive;
        let from_code = from_code.trim().to_ascii_lowercase();
        let to_code = to_code.trim().to_ascii_lowercase();
        if from_code == to_code {
            return Ok(qty_milli);
        }
        let (from_family, from_factor) = self.resolve_unit(&from_code).ok_or_else(|| {
            format!("Unit '{from_code}' is not linked to a standard unit yet")
        })?;
        let (to_family, to_factor) = self.resolve_unit(&to_code).ok_or_else(|| {
            format!("Unit '{to_code}' is not linked to a standard unit yet")
        })?;
        if from_family != to_family {
            return Err(format!(
                "Cannot convert {from_code} ({from_family}) to {to_code} ({to_family}) — different kinds of measure"
            ));
        }
        let out = (rust_decimal::Decimal::from(qty_milli) * from_factor / to_factor).round();
        out.to_i64()
            .ok_or_else(|| "Converted quantity is too large".to_string())
    }

    /// Resolve a unit to `(family, factor converting 1 unit into the
    /// family anchor)` by walking its chain of conversions until a
    /// standard unit is reached — a custom unit may be based on another
    /// custom unit, as long as the chain ultimately lands on a standard.
    /// `None` when the chain dangles (never reaches a standard) or loops.
    pub fn resolve_unit(
        &self,
        code: &str,
    ) -> Option<(String, rust_decimal::Decimal)> {
        let code = code.trim().to_ascii_lowercase();
        self.resolve_unit_walk(&code, &mut std::collections::HashSet::new())
    }

    fn resolve_unit_walk(
        &self,
        code: &str,
        seen: &mut std::collections::HashSet<String>,
    ) -> Option<(String, rust_decimal::Decimal)> {
        if let Some((family, factor)) = crate::domain::standard_unit_family(code) {
            return Some((family.to_string(), factor));
        }
        if !seen.insert(code.to_string()) {
            return None; // loop in the chain — can never reach a standard
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT to_code, factor_milli FROM unit_conversions
                 WHERE from_code = ?1 ORDER BY to_code",
            )
            .ok()?;
        let rows = stmt
            .query_map(params![code], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .ok()?;
        let rows: Vec<(String, i64)> = rows.collect::<Result<_, _>>().ok()?;
        for (to_code, factor_milli) in rows {
            let step =
                rust_decimal::Decimal::from(factor_milli) / rust_decimal::Decimal::from(1000);
            let mut branch = seen.clone();
            if let Some((family, rest)) = self.resolve_unit_walk(&to_code, &mut branch) {
                return Some((family, step * rest));
            }
        }
        None
    }

    /// Can `from` already reach `to` by following conversion rows?
    /// Used to refuse a new row that would close a loop.
    fn unit_reaches(&self, from: &str, target: &str) -> bool {
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![from.to_string()];
        while let Some(code) = stack.pop() {
            if code == target {
                return true;
            }
            if !seen.insert(code.clone()) {
                continue;
            }
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT to_code FROM unit_conversions WHERE from_code = ?1",
            )
                && let Ok(rows) = stmt.query_map(params![code], |row| row.get::<_, String>(0)) {
                    for to in rows.flatten() {
                        stack.push(to);
                    }
                }
        }
        false
    }

    /// Factor converting 1 `code` into centimetres, following the
    /// unit's chain to the length anchor. `None` when the unit is not
    /// a length or its chain never reaches a standard unit.
    pub fn factor_to_cm(&self, code: &str) -> Option<rust_decimal::Decimal> {
        self.resolve_unit(code)
            .filter(|(family, _)| family == "length")
            .map(|(_, factor)| factor)
    }

    /// Factor converting 1 `code` into kilograms; see [`Self::factor_to_cm`].
    pub fn factor_to_kg(&self, code: &str) -> Option<rust_decimal::Decimal> {
        self.resolve_unit(code)
            .filter(|(family, _)| family == "weight")
            .map(|(_, factor)| factor)
    }

    /// Honest Books home: money in/out, AR/AP, cash vs bank, period profit shape.
    /// Today's books figures as separate values, so the Books home can lay
    /// them out as stat cards instead of one paragraph of text.
    pub fn books_overview(&self) -> Result<BooksOverview, String> {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let books = self.period_books(&today, &today)?;
        let currency = self.locale_settings()?.currency;
        let fiscal = self.fiscal_settings()?;
        let tmpl = self.entity_template()?;
        let fmt = |paise: i64| Money(paise).format_localized(&currency, &fiscal);
        Ok(BooksOverview {
            money_in: fmt(books.revenue_paise),
            purchases: fmt(books.cogs_paise),
            expenses: fmt(books.expenses_paise),
            gross: fmt(books.gross_paise()),
            net: fmt(books.net_paise()),
            lane_declared_label: tmpl.lane_declared_label.to_string(),
            lane_declared: fmt(books.declared_paise),
            lane_owner_label: tmpl.lane_owner_label.to_string(),
            lane_owner: fmt(books.owner_lane_paise),
            cash: fmt(books.cash_paise),
            digital_label: fiscal.digital_pay_label().to_string(),
            digital: fmt(books.upi_paise),
            card: fmt(books.card_paise),
            they_owe: fmt(books.outstanding_credit_paise),
            we_owe: fmt(books.outstanding_payable_paise),
            bank_balance: fmt(self.bank_balance_paise()?),
            bank_net_today: fmt(books.bank_in_paise.saturating_sub(books.bank_out_paise)),
        })
    }

    pub fn books_overview_text_from(o: &BooksOverview) -> String {
        format!(
            "Today — books at a glance\n\
             Money in (sales) {}\n\
             Money out — purchases (COGS) {} · expenses {}\n\
             Gross {} · Net {}\n\
             {} {} · {} {}\n\
             Cash {} · {} {} · Card {}\n\
             They owe us {}\n\
             We owe them {}\n\
             Bank balance {}\n\
             Bank net today {}\n",
            o.money_in,
            o.purchases,
            o.expenses,
            o.gross,
            o.net,
            o.lane_declared_label,
            o.lane_declared,
            o.lane_owner_label,
            o.lane_owner,
            o.cash,
            o.digital_label,
            o.digital,
            o.card,
            o.they_owe,
            o.we_owe,
            o.bank_balance,
            o.bank_net_today,
        )
    }

    pub fn books_overview_text(&self) -> Result<String, String> {
        Ok(Self::books_overview_text_from(&self.books_overview()?))
    }

    pub fn list_credit_ledger(
        &self,
        customer_id: &str,
        limit: i64,
    ) -> Result<Vec<CreditLedgerEntry>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, customer_id, created_at, kind, amount_paise,
                        sale_id, pay_method, actor_name, detail,
                        COALESCE(NULLIF(user_at, ''), created_at),
                        COALESCE(NULLIF(device_at, ''), created_at),
                        COALESCE(server_at, '')
                 FROM credit_ledger WHERE customer_id = ?1
                 ORDER BY created_at DESC LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![customer_id, limit], |row| {
                Ok(CreditLedgerEntry {
                    id: row.get(0)?,
                    customer_id: row.get(1)?,
                    created_at: row.get(2)?,
                    kind: row.get(3)?,
                    amount_paise: row.get(4)?,
                    sale_id: row.get(5)?,
                    pay_method: row.get(6)?,
                    actor_name: row.get(7)?,
                    detail: row.get(8)?,
                    user_at: row.get(9)?,
                    device_at: row.get(10)?,
                    server_at: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn list_audit(&self, limit: i64) -> Result<Vec<AuditEvent>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, actor_id, actor_name, action, detail
                 FROM audit_events ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok(AuditEvent {
                    id: row.get(0)?,
                    created_at: row.get(1)?,
                    actor_id: row.get(2)?,
                    actor_name: row.get(3)?,
                    action: row.get(4)?,
                    detail: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn audit(&self, actor: &StaffMember, action: &str, detail: &str) -> Result<(), String> {
        self.audit_as(&actor.id, &actor.name, action, detail)
    }

    /// An audit line by something that is not a staff member (a device
    /// pairing itself with the shop's code).
    fn audit_as(&self, actor_id: &str, actor_name: &str, action: &str, detail: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    new_id(),
                    Local::now().to_rfc3339(),
                    actor_id,
                    actor_name,
                    action,
                    detail
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Tests that seed months of trading: write without waiting on the disk.
    #[cfg(test)]
    pub(crate) fn fast_writes_for_test(&self) {
        self.conn.execute_batch("PRAGMA synchronous = OFF").unwrap();
    }

    /// Tests: move a kitchen ticket to an earlier time.
    #[cfg(test)]
    pub(crate) fn backdate_kot_for_test(&self, kot_id: &str, at: &str) {
        self.conn
            .execute("UPDATE kot_tickets SET created_at = ?1 WHERE id = ?2", params![at, kot_id])
            .unwrap();
    }

    /// Tests that seed months of trading: move a bill (and its kitchen
    /// tickets) to an earlier day.
    #[cfg(test)]
    pub(crate) fn backdate_sale_for_test(&self, sale_id: &str, at: &str) {
        self.conn
            .execute(
                "UPDATE sales SET created_at = ?1, user_at = ?1, device_at = ?1 WHERE id = ?2",
                params![at, sale_id],
            )
            .unwrap();
        self.conn
            .execute("UPDATE kot_tickets SET created_at = ?1 WHERE sale_id = ?2", params![at, sale_id])
            .unwrap();
    }

    /// Write a backup to `dest` and read it back: a file that does not pass
    /// the same check a restore makes (a full disk, a failing USB stick) is
    /// deleted and reported, never left looking like a backup.
    pub fn backup_to(&self, dest: &Path) -> Result<(), String> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let written = self
            .conn
            .execute("VACUUM INTO ?1", params![dest.to_string_lossy().as_ref()])
            .map_err(|e| format!("Could not write the backup to {}: {e}", dest.display()))
            // The shop's photos, attached files and printer setup go in too:
            // the books alone gave a shop restored on a new device no photos.
            .and_then(|_| self.add_files_to_backup(dest))
            .and_then(|_| check_backup_file(dest));
        if written.is_err() {
            let _ = fs::remove_file(dest);
        }
        written
    }

    /// Back up once a day — the first time the books are open 20 hours
    /// after the last one — into `backups/` beside the books, and into the
    /// owner's second folder (USB stick, synced folder) when one is set.
    /// Keeps the last [`AUTO_BACKUP_KEEP`]. Returns the new file, if made.
    pub fn auto_backup_if_due(&self) -> Result<Option<PathBuf>, String> {
        let now = Local::now();
        if let Some(last) = self
            .meta_get("last_backup_at")?
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok())
            && now.signed_duration_since(last) < chrono::Duration::hours(20)
        {
            return Ok(None);
        }
        let dir = self.auto_backup_dir();
        let file = dir.join(format!("auto-{}.sqlite3", now.format("%Y%m%d-%H%M%S%3f")));
        if let Err(e) = self.backup_to(&file) {
            // Said on the owner's screens until a backup works again.
            self.meta_set("backup_error", &e)?;
            return Err(e);
        }
        self.meta_set("backup_error", "")?;
        self.meta_set("last_backup_at", &now.to_rfc3339())?;
        prune_auto_backups(&dir, AUTO_BACKUP_KEEP);
        if let Some(extra) = self.backup_copy_dir()? {
            let copied = fs::create_dir_all(&extra)
                .and_then(|()| fs::copy(&file, extra.join(file.file_name().unwrap_or_default())))
                .map_err(|e| format!("Could not copy the backup to {}: {e}", extra.display()));
            match copied {
                Ok(_) => {
                    prune_auto_backups(&extra, AUTO_BACKUP_KEEP);
                    self.meta_set("backup_copy_error", "")?;
                    self.note_backup_copy_saved()?;
                }
                Err(e) => self.meta_set("backup_copy_error", &e)?,
            }
        }
        Ok(Some(file))
    }

    /// Where the automatic backups of these books go.
    pub fn auto_backup_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).join("backups")
    }

    pub fn last_backup_at(&self) -> Result<Option<String>, String> {
        Ok(self.meta_get("last_backup_at")?.filter(|s| !s.is_empty()))
    }

    /// The owner's second place for backups, if set.
    pub fn backup_copy_dir(&self) -> Result<Option<PathBuf>, String> {
        Ok(self.meta_get("backup_copy_dir")?.filter(|s| !s.trim().is_empty()).map(PathBuf::from))
    }

    pub fn set_backup_copy_dir(&self, dir: Option<&Path>) -> Result<(), String> {
        self.meta_set("backup_copy_dir", &dir.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default())?;
        self.meta_set("backup_copy_error", "")
    }

    /// A copy of the books left this device (the second folder, or one the
    /// owner saved somewhere with "Save a backup copy").
    pub fn note_backup_copy_saved(&self) -> Result<(), String> {
        self.meta_set("backup_copy_at", &Local::now().to_rfc3339())
    }

    /// Days with no copy off this device, once that is [`COPY_DUE_DAYS`] or
    /// more: counted from the last copy, or — never copied — from the oldest
    /// backup still kept (how long the books have been here). A device that
    /// is lost or breaks takes every backup kept on it along.
    pub fn backup_copy_overdue_days(&self) -> Result<Option<i64>, String> {
        let now = Local::now();
        let since = match self.meta_get("backup_copy_at")?.filter(|s| !s.is_empty()) {
            Some(at) => chrono::DateTime::parse_from_rfc3339(&at).ok().map(|t| t.with_timezone(&Local)),
            None => fs::read_dir(self.auto_backup_dir())
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_name().to_string_lossy().starts_with("auto-"))
                .filter_map(|e| e.metadata().ok()?.modified().ok())
                .min()
                .map(chrono::DateTime::<Local>::from),
        };
        Ok(since
            .map(|t| now.signed_duration_since(t).num_days())
            .filter(|days| *days >= COPY_DUE_DAYS))
    }

    /// Why the last copy to the second folder failed ("" = it did not).
    pub fn backup_copy_error(&self) -> Result<String, String> {
        Ok(self.meta_get("backup_copy_error")?.unwrap_or_default())
    }

    /// What the owner must know about keeping these books safe: a failing
    /// backup, no backup for days, or a disk filling up.
    pub fn backup_health(&self) -> Result<BackupHealth, String> {
        let last_at = self.last_backup_at()?;
        let days_since = last_at
            .as_deref()
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
            .map(|t| Local::now().signed_duration_since(t).num_days());
        let books_mb = fs::metadata(&self.path).map(|m| m.len() / 1_048_576).unwrap_or(0);
        let free_mb = self.path.parent().and_then(free_space_bytes).map(|b| b / 1_048_576);
        Ok(BackupHealth {
            last_at,
            days_since,
            error: self.meta_get("backup_error")?.unwrap_or_default(),
            copy_error: self.backup_copy_error()?,
            free_mb,
            low_space: free_mb.is_some_and(|free| free < LOW_SPACE_MB.max(books_mb * 3)),
            copy_overdue_days: self.backup_copy_overdue_days()?,
        })
    }

    /// Replace the DB at `dest` with `backup` and reopen it. The caller must
    /// have dropped any [`Store`] on `dest` first, and names the books file
    /// itself: with several shops on one install a restore never guesses
    /// which one is meant.
    pub fn restore_from_to_path(backup: &Path, dest: &Path) -> Result<Self, String> {
        if !backup.exists() {
            return Err(format!("No backup at {}", backup.display()));
        }
        // A wrong or damaged file must never replace working books.
        check_backup_file(backup)?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // Into the live books through SQLite itself, every page in one step
        // and one transaction: a restore cut short leaves the books as they
        // were, and connections still open on them (the LAN server's
        // watcher, a device's request) see the restored books on their next
        // read. Replacing the file instead failed on Windows (a file open
        // elsewhere cannot be renamed over) and on Linux left those
        // connections serving the old books.
        {
            let src = Connection::open_with_flags(backup, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| e.to_string())?;
            let mut live = Connection::open(dest).map_err(|e| e.to_string())?;
            live.busy_timeout(std::time::Duration::from_secs(10)).map_err(|e| e.to_string())?;
            let copy = rusqlite::backup::Backup::new(&src, &mut live).map_err(|e| e.to_string())?;
            match copy.step(-1).map_err(|e| e.to_string())? {
                rusqlite::backup::StepResult::Done => {}
                _ => return Err("Could not restore — the books were busy; try again".into()),
            }
        }
        // What the backup holds may be an older build's schema.
        migrated_paths().lock().unwrap().remove(dest);
        // Opening writes out the photos and files the backup carries.
        let store = Self::open_path(dest)?;
        store.hold_messages_after_restore()?;
        store.note_pictures_missing_after_restore(backup_has_files(backup))?;
        Ok(store)
    }

    /// Restored books never send what was waiting in the backup. The device
    /// that made it kept running and most likely sent those messages, and
    /// nothing here can tell which: a customer must never get the same bill
    /// twice. Waiting SMS and messages are marked not sent, with the reason,
    /// and bills due on WhatsApp are dropped.
    /// Returns how many were held.
    pub fn hold_messages_after_restore(&self) -> Result<usize, String> {
        let held = self
            .conn
            .execute(
                "UPDATE notify_outbox SET status = 'failed', last_error = ?1
                 WHERE lower(status) IN ('', 'queued', 'submitting', 'pending', 'uploading')",
                params![RESTORED_NOT_SENT],
            )
            .map_err(|e| e.to_string())?;
        let due = self
            .conn
            .execute("DELETE FROM meta WHERE key LIKE 'wa_bill_due:%'", [])
            .map_err(|e| e.to_string())?;
        Ok(held + due)
    }

    /// Open the DB under Makepad's app data directory (`Cx::get_data_dir`,
    /// Android Activity.getFilesDir). That path is already app-scoped
    /// (`KUMKAJ_APP_ID`); do not nest a second vendor folder.
    pub fn open_in_data_dir(base: &Path) -> Result<Self, String> {
        fs::create_dir_all(base).map_err(|e| e.to_string())?;
        crate::local_servers::open_active_server(base)
    }

    // —— Outbound notification outbox ——


    pub fn queue_notify(&self, row: &crate::notify::NotifyOutboxRow) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO notify_outbox(
                    id, created_at, channel, to_addr, template_key, payload_json, status, last_error
                 ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    row.id,
                    row.created_at,
                    row.channel,
                    row.to_addr,
                    row.template_key,
                    row.payload_json,
                    row.status,
                    row.last_error
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_notify_outbox(&self, limit: i64) -> Result<Vec<crate::notify::NotifyOutboxRow>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, created_at, channel, to_addr, template_key, payload_json, status, last_error
                 FROM notify_outbox ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit.max(1)], |r| {
                Ok(crate::notify::NotifyOutboxRow {
                    id: r.get(0)?,
                    created_at: r.get(1)?,
                    channel: r.get(2)?,
                    to_addr: r.get(3)?,
                    template_key: r.get(4)?,
                    payload_json: r.get(5)?,
                    status: r.get(6)?,
                    last_error: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

}

/// Dish lines for a printed KOT. The Kitchen card keeps
/// `"D1 · [Station] 2× Dish, …"` in `summary`; print already has Table /
/// Station headers, so strip those prefixes and split items onto their own lines.
/// The shop's printer setup for one kitchen slip of `kind`: Bill & KOT
/// format owns type size and content width per kind (an Original, a
/// reprint's Duplicate, a cancel slip). Applied to this job's copy of the
/// setup only: the printer still supplies layout and delivery
/// (docs/PRINTER.md), and the shared setup is never rewritten from the LAN
/// thread. Every kitchen slip — sent, reprinted, cancelled — goes through
/// here, so the same kind prints the same size whichever button sent it.
pub fn kot_printers_for_kind(
    slip: &crate::print_share::KotSlipFormat,
    kind: crate::print_share::KotSlipKind,
) -> crate::print_share::DevicePrinters {
    let mut live = crate::print_share::printers();
    if let Some(f) = live
        .formats
        .iter_mut()
        .find(|f| f.id == crate::print_share::FORMAT_KOT)
    {
        slip.apply_to_print_format_for_kind(f, kind);
    }
    live
}

fn kot_print_item_lines(summary: &str, table_label: &str, station_name: &str) -> Vec<String> {
    let mut body = summary.trim();
    if !table_label.is_empty() {
        let prefix = format!("{table_label} · ");
        if let Some(rest) = body.strip_prefix(&prefix) {
            body = rest;
        }
    }
    if !station_name.is_empty() {
        let prefix = format!("[{station_name}] ");
        if let Some(rest) = body.strip_prefix(&prefix) {
            body = rest;
        }
    }
    // A dish's note or allergen list can hold ", " of its own.
    crate::domain::kot_summary_dishes(body)
}

/// Turn `x1× Dish`, `2× Butter Naan`, `1.25 kg× Rice` into `name|qty`.
/// The `x` on a piece count is not part of the dish and not the Qty column.
fn kot_line_to_name_qty(line: &str) -> String {
    let line = line.trim();
    if let Some((name, qty)) = line.rsplit_once('|') {
        let name = name.trim();
        let qty = crate::print_share::kot_qty_column(qty);
        if !name.is_empty() && !qty.is_empty() {
            return format!("{name}|{qty}");
        }
        return line.to_string();
    }
    if let Some((name, qty)) = crate::domain::kot_dish_count(line) {
        return format!("{name}|{qty}");
    }
    line.to_string()
}

#[cfg(test)]
mod kot_print_item_lines_tests {
    use super::{kot_line_to_name_qty, kot_print_item_lines};

    #[test]
    fn first_dish_is_not_glued_to_table_or_station() {
        let lines = kot_print_item_lines(
            "D1 · [Tandoor] 2× Butter Naan, 1× Chaas",
            "D1",
            "Tandoor",
        );
        assert_eq!(lines, vec!["2× Butter Naan".to_string(), "1× Chaas".to_string()]);
    }

    #[test]
    fn x_prefix_is_the_count_not_part_of_the_dish() {
        assert_eq!(kot_line_to_name_qty("x1× ઈસી B.B.Q."), "ઈસી B.B.Q.|1");
        assert_eq!(kot_line_to_name_qty("2× Butter Naan"), "Butter Naan|2");
        assert_eq!(kot_line_to_name_qty("2 x Tea"), "Tea|2");
        assert_eq!(kot_line_to_name_qty("1.25 kg× Rice"), "Rice|1.25 kg");
        assert_eq!(kot_line_to_name_qty("Butter Roti|x3"), "Butter Roti|3");
    }

    /// A note or an allergen list with a comma prints with its dish: the
    /// slip split the list on every ", " and printed "no onion)" and
    /// "dairy]" as dishes of their own.
    #[test]
    fn a_dishs_note_and_allergens_print_with_it() {
        let lines = kot_print_item_lines(
            "D1 · [Tandoor] 2× Naan, 1× Tikka (less spicy, no onion) [allergen: nuts, dairy], 1.25 kg× Rice",
            "D1",
            "Tandoor",
        );
        assert_eq!(
            lines,
            vec!["2× Naan", "1× Tikka (less spicy, no onion) [allergen: nuts, dairy]", "1.25 kg× Rice"]
        );
        let counter = kot_print_item_lines("[Bar] 2×Tea (less sugar, no ice), 1×Coffee", "", "Bar");
        assert_eq!(counter, vec!["2×Tea (less sugar, no ice)", "1×Coffee"]);
        assert_eq!(
            kot_line_to_name_qty("1× Tikka (less spicy, no onion) [allergen: nuts, dairy]"),
            "Tikka (less spicy, no onion) [allergen: nuts, dairy]|1"
        );
    }

    /// An x inside a dish's name is not the count's mark.
    #[test]
    fn an_x_in_the_dishs_name_stays_in_the_name() {
        assert_eq!(kot_line_to_name_qty("x1 Mexican Rice"), "Mexican Rice|1");
        assert_eq!(kot_line_to_name_qty("2× Chicken Xacuti"), "Chicken Xacuti|2");
        assert_eq!(kot_line_to_name_qty("1 kg x Mix Veg"), "Mix Veg|1 kg");
    }
}

/// Reverse-DNS app id from this crate's `env/development.env` or `env/production.env`
/// (baked by `build.rs`). Dev: `com.khaynjo.debug`. Prod: `com.khaynjo`.
pub const APP_ID: &str = env!("KUMKAJ_APP_ID");
/// Launcher / window label from the same env file.
pub const APP_LABEL: &str = env!("KUMKAJ_APP_LABEL");

/// What reports call a business whose owner never named it.
pub const DEFAULT_ORG_NAME: &str = "My business";

/// "Server " + 8 hex digits: the label a local server gets when it is made
/// without a name (`local_servers::create_local_server`).
pub fn is_generated_server_label(name: &str) -> bool {
    name.trim()
        .strip_prefix("Server ")
        .is_some_and(|id| id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()))
}
/// `development` or `production`.
pub const APP_ENV: &str = env!("KUMKAJ_ENV");
/// Show the live W×H badge (development.env sets this to 1).
pub const SHOW_SIZE_BADGE: bool = const_str_eq(env!("KUMKAJ_SHOW_SIZE_BADGE"), "1");

const fn const_str_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// What [`Store::import_catalogue`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CatalogueImport {
    pub categories_added: usize,
    pub items_added: usize,
    /// Dishes the shop already had by that name (left as they are).
    pub items_kept: usize,
}

type ImportProgressNotify = crate::locks::Mutex<Option<fn(usize, usize)>>;

/// Optional progress wake for long menu imports (UI sets this from a worker).
static IMPORT_PROGRESS_NOTIFY: ImportProgressNotify = crate::locks::Mutex::new(None);

/// Optional cancel poll for long imports / shelf photo materialise.
static IMPORT_CANCEL_CHECK: crate::locks::Mutex<Option<fn() -> bool>> =
    crate::locks::Mutex::new(None);

/// Wire a progress callback for [`Store::import_catalogue`] /
/// [`Store::import_menu_template`]. Pass `None` to clear.
pub fn set_import_progress_notify(f: Option<fn(usize, usize)>) {
    *IMPORT_PROGRESS_NOTIFY.lock().unwrap() = f;
}

/// Wire a cancel poll for long imports. Pass `None` to clear.
pub fn set_import_cancel_check(f: Option<fn() -> bool>) {
    *IMPORT_CANCEL_CHECK.lock().unwrap() = f;
}

fn import_cancelled() -> Result<(), String> {
    if let Some(f) = *IMPORT_CANCEL_CHECK.lock().unwrap()
        && f() {
            return Err("Cancelled".into());
        }
    Ok(())
}

fn report_import_progress(done: usize, total: usize) -> Result<(), String> {
    import_cancelled()?;
    if let Some(f) = *IMPORT_PROGRESS_NOTIFY.lock().unwrap() {
        f(done, total);
    }
    Ok(())
}

/// Every column [`row_to_product`] expects, in order.
/// Longest edge a menu item / category photo is stored at (it is only ever
/// shown as a small thumb; the original stays wherever the owner picked it).
pub const ITEM_PHOTO_EDGE: u32 = 768;

const PRODUCT_COLUMNS: &str = "id, name, price_paise, available, archived, image_key,
     COALESCE(category_id, ''), COALESCE(station_id, ''), COALESCE(tax_bps, 0),
     COALESCE(stock_qty, -1), COALESCE(modifiers_json, '[]'), COALESCE(branch_id, ''),
     COALESCE(tax_rate_id, ''), COALESCE(aliases_json, '[]'), COALESCE(unit_label, ''),
     COALESCE(group_name, ''), COALESCE(area_prices_json, '[]'), COALESCE(kind, 'dish'),
     COALESCE(schedule_json, '[]'), COALESCE(allergens, '')";

/// Every column [`row_to_sale`] expects, in order.
const SALE_COLUMNS: &str = "id, created_at, total_paise,
     COALESCE(lines_total_paise, total_paise),
     COALESCE(rounding_paise, 0),
     pay_method, status, table_id, customer_id,
     COALESCE(created_by_id, ''), COALESCE(created_by_name, ''),
     COALESCE(branch_id, ''), COALESCE(order_type, 'counter'), COALESCE(tax_paise, 0),
     COALESCE(tax_pricing, 'inclusive'), COALESCE(tax_label, 'Tax'), COALESCE(net_paise, 0),
     COALESCE(service_paise, 0), COALESCE(invoice_no, ''),
     COALESCE(money_lane, 'declared'),
     COALESCE(NULLIF(user_at, ''), created_at),
     COALESCE(NULLIF(device_at, ''), created_at),
     COALESCE(server_at, ''),
     COALESCE(extras_json, '[]')";

/// Put a reversed sale's tracked units back on the shelf and leave a movement
/// behind. Without this, undoing a mistaken charge would strand stock the shop
/// still has — and now that overselling is refused outright, that stock would
/// be unsellable. Untracked items (`stock_qty` = −1) are skipped.
fn restore_stock_for_sale(
    tx: &Connection,
    sale_id: &str,
    reason: &str,
    actor: &StaffMember,
    at: &str,
) -> Result<(), String> {
    let branch_id: String = tx
        .query_row(
            "SELECT COALESCE(branch_id, '') FROM sales WHERE id = ?1",
            params![sale_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    let sold: Vec<(String, i64)> = {
        let mut stmt = tx
            .prepare(
                "SELECT product_id, SUM(qty) FROM sale_lines
                 WHERE sale_id = ?1 GROUP BY product_id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![sale_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    // What the dishes used from the shelf goes back too.
    let returned: Vec<(String, i64)> = sold.iter().map(|(id, q)| (id.clone(), -q)).collect();
    let who = (actor.id.as_str(), actor.name.as_str());
    let mut moves =
        recipes::apply_recipe_usage(tx, &returned, "recipe_return", sale_id, &branch_id, who, at)?;
    for (product_id, qty) in sold {
        if qty <= 0 {
            continue;
        }
        let moved = tx
            .execute(
                "UPDATE products SET stock_qty = stock_qty + ?1
                 WHERE id = ?2 AND stock_qty >= 0",
                params![qty, product_id],
            )
            .map_err(|e| e.to_string())?;
        // 0 rows means the item is untracked or no longer in the catalogue —
        // there is no count to put anything back into.
        if moved == 0 {
            continue;
        }
        let mv = stock_sync::StockMove::here(
            &product_id,
            qty,
            reason,
            "",
            who,
            (sale_id, &branch_id, at),
        );
        stock_sync::write_stock_move(tx, &mv, "")?;
        moves.push(mv);
    }
    // The rows travel (`stock.move`): a device that pulls them puts the same
    // stock back. (The undo / void / refund itself does not reach the cloud.)
    stock_sync::send_stock_moves(tx, &moves)
}

/// Move tracked stock by the difference between what a sale used to hold and
/// what the amendment says it holds now, leaving an `amend` movement behind.
/// Untracked items (`stock_qty` = −1) keep no count, so they are skipped.
///
/// Returns an error — which rolls the whole amendment back — when a raised line
/// would take the shelf below zero. Amending is how a mis-rung bill gets fixed,
/// and a fix must not be able to invent stock.
fn apply_amend_stock(
    tx: &Connection,
    sale_id: &str,
    previous: &Sale,
    draft: &SaleDraft,
    actor: &StaffMember,
    at: &str,
) -> Result<(), String> {
    let mut deltas: Vec<(String, i64)> = Vec::new();
    let mut bump = |product_id: &str, qty: i64| {
        match deltas.iter_mut().find(|(id, _)| id == product_id) {
            Some((_, sum)) => *sum = sum.saturating_add(qty),
            None => deltas.push((product_id.to_string(), qty)),
        }
    };
    // Positive = goes back on the shelf, negative = leaves the shelf.
    for line in &previous.lines {
        bump(&line.product_id, line.qty);
    }
    for line in &draft.lines {
        bump(&line.product_id, -line.qty);
    }

    let branch_id = previous.branch_id.clone();
    // Recipes follow the portions: a removed dish's usage goes back.
    let portions: Vec<(String, i64)> = deltas.iter().map(|(id, d)| (id.clone(), -d)).collect();
    let who = (actor.id.as_str(), actor.name.as_str());
    let mut moves =
        recipes::apply_recipe_usage(tx, &portions, "recipe_amend", sale_id, &branch_id, who, at)?;
    for (product_id, delta) in deltas {
        if delta == 0 {
            continue;
        }
        let tracked: Option<(String, i64)> = tx
            .query_row(
                "SELECT name, stock_qty FROM products WHERE id = ?1",
                params![product_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((name, on_hand)) = tracked else {
            continue;
        };
        if on_hand < 0 {
            continue;
        }
        let after = on_hand.saturating_add(delta);
        if after < 0 {
            return Err(format!(
                "Not enough stock for {name}: {on_hand} on hand, amend needs {}",
                delta.saturating_abs()
            ));
        }
        tx.execute(
            "UPDATE products SET stock_qty = ?1 WHERE id = ?2",
            params![after, product_id],
        )
        .map_err(|e| e.to_string())?;
        let mv = stock_sync::StockMove::here(
            &product_id,
            delta,
            "amend",
            "",
            who,
            (sale_id, &branch_id, at),
        );
        stock_sync::write_stock_move(tx, &mv, "")?;
        moves.push(mv);
    }
    // The rows travel (`stock.move`): a device that pulls them moves the
    // same stock. (The amended bill itself does not reach the cloud.)
    stock_sync::send_stock_moves(tx, &moves)
}

/// Take the shop's next invoice number and advance the counter. Kept as a free
/// function so it can run on the sale's own transaction handle.
fn reserve_invoice_no(tx: &Connection, branch_code: &str) -> Result<String, String> {
    let seq: i64 = tx
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'next_invoice_seq'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?
        .unwrap_or(1)
        .max(1);
    tx.execute(
        "INSERT INTO meta(key, value) VALUES('next_invoice_seq', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![(seq + 1).to_string()],
    )
    .map_err(|e| e.to_string())?;
    let code = branch_code.trim().to_uppercase();
    let code = if code.is_empty() { "MAIN" } else { code.as_str() };
    Ok(format!("INV-{code}-{seq:06}"))
}


/// One CSV cell, quoted when it holds a comma, quote, or newline.
fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Paise → major units with 2 decimals, for spreadsheet amounts.
fn csv_money(paise: i64) -> String {
    let sign = if paise < 0 { "-" } else { "" };
    let a = paise.abs();
    format!("{sign}{}.{:02}", a / 100, a % 100)
}

/// Minimal CSV reader: quoted cells, `""` escapes, CRLF tolerant.
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut any = false;
    while let Some(c) = chars.next() {
        any = true;
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else {
            match c {
                '"' if cell.is_empty() => quoted = true,
                ',' => {
                    row.push(std::mem::take(&mut cell));
                }
                '\n' => {
                    row.push(std::mem::take(&mut cell));
                    rows.push(std::mem::take(&mut row));
                }
                '\r' => {}
                _ => cell.push(c),
            }
        }
    }
    if any && (!cell.is_empty() || !row.is_empty()) {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

fn row_to_sale(row: &rusqlite::Row<'_>) -> rusqlite::Result<Sale> {
    Ok(Sale {
        id: row.get(0)?,
        created_at: row.get(1)?,
        total_paise: row.get(2)?,
        lines_total_paise: row.get(3)?,
        rounding_paise: row.get(4)?,
        pay_method: row.get(5)?,
        status: row.get(6)?,
        table_id: row.get(7)?,
        customer_id: row.get(8)?,
        created_by_id: row.get(9)?,
        created_by_name: row.get(10)?,
        branch_id: row.get(11)?,
        order_type: row.get(12)?,
        tax_paise: row.get(13)?,
        tax_pricing: row.get(14)?,
        tax_label: row.get(15)?,
        net_paise: row.get(16)?,
        service_paise: row.get(17)?,
        invoice_no: row.get(18)?,
        money_lane: row.get(19)?,
        user_at: row.get(20)?,
        device_at: row.get(21)?,
        server_at: row.get(22)?,
        extras_json: row.get(23)?,
        lines: Vec::new(),
    })
}

/// KOT/receipt label for one line: `2×Tea (less sugar)`.
fn kot_line_label(line: &SaleLine) -> String {
    if line.note.is_empty() {
        format!("{}×{}", line.qty, line.name)
    } else {
        format!("{}×{} ({})", line.qty, line.name, line.note)
    }
}

fn row_to_attachment(row: &rusqlite::Row<'_>) -> rusqlite::Result<EntryAttachment> {
    Ok(EntryAttachment {
        id: row.get(0)?,
        entity_kind: row.get(1)?,
        entity_id: row.get(2)?,
        created_at: row.get(3)?,
        user_at: row.get(4)?,
        device_at: row.get(5)?,
        kind: row.get(6)?,
        label: row.get(7)?,
        body: row.get(8)?,
        stored_name: row.get(9)?,
        mime: row.get(10)?,
        bytes: row.get(11)?,
        actor_id: row.get(12)?,
        actor_name: row.get(13)?,
    })
}

fn row_to_product(row: &rusqlite::Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        name: row.get(1)?,
        price: Money(row.get(2)?),
        available: row.get::<_, i64>(3)? != 0,
        archived: row.get::<_, i64>(4)? != 0,
        image_key: row.get(5)?,
        category_id: row.get(6)?,
        station_id: row.get(7)?,
        tax_bps: row.get(8)?,
        stock_qty: row.get(9)?,
        modifiers_json: row.get(10)?,
        branch_id: row.get(11)?,
        tax_rate_id: row.get(12)?,
        aliases_json: row.get(13)?,
        unit_label: row.get(14)?,
        group_name: row.get(15)?,
        area_prices_json: row.get(16)?,
        kind: row.get(17)?,
        schedule_json: row.get(18)?,
        allergens: row.get(19).unwrap_or_default(),
    })
}

pub fn data_dir() -> Result<PathBuf, String> {
    if let Ok(override_dir) = std::env::var("KUMKAJ_DATA_DIR") {
        return Ok(PathBuf::from(override_dir));
    }
    if let Some(base) = dirs::data_dir() {
        return Ok(base.join(APP_ID));
    }
    // Android: `dirs` needs $HOME, which Makepad apps usually lack. Prefer
    // `Cx::get_data_dir()` (Activity.getFilesDir) via `Store::open_in_data_dir`.
    // This package-id fallback keeps early boot working before Cx exists.
    #[cfg(target_os = "android")]
    {
        return Ok(PathBuf::from(format!("/data/user/0/{APP_ID}/files")));
    }
    #[cfg(not(target_os = "android"))]
    {
        Err("Storage not ready".to_string())
    }
}

/// Hard floor for desktop window width/height (css px) on every desktop OS.
/// Matches the app_shell layout floor (`Fill{min: 360.}`); Android ignores window sizing.
pub const MIN_DESKTOP_WINDOW_CSS: f64 = 360.0;

/// Below this width the shell uses phone chrome (bottom tabs). Saved geoms narrower
/// than this are ignored on restore so a squeezed session cannot lock desktop
/// into a permanent phone frame.
pub const TABLET_SHELL_BREAKPOINT_CSS: f64 = 720.0;

/// First-launch / invalid-restore desktop default (not a phone frame).
pub const DEFAULT_DESKTOP_WINDOW_W: f64 = 1024.0;
pub const DEFAULT_DESKTOP_WINDOW_H: f64 = 768.0;

/// Last desktop window size/position (`window_geom.json` under [`data_dir`]).
/// Mobile ignores this — the OS owns the surface.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct WindowGeomPrefs {
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
}

fn window_geom_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("window_geom.json"))
}

pub fn load_window_geom() -> Option<WindowGeomPrefs> {
    let path = window_geom_path().ok()?;
    let raw = fs::read_to_string(path).ok()?;
    let prefs: WindowGeomPrefs = serde_json::from_str(&raw).ok()?;
    if !prefs.width.is_finite()
        || !prefs.height.is_finite()
        || prefs.width < TABLET_SHELL_BREAKPOINT_CSS
        || prefs.height < MIN_DESKTOP_WINDOW_CSS
        || !prefs.x.is_finite()
        || !prefs.y.is_finite()
    {
        return None;
    }
    Some(fit_window_geom_below_panel(prefs))
}

/// Pixels kept clear at the top so a restored window sits under the desktop
/// panel (GNOME top bar, KDE panel) instead of covering it.
const DESKTOP_PANEL_CLEARANCE_PX: f64 = 64.0;

/// Connected monitor heights in pixels (`2560x1080` → 1080). Empty when the
/// desktop does not publish modes (tests, some remote sessions).
fn connected_monitor_heights() -> Vec<f64> {
    let mut heights = Vec::new();
    let Ok(root) = std::fs::read_dir("/sys/class/drm") else {
        return heights;
    };
    for entry in root.flatten() {
        let path = entry.path();
        let status = std::fs::read_to_string(path.join("status")).unwrap_or_default();
        if !status.to_ascii_lowercase().contains("connected")
            || status.to_ascii_lowercase().contains("disconnected")
        {
            continue;
        }
        let modes = std::fs::read_to_string(path.join("modes")).unwrap_or_default();
        let Some(mode) = modes.lines().next() else {
            continue;
        };
        let Some(h) = mode.split('x').nth(1).and_then(|s| s.parse::<f64>().ok()) else {
            continue;
        };
        if h >= 480.0 && !heights.iter().any(|seen: &f64| (*seen - h).abs() < 1.0) {
            heights.push(h);
        }
    }
    heights
}

/// A height that matches a connected monitor fills that screen and covers
/// the top bar. Wayland reports position as 0,0, so this is the signal —
/// not the saved `y`.
pub fn window_height_covers_panel(height: f64) -> bool {
    if !height.is_finite() {
        return false;
    }
    connected_monitor_heights()
        .iter()
        .any(|monitor_h| height >= *monitor_h - 8.0)
}

/// Keep width (and a normal height). A full-monitor height becomes
/// `monitor − panel` so the window manager can place it in the work area,
/// under the top bar, the way other desktop apps do.
pub fn fit_window_geom_below_panel(mut prefs: WindowGeomPrefs) -> WindowGeomPrefs {
    let Some(&monitor_h) = connected_monitor_heights()
        .iter()
        .filter(|h| prefs.height >= **h - 8.0)
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    else {
        return prefs;
    };
    prefs.height = (monitor_h - DESKTOP_PANEL_CLEARANCE_PX).max(MIN_DESKTOP_WINDOW_CSS);
    prefs
}

pub fn save_window_geom(prefs: WindowGeomPrefs) {
    if !prefs.width.is_finite()
        || !prefs.height.is_finite()
        || prefs.width < MIN_DESKTOP_WINDOW_CSS
        || prefs.height < MIN_DESKTOP_WINDOW_CSS
        || !prefs.x.is_finite()
        || !prefs.y.is_finite()
    {
        return;
    }
    // A full-monitor height (this machine: 1080 on 2560×1080) covers the
    // top bar and must not replace the last real floating size.
    if window_height_covers_panel(prefs.height) {
        return;
    }
    let Ok(path) = window_geom_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(&prefs) {
        let _ = fs::write(path, raw);
    }
}

/// A file is this app's books, whole: SQLite, passes its own check, and
/// holds the books' tables. Checked before a restore replaces anything.
pub fn check_backup_file(path: &Path) -> Result<(), String> {
    let not_books = || format!("{} is not a backup of these books", path.display());
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| not_books())?;
    let check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|_| not_books())?;
    if check != "ok" {
        return Err(format!("{} is damaged ({check}) — pick another backup", path.display()));
    }
    for table in ["meta", "sales", "products", "staff"] {
        let found: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |r| r.get(0),
            )
            .map_err(|_| not_books())?;
        if found == 0 {
            return Err(not_books());
        }
    }
    // Another Kumkaj app's books have the same tables but are not a
    // restaurant's: never restore them over these.
    let meta = |key: &str| -> String {
        conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
            .unwrap_or_default()
    };
    let (app, template) = (meta("app"), meta("entity_template"));
    if (!app.is_empty() && app != APP_MARK) || (!template.is_empty() && !template.starts_with("khaynjo")) {
        return Err(format!("{} is another app's backup, not these books", path.display()));
    }
    let ver_raw = meta("schema_version");
    if !ver_raw.is_empty()
        && let Ok(n) = ver_raw.trim().parse::<i64>()
            && n > SCHEMA_VERSION {
                return Err(format!(
                    "{} was made by a newer Khaynjo (schema {n}); this build opens up to schema {SCHEMA_VERSION}",
                    path.display()
                ));
            }
    Ok(())
}

/// Stamped on these books (`meta.app`) so a restore can tell them from
/// another Kumkaj app's books.
const APP_MARK: &str = "khaynjo";

/// What the owner must know about keeping the books safe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupHealth {
    /// When the last automatic backup was made (RFC 3339), if ever.
    pub last_at: Option<String>,
    /// Whole days since then.
    pub days_since: Option<i64>,
    /// Why the last automatic backup failed ("" = it did not).
    pub error: String,
    /// Why the copy to the second folder failed ("" = it did not).
    pub copy_error: String,
    /// Free space where the books live, in MB (None: the system won't say).
    pub free_mb: Option<u64>,
    /// No copy has left this device for this many days (see
    /// `Store::backup_copy_overdue_days`).
    pub copy_overdue_days: Option<i64>,
    /// Too little room left for the next backups and bills.
    pub low_space: bool,
}

/// Below this much free space (or three times the books' size, if more)
/// the owner is warned before backups start failing.
pub const LOW_SPACE_MB: u64 = 500;

/// Free space on the disk holding `path`, in bytes (None where the system
/// will not say).
pub fn free_space_bytes(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let c_path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: a valid NUL-terminated path and a zeroed out-struct.
        let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
            return None;
        }
        // Both fields are 32-bit on 32-bit Android (armv7, x86): widen
        // first, or the build fails there and a big disk overflows.
        #[allow(clippy::useless_conversion)]
        let (avail, frsize) = (u64::from(stat.f_bavail), u64::from(stat.f_frsize));
        Some(avail.saturating_mul(frsize))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0u64;
        // SAFETY: a valid NUL-terminated wide path; the totals are optional.
        let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        None
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, free_to_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
}

/// Daily automatic backups kept (two weeks).
pub const AUTO_BACKUP_KEEP: usize = 14;

/// A week with every backup on one device is said to the owner.
pub const COPY_DUE_DAYS: i64 = 7;

/// A kitchen ticket untouched this long is no longer cooking: it leaves the
/// Kitchen screen, the floor colours and the devices' sync. Longer than any
/// service (lunch to late dinner), so nothing still on the pass disappears.
pub const KOT_OPEN_HOURS: i64 = 12;

/// Keep only the newest `keep` automatic backups in `dir` (names sort by time).
fn prune_auto_backups(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut autos: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            name.starts_with("auto-") && name.ends_with(".sqlite3")
        })
        .collect();
    autos.sort();
    let extra = autos.len().saturating_sub(keep);
    for old in autos.into_iter().take(extra) {
        let _ = fs::remove_file(old);
    }
}

/// File name for a backup the owner asks for ("Back up now"). It is written
/// into the shop's own [`Store::auto_backup_dir`], not a folder shared by
/// every shop on the install.
pub fn manual_backup_file_name() -> String {
    format!("kumkaj-backup-{}.sqlite3", Local::now().format("%Y%m%d-%H%M%S"))
}

/// How long a phone sign-in lasts (a long shift plus a margin).
pub const LAN_SESSION_HOURS: i64 = 16;

/// A paired device's "last seen" is noted at most this often.
pub const LAN_SEEN_EVERY_SECS: i64 = 30;

/// A phone paired to this Server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanDevice {
    pub id: String,
    pub name: String,
    pub paired_at: String,
    pub last_seen_at: String,
}

impl LanDevice {
    fn from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self { id: r.get(0)?, name: r.get(1)?, paired_at: r.get(2)?, last_seen_at: r.get(3)? })
    }
}

/// A phone's write waiting for the Server. `id` is also the request id the
/// Server answers by, so sending it twice does it once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanQueued {
    pub id: String,
    pub path: String,
    pub body: String,
    /// What the person did, in their words ("KOT for T3").
    pub label: String,
    pub table_id: String,
    pub staff_id: String,
    pub attempts: i64,
    pub last_error: String,
}

/// A waiting write the Server turned down, kept until someone has seen it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanRefused {
    pub id: String,
    /// What the person did ("KOT for T3").
    pub label: String,
    /// The Server's words.
    pub error: String,
    pub created_at: String,
    pub refused_at: String,
}

fn random_token() -> Result<String, String> {
    let mut bytes = [0u8; 24];
    getrandom_salt(&mut bytes)?;
    Ok(hex::encode(bytes))
}

fn lan_token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(format!("kumkaj-lan|{}", token.trim()).as_bytes()))
}

pub fn hash_pin(pin: &str) -> Result<String, String> {
    // Local device PIN — must stay instant on the UI thread (Argon2 freezes the app).
    let mut salt = [0u8; 16];
    getrandom_salt(&mut salt)?;
    let salt_hex = hex::encode(salt);
    let digest = Sha256::digest(format!("kumkaj-pin|{salt_hex}|{pin}").as_bytes());
    Ok(format!("sha256:{salt_hex}:{}", hex::encode(digest)))
}

pub fn verify_pin(pin: &str, hash: &str) -> Result<bool, String> {
    let Some(rest) = hash.strip_prefix("sha256:") else {
        // Legacy Argon2 (or unknown) — reject without running a multi-second hash.
        // Schema v8 resets all PINs to sha256; unlock with 0000 after update.
        return Ok(false);
    };
    let mut parts = rest.splitn(2, ':');
    let (Some(salt_hex), Some(expected)) = (parts.next(), parts.next()) else {
        return Err("Corrupt PIN hash".into());
    };
    let digest = Sha256::digest(format!("kumkaj-pin|{salt_hex}|{pin}").as_bytes());
    Ok(hex::encode(digest) == expected)
}

fn getrandom_salt(out: &mut [u8]) -> Result<(), String> {
    use rand::RngCore;
    rand::rngs::OsRng.fill_bytes(out);
    Ok(())
}

#[cfg(test)]
impl Store {
    /// A busy restaurant's books for the performance tests: `days` of
    /// trading at `bills_per_day` (three lines each; every tenth bill split
    /// cash + UPI, every twentieth on a customer's khata and settled later),
    /// a KOT and an audit row per bill, `customers` parties. Raw inserts in
    /// one transaction — seconds, not the minutes real bills would take.
    pub(crate) fn seed_busy_books_for_test(&self, days: i64, bills_per_day: i64, customers: usize) {
        let branch = self.active_branch_id().unwrap();
        let start = Local::now() - chrono::Duration::days(days - 1);
        let tx = self.conn.unchecked_transaction().unwrap();
        {
            let mut product = tx.prepare("INSERT INTO products(id, name, price_paise) VALUES(?1, ?2, ?3)").unwrap();
            let products: Vec<(String, String, i64)> = (0..300)
                .map(|i| (new_id(), format!("Dish {i}"), 5_000 + i * 10))
                .collect();
            for (id, name, price) in &products {
                product.execute(params![id, name, price]).unwrap();
            }
            let tables: Vec<String> = (0..30).map(|_| new_id()).collect();
            for (i, id) in tables.iter().enumerate() {
                tx.execute(
                    "INSERT INTO tables_dining(id, name, status, branch_id, area) VALUES(?1, ?2, 'available', ?3, 'Dine In')",
                    params![id, format!("S{i}"), branch],
                )
                .unwrap();
            }
            let parties: Vec<String> = (0..customers).map(|_| new_id()).collect();
            for (i, id) in parties.iter().enumerate() {
                tx.execute(
                    "INSERT INTO customers(id, name, phone, created_at, branch_id, kind_label)
                     VALUES(?1, ?2, ?3, ?4, ?5, 'Customer')",
                    params![id, format!("Guest {i}"), format!("98{i:08}"), start.to_rfc3339(), branch],
                )
                .unwrap();
            }
            let mut sale = tx
                .prepare(
                    "INSERT INTO sales(id, created_at, total_paise, pay_method, status, table_id,
                                       lines_total_paise, customer_id, created_by_name, branch_id,
                                       order_type, invoice_no, user_at, device_at)
                     VALUES(?1, ?2, ?3, ?4, 'completed', ?5, ?3, ?6, 'Owner', ?7, 'dine_in', ?8, ?2, ?2)",
                )
                .unwrap();
            let mut line = tx
                .prepare(
                    "INSERT INTO sale_lines(sale_id, product_id, name, unit_price_paise, qty, line_total_paise, qty_milli)
                     VALUES(?1, ?2, ?3, ?4, 1, ?4, 1000)",
                )
                .unwrap();
            let mut pay = tx
                .prepare("INSERT INTO sale_payments(id, sale_id, pay_method, amount_paise) VALUES(?1, ?2, ?3, ?4)")
                .unwrap();
            let mut kot = tx
                .prepare(
                    "INSERT INTO kot_tickets(id, sale_id, created_at, status, summary, branch_id, table_id, total_paise)
                     VALUES(?1, ?2, ?3, 'completed', '3 dishes', ?4, ?5, ?6)",
                )
                .unwrap();
            let mut audit = tx
                .prepare(
                    "INSERT INTO audit_events(id, created_at, actor_id, actor_name, action, detail)
                     VALUES(?1, ?2, '', 'Owner', 'sale.finalize', ?3)",
                )
                .unwrap();
            let mut ledger = tx
                .prepare(
                    "INSERT INTO credit_ledger(id, customer_id, created_at, kind, amount_paise, sale_id,
                                               pay_method, actor_id, actor_name, user_at, device_at)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, '', 'Owner', ?3, ?3)",
                )
                .unwrap();
            let mut n: i64 = 0;
            for day in 0..days {
                for b in 0..bills_per_day {
                    n += 1;
                    let at = (start
                        + chrono::Duration::days(day)
                        + chrono::Duration::minutes(-12 * 60 + b * 600 / bills_per_day.max(1)))
                    .to_rfc3339();
                    let sale_id = new_id();
                    let picks = [(n * 7) % 300, (n * 13) % 300, (n * 31) % 300];
                    let total: i64 = picks.iter().map(|&i| products[i as usize].2).sum();
                    let table = &tables[(n % 30) as usize];
                    let (method, customer) = if n % 20 == 0 {
                        ("credit", Some(parties[(n as usize / 20) % parties.len()].clone()))
                    } else if n % 10 == 0 {
                        ("split", None)
                    } else {
                        (["cash", "upi", "card"][(n % 3) as usize], None)
                    };
                    sale.execute(params![sale_id, at, total, method, table, customer, branch, format!("INV-MAIN-{n:06}")])
                        .unwrap();
                    for &i in &picks {
                        let (pid, name, price) = &products[i as usize];
                        line.execute(params![sale_id, pid, name, price]).unwrap();
                    }
                    if method == "split" {
                        pay.execute(params![new_id(), sale_id, "cash", total / 2]).unwrap();
                        pay.execute(params![new_id(), sale_id, "upi", total - total / 2]).unwrap();
                    }
                    if let Some(party) = &customer {
                        ledger
                            .execute(params![new_id(), party, at, "sale", total, sale_id, Option::<String>::None])
                            .unwrap();
                        ledger
                            .execute(params![new_id(), party, at, "settle", -total, Option::<String>::None, "cash"])
                            .unwrap();
                    }
                    kot.execute(params![new_id(), sale_id, at, branch, table, total]).unwrap();
                    audit.execute(params![new_id(), at, sale_id]).unwrap();
                }
            }
        }
        tx.commit().unwrap();
    }

    /// How SQLite will run `sql` (EXPLAIN QUERY PLAN, one detail per line).
    pub(crate) fn query_plan_for_test(&self, sql: &str) -> String {
        let mut stmt = self.conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(3)).unwrap();
        rows.map(|r| r.unwrap()).collect::<Vec<_>>().join("\n")
    }
}

/// An order type's name on the bill, in `lang`.
pub(crate) fn order_type_word(lang: &str, kind: crate::domain::OrderType) -> String {
    use crate::domain::OrderType;
    let key = match kind {
        OrderType::Counter => "bw_counter",
        OrderType::DineIn => "bw_dine_in",
        OrderType::Takeaway => "bw_takeaway",
        OrderType::Delivery => "bw_delivery",
    };
    crate::locale::bill_word(lang, key, &[])
}

/// How a bill was paid, in `lang`. The country's own names (its digital
/// payment, its credit word) stay as the country pack has them.
pub fn pay_word(lang: &str, pay: PayMethod, fiscal: &FiscalSettings) -> String {
    let shown = pay.label_for(fiscal);
    let key = match pay {
        PayMethod::Cash => "bw_pay_cash",
        PayMethod::Card => "bw_pay_card",
        PayMethod::Bank => "bw_pay_bank",
        PayMethod::Credit if shown == "Credit" => "bw_pay_credit",
        PayMethod::Split => {
            return crate::locale::bill_word(lang, "bw_pay_split", &[("digital", fiscal.digital_pay_label())]);
        }
        _ => return shown,
    };
    if shown != pay.label() {
        return shown;
    }
    crate::locale::bill_word(lang, key, &[])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        AttachmentEntity, Cart, ModifierOption, MoneyLane, MoneyMoveKind, OrderType, PayMethod,
        Product, StaffRole, VenueMode,
    };
    use crate::fiscal::TaxPricing;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tiny_png_bytes() -> Vec<u8> {
        vec![
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0x60, 0x60, 0x60, 0x00, 0x00, 0x00, 0x04, 0x00, 0x01, 0xf6, 0x17, 0x38,
            0x55, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ]
    }

    /// Ten tablets and the counter writing at once on a disk slow to flush
    /// (each unit of work holds the books ~80 ms): every write gets in, in
    /// turn — none is told "database is locked" after the busy wait, though
    /// all of them together take longer than that wait.
    #[test]
    fn slow_writers_on_many_connections_all_get_their_turn() {
        let home = crate::test_dirs::run_root().join(format!("kumkaj-turns-{}", new_id()));
        fs::create_dir_all(&home).unwrap();
        let path = home.join("books.sqlite3");
        drop(Store::open_path(&path).unwrap());
        const WRITERS: usize = 11;
        const EACH: usize = 6;
        let failures = std::thread::scope(|s| {
            let handles: Vec<_> = (0..WRITERS)
                .map(|w| {
                    let path = &path;
                    s.spawn(move || {
                        let store = Store::open_path(path).unwrap();
                        let mut failed = Vec::new();
                        for i in 0..EACH {
                            let done = store.in_transaction(|| {
                                store
                                    .conn
                                    .execute(
                                        "INSERT INTO meta(key, value) VALUES(?1, 'x')",
                                        params![format!("turn-{w}-{i}")],
                                    )
                                    .map_err(|e| e.to_string())?;
                                std::thread::sleep(std::time::Duration::from_millis(80));
                                Ok(())
                            });
                            if let Err(e) = done {
                                failed.push(format!("writer {w} unit {i}: {e}"));
                            }
                        }
                        failed
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap()).collect::<Vec<_>>()
        });
        assert!(failures.is_empty(), "{failures:?}");
        let store = Store::open_path(&path).unwrap();
        let written: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM meta WHERE key LIKE 'turn-%'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(written as usize, WRITERS * EACH);
        drop(store);
        let _ = fs::remove_dir_all(home);
    }

    /// Every backup on the one device that holds the books is lost with
    /// it: after a week with no copy off the device, the owner is told —
    #[test]
    fn report_today_lens_titles_differ_by_mode() {
        let home = crate::test_dirs::run_root().join(format!("kumkaj-report-lens-{}", new_id()));
        fs::create_dir_all(&home).unwrap();
        let store = Store::open_path(&home.join("books.sqlite3")).unwrap();
        let by_close = store
            .books_report_today_for_mode(crate::business_day::BusinessDayMode::UntilDayClose)
            .unwrap();
        let by_mid = store
            .books_report_today_for_mode(crate::business_day::BusinessDayMode::CalendarMidnight)
            .unwrap();
        assert!(by_close.contains("by Day close"), "{by_close}");
        assert!(by_mid.contains("by midnight"), "{by_mid}");
        let _ = fs::remove_dir_all(home);
    }

    /// until a copy leaves (the second folder, or "Save a backup copy").
    #[test]
    fn a_week_without_a_copy_off_the_device_is_said() {
        let home = crate::test_dirs::run_root().join(format!("kumkaj-copy-due-{}", new_id()));
        fs::create_dir_all(&home).unwrap();
        let store = Store::open_path(&home.join("books.sqlite3")).unwrap();
        assert_eq!(store.backup_copy_overdue_days().unwrap(), None, "no backups yet");
        let made = store.auto_backup_if_due().unwrap().unwrap();
        assert_eq!(store.backup_copy_overdue_days().unwrap(), None, "a new shop is not nagged");
        let ten_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(10 * 86_400);
        fs::File::options().write(true).open(&made).unwrap().set_modified(ten_days_ago).unwrap();
        assert!(store.backup_copy_overdue_days().unwrap().is_some_and(|d| d >= 9));
        assert!(store.backup_health().unwrap().copy_overdue_days.is_some());
        store.note_backup_copy_saved().unwrap();
        assert_eq!(store.backup_copy_overdue_days().unwrap(), None);
        let _ = fs::remove_dir_all(home);
    }

    /// One automatic backup a day, two weeks kept, and a copy in the
    /// owner's second folder — a failed copy is said, never silent.
    #[test]
    fn automatic_backups_run_daily_keep_two_weeks_and_copy_to_a_second_place() {
        // Its own folder: the backups land beside the books.
        let home = crate::test_dirs::run_root().join(format!("kumkaj-books-{}", new_id()));
        fs::create_dir_all(&home).unwrap();
        let store = Store::open_path(&home.join("books.sqlite3")).unwrap();
        let dir = store.auto_backup_dir();
        assert!(dir.starts_with(&home));
        let made = store.auto_backup_if_due().unwrap().expect("first backup");
        assert!(made.exists());
        assert!(store.last_backup_at().unwrap().is_some());
        assert!(store.auto_backup_if_due().unwrap().is_none(), "not twice in a day");
        // Older backups beyond two weeks go.
        for day in 1..=20 {
            fs::write(dir.join(format!("auto-202501{day:02}-000000000.sqlite3")), b"old").unwrap();
        }
        let second = crate::test_dirs::run_root().join(format!("kumkaj-second-{}", new_id()));
        store.set_backup_copy_dir(Some(&second)).unwrap();
        store.meta_set("last_backup_at", "2020-01-01T00:00:00+00:00").unwrap();
        let made = store.auto_backup_if_due().unwrap().unwrap();
        let kept = fs::read_dir(&dir).unwrap().count();
        assert_eq!(kept, AUTO_BACKUP_KEEP);
        assert!(made.exists(), "the newest is kept");
        assert!(second.join(made.file_name().unwrap()).exists(), "copied to the second place");
        assert_eq!(store.backup_copy_error().unwrap(), "");
        // The second place is gone (USB pulled): said, and the backup still made.
        let gone = crate::test_dirs::run_root().join(format!("kumkaj-file-{}", new_id()));
        fs::write(&gone, b"not a folder").unwrap();
        store.set_backup_copy_dir(Some(&gone.join("sub"))).unwrap();
        store.meta_set("last_backup_at", "2020-01-01T00:00:00+00:00").unwrap();
        assert!(store.auto_backup_if_due().unwrap().is_some());
        assert!(store.backup_copy_error().unwrap().contains("Could not copy"));
        let _ = fs::remove_dir_all(&home);
        let _ = fs::remove_dir_all(&second);
        let _ = fs::remove_file(gone);
    }

    /// A wrong file is refused before it can replace the books.
    #[test]
    fn restore_refuses_a_file_that_is_not_these_books() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.upsert_product(&test_product("Tea", 20)).unwrap();
        drop(store);
        let junk = crate::test_dirs::run_root().join(format!("kumkaj-junk-{}.sqlite3", new_id()));
        fs::write(&junk, b"not a database at all").unwrap();
        let refused = Store::restore_from_to_path(&junk, &path).err().unwrap_or_default();
        assert!(refused.contains("not a backup"), "{refused}");
        let other = crate::test_dirs::run_root().join(format!("kumkaj-other-{}.sqlite3", new_id()));
        Connection::open(&other).unwrap().execute_batch("CREATE TABLE notes(x TEXT);").unwrap();
        assert!(Store::restore_from_to_path(&other, &path).is_err());
        // The books are untouched.
        let store = Store::open_path(&path).unwrap();
        assert!(store.list_products(false).unwrap().iter().any(|p| p.name == "Tea"));
        let _ = fs::remove_file(junk);
        let _ = fs::remove_file(other);
        let _ = fs::remove_file(path);
    }

    /// Another Kumkaj app's books have the same tables; restoring them over
    /// a restaurant's would swap one business for another. Refused, and the
    /// books stay as they were.
    #[test]
    fn restore_refuses_another_apps_backup() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.upsert_product(&test_product("Tea", 20)).unwrap();
        let other = crate::test_dirs::run_root().join(format!("kumkaj-other-app-{}.sqlite3", new_id()));
        store.backup_to(&other).unwrap();
        drop(store);
        Connection::open(&other)
            .unwrap()
            .execute_batch("UPDATE meta SET value = 'courier' WHERE key = 'app';")
            .unwrap();
        let refused = Store::restore_from_to_path(&other, &path).err().unwrap_or_default();
        assert!(refused.contains("another app"), "{refused}");
        // An older backup without the stamp is still ours if its template is.
        Connection::open(&other)
            .unwrap()
            .execute_batch("DELETE FROM meta WHERE key = 'app';")
            .unwrap();
        assert!(check_backup_file(&other).is_ok());
        let store = Store::open_path(&path).unwrap();
        assert!(store.list_products(false).unwrap().iter().any(|p| p.name == "Tea"));
        let _ = fs::remove_file(other);
        let _ = fs::remove_file(path);
    }

    /// A backup that cannot be written (full disk, a file where the folder
    /// should be) leaves no file that looks like a backup, and the owner is
    /// told until a backup works again.
    #[test]
    fn a_failing_backup_is_reported_until_one_works() {
        let dir = crate::test_dirs::run_root().join(format!("kumkaj-backup-health-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let store = Store::open_path(&dir.join("khaynjo.sqlite3")).unwrap();
        // Where the backups folder should be, there is a file.
        fs::write(dir.join("backups"), b"not a folder").unwrap();
        assert!(store.auto_backup_if_due().is_err());
        let health = store.backup_health().unwrap();
        assert!(!health.error.is_empty(), "the failure is kept for the owner");
        assert_eq!(health.last_at, None);
        assert!(health.free_mb.is_some(), "free space is known on this system");
        fs::remove_file(dir.join("backups")).unwrap();
        let made = store.auto_backup_if_due().unwrap().expect("a backup is due");
        check_backup_file(&made).unwrap();
        let health = store.backup_health().unwrap();
        assert!(health.error.is_empty(), "a working backup clears the warning");
        assert_eq!(health.days_since, Some(0));
        let _ = fs::remove_dir_all(dir);
    }

    /// The lookups every device sync and every busy screen makes find their
    /// rows through an index; none reads every bill, line or ledger row the
    /// shop ever made (that is what made a year-old shop's sync take
    /// seconds). Deterministic: it reads SQLite's plan, not a stopwatch.
    #[test]
    fn hot_lookups_use_an_index_never_a_scan_of_every_row() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let day = "'2026-10-25'";
        for (what, sql) in [
            ("a bill's lines", "SELECT name FROM sale_lines WHERE sale_id = 'x'".to_string()),
            ("a bill's tenders", "SELECT amount_paise FROM sale_payments WHERE sale_id = 'x'".into()),
            ("a customer's balance", "SELECT SUM(amount_paise) FROM credit_ledger WHERE customer_id = 'x'".into()),
            ("recent bills", "SELECT id FROM sales ORDER BY created_at DESC LIMIT 40".into()),
            ("recent khata entries", "SELECT id FROM credit_ledger ORDER BY created_at DESC LIMIT 2000".into()),
            ("today's bills (LIKE)", "SELECT id FROM sales WHERE status = 'completed' AND created_at LIKE '2026-10-25%'".into()),
            ("today's report (range)", format!("SELECT id FROM sales WHERE created_at >= {day} AND created_at < {day} || 'Z'")),
            ("today's money moves", "SELECT kind FROM money_movements WHERE created_at LIKE '2026-10-25%'".into()),
            ("today's expenses", "SELECT amount_paise FROM expenses WHERE created_at LIKE '2026-10-25%'".into()),
            ("today's settlements", "SELECT amount_paise FROM credit_ledger WHERE kind = 'settle' AND created_at LIKE '2026-10-25%'".into()),
            (
                "a table's running total",
                "SELECT SUM(total_paise) FROM kot_tickets WHERE table_id = 'x' AND status != 'cancelled' AND created_at >= '2026'".into(),
            ),
            (
                "open kitchen tickets",
                "SELECT k.id FROM kot_tickets k WHERE k.status NOT IN ('completed', 'cancelled') ORDER BY k.created_at ASC".into(),
            ),
            ("latest audit", "SELECT id FROM audit_events ORDER BY created_at DESC LIMIT 5".into()),
            (
                "today's cancellations",
                format!("SELECT id FROM running_lines WHERE cancelled = 1 AND created_at >= {day} AND created_at < {day} || 'Z'"),
            ),
        ] {
            let plan = store.query_plan_for_test(&sql);
            let scans_all = plan.lines().any(|l| l.starts_with("SCAN") && !l.contains("USING"));
            assert!(!scans_all, "{what} reads every row:\n{plan}");
        }
        let _ = fs::remove_file(path);
    }

    /// The LAN server and the counter write the same file from separate
    /// connections: a write that meets another waits, it does not fail
    /// with "database is locked".
    #[test]
    fn a_second_writer_waits_instead_of_failing_locked() {
        let path = temp_db();
        let a = Store::open_path(&path).unwrap();
        let tx = a.conn.unchecked_transaction().unwrap();
        tx.execute("INSERT INTO meta(key, value) VALUES ('lock_probe_a', '1')", []).unwrap();
        let p2 = path.clone();
        let other = std::thread::spawn(move || {
            let b = Store::open_path(&p2).unwrap();
            let tx = b.conn.unchecked_transaction()?;
            tx.execute("INSERT INTO meta(key, value) VALUES ('lock_probe_b', '1')", [])?;
            tx.commit()
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        tx.commit().unwrap();
        other.join().unwrap().unwrap();
        assert_eq!(a.meta_get("lock_probe_b").unwrap().as_deref(), Some("1"));
        let _ = std::fs::remove_file(path);
    }

    /// A floor of the shop's own: T1..T24 and Parcel P1..P24 go — not the
    /// table guests sit at — and stay gone when the app starts again.
    #[test]
    fn removed_tables_stay_removed() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let t3 = store.list_tables().unwrap().into_iter().find(|t| t.name == "T3").unwrap();
        store.seat_table(&t3.id, &owner).unwrap();
        let mut names: Vec<String> = (1..=24).map(|n| format!("t{n}")).collect();
        names.extend((1..=24).map(|n| format!("p{n}")));
        assert_eq!(store.remove_tables_named(&names).unwrap(), (47, vec!["T3".to_string()]));
        store.free_table(&t3.id).unwrap();
        assert_eq!(store.remove_tables_named(&["T3".into()]).unwrap().0, 1);
        drop(store);
        // As a new process would: nothing remembered as migrated.
        migrated_paths().lock().unwrap().remove(&path);
        let store = Store::open_path(&path).unwrap();
        assert!(
            store.list_tables().unwrap().is_empty(),
            "no T1..T24 / P1..P24 again"
        );
        let _ = std::fs::remove_file(path);
    }

    /// A table with an open order cannot be deleted from under it.
    #[test]
    fn a_table_with_an_open_order_is_not_deleted() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let tea = test_product("Tea", 10);
        store.upsert_product(&tea).unwrap();
        let t1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "T1").unwrap();
        store.bump_pending_product(&t1.id, &tea, 1000, "", &owner).unwrap();
        assert!(store.delete_table(&t1.id).unwrap_err().contains("open order"));
        assert!(store.running_order(&t1.id).unwrap().is_some());
        let _ = std::fs::remove_file(path);
    }

    /// The books are migrated once per file, then opened without the write
    /// lock: a device's read never waits behind someone's write to open.
    #[test]
    fn opening_migrated_books_takes_no_write_lock() {
        let path = temp_db();
        let first = Store::open_path(&path).unwrap();
        let held = first.begin().unwrap();
        let started = std::time::Instant::now();
        let second = Store::open_path(&path).unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(2), "opened without waiting on the writer");
        assert!(!second.list_tables().unwrap().is_empty());
        drop(held);
        let _ = std::fs::remove_file(path);
    }

    fn temp_db() -> PathBuf {
        // Tests run side by side: the clock alone can hand two of them one file.
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // Each test's books get a folder of their own: a shop's photos and
        // attached files live beside its books, and a backup carries them, so
        // books sharing one folder would pick up (and race on) another test's
        // files.
        let dir = crate::test_dirs::run_root().join(format!("shop-{n}-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("kumkaj-smoke-{n}.sqlite3"))
    }

    /// The lock screen names the cloud account a shop is linked to — only
    /// once it is linked, and never a line of nothing but separators.
    #[test]
    fn the_lock_screen_line_names_the_linked_account() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert_eq!(store.cloud_link_line(), "", "a shop that was never linked shows nothing");
        store
            .save_cloud_account_meta("acct-1", "asha42", "uid-1", Some("asha@example.test"))
            .unwrap();
        let line = store.cloud_link_line();
        let shop: String = store.books_id().unwrap().chars().take(8).collect();
        assert_eq!(line, format!("asha42 · {shop}"));
        assert!(!line.contains("asha@example.test"), "the e-mail is not for the lock screen");
        store.clear_cloud_account_meta().unwrap();
        assert_eq!(store.cloud_link_line(), "");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn books_removed_while_open_leave_no_journal_beside_them() {
        let path = temp_db();
        let side = |suffix: &str| {
            let mut p = path.clone().into_os_string();
            p.push(suffix);
            PathBuf::from(p)
        };
        let store = Store::open_path(&path).unwrap();
        store
            .conn
            .execute_batch("CREATE TABLE sweep_check(x); INSERT INTO sweep_check VALUES (1);")
            .unwrap();
        assert!(side("-wal").exists(), "WAL books keep a journal while open");
        std::fs::remove_file(&path).unwrap();
        drop(store);
        assert!(!side("-wal").exists(), "-wal left beside removed books");
        assert!(!side("-shm").exists(), "-shm left beside removed books");
    }

    fn test_product(name: &str, rupees: i64) -> Product {
        Product::new_basic(new_id(), name, Money::from_rupees(rupees))
    }

    #[test]
    fn client_books_debit_credit_and_balance_sheet() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Thali", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let party = store
            .add_customer_kind("Sharma Family", "", "Customer")
            .unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let mut draft = cart.to_sale_draft().unwrap();
        draft.money_lane = MoneyLane::Declared;
        let sale = store
            .finalize_sale(&draft, PayMethod::Credit, None, Some(&party.id), &owner)
            .unwrap();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let items = store.period_items_sold(&today, &today).unwrap();
        assert_eq!(items, 1);
        let books = store.books_report_text("today").unwrap();
        assert!(books.contains("Debit / credit"), "{books}");
        assert!(books.contains("balance sheet"), "{books}");
        let invoice = store.format_invoice_text(&sale.id).unwrap();
        assert!(
            invoice.contains("TAX INVOICE") || invoice.contains("CASH MEMO"),
            "{invoice}"
        );
        let bs = store.balance_sheet_text().unwrap();
        assert!(bs.contains("Debtors"), "{bs}");
        assert!(bs.contains("Creditors"), "{bs}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn ground_truth_tenders_till_bills_brs_and_csv() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();

        // One expense, settled part bank + part cash (ground truth §18).
        let exp = store
            .add_expense_tenders(
                150 * 100,
                "rent",
                "office rent",
                &owner,
                &[(PayMethod::Bank, 75 * 100), (PayMethod::Cash, 75 * 100)],
            )
            .unwrap();
        let parts = store.expense_payments_for(&exp).unwrap();
        assert_eq!(parts.len(), 2);
        assert!(store
            .add_expense_tenders(100 * 100, "rent", "", &owner, &[(PayMethod::Cash, 90 * 100)])
            .is_err());

        // Till: cash sale in, cash expense part out, till→bank out.
        store.upsert_product(&test_product("Thali", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(store.till_balance_paise().unwrap(), 25 * 100);
        store
            .post_money_movement(MoneyMoveKind::TillToBank, 10 * 100, "", &owner)
            .unwrap();
        assert_eq!(store.till_balance_paise().unwrap(), 15 * 100);

        // Bill-wise: two credit bills; unlinked settle washes FIFO,
        // linked settle closes against the chosen bill only.
        let party = store
            .add_customer_kind("Regular Co", "", "Customer")
            .unwrap();
        let mut bill_ids = Vec::new();
        for _ in 0..2 {
            let mut cart = Cart::default();
            cart.add_or_bump(&p);
            let draft = cart.to_sale_draft().unwrap();
            let sale = store
                .finalize_sale(&draft, PayMethod::Credit, None, Some(&party.id), &owner)
                .unwrap();
            bill_ids.push(sale.id);
        }
        let open = store.open_credit_bills(&party.id).unwrap();
        assert_eq!(open.len(), 2);
        assert!(open.iter().all(|b| b.open_paise == 100 * 100));
        store
            .settle_credit(&party.id, 100 * 100, PayMethod::Cash, &owner, "")
            .unwrap();
        let open = store.open_credit_bills(&party.id).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].bill_id, bill_ids[1]);
        store
            .settle_credit_against(
                &party.id,
                40 * 100,
                PayMethod::Bank,
                &owner,
                "",
                Some(&bill_ids[1]),
            )
            .unwrap();
        let open = store.open_credit_bills(&party.id).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].open_paise, 60 * 100);
        assert_eq!(open[0].paid_paise, 40 * 100);

        // BRS: tick the bank-in against the statement; the till→bank
        // move stays uncleared, explaining book vs bank.
        store
            .post_money_movement(MoneyMoveKind::BankIn, 500 * 100, "deposit", &owner)
            .unwrap();
        let moves = store.list_money_movements(10).unwrap();
        let bank_in = moves.iter().find(|m| m.kind == "bank_in").unwrap();
        assert!(!bank_in.cleared);
        store
            .set_money_movement_cleared(&bank_in.id, true, &owner)
            .unwrap();
        let (book, cleared, uncleared_n, uncleared_net) = store.bank_reconciliation().unwrap();
        assert_eq!(book, 510 * 100);
        assert_eq!(cleared, 500 * 100);
        assert_eq!(uncleared_n, 1);
        assert_eq!(uncleared_net, 10 * 100);

        // CSV: spreadsheet in, spreadsheet out; duplicates skipped.
        let (added, skipped, _) = store
            .import_parties_csv("name,phone,kind\nAsha,999,Customer\nBala,,Supplier\nAsha,999,Customer\n")
            .unwrap();
        assert_eq!((added, skipped), (2, 1));
        assert!(store.parties_csv().unwrap().contains("Asha"));
        let (added, skipped, _) = store
            .import_items_csv("name,price,unit\nBox,25.50,pc\nBox,25.50,pc\n")
            .unwrap();
        assert_eq!((added, skipped), (1, 1));
        assert!(store.items_csv().unwrap().contains("Box,25.50,pc"));
        assert!(store.day_book_csv().unwrap().contains("till_cash_in_hand"));
        assert!(store
            .party_ledger_csv(&party.id)
            .unwrap()
            .contains("balance"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn entry_attachments_note_image_pdf_on_sale() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Thali", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let sale = store
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();

        store
            .add_attachment_note(AttachmentEntity::Sale, &sale.id, "Desk", "less spicy", &owner)
            .unwrap();

        let png_path = crate::test_dirs::run_root().join(format!("attach-png-{}.png", sale.id));
        std::fs::write(&png_path, tiny_png_bytes()).unwrap();
        let img = store
            .add_attachment_image(AttachmentEntity::Sale, &sale.id, &png_path, "bill photo", &owner)
            .unwrap();
        assert_eq!(img.mime, "image/webp");
        assert!(img.stored_name.ends_with(".webp"));
        let abs = store.attachment_abs_path(&img).unwrap();
        assert!(abs.exists());
        let webp = std::fs::read(&abs).unwrap();
        assert_eq!(&webp[0..4], b"RIFF");
        assert_eq!(&webp[8..12], b"WEBP");

        let pdf_path = crate::test_dirs::run_root().join(format!("attach-pdf-{}.pdf", sale.id));
        std::fs::write(&pdf_path, b"%PDF-1.4 test").unwrap();
        store
            .add_attachment_file(AttachmentEntity::Sale, &sale.id, &pdf_path, "invoice", &owner)
            .unwrap();

        let list = store.list_attachments(AttachmentEntity::Sale, &sale.id).unwrap();
        assert_eq!(list.len(), 3);
        let summary = store
            .attachments_summary_text(AttachmentEntity::Sale, &sale.id)
            .unwrap();
        assert!(summary.contains("note:"));
        assert!(summary.contains("image:"));
        assert!(summary.contains("file:"));

        let exe = crate::test_dirs::run_root().join(format!("attach-bad-{}.exe", sale.id));
        std::fs::write(&exe, b"MZ").unwrap();
        assert!(store
            .add_attachment_image(AttachmentEntity::Sale, &sale.id, &exe, "", &owner)
            .is_err());
        assert!(store
            .add_attachment_file(AttachmentEntity::Sale, &sale.id, &exe, "", &owner)
            .is_err());

        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(pdf_path);
        let _ = std::fs::remove_file(exe);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn raw_material_stays_raw_and_off_the_menu_kind() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let rice = Product::new_raw_material("Rice", "kg");
        store.upsert_product(&rice).unwrap();
        let dosa = Product::new_basic(new_id(), "Masala Dosa", Money(12000));
        store.upsert_product(&dosa).unwrap();
        let all = store.list_products(false).unwrap();
        let rice_back = all.iter().find(|p| p.id == rice.id).unwrap();
        assert!(rice_back.is_raw());
        assert_eq!(rice_back.unit_label, "kg");
        assert_eq!(rice_back.stock_qty, 0, "raw material is counted from zero");
        let dosa_back = all.iter().find(|p| p.id == dosa.id).unwrap();
        assert_eq!(dosa_back.kind, crate::domain::ITEM_KIND_DISH);
        assert!(!dosa_back.is_bought(), "a kitchen never buys its own dish");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn category_takes_a_shelf_photo_only_when_it_has_none() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let png = crate::test_dirs::run_root().join(format!("cat-photo-{}.png", new_id()));
        std::fs::write(&png, tiny_png_bytes()).unwrap();
        let cat = store.add_category("Bakery Cafe").unwrap();
        assert!(store.set_category_photo_if_missing(&cat.id, &png).unwrap());
        let key = store.list_categories().unwrap().into_iter().find(|c| c.id == cat.id).unwrap().image_key;
        assert!(key.starts_with("custom:cat-"), "{key}");
        // The owner's (or an earlier) photo is never replaced.
        assert!(!store.set_category_photo_if_missing(&cat.id, &png).unwrap());
        let _ = std::fs::remove_file(png);
        let _ = std::fs::remove_file(path);
    }

    fn webp_bytes() -> Vec<u8> {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb([30, 160, 40]));
        let mut out = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::WebP)
            .unwrap();
        out
    }

    /// A dish on a shelf photo this device no longer has (the shelf left the
    /// app on 2026-12-21) gets the file from the fetcher and keeps it as its
    /// own photo; without one it stays as it was, and a bad file is skipped.
    #[test]
    fn shelf_photo_missing_here_is_fetched_and_kept_as_the_shops_own() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let mut dosa = test_product("Masala Dosa", 90);
        dosa.image_key = Some("shelf:zz-gone-folder/masala-dosa.webp".into());
        let mut tea = test_product("Tea", 20);
        tea.image_key = Some("shelf:zz-gone-folder/tea.webp".into());
        store.upsert_product(&dosa).unwrap();
        store.upsert_product(&tea).unwrap();
        assert!(store.has_shelf_photos().unwrap());

        // Offline: nothing changes, nothing fails.
        assert_eq!(store.materialize_shelf_photos_with(&|_| None).unwrap(), 0);
        assert!(store.has_shelf_photos().unwrap());

        let asked = std::cell::RefCell::new(Vec::new());
        let n = store
            .materialize_shelf_photos_with(&|rel| {
                asked.borrow_mut().push(rel.to_string());
                // Tea's answer is not a photo: skipped, tried again next time.
                (rel == "zz-gone-folder/masala-dosa.webp").then(webp_bytes).or(Some(b"<html>".to_vec()))
            })
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(asked.borrow().len(), 2);
        let products = store.list_products(true).unwrap();
        let key = |name: &str| {
            products.iter().find(|p| p.name == name).unwrap().image_key.clone().unwrap()
        };
        assert_eq!(key("Masala Dosa"), format!("custom:{}.webp", dosa.id));
        assert!(store.item_images_dir().unwrap().join(format!("{}.webp", dosa.id)).is_file());
        assert_eq!(key("Tea"), "shelf:zz-gone-folder/tea.webp");
        assert!(!store.item_images_dir().unwrap().join(".shelf-fetch").exists());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn shelf_paths_stay_inside_the_shelf() {
        use crate::menu_images::is_shelf_rel_path;
        assert!(is_shelf_rel_path("snacks/paneer-65.webp"));
        assert!(is_shelf_rel_path("south-indian/masala_dosa.webp"));
        for bad in ["../x/y.webp", "a/../b.webp", "x.webp", "a/b/c.webp", "a/b.png", "A/b.webp", "a/.b.webp", "/a/b.webp", "a/b c.webp"] {
            assert!(!is_shelf_rel_path(bad), "{bad}");
        }
    }

    #[test]
    fn import_item_image_stores_webp() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let png_path = crate::test_dirs::run_root().join("item-img-test.png");
        std::fs::write(&png_path, tiny_png_bytes()).unwrap();
        let key = store.import_item_image("prod1", &png_path).unwrap();
        assert!(key.ends_with(".webp"));
        let dest = store.item_images_dir().unwrap().join("prod1.webp");
        assert!(dest.exists());
        let _ = std::fs::remove_file(png_path);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn finalize_sale_survives_reopen() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Test item", 25)).unwrap();
        let products = store.list_products(false).unwrap();
        assert!(!products.is_empty());
        let p = &products[0];
        let mut cart = Cart::default();
        cart.add_or_bump(p);
        cart.add_or_bump(p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
            .unwrap();
        assert!(sale.total_paise > 0);
        assert_eq!(sale.rounding_paise, 0);
        assert_eq!(sale.lines_total_paise, sale.total_paise);
        drop(store);

        let store2 = Store::open_path(&path).unwrap();
        let totals = store2.today_totals().unwrap();
        assert_eq!(totals.sale_count, 1);
        assert_eq!(totals.upi_paise, sale.total_paise);
        assert_eq!(totals.revenue_paise, sale.total_paise);
        let _ = std::fs::remove_file(path);
    }

    /// Day book Money in / cash / sale count must match Sales after a cash
    /// bill — Sales uses `recent_sales`, Day book uses `books_overview` →
    /// `period_books`. A gap here shipped as “sale in Sales, Day book ₹0”
    /// (2026-12-16).
    #[test]
    fn day_book_overview_matches_cash_sale_and_sales_list() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Day book chai", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, 10_000);
        assert_eq!(sale.status, "completed");

        let recent = store.recent_sales(5).unwrap();
        assert!(
            recent.iter().any(|s| s.id == sale.id && s.total_paise == 10_000),
            "Sales list must show the cash bill"
        );

        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let books = store.period_books(&today, &today).unwrap();
        assert_eq!(books.sale_count, 1, "calendar Day book sale_count");
        assert_eq!(books.revenue_paise, 10_000, "calendar Day book revenue");
        assert_eq!(books.cash_paise, 10_000, "calendar Day book cash");

        let overview = store.books_overview().unwrap();
        let currency = store.locale_settings().unwrap().currency;
        let fiscal = store.fiscal_settings().unwrap();
        let want = Money(10_000).format_localized(&currency, &fiscal);
        assert_eq!(overview.money_in, want, "Day book Money in (sales)");
        assert_eq!(overview.cash, want, "Day book Cash");
        assert_eq!(overview.gross, want, "Day book Gross (no COGS)");

        let totals = store.today_totals().unwrap();
        assert_eq!(totals.sale_count, 1);
        assert_eq!(totals.revenue_paise, 10_000);
        assert_eq!(totals.cash_paise, 10_000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rounded_sale_keeps_line_amounts_and_rounding() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 13)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        for _ in 0..4 {
            cart.add_or_bump(&p);
        }
        assert_eq!(cart.line_sum().paise(), 5200);
        cart.set_charge_total(Money::from_rupees(50)).unwrap();
        let draft = cart.to_sale_draft().unwrap();
        assert_eq!(draft.lines_total_paise, 5200);
        assert_eq!(draft.rounding_paise, -200);
        assert_eq!(draft.total_paise, 5000);
        assert_eq!(draft.lines[0].unit_price_paise, 1300);
        assert_eq!(draft.lines[0].qty, 4);
        assert_eq!(draft.lines[0].line_total_paise, 5200);

        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, 5000);
        assert_eq!(sale.lines_total_paise, 5200);
        assert_eq!(sale.rounding_paise, -200);

        let totals = store.today_totals().unwrap();
        assert_eq!(totals.revenue_paise, 5000);
        assert_eq!(totals.lines_total_paise, 5200);
        assert_eq!(totals.rounding_paise, -200);
        assert_eq!(
            totals.lines_total_paise + totals.rounding_paise,
            totals.revenue_paise
        );

        let lines = store.sale_lines(&sale.id).unwrap();
        assert_eq!(lines[0].unit_price_paise, 1300);
        assert_eq!(lines[0].line_total_paise, 5200);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pin_hash_roundtrip() {
        let hash = hash_pin("1234").unwrap();
        assert!(verify_pin("1234", &hash).unwrap());
        assert!(!verify_pin("0000", &hash).unwrap());
    }

    #[test]
    fn frequent_items_rank_by_recent_sales_and_keep_config() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        assert_eq!(store.frequent_config().unwrap(), (1, 24));
        store.set_frequent_config(7, 3, &owner).unwrap();
        assert_eq!(store.frequent_config().unwrap(), (7, 3));

        store.upsert_product(&test_product("Aloo", 40)).unwrap();
        store.upsert_product(&test_product("Biryani", 180)).unwrap();
        store.upsert_product(&test_product("Chai", 20)).unwrap();
        let products = store.list_products(false).unwrap();
        let aloo = products.iter().find(|p| p.name == "Aloo").unwrap();
        let biryani = products.iter().find(|p| p.name == "Biryani").unwrap();
        let chai = products.iter().find(|p| p.name == "Chai").unwrap();

        // Biryani sold most, then Chai, then Aloo once.
        for (p, n) in [(biryani, 5), (chai, 3), (aloo, 1)] {
            let mut cart = Cart::default();
            for _ in 0..n {
                cart.add_or_bump(p);
            }
            let draft = cart.to_sale_draft().unwrap();
            store
                .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
                .unwrap();
        }
        let ranked = store.frequent_product_ids(1, 10).unwrap();
        assert_eq!(ranked[0], biryani.id);
        assert_eq!(ranked[1], chai.id);
        assert_eq!(ranked[2], aloo.id);
        assert_eq!(store.frequent_product_ids(1, 2).unwrap().len(), 2);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn hire_requires_unique_username() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("1357").unwrap();
        let err = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi",
                    role: StaffRole::Waiter,
                    role_title: "Captain",
                    pin: "1111",
                    login_id: "",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap_err();
        assert!(err.to_lowercase().contains("username"), "{err}");
        store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi",
                    role: StaffRole::Waiter,
                    role_title: "Captain",
                    pin: "1111",
                    login_id: "ravi",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap();
        let dup = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi Two",
                    role: StaffRole::Waiter,
                    role_title: "Captain",
                    pin: "2222",
                    login_id: "RAVI",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap_err();
        assert!(dup.contains("already used"), "{dup}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn staff_rename_keeps_id_and_copy_applies_config() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("1357").unwrap();
        store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi",
                    role: StaffRole::Waiter,
                    role_title: "Captain",
                    pin: "1111",
                    login_id: "ravi",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap();
        store
            .add_staff_with_features(
                &StaffHire {
                    name: "Neha",
                    role: StaffRole::Cashier,
                    role_title: "Till",
                    pin: "2222",
                    login_id: "neha",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Cashier),
                },
                &owner,
            )
            .unwrap();
        let staff = store.list_staff().unwrap();
        let ravi = staff.iter().find(|s| s.name == "Ravi").unwrap().clone();
        let neha = staff.iter().find(|s| s.name == "Neha").unwrap().clone();
        let ravi_id = ravi.id.clone();
        store.rename_staff(&ravi_id, "Ravi Bhai", &owner).unwrap();
        let renamed = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == ravi_id)
            .unwrap();
        assert_eq!(renamed.name, "Ravi Bhai");
        assert_eq!(renamed.id, ravi_id);
        store
            .apply_staff_config(
                &neha.id,
                Store::hire_role_from(&renamed),
                &renamed.role_title,
                &renamed.features,
                &owner,
            )
            .unwrap();
        let neha2 = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == neha.id)
            .unwrap();
        assert_eq!(neha2.name, "Neha");
        assert_eq!(neha2.role, StaffRole::Waiter);
        assert_eq!(neha2.role_title, "Captain");
        assert_eq!(neha2.features.floor, renamed.features.floor);
        assert_eq!(neha2.features.sales, renamed.features.sales);
        // Owner may rename themselves (UUID stays; display name is an alias).
        let owner_id = owner.id.clone();
        store.rename_staff(&owner_id, "Asif", &owner).unwrap();
        let owner2 = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == owner_id)
            .unwrap();
        assert!(owner2.is_owner());
        assert_eq!(owner2.name, "Asif");
        // A manager still cannot rename the Owner.
        let mut mgr_f = StaffFeatures::for_role(StaffRole::Manager);
        mgr_f.team = true;
        let mgr_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Meera",
                    role: StaffRole::Manager,
                    role_title: "Manager",
                    pin: "2222",
                    login_id: "meera",
                    password: "",
                    features: mgr_f,
                },
                &owner2,
            )
            .unwrap();
        let mgr = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == mgr_id)
            .unwrap();
        assert!(store.rename_staff(&owner_id, "Nope", &mgr).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn team_edit_refuses_self_and_caps_hire_above_actor() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("1357").unwrap();
        let mut mgr_features = StaffFeatures::for_role(StaffRole::Manager);
        mgr_features.team = true;
        // Manager may hire/edit others but has no Backup screen.
        mgr_features.backup = false;
        let mgr_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Meera",
                    role: StaffRole::Manager,
                    role_title: "Floor lead",
                    pin: "3333",
                    login_id: "meera",
                    password: "",
                    features: mgr_features.clone(),
                },
                &owner,
            )
            .unwrap();
        let waiter_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi",
                    role: StaffRole::Waiter,
                    role_title: "Waiter",
                    pin: "4444",
                    login_id: "ravi",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap();
        let manager = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == mgr_id)
            .unwrap();

        // Non-Owner cannot edit own screens/rights.
        assert!(store
            .set_staff_features(&mgr_id, &mgr_features, &manager)
            .is_err());
        assert!(store
            .apply_staff_config(
                &mgr_id,
                StaffRole::Waiter,
                "Waiter",
                &StaffFeatures::for_role(StaffRole::Waiter),
                &manager,
            )
            .is_err());

        // Cannot grant Backup the manager does not hold.
        let mut over = StaffFeatures::for_role(StaffRole::Waiter);
        over.backup = true;
        assert!(store
            .set_staff_features(&waiter_id, &over, &manager)
            .is_err());

        // Hire copying Owner screens must refuse — no silent cap-then-succeed.
        assert!(store
            .add_staff_with_features(
                &StaffHire {
                    name: "Copy",
                    role: Store::hire_role_from(&owner),
                    role_title: "Manager",
                    pin: "5555",
                    login_id: "copy",
                    password: "",
                    features: owner.effective_features(),
                },
                &manager,
            )
            .is_err());
        // Same-ceiling hire still works.
        let hired = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Copy",
                    role: StaffRole::Manager,
                    role_title: "Manager",
                    pin: "5555",
                    login_id: "copy",
                    password: "",
                    features: mgr_features.clone(),
                },
                &manager,
            )
            .unwrap();
        let copy = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == hired)
            .unwrap();
        assert!(!copy.features.backup);
        assert!(copy.features.team);
        assert_eq!(copy.role, StaffRole::Manager);

        // Cashier+team cannot hire Manager (job above actor).
        let mut cash_feats = StaffFeatures::for_role(StaffRole::Cashier);
        cash_feats.team = true;
        let cash_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Till",
                    role: StaffRole::Cashier,
                    role_title: "Till",
                    pin: "6666",
                    login_id: "till",
                    password: "",
                    features: cash_feats,
                },
                &owner,
            )
            .unwrap();
        let cashier = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == cash_id)
            .unwrap();
        assert!(store
            .add_staff_with_features(
                &StaffHire {
                    name: "Bossy",
                    role: StaffRole::Manager,
                    role_title: "Manager",
                    pin: "7777",
                    login_id: "bossy",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Manager),
                },
                &cashier,
            )
            .is_err());
        let _ = std::fs::remove_file(path);
    }

    /// X1/X2/X11: non-Owner with Team cannot take over / edit a stronger current
    /// job; rename/deactivate/features/login all refuse when the target holds
    /// screens the actor lacks (not login-only).
    #[test]
    fn team_edits_refuse_stronger_current_target() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("1357").unwrap();
        let mut mgr_features = StaffFeatures::for_role(StaffRole::Manager);
        mgr_features.team = true;
        mgr_features.backup = false;
        let mgr_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Meera",
                    role: StaffRole::Manager,
                    role_title: "Floor lead",
                    pin: "3333",
                    login_id: "meera",
                    password: "",
                    features: mgr_features.clone(),
                },
                &owner,
            )
            .unwrap();
        let mut peer_feats = StaffFeatures::for_role(StaffRole::Manager);
        peer_feats.team = true;
        peer_feats.backup = true;
        let peer_mgr_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Peer",
                    role: StaffRole::Manager,
                    role_title: "Peer lead",
                    pin: "3434",
                    login_id: "peer",
                    password: "",
                    features: peer_feats,
                },
                &owner,
            )
            .unwrap();
        let waiter_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Ravi",
                    role: StaffRole::Waiter,
                    role_title: "Waiter",
                    pin: "4444",
                    login_id: "ravi",
                    password: "",
                    features: StaffFeatures::for_role(StaffRole::Waiter),
                },
                &owner,
            )
            .unwrap();
        let mut cash_feats = StaffFeatures::for_role(StaffRole::Cashier);
        cash_feats.team = true;
        let cash_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "Till",
                    role: StaffRole::Cashier,
                    role_title: "Till",
                    pin: "6666",
                    login_id: "till",
                    password: "",
                    features: cash_feats,
                },
                &owner,
            )
            .unwrap();
        let manager = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == mgr_id)
            .unwrap();
        let cashier = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.id == cash_id)
            .unwrap();

        // X2: Cashier+team cannot touch a Manager (stronger current job).
        assert!(store
            .set_staff_features(
                &mgr_id,
                &StaffFeatures::for_role(StaffRole::Cashier),
                &cashier,
            )
            .is_err());
        assert!(store
            .apply_staff_config(
                &mgr_id,
                StaffRole::Cashier,
                "Till",
                &StaffFeatures::for_role(StaffRole::Cashier),
                &cashier,
            )
            .is_err());
        assert!(store.rename_staff(&mgr_id, "Boss", &cashier).is_err());
        assert!(store.deactivate_staff(&mgr_id, &cashier).is_err());
        assert!(store
            .set_staff_login(&mgr_id, "boss", "pass1234", &cashier)
            .is_err());

        // Manager may set login / rename a junior (X1 allowed path).
        store
            .set_staff_login(&waiter_id, "ravi", "pass1234", &manager)
            .unwrap();
        store.rename_staff(&waiter_id, "Ravi Bhai", &manager).unwrap();

        // X1/X11: peer Manager with Backup — Meera lacks Backup, so login /
        // rename / deactivate / features / apply all refuse.
        assert!(store
            .set_staff_login(&peer_mgr_id, "peer", "pass1234", &manager)
            .is_err());
        assert!(store.rename_staff(&peer_mgr_id, "Peer Lead", &manager).is_err());
        assert!(store.deactivate_staff(&peer_mgr_id, &manager).is_err());
        assert!(store
            .set_staff_features(
                &peer_mgr_id,
                &StaffFeatures::for_role(StaffRole::Cashier),
                &manager,
            )
            .is_err());
        assert!(store
            .apply_staff_config(
                &peer_mgr_id,
                StaffRole::Cashier,
                "Till",
                &StaffFeatures::for_role(StaffRole::Cashier),
                &manager,
            )
            .is_err());

        // Same-rank peer within Meera's screens is still editable.
        let mut peer_ok_feats = StaffFeatures::for_role(StaffRole::Manager);
        peer_ok_feats.team = true;
        peer_ok_feats.backup = false;
        let peer_ok_id = store
            .add_staff_with_features(
                &StaffHire {
                    name: "PeerOk",
                    role: StaffRole::Manager,
                    role_title: "Peer ok",
                    pin: "3535",
                    login_id: "peerok",
                    password: "",
                    features: peer_ok_feats,
                },
                &owner,
            )
            .unwrap();
        store.rename_staff(&peer_ok_id, "Peer Ok", &manager).unwrap();
        store.deactivate_staff(&peer_ok_id, &manager).unwrap();

        // Self-edit of own login stays allowed.
        store
            .set_staff_login(&mgr_id, "meera", "pass1234", &manager)
            .unwrap();
        let _ = std::fs::remove_file(path);
    }

    /// The Owner saves a waiter's username with the password box left empty
    /// (it says optional): the username is saved, a password set earlier is
    /// kept, and a taken or odd username is still refused. This used to fail
    /// with "Password must be at least 4 characters" (seen at a shop).
    #[test]
    fn owner_saves_a_username_without_a_password() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("1357").unwrap();
        let hire = |name: &str, pin: &str, login: &str, password: &str| {
            store
                .add_staff_with_features(
                    &StaffHire {
                        name,
                        role: StaffRole::Waiter,
                        role_title: "Waiter",
                        pin: pin,
                        login_id: login,
                        password,
                        features: StaffFeatures::for_role(StaffRole::Waiter),
                    },
                    &owner,
                )
                .unwrap()
        };
        let ravi = hire("Ravi", "2468", "ravi", "");
        let amit = hire("Amit", "1359", "amit", "pass1234");
        store.set_staff_login(&ravi, "ravi2", "", &owner).unwrap();
        store.set_staff_login(&amit, "amit2", "  ", &owner).unwrap();
        let login_of = |id: &str| {
            store.list_staff().unwrap().into_iter().find(|s| s.id == id).unwrap().login_id
        };
        assert_eq!(login_of(&ravi), "ravi2");
        assert_eq!(login_of(&amit), "amit2");
        assert!(store.authenticate_login("amit2", "pass1234").unwrap().is_some(), "password kept");
        assert!(store.set_staff_login(&ravi, "amit2", "", &owner).is_err(), "taken");
        assert!(store.set_staff_login(&ravi, "ravi bhai", "", &owner).is_err(), "space");
        assert!(store.set_staff_login(&ravi, "", "", &owner).is_err(), "required");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn zero_value_sale_allowed_by_default_and_ranks_frequent() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        assert!(store.allow_zero_sales().unwrap());
        store.upsert_product(&test_product("Water", 0)).unwrap();
        let water = store.list_products(false).unwrap().into_iter().next().unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&water);
        let draft = cart.to_sale_draft().unwrap();
        assert_eq!(draft.total_paise, 0);
        store
            .finalize_sale_tenders(&draft, &[(PayMethod::Cash, 0)], None, None, &owner)
            .unwrap();
        let ranked = store.frequent_product_ids(1, 10).unwrap();
        assert_eq!(ranked, vec![water.id.clone()]);

        store.set_allow_zero_sales(false, &owner).unwrap();
        assert!(!store.allow_zero_sales().unwrap());
        assert!(store
            .finalize_sale_tenders(&draft, &[(PayMethod::Cash, 0)], None, None, &owner)
            .is_err());
        store.set_allow_zero_sales(true, &owner).unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn emergency_unlock_pin_is_owner_only_not_waiter() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("2468").unwrap();
        store
            .add_staff("Nawaz", StaffRole::Waiter, "Captain", "2222", &owner)
            .unwrap();
        let waiter = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.name == "Nawaz")
            .unwrap();
        let err = store
            .set_duress_pin("9999", "9999", &waiter)
            .expect_err("waiter must not set emergency PIN");
        assert!(
            err.to_lowercase().contains("owner"),
            "got: {err}"
        );
        assert!(!store.duress_pin_configured().unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn emergency_unlock_pin_wipes_sales_keeps_menu() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("2468").unwrap();
        store
            .set_duress_pin("9999", "9999", &owner)
            .unwrap();
        assert!(store.set_duress_pin("2468", "2468", &owner).is_err());

        let party = store.add_customer("Asha", "999").unwrap();
        store.earn_loyalty_on_sale(&party.id, 25_000, &owner).unwrap();
        store.wallet_top_up(&party.id, 500, &owner).unwrap();
        assert!(store.loyalty_points(&party.id).unwrap() > 0);
        assert_eq!(store.wallet_paise(&party.id).unwrap(), 500);

        let mut tracked = test_product("Paneer", 120);
        tracked.stock_qty = 10;
        store.upsert_product(&tracked).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        store.add_expense(100, "milk", "", &owner).unwrap();
        assert!(store.today_totals().unwrap().revenue_paise > 0);
        assert!(store.till_balance_paise().unwrap() != 0);

        let unlocked = store.try_duress_unlock("9999").unwrap().expect("owner");
        assert!(unlocked.is_owner());

        // Same outcome as Clear history now: empty books / zero defaults.
        assert_eq!(store.today_totals().unwrap().revenue_paise, 0);
        assert_eq!(store.today_totals().unwrap().sale_count, 0);
        assert_eq!(store.today_expenses_total().unwrap(), (0, 0));
        assert_eq!(store.till_balance_paise().unwrap(), 0);
        assert_eq!(store.bank_balance_paise().unwrap(), 0);
        assert!(store.recent_sales(10).unwrap().is_empty());
        assert_eq!(store.list_audit(20).unwrap().len(), 0);

        // Catalogue structure stays; stock / loyalty / wallet reset to 0.
        assert_eq!(store.list_products(false).unwrap().len(), 1);
        assert_eq!(store.list_products(false).unwrap()[0].name, "Paneer");
        assert_eq!(store.list_products(false).unwrap()[0].stock_qty, 0);
        let kept = store.get_customer(&party.id).unwrap().expect("party kept");
        assert_eq!(kept.name, "Asha");
        assert_eq!(store.loyalty_points(&party.id).unwrap(), 0);
        assert_eq!(store.wallet_paise(&party.id).unwrap(), 0);
        assert_eq!(store.customer_balance(&party.id).unwrap(), 0);

        // Real Owner PIN still works afterwards; emergency PIN still set.
        assert!(store.authenticate_owner_pin("2468").unwrap().is_some());
        assert!(store.duress_pin_configured().unwrap());
        assert!(store.try_duress_unlock("2468").unwrap().is_none());
        // Duress always pauses cloud pull — never Settings wipe policy.
        assert!(store.cloud_sync_paused().unwrap());
        assert_eq!(store.cloud_sync_pause_reason().unwrap(), "duress");
        let _ = std::fs::remove_file(path);
    }

    /// A pulled product change never rewrites the count on hand of a product
    /// that is here: not the device's own change coming back (rename an item,
    /// sell two, and the next sync used to put the stock back), and not
    /// another device's change (its payload carries that device's count).
    #[test]
    fn a_pulled_product_change_never_rewrites_stock_on_hand() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let mut tea = test_product("Tea", 10);
        tea.stock_qty = 10;
        store.upsert_product(&tea).unwrap();
        let tea = store.list_products(false).unwrap().remove(0);
        let this_device = store.device_id().unwrap();
        let inbox = |event: &str, seq: i64, device: &str, product: &Product| {
            store
                .upsert_sync_inbox(SyncInboxEvent {
                    event_id: event,
                    seq,
                    books_id: "books",
                    device_id: device,
                    branch_id: "",
                    event_type: "product.upsert",
                    schema_ver: 1,
                    hlc: "",
                    payload_json: &serde_json::to_string(product).unwrap(),
                    received_at: "2026-12-06T10:00:00Z",
                })
                .unwrap();
            store.apply_pending_sync_inbox(10).unwrap()
        };
        let on_hand = |name: &str| {
            store
                .list_products(false)
                .unwrap()
                .into_iter()
                .find(|p| p.name == name)
                .map(|p| p.stock_qty)
        };

        // Two are sold after the change that is on its way back.
        store
            .conn
            .execute("UPDATE products SET stock_qty = 8 WHERE id = ?1", params![tea.id])
            .unwrap();
        assert_eq!(inbox("e-own", 1, &this_device, &tea), 1);
        assert_eq!(on_hand("Tea"), Some(8), "the device's own change coming back reset the stock");

        // Another device renames it; the count stays this device's.
        let mut theirs = tea.clone();
        theirs.name = "Masala tea".into();
        theirs.stock_qty = 99;
        inbox("e-other", 2, "another-device", &theirs);
        assert_eq!(on_hand("Masala tea"), Some(8), "another device's change rewrote the count on hand");

        // A product that is not here (a restore) is taken whole.
        let mut coffee = test_product("Coffee", 20);
        coffee.id = "coffee-from-cloud".into();
        coffee.stock_qty = 5;
        inbox("e-new", 3, "another-device", &coffee);
        assert_eq!(on_hand("Coffee"), Some(5));
        let _ = std::fs::remove_file(path);
    }

    /// Wipe policy 2, "Keep cloud · restore": after the history is cleared
    /// the pull starts from the beginning again. The cursor used to stay at
    /// the old head, so the next sync fetched nothing and nothing came back.
    #[test]
    fn wipe_policy_two_pulls_from_the_start_again() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.set_cloud_wipe_policy(CloudWipePolicy::AutoRestore).unwrap();
        store.set_cloud_pull_cursor(57).unwrap();
        let next = store.apply_cloud_follow_up_after_trading_wipe(None).unwrap();
        assert!(matches!(next, BackupWipeFollowUp::WillAutoRestore));
        assert_eq!(store.cloud_pull_cursor().unwrap(), 0, "the pull would start after the old head");
        assert!(!store.cloud_sync_paused().unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn emergency_server_login_wipes_silently_like_pin() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("2468").unwrap();
        store
            .set_duress_cloud_login("panic@shop.local", "secret99", "secret99", &owner)
            .unwrap();
        assert!(store.duress_cloud_login_configured().unwrap());
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        store
            .finalize_sale(
                &cart.to_sale_draft().unwrap(),
                PayMethod::Cash,
                None,
                None,
                &owner,
            )
            .unwrap();
        assert!(store.today_totals().unwrap().sale_count > 0);
        let unlocked = store
            .try_duress_cloud_login("panic@shop.local", "secret99")
            .unwrap()
            .expect("owner");
        assert!(unlocked.is_owner());
        assert_eq!(store.today_totals().unwrap().sale_count, 0);
        assert!(store.cloud_sync_paused().unwrap());
        assert_eq!(store.cloud_sync_pause_reason().unwrap(), "duress");
        // Wrong password looks like a normal miss — no tip-off.
        assert!(store
            .try_duress_cloud_login("panic@shop.local", "nope")
            .unwrap()
            .is_none());
        let _ = std::fs::remove_file(path);
    }

    /// Demo entries cleared before going live, in a shop that never used the
    /// cloud: nothing to keep or delete there, so sync is not paused and
    /// "Delete cloud too" needs no DELETE CLOUD typed (2027-01-01).
    #[test]
    fn clearing_history_in_a_shop_without_cloud_does_not_pause_sync() {
        for policy in [CloudWipePolicy::Pause, CloudWipePolicy::DeleteCloud] {
            let path = temp_db();
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store.set_cloud_wipe_policy(policy).unwrap();
            store.upsert_product(&test_product("Idli", 40)).unwrap();
            let p = store.list_products(false).unwrap().remove(0);
            let mut cart = Cart::default();
            cart.add_or_bump(&p);
            store
                .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
                .unwrap();
            assert!(!store.has_cloud_copy().unwrap());
            let follow = store.apply_intentional_trading_wipe(None).unwrap();
            assert_eq!(follow, BackupWipeFollowUp::NoCloudCopy);
            assert!(!store.cloud_sync_paused().unwrap());
            assert_eq!(store.today_totals().unwrap().sale_count, 0);
            drop(store);
            let _ = std::fs::remove_file(path);
        }
    }
    #[test]
    fn backup_wipe_policy_pause_does_not_auto_restore() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        // A shop linked to a cloud account: there is a copy to keep.
        store.meta_set("cloud_firebase_uid", "uid-1").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .set_cloud_wipe_policy(CloudWipePolicy::Pause)
            .unwrap();
        store.upsert_product(&test_product("Idli", 40)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        store
            .finalize_sale(
                &cart.to_sale_draft().unwrap(),
                PayMethod::Cash,
                None,
                None,
                &owner,
            )
            .unwrap();
        let follow = store.apply_intentional_trading_wipe(None).unwrap();
        assert_eq!(follow, BackupWipeFollowUp::PausedAskRestore);
        assert!(store.cloud_sync_paused().unwrap());
        assert_eq!(store.cloud_sync_pause_reason().unwrap(), "backup");
        assert_eq!(store.today_totals().unwrap().sale_count, 0);
        let _ = std::fs::remove_file(path);
    }

    /// "Delete cloud too": sync stays off until the cloud has deleted the
    /// shop's copy — a pull before then brought the cleared history back.
    /// Only `finish_cloud_delete` turns it on again, and drops whatever a
    /// round on its way pulled in the meantime.
    #[test]
    fn delete_cloud_too_keeps_sync_off_until_the_cloud_copy_is_gone() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.meta_set("cloud_firebase_uid", "uid-1").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_cloud_wipe_policy(CloudWipePolicy::DeleteCloud).unwrap();
        store.upsert_product(&test_product("Idli", 40)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        store
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        store.set_cloud_pull_cursor(42).unwrap();
        assert!(!store.finish_cloud_delete().unwrap(), "nothing waits before the wipe");

        assert!(store.apply_intentional_trading_wipe(Some("delete cloud")).is_err());
        assert_eq!(store.today_totals().unwrap().sale_count, 1, "a wrong confirmation clears nothing");
        let follow = store.apply_intentional_trading_wipe(Some("DELETE CLOUD")).unwrap();
        assert!(matches!(follow, BackupWipeFollowUp::NeedsCloudDestroy { .. }));
        assert_eq!(store.today_totals().unwrap().sale_count, 0);
        assert!(store.cloud_sync_paused().unwrap(), "sync must stay off until the cloud copy is gone");
        assert_eq!(store.cloud_sync_pause_reason().unwrap(), CLOUD_DELETE_PENDING);
        assert_eq!(store.cloud_pull_cursor().unwrap(), 0);

        // A round that was already pulling wrote a page before it stopped.
        store
            .upsert_sync_inbox(SyncInboxEvent {
                event_id: "old-sale",
                seq: 7,
                books_id: &store.books_id().unwrap(),
                device_id: "till",
                branch_id: "main",
                event_type: "sale.finalize",
                schema_ver: 1,
                hlc: "",
                payload_json: "{}",
                received_at: "",
            })
            .unwrap();
        assert!(store.finish_cloud_delete().unwrap());
        assert!(!store.cloud_sync_paused().unwrap());
        assert_eq!(store.cloud_pull_cursor().unwrap(), 0);
        assert_eq!(store.sync_freshness().unwrap().unapplied_inbox, 0, "the old page is dropped, not applied");
        assert!(!store.finish_cloud_delete().unwrap(), "only once");

        // Other pauses are not ended by it.
        store.set_cloud_wipe_policy(CloudWipePolicy::Pause).unwrap();
        store.apply_intentional_trading_wipe(None).unwrap();
        assert!(!store.finish_cloud_delete().unwrap());
        assert_eq!(store.cloud_sync_pause_reason().unwrap(), "backup");
        let _ = std::fs::remove_file(path);
    }

    /// Settings → Clear history now uses the same purge as emergency unlock.
    #[test]
    fn clear_history_now_resets_books_to_zero_defaults() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let party = store.add_customer("Bala", "").unwrap();
        store.earn_loyalty_on_sale(&party.id, 10_000, &owner).unwrap();
        let mut tracked = test_product("Dosa", 80);
        tracked.stock_qty = 5;
        store.upsert_product(&tracked).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        store
            .finalize_sale(
                &cart.to_sale_draft().unwrap(),
                PayMethod::Cash,
                None,
                None,
                &owner,
            )
            .unwrap();
        assert!(store.today_totals().unwrap().sale_count > 0);

        store.purge_trading_history_keep_setup().unwrap();

        assert_eq!(store.today_totals().unwrap().sale_count, 0);
        assert_eq!(store.till_balance_paise().unwrap(), 0);
        assert_eq!(store.list_products(false).unwrap()[0].stock_qty, 0);
        assert_eq!(store.loyalty_points(&party.id).unwrap(), 0);
        assert!(store.get_customer(&party.id).unwrap().is_some());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn backup_and_restore() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Test item", 25)).unwrap();
        let products = store.list_products(false).unwrap();
        let p = &products[0];
        let mut cart = Cart::default();
        cart.add_or_bump(p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let backup = crate::test_dirs::run_root().join(format!(
            "kumkaj-backup-{}.sqlite3",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        store.backup_to(&backup).unwrap();
        drop(store);
        let restored = Store::open_path(&backup).unwrap();
        assert_eq!(restored.today_totals().unwrap().sale_count, 1);
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(backup);
    }

    #[test]
    fn void_requires_reason_and_role() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .add_staff("Cash", StaffRole::Cashier, "Cashier", "1111", &owner)
            .unwrap();
        let cashier = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.role == StaffRole::Cashier)
            .unwrap();
        store.upsert_product(&test_product("Test item", 25)).unwrap();
        let products = store.list_products(false).unwrap();
        let p = &products[0];
        let mut cart = Cart::default();
        cart.add_or_bump(p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Card, None, None, &owner)
            .unwrap();
        assert!(store.void_sale(&sale.id, "", &owner).is_err());
        assert!(store.void_sale(&sale.id, "mistake", &cashier).is_err());
        store.void_sale(&sale.id, "mistake", &owner).unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn refund_clears_khata_like_void() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let party = store.add_customer("Guest on account", "").unwrap();
        store.upsert_product(&test_product("Thali", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Credit, None, Some(&party.id), &owner)
            .unwrap();
        assert!(store.customer_balance(&party.id).unwrap() > 0);
        store.refund_sale(&sale.id, "guest returned", &owner).unwrap();
        assert_eq!(
            store.customer_balance(&party.id).unwrap(),
            0,
            "refund must reverse the credit ledger, not leave khata open"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn amend_keeps_previous_snapshot_with_actor_and_time() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 13)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        for _ in 0..4 {
            cart.add_or_bump(&p);
        }
        cart.set_charge_total(Money::from_rupees(50)).unwrap();
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();

        // Amend: change charge to 48 and bump unit price path via new draft
        let mut amended = Cart::from_sale(&sale);
        amended.set_charge_total(Money::from_rupees(48)).unwrap();
        let new_draft = amended.to_sale_draft().unwrap();
        let updated = store
            .amend_sale(&sale.id, &new_draft, PayMethod::Upi, "customer paid less", &owner)
            .unwrap();
        assert_eq!(updated.total_paise, 4800);
        assert_eq!(updated.pay_method, "upi");
        assert_eq!(updated.lines_total_paise, 5200);
        assert_eq!(updated.rounding_paise, -400);

        let revs = store.list_sale_revisions(&sale.id).unwrap();
        assert_eq!(revs.len(), 1);
        assert_eq!(revs[0].actor_id, owner.id);
        assert_eq!(revs[0].reason, "customer paid less");
        assert!(!revs[0].revised_at.is_empty());
        assert_eq!(revs[0].previous.total_paise, 5000);
        assert_eq!(revs[0].previous.rounding_paise, -200);
        assert_eq!(revs[0].previous.lines[0].unit_price_paise, 1300);
        assert_eq!(revs[0].previous.pay_method, "cash");

        // Live sale still has tea @ 13
        let live = store.get_sale(&sale.id).unwrap().unwrap();
        assert_eq!(live.lines[0].unit_price_paise, 1300);
        assert_eq!(live.total_paise, 4800);
        assert_eq!(live.created_by_id, owner.id);
        assert!(!live.created_by_name.is_empty());
        // Amend must not rewrite original authorship
        assert_eq!(updated.created_by_id, owner.id);
        assert_eq!(updated.created_by_name, live.created_by_name);

        store
            .add_staff("Cash", StaffRole::Cashier, "Cashier", "1111", &owner)
            .unwrap();
        let cashier = store
            .list_staff()
            .unwrap()
            .into_iter()
            .find(|s| s.role == StaffRole::Cashier)
            .unwrap();
        assert!(store
            .amend_sale(&sale.id, &new_draft, PayMethod::Cash, "nope", &cashier)
            .is_err());
        assert!(store
            .amend_sale(&sale.id, &new_draft, PayMethod::Cash, "", &owner)
            .is_err());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn owner_staff_auth_and_sale_authorship() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        assert!(owner.is_owner());
        assert!(store
            .authenticate_owner_pin("0000")
            .unwrap()
            .unwrap()
            .is_owner());
        assert!(store.authenticate_owner_pin("9999").unwrap().is_none());

        store
            .add_staff("Riya", StaffRole::Cashier, "Barista", "2222", &owner)
            .unwrap();
        let staff = store.list_non_owner_staff().unwrap();
        assert_eq!(staff.len(), 1);
        assert_eq!(staff[0].display_role(), "Barista");
        let staff_id = staff[0].id.clone();
        assert!(store
            .authenticate_staff_pin(&staff_id, "2222")
            .unwrap()
            .is_some());
        assert!(store
            .authenticate_staff_pin(&staff_id, "0000")
            .unwrap()
            .is_none());
        // Owner PIN must not unlock via staff path for owner id
        assert!(store.authenticate_staff_pin(&owner.id, "0000").is_err());

        store.upsert_product(&test_product("Lassi", 40)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let cashier = store
            .authenticate_staff_pin(&staff_id, "2222")
            .unwrap()
            .unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Upi, None, None, &cashier)
            .unwrap();
        assert_eq!(sale.created_by_id, cashier.id);
        assert!(sale.created_by_name.contains("Riya"));
        assert!(sale.created_by_name.contains("Barista"));

        let mut amended = Cart::from_sale(&sale);
        amended.set_charge_total(Money::from_rupees(39)).unwrap();
        let new_draft = amended.to_sale_draft().unwrap();
        let updated = store
            .amend_sale(&sale.id, &new_draft, PayMethod::Upi, "price match", &owner)
            .unwrap();
        assert_eq!(updated.created_by_id, cashier.id);
        assert_eq!(updated.created_by_name, sale.created_by_name);

        // Owner must not change another person's PIN; only self can.
        assert!(store
            .set_staff_pin(&staff_id, "3333", &owner)
            .unwrap_err()
            .contains("own PIN"));
        store
            .set_staff_pin(&staff_id, "3333", &cashier)
            .unwrap();
        assert!(store
            .authenticate_staff_pin(&staff_id, "3333")
            .unwrap()
            .is_some());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn owner_first_run_pin_setup() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert!(!store.owner_setup_complete().unwrap());
        let owner = store.complete_owner_setup("1357").unwrap();
        assert!(owner.is_owner());
        assert!(store.owner_setup_complete().unwrap());
        assert!(store.authenticate_owner_pin("1357").unwrap().is_some());
        assert!(store.authenticate_owner_pin("0000").unwrap().is_none());
        assert!(store.complete_owner_setup("9999").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn app_template_offer_done_falls_back_to_legacy_rajdhani_meta() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert!(!store.app_template_offer_done().unwrap());
        store.meta_set("rajdhani_app_template_done", "1").unwrap();
        assert!(store.app_template_offer_done().unwrap());
        store.set_app_template_offer_done().unwrap();
        assert_eq!(
            store.meta_get("app_template_offer_done").unwrap().as_deref(),
            Some("1")
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sale_line_note_persists() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 13)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        cart.set_note(0, "less sugar").unwrap();
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let lines = store.sale_lines(&sale.id).unwrap();
        assert_eq!(lines[0].note, "less sugar");
        let loaded = store.get_sale(&sale.id).unwrap().unwrap();
        assert_eq!(loaded.lines[0].note, "less sugar");
        let again = Cart::from_sale(&loaded);
        assert_eq!(again.lines[0].note, "less sugar");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn counter_mode_skips_kot_restaurant_creates() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_venue_mode(VenueMode::Counter).unwrap();
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert!(store.list_open_kots().unwrap().is_empty());

        store.set_venue_mode(VenueMode::Restaurant).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(store.list_open_kots().unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }

    /// A kitchen that cooks from the paper KOT never taps Done. Yesterday's
    /// tickets must not stay "to cook" for ever: past [`KOT_OPEN_HOURS`] they
    /// leave the Kitchen screen and the devices' sync; today's stay.
    #[test]
    fn kitchen_tickets_nobody_closed_age_out() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let table = store.add_table("Counter 1").unwrap();
        store.upsert_product(&test_product("Masala Dosa", 120)).unwrap();
        let dosa = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&dosa);
        let draft = cart.to_sale_draft().unwrap();
        let old = store.send_kot(&draft, Some(&table.id), &owner).unwrap().remove(0);
        let fresh = store.send_kot(&draft, Some(&table.id), &owner).unwrap().remove(0);
        let yesterday = (Local::now() - chrono::Duration::hours(KOT_OPEN_HOURS + 1)).to_rfc3339();
        store.backdate_kot_for_test(&old, &yesterday);
        let open: Vec<_> = store.list_open_kots().unwrap().into_iter().map(|k| k.id).collect();
        assert_eq!(open, vec![fresh]);
        let _ = std::fs::remove_file(path);
    }

    /// A counter (no table) bill paid first still reaches the kitchen as a
    /// ticket the cook can call out: the bill number where a table would be,
    /// and who rang it up. It used to read only "Kitchen · 1 min / ×1 Dosa".
    /// A walk-in bill (no customer) prints no empty "Name:" line by
    /// default; with a customer the line names them. The WhatsApp PDF is a
    /// picture of this same text.
    #[test]
    fn walk_in_receipt_has_no_empty_name_line() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.apply_entity_template("khaynjo_restaurant").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let tea = Product::new_basic(new_id(), "Tea", Money::from_rupees(20));
        store.upsert_product(&tea).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&tea);
        let draft = cart.to_sale_draft().unwrap();
        let walk_in = store.finalize_sale(&draft, PayMethod::Cash, None, None, &owner).unwrap();
        let receipt = store.format_receipt_text(&walk_in.id).unwrap();
        assert!(
            !receipt.lines().any(|l| l.trim_end().ends_with("Name:")),
            "empty Name line on a walk-in bill:\n{receipt}"
        );
        let party = store.add_customer_kind("Ravi", "", "Customer").unwrap();
        let named = store.finalize_sale(&draft, PayMethod::Cash, None, Some(&party.id), &owner).unwrap();
        let receipt = store.format_receipt_text(&named.id).unwrap();
        assert!(receipt.contains("Name: Ravi"), "{receipt}");
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn counter_sale_kitchen_ticket_names_the_bill() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Masala Dosa", 120)).unwrap();
        let dosa = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&dosa);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let invoice: String = store
            .conn
            .query_row("SELECT invoice_no FROM sales", [], |r| r.get(0))
            .unwrap();
        assert!(!invoice.is_empty());
        let open = store.list_open_kots().unwrap();
        assert_eq!(open.len(), 1);
        assert!(
            open[0].summary.starts_with(&format!("{invoice} · ")),
            "{}",
            open[0].summary
        );
        assert!(open[0].summary.contains("Masala Dosa"));
        assert!(!open[0].created_by.is_empty());
    }

    /// Khaynjo ships as a restaurant: a fresh shop defaults to the
    /// Restaurant venue (KOT on), and table → KOT → advance works with no
    /// template ceremony beyond the locked Khaynjo face.
    #[test]
    fn khaynjo_fresh_shop_table_kot_flow() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert_eq!(store.venue_mode().unwrap(), VenueMode::Restaurant);
        assert_eq!(store.entity_template_id().unwrap(), "khaynjo_restaurant");
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();

        // Fresh shops seed T1..T24; add our own so the id is unambiguous.
        let table = store.add_table("Counter 1").unwrap();
        store.upsert_product(&test_product("Masala Dosa", 120)).unwrap();
        let dosa = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&dosa);
        let draft = cart.to_sale_draft().unwrap();
        let kot_id = store
            .send_kot(&draft, Some(&table.id), &owner)
            .unwrap()
            .remove(0);

        let open = store.list_open_kots().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].id, kot_id);
        assert_eq!(open[0].status, crate::domain::KotStatus::New);
        assert!(open[0].summary.contains("Masala Dosa"));
        let tables = store.list_tables().unwrap();
        let ours = tables.iter().find(|t| t.id == table.id).unwrap();
        assert_eq!(ours.status, crate::domain::TableStatus::Occupied);

        store.advance_kot(&kot_id, &owner).unwrap();
        assert_eq!(
            store.list_open_kots().unwrap()[0].status,
            crate::domain::KotStatus::Preparing
        );
        // A second tap that still saw New (on the Wi‑Fi behind the first)
        // does nothing — Preparing is never skipped.
        use crate::domain::KotStatus;
        assert!(!store.advance_kot_from(&kot_id, Some(KotStatus::New), &owner).unwrap());
        assert_eq!(store.list_open_kots().unwrap()[0].status, KotStatus::Preparing);
        assert!(store.advance_kot_from(&kot_id, Some(KotStatus::Preparing), &owner).unwrap());
        assert_eq!(store.list_open_kots().unwrap()[0].status, KotStatus::Ready);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn recall_kot_restores_completed_to_ready() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let table = store.add_table("Recall 1").unwrap();
        store.upsert_product(&test_product("Poha", 50)).unwrap();
        let poha = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&poha);
        let draft = cart.to_sale_draft().unwrap();
        let kot_id = store.send_kot(&draft, Some(&table.id), &owner).unwrap().remove(0);
        store.advance_kot(&kot_id, &owner).unwrap(); // preparing
        store.advance_kot(&kot_id, &owner).unwrap(); // ready
        store.advance_kot(&kot_id, &owner).unwrap(); // completed
        assert!(store.list_open_kots().unwrap().is_empty());
        store.recall_kot(&kot_id, &owner).unwrap();
        let open = store.list_open_kots().unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].id, kot_id);
        assert_eq!(open[0].status, crate::domain::KotStatus::Ready);
        let recent = store.list_recent_completed_kots(5).unwrap();
        assert!(recent.iter().all(|k| k.id != kot_id));
        let _ = std::fs::remove_file(path);
    }

    /// The service-day lifecycle: waiter sends the KOT, guests finish,
    /// the table goes Payment pending, and it releases only when the
    /// counter records the payment — never just because guests left.
    #[test]
    fn table_payment_pending_releases_only_after_payment() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let table = store.add_table("Patio 9").unwrap();
        store.upsert_product(&test_product("Thali", 200)).unwrap();
        let thali = store
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|p| p.name == "Thali")
            .unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let draft = cart.to_sale_draft().unwrap();
        store
            .send_kot(&draft, Some(&table.id), &owner)
            .unwrap();

        let ours = |store: &Store| {
            store
                .list_tables()
                .unwrap()
                .into_iter()
                .find(|t| t.id == table.id)
                .unwrap()
        };
        let t = ours(&store);
        assert_eq!(t.status, crate::domain::TableStatus::Occupied);
        assert!(!t.occupied_at.is_empty());
        assert_eq!(t.running_total_paise, draft.total_paise);

        // Guests are done — waiter flags the table, it stays held.
        store.request_billing(&table.id, &owner).unwrap();
        assert_eq!(
            ours(&store).status,
            crate::domain::TableStatus::PaymentPending
        );
        // Leaving is not paying: a direct release is refused.
        assert!(store.free_table(&table.id).is_err());
        assert_eq!(
            ours(&store).status,
            crate::domain::TableStatus::PaymentPending
        );

        // The counter records the payment — the table is Free at once.
        store
            .finalize_sale(&draft, PayMethod::Cash, Some(&table.id), None, &owner)
            .unwrap();
        let t = ours(&store);
        assert_eq!(t.status, crate::domain::TableStatus::Available);
        assert!(t.occupied_at.is_empty());
        assert_eq!(t.running_total_paise, 0);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn starter_products_noop_and_opening_credit() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        assert_eq!(store.seed_starter_products().unwrap(), 0);
        assert!(store.list_products(false).unwrap().is_empty());
        let customer = store.add_customer("Raju", "").unwrap();
        store
            .seed_opening_credit(&customer.id, 5000, &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&customer.id).unwrap(), 5000);
        assert_eq!(store.outstanding_credit_total().unwrap(), 5000);
        let _ = std::fs::remove_file(path);
    }

    /// Remove is an archive, so the owner can always put an item back — and an
    /// app-provided dish (copied from the bundled shelf) comes back with the
    /// price/photo/category the shop had set on it.
    #[test]
    fn removed_item_restores_exactly_as_it_was() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let mut product = test_product("Banana Bread", 120);
        product.category_id = "cat-bakery".into();
        product.image_key = Some("custom:banana-bread.webp".into());
        store.upsert_product(&product).unwrap();
        assert!(store.list_removed_products().unwrap().is_empty());

        store.archive_product(&product.id).unwrap();
        assert!(store.list_products(false).unwrap().is_empty());
        let removed = store.list_removed_products().unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].name, "Banana Bread");
        assert_eq!(removed[0].price, Money::from_rupees(120));

        store.restore_product(&product.id).unwrap();
        let back = store.list_products(false).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].id, product.id);
        assert_eq!(back[0].price, Money::from_rupees(120));
        assert_eq!(back[0].category_id, "cat-bakery");
        assert_eq!(back[0].image_key.as_deref(), Some("custom:banana-bread.webp"));
        assert!(store.list_removed_products().unwrap().is_empty());
        assert!(store.restore_product("missing").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn update_customer_renames_without_touching_balance() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let customer = store.add_customer("Wrong Name", "").unwrap();
        store
            .seed_opening_credit(&customer.id, 5000, &owner)
            .unwrap();
        store
            .update_customer(&customer.id, "Right Name", "98200")
            .unwrap();
        let renamed = store
            .list_customers()
            .unwrap()
            .into_iter()
            .find(|c| c.id == customer.id)
            .unwrap();
        assert_eq!(renamed.name, "Right Name");
        assert_eq!(renamed.phone, "98200");
        assert_eq!(store.customer_balance(&customer.id).unwrap(), 5000);
        assert!(store.update_customer(&customer.id, "  ", "").is_err());
        assert!(store.update_customer("missing", "X", "").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn delete_customer_guards_balance_and_history() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();

        // Unused party: hard delete.
        let unused = store.add_customer("Unused", "").unwrap();
        let msg = store.delete_customer(&unused.id).unwrap();
        assert!(msg.contains("Deleted party"), "got {msg}");
        assert!(store
            .list_customers()
            .unwrap()
            .iter()
            .all(|c| c.id != unused.id));

        // Balance blocks deletion; after write-off the history hides it.
        let owing = store.add_customer("Owing", "").unwrap();
        store.seed_opening_credit(&owing.id, 5000, &owner).unwrap();
        assert!(store.delete_customer(&owing.id).is_err());
        store
            .write_off_credit(&owing.id, 0, "clear small balance", &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&owing.id).unwrap(), 0);
        let msg = store.delete_customer(&owing.id).unwrap();
        assert!(msg.contains("hidden"), "got {msg}");
        assert!(store
            .list_customers()
            .unwrap()
            .iter()
            .all(|c| c.id != owing.id));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn khaynjo_template_labels_without_seeds() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let tmpl = store.apply_entity_template("khaynjo_restaurant").unwrap();
        assert_eq!(tmpl.id, "khaynjo_restaurant");
        assert_eq!(store.entity_template_id().unwrap(), "khaynjo_restaurant");
        assert_eq!(tmpl.qty_unit_hint, "");
        assert_eq!(tmpl.lane_declared_label, "Tax invoice");
        assert_eq!(tmpl.lane_owner_label, "Cash memo");
        // No sample rates or parties — owner adds their own.
        assert!(store.list_products(false).unwrap().is_empty());
        assert!(store.list_customers().unwrap().is_empty());
        store.apply_entity_template("khaynjo_restaurant").unwrap();
        assert!(store.list_products(false).unwrap().is_empty());
        // Weight × rate: owner-added kg line uses 0.1 kg step on first tap.
        let mut freight = Product::new_basic(new_id(), "Veg Biryani", Money::from_rupees(40));
        freight.unit_label = "kg".into();
        store.upsert_product(&freight).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&freight);
        assert_eq!(cart.lines[0].qty_milli, 100);
        assert_eq!(
            cart.lines[0].actual_total().paise(),
            freight.price.paise() / 10
        );
        let mut draft = cart.to_sale_draft().unwrap();
        draft.money_lane = MoneyLane::Owner;
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let day = store.today_totals().unwrap();
        assert!(day.owner_lane_paise > 0);
        assert_eq!(day.declared_paise, 0);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn khaynjo_product_has_no_seed_catalogue() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.apply_entity_template("anything").unwrap();
        assert_eq!(store.entity_template_id().unwrap(), "khaynjo_restaurant");
        assert!(store.list_products(false).unwrap().is_empty());
        assert!(store.list_customers().unwrap().is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn dine_in_sale_assigns_bill_no_table_and_receipt() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.apply_entity_template("khaynjo_restaurant").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let dosa = Product::new_basic(new_id(), "Masala Dosa", Money::from_rupees(120));
        store.upsert_product(&dosa).unwrap();
        let table = store.add_table("Window 1").unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&dosa);
        let mut draft = cart.to_sale_draft().unwrap();
        draft.order_type = OrderType::DineIn;
        draft.money_lane = MoneyLane::Owner;
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, Some(&table.id), None, &owner)
            .unwrap();
        assert!(sale.invoice_no.starts_with("INV-"), "{}", sale.invoice_no);
        assert_eq!(sale.order_type, "dine_in");
        assert_eq!(sale.table_id.as_deref(), Some(table.id.as_str()));
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("Masala Dosa"), "{receipt}");
        assert!(receipt.contains("Window 1"), "{receipt}");
        assert!(receipt.contains("Dine-in"), "{receipt}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn bank_posting_aging_period_and_rich_receipt() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.apply_entity_template("khaynjo_restaurant").unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .post_money_movement(MoneyMoveKind::TillToBank, 10_000, "evening deposit", &owner)
            .unwrap();
        assert_eq!(store.bank_balance_paise().unwrap(), 10_000);
        store
            .post_money_movement(MoneyMoveKind::BankOut, 2_000, "office", &owner)
            .unwrap();
        assert_eq!(store.bank_balance_paise().unwrap(), 8_000);

        let mut freight = Product::new_basic(new_id(), "Veg Biryani", Money::from_rupees(40));
        freight.unit_label = "kg".into();
        store.upsert_product(&freight).unwrap();
        let party = store.add_customer_kind("Sumit Int'l", "", "Customer").unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&freight);
        let mut draft = cart.to_sale_draft().unwrap();
        draft.money_lane = MoneyLane::Declared;
        let sale = store
            .finalize_sale(&draft, PayMethod::Credit, None, Some(&party.id), &owner)
            .unwrap();
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        // Customer meta uses the format label (default Name) + party.
        assert!(receipt.contains("Name: Sumit"));
        assert!(receipt.contains("kg") || receipt.contains("0.1"));
        assert!(
            receipt.contains("TAX INVOICE")
                || receipt.contains("Bill type:")
                || receipt.contains("Tax invoice")
        );

        let aging = store.party_aging_report().unwrap();
        assert!(aging.iter().any(|r| r.name.contains("Sumit") && r.balance_paise > 0));
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let books = store.period_books(&today, &today).unwrap();
        assert_eq!(books.sale_count, 1);
        assert!(books.credit_paise > 0);
        let pack = store.books_report_text("today").unwrap();
        assert!(pack.contains("Period books") || pack.contains("Party outstanding"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn customer_advance_then_credit_sale_applies_prepaid() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 120)).unwrap();
        let customer = store.add_customer("Asha", "").unwrap();
        // ₹500 advance, no prior debt.
        store
            .settle_credit(&customer.id, 50_000, PayMethod::Upi, &owner, "")
            .unwrap();
        assert_eq!(store.customer_balance(&customer.id).unwrap(), -50_000);
        let day = store.today_totals().unwrap();
        assert_eq!(day.upi_paise, 50_000);
        assert_eq!(day.revenue_paise, 0);
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(
                &draft,
                PayMethod::Credit,
                None,
                Some(&customer.id),
                &owner,
            )
            .unwrap();
        // ₹120 sale consumed from advance → ₹380 held.
        assert_eq!(store.customer_balance(&customer.id).unwrap(), -38_000);
        // Overpay settle on someone who owes: seed debt then pay more.
        let owing = store.add_customer("Ravi", "").unwrap();
        store
            .seed_opening_credit(&owing.id, 20_000, &owner)
            .unwrap();
        store
            .settle_credit(&owing.id, 30_000, PayMethod::Cash, &owner, "")
            .unwrap();
        assert_eq!(store.customer_balance(&owing.id).unwrap(), -10_000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn extra_tills_are_a_shop_switch_not_a_role() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_device_role("server").unwrap();
        assert!(!store.extra_tills_allowed().unwrap());
        store.set_extra_tills_allowed(true, &owner).unwrap();
        assert!(store.extra_tills_allowed().unwrap());
        store.set_extra_tills_allowed(false, &owner).unwrap();
        assert!(!store.extra_tills_allowed().unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn unpaired_client_cannot_finalize() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // A terminal's catalogue arrives from the Server, so stock the menu
        // before this device becomes a Client.
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        store.set_device_role("client").unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        assert!(store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .is_err());
        store
            .set_client_device_pairing("http://127.0.0.1:7847", "device-token")
            .unwrap();
        assert!(store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .is_ok());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn client_resume_ok_needs_url_and_token() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.set_device_role("client").unwrap();
        assert!(!store.client_resume_ok().unwrap());
        // Half-paired: flag on, credentials missing — resume heals to unpaired.
        store
            .conn
            .execute(
                "INSERT INTO meta(key, value) VALUES('client_paired', '1')
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [],
            )
            .unwrap();
        assert!(
            !store.client_resume_ok().unwrap(),
            "half-paired must heal to unpaired"
        );
        assert!(!store.client_paired().unwrap());
        store
            .set_client_device_pairing("http://127.0.0.1:7847", "device-token")
            .unwrap();
        assert!(store.client_resume_ok().unwrap());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn backup_restore_preserves_sale_on_reopen() {
        let path = temp_db();
        let backup = path.with_extension("bak.sqlite3");
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        store.backup_to(&backup).unwrap();
        drop(store);
        let restored_path = path.with_extension("restored.sqlite3");
        std::fs::copy(&backup, &restored_path).unwrap();
        let store2 = Store::open_path(&restored_path).unwrap();
        assert_eq!(store2.today_totals().unwrap().sale_count, 1);
        assert!(store2.get_sale(&sale.id).unwrap().is_some());
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(backup);
        let _ = std::fs::remove_file(restored_path);
    }

    #[test]
    fn mix_pay_cash_upi_card_and_expense_report() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 30)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale_tenders(
                &draft,
                &[
                    (PayMethod::Cash, 1000),
                    (PayMethod::Upi, 1000),
                    (PayMethod::Card, 1000),
                ],
                None,
                None,
                &owner,
            )
            .unwrap();
        assert_eq!(sale.pay_method, "split");
        store
            .add_expense(500, "milk", "morning", &owner)
            .unwrap();
        let report = store.ops_report_today().unwrap();
        assert_eq!(report.day.cash_paise, 1000);
        assert_eq!(report.day.upi_paise, 1000);
        assert_eq!(report.day.card_paise, 1000);
        assert_eq!(report.expenses_paise, 500);
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("Cash ₹10.00"), "{receipt}");
        assert!(receipt.contains("UPI ₹10.00"), "{receipt}");
        assert!(receipt.contains("Card ₹10.00"), "{receipt}");
        assert!(!receipt.contains("\nSplit\n"), "{receipt}");

        let err = store
            .finalize_sale_tenders(
                &draft,
                &[(PayMethod::Cash, 500), (PayMethod::Upi, 500)],
                None,
                None,
                &owner,
            )
            .unwrap_err();
        assert!(err.contains("must equal bill"), "{err}");
        assert_eq!(store.recent_sales(10).unwrap().len(), 1);

        // Part cash, rest on credit (khata).
        let customer = store.add_customer("Geeta", "").unwrap();
        let mut cart2 = Cart::default();
        cart2.add_or_bump(&p);
        let draft2 = cart2.to_sale_draft().unwrap();
        let sale2 = store
            .finalize_sale_tenders(
                &draft2,
                &[(PayMethod::Cash, 1000), (PayMethod::Credit, 2000)],
                None,
                Some(&customer.id),
                &owner,
            )
            .unwrap();
        assert_eq!(sale2.pay_method, "split");
        assert_eq!(store.customer_balance(&customer.id).unwrap(), 2000);
        let day = store.today_totals().unwrap();
        assert_eq!(day.credit_paise, 2000);
        let _ = std::fs::remove_file(path);
    }

    /// Names on screen are only what the owner saved: nothing is written
    /// for them, and the "My business" placeholder older books hold reads as
    /// never saved. Reports still have a name to print.
    #[test]
    fn only_names_the_owner_saved_show() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert_eq!(store.meta_get("org_name").unwrap().unwrap_or_default(), "");
        assert_eq!(store.saved_org_name().unwrap(), "");
        store.meta_set("org_name", DEFAULT_ORG_NAME).unwrap();
        assert_eq!(store.saved_org_name().unwrap(), "");
        store.set_venue_title("Demo Kitchen").unwrap();
        assert_eq!(store.org_name().unwrap(), "Demo Kitchen", "reports fall back to the shop's name");
        store.meta_set("venue_title", "Server af76697b").unwrap();
        assert_eq!(store.venue_title().unwrap(), "");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn branch_seed_and_switch() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let branches = store.list_branches().unwrap();
        assert_eq!(branches.len(), 1);
        assert_eq!(branches[0].name, "Main");
        assert!(branches[0].is_this_device);
        assert_eq!(store.active_branch_id().unwrap(), branches[0].id);
        assert_eq!(store.org_name().unwrap(), DEFAULT_ORG_NAME);
        assert_eq!(store.saved_org_name().unwrap(), "");
        store.set_org_name("Kumkaj Chai Co").unwrap();
        assert_eq!(store.org_name().unwrap(), "Kumkaj Chai Co");
        assert_eq!(store.saved_org_name().unwrap(), "Kumkaj Chai Co");
        assert!(!store.org_id().unwrap().is_empty());

        let second = store.add_branch("MG Road", "mg02").unwrap();
        assert_eq!(second.code, "MG02");
        assert!(!second.is_this_device);
        assert_eq!(store.list_branches().unwrap().len(), 2);
        assert!(store.add_branch("mg road", "").is_err());

        // Items belong to the branch that created them.
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        assert_eq!(store.list_products(false).unwrap().len(), 1);
        store.set_active_branch_id(&second.id).unwrap();
        assert!(store.list_products(false).unwrap().is_empty());
        store.upsert_product(&test_product("Filter coffee", 25)).unwrap();
        let only = store.list_products(false).unwrap();
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].name, "Filter coffee");
        assert_eq!(only[0].branch_id, second.id);
        store.set_active_branch_id(&branches[0].id).unwrap();
        assert_eq!(store.list_products(false).unwrap()[0].name, "Tea");

        store.rename_branch(&second.id, "MG Road 2").unwrap();
        assert!(store
            .list_branches()
            .unwrap()
            .iter()
            .any(|b| b.name == "MG Road 2"));
        assert!(store.set_active_branch_id("nope").is_err());
        let _ = std::fs::remove_file(path);
    }

    /// Published baseline: fresh books are current schema and reopen without rewrite.
    #[test]
    fn fresh_db_is_schema_one_with_books_spine() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(
            store.meta_get("schema_version").unwrap().unwrap(),
            SCHEMA_VERSION.to_string()
        );
        assert_eq!(store.meta_get("app").unwrap().as_deref(), Some(APP_MARK));
        assert_eq!(store.fiscal_settings().unwrap().country_code, "IN");
        assert_eq!(store.list_tax_rates().unwrap().len(), 5);
        let branch = store.active_branch().unwrap();
        assert_eq!(branch.name, "Main");
        assert!(branch.is_this_device);
        // Kitchen stations stay empty until the owner adds them (KHAYNJO.md §4).
        assert!(store.list_stations().unwrap().is_empty());
        let tables = store.list_tables().unwrap();
        assert_eq!(tables.len(), 48, "T1..T24 + Parcel P1..P24");
        assert_eq!(
            tables.iter().filter(|t| t.name.starts_with('T') && t.area.is_empty()).count(),
            24,
            "T1..T24 in the main floor"
        );
        assert_eq!(
            tables
                .iter()
                .filter(|t| t.area == "Parcel" && t.name.starts_with('P'))
                .count(),
            24,
            "P1..P24 in Parcel"
        );
        assert!(store.list_units().unwrap().iter().any(|u| u.code == "kg"));

        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        assert_eq!(p.branch_id, branch.id);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert!(!sale.user_at.is_empty());
        assert!(!sale.device_at.is_empty());
        assert!(sale.server_at.is_empty());
        store.add_expense(500, "milk", "", &owner).unwrap();
        assert_eq!(store.today_totals().unwrap().sale_count, 1);
        assert_eq!(store.today_expenses_total().unwrap(), (1, 500));
        let _ = std::fs::remove_file(path);
    }

    /// Newer Khaynjo must never be "fixed" by writing an older schema over the file.
    #[test]
    fn refuses_books_written_by_newer_khaynjo() {
        let path = temp_db();
        {
            let store = Store::open_path(&path).unwrap();
            store.meta_set("schema_version", "99").unwrap();
            store
                .conn
                .execute_batch("PRAGMA user_version = 99")
                .unwrap();
        }
        migrated_paths().lock().unwrap().remove(&path);
        let err = Store::open_path(&path).err().expect("must refuse newer schema");
        assert!(
            err.contains("newer Khaynjo") && err.contains("schema 99"),
            "unexpected open error: {err}"
        );
        assert!(
            err.contains("were not changed"),
            "refusal must promise the file was left alone: {err}"
        );
        // On-disk version must still be the future one (no pin-down).
        let conn = Connection::open(&path).unwrap();
        let meta: String = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(meta, "99");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    /// A sale written under schema 1 must survive the upgrade to schema 2.
    #[test]
    fn schema_one_sale_survives_reopen() {
        let path = temp_db();
        let (sale_id, invoice) = {
            let store = Store::open_path(&path).unwrap();
            // Pretend an older install left schema 1 books (no sync_inbox yet).
            store.meta_set("schema_version", "1").unwrap();
            store
                .conn
                .execute_batch("PRAGMA user_version = 1; DROP TABLE IF EXISTS sync_inbox;")
                .unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store.upsert_product(&test_product("Idli", 40)).unwrap();
            let p = store.list_products(false).unwrap().remove(0);
            let mut cart = Cart::default();
            cart.add_or_bump(&p);
            let sale = store
                .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
                .unwrap();
            (sale.id, sale.invoice_no)
        };
        migrated_paths().lock().unwrap().remove(&path);
        let store = Store::open_path(&path).unwrap();
        assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
        let sale = store.get_sale(&sale_id).unwrap().expect("sale must remain");
        assert_eq!(sale.invoice_no, invoice);
        assert_eq!(store.sale_lines(&sale_id).unwrap().len(), 1);
        // Schema 2 inbox exists after migrate_1_to_2.
        let inbox: i64 = store
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='sync_inbox'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(inbox, 1);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    #[test]
    fn check_backup_refuses_newer_schema() {
        let path = temp_db();
        let backup = path.with_extension("newer.sqlite3");
        {
            let store = Store::open_path(&path).unwrap();
            store.backup_to(&backup).unwrap();
        }
        {
            let conn = Connection::open(&backup).unwrap();
            conn.execute(
                "INSERT OR REPLACE INTO meta(key, value) VALUES('schema_version', '50')",
                [],
            )
            .unwrap();
        }
        let err = check_backup_file(&backup).expect_err("newer backup must be refused");
        assert!(err.contains("newer Khaynjo") && err.contains("schema 50"), "{err}");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&backup);
    }

    #[test]
    fn category_station_on_product() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        // No categories are seeded: a general shop names its own.
        assert!(store.list_categories().unwrap().is_empty());
        assert!(store.list_stations().unwrap().is_empty());
        let starters = store.add_category("Starters").unwrap();
        assert_eq!(starters.sort_order, 0);
        let tandoor = store.add_station("Tandoor").unwrap();
        assert!(store.add_category("  ").is_err());
        assert!(store.add_station("").is_err());
        // The same name twice would be two kitchens nobody can tell apart.
        // Case-sensitive: only surrounding spaces are ignored.
        assert!(store.add_station("Tandoor").is_err());
        assert!(store.add_station("  Tandoor ").is_err());
        // Tables too: KOTs, bills and the Floor name them.
        let d1 = store.add_table("D1").unwrap();
        let d2 = store.add_table("D2").unwrap();
        assert!(store.add_table(" D1 ").is_err());
        assert!(store.rename_table(&d2.id, "D1").is_err());
        store.rename_table(&d1.id, "D1").unwrap();
        // A different case is a different name.
        store.add_table("d1").unwrap();

        let mut p = test_product("Paneer tikka", 220);
        p.category_id = starters.id.clone();
        p.station_id = tandoor.id.clone();
        p.tax_bps = 500;
        p.stock_qty = 12;
        p.set_modifiers(&[ModifierOption {
            name: "Extra spicy".into(),
            price_paise: 0,
            group: String::new(),
        }]);
        store.upsert_product(&p).unwrap();

        let loaded = store.get_product(&p.id).unwrap().unwrap();
        assert_eq!(loaded.category_id, starters.id);
        assert_eq!(loaded.station_id, tandoor.id);
        assert_eq!(loaded.tax_bps, 500);
        assert_eq!(loaded.stock_qty, 12);
        assert!(loaded.tracks_stock());
        assert_eq!(loaded.modifiers().len(), 1);
        assert_eq!(loaded.branch_id, store.active_branch_id().unwrap());
        assert_eq!(store.list_products_in_category(&starters.id).unwrap().len(), 1);
        // Legacy items stay untracked and uncategorised.
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let tea = store
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|x| x.name == "Tea")
            .unwrap();
        assert_eq!(tea.stock_qty, STOCK_UNTRACKED);
        assert!(!tea.tracks_stock());
        assert!(tea.in_stock());
        assert!(tea.category_id.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn stock_purchase_adjust_and_sale_decrement() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut samosa = test_product("Samosa", 15);
        samosa.stock_qty = 10;
        store.upsert_product(&samosa).unwrap();
        let untracked = test_product("Tea", 10);
        store.upsert_product(&untracked).unwrap();

        // Wastage down, refuse going negative.
        assert_eq!(
            store
                .adjust_stock(&samosa.id, -3, "wastage", "dropped tray", &owner)
                .unwrap(),
            7
        );
        assert!(store
            .adjust_stock(&samosa.id, -100, "wastage", "", &owner)
            .unwrap_err()
            .contains("Not enough stock"));
        assert!(store.adjust_stock(&samosa.id, 0, "adjust", "", &owner).is_err());

        // Goods received raises stock and records the bill.
        let purchase = store
            .record_purchase(
                "Sharma Foods",
                &[(samosa.id.clone(), 5_000, 800)],
                "morning delivery",
                &owner,
            )
            .unwrap();
        assert_eq!(purchase.total_paise, 4000);
        assert_eq!(purchase.lines.len(), 1);
        assert_eq!(store.get_product(&samosa.id).unwrap().unwrap().stock_qty, 12);
        assert_eq!(store.list_purchases(10).unwrap()[0].id, purchase.id);
        assert!(store.record_purchase("X", &[], "", &owner).is_err());

        // Selling decrements tracked items only.
        let mut cart = Cart::default();
        let tracked = store.get_product(&samosa.id).unwrap().unwrap();
        cart.add_or_bump(&tracked);
        cart.add_or_bump(&tracked);
        cart.add_or_bump(&untracked);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(store.get_product(&samosa.id).unwrap().unwrap().stock_qty, 10);
        assert_eq!(
            store.get_product(&untracked.id).unwrap().unwrap().stock_qty,
            STOCK_UNTRACKED
        );

        let low = store.list_low_stock(10).unwrap();
        assert_eq!(low.len(), 1, "untracked items never show as low stock");
        assert_eq!(low[0].id, samosa.id);
        assert!(store.list_low_stock(9).unwrap().is_empty());

        let moves = store.list_stock_movements(20).unwrap();
        let reasons: Vec<&str> = moves.iter().map(|m| m.reason.as_str()).collect();
        assert!(reasons.contains(&"sale"));
        assert!(reasons.contains(&"purchase"));
        assert!(reasons.contains(&"wastage"));
        let sale_move = moves.iter().find(|m| m.reason == "sale").unwrap();
        assert_eq!(sale_move.delta_qty, -2);
        assert_eq!(sale_move.product_name, "Samosa");
        assert!(!sale_move.ref_id.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tax_extracted_on_sale() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // ₹105 quoted tax inclusive at 5% → ₹5 of tax sits inside the bill.
        let mut thali = test_product("Thali", 105);
        thali.tax_bps = 500;
        store.upsert_product(&thali).unwrap();
        let mut chutney = test_product("Chutney", 20);
        chutney.tax_bps = 0;
        store.upsert_product(&chutney).unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        cart.add_or_bump(&chutney);
        cart.set_order_type(OrderType::Takeaway);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, 12_500, "tax never inflates the bill");
        assert_eq!(sale.lines_total_paise, 12_500);
        assert_eq!(sale.tax_paise, 500);
        assert_eq!(sale.order_type(), OrderType::Takeaway);
        assert_eq!(sale.branch_id, store.active_branch_id().unwrap());

        let loaded = store.get_sale(&sale.id).unwrap().unwrap();
        assert_eq!(loaded.tax_paise, 500);
        assert_eq!(loaded.order_type, "takeaway");
        let totals = store.today_totals().unwrap();
        assert_eq!(totals.revenue_paise, 12_500);
        assert_eq!(totals.tax_paise, 500);
        assert_eq!(sale.net_paise, 12_000);
        assert_eq!(sale.tax_pricing(), TaxPricing::InsidePrice);
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("(GST inclusive)"), "{receipt}");
        assert!(receipt.contains("Taxable value "), "{receipt}");

        // Finalizing queues a durable sale event (catalog upserts may also be pending).
        let pending = store.list_pending_outbox(10_000).unwrap();
        let sale_ev = pending
            .iter()
            .find(|(_, _, ty, _)| ty == "sale.finalize")
            .expect("sale.finalize outbox row");
        assert!(sale.user_at.trim().len() >= 10, "user_at={}", sale.user_at);
        assert!(sale.device_at.trim().len() >= 10, "device_at={}", sale.device_at);
        assert!(sale.server_at.is_empty());
        store.mark_outbox_synced(&sale_ev.0).unwrap();
        assert!(store
            .list_pending_outbox(20)
            .unwrap()
            .iter()
            .all(|(_, _, ty, _)| ty != "sale.finalize"));
        let synced = store.get_sale(&sale.id).unwrap().unwrap();
        assert!(
            !synced.server_at.is_empty(),
            "cloud drain should stamp server_at"
        );
        // Drain remaining catalog events so the day.close assertion is clean.
        for (id, _, _, _) in store.list_pending_outbox(10_000).unwrap() {
            store.mark_outbox_synced(&id).unwrap();
        }
        store.enqueue_outbox("day.close", "{}").unwrap();
        assert_eq!(store.list_pending_outbox(10).unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn inclusive_tax_unchanged_total() {
        // India is the default pack: the quoted price is the charged price.
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let fiscal_settings = store.fiscal_settings().unwrap();
        assert_eq!(fiscal_settings.country_code, "IN");
        assert_eq!(fiscal_settings.tax_pricing, TaxPricing::InsidePrice);
        assert_eq!(fiscal_settings.tax_label(), "GST");
        assert_eq!(fiscal_settings.business_id_label, "GSTIN");

        // The pack seeds the Indian slab rates on this branch.
        let rates = store.list_tax_rates().unwrap();
        assert_eq!(rates.len(), 5);
        let eighteen = rates.iter().find(|r| r.bps == 1_800).unwrap().clone();
        assert_eq!(eighteen.percent_label(), "18%");

        let mut thali = test_product("Thali", 118);
        store.upsert_product(&thali).unwrap();
        store.set_product_tax_rate(&thali.id, &eighteen.id).unwrap();
        thali = store.get_product(&thali.id).unwrap().unwrap();
        assert_eq!(thali.tax_bps, 1_800);
        assert_eq!(thali.tax_rate_id, eighteen.id);

        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let draft = cart.to_sale_draft().unwrap();
        assert_eq!(store.preview_sale_total(&draft).unwrap(), 11_800);
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(sale.total_paise, 11_800, "inclusive tax never moves a bill");
        assert_eq!(sale.tax_paise, 1_800);
        assert_eq!(sale.net_paise, 10_000);
        assert_eq!(sale.tax_pricing, "inclusive");
        assert_eq!(sale.tax_label, "GST");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn apply_country_pack_gb_sets_vat_inclusive() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let settings = store.apply_country_pack("gb").unwrap();
        assert_eq!(settings.country_code, "GB");
        assert_eq!(settings.tax_label, "VAT");
        assert_eq!(settings.tax_pricing, TaxPricing::InsidePrice);
        assert_eq!(settings.business_id_label, "VAT number");
        assert_eq!(settings.digital_pay_label, "Bank transfer");
        assert_eq!(settings.date_order, "dmy");
        // The pack moves currency/language too, and survives a reopen.
        assert_eq!(store.locale_settings().unwrap().currency, "GBP");
        assert_eq!(store.fiscal_settings().unwrap(), settings);

        // India's slabs are retired by the switch; the UK ones take over.
        let bps: Vec<i64> = store.list_tax_rates().unwrap().iter().map(|r| r.bps).collect();
        assert_eq!(bps, vec![0, 500, 2_000]);

        // A rate an item still uses is never retired, even when the new
        // country does not ship it.
        let mut curry = test_product("Curry", 100);
        curry.tax_bps = 2_000;
        store.upsert_product(&curry).unwrap();
        let twenty = store
            .list_tax_rates()
            .unwrap()
            .into_iter()
            .find(|r| r.bps == 2_000)
            .unwrap();
        store.set_product_tax_rate(&curry.id, &twenty.id).unwrap();
        store.apply_country_pack("IN").unwrap();
        let after = store.list_tax_rates().unwrap();
        assert!(after.iter().any(|r| r.id == twenty.id), "in-use rate kept");
        assert!(after.iter().any(|r| r.bps == 2_800), "IN 28% seeded");
        assert_eq!(store.locale_settings().unwrap().currency, "INR");
        assert!(store.apply_country_pack("ZZ").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn exclusive_tax_increases_sale_total() {
        // UAE quotes net prices and adds 5% VAT at the till.
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let settings = store.apply_country_pack("AE").unwrap();
        assert_eq!(settings.tax_pricing, TaxPricing::AddedAtTill);
        assert_eq!(settings.business_id_label, "TRN");
        // The AE pack picks Arabic; this test reads the English bill words.
        let mut loc = store.locale_settings().unwrap();
        loc.language = "en".into();
        store.set_locale_settings(&loc).unwrap();

        let mut shawarma = test_product("Shawarma", 100);
        shawarma.tax_bps = 500;
        store.upsert_product(&shawarma).unwrap();
        let mut water = test_product("Water", 20);
        water.tax_bps = 0;
        store.upsert_product(&water).unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump(&shawarma);
        cart.add_or_bump(&water);
        let draft = cart.to_sale_draft().unwrap();
        draft.assert_balanced().unwrap();
        assert_eq!(draft.total_paise, 12_000, "cart quotes net prices");
        assert_eq!(store.preview_sale_total(&draft).unwrap(), 12_500);

        let sale = store
            .finalize_sale(&draft, PayMethod::Card, None, None, &owner)
            .unwrap();
        assert_eq!(sale.tax_paise, 500);
        assert_eq!(sale.total_paise, 12_500, "exclusive tax is added on top");
        assert_eq!(sale.net_paise, 12_000);
        assert_eq!(sale.lines_total_paise, 12_000);
        assert_eq!(sale.tax_pricing, "exclusive");

        // The payment row, the day totals and the receipt all follow the
        // taxed figure — not the price the seller quoted.
        let totals = store.today_totals().unwrap();
        assert_eq!(totals.revenue_paise, 12_500);
        assert_eq!(totals.card_paise, 12_500);
        assert_eq!(store.ops_report_today().unwrap().day.card_paise, 12_500);
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(
            receipt.contains("Subtotal") || receipt.contains("Sub Total") || receipt.contains("Sub total"),
            "{receipt}"
        );
        assert!(receipt.contains("VAT"), "{receipt}");
        assert!(!receipt.contains("Incl."), "{receipt}");
        let _ = std::fs::remove_file(path);
    }

    /// A paid bill's totals where the owner placed them: Sub total and the
    /// paid total under Amount with their captions under Price, Total qty
    /// under Qty — and the tax line follows Sub total, so the amounts of the
    /// bill stay in one column.
    #[test]
    fn a_settled_bill_prints_its_totals_where_the_owner_placed_them() {
        use crate::print_share::{BillItemCol, BillTotalCaption};
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.apply_country_pack("AE").unwrap();
        // The AE pack picks Arabic; this test reads the English bill words.
        let mut loc = store.locale_settings().unwrap();
        loc.language = "en".into();
        store.set_locale_settings(&loc).unwrap();
        let mut shawarma = test_product("Shawarma", 100);
        shawarma.tax_bps = 500;
        store.upsert_product(&shawarma).unwrap();
        let mut water = test_product("Water", 20);
        water.tax_bps = 0;
        store.upsert_product(&water).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&shawarma);
        cart.add_or_bump(&water);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store.finalize_sale(&draft, PayMethod::Card, None, None, &owner).unwrap();
        assert_eq!((sale.net_paise, sale.tax_paise, sale.total_paise), (12_000, 500, 12_500));

        let plain = |store: &Store| crate::print_share::strip_kot_style_marks(&store.format_receipt_text(&sale.id).unwrap());
        // As it always printed: every total on its own line.
        let before = plain(&store);
        let own: Vec<&str> = before.lines().filter(|l| l.contains("Sub Total") || l.starts_with("Total")).collect();
        assert_eq!(own.len(), 3, "Total Qty, Sub Total and Total lines:\n{before}");
        assert!(own.iter().all(|l| !l.contains('\t')), "{own:?}");

        let mut fmt = store.bill_slip_format().unwrap();
        fmt.total_qty_place.set_number_col(Some(BillItemCol::Qty));
        fmt.total_qty_place.set_caption_place(BillTotalCaption::Hidden);
        for place in [&mut fmt.total_subtotal_place, &mut fmt.total_grand_place] {
            place.set_number_col(Some(BillItemCol::Amount));
            place.set_caption_place(BillTotalCaption::Under(BillItemCol::Price));
        }
        store.set_bill_slip_format(&fmt).unwrap();
        let receipt = plain(&store);
        let rows: Vec<Vec<&str>> = receipt
            .lines()
            .filter(|l| l.starts_with('\t'))
            .map(|l| l.split('\t').collect())
            .collect();
        // Item | Qty | Price | Amount.
        assert_eq!(rows.len(), 3, "three rows on the item columns:\n{receipt}");
        assert_eq!(rows[0][..3], ["", "2", "Sub Total"], "{receipt}");
        assert!(rows[0][3].contains("120.00"), "{receipt}");
        assert_eq!(rows[1][..2], ["", ""], "{receipt}");
        assert!(rows[1][2].contains("VAT") && rows[1][3].contains("5.00"), "the tax follows Sub total:\n{receipt}");
        assert_eq!(rows[2][..3], ["", "", "Total"], "{receipt}");
        assert!(rows[2][3].contains("125.00"), "{receipt}");
        // The same lines otherwise: nothing else moved or went missing.
        let rest = |text: &str| {
            text.lines()
                .filter(|l| !l.starts_with('\t') && !l.contains("Sub Total") && !l.starts_with("Total") && !l.starts_with("VAT"))
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(rest(&receipt), rest(&before));
        let _ = std::fs::remove_file(path);
    }

    /// A settled bill keeps the order of its Total lines: the totals, how
    /// it was paid, the cash handed over, the tip — with every total on its
    /// own line and with the totals under the item columns alike. (Lines
    /// print grouped by their bill line, so the cashier is not among them.)
    #[test]
    fn a_settled_bill_keeps_its_line_order() {
        use crate::print_share::BillItemCol;
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut tea = test_product("Tea", 20);
        tea.tax_bps = 0;
        store.upsert_product(&tea).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&tea);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store.finalize_sale(&draft, PayMethod::Cash, None, None, &owner).unwrap();
        store.record_settlement(&sale.id, 5_000, 3_000, 500, "cash", &owner).unwrap();

        let order = |store: &Store| {
            let text = crate::print_share::strip_kot_style_marks(&store.format_receipt_text(&sale.id).unwrap());
            let at = |what: &str, found: &dyn Fn(&str) -> bool| {
                text.lines().position(found).unwrap_or_else(|| panic!("no {what} line:\n{text}"))
            };
            let lines = [
                at("Total Qty", &|l| l.contains("Total Qty")),
                at("Total", &|l| l.contains("Total") && l.contains("20.00")),
                at("pay method", &|l| l.trim() == "Cash"),
                at("Paid", &|l| l.contains("Paid ") && l.contains("Change")),
                at("Tip", &|l| l.contains("Tip ")),
            ];
            (lines, text)
        };
        let ([qty, grand, pay, paid, tip], text) = order(&store);
        assert!(qty < grand && grand < pay && pay < paid && paid < tip, "{text}");

        // Totals under the item columns share one row; the rest stays put.
        let mut fmt = store.bill_slip_format().unwrap();
        fmt.total_qty_place.set_number_col(Some(BillItemCol::Qty));
        fmt.total_grand_place.set_number_col(Some(BillItemCol::Amount));
        store.set_bill_slip_format(&fmt).unwrap();
        let ([qty, grand, pay, paid, tip], text) = order(&store);
        assert!(qty == grand && grand < pay && pay < paid && paid < tip, "{text}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn exclusive_tax_credit_sale_owes_the_taxed_total() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.apply_country_pack("US").unwrap();
        // US ships no rate at all — the seller enters the one they collect.
        assert!(store.list_tax_rates().unwrap().is_empty());
        let rate = store.resolve_tax_rate("8.25").unwrap().unwrap();
        assert_eq!(rate.bps, 825);

        let mut burger = test_product("Burger", 20);
        store.upsert_product(&burger).unwrap();
        store.set_product_tax_rate(&burger.id, &rate.id).unwrap();
        burger = store.get_product(&burger.id).unwrap().unwrap();

        let customer = store.find_or_create_customer("Dana").unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&burger);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(
                &draft,
                PayMethod::Credit,
                None,
                Some(&customer.id),
                &owner,
            )
            .unwrap();
        assert_eq!(sale.tax_paise, 165);
        assert_eq!(sale.total_paise, 2_165);
        assert_eq!(store.customer_balance(&customer.id).unwrap(), 2_165);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn optional_service_charge_rides_on_top_of_the_lines() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // Off by default: no country pack invents a service charge.
        assert_eq!(store.fiscal_settings().unwrap().service_charge_bps, 0);
        store.set_service_charge_bps(1_000).unwrap();
        store.upsert_product(&test_product("Thali", 100)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        // Split pay and the Sell strip both price off the preview, so it has
        // to carry the service charge too.
        assert_eq!(store.preview_sale_total(&draft).unwrap(), 11_000);
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(sale.service_paise, 1_000);
        assert_eq!(sale.total_paise, 11_000);
        assert_eq!(store.get_sale(&sale.id).unwrap().unwrap().service_paise, 1_000);
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("Service ₹10.00"), "{receipt}");
        assert!(receipt.contains("Total ₹110.00"), "{receipt}");

        // The house rule outlives a country switch, and turning it off leaves
        // the next bill at the quoted price.
        assert_eq!(store.apply_country_pack("US").unwrap().service_charge_bps, 1_000);
        store.set_service_charge_bps(0).unwrap();
        let plain = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(plain.service_paise, 0);
        assert_eq!(plain.total_paise, 10_000);
        assert!(!store
            .format_receipt_text(&plain.id)
            .unwrap()
            .contains("Service"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn apply_country_pack_de_sets_comma_decimal() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // India writes 1,234.50; Germany writes 1.234,50.
        assert_eq!(store.fiscal_settings().unwrap().decimal_sep, ".");
        assert_eq!(store.fiscal_settings().unwrap().thousands_sep, ",");
        let settings = store.apply_country_pack("de").unwrap();
        assert_eq!(settings.decimal_sep, ",");
        assert_eq!(settings.thousands_sep, ".");
        assert_eq!(store.fiscal_settings().unwrap(), settings);

        store.upsert_product(&test_product("Brezel", 1_234)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("€1.234,00"), "{receipt}");
        assert!(store.day_close_summary().unwrap().contains("€1.234,00"));

        // A grouping space is a real choice, so it must survive the round
        // trip through meta rather than being trimmed away to nothing.
        let fr = store.apply_country_pack("FR").unwrap();
        assert_eq!(fr.thousands_sep, " ");
        assert_eq!(store.fiscal_settings().unwrap().thousands_sep, " ");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn receipt_shows_digital_pay_label_for_br_pix() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.apply_country_pack("BR").unwrap();
        store.upsert_product(&test_product("Pastel", 12)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        // Same `upi` tender in storage, printed as the local rail.
        let sale = store
            .finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
            .unwrap();
        assert_eq!(sale.pay_method, "upi");
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("Pix"), "{receipt}");
        assert!(!receipt.contains("UPI"), "{receipt}");
        assert!(store.day_close_summary().unwrap().contains("Pix:"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tax_split_india_cgst_sgst_on_receipt() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_business_tax_id("29ABCDE1234F1Z5").unwrap();
        let mut biryani = test_product("Biryani", 118);
        biryani.tax_bps = 1_800;
        store.upsert_product(&biryani).unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump(&biryani);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
            .unwrap();
        assert_eq!(sale.tax_paise, 1_800);
        let receipt = store.format_receipt_text(&sale.id).unwrap();
        assert!(receipt.contains("GSTIN 29ABCDE1234F1Z5"), "{receipt}");
        assert!(receipt.contains("CGST"), "{receipt}");
        assert!(receipt.contains("SGST"), "{receipt}");
        assert!(receipt.contains("UPI"), "{receipt}");

        // Halves must add back to the GST charged.
        let halves = store.fiscal_settings().unwrap().tax_components(1_800);
        assert_eq!(halves, vec![("CGST", 900), ("SGST", 900)]);

        // Other countries print one tax line.
        store.apply_country_pack("SG").unwrap();
        assert!(store
            .fiscal_settings()
            .unwrap()
            .tax_components(900)
            .is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tax_pricing_override_keeps_the_country_pack() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.apply_country_pack("GB").unwrap();
        store.set_tax_pricing(TaxPricing::AddedAtTill).unwrap();
        let settings = store.fiscal_settings().unwrap();
        assert_eq!(settings.country_code, "GB", "country is unchanged");
        assert_eq!(settings.tax_label, "VAT");
        assert_eq!(settings.tax_pricing, TaxPricing::AddedAtTill);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn typed_tax_resolves_to_a_named_rate() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        // Seeded Indian slabs match by code, by name and by percent.
        assert_eq!(store.resolve_tax_rate("18").unwrap().unwrap().bps, 1_800);
        assert_eq!(store.resolve_tax_rate("18%").unwrap().unwrap().bps, 1_800);
        assert_eq!(
            store.resolve_tax_rate("gst 12%").unwrap().unwrap().bps,
            1_200
        );
        assert!(store.resolve_tax_rate("  ").unwrap().is_none());
        // An unseen percent is created once and reused after that.
        let created = store.resolve_tax_rate("7.5").unwrap().unwrap();
        assert_eq!(created.bps, 750);
        assert_eq!(created.name, "GST 7.5%");
        assert_eq!(store.resolve_tax_rate("7.5").unwrap().unwrap().id, created.id);
        assert!(store.resolve_tax_rate("bogus").is_err());
        assert!(store.resolve_tax_rate("140").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn inclusive_sale_stores_net_and_tax_pricing() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert_eq!(
            store.meta_get("schema_version").unwrap().unwrap(),
            SCHEMA_VERSION.to_string()
        );
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut tea = test_product("Tea", 105);
        tea.tax_bps = 500;
        store.upsert_product(&tea).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&tea);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let sale = store.recent_sales(1).unwrap().remove(0);
        assert_eq!(sale.total_paise, 10_500);
        assert_eq!(sale.tax_paise, 500);
        assert_eq!(sale.net_paise, 10_000);
        assert_eq!(sale.tax_pricing(), TaxPricing::InsidePrice);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn branch_snapshot_import_consolidated() {
        let main_path = temp_db();
        let remote_path = temp_db();
        let main = Store::open_path(&main_path).unwrap();
        let remote = Store::open_path(&remote_path).unwrap();

        // Remote outlet: rename its own branch, sell ₹60 cash.
        let remote_branch = remote.list_branches().unwrap().remove(0);
        remote.rename_branch(&remote_branch.id, "MG Road").unwrap();
        let remote_owner = remote.list_staff().unwrap().into_iter().next().unwrap();
        remote.upsert_product(&test_product("Dosa", 60)).unwrap();
        let rp = remote.list_products(false).unwrap().remove(0);
        let mut rcart = Cart::default();
        rcart.add_or_bump(&rp);
        let rdraft = rcart.to_sale_draft().unwrap();
        remote
            .finalize_sale(&rdraft, PayMethod::Cash, None, None, &remote_owner)
            .unwrap();
        let snapshot_json = remote.export_branch_snapshot_json().unwrap();
        let snapshot = BranchSnapshot::from_json(&snapshot_json).unwrap();
        assert_eq!(snapshot.branch_name, "MG Road");
        assert_eq!(snapshot.totals.revenue_paise, 6000);
        assert!(!snapshot.exported_at.is_empty());

        // Main outlet: sell ₹40 UPI, then import the remote day.
        let owner = main.list_staff().unwrap().into_iter().next().unwrap();
        main.upsert_product(&test_product("Tea", 40)).unwrap();
        let p = main.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        main.finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
            .unwrap();

        assert!(main.import_branch_snapshot("not json").is_err());
        assert!(main
            .import_branch_snapshot(&main.export_branch_snapshot_json().unwrap())
            .unwrap_err()
            .contains("own branch"));
        let imported = main.import_branch_snapshot(&snapshot_json).unwrap();
        assert_eq!(imported.name, "MG Road");
        assert!(!imported.is_this_device);
        assert!(!imported.last_sync_at.is_empty());
        assert_eq!(main.list_branches().unwrap().len(), 2);
        // Re-importing updates the same row rather than adding a branch.
        main.import_branch_snapshot(&snapshot_json).unwrap();
        assert_eq!(main.list_branches().unwrap().len(), 2);

        let report = main.consolidated_report().unwrap();
        assert_eq!(report.totals.sale_count, 2);
        assert_eq!(report.totals.revenue_paise, 10_000);
        assert_eq!(report.totals.upi_paise, 4000);
        assert_eq!(report.totals.cash_paise, 6000);
        assert_eq!(report.branches.len(), 2);
        assert!(report.stale_branches.is_empty());
        let mg = report
            .branches
            .iter()
            .find(|(name, _)| name == "MG Road")
            .unwrap();
        assert_eq!(mg.1.revenue_paise, 6000);
        // Local day view stays branch-scoped.
        assert_eq!(main.today_totals().unwrap().revenue_paise, 4000);

        // A branch with nothing imported yet is reported as missing, not zeroed silently.
        main.add_branch("Airport", "AIR").unwrap();
        let report = main.consolidated_report().unwrap();
        assert_eq!(report.missing_branches, vec!["Airport".to_string()]);
        assert_eq!(report.totals.revenue_paise, 10_000);
        let _ = std::fs::remove_file(main_path);
        let _ = std::fs::remove_file(remote_path);
    }

    #[test]
    fn multi_station_kot_split() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_venue_mode(VenueMode::Restaurant).unwrap();
        let hot = store.add_station("Hot").unwrap();
        let cold = store.add_station("Cold").unwrap();

        let mut biryani = test_product("Biryani", 180);
        biryani.station_id = hot.id.clone();
        store.upsert_product(&biryani).unwrap();
        let mut lassi = test_product("Lassi", 60);
        lassi.station_id = cold.id.clone();
        store.upsert_product(&lassi).unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump(&biryani);
        cart.add_or_bump(&lassi);
        cart.set_note(1, "less sugar").unwrap();
        cart.set_order_type(OrderType::DineIn);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();

        let kots = store.list_open_kots().unwrap();
        assert_eq!(kots.len(), 2, "one ticket per station on the bill");
        let hot_ticket = kots.iter().find(|k| k.station_id == hot.id).unwrap();
        let cold_ticket = kots.iter().find(|k| k.station_id == cold.id).unwrap();
        assert_eq!(hot_ticket.station_name, "Hot");
        assert!(hot_ticket.summary.contains("Biryani"));
        assert!(!hot_ticket.summary.contains("Lassi"));
        assert!(cold_ticket.summary.contains("Lassi (less sugar)"));
        assert!(!cold_ticket.summary.contains("Biryani"));
        assert_eq!(store.list_open_kots_for_station(&hot.id).unwrap().len(), 1);

        // Items with no station keep the old single-ticket behaviour.
        store.upsert_product(&test_product("Water", 20)).unwrap();
        let water = store
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|p| p.name == "Water")
            .unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&water);
        cart.add_or_bump(&biryani);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        let fresh: Vec<KotTicket> = store
            .list_open_kots()
            .unwrap()
            .into_iter()
            .filter(|k| k.sale_id == sale.id)
            .collect();
        assert_eq!(fresh.len(), 2);
        assert!(fresh.iter().any(|k| k.station_id.is_empty()));
        let _ = std::fs::remove_file(path);
    }

    /// Selling two of a one-on-hand item must fail outright. The old code
    /// clamped the decrement at zero, so the bill went through and the stock
    /// count quietly lied.
    #[test]
    fn selling_more_than_stock_is_refused_and_leaves_stock_alone() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut ladoo = test_product("Ladoo", 20);
        ladoo.stock_qty = 1;
        store.upsert_product(&ladoo).unwrap();
        let tracked = store.get_product(&ladoo.id).unwrap().unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump(&tracked);
        cart.add_or_bump(&tracked);
        let draft = cart.to_sale_draft().unwrap();
        let err = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap_err();
        assert!(err.contains("Not enough stock"), "got {err}");
        assert_eq!(
            store.get_product(&ladoo.id).unwrap().unwrap().stock_qty,
            1,
            "a refused sale must not move stock"
        );
        assert!(store.recent_sales(10).unwrap().is_empty());

        // Selling exactly what is on hand still works and empties the shelf.
        let mut cart = Cart::default();
        cart.add_or_bump(&tracked);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(store.get_product(&ladoo.id).unwrap().unwrap().stock_qty, 0);

        // And the now-empty item cannot be added to another cart at all.
        let empty = store.get_product(&ladoo.id).unwrap().unwrap();
        assert!(!empty.in_stock());
        let mut cart = Cart::default();
        let err = cart.add_or_bump_in_stock(&empty).unwrap_err();
        assert!(err.contains("out of stock"), "got {err}");
        assert!(cart.is_empty());

        // Undoing that charge has to put the unit back, or strict enforcement
        // would leave stock the shop still has unsellable.
        store.quick_undo_sale(&sale.id, &owner).unwrap();
        assert_eq!(store.get_product(&ladoo.id).unwrap().unwrap().stock_qty, 1);
        let undo_move = store
            .list_stock_movements(20)
            .unwrap()
            .into_iter()
            .find(|m| m.reason == "undo")
            .expect("the return must leave a movement behind");
        assert_eq!(undo_move.delta_qty, 1);
        assert_eq!(undo_move.product_name, "Ladoo");
        let _ = std::fs::remove_file(path);
    }

    /// The cart itself stops the seller at the on-hand count, so the refusal
    /// lands on the grid rather than on the customer at the till.
    #[test]
    fn cart_refuses_to_bump_past_stock() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let mut samosa = test_product("Samosa", 15);
        samosa.stock_qty = 2;
        store.upsert_product(&samosa).unwrap();
        let tracked = store.get_product(&samosa.id).unwrap().unwrap();

        let mut cart = Cart::default();
        cart.add_or_bump_in_stock(&tracked).unwrap();
        cart.add_or_bump_in_stock(&tracked).unwrap();
        assert_eq!(cart.qty_of(&samosa.id), 2);
        let err = cart.add_or_bump_in_stock(&tracked).unwrap_err();
        assert!(err.contains("Only 2 of Samosa"), "got {err}");
        assert_eq!(cart.qty_of(&samosa.id), 2, "the refusal must not bump qty");

        // Untracked items stay unlimited.
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let tea = store
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|p| p.name == "Tea")
            .unwrap();
        for _ in 0..25 {
            cart.add_or_bump_in_stock(&tea).unwrap();
        }
        assert_eq!(cart.qty_of(&tea.id), 25);
        let _ = std::fs::remove_file(path);
    }

    /// Order Kitchen dropdown prefs are till-local UI — a Client must be
    /// able to remember the last multi-check / default after Send KOT.
    #[test]
    fn client_till_can_persist_kot_station_dropdown_prefs() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.set_device_role("client").unwrap();
        store
            .set_kot_stations_selected_csv("st-grill,st-tandoor")
            .expect("Client may save Order Kitchen multi-check");
        store
            .set_kot_station_default("st-grill")
            .expect("Client may save Order Kitchen default");
        store
            .set_kot_station_priority_csv("st-tandoor,st-grill")
            .expect("Client may save Order Kitchen ↑↓ order");
        assert_eq!(
            store.kot_stations_selected_csv().unwrap().as_deref(),
            Some("st-grill,st-tandoor")
        );
        assert_eq!(
            store.kot_station_default().unwrap().as_deref(),
            Some("st-grill")
        );
        assert_eq!(
            store.kot_station_priority_csv().unwrap().as_deref(),
            Some("st-tandoor,st-grill")
        );
    }

    /// A Client's tables are a sync cache, so local catalogue edits would be
    /// silently overwritten. Every one of them must be refused outright.
    #[test]
    fn client_device_cannot_write_the_shop_books() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // Stock the menu as the Server, then demote this device.
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let tea = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&tea);
        let draft = cart.to_sale_draft().unwrap();
        let sale = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        store.set_device_role("client").unwrap();

        let refusals: Vec<String> = vec![
            store.upsert_product(&test_product("Coffee", 30)).unwrap_err(),
            store.archive_product(&tea.id).unwrap_err(),
            store.set_product_available(&tea.id, false).unwrap_err(),
            store.set_product_stock_qty(&tea.id, 5).unwrap_err(),
            store
                .adjust_stock(&tea.id, 3, "count", "", &owner)
                .unwrap_err(),
            store
                .record_purchase("Supplier", &[(tea.id.clone(), 2_000, 500)], "", &owner)
                .unwrap_err(),
            store.add_branch("MG Road", "MG").unwrap_err(),
            store.add_table("T9").unwrap_err(),
            store.add_category("Snacks").unwrap_err(),
            store.apply_country_pack("GB").unwrap_err(),
            store.set_business_tax_id("X").unwrap_err(),
            store.set_tax_pricing(TaxPricing::AddedAtTill).unwrap_err(),
            store.add_expense(500, "misc", "", &owner).unwrap_err(),
            store
                .add_staff("Ravi", StaffRole::Cashier, "Cashier", "1234", &owner)
                .unwrap_err(),
            store
                .amend_sale(&sale.id, &draft, PayMethod::Upi, "fix", &owner)
                .unwrap_err(),
        ];
        for err in &refusals {
            assert!(
                err.contains("this is an extra till"),
                "every refusal must name the reason, got {err}"
            );
        }

        // Nothing changed, and selling over the LAN is still allowed once paired.
        assert_eq!(store.list_products(false).unwrap().len(), 1);
        assert!(store.get_product(&tea.id).unwrap().unwrap().available);
        store
            .set_client_device_pairing("http://127.0.0.1:7847", "device-token")
            .unwrap();
        assert!(store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .is_ok());

        // Sync is the Server's own data arriving, so it must still land.
        store
            .replace_catalog_from_sync(&[test_product("Server item", 40)])
            .unwrap();
        assert_eq!(store.list_products(false).unwrap()[0].name, "Server item");
        let _ = std::fs::remove_file(path);
    }

    /// A backup must restore onto a DB path that has never seen this shop.
    /// A restore while the LAN server still has the books open (its watcher,
    /// a device's request): those connections read the restored books — the
    /// file is never swapped from under them (on Windows that failed).
    #[test]
    fn restore_reaches_connections_already_open() {
        let path = temp_db();
        let backup = path.with_extension("backup.sqlite3");
        let store = Store::open_path(&path).unwrap();
        store.upsert_product(&test_product("Thali", 120)).unwrap();
        store.backup_to(&backup).unwrap();
        store.upsert_product(&test_product("Chaas", 30)).unwrap();
        let watcher = Store::open_path(&path).unwrap();
        assert_eq!(watcher.list_products(false).unwrap().len(), 2);
        drop(store);
        let restored = Store::restore_from_to_path(&backup, &path).unwrap();
        assert_eq!(restored.list_products(false).unwrap().len(), 1);
        assert_eq!(watcher.list_products(false).unwrap().len(), 1, "the open connection sees the restore");
        drop((restored, watcher));
        for file in [path.clone(), backup] {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }

    /// The device that made a backup kept running and most likely sent what
    /// was waiting in it: a restore never sends those again.
    #[test]
    fn a_restore_never_sends_what_was_waiting_in_the_backup() {
        let path = temp_db();
        let backup = path.with_extension("backup.sqlite3");
        let fresh = path.with_extension("restored.sqlite3");
        {
            let store = Store::open_path(&path).unwrap();
            let waiting = crate::notify::queue_sms_message("+919800000001", "Bill 1", "e_bill_sms");
            store.queue_notify(&waiting).unwrap();
            let mut sent = crate::notify::queue_sms_message("+919800000002", "Bill 2", "e_bill_sms");
            sent.status = "submitted".into();
            store.queue_notify(&sent).unwrap();
            store.meta_set("wa_bill_due:sale-1", "2026-12-24T10:00:00+05:30").unwrap();
            store.backup_to(&backup).unwrap();
        }
        let restored = Store::restore_from_to_path(&backup, &fresh).unwrap();
        let rows = restored.list_notify_outbox(10).unwrap();
        let by_to = |to: &str| rows.iter().find(|r| r.to_addr.ends_with(to)).unwrap().clone();
        let held = by_to("01");
        assert_eq!(held.status, "failed", "a waiting SMS is not sent again");
        assert_eq!(held.last_error, RESTORED_NOT_SENT);
        assert_eq!(by_to("02").status, "submitted", "sent history stays as it was");
        assert_eq!(restored.take_due_whatsapp_bill().unwrap(), None, "no WhatsApp bill goes again");
        for f in [&path, &backup, &fresh] {
            let _ = std::fs::remove_file(f);
        }
    }

    #[test]
    fn restore_from_path_preserves_sale() {
        let path = temp_db();
        let backup = path.with_extension("backup.sqlite3");
        let fresh = path.with_extension("restored.sqlite3");

        let (sale_id, invoice_no, total_paise) = {
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store.upsert_product(&test_product("Thali", 120)).unwrap();
            let p = store.list_products(false).unwrap().remove(0);
            let mut cart = Cart::default();
            cart.add_or_bump(&p);
            let draft = cart.to_sale_draft().unwrap();
            let sale = store
                .finalize_sale(&draft, PayMethod::Upi, None, None, &owner)
                .unwrap();
            store.backup_to(&backup).unwrap();
            (sale.id, sale.invoice_no, sale.total_paise)
        };
        assert!(backup.exists());

        // An empty DB at the destination, complete with its own WAL, is exactly
        // what a reinstall looks like.
        {
            let store = Store::open_path(&fresh).unwrap();
            assert!(store.recent_sales(10).unwrap().is_empty());
        }

        let restored = Store::restore_from_to_path(&backup, &fresh).unwrap();
        let sale = restored
            .get_sale(&sale_id)
            .unwrap()
            .expect("the backed-up sale must come back");
        assert_eq!(sale.id, sale_id);
        assert_eq!(sale.total_paise, total_paise);
        assert_eq!(sale.invoice_no, invoice_no);
        assert_eq!(restored.sale_lines(&sale_id).unwrap().len(), 1);
        assert_eq!(restored.today_totals().unwrap().sale_count, 1);
        assert!(restored.format_receipt_text(&sale_id).unwrap().contains(&invoice_no));
        // The restored DB is a working till, not a read-only copy.
        assert_eq!(restored.db_path(), fresh.as_path());
        assert!(Store::restore_from_to_path(Path::new("/nope/none.sqlite3"), &fresh).is_err());

        for p in [path, backup, fresh] {
            let _ = std::fs::remove_file(p);
        }
    }

    /// The bill's built-in words follow the shop's language (owner rule:
    /// built-in text is translated, what the shop typed never is); a label
    /// the shop typed stays as typed, and the dishes stay as named.
    #[test]
    fn a_bill_prints_its_own_words_in_the_shops_language() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.set_venue_title("Rani Stores").unwrap();
        store.upsert_product(&test_product("Masala Chai", 10)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let sale = store
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        let english = crate::print_share::strip_kot_style_marks(&store.format_receipt_text(&sale.id).unwrap());
        assert!(english.contains("Total") && english.contains("Cash"), "{english}");

        let mut loc = store.locale_settings().unwrap();
        loc.language = "hi".into();
        store.set_locale_settings(&loc).unwrap();
        let mut fmt = store.bill_slip_format().unwrap();
        fmt.label_cashier = "Served by".into();
        store.set_bill_slip_format(&fmt).unwrap();
        let hindi = crate::print_share::strip_kot_style_marks(&store.format_receipt_text(&sale.id).unwrap());
        let hi = |key: &str| crate::locale::bill_word("hi", key, &[]);
        for key in ["bw_pay_cash", "bw_item", "bw_total"] {
            assert!(hindi.contains(&hi(key)), "{key} in Hindi: {hindi}");
        }
        for english_word in ["Cash", "Item", "Amount", "Total Qty", "Thanks"] {
            assert!(!hindi.contains(english_word), "{english_word} left in English: {hindi}");
        }
        assert!(hindi.contains("Served by"), "the shop's own label stays: {hindi}");
        assert!(hindi.contains("Masala Chai") && hindi.contains("Rani Stores"), "{hindi}");
        let _ = std::fs::remove_file(path);
    }

    /// Every bill gets a number a customer can quote back, and the counter
    /// survives a restart.
    #[test]
    fn sales_get_sequential_invoice_numbers() {
        let path = temp_db();
        let first = {
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store.upsert_product(&test_product("Chai", 10)).unwrap();
            let p = store.list_products(false).unwrap().remove(0);
            let mut cart = Cart::default();
            cart.add_or_bump(&p);
            let draft = cart.to_sale_draft().unwrap();
            let a = store
                .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
                .unwrap();
            let b = store
                .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
                .unwrap();
            assert_eq!(a.invoice_no, "INV-MAIN-000001");
            assert_eq!(b.invoice_no, "INV-MAIN-000002");
            // The receipt shows the invoice, not a truncated uuid.
            let receipt = store.format_receipt_text(&a.id).unwrap();
            assert!(
                receipt.contains("Bill No.: INV-MAIN-000001")
                    || receipt.contains("Invoice no: INV-MAIN-000001"),
                "got {receipt}"
            );
            assert_eq!(receipt.matches("INV-MAIN-000001").count(), 1, "the number once: {receipt}");
            assert!(!receipt.contains(&a.id[..8]));
            a.id
        };

        // Reopen: the counter carries on rather than reissuing 000001.
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let draft = cart.to_sale_draft().unwrap();
        let third = store
            .finalize_sale(&draft, PayMethod::Cash, None, None, &owner)
            .unwrap();
        assert_eq!(third.invoice_no, "INV-MAIN-000003");
        // Amending corrects a bill; it does not issue a new number.
        let amended = store
            .amend_sale(&first, &draft, PayMethod::Upi, "price fix", &owner)
            .unwrap();
        assert_eq!(amended.invoice_no, "INV-MAIN-000001");
        let _ = std::fs::remove_file(path);
    }

    /// When `pin_reset_required` is set (and PIN is the fallback), the till
    /// stays gated until Owner chooses a new PIN.
    #[test]
    fn pin_reset_required_forces_a_new_owner_pin() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        assert!(!store.pin_reset_required().unwrap());
        store.complete_owner_setup("4321").unwrap();
        store.meta_set("pin_reset_required", "1").unwrap();
        let fallback = hash_pin("0000").unwrap();
        store
            .conn
            .execute("UPDATE staff SET pin_hash = ?1", params![fallback])
            .unwrap();

        assert!(store.pin_reset_required().unwrap());
        assert!(store.authenticate_owner_pin("0000").unwrap().is_some());
        assert!(store.complete_pin_reset("0000").is_err());
        assert!(store.complete_pin_reset("12").is_err());
        let owner = store.complete_pin_reset("9182").unwrap();
        assert!(owner.is_owner());
        assert!(!store.pin_reset_required().unwrap());
        assert!(store.authenticate_owner_pin("9182").unwrap().is_some());
        assert!(store.authenticate_owner_pin("0000").unwrap().is_none());
        assert!(store.complete_pin_reset("5555").is_err(), "reset is one-shot");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn platform_and_user_language_sources() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let platform = store.set_platform_language().unwrap();
        assert_eq!(store.language_source().unwrap(), LanguageSource::Platform);
        assert_eq!(platform.language, locale::detect_platform_language());
        assert_eq!(
            store.locale_settings().unwrap().language,
            locale::detect_platform_language()
        );

        let user = store.set_user_language("hi").unwrap();
        assert_eq!(user.language, "hi");
        assert_eq!(store.language_source().unwrap(), LanguageSource::User);
        assert_eq!(store.locale_settings().unwrap().language, "hi");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn unit_chains_anchor_cycles_families_and_currency() {
        use rust_decimal::Decimal;
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        store.complete_owner_setup("0000").unwrap();

        // A custom unit based on another custom unit resolves through
        // the chain to the standard anchor: 1 crate = 2 box, 1 box = 20 cm.
        store.add_unit("box", "Box").unwrap();
        store.add_unit("crate", "Crate").unwrap();
        // Dangling until linked: unusable, but the link may come later.
        assert_eq!(store.resolve_unit("crate"), None);
        store.add_unit_conversion("crate", "box", 2_000).unwrap();
        assert_eq!(store.resolve_unit("crate"), None);
        store.add_unit_conversion("box", "cm", 20_000).unwrap();
        assert_eq!(
            store.resolve_unit("crate"),
            Some(("length".to_string(), Decimal::from(40)))
        );
        assert_eq!(store.factor_to_cm("crate"), Some(Decimal::from(40)));
        // Conversions ride the chain in both directions via the anchor:
        // 1 crate = 40 cm, so 2 crate = 80 cm and 80 cm = 4 box.
        assert_eq!(store.convert_qty_milli(2_000, "crate", "cm").unwrap(), 80_000);
        assert_eq!(store.convert_qty_milli(80_000, "cm", "box").unwrap(), 4_000);

        // Loops are refused: box already leads (through crate's chain
        // in reverse reachability) — closing box → crate would cycle.
        assert!(store.add_unit_conversion("box", "crate", 500).is_err());

        // Cross-family links are refused once both sides are anchored:
        // bag is weight, cm is length.
        store.add_unit("bag", "Bag").unwrap();
        store.add_unit_conversion("bag", "kg", 25_000).unwrap();
        assert!(store.add_unit_conversion("bag", "cm", 10_000).is_err());
        assert!(store.convert_qty_milli(1_000, "bag", "cm").is_err());
        // A weight unit cannot pose as a dimension unit at the desk.
        assert_eq!(store.factor_to_cm("bag"), None);
        assert_eq!(store.factor_to_kg("bag"), Some(Decimal::from(25)));

        // Standard units are fixed: nobody redefines them, and no
        // conversion may be authored *from* one.
        assert!(store.add_unit_conversion("kg", "bag", 40).is_err());

        // Unknown codes must be added as units first.
        assert!(store.add_unit_conversion("sack", "kg", 10_000).is_err());

        // Currencies are never units.
        assert!(store.add_unit("usd", "Dollar").is_err());
        assert!(store.add_unit("inr", "Rupee").is_err());
    }

    #[test]
    fn write_off_ap_cogs_units_and_books_overview() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.complete_owner_setup("0000").unwrap();
        assert_eq!(
            store.meta_get("schema_version").unwrap().unwrap(),
            SCHEMA_VERSION.to_string()
        );

        // Units + conversion
        let units = store.list_units().unwrap();
        assert!(units.iter().any(|u| u.code == "kg"));
        store.add_unit("bag", "Bag").unwrap();
        store
            .add_unit_conversion("bag", "kg", 25_000)
            .unwrap(); // 1 bag = 25 kg
        let kg = store.convert_qty_milli(1_000, "bag", "kg").unwrap();
        assert_eq!(kg, 25_000);

        // Standard imperial units resolve to the anchors; a custom unit
        // becomes first-class once it has a conversion to the base.
        assert_eq!(
            store.factor_to_cm("in"),
            Some(rust_decimal::Decimal::new(254, 2))
        );
        assert_eq!(
            store.factor_to_kg("lb"),
            Some(rust_decimal::Decimal::new(45_359_237, 8))
        );
        store.add_unit("crate", "Crate").unwrap();
        store.add_unit_conversion("crate", "cm", 40_000).unwrap();
        assert_eq!(
            store.factor_to_cm("crate"),
            Some(rust_decimal::Decimal::from(40))
        );

        // AR write-off to nil
        let party = store
            .add_customer_kind("Bangles King", "", "Customer")
            .unwrap();
        store
            .seed_opening_credit(&party.id, 1_500, &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&party.id).unwrap(), 1_500);
        let written = store
            .write_off_credit(&party.id, 0, "clear small balance", &owner)
            .unwrap();
        assert_eq!(written, 1_500);
        assert_eq!(store.customer_balance(&party.id).unwrap(), 0);

        // Purchase on account → AP + COGS
        store.upsert_product(&test_product("Tea", 10)).unwrap();
        let mut tea = store.list_products(false).unwrap().remove(0);
        tea.unit_label = "kg".into();
        store.upsert_product(&tea).unwrap();
        let supplier = store.add_customer_kind("Tea Traders", "", "Supplier").unwrap();
        let purchase = store
            .record_purchase_ex(
                "Tea Traders",
                &supplier.id,
                true,
                &[(tea.id.clone(), 2_000, 5_000)], // 2 kg @ 50
                "",
                &owner,
            )
            .unwrap();
        assert!(purchase.on_account);
        assert_eq!(purchase.total_paise, 10_000);
        assert_eq!(store.party_payable_balance(&supplier.id).unwrap(), 10_000);
        // Paying more than is owed records only what was owed, and says so.
        let paid = store
            .settle_payable(&supplier.id, 15_000, PayMethod::Cash, &owner, "")
            .unwrap();
        assert_eq!(paid, 10_000);
        assert_eq!(store.party_payable_balance(&supplier.id).unwrap(), 0);

        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let books = store.period_books(&today, &today).unwrap();
        assert!(books.cogs_paise >= 10_000);
        assert_eq!(books.gross_paise(), books.revenue_paise - books.cogs_paise);
        let overview = store.books_overview_text().unwrap();
        assert!(overview.contains("We owe them") || overview.contains("They owe us"));
        assert!(overview.contains("COGS") || overview.contains("purchases"));

        // Drawer variance on day close
        let _ = store
            .commit_day_close_with_count(&owner, Some(100))
            .unwrap();
        assert!(store.meta_get("last_day_close_counted_cash").unwrap().is_some());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn dual_role_party_roles_on_uuid_and_nets_ar_ap() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        // Names are not unique — two rows with the same display name stay distinct by UUID.
        let a = store
            .add_customer_kind("Peer Traders", "", "Customer")
            .unwrap();
        let other = store
            .add_customer_kind("Peer Traders", "", "Supplier")
            .unwrap();
        assert_ne!(a.id, other.id);

        // Dual role = set both roles on one id (not merge-by-name).
        store
            .set_customer_kind_label(&a.id, "Customer, Supplier")
            .unwrap();
        let peer = store.get_customer(&a.id).unwrap().unwrap();
        assert_eq!(peer.kind_label, "Customer, Supplier");

        let rate = test_product("Rice", 100);
        store.upsert_product(&rate).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&rate);
        let mut draft = cart.to_sale_draft().unwrap();
        draft.money_lane = MoneyLane::Declared;
        store
            .finalize_sale(&draft, PayMethod::Credit, None, Some(&a.id), &owner)
            .unwrap();
        let ar = store.customer_balance(&a.id).unwrap();
        assert!(ar > 0);

        store
            .record_purchase_ex(
                "Supplier bill",
                &a.id,
                true,
                &[(rate.id.clone(), 1, 5_000)],
                "",
                &owner,
            )
            .unwrap();
        let ap = store.party_payable_balance(&a.id).unwrap();
        assert!(ap > 0);

        let positions = store.party_position_report().unwrap();
        let row = positions
            .iter()
            .find(|r| r.customer_id == a.id)
            .expect("peer in net report");
        assert_eq!(row.ar_paise, ar);
        assert_eq!(row.ap_paise, ap);
        assert_eq!(row.net_paise, ar - ap);

        let _ = std::fs::remove_file(path);
    }

    /// Amend corrects how a bill was paid, not only its total: every report
    /// reads the same tenders, a customer owes what the amended bill puts on
    /// credit, and a bill paid in parts is never left with parts that no
    /// longer add up to it (found 2026-12-29: an amended bill kept its old
    /// tenders, so the day report and Reports disagreed with the bill).
    #[test]
    fn amend_rewrites_tenders_and_credit() {
        let path = temp_db();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&test_product("Tea", 30)).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let bill = |n: usize| {
            let mut cart = Cart::default();
            for _ in 0..n {
                cart.add_or_bump(&p);
            }
            cart
        };
        let tenders = |sale_id: &str| store.sale_tenders(sale_id).unwrap();

        // Cash 30 amended to UPI 20: the day and Reports both say UPI 20.
        let sale = store
            .finalize_sale(&bill(1).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        let mut c = Cart::from_sale(&sale);
        c.set_charge_total(Money::from_rupees(20)).unwrap();
        store
            .amend_sale(&sale.id, &c.to_sale_draft().unwrap(), PayMethod::Upi, "paid by UPI", &owner)
            .unwrap();
        assert_eq!(tenders(&sale.id), vec![("upi".to_string(), 2000)]);
        let day = store.ops_report_today().unwrap().day;
        assert_eq!((day.cash_paise, day.upi_paise), (0, 2000));
        let totals = store.today_totals().unwrap();
        assert_eq!((totals.cash_paise, totals.upi_paise), (0, 2000));

        // Cash amended to Credit: the bill's customer owes it.
        let geeta = store.add_customer("Geeta", "").unwrap();
        let sale = store
            .finalize_sale(&bill(1).to_sale_draft().unwrap(), PayMethod::Cash, None, Some(&geeta.id), &owner)
            .unwrap();
        store
            .amend_sale(&sale.id, &Cart::from_sale(&sale).to_sale_draft().unwrap(), PayMethod::Credit, "on khata", &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&geeta.id).unwrap(), 3000);
        // And back to Cash: owes nothing.
        let sale_now = store.get_sale(&sale.id).unwrap().unwrap();
        store
            .amend_sale(&sale.id, &Cart::from_sale(&sale_now).to_sale_draft().unwrap(), PayMethod::Cash, "paid", &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&geeta.id).unwrap(), 0);

        // Amended again and again on credit: the customer owes the bill's
        // latest total once, an advance they had covers it first, and a void
        // afterwards takes all of it off.
        let mina = store.add_customer("Mina", "").unwrap();
        store.settle_credit_against(&mina.id, 1000, PayMethod::Cash, &owner, "advance", None).unwrap();
        assert_eq!(store.customer_balance(&mina.id).unwrap(), -1000);
        let on_credit = store
            .finalize_sale(&bill(2).to_sale_draft().unwrap(), PayMethod::Credit, None, Some(&mina.id), &owner)
            .unwrap();
        assert_eq!(store.customer_balance(&mina.id).unwrap(), 5000);
        for rupees in [40, 45, 45, 50] {
            let now = store.get_sale(&on_credit.id).unwrap().unwrap();
            let mut c = Cart::from_sale(&now);
            c.set_charge_total(Money::from_rupees(rupees)).unwrap();
            store
                .amend_sale(&on_credit.id, &c.to_sale_draft().unwrap(), PayMethod::Credit, "price", &owner)
                .unwrap();
            assert_eq!(store.customer_balance(&mina.id).unwrap(), rupees * 100 - 1000, "after ₹{rupees}");
        }
        store.void_sale(&on_credit.id, "wrong table", &owner).unwrap();
        assert_eq!(store.customer_balance(&mina.id).unwrap(), -1000);

        // Credit needs a customer on the bill.
        let walk_in = store
            .finalize_sale(&bill(1).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        let err = store
            .amend_sale(&walk_in.id, &Cart::from_sale(&walk_in).to_sale_draft().unwrap(), PayMethod::Credit, "x", &owner)
            .unwrap_err();
        assert!(err.contains("customer"), "{err}");

        // Cash 30 + credit 30, amended to Cash 60: the credit part is gone.
        let ravi = store.add_customer("Ravi", "").unwrap();
        let split = store
            .finalize_sale_tenders(
                &bill(2).to_sale_draft().unwrap(),
                &[(PayMethod::Cash, 3000), (PayMethod::Credit, 3000)],
                None,
                Some(&ravi.id),
                &owner,
            )
            .unwrap();
        assert_eq!(store.customer_balance(&ravi.id).unwrap(), 3000);
        // Still in parts with a new total: the parts would not add up.
        let mut c = Cart::from_sale(&split);
        c.set_charge_total(Money::from_rupees(50)).unwrap();
        let err = store
            .amend_sale(&split.id, &c.to_sale_draft().unwrap(), PayMethod::Split, "less", &owner)
            .unwrap_err();
        assert_eq!(err, crate::domain::amend_split_needs_way());
        // In parts with the same total (a line note fixed): parts kept.
        store
            .amend_sale(&split.id, &Cart::from_sale(&split).to_sale_draft().unwrap(), PayMethod::Split, "same", &owner)
            .unwrap();
        assert_eq!(tenders(&split.id).len(), 2);
        assert_eq!(store.customer_balance(&ravi.id).unwrap(), 3000);
        store
            .amend_sale(&split.id, &Cart::from_sale(&split).to_sale_draft().unwrap(), PayMethod::Cash, "all cash", &owner)
            .unwrap();
        assert_eq!(tenders(&split.id), vec![("cash".to_string(), 6000)]);
        assert_eq!(store.customer_balance(&ravi.id).unwrap(), 0);

        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod redeem_on_bill_tests {
    use super::*;
    use crate::domain::{BillDiscount, Cart, DiscountKind};

    /// Points, wallet or a voucher are debited only for what the bill takes
    /// off: a redeem left over from another bill (no discount on this one),
    /// one bigger than the bill, or a till-redeem discount with nothing
    /// redeemed is refused and nothing is debited (found 2026-12-29).
    #[test]
    fn redeem_must_match_the_bills_discount() {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-redeem-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.upsert_product(&Product::new_basic(new_id(), "Tea", Money::from_rupees(30))).unwrap();
        let p = store.list_products(false).unwrap().remove(0);
        let guest = store.find_or_create_customer("Asha").unwrap();
        store.earn_loyalty_on_sale(&guest.id, 50_000, &owner).unwrap();
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);
        let pts = |n: i64| SaleRedeem { loyalty_points: n, ..Default::default() };
        let pay = |cart: &Cart, redeem: &SaleRedeem| {
            let draft = cart.to_sale_draft().unwrap();
            let total = store.preview_sale_total(&draft).unwrap();
            store.finalize_sale_tenders_redeem(
                &draft,
                &[(PayMethod::Cash, total)],
                None,
                Some(&guest.id),
                &owner,
                redeem,
            )
        };
        let till_redeem = |paise: i64| {
            Some(BillDiscount {
                kind: DiscountKind::Amount(paise),
                reason: "Till redeem · 10 pts".into(),
                approval_pin: String::new(),
            })
        };

        // Left from another bill: this one has no discount.
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        assert_eq!(pay(&cart, &pts(10)).unwrap_err(), crate::domain::redeem_not_on_bill());
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);

        // A till-redeem discount with nothing redeemed (a parked draft).
        cart.discount = till_redeem(1000);
        assert_eq!(pay(&cart, &pts(0)).unwrap_err(), crate::domain::redeem_not_on_bill());

        // Bigger than the bill: ₹40 of points on a ₹30 bill.
        cart.discount = till_redeem(4000);
        assert_eq!(pay(&cart, &pts(40)).unwrap_err(), crate::domain::redeem_not_on_bill());
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);

        // What the bill takes off: debited.
        cart.discount = till_redeem(1000);
        let sale = pay(&cart, &pts(10)).unwrap();
        assert_eq!(sale.total_paise, 2000);
        // 40 left after 10 redeemed, and 2 earned on the ₹20 paid.
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 42);
        // Voided: the 10 points come back and the 2 earned go.
        store.void_sale(&sale.id, "wrong guest", &owner).unwrap();
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);
        // Once only.
        assert!(store.void_sale(&sale.id, "again", &owner).is_err());
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);

        // Wallet and a voucher spent on a refunded bill come back.
        store.wallet_top_up(&guest.id, 1500, &owner).unwrap();
        store.issue_voucher("GIFT5", 500, &owner).unwrap();
        cart.discount = Some(BillDiscount {
            kind: DiscountKind::Amount(1500),
            reason: "Till redeem · wallet · voucher".into(),
            approval_pin: String::new(),
        });
        let both = SaleRedeem {
            wallet_paise: 1000,
            voucher_code: "gift5".into(),
            voucher_paise: 500,
            ..Default::default()
        };
        let sale = pay(&cart, &both).unwrap();
        assert_eq!(store.wallet_paise(&guest.id).unwrap(), 500);
        assert!(store.voucher_balance("GIFT5").is_err(), "used up");
        store.refund_sale(&sale.id, "cold food", &owner).unwrap();
        assert_eq!(store.wallet_paise(&guest.id).unwrap(), 1500);
        assert_eq!(store.voucher_balance("GIFT5").unwrap(), 500);
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 50);

        // Amended from ₹30 to ₹10: 3 points earned become 1.
        let mut plain = Cart::default();
        plain.add_or_bump(&p);
        let sale = pay(&plain, &pts(0)).unwrap();
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 53);
        let mut c = Cart::from_sale(&sale);
        c.set_charge_total(Money::from_rupees(10)).unwrap();
        store.amend_sale(&sale.id, &c.to_sale_draft().unwrap(), PayMethod::Cash, "price", &owner).unwrap();
        assert_eq!(store.loyalty_points(&guest.id).unwrap(), 51);
        let _ = std::fs::remove_file(path);
    }
}

/// A username is lowercase letters, digits and `. _ -` (Add and Save alike).
fn check_login_chars(login_id: &str) -> Result<(), String> {
    if login_id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.' || c == '-')
    {
        Ok(())
    } else {
        Err("Username: letters, digits, . _ - only".into())
    }
}
