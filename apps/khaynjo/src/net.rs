//! Local LAN Client/Server sync for Kumkaj (no cloud).
//!
//! Server listens on `DEFAULT_PORT` and answers with JSON over HTTP/1.1.
//! Client uses `ureq` to pair, pull catalog/ledger/sales, and push sales/settlements.

use crate::diag::{self, Cat};
use crate::domain::{
    Category, CounterDeskSnapshot, CounterDraft, CreditLedgerEntry, Customer, DayTotals,
    DiningTable, KitchenStation, KotTicket, PayMethod, Product, RunningOrder, Sale, SaleDraft,
    StaffMember, TaxRate,
};
use crate::fiscal::FiscalSettings;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, OnceLock};
use crate::locks::Mutex;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const DEFAULT_PORT: u16 = 7847;

/// UDP port a waiter's device asks "where is the shop's server?" on. The
/// server answers from its own Wi‑Fi address — no internet, no typing an IP
/// (Petpooja's captain app scans for it the same way).
pub const DISCOVERY_PORT: u16 = 7848;
const DISCOVERY_ASK: &str = "KHAYNJO_DISCOVER?";
const DISCOVERY_APP: &str = "khaynjo";

static SERVER_RUNNING: AtomicBool = AtomicBool::new(false);
static LAN_ENABLED: AtomicBool = AtomicBool::new(false);
/// Books file the live listener / discovery are bound to. `ensure_server`
/// must not keep advertising one shop while answering on another's books.
static SERVER_DB_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SyncSnapshot {
    pub venue_title: String,
    pub products: Vec<Product>,
    pub customers: Vec<Customer>,
    /// Names and rights only — PIN hashes never leave the Server.
    pub staff: Vec<StaffMember>,
    #[serde(default)]
    pub ledger: Vec<CreditLedgerEntry>,
    #[serde(default)]
    pub tables: Vec<DiningTable>,
    #[serde(default)]
    pub recent_sales: Vec<Sale>,
    #[serde(default)]
    pub today: DayTotals,
    #[serde(default)]
    pub outstanding_credit_paise: i64,
    #[serde(default)]
    pub day_close_text: String,
    #[serde(default)]
    pub open_kots: Vec<KotTicket>,
    /// Menu groupings and kitchen stations of the Server's branch.
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub stations: Vec<KitchenStation>,
    /// Server's branch / business identity, shown on the Client header.
    #[serde(default)]
    pub branch_name: String,
    #[serde(default)]
    pub org_name: String,
    /// Shop mark key (`custom:venue_icon.webp`) — bytes pulled via `/item-image`.
    /// Empty = use the default brand mark on the Client.
    #[serde(default)]
    pub venue_icon_key: String,
    /// Country pack in force on the Server, so a terminal prints the same tax
    /// wording, pay-rail name and business id as the till.
    #[serde(default)]
    pub fiscal: FiscalSettings,
    #[serde(default)]
    pub tax_rates: Vec<TaxRate>,
    /// Every table's open order, line by line, so a waiter's device shows
    /// what each table has and the counter can bill it.
    #[serde(default)]
    pub running_orders: Vec<RunningOrder>,
    #[serde(default)]
    pub counter_drafts: Vec<CounterDraft>,
    /// The Server's own id (kept in its books): a device that lost the
    /// Server's address finds it again by this, never by its name.
    #[serde(default)]
    pub server_id: String,
    /// This snapshot's revision. A device sends it back (`If-None-Match`)
    /// and a Server whose books are the same answers 304 instead of
    /// sending them all again. Not part of what is hashed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rev: String,
    /// Monotonic tip from the live channel (`LAN_PROTOCOL` ≥ 2). Zero on
    /// older Servers / when unknown.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub seq: u64,
    /// Shop-wide Standard bill type size (portrait + landscape). Absent on
    /// older Servers — Client keeps its local cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard_print_em: Option<f32>,
    /// Bill face printed under the shop name (address / phone lines).
    #[serde(default)]
    pub bill_header: String,
    #[serde(default)]
    pub fssai_no: String,
    #[serde(default)]
    pub bill_footer: String,
    /// Customer-facing UPI for the payment QR (Owner-set on the Server).
    #[serde(default)]
    pub upi_vpa: String,
    #[serde(default)]
    pub upi_payee: String,
    /// The shop's settings a Client mirrors (`store::SHOP_PREF_KEYS`): till
    /// flags, payment methods, sidebar, business day, currency… `None` from
    /// a Server older than 2026-11-14 (the Client then keeps what it has).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop_prefs: Option<std::collections::BTreeMap<String, Option<String>>>,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// A table action a waiter's device asks the Server to do. Rights are
/// checked on the Server; `approval_pin` is a manager's PIN typed on the
/// device when the person's right is "With approval".
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum RunningAction {
    Cancel {
        line_id: String,
        #[serde(default)]
        qty_milli: Option<i64>,
        reason: String,
        #[serde(default)]
        prepared: bool,
    },
    /// Cancel several marked lines — one reason, one cancel slip per kitchen.
    CancelBatch {
        line_ids: Vec<String>,
        reason: String,
        #[serde(default)]
        prepared: bool,
    },
    Complimentary {
        line_id: String,
        on: bool,
        #[serde(default)]
        reason: String,
    },
    MoveLines {
        line_ids: Vec<String>,
        to_table_id: String,
    },
    /// Some lines to a separate bill on a companion table.
    Split {
        line_ids: Vec<String>,
    },
    MoveTable {
        from_table_id: String,
        to_table_id: String,
    },
    Merge {
        from_table_id: String,
        into_table_id: String,
    },
    PrintBill {
        table_id: String,
    },
    /// Print the bill of an order with no table (Counter / Takeaway /
    /// Delivery): its lines come from the till, the paper from the counter.
    PrintCounterBill {
        lines: Vec<crate::domain::RunningLine>,
        place: String,
        reprint: bool,
    },
    /// Paid / empty table cleared — free for the next guests.
    TableReady {
        table_id: String,
    },
    /// Guests sat down — occupy without opening a running order.
    SeatTable {
        table_id: String,
    },
    /// Accidental Print bill — back to an open table (or free if nothing left).
    UndoBill {
        table_id: String,
    },
    /// Punch or − on a table ticket before Send KOT (pending running line).
    BumpPending {
        table_id: String,
        product_id: String,
        delta_milli: i64,
        #[serde(default)]
        area: String,
        /// The kitchen the till remembers, for a new line whose dish has no
        /// menu station. An older till sends none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        station_id: Option<String>,
    },
    /// Seat unsent cart lines onto a table as pending (pick-table / change).
    SeatPending {
        table_id: String,
        lines: Vec<crate::domain::CartLine>,
    },
    /// Move pending (unsent) lines between tables. Order **Change table** does
    /// not use this — that only opens the other ticket. Kept for LAN/compat;
    /// relocating a party is Move / merge.
    ReseatPending {
        from_table_id: String,
        to_table_id: String,
    },
    /// Unhold + send pending lines for one course (Client → Server).
    FireCourse {
        table_id: String,
        course_no: i64,
    },
    /// Hold a pending running line off Send KOT until Fire course.
    HoldLine {
        line_id: String,
        held: bool,
    },
    /// Queue a waiter call for a table (Floor / Order).
    WaiterCall {
        table_id: String,
        kind: String,
    },
    /// Someone went to the table: clear its open waiter calls.
    ClearWaiterCall {
        table_id: String,
    },
    /// Unit @ and Applied on an open table line (counter Order desk).
    SetLinePricing {
        line_id: String,
        unit_price_paise: i64,
        line_total_paise: i64,
    },
    /// Kitchen dropdown pick on a pending table line ("" = no station).
    SetLineStation {
        line_id: String,
        station_id: String,
    },
    /// Cancel sent dishes of an order with no table (Counter / Takeaway /
    /// Delivery): the till's lines with the quantity to cancel. One cancel
    /// slip per kitchen, named by `place`.
    CounterCancel {
        lines: Vec<crate::domain::RunningLine>,
        reason: String,
        #[serde(default)]
        prepared: bool,
        place: String,
    },
    /// NC (or charge again) on a dish of an order with no table.
    CounterComplimentary {
        line: crate::domain::RunningLine,
        on: bool,
        #[serde(default)]
        reason: String,
        place: String,
    },
    /// An order with no table — or one dish of it — goes to a table.
    CounterToTable {
        table_id: String,
        lines: Vec<crate::domain::CartLine>,
        mode: crate::store::CounterSeat,
        #[serde(default)]
        draft_id: Option<String>,
    },
}

impl RunningAction {
    /// What the person asked the shop device for, in a few words — the
    /// button's own words where it has one. An extra till names a refused
    /// request by this ("Merge tables: That table is free …"), never by
    /// what it would have said had the shop done it.
    pub fn request_name(&self) -> &'static str {
        match self {
            Self::Cancel { .. } => "Cancel item",
            Self::CancelBatch { .. } => "Cancel marked",
            Self::Complimentary { on: true, .. } => "Complimentary item",
            Self::Complimentary { on: false, .. } => "Charge again",
            Self::MoveLines { .. } => "Move item",
            Self::Split { .. } => "Split bill",
            Self::MoveTable { .. } => "Move table",
            Self::Merge { .. } => "Merge tables",
            Self::PrintBill { .. } | Self::PrintCounterBill { .. } => "Print bill",
            Self::TableReady { .. } => "Free table",
            Self::SeatTable { .. } => "Seat guests",
            Self::UndoBill { .. } => "Undo bill",
            Self::BumpPending { .. } => "Change quantity",
            Self::SeatPending { .. } => "Order to table",
            Self::ReseatPending { .. } => "Change table",
            Self::FireCourse { .. } => "Fire course",
            Self::HoldLine { held: true, .. } => "Hold item",
            Self::HoldLine { held: false, .. } => "Unhold item",
            Self::WaiterCall { .. } => "Call waiter",
            Self::ClearWaiterCall { .. } => "Clear waiter call",
            Self::SetLinePricing { .. } => "Change price",
            Self::SetLineStation { .. } => "Choose kitchen",
            Self::CounterCancel { lines, .. } if lines.len() > 1 => "Cancel marked",
            Self::CounterCancel { .. } => "Cancel item",
            Self::CounterComplimentary { on: true, .. } => "Complimentary item",
            Self::CounterComplimentary { on: false, .. } => "Charge again",
            Self::CounterToTable { mode: crate::store::CounterSeat::Move, .. } => "Move table",
            Self::CounterToTable { mode: crate::store::CounterSeat::Merge, .. } => "Merge tables",
            Self::CounterToTable { .. } => "Move item",
        }
    }
}

/// Light till writes that already live in the open cart. Full `reload_all` +
/// `load_table_cart` after these froze −/+ for seconds (UI looked dead, then
/// jumped). Callers bump the cart locally and refresh floor lists only.
pub fn running_action_skips_full_reload(action: &RunningAction) -> bool {
    matches!(
        action,
        RunningAction::SetLinePricing { .. }
            | RunningAction::SetLineStation { .. }
            | RunningAction::BumpPending { .. }
            | RunningAction::HoldLine { .. }
            // A waiter call only marks the table's tile.
            | RunningAction::WaiterCall { .. }
            | RunningAction::ClearWaiterCall { .. }
            // Print bill only bumps table state + running lines — not the whole menu.
            | RunningAction::PrintBill { .. }
            | RunningAction::PrintCounterBill { .. }
    )
}

#[cfg(test)]
mod running_action_reload_tests {
    use super::*;

    #[test]
    fn qty_hold_and_pricing_skip_full_reload() {
        assert!(running_action_skips_full_reload(&RunningAction::BumpPending {
            table_id: "t".into(),
            product_id: "p".into(),
            delta_milli: -1000,
            area: String::new(),
            station_id: None,
        }));
        assert!(running_action_skips_full_reload(&RunningAction::HoldLine {
            line_id: "l".into(),
            held: true,
        }));
        assert!(running_action_skips_full_reload(&RunningAction::SetLinePricing {
            line_id: "l".into(),
            unit_price_paise: 1,
            line_total_paise: -1,
        }));
        assert!(running_action_skips_full_reload(&RunningAction::SetLineStation {
            line_id: "l".into(),
            station_id: String::new(),
        }));
        assert!(running_action_skips_full_reload(&RunningAction::PrintBill {
            table_id: "t1".into(),
        }));
        // A waiter call only marks the table's tile: the floor list
        // refreshes, the open order and the menu stay as they are.
        assert!(running_action_skips_full_reload(&RunningAction::WaiterCall {
            table_id: "t1".into(),
            kind: "service".into(),
        }));
        assert!(running_action_skips_full_reload(&RunningAction::ClearWaiterCall {
            table_id: "t1".into(),
        }));
        assert!(!running_action_skips_full_reload(&RunningAction::Cancel {
            line_id: "l".into(),
            qty_milli: Some(1000),
            reason: "x".into(),
            prepared: false,
        }));
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteRunningRequest {
    #[serde(default)]
    pub approval_pin: String,
    pub request: RunningAction,
}

/// A shop server found on this Wi‑Fi.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundServer {
    /// `ip:port` to pair with.
    pub host: String,
    /// The restaurant's name, so the waiter picks the right one.
    pub venue: String,
    /// The Server's id (empty from an older Server).
    #[serde(default)]
    pub server_id: String,
}

/// One tender inside a split bill. Amounts are minor units and must sum to
/// the charged total on the Server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteTender {
    pub pay: String,
    pub amount_paise: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteSaleRequest {
    pub draft: SaleDraft,
    pub pay: String,
    pub customer_id: Option<String>,
    /// When set and customer_id is missing, Server creates/finds by name.
    #[serde(default)]
    pub customer_name: Option<String>,
    /// Prefer Server table by name (Client UUIDs differ).
    #[serde(default)]
    pub table_name: Option<String>,
    pub table_id: Option<String>,
    /// Split tenders. Empty means a single tender in `pay`.
    #[serde(default)]
    pub payments: Vec<RemoteTender>,
    /// Settle & Save: cash handed over, and a tip (staff's, not a sale).
    #[serde(default)]
    pub tendered_paise: i64,
    #[serde(default)]
    pub tip_paise: i64,
    /// Loyalty points to debit on the Server (Client already discounted the cart).
    #[serde(default)]
    pub redeem_loyalty_points: i64,
    /// Wallet paise to debit on the Server.
    #[serde(default)]
    pub redeem_wallet_paise: i64,
    /// Voucher code + paise to debit on the Server.
    #[serde(default)]
    pub redeem_voucher_code: String,
    #[serde(default)]
    pub redeem_voucher_paise: i64,
    /// Open counter draft to close when this sale commits.
    #[serde(default)]
    pub counter_draft_id: Option<String>,
    /// The customer's phone as the till typed it (with or without a name).
    #[serde(default)]
    pub customer_phone: String,
    /// The counter chose to send this bill on WhatsApp; the shop device
    /// sends it.
    #[serde(default)]
    pub whatsapp_bill: bool,
    /// The counter ticked SMS: the shop device queues the bill SMS for its
    /// gateway phone.
    #[serde(default)]
    pub sms_bill: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteParkCounterDraftRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub snapshot: CounterDeskSnapshot,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteCounterDraftCloseRequest {
    pub draft_id: String,
    pub sale_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteCounterDraftDiscardRequest {
    pub id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteSettleRequest {
    pub customer_id: Option<String>,
    #[serde(default)]
    pub customer_name: Option<String>,
    pub amount_paise: i64,
    pub pay: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteUndoRequest {
    pub sale_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteSaleAction {
    pub sale_id: String,
    #[serde(default)]
    pub reason: String,
    /// A manager's PIN when the signed-in person may not void/refund;
    /// checked on the Server.
    #[serde(default)]
    pub approval_pin: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteKotAdvance {
    pub kot_id: String,
    /// Status the tablet saw when tapped (`KotStatus::as_str`). Empty from
    /// older devices: advance whatever it is now.
    #[serde(default)]
    pub from: String,
}

/// Correct a bill the Server owns. The Client never edits its own sales cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteAmendRequest {
    pub sale_id: String,
    pub draft: SaleDraft,
    pub pay: String,
    pub reason: String,
}

/// A waiter flags a table "guests are done — bill, please".
/// The Server marks it Payment pending; release still needs payment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteTableBillingRequest {
    #[serde(default)]
    pub table_id: Option<String>,
    #[serde(default)]
    pub table_name: Option<String>,
}

/// Fire a kitchen ticket from a terminal's cart without charging it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteKotRequest {
    pub draft: SaleDraft,
    /// Prefer Server table by name (Client UUIDs differ).
    #[serde(default)]
    pub table_name: Option<String>,
    #[serde(default)]
    pub table_id: Option<String>,
}

/// Recovery print: selected sent lines again (paper only — not a new Send).
/// Client asks; Server prints on its kitchen printers. Gated by person Reprint.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteKotReprintLine {
    pub kot_id: String,
    /// Stored `running_lines.id` — Server filters the slip to these dishes.
    #[serde(default)]
    pub line_id: String,
    pub name: String,
    pub qty: i64,
    pub qty_milli: i64,
    #[serde(default)]
    pub unit_label: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub applied_modifiers: Vec<crate::domain::ModifierOption>,
    #[serde(default)]
    pub station_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteKotReprintRequest {
    #[serde(default)]
    pub table_name: Option<String>,
    #[serde(default)]
    pub table_id: Option<String>,
    pub lines: Vec<RemoteKotReprintLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairOk {
    pub ok: bool,
    pub venue_title: String,
    pub port: u16,
    /// This phone's own key to the Server (the pairing code is not kept).
    #[serde(default)]
    pub device_token: String,
    /// The Server's id, kept by the device to find it again.
    #[serde(default)]
    pub server_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairRequest {
    pub code: String,
    /// Shown in the Server's list of paired phones.
    #[serde(default)]
    pub device_name: String,
    /// Stable install id from the client — upserts the same Other-devices row.
    #[serde(default)]
    pub device_id: String,
}

/// A PIN typed on a phone, checked by the Server. `staff_id` None = Owner.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    #[serde(default)]
    pub staff_id: Option<String>,
    pub pin: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoginOk {
    pub session: String,
    pub staff: StaffMember,
}

/// Client → Server: signed-in person changes their own unlock PIN.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteOwnPinRequest {
    pub pin: String,
}

/// Client → Server: signed-in person changes their optional login password.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteOwnPasswordRequest {
    pub password: String,
}

/// Headers a phone sends: its pairing, who is signed in, and the request's
/// own id (a retry with the same id is answered, not done again).
pub const HEADER_DEVICE: &str = "X-Kumkaj-Device";
pub const HEADER_SESSION: &str = "X-Kumkaj-Session";
pub const HEADER_REQUEST: &str = "X-Kumkaj-Request";
/// The snapshot revision a device already holds (`/sync` answers 304 when
/// the books are still that).
pub const HEADER_IF_NONE_MATCH: &str = "If-None-Match";
/// The LAN protocol both sides speak, on every request and every reply.
pub const HEADER_PROTOCOL: &str = "X-Kumkaj-Protocol";

/// What the Server and its devices say to each other (routes, bodies, the
/// snapshot). Bump it with any change an older build would misread; the
/// two sides then say "update the app" instead of failing quietly (an old
/// device read a newer snapshot as "no reply" and looked offline for ever).
/// Bumped to 2 for WebSocket `/ws` + revisioned deltas (`lan_ws.rs`).
/// Bumped to 3 for Client recovery KOT print (`POST /kot_reprint`).
/// Bumped to 4 for Client Fire course / Hold line / Waiter call + sale
/// loyalty/wallet/voucher redeem fields on `/sale`.
/// Bumped to 5 for Client Clear waiter call (`clear_waiter_call` on
/// `/running`): a protocol-4 Server answered it "running json: unknown
/// variant".
/// Mismatched peers get 426 on every route (including `/wait` and `/sync`):
/// update the shop device and every extra till together.
pub const LAN_PROTOCOL: u32 = 5;

/// Longest a device's `/wait` is held open before the Server answers anyway.
pub const WAIT_MAX_SECS: u64 = 30;

/// Replies at least this big are gzipped for a device that accepts it (a
/// busy shop's books are ~1 MB of JSON; gzipped, about a tenth).
const GZIP_FROM_BYTES: usize = 8 * 1024;

/// Largest request the Server reads (a big bill is a few KB).
const MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;

pub fn server_is_running() -> bool {
    SERVER_RUNNING.load(Ordering::SeqCst) && LAN_ENABLED.load(Ordering::SeqCst)
}

// ---------------------------------------------------------- Windows firewall

/// Inbound rule that lets phones on the shop Wi‑Fi reach this PC. The MSI
/// installs per user (no admin), so the app adds it on request through one
/// Windows admin prompt.
pub const FIREWALL_RULE: &str = "Kumkaj Khaynjo LAN";

/// Other devices can reach the listener through this computer's firewall:
/// on Windows our rule exists; on Linux firewalld or ufw (when one is on)
/// has our ports open. True where there is no firewall to speak of (or no
/// way to tell — never nag for nothing). Blocking (runs `netsh` /
/// `firewall-cmd`): call it off the UI thread.
pub fn firewall_allows_phones() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("netsh")
            .args(["advfirewall", "firewall", "show", "rule"])
            .arg(format!("name={FIREWALL_RULE}"))
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            // Cannot tell (no netsh): do not nag.
            .map(|o| o.status.success())
            .unwrap_or(true)
    }
    #[cfg(target_os = "linux")]
    {
        match linux_firewall() {
            LinuxFirewall::Firewalld => std::process::Command::new("firewall-cmd")
                .arg(format!("--query-port={DEFAULT_PORT}/tcp"))
                .output()
                .map(|o| o.status.success())
                .unwrap_or(true),
            LinuxFirewall::Ufw => {
                OPENED_HERE.load(Ordering::SeqCst)
                    || ["/etc/ufw/user.rules", "/lib/ufw/user.rules"]
                        .iter()
                        .filter_map(|f| std::fs::read_to_string(f).ok())
                        .any(|rules| ufw_rules_allow(&rules, DEFAULT_PORT))
            }
            LinuxFirewall::None => true,
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        true
    }
}

/// Which Linux firewall guards this computer (one that is on).
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinuxFirewall {
    Firewalld,
    Ufw,
    None,
}

#[cfg(target_os = "linux")]
fn linux_firewall() -> LinuxFirewall {
    let firewalld = std::process::Command::new("firewall-cmd")
        .arg("--state")
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "running");
    if firewalld {
        return LinuxFirewall::Firewalld;
    }
    let ufw = std::fs::read_to_string("/etc/ufw/ufw.conf").is_ok_and(|conf| ufw_conf_enabled(&conf));
    if ufw { LinuxFirewall::Ufw } else { LinuxFirewall::None }
}

/// Our ports were opened from this app in this run (ufw's rules file is not
/// always readable without root).
#[cfg(target_os = "linux")]
static OPENED_HERE: AtomicBool = AtomicBool::new(false);

/// ufw's own switch in `/etc/ufw/ufw.conf`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn ufw_conf_enabled(conf: &str) -> bool {
    conf.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .any(|l| l.replace(' ', "").eq_ignore_ascii_case("ENABLED=yes"))
}

/// ufw's rules let TCP `port` in.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn ufw_rules_allow(rules: &str, port: u16) -> bool {
    let want = format!("--dport {port} ");
    rules.lines().any(|l| l.contains("-j ACCEPT") && l.contains(&want) && !l.contains("-p udp"))
}

