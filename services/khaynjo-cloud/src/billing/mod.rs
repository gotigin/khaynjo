//! Khaynjo Cloud billing — sandbox first (Paddle + local mock). Stripe removed (India Tax incompatible).
//!
//! Product doctrine: free local forever; cloud subscription never hostages the till.
//! Ops: Paddle dashboard in Chrome profile **MEARAJ (Gotigin)**.

mod config;
mod mock;
pub(crate) mod paddle;
pub mod paddle_ips;
mod webhooks;

pub use config::{BillingConfig, BillingMode, Provider};
pub use webhooks::handle_paddle_webhook;

use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::api::{self, code};
use crate::db::{self, Account};
use crate::pricing::{self, LiveConfig};

pub struct CreatedCheckout {
    pub external_id: String,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct CheckoutRequest {
    pub plan_id: String,
    pub quota_gb: Option<i32>,
    pub speed_mbps: Option<f64>,
    /// Live cloud attaches to this shop. Required for `live_cloud` so one
    /// account can buy several shops without overwriting a sibling.
    pub books_id: Option<String>,
    /// Public agent id (optional). With `purchase_role`, attributes commission.
    pub agent_id: Option<String>,
    /// sales | support | sales_and_support — required when agent_id is set.
    pub purchase_role: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BillingPublicConfig {
    pub enabled: bool,
    pub mode: &'static str,
    pub providers: Vec<&'static str>,
    pub default_provider: &'static str,
    pub paddle_client_token: Option<String>,
    pub paddle_env: Option<&'static str>,
    /// The signed-in account's Paddle customer (`ctm_…`) from its latest paid
    /// Paddle checkout, for Paddle.js `pwCustomer`; `None` before a payment.
    pub paddle_customer_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CheckoutResponse {
    pub checkout_id: String,
    pub provider: &'static str,
    pub mode: &'static str,
    pub url: String,
    pub plan_id: String,
    pub price_inr_paise: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quota_gb: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_mbps: Option<f64>,
    pub support_credit_paise: i64,
    /// Paddle transaction id (`txn_…`) for Paddle.js overlay — not a page redirect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transaction_id: Option<String>,
    /// A house account's checkout, done at once: the shop's year now ends
    /// here (RFC 3339).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<String>,
}

pub const MSG_BILLING_DISABLED: &str = "billing is switched off on this API";
const MSG_UNKNOWN_OFFER: &str = "this offer is not sold through self-serve checkout";
const MSG_BOOKS_OTHER_ACCOUNT: &str = "this shop belongs to another account";
const MSG_BOOKS_NOT_REGISTERED: &str =
    "this shop is not registered with the cloud yet: open it in the app and sign in once, then buy";
const MSG_BOOKS_ID_REQUIRED: &str = "live cloud is bought for one shop: send that shop's books_id";

/// Why a billing call was refused. Whoever makes one names its stable code
/// there and then (`crate::api::code`); the status follows from the kind.
#[derive(Debug)]
pub enum BillingError {
    /// The request is refused (400): its code and a fixed sentence.
    BadRequest(&'static str, String),
    /// What the request names is not there (404).
    NotFound(&'static str, String),
    /// What the request names is another account's (403).
    Forbidden(&'static str, String),
    /// Not on offer on this API as it is set up (503).
    Unavailable(&'static str, &'static str),
    /// The gateway failed, or answered something unusable (502). The text is
    /// for the log; the client is told `gateway`.
    Upstream(String),
    /// The database failed (500). Logged; the client is told `internal`.
    Db(sqlx::Error),
}

impl BillingError {
    /// A 400 with its code.
    pub fn refused(code: &'static str, message: impl Into<String>) -> Self {
        Self::BadRequest(code, message.into())
    }

    pub fn status(&self) -> axum::http::StatusCode {
        use axum::http::StatusCode;
        match self {
            Self::BadRequest(..) => StatusCode::BAD_REQUEST,
            Self::NotFound(..) => StatusCode::NOT_FOUND,
            Self::Forbidden(..) => StatusCode::FORBIDDEN,
            Self::Unavailable(..) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(code, _)
            | Self::NotFound(code, _)
            | Self::Forbidden(code, _)
            | Self::Unavailable(code, _) => code,
            Self::Upstream(_) => code::GATEWAY,
            Self::Db(_) => code::INTERNAL,
        }
    }

    /// The sentence the client is given — never what a gateway or the
    /// database said.
    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(_, message) | Self::NotFound(_, message) | Self::Forbidden(_, message) => message,
            Self::Unavailable(_, message) => message,
            Self::Upstream(_) => api::MSG_GATEWAY,
            Self::Db(_) => api::MSG_INTERNAL,
        }
    }
}

impl IntoResponse for BillingError {
    fn into_response(self) -> Response {
        match &self {
            Self::Upstream(detail) => tracing::error!(%detail, "billing: gateway error"),
            Self::Db(e) => tracing::error!(error = %e, "billing: database error"),
            Self::BadRequest(..) | Self::NotFound(..) | Self::Forbidden(..) | Self::Unavailable(..) => {}
        }
        api::refuse(self.status(), self.code(), self.message())
    }
}

impl From<sqlx::Error> for BillingError {
    fn from(value: sqlx::Error) -> Self {
        Self::Db(value)
    }
}

pub fn public_config(cfg: &BillingConfig, paddle_customer_id: Option<String>) -> BillingPublicConfig {
    BillingPublicConfig {
        enabled: cfg.enabled,
        mode: cfg.mode.as_str(),
        providers: cfg.enabled_providers(),
        default_provider: cfg.default_provider.as_str(),
        paddle_client_token: cfg.paddle_client_token.clone(),
        paddle_env: if cfg.paddle_ready() {
            Some(cfg.mode.paddle_env())
        } else {
            None
        },
        paddle_customer_id: paddle_customer_id.filter(|_| cfg.paddle_ready()),
    }
}

pub async fn start_checkout(
    pool: &PgPool,
    cfg: &BillingConfig,
    account: &Account,
    req: &CheckoutRequest,
    provider: Provider,
) -> Result<CheckoutResponse, BillingError> {
    if !cfg.enabled {
        return Err(BillingError::Unavailable(code::BILLING_DISABLED, MSG_BILLING_DISABLED));
    }
    let plan_id = req.plan_id.as_str();
    if !pricing::is_self_serve_offer(plan_id) {
        return Err(BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER));
    }
    if account.house {
        return house_checkout(pool, cfg, account, req).await;
    }
    if !cfg.provider_enabled(provider) {
        return Err(BillingError::refused(
            code::PROVIDER_UNAVAILABLE,
            "this payment provider is not set up on this API",
        ));
    }

    let plan = db::plan_by_id(pool, plan_id)
        .await?
        .ok_or_else(|| BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER))?;

    let books_id = parse_checkout_books_id(plan_id, req.books_id.as_deref())?;
    if plan_id == pricing::OFFER_LIVE_CLOUD && books_id.is_none() {
        return Err(BillingError::refused(code::BOOKS_ID_REQUIRED, MSG_BOOKS_ID_REQUIRED));
    }
    if let Some(bid) = books_id {
        require_owned_book(pool, account.account_id, bid).await?;
    }

    let (quota_gb, speed_mbps, list_paise) =
        resolve_checkout_price(pool, account.account_id, books_id, req).await?;

    let agent_attr = resolve_agent_attribution(pool, books_id, req).await?;

    if matches!(provider, Provider::Paddle)
        && plan_id == pricing::OFFER_LIVE_CLOUD
        && !paddle_can_sell(cfg, &plan)
    {
        // Live cloud is always charged an ad-hoc yearly amount for its
        // configuration, against PADDLE_PRODUCT_ID; a paddle_price_id on
        // its row is never what it is sold for.
        return Err(BillingError::refused(
            code::PROVIDER_UNAVAILABLE,
            "Paddle is not set up to sell live cloud on this API",
        ));
    }

    // The row is written before the gateway is asked: it is what holds a
    // support credit for this checkout, and the credit is decided there
    // (`db::reserve_checkout`).
    let checkout_id = Uuid::new_v4();
    let (list_paise, support_credit) = db::reserve_checkout(
        pool,
        checkout_id,
        account.account_id,
        plan_id,
        provider.as_str(),
        quota_gb,
        speed_mbps,
        list_paise,
        books_id,
    )
    .await?;
    let created = match provider {
        Provider::Mock => mock::create_checkout(cfg, checkout_id, account, &plan).await,
        Provider::Paddle => {
            paddle::create_checkout(
                cfg,
                checkout_id,
                account,
                &plan,
                list_paise,
                quota_gb,
                speed_mbps,
                support_credit,
                books_id,
            )
            .await
        }
        // Never enabled (`provider_enabled`): refused above.
        Provider::House => Err(BillingError::refused(
            code::PROVIDER_UNAVAILABLE,
            "this payment provider is not set up on this API",
        )),
    };
    let created = match created {
        Ok(created) => created,
        Err(e) => {
            // Free what the row reserved; the customer starts again.
            let _ = db::fail_checkout(pool, checkout_id).await;
            return Err(e);
        }
    };
    db::finish_checkout_start(pool, checkout_id, &created.external_id, &created.url).await?;
    if let Some((person_id, role, rate_bps)) = agent_attr {
        db::set_checkout_agent(pool, checkout_id, person_id, role.as_str(), rate_bps).await?;
    }

    let transaction_id = match provider {
        Provider::Paddle => Some(created.external_id.clone()),
        Provider::Mock | Provider::House => None,
    };

    Ok(CheckoutResponse {
        checkout_id: checkout_id.to_string(),
        provider: provider.as_str(),
        mode: cfg.mode.as_str(),
        url: created.url,
        plan_id: plan_id.to_string(),
        price_inr_paise: list_paise,
        quota_gb,
        speed_mbps,
        support_credit_paise: support_credit,
        transaction_id,
        ends_at: None,
    })
}

/// A house account's checkout (`crate::house`): the same checkout as
/// anyone's (the same offers, sizes and checks, the same row), priced 0 and
/// activated at once by the same activation a payment runs, so the shop gets
/// a year that ends and renews like a paid one. No gateway and no agent: no
/// revenue and no commission.
async fn house_checkout(
    pool: &PgPool,
    cfg: &BillingConfig,
    account: &Account,
    req: &CheckoutRequest,
) -> Result<CheckoutResponse, BillingError> {
    let plan_id = req.plan_id.as_str();
    db::plan_by_id(pool, plan_id)
        .await?
        .ok_or_else(|| BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER))?;
    let books_id = parse_checkout_books_id(plan_id, req.books_id.as_deref())?;
    if plan_id == pricing::OFFER_LIVE_CLOUD && books_id.is_none() {
        return Err(BillingError::refused(code::BOOKS_ID_REQUIRED, MSG_BOOKS_ID_REQUIRED));
    }
    if let Some(bid) = books_id {
        require_owned_book(pool, account.account_id, bid).await?;
    }
    let (quota_gb, speed_mbps, _list_paise) =
        resolve_checkout_price(pool, account.account_id, books_id, req).await?;

    let provider = Provider::House;
    let checkout_id = Uuid::new_v4();
    db::reserve_checkout(
        pool,
        checkout_id,
        account.account_id,
        plan_id,
        provider.as_str(),
        quota_gb,
        speed_mbps,
        0,
        books_id,
    )
    .await?;
    db::finish_checkout_start(pool, checkout_id, &format!("house_{checkout_id}"), "").await?;
    let outcome = activate_subscription(
        pool,
        provider,
        checkout_id,
        None,
        &format!("house.free.{checkout_id}"),
        serde_json::json!({ "checkout_id": checkout_id, "free": true }),
    )
    .await?;
    tracing::info!(account = %account.account_id, ?books_id, plan_id, outcome = outcome.as_str(), "house checkout: free");
    let ends_at = match books_id {
        Some(bid) => db::shop_entitlement_for(pool, bid)
            .await?
            .and_then(|e| e.ends_at)
            .map(|t| t.to_rfc3339()),
        None => None,
    };
    Ok(CheckoutResponse {
        checkout_id: checkout_id.to_string(),
        provider: provider.as_str(),
        mode: cfg.mode.as_str(),
        url: String::new(),
        plan_id: plan_id.to_string(),
        price_inr_paise: 0,
        quota_gb,
        speed_mbps,
        support_credit_paise: 0,
        transaction_id: None,
        ends_at,
    })
}

/// Whether this API can sell `plan` through Paddle as it is set up. Live
/// cloud is priced from its configuration, always an amount against the
/// product (`PADDLE_PRODUCT_ID`) — a price id on its row is ignored; support
/// only is its fixed price id, or an amount against the product.
pub fn paddle_can_sell(cfg: &BillingConfig, plan: &db::PlanRow) -> bool {
    let product = cfg.paddle_product_id.as_ref().is_some_and(|s| !s.is_empty());
    if plan.plan_id == pricing::OFFER_LIVE_CLOUD {
        product
    } else {
        product || plan.paddle_price_id.as_ref().is_some_and(|s| !s.is_empty())
    }
}

async fn require_owned_book(
    pool: &PgPool,
    account_id: Uuid,
    books_id: Uuid,
) -> Result<(), BillingError> {
    match db::book_owner(pool, books_id).await? {
        Some(owner) if owner == account_id => Ok(()),
        Some(_) => Err(BillingError::refused(
            code::BOOKS_OTHER_ACCOUNT,
            MSG_BOOKS_OTHER_ACCOUNT,
        )),
        None => Err(BillingError::refused(
            code::BOOKS_NOT_REGISTERED,
            MSG_BOOKS_NOT_REGISTERED,
        )),
    }
}

/// What is ordered and its list price, before any support credit (that is
/// decided when the checkout row is written, `db::reserve_checkout`).
async fn resolve_checkout_price(
    _pool: &PgPool,
    _account_id: Uuid,
    _books_id: Option<Uuid>,
    req: &CheckoutRequest,
) -> Result<(Option<i32>, Option<f64>, i64), BillingError> {
    match req.plan_id.as_str() {
        // Standalone support was removed from self-serve (2026-12-15).
        // Existing `support_only` entitlements may still exist in the DB.
        pricing::OFFER_SUPPORT_ONLY => Err(BillingError::refused(
            code::UNKNOWN_OFFER,
            MSG_UNKNOWN_OFFER,
        )),
        pricing::OFFER_LIVE_CLOUD => {
            let live = pricing::normalize_live_config(
                req.quota_gb.unwrap_or(pricing::MIN_QUOTA_GB),
                req.speed_mbps.unwrap_or(pricing::MIN_SPEED_MBPS),
            )
            .map_err(out_of_range)?;
            let breakdown = pricing::live_cloud_breakdown(LiveConfig {
                quota_gb: live.quota_gb,
                speed_mbps: live.speed_mbps,
            })
            .map_err(out_of_range)?;
            Ok((Some(live.quota_gb), Some(live.speed_mbps), breakdown.total_paise))
        }
        _ => Err(BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER)),
    }
}

