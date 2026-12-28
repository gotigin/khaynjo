//! Khaynjo Cloud API client — account, plans, sandbox billing checkout.
//!
//! Base URL: production, or the local API in a development build
//! (`crate::endpoints::cloud_api_base`); `KHAYNJO_CLOUD_API_BASE` may point it
//! elsewhere on the same side. Paid upgrades: same Paddle/mock flow as the
//! site's /account page.

use serde::Deserialize;
use serde::Serialize;

use crate::cloud_auth::{self, AuthSession};

#[derive(Clone, Debug, Deserialize)]
pub struct MeResponse {
    pub account_id: String,
    pub username: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub display_name: Option<String>,
    pub product_code: String,
    pub email_verified_hint: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PlanResponse {
    pub plan_id: String,
    pub sort_order: i32,
    pub title: String,
    pub quota_gb: Option<i32>,
    pub bandwidth_band: String,
    /// Null for Custom (quote).
    pub price_inr_paise: Option<i64>,
    pub includes_live_cloud: bool,
    #[serde(default)]
    pub includes_support: bool,
    #[serde(default)]
    pub configure: bool,
    #[serde(default)]
    pub checkout_ready: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SubscriptionResponse {
    pub plan_id: String,
    pub status: String,
    pub started_at: Option<String>,
    pub ends_at: Option<String>,
    pub title: String,
    pub quota_gb: Option<i32>,
    #[serde(default)]
    pub speed_mbps: Option<f64>,
    pub bandwidth_band: String,
    pub price_inr_paise: Option<i64>,
    pub includes_live_cloud: bool,
    #[serde(default)]
    pub support_included: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BillingConfigResponse {
    pub enabled: bool,
    pub mode: String,
    #[serde(default)]
    pub providers: Vec<String>,
    pub default_provider: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CheckoutResponse {
    pub checkout_id: String,
    pub provider: String,
    pub mode: String,
    pub url: String,
    pub plan_id: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SandboxCompleteResponse {
    pub ok: bool,
    pub plan_id: String,
    pub status: String,
    pub ends_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct CloudBootstrap {
    pub session: AuthSession,
    pub me: MeResponse,
    pub plans: Vec<PlanResponse>,
    pub billing: Option<BillingConfigResponse>,
    pub created_auth: bool,
    /// The account's shops in the cloud (`GET /v1/sync/books`); `None` when
    /// the list could not be read. Says whether the open shop is this
    /// account's (`cloud_auth::ShopOwnership::account_owns`).
    pub shops: Option<Vec<CloudShop>>,
    /// Who may take the open shop's id (`GET /v1/sync/books/{id}/claim`:
    /// `yours`, `free`, `kept_for_you`, `taken`); `None` when not asked or
    /// not answered.
    pub claim: Option<String>,
}

/// A refusal or failure from the cloud API. `code` is the server's stable
/// code (`no_entitlement`, `retrieve_only`, `books_other_account`, …); it is
/// empty when the server gave none (an older server answers plain text).
/// Turns into the `String` most callers put on the status line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudError {
    /// HTTP status; 0 when the API was not reached at all.
    pub http: u16,
    pub code: String,
    pub message: String,
}

impl From<CloudError> for String {
    fn from(e: CloudError) -> Self {
        e.message
    }
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// The error for an HTTP refusal: the server's JSON `{"error", "code"}` when
/// it sends one, else the bare status (as before).
pub fn cloud_error_from_status(http: u16, body: &str) -> CloudError {
    let json = serde_json::from_str::<serde_json::Value>(body).ok();
    let field = |key: &str| {
        json.as_ref()
            .and_then(|v| v.get(key))
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    CloudError {
        http,
        code: field("code").unwrap_or_default(),
        message: field("error").unwrap_or_else(|| format!("Cloud HTTP {http}")),
    }
}

fn bad_response(e: impl std::fmt::Display) -> CloudError {
    CloudError {
        http: 200,
        code: "bad_response".into(),
        message: format!("Cloud response: {e}"),
    }
}

/// The cloud API base, no trailing `/` (`crate::endpoints`).
pub fn api_base() -> String {
    crate::endpoints::cloud_api_base()
}

/// One HTTP agent for every cloud call, so its connections are kept and
/// reused. Before, each call built its own and paid a fresh TLS handshake
/// (about 4.9 KB down and 1.9 KB up, measured against api.khaynjo.com); a
/// sync round makes five calls every 20 s, so the handshakes alone were
/// about 39 GB a year down per Server. Same settings as `ureq::get` had.
fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| ureq::AgentBuilder::new().build())
}

/// Send a request, and once more if the connection broke under it. A kept
/// connection can be dead when it is picked up again: the phone was in the
/// background (Android cuts a backgrounded app's sockets), or the cloud's
/// load balancer closed it while idle. `ureq` sends such a request again by
/// itself only for a GET with no body, so a sync push or a sign-in step
/// right after coming back failed as "Can't reach Khaynjo Cloud" while the
/// internet was fine (vivo, 2026-12-27). The second try opens a fresh
/// connection. Safe to repeat: the cloud keeps each pushed event once
/// (`ON CONFLICT (books_id, event_id) DO NOTHING`), and the other calls
/// read, put or delete the same thing again.
fn send_twice_on_broken_connection(
    send: impl Fn() -> Result<ureq::Response, ureq::Error>,
) -> Result<ureq::Response, ureq::Error> {
    match send() {
        Err(ureq::Error::Transport(t)) if broken_connection(&t) => {
            crate::diag::info(
                crate::diag::Cat::Sync,
                "cloud_retry",
                format!("{} — sending again on a fresh connection", t.kind()),
            );
            send()
        }
        other => other,
    }
}

/// The connection broke while the request was on it (reset, closed, broken
/// pipe): not a sign that the internet is down. No answer at all (no
/// network, a name that does not resolve, a refused connection) is not
/// tried again here.
fn broken_connection(t: &ureq::Transport) -> bool {
    matches!(t.kind(), ureq::ErrorKind::Io)
}

fn bearer_get<T: for<'de> Deserialize<'de>>(path: &str, id_token: &str) -> Result<T, CloudError> {
    let url = format!("{}{path}", api_base());
    let resp = send_twice_on_broken_connection(|| {
        agent()
            .get(&url)
            .set("Authorization", &format!("Bearer {id_token}"))
            .set("Accept", "application/json")
            .call()
    })
        .map_err(|e| map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV))?;
    resp.into_json::<T>()
        .map_err(bad_response)
}

fn bearer_post_json<T: for<'de> Deserialize<'de>, B: Serialize>(
    path: &str,
    id_token: &str,
    body: &B,
) -> Result<T, CloudError> {
    let url = format!("{}{path}", api_base());
    let resp = send_twice_on_broken_connection(|| {
        agent()
            .post(&url)
            .set("Authorization", &format!("Bearer {id_token}"))
            .set("Accept", "application/json")
            .set("Content-Type", "application/json")
            .send_json(body)
    })
        .map_err(|e| map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV))?;
    resp.into_json::<T>()
        .map_err(bad_response)
}

fn bearer_delete_json<T: for<'de> Deserialize<'de>>(path: &str, id_token: &str) -> Result<T, CloudError> {
    let url = format!("{}{path}", api_base());
    let resp = send_twice_on_broken_connection(|| {
        agent()
            .delete(&url)
            .set("Authorization", &format!("Bearer {id_token}"))
            .set("Accept", "application/json")
            .call()
    })
        .map_err(|e| map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV))?;
    resp.into_json::<T>()
        .map_err(bad_response)
}

/// What the shop owner reads when Khaynjo Cloud does not answer at all: no
/// internet, a name that does not resolve, a refused connection. Sign-in,
/// the token refresh and the sync line all say it (`msg_cloud_unreachable`
/// translates it).
pub const CLOUD_UNREACHABLE: &str = "Can't reach Khaynjo Cloud — check the internet connection";

/// The cloud gave no answer at all (an error that is, or ends with, [`CLOUD_UNREACHABLE`]).
pub fn is_unreachable(err: &str) -> bool {
    err.contains(CLOUD_UNREACHABLE)
}

/// [`CLOUD_UNREACHABLE`] for a request that got no answer. What went wrong
/// goes to the device log for support, never to the screen: the raw error
/// spells out the request URL.
pub fn unreachable(what: &str, t: &ureq::Transport) -> String {
    let host = t.url().and_then(|u| u.host_str()).unwrap_or("-");
    let detail = t.message().unwrap_or("");
    crate::diag::warn(
        crate::diag::Cat::Sync,
        "cloud_unreachable",
        format!("{what}: {} at {host} {detail}", t.kind()),
    );
    CLOUD_UNREACHABLE.to_string()
}

fn map_ureq_err(e: ureq::Error, env_hint: &str) -> CloudError {
    match e {
        ureq::Error::Status(code, r) => {
            cloud_error_from_status(code, &r.into_string().unwrap_or_default())
        }
        ureq::Error::Transport(t) => CloudError {
            http: 0,
            code: "unreachable".into(),
            // A development build talks to the local API: its log names
            // the setting that points the app elsewhere.
            message: unreachable(&format!("cloud api ({env_hint})"), &t),
        },
    }
}

pub fn fetch_me(id_token: &str) -> Result<MeResponse, CloudError> {
    bearer_get("/v1/me", id_token)
}

pub fn fetch_plans(id_token: &str) -> Result<Vec<PlanResponse>, CloudError> {
    bearer_get("/v1/plans", id_token)
}

pub fn fetch_subscription(id_token: &str) -> Result<SubscriptionResponse, CloudError> {
    bearer_get("/v1/me/subscription", id_token)
}

pub fn fetch_billing_config(id_token: &str) -> Result<BillingConfigResponse, CloudError> {
    bearer_get("/v1/billing/config", id_token)
}

#[derive(Serialize)]
struct CheckoutBody<'a> {
    plan_id: &'a str,
    provider: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    quota_gb: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speed_mbps: Option<f64>,
    /// Which shop this purchase is for (the server requires it for live cloud).
    #[serde(skip_serializing_if = "Option::is_none")]
    books_id: Option<&'a str>,
    // No agent id / purchase role: an agent is named at checkout on
    // khaynjo.com/account, never in the app (it does not sell).
}

#[derive(Serialize)]
struct SandboxCompleteBody<'a> {
    checkout_id: &'a str,
}

