//! In-app sign-in methods beyond email/password, matching the website's
//! `/account` (sites/khaynjo/client/account-app.js): phone (SMS code) and
//! Google / Microsoft / GitHub — all into the same Firebase project, all
//! ending in an [`AuthSession`] that `cloud_api::ensure_with_session` takes
//! from there (the same `/v1/me` → Owner PIN link → sync path as email).
//!
//! Federated providers: the app opens the provider's own consent page in the
//! system browser and receives the answer itself on a loopback address
//! (RFC 8252: authorization code + PKCE, `http://127.0.0.1:<port>/`), then
//! hands the provider's token to Firebase (`accounts:signInWithIdp`). The
//! person never lands on khaynjo.com and never types anything into the app
//! for it. Providers' consent pages refuse embedded web views, so the system
//! browser is the only way a native app may show them.
//!
//! What a build can offer is configured, never assumed:
//! - Phone: the Auth Emulator (development builds) sends codes without a
//!   robot check. Production Firebase requires one (reCAPTCHA / Play
//!   Integrity) that this app cannot yet produce, so production builds do not
//!   offer phone until that exists.
//! - Federated: a provider is offered only when its native OAuth client is set
//!   in `env/<env>.env` (`KHAYNJO_OAUTH_<PROVIDER>_CLIENT_ID`, and
//!   `_CLIENT_SECRET` where the provider demands one even of installed apps),
//!   this build's side has its endpoints (`endpoints::idp_endpoints`:
//!   production only — the local stack has no identity provider) and the
//!   device can open the system browser (`cloud_auth::can_open_browser`,
//!   including Android via `MakepadActivity.openUrl`).

use crate::cloud_auth::{AuthSession, FIREBASE_API_KEY, friendly_firebase_message};
use crate::endpoints;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A federated sign-in provider the website also offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Google,
    Microsoft,
    GitHub,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Google, Provider::Microsoft, Provider::GitHub];

    /// Firebase's provider id.
    pub fn provider_id(self) -> &'static str {
        match self {
            Provider::Google => "google.com",
            Provider::Microsoft => "microsoft.com",
            Provider::GitHub => "github.com",
        }
    }

    /// The provider's own name (a name — never translated).
    pub fn name(self) -> &'static str {
        match self {
            Provider::Google => "Google",
            Provider::Microsoft => "Microsoft",
            Provider::GitHub => "GitHub",
        }
    }

    fn scope(self) -> &'static str {
        match self {
            Provider::Google => "openid email profile",
            Provider::Microsoft => "openid email profile User.Read",
            Provider::GitHub => "read:user user:email",
        }
    }

    /// (client id, client secret) from this build's env file, if configured.
    fn client(self) -> Option<(&'static str, Option<&'static str>)> {
        let (id, secret) = match self {
            Provider::Google => (
                option_env!("KHAYNJO_OAUTH_GOOGLE_CLIENT_ID"),
                option_env!("KHAYNJO_OAUTH_GOOGLE_CLIENT_SECRET"),
            ),
            Provider::Microsoft => (
                option_env!("KHAYNJO_OAUTH_MICROSOFT_CLIENT_ID"),
                option_env!("KHAYNJO_OAUTH_MICROSOFT_CLIENT_SECRET"),
            ),
            Provider::GitHub => (
                option_env!("KHAYNJO_OAUTH_GITHUB_CLIENT_ID"),
                option_env!("KHAYNJO_OAUTH_GITHUB_CLIENT_SECRET"),
            ),
        };
        let id = id.map(str::trim).filter(|s| !s.is_empty())?;
        Some((id, secret.map(str::trim).filter(|s| !s.is_empty())))
    }

    /// True when this build can sign in with this provider in the app.
    pub fn available(self) -> bool {
        crate::cloud_auth::can_open_browser()
            && self.client().is_some()
            && endpoints::idp_endpoints(self.provider_id()).is_some()
    }
}

/// Providers this build offers in the app (possibly none).
pub fn available_providers() -> Vec<Provider> {
    Provider::ALL.into_iter().filter(|p| p.available()).collect()
}

