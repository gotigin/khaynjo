//! Firebase Auth for the Khaynjo app via Identity Toolkit REST.
//!
//! Same project as the site's /account page (`sites/khaynjo/client/firebase-init.js`).
//! Email register / sign-in / forgot / refresh. Phone and Google / Microsoft /
//! GitHub are `crate::cloud_auth_inapp` (in the app, never via the website).
//! Where it all goes — production,
//! or the local Auth Emulator in a development build — is `crate::endpoints`.

use crate::endpoints;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Public web API key (Firebase Console → Project settings). Not a secret.
/// The Auth Emulator a development build talks to accepts any key.
pub const FIREBASE_API_KEY: &str = "AIzaSyDJXNj8zvcSWN5Me7q0OmDjMi1sCYpaIrE";
pub const FIREBASE_PROJECT_ID: &str = "khaynjo-2b2a2";
pub const FIREBASE_AUTH_DOMAIN: &str = "khaynjo.com";

const SECRET_FILE: &str = "cloud_auth.secret";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthSession {
    pub local_id: String,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub id_token: String,
    pub refresh_token: String,
    /// Unix seconds when `id_token` is expected to expire.
    pub expires_at: u64,
    /// The Auth this session came from (`endpoints::session_origin`:
    /// `<env>|<identity base>`), written whenever it is saved. A saved session
    /// from another origin counts as signed out — never sent, refreshed or
    /// synced. Empty in files from before 2026-12-10, when every build talked
    /// to production: those count as production's.
    #[serde(default)]
    pub origin: String,
}

#[derive(Deserialize)]
struct SignInResponse {
    #[serde(rename = "idToken")]
    id_token: String,
    #[serde(rename = "refreshToken")]
    refresh_token: String,
    #[serde(rename = "expiresIn")]
    expires_in: String,
    #[serde(rename = "localId")]
    local_id: String,
    email: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct RefreshResponse {
    #[serde(rename = "id_token")]
    id_token: String,
    #[serde(rename = "refresh_token")]
    refresh_token: String,
    #[serde(rename = "expires_in")]
    expires_in: String,
    #[serde(rename = "user_id")]
    user_id: String,
}

#[derive(Deserialize)]
struct FirebaseErrorBody {
    error: Option<FirebaseErrorDetail>,
}

#[derive(Deserialize)]
struct FirebaseErrorDetail {
    message: Option<String>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn expires_at_from_in(expires_in: &str) -> u64 {
    let secs: u64 = expires_in.parse().unwrap_or(3600);
    now_unix().saturating_add(secs.saturating_sub(60))
}

fn session_from_sign_in(r: SignInResponse) -> AuthSession {
    AuthSession {
        local_id: r.local_id,
        email: r.email,
        display_name: r.display_name.filter(|s| !s.is_empty()),
        id_token: r.id_token,
        refresh_token: r.refresh_token,
        expires_at: expires_at_from_in(&r.expires_in),
        origin: endpoints::session_origin(),
    }
}

/// Firebase would not renew the saved sign-in: the password was changed or
/// reset, the account was removed, or its sign-ins were revoked. Only
/// signing in again helps (`msg_cloud_sign_in_ended`).
pub const SIGN_IN_ENDED: &str =
    "Your Khaynjo Cloud sign-in has ended, so this shop is not backing up. Sign in again in Settings → Khaynjo account.";

/// The token service's refusals that mean the saved sign-in is over.
const REFRESH_REFUSALS: &[&str] = &[
    "TOKEN_EXPIRED",
    "INVALID_REFRESH_TOKEN",
    "USER_NOT_FOUND",
    "USER_DISABLED",
    "MISSING_REFRESH_TOKEN",
];

/// What a refused renewal (`refresh_id_token`) says: [`SIGN_IN_ENDED`] when
/// only a new sign-in helps — it used to be the raw code (`TOKEN_EXPIRED`)
/// on a line nobody looked at, while backups stopped.
fn refresh_refusal_message(body: &str) -> String {
    let code = serde_json::from_str::<FirebaseErrorBody>(body)
        .ok()
        .and_then(|parsed| parsed.error.and_then(|e| e.message))
        .unwrap_or_default();
    // Codes may carry a detail after " : " (`TOKEN_EXPIRED : …`).
    let code = code.split(" : ").next().unwrap_or_default().trim();
    if REFRESH_REFUSALS.contains(&code) {
        SIGN_IN_ENDED.into()
    } else {
        parse_error_message(body)
    }
}

/// Did a renewal fail because the sign-in is over (not the network)?
pub fn sign_in_ended(err: &str) -> bool {
    err == SIGN_IN_ENDED
}

fn parse_error_message(body: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<FirebaseErrorBody>(body)
        && let Some(msg) = parsed.error.and_then(|e| e.message) {
            return friendly_firebase_message(&msg);
        }
    if body.trim().is_empty() {
        "Something went wrong.".into()
    } else {
        body.chars().take(200).collect()
    }
}

/// Map Identity Toolkit `error.message` codes to shop-facing copy.
pub fn friendly_firebase_message(code: &str) -> String {
    let upper = code.trim();
    if upper.starts_with("WEAK_PASSWORD") {
        return "Use a password with at least 6 characters.".into();
    }
    match upper {
        "EMAIL_EXISTS" | "EMAIL_ALREADY_IN_USE" => {
            "That email is already used by another account.".into()
        }
        "EMAIL_NOT_FOUND" => {
            "No account with that email. Continue to create one, or use another method.".into()
        }
        "INVALID_PASSWORD" | "INVALID_LOGIN_CREDENTIALS" | "INVALID_EMAIL" => {
            "Email or password is wrong.".into()
        }
        "TOO_MANY_ATTEMPTS_TRY_LATER" => "Too many attempts. Try again later.".into(),
        "USER_DISABLED" => "This account is disabled.".into(),
        "OPERATION_NOT_ALLOWED" => "That sign-in method is not enabled yet.".into(),
        other => other.to_string(),
    }
}

fn post_json<T: for<'de> Deserialize<'de>>(url: &str, body: &serde_json::Value) -> Result<T, String> {
    let resp = ureq::post(url)
        .set("Content-Type", "application/json")
        .send_json(body.clone())
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let text = r.into_string().unwrap_or_default();
                if code == 400 || code == 401 || code == 403 {
                    parse_error_message(&text)
                } else {
                    format!("Auth HTTP {code}")
                }
            }
            ureq::Error::Transport(t) => crate::cloud_api::unreachable("sign-in", &t),
        })?;
    resp.into_json::<T>()
        .map_err(|e| format!("Auth response: {e}"))
}

