//! Billing env — sandbox by default. Live keys must never ship in sandbox mode.
//! Paddle dashboard: Chrome profile **MEARAJ (Gotigin)**.
//! Stripe was removed: India business location is incompatible with Stripe Tax (CLOUD_PLANS).
//!
//! Mock unpaid activation requires explicit `BILLING_ALLOW_MOCK=1` (local smoke only).
//! Never set that on public AWS APIs.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BillingMode {
    Sandbox,
    Live,
}

impl BillingMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sandbox => "sandbox",
            Self::Live => "live",
        }
    }

    pub fn paddle_env(self) -> &'static str {
        match self {
            Self::Sandbox => "sandbox",
            Self::Live => "production",
        }
    }

    pub fn paddle_api_base(self) -> &'static str {
        match self {
            Self::Sandbox => "https://sandbox-api.paddle.com",
            Self::Live => "https://api.paddle.com",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Mock,
    Paddle,
    /// A house account's free checkout (`crate::house`): no gateway. Never
    /// chosen by a request (`parse` does not know it) and never enabled.
    House,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mock => "mock",
            Self::Paddle => "paddle",
            Self::House => crate::house::PROVIDER,
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mock" => Some(Self::Mock),
            "paddle" => Some(Self::Paddle),
            // Reject legacy stripe — no longer a supported provider.
            "stripe" => None,
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BillingConfig {
    pub enabled: bool,
    pub mode: BillingMode,
    /// Local unpaid mock only when true (`BILLING_ALLOW_MOCK=1`).
    pub allow_mock: bool,
    pub default_provider: Provider,
    pub success_url: String,
    pub cancel_url: String,
    pub public_api_base: String,
    pub paddle_api_key: Option<String>,
    pub paddle_webhook_secret: Option<String>,
    pub paddle_client_token: Option<String>,
    /// Optional Paddle Product id for ad-hoc yearly amounts (configure live cloud).
    pub paddle_product_id: Option<String>,
    /// Paddle Product for onsite agent jobs (`PADDLE_ONSITE_PRODUCT_ID`):
    /// setup and onsite support of Khaynjo, sold by Gotigin (`onsite`).
    /// Unset: onsite jobs are not paid through Paddle.
    pub paddle_onsite_product_id: Option<String>,
    /// Where Paddle's API is asked: the mode's own address. Only a test build
    /// may put a loopback stand-in here (`PADDLE_API_BASE` in
    /// `from_env_map`), so no test can reach Paddle; the service never reads
    /// it from the environment.
    pub paddle_api_base: String,
    /// Paddle's list of webhook senders (`{paddle_api_base}/ips`); `None`:
    /// the signature alone decides (`PADDLE_WEBHOOK_IP_CHECK=0`, or a test
    /// that did not ask for it). See `paddle_ips`.
    pub paddle_ips: Option<super::paddle_ips::PaddleIps>,
}

impl BillingConfig {
    pub fn from_env() -> Self {
        build_config(None)
    }

    pub fn from_env_map<I, K, V>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let map: HashMap<String, String> = pairs
            .into_iter()
            .map(|(k, v)| (k.as_ref().to_string(), v.as_ref().to_string()))
            .collect();
        build_config(Some(map))
    }

    pub fn paddle_ready(&self) -> bool {
        nonempty(&self.paddle_api_key)
            && nonempty(&self.paddle_webhook_secret)
            && nonempty(&self.paddle_client_token)
    }

    /// What is wrong with this setup for the mode it names; the API refuses
    /// to start while anything is (`main`). Billing switched off has
    /// nothing to check. Paddle's keys say which world they belong to: an
    /// API key `pdl_live_…` or `pdl_sdbx_…`, a client token `live_…` or
    /// `test_…`. A sandbox key on a live API would take no money (and a
    /// live key on a sandbox API would take real money for test checkouts).
    pub fn startup_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if !self.enabled {
            return problems;
        }
        let key = self.paddle_api_key.as_deref().unwrap_or("");
        let token = self.paddle_client_token.as_deref().unwrap_or("");
        match self.mode {
            BillingMode::Live => {
                if !key.starts_with("pdl_live_") {
                    problems.push("BILLING_MODE=live needs a live PADDLE_API_KEY (pdl_live_…)".into());
                }
                if !token.starts_with("live_") {
                    problems.push("BILLING_MODE=live needs a live PADDLE_CLIENT_TOKEN (live_…)".into());
                }
                if !nonempty(&self.paddle_webhook_secret) {
                    problems.push("BILLING_MODE=live needs PADDLE_WEBHOOK_SECRET (the live notification destination's secret)".into());
                }
                if !self.paddle_product_id.as_deref().is_some_and(|p| p.starts_with("pro_")) {
                    problems.push("BILLING_MODE=live needs PADDLE_PRODUCT_ID (pro_…) of the live catalog's Khaynjo product".into());
                }
                if self.allow_mock {
                    problems.push("BILLING_MODE=live refuses BILLING_ALLOW_MOCK=1".into());
                }
                for (name, url) in [
                    ("BILLING_SUCCESS_URL", &self.success_url),
                    ("BILLING_CANCEL_URL", &self.cancel_url),
                    ("PUBLIC_API_BASE", &self.public_api_base),
                ] {
                    if !url.starts_with("https://") {
                        problems.push(format!("BILLING_MODE=live needs an https:// {name} (it is {url:?})"));
                    }
                }
            }
            BillingMode::Sandbox => {
                if key.starts_with("pdl_live_") {
                    problems.push("a sandbox API refuses a live PADDLE_API_KEY (pdl_live_…)".into());
                }
                if token.starts_with("live_") {
                    problems.push("a sandbox API refuses a live PADDLE_CLIENT_TOKEN (live_…)".into());
                }
            }
        }
        problems
    }

    pub fn provider_enabled(&self, provider: Provider) -> bool {
        match provider {
            Provider::Mock => self.allow_mock && matches!(self.mode, BillingMode::Sandbox),
            Provider::Paddle => self.paddle_ready(),
            Provider::House => false,
        }
    }

    pub fn enabled_providers(&self) -> Vec<&'static str> {
        [Provider::Mock, Provider::Paddle]
            .into_iter()
            .filter(|p| self.provider_enabled(*p))
            .map(Provider::as_str)
            .collect()
    }
}