/// True when this build can sign in by phone in the app (see module docs).
pub fn phone_available() -> bool {
    endpoints::BUILD == endpoints::Build::Development
}

// ------------------------------------------------------------------ Firebase

#[derive(Deserialize)]
struct IdpResponse {
    #[serde(rename = "idToken", default)]
    id_token: String,
    #[serde(rename = "refreshToken", default)]
    refresh_token: String,
    #[serde(rename = "expiresIn", default)]
    expires_in: String,
    #[serde(rename = "localId", default)]
    local_id: String,
    email: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "phoneNumber")]
    phone_number: Option<String>,
    #[serde(rename = "isNewUser", default)]
    is_new_user: bool,
    #[serde(rename = "needConfirmation", default)]
    need_confirmation: bool,
    #[serde(rename = "errorMessage")]
    error_message: Option<String>,
}

fn post(url: &str, body: &serde_json::Value) -> Result<IdpResponse, String> {
    let resp = ureq::post(url)
        .set("Content-Type", "application/json")
        .send_json(body.clone())
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let text = r.into_string().unwrap_or_default();
                let msg = serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v["error"]["message"].as_str().map(str::to_string));
                match msg {
                    Some(m) => friendly_sign_in_message(&m),
                    None => format!("Auth HTTP {code}"),
                }
            }
            ureq::Error::Transport(t) => crate::cloud_api::unreachable("sign-in", &t),
        })?;
    resp.into_json::<IdpResponse>().map_err(|e| format!("Auth response: {e}"))
}

/// Shop-facing copy for the phone / provider error codes (the email ones are
/// `cloud_auth::friendly_firebase_message`).
pub fn friendly_sign_in_message(code: &str) -> String {
    let code = code.trim();
    let head = code.split([' ', ':']).next().unwrap_or(code);
    match head {
        "INVALID_PHONE_NUMBER" | "MISSING_PHONE_NUMBER" => {
            "Enter the phone number with its country code, like +91 98765 43210.".into()
        }
        "INVALID_CODE" | "INVALID_SESSION_INFO" | "MISSING_CODE" => {
            "That code is not right. Check the SMS and try again.".into()
        }
        "SESSION_EXPIRED" | "CODE_EXPIRED" => "That code has expired. Send a new one.".into(),
        "QUOTA_EXCEEDED" => "Too many codes sent. Try again later.".into(),
        "FEDERATED_USER_ID_ALREADY_LINKED" | "EMAIL_EXISTS" => {
            "That email already has a Khaynjo account with another sign-in method. Sign in that way.".into()
        }
        "INVALID_IDP_RESPONSE" => "The provider's answer was not accepted. Try again.".into(),
        _ => friendly_firebase_message(code),
    }
}

fn session_from(r: IdpResponse) -> Result<(AuthSession, bool), String> {
    if let Some(m) = r.error_message.filter(|m| !m.trim().is_empty()) {
        return Err(friendly_sign_in_message(&m));
    }
    if r.need_confirmation {
        return Err(friendly_sign_in_message("FEDERATED_USER_ID_ALREADY_LINKED"));
    }
    if r.id_token.is_empty() || r.local_id.is_empty() {
        return Err("Sign-in did not finish. Try again.".into());
    }
    let secs: u64 = r.expires_in.parse().unwrap_or(3600);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let display = r
        .display_name
        .filter(|s| !s.trim().is_empty())
        .or(r.phone_number.filter(|s| !s.trim().is_empty()));
    Ok((
        AuthSession {
            local_id: r.local_id,
            email: r.email.filter(|s| !s.trim().is_empty()),
            display_name: display,
            id_token: r.id_token,
            refresh_token: r.refresh_token,
            expires_at: now.saturating_add(secs.saturating_sub(60)),
            origin: endpoints::session_origin(),
        },
        r.is_new_user,
    ))
}

/// The phone number as Firebase wants it (E.164): `+`, then digits only.
pub fn normalize_phone(typed: &str) -> Result<String, String> {
    let t = typed.trim();
    let digits: String = t.chars().filter(char::is_ascii_digit).collect();
    if !t.starts_with('+') || digits.len() < 8 || digits.len() > 15 {
        return Err(friendly_sign_in_message("INVALID_PHONE_NUMBER"));
    }
    Ok(format!("+{digits}"))
}

