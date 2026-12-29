use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde::Serialize;
use uuid::Uuid;

use crate::api::{self, code, ApiJson};
use crate::billing::{self, CheckoutRequest, Provider};
use crate::db;
use crate::pricing;
use crate::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/v1/me", get(me))
        .route("/v1/plans", get(plans))
        .route("/v1/pricing", get(pricing_rules))
        .route("/v1/me/subscription", get(subscription))
        .route("/v1/agents/{agent_id}", get(agent_lookup))
        .route("/v1/ops/agents", post(ops_create_agent))
        .route("/v1/ops/commissions", get(ops_list_commissions))
        .route("/v1/ops/commissions/{entry_id}/paid", post(ops_commission_paid))
        .route(
            "/v1/ops/commissions/late",
            get(crate::late_agent::state_by_ops).post(crate::late_agent::add_by_ops),
        )
        .route(
            "/v1/sales-agent",
            get(crate::late_agent::list_states).post(crate::late_agent::add_by_owner),
        )
        .route("/v1/ops/entitlements/move", post(ops_move_entitlement))
        .route("/v1/ops/entitlements/remove", post(ops_remove_entitlement))
        .route("/v1/billing/config", get(billing_config))
        .route("/v1/billing/checkout", post(billing_checkout))
        .route("/v1/billing/confirm", post(billing_confirm))
        .route(
            "/v1/billing/sandbox/complete",
            post(billing_sandbox_complete),
        )
        .route(
            "/v1/billing/webhooks/paddle",
            post(billing::handle_paddle_webhook),
        )
}

/// Liveness for the load balancer. `ok` is false, with a 503, when the
/// database does not answer within two seconds: a task that cannot reach its
/// Postgres cannot serve sign-in, billing or sync, so it must not be counted
/// healthy.
async fn healthz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let db_ok = matches!(
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            sqlx::query("SELECT 1").execute(&state.pool),
        )
        .await,
        Ok(Ok(_))
    );
    if !db_ok {
        tracing::warn!("healthz: database did not answer");
    }
    let status = if db_ok { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(serde_json::json!({
        "ok": db_ok,
        "database": if db_ok { "ok" } else { "unreachable" },
        "product": "khaynjo",
        "service": "khaynjo-cloud",
        "billing_enabled": state.billing.as_ref().is_some_and(|b| b.enabled),
        "billing_mode": state
            .billing
            .as_ref()
            .map(|b| b.mode.as_str())
            .unwrap_or("off"),
        // How a paid year is sold by this build: once, no automatic renewal
        // (owner's decision 7). `scripts/live-billing-flip.sh` will not
        // switch an API to live money without it — an older build sold a
        // recurring yearly price that renewed without extending the shop.
        "billing_year": "prepaid",
    })))
}

#[derive(Serialize)]
struct MeResponse {
    account_id: String,
    username: String,
    email: Option<String>,
    phone: Option<String>,
    display_name: Option<String>,
    product_code: &'static str,
    email_verified_hint: bool,
}

#[derive(Serialize)]
struct PlanResponse {
    plan_id: String,
    sort_order: i32,
    title: String,
    quota_gb: Option<i32>,
    bandwidth_band: String,
    price_inr_paise: Option<i64>,
    includes_live_cloud: bool,
    /// Dedicated support bundled or sold alone.
    includes_support: bool,
    /// Buyer configures GB + Mbps at checkout.
    configure: bool,
    checkout_ready: bool,
}

#[derive(Serialize)]
struct SubscriptionResponse {
    plan_id: String,
    status: String,
    started_at: String,
    ends_at: Option<String>,
    title: String,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    bandwidth_band: String,
    price_inr_paise: Option<i64>,
    includes_live_cloud: bool,
    support_included: bool,
}

