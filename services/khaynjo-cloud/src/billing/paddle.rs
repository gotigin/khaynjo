//! Paddle Billing (sandbox-api) transaction checkout.
//! Sandbox account / keys: Chrome profile **MEARAJ (Gotigin)**.

use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

use crate::api::code;
use crate::db::{Account, PlanRow};
use crate::pricing;

use super::config::BillingConfig;
use super::{BillingError, CreatedCheckout};

type HmacSha256 = Hmac<Sha256>;

// (PADDLE_API_KEY, or PADDLE_PRODUCT_ID for an ad-hoc amount, is missing.)
const MSG_NOT_SET_UP: &str = "Paddle is not set up on this API";

pub async fn create_checkout(
    cfg: &BillingConfig,
    checkout_id: Uuid,
    account: &Account,
    plan: &PlanRow,
    price_inr_paise: i64,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    support_credit_paise: i64,
    books_id: Option<Uuid>,
) -> Result<CreatedCheckout, BillingError> {
    let api_key = cfg
        .paddle_api_key
        .as_deref()
        .ok_or(BillingError::Unavailable(code::PROVIDER_UNAVAILABLE, MSG_NOT_SET_UP))?;

    let custom_data = serde_json::json!({
        "account_id": account.account_id.to_string(),
        "plan_id": plan.plan_id,
        "checkout_id": checkout_id.to_string(),
        "product": "khaynjo",
        "quota_gb": quota_gb,
        "speed_mbps": speed_mbps,
        "price_inr_paise": price_inr_paise,
        "support_credit_paise": support_credit_paise,
        "books_id": books_id.map(|id| id.to_string()),
    });

    let items = checkout_items(
        cfg.paddle_product_id.as_deref(),
        plan,
        price_inr_paise,
        quota_gb,
        speed_mbps,
    )?;

    let client = reqwest::Client::new();
    let mut body = serde_json::json!({
        "items": items,
        "custom_data": custom_data,
        "collection_mode": "automatic",
    });
    // The signed-in buyer's email, filled in for them in Paddle's window.
    // Best effort: without it (no email, or the API key may not read or
    // write customers) the buyer types it, as before.
    if let Some(email) = account.email.as_deref().filter(|e| e.contains('@')) {
        match paddle_customer_for(&client, cfg, api_key, email).await {
            Ok(Some(customer)) => body["customer_id"] = serde_json::Value::String(customer),
            Ok(None) => {}
            Err(why) => tracing::info!(%why, "paddle: buyer's email not filled in (customer lookup)"),
        }
    }

    let res = client
        .post(format!("{}/transactions", cfg.paddle_api_base))
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .json(&body)
        .send()
        .await
        .map_err(|e| BillingError::Upstream(format!("paddle request failed: {e}")))?;
    let status = res.status();
    let body: serde_json::Value = res
        .json()
        .await
        .map_err(|e| BillingError::Upstream(format!("paddle decode failed: {e}")))?;
    if !status.is_success() {
        return Err(BillingError::Upstream(format!(
            "paddle transaction error {}: {}",
            status, body
        )));
    }
    let data = body.get("data").unwrap_or(&body);
    let id = data
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| BillingError::Upstream("paddle response missing data.id".into()))?
        .to_string();
    let url = data
        .pointer("/checkout/url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| {
            BillingError::Upstream(
                "paddle response missing checkout.url — refusing to fabricate a success URL".into(),
            )
        })?;
    Ok(CreatedCheckout {
        external_id: id,
        url,
    })
}