/// Start a live-cloud checkout (GB + Mbps for one shop) at the cloud API.
///
/// The app itself never sells: owners buy on khaynjo.com/shop → /account
/// (the Cloud shop button opens it with `?books=`). This and
/// [`sandbox_complete`] stand in for that page in the local-cloud test.
pub fn start_checkout_configure(
    id_token: &str,
    plan_id: &str,
    provider: &str,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    books_id: Option<&str>,
) -> Result<CheckoutResponse, CloudError> {
    bearer_post_json(
        "/v1/billing/checkout",
        id_token,
        &CheckoutBody {
            plan_id,
            provider,
            quota_gb,
            speed_mbps,
            books_id,
        },
    )
}

/// Mock sandbox only — activates the plan without Paddle UI.
pub fn sandbox_complete(
    id_token: &str,
    checkout_id: &str,
) -> Result<SandboxCompleteResponse, CloudError> {
    bearer_post_json(
        "/v1/billing/sandbox/complete",
        id_token,
        &SandboxCompleteBody { checkout_id },
    )
}

/// A cloud plan price as the pages and docs quote it: whole rupees with
/// Indian digit grouping (CLOUD_PLANS.md § 2.2, "rounded to nearest rupee").
/// The 10 GB + 2.5 Mbps minimum is 1,000,005 paise by the unit formula and
/// reads ₹10,000 — the same as khaynjo.com/shop, not ₹10000 or ₹10,000.05.
pub fn format_plan_price_inr(paise: Option<i64>) -> String {
    match paise {
        None => "Quote".into(),
        Some(0) => "₹0".into(),
        Some(p) => format!("₹{}/yr ex-tax", group_indian((p + 50).div_euclid(100))),
    }
}