/// Add the inbound rule (TCP 7847 + UDP 7848, this exe only, local subnet only, every
/// network profile — shop Wi‑Fi is often marked Public). This exe's older
/// rules go first: "Cancel" on Windows' own first prompt leaves block rules,
/// and a block rule beats an allow rule. Blocking until the person answers
/// the admin prompt: call it off the UI thread.
pub fn allow_phones_through_firewall() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = exe.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$exe = '{exe}'; $rule = '{FIREWALL_RULE}';
             netsh advfirewall firewall delete rule name=all program=\"$exe\" | Out-Null
             netsh advfirewall firewall delete rule name=\"$rule\" | Out-Null
             netsh advfirewall firewall add rule name=\"$rule\" dir=in action=allow protocol=TCP localport={tcp} program=\"$exe\" remoteip=localsubnet profile=any | Out-Null
             netsh advfirewall firewall add rule name=\"$rule\" dir=in action=allow protocol=UDP localport={udp} program=\"$exe\" remoteip=localsubnet profile=any | Out-Null",
            tcp = DEFAULT_PORT,
            udp = DISCOVERY_PORT,
        );
        let encoded = base64_utf16le(&script);
        let outer = format!(
            "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden \
             -ArgumentList '-NoProfile','-EncodedCommand','{encoded}'"
        );
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &outer])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err("Windows did not allow it (the admin prompt was declined)".into());
        }
        if !firewall_allows_phones() {
            return Err("The firewall rule was not added — ask whoever runs this PC's admin account".into());
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        // One admin prompt (polkit) for both ports, like Windows' UAC.
        let script = match linux_firewall() {
            LinuxFirewall::Firewalld => format!(
                "firewall-cmd --permanent --add-port={DEFAULT_PORT}/tcp --add-port={DISCOVERY_PORT}/udp && firewall-cmd --reload"
            ),
            LinuxFirewall::Ufw => format!("ufw allow {DEFAULT_PORT}/tcp && ufw allow {DISCOVERY_PORT}/udp"),
            LinuxFirewall::None => return Ok(()),
        };
        let out = std::process::Command::new("pkexec")
            .args(["sh", "-c", &script])
            .output()
            .map_err(|e| format!("No admin prompt on this computer (pkexec: {e}) — open TCP {DEFAULT_PORT} and UDP {DISCOVERY_PORT} in its firewall"))?;
        if !out.status.success() {
            return Err(match out.status.code() {
                Some(126) | Some(127) => "The admin prompt was declined".to_string(),
                _ => String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("The firewall did not change").to_string(),
            });
        }
        OPENED_HERE.store(true, Ordering::SeqCst);
        if !firewall_allows_phones() {
            return Err(format!("The firewall still blocks TCP {DEFAULT_PORT} — open it in the firewall settings"));
        }
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Ok(())
    }
}

/// PowerShell `-EncodedCommand` wants base64 of UTF‑16LE; no quoting games.
#[cfg(any(windows, test))]
fn base64_utf16le(text: &str) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Spawn (or resume) the shop LAN listener. Extra tills stay off until this is called.
///
/// Binds TCP **before** discovery answers. A previous bug advertised the shop
/// on UDP while port 7847 was still held by another process — Clients found
/// the real venue name, typed the right pairing code, and got "Wrong pairing
/// code" from the wrong books on that port.
pub fn ensure_server(db_path: PathBuf) -> Result<(), String> {
    LAN_ENABLED.store(true, Ordering::SeqCst);
    if SERVER_RUNNING.load(Ordering::SeqCst) {
        let same = SERVER_DB_PATH.lock().unwrap().as_ref() == Some(&db_path);
        if same {
            return Ok(());
        }
        // Different shop books — free the port and bind this one.
        stop_server();
        for _ in 0..100 {
            if !SERVER_RUNNING.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if SERVER_RUNNING.load(Ordering::SeqCst) {
            return Err(format!(
                "Could not free port {DEFAULT_PORT} for this shop — restart the app"
            ));
        }
        *SERVER_DB_PATH.lock().unwrap() = None;
    }
    if SERVER_RUNNING.swap(true, Ordering::SeqCst) {
        let same = SERVER_DB_PATH.lock().unwrap().as_ref() == Some(&db_path);
        if same {
            return Ok(());
        }
        SERVER_RUNNING.store(false, Ordering::SeqCst);
        return Err("Shop LAN is starting — tap Allow extra tills again".into());
    }
    // Made now, so the first device to find this Server learns its id.
    if let Ok(store) = Store::open_path(&db_path) {
        let _ = store.lan_server_id();
    }
    let addr = SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT));
    let listener = match TcpListener::bind(addr) {
        Ok(listener) => listener,
        Err(e) => {
            SERVER_RUNNING.store(false, Ordering::SeqCst);
            return Err(format!(
                "Port {DEFAULT_PORT} is busy — close the other shop app on this computer, then Allow extra tills again ({e})"
            ));
        }
    };
    *SERVER_DB_PATH.lock().unwrap() = Some(db_path.clone());
    let venue_path = db_path.clone();
    let _ = thread::Builder::new()
        .name("khaynjo-discovery".into())
        .spawn(move || run_discovery_responder(&venue_path));
    let watch_path = db_path.clone();
    let _ = thread::Builder::new()
        .name("khaynjo-books-watch".into())
        .spawn(move || watch_books(&watch_path, &|| LAN_ENABLED.load(Ordering::SeqCst)));
    let _handle: JoinHandle<()> = thread::Builder::new()
        .name("kumkaj-lan".into())
        .spawn(move || {
            let _awake = KeepAwake::hold();
            if let Err(e) = serve(listener, db_path, &|| LAN_ENABLED.load(Ordering::SeqCst)) {
                eprintln!("Kumkaj LAN server stopped: {e}");
                diag::error(Cat::Lan, "lan_server_stopped", &e);
            }
            SERVER_RUNNING.store(false, Ordering::SeqCst);
            *SERVER_DB_PATH.lock().unwrap() = None;
        })
        .map_err(|e| {
            SERVER_RUNNING.store(false, Ordering::SeqCst);
            *SERVER_DB_PATH.lock().unwrap() = None;
            e.to_string()
        })?;
    Ok(())
}

/// Stop accepting extra tills. The shop books stay on this device (same role a
/// future cloud drain will sync). The listen thread exits on the next accept poll.
pub fn stop_server() {
    LAN_ENABLED.store(false, Ordering::SeqCst);
}

/// Answer devices on `listener` while `keep_going` says so, one thread per
/// request. The shop's listener and the tests' own (on a spare port) run
/// this same loop.
pub fn serve(listener: TcpListener, db_path: PathBuf, keep_going: &dyn Fn() -> bool) -> Result<(), String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;
    let guard = Arc::new(Guard::default());
    let active = Arc::new(AtomicUsize::new(0));
    while keep_going() {
        match listener.accept() {
            Ok((mut stream, peer)) => {
                // Accepted sockets inherit non-blocking on some systems.
                let _ = stream.set_nonblocking(false);
                if active.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                    // "Not now", said at once — the device tries again.
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
                    let busy = Reply::refuse(503, "The shop's server is busy — trying again", "retry");
                    let _ = write_http(&mut stream, busy.status, busy.content_type, &busy.body, false);
                    continue;
                }
                let path = db_path.clone();
                let guard = Arc::clone(&guard);
                let served = Served::start(&active);
                let _ = thread::spawn(move || {
                    let _served = served;
                    if let Err(e) = handle_client(stream, &path, &peer.ip().to_string(), &guard) {
                        eprintln!("Kumkaj LAN request error: {e}");
                        diag::warn(Cat::Lan, "lan_request_error", &e);
                    }
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                eprintln!("Kumkaj LAN accept: {e}");
                diag::warn(Cat::Lan, "lan_accept", e.to_string());
                thread::sleep(Duration::from_millis(80));
            }
        }
    }
    Ok(())
}

/// Most requests served at once. A device holds one open (`/wait`) and
/// sends one more now and then: this covers a busy shop many times over,
/// while a flood from one misbehaving host cannot use up the Server's
/// threads (each connection is a thread).
const MAX_CONNECTIONS: usize = 64;

/// One connection being served, counted while it lives.
struct Served(Arc<AtomicUsize>);

impl Served {
    fn start(active: &Arc<AtomicUsize>) -> Self {
        active.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(active))
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

// ---- Books revision: answer "has anything changed?" without the books ------

/// The Server's books as devices last saw them: per books file, a revision
/// that changes whenever anything on the snapshot does, and a bell for the
/// devices waiting on `/wait` (and for this device's own screens).
struct BooksWatch {
    revs: Mutex<std::collections::HashMap<PathBuf, String>>,
    changed: Condvar,
    hook: Mutex<Option<fn()>>,
    /// A write already rebuilt the revision — the watcher should look again
    /// without waiting out its poll sleep.
    nudge: AtomicBool,
}

fn books_watch() -> &'static BooksWatch {
    static WATCH: OnceLock<BooksWatch> = OnceLock::new();
    WATCH.get_or_init(|| BooksWatch {
        revs: Mutex::new(std::collections::HashMap::new()),
        changed: Condvar::new(),
        hook: Mutex::new(None),
        nudge: AtomicBool::new(false),
    })
}

/// Called (from a Server thread) when the books changed — a waiter's KOT,
/// a payment from a tablet — so this device's own screens refresh at once.
pub fn set_books_changed_hook(hook: fn()) {
    *books_watch().hook.lock().unwrap() = Some(hook);
}

/// A snapshot's revision: its hash, short (the books are the same exactly
/// when their snapshot is).
fn snapshot_rev(json: &str) -> String {
    hex::encode(&Sha256::digest(json.as_bytes())[..10])
}

/// Record the revision of the books at `db_path`; ring the bell when it moved.
fn note_rev(db_path: &Path, rev: &str) {
    let watch = books_watch();
    {
        let mut revs = watch.revs.lock().unwrap();
        if revs.get(db_path).is_some_and(|r| r == rev) {
            return;
        }
        revs.insert(db_path.to_path_buf(), rev.to_string());
    }
    watch.nudge.store(true, Ordering::Release);
    watch.changed.notify_all();
    if let Some(hook) = *watch.hook.lock().unwrap() {
        hook();
    }
}

/// Rebuild the snapshot revision now and wake every `/wait`er (and this
/// device's own screens). Call after any commit that changes what paired
/// devices see — do not leave them for the watcher's next poll.
pub fn publish_books(store: &Store) {
    if let Ok((json, rev)) = snapshot_json(store) {
        note_rev(store.db_path(), &rev);
        if let Ok(mut snap) = serde_json::from_str::<SyncSnapshot>(&json) {
            snap.rev = rev.clone();
            crate::lan_ws::on_books_changed(store.db_path(), &rev, &snap);
        }
    }
}

/// The current books as a snapshot, its JSON (without the revision) and
/// the revision.
pub fn snapshot_json_public(store: &Store) -> Result<(String, String), String> {
    snapshot_json(store)
}

fn snapshot_json(store: &Store) -> Result<(String, String), String> {
    let snap = build_snapshot(store)?;
    let json = serde_json::to_string(&snap).map_err(|e| e.to_string())?;
    let rev = snapshot_rev(&json);
    Ok((json, rev))
}

/// How often the watcher looks for new commits (one cheap read each time).
/// Interrupted early when `publish_books` / `note_rev` nudges the Condvar.
const WATCH_EVERY: Duration = Duration::from_millis(100);
/// Rebuilt at least this often anyway: the day can roll over, and a paid
/// table frees itself after a while, with no one writing.
const REBUILD_EVERY: Duration = Duration::from_secs(30);