/// Text an SMS code to `phone`; returns the session the code belongs to.
pub fn send_phone_code(phone: &str) -> Result<String, String> {
    if !phone_available() {
        return Err("Phone sign-in is not available in this build yet.".into());
    }
    let phone = normalize_phone(phone)?;
    let url = format!(
        "{}/accounts:sendVerificationCode?key={FIREBASE_API_KEY}",
        endpoints::identity_base()
    );
    let resp = ureq::post(&url)
        .set("Content-Type", "application/json")
        .send_json(serde_json::json!({ "phoneNumber": phone }))
        .map_err(|e| match e {
            ureq::Error::Status(_, r) => {
                let text = r.into_string().unwrap_or_default();
                serde_json::from_str::<serde_json::Value>(&text)
                    .ok()
                    .and_then(|v| v["error"]["message"].as_str().map(friendly_sign_in_message))
                    .unwrap_or_else(|| "Could not send the code.".into())
            }
            ureq::Error::Transport(t) => crate::cloud_api::unreachable("phone code", &t),
        })?;
    let v: serde_json::Value = resp.into_json().map_err(|e| format!("Auth response: {e}"))?;
    v["sessionInfo"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "Could not send the code.".into())
}

/// Sign in with the SMS code. `bool`: the account was created just now.
pub fn sign_in_with_phone_code(session_info: &str, code: &str) -> Result<(AuthSession, bool), String> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if code.len() != 6 {
        return Err(friendly_sign_in_message("INVALID_CODE"));
    }
    if session_info.trim().is_empty() {
        return Err(friendly_sign_in_message("SESSION_EXPIRED"));
    }
    let url = format!(
        "{}/accounts:signInWithPhoneNumber?key={FIREBASE_API_KEY}",
        endpoints::identity_base()
    );
    session_from(post(&url, &serde_json::json!({ "sessionInfo": session_info, "code": code }))?)
}

/// What a provider handed back: Firebase takes either token.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderTokens {
    pub id_token: Option<String>,
    pub access_token: Option<String>,
}

/// `postBody` of `accounts:signInWithIdp` for these tokens.
pub fn idp_post_body(provider: Provider, tokens: &ProviderTokens) -> Result<String, String> {
    let mut parts = Vec::new();
    if let Some(t) = tokens.id_token.as_deref().filter(|t| !t.is_empty()) {
        parts.push(format!("id_token={}", form_encode(t)));
    }
    if let Some(t) = tokens.access_token.as_deref().filter(|t| !t.is_empty()) {
        parts.push(format!("access_token={}", form_encode(t)));
    }
    if parts.is_empty() {
        return Err(friendly_sign_in_message("INVALID_IDP_RESPONSE"));
    }
    parts.push(format!("providerId={}", provider.provider_id()));
    Ok(parts.join("&"))
}

/// Firebase sign-in with a provider's token.
pub fn sign_in_with_idp(provider: Provider, tokens: &ProviderTokens) -> Result<(AuthSession, bool), String> {
    let url = format!("{}/accounts:signInWithIdp?key={FIREBASE_API_KEY}", endpoints::identity_base());
    let body = serde_json::json!({
        "postBody": idp_post_body(provider, tokens)?,
        // Firebase wants a URI here; the app has no page of its own.
        "requestUri": "http://localhost",
        "returnSecureToken": true,
        "returnIdpCredential": true,
    });
    session_from(post(&url, &body)?)
}

// ------------------------------------------------------- browser + loopback

/// PKCE (RFC 7636): a random verifier and its S256 challenge.
pub fn pkce_pair() -> (String, String) {
    use rand::RngCore;
    let mut raw = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut raw);
    let verifier = base64url(&raw);
    let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

fn random_state() -> String {
    use rand::RngCore;
    let mut raw = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut raw);
    base64url(&raw)
}