/// `1234567` → `12,34,567`: the last three digits, then pairs.
fn group_indian(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let (head, tail) = digits.split_at(digits.len().saturating_sub(3));
    let mut groups: Vec<&str> = Vec::new();
    let mut rest = head;
    while rest.len() > 2 {
        let (more, pair) = rest.split_at(rest.len() - 2);
        groups.push(pair);
        rest = more;
    }
    if !rest.is_empty() {
        groups.push(rest);
    }
    groups.reverse();
    groups.push(tail);
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}", groups.join(","))
}

/// Sign in / register, ensure cloud account, load plan catalogue + billing config.
pub fn continue_and_ensure(
    email: &str,
    password: &str,
    display_name: Option<&str>,
) -> Result<CloudBootstrap, String> {
    let (session, created_auth) = cloud_auth::continue_email(email, password, display_name)?;
    ensure_with_session(session, created_auth)
}

pub fn ensure_with_session(
    session: AuthSession,
    created_auth: bool,
) -> Result<CloudBootstrap, String> {
    ensure_for_shop(session, created_auth, None)
}

/// [`ensure_with_session`], also asking who may take the shop `books_id`
/// (the shop open on this device), for a sign-in on it.
pub fn ensure_for_shop(
    session: AuthSession,
    created_auth: bool,
    books_id: Option<&str>,
) -> Result<CloudBootstrap, String> {
    let session = cloud_auth::ensure_fresh_id_token(&session)?;
    let me = fetch_me(&session.id_token)?;
    let plans = fetch_plans(&session.id_token).unwrap_or_default();
    let billing = fetch_billing_config(&session.id_token).ok();
    let shops = sync_list_books(&session.id_token).ok();
    let claim = books_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .and_then(|id| sync_claim(&session.id_token, id).ok());
    Ok(CloudBootstrap {
        session,
        me,
        plans,
        billing,
        created_auth,
        shops,
        claim,
    })
}

