//! Local SMS Gateway (shop SIM on Wi-Fi) — queue first.
//!
//! Pairing stores the phone's base URL and app token in `sms_gateway.json`
//! beside the open shop's books (one file per shop; not inside the SQLite
//! backup). The counter never waits on discover, pair, or send: a missing
//! gateway leaves `notify_outbox` rows `queued`.
//!
//! A row's life: `queued` (ours) → handed to the phone, whose message id and
//! the time go into the row's payload → the phone's own status, asked for
//! until the message is through the radio (`submitted`) or refused
//! (`failed`). The gateway does not report `delivered` yet (Wadhu
//! `apps/wadhu-sms-gateway/docs/PLAN.md`: "Delivery reports … Not yet"), so a
//! `submitted` row is asked about only for [`REPORT_WINDOW_SECS`] after the
//! handoff and then left as it is. Sent rows must never hold up new ones: the
//! worker takes rows to hand over, rows in flight and rows waiting for a
//! report as three separate lots (`Store::list_sms_work`).
//!
//! See `docs/SMS_MESSAGING.md` and Wadhu `docs/LOCAL_SMS.md`.

use crate::locks::Mutex;
use crate::notify::NotifyOutboxRow;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use wadhu_sms_client::{AcceptRequest, Client, ClientError};

/// Label sent to SMS Gateway → Allow a new app.
pub const APP_LABEL: &str = "Khaynjo";

/// Sidecar beside `<shop>.sqlite3`. Mode `0600` on Unix. Never copied by
/// `VACUUM INTO` backups.
pub const PAIR_FILE: &str = "sms_gateway.json";

/// Rows of each lot one pass takes: to hand over, in flight on the phone,
/// sent and waiting for a delivery report.
pub const PASS_LIMIT: i64 = 20;

/// How long after the handoff a `submitted` row is still asked about.
pub const REPORT_WINDOW_SECS: i64 = 120;

const WAKE_SLICE: Duration = Duration::from_secs(1);
const WAKE_SLICES: u32 = 8;

/// Saved Allow-pair for this shop.
#[derive(Clone, PartialEq, Eq)]
pub struct GatewayPair {
    pub base_url: String,
    pub token: String,
}

/// What Settings may show. The token stays in the sidecar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmsGatewayView {
    pub paired: bool,
    pub base_url: String,
    /// What is wrong with the paired phone, if the last pass that asked it
    /// something found anything.
    pub trouble: Option<PhoneTrouble>,
}

/// How the paired phone answered the last call of a pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneAnswer {
    /// Nothing was asked (no SMS waiting).
    #[default]
    NotAsked,
    /// It answered (a send, a status, or a "no" for one message).
    Answered,
    /// Nothing answered: off, asleep, off the Wi-Fi, or at a new address.
    Silent,
    /// It answered that this till is not allowed (401 / 403): SMS Gateway
    /// was reinstalled or this app was removed there. Only pairing again helps.
    Refused,
}

/// What the SMS panel says is wrong with the paired phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneTrouble {
    /// Silent on every pass since `since` (unix seconds).
    NotAnswering { since: i64 },
    /// It refused this till: pair again.
    Refused,
}

/// Silence this long, with SMS waiting, is said once as a toast.
pub const LONG_SILENCE_SECS: i64 = 15 * 60;

/// What a pass changed for the owner (`note_phone`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhoneNews {
    /// The panel's line changed: paint it again if it is open.
    pub repaint: bool,
    /// Say this once as a toast.
    pub tell: Option<PhoneTrouble>,
}

/// The paired phone's trouble for one shop, and whether a toast said it.
fn trouble_slot() -> &'static Mutex<Option<(PathBuf, PhoneTrouble, bool)>> {
    static SLOT: Mutex<Option<(PathBuf, PhoneTrouble, bool)>> = Mutex::new(None);
    &SLOT
}

/// Remember how the phone answered a pass for the shop at `path`. Settings
/// said "Paired" while every bill SMS waited for a phone that had moved to
/// another address or no longer took this till: the panel now says what is
/// wrong, and a toast says it once — at once for a refusal, after
/// [`LONG_SILENCE_SECS`] of silence.
pub fn note_phone(path: &Path, answer: PhoneAnswer, now: i64) -> PhoneNews {
    let mut slot = trouble_slot().lock().unwrap();
    let before = slot.clone();
    let mine = before.as_ref().filter(|(p, _, _)| p == path);
    let next = match answer {
        PhoneAnswer::NotAsked => return PhoneNews::default(),
        PhoneAnswer::Answered => None,
        PhoneAnswer::Silent => {
            let (since, told) = match mine {
                Some((_, PhoneTrouble::NotAnswering { since }, told)) => (*since, *told),
                _ => (now, false),
            };
            Some((path.to_path_buf(), PhoneTrouble::NotAnswering { since }, told))
        }
        PhoneAnswer::Refused => {
            let told = matches!(mine, Some((_, PhoneTrouble::Refused, true)));
            Some((path.to_path_buf(), PhoneTrouble::Refused, told))
        }
    };
    let mut news = PhoneNews::default();
    let next = next.map(|(p, trouble, told)| {
        let due = match trouble {
            PhoneTrouble::Refused => true,
            PhoneTrouble::NotAnswering { since } => now - since >= LONG_SILENCE_SECS,
        };
        if due && !told {
            news.tell = Some(trouble);
        }
        (p, trouble, told || due)
    });
    if answer == PhoneAnswer::Answered && mine.is_none() {
        return news;
    }
    news.repaint = next.as_ref().map(|(_, t, _)| *t) != mine.map(|(_, t, _)| *t);
    *slot = next;
    news
}

/// Forget what was wrong with the phone of the shop at `path` (it was
/// paired again or forgotten).
fn forget_trouble(path: &Path) {
    let mut slot = trouble_slot().lock().unwrap();
    if slot.as_ref().is_some_and(|(p, _, _)| p == path) {
        *slot = None;
    }
}

fn trouble_for(path: &Path) -> Option<PhoneTrouble> {
    trouble_slot().lock().unwrap().as_ref().filter(|(p, _, _)| p == path).map(|(_, t, _)| *t)
}

/// What the watch thread found since the UI last asked: the panel to paint
/// again, and a toast. UI thread only.
pub fn take_phone_news() -> PhoneNews {
    std::mem::take(&mut *phone_news().lock().unwrap())
}

fn phone_news() -> &'static Mutex<PhoneNews> {
    static NEWS: Mutex<PhoneNews> = Mutex::new(PhoneNews { repaint: false, tell: None });
    &NEWS
}

#[derive(Serialize, Deserialize)]
struct PairFile {
    base_url: String,
    token: String,
}

/// One gateway message, after accept or a status poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayMessage {
    pub id: String,
    pub status: String,
    pub error: Option<String>,
}

