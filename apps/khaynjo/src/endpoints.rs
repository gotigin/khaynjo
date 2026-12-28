//! Every network address this app uses, picked when the app is built — never
//! at run time.
//!
//! Owner rule (2026-12-10): development = complete local, release = complete
//! production. A development build talks only to the developer's machine or
//! LAN: the Firebase Auth Emulator and cloud API that
//! `scripts/dev-stack.sh khaynjo up` starts, and the site pages that
//! `./sites/khaynjo/scripts/preview-web.sh` serves (`/account`, `/shop`;
//! Khaynjo's also the menu catalogue). A release build talks only to
//! production and never to a local or LAN address. Never both.
//!
//! The one switch is `cfg(kumkaj_dev)`. build.rs sets it when it bakes
//! `env/development.env` (`KUMKAJ_ENV=development`, or a Cargo debug build
//! without `KUMKAJ_ENV`). Not the Cargo debug flag and not the run-time
//! environment: Android dev builds (profile `android-dev`) and Windows dev
//! packages (`--release`) are optimised and still development, and Android
//! has no environment to read. build.rs also bakes the dev host
//! (`KUMKAJ_DEV_HOST`: localhost, loopback, 10/8, 172.16/12 or 192.168/16
//! only; default 127.0.0.1) and the stack's ports (`env/development.env`, the
//! same as `scripts/dev-stack.sh`). A release binary holds none of them.
//!
//! Each app keeps its own copy of this file; the four are the same but for
//! the product (and the blocks marked Khaynjo-only: catalogue, WhatsApp).
//! `scripts/check-dev-prod-split.sh` fails on a production address anywhere
//! else under `src/`, and on the copies drifting apart.

use std::net::{IpAddr, Ipv4Addr};

/// Which side of the owner rule this build is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// This machine or the LAN only (`cfg(kumkaj_dev)`).
    Development,
    /// Production only.
    Production,
}

impl Build {
    /// `KUMKAJ_ENV`'s name for it.
    pub fn name(self) -> &'static str {
        match self {
            Build::Development => "development",
            Build::Production => "production",
        }
    }
}

/// This build's side.
pub const BUILD: Build = if cfg!(kumkaj_dev) {
    Build::Development
} else {
    Build::Production
};

/// Run-time override of the cloud API base (ops: another task's address).
/// Followed only on this build's own side — see [`check_override`].
pub const CLOUD_API_BASE_ENV: &str = "KHAYNJO_CLOUD_API_BASE";

#[cfg(not(kumkaj_dev))]
mod side {
    pub const IDENTITY_BASE: &str = "https://identitytoolkit.googleapis.com/v1";
    pub const SECURE_TOKEN_BASE: &str = "https://securetoken.googleapis.com/v1";
    pub const CLOUD_API_BASE: &str = "https://api.khaynjo.com";
    pub const ACCOUNT_URL: &str = "https://khaynjo.com/account";
    pub const ACCOUNT_DELETE_URL: &str = "https://khaynjo.com/account/delete";
    pub const SHOP_URL: &str = "https://khaynjo.com/shop";
    /// Sign-in providers' OAuth endpoints (authorize, token) for the app's
    /// own browser + loopback sign-in (`cloud_auth_inapp`).
    pub const IDP_GOOGLE: Option<(&str, &str)> =
        Some(("https://accounts.google.com/o/oauth2/v2/auth", "https://oauth2.googleapis.com/token"));
    pub const IDP_MICROSOFT: Option<(&str, &str)> = Some((
        "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
        "https://login.microsoftonline.com/common/oauth2/v2.0/token",
    ));
    pub const IDP_GITHUB: Option<(&str, &str)> =
        Some(("https://github.com/login/oauth/authorize", "https://github.com/login/oauth/access_token"));
    // BEGIN khaynjo-only
    pub const GRAPH_HOST: &str = "https://graph.facebook.com";
    /// The signed update file (app_update.rs).
    pub const UPDATES_URL: &str = "https://khaynjo.com/updates/latest.json";
    // END khaynjo-only
}

