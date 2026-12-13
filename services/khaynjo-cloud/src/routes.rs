use std::sync::Arc;

use axum::extract::State;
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

async fn healthz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "ok": true,
        "product": "khaynjo",
        "service": "khaynjo-cloud",
        "billing_enabled": state.billing.as_ref().is_some_and(|b| b.enabled),
        "billing_mode": state
            .billing
            .as_ref()
            .map(|b| b.mode.as_str())
            .unwrap_or("off"),
    }))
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
}

#[derive(Deserialize)]
struct SandboxCompleteBody {
    checkout_id: String,
}

#[derive(Deserialize)]
struct ConfirmBody {
    transaction_id: String,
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
                        pricing::OFFER_LIVE_CLOUD | pricing::OFFER_SUPPORT_ONLY | "custom"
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
    if let Err(resp) = require_bearer(&state, &headers).await {
        return resp;
    }
    let Some(cfg) = state.billing.as_ref() else {
        return Json(serde_json::json!({
            "enabled": false,
            "mode": "off",
            "providers": [],
            "default_provider": null
        }))
        .into_response();
    };
    Json(billing::public_config(cfg)).into_response()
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
    };
    match billing::start_checkout(&state.pool, cfg, &account, &req, provider).await {
        Ok(out) => Json(out).into_response(),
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

async fn authed_account(state: &AppState, headers: &HeaderMap) -> Result<db::Account, Response> {
    let claims = require_bearer(state, headers).await?;
    db::ensure_account(
        &state.pool,
        state.product_code,
        &state.verifier.issuer(),
        &claims,
    )
    .await
    .map_err(|e| api::internal("find or create the account", e))
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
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