/// Why a send or poll did not settle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmsSendError {
    /// Wi-Fi / gateway down / auth. The row keeps its status and is tried
    /// again later; the rest of this pass is given up (the phone is not
    /// answering — one failed call a pass, not twenty).
    Transient(String),
    /// The gateway rejected this message. The row is `failed` and is not
    /// sent again.
    Rejected(String),
    /// The paired phone has no record of the message asked about (another
    /// phone was paired since, or its outbox was cleared). Whether it went
    /// out is not known and it is not sent again: `indeterminate`.
    NotFound(String),
    /// The phone refused this till (401 / 403). As `Transient` for the row
    /// (it waits), but only pairing again helps (`PhoneAnswer::Refused`).
    PairingRefused(String),
}

impl SmsSendError {
    pub fn message(&self) -> &str {
        match self {
            Self::Transient(s) | Self::Rejected(s) | Self::NotFound(s) | Self::PairingRefused(s) => s,
        }
    }
}

/// What the drain should do with one outbox row. No I/O.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Not an SMS row, or already settled.
    Skip,
    /// Cannot send (no phone or no text). Mark `failed`.
    LocalFail(String),
    /// `POST /v1/messages` with this idempotency key (the outbox row id).
    Accept { to: String, body: String, key: String },
    /// `GET /v1/messages/{id}` — already handed to the gateway.
    Poll { gateway_id: String },
}

/// Fields written back onto `notify_outbox`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutboxWrite {
    pub status: String,
    pub last_error: String,
    pub payload_json: String,
}

/// Counts from one drain pass (a test / log aid; the counter does not wait
/// on them).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrainSummary {
    pub accepted: u32,
    pub polled: u32,
    pub left_queued: u32,
    pub failed: u32,
    pub delivered: u32,
    /// How the phone answered the pass's last call.
    pub phone: PhoneAnswer,
}

/// How the phone answered one call.
fn phone_answer<T>(answer: &Result<T, SmsSendError>) -> PhoneAnswer {
    match answer {
        Ok(_) | Err(SmsSendError::Rejected(_)) | Err(SmsSendError::NotFound(_)) => PhoneAnswer::Answered,
        Err(SmsSendError::Transient(_)) => PhoneAnswer::Silent,
        Err(SmsSendError::PairingRefused(_)) => PhoneAnswer::Refused,
    }
}

/// Gateway calls used by the drain. The live LAN client implements this;
/// tests supply a fake.
pub trait SmsTransport {
    fn accept(&self, to: &str, body: &str, idempotency_key: &str) -> Result<GatewayMessage, SmsSendError>;
    fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError>;
}

/// Live phone on the shop Wi-Fi.
pub struct LanGateway {
    client: Client,
}

impl LanGateway {
    /// Discover + 6-digit Allow code. Blocks on the network — call off the UI thread.
    ///
    /// A failure comes back as a text key (`pair_error_key`) for the screen to
    /// translate; the client's own English detail goes to the diagnostics log.
    pub fn pair_with_code(code: &str) -> Result<Self, String> {
        let client = wadhu_sms_client::discover::discover(Duration::from_secs(2))
            .and_then(|found| {
                let bases: Vec<String> = found.into_iter().map(|g| g.base_url).collect();
                pair_first_accepting(&bases, |base| Client::pair(base, code, APP_LABEL))
            })
            .map_err(|e| {
                crate::diag::warn(crate::diag::Cat::Lan, "sms_pair", e.user_message());
                pair_error_key(&e).to_string()
            })?;
        Ok(Self { client })
    }

    pub fn from_saved(pair: &GatewayPair) -> Self {
        Self {
            client: Client::new(&pair.base_url, &pair.token),
        }
    }

    pub fn saved_pair(&self) -> GatewayPair {
        GatewayPair {
            base_url: self.client.base_url().to_string(),
            token: self.client.token().to_string(),
        }
    }
}

impl SmsTransport for LanGateway {
    fn accept(&self, to: &str, body: &str, idempotency_key: &str) -> Result<GatewayMessage, SmsSendError> {
        match self.client.accept(&AcceptRequest {
            to: to.to_string(),
            body: body.to_string(),
            idempotency_key: Some(idempotency_key.to_string()),
        }) {
            Ok(m) => Ok(GatewayMessage {
                id: m.id,
                status: m.status,
                error: m.error,
            }),
            Err(e) => Err(send_error_from_client(&e)),
        }
    }

    fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
        match self.client.get_message(id) {
            Ok(m) => Ok(GatewayMessage {
                id: m.id,
                status: m.status,
                error: m.error,
            }),
            Err(e) => Err(poll_error_from_client(&e)),
        }
    }
}

/// Try the Allow code on every gateway that answered. One phone shows the
/// code, so the code picks the phone — the person is not asked to switch the
/// others off (the client crate's `connect_on_lan` gives up when more than one
/// answers; a gateway on this same computer answers on both its addresses and
/// could never be paired). The first that accepts wins. If none does, a
/// refusal from a phone outranks one that could not be reached.
pub fn pair_first_accepting<T>(
    bases: &[String],
    mut try_pair: impl FnMut(&str) -> Result<T, ClientError>,
) -> Result<T, ClientError> {
    let mut reason: Option<ClientError> = None;
    for base in bases {
        match try_pair(base) {
            Ok(paired) => return Ok(paired),
            Err(e) => {
                let refused = matches!(e, ClientError::Api { .. });
                if refused || !matches!(reason, Some(ClientError::Api { .. })) {
                    reason = Some(e);
                }
            }
        }
    }
    Err(reason.unwrap_or_else(|| ClientError::Io("no SMS Gateway answered".into())))
}

/// Why pairing failed, as a text key every language pack has — the client
/// crate words its errors in English only, and that line reached the screen
/// ("Network error — No SMS Gateway found on this Wi‑Fi …").
pub fn pair_error_key(err: &ClientError) -> &'static str {
    match err {
        // The phone answered and said no: a wrong or expired Allow code.
        ClientError::Api { .. } => "sms_local_bad_code",
        // Nothing answered on this Wi-Fi: still no phone paired.
        ClientError::Io(_) | ClientError::BadUrl(_) | ClientError::Unsupported(_) => {
            "sms_local_unpaired"
        }
    }
}

/// Map a Wadhu client error. `400` rejects this message; `401` / `403`
/// say the phone no longer takes this till; everything else stays
/// retryable so a down phone does not fail the queue. Only a `400` fails a
/// row: the others keep it waiting.
pub fn send_error_from_client(err: &ClientError) -> SmsSendError {
    match err {
        ClientError::Api { status, .. } if *status == 400 => SmsSendError::Rejected(err.user_message()),
        ClientError::Api { status, .. } if matches!(*status, 401 | 403) => {
            SmsSendError::PairingRefused(err.user_message())
        }
        _ => SmsSendError::Transient(err.user_message()),
    }
}

/// As [`send_error_from_client`], for a status poll: `404` means this phone
/// does not know the message.
pub fn poll_error_from_client(err: &ClientError) -> SmsSendError {
    match err {
        ClientError::Api { status, .. } if *status == 404 => {
            SmsSendError::NotFound("The paired phone has no record of this message".into())
        }
        _ => send_error_from_client(err),
    }
}