#[derive(Deserialize)]
struct CheckoutBody {
    plan_id: String,
    #[serde(default)]
    quota_gb: Option<i32>,
    #[serde(default)]
    speed_mbps: Option<f64>,
    /// Which shop this live_cloud purchase is for (required for live_cloud).
    #[serde(default)]
    books_id: Option<String>,
    #[serde(default)]
    provider: Option<String>,
    /// Public agent id (optional). With purchase_role, attributes commission.
    #[serde(default)]
    agent_id: Option<String>,
    /// sales | support | sales_and_support
    #[serde(default)]
    purchase_role: Option<String>,
}

#[derive(Deserialize)]
struct SandboxCompleteBody {
    checkout_id: String,
}

#[derive(Deserialize)]
struct ConfirmBody {
    transaction_id: String,
}

#[derive(Deserialize)]
struct AgentLookupQuery {
    /// When set with a bearer that owns the shop, filters roles for already-purchased.
    #[serde(default)]
    books_id: Option<String>,
}

#[derive(Serialize)]
struct AgentLookupResponse {
    agent_id: String,
    display_name: String,
    agent_type: String,
    allowed_roles: Vec<&'static str>,
    already_purchased: bool,
}

async fn agent_lookup(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    Query(q): Query<AgentLookupQuery>,
) -> Response {
    // Same gate as pricing — signed-in customers only.
    if let Err(resp) = require_bearer(&state, &headers).await {
        return resp;
    }
    let Some(agent) = (match db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(a) => a,
        Err(e) => return api::internal("agent lookup", e),
    }) else {
        return api::refuse(
            StatusCode::NOT_FOUND,
            code::AGENT_NOT_FOUND,
            "no active agent with that agent id",
        );
    };
    let Some(agent_type) = crate::agents::AgentType::parse(&agent.agent_type) else {
        return api::refuse(
            StatusCode::NOT_FOUND,
            code::AGENT_NOT_FOUND,
            "agent record is misconfigured",
        );
    };
    let mut already = false;
    if let Some(raw) = q.books_id.as_deref() {
        if let Ok(account) = authed_account(&state, &headers).await {
            if let Ok(bid) = Uuid::parse_str(raw.trim()) {
                if db::book_owned_by(&state.pool, account.account_id, bid)
                    .await
                    .unwrap_or(false)
                {
                    if let Ok(Some(ent)) = db::shop_entitlement_for(&state.pool, bid).await {
                        already = ent.includes_live_cloud
                            && ent.status == "active"
                            && crate::entitlement::coverage(chrono::Utc::now(), ent.ends_at)
                                .is_covered();
                    }
                }
            }
        }
    }
    let allowed_roles: Vec<&'static str> =
        crate::agents::allowed_purchase_roles(agent_type, already)
            .into_iter()
            .map(|r| r.as_str())
            .collect();
    Json(AgentLookupResponse {
        agent_id: agent.agent_id,
        display_name: agent.display_name,
        agent_type: agent.agent_type,
        allowed_roles,
        already_purchased: already,
    })
    .into_response()
}

#[derive(Deserialize)]
struct OpsCreateAgentBody {
    agent_id: String,
    login_email: String,
    #[serde(default)]
    display_name: Option<String>,
    /// sales | support | sales_and_support
    agent_type: String,
}

