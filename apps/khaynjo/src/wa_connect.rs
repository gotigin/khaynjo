//! WhatsApp through Khaynjo Cloud. The shop connects its own WhatsApp
//! Business number in the browser, on a one-time sign-up page the cloud
//! makes (Wadhu Connect behind it), and bills go to customers as a PDF
//! through the cloud. No Meta token is ever on this device.
//!
//! Every call to the cloud runs on a worker thread, one at a time; the UI
//! takes the answer on its next signal ([`take_answer`]), only for the shop
//! that is still open.

use crate::cloud_api::{self, CloudError, WhatsappState};
use crate::cloud_auth;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What this shop last heard from the cloud about its WhatsApp, kept in its
/// books so the bill button shows at once after a restart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaCache {
    pub connected: bool,
    /// The business name Meta shows for the number.
    pub name: String,
    pub number: String,
    /// Meta's state of the bill message (`APPROVED`, `PENDING`, …) or empty.
    pub template: String,
    /// Refused, or still not approved after a day: support was told.
    #[serde(default)]
    pub late: bool,
}

impl WaCache {
    pub fn from_state(s: &WhatsappState) -> Self {
        Self {
            connected: s.connected,
            name: s.verified_name.clone().unwrap_or_default(),
            number: s.display_phone_number.clone().unwrap_or_default(),
            template: s.bill_template.clone().unwrap_or_default(),
            late: s.bill_template_late,
        }
    }

    /// Bills go as the approved message; anything else reaches only
    /// customers who wrote to the shop in the last 24 hours.
    pub fn template_approved(&self) -> bool {
        self.template.eq_ignore_ascii_case("APPROVED")
    }

    /// The line under the number: bills are on, waiting for Meta, or late
    /// (support was told). `None` when no number is connected.
    pub fn template_line_key(&self) -> Option<&'static str> {
        if !self.connected {
            None
        } else if self.template_approved() {
            Some("wa_state_on")
        } else if self.late {
            Some("wa_state_late")
        } else {
            Some("wa_state_waiting")
        }
    }

    /// Whether the app should ask the cloud again by itself: connected and
    /// the bill message not approved yet.
    pub fn waiting_for_meta(&self) -> bool {
        self.connected && !self.template_approved()
    }
}

/// A bill ready to go (`Store::prepare_whatsapp_bill`). The outbox row's id
/// is the request id: the cloud sends one bill once per id.
#[derive(Clone, Debug)]
pub struct BillReady {
    pub row_id: String,
    pub to: String,
    pub bill_no: String,
    pub shop_name: String,
    pub pdf_base64: String,
}

pub enum Job {
    /// Read the shop's WhatsApp (asking Meta again).
    Check,
    /// A one-time sign-up link for the browser.
    Link,
    Disconnect,
    Bill(BillReady),
}

/// Why a call did not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    /// No Khaynjo account on this shop, or its sign-in ended.
    SignIn,
    /// No live cloud year now.
    NotAllowed,
    NotConnected,
    /// Meta has not approved the bill message yet and the customer has not
    /// written in the last 24 hours.
    TemplatePending,
    /// WhatsApp would not take it (most often the number).
    Refused,
    /// The cloud has no WhatsApp service.
    Unavailable,
    /// Anything else, in the words the cloud or the network gave.
    Said(String),
}

impl Fail {
    /// The line for the person, in English; the status line translates it.
    pub fn message(&self) -> String {
        match self {
            Self::SignIn => "Sign in to your Khaynjo account in Settings first".into(),
            Self::NotAllowed => "WhatsApp comes with a live cloud year. This shop has none now.".into(),
            Self::NotConnected => "Connect WhatsApp in Settings first".into(),
            Self::TemplatePending => {
                "Meta has not approved the bill message yet. Try again later.".into()
            }
            Self::Refused => "WhatsApp did not take this bill. Check the customer's number.".into(),
            Self::Unavailable => "WhatsApp is not available from Khaynjo Cloud right now".into(),
            Self::Said(m) => m.clone(),
        }
    }
}

fn fail_from(e: CloudError) -> Fail {
    match e.code.as_str() {
        "unauthorized" => Fail::SignIn,
        "messaging_not_allowed" => Fail::NotAllowed,
        "whatsapp_not_connected" => Fail::NotConnected,
        "whatsapp_template_pending" => Fail::TemplatePending,
        "whatsapp_refused" => Fail::Refused,
        "whatsapp_unavailable" => Fail::Unavailable,
        _ => Fail::Said(e.message),
    }
}

/// How a bill send ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BillOutcome {
    /// WhatsApp took it (not yet delivered). `repeat`: it had been sent before.
    Accepted { message_id: String, repeat: bool },
    /// It may or may not have gone: no answer came back.
    Unknown,
    Failed(Fail),
}

