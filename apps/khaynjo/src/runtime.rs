fn app_state() -> &'static Mutex<AppState> {
    static STATE: OnceLock<Mutex<AppState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(AppState::boot()))
}

/// Locale string with the lock released before return.
///
/// Never write `set_status(cx, app_state().lock().unwrap().t(...))` — the
/// temporary MutexGuard lives for the whole statement, so `set_status` (which
/// locks again) deadlocks the UI thread. gdb: Bill place tap →
/// `match_event` → `set_status` → `set_status_line_only` stuck on
/// `app_state::STATE` (2026-11-03).
fn app_t(key: &str) -> String {
    app_state().lock().unwrap().t(key)
}

/// A message in the person's language, with its English, the lock released
/// before return (same rule as `app_t`: never under a live guard).
fn app_shown(msg: &str) -> locale::Shown {
    let lang = app_state().lock().unwrap().locale.language.clone();
    locale::shown_message(&lang, msg)
}

/// Pending desktop window restore. Applied at Startup via `configure_window`,
/// then re-checked on the first `WindowGeomChange` (Windows sometimes creates
/// with the DSL default and ignores create_inner_size until a post-create resize).
fn pending_window_geom() -> &'static Mutex<Option<store::WindowGeomPrefs>> {
    static PENDING: OnceLock<Mutex<Option<store::WindowGeomPrefs>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(None))
}

/// Edge-swipe tracking: left edge → back, right edge → forward.
#[derive(Clone, Copy)]
enum SwipeNav {
    Back,
    Forward,
}

fn swipe_origin() -> &'static Mutex<Option<(u64, DVec2, SwipeNav)>> {
    static ORIGIN: OnceLock<Mutex<Option<(u64, DVec2, SwipeNav)>>> = OnceLock::new();
    ORIGIN.get_or_init(|| Mutex::new(None))
}

/// Desktop mouse/trackpad edge swipe (Makepad has no Event::FingerUp at app level).
fn mouse_swipe_origin() -> &'static Mutex<Option<(DVec2, SwipeNav)>> {
    static ORIGIN: OnceLock<Mutex<Option<(DVec2, SwipeNav)>>> = OnceLock::new();
    ORIGIN.get_or_init(|| Mutex::new(None))
}

/// Dragging the rail/main split: stores grab offset (pointer x − rail width).
/// "Find the shop's server" runs on a worker thread; its answer waits here
/// until the UI wakes (`Event::Signal`).
fn discovery_result() -> &'static Mutex<Option<Vec<net::FoundServer>>> {
    static SLOT: OnceLock<Mutex<Option<Vec<net::FoundServer>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Windows firewall for the LAN listener: checked and opened on worker
/// threads (`netsh`, the admin prompt), read by `sync_chrome`.
#[derive(Default)]
struct FirewallState {
    /// None = not checked yet; Some(false) = phones are blocked.
    open: Option<bool>,
    /// Waiting for the check or for the admin prompt.
    busy: bool,
    /// Why the last attempt failed.
    note: String,
    /// The UI has not shown the latest answer yet.
    fresh: bool,
}

fn firewall_state() -> &'static Mutex<FirewallState> {
    static SLOT: OnceLock<Mutex<FirewallState>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(FirewallState::default()))
}

/// Run `job` (check or open) off the UI thread and wake the UI with its answer.
fn firewall_job(job: fn() -> Result<bool, String>) {
    {
        let mut fw = firewall_state().lock().unwrap();
        if fw.busy {
            return;
        }
        fw.busy = true;
    }
    let _ = std::thread::Builder::new()
        .name("khaynjo-firewall".into())
        .spawn(move || {
            let answer = job();
            {
                let mut fw = firewall_state().lock().unwrap();
                fw.busy = false;
                fw.fresh = true;
                match answer {
                    Ok(open) => {
                        fw.open = Some(open);
                        fw.note.clear();
                    }
                    Err(e) => fw.note = e,
                }
            }
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// A device's one-off talk with the Server (pairing, signing in) runs on a
/// thread; its answer waits here until the UI wakes.
enum LanOnce {
    /// HTTP pair reply — books apply continues on a worker (`PairApplied`).
    /// The `u64` is this Pair now attempt so a late reply cannot apply over Cancel
    /// or a newer tap.
    Paired(
        u64,
        Box<Result<(net::Link, net::SyncSnapshot), net::LanError>>,
    ),
    /// Snapshot written off the UI thread (venue label for the status line).
    PairApplied(u64, Result<String, String>),
    /// Books reloaded off the UI thread; the screen may paint Lock.
    PairBooksReady(u64, Result<String, String>),
    /// Cancel, or this attempt was replaced. The UI ignores a stale id.
    PairCancelled(u64),
    SignIn {
        staff_id: Option<String>,
        pin: String,
        reply: Box<Result<net::LoginOk, net::LanError>>,
    },
}

fn lan_once() -> &'static Mutex<Option<LanOnce>> {
    static SLOT: OnceLock<Mutex<Option<LanOnce>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Firebase Auth + cloud `/v1/me` off the UI thread: the answers to the lock
/// screen's own requests (`deliver_cloud_auth_answer`). A catch-up's line has
/// a slot of its own (`post_cloud_sync_note`): sharing this one, it could
/// take the place of a sign-in answer not yet taken.
enum CloudOnce {
    /// A sign-in, with the ticket it was started with.
    Continue(
        CloudSignInTicket,
        Box<Result<cloud_api::CloudBootstrap, String>>,
    ),
    Forgot(Result<(), String>),
    /// An SMS code was asked for this phone: the session it belongs to.
    PhoneCode(String, Result<String, String>),
}

/// The SMS code session the phone sign-in waits on (`cloud_auth_inapp`):
/// set when a code is sent, taken when it is verified.
fn cloud_phone_session() -> &'static Mutex<Option<String>> {
    static SLOT: Mutex<Option<String>> = Mutex::new(None);
    &SLOT
}

/// Set by Cancel: a browser sign-in (Google / Microsoft / GitHub) stops
/// waiting for the provider's answer.
fn cloud_idp_cancel() -> &'static std::sync::atomic::AtomicBool {
    static FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &FLAG
}

fn cloud_once() -> &'static Mutex<Option<CloudOnce>> {
    static SLOT: OnceLock<Mutex<Option<CloudOnce>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// A bilateral catch-up, a cloud restore or a cloud delete finished: its line
/// for the status bar.
fn cloud_sync_note() -> &'static Mutex<Option<Result<String, String>>> {
    static SLOT: Mutex<Option<Result<String, String>>> = Mutex::new(None);
    &SLOT
}

/// Hand a catch-up's line to the UI (`take_cloud_answers`).
fn post_cloud_sync_note(note: Result<String, String>) {
    *cloud_sync_note().lock().unwrap() = Some(note);
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

/// The lock screen's cloud request (a sign-in or a reset e-mail) the screen
/// waits for: its number, or 0 when none — answered or cancelled. While it
/// is not 0 the screen shows the request's progress and Cancel.
fn cloud_auth_waiting() -> &'static std::sync::atomic::AtomicU64 {
    static WAITING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    &WAITING
}

fn cloud_auth_busy() -> bool {
    cloud_auth_waiting().load(std::sync::atomic::Ordering::SeqCst) != 0
}

/// A new lock-screen cloud request: its number, from now on the one waited
/// for.
fn begin_cloud_auth_request() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    cloud_auth_waiting().store(n, std::sync::atomic::Ordering::SeqCst);
    n
}

/// Request `n` was answered. The answer goes to the UI only while the
/// screen still waits for `n` (it then waits no more): a cancelled or older
/// request's answer stops here — it never takes the place of a newer one's,
/// nor ends the newer one's wait.
fn deliver_cloud_auth_answer(n: u64, answer: CloudOnce) {
    let mut slot = cloud_once().lock().unwrap();
    let ordering = std::sync::atomic::Ordering::SeqCst;
    if cloud_auth_waiting().compare_exchange(n, 0, ordering, ordering).is_ok() {
        *slot = Some(answer);
        drop(slot);
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    }
}

fn cloud_auth_progress() -> &'static Mutex<String> {
    static SLOT: OnceLock<Mutex<String>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(String::new()))
}

/// Continuous cloud sync: books path + whether the loop thread is running.
/// Interval keeps the writer lease alive (cloud lease TTL ≈ 90s).
fn cloud_sync_loop_target() -> &'static Mutex<(Option<PathBuf>, bool)> {
    static SLOT: OnceLock<Mutex<(Option<PathBuf>, bool)>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new((None, false)))
}

fn cloud_sync_wake_now() -> &'static std::sync::atomic::AtomicBool {
    static WAKE: OnceLock<std::sync::atomic::AtomicBool> = OnceLock::new();
    WAKE.get_or_init(|| std::sync::atomic::AtomicBool::new(false))
}

const CLOUD_SYNC_INTERVAL_SECS: u64 = 20;

/// A shop the cloud will not sync (no plan, ended, support only, only
/// fetchable, or kept under another account) is asked again every quarter of
/// an hour, not every 20 seconds.
/// Another shop being opened or a forced catch-up cuts any wait short.
const CLOUD_SYNC_NOT_ENTITLED_SECS: u64 = 900;