#[derive(Deserialize)]
struct OpsCommissionsQuery {
    #[serde(default)]
    limit: Option<i64>,
    /// unpaid (default) | paid | void | all
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
struct OpsCommissionPaidBody {
    /// The day the agent was paid, `YYYY-MM-DD`.
    paid_on: String,
    /// `bank` or `upi`.
    method: String,
    /// The bank or UPI reference of the payment.
    reference: String,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct OpsMoveEntitlementBody {
    from_books_id: String,
    to_books_id: String,
}

#[derive(Deserialize)]
struct OpsRemoveEntitlementBody {
    books_id: String,
    /// The year taken away is not the one that earned a sales agent's
    /// share (rare): leave that share as it is.
    #[serde(default)]
    keep_agent_share: bool,
}

fn ops_books_id(raw: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(raw.trim()).map_err(|_| {
        api::refuse(StatusCode::BAD_REQUEST, code::INVALID_BOOKS_ID, "books_id is not a shop id")
    })
}

fn ops_entitlement_json(row: &db::ShopEntitlementRow) -> serde_json::Value {
    serde_json::json!({
        "books_id": row.books_id,
        "account_id": row.account_id,
        "plan_id": row.plan_id,
        "status": row.status,
        "started_at": row.started_at,
        "ends_at": row.ends_at,
        "quota_gb": row.quota_gb,
        "speed_mbps": row.speed_mbps,
    })
}

fn ops_entitlement_err(e: db::OpsEntitlementError) -> Response {
    use db::OpsEntitlementError::*;
    match e {
        NotRegistered(id) => api::refuse(StatusCode::NOT_FOUND, code::BOOKS_NOT_REGISTERED, &format!("no shop {id} in the cloud")),
        OtherAccount => api::refuse(StatusCode::BAD_REQUEST, code::BOOKS_OTHER_ACCOUNT, "the two shops belong to different accounts"),
        NoEntitlement(id) => api::refuse(StatusCode::NOT_FOUND, code::NO_ENTITLEMENT, &format!("shop {id} has no entitlement")),
        TargetHasEntitlement(id) => api::refuse(
            StatusCode::CONFLICT,
            code::ENTITLEMENT_EXISTS,
            &format!("shop {id} has an entitlement already; remove it first if it should go"),
        ),
        SameShop => api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "from and to are the same shop"),
        Db(e) => api::internal("move or remove a shop's entitlement", e),
    }
}

/// `POST /v1/ops/entitlements/move` — support moves a shop's paid year to
/// another shop of the same account (`db::ops_move_shop_entitlement`).
async fn ops_move_entitlement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<OpsMoveEntitlementBody>,
) -> Response {
    if let Err(resp) = require_ops(&state, &headers) {
        return resp;
    }
    let (from, to) = match (ops_books_id(&body.from_books_id), ops_books_id(&body.to_books_id)) {
        (Ok(f), Ok(t)) => (f, t),
        (Err(r), _) | (_, Err(r)) => return r,
    };
    match db::ops_move_shop_entitlement(&state.pool, from, to).await {
        Ok(row) => Json(serde_json::json!({ "ok": true, "moved": ops_entitlement_json(&row) })).into_response(),
        Err(e) => ops_entitlement_err(e),
    }
}

/// `POST /v1/ops/entitlements/remove` — support removes a shop's
/// entitlement after a refund (`db::ops_remove_shop_entitlement`). The
/// refunded year's unpaid sales agent share is cancelled with it and listed
/// in the answer (`agent_share_cancelled`), unless `keep_agent_share`; one
/// already paid to the agent is left and listed (`agent_share_already_paid`).
async fn ops_remove_entitlement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<OpsRemoveEntitlementBody>,
) -> Response {
    if let Err(resp) = require_ops(&state, &headers) {
        return resp;
    }
    let books_id = match ops_books_id(&body.books_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match db::ops_remove_shop_entitlement(&state.pool, books_id, body.keep_agent_share).await {
        Ok((row, shares)) => Json(serde_json::json!({
            "ok": true,
            "removed": ops_entitlement_json(&row),
            "agent_share_cancelled": shares.cancelled.iter().map(commission_json).collect::<Vec<_>>(),
            "agent_share_already_paid": shares.already_paid.iter().map(commission_json).collect::<Vec<_>>(),
        }))
        .into_response(),
        Err(e) => ops_entitlement_err(e),
    }
}

pub(crate) fn require_ops(state: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    let Some(expected) = state.ops_token.as_deref().filter(|s| !s.is_empty()) else {
        return Err(api::refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            code::OPS_DISABLED,
            "ops routes are not configured (set KHAYNJO_OPS_TOKEN)",
        ));
    };
    let got = headers
        .get("X-Ops-Token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            bearer_token(headers).and_then(|t| {
                t.strip_prefix("ops:")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
        });
    match got.as_deref() {
        Some(token) if token == expected => Ok(()),
        _ => Err(api::unauthorized("ops token required")),
    }
}

