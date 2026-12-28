// App updates on screen (app_update.rs does the work): the bar above the
// tabs, Settings → App updates, the look twice a day, and Restart.
//
// Rules (owner, 2026-12-28; AGENTS.md): every platform its standard way;
// nothing installs or restarts by itself; an order on this device is never
// cut off; a copy of the books is saved before the restart.

/// What the update screens keep between ticks (UI thread only).
struct UpdUi {
    timer: Timer,
    /// When the app started: the first look waits a little.
    started: Option<Instant>,
    /// Waiting for Play's answer (the activity is asked on each tick).
    play_waiting: bool,
    /// Play failed: the update file decides (Android outside Play).
    play_failed: bool,
    /// A look the person asked for (an error is shown).
    asked: bool,
    /// After an install that seemed to fail: this app's own file as it was
    /// at start, watched until then for the installer finishing late.
    exe_watch: Option<(PathBuf, ExeStamp, Instant)>,
}

type ExeStamp = (u64, Option<std::time::SystemTime>, Option<std::time::SystemTime>);

/// How long a late installer is waited for.
const LATE_INSTALL_WATCH_SECS: u64 = 15 * 60;

fn upd_ui() -> &'static Mutex<UpdUi> {
    static S: OnceLock<Mutex<UpdUi>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(UpdUi {
            timer: Timer::empty(),
            started: None,
            play_waiting: false,
            play_failed: false,
            asked: false,
            exe_watch: None,
        })
    })
}

/// Seconds after start before the first look by itself.
const UPDATE_FIRST_LOOK_SECS: u64 = 30;

/// This device's own folder for app (not shop) data.
fn update_data_dir() -> Option<PathBuf> {
    let base = app_state().lock().unwrap().data_base.clone();
    base.or_else(|| store::data_dir().ok())
}

/// The channel, Play counting as Android-outside-Play once Play has failed.
fn update_channel() -> app_update::Channel {
    let ch = app_update::channel();
    if ch == app_update::Channel::Play && upd_ui().lock().unwrap().play_failed {
        app_update::Channel::AndroidOther
    } else {
        ch
    }
}

impl App {
    /// Startup: the tick timer, and (Android) who installed this copy.
    fn start_app_updates(&mut self, cx: &mut Cx) {
        app_update::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
        #[cfg(target_os = "android")]
        {
            let who = app_update::play("installer");
            app_update::set_android_installer(&who);
        }
        // The helper that installed (or failed to install) the last update
        // leaves a note: a failed one is said in the bar and in Settings,
        // and this app's file is watched in case the installer finishes late.
        let mut watch = None;
        if let Some(dir) = update_data_dir() {
            app_update::remove_partial_downloads(&dir);
            if let Some(note) = app_update::take_install_result(&dir)
                && !note.ok
            {
                app_update::update_status(|s| {
                    s.phase = app_update::Phase::Failed("upd_err_install");
                    s.version = note.version.clone();
                });
                watch = std::env::current_exe()
                    .ok()
                    .and_then(|exe| app_update::exe_stamp(&exe).map(|st| (exe, st, Instant::now())));
            }
        }
        {
            let mut u = upd_ui().lock().unwrap();
            u.started = Some(Instant::now());
            u.timer = cx.start_interval(2.0);
            u.exe_watch = watch;
        }
        self.paint_app_updates(cx);
    }

    /// An installer that went on after the app opened again: once this
    /// app's own file changes, the new version is there and a restart
    /// starts it (instead of "could not start").
    fn watch_late_install(&mut self, cx: &mut Cx) {
        let Some((exe, was, since)) = upd_ui().lock().unwrap().exe_watch.clone() else {
            return;
        };
        let failed = app_update::status().phase == app_update::Phase::Failed("upd_err_install");
        if !failed || since.elapsed() >= Duration::from_secs(LATE_INSTALL_WATCH_SECS) {
            upd_ui().lock().unwrap().exe_watch = None;
            return;
        }
        if app_update::exe_stamp(&exe).is_some_and(|now| now != was) {
            upd_ui().lock().unwrap().exe_watch = None;
            diag::info(diag::Cat::System, "update_late_install", "the new version arrived after the restart");
            app_update::update_status(|s| s.phase = app_update::Phase::Installed);
            self.paint_app_updates(cx);
        }
    }

