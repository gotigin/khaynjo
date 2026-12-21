//! WhatsApp through Wadhu Connect — included with live cloud (owner decision
//! 2026-12-20; CLOUD_PLANS §6).
//!
//! The shop's own WhatsApp Business number sends its bills. Connect keeps the
//! number's connection and Meta token, one per shop (`client_ref` = the shop
//! id); this service holds only Khaynjo's product key for Connect
//! (`WADHU_CONNECT_KEY`) and decides, per call, whether the shop may send:
//! its owner is signed in, and `entitlement::messaging_allowed` says yes.
//!
//! | Route | What |
//! |---|---|
//! | `GET /v1/shops/{id}/whatsapp` | the shop's WhatsApp state |
//! | `POST /v1/shops/{id}/whatsapp/link` | a one-time Connect sign-up link (live cloud only) |
//! | `DELETE /v1/shops/{id}/whatsapp` | disconnect the shop's number |
//! | `POST /v1/shops/{id}/whatsapp/bill` | send a bill PDF to a customer (live cloud only) |
//! | `GET /v1/shops/{id}/whatsapp/sends?ids=…` | what became of earlier sends |
//!
//! A bill goes as the approved template [`BILL_TEMPLATE`] (a document header
//! and two words: bill number, shop name), which reaches a customer at any
//! time. Until Meta approves that template on the shop's account, a bill
//! still goes as a plain document when the customer wrote to the shop in the
//! last 24 hours; otherwise the answer is `whatsapp_template_pending`.
//! Delivery news comes from Connect's events ([`poll_events`]).

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use crate::api::{self, code, ApiJson, ApiPath, ApiQuery};
use crate::db;
use crate::entitlement;
use crate::mail::MailConfig;
use crate::sync::{parse_books_id, require_account};
use crate::AppState;

/// The bill template every connected shop gets (created on its account).
pub const BILL_TEMPLATE: &str = "khaynjo_bill";
pub const BILL_TEMPLATE_LANG: &str = "en";
const BILL_TEMPLATE_BODY: &str =
    "Hello, your bill {{1}} from {{2}} is attached. Thank you for your purchase.";
/// Production Connect.
const DEFAULT_CONNECT_URL: &str = "https://connect.wadhu.com";
/// Largest bill PDF the app may send (Connect takes up to 1.4 MB decoded).
const MAX_PDF_BYTES: usize = 1_000_000;
/// How often the event poller asks Connect.
pub const POLL_EVERY: Duration = Duration::from_secs(15);

/// How often the cloud asks Meta about bill messages still waiting.
pub const TEMPLATE_CHECK_EVERY: Duration = Duration::from_secs(15 * 60);
/// A bill message waiting this long is late: support is told.
const TEMPLATE_LATE_HOURS: i64 = 24;

/// Meta codes for "this template cannot be used yet" (missing, not
/// approved in this language, paused, disabled, wrong parameters).
const TEMPLATE_NOT_USABLE: &[i64] = &[132000, 132001, 132005, 132007, 132012, 132015, 132016];
/// Meta: outside the 24-hour customer window (a free-form message refused).
const OUTSIDE_WINDOW: &[i64] = &[131047, 470];

/// Khaynjo's client of Wadhu Connect.
#[derive(Clone)]
pub struct Connect {
    base: String,
    key: String,
    http: reqwest::Client,
}

/// A Connect answer: HTTP status (0 when Connect was not reached) and body.
#[derive(Debug)]
pub struct ConnectReply {
    pub status: u16,
    pub body: Value,
}

impl ConnectReply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status) && self.body["ok"].as_bool().unwrap_or(true)
    }
    fn meta_code(&self) -> Option<i64> {
        self.body["error_code"].as_i64()
    }
    /// Connect was not reached, or did not hear back from Meta: whether a
    /// message left is not known.
    fn unknown(&self) -> bool {
        self.status == 0 || self.status == 504
    }
}