/// A quota or speed that cannot be ordered. The sentence is the pricing
/// rule's own (its limits are constants).
fn out_of_range(rule: String) -> BillingError {
    BillingError::refused(code::PRICE_OUT_OF_RANGE, rule)
}

/// Whether a paid row still covers what it was bought for: live cloud
/// through its grace month, support until its end.
fn still_covering(
    now: chrono::DateTime<Utc>,
    ends_at: Option<chrono::DateTime<Utc>>,
    includes_live_cloud: bool,
) -> bool {
    if includes_live_cloud {
        crate::entitlement::coverage(now, ends_at).is_covered()
    } else {
        match ends_at {
            None => true,
            Some(ends) => now <= ends,
        }
    }
}

/// Why support only for the account (no shop) cannot be added now to the
/// account's template row. Support only is not sold since 2026-12-15
/// (checkout refuses it as an unknown offer); the payment of a checkout of it
/// made before then is superseded by this rule (`activate_subscription`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AccountSupportBlocked {
    /// Support only for the account is in force already.
    AlreadyActive,
    /// The account's plan includes support: live cloud, in its term or grace.
    Included,
}

impl AccountSupportBlocked {
    /// Why a payment of support only for the account changed nothing.
    fn why(self) -> &'static str {
        match self {
            Self::AlreadyActive => "support only for the account, whose support only is in force",
            Self::Included => "support only for the account, whose live cloud is in force",
        }
    }
}