// ---------------------------------------------------------------- cloud sync API

#[derive(Clone, Debug, Deserialize)]
pub struct EnsureBookResponse {
    pub books_id: String,
    #[serde(default)]
    pub created: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CloudFingerprint {
    pub books_id: String,
    pub event_count: i64,
    pub head_seq: i64,
    pub head_event_id: Option<String>,
    pub has_data: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LeaseResponse {
    pub ok: bool,
    pub holder_device_id: String,
    pub expires_at: String,
    #[serde(default)]
    pub stolen: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PushEventBody {
    pub event_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch_id: Option<String>,
    pub event_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema_ver: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hlc: Option<String>,
    pub payload: serde_json::Value,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PushResult {
    pub accepted: usize,
    pub duplicates: usize,
    pub quarantined: usize,
    /// The event ids the cloud set aside (quarantined), as this till sent
    /// them. Empty from a cloud older than the field: then the till cannot
    /// tell which change was refused.
    #[serde(default)]
    pub quarantined_ids: Vec<String>,
    pub head_seq: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PullEvent {
    pub seq: i64,
    pub event_id: String,
    pub device_id: String,
    pub branch_id: String,
    pub event_type: String,
    pub schema_ver: i32,
    pub hlc: String,
    pub payload: serde_json::Value,
    pub received_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PullResponse {
    pub books_id: String,
    pub after_seq: i64,
    pub events: Vec<PullEvent>,
    pub head_seq: i64,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Serialize)]
struct EnsureBookBody<'a> {
    books_id: &'a str,
    display_name: Option<&'a str>,
}

#[derive(Serialize)]
struct RegisterDeviceBody<'a> {
    device_id: &'a str,
    label: Option<&'a str>,
}

#[derive(Serialize)]
struct LeaseBody<'a> {
    device_id: &'a str,
    steal: bool,
}

#[derive(Serialize)]
struct PushBody<'a> {
    device_id: &'a str,
    events: &'a [PushEventBody],
}

pub fn sync_ensure_book(
    id_token: &str,
    books_id: &str,
    display_name: Option<&str>,
) -> Result<EnsureBookResponse, CloudError> {
    bearer_post_json(
        "/v1/sync/books",
        id_token,
        &EnsureBookBody {
            books_id,
            display_name,
        },
    )
}

pub fn sync_fingerprint(id_token: &str, books_id: &str) -> Result<CloudFingerprint, CloudError> {
    bearer_get(
        &format!("/v1/sync/books/{books_id}/fingerprint"),
        id_token,
    )
}

pub fn sync_register_device(
    id_token: &str,
    books_id: &str,
    device_id: &str,
    label: Option<&str>,
) -> Result<serde_json::Value, CloudError> {
    bearer_post_json(
        &format!("/v1/sync/books/{books_id}/devices"),
        id_token,
        &RegisterDeviceBody { device_id, label },
    )
}

pub fn sync_acquire_lease(
    id_token: &str,
    books_id: &str,
    device_id: &str,
    steal: bool,
) -> Result<LeaseResponse, CloudError> {
    bearer_post_json(
        &format!("/v1/sync/books/{books_id}/lease"),
        id_token,
        &LeaseBody { device_id, steal },
    )
}

pub fn sync_push_events(
    id_token: &str,
    books_id: &str,
    device_id: &str,
    events: &[PushEventBody],
) -> Result<PushResult, CloudError> {
    bearer_post_json(
        &format!("/v1/sync/books/{books_id}/push"),
        id_token,
        &PushBody { device_id, events },
    )
}

pub fn sync_pull_events(
    id_token: &str,
    books_id: &str,
    after_seq: i64,
    limit: i64,
) -> Result<PullResponse, CloudError> {
    bearer_get(
        &format!("/v1/sync/books/{books_id}/pull?after_seq={after_seq}&limit={limit}"),
        id_token,
    )
}

/// One shop the signed-in account keeps in Khaynjo Cloud
/// (`GET /v1/sync/books`): what a fresh install lists to bring a shop back.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct CloudShop {
    pub books_id: String,
    /// The shop's name as its owner typed it; never translated.
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub event_count: i64,
    #[serde(default)]
    pub head_seq: i64,
    /// `null`: nothing was bought for this shop.
    #[serde(default)]
    pub entitlement: Option<crate::cloud_sync::ShopEntitlement>,
}