async fn ops_create_agent(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<OpsCreateAgentBody>,
) -> Response {
    if let Err(resp) = require_ops(&state, &headers) {
        return resp;
    }
    let agent_id = body.agent_id.trim();
    let email = body.login_email.trim();
    if agent_id.is_empty() || agent_id.len() > 64 {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "agent_id is required (max 64 characters)",
        );
    }
    if email.is_empty() || !email.contains('@') {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "login_email is required",
        );
    }
    let Some(agent_type) = crate::agents::AgentType::parse(&body.agent_type) else {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "agent_type must be sales, support, or sales_and_support",
        );
    };
    let display = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(agent_id);
    match db::insert_internal_agent(
        &state.pool,
        agent_id,
        email,
        display,
        agent_type.as_str(),
    )
    .await
    {
        Ok(agent) => Json(serde_json::json!({
            "ok": true,
            "person_id": agent.person_id.to_string(),
            "agent_id": agent.agent_id,
            "agent_type": agent.agent_type,
            "display_name": agent.display_name,
            "login_email": email.to_ascii_lowercase(),
        }))
        .into_response(),
        Err(e) => {
            if e.as_database_error()
                .and_then(|d| d.code())
                .as_deref()
                == Some("23505")
            {
                api::refuse(
                    StatusCode::CONFLICT,
                    code::BAD_REQUEST,
                    "agent_id or login_email already exists",
                )
            } else {
                api::internal("create agent", e)
            }
        }
    }
}

pub(crate) fn commission_json(r: &db::CommissionOwedRow) -> serde_json::Value {
    serde_json::json!({
        "entry_id": r.entry_id.to_string(),
        "person_id": r.person_id.to_string(),
        "agent_id": r.agent_id,
        "checkout_id": r.checkout_id.to_string(),
        "books_id": r.books_id.map(|b| b.to_string()),
        "purchase_role": r.purchase_role,
        "rate_bps": r.rate_bps,
        "selling_price_paise": r.selling_price_paise,
        "owed_paise": r.owed_paise,
        "status": r.status,
        "created_at": r.created_at.to_rfc3339(),
        "paid_on": r.paid_on.map(|d| d.to_string()),
        "paid_method": r.paid_method,
        "paid_reference": r.paid_reference,
        "paid_note": r.paid_note,
        "voided_at": r.voided_at.map(|t| t.to_rfc3339()),
        "void_reason": r.void_reason,
    })
}

async fn ops_list_commissions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<OpsCommissionsQuery>,
) -> Response {
    if let Err(resp) = require_ops(&state, &headers) {
        return resp;
    }
    let Some(filter) = db::CommissionFilter::parse(q.status.as_deref()) else {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "status is unpaid, paid, void or all",
        );
    };
    let limit = q.limit.unwrap_or(100);
    let rows = match db::list_commission_owed(&state.pool, filter, limit).await {
        Ok(r) => r,
        Err(e) => return api::internal("list commissions", e),
    };
    let entries: Vec<_> = rows.iter().map(commission_json).collect();
    Json(serde_json::json!({ "ok": true, "entries": entries })).into_response()
}