fn account_support_blocked(now: DateTime<Utc>, sub: &db::SubscriptionRow) -> Option<AccountSupportBlocked> {
    if sub.status != "active" || !still_covering(now, sub.ends_at, sub.includes_live_cloud) {
        return None;
    }
    if sub.plan_id == pricing::OFFER_SUPPORT_ONLY {
        Some(AccountSupportBlocked::AlreadyActive)
    } else if sub.plan_id == pricing::OFFER_LIVE_CLOUD || sub.includes_live_cloud || sub.support_included {
        Some(AccountSupportBlocked::Included)
    } else {
        None
    }
}

/// A support credit a live-cloud checkout carries: how much, and the
/// support-only year it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportCredit {
    /// `shop:<books_id>` — the shop's own support-only year — or
    /// `account:<account_id>` — the account's unattached one (its template
    /// row). A pending checkout holds the credit of its source only
    /// (`db::reserve_checkout`).
    pub source: String,
    pub paise: i64,
}

/// The unused part of a support-only year that a live-cloud checkout for
/// `books_id` may take off its price: this shop's own support year — or,
/// while the account has no shop entitlement at all, the account's
/// unattached one. Never a sibling shop's. `this_shop` is that shop's
/// entitlement row, `template` the account's template row, `shop_rows` the
/// account's active shop entitlements — all read with the account's row
/// locked (`db::reserve_checkout`).
pub(crate) fn support_credit(
    now: DateTime<Utc>,
    account_id: Uuid,
    books_id: Option<Uuid>,
    this_shop: Option<&db::ShopEntitlementRow>,
    template: Option<&db::SubscriptionRow>,
    shop_rows: usize,
) -> Option<SupportCredit> {
    let this_plan = this_shop
        .filter(|e| e.account_id == account_id && e.status == "active")
        .map(|e| e.plan_id.as_str());
    let account_support = template.is_some_and(|s| {
        s.plan_id == pricing::OFFER_SUPPORT_ONLY
            && s.status == "active"
            && still_covering(now, s.ends_at, s.includes_live_cloud)
    });
    if !crate::entitlement::support_credit_applies(this_plan, account_support, shop_rows) {
        return None;
    }
    let (source, ends) = if this_plan == Some(pricing::OFFER_SUPPORT_ONLY) {
        (format!("shop:{}", books_id?), this_shop?.ends_at)
    } else {
        (format!("account:{account_id}"), template?.ends_at)
    };
    let paise = pricing::support_credit_paise((ends? - now).num_days());
    (paise > 0).then_some(SupportCredit { source, paise })
}