#[derive(Deserialize)]
struct CloudShopList {
    #[serde(default)]
    books: Vec<CloudShop>,
}

/// Every shop of the signed-in account, with its plan. Not gated: an unpaid
/// shop is listed too, so the till can say why it cannot be restored.
pub fn sync_list_books(id_token: &str) -> Result<Vec<CloudShop>, CloudError> {
    bearer_get::<CloudShopList>("/v1/sync/books", id_token).map(|l| l.books)
}

#[derive(Deserialize)]
struct ClaimAnswer {
    #[serde(default)]
    state: String,
}

/// May the signed-in account take this shop id (`GET …/claim`): `yours`,
/// `free` (its account was deleted, nothing kept), `kept_for_you` (a deleted
/// account of the same verified email keeps it), or `taken`.
pub fn sync_claim(id_token: &str, books_id: &str) -> Result<String, CloudError> {
    bearer_get::<ClaimAnswer>(&format!("/v1/sync/books/{books_id}/claim"), id_token).map(|a| a.state)
}

/// This shop's state at the cloud: its plan (`entitlement`, `null` when
/// nothing was bought for it). Read for the plan line under the account in
/// Settings → Khaynjo account (`cloud_sync::plan_line`).
pub fn sync_status(id_token: &str, books_id: &str) -> Result<crate::cloud_sync::ShopStatus, CloudError> {
    bearer_get(&format!("/v1/sync/books/{books_id}/status"), id_token)
}

/// Intentional Backup policy 3 only — destroy this books_id diary on the hub.
pub fn sync_destroy_book(id_token: &str, books_id: &str) -> Result<serde_json::Value, CloudError> {
    bearer_delete_json(&format!("/v1/sync/books/{books_id}"), id_token)
}