/// The local stack, at the host and ports build.rs baked in.
#[cfg(kumkaj_dev)]
mod side {
    pub const IDENTITY_BASE: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_AUTH_PORT"),
        "/identitytoolkit.googleapis.com/v1"
    );
    pub const SECURE_TOKEN_BASE: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_AUTH_PORT"),
        "/securetoken.googleapis.com/v1"
    );
    pub const CLOUD_API_BASE: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_API_PORT")
    );
    pub const ACCOUNT_URL: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_SITE_PORT"),
        "/account"
    );
    pub const ACCOUNT_DELETE_URL: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_SITE_PORT"),
        "/account/delete"
    );
    pub const SHOP_URL: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_SITE_PORT"),
        "/shop"
    );
    /// No identity provider on the local stack (the Auth Emulator has no
    /// redirect sign-in for native apps): federated sign-in is off in
    /// development builds; phone sign-in uses the emulator.
    pub const IDP_GOOGLE: Option<(&str, &str)> = None;
    pub const IDP_MICROSOFT: Option<(&str, &str)> = None;
    pub const IDP_GITHUB: Option<(&str, &str)> = None;
    // BEGIN khaynjo-only
    /// A dead end on the dev host (the discard port): WhatsApp Test / Send
    /// fail as a network error and never reach Meta.
    pub const GRAPH_HOST: &str = concat!("http://", env!("KUMKAJ_DEV_HOST"), ":9");
    /// The site preview's update file (`preview-web.sh`).
    pub const UPDATES_URL: &str = concat!(
        "http://",
        env!("KUMKAJ_DEV_HOST"),
        ":",
        env!("KUMKAJ_DEV_SITE_PORT"),
        "/updates/latest.json"
    );
    // END khaynjo-only
}

/// Firebase Auth REST (Identity Toolkit): production, or the Auth Emulator.
pub fn identity_base() -> &'static str {
    side::IDENTITY_BASE
}

/// A sign-in provider's OAuth (authorize, token) endpoints on this build's
/// side; None where this build has none (development).
pub fn idp_endpoints(provider_id: &str) -> Option<(&'static str, &'static str)> {
    match provider_id {
        "google.com" => side::IDP_GOOGLE,
        "microsoft.com" => side::IDP_MICROSOFT,
        "github.com" => side::IDP_GITHUB,
        _ => None,
    }
}

/// Firebase token refresh (Secure Token): production, or the Auth Emulator.
pub fn secure_token_base() -> &'static str {
    side::SECURE_TOKEN_BASE
}

/// The product's cloud API (no trailing `/`): production, or the local one.
/// [`CLOUD_API_BASE_ENV`] may point it elsewhere on the same side.
pub fn cloud_api_base() -> String {
    let raw = std::env::var(CLOUD_API_BASE_ENV).ok();
    resolve(CLOUD_API_BASE_ENV, raw.as_deref(), side::CLOUD_API_BASE, BUILD)
}

/// The site's account page (Google and the other sign-in methods).
pub fn account_url() -> &'static str {
    side::ACCOUNT_URL
}

/// The site's page to delete the account, or get a deleted one back. It
/// sells nothing, so the Play build may link to it (Google Play requires a
/// way to delete the account from the app).
pub fn account_delete_url() -> &'static str {
    side::ACCOUNT_DELETE_URL
}

/// The site's cloud plan shop.
pub fn shop_url() -> &'static str {
    side::SHOP_URL
}

// BEGIN khaynjo-only
/// Meta's Graph API (WhatsApp Cloud): production, or a local dead end.
pub fn graph_host() -> &'static str {
    side::GRAPH_HOST
}

/// The signed update file: newest Khaynjo per platform (app_update.rs).
pub fn updates_url() -> &'static str {
    side::UPDATES_URL
}
// END khaynjo-only

