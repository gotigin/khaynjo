//! Telling the person about a new Khaynjo, and putting it in when they say
//! so (owner, 2026-12-28: "the way most standard apps do it").
//!
//! Each copy updates the way its platform expects:
//!
//! - **Google Play** (Android): Play's own in-app update (Play In-App
//!   Updates, flexible flow). Play's sheet asks, downloads in the
//!   background, and the app restarts into the new version only when the
//!   person taps Restart. A copy installed from elsewhere opens the Play
//!   listing instead.
//! - **Microsoft Store** (MSIX): the Store's own update (`StoreContext`). A
//!   Store app may not update itself any other way (Store policy).
//! - **Direct Windows installer** (MSI) and **Linux**: the app downloads the
//!   new package named in Khaynjo's update file, checks its SHA-256, and
//!   installs it after the app has closed, then opens it again.
//!
//! The update file (`<site>/updates/latest.json`) is signed with Ed25519
//! (`latest.json.sig`); the public key is built into the app
//! ([`UPDATE_PUBLIC_KEY`]), so a break-in on the website alone cannot hand
//! out a package. The private key stays on the owner's computer
//! (`local/khaynjo-update-signing.pem`; `apps/khaynjo/scripts/make-update-manifest.sh`).
//!
//! Never by itself: nothing restarts the app or installs anything until the
//! person taps Restart, and that tap first saves a copy of the books
//! ([`backup_before_update`]). Downloads run on a worker thread.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The version of this build (`Cargo.toml`).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Ed25519 public key (32 bytes, base64) that signs `latest.json`. Its
/// private half is `local/khaynjo-update-signing.pem` on the owner's
/// computer (made 2026-12-28); never in the repo.
pub const UPDATE_PUBLIC_KEY: &str = "scXId+EsvVv3RlfBE7P0d6y7LnuSNkxkyneTQQTmJ1s=";

/// The Microsoft Store product (KhaynjoPinjo, company account).
pub const MS_STORE_PRODUCT_ID: &str = "9P797D4TZJ9R";

/// How often the app looks by itself (it also looks a little after start).
pub const CHECK_EVERY_SECS: i64 = 12 * 60 * 60;

/// A "Later" keeps the bar away for this long (then it asks again).
pub const LATER_SECS: i64 = 24 * 60 * 60;

/// Largest package the app will download (the MSI is ~100 MB).
const MAX_PACKAGE_BYTES: u64 = 1024 * 1024 * 1024;

/// Where this copy came from: how it is updated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// Android, installed by Google Play.
    Play,
    /// Android, installed some other way (a test APK): the Play listing.
    AndroidOther,
    /// Windows, the Microsoft Store package (MSIX).
    MsStore,
    /// Windows, the direct installer (MSI).
    Msi,
    /// Linux, the package's install.sh (`~/.local/lib/kumkaj-khaynjo`).
    Linux,
    /// A development build, the web, or anything else: never offered.
    None,
}

impl Channel {
    /// The update file's entry for this channel.
    pub fn manifest_key(self) -> Option<&'static str> {
        match self {
            Channel::Play | Channel::AndroidOther => Some("android"),
            Channel::MsStore => Some("msstore"),
            Channel::Msi => Some("msi"),
            Channel::Linux => Some("linux"),
            Channel::None => None,
        }
    }

    /// Text key of "where this copy came from" (Settings → App updates).
    pub fn source_key(self) -> &'static str {
        match self {
            Channel::Play => "upd_from_play",
            Channel::AndroidOther => "upd_from_apk",
            Channel::MsStore => "upd_from_msstore",
            Channel::Msi => "upd_from_msi",
            Channel::Linux => "upd_from_linux",
            Channel::None => "upd_from_dev",
        }
    }

    /// The app downloads and installs the package itself.
    pub fn self_installs(self) -> bool {
        matches!(self, Channel::Msi | Channel::Linux)
    }
}

/// The Android installer package (set once from the UI thread: it needs
/// the activity). `None` until known.
static ANDROID_INSTALLER: Mutex<Option<String>> = Mutex::new(None);

pub fn set_android_installer(who: &str) {
    *ANDROID_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(who.to_string());
}

/// Where this copy came from. Development builds never update.
pub fn channel() -> Channel {
    if cfg!(kumkaj_dev) && std::env::var_os("KHAYNJO_UPDATE_TEST_CHANNEL").is_none() {
        return Channel::None;
    }
    if let Some(forced) = std::env::var_os("KHAYNJO_UPDATE_TEST_CHANNEL") {
        // Development builds only (tests and the smoke run).
        if cfg!(kumkaj_dev) {
            return match forced.to_string_lossy().as_ref() {
                "play" => Channel::Play,
                "apk" => Channel::AndroidOther,
                "msstore" => Channel::MsStore,
                "msi" => Channel::Msi,
                "linux" => Channel::Linux,
                _ => Channel::None,
            };
        }
    }
    platform_channel()
}

#[cfg(target_os = "android")]
fn platform_channel() -> Channel {
    match ANDROID_INSTALLER.lock().unwrap_or_else(|e| e.into_inner()).as_deref() {
        Some("com.android.vending") => Channel::Play,
        _ => Channel::AndroidOther,
    }
}

#[cfg(target_os = "windows")]
fn platform_channel() -> Channel {
    if crate::startup::is_packaged() { Channel::MsStore } else { Channel::Msi }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn platform_channel() -> Channel {
    Channel::Linux
}

#[cfg(not(any(target_os = "android", target_os = "windows", target_os = "linux")))]
fn platform_channel() -> Channel {
    Channel::None
}

// ---------------------------------------------------------------------------
// Versions

/// `1.0.12` → `[1, 0, 12]`; anything after `-` or `+` is ignored. `None`
/// when a part is not a number.
pub fn parse_version(v: &str) -> Option<Vec<u64>> {
    let core = v.trim().split(['-', '+']).next()?;
    if core.is_empty() {
        return None;
    }
    core.split('.').map(|p| p.parse::<u64>().ok()).collect()
}

/// `a` is newer than `b` (missing parts count as 0: 1.1 = 1.1.0).
pub fn is_newer(a: &str, b: &str) -> bool {
    let (Some(a), Some(b)) = (parse_version(a), parse_version(b)) else {
        return false;
    };
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// The update file

/// One channel's newest version in `latest.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// The package (MSI, Linux tarball). Empty for the stores.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

/// `latest.json`: what the website says is the newest Khaynjo.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    /// Must be this app's id (`com.khaynjo`).
    pub app: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub latest: std::collections::BTreeMap<String, Release>,
}

/// Check `sig_b64` (the base64 Ed25519 signature in `latest.json.sig`)
/// over the exact bytes of `latest.json`, with the built-in key.
pub fn verify_signature(body: &[u8], sig_b64: &str, key_b64: &str) -> Result<(), String> {
    use base64::Engine;
    use ed25519_dalek::{Signature, VerifyingKey};
    let b64 = base64::engine::general_purpose::STANDARD;
    let key: [u8; 32] = b64
        .decode(key_b64.trim())
        .ok()
        .and_then(|k| k.try_into().ok())
        .ok_or("bad_public_key")?;
    let sig: [u8; 64] = b64
        .decode(sig_b64.trim())
        .ok()
        .and_then(|s| s.try_into().ok())
        .ok_or("bad_signature")?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "bad_public_key")?;
    key.verify_strict(body, &Signature::from_bytes(&sig))
        .map_err(|_| "signature_mismatch".to_string())
}

/// Read a signed update file: the signature is checked first, then the app
/// id. Returns this channel's release when it is newer than `current`.
pub fn offer_from(
    body: &[u8],
    sig_b64: &str,
    key_b64: &str,
    app_id: &str,
    channel: Channel,
    current: &str,
) -> Result<Option<Release>, String> {
    verify_signature(body, sig_b64, key_b64)?;
    let m: Manifest = serde_json::from_slice(body).map_err(|e| format!("manifest_json={e}"))?;
    if m.app != app_id {
        return Err(format!("manifest_app={}", m.app));
    }
    let Some(key) = channel.manifest_key() else {
        return Ok(None);
    };
    let Some(rel) = m.latest.get(key) else {
        return Ok(None);
    };
    if !is_newer(&rel.version, current) {
        return Ok(None);
    }
    if channel.self_installs() {
        if !rel.url.starts_with("https://") && !dev_local_package(&rel.url) {
            return Err("package_not_https".into());
        }
        if rel.sha256.len() != 64 || !rel.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("package_no_sha256".into());
        }
        if rel.size == 0 || rel.size > MAX_PACKAGE_BYTES {
            return Err("package_bad_size".into());
        }
    }
    Ok(Some(rel.clone()))
}