/// Digits only, exactly six. Spaces around a code from the phone are fine.
pub fn normalize_allow_code(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    (digits.len() == 6).then_some(digits)
}

pub fn pair_path(db_path: &Path) -> PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(PAIR_FILE)
}

pub fn load_pair(db_path: &Path) -> Option<GatewayPair> {
    let raw = fs::read_to_string(pair_path(db_path)).ok()?;
    let file: PairFile = serde_json::from_str(&raw).ok()?;
    let base_url = file.base_url.trim().trim_end_matches('/').to_string();
    let token = file.token.trim().to_string();
    if base_url.is_empty() || token.is_empty() {
        return None;
    }
    Some(GatewayPair { base_url, token })
}

pub fn view(db_path: &Path) -> SmsGatewayView {
    match load_pair(db_path) {
        Some(p) => SmsGatewayView {
            paired: true,
            base_url: p.base_url,
            trouble: trouble_for(db_path),
        },
        None => SmsGatewayView {
            paired: false,
            base_url: String::new(),
            trouble: None,
        },
    }
}

/// Write the pairing beside the books. The folder is the shop's own and is
/// never made here: a shop removed a moment ago must not come back as a
/// folder holding a phone token.
pub fn save_pair(db_path: &Path, pair: &GatewayPair) -> Result<(), String> {
    let base_url = pair.base_url.trim().trim_end_matches('/').to_string();
    let token = pair.token.trim().to_string();
    if base_url.is_empty() || token.is_empty() {
        return Err("Gateway address or token is empty".into());
    }
    let path = pair_path(db_path);
    let raw = serde_json::to_string(&PairFile { base_url, token }).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &raw).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    forget_trouble(db_path);
    Ok(())
}

pub fn clear_pair(db_path: &Path) {
    let _ = fs::remove_file(pair_path(db_path));
    forget_trouble(db_path);
}

pub fn is_sms_channel(channel: &str) -> bool {
    matches!(channel, "sms" | "whatsapp_or_sms")
}

/// Nothing more will be asked or sent for a row in one of these.
/// `indeterminate` is the phone saying it does not know whether the message
/// went out and will not send it again — neither do we.
pub fn is_settled_status(status: &str) -> bool {
    matches!(
        norm_status(status).as_str(),
        "delivered" | "failed" | "expired" | "cancelled" | "indeterminate"
    )
}

fn norm_status(status: &str) -> String {
    status.trim().to_ascii_lowercase()
}

/// Human text from an outbox payload. JSON `message` wins; a bare string is
/// kept; a JSON object with no message is empty (do not SMS the raw JSON).
pub fn message_text(payload: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(payload) {
        Ok(v) => v
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        Err(_) => {
            let t = payload.trim();
            if t.starts_with('{') {
                String::new()
            } else {
                t.to_string()
            }
        }
    }
}

pub fn gateway_id(payload: &str) -> Option<String> {
    let v = serde_json::from_str::<serde_json::Value>(payload).ok()?;
    let id = v.get("sms_gateway_id")?.as_str()?.trim().to_string();
    (!id.is_empty()).then_some(id)
}

/// When the row was handed to the phone (Unix seconds), if it was.
pub fn handed_at(payload: &str) -> Option<i64> {
    let v = serde_json::from_str::<serde_json::Value>(payload).ok()?;
    v.get("sms_handed_at")?.as_i64()
}

/// The payload once the phone took the message: its id there, and when.
/// `store_sms.rs` tells rows apart by the `"sms_gateway_id"` key, so keep
/// that spelling.
pub fn with_handoff(payload: &str, id: &str, now: i64) -> String {
    let mut v = serde_json::from_str::<serde_json::Value>(payload).unwrap_or_else(|_| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({ "message": payload });
    }
    if let Some(obj) = v.as_object_mut() {
        obj.insert("sms_gateway_id".into(), serde_json::Value::String(id.to_string()));
        obj.insert("sms_handed_at".into(), serde_json::Value::from(now));
    }
    v.to_string()
}

fn within_report_window(payload: &str, now: i64) -> bool {
    match handed_at(payload) {
        Some(at) => now >= at && now - at <= REPORT_WINDOW_SECS,
        None => false,
    }
}

/// Seconds since 1970, for the handoff time.
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn plan(row: &NotifyOutboxRow, now: i64) -> Plan {
    if !is_sms_channel(&row.channel) {
        return Plan::Skip;
    }
    let status = norm_status(&row.status);
    match gateway_id(&row.payload_json) {
        // Not handed to a phone yet.
        None => {
            if !matches!(status.as_str(), "" | "queued") {
                return Plan::Skip;
            }
            let to = row.to_addr.trim().to_string();
            let body = message_text(&row.payload_json);
            if to.is_empty() || body.is_empty() {
                return Plan::LocalFail("Missing phone or message".into());
            }
            Plan::Accept {
                to,
                body,
                key: row.id.clone(),
            }
        }
        Some(gateway_id) => match status.as_str() {
            // Waiting in the phone's own queue, or at its radio.
            "" | "queued" | "submitting" => Plan::Poll { gateway_id },
            // Through the radio: a delivery report may still come.
            "submitted" if within_report_window(&row.payload_json, now) => Plan::Poll { gateway_id },
            _ => Plan::Skip,
        },
    }
}

pub fn after_accept(row: &NotifyOutboxRow, result: Result<GatewayMessage, SmsSendError>, now: i64) -> OutboxWrite {
    match result {
        Ok(msg) => {
            let id = msg.id.trim();
            if id.is_empty() {
                return OutboxWrite {
                    status: "queued".into(),
                    last_error: "Gateway did not return a message id".into(),
                    payload_json: row.payload_json.clone(),
                };
            }
            let mut status = norm_status(&msg.status);
            if status.is_empty() {
                status = "queued".into();
            }
            OutboxWrite {
                status,
                last_error: msg.error.unwrap_or_default(),
                payload_json: with_handoff(&row.payload_json, id, now),
            }
        }
        // The accept route has no "not found"; read one as "try again".
        Err(SmsSendError::Transient(e))
        | Err(SmsSendError::NotFound(e))
        | Err(SmsSendError::PairingRefused(e)) => OutboxWrite {
            status: open_or_queued(&row.status),
            last_error: e,
            payload_json: row.payload_json.clone(),
        },
        Err(SmsSendError::Rejected(e)) => OutboxWrite {
            status: "failed".into(),
            last_error: e,
            payload_json: row.payload_json.clone(),
        },
    }
}