impl Connect {
    /// `WADHU_CONNECT_KEY` (required) and `WADHU_CONNECT_URL` (default the
    /// production host). `None`: WhatsApp is off on this API.
    pub fn from_env() -> Option<Self> {
        let key = std::env::var("WADHU_CONNECT_KEY").ok()?.trim().to_string();
        if key.is_empty() {
            return None;
        }
        let base = std::env::var("WADHU_CONNECT_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_CONNECT_URL.to_string());
        Some(Self::new(&base, &key))
    }

    pub fn new(base: &str, key: &str) -> Self {
        let mut http = reqwest::Client::builder().timeout(Duration::from_secs(45));
        // A local Connect (dev stack, tests) is never asked through a proxy.
        if base.starts_with("http://127.0.0.1") || base.starts_with("http://localhost") {
            http = http.no_proxy();
        }
        let http = http.build().unwrap_or_default();
        Self {
            base: base.trim_end_matches('/').to_string(),
            key: key.to_string(),
            http,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    async fn call(&self, method: reqwest::Method, path: &str, body: Option<&Value>) -> ConnectReply {
        let mut req = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(&self.key);
        if let Some(b) = body {
            req = req.json(b);
        }
        match req.send().await {
            Ok(res) => {
                let status = res.status().as_u16();
                let body = res.json::<Value>().await.unwrap_or(Value::Null);
                ConnectReply { status, body }
            }
            Err(e) => {
                tracing::warn!(error = %e, path, "Wadhu Connect not reached");
                ConnectReply { status: 0, body: Value::Null }
            }
        }
    }

    fn client(books_id: Uuid) -> String {
        format!("/v1/clients/{books_id}")
    }

    pub async fn status(&self, books_id: Uuid, refresh: bool) -> ConnectReply {
        let q = if refresh { "?refresh=1" } else { "" };
        self.call(reqwest::Method::GET, &format!("{}{q}", Self::client(books_id)), None).await
    }

    pub async fn signup_link(&self, books_id: Uuid, label: &str) -> ConnectReply {
        let path = format!("{}/signup-link", Self::client(books_id));
        self.call(reqwest::Method::POST, &path, Some(&json!({ "label": label }))).await
    }

    pub async fn disconnect(&self, books_id: Uuid) -> ConnectReply {
        self.call(reqwest::Method::DELETE, &Self::client(books_id), None).await
    }

    pub async fn upload_pdf(&self, books_id: Uuid, filename: &str, pdf_base64: &str) -> ConnectReply {
        let path = format!("{}/media", Self::client(books_id));
        let body = json!({ "filename": filename, "mime_type": "application/pdf", "data_base64": pdf_base64 });
        self.call(reqwest::Method::POST, &path, Some(&body)).await
    }

    pub async fn send(&self, books_id: Uuid, message: &Value) -> ConnectReply {
        let path = format!("{}/messages", Self::client(books_id));
        self.call(reqwest::Method::POST, &path, Some(message)).await
    }

    pub async fn templates(&self, books_id: Uuid) -> ConnectReply {
        let path = format!("{}/templates", Self::client(books_id));
        self.call(reqwest::Method::GET, &path, None).await
    }

    pub async fn events_after(&self, seq: i64) -> ConnectReply {
        self.call(reqwest::Method::GET, &format!("/v1/events?after={seq}"), None).await
    }

    /// The status of the shop's bill template, creating it when the shop's
    /// account has none: `APPROVED`, `PENDING`, `REJECTED`, … or `None` when
    /// Connect or Meta could not be asked.
    pub async fn ensure_bill_template(&self, books_id: Uuid) -> Option<String> {
        let listed = self.templates(books_id).await;
        if !listed.ok() {
            return None;
        }
        if let Some(t) = listed.body["templates"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| t["name"] == BILL_TEMPLATE && t["language"] == BILL_TEMPLATE_LANG)
        {
            return t["status"].as_str().map(str::to_string);
        }
        let path = format!("{}/template-example", Self::client(books_id));
        let example = json!({
            "filename": "bill-example.pdf",
            "mime_type": "application/pdf",
            "data_base64": base64_std(SAMPLE_BILL_PDF),
        });
        let handle = self.call(reqwest::Method::POST, &path, Some(&example)).await;
        let Some(handle) = handle.body["header_handle"].as_str().filter(|_| handle.ok()) else {
            tracing::warn!(%books_id, status = handle.status, "bill template: sample upload failed");
            return None;
        };
        let template = json!({
            "name": BILL_TEMPLATE,
            "language": BILL_TEMPLATE_LANG,
            "category": "UTILITY",
            "components": [
                { "type": "HEADER", "format": "DOCUMENT", "example": { "header_handle": [handle] } },
                { "type": "BODY", "text": BILL_TEMPLATE_BODY,
                  "example": { "body_text": [["B-1024", "Rani Stores"]] } }
            ]
        });
        let path = format!("{}/templates", Self::client(books_id));
        let made = self.call(reqwest::Method::POST, &path, Some(&template)).await;
        if made.ok() {
            Some(made.body["status"].as_str().unwrap_or("PENDING").to_string())
        } else {
            tracing::warn!(%books_id, status = made.status, meta = ?made.meta_code(), "bill template not created");
            None
        }
    }
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/shops/{books_id}/whatsapp", get(status).delete(disconnect))
        .route("/v1/shops/{books_id}/whatsapp/link", post(link))
        .route("/v1/shops/{books_id}/whatsapp/bill", post(send_bill))
        .route("/v1/shops/{books_id}/whatsapp/sends", get(sends))
}

fn unavailable() -> Response {
    api::refuse(
        StatusCode::SERVICE_UNAVAILABLE,
        code::WHATSAPP_UNAVAILABLE,
        "WhatsApp is not set up on this service",
    )
}

fn connect_failed(doing: &'static str, r: &ConnectReply) -> Response {
    tracing::error!(doing, status = r.status, body = %r.body, "Wadhu Connect refused or failed");
    api::refuse(StatusCode::BAD_GATEWAY, code::GATEWAY, "WhatsApp could not be reached: try again in a moment")
}

/// The signed-in owner's shop, its name and whether it may message now.
async fn owned_shop(
    state: &AppState,
    headers: &HeaderMap,
    raw_id: &str,
) -> Result<(Uuid, Option<String>, bool), Response> {
    let account = require_account(state, headers).await?;
    let books_id = parse_books_id(raw_id)?;
    let shop = db::books_overview(&state.pool, account.account_id, Some(books_id))
        .await
        .map_err(|e| api::internal("read the shop", e))?
        .pop()
        .ok_or_else(|| {
            api::refuse(StatusCode::NOT_FOUND, code::BOOKS_NOT_FOUND, "no such shop on this account")
        })?;
    let snap = shop.entitlement.as_ref().map(db::ShopEntitlementRow::snap);
    let allowed = entitlement::messaging_allowed(Utc::now(), snap.as_ref());
    Ok((books_id, shop.display_name, allowed))
}

fn not_allowed() -> Response {
    api::refuse(
        StatusCode::FORBIDDEN,
        code::MESSAGING_NOT_ALLOWED,
        "WhatsApp comes with live cloud: this shop has no live cloud year now",
    )
}

#[derive(Deserialize, Default)]
struct StatusQuery {
    refresh: Option<String>,
}

async fn status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<String>,
    ApiQuery(q): ApiQuery<StatusQuery>,
) -> Response {
    let (books_id, _, allowed) = match owned_shop(&state, &headers, &id).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(connect) = state.connect.as_ref() else {
        return Json(json!({
            "available": false, "messaging_allowed": allowed, "connected": false,
        }))
        .into_response();
    };
    let r = connect.status(books_id, q.refresh.as_deref() == Some("1")).await;
    if !r.ok() {
        return connect_failed("read a shop's WhatsApp state", &r);
    }
    let connected = r.body["connected"].as_bool().unwrap_or(false);
    let template = if connected && allowed {
        connect.ensure_bill_template(books_id).await
    } else {
        None
    };
    let late = match (&template, connected) {
        (Some(status), true) => track_template(&state.pool, &state.mail, books_id, status)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(%books_id, error = %e, "bill template: not recorded");
                false
            }),
        _ => false,
    };
    Json(json!({
        "available": true,
        "messaging_allowed": allowed,
        "connected": connected,
        "display_phone_number": r.body["display_phone_number"],
        "verified_name": r.body["verified_name"],
        "quality_rating": r.body["quality_rating"],
        "bill_template": template,
        // Not approved after a day (support was told).
        "bill_template_late": late,
    }))
    .into_response()
}