/// Development builds also take a package from the dev site's own address
/// (plain http on the developer's machine), so the whole update can be
/// tried end to end. Release builds take https only.
fn dev_local_package(url: &str) -> bool {
    #[cfg(kumkaj_dev)]
    {
        let base = crate::endpoints::updates_url();
        if let Some(rest) = base.strip_prefix("http://") {
            let origin = rest.split('/').next().unwrap_or("");
            return !origin.is_empty() && url.starts_with(&format!("http://{origin}/"));
        }
    }
    let _ = url;
    false
}

// ---------------------------------------------------------------------------
// State shared with the UI

/// Where the update stands.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Phase {
    /// Not looked yet (or a quiet look failed).
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer version: `version` may be empty (Play gives only a code).
    Available,
    /// Downloading, percent.
    Downloading(u8),
    /// Downloaded and checked (or Play / the Store has it): Restart puts it in.
    Ready,
    /// Restart was tapped; the app is closing.
    Installing,
    /// The new version is already on this device (its installer finished
    /// after the app opened again): a restart starts it.
    Installed,
    /// The last step failed: a text key (`upd_err_*`).
    Failed(&'static str),
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub phase: Phase,
    /// The version on offer (empty when unknown).
    pub version: String,
    /// The package, for the copies that install it themselves.
    pub release: Option<Release>,
    /// The downloaded, checked package.
    pub file: Option<PathBuf>,
    /// The store can't do it inside the app: open its page instead.
    pub open_listing: bool,
    /// When the last look finished (RFC 3339), for "Last checked".
    pub checked_at: String,
}

fn status_cell() -> &'static Mutex<Status> {
    static S: OnceLock<Mutex<Status>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Status::default()))
}

pub fn status() -> Status {
    status_cell().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn update_status(f: impl FnOnce(&mut Status)) {
    {
        let mut s = status_cell().lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
    }
    CHANGED.store(true, Ordering::SeqCst);
    if let Some(hook) = *NOTIFY.lock().unwrap_or_else(|e| e.into_inner()) {
        hook();
    }
}

static CHANGED: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static NOTIFY: Mutex<Option<fn()>> = Mutex::new(None);

/// Wake the UI when the worker has news.
pub fn set_notify(hook: fn()) {
    *NOTIFY.lock().unwrap_or_else(|e| e.into_inner()) = Some(hook);
}

/// True once since the last call when the status changed.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::SeqCst)
}

/// A worker is running (one at a time).
pub fn busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}

fn now_rfc3339() -> String {
    chrono::Local::now().to_rfc3339()
}

// ---------------------------------------------------------------------------
// Remembered on this device (not in the shop's books: an update is the
// device's business)

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Prefs {
    /// Last finished look (RFC 3339).
    #[serde(default)]
    pub last_check: String,
    /// "Later" was tapped for this version …
    #[serde(default)]
    pub later_version: String,
    /// … until then (RFC 3339).
    #[serde(default)]
    pub later_until: String,
}

fn prefs_path(data_dir: &Path) -> PathBuf {
    data_dir.join("app-update.json")
}

pub fn load_prefs(data_dir: &Path) -> Prefs {
    std::fs::read(prefs_path(data_dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_prefs(data_dir: &Path, p: &Prefs) {
    if let Ok(body) = serde_json::to_vec_pretty(p) {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(prefs_path(data_dir), body);
    }
}

fn parse_time(t: &str) -> Option<chrono::DateTime<chrono::FixedOffset>> {
    chrono::DateTime::parse_from_rfc3339(t).ok()
}

/// Time to look again by itself.
pub fn check_due(p: &Prefs, now: chrono::DateTime<chrono::Local>) -> bool {
    match parse_time(&p.last_check) {
        Some(last) => now.signed_duration_since(last).num_seconds() >= CHECK_EVERY_SECS
            // A clock set back: look anyway.
            || now.signed_duration_since(last).num_seconds() < 0,
        None => true,
    }
}

/// The bar is put away for `version` right now ("Later").
pub fn later_active(p: &Prefs, version: &str, now: chrono::DateTime<chrono::Local>) -> bool {
    p.later_version == version
        && parse_time(&p.later_until).is_some_and(|until| now < until && until.signed_duration_since(now).num_seconds() <= LATER_SECS)
}

pub fn note_later(data_dir: &Path, version: &str) {
    let mut p = load_prefs(data_dir);
    p.later_version = version.to_string();
    p.later_until = (chrono::Local::now() + chrono::Duration::seconds(LATER_SECS)).to_rfc3339();
    save_prefs(data_dir, &p);
}

fn note_checked(data_dir: &Path) {
    let mut p = load_prefs(data_dir);
    p.last_check = now_rfc3339();
    save_prefs(data_dir, &p);
}

// ---------------------------------------------------------------------------
// Looking (update file)

fn agent(read_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(read_secs))
        .user_agent(&format!("Khaynjo/{CURRENT_VERSION}"))
        .build()
}

/// What went wrong on the way to the update file, as an error code that
/// [`check_error_key`] reads: `net:` when no answer came back at all (no
/// connection, name not found, timed out, cut off), `http_status=` when
/// the server answered without the file, `server:` for a garbled answer.
fn fetch_error_code(e: &ureq::Error) -> String {
    use ureq::ErrorKind as K;
    match e {
        ureq::Error::Status(code, _) => format!("http_status={code}"),
        ureq::Error::Transport(t) => match t.kind() {
            K::Dns | K::ConnectionFailed | K::Io | K::ProxyConnect => format!("net:{t}"),
            _ => format!("server:{t}"),
        },
    }
}

fn fetch(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let resp = agent(30).get(url).call().map_err(|e| fetch_error_code(&e))?;
    let mut body = Vec::new();
    resp.into_reader()
        .take(limit)
        .read_to_end(&mut body)
        .map_err(|e| format!("net:{e}"))?;
    Ok(body)
}

/// The key that must have signed the update file. A development build may
/// take a test key (`KHAYNJO_UPDATE_TEST_KEY`) to try the whole path against
/// the local site; a release build only ever trusts [`UPDATE_PUBLIC_KEY`].
fn public_key() -> String {
    if cfg!(kumkaj_dev)
        && let Ok(k) = std::env::var("KHAYNJO_UPDATE_TEST_KEY")
    {
        return k;
    }
    UPDATE_PUBLIC_KEY.to_string()
}

/// Fetch and check the update file; this channel's release when newer.
pub fn look_up(url: &str, channel: Channel) -> Result<Option<Release>, String> {
    // Cache-busting: the site sends no-cache, a proxy on the way may not.
    let bust = chrono::Utc::now().timestamp() / 600;
    let body = fetch(&format!("{url}?t={bust}"), 256 * 1024)?;
    let sig = fetch(&format!("{url}.sig?t={bust}"), 4 * 1024)?;
    let sig = String::from_utf8(sig).map_err(|_| "bad_signature_file".to_string())?;
    offer_from(&body, &sig, &public_key(), crate::store::APP_ID, channel, CURRENT_VERSION)
}

/// Look on a worker thread (desktop, and Android outside Play). `quiet`:
/// a failure goes back to Idle instead of showing an error.
pub fn begin_check(url: String, channel: Channel, data_dir: PathBuf, quiet: bool) -> bool {
    if channel == Channel::None || BUSY.swap(true, Ordering::SeqCst) {
        return false;
    }
    update_status(|s| {
        if !matches!(s.phase, Phase::Downloading(_) | Phase::Ready | Phase::Installing | Phase::Installed) {
            s.phase = Phase::Checking;
        }
    });
    std::thread::spawn(move || {
        let found = match channel {
            #[cfg(target_os = "windows")]
            Channel::MsStore => ms_store::check(),
            _ => look_up(&url, channel).map(|r| r.map(|r| (r.version.clone(), Some(r)))),
        };
        note_checked(&data_dir);
        update_status(|s| {
            s.checked_at = now_rfc3339();
            if matches!(s.phase, Phase::Downloading(_) | Phase::Installing) {
                return;
            }
            if matches!(s.phase, Phase::Ready | Phase::Installed) {
                // A ready update stays, unless an even newer one is out now.
                if let Ok(Some((version, release))) = found
                    && !version.is_empty()
                    && !s.version.is_empty()
                    && is_newer(&version, &s.version)
                {
                    s.phase = Phase::Available;
                    s.version = version;
                    s.open_listing = channel == Channel::AndroidOther;
                    s.release = release;
                    s.file = None;
                }
                return;
            }
            match found {
                Ok(Some((version, release))) => {
                    s.phase = Phase::Available;
                    s.version = version;
                    s.open_listing = channel == Channel::AndroidOther;
                    s.release = release;
                }
                Ok(None) => {
                    s.phase = Phase::UpToDate;
                    s.version.clear();
                    s.release = None;
                }
                Err(e) => {
                    crate::diag::warn(crate::diag::Cat::System, "update_check", e.to_string());
                    s.phase = if quiet { Phase::Idle } else { Phase::Failed(check_error_key(&e)) };
                }
            }
        });
        BUSY.store(false, Ordering::SeqCst);
    });
    true
}

/// What to tell the shop when a look fails. Only a look that got no answer
/// at all is an internet problem; a file that arrived but can't be trusted
/// is its own message; anything else (the file isn't there, a server
/// error, a store that doesn't know this copy) means the update
/// information isn't available right now, though the internet works.
pub fn check_error_key(code: &str) -> &'static str {
    const UNTRUSTED: [&str; 8] = [
        "signature_mismatch",
        "bad_signature",
        "bad_public_key",
        "manifest_json",
        "manifest_app",
        "package_not_https",
        "package_no_sha256",
        "package_bad_size",
    ];
    if UNTRUSTED.iter().any(|u| code.starts_with(u)) {
        "upd_err_untrusted"
    } else if code.starts_with("net:") {
        "upd_err_check"
    } else {
        "upd_err_unavailable"
    }
}

/// The Microsoft Store's failure as an error code for [`check_error_key`]:
/// `net:` only for Windows' connection errors (WinINet / Winsock range
/// 0x80072710-0x80072FFF, and Windows Update's network errors
/// 0x80244010-0x8024402F); anything else is the Store not answering for
/// this copy (not published yet, not installed from the Store).
pub fn store_error_code(hresult: i32, message: &str) -> String {
    let h = hresult as u32;
    let net = (0x8007_2710..=0x8007_2FFF).contains(&h) || (0x8024_4010..=0x8024_402F).contains(&h);
    format!("{}:0x{h:08X} {message}", if net { "net" } else { "store" })
}

// ---------------------------------------------------------------------------
// Downloading (MSI, Linux)

/// Where downloaded packages wait (beside the app's data, not the books).
pub fn downloads_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates")
}