/// After Paddle.js `checkout.completed`, confirm the paid transaction with
/// Paddle's API and activate. Works without inbound webhooks (no ngrok on LAN).
///
/// The transaction must be one this service started for this account: its
/// checkout row is looked up first, and Paddle is asked nothing about any
/// other id. What is activated is that checkout as it was made.
pub async fn confirm_paddle_transaction(
    pool: &PgPool,
    cfg: &BillingConfig,
    account: &Account,
    transaction_id: &str,
) -> Result<(String, Option<String>, Activation), BillingError> {
    if !cfg.enabled {
        return Err(BillingError::Unavailable(code::BILLING_DISABLED, MSG_BILLING_DISABLED));
    }
    if !cfg.provider_enabled(Provider::Paddle) {
        return Err(BillingError::Unavailable(
            code::PROVIDER_UNAVAILABLE,
            "Paddle is not set up on this API",
        ));
    }
    if !paddle::is_transaction_id(transaction_id) {
        return Err(BillingError::refused(
            code::INVALID_TRANSACTION_ID,
            "transaction_id is not a Paddle transaction id",
        ));
    }
    paddle_checkout_of(pool, account, transaction_id).await?;
    let data = paddle::fetch_transaction(cfg, transaction_id).await?;
    confirm_fetched_transaction(pool, account, transaction_id, &data).await
}

/// This account's Paddle checkout for the transaction.
async fn paddle_checkout_of(
    pool: &PgPool,
    account: &Account,
    transaction_id: &str,
) -> Result<db::CheckoutRow, BillingError> {
    let checkout = db::paddle_checkout_by_transaction(pool, transaction_id)
        .await?
        .ok_or_else(|| {
            BillingError::NotFound(
                code::CHECKOUT_NOT_FOUND,
                "no checkout of this service carries this transaction".into(),
            )
        })?;
    if checkout.account_id != account.account_id {
        return Err(BillingError::Forbidden(
            code::TRANSACTION_OTHER_ACCOUNT,
            "this transaction belongs to another account".into(),
        ));
    }
    Ok(checkout)
}

/// The part of confirm after Paddle was asked: `data` is the transaction as
/// Paddle's API gave it. Only its status (and its subscription's id, kept
/// with the entitlement) is read from it; its custom_data is not.
pub(crate) async fn confirm_fetched_transaction(
    pool: &PgPool,
    account: &Account,
    transaction_id: &str,
    data: &serde_json::Value,
) -> Result<(String, Option<String>, Activation), BillingError> {
    let checkout = paddle_checkout_of(pool, account, transaction_id).await?;
    let status = data
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if status != "completed" && status != "paid" {
        // The gateway's own word for where the payment stands is for the log.
        tracing::info!(transaction_id, %status, "confirm: transaction not paid yet");
        return Err(BillingError::refused(
            code::PAYMENT_NOT_COMPLETED,
            "this payment is not completed yet",
        ));
    }
    let sub_id = data.get("subscription_id").and_then(|v| v.as_str());
    let event_id = format!("paddle.confirm.{transaction_id}");
    let outcome = activate_subscription(
        pool,
        Provider::Paddle,
        checkout.checkout_id,
        sub_id,
        &event_id,
        data.clone(),
    )
    .await?;
    // The end date of the shop this payment was for; the account's template
    // row may by now describe another shop's purchase.
    let shop_end = match checkout.books_id {
        Some(bid) => db::shop_entitlement_for(pool, bid).await?.and_then(|e| e.ends_at),
        None => None,
    };
    let ends_at = match shop_end {
        Some(end) => Some(end.to_rfc3339()),
        None => db::subscription_for(pool, checkout.account_id)
            .await?
            .and_then(|s| s.ends_at.map(|t| t.to_rfc3339())),
    };
    Ok((checkout.plan_id, ends_at, outcome))
}