/// Register with email/password. Caller should fall back to sign-in on EMAIL_EXISTS.
pub fn sign_up_email(email: &str, password: &str) -> Result<AuthSession, String> {
    let email = email.trim();
    if email.is_empty() {
        return Err("Enter an email address.".into());
    }
    if password.len() < 6 {
        return Err("Use a password with at least 6 characters.".into());
    }
    let url = format!("{}/accounts:signUp?key={FIREBASE_API_KEY}", endpoints::identity_base());
    let body = serde_json::json!({
        "email": email,
        "password": password,
        "returnSecureToken": true,
    });
    let r: SignInResponse = post_json(&url, &body)?;
    Ok(session_from_sign_in(r))
}

pub fn sign_in_email(email: &str, password: &str) -> Result<AuthSession, String> {
    let email = email.trim();
    if email.is_empty() {
        return Err("Enter an email address.".into());
    }
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    let url = format!(
        "{}/accounts:signInWithPassword?key={FIREBASE_API_KEY}",
        endpoints::identity_base()
    );
    let body = serde_json::json!({
        "email": email,
        "password": password,
        "returnSecureToken": true,
    });
    let r: SignInResponse = post_json(&url, &body)?;
    Ok(session_from_sign_in(r))
}

/// Site-style Continue: create, or sign in if the email already exists.
pub fn continue_email(
    email: &str,
    password: &str,
    display_name: Option<&str>,
) -> Result<(AuthSession, bool), String> {
    match sign_up_email(email, password) {
        Ok(mut session) => {
            let created = true;
            if let Some(name) = display_name.map(str::trim).filter(|s| !s.is_empty()) {
                if let Ok(updated) = update_display_name(&session.id_token, name) {
                    session = updated;
                } else {
                    session.display_name = Some(name.to_string());
                }
            }
            let _ = send_email_verification(&session.id_token);
            Ok((session, created))
        }
        Err(e) => {
            let lower = e.to_lowercase();
            if lower.contains("already") || lower.contains("email_exists") {
                let session = sign_in_email(email, password)?;
                Ok((session, false))
            } else {
                Err(e)
            }
        }
    }
}

pub fn update_display_name(id_token: &str, display_name: &str) -> Result<AuthSession, String> {
    let url = format!("{}/accounts:update?key={FIREBASE_API_KEY}", endpoints::identity_base());
    let body = serde_json::json!({
        "idToken": id_token,
        "displayName": display_name,
        "returnSecureToken": true,
    });
    let r: SignInResponse = post_json(&url, &body)?;
    Ok(session_from_sign_in(r))
}

pub fn send_email_verification(id_token: &str) -> Result<(), String> {
    let url = format!("{}/accounts:sendOobCode?key={FIREBASE_API_KEY}", endpoints::identity_base());
    let body = serde_json::json!({
        "requestType": "VERIFY_EMAIL",
        "idToken": id_token,
    });
    let _: serde_json::Value = post_json(&url, &body)?;
    Ok(())
}

