/// Every control placed inside `header`. The rest of the header is a window
/// drag on desktop (`WindowDragQuery` → `Caption`): the OS takes a press there
/// for a window move before the button sees it. The collapsed sidebar's `>`
/// (`rail_expand_btn`) never opened on Windows / Linux until it was listed
/// (2026-11-10). Add every new header button here —
/// `nav_order_tests::header_buttons_are_not_window_drag` checks this list
/// against the DSL.
const HEADER_CONTROLS: &[&str] = &["rail_expand_btn", "header_back", "amounts_eye"];

/// Every control in `nav_rail` that is not a nav row (rows are never a drag).
/// The sidebar's empty top corner and the space under its last row move the
/// window like the empty header (owner, 2026-11-14: with the window's top
/// bar above the screen there was nothing left to drag). The gaps between
/// rows stay the sidebar's own, so a finger can still scroll a long one.
/// `nav_order_tests::rail_controls_are_not_window_drag` checks this list.
const RAIL_CONTROLS: &[&str] = &["rail_collapse_btn"];
/// The sidebar's right edge stays its scroll bar's.
const RAIL_SCROLLBAR_PX: f64 = 12.0;

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        crate::makepad_widgets::script_mod(vm);
        self::script_mod(vm)
    }

    /// One bad event must not end the app. A panic in the shell used to unwind
    /// out of the event loop: Android aborted (Play review "keeps crashing")
    /// and the desktop window closed. The panic hook has already written it
    /// to diagnostics (with a backtrace); the frame is dropped and the next
    /// tap works.
    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        let started = Instant::now();
        let tree_before = cx.widget_tree().stats();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.handle_event_unguarded(cx, event)
        }));
        if outcome.is_err() {
            // A half-drawn frame or half-applied action: paint everything
            // again from AppState.
            cx.redraw_all();
        }
        // A job that ended without its own result line must not leave its
        // progress text behind ("Preparing desk…" on Lock, DEV.md 7b).
        if matches!(event, Event::Signal | Event::Actions(_) | Event::Timer(_)) {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.clear_stale_work_status(cx)
            }));
        }
        let tree_after = cx.widget_tree().stats();
        note_ui_stall(
            event,
            started.elapsed(),
            (
                tree_after.lookups.saturating_sub(tree_before.lookups),
                tree_after.cache_misses.saturating_sub(tree_before.cache_misses),
                tree_after.walk_nodes.saturating_sub(tree_before.walk_nodes),
                tree_after.invalidations.saturating_sub(tree_before.invalidations),
                tree_after.stores_skipped.saturating_sub(tree_before.stores_skipped),
            ),
        );
    }
}