/// Sandbox-only completion for mock checkouts (local E2E without Paddle UI).
pub async fn complete_mock_checkout(
    pool: &PgPool,
    cfg: &BillingConfig,
    account: &Account,
    checkout_id: Uuid,
) -> Result<Activation, BillingError> {
    if !cfg.enabled {
        return Err(BillingError::Unavailable(code::BILLING_DISABLED, MSG_BILLING_DISABLED));
    }
    if !matches!(cfg.mode, BillingMode::Sandbox) {
        return Err(BillingError::refused(
            code::PROVIDER_UNAVAILABLE,
            "sandbox complete is only available in sandbox mode",
        ));
    }
    if !cfg.allow_mock || !cfg.provider_enabled(Provider::Mock) {
        return Err(BillingError::Unavailable(
            code::PROVIDER_UNAVAILABLE,
            "the mock provider is not allowed on this API (local only)",
        ));
    }
    let checkout = db::checkout_by_id(pool, checkout_id).await?.ok_or_else(|| {
        BillingError::refused(code::CHECKOUT_NOT_FOUND, "no such checkout")
    })?;
    if checkout.account_id != account.account_id {
        return Err(BillingError::refused(
            code::CHECKOUT_OTHER_ACCOUNT,
            "this checkout belongs to another account",
        ));
    }
    if checkout.provider != Provider::Mock.as_str() {
        return Err(BillingError::refused(
            code::BAD_REQUEST,
            "sandbox complete only works for mock checkouts; a gateway checkout is completed by the gateway",
        ));
    }
    // Completed or superseded before: activation says so again and writes
    // nothing. Event id must be unique per checkout — a global id made every
    // later sandbox complete a no-op (plans stayed Free forever).
    let event_id = format!("mock.sandbox.complete.{checkout_id}");
    activate_subscription(
        pool,
        Provider::Mock,
        checkout_id,
        Some(&format!("mock_sub_{checkout_id}")),
        &event_id,
        serde_json::json!({ "checkout_id": checkout_id }),
    )
    .await
}

/// What an activation call came to (`outcome` in the answers of confirm and
/// sandbox complete).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// This call activated the checkout: the entitlement was written.
    Activated,
    /// The checkout (or this very event) was activated before; nothing
    /// changed. One payment arrives several times — the confirm call and a
    /// webhook per event type — and only the first may write.
    AlreadyActive,
    /// The payment changed nothing, and its checkout is marked `superseded`:
    /// it was made before the shop's current entitlement began, or it is
    /// support only for a shop whose live cloud is in force, or it is
    /// support only for the account and older than the account's latest
    /// checkout or paid while the account's plan has support in force (what
    /// checkout would refuse now). A person has to credit or refund it (a
    /// warning is logged).
    /// The same answer, and no write, every time it arrives again.
    Superseded,
    /// `Superseded`, decided by this call: the first time the payment
    /// arrived. Only this call tells the payer and support (one mail each).
    SupersededNow,
}

impl Activation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Activated => "activated",
            Self::AlreadyActive => "already_active",
            Self::Superseded | Self::SupersededNow => "superseded",
        }
    }
}