pub enum Answer {
    State(Result<WhatsappState, Fail>),
    /// The sign-up page to open in the browser.
    Link(Result<String, Fail>),
    Disconnected(Result<(), Fail>),
    Bill { row_id: String, outcome: BillOutcome },
}

/// The customer's number for WhatsApp: country code first, digits only.
/// A number typed without `+` (or `00`) gets the shop country's calling code,
/// unless it already starts with it and is longer than a local number.
/// `None` when it cannot be a phone number.
pub fn customer_number(phone: &str, country_code: &str) -> Option<String> {
    let typed = phone.trim();
    let digits: String = typed.chars().filter(char::is_ascii_digit).collect();
    let full = if typed.starts_with('+') {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_string()
    } else {
        let dial: String = crate::fiscal::calling_code(country_code)
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let local = digits.trim_start_matches('0');
        if dial.is_empty() || (local.starts_with(&dial) && local.len() > 10) {
            local.to_string()
        } else {
            format!("{dial}{local}")
        }
    };
    (8..=15).contains(&full.len()).then_some(full)
}

/// A fresh ID token for the account signed in on this shop.
fn id_token(db_path: &Path) -> Result<String, Fail> {
    let session = cloud_auth::load_session(db_path).ok_or(Fail::SignIn)?;
    let fresh = match cloud_auth::ensure_fresh_id_token(&session) {
        Ok(fresh) => fresh,
        Err(e) if cloud_auth::sign_in_ended(&e) => return Err(Fail::SignIn),
        Err(e) => return Err(Fail::Said(e)),
    };
    if fresh.id_token != session.id_token {
        let _ = cloud_auth::save_renewed_session(db_path, &session, &fresh);
    }
    Ok(fresh.id_token)
}

fn bill_outcome(sent: Result<cloud_api::WhatsappBillOut, CloudError>) -> BillOutcome {
    match sent {
        Ok(out) => match out.status.as_str() {
            "accepted" | "sent" | "delivered" | "read" => BillOutcome::Accepted {
                message_id: out.message_id.unwrap_or_default(),
                repeat: out.repeat,
            },
            "failed" => BillOutcome::Failed(Fail::Refused),
            // `unknown`, or a repeat of a send still under way.
            _ => BillOutcome::Unknown,
        },
        // The request may have reached the cloud: only the cloud's own
        // record (the same request id) can say whether it went.
        Err(e) if e.http == 0 || e.http == 504 => BillOutcome::Unknown,
        Err(e) => BillOutcome::Failed(fail_from(e)),
    }
}

fn run(db_path: &Path, books_id: &str, job: Job) -> Answer {
    let token = id_token(db_path);
    match job {
        Job::Check => Answer::State(
            token.and_then(|t| cloud_api::whatsapp_state(&t, books_id, true).map_err(fail_from)),
        ),
        Job::Link => Answer::Link(token.and_then(|t| {
            cloud_api::whatsapp_link(&t, books_id)
                .map(|l| l.url)
                .map_err(fail_from)
        })),
        Job::Disconnect => Answer::Disconnected(token.and_then(|t| {
            cloud_api::whatsapp_disconnect(&t, books_id)
                .map(|_| ())
                .map_err(fail_from)
        })),
        Job::Bill(bill) => {
            let outcome = match token {
                Err(f) => BillOutcome::Failed(f),
                Ok(t) => bill_outcome(cloud_api::whatsapp_send_bill(
                    &t,
                    books_id,
                    &cloud_api::WhatsappBillIn {
                        request_id: &bill.row_id,
                        to: &bill.to,
                        bill_no: &bill.bill_no,
                        shop_name: &bill.shop_name,
                        pdf_base64: &bill.pdf_base64,
                    },
                )),
            };
            Answer::Bill {
                row_id: bill.row_id,
                outcome,
            }
        }
    }
}

fn busy() -> &'static AtomicBool {
    static FLAG: AtomicBool = AtomicBool::new(false);
    &FLAG
}

type Kept = (PathBuf, Answer);

fn slot() -> &'static Mutex<Option<Kept>> {
    static SLOT: Mutex<Option<Kept>> = Mutex::new(None);
    &SLOT
}

fn notify_hook() -> &'static Mutex<Option<fn()>> {
    static HOOK: Mutex<Option<fn()>> = Mutex::new(None);
    &HOOK
}

/// UI thread registers a wake (Makepad `SignalToUI`) once at startup.
pub fn set_notify(hook: fn()) {
    *notify_hook().lock().unwrap() = Some(hook);
}

/// Whether a call is under way (one at a time).
pub fn is_busy() -> bool {
    busy().load(Ordering::SeqCst)
}