fn nonempty(v: &Option<String>) -> bool {
    v.as_ref().is_some_and(|s| !s.is_empty())
}

fn truthy(v: &str) -> bool {
    matches!(v, "1" | "true" | "yes" | "on")
}

fn build_config(map: Option<HashMap<String, String>>) -> BillingConfig {
    let lookup = |key: &str| -> Option<String> {
        match &map {
            Some(m) => m.get(key).cloned().filter(|s| !s.is_empty()),
            None => std::env::var(key).ok().filter(|s| !s.is_empty()),
        }
    };

    let mode_raw = lookup("BILLING_MODE").unwrap_or_else(|| "sandbox".into());
    let mode = match mode_raw.to_ascii_lowercase().as_str() {
        "live" | "production" => BillingMode::Live,
        _ => BillingMode::Sandbox,
    };
    let mode_ok = matches!(
        mode_raw.to_ascii_lowercase().as_str(),
        "sandbox" | "test" | "live" | "production"
    );

    let enabled = mode_ok
        && matches!(
            lookup("BILLING_ENABLED")
                .unwrap_or_else(|| "0".into())
                .as_str(),
            "1" | "true" | "yes" | "on"
        );

    let allow_mock = truthy(&lookup("BILLING_ALLOW_MOCK").unwrap_or_else(|| "0".into()));

    let paddle_api_key = lookup("PADDLE_API_KEY");
    let paddle_webhook_secret = lookup("PADDLE_WEBHOOK_SECRET");
    let paddle_client_token = lookup("PADDLE_CLIENT_TOKEN");

    let paddle_ready = nonempty(&paddle_api_key)
        && nonempty(&paddle_webhook_secret)
        && nonempty(&paddle_client_token);

    let default_provider = match lookup("BILLING_DEFAULT_PROVIDER")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "paddle" if paddle_ready => Provider::Paddle,
        "mock" if allow_mock => Provider::Mock,
        "stripe" => {
            // Legacy env — ignore; Stripe is not supported for Gotigin.
            if paddle_ready {
                Provider::Paddle
            } else if allow_mock {
                Provider::Mock
            } else {
                Provider::Paddle
            }
        }
        _ if paddle_ready => Provider::Paddle,
        _ if allow_mock => Provider::Mock,
        _ => Provider::Paddle,
    };

    let paddle_api_base = test_paddle_api_base(&map)
        .unwrap_or_else(|| mode.paddle_api_base().to_string());
    // On unless switched off. A test turns it on itself (its Paddle is a
    // loopback stand-in), so no other test asks the network for the list.
    let ip_check = match lookup("PADDLE_WEBHOOK_IP_CHECK") {
        Some(v) => truthy(&v.to_ascii_lowercase()),
        None => map.is_none(),
    };
    let paddle_ips = ip_check
        .then(|| super::paddle_ips::PaddleIps::new(format!("{paddle_api_base}/ips")));

    BillingConfig {
        enabled,
        mode,
        allow_mock,
        default_provider,
        success_url: lookup("BILLING_SUCCESS_URL")
            .unwrap_or_else(|| "http://127.0.0.1:8012/account?billing=success".into()),
        cancel_url: lookup("BILLING_CANCEL_URL")
            .unwrap_or_else(|| "http://127.0.0.1:8012/account?billing=cancel".into()),
        public_api_base: lookup("PUBLIC_API_BASE")
            .unwrap_or_else(|| "http://127.0.0.1:8080".into()),
        paddle_api_key,
        paddle_webhook_secret,
        paddle_client_token,
        paddle_product_id: lookup("PADDLE_PRODUCT_ID"),
        paddle_onsite_product_id: lookup("PADDLE_ONSITE_PRODUCT_ID"),
        paddle_api_base,
        paddle_ips,
    }
}