pub fn after_poll(row: &NotifyOutboxRow, result: Result<GatewayMessage, SmsSendError>) -> OutboxWrite {
    match result {
        Ok(msg) => {
            let mut status = norm_status(&msg.status);
            if status.is_empty() {
                status = open_or_queued(&row.status);
            }
            OutboxWrite {
                status,
                last_error: msg.error.unwrap_or_default(),
                payload_json: row.payload_json.clone(),
            }
        }
        Err(SmsSendError::Transient(e)) | Err(SmsSendError::PairingRefused(e)) => OutboxWrite {
            status: open_or_queued(&row.status),
            last_error: e,
            payload_json: row.payload_json.clone(),
        },
        Err(SmsSendError::Rejected(e)) => OutboxWrite {
            status: "failed".into(),
            last_error: e,
            payload_json: row.payload_json.clone(),
        },
        Err(SmsSendError::NotFound(e)) => OutboxWrite {
            status: "indeterminate".into(),
            last_error: e,
            payload_json: row.payload_json.clone(),
        },
    }
}

fn open_or_queued(status: &str) -> String {
    let s = norm_status(status);
    if s.is_empty() {
        "queued".into()
    } else {
        s
    }
}

pub fn note_outcome(summary: &mut DrainSummary, status: &str, via_poll: bool) {
    if via_poll {
        summary.polled += 1;
    } else {
        summary.accepted += 1;
    }
    match norm_status(status).as_str() {
        "delivered" => summary.delivered += 1,
        "failed" | "expired" | "cancelled" | "indeterminate" => summary.failed += 1,
        _ => summary.left_queued += 1,
    }
}

/// What a pass finds when it looks again just before handing a row to the
/// phone (`drain_rows`): the list it works from was read at its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handoff {
    /// The same phone is paired and the row still waits: hand it over.
    Go,
    /// The row was handed over, settled or removed since the pass read it
    /// (another pass, a wipe): it is left alone.
    SkipRow,
    /// The phone was forgotten or another one paired, or the shop is no
    /// longer the open one: the pass ends here.
    EndPass,
}

/// One pass over `rows`: plan each, call the phone, hand the answer to
/// `write` (which returns `false` when the shop is no longer the open one —
/// the pass ends there). Before each handoff `before_handoff` looks again
/// ([`Handoff`]). The pass also ends at the first call the phone does not
/// answer; every row keeps its place for the next pass.
pub fn drain_rows(
    rows: Vec<NotifyOutboxRow>,
    transport: &dyn SmsTransport,
    now: i64,
    mut before_handoff: impl FnMut(&NotifyOutboxRow) -> Result<Handoff, String>,
    mut write: impl FnMut(&str, &OutboxWrite) -> Result<bool, String>,
) -> Result<DrainSummary, String> {
    let mut summary = DrainSummary::default();
    for row in rows {
        let (wrote, via_poll, phone_silent) = match plan(&row, now) {
            Plan::Skip => continue,
            Plan::LocalFail(reason) => (
                OutboxWrite {
                    status: "failed".into(),
                    last_error: reason,
                    payload_json: row.payload_json.clone(),
                },
                None,
                false,
            ),
            Plan::Accept { to, body, key } => {
                match before_handoff(&row)? {
                    Handoff::Go => {}
                    Handoff::SkipRow => continue,
                    Handoff::EndPass => break,
                }
                let answer = transport.accept(&to, &body, &key);
                summary.phone = phone_answer(&answer);
                let silent = summary.phone != PhoneAnswer::Answered;
                (after_accept(&row, answer, now), Some(false), silent)
            }
            Plan::Poll { gateway_id } => {
                let answer = transport.poll(&gateway_id);
                summary.phone = phone_answer(&answer);
                let silent = summary.phone != PhoneAnswer::Answered;
                (after_poll(&row, answer), Some(true), silent)
            }
        };
        if !write(&row.id, &wrote)? {
            break;
        }
        match via_poll {
            Some(via_poll) => note_outcome(&mut summary, &wrote.status, via_poll),
            None => summary.failed += 1,
        }
        if phone_silent {
            break;
        }
    }
    Ok(summary)
}

/// Drain the open shop if a phone is paired. No pair → `Ok` and no network.
/// The books are opened only for the two short looks of a pass (read the
/// work, write an answer) and never across a call to the phone; the UI calls
/// this from the watch thread only.
pub fn drain_path(path: &Path) -> Result<DrainSummary, String> {
    let Some(pair) = load_pair(path) else {
        return Ok(DrainSummary::default());
    };
    let gw = LanGateway::from_saved(&pair);
    drain_open_shop(path, &pair, &gw, unix_now())
}

/// [`drain_path`] with the phone and the clock given (tests). `pair`: the
/// pairing read at the start of the pass — before each handoff, under the
/// gate, the pass checks it is still the saved one (Forget phone, or another
/// phone paired, ends the pass) and that the row still waits in the books
/// (a row a wipe removed, or another pass handed over, is left).
pub fn drain_open_shop(
    path: &Path,
    pair: &GatewayPair,
    transport: &dyn SmsTransport,
    now: i64,
) -> Result<DrainSummary, String> {
    let Some(rows) = with_open_shop(path, |store| store.list_sms_work(now))? else {
        return Ok(DrainSummary::default());
    };
    drain_rows(
        rows,
        transport,
        now,
        |row| {
            let look = with_open_shop(path, |store| {
                if load_pair(path).as_ref() != Some(pair) {
                    return Ok(Handoff::EndPass);
                }
                Ok(if store.sms_row_still_to_hand(&row.id)? { Handoff::Go } else { Handoff::SkipRow })
            })?;
            Ok(look.unwrap_or(Handoff::EndPass))
        },
        |id, wrote| Ok(with_open_shop(path, |store| store.write_sms_row(id, wrote))?.is_some()),
    )
}

fn target_slot() -> &'static Mutex<Option<PathBuf>> {
    static SLOT: Mutex<Option<PathBuf>> = Mutex::new(None);
    &SLOT
}

/// Held for each short look at the books by the worker, and while the target
/// is swapped. Once [`watch`] has returned, the worker does not open the shop
/// it was aimed at before, so that shop's files can be deleted (Windows
/// refuses to delete an open file, and an open that came late would make an
/// empty books file where the shop used to be). Never held across a call to
/// the phone.
fn books_gate() -> &'static Mutex<()> {
    static GATE: Mutex<()> = Mutex::new(());
    &GATE
}

/// Run `look` on the books at `path` — only while the worker is still aimed
/// at that shop and its books file exists. `Ok(None)` otherwise.
fn with_open_shop<R>(
    path: &Path,
    look: impl FnOnce(&crate::store::Store) -> Result<R, String>,
) -> Result<Option<R>, String> {
    let _gate = books_gate().lock().unwrap();
    if target_slot().lock().unwrap().as_deref() != Some(path) || !path.is_file() {
        return Ok(None);
    }
    let store = crate::store::Store::open_path(path)?;
    // The counter's own writes come first: give way after a moment and let
    // the next pass try again (nothing is lost — the phone answers a repeat
    // of the same row id with the same message).
    store.sms_worker_patience();
    look(&store).map(Some)
}

fn wake_flag() -> &'static AtomicBool {
    static FLAG: AtomicBool = AtomicBool::new(false);
    &FLAG
}