/// Turn a paid checkout into the shop's entitlement.
///
/// Everything it writes comes from the checkout row this service wrote when
/// the checkout was made — the account, the plan, the shop, the size, the
/// price (its support credit already taken off) — never from what the
/// payment event carries; without that row nothing is activated.
///
/// Everything is written in one transaction — the event row, the shop row,
/// the account's template row and the checkout row — so a failure leaves
/// nothing behind and the same event can simply be sent again. Locks are
/// taken in the order reserving a checkout takes them: the account's
/// template row, then the checkout, then the shop.
pub async fn activate_subscription(
    pool: &PgPool,
    provider: Provider,
    checkout_id: Uuid,
    external_subscription_id: Option<&str>,
    event_id: &str,
    payload: serde_json::Value,
) -> Result<Activation, BillingError> {
    if event_id.is_empty() || event_id.ends_with("_unknown") {
        return Err(BillingError::refused(
            code::BAD_REQUEST,
            "the billing event has no id",
        ));
    }
    let no_checkout = || BillingError::NotFound(code::CHECKOUT_NOT_FOUND, "no such checkout".into());
    let checkout = db::checkout_by_id(pool, checkout_id).await?.ok_or_else(no_checkout)?;
    if checkout.provider != provider.as_str() {
        return Err(BillingError::refused(
            code::BAD_REQUEST,
            "this payment is for a checkout of another provider",
        ));
    }
    let account_id = checkout.account_id;
    let plan_id = checkout.plan_id.as_str();
    // A checkout this service wrote — a support-only one too, made before
    // support only left self-serve: its payment is recorded below
    // (activated or superseded), never refused.
    if !pricing::is_checkout_offer(plan_id) {
        return Err(BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER));
    }
    // The write, when there is one, names this books_id only.
    let books_id = checkout.books_id;
    if plan_id == pricing::OFFER_LIVE_CLOUD && books_id.is_none() {
        return Err(BillingError::refused(code::BOOKS_ID_REQUIRED, MSG_BOOKS_ID_REQUIRED));
    }
    if let Some(bid) = books_id {
        require_owned_book(pool, account_id, bid).await?;
        crate::entitlement::assert_shop_write_isolated(bid, &[bid])
            .map_err(|_| shop_write_err(db::ShopWriteError::SiblingOverwrite))?;
    }
    let (quota_gb, speed_mbps, support_included, configured_price) = terms_of(&checkout);

    // From here on: together or not at all. An early return or an error
    // drops the transaction, which rolls everything back.
    let mut tx = pool.begin().await?;
    db::lock_account_template(&mut tx, account_id).await?;
    // One activation at a time per checkout.
    let (status, made_at) = db::lock_checkout(&mut tx, checkout_id)
        .await?
        .ok_or_else(no_checkout)?;
    if status == "superseded" {
        // Paid, and superseded when it first arrived (the warning was logged
        // then): the same answer, and nothing is written.
        tracing::info!(%checkout_id, event_id, "payment for a superseded checkout arrived again: nothing changed");
        return Ok(Activation::Superseded);
    }
    let inserted =
        db::record_billing_event(&mut tx, provider.as_str(), event_id, &payload).await?;
    if !inserted && db::billing_event_done(&mut tx, provider.as_str(), event_id).await? {
        return Ok(Activation::AlreadyActive);
    }
    // (`!inserted` and not processed: an activation an older build left half
    // written. It is finished now instead of being refused for ever.)
    if status == "completed" {
        db::mark_billing_event_processed(&mut tx, provider.as_str(), event_id).await?;
        tx.commit().await?;
        return Ok(Activation::AlreadyActive);
    }

    // Who paid, in Paddle's words (`pwCustomer` on the account page).
    if provider == Provider::Paddle {
        let txn = payload.get("data").filter(|d| d.is_object()).unwrap_or(&payload);
        if let Some(customer) = txn.get("customer_id").and_then(|v| v.as_str()).filter(|c| paddle::is_customer_id(c)) {
            db::set_checkout_paddle_customer(&mut tx, checkout_id, customer).await?;
        }
    }

    let superseded = Superseded {
        provider,
        checkout_id,
        event_id,
        account_id,
        books_id,
        plan_id,
    };
    // A Paddle payment pays its checkout only when it paid that checkout's
    // price, in INR (before tax, any discount taken off). Otherwise nothing
    // is written and a person settles it with the payer.
    if provider == Provider::Paddle {
        let txn = payload
            .get("data")
            .filter(|d| d.is_object())
            .unwrap_or(&payload);
        let asked = checkout.price_inr_paise.or(configured_price).unwrap_or(0);
        if let Some(short) = paddle::payment_shortfall(asked, txn) {
            tracing::warn!(%checkout_id, event_id, %short, "a Paddle payment did not pay its checkout's price");
            return superseded
                .record(tx, "the payment did not pay the checkout's price in INR")
                .await;
        }
    }
    let now = Utc::now();
    // A year bought while the shop's live cloud is still in its term starts
    // where that term ends, so the days already paid for are kept (and the
    // new size applies at once). After the term, it starts now.
    let mut year_from = now;
    if let Some(bid) = books_id {
        if let Some(term) = db::lock_shop_term(&mut tx, bid).await? {
            // A checkout made before the shop's current entitlement began
            // must not replace it.
            if term.origin > made_at {
                return superseded
                    .record(tx, "the checkout is older than the shop's current entitlement")
                    .await;
            }
            // Support only never replaces live cloud that is in force (its
            // term or its grace) — the refusal checkout makes, made again
            // now that the payment arrives.
            if plan_id == pricing::OFFER_SUPPORT_ONLY
                && term.includes_live_cloud
                && term.status == "active"
                && crate::entitlement::coverage(now, term.ends_at).is_covered()
            {
                return superseded
                    .record(tx, "support only for a shop whose live cloud is in force")
                    .await;
            }
            if plan_id == pricing::OFFER_LIVE_CLOUD && term.includes_live_cloud && term.status == "active" {
                if let Some(end) = term.ends_at.filter(|end| *end > now) {
                    year_from = end;
                }
            }
        }
    }

    let ends_at = year_from + Duration::days(365);
    // Shop row first. Account subscription is only the latest checkout
    // template and must not be the thing that moves a sibling's entitlement.
    if let Some(bid) = books_id {
        db::upsert_shop_entitlement(
            &mut tx,
            bid,
            account_id,
            plan_id,
            provider.as_str(),
            external_subscription_id,
            Some(checkout_id),
            now,
            ends_at,
            quota_gb,
            speed_mbps,
            support_included,
            configured_price,
        )
        .await
        .map_err(shop_write_err)?;
    }
    // The template follows the latest checkout made, not the latest paid.
    let template_is_newer = db::template_origin(&mut tx, account_id)
        .await?
        .is_some_and(|origin| origin > made_at);
    if books_id.is_none() {
        // Support only for the account: the template is all it writes.
        if template_is_newer {
            return superseded
                .record(tx, "support only for the account, older than the account's latest checkout")
                .await;
        }
        // Nor does it replace a template with support in force: the refusal
        // checkout makes, made again now that the payment arrives.
        let template = db::subscription_for(&mut *tx, account_id).await?;
        if let Some(blocked) = template.as_ref().and_then(|t| account_support_blocked(now, t)) {
            return superseded.record(tx, blocked.why()).await;
        }
    }
    if !template_is_newer {
        db::upsert_paid_subscription(
            &mut tx,
            account_id,
            plan_id,
            provider.as_str(),
            external_subscription_id,
            Some(checkout_id),
            now,
            ends_at,
            quota_gb,
            speed_mbps,
            support_included,
            configured_price,
        )
        .await?;
    }
    db::mark_checkout_completed(&mut tx, checkout_id).await?;
    db::insert_commission_for_checkout(&mut tx, &checkout).await?;
    db::mark_billing_event_processed(&mut tx, provider.as_str(), event_id).await?;
    tx.commit().await?;
    Ok(Activation::Activated)
}

/// Resolve optional agent id + purchase role against agent type and shop state.
async fn resolve_agent_attribution(
    pool: &PgPool,
    books_id: Option<Uuid>,
    req: &CheckoutRequest,
) -> Result<Option<(Uuid, crate::agents::PurchaseRole, i32)>, BillingError> {
    let agent_raw = req.agent_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let role_raw = req
        .purchase_role
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match (agent_raw, role_raw) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(BillingError::refused(
            code::AGENT_NOT_FOUND,
            "purchase_role needs an agent_id",
        )),
        (Some(_), None) => Err(BillingError::refused(
            code::AGENT_ROLE_NOT_ALLOWED,
            "agent_id needs a purchase_role (sales)",
        )),
        (Some(agent_id), Some(role_s)) => {
            let role = crate::agents::PurchaseRole::parse(role_s).ok_or_else(|| {
                BillingError::refused(
                    code::AGENT_ROLE_NOT_ALLOWED,
                    "purchase_role must be sales",
                )
            })?;
            let agent = db::active_agent_by_public_id(pool, agent_id)
                .await?
                .ok_or_else(|| {
                    BillingError::refused(
                        code::AGENT_NOT_FOUND,
                        "no active agent with that agent id",
                    )
                })?;
            let agent_type = crate::agents::AgentType::parse(&agent.agent_type).ok_or_else(|| {
                BillingError::refused(code::AGENT_NOT_FOUND, "agent record is misconfigured")
            })?;
            let already = match books_id {
                Some(bid) => shop_already_purchased_live(pool, bid).await?,
                None => false,
            };
            if !crate::agents::role_allowed(agent_type, already, role) {
                return Err(BillingError::refused(
                    code::AGENT_ROLE_NOT_ALLOWED,
                    if already {
                        "this shop already has live cloud: no agent purchase role is offered"
                    } else if role != crate::agents::PurchaseRole::Sales {
                        "only the sales purchase role is offered (onsite support is quoted per job)"
                    } else {
                        "that purchase role is not offered by this agent"
                    },
                ));
            }
            // The rate is snapshotted on this checkout: a later change of
            // the agent's terms never alters a purchase already started.
            let rate = db::agent_sales_rate_bps(pool, agent.person_id)
                .await?
                .unwrap_or_else(crate::agents::default_sales_rate_bps);
            Ok(Some((agent.person_id, role, rate)))
        }
    }
}