    /// Timer: Play's answers, and the look twice a day.
    fn tick_app_updates(&mut self, cx: &mut Cx, e: &TimerEvent) -> bool {
        let (ours, play_waiting, started) = {
            let u = upd_ui().lock().unwrap();
            (u.timer.is_timer(e).is_some(), u.play_waiting, u.started)
        };
        if !ours {
            return false;
        }
        if play_waiting {
            self.poll_play_update(cx);
        }
        self.watch_late_install(cx);
        let warmed = started.is_some_and(|t| t.elapsed() >= Duration::from_secs(UPDATE_FIRST_LOOK_SECS));
        if warmed
            && !app_update::busy()
            && !play_waiting
            && matches!(
                app_update::status().phase,
                app_update::Phase::Idle | app_update::Phase::UpToDate | app_update::Phase::Available | app_update::Phase::Ready
            )
            && let Some(dir) = update_data_dir()
            && app_update::check_due(&app_update::load_prefs(&dir), chrono::Local::now())
        {
            self.begin_update_check(cx, false);
        }
        true
    }

    /// Look for a new version: Play asks Play; the others read the signed
    /// update file (or the Store) on a worker.
    fn begin_update_check(&mut self, cx: &mut Cx, asked: bool) {
        let channel = update_channel();
        let Some(dir) = update_data_dir() else {
            return;
        };
        upd_ui().lock().unwrap().asked = asked;
        if channel == app_update::Channel::Play {
            app_update::play("check");
            app_update::update_status(|s| {
                if !matches!(s.phase, app_update::Phase::Downloading(_) | app_update::Phase::Ready) {
                    s.phase = app_update::Phase::Checking;
                }
            });
            // Asked or not, the twice-a-day clock restarts.
            let mut p = app_update::load_prefs(&dir);
            p.last_check = chrono::Local::now().to_rfc3339();
            app_update::save_prefs(&dir, &p);
            upd_ui().lock().unwrap().play_waiting = true;
            self.paint_app_updates(cx);
            return;
        }
        app_update::begin_check(endpoints::updates_url().to_string(), channel, dir, !asked);
        self.paint_app_updates(cx);
    }

    /// Read Play's state (the activity keeps it) into the status.
    fn poll_play_update(&mut self, cx: &mut Cx) {
        use app_update::{Phase, PlayNews};
        let answer = app_update::play("state");
        let Some(news) = app_update::play_answer(&answer) else {
            return;
        };
        let mut keep_waiting = false;
        match news {
            PlayNews::Error => {
                // Not from Play here (a test copy, no Play Store, offline):
                // the update file and the Play listing instead.
                let asked = {
                    let mut u = upd_ui().lock().unwrap();
                    u.play_waiting = false;
                    u.play_failed = true;
                    u.asked
                };
                if let Some(dir) = update_data_dir() {
                    app_update::begin_check(
                        endpoints::updates_url().to_string(),
                        app_update::Channel::AndroidOther,
                        dir,
                        !asked,
                    );
                }
                self.paint_app_updates(cx);
                return;
            }
            PlayNews::UpToDate => app_update::update_status(|s| {
                s.phase = Phase::UpToDate;
                s.version.clear();
                s.checked_at = chrono::Local::now().to_rfc3339();
            }),
            PlayNews::Available | PlayNews::Listing | PlayNews::Canceled => app_update::update_status(|s| {
                s.phase = Phase::Available;
                s.open_listing = news == PlayNews::Listing;
                s.checked_at = chrono::Local::now().to_rfc3339();
            }),
            PlayNews::Downloading(pct) => {
                keep_waiting = true;
                app_update::update_status(|s| s.phase = Phase::Downloading(pct));
            }
            PlayNews::Downloaded => app_update::update_status(|s| s.phase = Phase::Ready),
            PlayNews::Installing => {
                keep_waiting = true;
                app_update::update_status(|s| s.phase = Phase::Installing);
            }
        }
        upd_ui().lock().unwrap().play_waiting = keep_waiting;
        self.paint_app_updates(cx);
    }