/// Unpadded base64url.
pub fn base64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        let chars = chunk.len() + 1;
        for i in 0..chars {
            out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn form_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                match u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `key`'s value in a query string (`a=1&b=2`).
pub fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        (form_decode(k) == key).then(|| form_decode(v))
    })
}

/// The provider's consent page address.
pub fn authorize_url(
    authorize: &str,
    provider: Provider,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    let mut url = format!(
        "{authorize}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256",
        form_encode(client_id),
        form_encode(redirect_uri),
        form_encode(provider.scope()),
        form_encode(state),
        form_encode(challenge),
    );
    if provider == Provider::Google {
        url.push_str("&prompt=select_account");
    }
    url
}

/// What the browser brought back to the loopback address.
#[derive(Debug, PartialEq, Eq)]
pub enum Redirect {
    Code(String),
    Denied(String),
}

/// Read one browser request on the loopback listener, answer it with a short
/// page, and return its query. Requests for anything else (a favicon) are
/// answered 404 and waited past.
fn read_redirect(listener: &TcpListener, cancel: &AtomicBool, deadline: Instant) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("Sign-in cancelled.".into());
        }
        if Instant::now() >= deadline {
            return Err("Sign-in timed out. Try again.".into());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(query) = answer_browser(stream)? {
                    return Ok(query);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

const DONE_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Khaynjo</title>\
<body style=\"font-family:system-ui,sans-serif;padding:3rem;text-align:center;color:#260B08\">\
<h1>Khaynjo</h1><p>Signed in. You can close this tab and go back to Khaynjo.</p>";

fn answer_browser(mut stream: TcpStream) -> Result<Option<String>, String> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 8192];
    let mut got = Vec::new();
    while !got.windows(4).any(|w| w == b"\r\n\r\n") && got.len() < buf.len() {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(_) => break,
        }
    }
    let head = String::from_utf8_lossy(&got);
    let target = head
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("GET "))
        .and_then(|l| l.split(' ').next())
        .unwrap_or("");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != "/" || query.is_empty() {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return Ok(None);
    }
    let _ = stream.write_all(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{DONE_PAGE}",
            DONE_PAGE.len()
        )
        .as_bytes(),
    );
    Ok(Some(query.to_string()))
}