/// Start `job` for the shop at `db_path` off the UI thread. False when a
/// call is already under way (or no thread could start).
pub fn begin(db_path: PathBuf, books_id: String, job: Job) -> bool {
    if busy().swap(true, Ordering::SeqCst) {
        return false;
    }
    let spawned = std::thread::Builder::new()
        .name("khaynjo-whatsapp".into())
        .spawn(move || {
            let answer = run(&db_path, &books_id, job);
            *slot().lock().unwrap() = Some((db_path, answer));
            busy().store(false, Ordering::SeqCst);
            let hook = *notify_hook().lock().unwrap();
            if let Some(hook) = hook {
                hook();
            }
        });
    if spawned.is_err() {
        busy().store(false, Ordering::SeqCst);
        return false;
    }
    true
}

/// Whether an answer waits (asked on every UI signal).
pub fn answer_ready() -> bool {
    slot().lock().unwrap().is_some()
}

/// The answer, with the shop it was for. The UI shows it only when that
/// shop is still the open one; a bill's outcome is written to that shop's
/// outbox either way.
pub fn take_answer() -> Option<(PathBuf, Answer)> {
    slot().lock().unwrap().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card never says customers must write first: bills are on,
    /// waiting for Meta, or late with support told; and the app keeps asking
    /// only while it waits.
    #[test]
    fn the_bill_message_line_says_on_waiting_or_late() {
        let mut c = WaCache { connected: true, template: "PENDING".into(), ..Default::default() };
        assert_eq!(c.template_line_key(), Some("wa_state_waiting"));
        assert!(c.waiting_for_meta());
        c.template = String::new();
        assert_eq!(c.template_line_key(), Some("wa_state_waiting"), "not known yet");
        c.late = true;
        c.template = "REJECTED".into();
        assert_eq!(c.template_line_key(), Some("wa_state_late"));
        assert!(c.waiting_for_meta());
        c.template = "approved".into();
        assert_eq!(c.template_line_key(), Some("wa_state_on"), "approved wins over an old late mark");
        assert!(!c.waiting_for_meta());
        c.connected = false;
        assert_eq!(c.template_line_key(), None);
        assert!(!c.waiting_for_meta());
        // A cache kept before `late` existed still reads.
        let old: WaCache =
            serde_json::from_str(r#"{"connected":true,"name":"","number":"","template":"PENDING"}"#).unwrap();
        assert!(!old.late);
    }

    #[test]
    fn customer_numbers_get_the_shop_country_code_once() {
        assert_eq!(customer_number("98765 43210", "IN").as_deref(), Some("919876543210"));
        assert_eq!(customer_number("098765-43210", "IN").as_deref(), Some("919876543210"));
        assert_eq!(customer_number("+91 98765 43210", "IN").as_deref(), Some("919876543210"));
        assert_eq!(customer_number("919876543210", "IN").as_deref(), Some("919876543210"));
        assert_eq!(customer_number("0044 7700 900123", "IN").as_deref(), Some("447700900123"));
        // A ten-digit Indian number that happens to start with 91.
        assert_eq!(customer_number("9198765432", "IN").as_deref(), Some("919198765432"));
        assert_eq!(customer_number("12", "IN"), None);
        assert_eq!(customer_number("", "IN"), None);
    }

    #[test]
    fn cloud_refusals_read_as_their_reason() {
        let e = |http: u16, code: &str| CloudError {
            http,
            code: code.into(),
            message: "said".into(),
        };
        assert_eq!(fail_from(e(403, "messaging_not_allowed")), Fail::NotAllowed);
        assert_eq!(fail_from(e(409, "whatsapp_not_connected")), Fail::NotConnected);
        assert_eq!(fail_from(e(409, "whatsapp_template_pending")), Fail::TemplatePending);
        assert_eq!(fail_from(e(422, "whatsapp_refused")), Fail::Refused);
        assert_eq!(fail_from(e(503, "whatsapp_unavailable")), Fail::Unavailable);
        assert_eq!(fail_from(e(401, "unauthorized")), Fail::SignIn);
        assert_eq!(fail_from(e(502, "gateway")), Fail::Said("said".into()));
        // No answer at all: the bill may have gone.
        assert_eq!(bill_outcome(Err(e(0, "unreachable"))), BillOutcome::Unknown);
        assert_eq!(
            bill_outcome(Err(e(502, "gateway"))),
            BillOutcome::Failed(Fail::Said("said".into()))
        );
        let out = |status: &str, repeat: bool| {
            Ok(cloud_api::WhatsappBillOut {
                status: status.into(),
                message_id: Some("wamid.1".into()),
                repeat,
            })
        };
        assert_eq!(
            bill_outcome(out("delivered", true)),
            BillOutcome::Accepted {
                message_id: "wamid.1".into(),
                repeat: true
            }
        );
        assert_eq!(bill_outcome(out("sending", true)), BillOutcome::Unknown);
        assert_eq!(bill_outcome(out("failed", true)), BillOutcome::Failed(Fail::Refused));
    }
}