    /// The person may handle updates here: unlocked, with Settings.
    fn may_update_app(&self) -> bool {
        app_state()
            .lock()
            .unwrap()
            .session
            .as_ref()
            .is_some_and(|s| s.can_access_settings())
    }

    /// Bar and panel, from the status.
    fn paint_app_updates(&mut self, cx: &mut Cx) {
        self.paint_update_bar(cx);
        if app_state().lock().unwrap().settings_panel == Some("updates") {
            self.paint_updates_panel(cx);
        }
    }

    /// "Khaynjo 1.0.13" or "A new Khaynjo" (Play gives no version name).
    fn update_name(st: &app_update::Status) -> String {
        if st.version.is_empty() {
            app_t("upd_new_khaynjo")
        } else {
            format!("Khaynjo {}", st.version)
        }
    }

    fn paint_update_bar(&mut self, cx: &mut Cx) {
        use app_update::Phase;
        let st = app_update::status();
        let later = update_data_dir().is_some_and(|d| {
            app_update::later_active(&app_update::load_prefs(&d), &st.version, chrono::Local::now())
        });
        let name = Self::update_name(&st);
        let (show, text, button) = match &st.phase {
            Phase::Available if !later => (
                true,
                app_t("upd_available").replace("{name}", &name),
                Some(app_t("upd_btn_update")),
            ),
            Phase::Downloading(pct) => (
                true,
                app_t("upd_bar_downloading").replace("{name}", &name).replace("{pct}", &pct.to_string()),
                None,
            ),
            Phase::Ready if !later => (
                true,
                app_t("upd_bar_ready").replace("{name}", &name),
                Some(app_t("upd_btn_restart")),
            ),
            Phase::Installing => (true, app_t("upd_bar_installing"), None),
            Phase::Installed => (
                true,
                app_t("upd_bar_ready").replace("{name}", &name),
                Some(app_t("upd_btn_restart")),
            ),
            Phase::Failed("upd_err_install") => (true, app_t("upd_err_install"), None),
            _ => (false, String::new(), None),
        };
        // Settings → App updates already says all of it.
        let on_panel = {
            let st = app_state().lock().unwrap();
            st.screen == Screen::Settings && st.settings_panel == Some("updates")
        };
        let show = show && !on_panel && self.may_update_app();
        let bar = self.ui.view(cx, ids!(update_bar));
        if bar.visible() != show {
            bar.set_visible(cx, show);
        }
        if show {
            self.ui.widget(cx, ids!(update_bar_label)).set_text(cx, &plain_display_text(&text));
            let btn = self.ui.button(cx, ids!(update_bar_btn));
            btn.set_visible(cx, button.is_some());
            if let Some(b) = button {
                btn.set_text(cx, &b);
            }
            // Later puts away an offer; a download or a ready update stays
            // until done (the panel still has it).
            self.ui
                .button(cx, ids!(update_bar_later))
                .set_visible(cx, matches!(st.phase, Phase::Available | Phase::Ready | Phase::Installed | Phase::Failed(_)));
        }
        bar.redraw(cx);
    }

