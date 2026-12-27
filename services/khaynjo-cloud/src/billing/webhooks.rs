use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{ConnectInfo, State};
use axum::Extension;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{self, code};
use crate::db;
use crate::mail;
use crate::AppState;

use super::config::Provider;
use super::paddle_ips::Gate;
use super::{activate_subscription, paddle, Activation};

/// The product a Khaynjo checkout names in its Paddle custom_data
/// (`paddle::create_checkout`). The four apps sell through one Paddle seller
/// account, so a webhook destination may receive every app's events.
const PRODUCT: &str = "khaynjo";

async fn send_activation_mail(
    state: &AppState,
    account_id: Uuid,
    plan_id: &str,
    books_id: Option<Uuid>,
) -> Result<(), String> {
    let account = db::account_by_id(&state.pool, account_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "account not found for mail".to_string())?;
    let email = account.email.unwrap_or_default();
    let plan = db::plan_by_id(&state.pool, plan_id)
        .await
        .map_err(|e| e.to_string())?;
    let title = plan.map(|p| p.title).unwrap_or_else(|| plan_id.to_string());
    // The shop's own end: a year bought before the last one ended runs on
    // from it, so it is not always a year from today.
    let shop_end = match books_id {
        Some(bid) => db::shop_entitlement_for(&state.pool, bid)
            .await
            .map_err(|e| e.to_string())?
            .and_then(|e| e.ends_at),
        None => None,
    };
    let ends = shop_end
        .unwrap_or_else(|| chrono::Utc::now() + chrono::Duration::days(365))
        .to_rfc3339();
    mail::send_plan_activated(&state.mail, &email, &title, &ends).await
}

/// `POST /v1/billing/webhooks/paddle`.
///
/// Only `transaction.completed` pays for anything, and only for the checkout
/// this service made with that transaction (`data.id`): that checkout is
/// activated as it was made. Nothing in the event's custom_data is trusted —
/// a buyer can write it. Every other signed event is answered 200 and
/// changes nothing: `subscription.*`, another app's event, and a completed
/// payment no checkout of this service carries (kept as handled, and logged
/// for a person).
/// A payment that changed nothing: tell the payer and support (once).
async fn send_held_mail(
    state: &AppState,
    checkout: &db::CheckoutRow,
    reference: &str,
) -> Result<(), String> {
    let account = db::account_by_id(&state.pool, checkout.account_id)
        .await
        .map_err(|e| e.to_string())?;
    let title = db::plan_by_id(&state.pool, &checkout.plan_id)
        .await
        .map_err(|e| e.to_string())?
        .map(|p| p.title)
        .unwrap_or_else(|| checkout.plan_id.clone());
    let details = format!(
        "account: {}\nshop: {}\ncheckout: {}\nfound by: the Paddle webhook",
        checkout.account_id,
        checkout.books_id.map(|b| b.to_string()).unwrap_or_else(|| "(none)".into()),
        checkout.checkout_id,
    );
    let email = account.and_then(|a| a.email);
    mail::send_payment_held(&state.mail, email.as_deref(), &title, reference, &details).await
}