/// What a saved sign-in is tagged with: `<env>|<identity base>`. A session
/// is only ever sent back to the Auth it came from (`cloud_auth`).
pub fn session_origin() -> String {
    format!("{}|{}", BUILD.name(), identity_base())
}

/// `raw` (an override's value) when `build` may use it, else `default` — both
/// without a trailing `/`. An override outside the rule is ignored with one
/// log line.
pub fn resolve(var: &str, raw: Option<&str>, default: &str, build: Build) -> String {
    let default = default.trim_end_matches('/').to_string();
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return default;
    };
    match check_override(raw, build) {
        Ok(base) => base,
        Err(why) => {
            note_ignored(var, &why);
            default
        }
    }
}

/// The rule for a run-time override. Development: `http` or `https` on this
/// machine or the LAN ([`is_local_host`]). Production: `https` on a public
/// host only ([`is_public_host`]). `Ok` is the base without a trailing `/`;
/// `Err` says why it is refused.
pub fn check_override(raw: &str, build: Build) -> Result<String, String> {
    let base = raw.trim().trim_end_matches('/');
    let Some((scheme, host)) = scheme_and_host(base) else {
        return Err("not a plain http(s) address".into());
    };
    match build {
        Build::Development if is_local_host(&host) => Ok(base.to_string()),
        Build::Development => Err(format!(
            "a development build talks only to this machine or the LAN, not {host}"
        )),
        Build::Production if scheme != "https" => {
            Err("a release build talks to production over https only".into())
        }
        Build::Production if !is_public_host(&host) => Err(format!(
            "a release build never talks to a local or LAN address ({host})"
        )),
        Build::Production => Ok(base.to_string()),
    }
}

/// One line per ignored override and reason, on stderr and in the local
/// diagnostics — not on every request.
fn note_ignored(var: &str, why: &str) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let key = format!("{var}|{why}");
    {
        let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen.contains(&key) {
            return;
        }
        seen.push(key);
    }
    let line = format!("{var} ignored: {why}");
    eprintln!("Kumkaj: {line}");
    crate::diag::warn(crate::diag::Cat::System, "endpoint_override_ignored", &line);
}

/// `(scheme, host)` of a plain `http`/`https` URL: both lower-case, an IPv6
/// host without its brackets. `None` for anything else: another scheme, user
/// info (`user@host`), a bad port, white space.
fn scheme_and_host(url: &str) -> Option<(String, String)> {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => {
            let (host, tail) = v6.split_once(']')?;
            match tail {
                "" => (host, None),
                _ => (host, Some(tail.strip_prefix(':')?)),
            }
        }
        None => match authority.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        },
    };
    if let Some(port) = port {
        let valid = !port.is_empty()
            && port.len() <= 5
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p));
        if !valid {
            return None;
        }
    }
    if host.is_empty() {
        return None;
    }
    Some((scheme, host.to_ascii_lowercase()))
}

fn bare_host(host: &str) -> String {
    host.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase()
}

/// This machine or the LAN: `localhost` (and `*.localhost`), loopback,
/// 10/8, 172.16/12, 192.168/16 — the rule the sites use
/// (`sites/_shared/client/dev-mode.js`).
pub fn is_local_host(host: &str) -> bool {
    let h = bare_host(host);
    if h == "localhost" || h.ends_with(".localhost") {
        return true;
    }
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback(),
        Err(_) => false,
    }
}