/// `POST /v1/ops/commissions/{entry_id}/paid` — Gotigin paid an agent's
/// share by bank or UPI (outside Khaynjo) and records it here, once.
async fn ops_commission_paid(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(entry_id): Path<String>,
    ApiJson(body): ApiJson<OpsCommissionPaidBody>,
) -> Response {
    if let Err(resp) = require_ops(&state, &headers) {
        return resp;
    }
    let Ok(entry_id) = Uuid::parse_str(entry_id.trim()) else {
        return api::refuse(StatusCode::NOT_FOUND, code::AGENT_SHARE_NOT_FOUND, "that is not an agent share's entry id");
    };
    let Ok(paid_on) = chrono::NaiveDate::parse_from_str(body.paid_on.trim(), "%Y-%m-%d") else {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "paid_on is the day paid, like 2026-12-29");
    };
    let today = chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap()).date_naive();
    if paid_on > today {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "paid_on is in the future: record a payment once it is made");
    }
    let method = body.method.trim().to_ascii_lowercase();
    if method != "bank" && method != "upi" {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "method is bank or upi");
    }
    let reference = body.reference.trim();
    if reference.is_empty() || reference.chars().count() > 200 {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "reference is the bank or UPI reference of the payment (at most 200 characters)");
    }
    let note = body.note.trim();
    if note.chars().count() > 1000 {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "note is at most 1000 characters");
    }
    let payment = db::CommissionPayment {
        paid_on,
        method,
        reference: reference.to_string(),
        note: note.to_string(),
    };
    match db::mark_commission_paid(&state.pool, entry_id, &payment).await {
        Ok(row) => Json(serde_json::json!({ "ok": true, "entry": commission_json(&row) })).into_response(),
        Err(db::MarkCommissionPaidError::NotFound) => {
            api::refuse(StatusCode::NOT_FOUND, code::AGENT_SHARE_NOT_FOUND, "no agent share with that entry id")
        }
        Err(db::MarkCommissionPaidError::AlreadyPaid(row)) => {
            let msg = format!(
                "this share is already recorded as paid ({} by {}, reference {})",
                row.paid_on.map(|d| d.to_string()).unwrap_or_default(),
                row.paid_method.unwrap_or_default(),
                row.paid_reference.unwrap_or_default()
            );
            api::refuse(StatusCode::CONFLICT, code::AGENT_SHARE_ALREADY_PAID, &msg)
        }
        Err(db::MarkCommissionPaidError::Cancelled) => api::refuse(
            StatusCode::CONFLICT,
            code::AGENT_SHARE_CANCELLED,
            "this share was cancelled by a refund: nothing is owed",
        ),
        Err(db::MarkCommissionPaidError::Db(e)) => api::internal("mark agent share paid", e),
    }
}

async fn me(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    match authed_account(&state, &headers).await {
        Ok(account) => Json(MeResponse {
            account_id: account.account_id.to_string(),
            username: account.username,
            email: account.email,
            phone: account.phone,
            display_name: account.display_name,
            product_code: state.product_code,
            email_verified_hint: account.email_verified_hint,
        })
        .into_response(),
        Err(resp) => resp,
    }
}

async fn pricing_rules(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    // Same auth gate as /v1/plans so anonymous scrapers do not pull rates.
    if let Err(resp) = require_bearer(&state, &headers).await {
        return resp;
    }
    Json(pricing::pricing_public_json()).into_response()
}

async fn plans(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(resp) = require_bearer(&state, &headers).await {
        return resp;
    }
    let billing = state.billing.as_ref();
    match db::list_plans(&state.pool).await {
        Ok(rows) => {
            let body: Vec<PlanResponse> = rows
                .into_iter()
                .map(|p| {
                    let configure = p.plan_id == pricing::OFFER_LIVE_CLOUD;
                    let includes_support = matches!(
                        p.plan_id.as_str(),
                        pricing::OFFER_LIVE_CLOUD | pricing::OFFER_SUPPORT_ONLY | pricing::OFFER_CUSTOM
                    ) || (p.includes_live_cloud
                        && p.plan_id != pricing::OFFER_FREE);
                    let checkout_ready = billing.is_some_and(|b| {
                        b.enabled
                            && pricing::is_self_serve_offer(&p.plan_id)
                            && (b.provider_enabled(Provider::Mock)
                                || (b.provider_enabled(Provider::Paddle)
                                    && billing::paddle_can_sell(b, &p)))
                    });
                    PlanResponse {
                        plan_id: p.plan_id,
                        sort_order: p.sort_order,
                        title: p.title,
                        quota_gb: p.quota_gb,
                        bandwidth_band: p.bandwidth_band,
                        price_inr_paise: p.price_inr_paise,
                        includes_live_cloud: p.includes_live_cloud,
                        includes_support,
                        configure,
                        checkout_ready,
                    }
                })
                .collect();
            Json(body).into_response()
        }
        Err(e) => api::internal("list plans", e),
    }
}