async fn link(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<String>,
) -> Response {
    let (books_id, name, allowed) = match owned_shop(&state, &headers, &id).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(connect) = state.connect.as_ref() else {
        return unavailable();
    };
    if !allowed {
        return not_allowed();
    }
    let r = connect.signup_link(books_id, name.as_deref().unwrap_or("")).await;
    match r.body["url"].as_str() {
        Some(url) if r.ok() => Json(json!({ "url": url, "expires_at": r.body["expires_at"] })).into_response(),
        _ => connect_failed("ask for a WhatsApp sign-up link", &r),
    }
}

async fn disconnect(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<String>,
) -> Response {
    // Open whatever the entitlement: a lapsed shop may still take its number back.
    let (books_id, _, _) = match owned_shop(&state, &headers, &id).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(connect) = state.connect.as_ref() else {
        return unavailable();
    };
    let r = connect.disconnect(books_id).await;
    if !r.ok() {
        return connect_failed("disconnect a shop's WhatsApp", &r);
    }
    if let Err(e) = sqlx::query("DELETE FROM whatsapp_bill_templates WHERE books_id = $1")
        .bind(books_id)
        .execute(&state.pool)
        .await
    {
        tracing::warn!(%books_id, error = %e, "bill template row not removed");
    }
    Json(json!({ "ok": true, "removed": r.body["removed"] })).into_response()
}