/// One photo of the shop in Khaynjo Cloud (`GET …/photos`).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct CloudPhoto {
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub bytes: i64,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Deserialize)]
struct CloudPhotoList {
    #[serde(default)]
    photos: Vec<CloudPhoto>,
}

pub fn sync_list_photos(id_token: &str, books_id: &str) -> Result<Vec<CloudPhoto>, CloudError> {
    bearer_get::<CloudPhotoList>(&format!("/v1/sync/books/{books_id}/photos"), id_token).map(|l| l.photos)
}

/// Send one photo file (WebP or AVIF, at most 500 KB).
pub fn sync_put_photo(
    id_token: &str,
    books_id: &str,
    device_id: &str,
    kind: &str,
    name: &str,
    bytes: &[u8],
) -> Result<serde_json::Value, CloudError> {
    let url = format!(
        "{}/v1/sync/books/{books_id}/photos/{kind}/{name}?device_id={device_id}",
        api_base()
    );
    let content_type = if name.ends_with(".avif") { "image/avif" } else { "image/webp" };
    send_twice_on_broken_connection(|| {
        agent()
            .put(&url)
            .set("Authorization", &format!("Bearer {id_token}"))
            .set("Accept", "application/json")
            .set("Content-Type", content_type)
            .send_bytes(bytes)
    })
        .map_err(|e| map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV))?
        .into_json()
        .map_err(bad_response)
}

/// One photo file as the cloud keeps it.
pub fn sync_get_photo(id_token: &str, books_id: &str, kind: &str, name: &str) -> Result<Vec<u8>, CloudError> {
    use std::io::Read;
    let url = format!("{}/v1/sync/books/{books_id}/photos/{kind}/{name}", api_base());
    let resp = send_twice_on_broken_connection(|| {
        agent()
            .get(&url)
            .set("Authorization", &format!("Bearer {id_token}"))
            .call()
    })
        .map_err(|e| map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(crate::store::max_cloud_bytes(kind) + 1)
        .read_to_end(&mut bytes)
        .map_err(bad_response)?;
    Ok(bytes)
}

pub fn sync_delete_photo(
    id_token: &str,
    books_id: &str,
    device_id: &str,
    kind: &str,
    name: &str,
) -> Result<serde_json::Value, CloudError> {
    bearer_delete_json(
        &format!("/v1/sync/books/{books_id}/photos/{kind}/{name}?device_id={device_id}"),
        id_token,
    )
}

/// Delete what a clear names from the cloud copy (`POST …/clear`).
pub fn sync_clear(id_token: &str, books_id: &str, body: &serde_json::Value) -> Result<serde_json::Value, CloudError> {
    bearer_post_json(&format!("/v1/sync/books/{books_id}/clear"), id_token, body)
}

/// Delete every photo of the shop from the cloud.
pub fn sync_delete_all_photos(id_token: &str, books_id: &str, device_id: &str) -> Result<serde_json::Value, CloudError> {
    bearer_delete_json(&format!("/v1/sync/books/{books_id}/photos?device_id={device_id}"), id_token)
}

/// View on demand (`GET /v1/view/books/{id}/…`): what one screen of another
/// device shows, worked out by the cloud. Read only, not a copy.
pub fn view_get(id_token: &str, books_id: &str, what: &str) -> Result<serde_json::Value, CloudError> {
    bearer_get(&format!("/v1/view/books/{books_id}/{what}"), id_token)
}

/// This shop's WhatsApp as Khaynjo Cloud sees it (`GET /v1/shops/{id}/whatsapp`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct WhatsappState {
    /// False when the cloud has no WhatsApp service set up.
    #[serde(default)]
    pub available: bool,
    /// The shop has a live cloud year now (WhatsApp comes with it).
    #[serde(default)]
    pub messaging_allowed: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub display_phone_number: Option<String>,
    #[serde(default)]
    pub verified_name: Option<String>,
    /// Meta's state of the bill message: `APPROVED`, `PENDING`, … or none.
    #[serde(default)]
    pub bill_template: Option<String>,
    /// Refused, or still not approved after a day (support was told).
    #[serde(default)]
    pub bill_template_late: bool,
}