fn file_name_of(url: &str) -> String {
    let name = url.rsplit('/').next().unwrap_or("").split('?').next().unwrap_or("");
    let ok: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if ok.is_empty() || ok.starts_with('.') { "khaynjo-update".to_string() } else { ok }
}

/// Download `rel` into `dir`, checking size and SHA-256; `progress` gets
/// whole percents. The file is only renamed into place once it checks.
pub fn download_to(rel: &Release, dir: &Path, progress: impl FnMut(u8)) -> Result<PathBuf, String> {
    let got = download_inner(rel, dir, progress);
    if got.is_err() {
        // A cut-off download leaves nothing behind.
        let _ = std::fs::remove_file(dir.join(format!("{}.part", file_name_of(&rel.url))));
    }
    got
}

/// At start: half downloads left by an earlier run (nothing downloads
/// while the app starts), and packages of a version this app already is
/// (or is newer than) — an install that finished late keeps its package.
pub fn remove_partial_downloads(data_dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(downloads_dir(data_dir)) {
        for e in entries.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let partial = name.ends_with(".part");
            let package = name.ends_with(".msi") || name.ends_with(".tar.gz");
            let done = package && version_in_name(name).is_some_and(|v| !is_newer(&v, CURRENT_VERSION));
            if partial || done {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

/// The first "1.2.3" in a package's file name.
fn version_in_name(name: &str) -> Option<String> {
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-') {
            let rest = &name[i..];
            let cand: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let cand = cand.trim_end_matches('.');
            if cand.split('.').count() >= 3 && cand.split('.').all(|x| !x.is_empty()) {
                return Some(cand.to_string());
            }
        }
        i += 1;
    }
    None
}

fn download_inner(rel: &Release, dir: &Path, mut progress: impl FnMut(u8)) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file_name_of(&rel.url));
    if dest.is_file() && sha256_file(&dest).ok().as_deref() == Some(&rel.sha256.to_ascii_lowercase()) {
        return Ok(dest);
    }
    let part = dir.join(format!("{}.part", file_name_of(&rel.url)));
    let resp = agent(120).get(&rel.url).call().map_err(|e| e.to_string())?;
    let mut reader = resp.into_reader().take(rel.size + 1);
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut got: u64 = 0;
    let mut buf = vec![0u8; 256 * 1024];
    let mut last_pct = 255u8;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > rel.size {
            let _ = std::fs::remove_file(&part);
            return Err("package_too_big".into());
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        let pct = ((got * 100) / rel.size.max(1)).min(100) as u8;
        if pct != last_pct {
            last_pct = pct;
            progress(pct);
        }
    }
    out.sync_all().map_err(|e| e.to_string())?;
    drop(out);
    let sum = hex::encode(hash.finalize());
    if got != rel.size || !sum.eq_ignore_ascii_case(&rel.sha256) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("package_mismatch,sha256={sum},bytes={got}"));
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    // Older downloads go: one package waits at a time.
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p != dest && p.is_file() && !p.extension().is_some_and(|x| x == "log") {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    Ok(dest)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

/// Get the offered package on a worker thread (MSI, Linux), or the Store's
/// download (Microsoft Store, when Windows allows it without asking).
pub fn begin_download(channel: Channel, data_dir: PathBuf) -> bool {
    let st = status();
    if st.phase != Phase::Available || BUSY.swap(true, Ordering::SeqCst) {
        return false;
    }
    update_status(|s| s.phase = Phase::Downloading(0));
    std::thread::spawn(move || {
        let result: Result<Option<PathBuf>, &'static str> = match channel {
            #[cfg(target_os = "windows")]
            Channel::MsStore => ms_store::download().map(|()| None),
            Channel::Msi | Channel::Linux => match st.release.as_ref() {
                Some(rel) => download_to(rel, &downloads_dir(&data_dir), |pct| {
                    update_status(|s| s.phase = Phase::Downloading(pct));
                })
                .map(Some)
                .map_err(|e| {
                    crate::diag::warn(crate::diag::Cat::System, "update_download", e.to_string());
                    "upd_err_download"
                }),
                None => Err("upd_err_download"),
            },
            _ => Err("upd_err_download"),
        };
        update_status(|s| match result {
            Ok(file) => {
                s.phase = Phase::Ready;
                s.file = file;
            }
            Err(key) => {
                // The Store: its own page still can.
                s.open_listing = channel == Channel::MsStore;
                s.phase = if s.open_listing { Phase::Available } else { Phase::Failed(key) };
            }
        });
        BUSY.store(false, Ordering::SeqCst);
    });
    true
}

// ---------------------------------------------------------------------------
// Before the restart