impl App {
    /// While Opening client/server or Pairing: Cancel, scroll, and Back/Forward
    /// stay live on every OS (bug 7b). Skip the full Signal/match_event SQL path
    /// so the UI does not freeze until the worker finishes.
    /// Returns true when the event was fully handled here.
    fn drive_books_busy_shell(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let role_busy = role_open_busy().load(std::sync::atomic::Ordering::SeqCst);
        let pair_busy = client_pair_busy().load(std::sync::atomic::Ordering::SeqCst);
        if !role_busy && !pair_busy {
            // Mid-finish can hold app_state — still deliver pointer events.
            if app_state().try_lock().is_err() {
                self.ui.handle_event(cx, event, &mut Scope::empty());
                return true;
            }
            return false;
        }

        if matches!(event, Event::Signal) {
            if thumbs::take_ready() | lan_images::take_ready() {
                self.ui.redraw(cx);
            }
            let found = discovery_result().lock().unwrap().take();
            if let Some(found) = found {
                self.show_found_servers(cx, found);
            }
            self.take_lan_answers(cx);
            self.take_cloud_restore_answer(cx);
            if let Some(result) = role_open_once().lock().unwrap().take() {
                note_role_open_ui_took();
                match result {
                    Ok(RoleOpenReady::Client(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_client_mode_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerNew(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_new_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerExisting {
                        store,
                        switching_in,
                    }) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_existing_opened(cx, store, switching_in);
                        }
                    }
                    Ok(RoleOpenReady::ServerRestored(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_restored_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerFromCloud { store, status, note }) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_from_cloud_opened(cx, store, status, note);
                        }
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.paint_role_open_busy_chrome(cx);
                    }
                    Err(e) => {
                        self.set_status(cx, e);
                        self.paint_role_open_busy_chrome(cx);
                        *deferred_role_open_sync_frame().lock().unwrap() =
                            Some(cx.new_next_frame());
                    }
                }
            } else if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_role_open_busy_chrome(cx);
            }
            if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_pair_busy_chrome(cx);
            }
            return true;
        }

        if let Event::Actions(actions) = event {
            if role_busy
                && (self.ui.button(cx, ids!(device_role_cancel)).clicked(actions)
                    || self.ui.button(cx, ids!(header_back)).clicked(actions))
                {
                    request_role_open_cancel();
                    self.set_status(cx, app_t("cancelled"));
                    self.paint_role_open_busy_chrome(cx);
                }
            if pair_busy
                && (self.ui.button(cx, ids!(client_pair_cancel)).clicked(actions)
                    || self.ui.button(cx, ids!(header_back)).clicked(actions))
                {
                    self.abandon_client_pair(cx);
                }
            self.ui.handle_event(cx, event, &mut Scope::empty());
            if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_role_open_busy_chrome(cx);
            }
            if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_pair_busy_chrome(cx);
            }
            return true;
        }

        if matches!(
            event,
            Event::Draw(_) | Event::KeyDown(_) | Event::KeyUp(_) | Event::BackPressed { .. }
        ) {
            self.match_event(cx, event);
            if let Event::Draw(_) = event {
                note_nav_draw();
            }
            if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_role_open_busy_chrome(cx);
            }
            if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_pair_busy_chrome(cx);
            }
            return true;
        }

        if let Event::NextFrame(e) = event {
            self.finish_nav_veil(cx, e);
            let role_sync_ours = deferred_role_open_sync_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if role_sync_ours {
                *deferred_role_open_sync_frame().lock().unwrap() = None;
                if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                    self.paint_role_open_busy_chrome(cx);
                } else {
                    self.sync_chrome(cx);
                }
            }
            return true;
        }

        if self.pointer_navigates(cx, event, self.window_sheet_open(cx)) {
            if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_role_open_busy_chrome(cx);
            }
            if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_pair_busy_chrome(cx);
            }
            return true;
        }

        self.ui.handle_event(cx, event, &mut Scope::empty());
        self.disarm_edge_swipe_if_claimed(cx, event);
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            self.paint_role_open_busy_chrome(cx);
        }
        if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
            self.paint_pair_busy_chrome(cx);
        }
        true
    }

    fn handle_event_unguarded(&mut self, cx: &mut Cx, event: &Event) {
        if self.drive_books_busy_shell(cx, event) {
            return;
        }
        self.sync_tab_chevrons(cx);
        {
            // Page-window lists (Added items, Menu, …) need the *scrolling*
            // page rect — not body_stack — or the window is wrong and scroll
            // inside the cart feels broken.
            let screen = app_state().lock().unwrap().screen;
            let path = Self::screen_scroll_view(screen);
            let r = self.ui.view(cx, path).area().rect(cx);
            let page = if r.size.y > 1.0 {
                (r.pos.y, r.size.y)
            } else {
                let r = self.ui.view(cx, ids!(body_stack)).area().rect(cx);
                (r.pos.y, r.size.y)
            };
            // These caches are read while drawing, but come from the last draw:
            // after a resize (window, rail, rotation) the screen drew once with
            // the old size and nothing drew it again — a one-column Floor stayed
            // wider than a phone with its icons cut off. Redraw on a change.
            let page_moved = {
                let mut pv = page_viewport().lock().unwrap();
                let moved = (pv.1 - page.1).abs() > 0.5;
                *pv = page;
                moved
            };
            if page_moved {
                self.ui.view(cx, path).redraw(cx);
            }
            // The Floor tables scroll sideways in `floor_scroll`: its box is
            // the viewport the grid draws its visible columns for.
            if screen == Screen::Floor {
                let r = self.ui.view(cx, ids!(floor_scroll)).area().rect(cx);
                if r.size.x > 1.0 {
                    let moved = {
                        let mut vp = floor_hviewport().lock().unwrap();
                        let moved = (vp.1 - r.size.x).abs() > 0.5;
                        *vp = (r.pos.x, r.size.x);
                        moved
                    };
                    if moved {
                        self.ui.widget(cx, ids!(floor_list)).redraw(cx);
                    }
                }
            }
        }
        if matches!(event, Event::Startup) {
            // Before CreateWindow: override the DSL default with the last session.
            self.restore_window_geom(cx);
            #[cfg(target_os = "android")]
            {
                // Let the first frames paint (clear shell) before SQLite + reload_all.
                *android_deferred_store_frame().lock().unwrap() = Some(cx.new_next_frame());
            }
            #[cfg(not(target_os = "android"))]
            {
                self.bootstrap_store_and_server(cx);
            }
            // Photo thumbs are made on worker threads; wake the UI when one lands.
            thumbs::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            lan_images::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            // Windows answers "start with this computer" on a worker (reg.exe).
            startup::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            phone::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            sms_gateway::set_notify(|| {
                makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal()
            });
            print_share::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            wa_connect::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            // What a printer's driver is set to is read on a worker (CUPS /
            // the Windows print API).
            os_paper::set_notify(makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal);
            // Printer Find is Settings → Find printers only (never at startup).
            net::set_books_changed_hook(|| {
                BOOKS_CHANGED.store(true, std::sync::atomic::Ordering::SeqCst);
                FACET_DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
                makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
            });
        }
        if matches!(event, Event::Signal) && os_paper::take_ready() {
            // A driver answered: what it reports replaces the printer's
            // reported paper, and a printer with no virtual paper gets its
            // driver's (never changing one already set); then every face
            // that shows a printer's paper and both previews are drawn
            // again (docs/PRINTER.md § Paper and preview).
            let open = {
                let mut st = app_state().lock().unwrap();
                if st.device_role != DeviceRole::Client
                    && st.printer_draft.take_driver_answers(&os_paper::answers(), false) > 0
                {
                    if let Err(e) = st.save_printer_draft() {
                        log!("printer papers not saved: {e}");
                    } else {
                        print_share::configure(st.printer_draft.clone());
                    }
                }
                st.suggest_open
            };
            if let Some(field @ (SuggestField::BillPreviewPaper | SuggestField::KotPreviewPaper)) = open {
                app_state().lock().unwrap().open_suggest(field, "");
                self.ui.widget(cx, field.list()).redraw(cx);
            }
            self.sync_preview_paper_ui(cx);
            if self.ui.view(cx, ids!(settings_panel_printers)).visible() {
                self.paint_printer_rows(cx);
            }
            if app_state().lock().unwrap().screen == Screen::Settings {
                self.sync_bill_format_ui(cx);
                self.sync_kot_format_ui(cx);
            }
        }
        if matches!(event, Event::Signal) && (thumbs::take_ready() || lan_images::take_ready()) {
            // Targeted redraw only. Full-tree `ui.redraw` while a FingerDown is
            // in flight drops the first ProductList / MenuList / dish-picker
            // tap after photos start landing (open menu → tap → nothing).
            for path in MENU_PICK_GRIDS {
                self.ui.widget(cx, path).redraw(cx);
            }
            for path in [
                ids!(product_list),
                ids!(product_list_menu),
                ids!(removed_list),
                ids!(dish_pick_list),
                ids!(category_pick_list),
                ids!(cart_list),
                ids!(amend_cart_list),
                ids!(category_list),
                ids!(draft_preview),
            ] {
                self.ui.widget(cx, path).redraw(cx);
            }
        }
        if matches!(event, Event::Signal) {
            if sms_gateway::pair_answer_ready() {
                // An answer for a shop that is no longer the open one is
                // dropped unseen; the "pairing…" line goes either way.
                let open_books = app_state()
                    .lock()
                    .unwrap()
                    .store
                    .as_ref()
                    .map(|s| s.db_path().to_path_buf());
                let result = sms_gateway::take_pair_result(open_books.as_deref());
                self.clear_stale_work_status(cx);
                match result {
                    Some(Ok(_)) => {
                        // A wrong code a moment ago is answered: its error would
                        // otherwise outrank this line and stay up.
                        self.clear_snack(cx);
                        self.ui.text_input(cx, ids!(sms_code_input)).set_text(cx, "");
                        self.set_status(cx, app_t("sms_local_paired_ok"));
                        if app_state().lock().unwrap().settings_panel == Some("sms") {
                            self.paint_sms_panel(cx);
                        }
                    }
                    // A text key from the pairing worker (any other error as it is).
                    Some(Err(e)) => {
                        let msg = app_t(&e);
                        self.show_refusal(cx, msg);
                    }
                    None => {}
                }
            }
            if wa_connect::answer_ready() {
                self.take_whatsapp_answer(cx);
            }
            let phone = sms_gateway::take_phone_news();
            if phone != sms_gateway::PhoneNews::default() {
                // Only what is still true for the open shop is said: a pass
                // that ended just after a switch speaks for the old one.
                let (open_panel, told) = {
                    let st = app_state().lock().unwrap();
                    let now = st.store.as_ref().and_then(|s| sms_gateway::view(s.db_path()).trouble);
                    let told = phone.tell.filter(|t| Some(*t) == now).map(|t| (t, sms_phone_trouble_line(&st, t)));
                    (st.settings_panel == Some("sms"), told)
                };
                if phone.repaint && open_panel {
                    self.paint_sms_panel(cx);
                }
                match told {
                    Some((sms_gateway::PhoneTrouble::Refused, line)) => self.show_refusal(cx, line),
                    Some((_, line)) => self.set_status(cx, line),
                    None => {}
                }
            }
            if let Some(result) = backup_once().lock().unwrap().take() {
                match result {
                    Ok(path) => {
                        self.ui.widget(cx, ids!(backup_path_label)).set_text(
                            cx,
                            &plain_display_text(&format!("Backup: {}", path.display())),
                        );
                        self.set_status(cx, "Backup created");
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            if menu_import_busy().load(std::sync::atomic::Ordering::SeqCst)
                || catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst)
                || restore_busy().load(std::sync::atomic::Ordering::SeqCst)
                || csv_import_busy().load(std::sync::atomic::Ordering::SeqCst)
                || shelf_mat_busy().load(std::sync::atomic::Ordering::SeqCst)
                || backup_copy_busy().load(std::sync::atomic::Ordering::SeqCst)
                || backup_busy().load(std::sync::atomic::Ordering::SeqCst)
                || aggregator_import_busy().load(std::sync::atomic::Ordering::SeqCst)
                || diag_export_busy().load(std::sync::atomic::Ordering::SeqCst)
            {
                self.paint_import_progress_chrome(cx);
                if catalogue_fetch_busy().load(std::sync::atomic::Ordering::SeqCst)
                    || matches!(
                        menu_import_running().lock().unwrap().as_ref(),
                        Some(
                            MenuImportKind::AppTemplate { .. }
                                | MenuImportKind::ShelfFromDir { .. }
                        )
                    )
                {
                    let (awaiting, settings_import) = {
                        let st = app_state().lock().unwrap();
                        (st.awaiting_app_template, st.app_template_settings_import)
                    };
                    if awaiting {
                        self.paint_app_template_chrome(cx, true);
                    } else if settings_import {
                        self.paint_settings_app_templates(cx);
                    }
                }
            } else if print_share::is_finding_printers()
                || printer_add_busy().load(std::sync::atomic::Ordering::SeqCst)
                || client_find_busy().load(std::sync::atomic::Ordering::SeqCst)
            {
                self.paint_submit_busy_chrome(cx);
            }
            if let Some(result) = printer_add_once().lock().unwrap().take() {
                if let Some(draft) = printer_add_result_draft().lock().unwrap().take() {
                    let mut st = app_state().lock().unwrap();
                    st.printer_draft = draft;
                    st.printer_selected_id = None;
                }
                *printer_add_status().lock().unwrap() = None;
                printer_add_busy().store(false, std::sync::atomic::Ordering::SeqCst);
                match result {
                    Ok(()) => {
                        self.set_status(cx, app_t("printers_saved"));
                        self.paint_submit_busy_chrome(cx);
                        self.sync_chrome(cx);
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.paint_submit_busy_chrome(cx);
                        self.sync_chrome(cx);
                    }
                    Err(e) => {
                        self.set_status(cx, e);
                        self.paint_submit_busy_chrome(cx);
                        self.sync_chrome(cx);
                    }
                }
            }
            if let Some(result) = aggregator_import_once().lock().unwrap().take() {
                match result {
                    Ok(msg) => {
                        let _ = app_state().lock().unwrap().reload_all();
                        self.set_status(cx, msg);
                        self.sync_chrome(cx);
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.sync_chrome(cx);
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            if let Some(result) = diag_export_once().lock().unwrap().take() {
                match result {
                    Ok((paths, for_send)) => {
                        self.sync_diag_panel(cx);
                        self.offer_diag_bundle_save(cx, paths, for_send);
                        self.sync_chrome(cx);
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.sync_chrome(cx);
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            let copy_written = backup_copy_write_once().lock().unwrap().take();
            if let Some(result) = copy_written {
                self.finish_backup_copy_write(cx, result);
            }
            if let Some(result) = backup_copy_once().lock().unwrap().take() {
                match result {
                    Ok((file, name)) => {
                        app_state().lock().unwrap().pending_backup_copy = Some(file);
                        let title = app_state().lock().unwrap().t("save_backup_copy");
                        cx.open_save_file_dialog(
                            FileDialog::new()
                                .set_title(title)
                                .set_filename(name)
                                .add_filter("Backups".into(), vec!["sqlite3".into()])
                                .set_id(live_id!(backup_save_pick)),
                        );
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            if let Some(result) = restore_once().lock().unwrap().take() {
                match result {
                    Ok((backup, before)) => {
                        self.ensure_store(cx);
                        let _ = app_state().lock().unwrap().reload_all();
                        self.set_status(
                            cx,
                            format!(
                                "Restored from {} — the books before it are saved as {}",
                                backup.file_name().unwrap_or_default().to_string_lossy(),
                                before.file_name().unwrap_or_default().to_string_lossy()
                            ),
                        );
                        self.sync_chrome(cx);
                    }
                    Err(e) => {
                        if app_state().lock().unwrap().store.is_none() {
                            self.ensure_store(cx);
                        }
                        self.set_status(cx, e);
                        self.sync_chrome(cx);
                    }
                }
            }
            if let Some(result) = csv_import_once().lock().unwrap().take() {
                match result {
                    Ok(msg) => {
                        let _ = app_state().lock().unwrap().reload_all();
                        self.set_status(cx, msg);
                        self.sync_chrome(cx);
                    }
                    Err(e) => self.set_status(cx, e),
                }
            }
            if let Some(result) = shelf_mat_once().lock().unwrap().take() {
                match result {
                    Ok(n) if n > 0 => {
                        let _ = app_state().lock().unwrap().reload_all();
                        self.set_status(cx, format!("Menu photos ready ({n})"));
                        self.ui.redraw(cx);
                    }
                    Ok(_) => {}
                    Err(e) => self.set_status(cx, e),
                }
            }
            // Catalogue fetch (public index / private peek / pack download).
            if let Some(outcome) = catalogue_fetch_once().lock().unwrap().take() {
                match outcome.result {
                    Ok(CatalogueFetchOk::PublicIndex(index)) => {
                        let (awaiting, settings_import) = {
                            let mut st = app_state().lock().unwrap();
                            st.catalogue_public = index
                                .templates
                                .into_iter()
                                .map(|e| (e.id, e.title, e.blurb))
                                .collect();
                            st.catalogue_public_error.clear();
                            (st.awaiting_app_template, st.app_template_settings_import)
                        };
                        if awaiting {
                            self.paint_app_template_chrome(cx, true);
                        } else if settings_import
                            || app_state().lock().unwrap().settings_panel == Some("brand")
                        {
                            self.paint_settings_app_templates(cx);
                        } else {
                            self.paint_menu_public_card(cx);
                        }
                    }
                    Ok(CatalogueFetchOk::PrivatePeek(man)) if app_state().lock().unwrap().menu_priv_origin => {
                        // Menu → Private template: remember the code + pack, menu level.
                        {
                            let mut st = app_state().lock().unwrap();
                            if let CatalogueFetchKind::PrivatePeek { code } = &outcome.kind {
                                st.menu_priv_code = code.clone();
                            }
                            st.menu_priv_title = man.title.clone();
                            st.menu_priv_origin = false;
                        }
                        self.paint_menu_private_card(cx);
                        self.sync_chrome(cx);
                    }
                    Ok(CatalogueFetchOk::PrivatePeek(man)) => {
                        {
                            let mut st = app_state().lock().unwrap();
                            if let CatalogueFetchKind::PrivatePeek { code } = &outcome.kind {
                                st.catalogue_private_code = code.clone();
                            }
                            st.catalogue_private_title = man.title.clone();
                            st.catalogue_pending_defaults = if man.applies_shop_defaults {
                                man.shop_defaults_id.clone()
                            } else {
                                String::new()
                            };
                            st.catalogue_selected_public_id = None;
                        }
                        // The pack's name shows under Check code — no second
                        // copy in the status line (it read "Rajdhani App
                        // Template" twice).
                        self.set_status(cx, String::new());
                        self.paint_app_template_chrome(cx, true);
                    }
                    Ok(CatalogueFetchOk::Downloaded { pack_dir, manifest }) => {
                        let job = (|| -> Result<(PathBuf, MenuImportKind), String> {
                            let st = app_state().lock().unwrap();
                            let db = st
                                .store
                                .as_ref()
                                .ok_or_else(|| "Storage not ready".to_string())?
                                .db_path()
                                .to_path_buf();
                            if matches!(
                                manifest.kind,
                                crate::catalogue_remote::CatalogueKind::Shelf
                            ) {
                                return Ok((
                                    db,
                                    MenuImportKind::ShelfFromDir {
                                        root: pack_dir,
                                        title: manifest.title.clone(),
                                    },
                                ));
                            }
                            // Menu imports add items only. Onboarding (before Owner PIN)
                            // also applies the pack's shop settings.
                            let onboarding = st.awaiting_app_template;
                            let settings_import = st.app_template_settings_import;
                            let apply_defaults = if settings_import {
                                true
                            } else if onboarding {
                                manifest.applies_shop_defaults
                                    || !manifest.shop_defaults.trim().is_empty()
                                    || pack_dir.join("shop_defaults.json").is_file()
                            } else {
                                false
                            };
                            let name = template_client_name(&manifest.title);
                            let title = if settings_import || onboarding {
                                st.t("app_tmpl_named").replace("{name}", &name)
                            } else {
                                st.t("items_tmpl_named").replace("{name}", &name)
                            };
                            Ok((
                                db,
                                MenuImportKind::AppTemplate {
                                    title,
                                    pack_dir,
                                    apply_shop_defaults: apply_defaults,
                                    wipe_trading_first: settings_import,
                                },
                            ))
                        })();
                        match job {
                            Ok((db, kind)) => {
                                let (awaiting, settings_import) = {
                                    let st = app_state().lock().unwrap();
                                    (st.awaiting_app_template, st.app_template_settings_import)
                                };
                                menu_import_job(db, kind);
                                self.paint_import_progress_chrome(cx);
                                if awaiting {
                                    self.paint_app_template_chrome(cx, true);
                                } else if settings_import {
                                    self.paint_settings_app_templates(cx);
                                } else {
                                    self.paint_menu_public_card(cx);
                                }
                            }
                            Err(e) => {
                                let awaiting = app_state().lock().unwrap().awaiting_app_template;
                                self.set_status(cx, e);
                                if awaiting {
                                    self.paint_app_template_chrome(cx, true);
                                } else {
                                    self.paint_menu_public_card(cx);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        // Pack downloads stage file by file: anything already
                        // in stays for the next Import (resume, not restart).
                        let is_download = matches!(
                            outcome.kind,
                            CatalogueFetchKind::DownloadPublic { .. }
                                | CatalogueFetchKind::DownloadPrivate { .. }
                        );
                        let staged = is_download
                            && catalogue_fetch_progress()
                                .lock()
                                .unwrap()
                                .is_some_and(|p| p.files_done > 0);
                        let base = if e == "Not found" {
                            app_t("app_template_code_not_found")
                        } else if e.starts_with("Network:") {
                            app_t("app_template_need_internet")
                        } else if e == "Cancelled" {
                            app_t("cancelled")
                        } else {
                            e
                        };
                        let msg = if staged {
                            format!("{base} · {}", app_t("app_template_download_paused"))
                        } else {
                            base
                        };
                        if matches!(outcome.kind, CatalogueFetchKind::PublicIndex) {
                            app_state().lock().unwrap().catalogue_public_error = msg.clone();
                        }
                        // A Menu-started download that failed is over.
                        let awaiting = {
                            let mut st = app_state().lock().unwrap();
                            st.template_confirm = false;
                            st.menu_priv_origin = false;
                            st.awaiting_app_template
                        };
                        self.set_status(cx, msg);
                        if awaiting {
                            self.paint_app_template_chrome(cx, true);
                        } else {
                            self.paint_menu_public_card(cx);
                        }
                    }
                }
            }
            // Menu import completion (progress is painted above while busy).
            if let Some(outcome) = menu_import_once().lock().unwrap().take() {
                // Only the onboarding offer finishes to Lock; the same imports started
                // from the Menu screen (public shelf download, private items template)
                // stay on Menu.
                let (was_onboarding, was_settings_app) = {
                    let st = app_state().lock().unwrap();
                    let onboarding = st.awaiting_app_template
                        && matches!(
                            &outcome.kind,
                            MenuImportKind::AppTemplate { .. }
                                | MenuImportKind::ShelfFromDir { .. }
                        );
                    let settings = st.app_template_settings_import
                        && matches!(&outcome.kind, MenuImportKind::AppTemplate { .. });
                    (onboarding, settings)
                };
                let msg = match outcome.result {
                    Ok(done) => {
                        let reload = app_state().lock().unwrap().reload_all();
                        if let Err(e) = reload {
                            Err(e)
                        } else {
                            let st = app_state().lock().unwrap();
                            Ok(match &outcome.kind {
                                MenuImportKind::Shelf => st
                                    .t("template_imported")
                                    .replace("{d}", &done.items_added.to_string())
                                    .replace("{c}", &done.categories_added.to_string()),
                                MenuImportKind::ShelfFromDir { title, .. }
                                | MenuImportKind::AppTemplate { title, .. } => st
                                    .t("client_template_imported")
                                    .replace("{d}", &done.items_added.to_string())
                                    .replace("{c}", &done.categories_added.to_string())
                                    .replace("{title}", title),
                            })
                        }
                    }
                    Err(e) => Err(e),
                };
                let menu_priv = {
                    let mut st = app_state().lock().unwrap();
                    st.template_confirm = false;
                    st.menu_selected_id = None;
                    if was_settings_app {
                        st.app_template_settings_import = false;
                        st.settings_app_template_selected_id = None;
                        st.app_template_wipe_pending = None;
                    }
                    let menu_priv = std::mem::take(&mut st.menu_priv_origin);
                    if menu_priv && msg.is_ok() {
                        // Imported: the card goes back to a fresh code entry.
                        st.menu_priv_title.clear();
                        st.menu_priv_code.clear();
                    }
                    menu_priv
                };
                if menu_priv {
                    if msg.is_ok() {
                        self.ui.text_input(cx, ids!(menu_priv_code)).set_text(cx, "");
                    }
                    self.paint_menu_private_card(cx);
                }
                match msg {
                    Ok(m) => {
                        self.set_status(cx, m);
                        if was_onboarding {
                            // Cash memo by default — tax invoice is opt-in with tax off.
                            app_state().lock().unwrap().money_lane = MoneyLane::Owner;
                            // The pack may carry the shop's logo: the mark on
                            // the next screens is that file, not the cached one.
                            let brand = app_state()
                                .lock()
                                .unwrap()
                                .store
                                .as_ref()
                                .and_then(|s| s.brand_images_dir().ok());
                            if let Some(dir) = brand {
                                invalidate_image_loads_for_path(&dir.join("venue_icon.webp"));
                            }
                            self.finish_app_template_to_lock(cx, true);
                        } else if was_settings_app {
                            let brand = app_state()
                                .lock()
                                .unwrap()
                                .store
                                .as_ref()
                                .and_then(|s| s.brand_images_dir().ok());
                            if let Some(dir) = brand {
                                invalidate_image_loads_for_path(&dir.join("venue_icon.webp"));
                            }
                            self.paint_settings_app_templates(cx);
                            self.sync_chrome(cx);
                        } else {
                            self.sync_chrome(cx);
                        }
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.sync_chrome(cx);
                    }
                    Err(e) => {
                        self.set_status(cx, e);
                        self.sync_chrome(cx);
                    }
                }
            }
            if BACKUP_MADE.swap(false, std::sync::atomic::Ordering::SeqCst) {
                self.sync_chrome(cx);
            }
            if BOOKS_CHANGED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                let host = {
                    let mut st = app_state().lock().unwrap();
                    let host = st.device_role.is_host() && st.session.is_some();
                    if host {
                        // refresh_live_lists updates Floor/Kitchen lists and
                        // live print config; while on Settings it leaves
                        // bill/KOT/printer drafts alone (do not refill form).
                        st.refresh_live_lists();
                        // An extra till may have written this table. Reload
                        // the open Order ticket; keep_ticket_writing keeps a
                        // note or options still being typed.
                        if st.screen == Screen::Pos
                            && let Some(tid) = st.selected_table_id.clone()
                        {
                            let _ = st.load_table_cart(&tid);
                        }
                    }
                    host
                };
                if host {
                    self.sync_chrome(cx);
                }
            }
            self.take_lan_answers(cx);
            self.take_cloud_answers(cx);
            maybe_kick_cloud_catchup(false);
            // A printer that did not print says so where people look; newly
            // found printers show in Settings.
            let mut problems = print_share::take_problems();
            if !problems.is_empty() {
                // Empty KOT route is a setup gap, not success ("not printed"
                // used to match classify OK "printed" → green face). Two
                // kitchens failing are both named (the last three, once each).
                problems.dedup();
                let start = problems.len().saturating_sub(3);
                self.show_warn(cx, problems[start..].join("; "));
            }
            let printers_sheet = self.ui.modal(cx, ids!(printers_modal)).is_open();
            if printers_sheet || app_state().lock().unwrap().screen == Screen::Settings {
                // Only rebuild the found list when Find is running or just
                // finished — thumbs / LAN Signals used to rebuild it every wake.
                // The Printers sheet runs the same Find on any screen.
                let finding = print_share::is_finding_printers();
                static WAS_FINDING: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                static SAW_CANCEL: std::sync::atomic::AtomicBool =
                    std::sync::atomic::AtomicBool::new(false);
                let was_finding = WAS_FINDING.swap(finding, std::sync::atomic::Ordering::SeqCst);
                let cancelled = print_share::find_printers_was_cancelled();
                if !cancelled {
                    SAW_CANCEL.store(false, std::sync::atomic::Ordering::SeqCst);
                }
                // Edge-trigger Cancel — the flag stays set until the next Find,
                // and used to re-paint / set_status on every Signal forever.
                let cancel_edge = cancelled
                    && !SAW_CANCEL.swap(true, std::sync::atomic::Ordering::SeqCst);
                if finding || was_finding || cancel_edge {
                    // Progressive Find: merge whatever is published so far
                    // into the pool and repaint — do not wait for the /24 scan.
                    let sync_msg = if !cancelled && print_share::printers_find_finished() {
                        let mut st = app_state().lock().unwrap();
                        match sync_found_printers_into_pool(&mut st) {
                            Ok((0, 0)) if !finding => Some(st.t("printers_found_none")),
                            Ok((new, n)) if was_finding && !finding => Some(
                                st.t("printers_find_synced")
                                    .replace("{n}", &n.to_string())
                                    .replace("{new}", &new.to_string()),
                            ),
                            Ok(_) => None,
                            Err(e) => Some(e),
                        }
                    } else {
                        None
                    };
                    if let Some(msg) = sync_msg {
                        self.set_status(cx, msg);
                    }
                    if self.ui.view(cx, ids!(settings_panel_printers)).visible() {
                        self.paint_printers_panel(cx);
                    } else {
                        self.show_found_printers(cx);
                    }
                    if printers_sheet {
                        self.paint_printers_modal(cx);
                    }
                }
                if cancel_edge {
                    self.set_status(cx, app_t("cancelled"));
                }
                if finding
                    || was_finding
                    || cancel_edge
                    || printer_add_busy().load(std::sync::atomic::Ordering::SeqCst)
                {
                    self.paint_submit_busy_chrome(cx);
                }
            }
            let fresh = std::mem::take(&mut firewall_state().lock().unwrap().fresh);
            if fresh {
                self.sync_chrome(cx);
            }
            let found = discovery_result().lock().unwrap().take();
            if let Some(found) = found {
                self.show_found_servers(cx, found);
                self.paint_submit_busy_chrome(cx);
            }
            self.take_cloud_restore_answer(cx);
            if let Some(result) = role_open_once().lock().unwrap().take() {
                note_role_open_ui_took();
                match result {
                    Ok(RoleOpenReady::Client(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_client_mode_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerNew(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_new_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerExisting {
                        store,
                        switching_in,
                    }) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_existing_opened(cx, store, switching_in);
                        }
                    }
                    Ok(RoleOpenReady::ServerRestored(store)) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_restored_opened(cx, store);
                        }
                    }
                    Ok(RoleOpenReady::ServerFromCloud { store, status, note }) => {
                        if role_cancelled() {
                            drop_store_off_ui(Some(store));
                            end_role_open_busy();
                            self.set_status(cx, app_t("cancelled"));
                            self.paint_role_open_busy_chrome(cx);
                        } else {
                            self.finish_server_from_cloud_opened(cx, store, status, note);
                        }
                    }
                    Err(e) if e == "Cancelled" => {
                        self.set_status(cx, app_t("cancelled"));
                        self.paint_role_open_busy_chrome(cx);
                    }
                    Err(e) => {
                        self.set_status(cx, e);
                        self.paint_role_open_busy_chrome(cx);
                        *deferred_role_open_sync_frame().lock().unwrap() = Some(cx.new_next_frame());
                    }
                }
            } else if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
                self.paint_role_open_busy_chrome(cx);
            }
            // Isolated UI smoke: auto Server on DeviceSetup, then auto unlock.
            self.maybe_smoke_auto_server(cx);
            self.maybe_smoke_auto_unlock(cx);
            self.tick_smoke_script(cx);
        }
        if matches!(event, Event::WindowGotFocus(_) | Event::Resume) {
            // Back from khaynjo.com/shop (or anywhere): a shop with no live
            // cloud is asked again now, so a plan just bought starts syncing
            // without the quarter-hour wait. No app_state() lock held here.
            wake_cloud_sync_on_return();
        }
        if matches!(event, Event::WindowGeomChange(_)) {
            let restoring = self.apply_pending_window_geom_after_create(cx);
            self.enforce_min_desktop_window_size(cx);
            self.sync_dev_size(cx);
            let unlocked = {
                let st = app_state().lock().unwrap();
                !matches!(
                    st.screen,
                    Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
                )
            };
            self.apply_shell_layout(cx, unlocked);
            if !restoring {
                self.persist_window_geom(cx);
            }
        }
        self.apply_pending_menu_pick_tab(cx);
        self.match_event(cx, event);
        if let Event::Draw(_) = event {
            note_nav_draw();
        }
        if let Event::NextFrame(e) = event {
            self.finish_nav_veil(cx, e);
            let floor_ours = floor_area_autoscroll_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if floor_ours {
                self.floor_area_drag_autoscroll(cx);
            }
            let accordion_ours = accordion_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if accordion_ours {
                self.tick_ui_state_anims(cx);
            }
            let menu_pick_ours = menu_pick_scroll_anim_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if menu_pick_ours {
                self.tick_menu_pick_scroll_anim(cx);
            }
            let menu_watch = menu_pick_scroll_watch_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if menu_watch {
                self.tick_menu_pick_scroll_watch(cx);
            }
            let store_ours = android_deferred_store_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if store_ours {
                *android_deferred_store_frame().lock().unwrap() = None;
                self.bootstrap_store_and_server(cx);
            }
            let android_reload_ours = deferred_android_reload_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if android_reload_ours {
                *deferred_android_reload_frame().lock().unwrap() = None;
                self.finish_android_deferred_reload(cx);
            }
            let role_sync_ours = deferred_role_open_sync_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if role_sync_ours {
                *deferred_role_open_sync_frame().lock().unwrap() = None;
                self.sync_chrome(cx);
            }
            let till_sync_ours = deferred_till_sync_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if till_sync_ours {
                *deferred_till_sync_frame().lock().unwrap() = None;
                self.sync_chrome(cx);
            }
            let party_detail_ours = deferred_party_detail_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if party_detail_ours {
                *deferred_party_detail_frame().lock().unwrap() = None;
                self.paint_party_detail_sql(cx);
            }
            let books_overview_ours = deferred_books_overview_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if books_overview_ours {
                *deferred_books_overview_frame().lock().unwrap() = None;
                self.paint_books_overview_sql(cx);
            }
            let reload_all_ours = deferred_reload_all_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if reload_all_ours {
                *deferred_reload_all_frame().lock().unwrap() = None;
                let _ = app_state().lock().unwrap().reload_all();
                self.sync_chrome(cx);
            }
            let settings_paint_ours = deferred_settings_paint_frame()
                .lock()
                .unwrap()
                .map(|frame| e.set.contains(&frame))
                .unwrap_or(false);
            if settings_paint_ours {
                *deferred_settings_paint_frame().lock().unwrap() = None;
                let on_settings = app_state().lock().unwrap().screen == Screen::Settings;
                if on_settings {
                    // Second pass after the visibility flip — hub rows / InfoHelp
                    // that missed the first draw land without waiting for hover.
                    self.ui.view(cx, ids!(settings_screen)).redraw(cx);
                    self.ui.widget(cx, ids!(sidebar_nav_list)).redraw(cx);
                    cx.redraw_all();
                }
            }
            self.tick_smoke_script(cx);
        }
        // Dropdowns first (popup.rs): an outside press closes the open list,
        // a tap on a type-or-pick field opens its list. Before every pointer
        // handler below — some of them return early (a nav-tab tap), which
        // used to carry an open list onto the next screen. The press itself
        // still reaches whatever is under it.
        self.route_popup_input(cx, event);
        // Copy / Select all menu: same outside-press rule (selection_menu.rs).
        self.route_selection_menu_input(cx, event);
        // A sheet over the window (Add dishes, UPI QR) owns every press: the
        // nav tabs, Floor area tabs, sidebar list, and printer rows behind it
        // must not start a drag under the dishes the finger is scrolling.
        let sheet_open = self.window_sheet_open(cx);
        if !sheet_open {
            if self.pointer_route_printer_drag(cx, event) {
                return;
            }
            if self.pointer_floor_area_drag(cx, event) {
                return;
            }
        }
        if self.pointer_navigates(cx, event, sheet_open) {
            return;
        }
        // Sideways strips (tab strips, the order ticket, nav bars) take the
        // wheel and trackpad from Makepad itself: the innermost view that can
        // move gets the delta and marks it handled. A pre-claim here
        // (claim_hstrip_nested_scroll) marked the axis handled before
        // dispatch, so each strip moved one step and then never again.
        // Done and the dimmed area of an open sheet close it before the rest
        // of the UI sees the press (see `sheet_press`).
        if self.sheet_press(cx, event) {
            return;
        }
        // Empty header (not a HEADER_CONTROLS button) is a window drag, the same
        // as the caption bar: press and move, and the desktop moves the window.
        // Not under an open sheet: there the header is dimmed area, and a
        // press on it closes the sheet instead of moving the window.
        if let Event::WindowDragQuery(dq) = event
            && !sheet_open
            && self.window_drag_at(cx, dq.abs)
        {
            dq.response
                .set(makepad_widgets::WindowDragQueryResponse::Caption);
        }
        // One selection root at a time (selection_menu.rs): a sheet over the
        // page owns Ctrl/Cmd+A and Copy while it is open.
        self.ui
            .view(cx, ids!(main_column))
            .set_selection_root(!sheet_open);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        if let Event::Draw(_) = event {
            self.align_slip_previews(cx);
        }
        // A control in the 64 px edge strip (Done, pay, send, a sideways tab
        // strip) took this press: the control wins, the edge swipe disarms.
        self.disarm_edge_swipe_if_claimed(cx, event);
        // Hot reload re-applies DSL (visibility resets). Restore from AppState.
        if matches!(event, Event::LiveEdit | Event::ScriptReapply | Event::Startup) {
            self.sync_chrome(cx);
        }
    }
}

impl App {
    /// Window chrome with nothing to press: the empty header, and the
    /// sidebar's top corner and the space under its last row. A press there
    /// moves the window on desktop (`WindowDragQuery` → `Caption`). Page
    /// content never is — a press on its empty space starts a selection.
    fn window_drag_at(&self, cx: &mut Cx, abs: DVec2) -> bool {
        let over = |rect: Rect| rect.size.x > 1.0 && rect.contains(abs);
        let header = self.ui.view(cx, ids!(header)).area().rect(cx);
        if over(header) {
            return !HEADER_CONTROLS.iter().any(|name| {
                let r = self.ui.button(cx, &[LiveId::from_str(name)]).area().rect(cx);
                over(r)
            });
        }
        let rail = self.ui.view(cx, ids!(nav_rail));
        if !rail.visible() {
            return false;
        }
        let r = rail.area().rect(cx);
        if !over(r) || abs.x >= r.pos.x + r.size.x - RAIL_SCROLLBAR_PX {
            return false;
        }
        if RAIL_CONTROLS.iter().any(|name| {
            let b = self.ui.button(cx, &[LiveId::from_str(name)]).area().rect(cx);
            over(b)
        }) {
            return false;
        }
        let rows: Vec<Rect> = self
            .nav_slot_wrappers(true)
            .iter()
            .map(|path| self.ui.view(cx, path))
            .filter(|v| v.visible())
            .map(|v| v.area().rect(cx))
            .filter(|r| r.size.y > 1.0)
            .collect();
        let (Some(top), Some(bottom)) = (
            rows.iter().map(|r| r.pos.y).reduce(f64::min),
            rows.iter().map(|r| r.pos.y + r.size.y).reduce(f64::max),
        ) else {
            return true;
        };
        abs.y < top || abs.y > bottom
    }
}