#[derive(Deserialize)]
struct BillIn {
    /// The app's id for this send (its outbox row). A repeat is not resent.
    request_id: String,
    /// The customer's number, country code first (digits; `+` and spaces
    /// are dropped).
    to: String,
    bill_no: String,
    /// The name printed on the bill; the shop's cloud name when empty.
    #[serde(default)]
    shop_name: String,
    pdf_base64: String,
}

/// A template word: one line, no tabs, no run of spaces, at most 60
/// characters (Meta refuses parameters with new lines or 4+ spaces).
pub fn template_word(raw: &str, fallback: &str) -> String {
    let one_line: String = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let cut: String = one_line.chars().take(60).collect();
    if cut.trim().is_empty() {
        fallback.to_string()
    } else {
        cut
    }
}

/// Digits of a phone number, or `None` when it cannot be one (8–15 digits).
pub fn wa_number(raw: &str) -> Option<String> {
    let d: String = raw.chars().filter(char::is_ascii_digit).collect();
    (8..=15).contains(&d.len()).then_some(d)
}

async fn set_send(pool: &sqlx::PgPool, send_id: Uuid, status: &str, message_id: Option<&str>, meta: Option<i64>) {
    let r = sqlx::query(
        "UPDATE whatsapp_sends SET status = $2, message_id = COALESCE($3, message_id),
                error_code = $4, updated_at = now() WHERE send_id = $1",
    )
    .bind(send_id)
    .bind(status)
    .bind(message_id)
    .bind(meta.and_then(|c| i32::try_from(c).ok()))
    .execute(pool)
    .await;
    if let Err(e) = r {
        tracing::error!(error = %e, %send_id, status, "record a WhatsApp send");
    }
}

fn send_out(send_id: Uuid, status: &str, message_id: Option<&str>, repeat: bool) -> Response {
    Json(json!({
        "send_id": send_id.to_string(),
        "status": status,
        "message_id": message_id,
        "repeat": repeat,
    }))
    .into_response()
}