/// Check the state and take the code (or the provider's refusal) from the
/// redirect's query.
pub fn parse_redirect(query: &str, expected_state: &str) -> Result<Redirect, String> {
    if query_param(query, "state").as_deref() != Some(expected_state) {
        return Err("Sign-in answer did not match. Try again.".into());
    }
    if let Some(err) = query_param(query, "error") {
        let detail = query_param(query, "error_description").unwrap_or(err);
        return Ok(Redirect::Denied(detail));
    }
    query_param(query, "code")
        .filter(|c| !c.is_empty())
        .map(Redirect::Code)
        .ok_or_else(|| "Sign-in did not finish. Try again.".into())
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: Option<String>,
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

/// Swap the authorization code for the provider's tokens.
pub fn exchange_code(
    token_url: &str,
    client_id: &str,
    client_secret: Option<&str>,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<ProviderTokens, String> {
    let mut form = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
        form_encode(code),
        form_encode(redirect_uri),
        form_encode(client_id),
        form_encode(verifier),
    );
    if let Some(secret) = client_secret {
        form.push_str(&format!("&client_secret={}", form_encode(secret)));
    }
    let resp = ureq::post(token_url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .send_string(&form);
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(e.to_string()),
    };
    let t: TokenResponse = resp.into_json().map_err(|e| format!("Provider response: {e}"))?;
    if let Some(e) = t.error {
        return Err(format!("The provider refused: {}", t.error_description.unwrap_or(e)));
    }
    let tokens = ProviderTokens { id_token: t.id_token, access_token: t.access_token };
    if tokens.id_token.is_none() && tokens.access_token.is_none() {
        return Err(friendly_sign_in_message("INVALID_IDP_RESPONSE"));
    }
    Ok(tokens)
}

/// Sign in with `provider`: consent in the system browser, answer on a
/// loopback address, token to Firebase. `open` opens a URL in the browser.
/// Blocks (run it off the UI thread); `cancel` stops the wait.
pub fn sign_in_with_provider(
    provider: Provider,
    open: impl Fn(&str) -> Result<(), String>,
    cancel: &AtomicBool,
) -> Result<(AuthSession, bool), String> {
    let (client_id, secret) = provider
        .client()
        .ok_or_else(|| format!("{} sign-in is not set up in this build.", provider.name()))?;
    let (authorize, token) = endpoints::idp_endpoints(provider.provider_id())
        .ok_or_else(|| format!("{} sign-in is not available in this build.", provider.name()))?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/");
    let (verifier, challenge) = pkce_pair();
    let state = random_state();
    open(&authorize_url(authorize, provider, client_id, &redirect_uri, &state, &challenge))?;
    let deadline = Instant::now() + Duration::from_secs(300);
    let query = read_redirect(&listener, cancel, deadline)?;
    let code = match parse_redirect(&query, &state)? {
        Redirect::Code(c) => c,
        Redirect::Denied(why) => return Err(format!("{} sign-in was not allowed: {why}", provider.name())),
    };
    if cancel.load(Ordering::SeqCst) {
        return Err("Sign-in cancelled.".into());
    }
    let tokens = exchange_code(token, client_id, secret, &code, &redirect_uri, &verifier)?;
    sign_in_with_idp(provider, &tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_matches_rfc4648_vectors() {
        for (raw, want) in [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64url(raw.as_bytes()), want, "{raw:?}");
        }
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }

    /// RFC 7636 Appendix B.
    #[test]
    fn pkce_challenge_is_s256_of_the_verifier() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            base64url(&Sha256::digest(verifier.as_bytes())),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        let (v, c) = pkce_pair();
        assert!(v.len() >= 43 && v.len() <= 128);
        assert_eq!(c, base64url(&Sha256::digest(v.as_bytes())));
        assert_ne!(pkce_pair().0, v, "two verifiers alike");
    }

    #[test]
    fn redirect_is_taken_only_with_its_own_state() {
        assert_eq!(parse_redirect("code=abc%2F1&state=s1", "s1").unwrap(), Redirect::Code("abc/1".into()));
        assert!(parse_redirect("code=abc&state=other", "s1").is_err());
        assert!(parse_redirect("code=abc", "s1").is_err());
        assert_eq!(
            parse_redirect("error=access_denied&error_description=User+said+no&state=s1", "s1").unwrap(),
            Redirect::Denied("User said no".into())
        );
        assert!(parse_redirect("state=s1", "s1").is_err());
    }

    #[test]
    fn idp_post_body_carries_the_tokens_and_provider() {
        let both = ProviderTokens { id_token: Some("a.b".into()), access_token: Some("x y".into()) };
        assert_eq!(
            idp_post_body(Provider::Microsoft, &both).unwrap(),
            "id_token=a.b&access_token=x%20y&providerId=microsoft.com"
        );
        assert!(idp_post_body(Provider::Google, &ProviderTokens::default()).is_err());
    }

    #[test]
    fn phone_numbers_need_a_country_code() {
        assert_eq!(normalize_phone(" +91 98765-43210 ").unwrap(), "+919876543210");
        assert!(normalize_phone("9876543210").is_err());
        assert!(normalize_phone("+12").is_err());
    }

    #[test]
    fn a_development_build_offers_no_provider_without_an_identity_provider() {
        if endpoints::BUILD == endpoints::Build::Development {
            assert!(available_providers().is_empty());
            assert!(phone_available());
        }
    }

    /// The whole browser leg against a stand-in provider on this machine:
    /// the consent page "redirects" to the loopback address, the code is
    /// swapped for tokens with the PKCE verifier, nothing else is accepted.
    #[test]
    fn loopback_takes_the_code_and_the_token_exchange_sends_the_verifier() {
        // Stand-in token endpoint: answers with the verifier it was sent.
        let token_srv = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let token_url = format!("http://127.0.0.1:{}/token", token_srv.local_addr().unwrap().port());
        let server = std::thread::spawn(move || {
            let (mut s, _) = token_srv.accept().unwrap();
            let mut buf = vec![0u8; 8192];
            let mut got = Vec::new();
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let len: usize = head
                        .lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length: ").map(|v| v.trim().parse().unwrap()))
                        .unwrap_or(0);
                    if body.len() >= len {
                        let verifier = query_param(body, "code_verifier").unwrap();
                        let code = query_param(body, "code").unwrap();
                        let json = format!("{{\"access_token\":\"tok-{code}-{verifier}\"}}");
                        let _ = s.write_all(
                            format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{json}", json.len())
                                .as_bytes(),
                        );
                        return;
                    }
                }
            }
        });

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let redirect_uri = format!("http://127.0.0.1:{port}/");
        let (verifier, challenge) = pkce_pair();
        let state = random_state();
        let url = authorize_url("https://idp.example/auth", Provider::GitHub, "cid", &redirect_uri, &state, &challenge);
        assert!(url.contains(&format!("code_challenge={challenge}")) && url.contains("code_challenge_method=S256"));
        // The "browser": a favicon request first, then the redirect.
        let st = state.clone();
        let browser = std::thread::spawn(move || {
            let mut fav = TcpStream::connect(("127.0.0.1", port)).unwrap();
            fav.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
            let mut r = String::new();
            let _ = fav.read_to_string(&mut r);
            assert!(r.starts_with("HTTP/1.1 404"));
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(format!("GET /?code=C0DE&state={st} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
            let mut page = String::new();
            let _ = s.read_to_string(&mut page);
            page
        });
        let cancel = AtomicBool::new(false);
        let query = read_redirect(&listener, &cancel, Instant::now() + Duration::from_secs(10)).unwrap();
        assert!(browser.join().unwrap().contains("close this tab"));
        let Redirect::Code(code) = parse_redirect(&query, &state).unwrap() else { panic!("denied") };
        let tokens = exchange_code(&token_url, "cid", None, &code, &redirect_uri, &verifier).unwrap();
        server.join().unwrap();
        assert_eq!(tokens.access_token.unwrap(), format!("tok-C0DE-{verifier}"));
    }

    #[test]
    fn a_cancelled_wait_ends_at_once() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let cancel = AtomicBool::new(true);
        let err = read_redirect(&listener, &cancel, Instant::now() + Duration::from_secs(60)).unwrap_err();
        assert!(err.contains("cancelled"));
    }
}