pub async fn handle_paddle_webhook(
    State(state): State<Arc<AppState>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let disabled = || {
        api::refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            code::BILLING_DISABLED,
            super::MSG_BILLING_DISABLED,
        )
    };
    let Some(cfg) = state.billing.as_ref() else {
        return disabled();
    };
    if !cfg.enabled {
        return disabled();
    }
    let secret = match cfg.paddle_webhook_secret.as_deref() {
        Some(s) => s,
        None => {
            return api::refuse(
                StatusCode::SERVICE_UNAVAILABLE,
                code::PROVIDER_UNAVAILABLE,
                "the Paddle webhook is not set up on this API",
            )
        }
    };
    let body = match body {
        Ok(body) => body,
        Err(rejection) => {
            return api::refuse(
                rejection.status(),
                code::BAD_REQUEST,
                "the webhook body could not be read",
            )
        }
    };
    let sig = match headers
        .get("Paddle-Signature")
        .and_then(|v| v.to_str().ok())
    {
        Some(s) => s,
        None => {
            return api::refuse(
                StatusCode::BAD_REQUEST,
                code::BAD_REQUEST,
                "the Paddle-Signature header is missing",
            )
        }
    };
    // Only Paddle's own addresses may deliver (`paddle_ips`); the signature
    // is checked as well, whatever the gate says.
    if let Some(ips) = cfg.paddle_ips.as_ref() {
        match ips.check(peer.map(|Extension(ConnectInfo(addr))| addr), &headers).await {
            Gate::Listed(_) => {}
            Gate::NoList(why) => {
                tracing::warn!(%why, "paddle webhook: sender not checked against Paddle's IP list; the signature decides");
            }
            Gate::NotListed(ip) => {
                if paddle::verify_signature(secret, sig, &body).is_ok() {
                    // A correctly signed event from an unlisted address: the
                    // list or the network path has changed. Paddle retries
                    // it; a person must look now.
                    tracing::error!(%ip, list = ips.url(), "paddle webhook: SIGNED event refused because its sender is not on Paddle's IP list; check the load balancer and Paddle's /ips (PADDLE_WEBHOOK_IP_CHECK=0 turns this gate off)");
                } else {
                    tracing::warn!(%ip, "paddle webhook: refused a sender that is not on Paddle's IP list");
                }
                return api::refuse(
                    StatusCode::FORBIDDEN,
                    code::NOT_PADDLE_SENDER,
                    "the sender is not one of Paddle's webhook addresses",
                );
            }
        }
    }
    if let Err(why) = paddle::verify_signature(secret, sig, &body) {
        // Why it failed is not told to whoever sent it.
        tracing::warn!(%why, "paddle webhook: signature refused");
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "the Paddle-Signature was not accepted",
        );
    }
    let payload: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => {
            return api::refuse(
                StatusCode::BAD_REQUEST,
                code::BAD_REQUEST,
                "the webhook body is not JSON",
            )
        }
    };
    let event_id = payload
        .get("event_id")
        .and_then(|v| v.as_str())
        .or_else(|| payload.get("notification_id").and_then(|v| v.as_str()))
        .unwrap_or("paddle_unknown");
    let event_type = payload
        .get("event_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let data = payload.get("data").cloned().unwrap_or(Value::Null);

    if let Some(product) = other_product(&data) {
        tracing::info!(event_id, event_type, %product, "paddle webhook: another product's event, nothing to do");
        return received();
    }
    // subscription.* (created, activated, updated, …) carry no payment of
    // their own: the transaction that paid has its own event.
    if event_type != "transaction.completed" {
        return received();
    }
    // An onsite agent job's payment (`crate::onsite`), not a cloud year.
    if data.pointer("/custom_data/kind").and_then(Value::as_str) == Some(crate::onsite::PADDLE_KIND) {
        return match crate::onsite::on_paddle_completed(&state, &data, event_id).await {
            Ok(()) => received(),
            Err(resp) => resp,
        };
    }

    let subscription_id = data.get("subscription_id").and_then(Value::as_str);
    let checkout = match data
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| paddle::is_transaction_id(id))
    {
        Some(transaction_id) => {
            match db::paddle_checkout_by_transaction(&state.pool, transaction_id).await {
                Ok(found) => found,
                Err(e) => return api::internal("find the checkout of a Paddle payment", e),
            }
        }
        None => None,
    };
    let Some(checkout) = checkout else {
        return payment_no_checkout_carries(&state, event_id, &payload, &data).await;
    };
    let outcome = match activate_subscription(
        &state.pool,
        Provider::Paddle,
        checkout.checkout_id,
        subscription_id,
        event_id,
        payload.clone(),
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(e) => return e.into_response(),
    };
    // Best-effort Khaynjo confirmation (SES), once per purchase: only the call
    // that activated it mails — not a replay, not the confirm call, not a
    // superseded payment. Never fail the webhook on a mail error.
    if outcome == Activation::Activated {
        if let Err(e) = send_activation_mail(state.as_ref(), checkout.account_id, &checkout.plan_id, checkout.books_id).await {
            tracing::warn!(account_id = %checkout.account_id, error = %e, "plan confirmation email failed");
        }
    }
    if outcome == Activation::SupersededNow {
        let reference = data.get("id").and_then(Value::as_str).unwrap_or(event_id);
        if let Err(e) = send_held_mail(state.as_ref(), &checkout, reference).await {
            tracing::warn!(account_id = %checkout.account_id, error = %e, "payment-held email failed");
        }
    }
    received()
}

fn received() -> Response {
    Json(serde_json::json!({ "received": true })).into_response()
}

/// The product an event's custom_data names when it is not this one. `None`:
/// this product, or no product named.
fn other_product(data: &Value) -> Option<String> {
    let custom = data
        .get("custom_data")
        .or_else(|| data.pointer("/transaction/custom_data"))?;
    match custom.get("product")? {
        Value::Null => None,
        Value::String(product) if product == PRODUCT => None,
        Value::String(product) => Some(product.clone()),
        other => Some(other.to_string()),
    }
}

/// A completed payment no checkout of this service carries: a renewal
/// Paddle charged on its own, another app's payment, or a checkout this
/// service did not make. It activates nothing. It is kept as handled — a
/// replay is a no-op — and logged once for a person to look at; when it
/// renews the subscription of one of this service's paid checkouts the line
/// says it is a renewal that was charged and not applied (a year is prepaid
/// once, so only a checkout made while the price was still recurring can
/// renew; a person refunds it).
async fn payment_no_checkout_carries(
    state: &AppState,
    event_id: &str,
    payload: &Value,
    data: &Value,
) -> Response {
    if event_id.is_empty() || event_id.ends_with("_unknown") {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "the billing event has no id",
        );
    }
    let transaction_id = data.get("id").and_then(Value::as_str);
    let subscription_id = data.get("subscription_id").and_then(Value::as_str);
    let product = data.pointer("/custom_data/product").and_then(Value::as_str);
    let renewal = match subscription_id {
        Some(subscription) => {
            match db::paddle_subscription_is_ours(&state.pool, subscription).await {
                Ok(ours) => ours,
                Err(e) => return api::internal("look up the subscription of a Paddle payment", e),
            }
        }
        None => false,
    };
    match db::record_handled_billing_event(&state.pool, Provider::Paddle.as_str(), event_id, payload).await {
        Ok(true) => {}
        // Seen before: logged then.
        Ok(false) => return received(),
        Err(e) => return api::internal("record a Paddle payment no checkout carries", e),
    }
    if renewal {
        tracing::warn!(
            transaction_id = ?transaction_id,
            subscription_id = ?subscription_id,
            product = ?product,
            event_id,
            "paddle: renewal charged and NOT applied — Paddle renewed the subscription of one of our paid checkouts by itself and the shop's term was not extended (a year is prepaid once; only a checkout made before the price became one-off can renew): cancel that subscription in Paddle and refund this payment"
        );
    } else {
        tracing::warn!(
            transaction_id = ?transaction_id,
            subscription_id = ?subscription_id,
            product = ?product,
            event_id,
            "paddle: a completed payment that no checkout of this service carries — nothing activated (a renewal Paddle charged on its own, another app's payment, or a checkout this service did not make)"
        );
    }
    received()
}