async fn send_bill(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<String>,
    ApiJson(body): ApiJson<BillIn>,
) -> Response {
    let (books_id, cloud_name, allowed) = match owned_shop(&state, &headers, &id).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some(connect) = state.connect.as_ref() else {
        return unavailable();
    };
    if !allowed {
        return not_allowed();
    }
    let request_id = body.request_id.trim();
    if request_id.is_empty() || request_id.len() > 80 {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "request_id is the app's id for this send");
    }
    let Some(to) = wa_number(&body.to) else {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "to is the customer's number with its country code",
        );
    };
    let pdf_len = body.pdf_base64.len() / 4 * 3;
    if body.pdf_base64.is_empty() || pdf_len > MAX_PDF_BYTES {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "pdf_base64 is the bill as a PDF, up to 1 MB");
    }

    // One row per (shop, request): a repeat answers what the first got.
    let send_id = Uuid::new_v4();
    let inserted = sqlx::query(
        "INSERT INTO whatsapp_sends (send_id, books_id, request_id, kind, to_addr, status)
         VALUES ($1, $2, $3, 'bill', $4, 'sending')
         ON CONFLICT (books_id, request_id) DO NOTHING",
    )
    .bind(send_id)
    .bind(books_id)
    .bind(request_id)
    .bind(&to)
    .execute(&state.pool)
    .await;
    match inserted {
        Err(e) => return api::internal("record a WhatsApp send", e),
        Ok(r) if r.rows_affected() == 0 => {
            let row = sqlx::query(
                "SELECT send_id, status, message_id FROM whatsapp_sends WHERE books_id = $1 AND request_id = $2",
            )
            .bind(books_id)
            .bind(request_id)
            .fetch_one(&state.pool)
            .await;
            return match row {
                Ok(row) => send_out(
                    row.get("send_id"),
                    row.get::<String, _>("status").as_str(),
                    row.get::<Option<String>, _>("message_id").as_deref(),
                    true,
                ),
                Err(e) => api::internal("read a WhatsApp send", e),
            };
        }
        Ok(_) => {}
    }

    let bill_no = template_word(&body.bill_no, "-");
    let shop = template_word(&body.shop_name, cloud_name.as_deref().unwrap_or("our shop"));
    let filename = format!("bill-{}.pdf", bill_no.chars().filter(char::is_ascii_alphanumeric).take(24).collect::<String>());

    let up = connect.upload_pdf(books_id, &filename, &body.pdf_base64).await;
    let Some(media_id) = up.body["media_id"].as_str().filter(|_| up.ok()).map(str::to_string) else {
        // Nothing went to the customer: safe to send again.
        set_send(&state.pool, send_id, "failed", None, up.meta_code()).await;
        return if up.status == 409 {
            not_connected()
        } else if up.unknown() || up.status >= 500 && up.meta_code().is_none() {
            connect_failed("upload a bill PDF", &up)
        } else {
            refused(&up)
        };
    };

    let template = json!({
        "to": to,
        "type": "template",
        "template": {
            "name": BILL_TEMPLATE,
            "language": { "code": BILL_TEMPLATE_LANG },
            "components": [
                { "type": "header", "parameters": [
                    { "type": "document", "document": { "id": media_id, "filename": filename } } ] },
                { "type": "body", "parameters": [
                    { "type": "text", "text": bill_no }, { "type": "text", "text": shop } ] }
            ]
        }
    });
    let mut sent = connect.send(books_id, &template).await;
    if !sent.ok() && sent.meta_code().is_some_and(|c| TEMPLATE_NOT_USABLE.contains(&c)) {
        // The template is not usable yet: a plain document still reaches a
        // customer who wrote in the last 24 hours. Make sure the template is
        // on its way for next time.
        let status = connect.ensure_bill_template(books_id).await;
        tracing::info!(%books_id, ?status, "bill template not usable; trying a plain document");
        let doc = json!({
            "to": to,
            "type": "document",
            "document": { "id": media_id, "filename": filename,
                          "caption": format!("Bill {bill_no} from {shop}") }
        });
        sent = connect.send(books_id, &doc).await;
        if !sent.ok() && sent.meta_code().is_some_and(|c| OUTSIDE_WINDOW.contains(&c)) {
            set_send(&state.pool, send_id, "failed", None, sent.meta_code()).await;
            return api::refuse(
                StatusCode::CONFLICT,
                code::WHATSAPP_TEMPLATE_PENDING,
                "Meta has not approved the bill message for this shop yet: try again later",
            );
        }
    }
    if sent.ok() {
        let mid = sent.body["message_id"].as_str();
        set_send(&state.pool, send_id, "accepted", mid, None).await;
        return send_out(send_id, "accepted", mid, false);
    }
    if sent.unknown() {
        set_send(&state.pool, send_id, "unknown", None, None).await;
        return send_out(send_id, "unknown", None, false);
    }
    set_send(&state.pool, send_id, "failed", None, sent.meta_code()).await;
    if sent.status == 409 {
        return not_connected();
    }
    refused(&sent)
}

