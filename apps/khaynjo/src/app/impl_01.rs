impl App {
fn set_status(&mut self, cx: &mut Cx, msg: impl Into<String>) {
        // Callers must pass an owned string. Never
        // `set_status(cx, app_state().lock().unwrap().t(...))` — that keeps the
        // MutexGuard alive across this call and deadlocks here (DEV.md).
        let msg = msg.into();
        // In the person's language; the colour comes from what it says in
        // English (a translated "wrong PIN" stays red and shows while locked).
        let shown = app_shown(&msg);
        self.show_shown(cx, shown);
    }

    /// Sales: an Amend / Void / Refund went through. Says so (the action only
    /// wrote the status, so nothing showed and people pressed again, making a
    /// second revision) and empties the reason and PIN, which belong to this
    /// action only.
    fn show_sale_action_done(&mut self, cx: &mut Cx) {
        self.clear_sale_action_fields(cx);
        self.say_status(cx);
    }

    /// Show what an action wrote into the status. Most screens have no status
    /// strip, so a save that only wrote it (Expense logged, Staff renamed…)
    /// showed nothing and looked dead.
    fn say_status(&mut self, cx: &mut Cx) {
        let msg = app_state().lock().unwrap().status.clone();
        if !msg.trim().is_empty() {
            self.set_status(cx, msg);
        }
    }

    /// Sales: the reason and manager PIN typed for one sale never carry over
    /// to the next sale picked.
    fn clear_sale_action_fields(&mut self, cx: &mut Cx) {
        self.ui.text_input(cx, ids!(reason_input)).set_text(cx, "");
        self.ui.text_input(cx, ids!(approval_pin_input)).set_text(cx, "");
    }

    /// A status already read into the person's language (`locale::Shown`):
    /// the status line, and a toast coloured by its English.
    fn show_shown(&mut self, cx: &mut Cx, shown: locale::Shown) {
        let kind = snack::classify(&shown.english);
        self.put_status_line(cx, &shown.text);
        if !shown.text.trim().is_empty() {
            // Locked / pairing: still show Error, Warn, and Success (Wrong PIN,
            // Wrong pairing code, Paired…). Only suppress idle Info noise.
            let unlocked = app_state().lock().unwrap().session.is_some();
            if unlocked || !matches!(kind, SnackKind::Info) {
                self.put_snack(cx, kind, shown.text);
            }
        }
    }

    /// The status line alone (no toast), in the person's language.
    fn set_status_line_only(&mut self, cx: &mut Cx, msg: &str) {
        let text = if msg.trim().is_empty() {
            msg.to_string()
        } else {
            app_shown(msg).text
        };
        self.put_status_line(cx, &text);
    }

    /// The status line, `msg` already in the person's language.
    fn put_status_line(&mut self, cx: &mut Cx, msg: &str) {
        {
            let mut st = app_state().lock().unwrap();
            st.status = msg.to_string();
            // Sell has no footer strip — put pay/cart errors on the receipt line
            // so Split/Credit failures are visible on the counter screen.
            if matches!(
                st.screen,
                Screen::Pos | Screen::Credit | Screen::Sales | Screen::Menu
            ) {
                st.last_receipt = msg.to_string();
            }
        }
        self.ui
            .widget(cx, ids!(pin_status))
            .set_text(cx, &plain_display_text(msg));
        self.ui
            .widget(cx, ids!(device_setup_status))
            .set_text(cx, &plain_display_text(msg));
        self.ui
            .widget(cx, ids!(receipt_label))
            .set_text(cx, &plain_display_text(&ticket_status_line(msg)));
    }

    /// A worker's progress line ("Preparing desk…", "Importing… 3/12") on the
    /// status line. No snack: a toast per progress tick only flickered. The
    /// text is remembered so `clear_stale_work_status` takes it down when the
    /// job ends without a result message of its own.
    fn show_work_status(&mut self, cx: &mut Cx, msg: impl Into<String>) {
        let text = app_shown(&msg.into()).text;
        *work_status_shown().lock().unwrap() = Some(text.clone());
        self.put_status_line(cx, &text);
    }

    /// The job is over (no work status any more) but the status line still
    /// shows its progress text: clear it. A result the finish code wrote
    /// ("Backup created", an error) differs from the progress text and stays.
    /// Never waits on `app_state` — a long open may still hold it.
    fn clear_stale_work_status(&mut self, cx: &mut Cx) {
        if books_work_status().lock().unwrap().is_some() {
            return;
        }
        let Some(shown) = work_status_shown().lock().unwrap().take() else {
            return;
        };
        let stale = match app_state().try_lock() {
            Ok(st) => st.status == shown,
            Err(_) => {
                *work_status_shown().lock().unwrap() = Some(shown);
                return;
            }
        };
        if stale {
            self.set_status_line_only(cx, "");
        }
    }

    /// Ephemeral chrome snack (info / success / warn / error), in the
    /// person's language. Undo snack stays separate.
    fn show_snack(&mut self, cx: &mut Cx, kind: SnackKind, msg: impl Into<String>) {
        let msg = msg.into();
        if msg.trim().is_empty() {
            return;
        }
        let text = app_shown(&msg).text;
        self.put_snack(cx, kind, text);
    }

    /// The snack, `msg` already in the person's language.
    fn put_snack(&mut self, cx: &mut Cx, kind: SnackKind, msg: String) {
        let msg = msg.trim().to_string();
        if msg.is_empty() {
            return;
        }
        {
            let mut st = app_state().lock().unwrap();
            if !st.snack_text.trim().is_empty() && kind.priority() < st.snack_kind.priority() {
                return;
            }
            if !st.snack_timer.is_empty() {
                cx.stop_timer(st.snack_timer);
            }
            let secs = kind.duration_secs(st.snack_secs);
            st.snack_text = msg;
            st.snack_kind = kind;
            st.snack_timer = cx.start_timeout(secs);
        }
        self.paint_app_snackbar(cx);
    }

    fn show_error(&mut self, cx: &mut Cx, msg: impl Into<String>) {
        self.show_kind(cx, SnackKind::Error, msg.into());
    }

    fn show_warn(&mut self, cx: &mut Cx, msg: impl Into<String>) {
        self.show_kind(cx, SnackKind::Warn, msg.into());
    }

    fn show_ok(&mut self, cx: &mut Cx, msg: impl Into<String>) {
        self.show_kind(cx, SnackKind::Success, msg.into());
    }

    /// Status line and snack of a kind the caller knows, in the person's language.
    fn show_kind(&mut self, cx: &mut Cx, kind: SnackKind, msg: String) {
        let text = app_shown(&msg).text;
        self.put_status_line(cx, &text);
        self.put_snack(cx, kind, text);
    }

    fn clear_snack(&mut self, cx: &mut Cx) {
        {
            let mut st = app_state().lock().unwrap();
            if !st.snack_timer.is_empty() {
                cx.stop_timer(st.snack_timer);
                st.snack_timer = Timer::empty();
            }
            st.snack_text.clear();
            st.snack_kind = SnackKind::Info;
        }
        self.paint_app_snackbar(cx);
    }

    fn paint_app_snackbar(&mut self, cx: &mut Cx) {
        let (visible, text, kind) = {
            let mut st = app_state().lock().unwrap();
            // Never show a blank bar (whitespace-only / cleared mid-frame).
            if st.snack_text.trim().is_empty() {
                if !st.snack_text.is_empty() {
                    st.snack_text.clear();
                }
                (false, String::new(), SnackKind::Info)
            } else {
                (true, st.snack_text.clone(), st.snack_kind)
            }
        };
        self.ui
            .view(cx, ids!(app_snackbar))
            .set_visible(cx, visible);
        let faces = [
            (ids!(snack_face_info), ids!(snack_label_info), SnackKind::Info),
            (ids!(snack_face_ok), ids!(snack_label_ok), SnackKind::Success),
            (ids!(snack_face_warn), ids!(snack_label_warn), SnackKind::Warn),
            (ids!(snack_face_err), ids!(snack_label_err), SnackKind::Error),
        ];
        // "No printer" warning on a device with none saved: Find printers
        // right on the warning (the Printers sheet) — not "go to Settings".
        let find_printers = visible && kind == SnackKind::Warn && {
            let st = app_state().lock().unwrap();
            st.device_role != DeviceRole::Client
                && st.printer_draft.printers.is_empty()
                && snack::wants_find_printers(&st.shown(&text).english)
        };
        let find_btn = self.ui.button(cx, ids!(snack_find_printers));
        if find_printers {
            let label = app_t("find_printers");
            if find_btn.text() != label {
                find_btn.set_text(cx, &label);
            }
        }
        find_btn.set_visible(cx, find_printers);
        for (face, label, k) in faces {
            let on = visible && kind == k;
            self.ui.view(cx, face).set_visible(cx, on);
            if on {
                self.ui
                    .widget(cx, label)
                    .set_text(cx, &plain_display_text(&text));
            } else {
                self.ui.widget(cx, label).set_text(cx, "");
            }
        }
    }

    /// Open SQLite using Makepad's platform data dir (Android getFilesDir).
    /// `dirs::data_dir` is often None on Android (no $HOME), which left
    /// `store = None` so Owner PIN OK could never unlock.
    fn ensure_store(&mut self, cx: &mut Cx) {
        let _span = stall_span("ensure_store");
        {
            let st = app_state().lock().unwrap();
            if st.store.is_some() {
                // Boot may have opened books without diagnostics; don't leave
                // Settings painting a fake Info chip forever.
                if let Some(base) = st.data_base.clone() {
                    drop(st);
                    diag::ensure_ready(&base, store::APP_ID, env!("CARGO_PKG_VERSION"));
                }
                return;
            }
        }
        self.resolve_data_base(cx);
        let opened = if let Some(dir) = cx.get_data_dir() {
            let base = PathBuf::from(dir);
            app_state().lock().unwrap().data_base = Some(base.clone());
            print_share::use_device_dir(&base);
            diag::ensure_ready(&base, store::APP_ID, env!("CARGO_PKG_VERSION"));
            local_servers::open_active_server(&base)
        } else {
            if let Ok(dir) = store::data_dir() {
                diag::ensure_ready(&dir, store::APP_ID, env!("CARGO_PKG_VERSION"));
            }
            Store::open_default()
        };
        let mut st = app_state().lock().unwrap();
        let _ = st.refresh_local_servers();
        match opened {
            Ok(store) => {
                st.status = String::new();
                st.store = Some(store);
                // Route from meta only — full reload_all (products, N+1
                // customers, …) stays off this call on Android so the first
                // GL frames can paint instead of a black SurfaceView.
                let (role_meta, locale_meta) = {
                    let store = st.store.as_ref().unwrap();
                    (
                        store.device_role().ok().flatten(),
                        store.locale_settings().ok(),
                    )
                };
                st.device_role = DeviceRole::from_meta(role_meta.as_deref());
                if let Some(locale) = locale_meta {
                    st.locale = locale;
                }
                #[cfg(not(target_os = "android"))]
                {
                    let _ = st.reload_all();
                }
                // Shelf keys → custom files off the UI thread (webp encode of
                // many dishes freezes the window). Clients fetch over LAN;
                // Android Server extracts the same assets/items pack from the APK.
                let shelf_job = if st.device_role == DeviceRole::Server {
                    st.store.as_ref().map(|s| s.db_path().to_path_buf())
                } else {
                    None
                };
                if let Some(store) = st.store.as_mut() {
                    let _ = store.set_active_session_staff_id(None);
                }
                st.set_session(None);
                st.clear_team_edit_selection();
                st.pin_buffer.clear();
                st.route_after_stored_role();
                let path = st
                    .store
                    .as_ref()
                    .map(|s| s.db_path().display().to_string())
                    .unwrap_or_default();
                log!("Kumkaj store ready at {path}");
                diag::info(diag::Cat::Store, "store_ready", "store open ok");
                // The cloud loop follows a shop's own books only (item 46).
                let db_path = cloud_loop_books(&st);
                drop(st);
                if let Some(db) = shelf_job {
                    kick_shelf_photos_once(&db, || {
                        app_state()
                            .lock()
                            .unwrap()
                            .store
                            .as_ref()
                            .and_then(|s| s.has_shelf_photos().ok())
                            .unwrap_or(false)
                    });
                }
                // Another copy of the app that already has this shop open
                // runs its cloud sync: never two at once (shop_lock.rs).
                if let Some(db) = db_path
                    && cloud_auth::load_session(&db).is_some()
                    && db.parent().is_none_or(|dir| shop_lock::claim(dir).is_ok()) {
                        ensure_cloud_sync_loop(db);
                    }
            }
            Err(e) => {
                if e.contains("No local server") {
                    st.must_confirm_device_role = true;
                    st.apply_platform_language_preview();
                    st.screen = Screen::DeviceSetup;
                    log!("Kumkaj: no local server yet — DeviceSetup");
                    diag::info(diag::Cat::Store, "no_local_server", "DeviceSetup");
                } else {
                    st.status = format!("Storage error: {e}");
                    log!("Kumkaj store open failed: {e}");
                    diag::error(diag::Cat::Store, "store_open_failed", &e);
                }
            }
        }
    }

    /// Open books (+ optional autostart server) and repaint chrome once storage is ready.
    fn bootstrap_store_and_server(&mut self, cx: &mut Cx) {
        self.ensure_store(cx);
        if startup::launched_at_boot() {
            let server_books = {
                let st = app_state().lock().unwrap();
                match st.store.as_ref() {
                    // Started with the computer while another copy already
                    // serves this shop: leave it to that one (shop_lock.rs).
                    Some(store)
                        if store.device_role().ok().flatten().as_deref() == Some("server")
                            && store.db_path().parent().is_none_or(|dir| shop_lock::claim(dir).is_ok()) =>
                    {
                        let path = store.db_path().to_path_buf();
                        if store.extra_tills_allowed().unwrap_or(false) && net::ensure_server(path.clone()).is_ok() {
                            firewall_job(|| Ok(net::firewall_allows_phones()));
                        }
                        Some(path)
                    }
                    _ => None,
                }
            };
            // The workers are aimed once the guard is gone: re-aiming the SMS
            // worker waits for its look at the books to end.
            if let Some(path) = server_books {
                start_auto_backups(path.clone());
                if cloud_auth::load_session(&path).is_some() {
                    ensure_cloud_sync_loop(path);
                }
            }
        }
        #[cfg(target_os = "android")]
        {
            // Paint Lock / DeviceSetup from routed meta first; books fill next
            // frame so reload_all SQL cannot own the SurfaceView for minutes.
            let screen = app_state().lock().unwrap().screen;
            self.show_screen(cx, screen);
            self.paint_header_back_chrome(cx);
            self.ui.redraw(cx);
            *deferred_android_reload_frame().lock().unwrap() = Some(cx.new_next_frame());
        }
        #[cfg(not(target_os = "android"))]
        {
            self.sync_chrome(cx);
        }
    }

    /// Android: finish books load after the first shell paint.
    fn finish_android_deferred_reload(&mut self, cx: &mut Cx) {
        {
            let mut st = app_state().lock().unwrap();
            if st.store.is_some() {
                let _ = st.reload_all();
            }
        }
        self.sync_chrome(cx);
    }
}