/// `refresh`: ask Meta again rather than the last answer kept.
pub fn whatsapp_state(id_token: &str, books_id: &str, refresh: bool) -> Result<WhatsappState, CloudError> {
    let q = if refresh { "?refresh=1" } else { "" };
    bearer_get(&format!("/v1/shops/{books_id}/whatsapp{q}"), id_token)
}

#[derive(Clone, Debug, Deserialize)]
pub struct WhatsappLink {
    /// The one-time sign-up page (about 30 minutes).
    pub url: String,
}

/// A one-time link to connect this shop's WhatsApp number in the browser.
pub fn whatsapp_link(id_token: &str, books_id: &str) -> Result<WhatsappLink, CloudError> {
    bearer_post_json(&format!("/v1/shops/{books_id}/whatsapp/link"), id_token, &serde_json::json!({}))
}

pub fn whatsapp_disconnect(id_token: &str, books_id: &str) -> Result<serde_json::Value, CloudError> {
    bearer_delete_json(&format!("/v1/shops/{books_id}/whatsapp"), id_token)
}

#[derive(Clone, Debug, Serialize)]
pub struct WhatsappBillIn<'a> {
    /// The outbox row's id: the cloud sends one bill once per id.
    pub request_id: &'a str,
    /// Country code first, digits.
    pub to: &'a str,
    pub bill_no: &'a str,
    pub shop_name: &'a str,
    pub pdf_base64: &'a str,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WhatsappBillOut {
    /// `accepted`, `unknown`, or for a repeat whatever the first send got.
    pub status: String,
    #[serde(default)]
    pub message_id: Option<String>,
    /// This request id was sent before; nothing new went out.
    #[serde(default)]
    pub repeat: bool,
}

pub fn whatsapp_send_bill(
    id_token: &str,
    books_id: &str,
    bill: &WhatsappBillIn<'_>,
) -> Result<WhatsappBillOut, CloudError> {
    bearer_post_json(&format!("/v1/shops/{books_id}/whatsapp/bill"), id_token, bill)
}

#[cfg(test)]
mod tests {