fn pair_busy() -> &'static AtomicBool {
    static FLAG: AtomicBool = AtomicBool::new(false);
    &FLAG
}

/// The pairing worker is done, and for which shop. `None` inside: that shop
/// was no longer the open one when the phone answered — nothing to say.
type PairAnswer = (PathBuf, Option<Result<String, String>>);

fn pair_slot() -> &'static Mutex<Option<PairAnswer>> {
    static SLOT: Mutex<Option<PairAnswer>> = Mutex::new(None);
    &SLOT
}

fn notify_hook() -> &'static Mutex<Option<fn()>> {
    static HOOK: Mutex<Option<fn()>> = Mutex::new(None);
    &HOOK
}

fn notify_ui() {
    let hook = *notify_hook().lock().unwrap();
    if let Some(hook) = hook {
        hook();
    }
}

/// UI thread registers a wake (Makepad `SignalToUI`) once at startup.
pub fn set_notify(hook: fn()) {
    *notify_hook().lock().unwrap() = Some(hook);
}

/// Point the drain loop at the open shop, or stop it (`None` on Remove /
/// switch away / Client Mode). Waits only for a look at the books that is
/// under way (milliseconds) — never for the phone. After it returns the
/// worker no longer opens the shop it was aimed at.
pub fn watch(db_path: Option<PathBuf>) {
    {
        let _gate = books_gate().lock().unwrap();
        *target_slot().lock().unwrap() = db_path;
    }
    wake_flag().store(true, Ordering::SeqCst);
    ensure_watch_thread();
}

/// Ask the drain loop to run soon for this books file. Ignored unless the
/// loop is aimed at that shop (it never re-aims the loop: a late poke for a
/// shop that was removed must not bring its folder back). Does not block and
/// does not open a socket on this thread.
pub fn poke(path: &Path) {
    if target_slot().lock().unwrap().as_deref() != Some(path) {
        return;
    }
    wake_flag().store(true, Ordering::SeqCst);
    ensure_watch_thread();
}

fn ensure_watch_thread() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("khaynjo-sms".into())
        .spawn(|| {
            loop {
                let woke = wake_flag().swap(false, Ordering::SeqCst);
                if !woke {
                    for _ in 0..WAKE_SLICES {
                        if wake_flag().swap(false, Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(WAKE_SLICE);
                    }
                }
                let path = target_slot().lock().unwrap().clone();
                let Some(path) = path else { continue };
                if load_pair(&path).is_none() {
                    continue;
                }
                // A pass that panics must not end the loop for good.
                let pass = std::panic::catch_unwind(|| drain_path(&path));
                if let Ok(Ok(summary)) = pass {
                    let news = note_phone(&path, summary.phone, unix_now());
                    if news != PhoneNews::default() {
                        let mut kept = phone_news().lock().unwrap();
                        kept.repaint |= news.repaint;
                        kept.tell = news.tell.or(kept.tell);
                        drop(kept);
                        notify_ui();
                    }
                }
            }
        });
    if spawned.is_err() {
        STARTED.store(false, Ordering::SeqCst);
    }
}

/// Keep a fresh pairing for `db_path` — only while that shop is still the
/// open one. A shop that was switched away from or removed while the phone
/// was answering gets nothing written.
fn keep_pair_if_still_open(db_path: &Path, pair: &GatewayPair) -> Result<bool, String> {
    let _gate = books_gate().lock().unwrap();
    if target_slot().lock().unwrap().as_deref() != Some(db_path) || !db_path.is_file() {
        return Ok(false);
    }
    save_pair(db_path, pair)?;
    Ok(true)
}

/// Discover + Allow code off the UI thread, then save beside `db_path`.
/// Returns false when a pair is already running.
pub fn begin_pair(db_path: PathBuf, code: String) -> bool {
    if pair_busy().swap(true, Ordering::SeqCst) {
        return false;
    }
    let spawned = std::thread::Builder::new()
        .name("khaynjo-sms-pair".into())
        .spawn(move || {
            let result = (|| -> Result<Option<String>, String> {
                let gw = LanGateway::pair_with_code(&code)?;
                let pair = gw.saved_pair();
                if !keep_pair_if_still_open(&db_path, &pair)? {
                    return Ok(None);
                }
                poke(&db_path);
                Ok(Some(pair.base_url))
            })();
            // `Ok(None)`: the shop is no longer open — there is no one to tell, but
            // the screen still learns that the pairing ended.
            let answer = match result {
                Ok(Some(url)) => Some(Ok(url)),
                Ok(None) => None,
                Err(e) => Some(Err(e)),
            };
            *pair_slot().lock().unwrap() = Some((db_path, answer));
            pair_busy().store(false, Ordering::SeqCst);
            notify_ui();
        });
    if spawned.is_err() {
        pair_busy().store(false, Ordering::SeqCst);
        return false;
    }
    true
}

/// Whether the pairing worker has finished (asked on every UI signal, before
/// the open shop is looked up).
pub fn pair_answer_ready() -> bool {
    pair_slot().lock().unwrap().is_some()
}