fn not_connected() -> Response {
    api::refuse(
        StatusCode::CONFLICT,
        code::WHATSAPP_NOT_CONNECTED,
        "this shop has not connected a WhatsApp number",
    )
}

fn refused(r: &ConnectReply) -> Response {
    tracing::warn!(status = r.status, meta = ?r.meta_code(), body = %r.body, "WhatsApp refused a message");
    api::refuse(
        StatusCode::UNPROCESSABLE_ENTITY,
        code::WHATSAPP_REFUSED,
        "WhatsApp did not take this message: check the customer's number",
    )
}

#[derive(Deserialize, Default)]
struct SendsQuery {
    ids: Option<String>,
}

async fn sends(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(id): ApiPath<String>,
    ApiQuery(q): ApiQuery<SendsQuery>,
) -> Response {
    let (books_id, _, _) = match owned_shop(&state, &headers, &id).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    let ids: Vec<String> = q
        .ids
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .take(100)
        .collect();
    let rows = sqlx::query(
        "SELECT request_id, status, message_id, error_code, updated_at FROM whatsapp_sends
         WHERE books_id = $1 AND request_id = ANY($2)",
    )
    .bind(books_id)
    .bind(&ids)
    .fetch_all(&state.pool)
    .await;
    match rows {
        Ok(rows) => Json(json!({
            "sends": rows.iter().map(|r| json!({
                "request_id": r.get::<String, _>("request_id"),
                "status": r.get::<String, _>("status"),
                "message_id": r.get::<Option<String>, _>("message_id"),
                "error_code": r.get::<Option<i32>, _>("error_code"),
                "updated_at": r.get::<chrono::DateTime<Utc>, _>("updated_at").to_rfc3339(),
            })).collect::<Vec<_>>()
        }))
        .into_response(),
        Err(e) => api::internal("read WhatsApp sends", e),
    }
}

/// How far along a status is: a later event never moves a send back.
pub fn status_rank(s: &str) -> i32 {
    match s {
        "accepted" => 1,
        "sent" => 2,
        "delivered" => 3,
        "read" => 4,
        "failed" => 5,
        _ => 0,
    }
}