/// A host a release build may talk to: a public IP address, or a dotted DNS
/// name that is not a local one. Names are judged by their spelling — nothing
/// is looked up.
pub fn is_public_host(host: &str) -> bool {
    let h = bare_host(host);
    let h = h.trim_end_matches('.');
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => is_public_v4(ip),
        Ok(IpAddr::V6(ip)) => match ip.to_ipv4_mapped() {
            Some(v4) => is_public_v4(v4),
            None => {
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || ip.is_unique_local()
                    || ip.is_unicast_link_local())
            }
        },
        Err(_) => {
            const LOCAL_NAMES: [&str; 7] =
                ["localhost", "local", "lan", "internal", "home.arpa", "localdomain", "home"];
            let labels_ok = h.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            });
            // "127.1", "10.0.0.300": not an address Rust parses, but one a
            // resolver may still turn into a local one.
            let numeric_tld = h
                .rsplit('.')
                .next()
                .is_some_and(|tld| tld.bytes().all(|b| b.is_ascii_digit()));
            labels_ok
                && h.contains('.')
                && !numeric_tld
                && !LOCAL_NAMES
                    .iter()
                    .any(|name| h == *name || h.ends_with(&format!(".{name}")))
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    let shared = a == 100 && (64..=127).contains(&b); // 100.64/10 (carrier NAT)
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || shared
        || a == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What this build talks to by default, override or not.
    fn every_default() -> Vec<&'static str> {
        let all = vec![
            identity_base(),
            secure_token_base(),
            side::CLOUD_API_BASE,
            account_url(),
            shop_url(),
        ];
        // BEGIN khaynjo-only
        let mut all = all;
        all.push(graph_host());
        all.push(updates_url());
        // END khaynjo-only
        all
    }

    /// Every address this build uses by default passes the same rule an
    /// override must: development — this machine or the LAN; production —
    /// https on a public host.
    #[test]
    fn every_endpoint_is_on_this_builds_side() {
        for url in every_default() {
            assert_eq!(
                check_override(url, BUILD).as_deref(),
                Ok(url),
                "{url} is not on the {} side",
                BUILD.name()
            );
        }
    }

    #[cfg(kumkaj_dev)]
    #[test]
    fn a_development_build_talks_only_to_the_local_stack() {
        assert_eq!(BUILD, Build::Development);
        let host = env!("KUMKAJ_DEV_HOST");
        assert!(is_local_host(host), "dev host {host}");
        let at = |port: &str| format!("http://{host}:{port}");
        let (auth, api, site) = (
            at(env!("KUMKAJ_DEV_AUTH_PORT")),
            at(env!("KUMKAJ_DEV_API_PORT")),
            at(env!("KUMKAJ_DEV_SITE_PORT")),
        );
        assert_eq!(identity_base(), format!("{auth}/identitytoolkit.googleapis.com/v1"));
        assert_eq!(secure_token_base(), format!("{auth}/securetoken.googleapis.com/v1"));
        assert_eq!(side::CLOUD_API_BASE, api);
        assert_eq!(account_url(), format!("{site}/account"));
        assert_eq!(shop_url(), format!("{site}/shop"));
        // BEGIN khaynjo-only
        assert_eq!(graph_host(), at("9"), "WhatsApp must dead-end locally");
        // END khaynjo-only
        for url in every_default() {
            assert!(!url.starts_with("https://"), "{url}");
            assert!(check_override(url, Build::Production).is_err(), "{url} would pass as production");
        }
        assert_eq!(session_origin(), format!("development|{auth}/identitytoolkit.googleapis.com/v1"));
    }

    #[cfg(not(kumkaj_dev))]
    #[test]
    fn a_release_build_talks_only_to_production() {
        assert_eq!(BUILD, Build::Production);
        assert_eq!(identity_base(), "https://identitytoolkit.googleapis.com/v1");
        assert_eq!(secure_token_base(), "https://securetoken.googleapis.com/v1");
        assert_eq!(side::CLOUD_API_BASE, "https://api.khaynjo.com");
        assert_eq!(account_url(), "https://khaynjo.com/account");
        assert_eq!(account_delete_url(), "https://khaynjo.com/account/delete");
        assert_eq!(shop_url(), "https://khaynjo.com/shop");
        // BEGIN khaynjo-only
        assert_eq!(graph_host(), "https://graph.facebook.com");
        // END khaynjo-only
        for url in every_default() {
            assert!(check_override(url, Build::Development).is_err(), "{url} would pass as local");
        }
        assert_eq!(session_origin(), "production|https://identitytoolkit.googleapis.com/v1");
    }

    #[test]
    fn a_development_override_stays_on_this_machine_or_the_lan() {
        let dev = |raw: &str| check_override(raw, Build::Development);
        for ok in [
            "http://127.0.0.1:18080",
            "http://localhost:18080",
            "https://localhost",
            "http://[::1]:18080",
            "http://10.0.0.2:1",
            "http://172.16.0.1",
            "http://172.31.255.254:8080/api",
            "http://192.168.1.5:18080",
        ] {
            assert_eq!(dev(ok).as_deref(), Ok(ok), "{ok}");
        }
        assert_eq!(dev(" http://192.168.1.5:18080/ ").as_deref(), Ok("http://192.168.1.5:18080"));
        for refused in [
            "https://api.example.com",
            "http://172.32.0.1",
            "http://8.8.8.8",
            "http://127.0.0.1.example.com",
            "http://[fd00::1]",
            "ftp://127.0.0.1",
            "127.0.0.1:18080",
            "http://user@127.0.0.1:18080",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:18080x",
            "http://",
            "http://127.0.0.1 :18080",
        ] {
            assert!(dev(refused).is_err(), "{refused} was accepted");
        }
    }

    #[test]
    fn a_production_override_is_https_on_a_public_host() {
        let prod = |raw: &str| check_override(raw, Build::Production);
        for ok in ["https://api.example.com", "https://api-2.example.com:8443/base", "https://54.12.34.56"] {
            assert_eq!(prod(ok).as_deref(), Ok(ok), "{ok}");
        }
        assert_eq!(prod("https://api.example.com/").as_deref(), Ok("https://api.example.com"));
        for refused in [
            "http://api.example.com",
            "https://127.0.0.1:18080",
            "https://localhost",
            "https://dev.localhost",
            "https://10.1.2.3",
            "https://172.20.0.1",
            "https://192.168.1.5",
            "https://169.254.1.1",
            "https://100.64.0.1",
            "https://0.0.0.0",
            "https://[::1]",
            "https://[fd00::1]",
            "https://[fe80::1]",
            "https://[::ffff:192.168.1.1]",
            "https://printer.local",
            "https://box.lan",
            "https://api.internal",
            "https://intranet",
            "https://127.1",
            "https://user@api.example.com",
            "ftp://api.example.com",
        ] {
            assert!(prod(refused).is_err(), "{refused} was accepted");
        }
    }

    #[test]
    fn an_override_off_this_side_falls_back_to_the_default() {
        let var = "KUMKAJ_ENDPOINTS_TEST_BASE";
        let default = "https://api.example.com/";
        // No override, or an empty one: the default, without its slash.
        assert_eq!(resolve(var, None, default, Build::Production), "https://api.example.com");
        assert_eq!(resolve(var, Some("  "), default, Build::Production), "https://api.example.com");
        // On its side it wins; off it, the default stays.
        assert_eq!(resolve(var, Some("https://api-2.example.com/"), default, Build::Production), "https://api-2.example.com");
        assert_eq!(resolve(var, Some("http://127.0.0.1:18080"), default, Build::Production), "https://api.example.com");
        let local = "http://127.0.0.1:18080";
        assert_eq!(resolve(var, Some("http://192.168.1.9:18080/"), local, Build::Development), "http://192.168.1.9:18080");
        assert_eq!(resolve(var, Some("https://api.example.com"), local, Build::Development), local);
    }

    #[test]
    fn the_api_base_has_no_trailing_slash() {
        assert!(!cloud_api_base().ends_with('/'));
    }

    #[test]
    fn the_session_origin_names_the_build_and_its_auth() {
        let origin = session_origin();
        let (env, auth) = origin.split_once('|').unwrap();
        assert_eq!(env, BUILD.name());
        assert_eq!(auth, identity_base());
    }
}