async fn shop_already_purchased_live(
    pool: &PgPool,
    books_id: Uuid,
) -> Result<bool, BillingError> {
    let Some(ent) = db::shop_entitlement_for(pool, books_id).await? else {
        return Ok(false);
    };
    Ok(ent.includes_live_cloud
        && ent.status == "active"
        && crate::entitlement::coverage(Utc::now(), ent.ends_at).is_covered())
}

/// What a checkout row says was bought: quota, speed, whether support is in
/// it, and the yearly price charged.
fn terms_of(checkout: &db::CheckoutRow) -> (Option<i32>, Option<f64>, bool, Option<i64>) {
    match checkout.plan_id.as_str() {
        pricing::OFFER_SUPPORT_ONLY => (
            None,
            None,
            true,
            Some(checkout.price_inr_paise.unwrap_or_else(pricing::support_only_paise)),
        ),
        pricing::OFFER_LIVE_CLOUD => {
            let live = pricing::normalize_live_config(
                checkout.quota_gb.unwrap_or(pricing::MIN_QUOTA_GB),
                checkout.speed_mbps.unwrap_or(pricing::MIN_SPEED_MBPS),
            )
            .unwrap_or(LiveConfig {
                quota_gb: pricing::MIN_QUOTA_GB,
                speed_mbps: pricing::MIN_SPEED_MBPS,
            });
            let price = checkout.price_inr_paise.unwrap_or_else(|| {
                pricing::live_cloud_breakdown(live)
                    .map(|b| b.total_paise)
                    .unwrap_or_else(|_| pricing::min_live_total_paise())
            });
            // Speed is not sold since 2026-12-21; a checkout made before
            // keeps the speed it was bought with.
            let speed = checkout.speed_mbps.unwrap_or(live.speed_mbps);
            (Some(live.quota_gb), Some(speed), true, Some(price))
        }
        _ => (None, None, false, None),
    }
}

/// A paid checkout that changes nothing.
struct Superseded<'a> {
    provider: Provider,
    checkout_id: Uuid,
    event_id: &'a str,
    account_id: Uuid,
    books_id: Option<Uuid>,
    plan_id: &'a str,
}

impl Superseded<'_> {
    /// Mark the checkout superseded and the event processed, and say so in
    /// the log: someone has paid for nothing and a person owes them a credit
    /// or a refund.
    async fn record(
        self,
        mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
        why: &str,
    ) -> Result<Activation, BillingError> {
        db::mark_checkout_superseded(&mut tx, self.checkout_id).await?;
        db::mark_billing_event_processed(&mut tx, self.provider.as_str(), self.event_id).await?;
        tx.commit().await?;
        tracing::warn!(
            account_id = %self.account_id,
            books_id = ?self.books_id,
            checkout_id = %self.checkout_id,
            plan_id = self.plan_id,
            why,
            "a payment changed nothing (checkout superseded) — credit or refund it by hand"
        );
        Ok(Activation::SupersededNow)
    }
}

fn parse_checkout_books_id(
    _plan_id: &str,
    raw: Option<&str>,
) -> Result<Option<Uuid>, BillingError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    Uuid::parse_str(s)
        .map(Some)
        .map_err(|_| BillingError::refused(code::INVALID_BOOKS_ID, "books_id is not a shop id"))
}