/// Read Connect's events once: delivery news onto `whatsapp_sends`, and a
/// newly connected shop gets its bill template. Returns how many were read.
pub async fn poll_events(pool: &sqlx::PgPool, connect: &Connect, mail: &MailConfig) -> Result<usize, String> {
    let after: i64 = sqlx::query_scalar("SELECT last_seq FROM connect_event_cursor WHERE id = 1")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let r = connect.events_after(after).await;
    if !r.ok() {
        return Err(format!("Connect events: HTTP {}", r.status));
    }
    let events = r.body["events"].as_array().cloned().unwrap_or_default();
    let mut last = after;
    for e in &events {
        let seq = e["seq"].as_i64().unwrap_or(last);
        match e["kind"].as_str() {
            Some("status") => {
                let (Some(mid), Some(st)) = (e["message_id"].as_str(), e["status"].as_str()) else {
                    last = last.max(seq);
                    continue;
                };
                if status_rank(st) > 0 {
                    sqlx::query(
                        "UPDATE whatsapp_sends SET status = $2, error_code = COALESCE($3, error_code), updated_at = now()
                         WHERE message_id = $1 AND (CASE status
                             WHEN 'accepted' THEN 1 WHEN 'sent' THEN 2 WHEN 'delivered' THEN 3
                             WHEN 'read' THEN 4 WHEN 'failed' THEN 5 ELSE 0 END) < $4",
                    )
                    .bind(mid)
                    .bind(st)
                    .bind(e["error_code"].as_i64().and_then(|c| i32::try_from(c).ok()))
                    .bind(status_rank(st))
                    .execute(pool)
                    .await
                    .map_err(|e| e.to_string())?;
                }
            }
            Some("connected") => {
                if let Some(books_id) = e["client_ref"].as_str().and_then(|s| Uuid::parse_str(s).ok()) {
                    let status = connect.ensure_bill_template(books_id).await;
                    tracing::info!(%books_id, ?status, "shop connected WhatsApp; bill template");
                    if let Some(status) = &status {
                        track_template(pool, mail, books_id, status).await?;
                    }
                }
            }
            _ => {}
        }
        last = last.max(seq);
    }
    if last > after {
        sqlx::query("UPDATE connect_event_cursor SET last_seq = GREATEST(last_seq, $1), updated_at = now() WHERE id = 1")
            .bind(last)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(events.len())
}

/// Poll Connect for as long as the service runs.
pub async fn run_poller(pool: sqlx::PgPool, connect: Connect, mail: MailConfig) {
    let mut templates_checked: Option<std::time::Instant> = None;
    loop {
        if let Err(e) = poll_events(&pool, &connect, &mail).await {
            tracing::warn!(error = %e, "WhatsApp event poll failed");
        }
        if templates_checked.is_none_or(|t| t.elapsed() >= TEMPLATE_CHECK_EVERY) {
            templates_checked = Some(std::time::Instant::now());
            if let Err(e) = check_waiting_templates(&pool, &connect, &mail).await {
                tracing::warn!(error = %e, "bill template check failed");
            }
        }
        tokio::time::sleep(POLL_EVERY).await;
    }
}

/// Meta's statuses that mean the bill message will not be approved without
/// someone acting (`REJECTED`, `PAUSED`, `DISABLED`).
fn template_refused(status: &str) -> bool {
    ["REJECTED", "PAUSED", "DISABLED"].iter().any(|s| status.eq_ignore_ascii_case(s))
}

/// Whether a bill message that has waited `waited_hours` should have support
/// told now (once: not when they already were).
fn template_needs_alert(status: &str, waited_hours: i64, alerted: bool) -> bool {
    !alerted
        && !status.eq_ignore_ascii_case("APPROVED")
        && (template_refused(status) || waited_hours >= TEMPLATE_LATE_HOURS)
}

/// Keep what Meta said about a shop's bill message, and tell support once
/// when it was refused or is late. Returns whether it is late (not approved
/// after a day, or refused).
pub async fn track_template(
    pool: &sqlx::PgPool,
    mail: &MailConfig,
    books_id: Uuid,
    status: &str,
) -> Result<bool, String> {
    let approved = status.eq_ignore_ascii_case("APPROVED");
    let row = sqlx::query(
        r#"
        INSERT INTO whatsapp_bill_templates (books_id, status)
        VALUES ($1, $2)
        ON CONFLICT (books_id) DO UPDATE SET
            waiting_since = CASE
                WHEN upper(whatsapp_bill_templates.status) = 'APPROVED' AND NOT $3 THEN now()
                ELSE whatsapp_bill_templates.waiting_since END,
            alerted_at = CASE WHEN $3 THEN NULL ELSE whatsapp_bill_templates.alerted_at END,
            status = EXCLUDED.status,
            checked_at = now()
        RETURNING (EXTRACT(EPOCH FROM (now() - waiting_since)) / 3600)::BIGINT AS waited_hours,
                  alerted_at IS NOT NULL AS alerted
        "#,
    )
    .bind(books_id)
    .bind(status)
    .bind(approved)
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    let waited_hours: i64 = row.get("waited_hours");
    let alerted: bool = row.get("alerted");
    if template_needs_alert(status, waited_hours, alerted) {
        let shop: Option<String> = sqlx::query_scalar("SELECT display_name FROM books WHERE books_id = $1")
            .bind(books_id)
            .fetch_optional(pool)
            .await
            .map_err(|e| e.to_string())?
            .flatten();
        match crate::mail::send_whatsapp_template_alert(mail, &books_id.to_string(), shop.as_deref(), status, waited_hours).await {
            Ok(()) => {
                sqlx::query("UPDATE whatsapp_bill_templates SET alerted_at = now() WHERE books_id = $1")
                    .bind(books_id)
                    .execute(pool)
                    .await
                    .map_err(|e| e.to_string())?;
                tracing::warn!(%books_id, status, waited_hours, "bill template refused or late: support told");
            }
            Err(e) => tracing::warn!(%books_id, error = %e, "bill template alert not sent; tried again next check"),
        }
    }
    Ok(!approved && (template_refused(status) || waited_hours >= TEMPLATE_LATE_HOURS))
}

/// Ask Meta again about every bill message not approved yet.
pub async fn check_waiting_templates(
    pool: &sqlx::PgPool,
    connect: &Connect,
    mail: &MailConfig,
) -> Result<usize, String> {
    let waiting: Vec<Uuid> =
        sqlx::query_scalar("SELECT books_id FROM whatsapp_bill_templates WHERE upper(status) <> 'APPROVED'")
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
    for books_id in &waiting {
        if let Some(status) = connect.ensure_bill_template(*books_id).await {
            track_template(pool, mail, *books_id, &status).await?;
        }
    }
    Ok(waiting.len())
}

/// A one-page PDF Meta keeps as the bill template's sample header.
pub(crate) const SAMPLE_BILL_PDF: &[u8] = b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 226 300] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >> endobj
4 0 obj << /Length 120 >> stream
BT /F1 12 Tf 20 260 Td (Rani Stores) Tj 0 -24 Td (Bill B-1024) Tj 0 -24 Td (Tea  2 x 20.00) Tj 0 -24 Td (Total  40.00) Tj ET
endstream endobj
5 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
trailer << /Root 1 0 R >>
%%EOF
";