    fn paint_updates_panel(&mut self, cx: &mut Cx) {
        use app_update::Phase;
        let st = app_update::status();
        let channel = update_channel();
        let name = Self::update_name(&st);
        self.ui
            .widget(cx, ids!(h_updates))
            .set_text(cx, &plain_display_text(&app_t("settings_sec_updates")));
        self.ui
            .widget(cx, ids!(updates_help))
            .as_info_help()
            .set_tip(&plain_display_text(&app_t("upd_help")));
        let version = app_t("upd_this_version")
            .replace("{version}", app_update::CURRENT_VERSION)
            .replace("{source}", &app_t(channel.source_key()));
        self.ui.widget(cx, ids!(upd_version_label)).set_text(cx, &plain_display_text(&version));
        let status = match &st.phase {
            Phase::Idle => String::new(),
            Phase::Checking => app_t("upd_checking"),
            Phase::UpToDate => app_t("upd_up_to_date"),
            Phase::Available => app_t("upd_available").replace("{name}", &name),
            Phase::Downloading(pct) => app_t("upd_bar_downloading").replace("{name}", &name).replace("{pct}", &pct.to_string()),
            Phase::Ready | Phase::Installed => app_t("upd_bar_ready").replace("{name}", &name),
            Phase::Installing => app_t("upd_bar_installing"),
            Phase::Failed(key) => app_t(key),
        };
        let mut status = status;
        if let Some(t) = chrono::DateTime::parse_from_rfc3339(&st.checked_at).ok()
            && !matches!(st.phase, Phase::Checking | Phase::Idle)
        {
            let at = app_t("upd_last_checked").replace("{time}", &t.with_timezone(&chrono::Local).format("%d %b %H:%M").to_string());
            status = if status.is_empty() { at } else { format!("{status}\n{at}") };
        }
        self.ui.widget(cx, ids!(upd_status_label)).set_text(cx, &plain_display_text(&status));
        // What the action does, said before the tap.
        let note = match (&st.phase, channel) {
            (_, app_update::Channel::None) => app_t("upd_note_dev"),
            (Phase::Ready | Phase::Installed, _) => app_t("upd_note_restart"),
            (Phase::Available, _) if st.open_listing => app_t("upd_note_listing"),
            (Phase::Available, app_update::Channel::Play) => app_t("upd_note_play"),
            (Phase::Available, app_update::Channel::MsStore) => app_t("upd_note_store"),
            (Phase::Available, _) => app_t("upd_note_download"),
            _ => String::new(),
        };
        self.ui.widget(cx, ids!(upd_note_label)).set_text(cx, &plain_display_text(&note));
        let action = match &st.phase {
            Phase::Available if st.open_listing => Some(app_t(if channel == app_update::Channel::MsStore {
                "upd_btn_open_store"
            } else {
                "upd_btn_open_play"
            })),
            Phase::Available => Some(app_t("upd_btn_update")),
            Phase::Ready | Phase::Installed => Some(app_t("upd_btn_restart")),
            Phase::Failed(_) if st.open_listing => Some(app_t(if channel == app_update::Channel::MsStore {
                "upd_btn_open_store"
            } else {
                "upd_btn_open_play"
            })),
            _ => None,
        };
        let btn = self.ui.button(cx, ids!(upd_action));
        btn.set_visible(cx, action.is_some());
        if let Some(a) = action {
            btn.set_text(cx, &a);
        }
        let busy = app_update::busy() || matches!(st.phase, Phase::Checking | Phase::Downloading(_) | Phase::Installing);
        let check = self.ui.button(cx, ids!(upd_check));
        check.set_text(cx, &app_t("upd_btn_check"));
        check.set_visible(cx, !busy && channel != app_update::Channel::None);
        self.ui.view(cx, ids!(settings_panel_updates)).redraw(cx);
    }

    /// Update / Restart / Open the store, from the bar or the panel.
    fn app_update_action(&mut self, cx: &mut Cx) {
        use app_update::{Channel, Phase};
        if !self.may_update_app() {
            return;
        }
        let st = app_update::status();
        let channel = update_channel();
        let Some(dir) = update_data_dir() else {
            return;
        };
        match st.phase {
            Phase::Available | Phase::Failed(_) if st.open_listing => {
                if let Some(url) = app_update::listing_url(channel)
                    && let Err(e) = cloud_auth::open_url(&url)
                {
                    self.show_refusal(cx, e);
                }
            }
            Phase::Available => match channel {
                Channel::Play => {
                    // Play's own sheet asks and downloads in the background.
                    app_update::play("start");
                    upd_ui().lock().unwrap().play_waiting = true;
                }
                Channel::MsStore | Channel::Msi | Channel::Linux => {
                    app_update::begin_download(channel, dir);
                }
                _ => {}
            },
            Phase::Ready | Phase::Installed => self.restart_to_update(cx, channel, &st, &dir),
            Phase::Failed(_) => self.begin_update_check(cx, true),
            _ => {}
        }
        self.paint_app_updates(cx);
    }