/// Paddle's customer for `email`: the one Paddle has, else a new one.
/// `Ok(None)`: Paddle answered without a usable id.
pub(crate) async fn paddle_customer_for(
    client: &reqwest::Client,
    cfg: &BillingConfig,
    api_key: &str,
    email: &str,
) -> Result<Option<String>, String> {
    let found: serde_json::Value = client
        .get(format!("{}/customers", cfg.paddle_api_base))
        .query(&[("email", email), ("status", "active")])
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let id_of = |v: &serde_json::Value| {
        v.get("id").and_then(|i| i.as_str()).filter(|i| is_customer_id(i)).map(str::to_string)
    };
    if let Some(list) = found.get("data").and_then(|d| d.as_array()) {
        if let Some(id) = list
            .iter()
            .find(|c| c.get("email").and_then(|e| e.as_str()).is_some_and(|e| e.eq_ignore_ascii_case(email)))
            .and_then(id_of)
        {
            return Ok(Some(id));
        }
    }
    let made: serde_json::Value = client
        .post(format!("{}/customers", cfg.paddle_api_base))
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .json(&serde_json::json!({ "email": email }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(made.get("data").and_then(id_of))
}

/// The transaction's `items` for Paddle. Live cloud is always an ad-hoc
/// one-off INR amount for one prepaid year — the price this service worked out for the ordered
/// configuration — against PADDLE_PRODUCT_ID; a `paddle_price_id` on its
/// row is ignored (a catalog price is one fixed amount for every size).
/// Support only is its fixed price id when the row has one, else an amount
/// against the product.
///
/// The price has no billing cycle: a year is paid once and Paddle never
/// charges the card again by itself (a recurring price made Paddle renew
/// every year, and that renewal extended nothing). Buying again extends the
/// shop's year from its current end (`activate_subscription`). The amount
/// is tax exclusive (`external`): Paddle adds the tax on top, whatever the
/// account's own setting says, so what Paddle reports as the subtotal is the
/// price this service asked for (`payment_shortfall`).
pub(crate) fn checkout_items(
    product_id: Option<&str>,
    plan: &PlanRow,
    price_inr_paise: i64,
    quota_gb: Option<i32>,
    // Speed is not sold since 2026-12-21; an older client may still send it.
    _speed_mbps: Option<f64>,
) -> Result<serde_json::Value, BillingError> {
    if plan.plan_id != pricing::OFFER_LIVE_CLOUD {
        if let Some(price_id) = plan.paddle_price_id.as_deref().filter(|s| !s.is_empty()) {
            return Ok(serde_json::json!([{ "price_id": price_id, "quantity": 1 }]));
        }
    }
    let product_id = product_id
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BillingError::refused(code::PROVIDER_UNAVAILABLE, MSG_NOT_SET_UP))?;
    let name = match plan.plan_id.as_str() {
        pricing::OFFER_LIVE_CLOUD => format!(
            "Live cloud · {} GB · 1 year",
            quota_gb.unwrap_or(pricing::MIN_QUOTA_GB)
        ),
        other => other.to_string(),
    };
    Ok(serde_json::json!([{
        "quantity": 1,
        "price": {
            "name": name,
            "description": "Khaynjo Cloud, one year prepaid (tax exclusive; tax added at checkout)",
            "product_id": product_id,
            "unit_price": {
                "amount": price_inr_paise.to_string(),
                "currency_code": "INR"
            },
            "tax_mode": "external",
            // One year for one shop: Paddle's checkout must not offer a
            // quantity box, or a buyer pays twice for the same year.
            "quantity": { "minimum": 1, "maximum": 1 }
        }
    }]))
}

/// Why a completed Paddle transaction did not pay what its checkout asked:
/// another currency than INR, or less than `expected_paise` before tax once
/// any discount is taken off. `None`: it paid in full. `txn` is the
/// transaction as Paddle's API or a webhook's `data` gives it. A
/// transaction without readable totals has not shown that it paid, so it
/// is short too.
pub fn payment_shortfall(expected_paise: i64, txn: &serde_json::Value) -> Option<String> {
    let currency = txn
        .get("currency_code")
        .or_else(|| txn.pointer("/details/totals/currency_code"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !currency.eq_ignore_ascii_case("INR") {
        return Some(format!("paid in {:?}, not INR", currency));
    }
    let amount = |field: &str| -> Option<i64> {
        let v = txn.pointer(&format!("/details/totals/{field}"))?;
        match v {
            serde_json::Value::String(s) => s.trim().parse().ok(),
            serde_json::Value::Number(n) => n.as_i64(),
            _ => None,
        }
    };
    let Some(subtotal) = amount("subtotal") else {
        return Some("the transaction has no readable subtotal".into());
    };
    let discount = amount("discount").unwrap_or(0);
    let paid = subtotal - discount;
    if paid < expected_paise {
        return Some(format!(
            "paid {paid} paise before tax, the checkout asked {expected_paise}"
        ));
    }
    None
}

/// A Paddle customer id: `ctm_` and letters and digits.
pub fn is_customer_id(id: &str) -> bool {
    match id.strip_prefix("ctm_") {
        Some(rest) => !rest.is_empty() && rest.len() <= 64 && rest.bytes().all(|b| b.is_ascii_alphanumeric()),
        None => false,
    }
}

/// A Paddle transaction id as Paddle writes them: `txn_` and then letters and
/// digits only. The id comes from the client and goes into a Paddle API URL
/// that carries the API key, so nothing that could change the path or add a
/// query (`/`, `.`, `?`, `#`, `%`, spaces) may pass.
pub fn is_transaction_id(id: &str) -> bool {
    match id.strip_prefix("txn_") {
        Some(rest) => {
            !rest.is_empty() && rest.len() <= 64 && rest.bytes().all(|b| b.is_ascii_alphanumeric())
        }
        None => false,
    }
}

/// Fetch a transaction from Paddle (used after overlay `checkout.completed`
/// so local/LAN does not need an inbound webhook tunnel).
pub async fn fetch_transaction(
    cfg: &BillingConfig,
    transaction_id: &str,
) -> Result<serde_json::Value, BillingError> {
    let api_key = cfg
        .paddle_api_key
        .as_deref()
        .ok_or(BillingError::Unavailable(code::PROVIDER_UNAVAILABLE, MSG_NOT_SET_UP))?;
    if !is_transaction_id(transaction_id) {
        return Err(BillingError::refused(
            code::INVALID_TRANSACTION_ID,
            "transaction_id is not a Paddle transaction id",
        ));
    }
    let client = reqwest::Client::new();
    let res = client
        .get(format!(
            "{}/transactions/{}",
            cfg.paddle_api_base, transaction_id
        ))
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .send()
        .await
        .map_err(|e| BillingError::Upstream(format!("paddle request failed: {e}")))?;
    let status = res.status();
    let body: serde_json::Value = res
        .json()
        .await
        .map_err(|e| BillingError::Upstream(format!("paddle decode failed: {e}")))?;
    if !status.is_success() {
        return Err(BillingError::Upstream(format!(
            "paddle transaction get {}: {}",
            status, body
        )));
    }
    Ok(body.get("data").cloned().unwrap_or(body))
}

/// Paddle Billing notification signature (ts;h1=…).
pub fn verify_signature(secret: &str, signature_header: &str, body: &[u8]) -> Result<(), String> {
    let mut ts = None;
    let mut h1 = None;
    for part in signature_header.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        let k = kv.next().unwrap_or("");
        let v = kv.next().unwrap_or("");
        match k {
            "ts" => ts = Some(v),
            "h1" => h1 = Some(v),
            _ => {}
        }
    }
    let ts = ts.ok_or("missing ts in Paddle-Signature")?;
    let h1 = h1.ok_or("missing h1 in Paddle-Signature")?;
    let ts_i: i64 = ts
        .parse()
        .map_err(|_| "invalid Paddle-Signature timestamp")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "system clock before epoch")?
        .as_secs() as i64;
    if (now - ts_i).abs() > 300 {
        return Err("Paddle-Signature timestamp outside tolerance".into());
    }
    let signed = format!("{ts}:{}", String::from_utf8_lossy(body));
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| "invalid paddle webhook secret")?;
    mac.update(signed.as_bytes());
    let expected = hex::encode(mac.finalize().into_bytes());
    if !constant_time_eq(expected.as_bytes(), h1.as_bytes()) {
        return Err("Paddle-Signature mismatch".into());
    }
    Ok(())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_transaction_id_reaches_the_paddle_url() {
        assert!(is_transaction_id("txn_01hv8gq3318ktkfengj2r75gfx"));
        for bad in [
            "",
            "txn_",
            "01hv8gq3318ktkfengj2r75gfx",
            "txn_x/../../customers/ctm_1",
            "txn_x?include=customer",
            "txn_x#y",
            "txn_x%2F..",
            "txn_x y",
            "txn_x.y",
        ] {
            assert!(!is_transaction_id(bad), "{bad:?} would reach the Paddle URL");
        }
        assert!(!is_transaction_id(&format!("txn_{}", "a".repeat(65))));
    }

    /// A crafted id is refused with its code before anything is sent (the
    /// key here is not a key; a request would fail, not be refused).
    #[tokio::test]
    async fn a_crafted_transaction_id_is_refused_with_its_code() {
        let cfg = BillingConfig::from_env_map([("PADDLE_API_KEY", "not-a-key")]);
        let err = fetch_transaction(&cfg, "txn_x/../../customers/ctm_1")
            .await
            .expect_err("a crafted id reached the request");
        assert_eq!(err.code(), "invalid_transaction_id");
        assert_eq!(err.status().as_u16(), 400);

        let no_key = BillingConfig::from_env_map([("BILLING_ENABLED", "1")]);
        let err = fetch_transaction(&no_key, "txn_01hv8gq3318ktkfengj2r75gfx")
            .await
            .expect_err("no key, yet a request was made");
        assert_eq!((err.status().as_u16(), err.code()), (503, "provider_unavailable"));
    }

    fn offer(plan_id: &str, paddle_price_id: Option<&str>) -> PlanRow {
        PlanRow {
            plan_id: plan_id.into(),
            sort_order: 2,
            title: plan_id.into(),
            quota_gb: None,
            bandwidth_band: "configure".into(),
            price_inr_paise: None,
            includes_live_cloud: plan_id == pricing::OFFER_LIVE_CLOUD,
            paddle_price_id: paddle_price_id.map(str::to_string),
        }
    }

    /// Live cloud is charged what its configuration costs: an ad-hoc yearly
    /// amount against the product. A catalog price id on its row used to be
    /// charged instead — the same fixed amount for 10 GB or 1,000 GB, the
    /// computed price only in custom_data.
    #[test]
    fn live_cloud_is_always_priced_from_its_configuration() {
        let live = offer(pricing::OFFER_LIVE_CLOUD, Some("pri_01catalog"));
        let items = checkout_items(Some("pro_01khaynjo"), &live, 1_234_500, Some(40), Some(7.5))
            .expect("live cloud with a product id");
        assert!(
            items[0].get("price_id").is_none(),
            "a catalog price was charged for a configured order: {items}"
        );
        let price = &items[0]["price"];
        assert_eq!(price["product_id"], "pro_01khaynjo");
        assert_eq!(price["unit_price"], serde_json::json!({ "amount": "1234500", "currency_code": "INR" }));
        assert!(
            price.get("billing_cycle").is_none(),
            "a recurring price lets Paddle charge the card again every year by itself: {items}"
        );
        assert_eq!(price["tax_mode"], "external", "the amount must be tax exclusive: {items}");
        assert_eq!(price["name"], "Live cloud · 40 GB · 1 year");
        assert_eq!(
            price["quantity"],
            serde_json::json!({ "minimum": 1, "maximum": 1 }),
            "the buyer could change the quantity and pay for one year twice: {items}"
        );
        assert_eq!(items[0]["quantity"], 1);

        // Without the product it is not sold — never at the catalog price.
        let err = checkout_items(None, &live, 1_234_500, Some(40), Some(7.5))
            .expect_err("live cloud was sold without PADDLE_PRODUCT_ID");
        assert_eq!((err.status().as_u16(), err.code()), (400, "provider_unavailable"));

        // Support-only is no longer a self-serve offer; checkout must not
        // invent a catalog amount for it here either — callers refuse first.
        assert!(!pricing::is_self_serve_offer(pricing::OFFER_SUPPORT_ONLY));
    }

    #[test]
    fn only_a_payment_in_full_and_in_inr_pays() {
        let txn = |currency: &str, subtotal: serde_json::Value, discount: &str| {
            serde_json::json!({
                "id": "txn_01x",
                "currency_code": currency,
                "details": { "totals": { "subtotal": subtotal, "discount": discount, "tax": "180000", "total": "1180000" } }
            })
        };
        let full = txn("INR", "1000000".into(), "0");
        assert_eq!(payment_shortfall(1_000_000, &full), None);
        // More than asked (a rounding upwards) is not short.
        assert_eq!(payment_shortfall(999_999, &full), None);
        // A business that entered its GSTIN (or another tax number) may be
        // charged no tax by Paddle: the price before tax is still paid in full.
        let business = serde_json::json!({
            "id": "txn_01x",
            "currency_code": "INR",
            "business_id": "biz_01x",
            "details": { "totals": { "subtotal": "1000000", "discount": "0", "tax": "0", "total": "1000000" } }
        });
        assert_eq!(payment_shortfall(1_000_000, &business), None);
        for (what, t) in [
            ("another currency", txn("USD", "1000000".into(), "0")),
            ("a discount", txn("INR", "1000000".into(), "1")),
            ("a lower amount", txn("INR", "999999".into(), "0")),
            ("no subtotal", serde_json::json!({ "currency_code": "INR", "details": { "totals": {} } })),
            ("no totals at all", serde_json::json!({ "currency_code": "INR" })),
            ("no currency", serde_json::json!({ "details": { "totals": { "subtotal": "1000000" } } })),
        ] {
            assert!(payment_shortfall(1_000_000, &t).is_some(), "{what} was taken as paid in full");
        }
    }

    #[test]
    fn paddle_signature_roundtrip() {
        let secret = "pdl_ntfsec_test";
        let body = br#"{"event_id":"evt_1"}"#;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            .to_string();
        let signed = format!("{ts}:{}", String::from_utf8_lossy(body));
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(signed.as_bytes());
        let h1 = hex::encode(mac.finalize().into_bytes());
        let header = format!("ts={ts};h1={h1}");
        assert!(verify_signature(secret, &header, body).is_ok());
        assert!(verify_signature(secret, &header, br#"{"event_id":"x"}"#).is_err());
        let stale = format!("ts=1700000000;h1={h1}");
        assert!(verify_signature(secret, &stale, body).is_err());
    }

    /// A stand-in for Paddle's `/customers`: `known` is the customer GET
    /// finds (by any email case); POST makes `ctm_01new`.
    async fn customers_stand_in(known: Option<(&'static str, &'static str)>) -> String {
        use axum::routing::get;
        let app = axum::Router::new().route(
            "/customers",
            get(move || async move {
                let data = match known {
                    Some((id, email)) => serde_json::json!([{ "id": id, "email": email }]),
                    None => serde_json::json!([]),
                };
                axum::Json(serde_json::json!({ "data": data }))
            })
            .post(|| async { axum::Json(serde_json::json!({ "data": { "id": "ctm_01new" } })) }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    #[tokio::test]
    async fn the_buyer_is_paddles_customer_found_or_made() {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let cfg = |base: &str| BillingConfig::from_env_map([("PADDLE_API_BASE", base)]);
        let base = customers_stand_in(Some(("ctm_01known", "Buyer@Example.com"))).await;
        let got = paddle_customer_for(&client, &cfg(&base), "k", "buyer@example.com").await;
        assert_eq!(got, Ok(Some("ctm_01known".into())));
        let base = customers_stand_in(None).await;
        let got = paddle_customer_for(&client, &cfg(&base), "k", "new@example.com").await;
        assert_eq!(got, Ok(Some("ctm_01new".into())));
        // A Paddle that refuses (no permission) is an error the checkout skips.
        let got = paddle_customer_for(&client, &cfg("http://127.0.0.1:9"), "k", "x@example.com").await;
        assert!(got.is_err());
    }
}