/// Keep the books' revision current while `keep_going` says so. SQLite's
/// `data_version` moves whenever any other connection (the counter's
/// screen, a device's request) commits; only then is the snapshot rebuilt
/// and hashed, and waiting devices are woken only if it really changed.
/// Writes that already called `publish_books` also nudge this loop so a
/// second look does not wait out the full poll.
pub(crate) fn watch_books(db_path: &Path, keep_going: &dyn Fn() -> bool) {
    let Ok(store) = Store::open_path(db_path) else {
        return;
    };
    let mut seen = None;
    let mut built = Instant::now();
    while keep_going() {
        let nudged = books_watch().nudge.swap(false, Ordering::AcqRel);
        let version = store.data_version().ok();
        if nudged || version != seen || built.elapsed() >= REBUILD_EVERY {
            seen = version;
            built = Instant::now();
            if let Ok((json, rev)) = snapshot_json(&store) {
                note_rev(db_path, &rev);
                if let Ok(mut snap) = serde_json::from_str::<SyncSnapshot>(&json) {
                    snap.rev = rev.clone();
                    crate::lan_ws::on_books_changed(db_path, &rev, &snap);
                }
            }
        }
        let watch = books_watch();
        let revs = watch.revs.lock().unwrap();
        let (_guard, _) = watch.changed.wait_timeout(revs, WATCH_EVERY).unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

/// `/wait`: answer at once if the books are no longer `rev`, else when they
/// change, else after `secs` — with the revision they have then.
fn wait_for_change(db_path: &Path, rev: &str, secs: u64) -> Result<Reply, String> {
    let watch = books_watch();
    if !watch.revs.lock().unwrap().contains_key(db_path) {
        // No watcher has looked yet (just started): look now.
        let store = Store::open_path(db_path)?;
        note_rev(db_path, &snapshot_json(&store)?.1);
    }
    let deadline = Instant::now() + Duration::from_secs(secs.clamp(1, WAIT_MAX_SECS));
    let mut revs = watch.revs.lock().unwrap();
    while revs.get(db_path).is_some_and(|r| r == rev) {
        let Some(left) = deadline.checked_duration_since(Instant::now()) else {
            break;
        };
        revs = watch.changed.wait_timeout(revs, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
    }
    let now = revs.get(db_path).cloned().unwrap_or_default();
    Ok(Reply::json(serde_json::json!({ "rev": now })))
}

/// `/item-image?key=…`: one dish/category photo as hex JSON (paired devices).
/// Sync carries keys only; Clients (esp. Android, no shelf pack) pull bytes here.
fn item_image_reply(store: &Store, key_raw: &str) -> Result<Reply, String> {
    let key = percent_decode(key_raw.trim());
    if key.is_empty() {
        return Ok(Reply::refuse(400, "image key required", ""));
    }
    // Only a photo file may leave this way — never `custom:../khaynjo.sqlite3`
    // (the books, PIN hashes included, sit one folder up).
    if !image_key_is_safe(&key) {
        return Ok(Reply::refuse(404, "unknown image key", ""));
    }
    let dir = store.item_images_dir()?;
    let path = match key.as_str() {
        k if k.starts_with("custom:") => {
            let name = &k["custom:".len()..];
            let item = dir.join(name);
            // Venue logo lives under brand_images/; dish photos under item_images/.
            if item.is_file() {
                item
            } else if let Ok(brand) = store.brand_images_dir() {
                brand.join(name)
            } else {
                item
            }
        }
        k if k.starts_with("shelf:") => crate::menu_images::resolve_image_path(Some(k), "", &dir),
        _ => {
            return Ok(Reply::refuse(404, "unknown image key", ""));
        }
    };
    if !path.is_file() {
        return Ok(Reply::refuse(404, "photo not on this shop", ""));
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > 4 * 1024 * 1024 {
        return Ok(Reply::refuse(404, "photo not on this shop", ""));
    }
    Ok(Reply::json(serde_json::json!({
        "ok": true,
        "hex": hex::encode(bytes),
    })))
}

/// `/item-image` keys the shop itself writes: `custom:<bare>.webp` (dish,
/// category, venue mark — one file name, no folder; older shops may still
/// hold a .png/.jpg) or `shelf:<folder>/<file>.webp` inside the bundled
/// catalogue. Anything that could climb out of those folders is refused.
fn image_key_is_safe(key: &str) -> bool {
    let plain = |part: &str| {
        !part.is_empty()
            && part.len() <= 128
            && !part.starts_with('.')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    let photo = |name: &str| {
        name.rsplit_once('.')
            .is_some_and(|(_, ext)| crate::media::is_image_ext(ext))
    };
    if let Some(file) = key.strip_prefix("custom:") {
        return plain(file) && photo(file);
    }
    if let Some(rel) = key.strip_prefix(crate::menu_images::SHELF_KEY_PREFIX) {
        let parts: Vec<&str> = rel.split('/').collect();
        return (1..=3).contains(&parts.len())
            && parts.iter().all(|p| plain(p))
            && photo(rel);
    }
    false
}

/// Decode `%XX` and `+` in a query value (`shelf:a/b.webp` stays readable).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let h = |c: u8| -> Option<u8> {
                    match c {
                        b'0'..=b'9' => Some(c - b'0'),
                        b'a'..=b'f' => Some(c - b'a' + 10),
                        b'A'..=b'F' => Some(c - b'A' + 10),
                        _ => None,
                    }
                };
                if let (Some(a), Some(b)) = (h(bytes[i + 1]), h(bytes[i + 2])) {
                    out.push((a << 4) | b);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// `/sync`: the books, or 304 when the device already has this revision.
fn sync_reply(store: &Store, have: Option<&str>) -> Result<Reply, String> {
    let (json, rev) = snapshot_json(store)?;
    note_rev(store.db_path(), &rev);
    if let Ok(mut snap) = serde_json::from_str::<SyncSnapshot>(&json) {
        snap.rev = rev.clone();
        crate::lan_ws::on_books_changed(store.db_path(), &rev, &snap);
    }
    if have.map(|h| h.trim().trim_matches('"')) == Some(rev.as_str()) {
        return Ok(Reply {
            status: 304,
            body: String::new(),
            content_type: "application/json",
        });
    }
    let seq = crate::lan_ws::tip_seq(store.db_path()).unwrap_or(0);
    // The revision goes in front; it was not part of what was hashed.
    let body = if seq > 0 {
        format!("{{\"rev\":\"{rev}\",\"seq\":{seq},{}", &json[1..])
    } else {
        format!("{{\"rev\":\"{rev}\",{}", &json[1..])
    };
    Ok(Reply {
        status: 200,
        body,
        content_type: "application/json",
    })
}

/// Holds the computer awake (no sleep, no idle suspend) while the LAN server
/// runs; let go when it stops. Best effort: where the system offers no way,
/// nothing happens.
struct KeepAwake {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    child: Option<std::process::Child>,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

#[cfg(windows)]
const ES_CONTINUOUS: u32 = 0x8000_0000;
#[cfg(windows)]
const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;

impl KeepAwake {
    fn hold() -> Self {
        #[cfg(windows)]
        {
            // Per thread: this server thread holds it until it ends.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
            Self {}
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        {
            use std::process::{Command, Stdio};
            let pid = std::process::id().to_string();
            // The helper ends with this app even if the app is killed.
            let mut cmd = if cfg!(target_os = "linux") {
                let mut c = Command::new("systemd-inhibit");
                c.args(["--what=sleep:idle", "--who=Kumkaj Khaynjo", "--why=Devices are connected to this shop's server", "--mode=block"]);
                c.args(["tail", &format!("--pid={pid}"), "-f", "/dev/null"]);
                c
            } else {
                let mut c = Command::new("caffeinate");
                c.args(["-i", "-w", &pid]);
                c
            };
            let child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
            Self { child }
        }
        #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
        {
            Self {}
        }
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn build_snapshot(store: &Store) -> Result<SyncSnapshot, String> {
    let mut recent_sales = store.recent_sales(40)?;
    for sale in &mut recent_sales {
        sale.lines = store.sale_lines(&sale.id).unwrap_or_default();
    }
    let staff = store
        .list_staff()?
        .into_iter()
        .map(StaffMember::for_devices)
        .collect();
    Ok(SyncSnapshot {
        venue_title: store.venue_title().unwrap_or_default(),
        products: store.list_products(true)?,
        customers: store.list_customers()?,
        staff,
        ledger: store.list_all_credit_ledger(2000)?,
        tables: store.list_tables()?,
        recent_sales,
        today: store.today_totals()?,
        outstanding_credit_paise: store.outstanding_credit_total()?,
        day_close_text: store.day_close_summary()?,
        open_kots: store.list_open_kots()?,
        categories: store.list_categories()?,
        stations: store.list_stations()?,
        branch_name: store.active_branch().map(|b| b.name).unwrap_or_default(),
        org_name: store.saved_org_name().unwrap_or_default(),
        venue_icon_key: store
            .venue_icon_key()?
            .unwrap_or_default(),
        fiscal: store.fiscal_settings()?,
        tax_rates: store.list_tax_rates()?,
        running_orders: store.list_running_orders()?,
        counter_drafts: store.list_open_counter_drafts()?,
        server_id: store.lan_server_id()?,
        rev: String::new(),
        seq: 0,
        standard_print_em: store.standard_print_em().ok(),
        bill_header: store.bill_header()?,
        fssai_no: store.fssai_no()?,
        bill_footer: store.bill_footer()?,
        upi_vpa: store.upi_vpa()?,
        upi_payee: store.upi_payee()?,
        shop_prefs: Some(store.shop_prefs_for_sync()?),
    })
}

/// Recovery print: selected sent KOTs again on this Server's kitchen printers.
/// Shared by the Order desk (Server) and `POST /kot_reprint` (Client).
/// Dishes + kitchen + table come from the **stored** KOT by `kot_id` — client
/// names / qty / kitchen / table are not authoritative. When the request
/// carries `line_id`s, only those stored dishes reprint. Unknown ids refused.
/// Kitchen access is `kot_stations` (not `Right::Reprint` — that is bills only).
/// DeviceRole is never a gate.
pub fn reprint_selected_kots(
    store: &Store,
    actor: &StaffMember,
    req: &RemoteKotReprintRequest,
) -> Result<(usize, usize, Vec<String>, Vec<String>), String> {
    if req.lines.is_empty() {
        return Err("Every sent dish is skipped — tap In print on the ones to reprint".into());
    }
    let feats = actor.effective_features();
    let stations = store.list_stations().unwrap_or_default();
    let priority: Vec<String> = store
        .kot_station_priority_csv()
        .ok()
        .flatten()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    let by = actor.name.clone();
    let unassigned = "Kitchen";
    // kot_id → selected running_line ids (empty = whole ticket, legacy).
    let mut by_kot: Vec<(String, Vec<String>)> = Vec::new();
    for line in &req.lines {
        let id = line.kot_id.trim();
        if id.is_empty() {
            return Err("Missing KOT id — send a KOT first, then print again".into());
        }
        let line_id = line.line_id.trim().to_string();
        match by_kot.iter_mut().find(|(k, _)| k == id) {
            Some((_, ids)) => {
                if !line_id.is_empty() && !ids.iter().any(|x| x == &line_id) {
                    ids.push(line_id);
                }
            }
            None => {
                let ids = if line_id.is_empty() {
                    Vec::new()
                } else {
                    vec![line_id]
                };
                by_kot.push((id.to_string(), ids));
            }
        }
    }
    // station_id → (display name, kot_nos, item lines "name|qty")
    let mut groups: Vec<(String, String, Vec<i64>, Vec<String>)> = Vec::new();
    let mut dish_n = 0usize;
    let mut table_label = String::new();
    for (kot_id, line_ids) in &by_kot {
        let (sid, kot_no, stored_table, mut items) =
            store.kot_reprint_payload(kot_id, line_ids)?;
        if items.is_empty() && !line_ids.is_empty() {
            // Counter tickets keep their dishes only on the stored ticket (no
            // running_lines, the cart's line id is a placeholder), so the
            // picked ids match nothing. Print the picked dishes from the
            // ticket's own list by name — still the Server's stored KOT.
            let all = store.kot_reprint_payload(kot_id, &[])?.3;
            let mut used = vec![false; all.len()];
            for want in req.lines.iter().filter(|l| l.kot_id.trim() == kot_id) {
                let name = want.name.trim();
                if name.is_empty() {
                    continue;
                }
                let hit = all.iter().enumerate().position(|(i, item)| {
                    let label = item.split('|').next().unwrap_or("").trim();
                    !used[i]
                        && (label == name
                            || label.starts_with(&format!("{name} ("))
                            || label.starts_with(&format!("{name} [")))
                });
                if let Some(i) = hit {
                    used[i] = true;
                    items.push(all[i].clone());
                }
            }
        }
        if items.is_empty() {
            return Err(format!("KOT {kot_no} has no dishes to print"));
        }
        if table_label.is_empty() && !stored_table.trim().is_empty() {
            table_label = stored_table;
        }
        let name = if sid.is_empty() {
            unassigned.to_string()
        } else {
            stations
                .iter()
                .find(|s| s.id == sid)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| unassigned.to_string())
        };
        if !sid.is_empty() && !feats.allows_kot_station(&sid) {
            return Err(format!("Not allowed to reprint kitchen: {name}"));
        }
        dish_n = dish_n.saturating_add(items.len());
        match groups.iter_mut().find(|(id, _, _, _)| id == &sid) {
            Some((_, _, nos, lines)) => {
                if kot_no > 0 && !nos.contains(&kot_no) {
                    nos.push(kot_no);
                }
                lines.extend(items);
            }
            None => {
                let nos = if kot_no > 0 { vec![kot_no] } else { Vec::new() };
                groups.push((sid, name, nos, items));
            }
        }
    }
    if !priority.is_empty() {
        let mut ordered = Vec::with_capacity(groups.len());
        for id in &priority {
            if let Some(i) = groups.iter().position(|(sid, _, _, _)| sid == id) {
                ordered.push(groups.remove(i));
            }
        }
        ordered.append(&mut groups);
        groups = ordered;
    }
    let now = store
        .fiscal_settings()
        .map(|f| f.format_now())
        .unwrap_or_else(|_| chrono::Local::now().format("%d/%m/%Y %H:%M").to_string());
    let shop = store.venue_title().unwrap_or_default();
    let fmt = store.kot_slip_format().unwrap_or_default();
    let copies = fmt.copies.max(1);
    let mut ok = 0usize;
    let mut errors: Vec<String> = Vec::new();
    let mut kitchen_names: Vec<String> = Vec::new();
    for (station_id, station_name, kot_nos, item_lines) in &groups {
        // No station = no slip (Order desk meaning). Named kitchens still use
        // the owner's Settings → Printers device mapping.
        if !store.station_gets_kot_paper(station_id) {
            continue;
        }
        let kot_nos_joined = if kot_nos.len() > 1 {
            Some(format!(
                "Was KOT No: {}",
                kot_nos
                    .iter()
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        } else {
            None
        };
        let item_refs: Vec<&str> = item_lines.iter().map(String::as_str).collect();
        let area_label = String::new();
        let text = fmt.render(crate::print_share::KotSlipContent {
            kind: crate::print_share::KotSlipKind::Duplicate,
            cancel: false,
            reprint: true,
            shop_name: &shop,
            kot_no: kot_nos.first().copied().unwrap_or(0),
            kot_nos_label: kot_nos_joined.as_deref(),
            when: &now,
            created_by: &by,
            table_label: &table_label,
            station_name: station_name.as_str(),
            area_label: &area_label,
            items: &item_refs,
        });
        let mut printed = false;
        let mut last_err: Option<String> = None;
        {
            match crate::print_share::print_route_using(
                &crate::store::kot_printers_for_kind(
                    &fmt,
                    crate::print_share::KotSlipKind::Duplicate,
                ),
                crate::print_share::PrintKind::Kot,
                crate::print_share::RouteKey::Kot {
                    station_id: station_id.as_str(),
                },
                &text,
                store.db_path().parent(),
                copies.max(1),
            ) {
                Ok(share) if share.opened => printed = true,
                Ok(_) => {
                    last_err = Some(format!(
                        "{station_name}: no printer — Kitchen → Kitchen stations → Printers for this station"
                    ));
                }
                Err(e) => last_err = Some(format!("{station_name}: {e}")),
            }
        }
        if printed {
            ok += 1;
            kitchen_names.push(station_name.clone());
        } else if let Some(e) = last_err {
            errors.push(e);
        }
    }
    if ok == 0 {
        return Err(if errors.is_empty() {
            "Send a KOT first — then include dishes and print selected again".into()
        } else {
            errors.join("; ")
        });
    }
    Ok((dish_n, ok, kitchen_names, errors))
}

/// One cancel-kind slip per kitchen for the given cancelled rows
/// (`station_id`, item line, `table_id`, area). Used by recovery print and
/// by batch cancel (just-cancelled dishes only).
pub fn print_cancelled_kot_rows(
    store: &Store,
    actor: &StaffMember,
    lines: &[(String, String, String, String)],
) -> Result<(usize, usize, Vec<String>, Vec<String>), String> {
    if lines.is_empty() {
        return Err("No cancelled dishes on this order".into());
    }
    let feats = actor.effective_features();
    let stations = store.list_stations().unwrap_or_default();
    let by = actor.name.clone();
    let unassigned = "Kitchen";
    let mut table_id = String::new();
    let mut area_label = String::new();
    let mut groups: Vec<(String, String, Vec<String>)> = Vec::new();
    for (station_id, item, tid, area) in lines {
        if table_id.is_empty() && !tid.is_empty() {
            table_id = tid.clone();
        }
        if area_label.is_empty() && !area.is_empty() {
            area_label = area.clone();
        }
        let name = if station_id.is_empty() {
            unassigned.to_string()
        } else {
            stations
                .iter()
                .find(|s| s.id == *station_id)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| unassigned.to_string())
        };
        if !station_id.is_empty() && !feats.allows_kot_station(station_id) {
            return Err(format!("Not allowed to print kitchen: {name}"));
        }
        match groups.iter_mut().find(|(id, _, _)| id == station_id) {
            Some((_, _, items)) => items.push(item.clone()),
            None => groups.push((station_id.clone(), name, vec![item.clone()])),
        }
    }
    let table_label = if table_id.is_empty() {
        String::new()
    } else {
        store.table_label(&table_id).unwrap_or_default()
    };
    let now = store
        .fiscal_settings()
        .map(|f| f.format_now())
        .unwrap_or_else(|_| chrono::Local::now().format("%d/%m/%Y %H:%M").to_string());
    let shop = store.venue_title().unwrap_or_default();
    let fmt = store.kot_slip_format().unwrap_or_default();
    let copies = fmt.copies.max(1);
    let mut ok = 0usize;
    let mut errors: Vec<String> = Vec::new();
    let mut kitchen_names: Vec<String> = Vec::new();
    let dish_n = lines.len();
    for (station_id, station_name, item_lines) in &groups {
        if !store.station_gets_kot_paper(station_id) {
            continue;
        }
        let item_refs: Vec<&str> = item_lines.iter().map(String::as_str).collect();
        let text = fmt.render(crate::print_share::KotSlipContent {
            kind: crate::print_share::KotSlipKind::Cancelled,
            cancel: true,
            reprint: false,
            shop_name: &shop,
            kot_no: 0,
            kot_nos_label: None,
            when: &now,
            created_by: &by,
            table_label: &table_label,
            station_name: station_name.as_str(),
            area_label: &area_label,
            items: &item_refs,
        });
        let mut printed = false;
        let mut last_err: Option<String> = None;
        match crate::print_share::print_route_using(
            &crate::store::kot_printers_for_kind(&fmt, crate::print_share::KotSlipKind::Cancelled),
            crate::print_share::PrintKind::Kot,
            crate::print_share::RouteKey::Kot {
                station_id: station_id.as_str(),
            },
            &text,
            store.db_path().parent(),
            copies.max(1),
        ) {
            Ok(share) if share.opened => printed = true,
            Ok(_) => {
                last_err = Some(format!(
                    "{station_name}: no printer — Kitchen → Kitchen stations → Printers for this station"
                ));
            }
            Err(e) => last_err = Some(format!("{station_name}: {e}")),
        }
        if printed {
            ok += 1;
            kitchen_names.push(station_name.clone());
        } else if let Some(e) = last_err {
            errors.push(e);
        }
    }
    if ok == 0 {
        return Err(if errors.is_empty() {
            "No cancelled dishes on this order".into()
        } else {
            errors.join("; ")
        });
    }
    Ok((dish_n, ok, kitchen_names, errors))
}

/// One cancel-kind slip per kitchen with **every** cancelled dish still on
/// this open order. Keeps per-item cancel print; this is the batch recovery
/// / “all cancelled at once” path. Gated by `kot_stations` like reprint.
pub fn print_cancelled_kots(
    store: &Store,
    actor: &StaffMember,
    order_id: &str,
) -> Result<(usize, usize, Vec<String>, Vec<String>), String> {
    let lines = store.cancelled_kot_lines(order_id)?;
    print_cancelled_kot_rows(store, actor, &lines)
}

/// Print just-sent KOTs at this (Server) device when the shop prints KOTs
/// automatically. Counter and waiter KOTs both come through here. Returns
/// a problem summary if any ticket failed (the KOTs are sent either way).
pub fn print_sent_kots(store: &Store, kot_ids: &[String]) -> Option<String> {
    if !store.kot_auto_print() {
        return None;
    }
    let mut ok = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for id in kot_ids {
        // "Kitchen (no station)" never prints. Named-station paper still
        // follows Settings → Printers (any device the owner mapped).
        if !store.kot_gets_paper(id) {
            continue;
        }
        match store.print_kot(id) {
            Ok(_) => ok += 1,
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        None
    } else if ok == 0 {
        Some(errors.join("; "))
    } else {
        Some(format!(
            "{ok} slip(s) printed; others failed: {}",
            errors.join("; ")
        ))
    }
}

/// What a table action leaves to do once it is in the books.
#[derive(Debug, Default)]
pub struct RunningDone {
    /// Guest bill text for [`RunningAction::PrintBill`], or CancelBatch UI
    /// status (`batch_ok:` / `batch_noprint:`). Only PrintBill text is paper;
    /// status codes must never reach a printer.
    pub text: Option<String>,
    /// Kitchen tickets it made (a cancel slip, a fired course). The caller
    /// prints them once the books have them — never inside the write, or a
    /// write that rolls back still leaves the kitchen holding its paper.
    /// CancelBatch prints its own slips and leaves this empty.
    pub kots: Vec<String>,
}

impl RunningDone {
    fn none() -> Self {
        Self::default()
    }
}

/// Do a table action on the Server's books. Shared by the LAN endpoint and
/// the counter itself, so both obey the same rights. Returns the bill text
/// and kitchen tickets the action produced, for the caller to print.
pub fn apply_running_action(
    store: &Store,
    actor: &StaffMember,
    approval_pin: Option<&str>,
    action: &RunningAction,
) -> Result<RunningDone, String> {
    match action {
        RunningAction::Cancel { line_id, qty_milli, reason, prepared } => {
            let kot_id = store.cancel_running_line(
                line_id,
                *qty_milli,
                reason,
                *prepared,
                actor,
                approval_pin,
            )?;
            Ok(RunningDone { text: None, kots: vec![kot_id] })
        }
        RunningAction::CancelBatch {
            line_ids,
            reason,
            prepared,
        } => {
            let rows = store.cancel_running_lines_batch(
                line_ids,
                reason,
                *prepared,
                actor,
                approval_pin,
            )?;
            // One Cancelled slip per kitchen for this batch — not N per-item
            // tickets via print_sent_kots. Print here so Client→Server LAN
            // and local counter share the same path.
            let dish_n = rows.len();
            let text = if !store.kot_auto_print() {
                Some(format!("batch_noprint:{dish_n}"))
            } else {
                match print_cancelled_kot_rows(store, actor, &rows) {
                    Ok((n, slips, kitchens, errors)) => {
                        let mut msg = format!(
                            "batch_ok:{n}:{slips}:{}",
                            if kitchens.is_empty() {
                                "Kitchen".into()
                            } else {
                                kitchens.join(" · ")
                            }
                        );
                        if !errors.is_empty() {
                            msg.push('|');
                            msg.push_str(&errors.join("; "));
                        }
                        Some(msg)
                    }
                    Err(e) => Some(format!("batch_ok:{dish_n}:0:|{e}")),
                }
            };
            Ok(RunningDone {
                text,
                kots: Vec::new(),
            })
        }
        RunningAction::CounterCancel { lines, reason, prepared, place } => {
            let kots = store.cancel_counter_lines(lines, reason, *prepared, place, actor, approval_pin)?;
            Ok(RunningDone { text: None, kots })
        }
        RunningAction::CounterComplimentary { line, on, reason, place } => {
            store.set_counter_line_complimentary(line, *on, reason, place, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::CounterToTable { table_id, lines, mode, draft_id } => {
            store.counter_order_to_table(table_id, lines, *mode, draft_id.as_deref(), actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::Complimentary { line_id, on, reason } => {
            store.set_running_line_complimentary(line_id, *on, reason, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::MoveLines { line_ids, to_table_id } => {
            store.move_running_lines(line_ids, to_table_id, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::Split { line_ids } => {
            store.split_running_lines(line_ids, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::MoveTable { from_table_id, to_table_id } => {
            store.move_table(from_table_id, to_table_id, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::Merge { from_table_id, into_table_id } => {
            store.merge_tables(from_table_id, into_table_id, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::PrintBill { table_id } => {
            Ok(RunningDone {
                text: Some(store.print_running_bill(table_id, actor, approval_pin)?),
                kots: Vec::new(),
            })
        }
        RunningAction::PrintCounterBill { lines, place, reprint } => Ok(RunningDone {
            text: Some(store.print_counter_bill(lines, place, *reprint, actor, approval_pin)?),
            kots: Vec::new(),
        }),
        RunningAction::TableReady { table_id } => {
            store.free_table(table_id)?;
            store.audit(actor, "table.ready", table_id)?;
            Ok(RunningDone::none())
        }
        RunningAction::SeatTable { table_id } => {
            store.seat_table(table_id, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::UndoBill { table_id } => {
            store.undo_bill_print(table_id, actor, approval_pin)?;
            Ok(RunningDone::none())
        }
        RunningAction::BumpPending {
            table_id,
            product_id,
            delta_milli,
            area,
            station_id,
        } => {
            let mut product = store
                .get_product(product_id)?
                .ok_or_else(|| "Missing item".to_string())?;
            if product.station_id.trim().is_empty()
                && let Some(sid) = station_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
                && store.list_stations()?.iter().any(|s| s.id == sid)
            {
                product.station_id = sid.to_string();
            }
            store.bump_pending_product(table_id, &product, *delta_milli, area, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::SeatPending { table_id, lines } => {
            store.seat_unsent_lines(table_id, lines, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::ReseatPending {
            from_table_id,
            to_table_id,
        } => {
            store.reseat_pending(from_table_id, to_table_id, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::FireCourse {
            table_id,
            course_no,
        } => {
            let kots = store.fire_course(table_id, *course_no, actor)?;
            Ok(RunningDone { text: None, kots })
        }
        RunningAction::HoldLine { line_id, held } => {
            store.set_line_held(line_id, *held, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::WaiterCall { table_id, kind } => {
            store.queue_waiter_call(table_id, kind, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::ClearWaiterCall { table_id } => {
            store.clear_waiter_calls(table_id, actor)?;
            Ok(RunningDone::none())
        }
        RunningAction::SetLinePricing {
            line_id,
            unit_price_paise,
            line_total_paise,
        } => {
            store.set_running_line_pricing(
                line_id,
                *unit_price_paise,
                *line_total_paise,
                actor,
            )?;
            Ok(RunningDone::none())
        }
        RunningAction::SetLineStation {
            line_id,
            station_id,
        } => {
            store.set_pending_line_station(line_id, station_id, actor)?;
            Ok(RunningDone::none())
        }
    }
}

/// Wrong pairing codes and PINs, counted per key ("pair:<ip>",
/// "login:<device>:<staff>"). Too many and the key waits: a 6‑digit code
/// cannot be guessed from the shop Wi‑Fi, nor a 4‑digit PIN from a phone.
#[derive(Default)]
pub struct Guard {
    fails: crate::locks::Mutex<std::collections::HashMap<String, (u32, Option<std::time::Instant>)>>,
}

const GUARD_TRIES: u32 = 5;
const GUARD_WAIT: Duration = Duration::from_secs(300);
/// Every wrong code from anywhere: past this the pairing door shuts for all.
const GUARD_TRIES_ALL: u32 = 30;

impl Guard {
    fn blocked(&self, key: &str) -> Option<u64> {
        let fails = self.fails.lock().unwrap();
        let until = fails.get(key)?.1?;
        let left = until.saturating_duration_since(std::time::Instant::now());
        (!left.is_zero()).then(|| left.as_secs().max(1))
    }

    fn failed(&self, key: &str, limit: u32) {
        let mut fails = self.fails.lock().unwrap();
        let entry = fails.entry(key.to_string()).or_insert((0, None));
        if entry.1.is_some_and(|t| t <= std::time::Instant::now()) {
            *entry = (0, None);
        }
        entry.0 += 1;
        if entry.0 >= limit {
            entry.1 = Some(std::time::Instant::now() + GUARD_WAIT);
        }
    }

    fn passed(&self, key: &str) {
        self.fails.lock().unwrap().remove(key);
    }
}

/// One HTTP request, read whole (a body can arrive in several packets).
pub struct Request {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
    pub body: String,
}

impl Request {
    pub fn new(method: &str, path: &str, headers: Vec<(String, String)>, body: &str) -> Self {
        Self { method: method.into(), path: path.into(), headers, body: body.into() }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    /// The path without its query string.
    pub fn route(&self) -> &str {
        self.path.split('?').next().unwrap_or("/")
    }

    /// A query-string value (`/wait?rev=ab12&secs=25` → `query("rev")`).
    pub fn query(&self, key: &str) -> Option<&str> {
        self.path
            .split_once('?')?
            .1
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    }

    /// The device reads gzip (ureq's `gzip` feature says so on its own).
    fn accepts_gzip(&self) -> bool {
        self.header("accept-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("gzip"))
    }
}

fn read_request(stream: &mut impl Read) -> Result<Request, String> {
    let mut buf = Vec::with_capacity(8 * 1024);
    let mut chunk = [0u8; 16 * 1024];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 {
            return Err("request head too large".into());
        }
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed before the request was complete".into());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or("").split_whitespace();
    let method = first.next().unwrap_or("GET").to_string();
    let path = first.next().unwrap_or("/").to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let length = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);
    if length > MAX_REQUEST_BYTES {
        return Err("request too large".into());
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connection closed before the request was complete".into());
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    let body = String::from_utf8(body).map_err(|_| "request body is not UTF-8".to_string())?;
    Ok(Request { method, path, headers, body })
}

/// What the Server answers: an HTTP status and a body (JSON by default).
pub struct Reply {
    pub status: u16,
    pub body: String,
    pub content_type: &'static str,
}

impl Reply {
    fn json(value: serde_json::Value) -> Self {
        Self {
            status: 200,
            body: value.to_string(),
            content_type: "application/json",
        }
    }

    fn html(body: String) -> Self {
        Self {
            status: 200,
            body,
            content_type: "text/html; charset=utf-8",
        }
    }

    fn of<T: Serialize>(value: &T) -> Result<Self, String> {
        Ok(Self {
            status: 200,
            body: serde_json::to_string(value).map_err(|e| e.to_string())?,
            content_type: "application/json",
        })
    }

    fn done() -> Self {
        Self::json(serde_json::json!({ "ok": true }))
    }

    /// A refusal the person must read, in the Server's words. `code` tells
    /// the phone what to do about it ("pair_again", "sign_in_again", "wait").
    pub fn refuse(status: u16, message: &str, code: &str) -> Self {
        Self {
            status,
            body: serde_json::json!({ "ok": false, "error": message, "code": code }).to_string(),
            content_type: "application/json",
        }
    }
}

fn handle_client(mut stream: TcpStream, db_path: &Path, peer: &str, guard: &Guard) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let req = match read_request(&mut stream) {
        Ok(req) => req,
        Err(e) => {
            let reply = Reply::refuse(400, &e, "");
            return write_http(&mut stream, reply.status, reply.content_type, &reply.body, false);
        }
    };
    if crate::lan_ws::is_ws_upgrade(&req) {
        // Held open for the life of the Client — do not count against the
        // short HTTP read timeout forever (lan_ws sets its own).
        let _ = stream.set_read_timeout(None);
        return crate::lan_ws::handle_upgrade(stream, &req, db_path, peer, guard);
    }
    let gzip = req.accepts_gzip();
    let reply = answer(db_path, &req, peer, guard);
    write_http(&mut stream, reply.status, reply.content_type, &reply.body, gzip)
}

/// One write arriving over the live WebSocket (same rules as HTTP POST).
pub fn answer_ws_write(
    db_path: &Path,
    device_token: &str,
    session: &str,
    path: &str,
    body: &str,
    request_id: &str,
) -> Reply {
    let mut headers = vec![
        (HEADER_DEVICE.to_string(), device_token.to_string()),
        (HEADER_SESSION.to_string(), session.to_string()),
        (HEADER_PROTOCOL.to_string(), LAN_PROTOCOL.to_string()),
    ];
    if !request_id.is_empty() {
        headers.push((HEADER_REQUEST.to_string(), request_id.to_string()));
    }
    let req = Request::new("POST", path, headers, body);
    answer(db_path, &req, "ws", &Guard::default())
}

/// Answer one request. Every outcome is a JSON reply — a failure is never a
/// dropped connection the phone has to guess about. "Not now" (the books
/// busy, the disk full) is a 503 the device keeps its write for and sends
/// again; anything else is the Server's answer for good. A bug that panics
/// is a 500 — said once, never a request that hangs up on every retry and
/// holds up the device's whole queue behind it.
pub fn answer(db_path: &Path, req: &Request, peer: &str, guard: &Guard) -> Reply {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| answer_inner(db_path, req, peer, guard))) {
        Ok(Ok(reply)) => reply,
        Ok(Err(e)) if is_transient(&e) => Reply::refuse(503, &e, "retry"),
        Ok(Err(e)) => Reply::refuse(400, &e, ""),
        Err(_) => {
            diag::error(Cat::Lan, "lan_request_panic", req.route());
            Reply::refuse(
                500,
                "The shop's server could not do that (an error in the app) — tell the owner",
                "",
            )
        }
    }
}

/// Errors that mean "not now" rather than "no": the books were busy past
/// the wait, or the disk would not take the write. Nothing was done; the
/// same request may well go through in a moment.
fn is_transient(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    [
        "database is locked",
        "database table is locked",
        "disk i/o error",
        "database or disk is full",
        "unable to open database file",
    ]
    .iter()
    .any(|m| e.contains(m))
}

/// The device's protocol, from its request (none = this build's: devices
/// from before the header spoke protocol 1).
pub fn protocol_refusal_public(req: &Request) -> Option<Reply> {
    protocol_refusal(req)
}

fn protocol_refusal(req: &Request) -> Option<Reply> {
    let theirs = req.header(HEADER_PROTOCOL).map_or(Some(LAN_PROTOCOL), |v| v.trim().parse::<u32>().ok())?;
    if theirs == LAN_PROTOCOL {
        return None;
    }
    let message = if theirs < LAN_PROTOCOL {
        "This device runs an older Khaynjo than the shop's server — update the app on this device"
    } else {
        "The shop's server runs an older Khaynjo than this device — update the app on the server"
    };
    Some(Reply::refuse(426, message, "update_app"))
}

/// Paper a device's write leaves for after it is in the books: KOTs for the
/// kitchen, or a bill. Printed only once the write has landed, so the
/// kitchen never cooks from a ticket the books do not have.
#[derive(Default)]
struct AfterWrite {
    kots: Vec<String>,
    bill: Option<String>,
}

impl AfterWrite {
    /// Print, and say what did not print — the device that asked is told
    /// (`print_problem` on its reply), not only this screen.
    fn print(self, store: &Store) -> Vec<String> {
        let mut problems = Vec::new();
        if !self.kots.is_empty() {
            // The counter prints the kitchen's paper the moment a waiter's
            // order lands — nobody carries anything to the kitchen.
            if let Some(problem) = print_sent_kots(store, &self.kots) {
                problems.push(problem);
            }
        }
        if let Some(text) = &self.bill {
            // Never put CancelBatch status codes (`batch_ok:` …) on paper —
            // those are UI protocol, not a guest bill.
            if text.starts_with("batch_ok:") || text.starts_with("batch_noprint:") {
                return problems;
            }
            // A bill printed for a waiter prints at the counter, where the
            // printer is; the text also goes back to the device.
            let copies = store
                .bill_slip_format()
                .map(|f| f.copies.clamp(1, 3))
                .unwrap_or(1);
            match crate::print_share::print_route_copies(
                crate::print_share::PrintKind::Bill,
                crate::print_share::RouteKey::Bill,
                text,
                store.db_path().parent(),
                copies,
            ) {
                Ok(share) if share.opened => {}
                Ok(_) => {
                    let problem = NO_BILL_PRINTER.to_string();
                    // The counter hears it too: nobody else was told.
                    crate::print_share::report_problem(problem.clone());
                    problems.push(problem);
                }
                Err(e) => problems.push(format!("Bill paper not sent ({e})")),
            }
        }
        problems
    }
}

/// Where a bill finds its printer (docs/PRINTER.md → Bill tab).
pub const NO_BILL_PRINTER: &str =
    "Bill not printed — no bill printer. Settings → Bill & KOT format → Bill → Printers for the bill";

/// How long a device's write waits, after the books committed, for the
/// printer to confirm the paper. A working printer answers in well under a
/// second; a dead one takes ~8 s to give up, so past this the device hears
/// "still printing" (a warning) instead of holding the waiter's next KOT
/// behind it. The device's own wait is 15 s.
/// After the books commit: long enough for a healthy LAN printer to answer,
/// short enough that a waiter is not stuck ~20s on Print bill / Send KOT.
const PAPER_WAIT: Duration = Duration::from_secs(2);

/// Add what did not print to a device's reply, so the waiter's screen says
/// "not printed" instead of "reached the kitchen".
fn with_print_problem(reply: Reply, problems: &[String]) -> Reply {
    if problems.is_empty() || !(200..300).contains(&reply.status) {
        return reply;
    }
    let Ok(serde_json::Value::Object(mut body)) = serde_json::from_str::<serde_json::Value>(&reply.body) else {
        return reply;
    };
    body.insert("print_problem".into(), serde_json::Value::String(problems.join("; ")));
    Reply { body: serde_json::Value::Object(body).to_string(), ..reply }
}

fn answer_inner(db_path: &Path, req: &Request, peer: &str, guard: &Guard) -> Result<Reply, String> {
    let route = req.route();
    let store = Store::open_path(db_path)?;
    // Public LAN HTML / guest pages — no pairing (restaurant Wi‑Fi only).
    if let Some(reply) = public_lan_page(&store, req)? {
        return Ok(reply);
    }
    match route {
        "/health" => return Ok(Reply::done()),
        "/hello" => {
            return Ok(Reply::json(serde_json::json!({
                "app": DISCOVERY_APP,
                "venue": store.listing_name().unwrap_or_default(),
                "server_id": store.lan_server_id().unwrap_or_default(),
                "protocol": LAN_PROTOCOL,
            })));
        }
        _ => {}
    }
    if let Some(refusal) = protocol_refusal(req) {
        return Ok(refusal);
    }
    if route == "/pair" {
        return pair(&store, req, peer, guard);
    }
    let Some(device) = store.lan_device_for_token(req.header(HEADER_DEVICE).unwrap_or_default())? else {
        return Ok(Reply::refuse(
            401,
            "This device is not paired with the shop any more — pair it again",
            "pair_again",
        ));
    };
    match route {
        "/sync" | "/today" => return sync_reply(&store, req.header(HEADER_IF_NONE_MATCH)),
        "/item-image" => return item_image_reply(&store, req.query("key").unwrap_or_default()),
        "/wait" => {
            // Held open until the books change: let go of the books first.
            drop(store);
            let secs = req.query("secs").and_then(|s| s.parse().ok()).unwrap_or(WAIT_MAX_SECS);
            return wait_for_change(db_path, req.query("rev").unwrap_or_default(), secs);
        }
        "/login" => return login(&store, req, &device.id, guard),
        _ => {}
    }
    let Some(actor) = store.lan_session_staff(&device.id, req.header(HEADER_SESSION).unwrap_or_default())? else {
        return Ok(Reply::refuse(401, "Sign in again on this device", "sign_in_again"));
    };
    if req.method != "POST" {
        return Ok(Reply::refuse(404, "not found", ""));
    }
    let request_id = req.header(HEADER_REQUEST);
    // Paper queued while answering — reprints inside the write, KOTs and
    // bills after it — is waited for once the books have committed.
    let paper = crate::print_share::ConfirmPaper::start();
    let mut after = AfterWrite::default();
    let reply = {
        // One device write is one unit of work, its reply record included:
        // a retry after a lost reply — or after a crash between the two —
        // is answered from the record, never done twice; and two devices
        // writing to one table take turns instead of interleaving.
        let request = store.begin()?;
        if let Some(id) = request_id
            && let Some((status, body)) = store.lan_reply(id, &device.id)?
        {
            return Ok(Reply {
                status,
                body,
                content_type: "application/json",
            });
        }
        let attempt = store.begin()?;
        let reply = match write(&store, route, &req.body, &actor, &mut after) {
            Ok(reply) => {
                attempt.commit().map_err(|e| e.to_string())?;
                reply
            }
            // Not done, and not refused: no record, the device asks again.
            Err(e) if is_transient(&e) => return Err(e),
            Err(e) => {
                // Whatever the refused write did before it stopped is undone.
                drop(attempt);
                after = AfterWrite::default();
                Reply::refuse(400, &e, "")
            }
        };
        if let Some(id) = request_id
            && reply.status != 404
        {
            // A refusal is an answer too: a retry gets the same words.
            store.save_lan_reply(id, &device.id, reply.status, &reply.body)?;
        }
        request.commit().map_err(|e| e.to_string())?;
        reply
    };
    let mut problems = after.print(&store);
    // Wake `/wait`ers now — paired tablets must see the new cart / KOT /
    // bill without waiting for the books watcher's next poll. The books are
    // in; only the paper is still on its way.
    if (200..300).contains(&reply.status) {
        publish_books(&store);
    }
    // The request's SQLite write lock is long gone: waiting here holds up
    // no other device.
    for problem in paper.finish(PAPER_WAIT) {
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    let reply = with_print_problem(reply, &problems);
    if !problems.is_empty()
        && let Some(id) = request_id
        && (200..300).contains(&reply.status)
    {
        // A retry after a lost reply hears about the paper too.
        let _ = store.add_paper_to_lan_reply(id, &device.id, reply.status, &reply.body);
    }
    Ok(reply)
}

/// Pairing codes are six digits (leading zeros count). Strip junk and pad so
/// "012345" on the shop and "12345" typed on a phone still match.
pub fn normalize_pair_code(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
    if digits.is_empty() {
        return digits;
    }
    format!("{digits:0>6}")
}

fn pair(store: &Store, req: &Request, peer: &str, guard: &Guard) -> Result<Reply, String> {
    let key = format!("pair:{peer}");
    if let Some(left) = guard.blocked(&key).or_else(|| guard.blocked("pair:*")) {
        return Ok(Reply::refuse(
            429,
            &format!("Too many wrong pairing codes — wait {left}s, then try again"),
            "wait",
        ));
    }
    let asked: PairRequest = serde_json::from_str(&req.body).map_err(|e| format!("pair json: {e}"))?;
    let asked_code = normalize_pair_code(&asked.code);
    let have_code = normalize_pair_code(&store.pairing_code()?);
    if asked_code.is_empty() || asked_code != have_code {
        guard.failed(&key, GUARD_TRIES);
        guard.failed("pair:*", GUARD_TRIES_ALL);
        return Ok(Reply::refuse(403, "Wrong pairing code — check it on the shop device", ""));
    }
    guard.passed(&key);
    let (_, token) = store.pair_lan_device(&asked.device_name, &asked.device_id)?;
    Reply::of(&PairOk {
        ok: true,
        venue_title: store.venue_title().unwrap_or_default(),
        port: DEFAULT_PORT,
        device_token: token,
        server_id: store.lan_server_id()?,
    })
}

fn login(store: &Store, req: &Request, device_id: &str, guard: &Guard) -> Result<Reply, String> {
    let asked: LoginRequest = serde_json::from_str(&req.body).map_err(|e| format!("login json: {e}"))?;
    let key = format!("login:{device_id}:{}", asked.staff_id.as_deref().unwrap_or("owner"));
    if let Some(left) = guard.blocked(&key) {
        return Ok(Reply::refuse(429, &format!("Too many wrong PINs — wait {left}s, then try again"), "wait"));
    }
    let Some(staff) = store.authenticate_lan_pin(asked.staff_id.as_deref(), &asked.pin)? else {
        guard.failed(&key, GUARD_TRIES);
        return Ok(Reply::refuse(403, "Wrong PIN", "wrong_pin"));
    };
    guard.passed(&key);
    let session = store.open_lan_session(device_id, &staff.id)?;
    store.audit(&staff, "lan.sign_in", device_id)?;
    Reply::of(&LoginOk {
        session,
        staff: staff.for_devices(),
    })
}

/// The person who stands behind a void/refund from a phone: the signed-in
/// person when they may, else the manager whose PIN was typed (checked
/// here, never on the phone). Returns the actor and the reason to record.
fn approve_on_server(
    store: &Store,
    actor: &StaffMember,
    pin: &str,
    reason: &str,
) -> Result<(StaffMember, String), String> {
    if actor.role.can_void_refund() {
        return Ok((actor.clone(), reason.trim().to_string()));
    }
    let approver = store.verify_approval_pin(pin)?;
    let note = format!("{} · approved by {} for {}", reason.trim(), approver.name, actor.name);
    Ok((approver, note))
}

/// Credit collect on LAN: existing party only — never create from a name.
fn resolve_existing_settle_customer(
    store: &Store,
    req: &RemoteSettleRequest,
) -> Result<String, String> {
    if let Some(id) = req
        .customer_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return store
            .get_customer(id)?
            .filter(|c| c.active)
            .map(|c| c.id)
            .ok_or_else(|| "Customer not found — pick an existing party".to_string());
    }
    if let Some(name) = req
        .customer_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return store
            .find_customer_by_name(name)?
            .map(|c| c.id)
            .ok_or_else(|| "Customer not found — pick an existing party".to_string());
    }
    Err("Customer required".into())
}

/// A signed-in phone's write, done as `actor`. Paper to print once it has
/// landed goes in `after`.
fn write(store: &Store, route: &str, body: &str, actor: &StaffMember, after: &mut AfterWrite) -> Result<Reply, String> {
    match route {
        "/sale" => {
            let req: RemoteSaleRequest = serde_json::from_str(body).map_err(|e| format!("sale json: {e}"))?;
            Reply::of(&remote_sale(store, &req, actor)?)
        }
        "/settle" => {
            let req: RemoteSettleRequest = serde_json::from_str(body).map_err(|e| format!("settle json: {e}"))?;
            let pay = PayMethod::parse(&req.pay).ok_or_else(|| "bad pay method".to_string())?;
            let customer_id = resolve_existing_settle_customer(store, &req)?;
            store.settle_credit(&customer_id, req.amount_paise, pay, actor, &req.detail)?;
            Ok(Reply::done())
        }
        "/undo" => {
            let req: RemoteUndoRequest = serde_json::from_str(body).map_err(|e| format!("undo json: {e}"))?;
            store.quick_undo_sale(&req.sale_id, actor)?;
            Ok(Reply::done())
        }
        "/void" | "/refund" => {
            let req: RemoteSaleAction = serde_json::from_str(body).map_err(|e| format!("sale action json: {e}"))?;
            let (who, reason) = approve_on_server(store, actor, &req.approval_pin, &req.reason)?;
            if route == "/void" {
                store.void_sale(&req.sale_id, &reason, &who)?;
            } else {
                store.refund_sale(&req.sale_id, &reason, &who)?;
            }
            Ok(Reply::done())
        }
        "/kot_advance" => {
            let req: RemoteKotAdvance = serde_json::from_str(body).map_err(|e| format!("kot json: {e}"))?;
            let from = Some(req.from.trim())
                .filter(|f| !f.is_empty())
                .map(crate::domain::KotStatus::parse);
            if store.advance_kot_from(&req.kot_id, from, actor)? {
                Ok(Reply::done())
            } else {
                // A second tap while the first was on the Wi‑Fi: say so,
                // never move the ticket twice.
                Ok(Reply::json(serde_json::json!({
                    "ok": true,
                    "message": "Ticket had already moved on — the kitchen list is up to date",
                })))
            }
        }
        "/kot_recall" => {
            let req: RemoteKotAdvance = serde_json::from_str(body).map_err(|e| format!("kot recall json: {e}"))?;
            store.recall_kot(&req.kot_id, actor)?;
            Ok(Reply::done())
        }
        "/upi_display" => {
            // Second-device LAN: amount + VPA + URI (guest chrome deferred).
            #[derive(Deserialize)]
            struct UpiReq {
                #[serde(default)]
                amount_paise: i64,
            }
            let req: UpiReq = serde_json::from_str(if body.trim().is_empty() { "{}" } else { body })
                .map_err(|e| format!("upi json: {e}"))?;
            let vpa = store.upi_vpa()?;
            let payee = store.upi_payee()?;
            let uri = crate::upi_qr::upi_pay_uri(&vpa, &payee, req.amount_paise)?;
            Ok(Reply::json(serde_json::json!({
                "amount_paise": req.amount_paise,
                "vpa": vpa,
                "payee": payee,
                "upi_uri": uri,
            })))
        }
        "/amend" => {
            let req: RemoteAmendRequest = serde_json::from_str(body).map_err(|e| format!("amend json: {e}"))?;
            let pay = PayMethod::parse(&req.pay).ok_or_else(|| "bad pay method".to_string())?;
            Reply::of(&store.amend_sale(&req.sale_id, &req.draft, pay, &req.reason, actor)?)
        }
        "/table_billing" => {
            let req: RemoteTableBillingRequest =
                serde_json::from_str(body).map_err(|e| format!("table billing json: {e}"))?;
            let table_id = resolve_table_id(store, req.table_name.as_deref(), req.table_id.as_deref())?
                .ok_or_else(|| "table not found".to_string())?;
            store.request_billing(&table_id, actor)?;
            Ok(Reply::done())
        }
        "/kot" => {
            let req: RemoteKotRequest = serde_json::from_str(body).map_err(|e| format!("kot json: {e}"))?;
            let table_id = resolve_table_id(store, req.table_name.as_deref(), req.table_id.as_deref())?;
            let kot_ids = store.send_kot(&req.draft, table_id.as_deref(), actor)?;
            after.kots = kot_ids.clone();
            Ok(Reply::json(serde_json::json!({ "ok": true, "kot_ids": kot_ids })))
        }
        "/kot_reprint" => {
            // Paper only — Client asks; Server prints on kitchen printers.
            // Person Reprint right (not DeviceRole) gates this.
            let req: RemoteKotReprintRequest =
                serde_json::from_str(body).map_err(|e| format!("kot reprint json: {e}"))?;
            let (dishes, slips, kitchens, errors) = reprint_selected_kots(store, actor, &req)?;
            Ok(Reply::json(serde_json::json!({
                "ok": true,
                "dishes": dishes,
                "slips": slips,
                "kitchens": kitchens,
                "errors": errors,
            })))
        }
        "/kot_cancelled_print" => {
            #[derive(serde::Deserialize)]
            struct Req {
                order_id: String,
            }
            let req: Req =
                serde_json::from_str(body).map_err(|e| format!("kot cancelled json: {e}"))?;
            let (dishes, slips, kitchens, errors) =
                print_cancelled_kots(store, actor, &req.order_id)?;
            Ok(Reply::json(serde_json::json!({
                "ok": true,
                "dishes": dishes,
                "slips": slips,
                "kitchens": kitchens,
                "errors": errors,
            })))
        }
        "/running" => {
            let req: RemoteRunningRequest = serde_json::from_str(body).map_err(|e| format!("running json: {e}"))?;
            let pin = Some(req.approval_pin.as_str()).filter(|p| !p.trim().is_empty());
            let done = apply_running_action(store, actor, pin, &req.request)?;
            // Guest bill paper only for PrintBill. CancelBatch puts
            // `batch_ok:` / `batch_noprint:` in `done.text` for the UI status
            // line — that must never hit the bill (standard) printer.
            if matches!(
                req.request,
                RunningAction::PrintBill { .. } | RunningAction::PrintCounterBill { .. }
            ) {
                after.bill = done.text.clone();
            }
            after.kots = done.kots;
            Ok(Reply::json(serde_json::json!({ "ok": true, "text": done.text })))
        }
        "/staff_pin" => {
            let req: RemoteOwnPinRequest =
                serde_json::from_str(body).map_err(|e| format!("staff_pin json: {e}"))?;
            store.set_staff_pin(&actor.id, &req.pin, actor)?;
            Ok(Reply::done())
        }
        "/staff_password" => {
            let req: RemoteOwnPasswordRequest =
                serde_json::from_str(body).map_err(|e| format!("staff_password json: {e}"))?;
            store.set_own_password(&req.password, actor)?;
            Ok(Reply::done())
        }
        "/books" => {
            let op: crate::books_op::BooksOp =
                serde_json::from_str(body).map_err(|e| format!("books json: {e}"))?;
            let message = store.apply_books_op(op, actor)?;
            Ok(Reply::json(serde_json::json!({ "ok": true, "message": message })))
        }
        "/counter_draft" => {
            let req: RemoteParkCounterDraftRequest =
                serde_json::from_str(body).map_err(|e| format!("counter_draft json: {e}"))?;
            let draft = store.park_counter_draft_from_snapshot(
                req.id.as_deref(),
                req.snapshot,
                actor,
            )?;
            Ok(Reply::json(
                serde_json::to_value(&draft).map_err(|e| e.to_string())?,
            ))
        }
        "/counter_draft_close" => {
            let req: RemoteCounterDraftCloseRequest = serde_json::from_str(body)
                .map_err(|e| format!("counter_draft_close json: {e}"))?;
            store.close_counter_draft_as_sale(&req.draft_id, &req.sale_id)?;
            Ok(Reply::done())
        }
        "/counter_draft_discard" => {
            let req: RemoteCounterDraftDiscardRequest = serde_json::from_str(body)
                .map_err(|e| format!("counter_draft_discard json: {e}"))?;
            store.discard_counter_draft(&req.id, actor)?;
            Ok(Reply::done())
        }
        _ => Ok(Reply::refuse(404, "not found", "")),
    }
}

fn remote_sale(store: &Store, req: &RemoteSaleRequest, actor: &StaffMember) -> Result<Sale, String> {
    let pay = PayMethod::parse(&req.pay).ok_or_else(|| "bad pay method".to_string())?;
    let table_id = resolve_table_id(store, req.table_name.as_deref(), req.table_id.as_deref())?;
    // The customer the till picked or typed, on any bill (a name and/or a
    // phone); credit and redeem refuse without one.
    let typed_name = req.customer_name.as_deref().map(str::trim).unwrap_or("");
    let typed_phone = req.customer_phone.trim();
    // Never a supplier-only party (an extra till of 1.0.12 could send one).
    let bill_party = |c: crate::domain::Customer| -> Result<Option<String>, String> {
        if c.can_be_customer() {
            Ok(Some(c.id))
        } else {
            Err(crate::domain::supplier_not_on_bill(&c.name))
        }
    };
    let customer_for = |store: &Store, needed: bool, what: &str| -> Result<Option<String>, String> {
        if let Some(id) = req.customer_id.clone().filter(|s| !s.trim().is_empty()) {
            return match store.get_customer(&id)? {
                Some(c) => bill_party(c),
                None => Ok(Some(id)),
            };
        }
        if !typed_name.is_empty() || !typed_phone.is_empty() {
            return bill_party(store.till_customer(typed_name, typed_phone)?);
        }
        if needed {
            Err(format!("{what} needs a customer"))
        } else {
            Ok(None)
        }
    };
    let redeem = crate::store::SaleRedeem {
        loyalty_points: req.redeem_loyalty_points,
        wallet_paise: req.redeem_wallet_paise,
        voucher_code: req.redeem_voucher_code.clone(),
        voucher_paise: req.redeem_voucher_paise,
    };
    let needs_redeem = !redeem.is_empty();
    let sale = if req.payments.is_empty() {
        let customer_id = customer_for(
            store,
            pay.is_credit() || needs_redeem,
            if needs_redeem {
                "Loyalty / wallet / voucher"
            } else {
                "Credit sale"
            },
        )?;
        store.finalize_sale_redeem(
            &req.draft,
            pay,
            table_id.as_deref(),
            customer_id.as_deref(),
            actor,
            &redeem,
        )?
    } else {
        // Mixed Cash/UPI/Card/Credit (and legacy split) — amounts in `payments`.
        if !pay.is_split() && req.payments.len() > 1 {
            return Err("Multi-tender sale must use pay method split".into());
        }
        let mut parts = Vec::with_capacity(req.payments.len());
        for tender in &req.payments {
            let method = PayMethod::parse(&tender.pay).ok_or_else(|| format!("bad pay method {}", tender.pay))?;
            parts.push((method, tender.amount_paise));
        }
        let needs_credit = parts.iter().any(|(m, _)| m.is_credit());
        let customer_id = customer_for(
            store,
            needs_credit || needs_redeem,
            if needs_redeem && !needs_credit {
                "Loyalty / wallet / voucher"
            } else {
                "Credit part"
            },
        )?;
        store.finalize_sale_tenders_redeem(
            &req.draft,
            &parts,
            table_id.as_deref(),
            customer_id.as_deref(),
            actor,
            &redeem,
        )?
    };
    if req.tendered_paise > 0 || req.tip_paise > 0 {
        let cash: i64 = if req.payments.is_empty() {
            if req.pay == "cash" { sale.total_paise } else { 0 }
        } else {
            req.payments.iter().filter(|t| t.pay == "cash").map(|t| t.amount_paise).sum()
        };
        let change = (req.tendered_paise - cash - req.tip_paise).max(0);
        store.record_settlement(&sale.id, req.tendered_paise, change, req.tip_paise, "cash", actor)?;
    }
    if let Some(did) = req.counter_draft_id.as_deref().filter(|s| !s.is_empty()) {
        let _ = store.close_counter_draft_as_sale(did, &sale.id);
    }
    // The bill is saved: a WhatsApp hitch must not fail it (the till would
    // send the sale again).
    if req.whatsapp_bill
        && let Some(party) = sale.customer_id.as_deref()
    {
        let _ = store.whatsapp_bill_after_sale(&sale.id, party);
    }
    if req.sms_bill {
        let _ = store.sms_bill_after_sale(&sale.id);
    }
    Ok(sale)
}

/// Client table UUIDs come from an older snapshot, so match the Server's own
/// table by name first and only fall back to the id the terminal sent.
fn resolve_table_id(
    store: &Store,
    table_name: Option<&str>,
    table_id: Option<&str>,
) -> Result<Option<String>, String> {
    let tables = store.list_tables()?;
    if let Some(name) = table_name.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(t) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(name)) {
            return Ok(Some(t.id.clone()));
        }
        if let Some(t) = tables.iter().find(|t| t.id == name) {
            return Ok(Some(t.id.clone()));
        }
        return Ok(None);
    }
    Ok(table_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|id| tables.iter().find(|t| t.id == id).map(|t| t.id.clone())))
}

pub fn write_http_public(
    stream: &mut impl Write,
    status: u16,
    content_type: &str,
    body: &str,
    gzip: bool,
) -> Result<(), String> {
    // TcpStream-specific path below; buffer via a temporary Vec for other Writers.
    let mut tmp = Vec::new();
    write_http_to(&mut tmp, status, content_type, body, gzip)?;
    stream.write_all(&tmp).map_err(|e| e.to_string())?;
    Ok(())
}

fn write_http(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
    gzip: bool,
) -> Result<(), String> {
    write_http_to(stream, status, content_type, body, gzip)
}

fn write_http_to(
    stream: &mut impl Write,
    status: u16,
    content_type: &str,
    body: &str,
    gzip: bool,
) -> Result<(), String> {
    let reason = match status {
        200 => "OK",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        426 => "Upgrade Required",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Error",
    };
    let (body, encoding) = if gzip && body.len() >= GZIP_FROM_BYTES {
        (gzipped(body.as_bytes())?, "Content-Encoding: gzip\r\n")
    } else {
        (body.as_bytes().to_vec(), "")
    };
    // Every reply carries the Server's clock, so a device can tell its own
    // is wrong, and the protocol it speaks.
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\n{encoding}{HEADER_TIME}: {}\r\n{HEADER_PROTOCOL}: {LAN_PROTOCOL}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        chrono::Utc::now().timestamp(),
        body.len()
    );
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(&body).map_err(|e| e.to_string())?;
    Ok(())
}

/// Guest / secondary-screen pages on the Server LAN (no device token).
fn public_lan_page(store: &Store, req: &Request) -> Result<Option<Reply>, String> {
    let route = req.route();
    let path = req.path.split('?').next().unwrap_or(route);
    match (req.method.as_str(), path) {
        ("GET", "/display") => {
            let table = req.query("table").unwrap_or_default();
            let tid = if table.is_empty() {
                None
            } else {
                resolve_table_id(store, Some(table), None)?
            };
            Ok(Some(Reply::html(store.display_order_html(tid.as_deref())?)))
        }
        ("GET", "/tokens") => Ok(Some(Reply::html(store.tokens_ready_html()?))),
        ("GET", "/expo") => Ok(Some(Reply::html(store.expo_ready_html()?))),
        ("GET", "/kiosk") => Ok(Some(Reply::html(store.kiosk_html()?))),
        ("GET", "/feedback") => Ok(Some(Reply::html(
            r#"<!doctype html><html><head><meta charset="utf-8"/><meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>Feedback</title><style>body{font-family:sans-serif;padding:1.5rem}button{margin:.25rem;padding:.75rem 1rem;font-size:1.2rem}</style></head>
<body><h1>How was your meal?</h1>
<form method="POST" action="/feedback"><input type="hidden" name="score" id="score" value="5"/>
<p><button type="button" onclick="document.getElementById('score').value=5">★★★★★</button>
<button type="button" onclick="document.getElementById('score').value=4">★★★★</button>
<button type="button" onclick="document.getElementById('score').value=3">★★★</button>
<button type="button" onclick="document.getElementById('score').value=2">★★</button>
<button type="button" onclick="document.getElementById('score').value=1">★</button></p>
<p><input name="note" placeholder="Optional note" style="width:100%;padding:.5rem"/></p>
<p><input name="table" placeholder="Table" style="width:100%;padding:.5rem"/></p>
<button type="submit">Send</button></form></body></html>"#
                .into(),
        ))),
        ("POST", "/feedback") => {
            let score = form_or_json_i64(&req.body, "score").unwrap_or(5);
            let note = form_or_json_str(&req.body, "note");
            let table = form_or_json_str(&req.body, "table");
            store.add_feedback(score, &note, &table)?;
            Ok(Some(Reply::html(
                "<!doctype html><html><body><h1>Thank you</h1></body></html>".into(),
            )))
        }
        ("POST", "/kiosk_order") => {
            #[derive(Deserialize)]
            struct Item {
                product_id: String,
            }
            #[derive(Deserialize)]
            struct Body {
                #[serde(default)]
                items: Vec<Item>,
            }
            let body: Body = serde_json::from_str(if req.body.trim().is_empty() {
                "{}"
            } else {
                &req.body
            })
            .unwrap_or(Body { items: Vec::new() });
            // Counter takeaway: seat on first Parcel / Takeaway table if any.
            let tables = store.list_tables()?;
            let tid = tables
                .iter()
                .find(|t| {
                    t.area.to_lowercase().contains("parcel")
                        || t.name.to_lowercase().contains("take")
                })
                .or_else(|| tables.first())
                .map(|t| t.id.clone());
            if let Some(tid) = tid {
                let ids: Vec<String> = body.items.into_iter().map(|i| i.product_id).collect();
                store.public_add_to_table(&tid, &ids)?;
                Ok(Some(Reply::json(serde_json::json!({
                    "ok": true,
                    "table_id": tid,
                    "note": "LAN kiosk — sent to counter order"
                }))))
            } else {
                Ok(Some(Reply::refuse(400, "No table for kiosk orders", "")))
            }
        }
        _ if path.starts_with("/t/") => {
            let rest = &path["/t/".len()..];
            if req.method == "GET" {
                let name = urlencoding_decode(rest);
                let tid = resolve_table_id(store, Some(&name), Some(&name))?
                    .ok_or_else(|| "Table not found".to_string())?;
                return Ok(Some(Reply::html(store.table_order_html(&tid)?)));
            }
            if req.method == "POST" && rest.contains("/add") {
                let table_part = rest.split("/add").next().unwrap_or("");
                let name = urlencoding_decode(table_part.trim_end_matches('/'));
                let tid = resolve_table_id(store, Some(&name), Some(&name))?
                    .ok_or_else(|| "Table not found".to_string())?;
                #[derive(Deserialize)]
                struct Item {
                    product_id: String,
                }
                #[derive(Deserialize)]
                struct Body {
                    #[serde(default)]
                    items: Vec<Item>,
                }
                let body: Body =
                    serde_json::from_str(if req.body.trim().is_empty() { "{}" } else { &req.body })
                        .unwrap_or(Body { items: Vec::new() });
                let ids: Vec<_> = body.items.into_iter().map(|i| i.product_id).collect();
                store.public_add_to_table(&tid, &ids)?;
                return Ok(Some(Reply::json(serde_json::json!({ "ok": true }))));
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn form_or_json_str(body: &str, key: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            return s.to_string();
        }
    body.split('&')
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| urlencoding_decode(v))
        .unwrap_or_default()
}

fn form_or_json_i64(body: &str, key: &str) -> Option<i64> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body)
        && let Some(n) = v.get(key).and_then(|x| x.as_i64()) {
            return Some(n);
        }
    form_or_json_str(body, key).parse().ok()
}

/// `%E0%AA%A1+1` → "ડ 1": bytes first, then UTF-8 — a guest's note or a
/// table named in Gujarati arrives whole, and a stray `%` never cuts a
/// character in two (that panicked the request).
fn urlencoding_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => match (hex(b[i + 1]), hex(b[i + 2])) {
                (Some(hi), Some(lo)) => {
                    out.push(hi << 4 | lo);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn gzipped(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::with_capacity(bytes.len() / 6), flate2::Compression::fast());
    encoder.write_all(bytes).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())
}

/// `192.168.1.10`, `192.168.1.10:7847` or a full URL → the URL requests go to.
pub fn base_url(host: &str) -> String {
    let host = host.trim().trim_end_matches('/');
    if host.starts_with("http://") || host.starts_with("https://") {
        host.to_string()
    } else if host.contains(':') {
        format!("http://{host}")
    } else {
        format!("http://{host}:{DEFAULT_PORT}")
    }
}

/// How a phone reaches its Server: the address, this phone's pairing token,
/// and the session of whoever is signed in (empty before sign-in).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub base: String,
    pub device: String,
    pub session: String,
    /// The Server's id, from pairing (empty from an older Server).
    pub server_id: String,
}

/// Why a phone's call did not go through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanError {
    /// The Server could not be reached (Wi‑Fi down, the shop PC off or
    /// asleep). Nothing was refused; try again later.
    Offline(String),
    /// The Server answered no, in its own words. `code`: "pair_again",
    /// "sign_in_again", "wait", "wrong_pin" or empty.
    Refused { message: String, code: String },
}

impl LanError {
    pub fn is_offline(&self) -> bool {
        matches!(self, LanError::Offline(_))
    }

    pub fn code(&self) -> &str {
        match self {
            LanError::Offline(_) => "",
            LanError::Refused { code, .. } => code,
        }
    }
}

impl std::fmt::Display for LanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LanError::Offline(_) => write!(f, "Can't reach the shop's server — check the Wi‑Fi and that the shop device is on"),
            LanError::Refused { message, .. } => write!(f, "{message}"),
        }
    }
}

impl From<LanError> for String {
    fn from(e: LanError) -> Self {
        e.to_string()
    }
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout(timeout)
        .build()
}

fn lan_error(e: ureq::Error) -> LanError {
    match e {
        ureq::Error::Status(status, resp) => {
            let body: serde_json::Value = resp.into_json().unwrap_or_default();
            // "Not now" (the books busy, the disk full): nothing was done or
            // refused — keep the write and send it again, like a lost reply.
            if status == 503 || body.get("code").and_then(|v| v.as_str()) == Some("retry") {
                let said = body.get("error").and_then(|v| v.as_str()).unwrap_or("server busy");
                return LanError::Offline(format!("the shop's server said: {said}"));
            }
            LanError::Refused {
                message: body
                    .get("error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("The server refused that")
                    .to_string(),
                code: body.get("code").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            }
        }
        ureq::Error::Transport(t) => LanError::Offline(t.to_string()),
    }
}

/// The Server's clock on each reply (Unix seconds).
pub const HEADER_TIME: &str = "X-Kumkaj-Time";

/// A device clock this far off the Server's is said on its screen.
pub const CLOCK_WARN_SECS: i64 = 5 * 60;

static CLOCK_SKEW: crate::locks::Mutex<Option<i64>> = crate::locks::Mutex::new(None);

/// How far this device's clock is off the Server's (seconds; positive =
/// this device is ahead), from the last reply that said. `None` before.
pub fn clock_skew_secs() -> Option<i64> {
    *CLOCK_SKEW.lock().unwrap()
}

/// Device clock minus Server clock, from a reply's [`HEADER_TIME`].
pub fn skew_from(header: Option<&str>, device_now: i64) -> Option<i64> {
    header.and_then(|v| v.trim().parse::<i64>().ok()).map(|server| device_now - server)
}

fn note_server_time(resp: &ureq::Response) {
    if let Some(skew) = skew_from(resp.header(HEADER_TIME), chrono::Utc::now().timestamp()) {
        *CLOCK_SKEW.lock().unwrap() = Some(skew);
    }
}

/// A reply from a Server on another LAN protocol: said as "update the
/// app", never misread (a newer snapshot used to fail to parse and look
/// like no reply at all — "offline" for ever).
fn check_protocol(resp: &ureq::Response) -> Result<(), LanError> {
    let Some(theirs) = resp.header(HEADER_PROTOCOL).and_then(|v| v.trim().parse::<u32>().ok()) else {
        return Ok(());
    };
    if theirs == LAN_PROTOCOL {
        return Ok(());
    }
    let message = if theirs > LAN_PROTOCOL {
        "The shop's server runs a newer Khaynjo — update the app on this device"
    } else {
        "The shop's server runs an older Khaynjo — update the app on the server"
    };
    Err(LanError::Refused { message: message.into(), code: "update_app".into() })
}

fn reply_json<T: serde::de::DeserializeOwned>(resp: ureq::Response) -> Result<T, LanError> {
    note_server_time(&resp);
    check_protocol(&resp)?;
    // A cut-off reply is as good as no reply: the request id makes a retry safe.
    resp.into_json().map_err(|e| LanError::Offline(format!("reply: {e}")))
}

#[derive(Clone, Debug, Deserialize)]
struct HelloOk {
    #[serde(default)]
    app: String,
    #[serde(default)]
    venue: String,
    #[serde(default)]
    server_id: String,
}

fn client_hello(base: &str) -> Result<HelloOk, LanError> {
    let resp = agent(Duration::from_secs(5))
        .get(&format!("{base}/hello"))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .call()
        .map_err(lan_error)?;
    reply_json(resp)
}

static PAIR_ABANDON: AtomicBool = AtomicBool::new(false);

/// Pair now sets this so `/hello`, `/pair`, and `/sync` stop between calls.
/// A request already on the wire still finishes; the result is then dropped.
pub fn set_pair_abandoned(abandoned: bool) {
    PAIR_ABANDON.store(abandoned, Ordering::SeqCst);
}

fn pair_stop() -> Result<(), LanError> {
    if PAIR_ABANDON.load(Ordering::SeqCst) {
        Err(LanError::Refused {
            message: "Cancelled".into(),
            code: "cancelled".into(),
        })
    } else {
        Ok(())
    }
}

/// Pair with the code shown on the shop device. Returns the Server's
/// address, this phone's own token, and the first snapshot.
///
/// `expect_server_id` is the id from Find-server when the person tapped a
/// row — `/hello` must match it so a busy port belonging to another process
/// cannot accept the right code for the wrong shop.
pub fn client_pair(
    host: &str,
    code: &str,
    device_name: &str,
    device_id: &str,
    expect_server_id: Option<&str>,
) -> Result<(Link, SyncSnapshot), LanError> {
    let base = base_url(host);
    pair_stop()?;
    let hello = client_hello(&base)?;
    pair_stop()?;
    if !hello.app.is_empty() && hello.app != DISCOVERY_APP {
        return Err(LanError::Refused {
            message: "That address is not a Khaynjo shop server".into(),
            code: "wrong_shop".into(),
        });
    }
    if let Some(expect) = expect_server_id.map(str::trim).filter(|s| !s.is_empty())
        && hello.server_id != expect {
            let venue = hello.venue.trim();
            let message = if venue.is_empty() {
                "That address answered as a different shop than the one you picked — Find again and tap Use on the right row".to_string()
            } else {
                format!(
                    "That address answered as \"{venue}\", not the shop you picked — Find again and tap Use on the right row"
                )
            };
            return Err(LanError::Refused {
                message,
                code: "wrong_shop".into(),
            });
        }
    let code = normalize_pair_code(code);
    if code.is_empty() {
        return Err(LanError::Refused {
            message: "Type the pairing code shown on the shop device".into(),
            code: String::new(),
        });
    }
    pair_stop()?;
    let resp = agent(Duration::from_secs(8))
        .post(&format!("{base}/pair"))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .send_json(PairRequest {
            code,
            device_name: device_name.to_string(),
            device_id: device_id.trim().to_string(),
        })
        .map_err(lan_error)?;
    let pair: PairOk = reply_json(resp)?;
    let link = Link {
        base,
        device: pair.device_token,
        session: String::new(),
        server_id: pair.server_id,
    };
    pair_stop()?;
    let snap = client_sync(&link, "")?
        .ok_or_else(|| LanError::Offline("no books in the reply".into()))?;
    pair_stop()?;
    Ok((link, snap))
}

/// Sign in on the Server with a PIN typed on this phone.
pub fn client_login(link: &Link, staff_id: Option<&str>, pin: &str) -> Result<LoginOk, LanError> {
    let resp = agent(Duration::from_secs(8))
        .post(&format!("{}/login", link.base))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .set(HEADER_DEVICE, &link.device)
        .send_json(LoginRequest { staff_id: staff_id.map(str::to_string), pin: pin.to_string() })
        .map_err(lan_error)?;
    reply_json(resp)
}

/// One menu photo from the Server (hex JSON). Empty/`Err` when missing.
pub fn client_fetch_item_image(link: &Link, key: &str) -> Result<Vec<u8>, LanError> {
    let url = format!(
        "{}/item-image?key={}",
        link.base,
        percent_encode(key.trim())
    );
    let resp = agent(Duration::from_secs(20))
        .get(&url)
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .set(HEADER_DEVICE, &link.device)
        .call()
        .map_err(lan_error)?;
    let value: serde_json::Value = reply_json(resp)?;
    if value.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        return Err(LanError::Refused {
            message: value
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("photo not on this shop")
                .to_string(),
            code: value
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        });
    }
    let hex = value
        .get("hex")
        .and_then(|v| v.as_str())
        .ok_or_else(|| LanError::Refused {
            message: "photo reply had no bytes".into(),
            code: String::new(),
        })?;
    hex::decode(hex).map_err(|e| LanError::Refused {
        message: format!("photo reply corrupt: {e}"),
        code: String::new(),
    })
}

/// The Server's books — or `None` when they are still revision `have` (the
/// Server answers 304 and nothing is sent or rewritten). Empty `have`
/// always fetches them.
pub fn client_sync(link: &Link, have: &str) -> Result<Option<SyncSnapshot>, LanError> {
    let mut request = agent(Duration::from_secs(20))
        .get(&format!("{}/sync", link.base))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .set(HEADER_DEVICE, &link.device);
    if !have.is_empty() {
        request = request.set(HEADER_IF_NONE_MATCH, have);
    }
    let resp = request.call().map_err(lan_error)?;
    if resp.status() == 304 {
        note_server_time(&resp);
        check_protocol(&resp)?;
        return Ok(None);
    }
    reply_json(resp).map(Some)
}

/// Wait (up to `secs`) until the Server's books are no longer revision
/// `rev`; returns the revision they have then. The Server answers the
/// moment something changes — how a device updates without polling.
pub fn client_wait(link: &Link, rev: &str, secs: u64) -> Result<String, LanError> {
    let resp = agent(Duration::from_secs(secs + 10))
        .get(&format!("{}/wait?rev={rev}&secs={secs}", link.base))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .set(HEADER_DEVICE, &link.device)
        .call()
        .map_err(lan_error)?;
    let reply: serde_json::Value = reply_json(resp)?;
    Ok(reply["rev"].as_str().unwrap_or_default().to_string())
}

/// Send one write. `request_id` makes a retry safe: the Server answers a
/// repeat from its record instead of doing it again.
pub fn client_send(link: &Link, path: &str, body: &str, request_id: &str) -> Result<serde_json::Value, LanError> {
    // Menu template / CSV imports encode photos and can run for minutes.
    let wait = if path == "/books" { 15 * 60 } else { 15 };
    let resp = agent(Duration::from_secs(wait))
        .post(&format!("{}{path}", link.base))
        .set(HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())
        .set(HEADER_DEVICE, &link.device)
        .set(HEADER_SESSION, &link.session)
        .set(HEADER_REQUEST, request_id)
        .set("Content-Type", "application/json")
        .send_string(body)
        .map_err(lan_error)?;
    reply_json(resp)
}

/// Apply a sync snapshot into the local Client cache DB — as one
/// transaction. Row by row, the screen could read the menu or a khata
/// half-replaced (an empty menu for a moment), a failure midway left a
/// mix of old and new, and every row was its own disk sync (seconds on a
/// phone for a busy shop).
pub fn apply_snapshot(store: &Store, snap: &SyncSnapshot) -> Result<(), String> {
    // Switching shops: drop the previous Server's mark and LAN photo cache so
    // Lock/header never keep another restaurant's branding.
    store.prepare_client_for_server(&snap.server_id)?;
    store.in_transaction(|| {
        store.replace_catalog_from_sync(&snap.products)?;
        store.replace_menu_meta_from_sync(&snap.categories, &snap.stations)?;
        store.replace_customers_from_sync(&snap.customers)?;
        store.replace_credit_ledger_from_sync(&snap.ledger)?;
        store.replace_tables_from_sync(&snap.tables)?;
        store.replace_sales_cache_from_sync(&snap.recent_sales)?;
        store.replace_kots_from_sync(&snap.open_kots)?;
        store.replace_running_from_sync(&snap.running_orders)?;
        store.replace_counter_drafts_from_sync(&snap.counter_drafts)?;
        // Full replace — never leave another shop's people on Lock.
        store.replace_staff_cache_from_sync(&snap.staff)?;
        // Always write — empty title/org/logo means this shop has none (do not
        // keep the previous Server's identity on a re-pair).
        store.set_venue_title(&snap.venue_title)?;
        store.set_org_name_from_sync(&snap.org_name)?;
        let icon = snap.venue_icon_key.trim();
        store.set_venue_icon_key(if icon.is_empty() { None } else { Some(icon) })?;
        if !snap.fiscal.country_code.trim().is_empty() {
            store.replace_fiscal_from_sync(&snap.fiscal, &snap.tax_rates)?;
        }
        store.cache_server_day_totals(&snap.today, snap.outstanding_credit_paise)?;
        if let Some(em) = snap.standard_print_em {
            store.set_standard_print_em_from_sync(em)?;
        }
        // Always write — empty header/footer/UPI means this shop has none.
        store.set_bill_format_from_sync(
            &snap.bill_header,
            &snap.fssai_no,
            &snap.bill_footer,
            &snap.upi_vpa,
            &snap.upi_payee,
        )?;
        // The shop's settings, never this device's defaults (GST wording,
        // Tax invoice, pay chips, sidebar… — owner, 2026-11-14).
        if let Some(prefs) = &snap.shop_prefs {
            store.apply_shop_prefs_from_sync(prefs)?;
        }
        Ok(())
    })?;
    Ok(())
}

/// Pull the Server's shop mark into this Client's `brand_images/`. Call after
/// [`apply_snapshot`] while the pairing link is known.
pub fn client_pull_venue_icon(store: &Store, link: &Link, key: &str) -> Result<(), String> {
    let dir = store.brand_images_dir()?;
    let dest = dir.join("venue_icon.webp");
    let key = key.trim();
    if key.is_empty() {
        let _ = std::fs::remove_file(&dest);
        return Ok(());
    }
    match client_fetch_item_image(link, key) {
        Ok(bytes) if !bytes.is_empty() => {
            std::fs::write(&dest, bytes).map_err(|e| e.to_string())?;
            Ok(())
        }
        Ok(_) => Ok(()),
        Err(e) if e.is_offline() => Err(e.to_string()),
        Err(_) => {
            // Missing logo on the Server is fine — Client keeps the default mark.
            let _ = std::fs::remove_file(&dest);
            Ok(())
        }
    }
}

// ---- Finding the shop's server on the Wi‑Fi --------------------------------

/// Answer "where is the server?" broadcasts while the LAN is on.
fn run_discovery_responder(db_path: &Path) {
    let Ok(socket) = UdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], DISCOVERY_PORT))) else {
        return;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    let mut buf = [0u8; 256];
    while LAN_ENABLED.load(Ordering::SeqCst) {
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        if &buf[..n] != DISCOVERY_ASK.as_bytes() {
            continue;
        }
        let Ok(store) = Store::open_path(db_path) else {
            continue;
        };
        let reply = serde_json::json!({
            "app": DISCOVERY_APP,
            "venue": store.listing_name().unwrap_or_default(),
            "port": DEFAULT_PORT,
            "server_id": store.lan_server_id().unwrap_or_default(),
        });
        let _ = socket.send_to(reply.to_string().as_bytes(), from);
    }
}

/// This device's address on the local network (no packet is sent: a UDP
/// "connect" only picks the route). `None` when there is no network. The
/// Server shows it so a device can type it when nothing is found.
pub fn local_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("10.255.255.255:1").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

static DISCOVER_CANCEL: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Ask [`discover_servers`] to stop early (partial results still return).
pub fn cancel_discover_servers() {
    DISCOVER_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn discover_cancelled() -> bool {
    DISCOVER_CANCEL.load(std::sync::atomic::Ordering::SeqCst)
}

/// Find Khaynjo shop servers on this Wi‑Fi: first a broadcast that servers
/// answer, then — when a router drops broadcasts — a quick knock on every
/// address of this /24 for the server port. Takes a few seconds at most.
pub fn discover_servers(wait: Duration) -> Vec<FoundServer> {
    DISCOVER_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
    let mut found = discover_by_broadcast(wait);
    if found.is_empty() && !discover_cancelled() {
        found = discover_by_scan();
    }
    found.sort_by(|a, b| a.host.cmp(&b.host));
    found.dedup_by(|a, b| a.host == b.host);
    found
}

/// A discovery or `/hello` answer from a Khaynjo server at `host`.
fn found_from(reply: &serde_json::Value, host: String) -> Option<FoundServer> {
    if reply.get("app").and_then(|a| a.as_str()) != Some(DISCOVERY_APP) {
        return None;
    }
    let text = |key: &str| reply.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string();
    Some(FoundServer { host, venue: text("venue"), server_id: text("server_id") })
}

fn discover_by_broadcast(wait: Duration) -> Vec<FoundServer> {
    let mut out = Vec::new();
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return out;
    };
    let _ = socket.set_broadcast(true);
    let mut targets = vec![SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT))];
    if let Some(ip) = local_ipv4() {
        let o = ip.octets();
        targets.push(SocketAddr::from(([o[0], o[1], o[2], 255], DISCOVERY_PORT)));
    }
    for t in &targets {
        let _ = socket.send_to(DISCOVERY_ASK.as_bytes(), t);
    }
    let deadline = std::time::Instant::now() + wait;
    let mut buf = [0u8; 1024];
    while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
        if discover_cancelled() {
            break;
        }
        let _ = socket.set_read_timeout(Some(left.max(Duration::from_millis(10))));
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            break;
        };
        let Ok(reply) = serde_json::from_slice::<serde_json::Value>(&buf[..n]) else {
            continue;
        };
        let port = reply.get("port").and_then(|p| p.as_u64()).unwrap_or(DEFAULT_PORT as u64);
        out.extend(found_from(&reply, format!("{}:{port}", from.ip())));
    }
    out
}

fn discover_by_scan() -> Vec<FoundServer> {
    let Some(ip) = local_ipv4() else {
        return Vec::new();
    };
    let o = ip.octets();
    let addrs = (1..=254)
        .filter(|h| *h != o[3])
        .map(|h| SocketAddr::from(([o[0], o[1], o[2], h], DEFAULT_PORT)))
        .collect();
    scan_for_servers(addrs)
}

/// Knock on each address (16 at a time, 300 ms each) and ask the ones that
/// open for `/hello`. Routers that drop broadcasts still let this through.
fn scan_for_servers(addrs: Vec<SocketAddr>) -> Vec<FoundServer> {
    let found = Arc::new(crate::locks::Mutex::new(Vec::new()));
    let workers: Vec<_> = addrs
        .chunks(16)
        .map(|chunk| {
            let chunk = chunk.to_vec();
            let found = Arc::clone(&found);
            thread::spawn(move || {
                for addr in chunk {
                    if discover_cancelled() {
                        break;
                    }
                    if TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_err() {
                        continue;
                    }
                    let url = format!("http://{addr}/hello");
                    let Ok(resp) = ureq::get(&url).timeout(Duration::from_secs(2)).call() else {
                        continue;
                    };
                    let Ok(reply) = resp.into_json::<serde_json::Value>() else {
                        continue;
                    };
                    found.lock().unwrap().extend(found_from(&reply, addr.to_string()));
                }
            })
        })
        .collect();
    for w in workers {
        let _ = w.join();
    }
    
    found.lock().unwrap().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_image_keys_cannot_leave_the_photo_folders() {
        for ok in [
            "custom:venue_icon.webp",
            "custom:cat-6f1c2b9e-1a2b-4c3d-9e8f-0a1b2c3d4e5f.webp",
            "custom:old-photo.png",
            "shelf:south-indian/masala-dosa.webp",
        ] {
            assert!(image_key_is_safe(ok), "{ok}");
        }
        for bad in [
            "custom:../khaynjo.sqlite3",
            "custom:..\\khaynjo.sqlite3",
            "custom:sub/venue_icon.webp",
            "custom:/etc/passwd",
            "custom:.hidden.webp",
            "custom:khaynjo.sqlite3",
            "custom:",
            "shelf:../../khaynjo.sqlite3",
            "shelf:south-indian/../../x.webp",
            "shelf:/abs/x.webp",
            "other:x.webp",
        ] {
            assert!(!image_key_is_safe(bad), "{bad}");
        }
    }

    #[test]
    fn powershell_encoded_command_is_base64_of_utf16le() {
        assert_eq!(base64_utf16le("hi"), "aABpAA==");
        assert_eq!(base64_utf16le("a"), "YQA=");
        assert_eq!(base64_utf16le(""), "");
    }
    use crate::domain::{new_id, Cart, Money, Product, StaffRole};

    // ------------------------------------------------ the phone ↔ Server door

    fn http(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
        Request {
            method: method.into(),
            path: path.into(),
            headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            body: body.into(),
        }
    }

    fn body(reply: &Reply) -> serde_json::Value {
        serde_json::from_str(&reply.body).unwrap()
    }

    /// A Server with a waiter (2222), a manager (9999), a ₹200 Thali and D1.
    fn lan_shop() -> (PathBuf, Store, Guard) {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-lan-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store.add_staff("Wasim", StaffRole::Waiter, "Captain", "2222", &owner).unwrap();
        store.add_staff("Mona", StaffRole::Manager, "Manager", "9999", &owner).unwrap();
        store
            .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200)))
            .unwrap();
        store.add_table_in_area("D1", "Dine In").unwrap();
        (path, store, Guard::default())
    }

    fn staff_id(store: &Store, name: &str) -> String {
        store.list_staff().unwrap().into_iter().find(|s| s.name == name).unwrap().id
    }

    /// Pair, then sign `name` in with `pin`: (device token, session).
    fn paired_phone(path: &Path, store: &Store, guard: &Guard, name: &str, pin: &str) -> (String, String) {
        let code = store.pairing_code().unwrap();
        let paired = answer(path, &http("POST", "/pair", &[], &format!(r#"{{"code":"{code}","device_name":"Tab 1"}}"#)), "10.0.0.5", guard);
        assert_eq!(paired.status, 200, "{}", paired.body);
        let device = body(&paired)["device_token"].as_str().unwrap().to_string();
        let login = format!(r#"{{"staff_id":"{}","pin":"{pin}"}}"#, staff_id(store, name));
        let signed = answer(path, &http("POST", "/login", &[(HEADER_DEVICE, &device)], &login), "10.0.0.5", guard);
        assert_eq!(signed.status, 200, "{}", signed.body);
        (device, body(&signed)["session"].as_str().unwrap().to_string())
    }

    #[test]
    fn wrong_pairing_codes_make_that_address_wait() {
        let (path, store, guard) = lan_shop();
        let wrong = if store.pairing_code().unwrap() == "000000" { "111111" } else { "000000" };
        let try_code = |code: &str, ip: &str| {
            answer(&path, &http("POST", "/pair", &[], &format!(r#"{{"code":"{code}"}}"#)), ip, &guard)
        };
        for _ in 0..GUARD_TRIES {
            assert_eq!(try_code(wrong, "10.0.0.9").status, 403);
        }
        // Even the right code waits now, from that address…
        let right = store.pairing_code().unwrap();
        let blocked = try_code(&right, "10.0.0.9");
        assert_eq!(blocked.status, 429);
        assert_eq!(body(&blocked)["code"], "wait");
        // …while the shop's own tablet elsewhere still pairs.
        assert_eq!(try_code(&right, "10.0.0.5").status, 200);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn phones_never_see_pin_hashes_and_sign_in_on_the_server() {
        let (path, store, guard) = lan_shop();
        // Without a pairing, nothing but the open probes answers.
        let sync = answer(&path, &http("GET", "/sync", &[], ""), "10.0.0.5", &guard);
        assert_eq!(sync.status, 401);
        assert_eq!(body(&sync)["code"], "pair_again");
        let (device, _) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let snap = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, &device)], ""), "10.0.0.5", &guard);
        let snap: SyncSnapshot = serde_json::from_str(&snap.body).unwrap();
        assert!(!snap.staff.is_empty());
        // Only whether a PIN exists travels — never a hash that could be
        // tried offline.
        assert!(snap
            .staff
            .iter()
            .all(|s| (s.pin_hash.is_empty() || s.pin_hash == crate::domain::PIN_ON_SERVER)
                && s.password_hash.is_empty()));
        assert!(snap.staff.iter().any(|s| s.name == "Wasim" && s.has_pin()));
        assert!(!snap_has_code(&snap, &store.pairing_code().unwrap()));
        // A wrong PIN is refused by the Server, and five of them wait.
        let wasim = staff_id(&store, "Wasim");
        let login = |pin: &str| {
            let b = format!(r#"{{"staff_id":"{wasim}","pin":"{pin}"}}"#);
            answer(&path, &http("POST", "/login", &[(HEADER_DEVICE, &device)], &b), "10.0.0.5", &guard)
        };
        for _ in 0..GUARD_TRIES {
            assert_eq!(body(&login("1234"))["code"], "wrong_pin");
        }
        assert_eq!(login("2222").status, 429, "the right PIN waits too, after five wrong ones");
        let _ = std::fs::remove_file(path);
    }

    fn snap_has_code(snap: &SyncSnapshot, code: &str) -> bool {
        serde_json::to_string(snap).unwrap().contains(&format!("\"{code}\""))
    }

    #[test]
    fn a_write_needs_a_sign_in_and_a_retry_is_done_once() {
        let (path, store, guard) = lan_shop();
        let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let kot = serde_json::to_string(&RemoteKotRequest {
            draft: cart.to_kot_draft().unwrap(),
            table_name: Some("D1".into()),
            table_id: None,
        })
        .unwrap();
        // The phone says nothing about who it is: the session decides.
        let anonymous = answer(&path, &http("POST", "/kot", &[(HEADER_DEVICE, &device)], &kot), "10.0.0.5", &guard);
        assert_eq!(body(&anonymous)["code"], "sign_in_again");
        let send = || {
            answer(
                &path,
                &http("POST", "/kot", &[(HEADER_DEVICE, &device), (HEADER_SESSION, &session), (HEADER_REQUEST, "req-1")], &kot),
                "10.0.0.5",
                &guard,
            )
        };
        let first = send();
        assert_eq!(first.status, 200, "{}", first.body);
        // The reply was lost on the Wi‑Fi; the phone sends the same request again.
        let again = send();
        assert_eq!(again.body, first.body);
        let d1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "D1").unwrap();
        let order = store.running_order(&d1.id).unwrap().unwrap();
        assert_eq!(order.lines.len(), 1, "one Thali, not two");
        let sends: Vec<_> = store.list_audit(50).unwrap().into_iter().filter(|a| a.action == "kot.send").collect();
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].actor_name, "Wasim", "sent as the signed-in waiter");
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A waiter's KOT for a kitchen with no printer: the books take it, and
    /// the waiter's own screen hears that no paper came out — not only the
    /// counter. A retry after a lost reply hears the same.
    #[test]
    fn a_waiters_kot_with_no_kitchen_printer_tells_the_waiter() {
        crate::print_share::with_test_printers(crate::print_share::DevicePrinters::default(), || {
            let (path, store, guard) = lan_shop();
            let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
            let thali = store.list_products(false).unwrap().remove(0);
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            let kot = serde_json::to_string(&RemoteKotRequest {
                draft: cart.to_kot_draft().unwrap(),
                table_name: Some("D1".into()),
                table_id: None,
            })
            .unwrap();
            let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, "paper-1")];
            let send = || answer(&path, &http("POST", "/kot", &headers, &kot), "10.0.0.5", &guard);
            let first = send();
            assert_eq!(first.status, 200, "{}", first.body);
            let problem = body(&first)["print_problem"].as_str().unwrap_or_default().to_string();
            assert!(problem.contains(crate::print_share::NO_KOT_PRINTER), "{}", first.body);
            assert_eq!(send().body, first.body, "a retry hears about the paper too");
            let _ = crate::print_share::take_problems();
            let _ = crate::print_share::take_captured();
            let _ = std::fs::remove_file(path);
        });
    }

    /// A tablet's cancel: refused → no slip; accepted → one cancel slip,
    /// printed after the books committed it, and no paper complaint.
    #[test]
    fn a_tablets_cancel_prints_its_slip_once_the_books_have_it() {
        let (path, store, guard) = lan_shop();
        // Named station + route: empty "Kitchen (no station)" never prints
        // once the shop has kitchens.
        let hot = store.add_station("Hot").unwrap();
        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer("Kitchen", "192.168.1.50");
        *printers.route_mut(crate::print_share::RouteKey::Kot {
            station_id: &hot.id,
        }) = vec![kitchen];
        crate::print_share::with_test_printers(printers, || {
            let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
            let mut thali = store.list_products(false).unwrap().remove(0);
            thali.station_id = hot.id.clone();
            store.upsert_product(&thali).unwrap();
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            let kot = serde_json::to_string(&RemoteKotRequest {
                draft: cart.to_kot_draft().unwrap(),
                table_name: Some("D1".into()),
                table_id: None,
            })
            .unwrap();
            let post = |route: &str, req: &str, body_text: &str| {
                let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, req)];
                answer(&path, &http("POST", route, &headers, body_text), "10.0.0.5", &guard)
            };
            let sent = post("/kot", "k-1", &kot);
            assert_eq!(sent.status, 200, "{}", sent.body);
            assert!(body(&sent).get("print_problem").is_none(), "{}", sent.body);
            assert_eq!(crate::print_share::take_captured().len(), 1, "the KOT printed");
            let d1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "D1").unwrap();
            let line = store.running_order(&d1.id).unwrap().unwrap().lines[0].id.clone();
            let cancel = |pin: &str| {
                serde_json::to_string(&RemoteRunningRequest {
                    approval_pin: pin.into(),
                    request: RunningAction::Cancel {
                        line_id: line.clone(),
                        qty_milli: None,
                        reason: "Wrong punch".into(),
                        prepared: false,
                    },
                })
                .unwrap()
            };
            let refused = post("/running", "c-1", &cancel(""));
            assert_eq!(refused.status, 400, "{}", refused.body);
            assert!(crate::print_share::take_captured().is_empty(), "a refused cancel prints nothing");
            let done = post("/running", "c-2", &cancel("9999"));
            assert_eq!(done.status, 200, "{}", done.body);
            assert!(body(&done).get("print_problem").is_none(), "{}", done.body);
            let jobs = crate::print_share::take_captured();
            assert_eq!(jobs.len(), 1, "one cancel slip");
            assert!(jobs[0].text.contains("CANCEL") && jobs[0].text.contains("Thali"), "{}", jobs[0].text);
            let _ = std::fs::remove_file(path);
        });
    }

    /// Batch cancel over LAN: kitchen cancel slip only. `batch_ok:` stays in
    /// the JSON for the UI — it must never print on the bill (standard) printer.
    #[test]
    fn tablet_batch_cancel_never_prints_batch_ok_on_the_bill_printer() {
        let (path, store, guard) = lan_shop();
        let hot = store.add_station("Hot").unwrap();
        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer("KitchenKOT", "192.168.1.50");
        let bill = printers.add_printer("Standard", "192.168.1.51");
        *printers.route_mut(crate::print_share::RouteKey::Kot {
            station_id: &hot.id,
        }) = vec![kitchen];
        *printers.route_mut(crate::print_share::RouteKey::Bill) = vec![bill];
        crate::print_share::with_test_printers(printers, || {
            let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
            let mut thali = store.list_products(false).unwrap().remove(0);
            thali.station_id = hot.id.clone();
            store.upsert_product(&thali).unwrap();
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            let kot = serde_json::to_string(&RemoteKotRequest {
                draft: cart.to_kot_draft().unwrap(),
                table_name: Some("D1".into()),
                table_id: None,
            })
            .unwrap();
            let post = |route: &str, req: &str, body_text: &str| {
                let headers = [
                    (HEADER_DEVICE, device.as_str()),
                    (HEADER_SESSION, session.as_str()),
                    (HEADER_REQUEST, req),
                ];
                answer(
                    &path,
                    &http("POST", route, &headers, body_text),
                    "10.0.0.5",
                    &guard,
                )
            };
            assert_eq!(post("/kot", "bk-1", &kot).status, 200);
            let _ = crate::print_share::take_captured();
            let d1 = store
                .list_tables()
                .unwrap()
                .into_iter()
                .find(|t| t.name == "D1")
                .unwrap();
            let line = store
                .running_order(&d1.id)
                .unwrap()
                .unwrap()
                .lines[0]
                .id
                .clone();
            let cancel_body = serde_json::to_string(&RemoteRunningRequest {
                approval_pin: "9999".into(),
                request: RunningAction::CancelBatch {
                    line_ids: vec![line],
                    reason: "Table left".into(),
                    prepared: false,
                },
            })
            .unwrap();
            let done = post("/running", "bk-2", &cancel_body);
            assert_eq!(done.status, 200, "{}", done.body);
            let reply = body(&done);
            let text = reply["text"].as_str().unwrap_or_default();
            assert!(
                text.starts_with("batch_ok:"),
                "UI still gets the status code: {text}"
            );
            let jobs = crate::print_share::take_captured();
            assert_eq!(jobs.len(), 1, "one kitchen cancel slip only: {jobs:?}");
            assert!(
                jobs[0].kind == crate::print_share::PrintKind::Kot,
                "cancel paper is KOT, not Bill: {:?}",
                jobs[0].kind
            );
            assert!(
                !jobs.iter().any(|j| j.text.contains("batch_ok:")),
                "batch_ok must never hit any printer: {jobs:?}"
            );
            assert!(
                jobs[0].text.contains("Thali")
                    && (jobs[0].text.contains("CANCEL")
                        || jobs[0].text.to_ascii_lowercase().contains("cancel")),
                "{}",
                jobs[0].text
            );
            let _ = std::fs::remove_file(path);
        });
    }

    /// Books busy past the wait (a long write elsewhere) is "not now": a
    /// 503 the device keeps its KOT for, with no reply recorded — so the
    /// same request, sent again once the books are free, is done (once).
    #[test]
    fn busy_books_are_a_retry_never_a_refusal() {
        let (path, store, guard) = lan_shop();
        let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let kot = serde_json::to_string(&RemoteKotRequest {
            draft: cart.to_kot_draft().unwrap(),
            table_name: Some("D1".into()),
            table_id: None,
        })
        .unwrap();
        let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, "busy-1")];
        let send = || answer(&path, &http("POST", "/kot", &headers, &kot), "10.0.0.5", &guard);
        let holder = Store::open_path(&path).unwrap();
        let held = holder.begin().unwrap();
        let busy = send();
        assert_eq!(busy.status, 503, "{}", busy.body);
        assert_eq!(body(&busy)["code"], "retry");
        drop(held);
        let done = send();
        assert_eq!(done.status, 200, "{}", done.body);
        assert_eq!(send().body, done.body, "answered from the record");
        let sends = store.list_audit(50).unwrap().into_iter().filter(|a| a.action == "kot.send").count();
        assert_eq!(sends, 1);
        // On the device, a 503 keeps the write waiting like a lost reply.
        assert!(lan_error_for(503, &busy.body).is_offline());
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A device's sync only reads: it never waits on (or fails behind) a
    /// write in progress elsewhere — the counter taking a payment, another
    /// tablet's KOT.
    #[test]
    fn a_sync_never_waits_on_a_writer() {
        let (path, store, guard) = lan_shop();
        let (device, _) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let holder = Store::open_path(&path).unwrap();
        let held = holder.begin().unwrap();
        let started = Instant::now();
        let sync = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, &device)], ""), "10.0.0.5", &guard);
        assert_eq!(sync.status, 200, "{}", sync.body);
        assert!(started.elapsed() < Duration::from_secs(2), "took {:?}", started.elapsed());
        drop(held);
        let _ = std::fs::remove_file(path);
    }

    /// Guest pages post forms: Gujarati arrives whole, and a stray `%`
    /// before a non-ASCII letter is kept, not a panic.
    #[test]
    fn guest_form_text_arrives_whole() {
        assert_eq!(urlencoding_decode("%E0%AA%A1+1"), "ડ 1");
        assert_eq!(urlencoding_decode("100%"), "100%");
        assert_eq!(urlencoding_decode("%અ"), "%અ");
        assert_eq!(urlencoding_decode("a%2"), "a%2");
        assert_eq!(urlencoding_decode("%zz"), "%zz");
    }

    /// The device's side of a refusal, as `client_send` reads it.
    fn lan_error_for(status: u16, body: &str) -> LanError {
        let resp = ureq::Response::new(status, "x", body).unwrap();
        lan_error(ureq::Error::Status(status, resp))
    }

    /// Another version of the app on the other end is told plainly: update
    /// — never a reply misread as "offline". `/hello` still answers, with
    /// the protocol, so a scan lists the Server anyway.
    #[test]
    fn another_protocol_is_told_to_update_the_app() {
        let (path, store, guard) = lan_shop();
        let (device, _) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let newer = (LAN_PROTOCOL + 1).to_string();
        let sync = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, &device), (HEADER_PROTOCOL, &newer)], ""), "10.0.0.5", &guard);
        assert_eq!(sync.status, 426);
        assert_eq!(body(&sync)["code"], "update_app");
        assert!(body(&sync)["error"].as_str().unwrap().contains("update the app on the server"));
        let pair = answer(&path, &http("POST", "/pair", &[(HEADER_PROTOCOL, "0")], "{}"), "10.0.0.5", &guard);
        assert_eq!(body(&pair)["code"], "update_app");
        let hello = answer(&path, &http("GET", "/hello", &[(HEADER_PROTOCOL, &newer)], ""), "10.0.0.5", &guard);
        assert_eq!(body(&hello)["protocol"], LAN_PROTOCOL);
        // Same protocol, or none said (a build from before the header): served.
        let same = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, &device), (HEADER_PROTOCOL, &LAN_PROTOCOL.to_string())], ""), "10.0.0.5", &guard);
        assert_eq!(same.status, 200);
        assert_eq!(lan_error_for(426, &sync.body).code(), "update_app");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_forgotten_phone_is_refused_at_once() {
        let (path, store, guard) = lan_shop();
        let (device, _) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let id = store.list_lan_devices().unwrap()[0].id.clone();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        store.forget_lan_device(&id, &owner).unwrap();
        let sync = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, &device)], ""), "10.0.0.5", &guard);
        assert_eq!(body(&sync)["code"], "pair_again");
        // A new code: phones already paired would keep working, this one must pair again.
        let old = store.pairing_code().unwrap();
        assert_ne!(store.new_pairing_code(&owner).unwrap(), old);
        // Who joined, who was forgotten, who changed the code: all in the history.
        let history: Vec<_> = store.list_audit(50).unwrap().into_iter().map(|a| a.action).collect();
        for action in ["lan.pair", "lan.forget", "lan.new_code"] {
            assert!(history.iter().any(|a| a == action), "{action} missing from {history:?}");
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_phones_void_needs_a_managers_pin_checked_on_the_server() {
        let (path, store, guard) = lan_shop();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let books = Store::open_path(&path).unwrap();
        let sale = books
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let void = |pin: &str, id: &str| {
            let b = serde_json::to_string(&RemoteSaleAction {
                sale_id: sale.id.clone(),
                reason: "Wrong table".into(),
                approval_pin: pin.into(),
            })
            .unwrap();
            answer(
                &path,
                &http("POST", "/void", &[(HEADER_DEVICE, &device), (HEADER_SESSION, &session), (HEADER_REQUEST, id)], &b),
                "10.0.0.5",
                &guard,
            )
        };
        assert_eq!(void("", "v1").status, 400, "a waiter alone may not void");
        assert_eq!(void("1234", "v2").status, 400, "nor with a made-up PIN");
        let ok = void("9999", "v3");
        assert_eq!(ok.status, 200, "{}", ok.body);
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// Lunch rush: a waiter's tablet sends KOTs, a manager's tablet takes
    /// counter payments and the counter PC bills — all at the same moment,
    /// each on its own connection as in the shop. Every write lands (no
    /// "database is locked"), each exactly once, and no two bills share a
    /// number.
    #[test]
    fn two_tablets_and_the_counter_writing_at_once_lose_and_double_nothing() {
        const EACH: usize = 12;
        let (path, store, guard) = lan_shop();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        let (waiter_dev, waiter) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        let (manager_dev, manager) = paired_phone(&path, &store, &guard, "Mona", "9999");
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let kot = serde_json::to_string(&RemoteKotRequest {
            draft: cart.to_kot_draft().unwrap(),
            table_name: Some("D1".into()),
            table_id: None,
        })
        .unwrap();
        let sale = serde_json::to_string(&RemoteSaleRequest {
            draft: cart.to_sale_draft().unwrap(),
            pay: "cash".into(),
            customer_id: None,
            customer_name: None,
            table_name: None,
            table_id: None,
            payments: Vec::new(),
            tendered_paise: 0,
            tip_paise: 0,
            redeem_loyalty_points: 0,
            redeem_wallet_paise: 0,
            redeem_voucher_code: String::new(),
            redeem_voucher_paise: 0,
            counter_draft_id: None,
            customer_phone: String::new(),
            whatsapp_bill: false,
            sms_bill: false,
        })
        .unwrap();
        let draft = cart.to_sale_draft().unwrap();
        std::thread::scope(|s| {
            let tablet = |device: &str, session: &str, route: &'static str, body: &str, tag: &'static str| {
                let (path, guard) = (&path, &guard);
                let (device, session, body) = (device.to_string(), session.to_string(), body.to_string());
                move || {
                    for i in 0..EACH {
                        let id = format!("{tag}-{i}");
                        let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, id.as_str())];
                        let first = answer(path, &http("POST", route, &headers, &body), "10.0.0.5", guard);
                        assert_eq!(first.status, 200, "{route} {i}: {}", first.body);
                        // Every other reply is "lost": the same request comes again.
                        if i % 2 == 0 {
                            let again = answer(path, &http("POST", route, &headers, &body), "10.0.0.5", guard);
                            assert_eq!(again.body, first.body, "{route} {i} retried");
                        }
                    }
                }
            };
            s.spawn(tablet(&waiter_dev, &waiter, "/kot", &kot, "kot"));
            s.spawn(tablet(&manager_dev, &manager, "/sale", &sale, "sale"));
            s.spawn(|| {
                let counter = Store::open_path(&path).unwrap();
                for _ in 0..EACH {
                    counter.finalize_sale(&draft, PayMethod::Cash, None, None, &owner).unwrap();
                }
            });
        });
        let sales = store.recent_sales(1000).unwrap();
        assert_eq!(sales.len(), 2 * EACH, "each payment once: the tablet's and the counter's");
        let bills: std::collections::HashSet<_> = sales.iter().map(|s| s.bill_no()).collect();
        assert_eq!(bills.len(), sales.len(), "no two bills share a number");
        let kots = store.list_audit(1000).unwrap().into_iter().filter(|a| a.action == "kot.send").count();
        assert_eq!(kots, EACH, "each KOT once");
        let d1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "D1").unwrap();
        assert_eq!(store.running_order(&d1.id).unwrap().unwrap().lines.len(), EACH);
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A counter person takes a payment on a second device and types the
    /// customer's name and phone with "Send via WhatsApp" Yes: the bill
    /// keeps the customer (a cash bill too) and waits on the shop device,
    /// which sends it. A customer who said no gets nothing, and the shop
    /// device's noes reach the counter device.
    #[test]
    fn a_counter_device_bill_goes_on_whatsapp_from_the_shop_device() {
        let (path, store, guard) = lan_shop();
        store
            .set_whatsapp_cache(&crate::wa_connect::WaCache { connected: true, ..Default::default() })
            .unwrap();
        let (device, session) = paired_phone(&path, &store, &guard, "Mona", "9999");
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let pay = |name: &str, phone: &str, whatsapp: bool, id: &str| {
            let sale = serde_json::to_string(&RemoteSaleRequest {
                draft: cart.to_sale_draft().unwrap(),
                pay: "cash".into(),
                customer_id: None,
                customer_name: Some(name.into()),
                table_name: None,
                table_id: None,
                payments: Vec::new(),
                tendered_paise: 0,
                tip_paise: 0,
                redeem_loyalty_points: 0,
                redeem_wallet_paise: 0,
                redeem_voucher_code: String::new(),
                redeem_voucher_paise: 0,
                counter_draft_id: None,
                customer_phone: phone.into(),
                whatsapp_bill: whatsapp,
                sms_bill: false,
            })
            .unwrap();
            let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, id)];
            let r = answer(&path, &http("POST", "/sale", &headers, &sale), "10.0.0.5", &guard);
            assert_eq!(r.status, 200, "{}", r.body);
            store.recent_sales(1).unwrap().remove(0)
        };

        let sale = pay("Ravi", "98765 43210", true, "s1");
        let ravi = store.find_customer_by_phone("+91 98765-43210").unwrap().unwrap();
        assert_eq!(sale.customer_id.as_deref(), Some(ravi.id.as_str()), "a cash bill keeps its customer");
        assert_eq!(store.party_whatsapp_choice(&ravi.id).unwrap(), Some(true), "the number given is a yes");
        assert_eq!(store.take_due_whatsapp_bill().unwrap().as_deref(), Some(sale.id.as_str()));
        assert_eq!(store.take_due_whatsapp_bill().unwrap(), None, "taken once");

        let sale = pay("Ravi", "", false, "s2");
        assert_eq!(sale.customer_id.as_deref(), Some(ravi.id.as_str()));
        assert_eq!(store.take_due_whatsapp_bill().unwrap(), None, "the counter said No");

        store.set_party_whatsapp_ok(&ravi.id, false, &store.list_staff().unwrap()[0]).unwrap();
        pay("", "9876543210", true, "s3");
        assert_eq!(store.take_due_whatsapp_bill().unwrap(), None, "a customer's no stays no");
        assert_eq!(store.party_whatsapp_choice(&ravi.id).unwrap(), Some(false));
        let prefs = store.shop_prefs_for_sync().unwrap();
        assert_eq!(prefs["whatsapp_bills"].as_deref(), Some("1"));
        assert_eq!(prefs["whatsapp_no_parties"].as_deref(), Some(ravi.id.as_str()));
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A tablet's payment for D1 reaches the shop device after the table
    /// changed (it can wait in the tablet's outbox while the wifi is out):
    /// a second Thali sent meanwhile went unbilled, as the payment closed
    /// the whole order, and once the counter had taken D1's payment the
    /// tablet's made a second sale. Both are refused now, in words the
    /// tablet's "not accepted" list shows.
    #[test]
    fn a_tablet_payment_for_a_table_that_changed_is_refused() {
        let (path, store, guard) = lan_shop();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        let (device, session) = paired_phone(&path, &store, &guard, "Mona", "9999");
        let thali = store.list_products(false).unwrap().remove(0);
        let d1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "D1").unwrap().id;
        let send_thali = || {
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            store.send_kot(&cart.to_kot_draft().unwrap(), Some(&d1), &owner).unwrap();
        };
        let bill = || {
            let order = store.running_order(&d1).unwrap().unwrap();
            Cart { lines: order.to_cart_lines(), ..Default::default() }.to_sale_draft().unwrap()
        };
        let tablet_pays = |draft: crate::domain::SaleDraft, request: &str| {
            let sale = serde_json::to_string(&RemoteSaleRequest {
                draft,
                pay: "cash".into(),
                customer_id: None,
                customer_name: None,
                table_name: Some("D1".into()),
                table_id: None,
                payments: Vec::new(),
                tendered_paise: 0,
                tip_paise: 0,
                redeem_loyalty_points: 0,
                redeem_wallet_paise: 0,
                redeem_voucher_code: String::new(),
                redeem_voucher_paise: 0,
                counter_draft_id: None,
                customer_phone: String::new(),
                whatsapp_bill: false,
                sms_bill: false,
            })
            .unwrap();
            let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, request)];
            answer(&path, &http("POST", "/sale", &headers, &sale), "10.0.0.5", &guard)
        };
        let changed = "This table's order has changed — check it, then Take payment";
        send_thali();
        let waited = bill();
        send_thali();
        let refused = tablet_pays(waited, "pay-1");
        assert_eq!(refused.status, 400, "{}", refused.body);
        assert_eq!(body(&refused)["error"], changed);
        assert!(store.recent_sales(10).unwrap().is_empty());
        assert_eq!(store.running_order(&d1).unwrap().unwrap().total_paise(), Money::from_rupees(400).paise());

        let both = bill();
        store.finalize_sale(&both, PayMethod::Cash, Some(&d1), None, &owner).unwrap();
        let again = tablet_pays(both, "pay-2");
        assert_eq!(again.status, 400, "{}", again.body);
        assert_eq!(body(&again)["error"], changed);
        let sales = store.recent_sales(10).unwrap();
        assert_eq!(sales.iter().map(|s| s.total_paise).collect::<Vec<_>>(), [Money::from_rupees(400).paise()]);
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A full house: ten tablets, each at its own table, send KOTs and pull
    /// the books at the same moment, every other reply lost and sent again.
    /// Every KOT lands exactly once, on its own table, and every pull is
    /// answered — no "database is locked" with ten devices on the Wi‑Fi.
    #[test]
    fn ten_tablets_at_once_lose_and_double_nothing() {
        const TABLETS: usize = 10;
        const EACH: usize = 6;
        let (path, store, guard) = lan_shop();
        let thali = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&thali);
        let draft = cart.to_kot_draft().unwrap();
        let tablets: Vec<(String, String, String)> = (0..TABLETS)
            .map(|n| {
                // Names unique on the floor (tables are told apart by name).
                let table = format!("Tablet{n}");
                store.add_table_in_area(&table, "Dine In").unwrap();
                let (device, session) = paired_phone(&path, &store, &guard, "Wasim", "2222");
                (device, session, table)
            })
            .collect();
        std::thread::scope(|s| {
            for (n, (device, session, table)) in tablets.iter().enumerate() {
                let (path, guard, draft) = (&path, &guard, &draft);
                s.spawn(move || {
                    let kot = serde_json::to_string(&RemoteKotRequest {
                        draft: draft.clone(),
                        table_name: Some(table.clone()),
                        table_id: None,
                    })
                    .unwrap();
                    for i in 0..EACH {
                        let id = format!("tab{n}-kot{i}");
                        let headers = [(HEADER_DEVICE, device.as_str()), (HEADER_SESSION, session.as_str()), (HEADER_REQUEST, id.as_str())];
                        let first = answer(path, &http("POST", "/kot", &headers, &kot), "10.0.0.5", guard);
                        assert_eq!(first.status, 200, "tablet {n} KOT {i}: {}", first.body);
                        if i % 2 == 0 {
                            let again = answer(path, &http("POST", "/kot", &headers, &kot), "10.0.0.5", guard);
                            assert_eq!(again.body, first.body, "tablet {n} KOT {i} retried");
                        }
                        let pulled = answer(path, &http("GET", "/sync", &[(HEADER_DEVICE, device.as_str())], ""), "10.0.0.5", guard);
                        assert_eq!(pulled.status, 200, "tablet {n} pull {i}: {}", pulled.body);
                    }
                });
            }
        });
        let kots = store.list_audit(10_000).unwrap().into_iter().filter(|a| a.action == "kot.send").count();
        assert_eq!(kots, TABLETS * EACH, "each KOT once");
        let tables = store.list_tables().unwrap();
        for (_, _, name) in &tablets {
            let table = tables.iter().find(|t| &t.name == name).unwrap();
            assert_eq!(store.running_order(&table.id).unwrap().unwrap().lines.len(), EACH, "{name}");
        }
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// Months of trading on one Server: 9,000 bills over 30 days (300 of
    /// them today), 1,000 customers, 300 dishes. Times what every device
    /// pays for on each change — the snapshot it pulls — and what the owner
    /// waits for: day close, today's totals, a backup. Opt-in (seeding takes
    /// a while): `cargo test -p kumkaj-khaynjo --release --lib -- --ignored
    /// months_of_trading --nocapture`.
    #[test]
    #[ignore]
    fn months_of_trading_stay_quick() {
        let (path, store, guard) = lan_shop();
        store.fast_writes_for_test();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        for i in 0..300 {
            store
                .upsert_product(&Product::new_basic(new_id(), format!("Item {i}"), Money::from_rupees(50 + i)))
                .unwrap();
        }
        for i in 0..1000 {
            store.add_customer(&format!("Guest {i}"), &format!("98{i:08}")).unwrap();
        }
        let products = store.list_products(false).unwrap();
        let seeded = std::time::Instant::now();
        let now = chrono::Local::now();
        const BILLS: usize = 9000;
        for n in 0..BILLS {
            let mut cart = Cart::default();
            for k in 0..3 {
                cart.add_or_bump(&products[(n * 7 + k * 13) % products.len()]);
            }
            let sale = store.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner).unwrap();
            let days_ago = ((BILLS - 1 - n) / 300) as i64;
            if days_ago > 0 {
                store.backdate_sale_for_test(&sale.id, &(now - chrono::Duration::days(days_ago)).to_rfc3339());
            }
        }
        eprintln!("seeded {BILLS} bills in {:?}", seeded.elapsed());
        let mut slowest = std::time::Duration::ZERO;
        let mut timed = |what: &str, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            f();
            let took = t.elapsed();
            eprintln!("{what}: {took:?}");
            slowest = slowest.max(took);
        };
        let mut snap_bytes = 0;
        timed("snapshot", &mut || {
            snap_bytes = serde_json::to_vec(&build_snapshot(&store).unwrap()).unwrap().len();
        });
        eprintln!("snapshot size: {} KB", snap_bytes / 1024);
        // Every tablet pulls this on each change: it must not grow with the
        // months (it was 3 MB here while old kitchen tickets stayed open).
        assert!(snap_bytes < 600 * 1024, "snapshot {} KB", snap_bytes / 1024);
        let (device, _) = paired_phone(&path, &store, &guard, "Wasim", "2222");
        timed("/sync answered", &mut || {
            let reply = answer(&path, &http("GET", "/sync", &[(HEADER_DEVICE, device.as_str())], ""), "10.0.0.5", &guard);
            assert_eq!(reply.status, 200);
        });
        timed("today's totals", &mut || {
            assert_eq!(store.today_totals().unwrap().sale_count, 300);
        });
        timed("day close", &mut || {
            store.day_close_summary().unwrap();
        });
        timed("day report", &mut || {
            store.restaurant_day_report_text().unwrap();
        });
        let backup = path.with_extension("backup.sqlite3");
        timed("backup", &mut || store.backup_to(&backup).unwrap());
        // Each of these happens while someone waits at the counter.
        assert!(slowest < std::time::Duration::from_secs(3), "slowest step took {slowest:?}");
        let _ = std::fs::remove_file(backup);
        let _ = std::fs::remove_file(path);
    }

    /// A Linux server's firewall is read the way ufw writes it: switched
    /// on in ufw.conf, our TCP port accepted in its rules.
    #[test]
    fn ufw_settings_are_read() {
        assert!(ufw_conf_enabled("# comment\nENABLED=yes\nLOGLEVEL=low\n"));
        assert!(!ufw_conf_enabled("ENABLED=no\n"));
        assert!(!ufw_conf_enabled("#ENABLED=yes\n"));
        let port = DEFAULT_PORT;
        let rules = format!(
            "### tuple ### allow tcp {port} 0.0.0.0/0 any 0.0.0.0/0 in\n-A ufw-user-input -p tcp --dport {port} -j ACCEPT\n"
        );
        assert!(ufw_rules_allow(&rules, port));
        assert!(!ufw_rules_allow(&rules, port + 1));
        let udp_only = format!("-A ufw-user-input -p udp --dport {port} -j ACCEPT\n");
        assert!(!ufw_rules_allow(&udp_only, port));
    }

    /// A device whose clock is wrong finds out: every reply carries the
    /// Server's clock, and the difference is read from it.
    #[test]
    fn replies_carry_the_server_clock() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = std::thread::spawn(move || {
            let mut raw = TcpStream::connect(addr).unwrap();
            let mut reply = Vec::new();
            raw.read_to_end(&mut reply).unwrap();
            String::from_utf8_lossy(&reply).to_string()
        });
        let (mut conn, _) = listener.accept().unwrap();
        write_http(&mut conn, 200, "application/json", "{}", false).unwrap();
        drop(conn);
        let head = client.join().unwrap();
        let line = head.lines().find(|l| l.starts_with(HEADER_TIME)).expect("time header");
        let server: i64 = line.split(':').nth(1).unwrap().trim().parse().unwrap();
        assert!((chrono::Utc::now().timestamp() - server).abs() < 5);
        assert_eq!(skew_from(Some("1000"), 1600), Some(600), "ten minutes ahead");
        assert_eq!(skew_from(Some(" 1000 "), 700), Some(-300));
        assert_eq!(skew_from(None, 700), None, "an older Server says nothing");
        assert_eq!(skew_from(Some("soon"), 700), None);
    }

    /// Wi‑Fi delivers a request in pieces; the Server reads it whole.
    #[test]
    fn a_request_in_several_packets_is_read_whole() {
        struct Trickle(Vec<u8>, usize);
        impl Read for Trickle {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = 7.min(buf.len()).min(self.0.len() - self.1);
                buf[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
                self.1 += n;
                Ok(n)
            }
        }
        let body = format!(r#"{{"note":"{}"}}"#, "x".repeat(50_000));
        let raw = format!("POST /kot HTTP/1.1\r\nHost: a\r\nX-Kumkaj-Device: d1\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        let req = read_request(&mut Trickle(raw.into_bytes(), 0)).unwrap();
        assert_eq!(req.route(), "/kot");
        assert_eq!(req.header("x-kumkaj-device"), Some("d1"));
        assert_eq!(req.body, body);
        // Cut short = refused, never half-parsed.
        let cut = "POST /kot HTTP/1.1\r\nContent-Length: 100\r\n\r\n{\"a\":";
        assert!(read_request(&mut Trickle(cut.as_bytes().to_vec(), 0)).is_err());
    }

    /// The waiter's tablet and the Server agree on the wire shape.
    #[test]
    fn running_actions_travel_as_tagged_json() {
        let req = RemoteRunningRequest {
            approval_pin: "9999".into(),
            request: RunningAction::Cancel {
                line_id: "l1".into(),
                qty_milli: Some(1000),
                reason: "Guest changed mind".into(),
                prepared: true,
            },
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["request"]["action"], "cancel");
        let back: RemoteRunningRequest = serde_json::from_value(json).unwrap();
        assert!(matches!(back.request, RunningAction::Cancel { prepared: true, .. }));
        let batch = RemoteRunningRequest {
            approval_pin: String::new(),
            request: RunningAction::CancelBatch {
                line_ids: vec!["l1".into(), "l2".into()],
                reason: "Table left".into(),
                prepared: false,
            },
        };
        let bj = serde_json::to_value(&batch).unwrap();
        assert_eq!(bj["request"]["action"], "cancel_batch");
        let back_b: RemoteRunningRequest = serde_json::from_value(bj).unwrap();
        assert!(matches!(
            back_b.request,
            RunningAction::CancelBatch { ref line_ids, .. } if line_ids.len() == 2
        ));
        // An older tablet that sends no PIN still parses.
        let old: RemoteRunningRequest = serde_json::from_str(
            r#"{"request":{"action":"print_bill","table_id":"t1"}}"#,
        )
        .unwrap();
        assert!(old.approval_pin.is_empty());
        let clear = serde_json::to_value(RunningAction::ClearWaiterCall { table_id: "t1".into() }).unwrap();
        assert_eq!(clear, serde_json::json!({"action": "clear_waiter_call", "table_id": "t1"}));
    }

    /// An extra till's Floor is the Server's floor: the waiter a table is
    /// assigned to (the Floor's waiter filter) and an open waiter call show
    /// there too. A call answered from a tablet leaves every Floor, and the
    /// tablet's own copy of the books cannot answer one by itself.
    #[test]
    fn a_tablets_floor_shows_the_servers_waiter_and_open_call() {
        let (path, store, _) = lan_shop();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        let waiter = store.list_staff().unwrap().into_iter().find(|s| s.name == "Wasim").unwrap();
        let d1 = store.list_tables().unwrap().into_iter().find(|t| t.name == "D1").unwrap();
        store.set_table_waiter(&d1.id, &waiter.id, &owner).unwrap();
        store.seat_table(&d1.id, &owner).unwrap();
        apply_running_action(
            &store,
            &waiter,
            None,
            &RunningAction::WaiterCall { table_id: d1.id.clone(), kind: "service".into() },
        )
        .unwrap();
        let called_at = store.list_open_waiter_calls().unwrap()[0].created_at.clone();

        let device_path = crate::test_dirs::run_root().join(format!("khaynjo-client-floor-{}.sqlite3", new_id()));
        let device = Store::open_path(&device_path).unwrap();
        device.prepare_as_client_terminal().unwrap();
        device.set_device_role("client").unwrap();
        apply_snapshot(&device, &build_snapshot(&store).unwrap()).unwrap();
        let on_tablet = |device: &Store| device.list_tables().unwrap().into_iter().find(|t| t.id == d1.id).unwrap();
        let seen = on_tablet(&device);
        assert_eq!(seen.waiter_staff_id, waiter.id, "the waiter filter finds D1 on the tablet");
        assert_eq!(seen.waiter_called_at, called_at, "the tablet's Floor shows the call");
        assert!(device.clear_waiter_calls(&d1.id, &waiter).is_err(), "only the Server writes the books");

        // Answered (the tablet's request, done on the Server): gone everywhere.
        apply_running_action(&store, &waiter, None, &RunningAction::ClearWaiterCall { table_id: d1.id.clone() })
            .unwrap();
        assert!(store.list_open_waiter_calls().unwrap().is_empty());
        apply_snapshot(&device, &build_snapshot(&store).unwrap()).unwrap();
        assert!(on_tablet(&device).waiter_called_at.is_empty());
        assert_eq!(on_tablet(&device).waiter_staff_id, waiter.id);
        drop(device);
        let _ = std::fs::remove_file(device_path);
        let _ = std::fs::remove_file(path);
    }

    /// Marked cancel: one slip per kitchen for every dish cancelled together.
    #[test]
    fn batch_cancel_prints_one_slip_per_kitchen() {
        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer("Kitchen", "192.168.1.50");
        *printers.route_mut(crate::print_share::RouteKey::Kot { station_id: "" }) =
            vec![kitchen];
        crate::print_share::with_test_printers(printers, || {
            let path = crate::test_dirs::run_root().join(format!("khaynjo-batch-cancel-{}.sqlite3", new_id()));
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store
                .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200)))
                .unwrap();
            store
                .upsert_product(&Product::new_basic(new_id(), "Chaas", Money::from_rupees(40)))
                .unwrap();
            let products = store.list_products(false).unwrap();
            let thali = products.iter().find(|p| p.name == "Thali").unwrap().clone();
            let chaas = products.iter().find(|p| p.name == "Chaas").unwrap().clone();
            let table = store.add_table_in_area("D1", "Dine In").unwrap();
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            cart.add_or_bump(&chaas);
            store
                .send_kot(&cart.to_kot_draft().unwrap(), Some(&table.id), &owner)
                .unwrap();
            let ids: Vec<String> = store
                .running_order(&table.id)
                .unwrap()
                .unwrap()
                .lines
                .iter()
                .map(|l| l.id.clone())
                .collect();
            assert_eq!(ids.len(), 2);
            crate::print_share::take_captured();
            let done = apply_running_action(
                &store,
                &owner,
                None,
                &RunningAction::CancelBatch {
                    line_ids: ids,
                    reason: "Table left".into(),
                    prepared: false,
                },
            )
            .unwrap();
            assert!(done.kots.is_empty(), "batch cancel must not print via per-item KOT ids");
            let raw = done.text.clone().unwrap_or_default();
            assert!(
                raw.starts_with("batch_ok:"),
                "status protocol for the UI, not paper: {raw}"
            );
            let jobs = crate::print_share::take_captured();
            assert_eq!(jobs.len(), 1, "one slip for the shared kitchen: {jobs:?}");
            assert!(
                jobs[0].text.contains("Thali") && jobs[0].text.contains("Chaas"),
                "{}",
                jobs[0].text
            );
            // Item | Qty columns: dish name and count split by tab, not glued.
            assert!(
                jobs[0].text.contains("Thali\t") || jobs[0].text.contains("Thali\t1"),
                "expected Item\\tQty columns, got:\n{}",
                jobs[0].text
            );
            assert!(
                !jobs.iter().any(|j| j.text.contains("batch_ok:")),
                "batch_ok must never reach a printer: {jobs:?}"
            );
            assert!(store.running_order(&table.id).unwrap().is_none());
            let _ = std::fs::remove_file(path);
        });
    }

    /// The LAN endpoint and the counter share one entry point, so a
    /// waiter's tablet obeys the same rights as the counter.
    #[test]
    fn table_actions_from_a_tablet_obey_the_servers_rights() {
        // Empty KOT routes skip print (and Capture); give the unassigned
        // kitchen a printer so the cancel slip is recorded.
        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer(
            "Kitchen", "192.168.1.50");
        *printers.route_mut(crate::print_share::RouteKey::Kot { station_id: "" }) =
            vec![kitchen];
        crate::print_share::with_test_printers(printers, || {
            let path = crate::test_dirs::run_root().join(format!("khaynjo-net-{}.sqlite3", new_id()));
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            store.add_staff("Wasim", StaffRole::Waiter, "Captain", "2222", &owner).unwrap();
            store.add_staff("Mona", StaffRole::Manager, "Manager", "9999", &owner).unwrap();
            let waiter = store.list_staff().unwrap().into_iter().find(|s| s.name == "Wasim").unwrap();
            store
                .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(200)))
                .unwrap();
            let thali = store.list_products(false).unwrap().remove(0);
            let table = store.add_table_in_area("D1", "Dine In").unwrap();
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            store.send_kot(&cart.to_kot_draft().unwrap(), Some(&table.id), &waiter).unwrap();
            let line = store.running_order(&table.id).unwrap().unwrap().lines[0].id.clone();

            let cancel = RunningAction::Cancel {
                line_id: line.clone(),
                qty_milli: None,
                reason: "Wrong punch".into(),
                prepared: false,
            };
            assert!(apply_running_action(&store, &waiter, None, &cancel).is_err());
            assert!(crate::print_share::take_captured().is_empty(), "a refused cancel prints nothing");
            let done = apply_running_action(&store, &waiter, Some("9999"), &cancel).unwrap();
            // The action itself prints nothing: its caller prints the slip once
            // the books have the cancel (never inside the write).
            assert!(crate::print_share::take_captured().is_empty());
            assert_eq!(done.kots.len(), 1);
            assert_eq!(print_sent_kots(&store, &done.kots), None);
            // The kitchen's cancel slip printed once (captured, never the OS).
            let jobs = crate::print_share::take_captured();
            assert_eq!(jobs.len(), 1);
            assert!(jobs[0].text.contains("CANCEL") && jobs[0].text.contains("Thali"), "{}", jobs[0].text);
            // The only item was cancelled, so there is no bill to print.
            let print = RunningAction::PrintBill { table_id: table.id.clone() };
            assert!(apply_running_action(&store, &waiter, None, &print).is_err(), "nothing left to bill");
            // …and the table is free again on every tablet.
            let snapshot = build_snapshot(&store).unwrap();
            assert!(snapshot.running_orders.is_empty());
            let freed = store.list_tables().unwrap().into_iter().find(|t| t.id == table.id).unwrap();
            assert_eq!(freed.status, crate::domain::TableStatus::Available);
            let _ = std::fs::remove_file(path);
        });
    }

    /// Auto-print sends one paper per **named** station, without prices; off
    /// means no paper. "Kitchen (no station)" never spools while the shop has
    /// kitchens. Checked against captured jobs — the OS printer is never
    /// touched by tests.
    /// Counter tickets have no running_lines (the cart's line id is the
    /// "counter" placeholder): Print selected again used to answer "KOT has
    /// no dishes to print" for a ticket full of dishes. The picked dishes now
    /// come from the stored ticket by name.
    #[test]
    fn counter_kot_reprints_the_picked_dishes() {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-ctrreprint-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let tandoor = store.add_station("Tandoor").unwrap();
        for (name, rs) in [("Butter Naan", 45), ("Paneer Tikka", 220)] {
            let mut p = Product::new_basic(new_id(), name, Money::from_rupees(rs));
            p.station_id = tandoor.id.clone();
            store.upsert_product(&p).unwrap();
        }
        let mut cart = Cart::default();
        for p in store.list_products(false).unwrap() {
            cart.add_or_bump(&p);
        }
        let ids = store.send_kot(&cart.to_kot_draft().unwrap(), None, &owner).unwrap();
        assert_eq!(ids.len(), 1);
        let line = |name: &str| RemoteKotReprintLine {
            kot_id: ids[0].clone(),
            line_id: "counter".into(),
            name: name.into(),
            qty: 1,
            qty_milli: 1000,
            unit_label: String::new(),
            note: String::new(),
            applied_modifiers: Vec::new(),
            station_id: tandoor.id.clone(),
        };
        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer("Kitchen", "192.168.1.50");
        *printers.route_mut(crate::print_share::RouteKey::Kot {
            station_id: &tandoor.id,
        }) = vec![kitchen];
        crate::print_share::with_test_printers(printers, || {
            let _ = crate::print_share::take_captured();
            let req = RemoteKotReprintRequest {
                table_name: None,
                table_id: None,
                lines: vec![line("Butter Naan")],
            };
            let (dishes, _, _, errors) = reprint_selected_kots(&store, &owner, &req).unwrap();
            assert_eq!(dishes, 1, "{errors:?}");
            let jobs = crate::print_share::take_captured();
            let paper = jobs
                .iter()
                .map(|j| crate::print_share::strip_kot_style_marks(&j.text))
                .collect::<Vec<_>>()
                .join("\n");
            assert!(paper.contains("Butter Naan") && !paper.contains("Paneer Tikka"), "{paper}");
        });
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sent_kots_print_one_paper_per_station_without_prices() {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-kotprint-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let tandoor = store.add_station("Tandoor").unwrap();
        let bar = store.add_station("Bar").unwrap();
        let mut naan = Product::new_basic(new_id(), "Butter Naan", Money::from_rupees(45));
        naan.station_id = tandoor.id.clone();
        store.upsert_product(&naan).unwrap();
        let mut chaas = Product::new_basic(new_id(), "Chaas", Money::from_rupees(30));
        chaas.station_id = bar.id.clone();
        store.upsert_product(&chaas).unwrap();
        // Unassigned dish: Send still creates a ticket, but paper is refused.
        store
            .upsert_product(&Product::new_basic(new_id(), "Pickle", Money::from_rupees(5)))
            .unwrap();
        let table = store.add_table_in_area("D1", "Dine In").unwrap();
        let mut cart = Cart::default();
        for p in store.list_products(false).unwrap() {
            cart.add_or_bump(&p);
        }
        let ids = store.send_kot(&cart.to_kot_draft().unwrap(), Some(&table.id), &owner).unwrap();
        assert_eq!(ids.len(), 3, "one KOT per station incl. unassigned");

        let mut printers = crate::print_share::DevicePrinters::default();
        let kitchen = printers.add_printer("Kitchen", "192.168.1.50");
        *printers.route_mut(crate::print_share::RouteKey::Kot { station_id: "" }) =
            vec![kitchen.clone()];
        *printers.route_mut(crate::print_share::RouteKey::Kot {
            station_id: &tandoor.id,
        }) = vec![kitchen.clone()];
        *printers.route_mut(crate::print_share::RouteKey::Kot {
            station_id: &bar.id,
        }) = vec![kitchen];
        crate::print_share::with_test_printers(printers, || {
            let _ = crate::print_share::take_captured();
            assert_eq!(print_sent_kots(&store, &ids), None);
            let jobs = crate::print_share::take_captured();
            assert_eq!(jobs.len(), 2, "named stations only — no unassigned paper");
            let papers: Vec<String> = jobs
                .iter()
                .map(|j| crate::print_share::strip_kot_style_marks(&j.text))
                .collect();
            assert!(
                papers.iter().any(|t| t.contains("Butter Naan") && !t.contains("Chaas")),
                "Tandoor paper: {papers:?}"
            );
            assert!(
                papers.iter().any(|t| t.contains("Chaas") && !t.contains("Butter Naan")),
                "Bar paper: {papers:?}"
            );
            assert!(
                papers.iter().all(|t| !t.contains("Pickle")),
                "unassigned Pickle must not print: {papers:?}"
            );
            assert!(papers.iter().all(|t| t.contains("KOT") && t.contains("D1")), "{papers:?}");
            assert!(
                jobs.iter().all(|j| !j.text.contains('₹') && !j.text.contains("45.00") && !j.text.contains("30.00")),
                "no prices"
            );
            store.set_kot_auto_print(false).unwrap();
            assert_eq!(print_sent_kots(&store, &ids), None);
            assert!(crate::print_share::take_captured().is_empty());
        });
        let _ = std::fs::remove_file(path);
    }

    /// Stops a test's Server when dropped — also when an assertion fails,
    /// so a failing test fails instead of hanging.
    struct StopOnDrop<'a>(&'a AtomicBool);

    impl Drop for StopOnDrop<'_> {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }

    /// A busy restaurant's year (30 000 bills, 2 000 customers with khata
    /// history) still syncs to a device in a blink. Before the indexes a
    /// pull took seconds per device; `hot_lookups_use_an_index_never_a_scan_of_every_row`
    /// is the exact guard, this the end-to-end check.
    #[test]
    fn a_busy_years_books_still_sync_quickly() {
        let path = crate::test_dirs::run_root().join(format!("khaynjo-year-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        store.seed_busy_books_for_test(200, 150, 2000);
        let started = Instant::now();
        let (json, rev) = snapshot_json(&store).unwrap();
        let took = started.elapsed();
        assert!(took < Duration::from_millis(1500), "one pull took {took:?}");
        // Over the Wi‑Fi it travels gzipped: a fraction of the size.
        let small = gzipped(json.as_bytes()).unwrap();
        assert!(small.len() * 4 < json.len(), "{} → {} bytes", json.len(), small.len());
        // The same books, the same revision; a device holding it gets 304.
        assert_eq!(snapshot_json(&store).unwrap().1, rev);
        assert_eq!(sync_reply(&store, Some(&rev)).unwrap().status, 304);
        let _ = std::fs::remove_file(path);
    }

    /// Client sync carries the shop mark key; a second Server clears the
    /// previous shop's branding on re-pair.
    #[test]
    fn snapshot_carries_venue_icon_and_repair_clears_other_shop() {
        let (path, store, _) = lan_shop();
        store.set_venue_icon_key(Some("custom:venue_icon.webp")).unwrap();
        let brand = store.brand_images_dir().unwrap();
        std::fs::write(brand.join("venue_icon.webp"), b"webp-a").unwrap();
        let snap = build_snapshot(&store).unwrap();
        assert_eq!(snap.venue_icon_key, "custom:venue_icon.webp");

        let device_path =
            crate::test_dirs::run_root().join(format!("khaynjo-device-logo-{}.sqlite3", new_id()));
        let device = Store::open_path(&device_path).unwrap();
        // Seed a leftover logo from a prior shop, then pair to this Server.
        device.set_paired_server_id("server-old").unwrap();
        let client_brand = device.brand_images_dir().unwrap().join("venue_icon.webp");
        std::fs::write(&client_brand, b"old-shop").unwrap();
        device.set_venue_icon_key(Some("custom:venue_icon.webp")).unwrap();

        let mut for_a = snap.clone();
        for_a.server_id = "server-a".into();
        apply_snapshot(&device, &for_a).unwrap();
        device.set_paired_server_id("server-a").unwrap();
        assert_eq!(
            device.venue_icon_key().unwrap().as_deref(),
            Some("custom:venue_icon.webp")
        );
        assert!(
            !client_brand.is_file(),
            "prepare must drop the previous shop's logo file"
        );

        let mut other = for_a.clone();
        other.server_id = "server-b".into();
        other.venue_title = "Other shop".into();
        other.venue_icon_key.clear();
        std::fs::write(&client_brand, b"should-go").unwrap();
        apply_snapshot(&device, &other).unwrap();
        assert!(device.venue_icon_key().unwrap().is_none());
        assert_eq!(device.venue_title().unwrap(), "Other shop");
        assert!(
            !client_brand.is_file(),
            "previous shop logo must not linger"
        );
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(device_path);
        let _ = std::fs::remove_dir_all(brand);
        let _ = std::fs::remove_dir_all(device.brand_images_dir().unwrap());
    }

    /// Client Order must show the Server's kitchens — never only
    /// "Kitchen (no station)" while dishes still carry a station id.
    #[test]
    fn client_sync_carries_kitchen_stations_and_dish_routing() {
        let (path, store, _) = lan_shop();
        let tandoor = store.add_station("Tandoor").unwrap();
        let cold = store.add_station("Cold").unwrap();
        store
            .set_station_picker_enabled(&cold.id, false, &store.list_staff().unwrap()[0])
            .unwrap();
        let mut naan = Product::new_basic(new_id(), "Butter Naan", Money::from_rupees(45));
        naan.station_id = tandoor.id.clone();
        store.upsert_product(&naan).unwrap();

        let snap = build_snapshot(&store).unwrap();
        assert_eq!(snap.stations.len(), 2, "snapshot must list every kitchen");
        assert!(
            snap.products.iter().any(|p| p.name == "Butter Naan" && p.station_id == tandoor.id),
            "snapshot must keep dish → station"
        );

        let device_path =
            crate::test_dirs::run_root().join(format!("khaynjo-client-stations-{}.sqlite3", new_id()));
        let device = Store::open_path(&device_path).unwrap();
        device.prepare_as_client_terminal().unwrap();
        apply_snapshot(&device, &snap).unwrap();

        let stations = device.list_stations().unwrap();
        assert_eq!(
            stations.len(),
            2,
            "Client cache must keep Server kitchens, got {stations:?}"
        );
        assert!(stations.iter().any(|s| s.id == tandoor.id && s.name == "Tandoor"));
        assert!(stations.iter().any(|s| s.id == cold.id && s.name == "Cold" && !s.picker_enabled));
        let picker = device.list_picker_stations().unwrap();
        assert_eq!(
            picker.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["Tandoor"],
            "Order multi-check shows picker-on kitchens only"
        );
        let dish = device
            .list_products(false)
            .unwrap()
            .into_iter()
            .find(|p| p.name == "Butter Naan")
            .expect("synced dish");
        assert_eq!(dish.station_id, tandoor.id, "Client menu must keep station routing");

        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(device_path);
    }

    /// A snapshot lands whole or not at all: one that fails partway (here a
    /// damaged table list) leaves the device's books as they were — never a
    /// menu half replaced.
    #[test]
    fn a_snapshot_lands_whole_or_not_at_all() {
        let (path, store, _) = lan_shop();
        let device_path = crate::test_dirs::run_root().join(format!("khaynjo-device-{}.sqlite3", new_id()));
        let device = Store::open_path(&device_path).unwrap();
        let first = build_snapshot(&store).unwrap();
        apply_snapshot(&device, &first).unwrap();
        let mut broken = first.clone();
        broken.products.push(Product::new_basic(new_id(), "Chaas", Money::from_rupees(30)));
        let twin = broken.tables[0].clone();
        broken.tables.push(twin);
        assert!(apply_snapshot(&device, &broken).is_err(), "the same table twice cannot be written");
        let menu: Vec<_> = device.list_products(false).unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(menu, ["Thali"], "the menu is still the last whole snapshot's");
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(device_path);
    }

    /// The shop's real door: a Server on a spare port and eight devices
    /// pairing, signing in, sending KOTs and payments (each twice, as after
    /// a lost reply) and pulling the books at the same time, over real
    /// sockets — HTTP framing, gzip, 304 and `/wait` included. Every write
    /// lands exactly once.
    #[test]
    fn eight_devices_over_real_sockets_lose_and_double_nothing() {
        const DEVICES: usize = 8;
        const EACH: usize = 6;
        let (path, store, _) = lan_shop();
        // Enough customers that the books are worth gzipping.
        for i in 0..300 {
            store.find_or_create_customer(&format!("Guest {i}")).unwrap();
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let running = AtomicBool::new(true);
        let code = store.pairing_code().unwrap();
        // A manager: takes orders and payments (a waiter may not take payment).
        let mona = staff_id(&store, "Mona");
        std::thread::scope(|s| {
            let db = path.clone();
            let running = &running;
            s.spawn(move || serve(listener, db, &|| running.load(Ordering::SeqCst)).unwrap());
            let _stop = StopOnDrop(running);
            let devices: Vec<_> = (0..DEVICES)
                .map(|d| {
                    let (base, code, mona) = (base.clone(), code.clone(), mona.clone());
                    s.spawn(move || {
                        let (mut link, snap) =
                            client_pair(
                                &base,
                                &code,
                                &format!("Tablet {d}"),
                                &format!("tablet-{d}"),
                                None,
                            )
                            .unwrap();
                        assert!(!snap.rev.is_empty() && !link.server_id.is_empty());
                        link.session = client_login(&link, Some(&mona), "9999").unwrap().session;
                        let thali = snap.products.iter().find(|p| p.name == "Thali").unwrap().clone();
                        let mut cart = Cart::default();
                        cart.add_or_bump(&thali);
                        for i in 0..EACH {
                            let (route, body) = if i % 2 == 0 {
                                let kot = RemoteKotRequest {
                                    draft: cart.to_kot_draft().unwrap(),
                                    table_name: Some("D1".into()),
                                    table_id: None,
                                };
                                ("/kot", serde_json::to_string(&kot).unwrap())
                            } else {
                                let sale = RemoteSaleRequest {
                                    draft: cart.to_sale_draft().unwrap(),
                                    pay: "cash".into(),
                                    customer_id: None,
                                    customer_name: None,
                                    table_name: None,
                                    table_id: None,
                                    payments: Vec::new(),
                                    tendered_paise: 0,
                                    tip_paise: 0,
                                    redeem_loyalty_points: 0,
                                    redeem_wallet_paise: 0,
                                    redeem_voucher_code: String::new(),
                                    redeem_voucher_paise: 0,
                                    counter_draft_id: None,
                                    customer_phone: String::new(),
                                    whatsapp_bill: false,
                                    sms_bill: false,
                                };
                                ("/sale", serde_json::to_string(&sale).unwrap())
                            };
                            let id = format!("device{d}-{i}");
                            let first = client_send(&link, route, &body, &id).unwrap();
                            // The reply was "lost": the same request again.
                            assert_eq!(client_send(&link, route, &body, &id).unwrap(), first);
                        }
                        assert!(client_sync(&link, "").unwrap().is_some());
                        link
                    })
                })
                .collect();
            let links: Vec<Link> = devices.into_iter().map(|h| h.join().unwrap()).collect();

            let books = Store::open_path(&path).unwrap();
            assert_eq!(books.recent_sales(1000).unwrap().len(), DEVICES * EACH / 2, "each payment once");
            let kots = books.list_audit(1000).unwrap().into_iter().filter(|a| a.action == "kot.send").count();
            assert_eq!(kots, DEVICES * EACH / 2, "each KOT once");
            assert_eq!(books.list_lan_devices().unwrap().len(), DEVICES);

            // Nothing changes now: a device holding the latest books gets
            // 304, and a wait is held open until it runs out.
            let latest = client_sync(&links[0], "").unwrap().unwrap();
            assert!(client_sync(&links[1], &latest.rev).unwrap().is_none(), "unchanged books: 304");
            let started = Instant::now();
            assert_eq!(client_wait(&links[2], &latest.rev, 1).unwrap(), latest.rev);
            assert!(started.elapsed() >= Duration::from_millis(900), "held open while nothing changed");

            // Big replies travel gzipped to a device that reads gzip.
            let mut raw = TcpStream::connect(addr).unwrap();
            write!(raw, "GET /sync HTTP/1.1\r\nHost: shop\r\n{HEADER_DEVICE}: {}\r\nAccept-Encoding: gzip\r\n\r\n", links[0].device)
                .unwrap();
            let mut reply = Vec::new();
            raw.read_to_end(&mut reply).unwrap();
            let head = String::from_utf8_lossy(&reply[..reply.windows(4).position(|w| w == b"\r\n\r\n").unwrap()]).to_string();
            assert!(head.starts_with("HTTP/1.1 200") && head.contains("Content-Encoding: gzip"), "{head}");
        });
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// What a screen shows is the shop's settings and the person's role —
    /// never which device it is (owner, 2026-11-14). A Client kept its own
    /// defaults: GST wording, Tax invoice, UPI/Card/Credit/Split and every
    /// sidebar item the shop had hidden showed on the Owner's tablet.
    #[test]
    fn a_client_shows_the_shops_settings_not_its_own_defaults() {
        let (path, store, _) = lan_shop();
        let owner = store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap();
        // Any new shop: no GST wording and no Tax invoice until the Owner asks.
        assert!(!store.show_tax_chrome().unwrap());
        assert!(!store.show_tax_invoice().unwrap());
        store.set_pay_methods_csv("cash").unwrap();
        store.set_nav_hidden_csv("books,buy,menu,reports").unwrap();
        store.set_nav_order_csv("floor,pos").unwrap();
        store.apply_books_op(crate::books_op::BooksOp::SetCurrency { code: "USD".into() }, &owner).unwrap();

        let device_path = crate::test_dirs::run_root().join(format!("khaynjo-client-prefs-{}.sqlite3", new_id()));
        let device = Store::open_path(&device_path).unwrap();
        device.prepare_as_client_terminal().unwrap();
        // The tablet's own copy: every pay chip, nothing hidden, its own zoom.
        assert_eq!(device.pay_methods_csv().unwrap(), "cash,upi,card,credit,split");
        device.set_floor_zoom(1.4).unwrap();
        apply_snapshot(&device, &build_snapshot(&store).unwrap()).unwrap();
        assert!(!device.show_tax_chrome().unwrap());
        assert!(!device.show_tax_invoice().unwrap());
        assert_eq!(device.pay_methods_csv().unwrap(), "cash");
        assert_eq!(device.nav_hidden_csv().unwrap().as_deref(), Some("books,buy,menu,reports"));
        assert_eq!(device.nav_order_csv().unwrap().as_deref(), Some("floor,pos"));
        assert_eq!(device.locale_settings().unwrap().currency, "USD");

        // The Owner turns GST wording and Tax invoice on, shows every sidebar
        // item and goes back to the default order: the tablet follows.
        store.set_show_tax_chrome(true).unwrap();
        store.set_show_tax_invoice(true).unwrap();
        store.set_pay_methods_csv("cash,upi").unwrap();
        store.set_nav_hidden_csv("").unwrap();
        store.meta_set_for_test("ui_nav_order", None);
        apply_snapshot(&device, &build_snapshot(&store).unwrap()).unwrap();
        assert!(device.show_tax_chrome().unwrap());
        assert!(device.show_tax_invoice().unwrap());
        assert_eq!(device.pay_methods_csv().unwrap(), "cash,upi");
        assert_eq!(device.nav_hidden_csv().unwrap().as_deref(), Some(""));
        assert_eq!(device.nav_order_csv().unwrap(), None, "a setting the shop never made is not kept");
        // This device's own view stays its own.
        assert!((device.floor_zoom() - 1.4).abs() < 1e-9);

        // A Client asks the shop to change the sidebar; a waiter may not.
        let wasim = store.list_staff().unwrap().into_iter().find(|s| s.name == "Wasim").unwrap();
        let op = |hidden: &str| crate::books_op::BooksOp::SetNavLayout { hidden: hidden.into(), order: "pos,floor".into() };
        assert!(store.apply_books_op(op("kitchen"), &wasim).is_err());
        store.apply_books_op(op("kitchen"), &owner).unwrap();
        assert_eq!(store.nav_hidden_csv().unwrap().as_deref(), Some("kitchen"));
        assert_eq!(store.nav_order_csv().unwrap().as_deref(), Some("pos,floor"));
        drop(device);
        let _ = std::fs::remove_file(device_path);
        let _ = std::fs::remove_file(path);
    }

    /// The live socket is live both ways while it sits idle. Each side used
    /// to block in a read for up to half a minute and only then send what
    /// was waiting: a tablet's KOT sat until the Server next spoke (up to
    /// ~25 s — owner, 2026-11-14: "the print was instantaneous, now it takes
    /// more than 5 seconds"), and the Server's news sat until the tablet
    /// spoke. Measured over real sockets, after the link has gone quiet.
    #[test]
    fn the_live_socket_carries_a_kot_and_the_news_at_once() {
        use std::sync::mpsc;
        let (path, store, _) = lan_shop();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let running = AtomicBool::new(true);
        let code = store.pairing_code().unwrap();
        let mona = staff_id(&store, "Mona");
        std::thread::scope(|s| {
            let db = path.clone();
            let running = &running;
            s.spawn(move || serve(listener, db, &|| running.load(Ordering::SeqCst)).unwrap());
            let _stop = StopOnDrop(running);
            let (mut link, snap) = client_pair(&base, &code, "Tablet", "tablet-ws", None).unwrap();
            link.session = client_login(&link, Some(&mona), "9999").unwrap().session;
            let thali = snap.products.iter().find(|p| p.name == "Thali").unwrap().clone();
            let mut cart = Cart::default();
            cart.add_or_bump(&thali);
            let kot = serde_json::to_string(&RemoteKotRequest {
                draft: cart.to_kot_draft().unwrap(),
                table_name: Some("D1".into()),
                table_id: None,
            })
            .unwrap();
            let (out_tx, out_rx) = mpsc::sync_channel::<String>(8);
            let (heard_tx, heard_rx) = mpsc::channel::<&'static str>();
            let (answer_tx, answer_rx) = mpsc::channel::<(String, bool)>();
            let watch = link.clone();
            // Not scoped: the loop runs until its socket closes.
            std::thread::spawn(move || {
                let up = heard_tx.clone();
                let _ = crate::lan_ws::client_watch_loop(
                    &watch,
                    0,
                    "",
                    |_| {
                        let _ = heard_tx.send("delta");
                        Ok(())
                    },
                    |_, _| {
                        let _ = up.send("up");
                    },
                    |id, ok, _| {
                        let _ = answer_tx.send((id.to_string(), ok));
                    },
                    &out_rx,
                );
            });
            assert_eq!(heard_rx.recv_timeout(Duration::from_secs(5)).unwrap(), "up");
            // Both loops are now waiting on a quiet socket — a waiter
            // tapping Send KOT on an idle tablet.
            std::thread::sleep(Duration::from_millis(1500));
            while heard_rx.try_recv().is_ok() {}
            let sent = Instant::now();
            out_tx
                .send(crate::lan_ws::outbox_frame("ws-kot-1", "/kot", &kot, "ws-kot-1", &link.session))
                .unwrap();
            let (id, ok) = answer_rx.recv_timeout(Duration::from_secs(40)).unwrap();
            let took = sent.elapsed();
            assert_eq!((id.as_str(), ok), ("ws-kot-1", true));
            assert!(took < Duration::from_secs(1), "KOT answered after {took:?}");
            // The KOT changed the books: the Server's news follows at once.
            assert_eq!(heard_rx.recv_timeout(Duration::from_secs(40)).unwrap(), "delta");
            assert!(sent.elapsed() < Duration::from_secs(1), "news after {:?}", sent.elapsed());

            // Quiet again, then another device's write: the news is pushed
            // to this tablet without waiting for it to speak first.
            std::thread::sleep(Duration::from_millis(1500));
            while heard_rx.try_recv().is_ok() {}
            let other = client_pair(&base, &code, "Phone", "phone-ws", None).unwrap().0;
            let mut other = other;
            other.session = client_login(&other, Some(&mona), "9999").unwrap().session;
            let wrote = Instant::now();
            client_send(&other, "/kot", &kot, "ws-kot-2").unwrap();
            assert_eq!(heard_rx.recv_timeout(Duration::from_secs(40)).unwrap(), "delta");
            assert!(wrote.elapsed() < Duration::from_secs(1), "news after {:?}", wrote.elapsed());
            drop(out_tx);
        });
        let _ = crate::print_share::take_captured();
        let _ = std::fs::remove_file(path);
    }

    /// A router that drops broadcasts still lets the scan through: knocking
    /// on each address finds the Server, with its id.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_scan_finds_a_server_that_hears_no_broadcasts() {
        let (path, store, _) = lan_shop();
        // On Linux all of 127.0.0.0/8 is this machine: a small "Wi‑Fi".
        let listener = TcpListener::bind("127.0.0.77:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let running = AtomicBool::new(true);
        std::thread::scope(|s| {
            let db = path.clone();
            let running = &running;
            s.spawn(move || serve(listener, db, &|| running.load(Ordering::SeqCst)).unwrap());
            let _stop = StopOnDrop(running);
            let addrs = (70..=85).map(|h| SocketAddr::from(([127, 0, 0, h], port))).collect();
            let found = scan_for_servers(addrs);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].host, format!("127.0.0.77:{port}"));
            assert_eq!(found[0].server_id, store.lan_server_id().unwrap());
            // An unnamed restaurant is listed by the business name it saved, if any.
            assert_eq!(found[0].venue, store.listing_name().unwrap());
        });
        let _ = std::fs::remove_file(path);
    }
}