/// A test's loopback stand-in for Paddle's API (pairs only).
#[cfg(test)]
fn test_paddle_api_base(map: &Option<HashMap<String, String>>) -> Option<String> {
    map.as_ref()?.get("PADDLE_API_BASE").cloned()
}

#[cfg(not(test))]
fn test_paddle_api_base(_: &Option<HashMap<String, String>>) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &[(&str, &str)] = &[
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "live"),
        ("PADDLE_API_KEY", "pdl_live_apikey_01x"),
        ("PADDLE_CLIENT_TOKEN", "live_0123"),
        ("PADDLE_WEBHOOK_SECRET", "pdl_ntfset_01x"),
        ("PADDLE_PRODUCT_ID", "pro_01khaynjo"),
        ("BILLING_SUCCESS_URL", "https://khaynjo.com/account?billing=success"),
        ("BILLING_CANCEL_URL", "https://khaynjo.com/account?billing=cancel"),
        ("PUBLIC_API_BASE", "https://api.khaynjo.com"),
    ];

    fn with(changes: &[(&'static str, &'static str)]) -> BillingConfig {
        let mut pairs: Vec<(&str, &str)> = LIVE.iter().copied().filter(|(k, _)| !changes.iter().any(|(c, _)| c == k)).collect();
        pairs.extend(changes.iter().copied().filter(|(_, v)| !v.is_empty()));
        BillingConfig::from_env_map(pairs)
    }

    #[test]
    fn a_complete_live_setup_starts() {
        assert_eq!(with(&[]).startup_problems(), Vec::<String>::new());
    }

    #[test]
    fn a_live_api_refuses_to_start_with_anything_sandbox_or_missing() {
        for (what, change) in [
            ("a sandbox API key", ("PADDLE_API_KEY", "pdl_sdbx_apikey_01x")),
            ("a sandbox client token", ("PADDLE_CLIENT_TOKEN", "test_0123")),
            ("no webhook secret", ("PADDLE_WEBHOOK_SECRET", "")),
            ("no product", ("PADDLE_PRODUCT_ID", "")),
            ("the mock", ("BILLING_ALLOW_MOCK", "1")),
            ("a local success page", ("BILLING_SUCCESS_URL", "http://127.0.0.1:8012/account?billing=success")),
            ("no cancel page", ("BILLING_CANCEL_URL", "")),
            ("a plain-http API base", ("PUBLIC_API_BASE", "http://api.khaynjo.com")),
        ] {
            let problems = with(&[change]).startup_problems();
            assert!(!problems.is_empty(), "a live API with {what} would start");
        }
    }

    #[test]
    fn a_sandbox_api_refuses_live_keys_and_billing_off_checks_nothing() {
        let sandbox = |key: &'static str, token: &'static str| {
            BillingConfig::from_env_map([
                ("BILLING_ENABLED", "1"),
                ("BILLING_MODE", "sandbox"),
                ("PADDLE_API_KEY", key),
                ("PADDLE_CLIENT_TOKEN", token),
            ])
        };
        assert!(sandbox("pdl_sdbx_apikey_01x", "test_0123").startup_problems().is_empty());
        assert!(!sandbox("pdl_live_apikey_01x", "test_0123").startup_problems().is_empty());
        assert!(!sandbox("pdl_sdbx_apikey_01x", "live_0123").startup_problems().is_empty());
        let off = BillingConfig::from_env_map([("BILLING_MODE", "live"), ("PADDLE_API_KEY", "pdl_sdbx_apikey_01x")]);
        assert!(off.startup_problems().is_empty(), "billing off has nothing to check");
    }
}