/// Save a copy of the books (`backups/before-update-<version>-<time>.sqlite3`
/// beside them) before anything is installed. The newest three such copies
/// are kept.
pub fn backup_before_update(store: &crate::store::Store, version: &str) -> Result<PathBuf, String> {
    let dir = store.auto_backup_dir();
    let tag: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
    let file = dir.join(format!(
        "before-update-{}-{}.sqlite3",
        if tag.is_empty() { "new" } else { &tag },
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    store.backup_to(&file)?;
    prune_before_update_copies(&dir, &file, 3);
    Ok(file)
}

/// Keep the newest `keep` before-update copies, by when they were made (a
/// name sorts 1.0.10 before 1.0.9), and never the one just made (`made`).
pub fn prune_before_update_copies(dir: &Path, made: &Path, keep: usize) {
    let mut olds: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p != made)
                .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("before-update-")))
                .map(|p| {
                    let t = std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    (t, p)
                })
                .collect()
        })
        .unwrap_or_default();
    // Newest first; the one just made counts as one of the kept.
    olds.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (_, p) in olds.into_iter().skip(keep.saturating_sub(1)) {
        let _ = std::fs::remove_file(p);
    }
}

// ---------------------------------------------------------------------------
// Putting it in (desktop). The installer waits for this app to close, so
// the books are closed cleanly first, then opens the app again.

/// Start the installer for the downloaded package; the caller closes the
/// app right after. `exe` is this app's binary.
pub fn launch_installer(channel: Channel, package: &Path, data_dir: &Path, version: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = downloads_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let log = dir.join("install.log");
    // It goes into a script: only what a version can hold.
    let version: String = version.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
    let version = version.as_str();
    match channel {
        Channel::Msi => launch_msi(package, &exe, &dir, &log, version),
        Channel::Linux => launch_linux(package, &exe, &dir, &log, version),
        _ => Err("not_self_installing".into()),
    }
}

/// How long the helper waits for this app to close before it gives up
/// (and installs nothing): a stuck app must never leave it running forever.
pub const INSTALL_WAIT_SECS: u32 = 180;

/// What the helper leaves for the next start: `0` (or msiexec's "done,
/// restart later" codes) when the new version went in, anything else when
/// it did not. Beside the install log.
pub fn install_result_file(log: &Path) -> PathBuf {
    log.with_file_name("install-result.txt")
}

/// The helper's note on the last update: did it go in, and which version
/// it was for. Read once (the file is removed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallNote {
    pub ok: bool,
    pub version: String,
}

/// Read and remove the helper's note; `None` when there was none. A note
/// that says "failed" while this app already is that version (or newer)
/// counts as done: the installer finished after the helper gave up on it.
pub fn take_install_result(data_dir: &Path) -> Option<InstallNote> {
    let f = downloads_dir(data_dir).join("install-result.txt");
    let got = std::fs::read_to_string(&f).ok()?;
    let _ = std::fs::remove_file(&f);
    let mut words = got.split_whitespace();
    let code = words.next().unwrap_or("").to_string();
    let version = words.next().unwrap_or("").to_string();
    let mut ok = matches!(code.as_str(), "0" | "3010" | "1641");
    if !ok && !version.is_empty() && !is_newer(&version, CURRENT_VERSION) {
        ok = true;
    }
    if !ok {
        crate::diag::warn(crate::diag::Cat::System, "update_install", format!("did not install {version}: {code}"));
    }
    Some(InstallNote { ok, version })
}

/// Length and times of the file at `exe` (this app's own file, its path
/// taken at start: on Linux the running file's own link follows the old,
/// replaced copy). When they change while the app runs, a newer copy was
/// put in place behind it.
pub fn exe_stamp(exe: &Path) -> Option<(u64, Option<std::time::SystemTime>, Option<std::time::SystemTime>)> {
    let m = std::fs::metadata(exe).ok()?;
    Some((m.len(), m.modified().ok(), m.created().ok()))
}

/// The Windows script: wait (at most [`INSTALL_WAIT_SECS`]) for this app
/// to close, run the MSI with its progress window (per-user, no admin),
/// note the result, open the app again — the old one if the install was
/// cancelled or failed. msiexec saying "done" is not enough: the app must
/// really be there, else the same package repairs it (twice, two ways),
/// and the package is kept until the app can start.
pub fn msi_script(pid: u32, msi: &Path, exe: &Path, log: &Path, version: &str) -> String {
    let dir = exe.parent().unwrap_or(Path::new("."));
    format!(
        "@echo off\r\n\
         chcp 65001 >nul\r\n\
         cd /d \"%~dp0\"\r\n\
         set n=0\r\n\
         :wait\r\n\
         tasklist /FI \"PID eq {pid}\" /NH 2>nul | find \"{pid}\" >nul\r\n\
         if errorlevel 1 goto install\r\n\
         set /a n+=1\r\n\
         if %n% GEQ {limit} goto gaveup\r\n\
         ping -n 2 127.0.0.1 >nul\r\n\
         goto wait\r\n\
         :gaveup\r\n\
         >\"{result}\" echo timeout {version}\r\n\
         exit /b 1\r\n\
         :install\r\n\
         msiexec /i \"{msi}\" /passive /norestart /l*v \"{log}\"\r\n\
         set rc=%ERRORLEVEL%\r\n\
         if \"%rc%\"==\"0\" goto check\r\n\
         if \"%rc%\"==\"3010\" goto check\r\n\
         if \"%rc%\"==\"1641\" goto check\r\n\
         rem Its window was closed, but Windows may still be installing: wait for that (2 minutes at most).\r\n\
         powershell -NoProfile -ExecutionPolicy Bypass -Command \"$i=0; while ($i -lt 120) {{ try {{ [System.Threading.Mutex]::OpenExisting('Global\\_MSIExecute').Dispose() }} catch {{ break }}; Start-Sleep 1; $i++ }}\"\r\n\
         goto done\r\n\
         :check\r\n\
         if exist \"{exe}\" goto good\r\n\
         msiexec /fa \"{msi}\" /passive /norestart /l*v \"{repair}\"\r\n\
         if exist \"{exe}\" goto good\r\n\
         msiexec /i \"{msi}\" REINSTALL=ALL REINSTALLMODE=amus /passive /norestart /l*v \"{repair2}\"\r\n\
         if exist \"{exe}\" goto good\r\n\
         set rc=missing_exe\r\n\
         goto done\r\n\
         :good\r\n\
         del /q \"{msi}\"\r\n\
         :done\r\n\
         >\"{result}\" echo %rc% {version}\r\n\
         start \"\" /D \"{dir}\" \"{exe}\"\r\n",
        limit = INSTALL_WAIT_SECS,
        version = version,
        result = install_result_file(log).display(),
        msi = msi.display(),
        repair = log.with_file_name("install-repair.log").display(),
        repair2 = log.with_file_name("install-repair2.log").display(),
        log = log.display(),
        dir = dir.display(),
        exe = exe.display(),
    )
}

#[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
fn launch_msi(msi: &Path, exe: &Path, dir: &Path, log: &Path, version: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = dir.join("install-update.cmd");
        std::fs::write(&script, msi_script(std::process::id(), msi, exe, log, version)).map_err(|e| e.to_string())?;
        std::process::Command::new("cmd.exe")
            .arg("/C")
            .arg(&script)
            // Not the app folder: the installer replaces it.
            .current_dir(dir)
            // A hidden console, not none (DETACHED_PROCESS): without one, each
            // child of the script opens its own window and `tasklist | find`
            // never gets its pipe, so the wait never ends.
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("msi_windows_only".into())
}

