use uuid::Uuid;

use crate::db::{Account, PlanRow};

use super::config::BillingConfig;
use super::{BillingError, CreatedCheckout};

/// Local sandbox checkout — no money moves. Complete via
/// `POST /v1/billing/sandbox/complete` after the operator "pays".
pub async fn create_checkout(
    cfg: &BillingConfig,
    checkout_id: Uuid,
    account: &Account,
    plan: &PlanRow,
) -> Result<CreatedCheckout, BillingError> {
    let external_id = format!("mock_cs_{checkout_id}");
    let url = mock_checkout_url(cfg, checkout_id, account, plan);
    // Prefer a stable API-local complete hint in the URL for smoke tests.
    let _ = cfg.public_api_base;
    Ok(CreatedCheckout { external_id, url })
}

/// The site's own account page — the success URL without its query — with
/// the mock checkout's id: `…/account?billing=mock&…`. Until 2026-12-17 the
/// page's path was appended a second time (`…/account/account?…`), a page
/// the site does not have.
fn mock_checkout_url(cfg: &BillingConfig, checkout_id: Uuid, account: &Account, plan: &PlanRow) -> String {
    let account_page = cfg.success_url.split('?').next().unwrap_or_default();
    format!(
        "{account_page}?billing=mock&checkout_id={checkout_id}&plan={}&account={}",
        plan.plan_id, account.account_id
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mock_checkout_opens_the_sites_account_page_once() {
        let account = Account {
            account_id: Uuid::nil(),
            username: "owner".into(),
            email: None,
            phone: None,
            display_name: None,
            email_verified_hint: false,
            house: false,
        };
        let plan = PlanRow {
            plan_id: "live_cloud".into(),
            sort_order: 1,
            title: "Live cloud".into(),
            quota_gb: Some(10),
            bandwidth_band: "2.5".into(),
            price_inr_paise: Some(1_000_005),
            includes_live_cloud: true,
            paddle_price_id: None,
        };
        let id = Uuid::nil();
        for (success, page) in [
            ("http://127.0.0.1:8012/account?billing=success", "http://127.0.0.1:8012/account"),
            ("https://khaynjo.com/account?billing=success&x=1", "https://khaynjo.com/account"),
            ("https://khaynjo.com/account", "https://khaynjo.com/account"),
        ] {
            let cfg = BillingConfig::from_env_map([("BILLING_SUCCESS_URL", success)]);
            let url = mock_checkout_url(&cfg, id, &account, &plan);
            assert_eq!(
                url,
                format!("{page}?billing=mock&checkout_id={id}&plan=live_cloud&account={id}"),
                "from {success}"
            );
            assert!(!url.contains("/account/account"), "{url}");
        }
    }
}