pub(crate) fn base64_std(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            out.push(if i <= chunk.len() { T[((n >> (18 - 6 * i)) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_is_told_once_when_the_bill_message_is_refused_or_late() {
        // Waiting less than a day: nobody is told.
        assert!(!template_needs_alert("PENDING", 0, false));
        assert!(!template_needs_alert("PENDING", 23, false));
        // A day: told, once.
        assert!(template_needs_alert("PENDING", 24, false));
        assert!(!template_needs_alert("PENDING", 48, true));
        // Refused: told at once.
        for refused in ["REJECTED", "PAUSED", "DISABLED", "rejected"] {
            assert!(template_needs_alert(refused, 0, false), "{refused}");
            assert!(!template_needs_alert(refused, 0, true), "{refused}");
        }
        // Approved: never.
        assert!(!template_needs_alert("APPROVED", 100, false));
    }

    #[test]
    fn template_words_are_one_short_line() {
        assert_eq!(template_word("  B-1\n\t 2  ", "-"), "B-1 2");
        assert_eq!(template_word("   ", "-"), "-");
        assert_eq!(template_word(&"x".repeat(80), "-").len(), 60);
        assert_eq!(template_word("ખીચડી ઘર", "-"), "ખીચડી ઘર");
    }

    #[test]
    fn numbers_are_digits_with_a_country_code() {
        assert_eq!(wa_number("+91 98000 00001").as_deref(), Some("919800000001"));
        assert_eq!(wa_number("12345"), None);
        assert_eq!(wa_number(&"9".repeat(16)), None);
    }

    #[test]
    fn a_later_status_only_moves_forward() {
        assert!(status_rank("delivered") > status_rank("sent"));
        assert!(status_rank("read") > status_rank("delivered"));
        assert_eq!(status_rank("weird"), 0);
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64_std(b"Man"), "TWFu");
        assert_eq!(base64_std(b"Ma"), "TWE=");
        assert_eq!(base64_std(b"M"), "TQ==");
        assert!(SAMPLE_BILL_PDF.starts_with(b"%PDF-"));
    }
}