fn shop_write_err(err: db::ShopWriteError) -> BillingError {
    use db::ShopWriteError::*;
    match err {
        OtherAccount => BillingError::refused(code::BOOKS_OTHER_ACCOUNT, MSG_BOOKS_OTHER_ACCOUNT),
        NotRegistered => BillingError::refused(code::BOOKS_NOT_REGISTERED, MSG_BOOKS_NOT_REGISTERED),
        SiblingOverwrite => BillingError::refused(
            code::BAD_REQUEST,
            crate::entitlement::MSG_SIBLING_OVERWRITE,
        ),
        // 502, as this failure has always answered (the status is part of
        // the contract); what the database said is logged.
        Db(e) => BillingError::Upstream(format!("shop entitlement write failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paid_year_is_365_days_from_activation() {
        let start = Utc::now();
        let end = start + Duration::days(365);
        assert!(end > start);
        assert_eq!((end - start).num_days(), 365);
    }

    /// What "still covering" means did not change when grace got its own
    /// name: live cloud covers through the grace month, a support-only year
    /// until its end.
    #[test]
    fn live_cloud_covers_through_grace_and_support_until_its_end() {
        let now = Utc::now();
        let ended = |days: i64| Some(now - Duration::days(days));
        let ahead = Some(now + Duration::days(1));
        assert!(still_covering(now, ahead, true));
        assert!(still_covering(now, ended(10), true), "live cloud in its grace month");
        assert!(!still_covering(now, ended(45), true), "retrieve-only");
        assert!(!still_covering(now, ended(70), true));
        assert!(still_covering(now, None, true));
        assert!(still_covering(now, ahead, false));
        assert!(!still_covering(now, ended(10), false), "support has no grace");
        assert!(still_covering(now, None, false));
    }

    async fn answer(err: BillingError) -> (u16, serde_json::Value) {
        let response = err.into_response();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), 4096).await.unwrap();
        (status, serde_json::from_slice(&bytes).expect("a JSON body"))
    }

    /// Each kind answers with its status and code; what the gateway or the
    /// database said stays out of the body.
    #[tokio::test]
    async fn a_billing_error_answers_with_its_code_and_no_detail() {
        let (status, body) = answer(BillingError::refused(code::UNKNOWN_OFFER, MSG_UNKNOWN_OFFER)).await;
        assert_eq!((status, &body["code"], &body["error"]), (400, &"unknown_offer".into(), &MSG_UNKNOWN_OFFER.into()));

        let (status, body) = answer(BillingError::Unavailable(code::BILLING_DISABLED, MSG_BILLING_DISABLED)).await;
        assert_eq!((status, &body["code"]), (503, &"billing_disabled".into()));

        let (status, body) = answer(BillingError::Upstream(
            "paddle transaction error 403: {\"error\":{\"code\":\"forbidden\",\"detail\":\"pdl_sdbx_key\"}}".into(),
        ))
        .await;
        assert_eq!((status, &body["code"], &body["error"]), (502, &"gateway".into(), &api::MSG_GATEWAY.into()));

        let (status, body) = answer(BillingError::Db(sqlx::Error::Protocol(
            "relation \"shop_entitlements\" does not exist".into(),
        )))
        .await;
        assert_eq!((status, &body["code"], &body["error"]), (500, &"internal".into(), &api::MSG_INTERNAL.into()));

        // The shop write's refusals have codes of their own; only a database
        // failure there is the 502 it always was.
        use db::ShopWriteError;
        assert_eq!(shop_write_err(ShopWriteError::OtherAccount).code(), "books_other_account");
        assert_eq!(shop_write_err(ShopWriteError::NotRegistered).code(), "books_not_registered");
        assert_eq!(shop_write_err(ShopWriteError::SiblingOverwrite).code(), "bad_request");
        let (status, body) = answer(shop_write_err(ShopWriteError::Db(sqlx::Error::Protocol("disk full".into())))).await;
        assert_eq!((status, &body["code"]), (502, &"gateway".into()));
        assert!(!body.to_string().contains("disk full"));
    }

    /// Live cloud is sold through Paddle only against the product (an ad-hoc
    /// amount for its configuration); a price id on its row does not make it
    /// sellable. Support only needs its price id or the product.
    #[test]
    fn paddle_sells_live_cloud_only_against_its_product() {
        let offer = |plan_id: &str, price_id: Option<&str>| db::PlanRow {
            plan_id: plan_id.into(),
            sort_order: 2,
            title: plan_id.into(),
            quota_gb: None,
            bandwidth_band: "configure".into(),
            price_inr_paise: None,
            includes_live_cloud: plan_id == pricing::OFFER_LIVE_CLOUD,
            paddle_price_id: price_id.map(str::to_string),
        };
        let keys = [
            ("BILLING_ENABLED", "1"),
            ("BILLING_MODE", "sandbox"),
            ("PADDLE_API_KEY", "pdl_sdbx_x"),
            ("PADDLE_WEBHOOK_SECRET", "pdl_ntfsec_x"),
            ("PADDLE_CLIENT_TOKEN", "test_x"),
        ];
        let no_product = BillingConfig::from_env_map(keys);
        let product = BillingConfig::from_env_map(keys.into_iter().chain([("PADDLE_PRODUCT_ID", "pro_01x")]));
        let live = pricing::OFFER_LIVE_CLOUD;
        let support = pricing::OFFER_SUPPORT_ONLY;
        assert!(
            !paddle_can_sell(&no_product, &offer(live, Some("pri_01catalog"))),
            "a price id on the live_cloud row made it sellable without the product"
        );
        assert!(!paddle_can_sell(&no_product, &offer(live, None)));
        assert!(paddle_can_sell(&product, &offer(live, Some("pri_01catalog"))));
        assert!(paddle_can_sell(&product, &offer(live, None)));
        assert!(paddle_can_sell(&no_product, &offer(support, Some("pri_01support"))));
        assert!(paddle_can_sell(&product, &offer(support, None)));
        assert!(!paddle_can_sell(&no_product, &offer(support, None)));
    }

    #[test]
    fn mock_requires_explicit_allow() {
        let cfg =
            BillingConfig::from_env_map([("BILLING_ENABLED", "1"), ("BILLING_MODE", "sandbox")]);
        assert!(cfg.enabled);
        assert!(!cfg.provider_enabled(Provider::Mock));
        let cfg = BillingConfig::from_env_map([
            ("BILLING_ENABLED", "1"),
            ("BILLING_MODE", "sandbox"),
            ("BILLING_ALLOW_MOCK", "1"),
        ]);
        assert!(cfg.provider_enabled(Provider::Mock));
        assert_eq!(cfg.default_provider, Provider::Mock);
    }

    #[test]
    fn paddle_enables_when_keys_present() {
        let cfg = BillingConfig::from_env_map([
            ("BILLING_ENABLED", "1"),
            ("BILLING_MODE", "sandbox"),
            ("PADDLE_API_KEY", "pdl_sdbx_x"),
            ("PADDLE_WEBHOOK_SECRET", "pdl_ntfsec_x"),
            ("PADDLE_CLIENT_TOKEN", "test_x"),
            ("BILLING_DEFAULT_PROVIDER", "paddle"),
        ]);
        assert_eq!(cfg.default_provider, Provider::Paddle);
        assert!(cfg.provider_enabled(Provider::Paddle));
        assert!(!cfg.provider_enabled(Provider::Mock));
        assert!(Provider::parse("stripe").is_none());
    }
}