/// Pair result for the UI signal — only for the shop that is open now
/// (`open_books`); an answer for another shop is dropped unseen. `Ok` is the
/// gateway base URL (no token).
pub fn take_pair_result(open_books: Option<&Path>) -> Option<Result<String, String>> {
    let (path, answer) = pair_slot().lock().unwrap().take()?;
    if open_books == Some(path.as_path()) { answer } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(channel: &str, status: &str, to: &str, payload: &str) -> NotifyOutboxRow {
        NotifyOutboxRow {
            id: "row-1".into(),
            created_at: "2026-12-05T00:00:00+05:30".into(),
            channel: channel.into(),
            to_addr: to.into(),
            template_key: "e_bill".into(),
            payload_json: payload.into(),
            status: status.into(),
            last_error: String::new(),
        }
    }

    const NOW: i64 = 1_800_000_000;

    /// Several gateways answered: the code decides. The one that accepts is
    /// paired whatever its place in the list; with none accepting, a phone's
    /// refusal is the reason shown, not a neighbour that could not be reached.
    #[test]
    fn allow_code_picks_the_phone_when_several_answer() {
        let bases = vec!["http://127.0.0.1:18765".to_string(), "http://192.168.1.40:18765".to_string()];
        let refused = || ClientError::Api { status: 403, body: "bad code".into() };
        let down = || ClientError::Io("connection refused".into());

        let mut tried = Vec::new();
        let got = pair_first_accepting(&bases, |b| {
            tried.push(b.to_string());
            if b.contains("192.168") { Ok(b.to_string()) } else { Err(refused()) }
        });
        assert_eq!(got, Ok("http://192.168.1.40:18765".to_string()));
        assert_eq!(tried, bases);

        let mut calls = 0;
        let first = pair_first_accepting(&bases, |b| {
            calls += 1;
            Ok::<_, ClientError>(b.to_string())
        });
        assert_eq!(first, Ok("http://127.0.0.1:18765".to_string()));
        assert_eq!(calls, 1, "stops at the first phone that accepts");

        let none: Result<String, _> =
            pair_first_accepting(&bases, |b| if b.contains("127.") { Err(refused()) } else { Err(down()) });
        assert_eq!(none, Err(refused()));
        let none: Result<String, _> =
            pair_first_accepting(&bases, |b| if b.contains("127.") { Err(down()) } else { Err(refused()) });
        assert_eq!(none, Err(refused()));
        let nobody: Result<String, _> = pair_first_accepting(&[], |_| Err(down()));
        assert!(matches!(nobody, Err(ClientError::Io(_))));
    }

    /// The screen never shows the client crate's English wording: a failed
    /// pairing is one of two texts every language pack carries.
    #[test]
    fn pairing_failures_are_translatable_text_keys() {
        let no_phone = ClientError::Io("No SMS Gateway found on this Wi‑Fi".into());
        let refused = ClientError::Api {
            status: 403,
            body: "{\"error\":\"bad code\"}".into(),
        };
        assert_eq!(pair_error_key(&no_phone), "sms_local_unpaired");
        assert_eq!(pair_error_key(&refused), "sms_local_bad_code");
        for key in [pair_error_key(&no_phone), pair_error_key(&refused)] {
            assert_ne!(crate::locale::t("en", key), key, "{key} has no text");
            assert_ne!(crate::locale::t("hi", key), crate::locale::t("en", key), "{key} is not translated");
        }
    }

    #[test]
    fn allow_code_is_six_digits() {
        assert_eq!(normalize_allow_code("123456").as_deref(), Some("123456"));
        assert_eq!(normalize_allow_code(" 12 34 56 ").as_deref(), Some("123456"));
        assert!(normalize_allow_code("12345").is_none());
        assert!(normalize_allow_code("1234567").is_none());
        assert!(normalize_allow_code("12ab56").is_none());
    }

    #[test]
    fn plan_accepts_sms_and_leaves_whatsapp() {
        let sms = row("sms", "queued", "9198", r#"{"message":"Bill 1","intent":"sms_send"}"#);
        assert_eq!(
            plan(&sms, NOW),
            Plan::Accept {
                to: "9198".into(),
                body: "Bill 1".into(),
                key: "row-1".into(),
            }
        );
        let wa = row("whatsapp", "queued", "9198", r#"{"message":"hi"}"#);
        assert_eq!(plan(&wa, NOW), Plan::Skip);
        let handed = row(
            "whatsapp_or_sms",
            "submitting",
            "9198",
            r#"{"message":"ready","sms_gateway_id":"msg-9"}"#,
        );
        assert_eq!(plan(&handed, NOW), Plan::Poll { gateway_id: "msg-9".into() });
        let empty = row("sms", "queued", "  ", r#"{"message":""}"#);
        assert_eq!(plan(&empty, NOW), Plan::LocalFail("Missing phone or message".into()));
        let done = row("sms", "delivered", "9198", r#"{"message":"Bill 1","sms_gateway_id":"m"}"#);
        assert_eq!(plan(&done, NOW), Plan::Skip);
    }

    /// The gateway leaves a sent message at `submitted` (it has no delivery
    /// reports yet). Such a row is asked about for a short while after the
    /// handoff and then left alone — for ever asking about it was what stopped
    /// new SMS once twenty had been sent. A message the phone still holds in
    /// its own queue is asked about however long that takes.
    #[test]
    fn a_sent_row_is_asked_about_only_for_a_while() {
        let sent = |handed: i64| {
            row(
                "sms",
                "submitted",
                "9198",
                &format!(r#"{{"message":"Bill 1","sms_gateway_id":"msg-1","sms_handed_at":{handed}}}"#),
            )
        };
        assert_eq!(plan(&sent(NOW - 5), NOW), Plan::Poll { gateway_id: "msg-1".into() });
        assert_eq!(plan(&sent(NOW - REPORT_WINDOW_SECS), NOW), Plan::Poll { gateway_id: "msg-1".into() });
        assert_eq!(plan(&sent(NOW - REPORT_WINDOW_SECS - 1), NOW), Plan::Skip);
        // Handed over by a build that kept no time: not asked about again.
        let no_time = row("sms", "submitted", "9198", r#"{"message":"Bill 1","sms_gateway_id":"msg-1"}"#);
        assert_eq!(plan(&no_time, NOW), Plan::Skip);
        // Still in the phone's queue after an hour (a rate-limited phone).
        let waiting = row(
            "sms",
            "queued",
            "9198",
            &format!(r#"{{"message":"Bill 1","sms_gateway_id":"msg-1","sms_handed_at":{}}}"#, NOW - 3600),
        );
        assert_eq!(plan(&waiting, NOW), Plan::Poll { gateway_id: "msg-1".into() });
        // The phone gave up knowing: settled, never asked or sent again.
        let unknown = row("sms", "indeterminate", "9198", r#"{"message":"Bill 1","sms_gateway_id":"msg-1"}"#);
        assert_eq!(plan(&unknown, NOW), Plan::Skip);
        assert!(is_settled_status("Indeterminate"));
        assert!(!is_settled_status("submitted"));
    }

    #[test]
    fn accept_stores_id_and_time_and_keeps_queue_on_transient_error() {
        let sms = row("sms", "queued", "9198", r#"{"message":"Bill 1"}"#);
        let wrote = after_accept(
            &sms,
            Ok(GatewayMessage {
                id: "msg-1".into(),
                status: "Submitted".into(),
                error: None,
            }),
            NOW,
        );
        assert_eq!(wrote.status, "submitted");
        assert_eq!(gateway_id(&wrote.payload_json).as_deref(), Some("msg-1"));
        assert_eq!(handed_at(&wrote.payload_json), Some(NOW));
        assert!(wrote.payload_json.contains("Bill 1"));
        assert!(wrote.payload_json.contains("\"sms_gateway_id\""), "store_sms.rs looks for this key");
        let stayed = after_accept(&sms, Err(SmsSendError::Transient("down".into())), NOW);
        assert_eq!(stayed.status, "queued");
        assert_eq!(stayed.last_error, "down");
        assert!(gateway_id(&stayed.payload_json).is_none());
        let failed = after_accept(&sms, Err(SmsSendError::Rejected("bad number".into())), NOW);
        assert_eq!(failed.status, "failed");
    }

    #[test]
    fn poll_updates_status_without_dropping_the_id() {
        let sms = row(
            "sms",
            "submitted",
            "9198",
            r#"{"message":"Bill 1","sms_gateway_id":"msg-1"}"#,
        );
        let wrote = after_poll(
            &sms,
            Ok(GatewayMessage {
                id: "msg-1".into(),
                status: "delivered".into(),
                error: None,
            }),
        );
        assert_eq!(wrote.status, "delivered");
        assert_eq!(gateway_id(&wrote.payload_json).as_deref(), Some("msg-1"));
        let stayed = after_poll(&sms, Err(SmsSendError::Transient("timeout".into())));
        assert_eq!(stayed.status, "submitted");
        assert_eq!(stayed.last_error, "timeout");
    }

    /// Another phone was paired since (or the phone's outbox was cleared):
    /// it answers "not found" for our message id. The row is settled as
    /// unknown — asked about no more, and never sent a second time.
    #[test]
    fn a_message_the_phone_does_not_know_is_settled_as_unknown() {
        let gone = poll_error_from_client(&ClientError::Api {
            status: 404,
            body: "{\"error\":\"not_found\"}".into(),
        });
        assert!(matches!(gone, SmsSendError::NotFound(_)));
        let sms = row("sms", "queued", "9198", r#"{"message":"Bill 1","sms_gateway_id":"old-phone-7"}"#);
        let wrote = after_poll(&sms, Err(gone));
        assert_eq!(wrote.status, "indeterminate");
        assert_eq!(gateway_id(&wrote.payload_json).as_deref(), Some("old-phone-7"));
        let after = NotifyOutboxRow { status: wrote.status, payload_json: wrote.payload_json, ..sms };
        assert_eq!(plan(&after, NOW), Plan::Skip);
    }

    #[test]
    fn client_400_is_rejected_and_io_is_transient() {
        let bad = send_error_from_client(&ClientError::Api {
            status: 400,
            body: "no".into(),
        });
        assert!(matches!(bad, SmsSendError::Rejected(_)));
        let down = send_error_from_client(&ClientError::Io("connection refused".into()));
        assert!(matches!(down, SmsSendError::Transient(_)));
        // 401 / 403: the phone no longer takes this till. The row still
        // waits (only a 400 fails one); the pass says "pair again".
        for status in [401, 403] {
            let auth = send_error_from_client(&ClientError::Api {
                status,
                body: "nope".into(),
            });
            assert!(matches!(auth, SmsSendError::PairingRefused(_)), "{status}");
            let waiting = row("sms", "queued", "919800000000", r#"{"message":"Bill"}"#);
            assert_eq!(after_accept(&waiting, Err(auth), NOW).status, "queued", "{status}");
        }
        // Only a status poll reads 404 as "unknown message".
        let accept_404 = send_error_from_client(&ClientError::Api { status: 404, body: "x".into() });
        assert!(matches!(accept_404, SmsSendError::Transient(_)));
    }

    #[test]
    fn pair_file_round_trip_beside_books() {
        let dir = crate::test_dirs::run_root().join(format!(
            "sms-pair-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let db = dir.join("khaynjo.sqlite3");
        fs::write(&db, b"").unwrap();
        assert!(!view(&db).paired);
        save_pair(
            &db,
            &GatewayPair {
                base_url: "http://192.168.1.40:18765/".into(),
                token: "app-token".into(),
            },
        )
        .unwrap();
        let loaded = load_pair(&db).unwrap();
        assert_eq!(loaded.base_url, "http://192.168.1.40:18765");
        assert_eq!(loaded.token, "app-token");
        assert!(pair_path(&db).ends_with(PAIR_FILE));
        assert_eq!(view(&db).base_url, loaded.base_url);
        clear_pair(&db);
        assert!(load_pair(&db).is_none());
    }

    /// Forget phone while a pass is handing messages over: the pass hands
    /// over nothing more (it looks at the pairing again before each handoff);
    /// the rest stay queued for whichever phone is paired next.
    /// The worker aims at one shop at a time (`target_slot`): tests that aim
    /// it take turns, or one resets the aim under another's pass.
    fn aimed_tests() -> &'static Mutex<()> {
        static AIMED: Mutex<()> = Mutex::new(());
        &AIMED
    }

    #[test]
    fn a_forgotten_phone_gets_nothing_more_from_a_pass_under_way() {
        let _aimed = aimed_tests().lock().unwrap_or_else(|e| e.into_inner());
        struct Phone {
            db: PathBuf,
            accepts: Mutex<Vec<String>>,
        }
        impl SmsTransport for Phone {
            fn accept(&self, _to: &str, _body: &str, key: &str) -> Result<GatewayMessage, SmsSendError> {
                self.accepts.lock().unwrap().push(key.to_string());
                // The Owner taps Forget phone while this one goes out.
                clear_pair(&self.db);
                Ok(GatewayMessage { id: format!("gw-{key}"), status: "submitted".into(), error: None })
            }
            fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
                Ok(GatewayMessage { id: id.into(), status: "submitted".into(), error: None })
            }
        }
        let dir = crate::test_dirs::run_root().join(format!(
            "sms-forget-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let db = dir.join("khaynjo.sqlite3");
        let store = crate::store::Store::open_path(&db).unwrap();
        for n in 1..=3 {
            store
                .queue_notify(&NotifyOutboxRow {
                    id: format!("row-{n}"),
                    created_at: format!("2026-12-06T10:00:0{n}+05:30"),
                    ..row("sms", "queued", "919800000000", &format!(r#"{{"message":"Bill {n}"}}"#))
                })
                .unwrap();
        }
        let pair = GatewayPair { base_url: "http://192.168.1.40:18765".into(), token: "app-token".into() };
        save_pair(&db, &pair).unwrap();
        // Aim the books gate at this shop without starting the worker.
        {
            let _gate = books_gate().lock().unwrap();
            *target_slot().lock().unwrap() = Some(db.clone());
        }
        let phone = Phone { db: db.clone(), accepts: Mutex::new(Vec::new()) };
        let pass = drain_open_shop(&db, &pair, &phone, NOW);
        {
            let _gate = books_gate().lock().unwrap();
            *target_slot().lock().unwrap() = None;
        }
        pass.unwrap();
        assert_eq!(phone.accepts.lock().unwrap().as_slice(), ["row-1"]);
        let queued_left = store
            .list_notify_outbox(10)
            .unwrap()
            .into_iter()
            .filter(|r| r.status == "queued" && gateway_id(&r.payload_json).is_none())
            .count();
        assert_eq!(queued_left, 2, "the rest wait for the next phone");
    }

    /// A pairing is never written into a folder that is not there: a shop
    /// removed while the phone was answering must not come back as a folder
    /// holding a phone token.
    #[test]
    fn a_pairing_is_not_written_for_a_shop_that_is_gone() {
        let _aimed = aimed_tests().lock().unwrap_or_else(|e| e.into_inner());
        let dir = crate::test_dirs::run_root().join(format!(
            "sms-gone-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = dir.join("khaynjo.sqlite3");
        let pair = GatewayPair {
            base_url: "http://192.168.1.40:18765".into(),
            token: "app-token".into(),
        };
        assert!(save_pair(&db, &pair).is_err());
        assert!(!dir.exists(), "the folder was made again");
    }

    fn phone_shop(tag: &str) -> (PathBuf, crate::store::Store, GatewayPair) {
        let dir = crate::test_dirs::run_root().join(format!(
            "sms-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let db = dir.join("khaynjo.sqlite3");
        let store = crate::store::Store::open_path(&db).unwrap();
        for n in 1..=2 {
            store
                .queue_notify(&NotifyOutboxRow {
                    id: format!("row-{n}"),
                    created_at: format!("2026-12-06T10:00:0{n}+05:30"),
                    ..row("sms", "queued", "919800000000", &format!(r#"{{"message":"Bill {n}"}}"#))
                })
                .unwrap();
        }
        let pair = GatewayPair { base_url: "http://192.168.1.40:18765".into(), token: "app-token".into() };
        save_pair(&db, &pair).unwrap();
        (db, store, pair)
    }

    /// Drain the shop at `db` once with `phone`, the books gate aimed at it
    /// without starting the worker.
    fn one_pass(db: &Path, pair: &GatewayPair, phone: &dyn SmsTransport) -> DrainSummary {
        {
            let _gate = books_gate().lock().unwrap();
            *target_slot().lock().unwrap() = Some(db.to_path_buf());
        }
        let pass = drain_open_shop(db, pair, phone, NOW);
        {
            let _gate = books_gate().lock().unwrap();
            *target_slot().lock().unwrap() = None;
        }
        pass.unwrap()
    }

    /// SMS Gateway was reinstalled (or this till removed there): the phone
    /// answers 401. Every bill SMS waits — none is failed — the pass stops at
    /// the first refusal, and it is reported as a refusal, not as silence.
    /// A phone that is off is reported as silent.
    #[test]
    fn a_phone_that_refuses_the_till_keeps_sms_waiting_and_is_reported() {
        let _aimed = aimed_tests().lock().unwrap_or_else(|e| e.into_inner());
        struct Phone {
            status: Option<u16>,
            asked: Mutex<u32>,
        }
        impl SmsTransport for Phone {
            fn accept(&self, _to: &str, _body: &str, _key: &str) -> Result<GatewayMessage, SmsSendError> {
                *self.asked.lock().unwrap() += 1;
                Err(match self.status {
                    Some(status) => send_error_from_client(&ClientError::Api { status, body: "unauthorized".into() }),
                    None => send_error_from_client(&ClientError::Io("connection refused".into())),
                })
            }
            fn poll(&self, id: &str) -> Result<GatewayMessage, SmsSendError> {
                Ok(GatewayMessage { id: id.into(), status: "submitted".into(), error: None })
            }
        }
        for (tag, status, answer) in [
            ("refused", Some(401), PhoneAnswer::Refused),
            ("forbidden", Some(403), PhoneAnswer::Refused),
            ("silent", None, PhoneAnswer::Silent),
        ] {
            let (db, store, pair) = phone_shop(tag);
            let phone = Phone { status, asked: Mutex::new(0) };
            let summary = one_pass(&db, &pair, &phone);
            assert_eq!(summary.phone, answer, "{tag}");
            assert_eq!(*phone.asked.lock().unwrap(), 1, "{tag}: the pass ends at the first refusal");
            assert_eq!(summary.failed, 0, "{tag}");
            let rows = store.list_notify_outbox(10).unwrap();
            assert_eq!(rows.len(), 2);
            assert!(rows.iter().all(|r| r.status == "queued" && gateway_id(&r.payload_json).is_none()), "{tag}: {rows:?}");
        }
        // Nothing waiting: the phone is not asked, and that says nothing.
        let quiet = drain_rows(Vec::new(), &Phone { status: Some(401), asked: Mutex::new(0) }, NOW, |_| Ok(Handoff::Go), |_, _| Ok(true)).unwrap();
        assert_eq!(quiet.phone, PhoneAnswer::NotAsked);
    }

    /// What the SMS panel says about the paired phone, and when a toast says
    /// it: a refusal at once and once; silence only after
    /// `LONG_SILENCE_SECS`, once, with the time it began; an answer, pairing
    /// again or Forget phone clears it. Another shop's trouble is not this
    /// shop's. (One test: the slot is shared by the whole process.)
    #[test]
    fn the_panel_and_one_toast_say_what_is_wrong_with_the_phone() {
        let (db, _store, pair) = phone_shop("trouble");
        // Another shop: its own folder (the pairing is kept per folder).
        let other = db.parent().unwrap().with_extension("other").join("khaynjo.sqlite3");
        assert_eq!(view(&db).trouble, None);

        // Silent: the panel says so at once; the toast waits.
        let news = note_phone(&db, PhoneAnswer::Silent, NOW);
        assert_eq!(news, PhoneNews { repaint: true, tell: None });
        assert_eq!(view(&db).trouble, Some(PhoneTrouble::NotAnswering { since: NOW }));
        assert_eq!(view(&other).trouble, None, "another shop's phone is not this one");
        let news = note_phone(&db, PhoneAnswer::Silent, NOW + 60);
        assert_eq!(news, PhoneNews::default(), "the same line: nothing to paint");
        assert_eq!(note_phone(&db, PhoneAnswer::NotAsked, NOW + 61), PhoneNews::default());
        assert_eq!(view(&db).trouble, Some(PhoneTrouble::NotAnswering { since: NOW }), "nothing asked changes nothing");
        let late = NOW + LONG_SILENCE_SECS;
        let news = note_phone(&db, PhoneAnswer::Silent, late);
        assert_eq!(news.tell, Some(PhoneTrouble::NotAnswering { since: NOW }), "said once, with when it began");
        assert!(!news.repaint);
        assert_eq!(note_phone(&db, PhoneAnswer::Silent, late + 60).tell, None, "and only once");

        // It answers: the line goes.
        let news = note_phone(&db, PhoneAnswer::Answered, late + 120);
        assert_eq!(news, PhoneNews { repaint: true, tell: None });
        assert_eq!(view(&db).trouble, None);
        assert_eq!(note_phone(&db, PhoneAnswer::Answered, late + 180), PhoneNews::default());

        // Refused: said at once, once; it stays until the phone is paired again.
        let news = note_phone(&db, PhoneAnswer::Refused, late + 240);
        assert_eq!(news, PhoneNews { repaint: true, tell: Some(PhoneTrouble::Refused) });
        assert_eq!(note_phone(&db, PhoneAnswer::Refused, late + 300), PhoneNews::default());
        assert_eq!(view(&db).trouble, Some(PhoneTrouble::Refused));
        save_pair(&db, &pair).unwrap();
        assert_eq!(view(&db).trouble, None, "pairing again clears it");

        // Silence starts afresh after a refusal; Forget phone clears it.
        note_phone(&db, PhoneAnswer::Refused, late + 360);
        note_phone(&db, PhoneAnswer::Silent, late + 400);
        assert_eq!(view(&db).trouble, Some(PhoneTrouble::NotAnswering { since: late + 400 }));
        // Forgetting another shop's phone leaves this shop's line alone.
        clear_pair(&other);
        assert_eq!(view(&db).trouble, Some(PhoneTrouble::NotAnswering { since: late + 400 }));
        clear_pair(&db);
        assert!(!view(&db).paired);
        assert_eq!(trouble_for(&db), None, "Forget phone clears it");
    }
}
