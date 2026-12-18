impl App {
    /// Resolve Team type-or-pick text to one active person.
    /// Prefer id → unique username → lock_label → unique display name.
    /// Never guess among duplicate names (that mistargeted rights/PIN).
    fn find_active_staff(st: &AppState, needle: &str) -> Result<StaffMember, String> {
        let raw = needle.trim();
        if raw.is_empty() {
            return Err("Type a staff name or username, or pick from the list".into());
        }
        if let Some(m) = st.staff.iter().find(|s| s.active && s.id == raw) {
            return Ok(m.clone());
        }
        let by_login: Vec<_> = st
            .staff
            .iter()
            .filter(|s| {
                s.active
                    && !s.login_id.is_empty()
                    && s.login_id.eq_ignore_ascii_case(raw)
            })
            .cloned()
            .collect();
        if by_login.len() == 1 {
            return Ok(by_login.into_iter().next().expect("len 1"));
        }
        if by_login.len() > 1 {
            return Err("Several people share that username — fix Team logins".into());
        }
        if let Some(m) = st
            .staff
            .iter()
            .find(|s| s.active && s.lock_label() == raw)
        {
            return Ok(m.clone());
        }
        let by_label: Vec<_> = st
            .staff
            .iter()
            .filter(|s| s.active && s.lock_label().eq_ignore_ascii_case(raw))
            .cloned()
            .collect();
        if by_label.len() == 1 {
            return Ok(by_label.into_iter().next().expect("len 1"));
        }
        let by_name: Vec<_> = st
            .staff
            .iter()
            .filter(|s| s.active && s.name.trim().eq_ignore_ascii_case(raw))
            .cloned()
            .collect();
        if by_name.len() == 1 {
            return Ok(by_name.into_iter().next().expect("len 1"));
        }
        if by_name.len() > 1 {
            return Err(format!(
                "Several people named \"{raw}\" — pick from the list or use their username"
            ));
        }
        let lower = raw.to_lowercase();
        let by_sub: Vec<_> = st
            .staff
            .iter()
            .filter(|s| {
                s.active
                    && (s.lock_label().to_lowercase().contains(&lower)
                        || s.name.to_lowercase().contains(&lower)
                        || (!s.login_id.is_empty()
                            && s.login_id.to_lowercase().contains(&lower)))
            })
            .cloned()
            .collect();
        if by_sub.len() == 1 {
            return Ok(by_sub.into_iter().next().expect("len 1"));
        }
        if by_sub.len() > 1 {
            return Err(format!(
                "Several matches for \"{raw}\" — pick from the list or type their username"
            ));
        }
        Err(format!("No staff matching \"{raw}\""))
    }

    /// Mouse Back/Forward, left-edge swipe → back, right-edge swipe → forward.
    /// TouchUpdate on phones; primary MouseDown/Up edge drag on desktop.
    /// Peer chrome and drill-downs both push visit history, so Back/Forward
    /// move between screens (empty stack is still a no-op, after dismissing
    /// soft keyboard / in-screen layers).
    fn pointer_navigates(&mut self, cx: &mut Cx, event: &Event, sheet_open: bool) -> bool {
        // An open sheet covers the rail divider: dragging dishes across that
        // line must not resize the rail behind them.
        if !sheet_open && self.pointer_rail_resize(cx, event) {
            return true;
        }
        // Side buttons always consume the event (browser-style). Debounce
        // first so Linux XF86Back/Forward twins do not step twice. They stay
        // live over a sheet: `navigate_back` closes the sheet first.
        match event {
            Event::MouseDown(e) if e.button.is_back() => {
                *mouse_swipe_origin().lock().unwrap() = None;
                if nav_gesture_ok() {
                    let _ = self.navigate_back(cx);
                }
                return true;
            }
            Event::MouseDown(e) if e.button.is_forward() => {
                *mouse_swipe_origin().lock().unwrap() = None;
                if nav_gesture_ok() {
                    let _ = self.navigate_forward(cx);
                }
                return true;
            }
            _ => {}
        }
        // Add dishes covers the window and Done sits in the right-edge strip:
        // no edge swipe starts under a sheet.
        if sheet_open {
            *mouse_swipe_origin().lock().unwrap() = None;
            *swipe_origin().lock().unwrap() = None;
            return false;
        }
        let navigated = match event {
            Event::MouseDown(e) if e.button.is_primary() => {
                // While the rail is showing, left edge is the rail — don't
                // arm swipe-back there. Right-edge forward still works.
                let rail_owns_left = {
                    let st = app_state().lock().unwrap();
                    let unlocked = !matches!(
                        st.screen,
                        Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
                    );
                    unlocked && self.window_inner_width(cx) >= store::TABLET_SHELL_BREAKPOINT_CSS
                };
                let width = self.window_inner_width(cx);
                let mut origin = mouse_swipe_origin().lock().unwrap();
                if e.abs.x < 64.0 && !rail_owns_left {
                    *origin = Some((e.abs, SwipeNav::Back));
                } else if e.abs.x > width - 64.0 {
                    *origin = Some((e.abs, SwipeNav::Forward));
                } else {
                    *origin = None;
                }
                false
            }
            Event::MouseUp(e) if e.button.is_primary() => {
                let start_edge = mouse_swipe_origin().lock().unwrap().take();
                match start_edge {
                    Some((start, edge)) => self.edge_swipe_nav(cx, start, e.abs, edge),
                    None => false,
                }
            }
            Event::TouchUpdate(e) => {
                let width = self.window_inner_width(cx);
                let mut origin = swipe_origin().lock().unwrap();
                let mut nav: Option<SwipeNav> = None;
                let mut start_end: Option<(DVec2, DVec2)> = None;
                for touch in &e.touches {
                    match touch.state {
                        TouchState::Start => {
                            if touch.abs.x < 64.0 {
                                *origin = Some((touch.uid, touch.abs, SwipeNav::Back));
                            } else if touch.abs.x > width - 64.0 {
                                *origin = Some((touch.uid, touch.abs, SwipeNav::Forward));
                            }
                        }
                        TouchState::Stop => {
                            if let Some((uid, start, edge)) = *origin
                                && uid == touch.uid
                            {
                                start_end = Some((start, touch.abs));
                                nav = Some(edge);
                                *origin = None;
                            }
                        }
                        _ => {}
                    }
                }
                drop(origin);
                match (nav, start_end) {
                    (Some(edge), Some((start, end))) => {
                        self.edge_swipe_nav(cx, start, end, edge)
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        if navigated {
            // Claim the gesture slot so a paired XF86Back key doesn't step twice.
            let _ = nav_gesture_ok();
            true
        } else {
            false
        }
    }

    /// Runs after the UI handled a press. An edge swipe armed on that press
    /// stays armed only when nothing claimed it or the page's own scroll
    /// view did. A button, field, card, list, or sideways strip in the 48 px
    /// edge strip claimed it: the control wins, so dragging a strip that
    /// reaches the edge scrolls it and never also goes Back / Forward.
    fn disarm_edge_swipe_if_claimed(&mut self, cx: &mut Cx, event: &Event) {
        let is_press = match event {
            Event::MouseDown(e) => e.button.is_primary(),
            Event::TouchUpdate(e) => e.touches.iter().any(|t| t.state == TouchState::Start),
            _ => false,
        };
        if !is_press {
            return;
        }
        let claimed = event.pointer_claimed_area();
        if claimed.is_empty() {
            return;
        }
        let screen = app_state().lock().unwrap().screen;
        if claimed == self.ui.view(cx, Self::screen_scroll_view(screen)).area() {
            return;
        }
        match event {
            Event::MouseDown(_) => *mouse_swipe_origin().lock().unwrap() = None,
            Event::TouchUpdate(e) => {
                let mut origin = swipe_origin().lock().unwrap();
                if let Some((uid, _, _)) = *origin
                    && e.touches.iter().any(|t| t.state == TouchState::Start && t.uid == uid)
                {
                    *origin = None;
                }
            }
            _ => {}
        }
    }

    fn resolve_data_base(&mut self, cx: &mut Cx) {
        let mut st = app_state().lock().unwrap();
        if st.data_base.is_none() {
            if let Some(dir) = cx.get_data_dir() {
                print_share::use_device_dir(std::path::Path::new(&dir));
                st.data_base = Some(PathBuf::from(dir));
            } else if let Ok(dir) = store::data_dir() {
                print_share::use_device_dir(&dir);
                st.data_base = Some(dir);
            }
        }
        drop(st);
    }

    /// Android: unpack the APK item shelf / templates into filesDir ahead of
    /// time — only on a device that is (or becomes) the Server. A Client
    /// never imports them (its items come from the Server); unpacking
    /// thousands of photos on a first Client open starved the books open on
    /// a slow phone and left the setup screen waiting. Server jobs still call
    /// `ensure_android_menu_assets` themselves before they need the files.
    fn prewarm_menu_assets(base: Option<PathBuf>) {
        if let Some(base) = base {
            let _ = std::thread::Builder::new()
                .name("khaynjo-menu-assets".into())
                .spawn(move || menu_images::ensure_android_menu_assets(&base));
        }
    }

    fn persist_setup_language(st: &mut AppState) {
        let follow = st.language_follow_platform;
        let code = st.locale.language.clone();
        if let Some(store) = st.store.as_ref() {
            let persisted = if follow {
                store.set_platform_language()
            } else {
                store.set_user_language(&code)
            };
            if let Ok(loc) = persisted {
                st.locale = loc;
            }
            st.save_remembered_language();
        }
    }

    /// Server Mode. No server yet: create the first. One server: open it (the
    /// everyday path of a single shop stays one tap). Several: list them so
    /// the owner says which shop — each is its own books file, and only the
    /// one that is opened answers on the LAN.
    fn begin_server_mode(&mut self, cx: &mut Cx) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        Self::prewarm_menu_assets(app_state().lock().unwrap().data_base.clone());
        enum Next {
            CreateFirst,
            Open(String),
            Pick,
        }
        let result = (|| -> Result<(), String> {
            let next = {
                let mut st = app_state().lock().unwrap();
                st.refresh_local_servers()?;
                st.picking_server = false;
                match st.local_servers.as_slice() {
                    [] => Next::CreateFirst,
                    [only] => Next::Open(only.id.clone()),
                    _ => Next::Pick,
                }
            };
            match next {
                Next::CreateFirst => self.activate_new_server(cx, "")?,
                Next::Open(id) => self.activate_existing_server(cx, &id)?,
                Next::Pick => self.open_server_list(cx),
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.set_status(cx, e);
        }
        self.sync_chrome(cx);
    }

    /// Show the servers on this install: open one, create another, or remove
    /// one. Reached from Server when several exist, and from Create new server.
    fn open_server_list(&mut self, cx: &mut Cx) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        {
            let mut st = app_state().lock().unwrap();
            let _ = st.refresh_local_servers();
            st.picking_server = true;
            // The list carries its own "Choose a server" title + ℹ; a status
            // line would only repeat it.
            st.status.clear();
        }
        // The list replaces the rest of the page: start at its top.
        self.ui
            .view(cx, ids!(device_setup_screen))
            .set_scroll_pos(cx, dvec2(0.0, 0.0));
        self.sync_chrome(cx);
    }

    /// The server list is a layer of its own on DeviceSetup: while it is open
    /// the banner, the shop card and the language card step aside, so the
    /// list and its buttons are on screen without a scroll on a phone or a
    /// default desktop window.
    fn paint_server_pick_layer(&mut self, cx: &mut Cx, show: bool) {
        self.ui
            .view(cx, ids!(server_pick_section))
            .set_visible(cx, show);
        for path in [
            ids!(setup_hero_wrap),
            ids!(setup_band),
            ids!(setup_brand_card),
            ids!(setup_lang_card),
        ] {
            self.ui.view(cx, path).set_visible(cx, !show);
        }
    }

    /// The server list's fields (new name, remove PIN) must not keep key focus
    /// once the list is acted on: a focused field makes `sync_chrome` take its
    /// typing-only path, and the shop that opens next would be painted with
    /// the previous shop's name and id.
    fn blur_server_pick_fields(&mut self, cx: &mut Cx) {
        self.dismiss_if_fields_focused(cx, &[ids!(server_name_input), ids!(server_remove_pin)]);
    }

    fn activate_new_server(&mut self, cx: &mut Cx, name: &str) -> Result<(), String> {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        self.blur_server_pick_fields(cx);
        self.resolve_data_base(cx);
        let base = {
            let st = app_state().lock().unwrap();
            st.data_base
                .clone()
                .ok_or_else(|| "Storage not ready".to_string())?
        };
        server_new_job(base, name.to_string());
        self.paint_role_open_busy_chrome(cx);
        Ok(())
    }

    fn activate_existing_server(&mut self, cx: &mut Cx, server_id: &str) -> Result<(), String> {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        self.blur_server_pick_fields(cx);
        self.resolve_data_base(cx);
        let (base, switching_in) = {
            let st = app_state().lock().unwrap();
            (
                st.data_base
                    .clone()
                    .ok_or_else(|| "Storage not ready".to_string())?,
                st.device_role != DeviceRole::Server,
            )
        };
        server_existing_job(base, server_id.to_string(), switching_in);
        self.paint_role_open_busy_chrome(cx);
        Ok(())
    }

    /// Whether `opened` is a different books file from the one loaded so far
    /// (another shop on this install, or the first books of this run).
    fn is_other_books(loaded: Option<&Store>, opened: &Store) -> bool {
        loaded.is_none_or(|old| old.db_path() != opened.db_path())
    }

    /// The `sync_chrome` inside a finished open still runs with the open
    /// marked busy, so it only switches screens. That is all it takes when the
    /// same books were loaded at start-up. After another shop's books were
    /// opened, the name, id and PIN prompt on screen are still the previous
    /// shop's until everything is painted once more.
    fn repaint_after_books_switch(&mut self, cx: &mut Cx, other_books: bool) {
        if other_books {
            self.sync_chrome(cx);
        }
    }

    fn finish_server_new_opened(&mut self, cx: &mut Cx, store: Store) {
        self.paint_role_open_busy_chrome(cx);
        let (old, other_books, open_path) = {
            let mut st = app_state().lock().unwrap();
            let old = st.store.take();
            let other_books = Self::is_other_books(old.as_ref(), &store);
            let open_path = store.db_path().to_path_buf();
            st.store = Some(store);
            st.picking_server = false;
            let _ = st.refresh_local_servers();
            if other_books {
                st.reset_for_other_books();
            }
            let chosen = (st.language_follow_platform, st.locale.language.clone());
            let _ = st.reload_all();
            st.set_session(None);
            st.clear_team_edit_selection();
            st.onboarding_complete = false;
            st.owner_setup_complete = false;
            st.language_follow_platform = chosen.0;
            st.locale.language = chosen.1;
            Self::persist_setup_language(&mut st);
            // New server always reaches Owner PIN via App Template offer when shipped.
            if Self::should_offer_app_template(&st) {
                self.enter_app_template_offer(&mut st, true);
            } else {
                self.finish_as_server(&mut st, true);
            }
            (old, other_books, open_path)
        };
        retarget_background_workers_for_books(Some(open_path));
        drop_store_off_ui(old);
        self.sync_chrome(cx);
        end_role_open_busy();
        self.paint_role_open_busy_chrome(cx);
        self.repaint_after_books_switch(cx, other_books);
        self.kick_public_catalogue_fetch(cx);
        self.maybe_smoke_auto_unlock(cx);
    }

    fn finish_server_existing_opened(&mut self, cx: &mut Cx, store: Store, switching_in: bool) {
        self.paint_role_open_busy_chrome(cx);
        let (old, other_books, open_path) = {
            let mut st = app_state().lock().unwrap();
            let old = st.store.take();
            let other_books = Self::is_other_books(old.as_ref(), &store);
            let open_path = store.db_path().to_path_buf();
            st.store = Some(store);
            st.picking_server = false;
            let _ = st.refresh_local_servers();
            if other_books {
                st.reset_for_other_books();
            }
            let chosen = (st.language_follow_platform, st.locale.language.clone());
            let _ = st.reload_all();
            st.language_follow_platform = chosen.0;
            st.locale.language = chosen.1;
            Self::persist_setup_language(&mut st);
            // Unfinished new shop (killed before PIN) re-offers until applied/skipped.
            if Self::should_offer_app_template(&st) {
                self.enter_app_template_offer(&mut st, switching_in);
            } else {
                self.finish_as_server(&mut st, switching_in);
            }
            (old, other_books, open_path)
        };
        retarget_background_workers_for_books(Some(open_path));
        drop_store_off_ui(old);
        self.sync_chrome(cx);
        end_role_open_busy();
        self.paint_role_open_busy_chrome(cx);
        self.repaint_after_books_switch(cx, other_books);
        self.kick_public_catalogue_fetch(cx);
        self.maybe_smoke_auto_unlock(cx);
    }

    /// First-run restore finished: books are the backup; skip templates → Lock.
    fn finish_server_restored_opened(&mut self, cx: &mut Cx, store: Store) {
        self.paint_role_open_busy_chrome(cx);
        let (old, other_books, open_path) = {
            let mut st = app_state().lock().unwrap();
            let old = st.store.take();
            let other_books = Self::is_other_books(old.as_ref(), &store);
            let open_path = store.db_path().to_path_buf();
            st.store = Some(store);
            st.picking_server = false;
            st.awaiting_app_template = false;
            let _ = st.refresh_local_servers();
            if other_books {
                st.reset_for_other_books();
            }
            let chosen = (st.language_follow_platform, st.locale.language.clone());
            let _ = st.reload_all();
            st.language_follow_platform = chosen.0;
            st.locale.language = chosen.1;
            Self::persist_setup_language(&mut st);
            st.set_session(None);
            st.clear_team_edit_selection();
            // Owner PIN / staff come from the backup (reload_all set owner_setup_complete).
            self.finish_as_server(&mut st, true);
            st.status = st.t("setup_restored");
            (old, other_books, open_path)
        };
        retarget_background_workers_for_books(Some(open_path));
        drop_store_off_ui(old);
        self.sync_chrome(cx);
        end_role_open_busy();
        self.paint_role_open_busy_chrome(cx);
        self.repaint_after_books_switch(cx, other_books);
        self.maybe_smoke_auto_unlock(cx);
    }

    /// DeviceSetup: pick a backup when no Server exists yet.
    fn begin_setup_restore(&mut self, cx: &mut Cx) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        let (ok, title) = {
            let mut st = app_state().lock().unwrap();
            let _ = st.refresh_local_servers();
            if !st.local_servers.is_empty() {
                (
                    false,
                    st.t("choose_device_use"), // already has a Server — Settings restore
                )
            } else {
                (true, st.t("restore_backup"))
            }
        };
        if !ok {
            self.set_status(
                cx,
                "This install already has a shop server — use Settings → Backup → Restore backup.",
            );
            return;
        }
        cx.open_select_file_dialog(
            FileDialog::new()
                .set_title(title)
                .add_filter("Backups".into(), vec!["sqlite3".into()])
                .set_id(live_id!(setup_restore_pick)),
        );
    }

    fn restore_backup_on_setup(&mut self, cx: &mut Cx, backup: PathBuf) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        let job = (|| -> Result<PathBuf, String> {
            store::check_backup_file(&backup)?;
            let mut st = app_state().lock().unwrap();
            let _ = st.refresh_local_servers();
            if !st.local_servers.is_empty() {
                return Err(
                    "This install already has a shop server — use Settings → Backup → Restore backup."
                        .into(),
                );
            }
            st.data_base
                .clone()
                .ok_or_else(|| "Storage not ready".to_string())
        })();
        match job {
            Ok(base) => {
                server_restore_job(base, backup);
                self.paint_role_open_busy_chrome(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Brand-new Server before Owner PIN — remote catalogue offer.
    fn should_offer_app_template(st: &AppState) -> bool {
        // Isolated UI smoke jumps straight to Owner PIN / unlock.
        if matches!(
            std::env::var("KUMKAJ_SMOKE_AUTO_SERVER").ok().as_deref(),
            Some("1" | "true" | "yes" | "on")
        ) || std::env::var("KUMKAJ_SMOKE_AUTO_UNLOCK").is_ok()
        {
            return false;
        }
        !st.owner_setup_complete
            && !st
                .store
                .as_ref()
                .and_then(|s| s.app_template_offer_done().ok())
                .unwrap_or(false)
    }

    /// DeviceSetup card before Lock — same Server attach as `finish_as_server`, no PIN yet.
    fn enter_app_template_offer(&mut self, st: &mut AppState, switching_in: bool) {
        st.device_role = DeviceRole::Server;
        st.must_confirm_device_role = false;
        st.picking_server = false;
        st.awaiting_app_template = true;
        st.catalogue_public.clear();
        st.catalogue_public_error.clear();
        st.catalogue_private_code.clear();
        st.catalogue_private_title.clear();
        st.catalogue_pending_defaults.clear();
        st.catalogue_selected_public_id = None;
        // The offer lives inside "This device" — keep it open, or the owner
        // lands on a collapsed card with the templates hidden.
        st.device_setup_sections_open = vec!["role".into(), "public_templates".into()];
        st.pin_buffer.clear();
        st.nav_back.clear();
        st.nav_forward.clear();
        if let Some(store) = st.store.as_ref() {
            let _ = store.set_device_role(DeviceRole::Server.as_str());
            if switching_in {
                if let Ok(Some(owner)) = store
                    .list_staff()
                    .map(|s| s.into_iter().find(|m| m.is_owner()))
                {
                    let _ = store.set_extra_tills_allowed(false, &owner);
                }
                st.extra_tills_allowed = false;
                net::stop_server();
            } else if st.extra_tills_allowed {
                let path = store.db_path().to_path_buf();
                if net::ensure_server(path).is_ok() {
                    firewall_job(|| Ok(net::firewall_allows_phones()));
                }
            }
        }
        // Soft hint only — does not clear `client/` pairing on this install.
        if let Some(base) = st.data_base.as_ref() {
            let _ = local_servers::save_last_session_mode(base, "server");
        }
        st.screen = Screen::DeviceSetup;
        st.status = locale::t(&st.locale.language, "app_template_status");
    }

    /// Continue to Owner PIN. `mark_done` is true after Apply (so the offer
    /// stays away). Skip leaves the flag clear so a shop that never finished
    /// Owner PIN still re-offers on the next Server open.
    fn finish_app_template_to_lock(&mut self, cx: &mut Cx, mark_done: bool) {
        {
            let mut st = app_state().lock().unwrap();
            st.awaiting_app_template = false;
            let (staff, fiscal) = if let Some(store) = st.store.as_ref() {
                if mark_done {
                    let _ = store.set_app_template_offer_done();
                }
                (store.list_staff().ok(), store.fiscal_settings().ok())
            } else {
                (None, None)
            };
            if let Some(staff) = staff {
                st.staff = staff;
            }
            if let Some(fiscal) = fiscal {
                st.fiscal = fiscal;
            }
            self.finish_as_server(&mut st, false);
        }
        self.paint_role_open_busy_chrome(cx);
        self.sync_chrome(cx);
    }

    /// Idle: Templates accordion + Skip. Busy: status + Cancel.
    fn paint_app_template_chrome(&mut self, cx: &mut Cx, visible: bool) {
        self.ui
            .view(cx, ids!(app_template_section))
            .set_visible(cx, visible);
        if !visible {
            return;
        }
        let app_busy = matches!(
            menu_import_running().lock().unwrap().as_ref(),
            Some(MenuImportKind::AppTemplate { .. } | MenuImportKind::ShelfFromDir { .. })
        ) || catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst);
        let cancelling = books_job_cancel_requested();
        let download_text = if catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst)
            && !cancelling
        {
            catalogue_download_progress_text(&app_t("app_template_download_progress"))
        } else {
            None
        };
        let (
            heading,
            blurb,
            skip,
            cancel,
            progress,
            pub_status,
            sel_id,
            entries,
        ) = {
            let st = app_state().lock().unwrap();
            let downloading = catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst);
            let progress = if app_busy {
                if cancelling {
                    st.t("cancelling")
                } else {
                    let (done, total) = *menu_import_progress().lock().unwrap();
                    if total > 0 && menu_import_busy().load(std::sync::atomic::Ordering::SeqCst) {
                        st.t("template_import_progress")
                            .replace("{d}", &done.to_string())
                            .replace("{t}", &total.to_string())
                    } else if downloading {
                        download_text
                            .clone()
                            .unwrap_or_else(|| st.t("app_template_downloading"))
                    } else {
                        st.t("app_template_importing").replace("{title}", "…")
                    }
                }
            } else {
                String::new()
            };
            // Stable line above the live progress label.
            let blurb = if app_busy && downloading {
                st.t("app_template_downloading")
            } else if app_busy {
                progress.clone()
            } else {
                st.t("app_template_blurb")
            };
            let pub_status = if !st.catalogue_public_error.is_empty() {
                st.catalogue_public_error.clone()
            } else if st.catalogue_public.is_empty() {
                st.t("app_template_public_hint")
            } else {
                String::new()
            };
            (
                st.t("app_template_heading"),
                blurb,
                st.t("app_template_skip"),
                st.t("cancel"),
                progress,
                pub_status,
                st.catalogue_selected_public_id.clone(),
                st.catalogue_public.clone(),
            )
        };
        self.ui
            .widget(cx, ids!(app_template_heading))
            .set_text(cx, &plain_display_text(&heading));
        // Idle: the explanation is the heading's ℹ tip; busy: the stable
        // "Downloading template…" line above the live progress.
        let blurb_w = self.ui.widget(cx, ids!(app_template_blurb));
        blurb_w.set_visible(cx, app_busy);
        if app_busy {
            blurb_w.set_text(cx, &plain_display_text(&blurb));
        }
        {
            let (help, public_help) = {
                let st = app_state().lock().unwrap();
                (st.t("app_template_blurb"), st.t("public_tmpl_help"))
            };
            for (id, tip) in [
                (ids!(app_template_help), help),
                (ids!(setup_public_tmpl_help), public_help),
            ] {
                self.ui
                    .widget(cx, id)
                    .as_info_help()
                    .set_tip(&plain_display_text(&tip));
            }
        }
        self.ui
            .widget(cx, ids!(setup_public_tmpl_status))
            .set_text(cx, &plain_display_text(&pub_status));
        self.ui.view(cx, ids!(setup_private_card)).set_visible(cx, false);
        self.ui
            .button(cx, ids!(public_tmpl_import))
            .set_visible(cx, sel_id.is_some() && !app_busy);
        {
            let (from_dev, from_help) = {
                let st = app_state().lock().unwrap();
                (
                    st.t("app_template_from_device"),
                    st.t("app_template_from_device_help"),
                )
            };
            self.ui
                .button(cx, ids!(app_template_from_device))
                .set_text(cx, &plain_display_text(&from_dev));
            self.ui
                .button(cx, ids!(app_template_from_device))
                .set_visible(cx, !app_busy);
            // Same visibility as the button — tip-only ℹ must not linger alone
            // above Importing… / Cancel when the NavBtn is hidden.
            self.ui
                .widget(cx, ids!(app_template_from_device_help))
                .set_visible(cx, !app_busy);
            self.ui
                .widget(cx, ids!(app_template_from_device_help))
                .as_info_help()
                .set_tip(&plain_display_text(&from_help));
        }
        let chips = [
            (ids!(public_tmpl_0), ids!(public_tmpl_0_on)),
            (ids!(public_tmpl_1), ids!(public_tmpl_1_on)),
            (ids!(public_tmpl_2), ids!(public_tmpl_2_on)),
            (ids!(public_tmpl_3), ids!(public_tmpl_3_on)),
            (ids!(public_tmpl_4), ids!(public_tmpl_4_on)),
        ];
        for (i, (idle, active)) in chips.iter().enumerate() {
            if let Some((id, title, _)) = entries.get(i) {
                let on = sel_id.as_ref() == Some(id);
                let label = if id == catalogue_remote::PUBLIC_ITEMS_TEMPLATE_ID {
                    title.clone()
                } else {
                    app_t("app_tmpl_named").replace("{name}", &template_client_name(title))
                };
                self.ui.button(cx, *idle).set_text(cx, &label);
                self.ui.button(cx, *active).set_text(cx, &label);
                self.ui.button(cx, *idle).set_visible(cx, !on && !app_busy);
                self.ui.button(cx, *active).set_visible(cx, on && !app_busy);
            } else {
                self.ui.button(cx, *idle).set_visible(cx, false);
                self.ui.button(cx, *active).set_visible(cx, false);
            }
        }
        self.ui
            .view(cx, ids!(app_template_busy))
            .set_visible(cx, app_busy);
        if app_busy {
            self.ui
                .widget(cx, ids!(app_template_status))
                .set_text(cx, &plain_display_text(&progress));
            self.ui
                .button(cx, ids!(app_template_cancel))
                .set_text(cx, &cancel);
        }
        self.ui
            .button(cx, ids!(app_template_skip))
            .set_text(cx, &skip);
        self.ui
            .button(cx, ids!(app_template_skip))
            .set_visible(cx, !app_busy);
        self.ui
            .button(cx, ids!(private_tmpl_check))
            .set_visible(cx, false);
        self.sync_device_setup_sections(cx);
    }

    /// A refusal (wrong or missing PIN, not the Owner) is an error whatever
    /// its wording. The snack kind is otherwise guessed from English words,
    /// and a line read as plain Info is not shown as a snack while locked —
    /// so "Only the Owner can remove a server" appeared on the status line
    /// under an older snack that still said the PIN was missing.
    fn show_refusal(&mut self, cx: &mut Cx, msg: String) {
        self.set_status_line_only(cx, &msg);
        self.show_snack(cx, SnackKind::Error, msg);
    }

    /// Wipe a local server from this device. Owner PIN of **that** shop
    /// required (vision §17) — not staff, not an unlocked non-owner session.
    fn delete_existing_server(&mut self, cx: &mut Cx, server_id: &str) -> Result<(), String> {
        self.resolve_data_base(cx);
        let pin = self.ui.text_input(cx, ids!(server_remove_pin)).text();
        let base = {
            let st = app_state().lock().unwrap();
            st.data_base
                .clone()
                .ok_or_else(|| "Storage not ready".to_string())?
        };
        let target = local_servers::server_db_path(&base, server_id);
        // Prove Owner while the books file is still open / unlockable.
        {
            let st = app_state().lock().unwrap();
            if let Some(actor) = st.session.as_ref()
                && !actor.is_owner() {
                    return Err(st.t("only_owner_remove_server"));
                }
            let open_is_target = st
                .store
                .as_ref()
                .is_some_and(|s| s.db_path() == target.as_path());
            if open_is_target {
                let store = st
                    .store
                    .as_ref()
                    .ok_or_else(|| "Storage not ready".to_string())?;
                if store.owner_setup_complete().unwrap_or(false) {
                    let pin = pin.trim();
                    if pin.is_empty() {
                        return Err(st.t("owner_pin_remove_server"));
                    }
                    if store.authenticate_owner_pin(pin)?.is_none() {
                        return Err(st.t("only_owner_remove_server"));
                    }
                }
            } else {
                drop(st);
                if let Err(e) = local_servers::assert_owner_may_delete(&base, server_id, &pin) {
                    let st = app_state().lock().unwrap();
                    return Err(match e.as_str() {
                        "owner_pin_remove_server" => st.t("owner_pin_remove_server"),
                        "only_owner_remove_server" => st.t("only_owner_remove_server"),
                        _ => e,
                    });
                }
            }
        }
        let clearing = {
            let st = app_state().lock().unwrap();
            st.store
                .as_ref()
                .is_some_and(|s| s.db_path() == target.as_path())
        };
        if clearing {
            net::stop_server();
            // Stop backup / cloud workers from reopening this path before the
            // files are deleted (Windows cannot unlink an open SQLite file).
            retarget_background_workers_for_books(None);
            let old = {
                let mut st = app_state().lock().unwrap();
                let old = st.store.take();
                // Its name, logo, cart and sign-in go with it.
                st.forget_open_shop();
                st.set_session(None);
                st.clear_team_edit_selection();
                st.onboarding_complete = false;
                st.owner_setup_complete = false;
                old
            };
            drop_store_before_delete(old);
        }
        local_servers::delete_local_server(&base, server_id)?;
        self.ui
            .text_input(cx, ids!(server_remove_pin))
            .set_text(cx, "");
        // The PIN field was just used: let the list repaint in full.
        self.blur_server_pick_fields(cx);
        // A refusal shown a moment ago (wrong / missing PIN) is answered now.
        self.clear_snack(cx);
        {
            let mut st = app_state().lock().unwrap();
            let _ = st.refresh_local_servers();
            // Other shops stay listed; with none left the Server / Client
            // choice (and first-run Restore backup) comes back.
            if st.local_servers.is_empty() {
                st.picking_server = false;
                st.status = st.t("choose_device_use");
            } else {
                st.picking_server = true;
                st.status.clear();
            }
        }
        self.sync_chrome(cx);
        Ok(())
    }

    fn finish_as_server(&mut self, st: &mut AppState, switching_in: bool) {
        st.device_role = DeviceRole::Server;
        st.must_confirm_device_role = false;
        st.picking_server = false;
        st.pin_buffer.clear();
        st.nav_back.clear();
        st.nav_forward.clear();
        // Parent of Lock so mouse/Android Back returns to Server/Client pick.
        st.nav_back.push(Screen::DeviceSetup);
        // Soft hint only — does not clear `client/` pairing on this install.
        if let Some(base) = st.data_base.as_ref() {
            let _ = local_servers::save_last_session_mode(base, "server");
        }
        if let Some(store) = st.store.as_ref() {
            let _ = store.set_device_role(DeviceRole::Server.as_str());
            if switching_in {
                if let Ok(Some(owner)) = store
                    .list_staff()
                    .map(|s| s.into_iter().find(|m| m.is_owner()))
                {
                    let _ = store.set_extra_tills_allowed(false, &owner);
                }
                st.extra_tills_allowed = false;
                net::stop_server();
            } else if st.extra_tills_allowed {
                let path = store.db_path().to_path_buf();
                if net::ensure_server(path).is_ok() {
                    firewall_job(|| Ok(net::firewall_allows_phones()));
                }
            }
        }
        // First Server lock → Owner; else remembered chip.
        st.apply_lock_role_selection();
        st.screen = Screen::Lock;
        // No "Server Mode — set Owner PIN / unlock as Owner" line: the PIN
        // prompt and its ℹ say it (cluster text, owner 2026-11-14).
        st.status.clear();
    }

    /// Start Client Mode without blocking the UI (first open migrates the
    /// client cache — can take a long time on Android). Busy chrome + Cancel
    /// replace Server/Client until the worker finishes.
    fn begin_client_mode(&mut self, cx: &mut Cx) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        let base = {
            let st = app_state().lock().unwrap();
            st.data_base.clone()
        };
        let Some(base) = base else {
            // Never call set_status while holding app_state (deadlock).
            self.set_status(cx, "Storage not ready");
            return;
        };
        client_mode_job(base);
        self.paint_role_open_busy_chrome(cx);
    }

    /// Apply a Store opened on the client-mode worker (Signal handler).
    ///
    /// Do **not** call full `reload_all` here — on Android that was a second
    /// multi-second UI-thread freeze (Cancel dead) after the worker already
    /// finished. Unpaired ClientPair only needs locale + paired flag; the
    /// Server snapshot fills the rest after Pair. Already-paired resume loads
    /// Lock basics (staff / venue) from the client cache only — never auto-picks
    /// a Find result (multi-server Wi‑Fi).
    fn finish_client_mode_opened(&mut self, cx: &mut Cx, store: Store) {
        if role_cancelled() {
            drop_store_off_ui(Some(store));
            end_role_open_busy();
            self.paint_role_open_busy_chrome(cx);
            self.set_status(cx, app_t("cancelled"));
            return;
        }
        // Busy chrome still on ("Preparing desk…") from role_open_finish.
        self.paint_role_open_busy_chrome(cx);
        // The device is an extra till from here on: the workers that follow a
        // shop's own books (backups, the SMS phone, cloud sync) are pointed
        // away from the shop that was open. They kept running on it, and a
        // later Remove of that shop did not stop them first.
        retarget_background_workers_for_books(None);
        let resume = store.client_resume_ok().unwrap_or(false);
        let phone_path = resume.then(|| store.db_path().to_path_buf());
        let (old, msg, screen) = {
            let mut st = app_state().lock().unwrap();
            let old = st.store.take();
            // From a shop's own books to the extra-till cache: nothing punched
            // or picked in that shop may ride along.
            if Self::is_other_books(old.as_ref(), &store) {
                st.reset_for_other_books();
            }
            st.store = Some(store);
            st.picking_server = false;
            let chosen = (st.language_follow_platform, st.locale.language.clone());
            // Keep the language the user just picked on DeviceSetup — do not
            // reload books locale over it (and skip full reload_all on Android).
            st.language_follow_platform = chosen.0;
            st.locale.language = chosen.1;
            Self::persist_setup_language(&mut st);
            st.device_role = DeviceRole::Client;
            st.must_confirm_device_role = false;
            st.owner_setup_complete = true;
            st.onboarding_complete = true;
            st.extra_tills_allowed = false;
            st.pin_buffer.clear();
            st.nav_back.clear();
            st.nav_forward.clear();
            st.found_servers.clear();
            st.nav_back.push(Screen::DeviceSetup);
            if let Some(base) = st.data_base.as_ref() {
                let _ = local_servers::save_last_session_mode(base, "client");
            }
            let (screen, msg) = if resume {
                // Resume remembered pairing — Lock, not Find + code.
                // Light hydrate for PIN / staff chip; phone worker refreshes books.
                st.products.clear();
                st.tables.clear();
                st.categories.clear();
                st.stations.clear();
                st.recent_sales.clear();
                st.client_paired = true;
                let (staff, title, icon) = st
                    .store
                    .as_ref()
                    .map(|store| {
                        (
                            store.list_staff().unwrap_or_default(),
                            store.venue_title().unwrap_or_default(),
                            store.venue_icon_key().unwrap_or_default(),
                        )
                    })
                    .unwrap_or_default();
                st.staff = staff;
                st.venue_title = title;
                st.venue_icon_key = icon;
                st.pair_note.clear();
                st.apply_lock_role_selection();
                st.screen = Screen::Lock;
                // No "Client Mode — unlock to sell" bar: the PIN prompt and its
                // ℹ say it, and the warning outlived the unlock (2026-11-14).
                st.status.clear();
                (Screen::Lock, String::new())
            } else {
                st.client_paired = false;
                st.products.clear();
                st.tables.clear();
                st.staff.clear();
                st.categories.clear();
                st.stations.clear();
                st.recent_sales.clear();
                st.apply_lock_role_selection();
                st.screen = Screen::ClientPair;
                // The pairing screen's ℹ says how (an English-only warning bar
                // used to repeat it).
                st.status.clear();
                (Screen::ClientPair, String::new())
            };
            (old, msg, screen)
        };
        drop_store_off_ui(old);
        if let Some(path) = phone_path {
            phone::start(path);
        }
        end_role_open_busy();
        self.paint_role_open_busy_chrome(cx);
        self.show_screen(cx, screen);
        self.paint_header_back_chrome(cx);
        self.set_status(cx, msg);
        *deferred_role_open_sync_frame().lock().unwrap() = Some(cx.new_next_frame());
    }

    /// Isolated UI smoke (`scripts/run-ui-smoke-isolated.sh`): when
    /// `KUMKAJ_SMOKE_AUTO_SERVER=1`, tap Server once on DeviceSetup so the
    /// harness never needs fragile xdotool hits on the role buttons.
    /// Disabled when `KUMKAJ_ENV=production`.
    fn maybe_smoke_auto_server(&mut self, cx: &mut Cx) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static DONE: AtomicBool = AtomicBool::new(false);
        if DONE.load(Ordering::SeqCst) {
            return;
        }
        if std::env::var("KUMKAJ_ENV").ok().as_deref() == Some("production") {
            return;
        }
        let on = matches!(
            std::env::var("KUMKAJ_SMOKE_AUTO_SERVER").ok().as_deref(),
            Some("1" | "true" | "yes" | "on")
        );
        if !on {
            return;
        }
        if role_open_busy().load(Ordering::SeqCst) {
            return;
        }
        let on_setup = {
            let st = app_state().lock().unwrap();
            st.screen == Screen::DeviceSetup && st.session.is_none() && !st.awaiting_app_template
        };
        if !on_setup {
            return;
        }
        DONE.store(true, Ordering::SeqCst);
        log!("Kumkaj smoke: auto Server");
        self.begin_server_mode(cx);
        // A data dir that already holds servers lands on the list: the harness
        // opens the one used last, as a person would tap Open.
        let pick_from = {
            let st = app_state().lock().unwrap();
            if st.picking_server {
                st.data_base.clone()
            } else {
                None
            }
        };
        if let Some(base) = pick_from
            && let Ok(Some(id)) = local_servers::active_or_first_server_id(&base)
                && let Err(e) = self.activate_existing_server(cx, &id) {
                    self.set_status(cx, e);
                }
    }

    /// Isolated UI smoke: `KUMKAJ_SMOKE_AUTO_UNLOCK=<pin>` fills the Owner
    /// PIN once on Lock and calls the same path as OK. Not for production.
    fn maybe_smoke_auto_unlock(&mut self, cx: &mut Cx) {
        use std::sync::atomic::{AtomicBool, Ordering};
        static DONE: AtomicBool = AtomicBool::new(false);
        if DONE.load(Ordering::SeqCst) {
            return;
        }
        if std::env::var("KUMKAJ_ENV").ok().as_deref() == Some("production") {
            return;
        }
        let Ok(pin) = std::env::var("KUMKAJ_SMOKE_AUTO_UNLOCK") else {
            return;
        };
        let pin = pin.trim().to_string();
        if pin.len() < 4 {
            return;
        }
        let ready = {
            let st = app_state().lock().unwrap();
            st.screen == Screen::Lock
                && st.session.is_none()
                && st.owner_setup_complete
                && st.store.is_some()
                && !st.pin_reset_required
        };
        if !ready {
            return;
        }
        DONE.store(true, Ordering::SeqCst);
        {
            let mut st = app_state().lock().unwrap();
            st.lock_as_owner = true;
            st.pin_buffer = pin;
        }
        log!("Kumkaj smoke: auto unlock");
        self.try_unlock(cx);
    }

    fn paint_role_open_busy_chrome(&mut self, cx: &mut Cx) {
        let busy = role_open_busy().load(std::sync::atomic::Ordering::SeqCst);
        let cancel = app_t("cancel");
        let status = books_work_status()
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| app_t("opening_client"));
        // Unknown (state busy elsewhere) shows neither extra button.
        let (awaiting_tmpl, no_servers, has_servers, picking) = app_state()
            .try_lock()
            .map(|st| {
                (
                    st.awaiting_app_template,
                    st.local_servers.is_empty(),
                    !st.local_servers.is_empty(),
                    st.picking_server,
                )
            })
            .unwrap_or((false, false, false, false));
        // The list of servers on this install (open one / create another).
        let show_pick = !busy && picking && !awaiting_tmpl;
        // Hide Server/Client while creating/opening, while the server list is
        // open, or while App Template is offered.
        let idle = !busy && !show_pick && !awaiting_tmpl;
        self.ui
            .view(cx, ids!(device_role_actions))
            .set_visible(cx, idle);
        // No Server yet: Restore backup. A Server exists: Create new server.
        self.ui
            .button(cx, ids!(device_role_restore))
            .set_visible(cx, idle && no_servers);
        self.ui
            .button(cx, ids!(device_role_new_server))
            .set_visible(cx, idle && has_servers);
        self.paint_server_pick_layer(cx, show_pick);
        self.ui
            .view(cx, ids!(app_template_section))
            .set_visible(cx, awaiting_tmpl && !busy);
        self.ui
            .widget(cx, ids!(device_role_busy_label))
            .set_text(cx, &plain_display_text(&status));
        self.ui
            .widget(cx, ids!(device_role_busy_label))
            .set_visible(cx, busy);
        self.ui
            .button(cx, ids!(device_role_cancel))
            .set_text(cx, &cancel);
        self.ui
            .button(cx, ids!(device_role_cancel))
            .set_visible(cx, busy);
    }

    fn set_extra_tills(&mut self, cx: &mut Cx, allowed: bool) {
        self.ensure_store(cx);
        let err = {
            let mut st = app_state().lock().unwrap();
            if let Err(e) = st.require_server_host("Change extra tills") {
                Err(e)
            } else if st.store.is_none() {
                Err("Storage not ready".into())
            } else {
                match st.actor() {
                    Err(e) => Err(e),
                    Ok(actor) => {
                        if let Err(e) = st
                            .store
                            .as_ref()
                            .unwrap()
                            .set_extra_tills_allowed(allowed, &actor)
                        {
                            Err(e)
                        } else {
                            st.extra_tills_allowed = allowed;
                            let msg = if allowed {
                                let store = st.store.as_ref().unwrap();
                                let code = store.ensure_server_pairing_code().unwrap_or_default();
                                let path = store.db_path().to_path_buf();
                                if let Err(e) = net::ensure_server(path) {
                                    format!("Extra tills on, LAN listen failed: {e}")
                                } else {
                                    firewall_job(|| Ok(net::firewall_allows_phones()));
                                    format!("Extra tills on · pairing code {code}")
                                }
                            } else {
                                net::stop_server();
                                "Extra tills off — this device still holds the shop books".into()
                            };
                            Ok(msg)
                        }
                    }
                }
            }
        };
        match err {
            Ok(msg) => self.set_status(cx, msg),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Copy digits from the lock PIN field into `pin_buffer` (max 12).
    fn sync_pin_buffer_from_field(&mut self, cx: &mut Cx) {
        let text = self.ui.text_input(cx, ids!(lock_pin_input)).text();
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).take(12).collect();
        let mut st = app_state().lock().unwrap();
        st.pin_buffer = digits;
    }

    /// Seconds left on the wrong-PIN block, or None when unlock may proceed.
    fn unlock_block_remaining(&self) -> Option<u64> {
        let mut st = app_state().lock().unwrap();
        let until = st.unlock_blocked_until?;
        match until.checked_duration_since(std::time::Instant::now()) {
            Some(left) => Some(left.as_secs() + 1),
            None => {
                st.unlock_blocked_until = None;
                None
            }
        }
    }

    /// Replace Pair now with the progress line and Cancel for this attempt.
    fn paint_pair_busy_chrome(&mut self, cx: &mut Cx) {
        let busy = client_pair_busy().load(std::sync::atomic::Ordering::SeqCst);
        let status = client_pair_progress().lock().unwrap().clone();
        self.ui.button(cx, ids!(client_pair_btn)).set_visible(cx, !busy);
        self.ui
            .widget(cx, ids!(client_pair_progress))
            .set_visible(cx, busy);
        if busy && !status.is_empty() {
            self.ui
                .widget(cx, ids!(client_pair_progress))
                .set_text(cx, &plain_display_text(&status));
        }
        self.ui
            .button(cx, ids!(client_pair_cancel))
            .set_visible(cx, busy);
        if busy {
            // QuietFitBtn — Fit, no wrap. Skip when the books reload holds the lock.
            let cancel = app_state().try_lock().ok().map(|st| st.t("cancel"));
            if let Some(cancel) = cancel {
                self.ui
                    .button(cx, ids!(client_pair_cancel))
                    .set_text(cx, &cancel);
            }
        }
    }

    /// Hide Pair now immediately. The worker drops its result when it next looks.
    fn abandon_client_pair(&mut self, cx: &mut Cx) {
        if !client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        net::set_pair_abandoned(true);
        client_pair_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        client_pair_busy().store(false, std::sync::atomic::Ordering::SeqCst);
        client_pair_progress().lock().unwrap().clear();
        self.paint_pair_busy_chrome(cx);
        if let Ok(mut st) = app_state().try_lock() {
            let msg = st.t("cancelled");
            st.pair_note = msg.clone();
            drop(st);
            self.set_status(cx, msg);
        }
    }

    fn finish_pair_cancelled(&mut self, cx: &mut Cx, attempt: u64) {
        if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
            return;
        }
        client_pair_clear();
        self.paint_pair_busy_chrome(cx);
        if let Ok(mut st) = app_state().try_lock() {
            let msg = st.t("cancelled");
            st.pair_note = msg.clone();
            drop(st);
            self.set_status(cx, msg);
        }
    }

    fn finish_pair_failed(&mut self, cx: &mut Cx, attempt: u64, msg: String) {
        if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
            return;
        }
        client_pair_clear();
        self.paint_pair_busy_chrome(cx);
        app_state().lock().unwrap().pair_note = msg.clone();
        self.ui
            .widget(cx, ids!(client_pair_status))
            .set_text(cx, &msg);
        self.set_status(cx, msg);
    }

    /// Pair now: hide the button, show Connecting… and Cancel, talk off the UI thread.
    fn start_client_pair(
        &mut self,
        cx: &mut Cx,
        host: String,
        code: String,
        name: String,
        device_id: String,
        expect_server_id: Option<String>,
    ) {
        if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        if host.trim().is_empty() || code.trim().is_empty() {
            self.set_status(cx, "Type the shop device's address and its pairing code");
            return;
        }
        self.dismiss_soft_keyboard(cx);
        let connecting = app_t("lan_connecting");
        let attempt = client_pair_begin(&connecting);
        {
            let mut st = app_state().lock().unwrap();
            st.pair_note = connecting.clone();
        }
        self.ui
            .widget(cx, ids!(client_pair_status))
            .set_text(cx, &connecting);
        self.paint_pair_busy_chrome(cx);
        let _ = std::thread::Builder::new()
            .name("khaynjo-pair".into())
            .spawn(move || {
                let reply = net::client_pair(
                    &host,
                    &code,
                    name.trim(),
                    &device_id,
                    expect_server_id.as_deref(),
                );
                let abandon = !client_pair_current(attempt)
                    || matches!(&reply, Err(e) if e.code() == "cancelled");
                if abandon {
                    publish_pair(attempt, LanOnce::PairCancelled(attempt));
                } else {
                    publish_pair(attempt, LanOnce::Paired(attempt, Box::new(reply)));
                }
            });
    }

    /// What the device's LAN threads brought back: pairing, sign-in, the
    /// Server's answers to writes, fresh books.
    fn take_lan_answers(&mut self, cx: &mut Cx) {
        let once = lan_once().lock().unwrap().take();
        match once {
            Some(LanOnce::SignIn { staff_id, pin, reply }) => {
                self.finish_lan_sign_in(cx, staff_id, pin, *reply)
            }
            Some(LanOnce::Paired(attempt, reply)) => {
                let cancelled = !client_pair_current(attempt)
                    || matches!(reply.as_ref(), Err(e) if e.code() == "cancelled");
                if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
                    // Stale attempt — a newer Pair now owns the screen.
                } else if cancelled {
                    self.finish_pair_cancelled(cx, attempt);
                } else if let Err(e) = reply.as_ref() {
                    self.finish_pair_failed(cx, attempt, e.to_string());
                } else if let Ok((link, snap)) = *reply {
                    // apply_snapshot is SQLite on a busy shop — never on the UI
                    // thread (Android freezes for seconds; DEV.md bug 7b).
                    let db = {
                        let st = app_state().lock().unwrap();
                        st.store.as_ref().map(|s| s.db_path().to_path_buf())
                    };
                    if let Some(db) = db {
                        let finishing = app_t("pair_finishing");
                        client_pair_set_progress(&finishing);
                        {
                            let mut st = app_state().lock().unwrap();
                            st.pair_note = finishing.clone();
                        }
                        self.ui
                            .widget(cx, ids!(client_pair_status))
                            .set_text(cx, &finishing);
                        self.paint_pair_busy_chrome(cx);
                        let _ = std::thread::Builder::new()
                            .name("khaynjo-pair-apply".into())
                            .spawn(move || {
                                let result = (|| -> Result<String, String> {
                                    if !client_pair_current(attempt) {
                                        return Err("cancelled".into());
                                    }
                                    let store = Store::open_path(&db)?;
                                    store.set_client_device_pairing(&link.base, &link.device)?;
                                    // Kept to find the Server again if its address changes.
                                    // apply_snapshot clears branding when this id differs from
                                    // the previous shop — set after prepare inside apply.
                                    phone::forget_revision();
                                    net::apply_snapshot(&store, &snap)?;
                                    store.set_paired_server_id(&link.server_id)?;
                                    let _ = net::client_pull_venue_icon(
                                        &store,
                                        &link,
                                        &snap.venue_icon_key,
                                    );
                                    crate::lan_images::request_missing_from_store(&store, &link);
                                    let name = [snap.venue_title.trim(), snap.org_name.trim()]
                                        .into_iter()
                                        .find(|n| !n.is_empty())
                                        .unwrap_or("the shop")
                                        .to_string();
                                    Ok(name)
                                })();
                                if !client_pair_current(attempt)
                                    || matches!(&result, Err(e) if e == "cancelled")
                                {
                                    if let Ok(store) = Store::open_path(&db) {
                                        let _ = store.clear_client_pairing();
                                    }
                                    publish_pair(attempt, LanOnce::PairCancelled(attempt));
                                } else {
                                    publish_pair(attempt, LanOnce::PairApplied(attempt, result));
                                }
                            });
                    } else {
                        self.finish_pair_failed(cx, attempt, "Storage not ready".into());
                    }
                }
            }
            Some(LanOnce::PairApplied(attempt, result)) => {
                if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
                    // Stale attempt — a newer Pair now owns the screen.
                } else if !client_pair_current(attempt) {
                    self.finish_pair_cancelled(cx, attempt);
                } else if let Err(e) = result {
                    self.finish_pair_failed(cx, attempt, e);
                } else if let Ok(name) = result {
                    let opening = app_t("pair_opening");
                    client_pair_set_progress(&opening);
                    {
                        let mut st = app_state().lock().unwrap();
                        st.pair_note = opening.clone();
                    }
                    self.ui
                        .widget(cx, ids!(client_pair_status))
                        .set_text(cx, &opening);
                    self.paint_pair_busy_chrome(cx);
                    let _ = std::thread::Builder::new()
                        .name("khaynjo-pair-books".into())
                        .spawn(move || {
                            enum BooksOut {
                                Ready(Option<std::path::PathBuf>),
                                Cancelled,
                                Failed(String),
                            }
                            let outcome = {
                                let mut st = app_state().lock().unwrap();
                                if !client_pair_current(attempt) {
                                    if let Some(store) = st.store.as_ref() {
                                        let _ = store.clear_client_pairing();
                                    }
                                    st.client_paired = false;
                                    st.screen = Screen::ClientPair;
                                    BooksOut::Cancelled
                                } else {
                                    match st.reload_all() {
                                        Ok(()) if !client_pair_current(attempt) => {
                                            if let Some(store) = st.store.as_ref() {
                                                let _ = store.clear_client_pairing();
                                            }
                                            st.client_paired = false;
                                            st.screen = Screen::ClientPair;
                                            BooksOut::Cancelled
                                        }
                                        Ok(()) => {
                                            let path = st
                                                .store
                                                .as_ref()
                                                .map(|s| s.db_path().to_path_buf());
                                            st.client_paired = true;
                                            st.set_session(None);
                                            st.clear_team_edit_selection();
                                            st.lock_staff_id = None;
                                            st.lock_as_owner = false;
                                            st.screen = Screen::Lock;
                                            st.pair_note.clear();
                                            BooksOut::Ready(path)
                                        }
                                        Err(e) => BooksOut::Failed(e),
                                    }
                                }
                            };
                            match outcome {
                                BooksOut::Ready(path) => {
                                    if let Some(path) = path {
                                        phone::start(path);
                                    }
                                    publish_pair(
                                        attempt,
                                        LanOnce::PairBooksReady(attempt, Ok(name)),
                                    );
                                }
                                BooksOut::Cancelled => {
                                    publish_pair(attempt, LanOnce::PairCancelled(attempt));
                                }
                                BooksOut::Failed(e) => {
                                    publish_pair(attempt, LanOnce::PairBooksReady(attempt, Err(e)));
                                }
                            }
                        });
                }
            }
            Some(LanOnce::PairBooksReady(attempt, result)) => {
                if client_pair_gen().load(std::sync::atomic::Ordering::SeqCst) != attempt {
                    // Stale attempt — a newer Pair now owns the screen.
                } else {
                    match result {
                        Ok(name) => {
                            client_pair_clear();
                            self.paint_pair_busy_chrome(cx);
                            self.dismiss_soft_keyboard(cx);
                            self.show_screen(cx, Screen::Lock);
                            self.set_status(
                                cx,
                                format!("Paired with {name} — sign in with your shop PIN"),
                            );
                            self.sync_chrome(cx);
                        }
                        Err(e) => self.finish_pair_failed(cx, attempt, e),
                    }
                }
            }
            Some(LanOnce::PairCancelled(attempt)) => self.finish_pair_cancelled(cx, attempt),
            None => {}
        }
        // The shop forgot this device (Forget on the Server): back to pairing,
        // saying why. Waiting orders stay on the device for after.
        let forgotten = {
            let mut st = app_state().lock().unwrap();
            if st.device_role == DeviceRole::Client && st.client_paired && phone::link_state().needs_pairing {
                st.client_paired = false;
                if let Some(store) = st.store.as_ref() {
                    let _ = store.clear_client_pairing();
                }
                st.set_session(None);
                st.clear_team_edit_selection();
                st.pair_note = st.t("device_forgotten");
                st.screen = Screen::ClientPair;
                true
            } else {
                false
            }
        };
        if forgotten {
            self.sync_chrome(cx);
        }
        let answers = phone::take_done();
        let synced = phone::take_synced();
        if answers.is_empty() && !synced {
            if phone::link_state() != app_state().lock().unwrap().lan_shown {
                app_state().lock().unwrap().lan_shown = phone::link_state();
                self.sync_chrome(cx);
            }
            return;
        }
        let mut snack = None;
        let mut said = None;
        let mut receipt = None;
        let mut open_table: Option<String> = None;
        // What the shop device could not print for these answers (KOT, cancel
        // slip, bill, reprint): said with the answer, never "reached" alone.
        let mut paper: Vec<String> = Vec::new();
        {
            let mut st = app_state().lock().unwrap();
            for answer in answers {
                match answer.reply {
                    Err(e) => {
                        // The Server's own words, said about what it was: the
                        // request's name and the reason, each read on its own.
                        let sep = if e.is_offline() { " — " } else { ": " };
                        said = Some(locale::shown_failure(
                            &st.locale.language,
                            &answer.label,
                            sep,
                            &e.to_string(),
                        ));
                        if e.code() == "pair_again" {
                            st.client_paired = false;
                        }
                    }
                    Ok(reply) => {
                        let errors = reply["errors"].as_array().cloned().unwrap_or_default();
                        let mine: Vec<String> = errors
                            .iter()
                            .filter_map(|e| e.as_str())
                            .chain(reply["print_problem"].as_str())
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                            .map(str::to_string)
                            .collect();
                        // "Bill printed" would be a lie: the books moved the
                        // table to Bill, the paper did not come out.
                        if !mine.is_empty() && answer.follow == phone::Follow::BillText {
                            receipt = reply["text"].as_str().map(str::to_string);
                            // The counter's own words for the same thing.
                            said = Some(st.shown(&format!(
                                "Bill not printed ({}) · {BILL_ON_TABLE_NO_PAPER}",
                                mine.join("; ")
                            )));
                            continue;
                        }
                        for problem in mine {
                            if !paper.contains(&problem) {
                                paper.push(problem);
                            }
                        }
                        let raw = reply["message"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| answer.done.clone());
                        let (status, slip) = books_op::shift_slip_parts(&raw);
                        let mut status = status.to_string();
                        if let Some(slip) = slip {
                            let dir = st
                                .store
                                .as_ref()
                                .and_then(|s| s.db_path().parent().map(|p| p.to_path_buf()));
                            if let Some(note) = shift_slip_paper_note(print_share::print_text(
                                print_share::PrintKind::Bill,
                                slip,
                                dir.as_deref(),
                            )) {
                                status = format!("{status} · {note}");
                            }
                            st.last_receipt = slip.to_string();
                        }
                        said = Some(st.shown(&status));
                        match answer.follow {
                            phone::Follow::Refresh => {}
                            phone::Follow::Quiet => said = None,
                            phone::Follow::BillText => {
                                receipt = reply["text"].as_str().map(str::to_string);
                            }
                            phone::Follow::OpenTable(table_id) => {
                                open_table = Some(table_id);
                            }
                            phone::Follow::Sale => {
                                if let Ok(sale) = serde_json::from_value::<Sale>(reply) {
                                    said = Some(st.shown(&format!("Billed {} · {}", sale.invoice_no, answer.done)));
                                    snack = Some((sale.id, answer.done));
                                }
                            }
                        }
                    }
                }
            }
            st.lan_shown = phone::link_state();
        }
        if !paper.is_empty() {
            // What did not print at the shop, in the person's language where
            // the printer's words are a known message; else as they came.
            let lang = app_state().lock().unwrap().locale.language.clone();
            let paper = locale::shown_message(&lang, &format!("paper: {}", paper.join("; ")));
            let base = said.take().unwrap_or(locale::Shown {
                english: String::new(),
                text: String::new(),
            });
            said = Some(locale::Shown {
                english: format!("{} · {}", base.english, paper.english),
                text: format!("{} · {}", base.text, paper.text),
            });
        }
        // Reload outside the answer loop so a long SQL pass does not nest
        // under other UI work holding `app_state` (felt like a Client freeze).
        // Do not refill bill format fields while on Settings — same wipe as
        // Server BOOKS_CHANGED. Draft reset is gated in sync_printer_draft_from_books
        // (update_drafts=false on Settings); live config overlay still applies.
        if synced {
            let tid = {
                let mut st = app_state().lock().unwrap();
                if let Some(tid) = open_table.take() {
                    st.selected_table_id = Some(tid);
                }
                let _ = st.reload_all();
                FACET_DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
                st.selected_table_id.clone()
            };
            if let Some(tid) = tid {
                let _ = app_state().lock().unwrap().load_table_cart(&tid);
            }
        } else if let Some(tid) = open_table {
            let mut st = app_state().lock().unwrap();
            st.selected_table_id = Some(tid.clone());
            let _ = st.load_table_cart(&tid);
        }
        if let Some(shown) = said {
            self.show_shown(cx, shown);
        }
        {
            // A bill's own text beats the status on the receipt line.
            let mut st = app_state().lock().unwrap();
            if let Some((sale_id, _)) = &snack
                && let Some(text) = st.store.as_ref().and_then(|s| s.format_receipt_text(sale_id).ok())
            {
                receipt = Some(text);
            }
            if let Some(text) = receipt {
                st.last_receipt = text;
            }
        }
        if let Some((sale_id, text)) = snack {
            self.show_undo_snackbar(cx, sale_id, text);
        }
        self.sync_chrome(cx);
    }

    fn try_unlock(&mut self, cx: &mut Cx) {
        self.ensure_store(cx);
        {
            let st = app_state().lock().unwrap();
            if st.must_confirm_device_role || st.device_role == DeviceRole::Unset {
                drop(st);
                self.go(cx, Screen::DeviceSetup);
                return;
            }
        }
        let (pin, lock_as_owner, lock_staff_id, has_store, owner_setup_complete, pin_reset) = {
            let st = app_state().lock().unwrap();
            (
                st.pin_buffer.clone(),
                st.lock_as_owner,
                st.lock_staff_id.clone(),
                st.store.is_some(),
                st.owner_setup_complete,
                st.pin_reset_required,
            )
        };
        if !has_store {
            self.set_status(cx, "Storage not ready — restart the app");
            return;
        }
        // Too many wrong PINs: sit out the block before trying again.
        if let Some(left) = self.unlock_block_remaining() {
            self.set_status(
                cx,
                format!("Too many wrong PINs — wait {left}s, then try again"),
            );
            return;
        }
        if pin.len() < 4 {
            self.set_status(cx, "Enter at least 4 digits, then Unlock");
            return;
        }

        // First-run Owner PIN setup (Server shop UX).
        if !owner_setup_complete {
            let result = (|| -> Result<Option<PendingCloudLink>, String> {
                let mut st = app_state().lock().unwrap();
                let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
                let member = store.complete_owner_setup(&pin)?;
                let _ = store.set_active_session_staff_id(Some(&member.id));
                st.owner_setup_complete = true;
                st.onboarding_complete = false;
                st.onboard_step = 1;
                let held = st.unlock(member, true);
                st.reload_amount_visibility();
                st.pin_buffer.clear();
                st.pin_visible = false;
                st.lock_as_owner = true;
                // Nested under DeviceSetup so Back returns to Server/Client.
                st.nav_back.clear();
                st.nav_forward.clear();
                st.nav_back.push(Screen::DeviceSetup);
                st.screen = Screen::Onboard;
                st.status = st.t("owner_ready");
                Ok(held)
            })();
            match result {
                Ok(held) => {
                    log!("Kumkaj owner setup ok");
                    self.schedule_deferred_reload_all(cx);
                    self.link_held_sign_in(cx, held);
                }
                Err(ref e) => {
                    log!("Kumkaj owner setup failed: {e}");
                    let mut st = app_state().lock().unwrap();
                    st.pin_buffer.clear();
                    st.pin_visible = false;
                    drop(st);
                    self.set_status(cx, e.clone());
                }
            }
            self.sync_chrome(cx);
            return;
        }

        // The upgrade that replaced the PIN hasher handed every account back as
        // 0000. Reuse the first-run setup flow to get a real Owner PIN before
        // the till opens.
        if pin_reset {
            let result = (|| -> Result<Option<PendingCloudLink>, String> {
                let mut st = app_state().lock().unwrap();
                let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
                let member = store.complete_pin_reset(&pin)?;
                let _ = store.set_active_session_staff_id(Some(&member.id));
                let held = st.unlock(member.clone(), true);
                st.reload_amount_visibility();
                st.pin_buffer.clear();
                st.pin_visible = false;
                st.lock_as_owner = true;
                st.failed_unlocks = 0;
                st.screen = unlocked_home_from(&mut st);
                st.status = format!("New Owner PIN set — welcome back, {}", member.lock_label());
                Ok(held)
            })();
            match result {
                Ok(held) => {
                    log!("Kumkaj owner PIN reset ok");
                    self.schedule_deferred_reload_all(cx);
                    self.link_held_sign_in(cx, held);
                }
                Err(ref e) => {
                    log!("Kumkaj owner PIN reset failed: {e}");
                    let mut st = app_state().lock().unwrap();
                    st.pin_buffer.clear();
                    st.pin_visible = false;
                    drop(st);
                    self.set_status(cx, e.clone());
                }
            }
            self.sync_chrome(cx);
            return;
        }

        // A paired device signs in on the Server (PINs are checked there,
        // never on the device), off the UI thread. Sync strips PIN hashes —
        // never fall through to local authenticate_staff_pin on a Client.
        let (is_client_paired, lan_link, staff_id_for_lan) = {
            let st = app_state().lock().unwrap();
            let is_client_paired = st.device_role == DeviceRole::Client && st.client_paired;
            let staff_id = if lock_as_owner {
                None
            } else {
                lock_staff_id.clone().or_else(|| {
                    st.staff
                        .iter()
                        .find(|s| !s.is_owner())
                        .map(|s| s.id.clone())
                })
            };
            let link = is_client_paired
                .then(|| {
                    st.store.as_ref().and_then(|s| {
                        Some(net::Link {
                            base: s.server_url().ok()??,
                            device: s.client_device_token().ok()??,
                            ..net::Link::default()
                        })
                    })
                })
                .flatten();
            (is_client_paired, link, staff_id)
        };
        if is_client_paired {
            if let Some(link) = lan_link {
                {
                    let mut st = app_state().lock().unwrap();
                    if st.lan_sign_in_busy {
                        return;
                    }
                    st.lan_sign_in_busy = true;
                    st.status = "Checking your PIN with the shop…".into();
                }
                let pin = pin.clone();
                let staff_id = staff_id_for_lan.clone();
                let _ = std::thread::Builder::new()
                    .name("khaynjo-sign-in".into())
                    .spawn(move || {
                        let reply = net::client_login(&link, staff_id.as_deref(), &pin);
                        *lan_once().lock().unwrap() = Some(LanOnce::SignIn {
                            staff_id,
                            pin,
                            reply: Box::new(reply),
                        });
                        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
                    });
                self.sync_chrome(cx);
                return;
            }
            // No URL/token but still marked paired: offline unlock only (remembered PIN).
            let (auth, note) = {
                let st = app_state().lock().unwrap();
                match st.store.as_ref() {
                    Some(store) => match store.offline_lan_sign_in(staff_id_for_lan.as_deref(), &pin)
                    {
                        Ok(Some((staff, _))) => (
                            Ok(Some(staff)),
                            Some(
                                "Offline — orders wait on this device until the Wi‑Fi is back"
                                    .to_string(),
                            ),
                        ),
                        Ok(None) => (
                            Err(
                                "Can't reach the shop's server — check the Wi‑Fi (or unlock once while online so this device remembers your PIN)"
                                    .into(),
                            ),
                            None,
                        ),
                        Err(e) => (Err(e), None),
                    },
                    None => (Err("Storage not ready".into()), None),
                }
            };
            self.finish_unlock(cx, auth, lock_as_owner, note, true);
            return;
        }

        // Auth runs without holding the app mutex (PIN verify must not freeze the UI).
        // Emergency unlock PIN is checked first (wipe + open as Owner, looks normal).
        let mut emergency = false;
        let auth = {
            let st = app_state().lock().unwrap();
            match st.store.as_ref() {
                Some(store) => {
                    if let Ok(Some(owner)) = store.try_duress_unlock(&pin) {
                        emergency = true;
                        Ok(Some(owner))
                    } else if lock_as_owner {
                        store.authenticate_owner_pin(&pin)
                    } else {
                        match &lock_staff_id {
                            Some(id) => store.authenticate_staff_pin(id, &pin),
                            None => Ok(None),
                        }
                    }
                }
                None => Err("Storage not ready".into()),
            }
        };
        // An emergency unlock links nothing: a cloud sign-in that was waiting
        // for the Owner's PIN is dropped, unseen (`AppState::unlock`).
        self.finish_unlock(cx, auth, lock_as_owner, None, !emergency);
    }

    /// The Server's answer to a device's sign-in. Out of reach: whoever last
    /// signed in on this device may unlock with the session saved then.
    fn finish_lan_sign_in(
        &mut self,
        cx: &mut Cx,
        staff_id: Option<String>,
        pin: String,
        reply: Result<net::LoginOk, net::LanError>,
    ) {
        let lock_as_owner = staff_id.is_none();
        let (auth, note) = {
            let mut st = app_state().lock().unwrap();
            st.lan_sign_in_busy = false;
            let Some(store) = st.store.as_ref() else {
                return;
            };
            match reply {
                Ok(ok) => {
                    let saved = store.remember_lan_sign_in(&ok.staff, &pin, &ok.session);
                    phone::signed_in();
                    (saved.map(|()| Some(ok.staff)), None)
                }
                Err(e) if e.is_offline() => match store.offline_lan_sign_in(staff_id.as_deref(), &pin) {
                    Ok(Some((staff, _))) => (
                        Ok(Some(staff)),
                        Some("Offline — orders wait on this device until the Wi‑Fi is back".to_string()),
                    ),
                    Ok(None) => (Err(format!("{e} — and this person has not signed in on this device before")), None),
                    Err(err) => (Err(err), None),
                },
                Err(e) if e.code() == "wrong_pin" => (Ok(None), None),
                Err(e) if e.code() == "pair_again" => {
                    // Forgotten by the shop: pair again, and say why.
                    let _ = store.clear_client_pairing();
                    st.client_paired = false;
                    st.pair_note = st.t("device_forgotten");
                    st.screen = Screen::ClientPair;
                    (Err(st.pair_note.clone()), None)
                }
                Err(e) => (Err(e.to_string()), None),
            }
        };
        self.finish_unlock(cx, auth, lock_as_owner, note, true);
    }

    /// `by_own_pin`: the person typed their own PIN (not the emergency PIN) —
    /// only then may the Owner's unlock link a held cloud sign-in
    /// (`AppState::unlock`).
    fn finish_unlock(
        &mut self,
        cx: &mut Cx,
        auth: Result<Option<StaffMember>, String>,
        lock_as_owner: bool,
        note: Option<String>,
        by_own_pin: bool,
    ) {
        let result = {
            let mut st = app_state().lock().unwrap();
            if !st.lock_as_owner && st.lock_staff_id.is_none() {
                st.lock_staff_id = st
                    .staff
                    .iter()
                    .find(|s| !s.is_owner())
                    .map(|s| s.id.clone());
            }
            match auth {
                Ok(Some(member)) => {
                    if let Some(store) = st.store.as_ref() {
                        let _ = store.set_active_session_staff_id(Some(&member.id));
                    }
                    let held = st.unlock(member.clone(), by_own_pin);
                    st.reload_amount_visibility();
                    st.sync_report_day_lens_from_shop();
                    st.pin_buffer.clear();
                    st.pin_visible = false;
                    st.failed_unlocks = 0;
                    st.unlock_blocked_until = None;
                    if st.device_role == DeviceRole::Client && !st.client_paired {
                        st.nav_back.clear();
                        st.nav_forward.clear();
                        st.nav_back.push(Screen::DeviceSetup);
                        st.screen = Screen::ClientPair;
                        st.status = "Pair to the shop device before selling".into();
                    } else if st.device_role.is_host() && !st.onboarding_complete {
                        st.nav_back.clear();
                        st.nav_forward.clear();
                        st.nav_back.push(Screen::DeviceSetup);
                        st.screen = Screen::Onboard;
                        st.status = format!("Welcome, {} — finish shop setup", member.lock_label());
                    } else {
                        // Main till is a visit root — no Back into setup.
                        st.nav_back.clear();
                        st.nav_forward.clear();
                        st.screen = unlocked_home_from(&mut st);
                        st.status = match &note {
                            Some(note) => format!("Welcome, {} · {note}", member.lock_label()),
                            None => format!("Welcome, {}", member.lock_label()),
                        };
                    }
                    if st.device_role == DeviceRole::Client
                        && st.client_paired
                        && let Some(store) = st.store.as_ref()
                    {
                        phone::start(store.db_path().to_path_buf());
                    }
                    if st.uses_lan()
                        && let Some(store) = st.store.as_ref() {
                            let path = store.db_path().to_path_buf();
                            if net::ensure_server(path).is_ok() {
                                firewall_job(|| Ok(net::firewall_allows_phones()));
                            }
                        }
                    // The books live here: back them up every day (started
                    // below, once this guard is gone).
                    let backups = st
                        .device_role
                        .is_host()
                        .then(|| st.store.as_ref().map(|s| s.db_path().to_path_buf()))
                        .flatten();
                    Ok((backups, held))
                }
                Ok(None) => {
                    st.pin_buffer.clear();
                    st.pin_visible = false;
                    st.failed_unlocks = st.failed_unlocks.saturating_add(1);
                    if st.failed_unlocks >= UNLOCK_ATTEMPT_LIMIT {
                        st.failed_unlocks = 0;
                        st.unlock_blocked_until =
                            Some(std::time::Instant::now() + UNLOCK_BLOCK);
                        Err(format!(
                            "Too many wrong PINs — locked for {}s",
                            UNLOCK_BLOCK.as_secs()
                        ))
                    } else {
                        let left = UNLOCK_ATTEMPT_LIMIT - st.failed_unlocks;
                        Err(if lock_as_owner {
                            format!("Wrong Owner PIN — {left} tries left")
                        } else if st.lock_staff_id.is_none() {
                            "Add staff in Team first, or unlock as Owner".into()
                        } else {
                            let who = st
                                .lock_staff_id
                                .as_ref()
                                .and_then(|id| st.staff.iter().find(|s| &s.id == id))
                                .map(|s| s.lock_label())
                                .unwrap_or_else(|| "selected staff".into());
                            format!("Wrong PIN for {who} — {left} tries left")
                        })
                    }
                }
                Err(e) => Err(e),
            }
        };
        match result {
            Ok(_) => log!("Kumkaj unlock ok"),
            Err(ref e) => log!("Kumkaj unlock failed: {e}"),
        }
        match result {
            Ok((backups, held)) => {
                if let Some(books) = backups {
                    start_auto_backups(books);
                }
                let defer_books = {
                    let st = app_state().lock().unwrap();
                    st.session.is_some()
                        && st.onboarding_complete
                        && !matches!(
                            st.screen,
                            Screen::ClientPair | Screen::Onboard | Screen::DeviceSetup | Screen::Lock
                        )
                };
                if defer_books {
                    self.schedule_deferred_books_overview(cx);
                }
                self.link_held_sign_in(cx, held);
            }
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Soft-keyboard Done / Unlock-with-login: same path as the login button.
    fn try_unlock_with_login(&mut self, cx: &mut Cx) {
        let login = self.ui.text_input(cx, ids!(lock_login_id)).text();
        let password = self.ui.text_input(cx, ids!(lock_login_password)).text();
        let result = (|| -> Result<(), String> {
            let mut st = app_state().lock().unwrap();
            if st.pin_reset_required {
                return Err("Owner must set a new PIN first".into());
            }
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            // Emergency PIN may be typed in the password field (same digits).
            let member = match store.try_duress_unlock(&password)? {
                Some(owner) => owner,
                None => store
                    .authenticate_login(&login, &password)?
                    .ok_or_else(|| "Wrong login or password".to_string())?,
            };
            let _ = store.set_active_session_staff_id(Some(&member.id));
            // A login (or the emergency PIN typed here) is not the Owner's
            // PIN: a cloud sign-in held for that PIN is dropped.
            let _ = st.unlock(member.clone(), false);
            st.reload_amount_visibility();
            st.screen = if st.device_role.is_host() && !st.onboarding_complete {
                Screen::Onboard
            } else {
                unlocked_home_from(&mut st)
            };
            st.status = format!("Welcome, {}", member.lock_label());
            let _ = st.reload_all();
            if st.screen == Screen::Books {
                let _ = st.refresh_books_overview();
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.set_status(cx, e);
        }
        self.sync_chrome(cx);
    }

    fn paint_cloud_auth_busy_chrome(&mut self, cx: &mut Cx) {
        let busy = cloud_auth_busy();
        let status = cloud_auth_progress().lock().unwrap().clone();
        // Lock screen and Settings → Khaynjo account share one busy flag.
        for (ok, progress, cancel, forgot, shop) in [
            (
                ids!(lock_cloud_ok),
                ids!(lock_cloud_progress),
                ids!(lock_cloud_cancel),
                ids!(lock_cloud_forgot),
                ids!(lock_cloud_shop),
            ),
            (
                ids!(settings_cloud_ok),
                ids!(settings_cloud_progress),
                ids!(settings_cloud_cancel),
                ids!(settings_cloud_forgot),
                ids!(settings_cloud_shop),
            ),
        ] {
            self.ui.button(cx, ok).set_visible(cx, !busy);
            self.ui.widget(cx, progress).set_visible(cx, busy);
            if busy && !status.is_empty() {
                self.ui
                    .widget(cx, progress)
                    .set_text(cx, &plain_display_text(&status));
            }
            self.ui.button(cx, cancel).set_visible(cx, busy);
            self.ui.button(cx, forgot).set_visible(cx, !busy);
            self.ui.button(cx, shop).set_visible(cx, !busy);
        }
        self.paint_inapp_sign_in(cx, busy);
        if busy
            && let Ok(st) = app_state().try_lock() {
                let cancel = st.t("cloud_cancel");
                drop(st);
                self.ui
                    .button(cx, ids!(lock_cloud_cancel))
                    .set_text(cx, &cancel);
                self.ui
                    .button(cx, ids!(settings_cloud_cancel))
                    .set_text(cx, &cancel);
            }
    }

    /// Phone and provider sign-in rows on Lock and Settings: shown only where
    /// this build can use them (`cloud_auth_inapp`), hidden while a request
    /// is on its way; the code row only once a code was sent.
    fn paint_inapp_sign_in(&mut self, cx: &mut Cx, busy: bool) {
        use cloud_auth_inapp::Provider;
        let phone = cloud_auth_inapp::phone_available() && !busy;
        let code_sent = phone && cloud_phone_session().lock().unwrap().is_some();
        let words = app_state().try_lock().ok().map(|st| {
            (
                st.t("cloud_phone_ph"),
                st.t("cloud_send_code"),
                st.t("cloud_code_ph"),
                st.t("cloud_verify_code"),
                st.t("cloud_continue_with"),
            )
        });
        let rows = [
            (
                ids!(lock_cloud_phone),
                ids!(lock_cloud_phone_send),
                ids!(lock_cloud_phone_code),
                ids!(lock_cloud_phone_verify),
                [ids!(lock_cloud_google), ids!(lock_cloud_microsoft), ids!(lock_cloud_github)],
            ),
            (
                ids!(settings_cloud_phone),
                ids!(settings_cloud_phone_send),
                ids!(settings_cloud_phone_code),
                ids!(settings_cloud_phone_verify),
                [ids!(settings_cloud_google), ids!(settings_cloud_microsoft), ids!(settings_cloud_github)],
            ),
        ];
        for ((field, send, code, verify, providers), (phone_row, code_row)) in rows.into_iter().zip([
            (ids!(lock_cloud_phone_row), ids!(lock_cloud_code_row)),
            (ids!(settings_cloud_phone_row), ids!(settings_cloud_code_row)),
        ]) {
            if let Some((phone_ph, send_t, code_ph, verify_t, with)) = &words {
                self.ui.text_input(cx, field).set_empty_text(cx, phone_ph.clone());
                self.ui.button(cx, send).set_text(cx, send_t);
                self.ui.text_input(cx, code).set_empty_text(cx, code_ph.clone());
                self.ui.button(cx, verify).set_text(cx, verify_t);
                for (id, p) in providers.iter().zip(Provider::ALL) {
                    self.ui.button(cx, *id).set_text(cx, &with.replace("{provider}", p.name()));
                }
            }
            self.ui.widget(cx, phone_row).set_visible(cx, phone);
            self.ui.widget(cx, code_row).set_visible(cx, code_sent);
            for (id, p) in providers.iter().zip(Provider::ALL) {
                self.ui.button(cx, *id).set_visible(cx, !busy && p.available());
            }
        }
    }

    /// True when Settings → Khaynjo account is the open panel (sign-in fields there).
    fn cloud_auth_from_settings(&self) -> bool {
        app_state().lock().unwrap().settings_panel == Some("cloud")
    }

    /// Cancel: the request on its way is waited for no more (its answer is
    /// dropped by its worker, or by `take_cloud_sign_in` if it is already
    /// here), and the typed password goes.
    fn abandon_cloud_auth(&mut self, cx: &mut Cx) {
        // The answer may already be here (the wait is 0) with Cancel still
        // showing: the ticket is dropped all the same. State work is
        // `abandon_cloud_auth_work` so Cancel is tested without a `Cx` (W9).
        let did = {
            let mut st = app_state().lock().unwrap();
            st.abandon_cloud_auth_work()
        };
        if !did {
            return;
        }
        cloud_idp_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        self.empty_stale_lock_cloud_fields(cx);
        self.paint_cloud_auth_busy_chrome(cx);
        self.clear_stale_work_status(cx);
        self.set_status(cx, app_t("cancelled"));
    }

    /// Settings → Khaynjo account → Sign out. The work is
    /// `AppState::sign_out_cloud_on_this_device` (tested without a `Cx`):
    /// here a provider sign-in waiting in the browser is stopped too, and
    /// the panel repaints signed out.
    fn sign_out_cloud(&mut self, cx: &mut Cx) {
        let done = {
            let mut st = app_state().lock().unwrap();
            st.sign_out_cloud_on_this_device()
        };
        match done {
            Ok(()) => {
                cloud_idp_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
                self.empty_stale_lock_cloud_fields(cx);
                self.paint_cloud_auth_busy_chrome(cx);
                self.paint_settings_cloud_panel(cx);
                self.set_status(cx, app_t("cloud_signed_out"));
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Register-or-sign-in with Firebase, then ensure cloud account via `/v1/me`.
    /// Emergency server login (secret username/password) wipes silently first —
    /// looks like a normal successful unlock; never tips off.
    fn start_cloud_continue(&mut self, cx: &mut Cx) {
        let from_settings = self.cloud_auth_from_settings();
        let (email, password, name) = if from_settings {
            (
                self.ui.text_input(cx, ids!(settings_cloud_email)).text(),
                self.ui.text_input(cx, ids!(settings_cloud_password)).text(),
                self.ui.text_input(cx, ids!(settings_cloud_name)).text(),
            )
        } else {
            (
                self.ui.text_input(cx, ids!(lock_cloud_email)).text(),
                self.ui.text_input(cx, ids!(lock_cloud_password)).text(),
                self.ui.text_input(cx, ids!(lock_cloud_name)).text(),
            )
        };
        // Duress check on the UI thread before any Firebase call.
        let duress_owner = {
            let st = app_state().lock().unwrap();
            st.store
                .as_ref()
                .and_then(|s| s.try_duress_cloud_login(&email, &password).ok())
                .flatten()
        };
        if let Some(owner) = duress_owner {
            let result: Result<(), String> = {
                let mut st = app_state().lock().unwrap();
                if let Some(store) = st.store.as_ref() {
                    let _ = store.set_active_session_staff_id(Some(&owner.id));
                }
                // Links nothing: a sign-in held for the Owner's PIN is dropped.
                let _ = st.unlock(owner.clone(), false);
                st.reload_amount_visibility();
                st.screen = if st.device_role.is_host() && !st.onboarding_complete {
                    Screen::Onboard
                } else {
                    unlocked_home_from(&mut st)
                };
                // Tip-off safe: looks like a normal welcome.
                st.status = format!("Welcome, {}", owner.lock_label());
                let _ = st.reload_all();
                Ok(())
            };
            match result {
                Ok(()) => self.sync_chrome(cx),
                Err(e) => self.set_status(cx, e),
            }
            return;
        }
        if cloud_auth_busy() {
            return;
        }
        // The ticket this sign-in's answer must still match when it comes.
        let request = begin_cloud_auth_request();
        let ticket = app_state().lock().unwrap().start_cloud_sign_in(request);
        let Some(ticket) = ticket else {
            cloud_auth_waiting().store(0, std::sync::atomic::Ordering::SeqCst);
            return;
        };
        let progress = app_t("cloud_signing_in");
        *cloud_auth_progress().lock().unwrap() = progress.clone();
        self.show_work_status(cx, progress);
        self.paint_cloud_auth_busy_chrome(cx);
        std::thread::spawn(move || {
            let result = cloud_api::continue_and_ensure(
                &email,
                &password,
                Some(name.as_str()).filter(|s| !s.trim().is_empty()),
            );
            deliver_cloud_auth_answer(request, CloudOnce::Continue(ticket, Box::new(result)));
        });
    }

    /// The Lock or the Settings copy of a sign-in field, whichever is open.
    fn cloud_field(&mut self, cx: &mut Cx, lock: &[LiveId], settings: &[LiveId]) -> String {
        if self.cloud_auth_from_settings() {
            self.ui.text_input(cx, settings).text()
        } else {
            self.ui.text_input(cx, lock).text()
        }
    }

    /// Phone sign-in, step 1: text a code (in the app; `cloud_auth_inapp`).
    fn start_cloud_phone_send(&mut self, cx: &mut Cx) {
        if cloud_auth_busy() || !cloud_auth_inapp::phone_available() {
            return;
        }
        let typed = self.cloud_field(cx, ids!(lock_cloud_phone), ids!(settings_cloud_phone));
        let phone = match cloud_auth_inapp::normalize_phone(&typed) {
            Ok(p) => p,
            Err(e) => {
                self.set_status(cx, e);
                return;
            }
        };
        *cloud_phone_session().lock().unwrap() = None;
        let request = begin_cloud_auth_request();
        let progress = app_t("cloud_sending_code");
        *cloud_auth_progress().lock().unwrap() = progress.clone();
        self.show_work_status(cx, progress);
        self.paint_cloud_auth_busy_chrome(cx);
        std::thread::spawn(move || {
            let result = cloud_auth_inapp::send_phone_code(&phone);
            deliver_cloud_auth_answer(request, CloudOnce::PhoneCode(phone, result));
        });
    }

    /// Phone sign-in, step 2: the code signs in, then the same `/v1/me` →
    /// Owner PIN link → sync path as email (`finish_cloud_continue`).
    fn start_cloud_phone_verify(&mut self, cx: &mut Cx) {
        if cloud_auth_busy() {
            return;
        }
        let code = self.cloud_field(cx, ids!(lock_cloud_phone_code), ids!(settings_cloud_phone_code));
        let Some(session_info) = cloud_phone_session().lock().unwrap().clone() else {
            self.set_status(cx, cloud_auth_inapp::friendly_sign_in_message("SESSION_EXPIRED"));
            return;
        };
        self.start_cloud_sign_in_with(cx, app_t("cloud_signing_in"), move |_| {
            let (session, created) = cloud_auth_inapp::sign_in_with_phone_code(&session_info, &code)?;
            *cloud_phone_session().lock().unwrap() = None;
            cloud_api::ensure_with_session(session, created)
        });
    }

    /// Google / Microsoft / GitHub: the provider's own page in the system
    /// browser, its answer back to the app on a loopback address — never
    /// the website.
    fn start_cloud_provider(&mut self, cx: &mut Cx, provider: cloud_auth_inapp::Provider) {
        if cloud_auth_busy() || !provider.available() {
            return;
        }
        let progress = app_t("cloud_finish_in_browser").replace("{provider}", provider.name());
        cloud_idp_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
        self.start_cloud_sign_in_with(cx, progress, move |_| {
            let (session, created) = cloud_auth_inapp::sign_in_with_provider(
                provider,
                cloud_auth::open_url,
                cloud_idp_cancel(),
            )?;
            cloud_api::ensure_with_session(session, created)
        });
    }

    /// Start a sign-in whose answer `finish_cloud_continue` decides, like
    /// the email Continue: one ticket, one wait, Cancel stops it.
    fn start_cloud_sign_in_with(
        &mut self,
        cx: &mut Cx,
        progress: String,
        work: impl FnOnce(()) -> Result<cloud_api::CloudBootstrap, String> + Send + 'static,
    ) {
        let request = begin_cloud_auth_request();
        let ticket = app_state().lock().unwrap().start_cloud_sign_in(request);
        let Some(ticket) = ticket else {
            cloud_auth_waiting().store(0, std::sync::atomic::Ordering::SeqCst);
            return;
        };
        *cloud_auth_progress().lock().unwrap() = progress.clone();
        self.show_work_status(cx, progress);
        self.paint_cloud_auth_busy_chrome(cx);
        std::thread::spawn(move || {
            let result = work(());
            deliver_cloud_auth_answer(request, CloudOnce::Continue(ticket, Box::new(result)));
        });
    }

    fn start_cloud_forgot(&mut self, cx: &mut Cx) {
        if cloud_auth_busy() {
            return;
        }
        let request = begin_cloud_auth_request();
        let email = if self.cloud_auth_from_settings() {
            self.ui.text_input(cx, ids!(settings_cloud_email)).text()
        } else {
            self.ui.text_input(cx, ids!(lock_cloud_email)).text()
        };
        let progress = app_t("cloud_sending_reset");
        *cloud_auth_progress().lock().unwrap() = progress.clone();
        self.show_work_status(cx, progress);
        self.paint_cloud_auth_busy_chrome(cx);
        std::thread::spawn(move || {
            let result = cloud_auth::send_password_reset(&email);
            deliver_cloud_auth_answer(request, CloudOnce::Forgot(result));
        });
    }

    fn take_cloud_answers(&mut self, cx: &mut Cx) {
        // The lasting sync line under the account: an open Settings →
        // Khaynjo account shows a round that ended while it was open.
        if cloud_sync_line_moved() {
            let cloud_open = {
                let st = app_state().lock().unwrap();
                st.screen == Screen::Settings && st.settings_panel == Some("cloud")
            };
            if cloud_open {
                self.paint_settings_cloud_panel(cx);
            }
        }
        // A catch-up's line first: a sign-in answer taken in the same wake
        // has the last word on the status line.
        let note = cloud_sync_note().lock().unwrap().take();
        if let Some(note) = note {
            self.clear_stale_work_status(cx);
            match note {
                Ok(msg) => self.set_status(cx, msg),
                Err(e) => self.set_status(cx, e),
            }
        }
        let once = cloud_once().lock().unwrap().take();
        match once {
            Some(CloudOnce::Continue(ticket, reply)) => {
                self.finish_cloud_continue(cx, ticket, *reply)
            }
            Some(CloudOnce::PhoneCode(phone, reply)) => {
                self.paint_cloud_auth_busy_chrome(cx);
                self.clear_stale_work_status(cx);
                match reply {
                    Ok(session_info) => {
                        *cloud_phone_session().lock().unwrap() = Some(session_info);
                        self.paint_cloud_auth_busy_chrome(cx);
                        self.set_status(cx, app_t("cloud_code_sent").replace("{phone}", &phone));
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            Some(CloudOnce::Forgot(reply)) => {
                self.paint_cloud_auth_busy_chrome(cx);
                self.clear_stale_work_status(cx);
                match reply {
                    Ok(()) => self.set_status(cx, app_t("cloud_forgot_sent")),
                    Err(e) => self.set_status(cx, e),
                }
            }
            None => {}
        }
    }

    fn finish_cloud_continue(
        &mut self,
        cx: &mut Cx,
        ticket: CloudSignInTicket,
        reply: Result<cloud_api::CloudBootstrap, String>,
    ) {
        // Whatever the answer, the typed password goes. The answer is decided
        // only if it is still the sign-in the screen waits for, for the open
        // books, with nobody let in and no lock since it started; otherwise
        // nothing of it is kept or said (`AppState::take_cloud_sign_in`).
        let counts = app_state().lock().unwrap().take_cloud_sign_in(&ticket);
        self.empty_stale_lock_cloud_fields(cx);
        self.paint_cloud_auth_busy_chrome(cx);
        self.clear_stale_work_status(cx);
        if !counts {
            return;
        }
        let bootstrap = match reply {
            Ok(b) => b,
            Err(e) => {
                self.set_status(cx, e);
                return;
            }
        };
        let created = bootstrap.created_auth;
        let plan_title = bootstrap
            .subscription
            .as_ref()
            .map(|s| {
                if s.plan_id == "live_cloud" {
                    format!(
                        "Live cloud · {} GB · {} Mbps",
                        s.quota_gb.map(|g| g.to_string()).unwrap_or_else(|| "—".into()),
                        s.speed_mbps
                            .map(|m| m.to_string())
                            .unwrap_or_else(|| "—".into())
                    )
                } else {
                    s.title.clone()
                }
            })
            .unwrap_or_else(|| "Free forever".into());
        let catalog = bootstrap
            .plans
            .iter()
            // What the shop sells today: Live cloud (Custom is a quote on the
            // page). Support only is no longer an offer.
            .filter(|p| p.plan_id == "live_cloud" || p.configure)
            .map(|p| {
                format!(
                    "{} {}",
                    p.title,
                    cloud_api::format_plan_price_inr(p.price_inr_paise)
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        // Which payment provider and mode the cloud runs is for developers
        // (the log), never the owner's status line — as on /account.
        if let Some(b) = bootstrap.billing.as_ref().filter(|b| b.enabled) {
            log!(
                "Khaynjo Cloud billing: {} ({})",
                b.default_provider.as_deref().unwrap_or("—"),
                b.providers.join(",")
            );
        }
        let (welcome_line, status_msg) = {
            let st = app_state().lock().unwrap();
            let base = st
                .t("cloud_welcome")
                .replace("{user}", &bootstrap.me.username)
                .replace("{plan}", &plan_title);
            let mut msg = if created {
                format!("{} — {}", st.t("cloud_created"), base)
            } else {
                base
            };
            // The line for the lock screen, without the plan list.
            let welcome = msg.clone();
            if !catalog.is_empty() {
                msg.push_str(&format!(" | Plans: {catalog}"));
            }
            (welcome, msg)
        };
        // What this sign-in may do here (`cloud_auth::LockSignIn`): signing in
        // proves who the person is, not that this shop is theirs. Nobody was
        // let in since it started (`take_cloud_sign_in`): it is judged by who
        // was unlocked then.
        let decided = (|| -> Result<(cloud_auth::LockSignIn, PathBuf), String> {
            let st = app_state().lock().unwrap();
            if st.pin_reset_required {
                return Err("Owner must set a new PIN first".into());
            }
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            let books = store.db_path().to_path_buf();
            let linked = store.cloud_firebase_uid().ok().flatten().unwrap_or_default();
            let owner_unlocked = st.session.as_ref().is_some_and(|m| m.is_owner());
            Ok((
                cloud_auth::lock_sign_in(
                    st.device_role == DeviceRole::Client,
                    &linked,
                    &bootstrap.session.local_id,
                    owner_unlocked,
                ),
                books,
            ))
        })();
        match decided {
            Err(e) => self.set_status(cx, e),
            // A Client till: the account is checked; a shop is linked on the
            // shop device.
            Ok((cloud_auth::LockSignIn::AccountOnly, _)) => self.set_status(cx, status_msg),
            Ok((cloud_auth::LockSignIn::WaitForOwnerPin, books)) => {
                // Signed in — and that alone opens nothing. The Owner's own
                // PIN links this shop to the account (`AppState::unlock`).
                let line = {
                    let mut st = app_state().lock().unwrap();
                    let line = format!("{welcome_line} — {}", st.t("enter_owner_passcode"));
                    st.pending_cloud_link = Some(PendingCloudLink {
                        books,
                        bootstrap,
                        status_msg,
                        at: std::time::Instant::now(),
                    });
                    st.lock_as_owner = true;
                    st.pin_buffer.clear();
                    st.pin_visible = false;
                    line
                };
                self.set_status(cx, line);
            }
            Ok((cloud_auth::LockSignIn::OpenAsOwner, _)) => {
                self.apply_cloud_link(cx, bootstrap, status_msg, true)
            }
            Ok((cloud_auth::LockSignIn::LinkNow, _)) => {
                self.apply_cloud_link(cx, bootstrap, status_msg, false)
            }
        }
        self.sync_chrome(cx);
    }

    /// The Owner's own PIN just let them in, and `AppState::unlock` handed
    /// back the cloud sign-in that was held for it
    /// (`LockSignIn::WaitForOwnerPin`): link the shop to that account now.
    /// Every other unlock, and every lock, has dropped it already.
    fn link_held_sign_in(&mut self, cx: &mut Cx, held: Option<PendingCloudLink>) {
        if let Some(link) = held {
            self.apply_cloud_link(cx, link.bootstrap, link.status_msg, false);
        }
    }

    /// Link the open shop to the signed-in account: keep the session beside
    /// its books, note the account in the books, start the sync loop and a
    /// first catch-up. `open_as_owner`: also unlock as Owner — only for the
    /// account the shop was already linked to (`LockSignIn::OpenAsOwner`).
    fn apply_cloud_link(
        &mut self,
        cx: &mut Cx,
        bootstrap: cloud_api::CloudBootstrap,
        status_msg: String,
        open_as_owner: bool,
    ) {
        let apply = (|| -> Result<(), String> {
            let mut st = app_state().lock().unwrap();
            if st.pin_reset_required {
                return Err("Owner must set a new PIN first".into());
            }
            let db_path = st
                .store
                .as_ref()
                .map(|s| s.db_path().to_path_buf())
                .ok_or_else(|| "Storage not ready".to_string())?;
            cloud_auth::save_session(&db_path, &bootstrap.session)?;
            // Continuous sync loop (lease heartbeat + push/pull) while signed in.
            ensure_cloud_sync_loop(db_path.clone());
            if let Some(store) = st.store.as_ref() {
                store.save_cloud_account_meta(
                    &bootstrap.me.account_id,
                    &bootstrap.me.username,
                    &bootstrap.session.local_id,
                    bootstrap
                        .me
                        .email
                        .as_deref()
                        .or(bootstrap.session.email.as_deref()),
                )?;
            }
            let owner = if open_as_owner {
                st.store
                    .as_ref()
                    .and_then(|s| s.list_staff().ok())
                    .and_then(|staff| staff.into_iter().find(|m| m.is_owner()))
            } else {
                None
            };
            if let Some(member) = owner {
                if let Some(store) = st.store.as_ref() {
                    let _ = store.set_active_session_staff_id(Some(&member.id));
                }
                // The shop's own account is not the Owner's PIN: a sign-in
                // held for that PIN is dropped, not linked.
                let _ = st.unlock(member, false);
                st.reload_amount_visibility();
                st.screen = if st.device_role.is_host() && !st.onboarding_complete {
                    Screen::Onboard
                } else {
                    unlocked_home_from(&mut st)
                };
                let _ = st.reload_all();
                if st.screen == Screen::Books {
                    let _ = st.refresh_books_overview();
                }
            }
            st.status = status_msg.clone();
            Ok(())
        })();
        match apply {
            Ok(()) => {
                self.set_status(cx, status_msg);
                // After a successful sign-in, back up / catch up the diary.
                // Empty local never uploads over cloud; seeding an empty hub
                // is allowed because the owner just authenticated.
                let token = bootstrap.session.id_token.clone();
                let path = {
                    let st = app_state().lock().unwrap();
                    st.store.as_ref().map(|s| s.db_path().to_path_buf())
                };
                if let Some(path) = path {
                    std::thread::spawn(move || {
                        let msg = (|| -> Result<String, String> {
                            let store = Store::open_path(&path)?;
                            let report = cloud_sync::bilateral_catch_up(
                                &store, &token, true, false,
                            )?;
                            // The cloud's refusal, as this line said before.
                            if let Some(why) = report.other_account {
                                return Err(why);
                            }
                            if let Some(reason) = report.blocked_reason {
                                return Ok(reason);
                            }
                            let fresh = cloud_sync::SyncStatusView::from_store(&store)?;
                            Ok(format!(
                                "Cloud backup: sent {} · received {} · {}",
                                report.pushed, report.pulled, fresh.note
                            ))
                        })();
                        post_cloud_sync_note(msg);
                    });
                }
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Fill Lock → Choose staff modal slots from non-owner people (max 12).
    fn paint_lock_staff_sheet(&mut self, cx: &mut Cx) {
        let (staff, selected) = {
            let st = app_state().lock().unwrap();
            let staff: Vec<(String, String)> = st
                .staff
                .iter()
                .filter(|s| !s.is_owner())
                .map(|s| (s.id.clone(), s.lock_label()))
                .collect();
            (staff, st.lock_staff_id.clone())
        };
        for (slot, path) in [
            (0usize, ids!(lock_s0)),
            (1, ids!(lock_s1)),
            (2, ids!(lock_s2)),
            (3, ids!(lock_s3)),
            (4, ids!(lock_s4)),
            (5, ids!(lock_s5)),
            (6, ids!(lock_s6)),
            (7, ids!(lock_s7)),
            (8, ids!(lock_s8)),
            (9, ids!(lock_s9)),
            (10, ids!(lock_s10)),
            (11, ids!(lock_s11)),
        ] {
            match staff.get(slot) {
                Some((id, label)) => {
                    let mark = if selected.as_ref() == Some(id) {
                        format!("› {label}")
                    } else {
                        label.clone()
                    };
                    self.ui.button(cx, path).set_visible(cx, true);
                    self.ui.button(cx, path).set_text(cx, &mark);
                }
                None => {
                    self.ui.button(cx, path).set_visible(cx, false);
                    self.ui.button(cx, path).set_text(cx, "");
                }
            }
        }
    }

    /// Open the menu window over the order desk: every dish, "All items"
    /// picked, nothing typed. On a desktop the search box takes the keys at
    /// once; on a tablet the keyboard waits for a tap on it (it would hide
    /// half the dishes).
    fn open_upi_qr_modal(&mut self, cx: &mut Cx) {
        let result = (|| -> Result<(String, String, Vec<u8>), String> {
            let st = app_state().lock().unwrap();
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            let vpa = store.upi_vpa()?;
            let payee = store.upi_payee()?;
            let amount = {
                let mut cart = st.cart.clone();
                let _ = store.apply_schemes_to_cart(&mut cart);
                let draft = cart.to_sale_draft()?;
                store.preview_sale_total(&draft)?
            };
            let uri = upi_qr::upi_pay_uri(&vpa, &payee, amount)?;
            let png = upi_qr::upi_qr_png(&uri, 8)?;
            let title_amt = st.money(Money(amount));
            Ok((format!("UPI {title_amt}"), title_amt, png))
        })();
        match result {
            Ok((title, amount, png)) => {
                self.ui
                    .label(cx, ids!(upi_qr_title))
                    .set_text(cx, &title);
                self.ui
                    .label(cx, ids!(upi_qr_amount))
                    .set_text(cx, &amount);
                let img = self.ui.image(cx, ids!(upi_qr_image));
                let _ = img.load_image_from_data(cx, &png);
                img.redraw(cx);
                self.ui.modal(cx, ids!(upi_qr_modal)).open(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    fn align_menu_pick_cart_page(&mut self, cx: &mut Cx, page: usize) {
        let cat = {
            let st = app_state().lock().unwrap();
            menu_pick_tab_keys(&st)
                .get(page)
                .cloned()
                .flatten()
        };
        let mut st = app_state().lock().unwrap();
        let changed = st.menu_category != cat;
        if changed {
            st.menu_category = cat;
            st.menu_pick_rev = st.menu_pick_rev.wrapping_add(1);
        }
        drop(st);
        // The dish tap that follows refreshes the screen itself: a second
        // full refresh here doubled every tap's work.
        if changed {
            self.sync_chrome(cx);
        }
    }

    fn apply_pending_menu_pick_tab(&mut self, cx: &mut Cx) {
        let Some(idx) = pending_menu_pick_tab().lock().unwrap().take() else {
            return;
        };
        let fill_frequent = {
            let mut st = app_state().lock().unwrap();
            let keys = menu_pick_tab_keys(&st);
            if idx >= keys.len() {
                return;
            }
            st.menu_category = keys.get(idx).cloned().flatten();
            let fill = if st.menu_category.as_deref() == Some(MENU_FREQUENT) {
                st.refresh_frequent_cache();
                Some((st.frequent_days, st.frequent_limit))
            } else {
                None
            };
            st.menu_pick_rev = st.menu_pick_rev.wrapping_add(1);
            fill
        };
        if let Some((days, limit)) = fill_frequent {
            self.ui
                .text_input(cx, ids!(frequent_days_input))
                .set_text(cx, &days.to_string());
            self.ui
                .text_input(cx, ids!(frequent_limit_input))
                .set_text(cx, &limit.to_string());
        }
        self.sync_chrome(cx);
        self.ui.widget(cx, ids!(product_list)).redraw(cx);
    }

    fn snap_menu_pick_scroll_to_category(&mut self, cx: &mut Cx) {
        let vp_w = *menu_pick_viewport_w().lock().unwrap();
        if vp_w < 8.0 {
            return;
        }
        let idx = {
            let st = app_state().lock().unwrap();
            let keys = menu_pick_tab_keys(&st);
            menu_pick_tab_index(&keys, &st.menu_category)
        };
        let scroll = self.ui.view(cx, MENU_PICK_SCROLL);
        let x = idx as f64 * vp_w;
        scroll.set_scroll_pos(cx, dvec2(x, 0.0));
        *menu_pick_last_scroll_x().lock().unwrap() = Some(x);
    }

    /// While Add dishes is open: follow finger scroll on the pager, snap to the
    /// nearest category page, and sync the category chips (swipe ↔ tab).
    fn tick_menu_pick_scroll_watch(&mut self, cx: &mut Cx) {
        let open = {
            let st = app_state().lock().unwrap();
            st.menu_pick_open && st.menu_filter.trim().is_empty()
        };
        if !open {
            *menu_pick_scroll_watch_frame().lock().unwrap() = None;
            *menu_pick_last_scroll_x().lock().unwrap() = None;
            return;
        }
        // A held swipe moves the strip with the finger; snapping now would
        // jump the page under it. The release snaps (MenuPickPager).
        if menu_pick_scroll_programmatic() || menu_pick_swipe_held() {
            *menu_pick_scroll_watch_frame().lock().unwrap() = Some(cx.new_next_frame());
            return;
        }
        let vp_w = *menu_pick_viewport_w().lock().unwrap();
        if vp_w < 8.0 {
            *menu_pick_scroll_watch_frame().lock().unwrap() = Some(cx.new_next_frame());
            return;
        }
        let scroll = self.ui.view(cx, MENU_PICK_SCROLL);
        let x = scroll.get_scroll_pos().x;
        let last = menu_pick_last_scroll_x().lock().unwrap().replace(x);
        let n = {
            let st = app_state().lock().unwrap();
            menu_pick_tab_keys(&st).len().clamp(1, MENU_PICK_PAGE_MAX)
        };
        let idx = ((x / vp_w).round() as usize).min(n - 1);
        let snap_x = idx as f64 * vp_w;
        let settled = last.map(|l| (l - x).abs() < 0.35).unwrap_or(false);
        if settled && (snap_x - x).abs() > 0.5 {
            scroll.set_scroll_pos(cx, dvec2(snap_x, 0.0));
            *menu_pick_last_scroll_x().lock().unwrap() = Some(snap_x);
            queue_menu_pick_tab_from_scroll(idx);
            self.apply_pending_menu_pick_tab(cx);
        } else if last.is_some_and(|l| (l - x).abs() > 0.5) {
            queue_menu_pick_tab_from_scroll(idx);
            self.apply_pending_menu_pick_tab(cx);
        }
        *menu_pick_scroll_watch_frame().lock().unwrap() = Some(cx.new_next_frame());
    }

    /// Step the horizontal pager one page at a time when a distant category chip is tapped.
    fn start_menu_pick_scroll_anim(&mut self, cx: &mut Cx, from_idx: usize, to_idx: usize) {
        if from_idx == to_idx {
            self.snap_menu_pick_scroll_to_category(cx);
            return;
        }
        let vp_w = *menu_pick_viewport_w().lock().unwrap();
        if vp_w < 8.0 {
            self.snap_menu_pick_scroll_to_category(cx);
            return;
        }
        let step = if to_idx > from_idx { 1i32 } else { -1 };
        let mut step_x = Vec::new();
        let mut i = from_idx as i32;
        loop {
            i += step;
            step_x.push(i as f64 * vp_w);
            if i as usize == to_idx {
                break;
            }
        }
        *menu_pick_scroll_anim().lock().unwrap() = Some(MenuPickScrollAnim {
            step_x,
            step_i: 0,
            step_start: std::time::Instant::now(),
            step_duration: 0.11,
        });
        *menu_pick_scroll_anim_frame().lock().unwrap() = Some(cx.new_next_frame());
    }

    fn tick_menu_pick_scroll_anim(&mut self, cx: &mut Cx) {
        let mut guard = menu_pick_scroll_anim().lock().unwrap();
        let Some(anim) = guard.as_mut() else {
            return;
        };
        let scroll = self.ui.view(cx, MENU_PICK_SCROLL);
        let dt = anim.step_start.elapsed().as_secs_f64();
        if dt >= anim.step_duration {
            if let Some(&x) = anim.step_x.get(anim.step_i) {
                scroll.set_scroll_pos(cx, dvec2(x, 0.0));
                *menu_pick_last_scroll_x().lock().unwrap() = Some(x);
                let idx = (x / *menu_pick_viewport_w().lock().unwrap()).round() as usize;
                {
                    let mut st = app_state().lock().unwrap();
                    let keys = menu_pick_tab_keys(&st);
                    let cat = keys.get(idx).cloned().flatten();
                    if st.menu_category != cat {
                        st.menu_category = cat;
                        st.menu_pick_rev = st.menu_pick_rev.wrapping_add(1);
                    }
                }
                anim.step_i += 1;
                anim.step_start = std::time::Instant::now();
                if anim.step_i >= anim.step_x.len() {
                    *guard = None;
                    drop(guard);
                    self.sync_chrome(cx);
                    self.ui.widget(cx, ids!(product_list)).redraw(cx);
                    return;
                }
            } else {
                *guard = None;
            }
        }
        *menu_pick_scroll_anim_frame().lock().unwrap() = Some(cx.new_next_frame());
    }

    fn open_menu_window(&mut self, cx: &mut Cx) {
        {
            let mut st = app_state().lock().unwrap();
            st.menu_pick_open = true;
            st.menu_filter.clear();
            st.menu_category = None;
            st.menu_pick_rev = st.menu_pick_rev.wrapping_add(1);
        }
        *menu_pick_scroll_anim().lock().unwrap() = None;
        *menu_pick_last_scroll_x().lock().unwrap() = None;
        *menu_pick_scroll_watch_frame().lock().unwrap() = Some(cx.new_next_frame());
        let search = self.ui.text_input(cx, ids!(menu_search_input));
        search.set_text(cx, "");
        self.ui.modal(cx, ids!(menu_modal)).open(cx);
        // Do not grab the search field. A touch screen on any OS uses the
        // first contact as a tap; focusing here steals it and the Done
        // button misses. Tap the field to type.
        let _ = search;
        self.snap_menu_pick_scroll_to_category(cx);
        self.sync_chrome(cx);
    }

    /// Thumbnail decodes finished on the image pool (`load_thumb_at`). Commit
    /// any result no Image widget took (a tile whose initials are showing has
    /// its Image hidden and sees no events), then redraw once so every list
    /// that asked picks its texture up from the cache.
    fn handle_thumb_decodes(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut landed = false;
        for action in actions.iter() {
            if let Some(AsyncImageLoad { image_path, result }) = action.downcast_ref() {
                if let Some(result) = result.borrow_mut().take() {
                    process_async_image_load(cx, image_path, result);
                }
                landed = true;
            }
        }
        if landed {
            self.ui.redraw(cx);
        }
    }

    /// A sheet covers the window (Add dishes or the UPI QR). While one is
    /// open, nothing behind it may start a gesture: nav tabs, the rail
    /// divider, Floor area tabs, the sidebar list, printer rows, edge swipes.
    fn window_sheet_open(&self, cx: &Cx) -> bool {
        app_state().lock().unwrap().menu_pick_open
            || self.ui.modal(cx, ids!(upi_qr_modal)).is_open()
            || self.ui.modal(cx, ids!(printers_modal)).is_open()
    }

    /// The open sheet's visible rect and its close targets. The overlay's
    /// own area can be empty before it draws; Add dishes then falls back to
    /// its padding against the window.
    fn open_sheet_geometry(&self, cx: &Cx) -> Option<(Rect, Vec<Rect>)> {
        if app_state().lock().unwrap().menu_pick_open {
            let panel = self.ui.view(cx, ids!(menu_panel)).area().rect(cx);
            let sheet = if panel.size.x > 80.0 && panel.size.y > 80.0 {
                panel
            } else {
                menu_sheet_fallback(self.window_inner_size(cx))
            };
            let btn = self.ui.button(cx, ids!(menu_pick_done)).area().rect(cx);
            let padded = Rect {
                pos: dvec2(btn.pos.x - 16.0, btn.pos.y - 16.0),
                size: dvec2(btn.size.x + 32.0, btn.size.y + 32.0),
            };
            let done = if btn.size.x > 8.0 && btn.size.y > 8.0 {
                vec![padded, menu_done_corner(sheet)]
            } else {
                vec![menu_done_corner(sheet)]
            };
            return Some((sheet, done));
        }
        for (modal, sheet) in [
            (ids!(upi_qr_modal), ids!(upi_qr_sheet)),
            (ids!(printers_modal), ids!(printers_sheet)),
        ] {
            if self.ui.modal(cx, modal).is_open() {
                let sheet = self.ui.view(cx, sheet).area().rect(cx);
                // Not drawn yet: treat every press as inside rather than guess.
                if sheet.size.x < 1.0 || sheet.size.y < 1.0 {
                    return None;
                }
                return Some((sheet, Vec::new()));
            }
        }
        None
    }

    fn close_open_sheet(&mut self, cx: &mut Cx) {
        if app_state().lock().unwrap().menu_pick_open {
            self.close_menu_window(cx);
        }
        self.ui.modal(cx, ids!(upi_qr_modal)).close(cx);
        if self.ui.modal(cx, ids!(printers_modal)).is_open() {
            self.close_printers_modal(cx);
        }
    }

    /// Done and the dimmed area around a window-covering sheet, for a mouse
    /// (MouseDown / MouseUp) and a finger (TouchState::Start / Stop).
    /// Button actions do not arrive while Add dishes' search holds focus,
    /// and Makepad's own outside test sees the whole window as inside.
    fn sheet_press(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let (abs, is_release) = match event {
            Event::MouseDown(e) if e.button.is_primary() => (e.abs, false),
            Event::MouseUp(e) if e.button.is_primary() => (e.abs, true),
            Event::TouchUpdate(e) => {
                let mut found = None;
                for t in &e.touches {
                    match t.state {
                        TouchState::Start => found = Some((t.abs, false)),
                        TouchState::Stop => found = Some((t.abs, true)),
                        _ => {}
                    }
                }
                match found {
                    Some(hit) => hit,
                    None => return false,
                }
            }
            _ => return false,
        };
        let Some((sheet, done)) = self.open_sheet_geometry(cx) else {
            *sheet_pressed_at().lock().unwrap() = None;
            return false;
        };
        let target = sheet_press_target(sheet, &done, abs);
        let pressed = if is_release {
            sheet_pressed_at().lock().unwrap().take()
        } else {
            *sheet_pressed_at().lock().unwrap() = Some(target);
            None
        };
        if sheet_press_closes(pressed, is_release, target) {
            *sheet_pressed_at().lock().unwrap() = None;
            self.close_open_sheet(cx);
            return true;
        }
        false
    }

    /// Close the menu window; the next opening starts from the whole menu.
    fn close_menu_window(&mut self, cx: &mut Cx) {
        *menu_pick_scroll_watch_frame().lock().unwrap() = None;
        *menu_pick_last_scroll_x().lock().unwrap() = None;
        *menu_pick_scroll_anim().lock().unwrap() = None;
        {
            let mut st = app_state().lock().unwrap();
            st.menu_pick_open = false;
            st.menu_filter.clear();
            st.menu_category = None;
            st.menu_pick_rev = st.menu_pick_rev.wrapping_add(1);
        }
        self.ui.text_input(cx, ids!(menu_search_input)).set_text(cx, "");
        self.ui.modal(cx, ids!(menu_modal)).close(cx);
        self.dismiss_soft_keyboard(cx);
        self.sync_chrome(cx);
    }

    /// After typing in Add dishes search: refresh the grid + empty-state label
    /// only — never full `sync_chrome` (that redraws the whole app every key
    /// and makes Android IME / scroll feel broken).
    fn refresh_menu_pick_search(&mut self, cx: &mut Cx) {
        let (show_empty, empty_msg) = {
            let st = app_state().lock().unwrap();
            let searching = !st.menu_filter.trim().is_empty();
            let products_empty = st.visible_products().is_empty();
            let frequent_empty = !searching
                && st.menu_category.as_deref() == Some(MENU_FREQUENT)
                && products_empty;
            let added_empty = !searching
                && st.menu_category.as_deref() == Some(MENU_ADDED)
                && products_empty;
            let no_match = searching && products_empty;
            let empty_msg = if no_match {
                st.t("no_dish_match")
                    .replace("{q}", st.menu_filter.trim())
            } else if frequent_empty {
                st.t("frequent_empty")
            } else if added_empty {
                st.t("added_items_empty")
            } else {
                String::new()
            };
            (no_match || frequent_empty || added_empty, empty_msg)
        };
        self.ui
            .widget(cx, ids!(menu_no_match))
            .set_visible(cx, show_empty);
        if show_empty {
            self.ui.widget(cx, ids!(menu_no_match)).set_text(cx, &empty_msg);
        }
        self.ui.widget(cx, ids!(product_list)).redraw(cx);
        self.snap_menu_pick_scroll_to_category(cx);
        self.repair_focused_carets(cx);
    }

    /// Settle change/tip line only — typing tendered/tip/cash must not rebuild
    /// the whole shell (IME + Settings SQL freeze on phones).
    fn paint_pay_change_line(&mut self, cx: &mut Cx) {
        let tendered_text = self.ui.text_input(cx, ids!(tendered_input)).text();
        let tip_text = self.ui.text_input(cx, ids!(tip_input)).text();
        let cash_text = self.ui.text_input(cx, ids!(mix_cash_input)).text();
        let change_line = {
            let st = app_state().lock().unwrap();
            let currency = st.locale.currency.clone();
            let parse = |t: &str| -> i64 {
                let t = t.trim();
                if t.is_empty() {
                    0
                } else {
                    locale::parse_major_input(t, &currency).unwrap_or(0)
                }
            };
            let charged = st
                .cart
                .to_sale_draft()
                .ok()
                .and_then(|d| st.store.as_ref().and_then(|s| s.preview_sale_total(&d).ok()))
                .unwrap_or(0);
            let tendered = parse(&tendered_text);
            let tip = parse(&tip_text);
            let cash_part = if cash_text.trim().is_empty() {
                charged
            } else {
                parse(&cash_text)
            };
            let mut parts = Vec::new();
            if tendered > 0 {
                let change = tendered - cash_part - tip;
                parts.push(if change >= 0 {
                    format!("{}: {}", st.t("return_to_customer"), st.money(Money(change)))
                } else {
                    format!("{} {}", st.t("short_by"), st.money(Money(-change)))
                });
            }
            if tip > 0 {
                parts.push(format!("{}: {}", st.t("tip_not_sale"), st.money(Money(tip))));
            }
            if parts.is_empty() {
                " ".to_string()
            } else {
                parts.join(" · ")
            }
        };
        self.ui
            .widget(cx, ids!(change_label))
            .set_text(cx, &plain_display_text(&change_line));
    }

    /// Draft dish thumb + image hint while typing the Menu name (no full chrome).
    fn paint_menu_draft_thumb(&mut self, cx: &mut Cx) {
        let image_hint = {
            let st = app_state().lock().unwrap();
            let name = self.ui.text_input(cx, ids!(menu_name_input)).text();
            menu_images::describe_image(st.draft_image_key.as_deref(), &name)
        };
        self.ui
            .widget(cx, ids!(image_status))
            .set_text(cx, &plain_display_text(&image_hint));
        let (draft_key, name) = {
            let st = app_state().lock().unwrap();
            (
                st.draft_image_key.clone(),
                self.ui.text_input(cx, ids!(menu_name_input)).text(),
            )
        };
        let dir = item_images_dir();
        let path = image_key_path(draft_key.as_deref(), &dir);
        let preview = self.ui.widget(cx, ids!(draft_preview));
        apply_thumb_avatar(cx, &preview, &name, &path);
    }

    /// Menu window grid (the window stays open for the next dish): a tap
    /// anywhere on a card adds one, the same as its +; − takes one back. A
    /// tap on − or + is that button's alone, never also the card's, and the
    /// release of a page swipe is no tap. True when a card took the batch.
    fn menu_pick_card_tap(&mut self, cx: &mut Cx, actions: &Actions) -> bool {
        if menu_pick_swipe_took_press() {
            return false;
        }
        let searching = !app_state().lock().unwrap().menu_filter.trim().is_empty();
        let page_count = if searching {
            1
        } else {
            let st = app_state().lock().unwrap();
            menu_pick_tab_keys(&st).len().min(MENU_PICK_PAGE_MAX)
        };
        let cols = *product_grid_cols().lock().unwrap();
        let slots: [&[LiveId]; 6] = [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
        enum CardTap {
            Add(usize),
            Minus(usize),
        }
        let mut tapped: Option<(usize, CardTap)> = None;
        'pages: for (pi, grid_path) in MENU_PICK_GRIDS.iter().enumerate().take(page_count) {
            let widget = self.ui.widget(cx, grid_path);
            let list = widget.portal_list(cx, ids!(list));
            for (row_id, item) in list.items_with_actions(actions) {
                for (col, path) in slots.iter().enumerate().take(cols) {
                    let index = row_id * cols + col;
                    let tile = item.widget(cx, path).view(cx, ids!(tile));
                    if tile.button(cx, ids!(minus)).clicked(actions) {
                        tapped = Some((pi, CardTap::Minus(index)));
                        break 'pages;
                    } else if tile.button(cx, ids!(plus)).clicked(actions)
                        || tile.finger_up(actions).is_some_and(finger_up_is_tap)
                    {
                        tapped = Some((pi, CardTap::Add(index)));
                        break 'pages;
                    }
                }
            }
        }
        match tapped {
            Some((pi, CardTap::Add(index))) => {
                self.align_menu_pick_cart_page(cx, pi);
                self.add_product_to_cart(cx, index);
                true
            }
            Some((pi, CardTap::Minus(index))) => {
                self.align_menu_pick_cart_page(cx, pi);
                self.remove_product_from_cart(cx, index);
                true
            }
            None => false,
        }
    }

    /// A tile in the menu window: one more of that dish on the order.
    fn add_product_to_cart(&mut self, cx: &mut Cx, index: usize) {
        self.dismiss_soft_keyboard(cx);
        let id = app_state().lock().unwrap().visible_products().get(index).map(|p| p.id.clone());
        if let Some(id) = id {
            self.add_product_by_id(cx, &id);
        }
    }

    /// A card's −: one fewer of that dish (only what the kitchen has not got).
    fn remove_product_from_cart(&mut self, cx: &mut Cx, index: usize) {
        self.dismiss_soft_keyboard(cx);
        let err: Option<String> = {
            let mut st = app_state().lock().unwrap();
            let product = st.visible_products().get(index).cloned();
            match product {
                None => None,
                Some(_) if st.session.as_ref().map(|s| s.can_access_sell()) != Some(true) => {
                    Some("Not allowed to order".into())
                }
                Some(product) => {
                    let step = st
                        .cart
                        .lines
                        .iter()
                        .rev()
                        .find(|l| l.product_id == product.id && !l.is_sent())
                        .map(|l| l.bump_step_milli())
                        .unwrap_or(1000);
                    if st.selected_table_id.is_some() {
                        match st.bump_table_pending(
                            &product.id,
                            -step,
                            &format!("One {} taken off", product.name),
                        ) {
                            Err(e) => Some(e),
                            Ok(Acted::Sent) | Ok(Acted::Here(_)) => {
                                // skip_reload: mirror books into the cart (Here
                                // used to rely on load_table_cart after reload_all).
                                let _ = st.cart.remove_one_of(&product.id);
                                let left = st.cart.lines.iter().any(|l| l.product_id == product.id);
                                st.status = if left {
                                    format!("One {} taken off", product.name)
                                } else {
                                    format!("{} taken off the order", product.name)
                                };
                                None
                            }
                        }
                    } else {
                        match st.cart.remove_one_of(&product.id) {
                            Err(e) => Some(e),
                            Ok(()) => {
                                let left = st.cart.lines.iter().any(|l| l.product_id == product.id);
                                st.status = if left {
                                    format!("One {} taken off", product.name)
                                } else {
                                    format!("{} taken off the order", product.name)
                                };
                                None
                            }
                        }
                    }
                }
            }
        };
        if let Some(e) = err {
            self.set_status(cx, e);
        }
        self.sync_chrome(cx);
    }

    fn add_product_by_id(&mut self, cx: &mut Cx, product_id: &str) {
        let err: Option<String> = {
            let mut st = app_state().lock().unwrap();
            if st.session.as_ref().map(|s| s.can_access_sell()) != Some(true) {
                Some("Not allowed to order".into())
            } else if let Some(product) = st.products.iter().find(|p| p.id == product_id).cloned() {
                let area = st.current_area();
                let step = if product.is_weight_unit() { 100 } else { 1000 };
                let result = if st.selected_table_id.is_some() {
                    match st.cart.check_can_add(&product, product.price_in_area(&area)) {
                        Err(e) => Some(e),
                        Ok(()) => match st.bump_table_pending(
                            &product.id,
                            step,
                            &format!("{} added", product.name),
                        ) {
                            Err(e) => Some(e),
                            Ok(Acted::Sent) | Ok(Acted::Here(_)) => {
                                // skip_reload: books already have the line —
                                // keep the desk cart in step (same as Sent).
                                let _ = st.cart.add_in_area_in_stock(&product, &area);
                                st.status = if product.price_in_area(&area).0 == 0 {
                                    format!(
                                        "{} added · it has no price yet — set it on Menu",
                                        product.name
                                    )
                                } else {
                                    format!("{} added", product.name)
                                };
                                None
                            }
                        },
                    }
                } else {
                    match st.cart.add_in_area_in_stock(&product, &area) {
                        Err(e) => Some(e),
                        Ok(()) => {
                            st.status = if product.price_in_area(&area).0 == 0 {
                                format!(
                                    "{} added · it has no price yet — set it on Menu",
                                    product.name
                                )
                            } else {
                                format!("{} added", product.name)
                            };
                            None
                        }
                    }
                };
                // Reuse last Kitchen choice so each new ticket need not reopen it.
                if result.is_none() {
                    st.apply_remembered_kot_to_unassigned();
                }
                result
            } else {
                Some("Missing item".into())
            }
        };
        if let Some(e) = err {
            self.set_status(cx, e);
        }
        self.sync_chrome(cx);
    }

    /// "Find the shop's server" answered: every reply is a tappable row.
    /// Several shops → clear the host so the person must tap the one they want.
    /// One shop → fill that host (they can still retap the row).
    fn show_found_servers(&mut self, cx: &mut Cx, found: Vec<net::FoundServer>) {
        let (text, show_label, fill_host, clear_host) = {
            let mut st = app_state().lock().unwrap();
            let (text, show_label, fill_host, clear_host) = if found.is_empty() {
                (st.t("no_server_found"), true, None, false)
            } else if found.len() == 1 {
                (st.t("servers_found_pick"), true, Some(found[0].host.clone()), false)
            } else {
                (st.t("servers_found_pick"), true, None, true)
            };
            st.found_servers = found;
            (text, show_label, fill_host, clear_host)
        };
        let field = self.ui.text_input(cx, ids!(client_host_input));
        let typing = self.text_field_has_focus(cx);
        if !typing {
            if clear_host {
                field.set_text(cx, "");
            } else if let Some(host) = fill_host
                && (field.text().trim().is_empty() || !cx.field_has_focus(field.area())) {
                    field.set_text(cx, &host);
                }
        }
        self.ui
            .widget(cx, ids!(client_found_label))
            .set_text(cx, &plain_display_text(&text));
        self.ui
            .widget(cx, ids!(client_found_label))
            .set_visible(cx, show_label);
        self.ui.widget(cx, ids!(client_found_list)).redraw(cx);
        if self.text_field_has_focus(cx) {
            self.paint_submit_busy_chrome(cx);
            self.ui.redraw(cx);
        } else {
            self.sync_chrome(cx);
        }
    }

    /// Select a table for the drawn-layout editor and fill X/Y/W/H fields.
    fn select_floor_layout_table(&mut self, cx: &mut Cx, table_id: &str) {
        let box_ = {
            let mut st = app_state().lock().unwrap();
            st.floor_layout_sel = Some(table_id.to_string());
            st.tables
                .iter()
                .find(|t| t.id == table_id)
                .map(|t| (t.layout_x, t.layout_y, t.layout_w, t.layout_h))
        };
        if let Some((x, y, w, h)) = box_ {
            let w = if w > 0.0 { w } else { FLOOR_LAYOUT_PACK_W };
            let h = if h > 0.0 { h } else { FLOOR_LAYOUT_PACK_H };
            self.ui
                .text_input(cx, ids!(layout_x_input))
                .set_text(cx, &format!("{x:.0}"));
            self.ui
                .text_input(cx, ids!(layout_y_input))
                .set_text(cx, &format!("{y:.0}"));
            self.ui
                .text_input(cx, ids!(layout_w_input))
                .set_text(cx, &format!("{w:.0}"));
            self.ui
                .text_input(cx, ids!(layout_h_input))
                .set_text(cx, &format!("{h:.0}"));
        }
        self.sync_chrome(cx);
    }

    fn parse_layout_fields(&mut self, cx: &mut Cx) -> Result<(f64, f64, f64, f64), String> {
        let parse = |raw: String| -> Result<f64, String> {
            let t = raw.trim().replace(',', ".");
            if t.is_empty() {
                return Ok(0.0);
            }
            t.parse::<f64>()
                .map_err(|_| "Enter numbers for X Y W H".into())
        };
        let x = parse(self.ui.text_input(cx, ids!(layout_x_input)).text())?;
        let y = parse(self.ui.text_input(cx, ids!(layout_y_input)).text())?;
        let w = parse(self.ui.text_input(cx, ids!(layout_w_input)).text())?;
        let h = parse(self.ui.text_input(cx, ids!(layout_h_input)).text())?;
        Ok((x, y, w.max(40.0), h.max(40.0)))
    }

    fn save_floor_layout_fields(&mut self, cx: &mut Cx) {
        let result = (|| -> Result<(), String> {
            let (x, y, w, h) = self.parse_layout_fields(cx)?;
            let mut st = app_state().lock().unwrap();
            let tid = st
                .floor_layout_sel
                .clone()
                .ok_or_else(|| st.t("floor_layout_pick"))?;
            let actor = st.actor()?;
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            store.set_table_layout(&tid, x, y, w, h, &actor)?;
            st.tables = store.list_tables()?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.set_status(cx, {
                    let st = app_state().lock().unwrap();
                    st.t("floor_layout_saved")
                });
                self.sync_chrome(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    fn nudge_floor_layout(&mut self, cx: &mut Cx, dx: f64, dy: f64) {
        let cur = match self.parse_layout_fields(cx) {
            Ok(v) => v,
            Err(e) => {
                self.set_status(cx, e);
                return;
            }
        };
        let (x, y, w, h) = (cur.0 + dx, (cur.1 + dy).max(0.0), cur.2, cur.3);
        self.ui
            .text_input(cx, ids!(layout_x_input))
            .set_text(cx, &format!("{x:.0}"));
        self.ui
            .text_input(cx, ids!(layout_y_input))
            .set_text(cx, &format!("{y:.0}"));
        let result = (|| -> Result<(), String> {
            let mut st = app_state().lock().unwrap();
            let tid = st
                .floor_layout_sel
                .clone()
                .ok_or_else(|| st.t("floor_layout_pick"))?;
            let actor = st.actor()?;
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            store.set_table_layout(&tid, x.max(0.0), y, w, h, &actor)?;
            st.tables = store.list_tables()?;
            Ok(())
        })();
        match result {
            Ok(()) => self.sync_chrome(cx),
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Open a table from the floor: what it already has is the ticket; new
    /// taps go on the next KOT. On a paid table this seats new guests.
    /// Pick-table mode: first Choose seats unsent punches; Change table only
    /// opens the picked ticket (no drag of the previous table's lines).
    fn open_table(&mut self, cx: &mut Cx, item_id: usize) {
        // `Some(was_picking)` → opened a table; `None` → no-op.
        let picked = (|| -> Result<Option<bool>, String> {
            let mut st = app_state().lock().unwrap();
            let Some(t) = st.tables.get(item_id).cloned() else {
                return Ok(None);
            };
            st.pull_from_server();
            st.line_action = None;
            st.move_panel_open = false;
            let picking = st.picking_table;
            let from = st.picking_from_table_id.clone();
            if picking {
                // First seat only: attach unsent punches. Change table never
                // moves lines (Move / merge does that on purpose).
                if pick_seats_desk_cart(from.as_deref()) {
                    st.seat_cart_onto_table(&t.id)?;
                }
                st.picking_table = false;
                st.picking_from_table_id = None;
                st.load_table_cart(&t.id)?;
                st.status = format!("{} — add items and send them to the kitchen, or Print bill / Take payment", t.name);
            } else {
                // Floor from nav: open that table's Server ticket as-is.
                st.picking_from_table_id = None;
                st.load_table_cart(&t.id)?;
                st.status = if st.cart.is_empty() {
                    format!("{} — tap items, then send them to the kitchen", t.name)
                } else {
                    format!("{} — add items and send them to the kitchen, or Print bill / Take payment", t.name)
                };
            }
            Ok(Some(picking))
        })();
        match picked {
            // Pick-table drill-down: pop Floor → Pos (do not push Pos again).
            Ok(Some(true)) => {
                if !self.navigate_back(cx) {
                    self.go_peer(cx, Screen::Pos);
                }
            }
            // Floor browse → Sell peer root.
            Ok(Some(false)) => self.go_peer(cx, Screen::Pos),
            Ok(None) => {}
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Guests are done: the table shows Bill printed / collect payment on
    /// every device (a tablet asks the Server).
    fn request_table_bill(&mut self, cx: &mut Cx, item_id: usize) {
        let result = (|| -> Result<String, String> {
            let mut st = app_state().lock().unwrap();
            let actor = st.actor()?;
            let table = st
                .tables
                .get(item_id)
                .cloned()
                .ok_or_else(|| "Table gone".to_string())?;
            let done = format!(
                "{} — payment pending. Collect at the counter; \
                 the table releases when the payment is recorded",
                table.name
            );
            if st.device_role == DeviceRole::Client {
                // Waiter's device: the Server owns table state. Kept through
                // a Wi‑Fi drop like a KOT.
                st.lan_job(
                    "/table_billing",
                    &net::RemoteTableBillingRequest {
                        table_id: Some(table.id.clone()),
                        table_name: Some(table.name.clone()),
                    },
                    format!("Bill request for {}", table.name),
                    done,
                    phone::Follow::Refresh,
                    true,
                )?;
                return Ok(format!("{} — asking the counter for the bill…", table.name));
            }
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            store.request_billing(&table.id, &actor)?;
            st.tables = store.list_tables().unwrap_or_default();
            Ok(done)
        })();
        match result {
            Ok(msg) => self.set_status(cx, msg),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Columns for the **selected area** tab: empty = fit the screen; a
    /// number ≥ 1 = that many (rows wider than the screen scroll sideways).
    /// Saved per area on this device only.
    fn apply_floor_columns(&mut self, cx: &mut Cx, text: &str) {
        let text = text.trim();
        let result = {
            let mut st = app_state().lock().unwrap();
            let area = st.floor_area_tab.clone();
            let cols = if text.is_empty() || text.eq_ignore_ascii_case(&st.t("floor_cols_fit")) {
                Some(0)
            } else {
                text.parse::<usize>().ok().filter(|n| *n >= 1)
            };
            match cols {
                Some(cols) => {
                    let saved = st
                        .store
                        .as_ref()
                        .map(|s| s.set_floor_columns_for_area(&area, cols));
                    if let Some(Err(e)) = saved {
                        Err(e)
                    } else {
                        st.floor_columns = cols;
                        Ok(())
                    }
                }
                None => Err(st.t("floor_cols_min")),
            }
        };
        self.sync_floor_columns_field(cx, true);
        match result {
            Ok(()) => {
                self.ui.widget(cx, ids!(floor_list)).redraw(cx);
                self.ui.view(cx, ids!(floor_scroll)).redraw(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Put this area's columns on the Floor dropdown face (`force` kept for
    /// call sites after apply / tab switch; there is no type-in focus path).
    fn sync_floor_columns_field(&mut self, cx: &mut Cx, _force: bool) {
        let (cols, face) = {
            let st = app_state().lock().unwrap();
            let cols = st.floor_columns;
            let face = if cols == 0 {
                st.t("floor_cols_ph")
            } else {
                cols.to_string()
            };
            (cols, face)
        };
        let btn = self.ui.button(cx, ids!(floor_cols_dd));
        if btn.text() != face {
            btn.set_text(cx, &face);
        }
        // Keep the collapsed legacy input in sync for SuggestField::input().
        let input = self.ui.text_input(cx, ids!(floor_cols_input));
        let want = if cols == 0 {
            String::new()
        } else {
            cols.to_string()
        };
        if input.text() != want {
            input.set_text(cx, &want);
        }
        self.paint_floor_zoom_chrome(cx);
        // The Columns list floats under the button (AnchoredPopup): repaint
        // it with the new value ticked, or gone when the state closed it.
        self.redraw_popups(cx);
    }

    /// Auto on/off face next to Columns; −/+ stay as SegBtn.
    fn paint_floor_zoom_chrome(&mut self, cx: &mut Cx) {
        let auto = app_state().lock().unwrap().floor_zoom_auto;
        self.paint_choice_pair(cx, ids!(floor_zoom_auto), ids!(floor_zoom_auto_on), auto);
        let label = app_t("floor_zoom_auto");
        self.ui.button(cx, ids!(floor_zoom_auto)).set_text(cx, &label);
        self.ui.button(cx, ids!(floor_zoom_auto_on)).set_text(cx, &label);
    }

    /// Zoom − / +: nudge scale, turn Auto off, redraw the board.
    fn nudge_floor_zoom(&mut self, cx: &mut Cx, delta: f64) {
        let result = {
            let mut st = app_state().lock().unwrap();
            let next = floor_zoom_clamp(st.floor_zoom + delta);
            let saved = st.store.as_ref().map(|s| {
                s.set_floor_zoom(next)?;
                s.set_floor_zoom_auto(false)
            });
            if let Some(Err(e)) = saved {
                Err(e)
            } else {
                st.floor_zoom = next;
                st.floor_zoom_auto = false;
                Ok(())
            }
        };
        match result {
            Ok(()) => {
                self.paint_floor_zoom_chrome(cx);
                self.ui.widget(cx, ids!(floor_list)).redraw(cx);
                self.ui.view(cx, ids!(floor_scroll)).redraw(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    fn set_floor_zoom_auto(&mut self, cx: &mut Cx, on: bool) {
        let result = (|| -> Result<(), String> {
            let mut st = app_state().lock().unwrap();
            // Turning Auto off keeps the size the board already shows.
            if !on && st.floor_zoom_auto {
                let cols = st.floor_columns.max(1);
                let (_l, vp_w) = *floor_hviewport().lock().unwrap();
                let shown = floor_effective_scale(true, st.floor_zoom, cols, vp_w.max(1.0));
                if let Some(store) = st.store.as_ref() {
                    store.set_floor_zoom(shown)?;
                    store.set_floor_zoom_auto(false)?;
                }
                st.floor_zoom = shown;
                st.floor_zoom_auto = false;
                return Ok(());
            }
            if let Some(store) = st.store.as_ref() {
                store.set_floor_zoom_auto(on)?;
            }
            st.floor_zoom_auto = on;
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.paint_floor_zoom_chrome(cx);
                self.ui.widget(cx, ids!(floor_list)).redraw(cx);
                self.ui.view(cx, ids!(floor_scroll)).redraw(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    /// Select a floor area tab: load that area's Columns, paint the active
    /// chip face, and redraw that tab's table body.
    fn select_floor_area_tab(&mut self, cx: &mut Cx, area: String) {
        {
            let mut st = app_state().lock().unwrap();
            st.floor_area_tab = area.clone();
            st.floor_columns = st
                .store
                .as_ref()
                .map(|s| s.floor_columns_for_area(&area))
                .unwrap_or(0);
        }
        self.sync_floor_columns_field(cx, true);
        // Same as category chips: paint idle/active faces from state now —
        // a strip redraw alone keeps the previous face lit.
        self.paint_floor_area_tabs(cx);
        self.ui.widget(cx, ids!(floor_list)).redraw(cx);
        self.ui.view(cx, ids!(floor_scroll)).redraw(cx);
    }

    /// Present floor areas in the owner's drag-to-swap order.
    fn floor_area_tab_names(&self) -> Vec<String> {
        let st = app_state().lock().unwrap();
        let present: Vec<String> = floor_area_groups(&floor_filtered_tables(&st))
            .into_iter()
            .map(|(a, _)| a)
            .collect();
        order_floor_areas(&present, &st.floor_area_order)
    }

    /// Paint area tabs from the current floor tables; clamp the selection.
    /// Selected tab = `ChipBtnActive` visible (DESIGN § Selection /
    /// `paint_choice_pair`); never leave every face idle. While dragging,
    /// the drop-target slot also wears the active face (same as nav).
    fn paint_floor_area_tabs(&mut self, cx: &mut Cx) {
        let drop_slot = floor_area_drag()
            .lock()
            .unwrap()
            .as_ref()
            .filter(|d| d.active)
            .and_then(|d| d.hover);
        let (areas, selected, other_label, cols_changed) = {
            let mut st = app_state().lock().unwrap();
            let present: Vec<String> = floor_area_groups(&floor_filtered_tables(&st))
                .into_iter()
                .map(|(a, _)| a)
                .collect();
            let names = order_floor_areas(&present, &st.floor_area_order);
            let mut cols_changed = false;
            if names.is_empty() {
                st.floor_area_tab.clear();
            } else if !names.iter().any(|a| a == &st.floor_area_tab) {
                st.floor_area_tab = names[0].clone();
                let cols = st
                    .store
                    .as_ref()
                    .map(|s| s.floor_columns_for_area(&st.floor_area_tab))
                    .unwrap_or(0);
                cols_changed = st.floor_columns != cols;
                st.floor_columns = cols;
            }
            let sel = st.floor_area_tab.clone();
            let other = st.t("tables");
            (names, sel, other, cols_changed)
        };
        if cols_changed {
            self.sync_floor_columns_field(cx, true);
        }
        let show = !areas.is_empty();
        self.ui
            .view(cx, ids!(floor_area_strip))
            .set_visible(cx, show);
        self.ui
            .view(cx, ids!(floor_cols_box))
            .set_visible(cx, show);
        if !show {
            for (idle, on) in FLOOR_AREA_CHIPS.iter() {
                self.ui.button(cx, idle).set_visible(cx, false);
                self.ui.button(cx, on).set_visible(cx, false);
            }
            return;
        }
        for (i, (idle, on)) in FLOOR_AREA_CHIPS.iter().enumerate() {
            match areas.get(i) {
                Some(area) => {
                    let label = if area.is_empty() {
                        other_label.as_str()
                    } else {
                        area.as_str()
                    };
                    let on_sel = area.as_str() == selected.as_str() || drop_slot == Some(i);
                    self.ui.button(cx, idle).set_text(cx, label);
                    self.ui.button(cx, on).set_text(cx, label);
                    self.paint_choice_pair(cx, idle, on, on_sel);
                }
                None => {
                    self.ui.button(cx, idle).set_visible(cx, false);
                    self.ui.button(cx, on).set_visible(cx, false);
                }
            }
        }
        self.ui.view(cx, ids!(floor_area_strip)).redraw(cx);
        self.sync_tab_chevrons(cx);
    }

    /// Index of the floor-focused table in `st.tables`, if any.
    fn floor_focus_index(&self) -> Option<usize> {
        let st = app_state().lock().unwrap();
        let id = st.floor_focus_table_id.as_ref()?;
        st.tables.iter().position(|t| &t.id == id)
    }

    /// Floor: print the guest bill for `tables[item_id]` (waiter + owner).
    /// Does not require the Order cart to be open on that table.
    fn print_floor_table_bill(&mut self, cx: &mut Cx, item_id: usize) {
        let pin = self.ui.text_input(cx, ids!(move_pin_input)).text();
        let result = (|| -> Result<String, String> {
            let mut st = app_state().lock().unwrap();
            let table = st
                .tables
                .get(item_id)
                .cloned()
                .ok_or_else(|| "Table gone".to_string())?;
            st.floor_focus_table_id = Some(table.id.clone());
            let already_printed = table.floor_state == domain::FloorState::BillPrinted;
            if !session_may_print_bill(st.session.as_ref(), already_printed) {
                return Err(if already_printed {
                    "Not allowed to print the bill again — ask the owner".into()
                } else {
                    "Not allowed to print bills — ask the owner".into()
                });
            }
            let done = "Bill printed — take payment when the guests pay";
            let acted = st.table_action(
                net::RunningAction::PrintBill {
                    table_id: table.id.clone(),
                },
                &pin,
                done,
                phone::Follow::BillText,
            )?;
            let Acted::Here(text) = acted else {
                return Ok("Printing the bill at the counter…".to_string());
            };
            let text = text.unwrap_or_default();
            let dir = st
                .store
                .as_ref()
                .and_then(|s| s.db_path().parent().map(|p| p.to_path_buf()));
            st.last_receipt = text.clone();
            let copies = st
                .store
                .as_ref()
                .and_then(|s| s.bill_slip_format().ok())
                .map(|f| f.copies.clamp(1, 3))
                .unwrap_or(1);
            match print_share::print_route_copies(
                print_share::PrintKind::Bill,
                print_share::RouteKey::Bill,
                &text,
                dir.as_deref(),
                copies,
            ) {
                Ok(share) if share.opened => Ok(done.to_string()),
                // The table is on Bill either way; say the paper truth, and
                // that printing again counts as a reprint.
                Ok(_) => Ok(format!("{} · {}", net::NO_BILL_PRINTER, BILL_ON_TABLE_NO_PAPER)),
                Err(e) => Ok(format!("Bill not printed ({e}) · {BILL_ON_TABLE_NO_PAPER}")),
            }
        })();
        match result {
            Ok(msg) => self.set_status(cx, msg),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Show the guest bill text on the Floor (no printer).
    fn view_floor_table_bill(&mut self, cx: &mut Cx, item_id: usize) {
        let result = (|| -> Result<String, String> {
            let st = app_state().lock().unwrap();
            let table = st
                .tables
                .get(item_id)
                .cloned()
                .ok_or_else(|| "Table gone".to_string())?;
            let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
            let order = store
                .running_order(&table.id)?
                .ok_or_else(|| format!("{} — no open bill yet", table.name))?;
            let cashier = st
                .session
                .as_ref()
                .map(|s| s.name.trim().to_string())
                .unwrap_or_default();
            store.format_running_bill_text(&order, &cashier)
        })();
        match result {
            Ok(text) => {
                app_state().lock().unwrap().last_receipt = text.clone();
                // ReportText lays out the same lines the printer gets
                // (name / qty×rate / totals) — not one WrapLabel paragraph.
                self.ui.widget(cx, ids!(floor_bill_text)).set_text(cx, &text);
                self.ui.view(cx, ids!(floor_bill_view)).set_visible(cx, true);
                self.set_status(cx, "Bill on screen — print it from the printer icon on the table card when ready");
            }
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Guests sat down — mark Free → Occupied without opening an order.
    fn seat_table(&mut self, cx: &mut Cx, item_id: usize) {
        let table = app_state()
            .lock()
            .unwrap()
            .tables
            .get(item_id)
            .map(|t| (t.id.clone(), t.name.clone()));
        let Some((table_id, name)) = table else {
            return;
        };
        let done = format!("{name} occupied — guests seated");
        let result = app_state().lock().unwrap().table_action(
            net::RunningAction::SeatTable { table_id },
            "",
            &done,
            phone::Follow::Refresh,
        );
        match result {
            Ok(Acted::Here(_)) => self.set_status(cx, done),
            Ok(Acted::Sent) => self.set_status(cx, format!("{name} — sending…")),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Free the table for the next guests (Paid tile, Seated empty, or Bill printed at ₹0).
    fn mark_table_ready(&mut self, cx: &mut Cx, item_id: usize) {
        let table = app_state()
            .lock()
            .unwrap()
            .tables
            .get(item_id)
            .map(|t| (t.id.clone(), t.name.clone()));
        let Some((table_id, name)) = table else {
            return;
        };
        let done = format!("{name} is free");
        let result = app_state().lock().unwrap().table_action(
            net::RunningAction::TableReady { table_id },
            "",
            &done,
            phone::Follow::Refresh,
        );
        match result {
            Ok(Acted::Here(_)) => self.set_status(cx, done),
            Ok(Acted::Sent) => self.set_status(cx, format!("{name} — sending…")),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Someone went to the table: the ✓ on its Floor tile clears the call,
    /// on every device.
    fn clear_table_waiter_call(&mut self, cx: &mut Cx, item_id: usize) {
        let table_id = app_state()
            .lock()
            .unwrap()
            .tables
            .get(item_id)
            .map(|t| t.id.clone());
        let Some(table_id) = table_id else {
            return;
        };
        let result = app_state().lock().unwrap().table_action(
            net::RunningAction::ClearWaiterCall { table_id },
            "",
            "Waiter call cleared",
            phone::Follow::Refresh,
        );
        match result {
            Ok(Acted::Here(_)) => self.set_status(cx, "Waiter call cleared"),
            Ok(Acted::Sent) => self.set_status(cx, "Clearing waiter call…"),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Undo accidental Print bill — table goes back to open (or frees if empty).
    /// Uses the same Reprint right + manager PIN as printing the bill again.
    fn undo_table_bill(&mut self, cx: &mut Cx, item_id: usize) {
        let pin = self.ui.text_input(cx, ids!(move_pin_input)).text();
        let table = app_state()
            .lock()
            .unwrap()
            .tables
            .get(item_id)
            .map(|t| (t.id.clone(), t.name.clone()));
        let Some((table_id, name)) = table else {
            return;
        };
        let result = (|| -> Result<String, String> {
            let mut st = app_state().lock().unwrap();
            if !session_may_reprint(st.session.as_ref()) {
                return Err("Not allowed to undo a printed bill — ask the owner".into());
            }
            let done = format!("{name} — bill undone, table open again");
            match st.table_action(
                net::RunningAction::UndoBill { table_id },
                &pin,
                &done,
                phone::Follow::Refresh,
            )? {
                Acted::Here(_) => Ok(done),
                Acted::Sent => Ok(format!("{name} — sending…")),
            }
        })();
        match result {
            Ok(msg) => self.set_status(cx, msg),
            Err(e) => self.set_status(cx, e),
        }
        self.sync_chrome(cx);
    }

    /// Open the ticket's action panel for one sent line.
    fn open_line_action(&mut self, cx: &mut Cx, index: usize, action: LineAction) {
        {
            let mut st = app_state().lock().unwrap();
            let Some(line) = st.cart.lines.get(index).filter(|l| l.is_sent()).cloned() else {
                return;
            };
            if line.kot_id == QUEUED_KOT {
                st.status = format!("{} is waiting to send — it can be changed once the kitchen has it", line.name);
                return;
            }
            // Counter-only KOT (no table): nothing in running_lines to cancel.
            if line.running_line_id.is_empty() || line.running_line_id == "counter" {
                st.status = st.t("cancel_needs_table");
                return;
            }
            st.line_action = Some((line.running_line_id.clone(), action));
            st.line_cooked = false;
            st.move_panel_open = false;
            st.status = line.name.clone();
        }
        for id in [
            ids!(line_reason_input),
            ids!(line_qty_input),
            ids!(line_target_input),
            ids!(line_pin_input),
        ] {
            self.ui.text_input(cx, id).set_text(cx, "");
        }
        self.sync_chrome(cx);
    }

    fn paint_business_day_chrome(&mut self, cx: &mut Cx) {
        let biz_day = {
            let st = app_state().lock().unwrap();
            st.store
                .as_ref()
                .and_then(|s| s.business_day_mode().ok())
                .unwrap_or(business_day::BusinessDayMode::UntilDayClose)
        };
        self.paint_choice_pair(
            cx,
            ids!(biz_day_until_close),
            ids!(biz_day_until_close_on),
            matches!(biz_day, business_day::BusinessDayMode::UntilDayClose),
        );
        self.paint_choice_pair(
            cx,
            ids!(biz_day_midnight),
            ids!(biz_day_midnight_on),
            matches!(biz_day, business_day::BusinessDayMode::CalendarMidnight),
        );
    }

    fn paint_history_retention_chrome(&mut self, cx: &mut Cx) {
        let (mode, hours) = {
            let st = app_state().lock().unwrap();
            let retention = st
                .store
                .as_ref()
                .and_then(|s| s.history_retention().ok())
                .unwrap_or(business_day::HistoryRetention::Off);
            (retention, retention.hours())
        };
        use business_day::HistoryRetention;
        self.paint_choice_pair(
            cx,
            ids!(history_off),
            ids!(history_off_on),
            matches!(mode, HistoryRetention::Off),
        );
        self.paint_choice_pair(
            cx,
            ids!(history_day_close),
            ids!(history_day_close_on),
            matches!(mode, HistoryRetention::OnDayClose),
        );
        self.paint_choice_pair(
            cx,
            ids!(history_after_hours),
            ids!(history_after_hours_on),
            matches!(mode, HistoryRetention::AfterHours(_)),
        );
        let hours_visible = matches!(mode, HistoryRetention::AfterHours(_));
        self.ui
            .widget(cx, ids!(history_hours_input))
            .set_visible(cx, hours_visible);
        self.ui
            .button(cx, ids!(history_hours_save))
            .set_visible(cx, hours_visible);
        if hours_visible {
            let cur = self.ui.text_input(cx, ids!(history_hours_input)).text();
            if cur.trim().is_empty() {
                self.ui
                    .text_input(cx, ids!(history_hours_input))
                    .set_text(cx, &hours.to_string());
            }
        }
        self.paint_cloud_wipe_policy_chrome(cx);
    }

    fn paint_cloud_wipe_policy_chrome(&mut self, cx: &mut Cx) {
        use store::CloudWipePolicy;
        let (policy, paused_backup) = {
            let st = app_state().lock().unwrap();
            let policy = st
                .store
                .as_ref()
                .and_then(|s| s.cloud_wipe_policy().ok())
                .unwrap_or(CloudWipePolicy::Pause);
            let paused = st
                .store
                .as_ref()
                .and_then(|s| {
                    let paused = s.cloud_sync_paused().ok()?;
                    let reason = s.cloud_sync_pause_reason().ok()?;
                    Some(paused && reason == "backup")
                })
                .unwrap_or(false);
            (policy, paused)
        };
        self.paint_choice_pair(
            cx,
            ids!(cloud_wipe_pause),
            ids!(cloud_wipe_pause_on),
            policy == CloudWipePolicy::Pause,
        );
        self.paint_choice_pair(
            cx,
            ids!(cloud_wipe_auto),
            ids!(cloud_wipe_auto_on),
            policy == CloudWipePolicy::AutoRestore,
        );
        self.paint_choice_pair(
            cx,
            ids!(cloud_wipe_delete),
            ids!(cloud_wipe_delete_on),
            policy == CloudWipePolicy::DeleteCloud,
        );
        let need_confirm = policy == CloudWipePolicy::DeleteCloud;
        self.ui
            .widget(cx, ids!(cloud_wipe_confirm))
            .set_visible(cx, need_confirm);
        self.ui
            .button(cx, ids!(cloud_restore_btn))
            .set_visible(cx, paused_backup);
        self.ui
            .button(cx, ids!(cloud_fresh_btn))
            .set_visible(cx, paused_backup);
    }

    fn set_cloud_wipe_policy_ui(&mut self, cx: &mut Cx, policy: &str) -> Result<(), String> {
        let result = (|| -> Result<(), String> {
            let mut st = app_state().lock().unwrap();
            if !st.session.as_ref().is_some_and(|s| s.is_owner()) {
                return Err("Only the Owner can set cloud wipe policy".into());
            }
            st.books_op(BooksOp::SetCloudWipePolicy {
                policy: policy.to_string(),
            })?;
            st.status = st.t("cloud_wipe_policy_saved");
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.paint_cloud_wipe_policy_chrome(cx);
                self.set_status(cx, app_t("cloud_wipe_policy_saved"));
            }
            Err(e) => self.set_status(cx, e),
        }
        Ok(())
    }

    fn finish_cloud_diary_destroy_after_wipe(&mut self, cx: &mut Cx, local_msg: String) {
        self.ui.text_input(cx, ids!(cloud_wipe_confirm)).set_text(cx, "");
        let books_id = {
            let st = app_state().lock().unwrap();
            st.store
                .as_ref()
                .and_then(|s| s.books_id().ok())
                .unwrap_or_default()
        };
        if books_id.is_empty() {
            self.set_status(cx, local_msg.replace("DESTROY_CLOUD_PENDING", "cloud id missing"));
            self.schedule_deferred_reload_all(cx);
            return;
        }
        self.destroy_cloud_diary_async(cx, books_id);
        self.schedule_deferred_reload_all(cx);
    }

    fn destroy_cloud_diary_async(&mut self, cx: &mut Cx, books_id: String) {
        let path = {
            let st = app_state().lock().unwrap();
            st.store.as_ref().map(|s| s.db_path().to_path_buf())
        };
        let Some(path) = path else {
            self.set_status(cx, "Local wipe done; cloud delete needs a signed-in session");
            return;
        };
        self.show_work_status(cx, "Deleting cloud backup…");
        std::thread::spawn(move || {
            let msg = (|| -> Result<String, String> {
                let session = cloud_auth::load_session(&path)
                    .ok_or_else(|| "Sign in to cloud to delete the backup".to_string())?;
                let session = cloud_auth::ensure_fresh_id_token(&session)?;
                cloud_api::sync_destroy_book(&session.id_token, &books_id)?;
                Ok("Trading history and cloud backup deleted".into())
            })();
            post_cloud_sync_note(msg);
        });
    }

    fn start_cloud_restore_from_backup(&mut self, cx: &mut Cx) {
        let path = {
            let st = app_state().lock().unwrap();
            st.store.as_ref().map(|s| s.db_path().to_path_buf())
        };
        let Some(path) = path else {
            self.set_status(cx, "Storage not ready");
            return;
        };
        self.show_work_status(cx, "Restoring from cloud…");
        std::thread::spawn(move || {
            let msg = (|| -> Result<String, String> {
                let session = cloud_auth::load_session(&path)
                    .ok_or_else(|| "Sign in to cloud to restore".to_string())?;
                let session = cloud_auth::ensure_fresh_id_token(&session)?;
                let store = Store::open_path(&path)?;
                let report =
                    cloud_sync::restore_from_cloud_after_pause(&store, &session.id_token)?;
                // The cloud's refusal, as this line said before.
                if let Some(why) = report.other_account {
                    return Err(why);
                }
                if let Some(reason) = report.blocked_reason {
                    return Ok(reason);
                }
                Ok(format!(
                    "Restored from cloud: received {} · applied {}",
                    report.pulled, report.applied
                ))
            })();
            post_cloud_sync_note(msg);
        });
    }

    fn paint_wipe_data_chrome(&mut self, cx: &mut Cx) {
        let (trading, schema, ui_prefs) = {
            let st = app_state().lock().unwrap();
            (st.wipe_sel_trading, st.wipe_sel_schema, st.wipe_sel_ui)
        };
        self.paint_choice_pair(cx, ids!(wipe_trading), ids!(wipe_trading_on), trading);
        self.paint_choice_pair(cx, ids!(wipe_schema), ids!(wipe_schema_on), schema);
        self.paint_choice_pair(cx, ids!(wipe_ui), ids!(wipe_ui_on), ui_prefs);
    }

    /// Owner-only local wipe — same categories as Windows uninstall / Delete
    /// books data, but only for the shop that is open: its Owner PIN is asked,
    /// so other shops on this install keep their books and backups.
    fn apply_owner_local_wipe(&mut self, cx: &mut Cx) -> Result<String, String> {
        let pin = self.ui.text_input(cx, ids!(wipe_owner_pin)).text();
        let (trading, schema, ui_prefs, msg_none, msg_owner, msg_pin) = {
            let st = app_state().lock().unwrap();
            if !st.session.as_ref().is_some_and(|a| a.is_owner()) {
                return Err(st.t("wipe_owner_only"));
            }
            (
                st.wipe_sel_trading,
                st.wipe_sel_schema,
                st.wipe_sel_ui,
                st.t("wipe_nothing_selected"),
                st.t("wipe_owner_only"),
                st.t("wipe_owner_pin_needed"),
            )
        };
        if !trading && !schema && !ui_prefs {
            return Err(msg_none);
        }
        let (base, books) = {
            let st = app_state().lock().unwrap();
            let store = st
                .store
                .as_ref()
                .ok_or_else(|| "Storage not ready".to_string())?;
            let pin = pin.trim();
            if pin.is_empty() {
                return Err(msg_pin);
            }
            if store.authenticate_owner_pin(pin)?.is_none() {
                return Err(msg_owner);
            }
            let base = st
                .data_base
                .clone()
                .or_else(|| store::data_dir().ok())
                .ok_or_else(|| "Storage not ready".to_string())?;
            (base, store.db_path().to_path_buf())
        };
        net::stop_server();
        if schema {
            // Close the books before their files are deleted — and point the
            // backup / cloud / SMS workers away first, as Remove does: a
            // worker with this file open stops Windows deleting it, and none
            // of them should keep trying a shop that is gone.
            retarget_background_workers_for_books(None);
            let mut st = app_state().lock().unwrap();
            st.store = None;
            // Its name, logo, cart and sign-in go with it.
            st.forget_open_shop();
            st.set_session(None);
            st.clear_team_edit_selection();
            st.onboarding_complete = false;
            st.owner_setup_complete = false;
            st.extra_tills_allowed = false;
            st.wipe_sel_trading = false;
            st.wipe_sel_schema = false;
            st.wipe_sel_ui = false;
        }
        let wiped =
            crate::uninstall_wipe::run_for_books(&base, &books, trading, schema, ui_prefs);
        if schema {
            // The shop is closed either way: back to Server / Client, where
            // any other shops on this install are still listed.
            self.ui.text_input(cx, ids!(wipe_owner_pin)).set_text(cx, "");
            let done = {
                let mut st = app_state().lock().unwrap();
                let _ = st.refresh_local_servers();
                st.picking_server = false;
                st.device_role = DeviceRole::Server;
                st.must_confirm_device_role = true;
                st.nav_back.clear();
                st.nav_forward.clear();
                st.screen = Screen::DeviceSetup;
                let done = st.t("wipe_schema_done");
                st.status = match &wiped {
                    Ok(()) => done.clone(),
                    Err(e) => e.clone(),
                };
                done
            };
            self.paint_wipe_data_chrome(cx);
            self.sync_chrome(cx);
            return wiped.map(|()| done);
        }
        if let Err(e) = wiped {
            // Nothing is half-wiped (one transaction); the shop carries on.
            self.sync_chrome(cx);
            self.schedule_deferred_reload_all(cx);
            return Err(e);
        }
        let mut destroy_books_id: Option<String> = None;
        if trading {
            let confirm = self.ui.text_input(cx, ids!(cloud_wipe_confirm)).text();
            let follow = {
                let st = app_state().lock().unwrap();
                st.store
                    .as_ref()
                    .ok_or_else(|| "Storage not ready".to_string())?
                    .apply_cloud_follow_up_after_trading_wipe(Some(&confirm))?
            };
            match follow {
                store::BackupWipeFollowUp::NeedsCloudDestroy { books_id } => {
                    destroy_books_id = Some(books_id);
                }
                store::BackupWipeFollowUp::WillAutoRestore => {
                    maybe_kick_cloud_catchup(true);
                }
                store::BackupWipeFollowUp::PausedAskRestore => {}
            }
        }
        self.ui.text_input(cx, ids!(wipe_owner_pin)).set_text(cx, "");
        if let Some(books_id) = destroy_books_id {
            self.destroy_cloud_diary_async(cx, books_id);
        }
        {
            let mut st = app_state().lock().unwrap();
            st.wipe_sel_trading = false;
            st.wipe_sel_schema = false;
            st.wipe_sel_ui = false;
        }
        self.paint_wipe_data_chrome(cx);
        self.sync_chrome(cx);
        self.schedule_deferred_reload_all(cx);
        Ok(app_t("wipe_done"))
    }

    /// DeviceSetup / Settings: open a folder picker for a full app-template pack.
    fn open_app_template_folder_pick(&mut self, cx: &mut Cx, for_settings: bool) {
        if for_settings {
            let ok = (|| -> Result<(), String> {
                let st = app_state().lock().unwrap();
                let actor = st.actor()?;
                if !actor.is_owner() {
                    return Err(st.t("wipe_owner_only"));
                }
                st.require_server_host(&st.t("app_template_from_device"))?;
                Ok(())
            })();
            if let Err(e) = ok {
                self.set_status(cx, e);
                return;
            }
        }
        {
            let mut st = app_state().lock().unwrap();
            st.folder_pick_for_app_template = true;
        }
        let title = app_t("app_template_from_device");
        cx.open_select_folder_dialog(FileDialog::new().set_title(title));
    }

    /// Folder pick result — onboarding applies immediately; Settings arms wipe confirm.
    fn on_app_template_folder_selected(&mut self, cx: &mut Cx, dir: &std::path::Path) {
        let pending = (|| -> Result<Option<(PathBuf, String)>, String> {
            let st = app_state().lock().unwrap();
            let tmpl = menu_templates::read_from_dir(dir)?;
            let name = template_client_name(&tmpl.title);
            let title = st.t("app_tmpl_named").replace("{name}", &name);
            if st.awaiting_app_template {
                let store = st
                    .store
                    .as_ref()
                    .ok_or_else(|| "Storage not ready".to_string())?;
                let db = store.db_path().to_path_buf();
                return Ok(Some((db, title)));
            }
            if st.actor()?.is_owner() {
                st.require_server_host(&st.t("app_template_from_device"))?;
            } else {
                return Err(st.t("wipe_owner_only"));
            }
            drop(st);
            let mut st = app_state().lock().unwrap();
            st.app_template_wipe_pending = Some(AppTemplateImportPending::PackDir {
                dir: dir.to_path_buf(),
                title,
            });
            Ok(None)
        })();
        match pending {
            Ok(Some((db, title))) => {
                menu_import_job(
                    db,
                    MenuImportKind::AppTemplate {
                        title,
                        pack_dir: dir.to_path_buf(),
                        apply_shop_defaults: true,
                        wipe_trading_first: false,
                    },
                );
                self.paint_import_progress_chrome(cx);
                self.paint_app_template_chrome(cx, true);
            }
            Ok(None) => {
                self.paint_settings_app_templates(cx);
                self.sync_chrome(cx);
            }
            Err(e) => self.set_status(cx, e),
        }
    }

    fn filter_public_app_templates(entries: &[(String, String, String)]) -> Vec<(String, String, String)> {
        entries
            .iter()
            .filter(|(id, _, _)| id != catalogue_remote::PUBLIC_ITEMS_TEMPLATE_ID)
            .take(5)
            .cloned()
            .collect()
    }

    /// Settings → Brand: public shop-template chips, wipe confirm, busy line.
    pub(crate) fn paint_settings_app_templates(&mut self, cx: &mut Cx) -> String {
        let import_busy = matches!(
            menu_import_running().lock().unwrap().as_ref(),
            Some(MenuImportKind::AppTemplate { .. })
        ) && app_state().lock().unwrap().app_template_settings_import;
        let fetch_busy = catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst)
            && app_state().lock().unwrap().app_template_settings_import;
        let busy = import_busy || fetch_busy;
        let cancelling = busy && books_job_cancel_requested();
        let (
            heading,
            help,
            note,
            status,
            sel_id,
            entries,
            wipe_armed,
            progress,
            cancel,
            cont,
            abort,
            warn,
            import_l,
            from_dev,
        ) = {
            let st = app_state().lock().unwrap();
            let entries = Self::filter_public_app_templates(&st.catalogue_public);
            let progress = if busy {
                if cancelling {
                    st.t("cancelling")
                } else if fetch_busy {
                    catalogue_download_progress_text(&st.t("app_template_download_progress"))
                        .unwrap_or_else(|| st.t("app_template_downloading"))
                } else {
                    let (done, total) = *menu_import_progress().lock().unwrap();
                    if total > 0 {
                        st.t("template_import_progress")
                            .replace("{d}", &done.to_string())
                            .replace("{t}", &total.to_string())
                    } else {
                        st.t("app_template_importing").replace("{title}", "…")
                    }
                }
            } else {
                String::new()
            };
            let status = if !st.catalogue_public_error.is_empty() && entries.is_empty() {
                st.catalogue_public_error.clone()
            } else if entries.is_empty() && !busy {
                st.t("app_template_public_hint")
            } else {
                String::new()
            };
            (
                st.t("app_template_heading"),
                st.t("settings_app_tmpl_note"),
                st.t("settings_app_tmpl_note"),
                status,
                st.settings_app_template_selected_id.clone(),
                entries,
                st.app_template_wipe_pending.is_some(),
                progress,
                st.t("cancel"),
                st.t("app_template_wipe_continue"),
                st.t("app_template_wipe_cancel"),
                st.t("app_template_wipe_warn"),
                st.t("app_template_import_selected"),
                st.t("app_template_from_device"),
            )
        };
        self.ui
            .widget(cx, ids!(settings_app_tmpl_heading))
            .set_text(cx, &plain_display_text(&heading));
        self.ui
            .widget(cx, ids!(settings_app_tmpl_help))
            .as_info_help()
            .set_tip(&plain_display_text(&note));
        self.ui
            .widget(cx, ids!(settings_app_tmpl_note))
            .set_text(cx, &plain_display_text(&help));
        self.ui
            .widget(cx, ids!(settings_app_tmpl_status))
            .set_text(cx, &plain_display_text(&status));
        let chips = [
            (ids!(settings_public_tmpl_0), ids!(settings_public_tmpl_0_on)),
            (ids!(settings_public_tmpl_1), ids!(settings_public_tmpl_1_on)),
            (ids!(settings_public_tmpl_2), ids!(settings_public_tmpl_2_on)),
            (ids!(settings_public_tmpl_3), ids!(settings_public_tmpl_3_on)),
            (ids!(settings_public_tmpl_4), ids!(settings_public_tmpl_4_on)),
        ];
        for (i, (idle, active)) in chips.iter().enumerate() {
            if let Some((id, title, _)) = entries.get(i) {
                let on = sel_id.as_ref() == Some(id);
                let label = app_t("app_tmpl_named").replace("{name}", &template_client_name(title));
                self.ui.button(cx, *idle).set_text(cx, &label);
                self.ui.button(cx, *active).set_text(cx, &label);
                let show = !busy && !wipe_armed;
                self.ui.button(cx, *idle).set_visible(cx, show && !on);
                self.ui.button(cx, *active).set_visible(cx, show && on);
            } else {
                self.ui.button(cx, *idle).set_visible(cx, false);
                self.ui.button(cx, *active).set_visible(cx, false);
            }
        }
        let idle = !busy && !wipe_armed;
        self.ui
            .button(cx, ids!(settings_public_tmpl_import))
            .set_text(cx, &plain_display_text(&import_l));
        self.ui
            .button(cx, ids!(settings_public_tmpl_import))
            .set_visible(cx, idle && sel_id.is_some());
        self.ui
            .button(cx, ids!(settings_app_template_from_device))
            .set_text(cx, &plain_display_text(&from_dev));
        self.ui
            .button(cx, ids!(settings_app_template_from_device))
            .set_visible(cx, idle);
        self.ui
            .widget(cx, ids!(settings_app_tmpl_wipe_warn))
            .set_visible(cx, wipe_armed && !busy);
        if wipe_armed {
            self.ui
                .widget(cx, ids!(settings_app_tmpl_wipe_warn))
                .set_text(cx, &plain_display_text(&warn));
        }
        self.ui
            .button(cx, ids!(settings_app_tmpl_wipe_continue))
            .set_text(cx, &plain_display_text(&cont));
        self.ui
            .button(cx, ids!(settings_app_tmpl_wipe_cancel))
            .set_text(cx, &plain_display_text(&abort));
        self.ui
            .button(cx, ids!(settings_app_tmpl_wipe_continue))
            .set_visible(cx, wipe_armed && !busy);
        self.ui
            .button(cx, ids!(settings_app_tmpl_wipe_cancel))
            .set_visible(cx, wipe_armed && !busy);
        self.ui
            .view(cx, ids!(settings_app_tmpl_busy))
            .set_visible(cx, busy);
        if busy {
            self.ui
                .widget(cx, ids!(settings_app_tmpl_progress))
                .set_text(cx, &plain_display_text(&progress));
            self.ui
                .button(cx, ids!(settings_app_tmpl_cancel))
                .set_text(cx, &plain_display_text(&cancel));
        }
        progress
    }

    fn arm_settings_app_template_public(&mut self, _cx: &mut Cx) -> Result<(), String> {
        let mut st = app_state().lock().unwrap();
        let actor = st.actor()?;
        if !actor.is_owner() {
            return Err(st.t("wipe_owner_only"));
        }
        st.require_server_host(&st.t("app_template_import_selected"))?;
        let id = st
            .settings_app_template_selected_id
            .clone()
            .ok_or_else(|| "Pick a template".to_string())?;
        st.app_template_wipe_pending = Some(AppTemplateImportPending::Public { id });
        Ok(())
    }

    fn run_settings_app_template_continue(&mut self, cx: &mut Cx) {
        let pending = app_state().lock().unwrap().app_template_wipe_pending.clone();
        let Some(pending) = pending else {
            return;
        };
        {
            let mut st = app_state().lock().unwrap();
            st.app_template_wipe_pending = None;
            st.app_template_settings_import = true;
        }
        match pending {
            AppTemplateImportPending::Public { id } => match store::data_dir() {
                Ok(base) => {
                    catalogue_fetch_job(CatalogueFetchKind::DownloadPublic { id }, base);
                    self.paint_import_progress_chrome(cx);
                    self.paint_settings_app_templates(cx);
                }
                Err(e) => {
                    app_state().lock().unwrap().app_template_settings_import = false;
                    self.set_status(cx, e.to_string());
                    self.paint_settings_app_templates(cx);
                }
            },
            AppTemplateImportPending::PackDir { dir, title } => {
                let db = {
                    let st = app_state().lock().unwrap();
                    st.store
                        .as_ref()
                        .map(|s| s.db_path().to_path_buf())
                };
                let Some(db) = db else {
                    app_state().lock().unwrap().app_template_settings_import = false;
                    self.set_status(cx, "Storage not ready");
                    self.paint_settings_app_templates(cx);
                    return;
                };
                menu_import_job(
                    db,
                    MenuImportKind::AppTemplate {
                        title,
                        pack_dir: dir,
                        apply_shop_defaults: true,
                        wipe_trading_first: true,
                    },
                );
                self.paint_import_progress_chrome(cx);
                self.paint_settings_app_templates(cx);
            }
        }
    }
}

/// Where the current press on an open sheet began, cleared on release.
fn sheet_pressed_at() -> &'static Mutex<Option<SheetPress>> {
    static CELL: Mutex<Option<SheetPress>> = Mutex::new(None);
    &CELL
}