/// Against a running Auth Emulator (`scripts/dev-stack.sh khaynjo up`, or
/// `firebase emulators:start --only auth`): only when
/// `KHAYNJO_LIVE_AUTH_EMULATOR=1` and in a development build.
#[cfg(all(test, kumkaj_dev))]
mod live_emulator_tests {
    use super::*;

    fn live() -> bool {
        std::env::var("KHAYNJO_LIVE_AUTH_EMULATOR").ok().as_deref() == Some("1")
    }

    fn emulator_code(phone: &str) -> String {
        // The emulator's origin: scheme://host:port of the identity base.
        let base = endpoints::identity_base().split('/').take(3).collect::<Vec<_>>().join("/");
        let url = format!(
            "{base}/emulator/v1/projects/{}/verificationCodes",
            crate::cloud_auth::FIREBASE_PROJECT_ID
        );
        let v: serde_json::Value = ureq::get(&url).call().unwrap().into_json().unwrap();
        v["verificationCodes"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|c| c["phoneNumber"] == phone)
            .and_then(|c| c["code"].as_str())
            .unwrap()
            .to_string()
    }

    #[test]
    fn phone_sign_in_round_trip() {
        if !live() {
            return;
        }
        let phone = format!("+9198{:08}", rand::random::<u32>() % 100_000_000);
        let session_info = send_phone_code(&phone).unwrap();
        assert!(sign_in_with_phone_code(&session_info, "000000").is_err(), "a wrong code signed in");
        let session_info = send_phone_code(&phone).unwrap();
        let (session, created) = sign_in_with_phone_code(&session_info, &emulator_code(&phone)).unwrap();
        assert!(created && !session.local_id.is_empty() && !session.refresh_token.is_empty());
        assert_eq!(session.display_name.as_deref(), Some(phone.as_str()));
        // The renewed token works like an email session's.
        let fresh = crate::cloud_auth::refresh_id_token(&session.refresh_token).unwrap();
        assert_eq!(fresh.local_id, session.local_id);
    }