/// Keep a long-lived sync loop while this install has a cloud session.
/// Push/pull + lease renew every ~20s (not only on UI Signals).
///
/// Never for a Client's cache of the shop's books: the loop stays pointed
/// away (item 46). Checked by path alone — some callers hold `app_state()`.
fn ensure_cloud_sync_loop(db_path: PathBuf) {
    if local_servers::is_client_books(&db_path) {
        retarget_cloud_sync_loop(None);
        return;
    }
    retarget_cloud_sync_loop(Some(db_path));
    let mut slot = cloud_sync_loop_target().lock().unwrap();
    if slot.1 {
        return;
    }
    slot.1 = true;
    let _ = std::thread::Builder::new()
        .name("khaynjo-cloud-sync".into())
        .spawn(|| loop {
            let path = cloud_sync_loop_target().lock().unwrap().0.clone();
            let mut wait = CLOUD_SYNC_INTERVAL_SECS;
            let later = path.is_some_and(|path| match run_cloud_sync_round(&path) {
                Ok(later) => later,
                Err(e) => {
                    // Offline is normal for a till; the line says the last
                    // round did not get through, and the loop tries again.
                    // (Not for a shop signed out while the round ran.)
                    if cloud_auth::load_session(&path).is_some() {
                        remember_cloud_sync_line(&path, e);
                    }
                    false
                }
            });
            cloud_sync_asks_later().store(later, std::sync::atomic::Ordering::SeqCst);
            if later {
                wait = CLOUD_SYNC_NOT_ENTITLED_SECS;
            }
            // Sleep in 1s slices so `force` / wake can shorten the wait.
            for _ in 0..wait {
                if cloud_sync_wake_now().swap(false, std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
}

/// What the last sync round found for one shop's books, with its clock time:
/// Settings → Khaynjo account keeps it under the account line. The status
/// toast goes away; this stays until the next round. Kept with the books
/// path, so another shop opened on this device never shows it.
fn cloud_sync_line() -> &'static Mutex<Option<(PathBuf, String)>> {
    static LINE: OnceLock<Mutex<Option<(PathBuf, String)>>> = OnceLock::new();
    LINE.get_or_init(|| Mutex::new(None))
}

/// Bumped each time the loop writes the line; the UI repaints an open
/// Settings → Khaynjo account when it moved (`cloud_sync_line_moved`).
static CLOUD_SYNC_LINE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn remember_cloud_sync_line(path: &Path, what: String) {
    let at = chrono::Local::now().format("%H:%M");
    *cloud_sync_line().lock().unwrap() = Some((path.to_path_buf(), format!("{at} · {what}")));
    CLOUD_SYNC_LINE_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

/// Whether the shop's cloud is paid and until when (`cloud_sync::plan_line`),
/// with when it was read: Settings → Khaynjo account shows it above the sync
/// line. Read from the cloud at most hourly, after a round that synced.
/// The plan line first, then the usage notices (`cloud_sync::usage_lines`).
type PlanLineSlot = Mutex<Option<(PathBuf, Vec<String>, std::time::Instant)>>;

fn cloud_plan_line() -> &'static PlanLineSlot {
    static LINE: OnceLock<PlanLineSlot> = OnceLock::new();
    LINE.get_or_init(|| Mutex::new(None))
}

const CLOUD_PLAN_READ_SECS: u64 = 3600;

/// After a round that synced: read this shop's plan when it was not read in
/// the last hour (or was read for another shop). A failed read keeps what
/// was there; it is not a sync failure.
fn refresh_cloud_plan_line(path: &Path, store: &Store, id_token: &str) {
    let fresh = cloud_plan_line()
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|(p, _, at)| p == path && at.elapsed() < Duration::from_secs(CLOUD_PLAN_READ_SECS));
    if fresh {
        return;
    }
    let Ok(books_id) = store.books_id() else { return };
    match cloud_api::sync_status(id_token, &books_id) {
        Ok(status) => {
            let mut line: Vec<String> = cloud_sync::plan_line(status.entitlement.as_ref()).into_iter().collect();
            line.extend(cloud_sync::usage_lines(status.usage.as_ref()));
            *cloud_plan_line().lock().unwrap() = Some((path.to_path_buf(), line, std::time::Instant::now()));
            CLOUD_SYNC_LINE_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        }
        Err(e) => crate::diag::info(crate::diag::Cat::Sync, "cloud_plan_read", format!("{} {}", e.http, e.code)),
    }
}

/// Forget the plan line of the books at `path` (signed out, or the cloud
/// no longer syncs it: the round's own line says why).
fn forget_cloud_plan_line(path: &Path) {
    let mut line = cloud_plan_line().lock().unwrap();
    if line.as_ref().is_some_and(|(p, _, _)| p == path) {
        *line = None;
    }
}

/// The plan line for the books at `path`, if one was read for them.
fn cloud_plan_line_for(path: &Path) -> Vec<String> {
    cloud_plan_line()
        .lock()
        .unwrap()
        .as_ref()
        .filter(|(p, _, _)| p == path)
        .map(|(_, lines, _)| lines.clone())
        .unwrap_or_default()
}

/// Did the loop write a new line since the UI last asked? UI thread only.
fn cloud_sync_line_moved() -> bool {
    static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = CLOUD_SYNC_LINE_GEN.load(std::sync::atomic::Ordering::SeqCst);
    SEEN.swap(now, std::sync::atomic::Ordering::SeqCst) != now
}

/// A round's line ("HH:MM · what", [`remember_cloud_sync_line`]) with its
/// words in the person's language — those of a `msg_*` key; others as written.
fn shown_cloud_sync_line(lang: &str, line: &str) -> String {
    match line.split_once(" · ") {
        Some((at, what)) => format!("{at} · {}", locale::shown_message(lang, what).text),
        None => locale::shown_message(lang, line).text,
    }
}

/// The last round's line for the books at `path`, if the last round was theirs.
fn cloud_sync_line_for(path: &Path) -> Option<String> {
    cloud_sync_line()
        .lock()
        .unwrap()
        .as_ref()
        .filter(|(p, _)| p == path)
        .map(|(_, line)| line.clone())
}

/// The last round ended "ask again later" (no live cloud for this shop, or
/// it is kept under another account), so the loop is in its quarter-hour
/// wait.
fn cloud_sync_asks_later() -> &'static std::sync::atomic::AtomicBool {
    static LATER: OnceLock<std::sync::atomic::AtomicBool> = OnceLock::new();
    LATER.get_or_init(|| std::sync::atomic::AtomicBool::new(false))
}

/// Ask again now? Only while the loop waits a quarter of an hour, and at most
/// once a minute however often the window comes back.
fn should_wake_on_return(
    asks_later: bool,
    last: Option<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    asks_later && last.is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(60))
}

/// The window is in front again (desktop focus, Android resume). The owner
/// may have just bought live cloud for this shop on khaynjo.com/shop: a shop
/// the cloud would not sync is asked again now, not at the end of its
/// quarter-hour wait. Takes `app_state()` briefly — never call it holding it.
fn wake_cloud_sync_on_return() {
    static LAST: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
    let now = std::time::Instant::now();
    let later = cloud_sync_asks_later().load(std::sync::atomic::Ordering::SeqCst);
    {
        let mut last = LAST.get_or_init(|| Mutex::new(None)).lock().unwrap();
        if !should_wake_on_return(later, *last, now) {
            return;
        }
        *last = Some(now);
    }
    makepad_widgets::log!("Khaynjo Cloud: window back — asking the cloud about this shop again");
    maybe_kick_cloud_catchup(true);
}

/// Point the cloud sync loop at the open books, or stop it from opening any
/// path (switch to a shop with no cloud session / Remove the open shop).
fn retarget_cloud_sync_loop(db_path: Option<PathBuf>) {
    let mut slot = cloud_sync_loop_target().lock().unwrap();
    // Wake the loop only when it is aimed somewhere else. This runs on
    // almost every UI signal for the open shop; waking each time made a
    // sync round about every second on a busy counter.
    let changed = slot.0 != db_path;
    slot.0 = db_path;
    if slot.1 && changed {
        cloud_sync_wake_now().store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Point the automatic backup loop at the open books, or clear it.
fn retarget_auto_backups(db_path: Option<PathBuf>) {
    auto_backup_target().lock().unwrap().0 = db_path;
}

/// The shop at `books` was signed out of the cloud on this device
/// (`AppState::sign_out_cloud_on_this_device`): the loop stops following it
/// and its last sync line goes, so neither speaks for a shop that no longer
/// syncs. A round already on its way says nothing when it ends
/// (`run_cloud_sync_round` finds no session).
fn stop_cloud_sync_for(books: &Path) {
    let followed = cloud_sync_loop_target().lock().unwrap().0.clone();
    if followed.as_deref() == Some(books) {
        retarget_cloud_sync_loop(None);
        cloud_sync_asks_later().store(false, std::sync::atomic::Ordering::SeqCst);
    }
    let mut line = cloud_sync_line().lock().unwrap();
    if line.as_ref().is_some_and(|(path, _)| path == books) {
        *line = None;
    }
    drop(line);
    forget_cloud_plan_line(books);
}

/// After a books switch / Remove: workers must not keep opening the previous
/// shop. Cloud sync only runs when this path still has a session.
fn retarget_background_workers_for_books(db_path: Option<PathBuf>) {
    sms_gateway::watch(db_path.clone());
    match db_path {
        Some(path) if cloud_auth::load_session(&path).is_some() => {
            ensure_cloud_sync_loop(path.clone());
            retarget_auto_backups(Some(path));
        }
        Some(path) => {
            retarget_cloud_sync_loop(None);
            retarget_auto_backups(Some(path));
        }
        None => {
            retarget_cloud_sync_loop(None);
            retarget_auto_backups(None);
        }
    }
}

/// Drop a previous books file and wait until SQLite has released it — needed
/// before deleting that path on Windows.
fn drop_store_before_delete(old: Option<Store>) {
    let Some(store) = old else {
        return;
    };
    let handle = std::thread::Builder::new()
        .name("khaynjo-drop-store-join".into())
        .spawn(move || drop(store));
    if let Ok(h) = handle {
        let _ = h.join();
    }
}

/// The saved sign-in of the books at `path` will not renew (`cloud_auth::SIGN_IN_ENDED`).
/// The account line says so for as long as it lasts, and a toast says it
/// once per saved sign-in: backups had stopped with only a raw code
/// (`TOKEN_EXPIRED`) in Settings. `true` when the toast went now.
fn sign_in_ended_round(path: &Path, refresh_token: &str, why: String) -> bool {
    static TOLD: Mutex<String> = Mutex::new(String::new());
    remember_cloud_sync_line(path, why.clone());
    let mut told = TOLD.lock().unwrap();
    if *told == refresh_token {
        return false;
    }
    refresh_token.clone_into(&mut told);
    drop(told);
    post_cloud_sync_note(Err(why));
    true
}

/// One sync round for the shop at `path`. `Ok(true)`: the cloud will not
/// sync this shop (`cloud_sync::CatchUpReport::ask_again_later`) — ask again
/// much later.
fn run_cloud_sync_round(path: &Path) -> Result<bool, String> {
    let Some(session) = cloud_auth::load_session(path) else {
        return Ok(false);
    };
    let fresh = match cloud_auth::ensure_fresh_id_token(&session) {
        Ok(fresh) => fresh,
        Err(e) if cloud_auth::sign_in_ended(&e) => {
            // Only a new sign-in helps: say so, and ask again in a quarter
            // of an hour rather than every 20 seconds (signing in wakes it).
            sign_in_ended_round(path, &session.refresh_token, e);
            return Ok(true);
        }
        Err(e) => return Err(e),
    };
    if fresh.id_token != session.id_token {
        // Keep the renewed token (and a rotated refresh token): it was
        // thrown away, so an hour after sign-in every round renewed it
        // again, and a rotated refresh token ended the sync for good.
        // Only while the saved session is still this account's, and the
        // shop is still here: the shop may have been linked to another
        // account (or removed) while this round renewed.
        let _ = cloud_auth::save_renewed_session(path, &session, &fresh);
    }
    let session = fresh;
    let store = Store::open_path(path)?;
    if store.cloud_sync_paused()? && store.cloud_sync_pause_reason()? == "duress" {
        // Tip-off safe: stay connected-idle, do not pull.
        return Ok(false);
    }
    let report = cloud_sync::bilateral_catch_up(&store, &session.id_token, true, false)?;
    if cloud_auth::load_session(path).is_none() {
        // Signed out on this device while the round ran: no line, no toast.
        return Ok(false);
    }
    // No live cloud for this shop, or the cloud keeps it under another
    // account: ask again in a quarter of an hour, not every 20 seconds. (The
    // second has no line of its own: `blocked_reason` stays empty.)
    let ask_again_later = report.ask_again_later();
    // The lasting line: the cloud's refusal when there is one (the other
    // account's has no toast of its own, so it is said here), else where
    // the books stand with the cloud.
    let state = match report.other_account.as_ref().or(report.blocked_reason.as_ref()) {
        Some(why) => why.clone(),
        None => cloud_sync::SyncStatusView::from_store(&store)?.note,
    };
    if ask_again_later {
        forget_cloud_plan_line(path);
    } else {
        refresh_cloud_plan_line(path, &store, &session.id_token);
    }
    remember_cloud_sync_line(path, state.clone());
    let msg = if let Some(reason) = report.blocked_reason {
        Some(reason)
    } else if report.push_held > 0 {
        // Said when the cloud sets changes aside (the line stays in
        // Settings): on its own, so it reads in the person's language.
        Some(state)
    } else if report.pushed > 0 || report.pulled > 0 || report.applied > 0 {
        Some(format!(
            "Cloud sync: sent {} · received {} · {}",
            report.pushed, report.pulled, state
        ))
    } else {
        None
    };
    if let Some(msg) = msg {
        // Avoid drowning the status line on every quiet heartbeat.
        static LAST_STATUS: OnceLock<Mutex<String>> = OnceLock::new();
        let slot = LAST_STATUS.get_or_init(|| Mutex::new(String::new()));
        let mut prev = slot.lock().unwrap();
        if *prev != msg {
            *prev = msg.clone();
            post_cloud_sync_note(Ok(msg));
        }
    }
    Ok(ask_again_later)
}

/// The open books when they are a shop's own, on the shop device. `None` on
/// a Client: its books are the till's cache of the shop's (`…/client/`,
/// checked by path too — the role read from them can lag a switch), and the
/// shop device keeps the shop's cloud.
fn open_shop_books(st: &AppState) -> Option<PathBuf> {
    if st.device_role == DeviceRole::Client {
        return None;
    }
    let path = st.store.as_ref()?.db_path().to_path_buf();
    (!local_servers::is_client_books(&path)).then_some(path)
}

/// The books the cloud loop may follow for this state: the open shop's own
/// (`open_shop_books`), never a Client's cache. A till that kept a session
/// from an older build had the loop pointed back at its cache on the next
/// UI signal (review 2026-12-06, item 46).
fn cloud_loop_books(st: &AppState) -> Option<PathBuf> {
    open_shop_books(st)
}

/// "Cloud shop" on the lock screen: the page names the open shop, a
/// plan is bought for one shop. On a Client it names none — the cache's id
/// is no shop the cloud knows.
fn lock_cloud_shop_link(st: &AppState) -> String {
    let books_id = open_shop_books(st)
        .and(st.store.as_ref())
        .and_then(|s| s.books_id().ok())
        .unwrap_or_default();
    cloud_auth::shop_url_for_books(&books_id)
}

/// Ensure the continuous cloud sync loop is running for the open books.
/// `force` wakes the loop immediately (e.g. after wipe → auto-restore).
fn maybe_kick_cloud_catchup(force: bool) {
    let path = cloud_loop_books(&app_state().lock().unwrap());
    let Some(path) = path else {
        return;
    };
    if cloud_auth::load_session(&path).is_none() {
        return;
    }
    ensure_cloud_sync_loop(path);
    if force {
        cloud_sync_wake_now().store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The name a Server lists this device under.
fn device_name() -> String {
    if cfg!(target_os = "android") {
        return "Android device".into();
    }
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|n| !n.trim().is_empty())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|n| n.trim().to_string()))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Device".into())
}

/// The books the automatic backup looks after (the open server's), and
/// whether its thread runs. It checks every few minutes and backs up once
/// a day; the UI wakes when a backup was made.
fn auto_backup_target() -> &'static Mutex<(Option<PathBuf>, bool)> {
    static SLOT: OnceLock<Mutex<(Option<PathBuf>, bool)>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new((None, false)))
}