    /// A kept connection that died while the app was away: the first send
    /// of a push breaks on it and the push goes again on a fresh one, so the
    /// owner never reads "Can't reach Khaynjo Cloud" for it. No answer at
    /// all is not tried again.
    #[test]
    fn a_broken_connection_is_tried_once_more() {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = accepted.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                let n = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut out = stream;
                let mut len = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; len];
                let _ = reader.read_exact(&mut body);
                if n == 0 {
                    // The first connection dies with the request on it.
                    drop(out);
                    continue;
                }
                let _ = out.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}");
            }
        });
        let url = format!("http://127.0.0.1:{port}/v1/sync/books/x/push");
        let resp = send_twice_on_broken_connection(|| {
            agent().post(&url).send_json(serde_json::json!({ "events": [] }))
        })
        .expect("sent again on a fresh connection");
        assert_eq!(resp.status(), 200);
        assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 2);

        // Nothing listens: no answer at all, one try only.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let dead = closed.local_addr().unwrap().port();
        drop(closed);
        let tries = std::cell::Cell::new(0);
        let err = send_twice_on_broken_connection(|| {
            tries.set(tries.get() + 1);
            agent().get(&format!("http://127.0.0.1:{dead}/v1/me")).call()
        });
        assert!(err.is_err());
        assert_eq!(tries.get(), 1, "a refused connection is not a broken one");
    }
    use super::*;

    #[test]
    fn api_base_trims_slash() {
        assert!(!api_base().ends_with('/'));
    }

    /// No answer from the cloud: the shop owner reads that it cannot be
    /// reached, in their language, and never the URL or a developer setting.
    #[test]
    fn a_cloud_that_does_not_answer_reads_as_plain_words() {
        let port = {
            let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            gone.local_addr().unwrap().port()
        };
        let e = ureq::get(&format!("http://127.0.0.1:{port}/v1/me")).call().unwrap_err();
        let err = map_ureq_err(e, crate::endpoints::CLOUD_API_BASE_ENV);
        assert_eq!(err.code, "unreachable");
        assert_eq!(err.message, CLOUD_UNREACHABLE);
        assert_eq!(String::from(err), CLOUD_UNREACHABLE, "the sync line shows this");
        let de = crate::locale::shown_message("de", CLOUD_UNREACHABLE);
        assert_ne!(de.text, CLOUD_UNREACHABLE, "a message the packs translate");
        assert_eq!(de.english, CLOUD_UNREACHABLE);
    }

    /// Sync calls share one connection: five calls to a local server open
    /// one TCP connection, not five (each new one costs a TLS handshake
    /// against the real cloud, the bulk of a Server's yearly download).
    #[test]
    fn cloud_calls_reuse_one_connection() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepted = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = accepted.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut out = stream;
                    loop {
                        let mut line = String::new();
                        // Read one request (no body on GET) up to its blank line.
                        loop {
                            line.clear();
                            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                                return;
                            }
                            if line == "\r\n" {
                                break;
                            }
                        }
                        let body = b"{}";
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
                            body.len()
                        );
                        if out.write_all(head.as_bytes()).and_then(|_| out.write_all(body)).is_err() {
                            return;
                        }
                    }
                });
            }
        });
        for _ in 0..5 {
            let resp = agent()
                .get(&format!("http://127.0.0.1:{port}/v1/sync/books"))
                .call()
                .expect("local answer");
            // Reading the body to its end hands the connection back to the pool.
            let _: serde_json::Value = resp.into_json().unwrap();
        }
        assert_eq!(accepted.load(std::sync::atomic::Ordering::SeqCst), 1, "one connection for five calls");
    }

    #[test]
    fn plan_deserializes_null_custom_price() {
        let raw = r#"{
            "plan_id":"custom","sort_order":5,"title":"Custom",
            "quota_gb":null,"bandwidth_band":"custom","price_inr_paise":null,
            "includes_live_cloud":true,"checkout_ready":false
        }"#;
        let p: PlanResponse = serde_json::from_str(raw).unwrap();
        assert_eq!(p.plan_id, "custom");
        assert!(p.price_inr_paise.is_none());
        assert!(!p.checkout_ready);
        assert_eq!(format_plan_price_inr(p.price_inr_paise), "Quote");
    }

    #[test]
    fn plan_deserializes_live_cloud_configure() {
        let raw = r#"{
            "plan_id":"live_cloud","sort_order":2,"title":"Live cloud",
            "quota_gb":10,"bandwidth_band":"configure","price_inr_paise":900000,
            "includes_live_cloud":true,"includes_support":true,"configure":true,"checkout_ready":true
        }"#;
        let p: PlanResponse = serde_json::from_str(raw).unwrap();
        assert!(p.checkout_ready);
        assert!(p.configure);
        assert!(p.includes_support);
        assert_eq!(format_plan_price_inr(p.price_inr_paise), "₹9,000/yr ex-tax");
    }

    /// The app quotes the price the way khaynjo.com/shop and CLOUD_PLANS.md
    /// do: whole rupees, Indian grouping. The formula is untouched — the
    /// minimum still costs 1,000,005 paise.
    #[test]
    fn plan_price_reads_whole_rupees_like_the_shop() {
        assert_eq!(format_plan_price_inr(Some(1_000_005)), "₹10,000/yr ex-tax");
        assert_eq!(format_plan_price_inr(Some(2_000_010)), "₹20,000/yr ex-tax");
        assert_eq!(format_plan_price_inr(Some(1_666_675)), "₹16,667/yr ex-tax");
        assert_eq!(format_plan_price_inr(Some(12_345_678_900)), "₹12,34,56,789/yr ex-tax");
        assert_eq!(format_plan_price_inr(Some(99_900)), "₹999/yr ex-tax");
        assert_eq!(format_plan_price_inr(Some(0)), "₹0");
        assert_eq!(format_plan_price_inr(None), "Quote");
        assert_eq!(group_indian(100_000), "1,00,000");
        assert_eq!(group_indian(1_000), "1,000");
        assert_eq!(group_indian(7), "7");
    }
}