/// Soft success when the email is unknown (no account enumeration).
pub fn send_password_reset(email: &str) -> Result<(), String> {
    let email = email.trim();
    if email.is_empty() {
        return Err("Enter an email address.".into());
    }
    let url = format!("{}/accounts:sendOobCode?key={FIREBASE_API_KEY}", endpoints::identity_base());
    let body = serde_json::json!({
        "requestType": "PASSWORD_RESET",
        "email": email,
    });
    match post_json::<serde_json::Value>(&url, &body) {
        Ok(_) => Ok(()),
        Err(e) => {
            let lower = e.to_lowercase();
            if lower.contains("email_not_found") || lower.contains("no account") {
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

pub fn refresh_id_token(refresh_token: &str) -> Result<AuthSession, String> {
    let url = format!("{}/token?key={FIREBASE_API_KEY}", endpoints::secure_token_base());
    let form = format!(
        "grant_type=refresh_token&refresh_token={}",
        urlencoding_minimal(refresh_token)
    );
    let resp = ureq::post(&url)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_string(&form)
        .map_err(|e| match e {
            ureq::Error::Status(_, r) => {
                refresh_refusal_message(&r.into_string().unwrap_or_default())
            }
            ureq::Error::Transport(t) => crate::cloud_api::unreachable("token refresh", &t),
        })?;
    let r: RefreshResponse = resp
        .into_json()
        .map_err(|e| format!("Refresh response: {e}"))?;
    Ok(AuthSession {
        local_id: r.user_id,
        email: None,
        display_name: None,
        id_token: r.id_token,
        refresh_token: r.refresh_token,
        expires_at: expires_at_from_in(&r.expires_in),
        origin: endpoints::session_origin(),
    })
}

fn urlencoding_minimal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Return a session with a fresh id token if within ~60s of expiry.
pub fn ensure_fresh_id_token(session: &AuthSession) -> Result<AuthSession, String> {
    if session.expires_at > now_unix() + 30 && !session.id_token.is_empty() {
        return Ok(session.clone());
    }
    let mut refreshed = refresh_id_token(&session.refresh_token)?;
    if refreshed.email.is_none() {
        refreshed.email = session.email.clone();
    }
    if refreshed.display_name.is_none() {
        refreshed.display_name = session.display_name.clone();
    }
    Ok(refreshed)
}

pub fn secret_path(db_path: &Path) -> PathBuf {
    db_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(SECRET_FILE)
}

/// The session saved beside the books — `None` (signed out) when there is
/// none, or when it came from another Auth than this build's
/// ([`origin_accepts`]): a development build never sends, refreshes or syncs
/// a production session, nor a release build a local one.
pub fn load_session(db_path: &Path) -> Option<AuthSession> {
    let path = secret_path(db_path);
    let raw = fs::read_to_string(&path).ok()?;
    let session: AuthSession = serde_json::from_str(&raw).ok()?;
    origin_accepts(&session.origin, &endpoints::session_origin()).then_some(session)
}

/// May a session saved with `saved` (its origin) be used by a build whose
/// origin is `current`? Only the same one. A session saved before origins
/// were kept (empty) counts as production's: every build until 2026-12-10
/// talked to production, so a release build keeps its users signed in and a
/// development build leaves those sessions alone.
pub fn origin_accepts(saved: &str, current: &str) -> bool {
    match saved.trim() {
        "" => current.starts_with("production|"),
        saved => saved == current,
    }
}

/// One writer of a session file at a time in this process: a sync round's
/// "is the saved session still this account's? then save" must not be split
/// by a link to another account saved in between.
fn session_file_gate() -> std::sync::MutexGuard<'static, ()> {
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn save_session(db_path: &Path, session: &AuthSession) -> Result<(), String> {
    let _gate = session_file_gate();
    write_session(db_path, session)
}

fn write_session(db_path: &Path, session: &AuthSession) -> Result<(), String> {
    let path = secret_path(db_path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // Always this build's origin: the session was made against this build's Auth.
    let stamped = AuthSession {
        origin: endpoints::session_origin(),
        ..session.clone()
    };
    let raw = serde_json::to_string_pretty(&stamped).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("secret.tmp");
    fs::write(&tmp, raw).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn clear_session(db_path: &Path) {
    let _gate = session_file_gate();
    let _ = fs::remove_file(secret_path(db_path));
}

/// A sync round renewed the id token of `started`, the session it read
/// when it began: keep `renewed` — only while the books are there and the
/// saved session is still `started`'s account. The round renews over the
/// network; meanwhile the shop may have been linked to another account,
/// signed out or removed, and the renewed token of the first account was
/// written back over it (review 2026-12-06, item 47). Returns whether it
/// was saved.
pub fn save_renewed_session(
    db_path: &Path,
    started: &AuthSession,
    renewed: &AuthSession,
) -> Result<bool, String> {
    let _gate = session_file_gate();
    let still_ours = db_path.is_file()
        && load_session(db_path).is_some_and(|saved| saved.local_id == started.local_id);
    if !still_ours {
        return Ok(false);
    }
    write_session(db_path, renewed)?;
    Ok(true)
}

/// Cloud plan shop (cart + checkout via /account).
pub fn open_shop_in_browser() -> Result<(), String> {
    open_url(endpoints::shop_url())
}

/// The shop page with this shop's id in the link (`?books=`), so the buyer
/// does not have to find and type it: a plan is bought for one shop.
pub fn shop_url_for_books(books_id: &str) -> String {
    let id: String = books_id
        .trim()
        .chars()
        .filter(|c| c.is_ascii_hexdigit() || *c == '-')
        .collect();
    if id.is_empty() {
        endpoints::shop_url().to_string()
    } else {
        format!("{}?books={id}", endpoints::shop_url())
    }
}

/// True where [`open_url`] can open the system browser. On Android this uses
/// `MakepadActivity.openUrl` (`ACTION_VIEW`) from the activity bridge.
pub const fn can_open_browser() -> bool {
    true
}

/// True where the app may link to the Cloud shop, where a cloud year is paid
/// for. Not on Android: Google Play's Payments policy lists cloud storage as
/// needing Play's own billing and bans links from the app to a page that
/// takes payment, so the Play build only says, in words, that the year is
/// bought or renewed on khaynjo.com (`cloud_shop_on_web`). The Microsoft
/// Store lets apps that are not games take payment their own way, so
/// Windows (and every other desktop) keeps the button.
pub const fn can_link_to_purchase() -> bool {
    !cfg!(target_os = "android")
}

/// What the Cloud shop button says when it copied `link` because this
/// device cannot open a browser.
/// khaynjo.com/account/delete for this build (Settings → Delete or restore
/// account): app files reach `endpoints` through this module.
pub fn account_delete_url() -> &'static str {
    endpoints::account_delete_url()
}

pub fn shop_link_copied_status(link: &str) -> String {
    format!("Link copied — paste it into your browser: {link}")
}

/// How Windows opens `url` in the default browser: the shell's URL handler,
/// with the address as one untouched argument. Never `cmd /C start`: cmd
/// reads every `&` as the end of a command, so a sign-in page address
/// (`…?client_id=…&redirect_uri=…&state=…`) reached the browser cut off at
/// its first `&` and the provider refused it (until 2026-12-22).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn windows_open_command(url: &str) -> (&'static str, [String; 2]) {
    ("rundll32.exe", ["url.dll,FileProtocolHandler".to_string(), url.to_string()])
}

pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let (program, args) = windows_open_command(url);
        std::process::Command::new(program)
            .args(args)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        // `MakepadActivity.openUrl` → ACTION_VIEW (applied by
        // `scripts/apply-android-activity-bridge.sh`).
        unsafe {
            makepad_widgets::makepad_platform::os::linux::android::android_jni::to_java_open_url(
                url.to_owned(),
            );
        }
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("Cannot open a browser on this device.".into())
}


/// While a sign-in page is open in the browser, keep this app from being
/// frozen: the page answers a listener inside the app (RFC 8252 loopback),
/// and Android 11+ freezes an app that is not on screen, so the browser
/// waited until the person switched back by hand (2026-12-26). Android runs an
/// ordinary job meanwhile (`MakepadActivity.holdForBrowser`); elsewhere
/// nothing is needed. Dropping the guard lets go a minute later: the work
/// that follows a sign-in (the account, the shop list) also runs while the
/// person may still be looking at the browser.
pub struct BrowserHold(u64);

static BROWSER_HOLD_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const BROWSER_HOLD_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

impl BrowserHold {
    pub fn start() -> Self {
        let generation = BROWSER_HOLD_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        hold_for_browser(true);
        BrowserHold(generation)
    }
}

impl Drop for BrowserHold {
    fn drop(&mut self) {
        if !cfg!(target_os = "android") {
            return;
        }
        let generation = self.0;
        let _ = std::thread::Builder::new()
            .name("khaynjo-browser-hold".into())
            .spawn(move || {
                std::thread::sleep(BROWSER_HOLD_AFTER);
                // A newer sign-in holds on its own.
                if BROWSER_HOLD_GEN.load(std::sync::atomic::Ordering::SeqCst) == generation {
                    hold_for_browser(false);
                }
            });
    }
}

fn hold_for_browser(on: bool) {
    #[cfg(target_os = "android")]
    unsafe {
        makepad_widgets::makepad_platform::os::linux::android::android_jni::to_java_hold_for_browser(on);
    }
    #[cfg(not(target_os = "android"))]
    let _ = on;
}

/// Who a Firebase ID token says it is: its user id and email, read from the
/// token's own payload. Not a check of the token (the cloud does that): only
/// which account a sync round spoke for, to note the shop's owner or a
/// refusal beside its books.
pub fn token_identity(id_token: &str) -> Option<(String, Option<String>)> {
    // A local test cloud's stand-in token (`DEV_AUTH_BYPASS`): `dev:uid:email`.
    if let Some(rest) = id_token.strip_prefix("dev:") {
        let mut parts = rest.splitn(2, ':');
        let uid = parts.next().map(str::trim).filter(|u| !u.is_empty())?.to_string();
        let email = parts.next().map(str::trim).filter(|e| !e.is_empty()).map(String::from);
        return Some((uid, email));
    }
    let payload = id_token.split('.').nth(1)?;
    let bytes = base64url_decode(payload)?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let uid = claims
        .get("user_id")
        .or_else(|| claims.get("sub"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|u| !u.is_empty())?
        .to_string();
    let email = claims.get("email").and_then(|v| v.as_str()).map(String::from);
    Some((uid, email))
}

fn base64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// A sign-in by an account that is not this shop's own
/// (`LockSignIn::OtherAccountsShop`): the pack key of what the till says.
/// `{owner}` is the shop's account (its email, or `cloud_another_account`),
/// `{user}` the account that signed in; `{back}`, `{create}` and `{restore}`
/// are the buttons' own labels in the same language.
pub const KEY_OTHER_ACCOUNTS_SHOP: &str = "cloud_other_accounts_shop";

/// `LockSignIn::RestoreDeletedFirst`: the pack key of what the till says.
/// `{user}` is the account that signed in, `{button}` the label of the
/// Settings button that opens the website's page.
pub const KEY_RESTORE_DELETED_FIRST: &str = "cloud_restore_deleted_first";

/// What a cloud sign-in on the lock screen may do for the open shop.
///
/// Signing in proves to the cloud who the person is. It does not prove the
/// shop is theirs: anyone can register an account in a moment. Until
/// 2026-12-06 every successful sign-in opened the shop as Owner and became
/// its linked account — a way past the Owner PIN for whoever stood at a
/// locked till.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockSignIn {
    /// The account this shop is already linked to: opens the shop as Owner
    /// (the way back in when the PIN is forgotten).
    OpenAsOwner,
    /// The Owner is unlocked on this device already: link the shop to the
    /// account now.
    LinkNow,
    /// Any other account — the shop is not linked yet, or is linked to
    /// another account: nothing is saved, nothing is uploaded and the shop
    /// stays locked until the Owner's PIN is entered. The PIN then links the
    /// shop to this account.
    WaitForOwnerPin,
    /// A Client till: the account is checked and nothing else happens here
    /// (a shop is linked on the shop device; a till's own cache of the books
    /// is not a shop).
    AccountOnly,
    /// The shop belongs to another account: it is linked to one, or its
    /// cloud copy is known to be another's. Nothing is saved, linked or
    /// opened, not even with the Owner's PIN, and the person is told whose
    /// shop it is and how to reach the signed-in account's own shop.
    /// (2026-12-22: a second account signed in at the lock screen and the
    /// Owner's PIN relinked the first account's shop to it.)
    OtherAccountsShop,
    /// The shop was on an account this person deleted, and the cloud keeps
    /// it for their verified email (`ShopOwnership::kept_for_you`). Nothing
    /// is saved, linked or opened: they restore the deleted account on the
    /// website first, then sign in here again.
    RestoreDeletedFirst,
}

/// What is known about who owns the open shop, besides its link
/// (`cloud_firebase_uid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ShopOwnership {
    /// The cloud lists this shop under the signed-in account
    /// (`GET /v1/sync/books`): it is theirs, whatever the link says.
    pub account_owns: bool,
    /// The shop's cloud copy is known to be another account's: it was
    /// registered by another account (`cloud_owner_uid`), or the cloud
    /// refused this account for it (409 `books_other_account`).
    pub other_owner: bool,
    /// The cloud says no account holds this shop id any more
    /// (`GET …/claim` answered `free`: its account was deleted and nothing
    /// is kept): what the books remember of an owner is over.
    pub free: bool,
    /// A deleted account of this person's verified email keeps the shop
    /// (`claim` answered `kept_for_you`).
    pub kept_for_you: bool,
}

/// Decide [`LockSignIn`]. `linked_uid`: the Firebase user id kept in the
/// shop's books when it was linked (`cloud_firebase_uid`), empty when it
/// never was or was signed out. `owner_unlocked`: an Owner session is active
/// on this device. `owns`: what the cloud and the books say about the
/// shop's owner ([`ShopOwnership`]).
///
/// One shop, one account: an account opens or links only a shop that is
/// its own or nobody's. A shop is never moved to another account here — the
/// cloud keeps the shop (and its paid year) under the account that first
/// registered it, and refuses every other account.
pub fn lock_sign_in(
    is_client: bool,
    linked_uid: &str,
    signed_in_uid: &str,
    owner_unlocked: bool,
    owns: ShopOwnership,
) -> LockSignIn {
    let (linked, uid) = (linked_uid.trim(), signed_in_uid.trim());
    if is_client {
        return LockSignIn::AccountOnly;
    }
    if uid.is_empty() {
        return LockSignIn::WaitForOwnerPin;
    }
    // The cloud says the shop is this account's: open it, or put the link
    // back (a shop wrongly relinked to another account by an older build).
    if owns.account_owns {
        return if linked == uid {
            LockSignIn::OpenAsOwner
        } else {
            link_or_wait(owner_unlocked)
        };
    }
    if owns.kept_for_you {
        return LockSignIn::RestoreDeletedFirst;
    }
    // Its account was deleted and nothing is kept: the shop is nobody's, as
    // if it had never been linked.
    if owns.free {
        return link_or_wait(owner_unlocked);
    }
    if owns.other_owner || (!linked.is_empty() && linked != uid) {
        return LockSignIn::OtherAccountsShop;
    }
    if linked == uid {
        LockSignIn::OpenAsOwner
    } else {
        link_or_wait(owner_unlocked)
    }
}

/// Link at once when the Owner is unlocked here, else hold for their PIN.
fn link_or_wait(owner_unlocked: bool) -> LockSignIn {
    if owner_unlocked {
        LockSignIn::LinkNow
    } else {
        LockSignIn::WaitForOwnerPin
    }
}

/// May Settings → Khaynjo account offer **Sign out** here? Only to the
/// Owner, on the shop device, for a shop that has something to sign out of:
/// a session kept beside its books (`signed_in`) or a link to an account
/// (`linked`). The same rule as linking ([`lock_sign_in`]: only the Owner
/// links a shop), the other way round. A Client till keeps no shop's
/// session: its books are a cache, and the shop device signs out.
pub fn may_sign_out(is_client: bool, owner_unlocked: bool, signed_in: bool, linked: bool) -> bool {
    !is_client && owner_unlocked && (signed_in || linked)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// A provider's sign-in address reaches the Windows browser whole.
    #[test]
    fn windows_opens_the_whole_sign_in_address() {
        let url = "https://accounts.google.com/o/oauth2/v2/auth?client_id=a&redirect_uri=http%3A%2F%2F127.0.0.1%3A5%2F&state=s";
        let (program, args) = windows_open_command(url);
        assert_eq!(program, "rundll32.exe");
        assert_eq!(args[1], url);
        assert!(!program.contains("cmd") && args.iter().all(|a| a != "/C"));
    }

    #[test]
    fn friendly_maps_common_codes() {
        assert!(friendly_firebase_message("EMAIL_EXISTS").contains("already"));
        assert!(friendly_firebase_message("INVALID_PASSWORD").contains("wrong"));
        assert!(friendly_firebase_message("WEAK_PASSWORD").contains("6"));
    }

    /// A renewal the token service refuses for good (a password reset, the
    /// account removed or disabled) asks for a new sign-in; anything else
    /// keeps its own words. The answers are Firebase's own shape.
    #[test]
    fn a_refused_renewal_asks_for_a_new_sign_in() {
        let body = |code: &str| format!(r#"{{"error":{{"code":400,"message":"{code}","status":"INVALID_ARGUMENT"}}}}"#);
        for code in ["TOKEN_EXPIRED", "INVALID_REFRESH_TOKEN", "USER_NOT_FOUND", "USER_DISABLED", "MISSING_REFRESH_TOKEN"] {
            let said = refresh_refusal_message(&body(code));
            assert_eq!(said, SIGN_IN_ENDED, "{code}");
            assert!(sign_in_ended(&said));
        }
        assert_eq!(refresh_refusal_message(&body("TOKEN_EXPIRED : Firebase ID token expired")), SIGN_IN_ENDED);
        let busy = refresh_refusal_message(&body("TOO_MANY_ATTEMPTS_TRY_LATER"));
        assert_eq!(busy, "Too many attempts. Try again later.");
        assert!(!sign_in_ended(&busy));
        assert!(!sign_in_ended(&refresh_refusal_message("")));
        assert!(!sign_in_ended(&refresh_refusal_message("<html>502 Bad Gateway</html>")));
    }

    /// Signing in with no internet reads as plain words, not as the request
    /// URL with the key in it (what a refused connection used to show).
    #[test]
    fn sign_in_with_no_answer_reads_as_plain_words() {
        let port = {
            let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            gone.local_addr().unwrap().port()
        };
        let url = format!("http://127.0.0.1:{port}/v1/accounts:signInWithPassword?key=AIzaTEST");
        let err = post_json::<serde_json::Value>(&url, &serde_json::json!({})).unwrap_err();
        assert_eq!(err, crate::cloud_api::CLOUD_UNREACHABLE);
        assert!(!err.contains("127.0.0.1") && !err.contains("key="), "{err}");
    }

    #[test]
    fn session_roundtrip_file() {
        let dir = crate::test_dirs::run_root().join("cloud_auth_secret");
        let _ = std::fs::create_dir_all(&dir);
        let db = dir.join("books.sqlite");
        let session = AuthSession {
            local_id: "uid1".into(),
            email: Some("a@b.c".into()),
            display_name: Some("A".into()),
            id_token: "id".into(),
            refresh_token: "ref".into(),
            expires_at: 99,
            origin: String::new(),
        };
        save_session(&db, &session).unwrap();
        let loaded = load_session(&db).unwrap();
        assert_eq!(loaded.local_id, "uid1");
        clear_session(&db);
        assert!(load_session(&db).is_none());
    }

    fn session(uid: &str, token: &str) -> AuthSession {
        AuthSession {
            local_id: uid.into(),
            email: None,
            display_name: None,
            id_token: token.into(),
            refresh_token: format!("refresh-{token}"),
            expires_at: 99,
            origin: String::new(),
        }
    }

    /// A sync round renews the token of the account it began with, over the
    /// network. Meanwhile the Owner may link the shop to another account
    /// (review 2026-12-06, item 47): the renewed token of the first account
    /// must not then be written over the second's session. Nor may it bring
    /// back a session that was signed out, or a shop's folder that went.
    #[test]
    fn a_renewed_token_is_kept_only_while_its_account_is_still_the_saved_one() {
        let dir = crate::test_dirs::run_root()
            .join(format!("cloud_auth_renewed_{}", crate::domain::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("books.sqlite3");
        std::fs::write(&db, b"").unwrap();
        let (first, renewed) = (session("first-uid", "t1"), session("first-uid", "t2"));

        save_session(&db, &first).unwrap();
        save_session(&db, &session("second-uid", "s1")).unwrap();
        assert!(!save_renewed_session(&db, &first, &renewed).unwrap());
        assert_eq!(load_session(&db).unwrap().local_id, "second-uid", "the other account's session was overwritten");

        save_session(&db, &first).unwrap();
        assert!(save_renewed_session(&db, &first, &renewed).unwrap());
        assert_eq!(load_session(&db).unwrap().id_token, "t2", "the renewed token was not kept");

        clear_session(&db);
        assert!(!save_renewed_session(&db, &first, &renewed).unwrap());
        assert!(load_session(&db).is_none(), "a signed-out session came back");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!save_renewed_session(&db, &first, &renewed).unwrap());
        assert!(!dir.exists(), "a removed shop's folder came back");
    }
}
#[cfg(test)]
mod lock_sign_in_tests {
    use super::*;

    const NOTHING_KNOWN: ShopOwnership = ShopOwnership { account_owns: false, other_owner: false, free: false, kept_for_you: false };
    const THEIRS_IN_CLOUD: ShopOwnership = ShopOwnership { account_owns: true, other_owner: false, free: false, kept_for_you: false };
    const ANOTHERS_IN_CLOUD: ShopOwnership = ShopOwnership { account_owns: false, other_owner: true, free: false, kept_for_you: false };
    /// The books remember another owner, whose account was deleted.
    const DELETED_OWNER_NOTHING_KEPT: ShopOwnership = ShopOwnership { account_owns: false, other_owner: true, free: true, kept_for_you: false };
    const DELETED_OWNER_KEPT_FOR_YOU: ShopOwnership = ShopOwnership { account_owns: false, other_owner: true, free: false, kept_for_you: true };

    /// A shop whose account was deleted (owner decisions 2026-12-24): kept
    /// for this person, they restore it first; nothing kept, it is anyone's
    /// with the Owner's PIN, like a shop never linked.
    #[test]
    fn a_shop_of_a_deleted_account() {
        assert_eq!(lock_sign_in(false, "old-uid", "new-uid", false, DELETED_OWNER_KEPT_FOR_YOU), LockSignIn::RestoreDeletedFirst);
        assert_eq!(lock_sign_in(false, "old-uid", "new-uid", true, DELETED_OWNER_KEPT_FOR_YOU), LockSignIn::RestoreDeletedFirst);
        assert_eq!(lock_sign_in(false, "old-uid", "new-uid", false, DELETED_OWNER_NOTHING_KEPT), LockSignIn::WaitForOwnerPin);
        assert_eq!(lock_sign_in(false, "", "new-uid", true, DELETED_OWNER_NOTHING_KEPT), LockSignIn::LinkNow);
        // A Client till only checks the account.
        assert_eq!(lock_sign_in(true, "old-uid", "new-uid", true, DELETED_OWNER_KEPT_FOR_YOU), LockSignIn::AccountOnly);
    }

    /// At a locked shop, an account that is not the shop's own opens nothing:
    /// a brand-new one on a shop that was never linked waits for the Owner's
    /// PIN; somebody else's on a shop that is linked gets nothing at all.
    #[test]
    fn a_sign_in_alone_never_opens_a_shop_that_is_not_linked_to_it() {
        assert_eq!(lock_sign_in(false, "", "stranger-uid", false, NOTHING_KNOWN), LockSignIn::WaitForOwnerPin);
        assert_eq!(
            lock_sign_in(false, "owner-uid", "stranger-uid", false, NOTHING_KNOWN),
            LockSignIn::OtherAccountsShop
        );
        // No id at all never "matches" a shop that has none either.
        assert_eq!(lock_sign_in(false, "", "", false, NOTHING_KNOWN), LockSignIn::WaitForOwnerPin);
        assert_eq!(lock_sign_in(false, "  ", " ", false, NOTHING_KNOWN), LockSignIn::WaitForOwnerPin);
    }

    #[test]
    fn the_shops_own_account_opens_it() {
        for owns in [NOTHING_KNOWN, THEIRS_IN_CLOUD] {
            assert_eq!(lock_sign_in(false, "owner-uid", "owner-uid", false, owns), LockSignIn::OpenAsOwner);
            assert_eq!(lock_sign_in(false, " owner-uid ", "owner-uid", false, owns), LockSignIn::OpenAsOwner);
        }
    }

    /// 2026-12-22: signed in as one account, locked, signed in as a second
    /// account and entered the Owner PIN — the first account's shop became
    /// the second's. Neither the PIN nor an unlocked Owner moves a shop to
    /// another account any more.
    #[test]
    fn a_second_account_never_takes_over_the_first_accounts_shop() {
        for owner_unlocked in [false, true] {
            assert_eq!(
                lock_sign_in(false, "first-uid", "second-uid", owner_unlocked, NOTHING_KNOWN),
                LockSignIn::OtherAccountsShop,
                "linked to the first account (owner unlocked: {owner_unlocked})"
            );
            // Signed out of the first account, but its cloud copy is the
            // first account's.
            assert_eq!(
                lock_sign_in(false, "", "second-uid", owner_unlocked, ANOTHERS_IN_CLOUD),
                LockSignIn::OtherAccountsShop,
                "signed out, cloud copy is another's (owner unlocked: {owner_unlocked})"
            );
            // Wrongly linked to the second account by an older build, and the
            // cloud refused it: the second account does not open it.
            assert_eq!(
                lock_sign_in(false, "second-uid", "second-uid", owner_unlocked, ANOTHERS_IN_CLOUD),
                LockSignIn::OtherAccountsShop,
                "a link the cloud refused (owner unlocked: {owner_unlocked})"
            );
        }
    }

    /// The way back for a shop an older build relinked: the account the cloud
    /// keeps it under links it again, with the Owner's PIN.
    #[test]
    fn the_cloud_owner_puts_a_wrong_link_back() {
        assert_eq!(lock_sign_in(false, "second-uid", "first-uid", false, THEIRS_IN_CLOUD), LockSignIn::WaitForOwnerPin);
        assert_eq!(lock_sign_in(false, "second-uid", "first-uid", true, THEIRS_IN_CLOUD), LockSignIn::LinkNow);
        assert_eq!(lock_sign_in(false, "", "first-uid", true, THEIRS_IN_CLOUD), LockSignIn::LinkNow);
    }

    #[test]
    fn an_unlocked_owner_links_a_shop_that_is_nobodys() {
        assert_eq!(lock_sign_in(false, "", "new-uid", true, NOTHING_KNOWN), LockSignIn::LinkNow);
        assert_eq!(lock_sign_in(false, "old-uid", "new-uid", true, NOTHING_KNOWN), LockSignIn::OtherAccountsShop);
    }

    #[test]
    fn a_token_says_whose_it_is() {
        let enc = |v: &str| crate::cloud_auth_inapp::base64url(v.as_bytes());
        let token = format!(
            "{}.{}.sig",
            enc(r#"{"alg":"RS256"}"#),
            enc(r#"{"user_id":"uid-7","sub":"uid-7","email":"a@b.test"}"#)
        );
        assert_eq!(token_identity(&token), Some(("uid-7".into(), Some("a@b.test".into()))));
        let no_email = format!("h.{}.s", enc(r#"{"sub":"uid-8"}"#));
        assert_eq!(token_identity(&no_email), Some(("uid-8".into(), None)));
        assert_eq!(token_identity(""), None);
        assert_eq!(token_identity("dev:uid-9:c@d.test"), Some(("uid-9".into(), Some("c@d.test".into()))));
        assert_eq!(token_identity("not a token"), None);
    }

    /// Sign out is the Owner's, like linking: staff cannot stop the shop's
    /// sync, a Client till has no shop session to drop, and a shop with
    /// neither a session nor a link has nothing to sign out of.
    #[test]
    fn only_the_owner_signs_a_shop_out_on_the_shop_device() {
        assert!(may_sign_out(false, true, true, true));
        assert!(may_sign_out(false, true, true, false), "a session without a link");
        assert!(may_sign_out(false, true, false, true), "a link without a session (expired or other build)");
        assert!(!may_sign_out(false, true, false, false), "nothing to sign out of");
        assert!(!may_sign_out(false, false, true, true), "staff stopped the shop's sync");
        assert!(!may_sign_out(true, true, true, true), "a Client till signed the shop out");
    }

    #[test]
    fn a_client_till_links_nothing_and_opens_nothing() {
        for (linked, owner) in [("", false), ("owner-uid", false), ("owner-uid", true)] {
            for owns in [NOTHING_KNOWN, THEIRS_IN_CLOUD, ANOTHERS_IN_CLOUD] {
                assert_eq!(lock_sign_in(true, linked, "owner-uid", owner, owns), LockSignIn::AccountOnly);
            }
        }
    }
}
#[cfg(test)]
mod session_origin_tests {
    //! A saved session is only used by a build that talks to the Auth it came
    //! from (owner rule 2026-12-10: development = complete local, release =
    //! complete production). Holds in both kinds of build:
    //! `cargo test -p kumkaj-khaynjo --lib session_origin`, and the same with
    //! `KUMKAJ_ENV=production`.
    use super::*;
    use crate::endpoints::{Build, BUILD};

    const LOCAL: &str = "development|http://127.0.0.1:9/identitytoolkit";
    const OTHER_LAN_HOST: &str = "development|http://192.168.1.5:9/identitytoolkit";
    const PRODUCTION: &str = "production|https://auth.example/v1";

    fn books() -> (PathBuf, PathBuf) {
        let dir = crate::test_dirs::run_root()
            .join(format!("cloud_auth_origin_{}", crate::domain::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("books.sqlite3");
        std::fs::write(&db, b"").unwrap();
        (dir, db)
    }

    fn signed_in() -> AuthSession {
        AuthSession {
            local_id: "uid-1".into(),
            email: None,
            display_name: None,
            id_token: "id".into(),
            refresh_token: "refresh".into(),
            expires_at: 99,
            origin: String::new(),
        }
    }

    /// The file as some build wrote it; `None`: as builds before 2026-12-10 did.
    fn saved_by(origin: Option<&str>) -> String {
        let mut file = serde_json::json!({
            "local_id": "uid-1",
            "email": null,
            "display_name": null,
            "id_token": "id",
            "refresh_token": "refresh",
            "expires_at": 99u64,
        });
        if let Some(origin) = origin {
            file["origin"] = origin.into();
        }
        file.to_string()
    }

    /// An origin that is not this build's.
    fn another_builds() -> &'static str {
        match BUILD {
            Build::Development => PRODUCTION,
            Build::Production => LOCAL,
        }
    }

    #[test]
    fn session_origin_only_the_same_auth_is_accepted() {
        let here = endpoints::session_origin();
        assert!(origin_accepts(&here, &here));
        assert!(origin_accepts(&format!(" {here} "), &here));
        assert!(!origin_accepts(another_builds(), &here));
        assert!(!origin_accepts(PRODUCTION, LOCAL));
        assert!(!origin_accepts(LOCAL, PRODUCTION));
        // Another dev machine's emulator is another Auth.
        assert!(!origin_accepts(LOCAL, OTHER_LAN_HOST));
        // From before origins were kept: production's.
        assert!(origin_accepts("", PRODUCTION));
        assert!(!origin_accepts("", LOCAL));
        assert!(!origin_accepts("  ", LOCAL));
    }

    #[test]
    fn session_origin_is_written_with_every_save() {
        let (dir, db) = books();
        // Whatever the value in hand says: it was made against this build's Auth.
        let made = AuthSession {
            origin: another_builds().into(),
            ..signed_in()
        };
        save_session(&db, &made).unwrap();
        let file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(secret_path(&db)).unwrap()).unwrap();
        assert_eq!(file["origin"], endpoints::session_origin());
        assert_eq!(load_session(&db).map(|s| s.origin), Some(endpoints::session_origin()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn session_origin_of_another_auth_counts_as_signed_out() {
        let (dir, db) = books();
        for origin in [another_builds(), OTHER_LAN_HOST, PRODUCTION, LOCAL] {
            let file = saved_by(Some(origin));
            std::fs::write(secret_path(&db), &file).unwrap();
            if origin == endpoints::session_origin() {
                continue;
            }
            assert!(
                load_session(&db).is_none(),
                "a {} build used a session from {origin}",
                BUILD.name()
            );
            // Nor does a sync round renew it: the file stays as it was.
            assert!(!save_renewed_session(&db, &signed_in(), &signed_in()).unwrap());
            assert_eq!(std::fs::read_to_string(secret_path(&db)).unwrap(), file);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn session_origin_missing_counts_as_production() {
        let (dir, db) = books();
        std::fs::write(secret_path(&db), saved_by(None)).unwrap();
        let loaded = load_session(&db);
        match BUILD {
            Build::Development => {
                assert!(loaded.is_none(), "a development build used a session made against production")
            }
            Build::Production => {
                let session = loaded.expect("a release build signed its users out on update");
                assert_eq!(session.local_id, "uid-1");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