    /// What the Lock / Settings buttons run off the UI thread: phone or
    /// provider sign-in, then the cloud account (`/v1/me`) — the bootstrap
    /// `finish_cloud_continue` takes, as for email. Needs the dev stack's
    /// cloud API too.
    #[test]
    fn phone_and_provider_sign_ins_reach_the_cloud_account() {
        if !live() {
            return;
        }
        let phone = format!("+9197{:08}", rand::random::<u32>() % 100_000_000);
        let info = send_phone_code(&phone).unwrap();
        let (session, created) = sign_in_with_phone_code(&info, &emulator_code(&phone)).unwrap();
        let uid = session.local_id.clone();
        let boot = crate::cloud_api::ensure_with_session(session, created).unwrap();
        assert_eq!(boot.session.local_id, uid);
        assert!(!boot.me.account_id.is_empty() && !boot.me.username.is_empty());

        let email = format!("m{}@example.com", rand::random::<u32>());
        let claims = serde_json::json!({ "sub": format!("ms-{email}"), "email": email });
        let tokens = ProviderTokens { id_token: Some(claims.to_string()), access_token: None };
        let (session, created) = sign_in_with_idp(Provider::Microsoft, &tokens).unwrap();
        let boot = crate::cloud_api::ensure_with_session(session, created).unwrap();
        assert_eq!(boot.me.email.as_deref(), Some(email.as_str()));
    }

    /// The emulator takes an unsigned id token as a provider's: proves the
    /// Firebase leg of a federated sign-in (the browser leg is tested above).
    #[test]
    fn provider_token_signs_in_with_firebase() {
        if !live() {
            return;
        }
        let email = format!("g{}@example.com", rand::random::<u32>());
        let claims = serde_json::json!({ "sub": format!("sub-{email}"), "email": email, "email_verified": true });
        let tokens = ProviderTokens { id_token: Some(claims.to_string()), access_token: None };
        let (session, created) = sign_in_with_idp(Provider::Google, &tokens).unwrap();
        assert!(created);
        assert_eq!(session.email.as_deref(), Some(email.as_str()));
        let (again, created_again) = sign_in_with_idp(Provider::Google, &tokens).unwrap();
        assert!(!created_again && again.local_id == session.local_id);
    }

    /// A sign-in that ended for real: the account disabled, then deleted, at
    /// the Auth Emulator. The renewal is refused with Google's own codes,
    /// and the till reads each as "sign in again" (`SIGN_IN_ENDED`), not as
    /// a network error to wait out.
    #[test]
    fn a_disabled_or_deleted_account_reads_as_sign_in_ended() {
        if !live() {
            return;
        }
        let email = format!("ended{}@example.com", rand::random::<u32>());
        let (session, _) = crate::cloud_auth::continue_email(&email, "a-long-pass-1", None).unwrap();
        let fresh = crate::cloud_auth::refresh_id_token(&session.refresh_token).unwrap();
        assert_eq!(fresh.local_id, session.local_id);
        let admin = |action: &str, body: serde_json::Value| {
            let url = format!(
                "{}/projects/{}/accounts:{action}",
                endpoints::identity_base(),
                crate::cloud_auth::FIREBASE_PROJECT_ID
            );
            ureq::post(&url).set("Authorization", "Bearer owner").send_json(body).unwrap();
        };
        admin("update", serde_json::json!({ "localId": session.local_id, "disableUser": true }));
        let disabled = crate::cloud_auth::refresh_id_token(&session.refresh_token).unwrap_err();
        assert_eq!(disabled, crate::cloud_auth::SIGN_IN_ENDED, "disabled");
        admin("delete", serde_json::json!({ "localId": session.local_id }));
        let deleted = crate::cloud_auth::refresh_id_token(&session.refresh_token).unwrap_err();
        assert_eq!(deleted, crate::cloud_auth::SIGN_IN_ENDED, "deleted");
    }
}