async fn subscription(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    match db::subscription_for(&state.pool, account.account_id).await {
        Ok(Some(s)) => Json(SubscriptionResponse {
            plan_id: s.plan_id,
            status: s.status,
            started_at: s.started_at.to_rfc3339(),
            ends_at: s.ends_at.map(|t| t.to_rfc3339()),
            title: s.title,
            quota_gb: s.quota_gb,
            speed_mbps: s.speed_mbps,
            bandwidth_band: s.bandwidth_band,
            price_inr_paise: s.price_inr_paise,
            includes_live_cloud: s.includes_live_cloud,
            support_included: s.support_included,
        })
        .into_response(),
        Ok(None) => api::refuse(
            StatusCode::NOT_FOUND,
            code::NO_SUBSCRIPTION,
            "this account has no subscription row",
        ),
        Err(e) => api::internal("read the account's subscription", e),
    }
}

async fn billing_config(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return Json(serde_json::json!({
            "enabled": false,
            "mode": "off",
            "providers": [],
            "default_provider": null
        }))
        .into_response();
    };
    let customer = match db::latest_paddle_customer(&state.pool, account.account_id).await {
        Ok(c) => c,
        Err(e) => return api::internal("read the account's Paddle customer", e),
    };
    Json(billing::public_config(cfg, customer)).into_response()
}

async fn billing_checkout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CheckoutBody>,
) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return billing_disabled();
    };
    let provider = match body.provider.as_deref() {
        Some(raw) => match Provider::parse(raw) {
            Some(p) => p,
            None => {
                return api::refuse(
                    StatusCode::BAD_REQUEST,
                    code::BAD_REQUEST,
                    "provider must be mock or paddle",
                )
            }
        },
        None => cfg.default_provider,
    };
    let req = CheckoutRequest {
        plan_id: body.plan_id,
        quota_gb: body.quota_gb,
        speed_mbps: body.speed_mbps,
        books_id: body.books_id,
        agent_id: body.agent_id,
        purchase_role: body.purchase_role,
    };
    match billing::start_checkout(&state.pool, cfg, &account, &req, provider).await {
        Ok(out) => {
            // A house account's checkout is already activated (free): the
            // same confirmation mail as a paid one, with its end date.
            if out.provider == crate::house::PROVIDER {
                if let (Ok(Some(sub)), Some(email)) = (
                    db::subscription_for(&state.pool, account.account_id).await,
                    account.email.as_ref(),
                ) {
                    let title = db::plan_by_id(&state.pool, &sub.plan_id)
                        .await
                        .ok()
                        .flatten()
                        .map(|p| p.title)
                        .unwrap_or_else(|| sub.plan_id.clone());
                    let ends = sub
                        .ends_at
                        .map(|t| t.to_rfc3339())
                        .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
                    if let Err(e) =
                        crate::mail::send_plan_activated(&state.mail, email, &title, &ends).await
                    {
                        tracing::warn!(error = %e, "house checkout: plan confirmation email failed");
                    }
                }
            }
            Json(out).into_response()
        }
        Err(e) => e.into_response(),
    }
}