/// A backup was just made: the Settings line says so on the next wake.
static BACKUP_MADE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Manual "Create backup" result (VACUUM can take seconds — never on the UI thread).
fn backup_once() -> &'static Mutex<Option<Result<PathBuf, String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<PathBuf, String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn backup_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn backup_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

/// Run a books backup off the UI thread; the Signal handler paints the result.
fn backup_job(db_path: PathBuf, dest: PathBuf) {
    if backup_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    backup_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Creating backup…");
    let _ = std::thread::Builder::new()
        .name("khaynjo-backup-once".into())
        .spawn(move || {
            let result = if backup_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                Err("Cancelled".into())
            } else {
                Store::open_path(&db_path).and_then(|s| s.backup_to(&dest).map(|()| dest))
            };
            *backup_once().lock().unwrap() = Some(result);
            backup_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// Shared "work in progress" line for long jobs (restore, CSV, shelf photos…).
fn books_work_status() -> &'static Mutex<Option<String>> {
    static SLOT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn set_books_work_status(msg: &str) {
    *books_work_status().lock().unwrap() = Some(msg.to_string());
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

fn clear_books_work_status() {
    *books_work_status().lock().unwrap() = None;
    // Wake the UI so a progress line still on screen is taken down now
    // (`App::clear_stale_work_status`), not on some later event.
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

/// The job progress text last painted on the status line (`App::show_work_status`).
/// When the job ends without a result message the line still showed it — the
/// "Preparing desk…" that stayed on DeviceSetup / Lock long after the desk opened.
fn work_status_shown() -> &'static Mutex<Option<String>> {
    static SLOT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn restore_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

/// A worker holds the books (import / restore / backup / printer search…):
/// the UI runs no SQL then — busy_timeout waits look like a freeze.
fn heavy_books_job() -> bool {
    menu_import_busy().load(std::sync::atomic::Ordering::SeqCst)
        || restore_busy().load(std::sync::atomic::Ordering::SeqCst)
        || csv_import_busy().load(std::sync::atomic::Ordering::SeqCst)
        || shelf_mat_busy().load(std::sync::atomic::Ordering::SeqCst)
        || backup_busy().load(std::sync::atomic::Ordering::SeqCst)
        || backup_copy_busy().load(std::sync::atomic::Ordering::SeqCst)
        || aggregator_import_busy().load(std::sync::atomic::Ordering::SeqCst)
        || diag_export_busy().load(std::sync::atomic::Ordering::SeqCst)
        || printer_add_busy().load(std::sync::atomic::Ordering::SeqCst)
        || print_share::is_finding_printers()
        || role_open_busy().load(std::sync::atomic::Ordering::SeqCst)
}

fn restore_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

type RestoreOnceSlot = Mutex<Option<Result<(PathBuf, PathBuf), String>>>;

fn restore_once() -> &'static RestoreOnceSlot {
    // Ok((backup_path, before_restore_path))
    static SLOT: OnceLock<RestoreOnceSlot> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// VACUUM + SQLite restore off the UI thread. Caller must drop `st.store` first.
fn restore_job(base: PathBuf, db_path: PathBuf, backup: PathBuf, before: PathBuf) {
    if restore_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    restore_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Restoring backup…");
    let _ = std::thread::Builder::new()
        .name("khaynjo-restore".into())
        .spawn(move || {
            let result = (|| -> Result<(PathBuf, PathBuf), String> {
                if restore_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                store::check_backup_file(&backup)?;
                if restore_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                {
                    let s = Store::open_path(&db_path)?;
                    s.backup_to(&before)?;
                }
                if restore_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                // Into the books that were open (and just saved to `before`),
                // never "whichever server the registry calls active": with
                // several shops on one install those must be the same file.
                let store = Store::restore_from_to_path(&backup, &db_path)?;
                // Sibling collision: restoring shop A's backup into open shop B
                // must not leave two registered servers with the same books_id.
                let _ = local_servers::ensure_unique_books_id_on_install(&base, &store);
                drop(store);
                Ok((backup, before))
            })();
            *restore_once().lock().unwrap() = Some(result);
            restore_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

fn backup_copy_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn backup_copy_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

type BackupCopyOnceSlot = Mutex<Option<Result<(PathBuf, String), String>>>;

fn backup_copy_once() -> &'static BackupCopyOnceSlot {
    // Ok((file, suggested save name))
    static SLOT: OnceLock<BackupCopyOnceSlot> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Android "Save a backup copy": VACUUM off UI, then Signal opens the save dialog.
fn backup_copy_job(db_path: PathBuf, dest: PathBuf, suggested_name: String) {
    if backup_copy_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    backup_copy_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Making backup copy…");
    let _ = std::thread::Builder::new()
        .name("khaynjo-backup-copy".into())
        .spawn(move || {
            let result = if backup_copy_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                Err("Cancelled".into())
            } else {
                Store::open_path(&db_path)
                    .and_then(|s| s.backup_to(&dest).map(|()| (dest, suggested_name)))
            };
            *backup_copy_once().lock().unwrap() = Some(result);
            backup_copy_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// Result of writing the backup copy where the owner picked
/// (`backup_copy_write_job`): `Err("Cancelled")` when Cancel was tapped.
fn backup_copy_write_once() -> &'static Mutex<Option<Result<(), String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<(), String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// "Save a backup copy", second half: copy the finished file to the picked
/// place — a content:// URI on Android (the whole file through JNI, safe on a
/// worker since `android_jni_detach_on_exit`) or a plain path — off the UI
/// thread. Same busy flag, so the same Progress + Cancel chrome shows.
fn backup_copy_write_job(file: PathBuf, target: String) {
    if backup_copy_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        let _ = std::fs::remove_file(&file);
        *backup_copy_write_once().lock().unwrap() = Some(Err("Busy".into()));
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        return;
    }
    backup_copy_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Making backup copy…");
    let spawned = std::thread::Builder::new()
        .name("backup-copy-save".into())
        .spawn(move || {
            let cancelled = || backup_copy_cancel().load(std::sync::atomic::Ordering::SeqCst);
            let result = if cancelled() {
                Err("Cancelled".to_string())
            } else {
                match copy_file_to_picked_target(&file, &target) {
                    Ok(()) if cancelled() => Err("Cancelled".to_string()),
                    other => other,
                }
            };
            let _ = std::fs::remove_file(&file);
            *backup_copy_write_once().lock().unwrap() = Some(result);
            backup_copy_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
    if spawned.is_err() {
        backup_copy_busy().store(false, std::sync::atomic::Ordering::SeqCst);
        clear_books_work_status();
        *backup_copy_write_once().lock().unwrap() = Some(Err("Could not start the copy".into()));
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    }
}

/// Copy `file` to what a save dialog returned: a content:// URI (Android
/// picker) or a filesystem path. Runs on a worker.
fn copy_file_to_picked_target(file: &std::path::Path, target: &str) -> Result<(), String> {
    if target.starts_with("content://") {
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        #[cfg(target_os = "android")]
        {
            let ok = unsafe {
                makepad_widgets::makepad_platform::os::linux::android::android_jni::to_java_write_content_uri(
                    target.to_owned(),
                    &bytes,
                )
            };
            return if ok { Ok(()) } else { Err("content:// write failed".into()) };
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = bytes;
            return Err("content:// targets exist on Android only".into());
        }
    }
    std::fs::copy(file, target)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn csv_import_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn csv_import_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn csv_import_once() -> &'static Mutex<Option<Result<String, String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<String, String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn csv_import_job(db_path: PathBuf, path: PathBuf, parties: bool) {
    if csv_import_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    csv_import_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status(if parties {
        "Importing parties…"
    } else {
        "Importing items…"
    });
    let _ = std::thread::Builder::new()
        .name("khaynjo-csv-import".into())
        .spawn(move || {
            let result = (|| -> Result<String, String> {
                if csv_import_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("Could not read the file: {e}"))?;
                if csv_import_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                let store = Store::open_path(&db_path)?;
                let (added, skipped, problems) = if parties {
                    store.import_parties_csv(&text)?
                } else {
                    store.import_items_csv(&text)?
                };
                let mut msg = format!(
                    "Imported {added} new, skipped {skipped} (already there or unusable)"
                );
                if let Some(p) = problems.first() {
                    msg.push_str(&format!(" · first problem: {p}"));
                }
                Ok(msg)
            })();
            *csv_import_once().lock().unwrap() = Some(result);
            csv_import_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

fn shelf_mat_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn shelf_mat_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn shelf_mat_once() -> &'static Mutex<Option<Result<usize, String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<usize, String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn shelf_mat_progress_tick(done: usize, total: usize) {
    if total == 0 {
        set_books_work_status("Preparing menu photos…");
    } else {
        *books_work_status().lock().unwrap() =
            Some(format!("Preparing menu photos… {done}/{total}"));
    }
    static LAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let prev = LAST.load(std::sync::atomic::Ordering::Relaxed);
    if done == 0 || done == total || done.saturating_sub(prev) >= 8 {
        LAST.store(done, std::sync::atomic::Ordering::Relaxed);
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    }
}

fn shelf_mat_cancel_poll() -> bool {
    shelf_mat_cancel().load(std::sync::atomic::Ordering::SeqCst)
}

/// Materialise `shelf:…` photos into `item_images` off the UI thread.
fn shelf_materialize_job(db_path: PathBuf) {
    if shelf_mat_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    shelf_mat_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Preparing menu photos…");
    store::set_import_progress_notify(Some(shelf_mat_progress_tick));
    store::set_import_cancel_check(Some(shelf_mat_cancel_poll));
    let _ = std::thread::Builder::new()
        .name("khaynjo-shelf-mat".into())
        .spawn(move || {
            if let Ok(base) = store::data_dir() {
                menu_images::ensure_android_menu_assets(&base);
            }
            let result = Store::open_path(&db_path).and_then(|s| s.materialize_shelf_photos());
            store::set_import_progress_notify(None);
            store::set_import_cancel_check(None);
            *shelf_mat_once().lock().unwrap() = Some(result);
            shelf_mat_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// Menu template / shelf catalogue import — never on the UI thread (webp copy
/// of hundreds of dishes freezes the window for a long time).
#[derive(Clone, Debug)]
enum MenuImportKind {
    Shelf,
    /// Import the photo shelf scanned from a downloaded `catalogue/public/items` tree.
    ShelfFromDir { root: PathBuf, title: String },
    /// Post-create DeviceSetup offer — import from a downloaded/cached pack dir.
    AppTemplate {
        title: String,
        pack_dir: PathBuf,
        apply_shop_defaults: bool,
        wipe_trading_first: bool,
    },
}

#[derive(Clone, Debug)]
enum CatalogueFetchKind {
    PublicIndex,
    /// Later paid gate. The product UI does not start this fetch.
    #[allow(dead_code)]
    PrivatePeek { code: String },
    DownloadPublic { id: String },
    /// Later paid gate. The product UI does not start this fetch.
    #[allow(dead_code)]
    DownloadPrivate { code: String },
}

struct CatalogueFetchOutcome {
    kind: CatalogueFetchKind,
    result: Result<CatalogueFetchOk, String>,
}

#[derive(Clone, Debug)]
enum CatalogueFetchOk {
    PublicIndex(crate::catalogue_remote::PublicIndex),
    PrivatePeek(crate::catalogue_remote::CatalogueManifest),
    Downloaded {
        pack_dir: PathBuf,
        manifest: crate::catalogue_remote::CatalogueManifest,
    },
}

struct MenuImportOutcome {
    kind: MenuImportKind,
    result: Result<store::CatalogueImport, String>,
}

fn menu_import_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn menu_import_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn menu_import_progress() -> &'static Mutex<(usize, usize)> {
    static SLOT: OnceLock<Mutex<(usize, usize)>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new((0, 0)))
}

fn menu_import_once() -> &'static Mutex<Option<MenuImportOutcome>> {
    static SLOT: OnceLock<Mutex<Option<MenuImportOutcome>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn menu_import_running() -> &'static Mutex<Option<MenuImportKind>> {
    static SLOT: OnceLock<Mutex<Option<MenuImportKind>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn menu_import_progress_tick(done: usize, total: usize) {
    *menu_import_progress().lock().unwrap() = (done, total);
    *books_work_status().lock().unwrap() = Some(format!("Importing… {done}/{total}"));
    // Throttle wakes so a 1,400-dish shelf import does not flood the UI queue.
    static LAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let prev = LAST.load(std::sync::atomic::Ordering::Relaxed);
    if done == 0 || done == total || done.saturating_sub(prev) >= 3 {
        LAST.store(done, std::sync::atomic::Ordering::Relaxed);
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    }
}

fn menu_import_cancel_poll() -> bool {
    menu_import_cancel().load(std::sync::atomic::Ordering::SeqCst)
}

fn menu_import_job(db_path: PathBuf, kind: MenuImportKind) {
    if menu_import_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    menu_import_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    // Known total before the worker starts so the progress button paints 0/N
    // on the same click frame (not after the first encode).
    let known_total = match &kind {
        MenuImportKind::Shelf => menu_images::shelf().len().max(1),
        MenuImportKind::ShelfFromDir { root, .. } => menu_images::load_shelf(root).len().max(1),
        MenuImportKind::AppTemplate { pack_dir, .. } => menu_templates::load_from_dir(pack_dir)
            .map(|t| {
                t.categories
                    .iter()
                    .map(|c| c.items.len().saturating_add(1))
                    .sum::<usize>()
                    .max(1)
            })
            .unwrap_or(1),
    };
    *menu_import_progress().lock().unwrap() = (0, known_total);
    *menu_import_once().lock().unwrap() = None;
    *menu_import_running().lock().unwrap() = Some(kind.clone());
    set_books_work_status(&format!("Importing… 0/{known_total}"));
    store::set_import_progress_notify(Some(menu_import_progress_tick));
    store::set_import_cancel_check(Some(menu_import_cancel_poll));
    let _ = std::thread::Builder::new()
        .name("khaynjo-menu-import".into())
        .spawn(move || {
            let result = (|| -> Result<store::CatalogueImport, String> {
                if let Ok(base) = store::data_dir() {
                    menu_images::ensure_android_menu_assets(&base);
                }
                let store = Store::open_path(&db_path)?;
                match &kind {
                    MenuImportKind::Shelf => store.import_catalogue(menu_images::shelf()),
                    MenuImportKind::ShelfFromDir { root, .. } => {
                        let dishes = menu_images::load_shelf(root);
                        if dishes.is_empty() {
                            return Err("Downloaded shelf is empty".into());
                        }
                        store.import_catalogue(&dishes)
                    }
                    MenuImportKind::AppTemplate {
                        pack_dir,
                        apply_shop_defaults,
                        wipe_trading_first,
                        ..
                    } => {
                        if *wipe_trading_first {
                            store.wipe_trading_data_keep_structure()?;
                        }
                        store.apply_app_template_pack(pack_dir, *apply_shop_defaults)
                    }
                }
            })();
            store::set_import_progress_notify(None);
            store::set_import_cancel_check(None);
            *menu_import_once().lock().unwrap() = Some(MenuImportOutcome { kind, result });
            *menu_import_running().lock().unwrap() = None;
            menu_import_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

pub(crate) fn catalogue_fetch_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn catalogue_fetch_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn catalogue_fetch_once() -> &'static Mutex<Option<CatalogueFetchOutcome>> {
    static SLOT: OnceLock<Mutex<Option<CatalogueFetchOutcome>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn catalogue_fetch_running() -> &'static Mutex<Option<CatalogueFetchKind>> {
    static SLOT: OnceLock<Mutex<Option<CatalogueFetchKind>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Last progress of the running (or last) pack / shelf download.
fn catalogue_fetch_progress(
) -> &'static Mutex<Option<crate::catalogue_remote::DownloadProgress>> {
    static SLOT: OnceLock<Mutex<Option<crate::catalogue_remote::DownloadProgress>>> =
        OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// `Downloading… {p}% ({d} / {t})` — MB once the pack is big enough to
/// matter, else file counts (legacy listings without sizes too).
fn format_download_progress(
    tmpl: &str,
    p: &crate::catalogue_remote::DownloadProgress,
) -> String {
    let mb = |b: u64| format!("{:.1} MB", b as f64 / (1024.0 * 1024.0));
    let (done, total) = if p.bytes_total >= 512 * 1024 {
        (mb(p.bytes_done), mb(p.bytes_total))
    } else {
        (p.files_done.to_string(), p.files_total.to_string())
    };
    let pct = p
        .bytes_done
        .saturating_mul(100)
        .checked_div(p.bytes_total)
        .map(|n| n.min(100))
        .or_else(|| {
            (p.files_done as u64)
                .checked_mul(100)?
                .checked_div(p.files_total as u64)
                .map(|n| n.min(100))
        })
        .unwrap_or(0);
    tmpl.replace("{p}", &pct.to_string())
        .replace("{d}", &done)
        .replace("{t}", &total)
}

/// Localized download progress for the busy chrome (UI thread). `tmpl` is
/// `t("app_template_download_progress")` from the caller — this never locks
/// `app_state`, so it is safe while the caller holds the guard (it used to
/// call `app_t` and deadlocked the Menu template downloads).
pub(crate) fn catalogue_download_progress_text(tmpl: &str) -> Option<String> {
    let p = (*catalogue_fetch_progress().lock().unwrap())?;
    if p.files_total == 0 {
        return None;
    }
    Some(format_download_progress(tmpl, &p))
}

fn catalogue_fetch_job(kind: CatalogueFetchKind, data_base: PathBuf) {
    if catalogue_fetch_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    catalogue_fetch_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    *catalogue_fetch_once().lock().unwrap() = None;
    *catalogue_fetch_running().lock().unwrap() = Some(kind.clone());
    *catalogue_fetch_progress().lock().unwrap() = None;
    let status = match &kind {
        CatalogueFetchKind::PublicIndex => "Loading templates…".to_string(),
        CatalogueFetchKind::PrivatePeek { .. } => "Checking template…".to_string(),
        CatalogueFetchKind::DownloadPublic { .. }
        | CatalogueFetchKind::DownloadPrivate { .. } => app_t("app_template_downloading"),
    };
    set_books_work_status(&status);
    // Captured here (UI thread, no app_state guard held by callers) so the
    // worker never touches app_state.
    let progress_tmpl = app_t("app_template_download_progress");
    let _ = std::thread::Builder::new()
        .name("khaynjo-catalogue".into())
        .spawn(move || {
            let cancel = || catalogue_fetch_cancel().load(std::sync::atomic::Ordering::SeqCst);
            let last_pct = std::sync::atomic::AtomicU64::new(u64::MAX);
            let last_files = std::sync::atomic::AtomicUsize::new(0);
            let progress = |p: crate::catalogue_remote::DownloadProgress| {
                *catalogue_fetch_progress().lock().unwrap() = Some(p);
                if p.files_total == 0 {
                    return;
                }
                let text = format_download_progress(&progress_tmpl, &p);
                *books_work_status().lock().unwrap() = Some(text);
                // Wake the UI on each new percent (or every 16 files) — a
                // 1,459-photo shelf must not flood the event queue.
                let pct = p
                    .bytes_done
                    .saturating_mul(100)
                    .checked_div(p.bytes_total)
                    .unwrap_or_else(|| {
                        p.files_done as u64 * 100 / p.files_total.max(1) as u64
                    });
                let prev_files = last_files.load(std::sync::atomic::Ordering::Relaxed);
                if last_pct.swap(pct, std::sync::atomic::Ordering::Relaxed) != pct
                    || p.files_done.saturating_sub(prev_files) >= 16
                    || p.files_done == p.files_total
                {
                    last_files.store(p.files_done, std::sync::atomic::Ordering::Relaxed);
                    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
                }
            };
            let source = crate::catalogue_remote::default_source();
            let result = (|| -> Result<CatalogueFetchOk, String> {
                match &kind {
                    CatalogueFetchKind::PublicIndex => Ok(CatalogueFetchOk::PublicIndex(
                        crate::catalogue_remote::fetch_public_index()?,
                    )),
                    CatalogueFetchKind::PrivatePeek { code } => Ok(CatalogueFetchOk::PrivatePeek(
                        crate::catalogue_remote::fetch_private_manifest(code)?,
                    )),
                    CatalogueFetchKind::DownloadPublic { id } => {
                        let (pack_dir, manifest, _) = crate::catalogue_remote::download_pack_from(
                            &*source,
                            &data_base,
                            crate::catalogue_remote::CatalogueVisibility::Public,
                            id,
                            &cancel,
                            &progress,
                        )?;
                        Ok(CatalogueFetchOk::Downloaded { pack_dir, manifest })
                    }
                    CatalogueFetchKind::DownloadPrivate { code } => {
                        let (pack_dir, manifest, _) = crate::catalogue_remote::download_pack_from(
                            &*source,
                            &data_base,
                            crate::catalogue_remote::CatalogueVisibility::Private,
                            code,
                            &cancel,
                            &progress,
                        )?;
                        Ok(CatalogueFetchOk::Downloaded { pack_dir, manifest })
                    }
                }
            })();
            *catalogue_fetch_once().lock().unwrap() = Some(CatalogueFetchOutcome { kind, result });
            *catalogue_fetch_running().lock().unwrap() = None;
            catalogue_fetch_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// True after Cancel was tapped on a busy books / catalogue / import job,
/// until that worker exits. Paint uses this so Progress flips to Cancelling…
/// immediately — not only after the next HTTP timeout.
pub(crate) fn books_job_cancel_requested() -> bool {
    catalogue_fetch_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || menu_import_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || shelf_mat_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || csv_import_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || backup_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || restore_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || backup_copy_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || aggregator_import_cancel().load(std::sync::atomic::Ordering::SeqCst)
        || diag_export_cancel().load(std::sync::atomic::Ordering::SeqCst)
}

/// Cancel whichever books / import job is currently busy (best-effort for VACUUM).
fn request_books_job_cancel() {
    let mut any = false;
    if catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst) {
        catalogue_fetch_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if menu_import_busy().load(std::sync::atomic::Ordering::SeqCst) {
        menu_import_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if shelf_mat_busy().load(std::sync::atomic::Ordering::SeqCst) {
        shelf_mat_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if csv_import_busy().load(std::sync::atomic::Ordering::SeqCst) {
        csv_import_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if backup_busy().load(std::sync::atomic::Ordering::SeqCst) {
        backup_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if restore_busy().load(std::sync::atomic::Ordering::SeqCst) {
        restore_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if backup_copy_busy().load(std::sync::atomic::Ordering::SeqCst) {
        backup_copy_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if aggregator_import_busy().load(std::sync::atomic::Ordering::SeqCst) {
        aggregator_import_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if diag_export_busy().load(std::sync::atomic::Ordering::SeqCst) {
        diag_export_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        any = true;
    }
    if any {
        // UI thread only — show Cancelling… before the worker notices.
        set_books_work_status(&app_t("cancelling"));
        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    }
}

fn printer_add_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn printer_add_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn printer_add_status() -> &'static Mutex<Option<String>> {
    static SLOT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn printer_add_once() -> &'static Mutex<Option<Result<(), String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<(), String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn printer_add_result_draft() -> &'static Mutex<Option<print_share::DevicePrinters>> {
    static SLOT: OnceLock<Mutex<Option<print_share::DevicePrinters>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn client_find_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn client_find_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

/// Pair now is in flight (HTTP, snapshot apply, or opening the till).
fn client_pair_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn client_pair_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

/// Bumped on every Pair now so a late worker cannot publish over a newer tap.
fn client_pair_gen() -> &'static std::sync::atomic::AtomicU64 {
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    &GEN
}

fn client_pair_progress() -> &'static Mutex<String> {
    static SLOT: OnceLock<Mutex<String>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(String::new()))
}

fn client_pair_set_progress(status: &str) {
    *client_pair_progress().lock().unwrap() = status.to_string();
}

/// True while this attempt is still the one on screen and Cancel has not been tapped.
fn client_pair_current(attempt: u64) -> bool {
    client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) == attempt
        && !client_pair_cancel().load(std::sync::atomic::Ordering::SeqCst)
}

fn client_pair_begin(status: &str) -> u64 {
    let attempt = client_pair_gen().fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    client_pair_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    net::set_pair_abandoned(false);
    client_pair_set_progress(status);
    client_pair_busy().store(true, std::sync::atomic::Ordering::SeqCst);
    attempt
}

fn client_pair_clear() {
    client_pair_busy().store(false, std::sync::atomic::Ordering::SeqCst);
    client_pair_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    net::set_pair_abandoned(false);
    client_pair_progress().lock().unwrap().clear();
}

/// Publish only if this attempt is still current. Holds `lan_once` across the
/// generation check so a newer Pair now cannot be overwritten.
fn publish_pair(attempt: u64, msg: LanOnce) {
    {
        let mut slot = lan_once().lock().unwrap();
        if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
            return;
        }
        *slot = Some(msg);
    }
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

/// DeviceSetup role open (Client / new Server / existing Server) off the UI
/// thread — first SQLite migrate can take a long time on Android.
fn role_open_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn role_open_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn role_open_interrupt() -> &'static Mutex<Option<rusqlite::InterruptHandle>> {
    static SLOT: OnceLock<Mutex<Option<rusqlite::InterruptHandle>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn set_role_open_interrupt(handle: Option<rusqlite::InterruptHandle>) {
    *role_open_interrupt().lock().unwrap() = handle;
}

/// Every role open, and every Cancel, starts a new generation. A worker's
/// result lands only while its generation is still current, so Cancel hands
/// the Server / Client choice back at once — the worker may still be inside a
/// slow first open on a phone; what it returns later is closed and dropped.
fn role_open_gen() -> &'static std::sync::atomic::AtomicU64 {
    static GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    &GEN
}

fn role_open_stale(open_gen: u64) -> bool {
    role_open_gen().load(std::sync::atomic::Ordering::SeqCst) != open_gen
}

/// Cancel DeviceSetup role open: flip the flag, poke SQLite so migrate/seed
/// aborts on Android instead of running to completion, and show Cancelling….
fn request_role_open_cancel() {
    role_open_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
    if let Some(handle) = role_open_interrupt().lock().unwrap().as_ref() {
        handle.interrupt();
    }
    role_open_gen().fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // A result that landed but was not shown yet is the cancelled one too.
    if let Some(Ok(ready)) = role_open_once().lock().unwrap().take() {
        let _ = std::thread::Builder::new()
            .name("role-open-drop".into())
            .spawn(move || drop(ready));
    }
    role_open_busy().store(false, std::sync::atomic::Ordering::SeqCst);
    clear_books_work_status();
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

enum RoleOpenReady {
    Client(Store),
    ServerNew(Store),
    /// `switching_in` = previous role was not Server (extra-tills reset).
    ServerExisting { store: Store, switching_in: bool },
    /// First-run: Server books created by restoring a verified backup.
    ServerRestored(Store),
    /// A shop brought back from Khaynjo Cloud (`cloud_restore`), with the
    /// line the owner reads and what to add to it.
    ServerFromCloud {
        store: Store,
        status: String,
        note: Option<&'static str>,
    },
}

fn role_open_once() -> &'static Mutex<Option<Result<RoleOpenReady, String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<RoleOpenReady, String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// When each stage of the current Server / Client open happened — logged
/// once the screen is up (`role_open` in diag, `Kumkaj open:` in the log).
/// An AGS2 Client tap once took 12–20 s to show pairing and nothing said
/// where (2026-11-14): the next slow open says which stage it was.
#[derive(Default)]
struct RoleOpenTimes {
    what: String,
    started: Option<std::time::Instant>,
    worker_done: Option<std::time::Instant>,
    ui_took: Option<std::time::Instant>,
}

fn role_open_times() -> &'static Mutex<RoleOpenTimes> {
    static TIMES: OnceLock<Mutex<RoleOpenTimes>> = OnceLock::new();
    TIMES.get_or_init(|| Mutex::new(RoleOpenTimes::default()))
}

/// The UI took the worker's result (stage 3 of 4).
fn note_role_open_ui_took() {
    role_open_times().lock().unwrap().ui_took = Some(std::time::Instant::now());
}

/// Log the open that just ended: worker, wait for the UI, screen, total.
fn log_role_open_times() {
    let t = std::mem::take(&mut *role_open_times().lock().unwrap());
    let Some(started) = t.started else {
        return;
    };
    let now = std::time::Instant::now();
    let ms = |a: Option<std::time::Instant>, b: std::time::Instant| {
        a.map(|a| b.saturating_duration_since(a).as_millis().to_string()).unwrap_or_else(|| "-".into())
    };
    let worker = t.worker_done.unwrap_or(now);
    let ui = t.ui_took.unwrap_or(now);
    let total = now.saturating_duration_since(started).as_millis();
    let msg = format!(
        "{}: worker {} ms · wait for the UI {} ms · screen {} ms · total {total} ms",
        t.what,
        ms(Some(started), worker),
        ms(t.worker_done, ui),
        ms(t.ui_took, now),
    );
    makepad_widgets::log!("Kumkaj open: {msg}");
    if total >= 2000 {
        diag::warn(diag::Cat::Ui, "role_open", &msg);
    } else {
        diag::info(diag::Cat::Ui, "role_open", &msg);
    }
}

fn role_open_start(status: &str) -> bool {
    if role_open_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return false;
    }
    *role_open_times().lock().unwrap() = RoleOpenTimes {
        what: status.trim_end_matches('…').trim().to_string(),
        started: Some(std::time::Instant::now()),
        ..RoleOpenTimes::default()
    };
    role_open_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    role_open_gen().fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    set_role_open_interrupt(None);
    set_books_work_status(status);
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
    true
}

fn role_open_finish(open_gen: u64, result: Result<RoleOpenReady, String>) {
    if role_open_stale(open_gen) {
        // Cancelled meanwhile: the Server / Client choice is already back.
        // Close what this worker opened, here on the worker.
        drop(result);
        return;
    }
    set_role_open_interrupt(None);
    role_open_times().lock().unwrap().worker_done = Some(std::time::Instant::now());
    let ok = result.is_ok();
    *role_open_once().lock().unwrap() = Some(result);
    if ok {
        // Keep busy chrome until finish_* drops the old books + paint
        // (clearing busy here left a silent freeze with Server/Client still on).
        set_books_work_status(&app_t("preparing_desk"));
    } else {
        role_open_busy().store(false, std::sync::atomic::Ordering::SeqCst);
        clear_books_work_status();
        log_role_open_times();
    }
    makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
}

/// Drop a previous books file off the UI thread — SQLite/WAL close of a large
/// shop DB can stall the main thread for a long time on Android.
fn drop_store_off_ui(old: Option<Store>) {
    let Some(store) = old else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("khaynjo-drop-store".into())
        .spawn(move || drop(store));
}

fn end_role_open_busy() {
    role_open_busy().store(false, std::sync::atomic::Ordering::SeqCst);
    clear_books_work_status();
    log_role_open_times();
}

fn role_cancelled() -> bool {
    role_open_cancel().load(std::sync::atomic::Ordering::SeqCst)
}

/// Open the client terminal store on a worker.
fn client_mode_job(base: PathBuf) {
    if !role_open_start(&app_t("opening_client")) {
        return;
    }
    let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new()
        .name("khaynjo-client-mode".into())
        .spawn(move || {
            net::stop_server();
            let result = (|| -> Result<RoleOpenReady, String> {
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                let store = local_servers::open_client_store_cancellable(&base, |handle| {
                    set_role_open_interrupt(Some(handle))
                })
                .map_err(|e| {
                    if role_open_stale(open_gen) {
                        "Cancelled".into()
                    } else {
                        e
                    }
                })?;
                set_role_open_interrupt(None);
                // Yield so the UI thread can paint Cancel / scroll on weak CPUs.
                std::thread::yield_now();
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                store.prepare_as_client_terminal()?;
                std::thread::yield_now();
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                store.set_device_role("client")?;
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                Ok(RoleOpenReady::Client(store))
            })();
            role_open_finish(open_gen, result);
        });
}

/// Create a new local server books file on a worker.
fn server_new_job(base: PathBuf, name: String) {
    if !role_open_start(&app_t("creating_server")) {
        return;
    }
    let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new()
        .name("khaynjo-server-new".into())
        .spawn(move || {
            net::stop_server();
            let result = (|| -> Result<RoleOpenReady, String> {
                // Unpack APK menu shelf/templates into filesDir before offer/import.
                menu_images::ensure_android_menu_assets(&base);
                let (_info, store) = local_servers::create_local_server(&base, &name)?;
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                Ok(RoleOpenReady::ServerNew(store))
            })();
            role_open_finish(open_gen, result);
        });
}

/// Open an existing local server on a worker.
fn server_existing_job(base: PathBuf, server_id: String, switching_in: bool) {
    if !role_open_start(&app_t("opening_server")) {
        return;
    }
    let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new()
        .name("khaynjo-server-open".into())
        .spawn(move || {
            net::stop_server();
            let result = (|| -> Result<RoleOpenReady, String> {
                menu_images::ensure_android_menu_assets(&base);
                let store = local_servers::open_server(&base, &server_id)?;
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                Ok(RoleOpenReady::ServerExisting {
                    store,
                    switching_in,
                })
            })();
            role_open_finish(open_gen, result);
        });
}

/// First-run: create the first Server by restoring a verified backup (worker).
fn server_restore_job(base: PathBuf, backup: PathBuf) {
    if !role_open_start(&app_t("setup_restoring")) {
        return;
    }
    let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new()
        .name("khaynjo-server-restore".into())
        .spawn(move || {
            net::stop_server();
            let result = (|| -> Result<RoleOpenReady, String> {
                menu_images::ensure_android_menu_assets(&base);
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                let (_info, store) =
                    local_servers::create_local_server_from_backup(&base, &backup)?;
                if role_open_stale(open_gen) {
                    return Err("Cancelled".into());
                }
                Ok(RoleOpenReady::ServerRestored(store))
            })();
            role_open_finish(open_gen, result);
        });
}

fn aggregator_import_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn aggregator_import_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn aggregator_import_once() -> &'static Mutex<Option<Result<String, String>>> {
    static SLOT: OnceLock<Mutex<Option<Result<String, String>>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn aggregator_import_job(db_path: PathBuf) {
    if aggregator_import_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    aggregator_import_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status("Importing aggregator file…");
    let _ = std::thread::Builder::new()
        .name("khaynjo-agg-import".into())
        .spawn(move || {
            let result = (|| -> Result<String, String> {
                if aggregator_import_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                let store = Store::open_path(&db_path)?;
                if aggregator_import_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                let n = store.import_aggregator_orders_drop_file()?;
                Ok(format!("Imported {n} aggregator order(s) into the inbox"))
            })();
            *aggregator_import_once().lock().unwrap() = Some(result);
            aggregator_import_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

fn diag_export_busy() -> &'static std::sync::atomic::AtomicBool {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &BUSY
}

fn diag_export_cancel() -> &'static std::sync::atomic::AtomicBool {
    static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &CANCEL
}

fn diag_export_for_send() -> &'static std::sync::atomic::AtomicBool {
    static FOR_SEND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &FOR_SEND
}

type DiagExportOnceSlot = Mutex<Option<Result<(diag::ExportPaths, bool), String>>>;

fn diag_export_once() -> &'static DiagExportOnceSlot {
    static SLOT: OnceLock<DiagExportOnceSlot> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn diag_export_job(for_send: bool) {
    if diag_export_busy().swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    diag_export_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
    diag_export_for_send().store(for_send, std::sync::atomic::Ordering::SeqCst);
    set_books_work_status(if for_send {
        "Creating share package…"
    } else {
        "Exporting diagnostics…"
    });
    let _ = std::thread::Builder::new()
        .name("khaynjo-diag-export".into())
        .spawn(move || {
            let result = (|| -> Result<(diag::ExportPaths, bool), String> {
                if diag_export_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                let paths = if for_send {
                    diag::export_for_send()?
                } else {
                    diag::export_local()?
                };
                if diag_export_cancel().load(std::sync::atomic::Ordering::SeqCst) {
                    return Err("Cancelled".into());
                }
                Ok((paths, for_send))
            })();
            *diag_export_once().lock().unwrap() = Some(result);
            diag_export_busy().store(false, std::sync::atomic::Ordering::SeqCst);
            clear_books_work_status();
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// The screen is being kept on because this device serves others.
static SCREEN_KEPT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The Server's books changed under this screen (a device's KOT, payment,
/// table move): the floor and kitchen refresh on the next wake, not in 8 s.
static BOOKS_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Books / Inventory / Reports facet text needs a fresh SQL pass. Cleared by
/// `sync_chrome` after it refreshes — avoids re-running `period_books` on every
/// Signal (thumbs / LAN / printer) which froze Android while those tabs show.
static FACET_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn start_auto_backups(db_path: PathBuf) {
    retarget_auto_backups(Some(db_path.clone()));
    sms_gateway::watch(Some(db_path));
    let mut slot = auto_backup_target().lock().unwrap();
    if slot.1 {
        return;
    }
    slot.1 = true;
    let _ = std::thread::Builder::new()
        .name("khaynjo-backup".into())
        .spawn(|| loop {
            let path = auto_backup_target().lock().unwrap().0.clone();
            if let Some(path) = path
                && let Ok(store) = Store::open_path(&path)
                && let Ok(Some(_)) = store.auto_backup_if_due()
            {
                BACKUP_MADE.store(true, std::sync::atomic::Ordering::SeqCst);
                makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
            }
            std::thread::sleep(Duration::from_secs(600));
        });
}

fn rail_resize_drag() -> &'static Mutex<Option<f64>> {
    static DRAG: OnceLock<Mutex<Option<f64>>> = OnceLock::new();
    DRAG.get_or_init(|| Mutex::new(None))
}

/// Floor area ChipStrip drag-to-swap: tap selects; press + move swaps and
/// persists `ui_floor_area_order`.
#[derive(Clone)]
struct FloorAreaDrag {
    slot: usize,
    start: DVec2,
    last: DVec2,
    origin: DVec2,
    rects: Vec<Rect>,
    active: bool,
    hover: Option<usize>,
    finger: Option<u64>,
}

fn floor_area_drag() -> &'static Mutex<Option<FloorAreaDrag>> {
    static DRAG: OnceLock<Mutex<Option<FloorAreaDrag>>> = OnceLock::new();
    DRAG.get_or_init(|| Mutex::new(None))
}

fn floor_area_autoscroll_frame() -> &'static Mutex<Option<NextFrame>> {
    static FRAME: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    FRAME.get_or_init(|| Mutex::new(None))
}

fn menu_pick_viewport_w() -> &'static Mutex<f64> {
    static W: OnceLock<Mutex<f64>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(0.0))
}

fn pending_menu_pick_tab() -> &'static Mutex<Option<usize>> {
    static P: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
    P.get_or_init(|| Mutex::new(None))
}

fn menu_pick_scroll_watch_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

fn menu_pick_last_scroll_x() -> &'static Mutex<Option<f64>> {
    static X: OnceLock<Mutex<Option<f64>>> = OnceLock::new();
    X.get_or_init(|| Mutex::new(None))
}

/// Add dishes pager scroll x as last drawn or moved. `ProductList` pages
/// draw only near it: drawing all 27 category pages made every dish tap
/// redraw ~200 tiles (owner, 2026-11-15: "fast taps are slow").
fn menu_pick_scroll_now() -> &'static Mutex<f64> {
    static X: OnceLock<Mutex<f64>> = OnceLock::new();
    X.get_or_init(|| Mutex::new(0.0))
}

/// Pages drawn: the one in the window and one each side, so a swipe or a
/// tab step never shows an empty page.
fn menu_pick_page_near(page: usize, scroll_x: f64, page_w: f64) -> bool {
    if page_w < 8.0 {
        return true;
    }
    let p = page as f64;
    let at = scroll_x / page_w;
    p > at - 2.0 && p < at + 2.0
}

/// A horizontal swipe on the dish pages holds the press now: the per-frame
/// watch must not snap the strip under the finger.
static MENU_PICK_SWIPE_HELD: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// The last press became a page swipe: its release is not a dish tap.
static MENU_PICK_SWIPE_TOOK_PRESS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn menu_pick_swipe_held() -> bool {
    MENU_PICK_SWIPE_HELD.load(std::sync::atomic::Ordering::Relaxed)
}

fn menu_pick_swipe_took_press() -> bool {
    MENU_PICK_SWIPE_TOOK_PRESS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Horizontal pager stepped scroll (one “page” per category jump).
struct MenuPickScrollAnim {
    step_x: Vec<f64>,
    step_i: usize,
    step_start: std::time::Instant,
    step_duration: f64,
}

fn menu_pick_scroll_anim() -> &'static Mutex<Option<MenuPickScrollAnim>> {
    static A: OnceLock<Mutex<Option<MenuPickScrollAnim>>> = OnceLock::new();
    A.get_or_init(|| Mutex::new(None))
}

fn menu_pick_scroll_anim_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Android: open the books on the first NextFrame so the GL surface can present
/// `pass.clear_color` before `ensure_store` + `reload_all` run on the UI thread.
fn android_deferred_store_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Android: after shell paint, run `reload_all` + full chrome (products /
/// customers SQL must not own the first SurfaceView frames).
fn deferred_android_reload_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// After DeviceSetup role open: paint ClientPair on this frame, run full
/// `sync_chrome` on the next so Cancel stays live during the transition.
fn deferred_role_open_sync_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Print bill / Send KOT: status and paper queue on this frame; full chrome next.
fn deferred_till_sync_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Party Pick: memory chrome this frame; ledger / open bills / attachments next
/// — never run that SQL under the Pick click (busy_timeout looked like a freeze).
fn deferred_party_detail_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Settings hub after a peer jump: one follow-up full redraw once layout has
/// the newly visible ScrollYView sized (blank body until hover otherwise).
fn deferred_settings_paint_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// Books home stat cards: navigate this frame, `books_overview` SQL next.
fn deferred_books_overview_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

/// History clear / similar: status this frame, `reload_all` next.
fn deferred_reload_all_frame() -> &'static Mutex<Option<NextFrame>> {
    static F: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(None))
}

fn menu_pick_scroll_programmatic() -> bool {
    menu_pick_scroll_anim().lock().unwrap().is_some()
}

fn menu_pick_tab_keys(st: &AppState) -> Vec<Option<String>> {
    let cats = st.menu_categories();
    let mut keys = vec![
        None,
        Some(MENU_FREQUENT.to_string()),
        Some(MENU_ADDED.to_string()),
    ];
    keys.extend(cats.into_iter().map(|c| Some(c.id.clone())));
    keys
}

fn menu_pick_tab_index(keys: &[Option<String>], category: &Option<String>) -> usize {
    keys.iter().position(|k| k == category).unwrap_or(0)
}

fn queue_menu_pick_tab_from_scroll(idx: usize) {
    if menu_pick_scroll_programmatic() {
        return;
    }
    let st = app_state().lock().unwrap();
    if !st.menu_pick_open || !st.menu_filter.trim().is_empty() {
        return;
    }
    let keys = menu_pick_tab_keys(&st);
    if idx >= keys.len() {
        return;
    }
    let cat = keys.get(idx).cloned().flatten();
    if st.menu_category == cat {
        return;
    }
    drop(st);
    *pending_menu_pick_tab().lock().unwrap() = Some(idx);
}

/// Settings → Sidebar list reordered (↑↓); App syncs chrome when taken.
fn sidebar_order_dirty() -> &'static Mutex<bool> {
    static FLAG: OnceLock<Mutex<bool>> = OnceLock::new();
    FLAG.get_or_init(|| Mutex::new(false))
}

/// The printer checklist whose Find printers row opened the Printers sheet;
/// closing the sheet reopens it with the printers just found.
fn printers_modal_return() -> &'static Mutex<Option<SuggestField>> {
    static SLOT: OnceLock<Mutex<Option<SuggestField>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

/// Font Awesome solid (`WorldFonts` icons member): chevron-right / chevron-down.
/// Noto Sans often has no ▸/▾, so those looked like missing icons.
const ACCORDION_MARK_CLOSED: &str = "\u{f054}";
const ACCORDION_MARK_OPEN: &str = "\u{f078}";

/// Section / list open-close height animation (~220ms ease-out).
/// `from`/`to` are visual progress 0 = collapsed, 1 = expanded.
#[derive(Clone)]
struct AccordionAnim {
    from: f64,
    to: f64,
    content_h: f64,
    started: std::time::Instant,
}

/// Height tweens for SuggestList / StationCheckList / pick lists (keyed by field or widget id).
fn list_height_anims() -> &'static Mutex<std::collections::HashMap<String, AccordionAnim>> {
    static ANIMS: OnceLock<Mutex<std::collections::HashMap<String, AccordionAnim>>> = OnceLock::new();
    ANIMS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

/// Keys that were visually open last frame (so close can tween from full height).
fn list_height_drawn() -> &'static Mutex<std::collections::HashSet<String>> {
    static DRAWN: OnceLock<Mutex<std::collections::HashSet<String>>> = OnceLock::new();
    DRAWN.get_or_init(|| Mutex::new(std::collections::HashSet::new()))
}

/// Drive open/close height for a dropdown list. Returns `(height, should_draw)`.
/// True while a dropdown height tween runs for `key` (non-blocking for draw).
fn list_height_tweening(key: &str) -> bool {
    list_height_anims()
        .try_lock()
        .ok()
        .is_some_and(|m| m.contains_key(key))
}

fn list_height_tween(key: &str, logic_open: bool, full_h: f64) -> (f64, bool) {
    let now = std::time::Instant::now();
    let Ok(mut anims) = list_height_anims().try_lock() else {
        return if logic_open {
            (full_h.max(0.0), full_h > 0.5)
        } else {
            (0.0, false)
        };
    };
    let Ok(mut drawn) = list_height_drawn().try_lock() else {
        return if logic_open {
            (full_h.max(0.0), full_h > 0.5)
        } else {
            (0.0, false)
        };
    };
    let was_drawn = drawn.contains(key);
    let current_p = anims
        .get(key)
        .map(|a| accordion_anim_progress(a, now).0);
    let want_to = if logic_open { 1.0 } else { 0.0 };

    if logic_open && !was_drawn {
        let from = current_p.unwrap_or(0.0);
        anims.insert(
            key.to_string(),
            AccordionAnim {
                from,
                to: 1.0,
                content_h: full_h.max(1.0),
                started: now,
            },
        );
        drawn.insert(key.to_string());
    } else if !logic_open && was_drawn {
        let from = current_p.unwrap_or(1.0);
        let content_h = anims
            .get(key)
            .map(|a| a.content_h)
            .unwrap_or(full_h)
            .max(1.0);
        anims.insert(
            key.to_string(),
            AccordionAnim {
                from,
                to: 0.0,
                content_h,
                started: now,
            },
        );
        // Drop drawn so we do not re-start close every frame; anim keeps drawing.
        drawn.remove(key);
    } else if logic_open {
        drawn.insert(key.to_string());
        if let Some(a) = anims.get_mut(key) {
            if full_h > 1.0 {
                a.content_h = full_h;
            }
            // Reverse a mid-close if the list opened again.
            if a.to <= 0.0 {
                let from = current_p.unwrap_or(0.0);
                a.from = from;
                a.to = 1.0;
                a.started = now;
            }
        }
    } else if anims.get(key).map(|a| a.to > 0.5).unwrap_or(false) {
        // Logic flipped closed while opening — reverse from current progress.
        let from = current_p.unwrap_or(0.0);
        let content_h = anims
            .get(key)
            .map(|a| a.content_h)
            .unwrap_or(full_h.max(1.0));
        anims.insert(
            key.to_string(),
            AccordionAnim {
                from,
                to: 0.0,
                content_h,
                started: now,
            },
        );
    }

    if let Some(a) = anims.get(key).cloned() {
        let (p, done) = accordion_anim_progress(&a, now);
        let h = a.content_h * p;
        if done {
            anims.remove(key);
            if want_to <= 0.0 {
                drawn.remove(key);
                return (0.0, false);
            }
            return (a.content_h, true);
        }
        return (h, true);
    }
    if logic_open {
        (full_h.max(0.0), full_h > 0.5)
    } else {
        drawn.remove(key);
        (0.0, false)
    }
}

/// True when any dropdown height tween is still running (keeps NextFrame alive).
fn list_height_anims_live() -> bool {
    let now = std::time::Instant::now();
    let Ok(anims) = list_height_anims().try_lock() else {
        return false;
    };
    anims
        .values()
        .any(|a| !accordion_anim_progress(a, now).1)
}


fn accordion_anims() -> &'static Mutex<std::collections::HashMap<String, AccordionAnim>> {
    static ANIMS: OnceLock<Mutex<std::collections::HashMap<String, AccordionAnim>>> = OnceLock::new();
    ANIMS.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

fn accordion_frame() -> &'static Mutex<Option<NextFrame>> {
    static FRAME: OnceLock<Mutex<Option<NextFrame>>> = OnceLock::new();
    FRAME.get_or_init(|| Mutex::new(None))
}

/// Side rail collapse/expand width tween (same duration as accordion).
struct RailWidthAnim {
    from: f64,
    to: f64,
    started: std::time::Instant,
}

fn rail_width_anim() -> &'static Mutex<Option<RailWidthAnim>> {
    static ANIM: OnceLock<Mutex<Option<RailWidthAnim>>> = OnceLock::new();
    ANIM.get_or_init(|| Mutex::new(None))
}

const ACCORDION_ANIM_MS: f64 = 220.0;

fn accordion_ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn accordion_anim_progress(anim: &AccordionAnim, now: std::time::Instant) -> (f64, bool) {
    let t = now.duration_since(anim.started).as_secs_f64() * 1000.0 / ACCORDION_ANIM_MS;
    let p = accordion_ease(t);
    let progress = anim.from + (anim.to - anim.from) * p;
    (progress, t >= 1.0)
}

fn schedule_ui_tween_frame(cx: &mut Cx) {
    *accordion_frame().lock().unwrap() = Some(cx.new_next_frame());
}

fn accordion_estimate_h(key: &str) -> f64 {
    match key {
        "today" => 168.0,
        "bookings" | "bills" => 72.0,
        "payments" => 108.0,
        "outstanding" => 72.0,
        "bank" => 108.0,
        "floor_ops" => 220.0,
        "waitlist" | "resv" => 180.0,
        "floor_add" | "stations" => 140.0,
        "table_actions" => 120.0,
        "language" => 220.0,
        "role" => 160.0,
        "public_templates" => 220.0,
        "private_template" => 200.0,
        "menu_public_tmpl" => 180.0,
        "menu_private_tmpl" => 160.0,
        _ => 100.0,
    }
}

/// Set when a drag (not a click) ends on a nav item, so the Button's
/// resulting `clicked` action is ignored once instead of navigating.
fn nav_suppress_click() -> &'static Mutex<bool> {
    static SUPPRESS: OnceLock<Mutex<bool>> = OnceLock::new();
    SUPPRESS.get_or_init(|| Mutex::new(false))
}

/// Side rail width floor while the user drags the divider.
const RAIL_WIDTH_MIN: f64 = 148.0;
/// Default rail width (fits short chrome labels without ellipsis).
const RAIL_WIDTH_DEFAULT: f64 = 220.0;
/// Main column floor while resizing the rail (css px).
const MAIN_CONTENT_MIN: f64 = 360.0;

/// Linux often emits both MouseButton::BACK and XF86Back for one click.
fn nav_gesture_ok() -> bool {
    static LAST: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
    let last = LAST.get_or_init(|| Mutex::new(None));
    let mut guard = last.lock().unwrap();
    let now = std::time::Instant::now();
    if let Some(prev) = *guard
        && now.duration_since(prev) < Duration::from_millis(140)
    {
        return false;
    }
    *guard = Some(now);
    true
}

/// Visit-root double-Back-to-exit window (onboarding DeviceSetup + main till).
const EXIT_BACK_SECS: u64 = 10;

fn exit_back_armed_at() -> &'static Mutex<Option<std::time::Instant>> {
    static SLOT: OnceLock<Mutex<Option<std::time::Instant>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn clear_exit_back_arm() {
    *exit_back_armed_at().lock().unwrap() = None;
}

/// First Back at visit root → snack; second within [`EXIT_BACK_SECS`] → leave.
fn note_exit_back_press(cx: &mut Cx) -> Result<bool, ()> {
    let now = std::time::Instant::now();
    let mut armed = exit_back_armed_at().lock().unwrap();
    if let Some(prev) = *armed
        && now.duration_since(prev) < Duration::from_secs(EXIT_BACK_SECS)
    {
        *armed = None;
        drop(armed);
        #[cfg(target_os = "android")]
        {
            let _ = cx;
            return Ok(false);
        }
        #[cfg(not(target_os = "android"))]
        {
            cx.quit();
            return Err(());
        }
    }
    *armed = Some(now);
    drop(armed);
    Ok(true)
}

/// Void and refund are Owner/Manager work. A cashier alone at
/// the counter should not have to hand the device over or log the manager in
/// mid-queue, so an Owner/Manager PIN typed on the spot stands in: the approver
/// becomes the recorded actor, and the note says who asked for it.
///
/// Returns the actor to record and the reason to store. When the actor may
/// already do this, nothing changes and no PIN is read.
fn approve_for(
    store: &Store,
    actor: &StaffMember,
    pin: &str,
    reason: &str,
) -> Result<(StaffMember, String), String> {
    if actor.role.can_void_refund() {
        return Ok((actor.clone(), reason.trim().to_string()));
    }
    let approver = store.verify_approval_pin(pin)?;
    Ok((
        approver.clone(),
        format!(
            "{} · approved by {} for {}",
            reason.trim(),
            approver.name,
            actor.name
        ),
    ))
}

/// A device's KOT line still waiting for the Server: `kot_id` groups it
/// under "Waiting to send"; `running_line_id` is this prefix + the job id.
const QUEUED_KOT: &str = "queued";
const QUEUED_LINE: &str = "queued:";

/// A table action done on this device (with bill text when one printed),
/// or sent to the Server — its answer shows when it comes back.
/// Print bill with no paper: the books already moved the table to Bill.
const BILL_ON_TABLE_NO_PAPER: &str =
    "the table is on Bill now; printing it again counts as a reprint";

/// The same for an order with no table (Counter / Takeaway / Delivery).
const BILL_PRINTED_NO_PAPER: &str =
    "the order is on Bill now; printing it again counts as a reprint";

/// The shift slip goes to the bill printer; say when it did not (the
/// drawer count is saved either way, and the slip stays on the ticket).
fn shift_slip_paper_note(sent: Result<print_share::ReceiptShare, String>) -> Option<String> {
    match sent {
        Ok(share) if share.opened => None,
        Ok(_) => Some(
            "shift slip not printed — no bill printer on this device (shop device: Settings → Bill & KOT format → Bill); the slip stays on the ticket"
                .into(),
        ),
        Err(e) => Some(format!("shift slip not printed ({e}); the slip stays on the ticket")),
    }
}

enum Acted {
    Here(Option<String>),
    Sent,
}

/// Whose saved phone sign-in sends a job: a staff id, or "owner".
fn lan_key(member: &StaffMember) -> String {
    if member.is_owner() { "owner".into() } else { member.id.clone() }
}

/// UI-thread stall meter (every app has its own copy). One event that takes
/// this long froze the window for that long: taps queue up, a Cancel cannot
/// paint, Android may show "isn't responding". Each one is logged with the
/// event and the screen (`Kumkaj stall:` in the log, `ui_stall` in local
/// diagnostics) so the slow path can be moved off the UI thread with
/// Progress + Cancel (DEV.md 7b). Long ones (≥ 1 s) are warnings.
const UI_STALL_LOG_MS: f64 = 250.0;

/// `KUMKAJ_STALL_LOG_MS=16` logs every event slower than one frame — for
/// measuring tap-to-screen time (dish taps, search). Read once.
fn stall_log_ms() -> f64 {
    static MS: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *MS.get_or_init(|| {
        std::env::var("KUMKAJ_STALL_LOG_MS")
            .ok()
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| *v >= 1.0)
            .unwrap_or(UI_STALL_LOG_MS)
    })
}

/// Bill & KOT format autosave: written this long after the last edit (or at
/// once on a tab switch / leaving the screen). Short enough that nothing is
/// lost to an app switch, long enough that typing is not saved per letter.
const FORMAT_AUTOSAVE_SECS: f64 = 0.8;

fn note_ui_stall(event: &Event, took: Duration, tree: (u64, u64, u64, u64, u64)) {
    let ms = took.as_secs_f64() * 1000.0;
    let parts = take_stall_spans();
    if ms < stall_log_ms() {
        return;
    }
    // Never wait on app_state here: a stall is often a long holder of it.
    let screen = app_state()
        .try_lock()
        .map(|st| format!("{:?}", st.screen))
        .unwrap_or_else(|_| "busy".into());
    let msg = if parts.is_empty() {
        format!("{} took {:.0} ms on {}", event.name(), ms, screen)
    } else {
        format!("{} took {:.0} ms on {} — {parts}", event.name(), ms, screen)
    };
    // Widget lookups: a cold path cache walks every node per lookup.
    let msg = if tree.2 > 0 {
        format!(
            "{msg} [lookups {} misses {} walked {} invalidations {} unstored {}]",
            tree.0, tree.1, tree.2, tree.3, tree.4
        )
    } else {
        msg
    };
    makepad_widgets::log!("Kumkaj stall: {msg}");
    if ms >= 1000.0 {
        diag::warn(diag::Cat::Ui, "ui_stall", &msg);
    } else {
        diag::info(diag::Cat::Ui, "ui_stall", &msg);
    }
}

thread_local! {
    /// Named slow parts of the event being handled (`stall_span`), read by
    /// `note_ui_stall` so a stall line says *what* was slow, not just which
    /// event. Cleared after every event.
    static STALL_SPANS: std::cell::RefCell<Vec<(&'static str, f64)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Times one heavy part of the UI thread's work (`let _span = stall_span("sync_chrome");`).
/// Only parts ≥ 20 ms are kept; nested spans each report their own time.
struct StallSpan {
    name: &'static str,
    started: Instant,
}

impl Drop for StallSpan {
    fn drop(&mut self) {
        let ms = self.started.elapsed().as_secs_f64() * 1000.0;
        // Measuring (`KUMKAJ_STALL_LOG_MS` below the default): count every
        // span, so "dish_grid_draw 25×" shows how often a part ran.
        if ms >= 20.0 || stall_log_ms() < UI_STALL_LOG_MS {
            STALL_SPANS.with(|s| s.borrow_mut().push((self.name, ms)));
        }
    }
}

fn stall_span(name: &'static str) -> StallSpan {
    StallSpan {
        name,
        started: Instant::now(),
    }
}

/// "sync_chrome 3× 840 ms, reload_all 1× 410 ms" — the slow parts of the
/// event just handled, largest first. Empties the list for the next event.
fn take_stall_spans() -> String {
    let spans = STALL_SPANS.with(|s| std::mem::take(&mut *s.borrow_mut()));
    let mut by_name: Vec<(&'static str, usize, f64)> = Vec::new();
    for (name, ms) in spans {
        match by_name.iter_mut().find(|(n, _, _)| *n == name) {
            Some(e) => {
                e.1 += 1;
                e.2 += ms;
            }
            None => by_name.push((name, 1, ms)),
        }
    }
    by_name.sort_by(|a, b| b.2.total_cmp(&a.2));
    by_name
        .iter()
        .take(6)
        .map(|(n, c, ms)| format!("{n} {c}× {ms:.0} ms"))
        .collect::<Vec<_>>()
        .join(", ")
}