/// Start this app again once it has closed (the new version is already in
/// place): the same wait as the install helpers, then open it.
pub fn launch_restart(data_dir: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Linux names a running file that was replaced "<path> (deleted)": the
    // new copy is at <path>.
    let exe = match exe.to_str().and_then(|p| p.strip_suffix(" (deleted)")) {
        Some(p) => PathBuf::from(p),
        None => exe,
    };
    let dir = downloads_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let pid = std::process::id();
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let app_dir = exe.parent().unwrap_or(Path::new("."));
        let script = dir.join("restart.cmd");
        let body = format!(
            "@echo off\r\n\
             chcp 65001 >nul\r\n\
             cd /d \"%~dp0\"\r\n\
             set n=0\r\n\
             :wait\r\n\
             tasklist /FI \"PID eq {pid}\" /NH 2>nul | find \"{pid}\" >nul\r\n\
             if errorlevel 1 goto go\r\n\
             set /a n+=1\r\n\
             if %n% GEQ {limit} exit /b 1\r\n\
             ping -n 2 127.0.0.1 >nul\r\n\
             goto wait\r\n\
             :go\r\n\
             start \"\" /D \"{app_dir}\" \"{exe}\"\r\n",
            limit = INSTALL_WAIT_SECS,
            app_dir = app_dir.display(),
            exe = exe.display(),
        );
        std::fs::write(&script, body).map_err(|e| e.to_string())?;
        std::process::Command::new("cmd.exe")
            .arg("/C")
            .arg(&script)
            .current_dir(&dir)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "android")))]
    {
        use std::os::unix::process::CommandExt;
        let q = |p: &Path| shell_quote(&p.to_string_lossy());
        let run = linux_install_dir(&exe).join("run.sh");
        let start = if run.is_file() { q(&run) } else { q(&exe) };
        let script = dir.join("restart.sh");
        let body = format!(
            "#!/bin/sh\n\
             cd / || exit 1\n\
             n=0\n\
             while kill -0 {pid} 2>/dev/null; do\n\
             \x20 n=$((n + 1))\n\
             \x20 if [ $n -ge {limit} ]; then exit 1; fi\n\
             \x20 sleep 1\n\
             done\n\
             exec {start} </dev/null >/dev/null 2>&1\n",
            limit = INSTALL_WAIT_SECS,
        );
        std::fs::write(&script, body).map_err(|e| e.to_string())?;
        std::process::Command::new("sh")
            .arg(&script)
            .current_dir(&dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    {
        let _ = pid;
        Err("restart_not_here".into())
    }
}

/// Where the Linux package installs (install.sh): the folder holding
/// `bin/<exe>` when that folder has `install-manifest.env`, else the
/// default `~/.local/lib/kumkaj-khaynjo`.
pub fn linux_install_dir(exe: &Path) -> PathBuf {
    if let Some(root) = exe.parent().and_then(Path::parent)
        && root.join("install-manifest.env").is_file()
    {
        return root.to_path_buf();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join(".local/lib/kumkaj-khaynjo")
}

/// The Linux script: wait for this app to close, unpack the checked
/// package, run its install.sh (non-interactive), open the app again.
/// The installed copy is kept aside first; if the install fails half way
/// it is put back, so the shop never ends up with an app that won't open.
pub fn linux_script(pid: u32, tarball: &Path, work: &Path, install_dir: &Path, log: &Path, version: &str) -> String {
    let q = |p: &Path| shell_quote(&p.to_string_lossy());
    let mut prev = work.as_os_str().to_owned();
    prev.push("-previous");
    format!(
        "#!/bin/sh\n\
         cd / || exit 1\n\
         n=0\n\
         while kill -0 {pid} 2>/dev/null; do\n\
         \x20 n=$((n + 1))\n\
         \x20 if [ $n -ge {limit} ]; then echo timeout {version} > {result}; exit 1; fi\n\
         \x20 sleep 1\n\
         done\n\
         {{\n\
         rm -rf {work} {prev}\n\
         mkdir -p {work}\n\
         ok=0\n\
         if tar -xzf {tarball} -C {work}; then\n\
         \x20 pkg=$(dirname \"$(find {work} -maxdepth 3 -name install.sh -type f | head -n 1)\")\n\
         \x20 if [ -n \"$pkg\" ] && [ -f \"$pkg/install-manifest.env\" ]; then\n\
         \x20   cp -a {install} {prev}\n\
         \x20   if \"$pkg/install.sh\" </dev/null; then ok=1; fi\n\
         \x20 else\n\
         \x20   echo 'no install.sh in the package'\n\
         \x20 fi\n\
         fi\n\
         if [ $ok = 0 ] && [ -d {prev} ]; then\n\
         \x20 echo 'install failed: putting the previous copy back'\n\
         \x20 rm -rf {install}\n\
         \x20 cp -a {prev} {install}\n\
         fi\n\
         echo \"update finished: ok=$ok\"\n\
         if [ $ok = 1 ]; then echo 0 {version} > {result}; else echo failed {version} > {result}; fi\n\
         if [ $ok = 1 ]; then rm -f {tarball}; fi\n\
         rm -rf {work} {prev}\n\
         }} >{log} 2>&1\n\
         exec {run} </dev/null >/dev/null 2>&1\n",
        work = q(work),
        prev = q(Path::new(&prev)),
        install = q(install_dir),
        tarball = q(tarball),
        log = q(log),
        run = q(&install_dir.join("run.sh")),
        limit = INSTALL_WAIT_SECS,
        version = q(Path::new(version)),
        result = q(&install_result_file(log)),
    )
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg_attr(not(all(unix, not(target_os = "android"))), allow(unused_variables))]
fn launch_linux(tarball: &Path, exe: &Path, dir: &Path, log: &Path, version: &str) -> Result<(), String> {
    #[cfg(all(unix, not(target_os = "android")))]
    {
        use std::os::unix::process::CommandExt;
        let script = dir.join("install-update.sh");
        let work = dir.join("unpacked");
        std::fs::write(
            &script,
            linux_script(std::process::id(), tarball, &work, &linux_install_dir(exe), log, version),
        )
        .map_err(|e| e.to_string())?;
        std::process::Command::new("sh")
            .arg(&script)
            // Not the app folder: install.sh deletes and rebuilds it, and a
            // shell standing in a deleted folder breaks the copy.
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            // Its own process group: it outlives this app.
            .process_group(0)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[allow(unreachable_code)]
    Err("linux_only".into())
}

/// The store page that updates this copy when the app can't.
pub fn listing_url(channel: Channel) -> Option<String> {
    match channel {
        Channel::Play | Channel::AndroidOther => {
            Some(format!("https://play.google.com/store/apps/details?id={}", crate::store::APP_ID))
        }
        Channel::MsStore => Some(format!("ms-windows-store://pdp/?ProductId={MS_STORE_PRODUCT_ID}")),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Google Play (Android): the activity does the work; the UI thread asks.

/// Ask the activity (`MakepadActivity.kumkajAppUpdate`). Empty off Android.
pub fn play(cmd: &str) -> String {
    #[cfg(target_os = "android")]
    unsafe {
        return makepad_widgets::makepad_platform::os::linux::android::android_jni::to_java_app_update(cmd);
    }
    #[allow(unreachable_code)]
    {
        let _ = cmd;
        String::new()
    }
}

/// What Play's answer means for the status. `None`: keep waiting
/// (`checking`, `idle`), or Play failed and the update file decides.
pub fn play_answer(answer: &str) -> Option<PlayNews> {
    let (head, tail) = answer.split_once(':').unwrap_or((answer, ""));
    Some(match head {
        "none" => PlayNews::UpToDate,
        "available" => PlayNews::Available,
        "listing" => PlayNews::Listing,
        "downloading" => PlayNews::Downloading(tail.parse::<u8>().unwrap_or(0).min(100)),
        "downloaded" => PlayNews::Downloaded,
        "installing" => PlayNews::Installing,
        "canceled" => PlayNews::Canceled,
        "error" => PlayNews::Error,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayNews {
    UpToDate,
    Available,
    /// Play has one but won't run it inside the app: its listing can.
    Listing,
    Downloading(u8),
    Downloaded,
    Installing,
    Canceled,
    Error,
}

// ---------------------------------------------------------------------------
// Microsoft Store (Windows, MSIX)

#[cfg(target_os = "windows")]
pub mod ms_store {
    //! `Windows.Services.Store.StoreContext` on a worker thread (WinRT's
    //! blocking `join` must not wait on the UI thread's apartment). Only
    //! the silent calls are used: no Store dialog without a window to own
    //! it. When Windows won't do it silently, the app opens the Store page.
    use super::Release;
    use windows_collections::{IIterable, IVectorView};
    use windows::Services::Store::{StoreContext, StorePackageUpdate, StorePackageUpdateState};
    use windows::core::Interface;

    fn updates(ctx: &StoreContext) -> windows::core::Result<IVectorView<StorePackageUpdate>> {
        ctx.GetAppAndOptionalStorePackageUpdatesAsync()?.join()
    }

    /// Whether the Store has a newer package for this app.
    pub fn check() -> Result<Option<(String, Option<Release>)>, String> {
        let run = || -> windows::core::Result<bool> {
            let ctx = StoreContext::GetDefault()?;
            Ok(updates(&ctx)?.Size()? > 0)
        };
        match run() {
            Ok(true) => Ok(Some((String::new(), None))),
            Ok(false) => Ok(None),
            Err(e) => Err(super::store_error_code(e.code().0, &e.message())),
        }
    }

    fn ok(state: StorePackageUpdateState) -> bool {
        state == StorePackageUpdateState::Completed
    }

    /// Download in the background, without installing (nothing closes).
    pub fn download() -> Result<(), &'static str> {
        let run = || -> windows::core::Result<bool> {
            let ctx = StoreContext::GetDefault()?;
            if !ctx.CanSilentlyDownloadStorePackageUpdates()? {
                return Ok(false);
            }
            let list = updates(&ctx)?;
            if list.Size()? == 0 {
                return Ok(false);
            }
            let it: IIterable<StorePackageUpdate> = list.cast()?;
            let res = ctx.TrySilentDownloadStorePackageUpdatesAsync(&it)?.join()?;
            Ok(ok(res.OverallState()?))
        };
        match run() {
            Ok(true) => Ok(()),
            Ok(false) => Err("upd_err_store"),
            Err(e) => {
                crate::diag::warn(crate::diag::Cat::System, "store_download", e.message().to_string());
                Err("upd_err_store")
            }
        }
    }

    /// Install what was downloaded: Windows closes the app to do it (and
    /// starts it again, `RegisterApplicationRestart`).
    pub fn install() -> Result<(), &'static str> {
        let run = || -> windows::core::Result<bool> {
            let ctx = StoreContext::GetDefault()?;
            let list = updates(&ctx)?;
            if list.Size()? == 0 {
                return Ok(false);
            }
            let it: IIterable<StorePackageUpdate> = list.cast()?;
            let res = ctx.TrySilentDownloadAndInstallStorePackageUpdatesAsync(&it)?.join()?;
            Ok(ok(res.OverallState()?))
        };
        match run() {
            Ok(true) => Ok(()),
            Ok(false) => Err("upd_err_store"),
            Err(e) => {
                crate::diag::warn(crate::diag::Cat::System, "store_install", e.message().to_string());
                Err("upd_err_store")
            }
        }
    }
}

/// Microsoft Store: put in the downloaded update (Windows closes and
/// reopens the app). On a worker; a failure goes back to Ready with the
/// Store page as the way.
pub fn begin_store_install() -> bool {
    #[cfg(target_os = "windows")]
    {
        if BUSY.swap(true, Ordering::SeqCst) {
            return false;
        }
        register_restart();
        update_status(|s| s.phase = Phase::Installing);
        std::thread::spawn(|| {
            if let Err(key) = ms_store::install() {
                update_status(|s| {
                    s.phase = Phase::Failed(key);
                    s.open_listing = true;
                });
            }
            BUSY.store(false, Ordering::SeqCst);
        });
        return true;
    }
    #[allow(unreachable_code)]
    false
}

/// Ask Windows to start the app again after an update closes it.
#[cfg(target_os = "windows")]
fn register_restart() {
    use windows_sys::Win32::System::Recovery::RegisterApplicationRestart;
    let args: Vec<u16> = "".encode_utf16().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated (empty) command line; flags 0.
    unsafe {
        RegisterApplicationRestart(args.as_ptr(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("1.0.13", "1.0.12"));
        assert!(is_newer("1.1", "1.0.99"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(!is_newer("1.0.12", "1.0.12"));
        assert!(!is_newer("1.0.9", "1.0.12"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(is_newer("1.0.10", "1.0.9"), "10 > 9 as numbers, not text");
        assert!(!is_newer("abc", "1.0.0"));
        assert!(!is_newer("1.0.13", "x"));
        assert_eq!(parse_version("1.0.13-beta"), Some(vec![1, 0, 13]));
    }

    // A test key pair (not the real one): made with
    // `openssl genpkey -algorithm ed25519`.
    fn test_key() -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[7u8; 32])
    }

    fn sign(body: &[u8]) -> (String, String) {
        use base64::Engine;
        use ed25519_dalek::Signer;
        let b64 = base64::engine::general_purpose::STANDARD;
        let k = test_key();
        (b64.encode(k.sign(body).to_bytes()), b64.encode(k.verifying_key().to_bytes()))
    }

    fn manifest(version: &str) -> Vec<u8> {
        format!(
            r#"{{"app":"com.khaynjo","published":"2027-01-05T10:00:00Z","latest":{{
              "msi":{{"version":"{version}","url":"https://khaynjo.com/updates/{version}/Khaynjo-{version}.msi","sha256":"{}","size":1000}},
              "linux":{{"version":"{version}","url":"https://khaynjo.com/updates/{version}/khaynjo-linux.tar.gz","sha256":"{}","size":1000}},
              "android":{{"version":"{version}"}},
              "msstore":{{"version":"{version}"}}}}}}"#,
            "a".repeat(64),
            "b".repeat(64)
        )
        .into_bytes()
    }

    #[test]
    fn a_signed_newer_release_is_offered() {
        let body = manifest("1.0.99");
        let (sig, key) = sign(&body);
        let got = offer_from(&body, &sig, &key, "com.khaynjo", Channel::Msi, "1.0.12").unwrap().unwrap();
        assert_eq!(got.version, "1.0.99");
        assert!(got.url.ends_with(".msi"));
        let got = offer_from(&body, &sig, &key, "com.khaynjo", Channel::Linux, "1.0.12").unwrap().unwrap();
        assert!(got.url.ends_with(".tar.gz"));
        let got = offer_from(&body, &sig, &key, "com.khaynjo", Channel::AndroidOther, "1.0.12").unwrap().unwrap();
        assert_eq!(got.version, "1.0.99");
    }

    #[test]
    fn same_or_older_is_not_offered() {
        let body = manifest("1.0.12");
        let (sig, key) = sign(&body);
        assert_eq!(offer_from(&body, &sig, &key, "com.khaynjo", Channel::Msi, "1.0.12").unwrap(), None);
        assert_eq!(offer_from(&body, &sig, &key, "com.khaynjo", Channel::Msi, "1.0.13").unwrap(), None);
    }

    #[test]
    fn a_changed_file_or_wrong_key_is_refused() {
        let body = manifest("1.0.99");
        let (sig, key) = sign(&body);
        let mut tampered = body.clone();
        let at = tampered.iter().position(|&b| b == b'a').unwrap();
        tampered[at] = b'c';
        assert!(offer_from(&tampered, &sig, &key, "com.khaynjo", Channel::Msi, "1.0.12").is_err());
        // The real key did not sign it.
        assert!(offer_from(&body, &sig, UPDATE_PUBLIC_KEY, "com.khaynjo", Channel::Msi, "1.0.12").is_err());
        assert!(offer_from(&body, "not base64!", &key, "com.khaynjo", Channel::Msi, "1.0.12").is_err());
    }

    #[test]
    fn another_apps_file_is_refused() {
        let body = manifest("1.0.99");
        let (sig, key) = sign(&body);
        assert!(offer_from(&body, &sig, &key, "com.khaynjo.debug", Channel::Msi, "1.0.12").is_err());
    }

    #[test]
    fn a_package_without_https_or_hash_is_refused() {
        let body = br#"{"app":"com.khaynjo","latest":{"msi":{"version":"9.0.0","url":"http://khaynjo.com/x.msi","sha256":"aa","size":5}}}"#;
        let (sig, key) = sign(body);
        assert!(offer_from(body, &sig, &key, "com.khaynjo", Channel::Msi, "1.0.12").is_err());
    }

    #[test]
    fn the_built_in_key_is_a_real_key() {
        use base64::Engine;
        let raw = base64::engine::general_purpose::STANDARD.decode(UPDATE_PUBLIC_KEY).unwrap();
        let raw: [u8; 32] = raw.try_into().unwrap();
        assert!(ed25519_dalek::VerifyingKey::from_bytes(&raw).is_ok());
    }

    #[test]
    fn an_openssl_signature_checks() {
        // Signed on the owner's computer with the real private key
        // (`openssl pkeyutl -sign -rawin`) over the five bytes "test\n".
        let sig = "2LoF7NwuKp/vxz4NnsomzmJdjF3wMzGdhmH6mfg1zzJ6la8hr1THD6VrS95JLrbnhyQn5CbgYCzH1OWMqHldDw==";
        assert!(verify_signature(b"test\n", sig, UPDATE_PUBLIC_KEY).is_ok());
        assert!(verify_signature(b"test", sig, UPDATE_PUBLIC_KEY).is_err());
    }

    #[test]
    fn download_checks_size_and_hash() {
        let dir = crate::test_dirs::run_root().join("upd-download");
        let _ = std::fs::remove_dir_all(&dir);
        // A tiny local HTTP server for one file.
        let body = b"hello package".to_vec();
        let sum = hex::encode(Sha256::digest(&body));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        std::thread::spawn(move || {
            for _ in 0..3 {
                if let Ok((mut s, _)) = listener.accept() {
                    let mut req = [0u8; 1024];
                    let _ = s.read(&mut req);
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", served.len());
                    let _ = s.write_all(head.as_bytes());
                    let _ = s.write_all(&served);
                }
            }
        });
        let url = format!("http://127.0.0.1:{port}/Khaynjo-9.9.9.msi");
        let good = Release { version: "9.9.9".into(), url: url.clone(), sha256: sum.clone(), size: body.len() as u64 };
        let mut seen = Vec::new();
        let file = download_to(&good, &dir, |p| seen.push(p)).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), body);
        assert_eq!(seen.last(), Some(&100));
        assert_eq!(file.file_name().unwrap(), "Khaynjo-9.9.9.msi");
        std::fs::remove_file(&file).unwrap();
        let bad = Release { sha256: "0".repeat(64), ..good.clone() };
        assert!(download_to(&bad, &dir, |_| {}).is_err());
        assert!(!dir.join("Khaynjo-9.9.9.msi").exists(), "a package that does not check is never kept");
        let short = Release { size: 3, ..good };
        assert!(download_to(&short, &dir, |_| {}).is_err());
        assert!(!dir.join("Khaynjo-9.9.9.msi.part").exists(), "a cut-off download leaves nothing behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn later_holds_for_a_day_for_that_version_only() {
        let now = chrono::Local::now();
        let p = Prefs {
            last_check: String::new(),
            later_version: "1.0.13".into(),
            later_until: (now + chrono::Duration::hours(5)).to_rfc3339(),
        };
        assert!(later_active(&p, "1.0.13", now));
        assert!(!later_active(&p, "1.0.14", now));
        assert!(!later_active(&p, "1.0.13", now + chrono::Duration::hours(6)));
        assert!(check_due(&p, now));
        let checked = Prefs { last_check: now.to_rfc3339(), ..p };
        assert!(!check_due(&checked, now + chrono::Duration::hours(1)));
        assert!(check_due(&checked, now + chrono::Duration::hours(13)));
    }

    #[test]
    fn scripts_wait_install_and_reopen() {
        let s = msi_script(
            4242,
            Path::new(r"C:\Users\a b\AppData\Roaming\com.khaynjo\updates\Khaynjo-1.0.13.msi"),
            Path::new(r"C:\Users\a b\AppData\Local\Programs\Khaynjo\kumkaj-khaynjo.exe"),
            Path::new(r"C:\x\install.log"),
            "1.0.13",
        );
        assert!(s.contains("PID eq 4242"));
        assert!(s.contains(r#"msiexec /i "C:\Users\a b\AppData\Roaming\com.khaynjo\updates\Khaynjo-1.0.13.msi" /passive"#));
        let wait = s.find("goto wait").unwrap();
        let install = s.find("msiexec").unwrap();
        let start = s.find("start \"\"").unwrap();
        assert!(wait < install && install < start);
        assert!(s.contains("GEQ 180 goto gaveup"));
        let good = s.find(":good").unwrap();
        assert!(s.find("msiexec /fa").unwrap() < good);
        assert!(s.find("del /q").unwrap() > good);
        assert!(s.contains("set rc=missing_exe"));
        assert!(s.contains("echo %rc% 1.0.13"));
        // A failed or closed installer: wait for Windows to finish first.
        let gave = s.find("Global\\_MSIExecute").unwrap();
        assert!(gave > s.find("set rc=%ERRORLEVEL%").unwrap() && gave < s.find(":check").unwrap());
        assert!(s.contains(r#"install-result.txt" echo %rc%"#));
        let l = linux_script(
            77,
            Path::new("/home/x/.local/share/com.khaynjo/updates/khaynjo-linux-1.0.13.tar.gz"),
            Path::new("/home/x/.local/share/com.khaynjo/updates/unpacked"),
            Path::new("/home/x/.local/lib/kumkaj-khaynjo"),
            Path::new("/tmp/it's.log"),
            "1.0.13",
        );
        assert!(l.contains("while kill -0 77"));
        assert!(l.contains("'/tmp/it'\\''s.log'"));
        assert!(l.contains("exec '/home/x/.local/lib/kumkaj-khaynjo/run.sh'"));
    }


    /// Runs the real Linux script: a good package replaces the copy, a
    /// package whose install fails half way leaves the old copy working.
    #[cfg(all(unix, not(target_os = "android")))]
    #[test]
    fn linux_script_installs_or_puts_the_old_copy_back() {
        use std::fs;
        let root = crate::test_dirs::run_root().join("upd-linux-script");
        let _ = fs::remove_dir_all(&root);
        let install = root.join("lib/kumkaj-khaynjo");
        let upd = root.join("updates");
        fs::create_dir_all(install.join("bin")).unwrap();
        fs::create_dir_all(&upd).unwrap();
        let opened = root.join("opened.txt");
        let write_copy = |tag: &str| {
            fs::write(install.join("bin/app"), tag).unwrap();
            fs::write(
                install.join("run.sh"),
                format!("#!/bin/sh\necho \"$(cat '{}/bin/app')\" > '{}'\n", install.display(), opened.display()),
            )
            .unwrap();
        };
        let make_package = |tag: &str, fail: bool| {
            let pkg = root.join("pkgsrc/khaynjo-linux");
            let _ = fs::remove_dir_all(root.join("pkgsrc"));
            fs::create_dir_all(&pkg).unwrap();
            fs::write(pkg.join("install-manifest.env"), "").unwrap();
            let body = if fail {
                // Like install-linux.sh: the old folder goes first, then the copy fails.
                format!("#!/bin/sh\nrm -rf '{i}'\nmkdir -p '{i}/bin'\nexit 3\n", i = install.display())
            } else {
                format!(
                    "#!/bin/sh\nrm -rf '{i}'\nmkdir -p '{i}/bin'\necho {tag} > '{i}/bin/app'\n\
                     printf '#!/bin/sh\\necho \"$(cat %s/bin/app)\" > %s\\n' '{i}' '{o}' > '{i}/run.sh'\nchmod +x '{i}/run.sh'\n",
                    i = install.display(),
                    o = opened.display()
                )
            };
            fs::write(pkg.join("install.sh"), body).unwrap();
            std::process::Command::new("chmod").arg("+x").arg(pkg.join("install.sh")).status().unwrap();
            let tarball = upd.join("pkg.tar.gz");
            let st = std::process::Command::new("tar")
                .arg("-C")
                .arg(root.join("pkgsrc"))
                .args(["-czf"])
                .arg(&tarball)
                .arg("khaynjo-linux")
                .status()
                .unwrap();
            assert!(st.success());
            tarball
        };
        let run = |tarball: &Path| {
            let _ = fs::remove_file(&opened);
            let mut gone = std::process::Command::new("true").spawn().unwrap();
            let pid = gone.id();
            gone.wait().unwrap();
            let log = upd.join("install.log");
            let script = upd.join("install-update.sh");
            fs::write(&script, linux_script(pid, tarball, &upd.join("unpacked"), &install, &log, "99.0.0")).unwrap();
            let st = std::process::Command::new("sh").arg(&script).current_dir(&install).status().unwrap();
            assert!(st.success());
            (fs::read_to_string(&opened).unwrap_or_default(), fs::read_to_string(&log).unwrap_or_default())
        };
        write_copy("old");
        std::process::Command::new("chmod").arg("+x").arg(install.join("run.sh")).status().unwrap();

        let (opened_with, log) = run(&make_package("new", false));
        assert_eq!(opened_with.trim(), "new", "{log}");
        assert!(log.contains("ok=1"), "{log}");
        assert_eq!(take_install_result(&root), Some(InstallNote { ok: true, version: "99.0.0".into() }));
        assert_eq!(take_install_result(&root), None);

        let (opened_with, log) = run(&make_package("broken", true));
        assert_eq!(opened_with.trim(), "new", "{log}");
        assert!(log.contains("putting the previous copy back"), "{log}");
        assert_eq!(take_install_result(&root), Some(InstallNote { ok: false, version: "99.0.0".into() }));
        assert!(!upd.join("unpacked").exists() && !upd.join("unpacked-previous").exists());
        let _ = fs::remove_dir_all(&root);
    }
    /// One tiny server that answers every request with `status`.
    fn answering(status: &'static str) -> String {
        use std::io::Write;
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming().take(4) {
                let Ok(mut s) = s else { continue };
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot here.");
            }
        });
        format!("http://{addr}/updates/latest.json")
    }

    #[test]
    fn only_a_failed_connection_is_called_an_internet_problem() {
        let key = |url: &str| check_error_key(&look_up(url, Channel::Linux).unwrap_err());
        // The site answered: no file, or a server error. The internet works.
        assert_eq!(key(&answering("404 Not Found")), "upd_err_unavailable");
        assert_eq!(key(&answering("500 Internal Server Error")), "upd_err_unavailable");
        assert_eq!(key(&answering("503 Service Unavailable")), "upd_err_unavailable");
        // Nothing listening (as when offline): the internet is to blame.
        let closed = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap()
        };
        assert_eq!(key(&format!("http://{closed}/updates/latest.json")), "upd_err_check");
        // A name that can't be looked up (no network, no DNS).
        assert_eq!(key("http://khaynjo-update-test.invalid/updates/latest.json"), "upd_err_check");
        // The Microsoft Store: a copy it doesn't know vs. no connection.
        let store = |h: u32| check_error_key(&store_error_code(h as i32, "x"));
        assert_eq!(store(0x803F_6107), "upd_err_unavailable");
        assert_eq!(store(0x8000_4005), "upd_err_unavailable");
        assert_eq!(store(0x8007_2EE7), "upd_err_check");
        assert_eq!(store(0x8007_2EFD), "upd_err_check");
        assert_eq!(store(0x8024_401C), "upd_err_check");
    }

    #[test]
    fn an_untrusted_file_is_not_called_an_internet_problem() {
        assert_eq!(check_error_key("signature_mismatch"), "upd_err_untrusted");
        assert_eq!(check_error_key("manifest_app=com.other"), "upd_err_untrusted");
        assert_eq!(check_error_key("package_not_https"), "upd_err_untrusted");
        assert_eq!(check_error_key("net:Network Error: timed out"), "upd_err_check");
        assert_eq!(check_error_key("http_status=404"), "upd_err_unavailable");
        assert_eq!(check_error_key("store:0x803F6107 not published"), "upd_err_unavailable");
    }

    #[test]
    fn install_notes_read_right_and_go() {
        let root = crate::test_dirs::run_root().join("upd-notes");
        let d = downloads_dir(&root);
        std::fs::create_dir_all(&d).unwrap();
        let note = |text: &str| {
            std::fs::write(d.join("install-result.txt"), text).unwrap();
            take_install_result(&root)
        };
        assert_eq!(note("0 99.1.0\r\n"), Some(InstallNote { ok: true, version: "99.1.0".into() }));
        assert_eq!(note("1602 99.1.0"), Some(InstallNote { ok: false, version: "99.1.0".into() }));
        assert_eq!(note("timeout 99.1.0").map(|n| n.ok), Some(false));
        // The installer finished after all: this app already is that version.
        assert_eq!(note(&format!("1603 {CURRENT_VERSION}")).map(|n| n.ok), Some(true));
        assert_eq!(take_install_result(&root), None);
        // Half downloads from an earlier run go; a newer package stays, one
        // this app already is goes (its install finished late).
        std::fs::write(d.join("Khaynjo-99.0.0.msi.part"), b"half").unwrap();
        std::fs::write(d.join("Khaynjo-99.0.0.msi"), b"whole").unwrap();
        std::fs::write(d.join(format!("Khaynjo-{CURRENT_VERSION}.msi")), b"done").unwrap();
        std::fs::write(d.join("install.log"), b"log").unwrap();
        remove_partial_downloads(&root);
        assert!(!d.join("Khaynjo-99.0.0.msi.part").exists() && d.join("Khaynjo-99.0.0.msi").exists());
        assert!(!d.join(format!("Khaynjo-{CURRENT_VERSION}.msi")).exists() && d.join("install.log").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn before_update_copies_go_by_age_and_the_new_one_stays() {
        use std::time::{Duration, SystemTime};
        let dir = crate::test_dirs::run_root().join("upd-prune");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let t0 = SystemTime::now() - Duration::from_secs(3600);
        let make = |name: &str, mins: u64| {
            let p = dir.join(name);
            std::fs::write(&p, b"x").unwrap();
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(t0 + Duration::from_secs(mins * 60)).unwrap();
            p
        };
        make("before-update-1.0.7-20261201-100000.sqlite3", 1);
        make("before-update-1.0.8-20261202-100000.sqlite3", 2);
        let nine = make("before-update-1.0.9-20261203-100000.sqlite3", 3);
        // Newest, but its name sorts first.
        let ten = make("before-update-1.0.10-20261204-100000.sqlite3", 4);
        make("auto-20261204.sqlite3", 0);
        prune_before_update_copies(&dir, &ten, 3);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert!(ten.exists() && nine.exists());
        assert_eq!(
            left,
            [
                "auto-20261204.sqlite3",
                "before-update-1.0.10-20261204-100000.sqlite3",
                "before-update-1.0.8-20261202-100000.sqlite3",
                "before-update-1.0.9-20261203-100000.sqlite3"
            ]
        );
        // The copy just made stays even when its clock reads oldest.
        let odd = make("before-update-1.0.11-20261205-100000.sqlite3", 0);
        prune_before_update_copies(&dir, &odd, 3);
        assert!(odd.exists() && ten.exists() && nine.exists());
        assert!(!dir.join("before-update-1.0.8-20261202-100000.sqlite3").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn package_versions_read_from_names() {
        assert_eq!(version_in_name("Khaynjo-1.0.13.msi").as_deref(), Some("1.0.13"));
        assert_eq!(version_in_name("KhaynjoDev-1.0.10.msi").as_deref(), Some("1.0.10"));
        assert_eq!(version_in_name("khaynjo-linux-1.0.13-x86_64.tar.gz").as_deref(), Some("1.0.13"));
        assert_eq!(version_in_name("khaynjo-update"), None);
    }

    #[test]
    fn play_answers_read_right() {
        assert_eq!(play_answer("available:12"), Some(PlayNews::Available));
        assert_eq!(play_answer("downloading:42"), Some(PlayNews::Downloading(42)));
        assert_eq!(play_answer("downloaded"), Some(PlayNews::Downloaded));
        assert_eq!(play_answer("error:ApiException"), Some(PlayNews::Error));
        assert_eq!(play_answer("checking"), None);
        assert_eq!(play_answer(""), None);
    }

    #[test]
    fn linux_install_dir_follows_the_installed_copy() {
        let root = crate::test_dirs::run_root().join("upd-install");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("install-manifest.env"), "").unwrap();
        assert_eq!(linux_install_dir(&root.join("bin/kumkaj-khaynjo")), root);
        let _ = std::fs::remove_dir_all(&root);
        assert!(linux_install_dir(Path::new("/opt/elsewhere/kumkaj-khaynjo")).ends_with(".local/lib/kumkaj-khaynjo"));
    }
}