async fn billing_confirm(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<ConfirmBody>,
) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return billing_disabled();
    };
    match billing::confirm_paddle_transaction(
        &state.pool,
        cfg,
        &account,
        body.transaction_id.trim(),
    )
    .await
    {
        Ok((plan_id, ends_at, outcome)) => {
            let title = db::plan_by_id(&state.pool, &plan_id)
                .await
                .ok()
                .flatten()
                .map(|p| p.title)
                .unwrap_or_else(|| plan_id.clone());
            let ends = ends_at.unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
            // One mail per purchase: only the call that activated it.
            if let (billing::Activation::Activated, Some(email)) = (outcome, account.email.as_ref()) {
                if let Err(e) =
                    crate::mail::send_plan_activated(&state.mail, email, &title, &ends).await
                {
                    tracing::warn!(error = %e, "confirm: plan confirmation email failed");
                }
            }
            // Paid for nothing: the payer and support hear of it once.
            if outcome == billing::Activation::SupersededNow {
                let reference = body.transaction_id.trim();
                let details = format!("account: {}\nfound by: the account page's confirm", account.account_id);
                if let Err(e) = crate::mail::send_payment_held(
                    &state.mail,
                    account.email.as_deref(),
                    &title,
                    reference,
                    &details,
                )
                .await
                {
                    tracing::warn!(error = %e, "confirm: payment-held email failed");
                }
            }
            Json(serde_json::json!({
                "ok": true,
                "plan_id": plan_id,
                "ends_at": ends,
                "outcome": outcome.as_str(),
            }))
            .into_response()
        }
        Err(e) => e.into_response(),
    }
}

async fn billing_sandbox_complete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<SandboxCompleteBody>,
) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return billing_disabled();
    };
    let checkout_id = match Uuid::parse_str(&body.checkout_id) {
        Ok(id) => id,
        Err(_) => {
            return api::refuse(
                StatusCode::BAD_REQUEST,
                code::BAD_REQUEST,
                "checkout_id is not a checkout id",
            )
        }
    };
    match billing::complete_mock_checkout(&state.pool, cfg, &account, checkout_id).await {
        Ok(outcome) => {
            // One mail per purchase: only the call that activated it.
            let activated_now = outcome == billing::Activation::Activated;
            if !activated_now {
                // a repeat of an already completed checkout: nothing to announce
            } else if let Ok(Some(sub)) =
                db::subscription_for(&state.pool, account.account_id).await
            {
                let title = db::plan_by_id(&state.pool, &sub.plan_id)
                    .await
                    .ok()
                    .flatten()
                    .map(|p| p.title)
                    .unwrap_or_else(|| sub.plan_id.clone());
                let ends = sub
                    .ends_at
                    .map(|t| t.to_rfc3339())
                    .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());
                if let Some(ref email) = account.email {
                    if let Err(e) =
                        crate::mail::send_plan_activated(&state.mail, email, &title, &ends).await
                    {
                        tracing::warn!(error = %e, "mock complete: plan confirmation email failed");
                    }
                }
            }
            match db::subscription_for(&state.pool, account.account_id).await {
                Ok(Some(s)) => Json(serde_json::json!({
                    "ok": true,
                    "plan_id": s.plan_id,
                    "status": s.status,
                    "ends_at": s.ends_at.map(|t| t.to_rfc3339()),
                    "outcome": outcome.as_str(),
                }))
                .into_response(),
                Ok(None) => api::internal(
                    "sandbox complete",
                    "the account's subscription row is missing after activation",
                ),
                Err(e) => api::internal("read the subscription after sandbox complete", e),
            }
        }
        Err(e) => e.into_response(),
    }
}

fn billing_disabled() -> Response {
    api::refuse(
        StatusCode::SERVICE_UNAVAILABLE,
        code::BILLING_DISABLED,
        billing::MSG_BILLING_DISABLED,
    )
}

async fn require_bearer(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<crate::auth::FirebaseClaims, Response> {
    let token = bearer_token(headers).ok_or_else(|| api::unauthorized("no bearer token"))?;
    state.verifier.verify(&token).await.map_err(api::unauthorized)
}

pub(crate) async fn authed_account(state: &AppState, headers: &HeaderMap) -> Result<db::Account, Response> {
    let claims = require_bearer(state, headers).await?;
    let account = db::ensure_account(
        &state.pool,
        state.product_code,
        &state.verifier.issuer(),
        &claims,
    )
    .await
    .map_err(|e| api::internal("find or create the account", e))?;
    Ok(crate::house::on_sign_in(&state.house, &claims, account))
}

pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = raw
        .strip_prefix("Bearer ")
        .or_else(|| raw.strip_prefix("bearer "))?;
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