    /// Restart into the new version: only with no order open on this
    /// device, and after a copy of the books is saved.
    fn restart_to_update(&mut self, cx: &mut Cx, channel: app_update::Channel, st: &app_update::Status, dir: &Path) {
        let (cart_open, backup) = {
            let st_app = app_state().lock().unwrap();
            let cart_open = !st_app.cart.lines.is_empty();
            let backup = if cart_open {
                None
            } else {
                // The books this device has open (a tablet paired to a shop
                // device has its own copy too).
                st_app.store.as_ref().map(|s| app_update::backup_before_update(s, &st.version))
            };
            (cart_open, backup)
        };
        if cart_open {
            self.show_refusal(cx, app_t("upd_finish_order_first"));
            return;
        }
        if let Some(Err(e)) = backup {
            self.show_refusal(cx, app_t("upd_backup_failed").replace("{error}", &e));
            return;
        }
        if st.phase == app_update::Phase::Installed {
            // Already on this device: just open it again.
            match app_update::launch_restart(dir) {
                Ok(()) => {
                    app_update::update_status(|s| s.phase = app_update::Phase::Installing);
                    self.paint_app_updates(cx);
                    diag::info(diag::Cat::System, "update_restart", "into the version already installed");
                    cx.quit();
                }
                Err(e) => {
                    diag::warn(diag::Cat::System, "update_restart", &e);
                    self.show_refusal(cx, app_t("upd_err_install"));
                }
            }
            return;
        }
        match channel {
            app_update::Channel::Play => {
                app_update::update_status(|s| s.phase = app_update::Phase::Installing);
                // Play installs and opens the app again.
                app_update::play("complete");
                upd_ui().lock().unwrap().play_waiting = true;
            }
            app_update::Channel::MsStore => {
                app_update::begin_store_install();
            }
            app_update::Channel::Msi | app_update::Channel::Linux => {
                let Some(file) = st.file.clone() else {
                    return;
                };
                // Checked again right before it runs.
                let good = st
                    .release
                    .as_ref()
                    .is_some_and(|r| app_update::sha256_file(&file).is_ok_and(|s| s.eq_ignore_ascii_case(&r.sha256)));
                if !good {
                    app_update::update_status(|s| s.phase = app_update::Phase::Failed("upd_err_download"));
                    self.paint_app_updates(cx);
                    return;
                }
                match app_update::launch_installer(channel, &file, dir, &st.version) {
                    Ok(()) => {
                        app_update::update_status(|s| s.phase = app_update::Phase::Installing);
                        self.paint_app_updates(cx);
                        diag::info(diag::Cat::System, "update_restart", format!("to {}", st.version));
                        cx.quit();
                    }
                    Err(e) => {
                        diag::warn(diag::Cat::System, "update_install", &e);
                        app_update::update_status(|s| s.phase = app_update::Phase::Failed("upd_err_install"));
                    }
                }
            }
            _ => {}
        }
        self.paint_app_updates(cx);
    }

    /// Bar and panel buttons.
    fn handle_app_update_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(update_bar_btn)).clicked(actions)
            || self.ui.button(cx, ids!(upd_action)).clicked(actions)
        {
            self.app_update_action(cx);
        }
        if self.ui.button(cx, ids!(update_bar_later)).clicked(actions) {
            let st = app_update::status();
            if matches!(st.phase, app_update::Phase::Failed(_)) {
                // Read: the bar goes, Settings → App updates can try again.
                app_update::update_status(|s| s.phase = app_update::Phase::Idle);
                self.paint_app_updates(cx);
                return;
            }
            if let Some(dir) = update_data_dir() {
                app_update::note_later(&dir, &st.version);
            }
            if matches!(st.phase, app_update::Phase::Ready | app_update::Phase::Installed) {
                // Ready stays in Settings → App updates; the bar goes.
                self.ui.view(cx, ids!(update_bar)).set_visible(cx, false);
                self.ui.redraw(cx);
            } else {
                self.paint_app_updates(cx);
            }
        }
        if self.ui.button(cx, ids!(upd_check)).clicked(actions) {
            self.begin_update_check(cx, true);
        }
    }
}
