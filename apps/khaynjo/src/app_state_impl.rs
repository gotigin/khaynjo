impl AppState {
    fn boot() -> Self {
        let mut state = Self {
            store: None,
            products: Vec::new(),
            cart: Cart::default(),
            amend_cart: Cart::default(),
            amend_pay: PayMethod::Cash,
            sale_revisions: Vec::new(),
            selected_table_id: None,
            floor_focus_table_id: None,
            selected_customer_id: None,
            party_edit_id: None,
            active_counter_draft_id: None,
            counter_wip_saved: None,
            counter_drafts_rows: Vec::new(),
            counter_drafts_columns: 0,
            crm_segment: store::CrmSegment::BirthdayThisWeek,
            pending_loyalty_points: 0,
            pending_wallet_paise: 0,
            pending_voucher_code: String::new(),
            pending_voucher_paise: 0,
            customers: Vec::new(),
            tables: Vec::new(),
            recent_sales: Vec::new(),
            staff: Vec::new(),
            session: None,
            lock_as_owner: true,
            lock_staff_id: None,
            hire_staff_role: StaffRole::Cashier,
            hire_features: StaffFeatures::for_role(StaffRole::Cashier),
            draft_staff_role: StaffRole::Cashier,
            draft_features: StaffFeatures::for_role(StaffRole::Cashier),
            team_staff_id: None,
            device_role: DeviceRole::Unset,
            must_confirm_device_role: true,
            language_follow_platform: true,
            picking_server: false,
            local_servers: Vec::new(),
            wipe_sel_trading: false,
            wipe_sel_schema: false,
            wipe_sel_ui: false,
            lan_devices: Vec::new(),
            data_base: None,
            printer_draft: print_share::DevicePrinters::default(),
            printer_route_key: "bill".into(),
            settings_panel: None,
            settings_panel_after_go: None,
            nav_tab_after_unlock: None,
            last_nav_saved: None,
            printer_selected_id: None,
            bill_preview_printer: None,
            kot_preview_printer: None,
            printer_paper_open: None,
            test_printer_ids: Vec::new(),
            printer_vp_landscape: false,
            printer_vp_em: print_share::STD_EM_NORMAL,
            printer_vp_line: 40,
            printer_vp_side: print_share::STD_SIDE,
            printer_vp_delivery: print_share::DELIVERY_SYSTEM_SPOOLER.into(),
            printer_vp_paper_width_mm: 80,
            virtual_printer_sel: None,
            printer_route_sel: None,
            owner_setup_complete: false,
            onboarding_complete: false,
            venue_mode: VenueMode::Restaurant,
            client_paired: false,
            extra_tills_allowed: false,
            onboard_step: 1,
            entity_template_id: "khaynjo_restaurant".into(),
            money_lane: MoneyLane::Declared,
            buy_on_account: false,
            day_close_text: String::new(),
            reports_text: String::new(),
            books_cards: None,
            till_balance_label: String::new(),
            ops_panel_text: String::new(),
            floor_ops_text: String::new(),
            floor_waiter_filter: String::new(),
            floor_columns: 0,
            floor_zoom: 1.0,
            floor_zoom_auto: true,
            floor_area_tab: String::new(),
            floor_area_order: Vec::new(),
            branches_text: String::new(),
            screen: Screen::DeviceSetup,
            status: String::new(),
            last_receipt: "No sale yet".into(),
            undo_sale_id: None,
            undo_snack_text: String::new(),
            undo_timer: Timer::empty(),
            snack_text: String::new(),
            snack_kind: SnackKind::Info,
            snack_timer: Timer::empty(),
            browser_wait_timer: Timer::empty(),
            snack_secs: SnackKind::DEFAULT_SECS,
            pending_cloud_link: None,
            cloud_sign_in: None,
            lock_epoch: 0,
            lock_cloud_password_stale: false,
            lock_cloud_fields_stale: false,
            wa_note: None,
            wa_quiet_check: false,
            live_timer: Timer::empty(),
            wa_check_timer: Timer::empty(),
            pin_buffer: String::new(),
            pin_visible: false,
            selected_sale_id: None,
            selected_expense_id: None,
            attach_pick: None,
            locale: LocaleSettings::default(),
            fiscal: FiscalSettings::default(),
            country_browse: String::new(),
            venue_title: String::new(),
            venue_icon_key: None,
            nav_order: default_nav_order("en"),
            nav_hidden: parse_nav_layout(None, None, "en").1,
            amounts_screen_hidden: false,
            amount_keys_hidden: Vec::new(),
            amount_keys_peek: Vec::new(),
            books_sections_open: Vec::new(),
            floor_sections_open: Vec::new(),
            order_sections_open: Vec::new(),
            kot_slip_draft: print_share::KotSlipFormat::default(),
            kot_edit_kind: print_share::KotSlipKind::Original,
            kot_style_field: print_share::KotStyleField::Area,
            bill_kot_tab_kot: false,
            bill_kot_tab_wa: false,
            bill_kot_tab_sms: false,
            kitchen_panel: KitchenPanel::Live,
            bill_slip_draft: print_share::BillSlipFormat::default(),
            bill_style_field: print_share::BillStyleField::Shop,
            bill_custom_id: None,
            kot_custom_id: None,
            bill_preview_source: BillPreviewSource::Sample,
            kot_preview_source: KotPreviewSource::Sample,
            device_setup_sections_open: vec!["role".into()],
            draft_venue_icon_path: None,
            pending_backup_copy: None,
            pending_diag_export: None,
            draft_image_key: None,
            pay_parts: vec![PayPart::default()],
            open_kots: Vec::new(),
            stations: Vec::new(),
            categories: Vec::new(),
            dish_picker_open: false,
            dish_picks: Vec::new(),
            dish_picks_rev: 0,
            food_photos_open: false,
            food_photo_cat: None,
            food_photo_hits: Vec::new(),
            food_photo_rev: 0,
            category_picker_open: false,
            category_picks: Vec::new(),
            category_picks_rev: 0,
            form_category_photo: None,
            form_category_auto: false,
            menu_filter: String::new(),
            menu_pick_open: false,
            menu_pick_rev: 0,
            line_action: None,
            open_cart_line: None,
            row_typed: RowTyped::default(),
            cart_qty_busy: None,
            pending_cart_bump: None,
            cart_qty_timer: Timer::empty(),
            format_save_timer: Timer::empty(),
            format_save_bill: false,
            format_save_kot: false,
            format_save_sms: false,
            picking_table: false,
            picking_from_table_id: None,
            order_seated_onto: None,
            sel_menu: None,
            suggest_open: None,
            suggest_rows: Vec::new(),
            suggest_rev: 0,
            kot_station_priority: Vec::new(),
            kot_stations_selected: Vec::new(),
            kot_station_default: String::new(),
            kot_line_station: std::collections::HashMap::new(),
            team_select_pending: false,
            team_copy_hire_pending: false,
            team_copy_edit_pending: false,
            pay_choice: PayChoice::Cash,
            menu_list_filter: String::new(),
            menu_unpriced_only: false,
            form_resale: false,
            kot_heads: std::collections::HashMap::new(),
            raw_materials: Vec::new(),
            reorder_levels: std::collections::HashMap::new(),
            low_stock_line: String::new(),
            kitchen_counts_line: String::new(),
            today_cache: std::cell::RefCell::new(None),
            reservations: Vec::new(),
            menu_category: None,
            frequent_ids: Vec::new(),
            frequent_days: 1,
            frequent_limit: 24,
            line_cooked: false,
            move_panel_open: false,
            split_mode: false,
            split_pick: Vec::new(),
            discount_panel_open: false,
            form_tab_anchor: None,
            found_servers: Vec::new(),
            category_photo_id: None,
            removed_products: Vec::new(),
            form_category_id: None,
            form_category_label: String::new(),
            editing_product_id: None,
            pay_in_flight: false,
            lan_sign_in_busy: false,
            lan_shown: phone::LinkState::default(),
            pair_note: String::new(),
            failed_unlocks: 0,
            unlock_blocked_until: None,
            pin_reset_required: false,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            rail_width: RAIL_WIDTH_DEFAULT,
            rail_collapsed: false,
            books_report_kind: BooksReportKind::Today,
            report_day_lens: ReportDayLens::ByDayClose,
        };
        // Tests never open this machine's books or printers, and never
        // print. The library's own "capture under cargo test" does not
        // reach the app's tests (they link the library built normally), so
        // they loaded the shop's printers.json and sent real jobs to its
        // printer (2026-11-15).
        let this_machine = !cfg!(test);
        if cfg!(test) {
            print_share::set_sink(print_share::PrintSink::Capture);
        }
        if let Some(dir) = store::data_dir().ok().filter(|_| this_machine) {
            state.data_base = Some(dir.clone());
            print_share::use_device_dir(&dir);
            diag::ensure_ready(&dir, store::APP_ID, env!("CARGO_PKG_VERSION"));
            state.printer_draft = print_share::printers();
            let _ = state.refresh_local_servers();
        }
        let opened = if this_machine {
            Store::open_default()
        } else {
            Err("No local server (tests use their own books)".to_string())
        };
        match opened {
            Ok(store) => {
                state.status = String::new();
                state.store = Some(store);
                let _ = state.reload_all();
                // Always require PIN after a process start. Session restore was
                // skipping the lock screen and jumping straight into Sell.
                if let Some(store) = state.store.as_mut() {
                    let _ = store.set_active_session_staff_id(None);
                }
                state.set_session(None);
                state.pin_buffer.clear();
                state.route_after_stored_role();
            }
            Err(e) => {
                // No local server yet is normal — DeviceSetup will create/pick.
                state.set_session(None);
                state.must_confirm_device_role = true;
                state.apply_platform_language_preview();
                state.screen = Screen::DeviceSetup;
                state.pin_buffer.clear();
                let last = state
                    .data_base
                    .as_ref()
                    .and_then(|b| local_servers::load_last_session_mode(b));
                // The selected Server / Client button already says which was
                // last; "Both modes stay available" is the ℹ's (cluster text,
                // owner 2026-11-14).
                let _ = last;
                state.status = if !e.contains("No local server") {
                    format!("Storage: {e}")
                } else {
                    String::new()
                };
            }
        }
        state
    }

    fn refresh_local_servers(&mut self) -> Result<(), String> {
        let base = self
            .data_base
            .clone()
            .or_else(|| store::data_dir().ok())
            .ok_or_else(|| "Storage not ready".to_string())?;
        self.data_base = Some(base.clone());
        // Prefer the open shop's printers; install-root only before any books.
        if let Some(store) = self.store.as_ref() {
            print_share::use_books_printers(store.db_path(), Some(&base));
        } else {
            print_share::use_device_dir(&base);
        }
        self.printer_draft = print_share::printers();
        self.local_servers = local_servers::list_local_servers(&base)?;
        Ok(())
    }

    /// Folder that owns this shop's `printers.json` (beside the open books).
    fn printers_base(&self) -> Option<PathBuf> {
        if let Some(store) = self.store.as_ref() {
            return Some(print_share::printers_dir_for_books(store.db_path()));
        }
        self.data_base.clone()
    }

    fn reload_all(&mut self) -> Result<(), String> {
        let _span = stall_span("reload_all");
        if self.store.is_none() {
            return Err("Storage not ready".into());
        }
        self.today_cache.replace(None);
        // Sales list refreshes below; Day book / Reports / Ops cards must not
        // keep pre-sale totals until the next FACET_DIRTY happens to land on
        // that screen (Money in stayed ₹0 while Sales already showed the bill).
        self.books_cards = None;
        self.till_balance_label.clear();
        self.ops_panel_text.clear();
        self.floor_ops_text.clear();
        self.day_close_text.clear();
        self.reports_text.clear();
        // Each local Server / Client cache has its own printers — never the
        // shared install-root file (that mixed shops' routes).
        self.sync_printer_draft_from_books();
        let store = self.store.as_ref().unwrap();
        if self.device_role.is_host() {
            let _ = store.maybe_run_history_retention();
        }
        // Columns belong to the selected area tab (legacy global is fallback).
        self.floor_columns = store.floor_columns_for_area(&self.floor_area_tab);
        self.floor_zoom = store.floor_zoom();
        self.floor_zoom_auto = store.floor_zoom_auto();
        if self.device_role.is_host() {
            self.lan_devices = store.list_lan_devices().unwrap_or_default();
            // A split bill's companion table goes once its bill is paid.
            let _ = store.tidy_split_tables();
        }
        // The menu (what is sold) and the raw materials (what the kitchen
        // buys and uses up) are separate lists: nothing raw ever reaches the
        // order desk or the menu screen.
        let (raw, menu): (Vec<Product>, Vec<Product>) =
            store.list_products(false)?.into_iter().partition(|p| p.is_raw());
        self.products = menu;
        self.reorder_levels = store.reorder_levels().unwrap_or_default();
        self.kitchen_counts_line = kitchen_counts_line(store);
        self.reservations = store.upcoming_reservations().unwrap_or_default();
        self.low_stock_line = store
            .low_stock()
            .unwrap_or_default()
            .iter()
            .map(|l| {
                let unit = l.product.unit_label.trim();
                let qty = l.product.stock_qty.max(0);
                if unit.is_empty() { format!("{} {qty}", l.product.name) } else { format!("{} {qty} {unit}", l.product.name) }
            })
            .collect::<Vec<_>>()
            .join(", ");
        self.raw_materials = raw;
        self.removed_products = store.list_removed_products()?;
        self.tables = store.list_tables()?;
        // Floor is the colour grid; keep the stored view on grid for older books.
        let _ = store.set_floor_view("grid");
        self.recent_sales = store.recent_sales(30)?;
        self.staff = store.list_staff()?;
        self.customers = store.list_customers().unwrap_or_default();
        self.locale = store.locale_settings()?;
        self.fiscal = store.fiscal_settings()?;
        self.device_role = DeviceRole::from_meta(store.device_role()?.as_deref());
        self.language_follow_platform =
            store.language_source().unwrap_or(LanguageSource::User) == LanguageSource::Platform;
        self.extra_tills_allowed = store.extra_tills_allowed().unwrap_or(false);
        self.venue_title = store.venue_title()?;
        self.venue_icon_key = store.venue_icon_key()?;
        let (order, hidden) = parse_nav_layout(
            store.nav_order_csv()?.as_deref(),
            store.nav_hidden_csv()?.as_deref(),
            &self.locale.language,
        );
        self.nav_order = order;
        self.nav_hidden = hidden;
        self.floor_area_order = parse_floor_area_order(store.floor_area_order_csv()?.as_deref());
        self.kot_station_priority = store
            .kot_station_priority_csv()?
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        self.kot_stations_selected = store
            .kot_stations_selected_csv()?
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        self.kot_station_default = store
            .kot_station_default()?
            .unwrap_or_default()
            .trim()
            .to_string();
        if let Some(user) = self.session.as_ref().map(lan_key) {
            self.amounts_screen_hidden = store.amounts_screen_hidden(&user).unwrap_or(false);
            self.amount_keys_hidden = parse_amount_keys_hidden(
                store.amount_keys_hidden_csv(&user).ok().flatten().as_deref(),
            );
            self.amount_keys_peek = parse_amount_keys_hidden(
                store.amount_keys_peek_csv(&user).ok().flatten().as_deref(),
            );
            self.snack_secs = store
                .snack_secs(&user)
                .unwrap_or(SnackKind::DEFAULT_SECS);
        } else {
            self.snack_secs = SnackKind::DEFAULT_SECS;
        }
        self.books_sections_open = parse_books_sections(store.books_sections_csv()?.as_deref());
        self.open_kots = store.list_open_kots().unwrap_or_default();
        self.stations = store.list_stations().unwrap_or_default();
        self.categories = store.list_categories().unwrap_or_default();
        self.owner_setup_complete = store.owner_setup_complete().unwrap_or(true);
        self.onboarding_complete = store.onboarding_complete().unwrap_or(true);
        // Khaynjo product: restaurant venue (tables + KOT). Counter-only
        // shops simply never open the floor; the venue stays Restaurant so
        // KOT creation is available the moment tables are enabled.
        if store.venue_mode().unwrap_or(VenueMode::Restaurant) != VenueMode::Restaurant {
            let _ = store.set_venue_mode(VenueMode::Restaurant);
        }
        self.venue_mode = VenueMode::Restaurant;
        self.client_paired = store.client_paired().unwrap_or(false);
        self.pin_reset_required = store.pin_reset_required().unwrap_or(false);
        self.entity_template_id = store
            .entity_template_id()
            .unwrap_or_else(|_| "custom".into());
        self.refresh_frequent_cache();
        // Person rights live in the staff roster (synced over LAN). Refresh the
        // signed-in session copy so Team changes on the Server show on chrome
        // without forcing unlock again — never freeze rights at login forever.
        self.refresh_session_from_staff_roster();
        Ok(())
    }

    /// Drop Team edit target + hire/edit drafts so the next sign-in does not
    /// inherit another person's selection or unsaved Save payload.
    fn clear_team_edit_selection(&mut self) {
        self.team_staff_id = None;
        self.hire_staff_role = StaffRole::Cashier;
        // X12: hire defaults at actor ceiling when signed in.
        self.hire_features = self
            .session
            .as_ref()
            .map(|a| Store::features_for_hire(StaffRole::Cashier, a))
            .unwrap_or_else(|| StaffFeatures::for_role(StaffRole::Cashier));
        self.draft_staff_role = StaffRole::Cashier;
        self.draft_features = StaffFeatures::for_role(StaffRole::Cashier);
    }

    /// Overlay live `staff` features/rights onto `session` (same person id).
    /// Missing or inactive → clear session and lock (do not keep stale rights).
    fn refresh_session_from_staff_roster(&mut self) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let id = session.id.clone();
        // An extra till keeps its own Owner row (the roster sync never
        // overwrites it) while the shop device signs the Owner in under the
        // shop's Owner id, so on a Client the Owner is found by role: a shop
        // has one Owner. Everyone else is found by id, so a person the shop
        // removed or blocked is still locked out.
        let owner_by_role = self.device_role == DeviceRole::Client && session.is_owner();
        let fresh = self
            .staff
            .iter()
            .find(|s| s.active && (s.id == id || (owner_by_role && s.is_owner())))
            .cloned();
        let Some(fresh) = fresh else {
            self.set_session(None);
            self.clear_team_edit_selection();
            self.pin_buffer.clear();
            self.screen = Screen::Lock;
            return;
        };
        if let Some(session) = self.session.as_mut() {
            // Keep identity; take live job/features/rights from the roster.
            session.name = fresh.name;
            session.role = fresh.role;
            session.role_title = fresh.role_title;
            session.features = fresh.features;
            session.active = fresh.active;
            session.login_id = fresh.login_id;
            // Never pull PIN/password hashes onto a Client session from sync.
            // (roster sync already strips them; still leave session hashes alone.)
        }
        // If Team stripped Credit/Items/… while they were on that screen,
        // leave it for the first peer they may still open (or Lock).
        if !session_may_stay_on(self.screen, self) {
            self.screen = first_allowed_work_screen(self);
        }
    }

    fn uses_lan(&self) -> bool {
        self.device_role == DeviceRole::Server && self.extra_tills_allowed
    }

    /// Every process start: language + Server/Client on one screen.
    /// UI opens in the platform language so non-English users can read it;
    /// changing language updates this screen immediately.
    ///
    /// Both modes stay available. Status may soft-hint the last *session*
    /// (install-level); it does not lock the device to one role or erase the
    /// other slot (`servers/` vs `client/`).
    fn route_after_stored_role(&mut self) {
        self.must_confirm_device_role = true;
        self.picking_server = false;
        let _ = self.refresh_local_servers();
        self.apply_platform_language_preview();
        self.screen = Screen::DeviceSetup;
        let last = self
            .data_base
            .as_ref()
            .and_then(|b| local_servers::load_last_session_mode(b));
        // A known last mode shows as the selected button (no status line —
        // owner 2026-11-14); only a device never set up asks the question.
        self.status = match (last.as_deref(), self.device_role) {
            (None, DeviceRole::Unset) => self.t("device_use_q"),
            _ => String::new(),
        };
        // Warm LAN only after they confirm Server + extra tills on Lock path.
        // Do not start the server while the chooser is open.
    }

    /// Lock Owner/Staff chip: remembered preference, else first-time default
    /// (Client → Staff, Server → Owner). Forces Owner when setup/staff/PIN
    /// reset require it.
    fn apply_lock_role_selection(&mut self) {
        let has_staff = self.staff.iter().any(|s| !s.is_owner());
        if !self.owner_setup_complete || !has_staff || self.pin_reset_required {
            self.lock_as_owner = true;
            return;
        }
        let prefer = self
            .store
            .as_ref()
            .and_then(|s| s.lock_role_prefer_owner().ok())
            .flatten();
        self.lock_as_owner = match prefer {
            Some(as_owner) => as_owner,
            // First time on this books file: Client → Staff, Server → Owner.
            None => !matches!(self.device_role, DeviceRole::Client),
        };
        if !self.lock_as_owner && self.lock_staff_id.is_none() {
            self.lock_staff_id = self
                .staff
                .iter()
                .find(|s| !s.is_owner())
                .map(|s| s.id.clone());
        }
    }

    /// The app-global remembered language choice for this install, if any.
    /// One choice for the whole device — not per shop, not per staff role.
    fn remembered_language(&self) -> Option<(bool, String)> {
        let base = self.data_base.as_ref()?;
        local_servers::load_app_language(base)
    }

    /// Apply the remembered app-global language (and sync the opened shop's
    /// books file so store-side formatting matches). Returns false when the
    /// user has never picked a language on this install.
    fn apply_remembered_language(&mut self) -> bool {
        let Some((follow, code)) = self.remembered_language() else {
            return false;
        };
        self.language_follow_platform = follow;
        if follow {
            self.locale.language = locale::detect_platform_language();
            if let Some(store) = self.store.as_ref() {
                let _ = store.set_platform_language();
            }
        } else if locale::language_by_code(&code).is_some() {
            self.locale.language = code.clone();
            if let Some(store) = self.store.as_ref()
                && let Ok(loc) = store.set_user_language(&code)
            {
                self.locale = loc;
            }
        }
        true
    }

    /// Remember the current language choice app-globally (this device).
    fn save_remembered_language(&self) {
        if let Some(base) = self.data_base.as_ref() {
            let _ = local_servers::save_app_language(
                base,
                self.language_follow_platform,
                &self.locale.language,
            );
        }
    }

    /// DeviceSetup previews in the remembered language when the user has
    /// picked one on this install; only a first-ever run previews in the
    /// OS language. Never overwrite a remembered choice with the OS default.
    fn apply_platform_language_preview(&mut self) {
        if self.apply_remembered_language() {
            return;
        }
        self.language_follow_platform = true;
        let platform = locale::detect_platform_language();
        self.locale.language = platform;
    }

    /// Device exception: only the shop host may do this (backup folder, extra
    /// tills, pairing code, forget a device, restore). A Client's copy is not
    /// the shop.
    fn require_server_host(&self, what: &str) -> Result<(), String> {
        if self.device_role == DeviceRole::Client {
            return Err(format!("{what} on the shop device — this is an extra till"));
        }
        Ok(())
    }

    /// [`Self::books_op`] without reloading every list afterwards — for print
    /// format writes, which no loaded list shows (autosave runs after each
    /// pause in editing; a full reload each time stalled the debug build).
    fn books_op_light(&mut self, op: BooksOp) -> Result<String, String> {
        if self.device_role == DeviceRole::Client {
            // The shop writes it; this device says nothing unless it fails.
            let label = op.label();
            let done = op.done_message();
            self.lan_job("/books", &op, label, done, phone::Follow::Quiet, false)?;
            return Ok(String::new());
        }
        let actor = self.actor()?;
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        store.apply_books_op(op, &actor)
    }

    /// Person-level book write. A Client asks the shop over `POST /books`;
    /// the shop applies it and this device reloads after a local apply.
    fn books_op(&mut self, op: BooksOp) -> Result<String, String> {
        if self.device_role == DeviceRole::Client {
            let label = op.label();
            let done = op.done_message();
            self.lan_job("/books", &op, label, done.clone(), phone::Follow::Refresh, false)?;
            return Ok(done);
        }
        let actor = self.actor()?;
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let msg = store.apply_books_op(op, &actor)?;
        let _ = self.reload_all();
        Ok(msg)
    }

    /// Sidebar show/hide and order are the shop's: every device shows the
    /// same rail (role rights still hide what a person may not open). The
    /// shop device writes its books; an extra till asks the shop and gets the
    /// shop's layout back with the next sync — it used to write only its own
    /// copy, so a Client kept every item the shop had hidden (2026-11-14).
    /// `done` is the line the person reads once the shop has it.
    fn save_nav_layout(&mut self, done: String) -> Result<(), String> {
        let hidden = nav_hidden_csv(&self.nav_hidden);
        let order = nav_order_csv(&self.nav_order);
        if self.device_role == DeviceRole::Client {
            let op = BooksOp::SetNavLayout { hidden, order };
            let label = op.label();
            self.lan_job("/books", &op, label, done, phone::Follow::Refresh, false)?;
            return Ok(());
        }
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        store.set_nav_hidden_csv(&hidden)?;
        store.set_nav_order_csv(&order)
    }

    /// LAN details a Client needs to ask the Server to do the writing.
    /// Hand a write to the phone's LAN worker (Client only). `queued`
    /// writes (KOT, payment, "bill, please") wait through a Wi‑Fi drop;
    /// the rest need the Server now. `done` is the status line once the
    /// Server agreed; its refusal shows in its own words instead.
    fn lan_job(
        &self,
        path: &str,
        body: &impl serde::Serialize,
        label: String,
        done: String,
        follow: phone::Follow,
        queued: bool,
    ) -> Result<String, String> {
        let actor = self.actor()?;
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        if !store.client_paired()? {
            return Err("Pair this device with the shop first".into());
        }
        let id = new_id();
        let job = phone::Job {
            id: id.clone(),
            path: path.into(),
            body: serde_json::to_string(body).map_err(|e| e.to_string())?,
            label,
            done,
            follow,
            table_id: self.selected_table_id.clone().unwrap_or_default(),
            staff_key: lan_key(&actor),
            queued,
        };
        phone::send(store, job)?;
        Ok(id)
    }

    /// Rights shown on the Team screen for the selected staff: the draft if
    /// the owner touched it, else that person's role preset.
    fn team_draft_rights(&self) -> domain::StaffRights {
        if let Some(r) = &self.draft_features.rights {
            return r.clone();
        }
        let role = self
            .team_staff_id
            .as_ref()
            .and_then(|id| self.staff.iter().find(|s| &s.id == id))
            .map(|s| s.role)
            .unwrap_or(StaffRole::Cashier);
        domain::StaffRights::for_role(role)
    }

    /// On the Server: the floor and the kitchen read again from the books
    /// (a waiter's KOT, a payment from a tablet just landed). Today's
    /// figures follow in `sync_chrome`, which reads them itself.
    fn refresh_live_lists(&mut self) {
        self.refresh_live_lists_inner(true);
    }

    /// Floor grid + kitchen list from the books. `sync_printer_formats` is
    /// false on Send KOT — slip metrics did not change; skipping the overlay
    /// keeps the till responsive.
    fn refresh_live_lists_inner(&mut self, sync_printer_formats: bool) {
        self.today_cache.replace(None);
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let tables = store.list_tables().unwrap_or_default();
        let kots = store.list_open_kots().unwrap_or_default();
        let counts = kitchen_counts_line(store);
        self.tables = tables;
        self.open_kots = kots;
        self.kitchen_counts_line = counts;
        if !sync_printer_formats {
            return;
        }
        // Client SetStandardEm / SetKotFormat updates Server printers.json +
        // meta. Always push that onto live printers so jobs match. While the
        // Owner is on Settings, leave kot_slip_draft / printer_draft alone —
        // remote BOOKS_CHANGED must not wipe in-progress form overlays.
        let update_drafts = self.screen != Screen::Settings;
        self.apply_standard_print_em_to_draft_and_live(update_drafts);
        self.apply_kot_slip_format_to_draft_and_live(update_drafts);
    }

    /// After Send KOT on the Server — refresh the open order and floor/kitchen
    /// lists without `reload_all` or a snapshot build on the UI thread.
    fn refresh_after_running_order(&mut self, table_id: Option<&str>) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let db_path = store.db_path().to_path_buf();
        std::thread::Builder::new()
            .name("khaynjo-publish".into())
            .spawn(move || {
                if let Ok(s) = crate::store::Store::open_path(&db_path) {
                    net::publish_books(&s);
                }
            })
            .ok();
        self.refresh_live_lists_inner(false);
        if let Some(tid) = table_id {
            self.load_table_cart(tid)?;
        }
        Ok(())
    }

    /// Reload `printers.json` into the draft, then overlay the shop Standard
    /// bill size and KOT slip metrics from books meta. On the Server host,
    /// push the same into the live printer config so bills/KOTs match Settings.
    /// While on Settings, leave drafts alone (remote sync / reload must not
    /// wipe in-progress form overlays); live config still updates.
    fn sync_printer_draft_from_books(&mut self) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        print_share::use_books_printers(store.db_path(), self.data_base.as_deref());
        let update_drafts = self.screen != Screen::Settings;
        if update_drafts {
            self.printer_draft = print_share::printers();
        }
        self.apply_standard_print_em_to_draft_and_live(update_drafts);
        self.apply_kot_slip_format_to_draft_and_live(update_drafts);
    }

    /// Overlay shop Standard bill size onto live config (and optionally the
    /// draft). Leaves printer routes / pool edits alone when updating drafts.
    fn apply_standard_print_em_to_draft_and_live(&mut self, update_drafts: bool) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        // Shop-wide Standard bill size lives in books meta (synced to Clients).
        // Apply it onto the draft so a Client UI shows the Server's size without
        // writing this till's printers.json — skip when Owner is mid-edit.
        let Ok(em) = store.standard_print_em() else {
            return;
        };
        if update_drafts {
            self.printer_draft.set_standard_em(em);
        }
        if self.device_role.is_host() {
            let mut live = print_share::printers();
            live.set_standard_em(em);
            print_share::configure(live);
        }
    }

    /// Overlay shop KOT / bill slip metrics onto live config (and optionally drafts).
    /// When `update_drafts`, refreshes slip drafts / printer_draft formats
    /// from books meta so a Client-saved size is not left stale.
    fn apply_kot_slip_format_to_draft_and_live(&mut self, update_drafts: bool) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let Ok(kot) = store.kot_slip_format() else {
            return;
        };
        let bill = store.bill_slip_format().ok();
        if update_drafts {
            self.kot_slip_draft = kot.clone();
            // The bill editor holds the WhatsApp bill while that tab is open.
            let editor = if self.bill_kot_tab_wa {
                store.whatsapp_bill_format().ok()
            } else {
                bill.clone()
            };
            if let Some(editor) = editor {
                self.bill_slip_draft = editor;
            }
            if let Some(f) = self
                .printer_draft
                .formats
                .iter_mut()
                .find(|f| f.id == print_share::FORMAT_KOT)
            {
                kot.apply_to_print_format(f);
            }
            if let Some(ref bill) = bill {
                self.printer_draft.set_bill_content_line(
                    print_share::wrap_cols_for_paper_mm(bill.shown_content_width_mm()),
                );
            }
        }
        if self.device_role.is_host() {
            let mut live = print_share::printers();
            if let Some(f) = live
                .formats
                .iter_mut()
                .find(|f| f.id == print_share::FORMAT_KOT)
            {
                kot.apply_to_print_format(f);
            }
            if let Some(ref bill) = bill {
                live.set_bill_content_line(print_share::wrap_cols_for_paper_mm(
                    bill.shown_content_width_mm(),
                ));
            }
            print_share::configure(live);
        }
    }

    /// Re-apply books-meta KOT size onto `printer_draft` only (no live
    /// configure). Call before writing printers.json so a stale draft cannot
    /// clobber a Client-saved size.
    fn reapply_kot_slip_format_onto_printer_draft(&mut self) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let Ok(fmt) = store.kot_slip_format() else {
            return;
        };
        if let Some(f) = self
            .printer_draft
            .formats
            .iter_mut()
            .find(|f| f.id == print_share::FORMAT_KOT)
        {
            fmt.apply_to_print_format(f);
        }
        if let Ok(bill) = store.bill_slip_format() {
            self.printer_draft.set_bill_content_line(print_share::wrap_cols_for_paper_mm(
                bill.shown_content_width_mm(),
            ));
        }
    }

    /// Re-apply books-meta Standard bill size onto `printer_draft` only (no
    /// live configure). Call before writing printers.json so a stale Server
    /// draft cannot overwrite a Client-saved Standard size.
    fn reapply_standard_print_em_onto_printer_draft(&mut self) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let Ok(em) = store.standard_print_em() else {
            return;
        };
        self.printer_draft.set_standard_em(em);
    }

    /// The printer the Bill (`kot` false) or KOT preview is drawn on: the one
    /// picked in its dropdown while it is still saved, else the first printer
    /// of that tab, else the first saved printer (docs/PRINTER.md § Paper and
    /// preview). Picking it changes the preview only.
    fn preview_printer(&self, kot: bool) -> Option<&print_share::NamedPrinter> {
        let picked = if kot { &self.kot_preview_printer } else { &self.bill_preview_printer };
        if let Some(p) = picked.as_deref().and_then(|id| self.printer_draft.printer_by_id(id)) {
            return Some(p);
        }
        let tab = if kot {
            self.printer_draft.kitchen_printers()
        } else {
            self.printer_draft.route_printers(print_share::RouteKey::Bill)
        };
        tab.into_iter().next().or_else(|| self.printer_draft.printers.first())
    }

    /// What the preview draws its slip on: the active printer's paper and how
    /// that printer is sent jobs. With no printer saved: an 80 mm roll sent
    /// the tab's way. A printer whose paper is not known yet is asked (its
    /// driver answers on its own thread; the answer fills it and redraws).
    fn preview_paper(&self, kot: bool) -> PreviewPaper {
        let format = if kot {
            self.printer_draft.format_for(print_share::RouteKey::Kot { station_id: "" })
        } else {
            self.printer_draft.format_for(print_share::RouteKey::Bill)
        };
        let roll = os_paper::PaperMm { width_mm: print_share::DEFAULT_PAPER_WIDTH_MM, length_mm: 0.0 };
        // The WhatsApp bill is a PDF on A4 pages, never on a printer's paper.
        if !kot && self.bill_kot_tab_wa {
            return PreviewPaper {
                virtual_paper: os_paper::PaperMm { width_mm: 210.0, length_mm: 297.0 },
                os_document: true,
                own: None,
            };
        }
        let Some(p) = self.preview_printer(kot) else {
            return PreviewPaper {
                virtual_paper: roll,
                os_document: print_share::normalize_delivery(format.delivery_id())
                    == print_share::DELIVERY_SYSTEM_SPOOLER,
                own: None,
            };
        };
        let delivery = print_share::delivery_for_printer(p.delivery_id(), &format);
        let os_document = delivery == print_share::DELIVERY_SYSTEM_SPOOLER;
        // The printer's own page (an OS document prints on it): what its
        // driver last reported. It is asked again here, off the screen; a
        // new answer replaces the reported paper and redraws (`main_impl`).
        if p.has_driver() {
            let _ = os_paper::papers_for(&p.target);
        }
        let own = if os_document { p.reported_paper() } else { None };
        // No virtual paper set yet: the printer's own page is all paper.
        let virtual_paper = p
            .virtual_paper()
            .or_else(|| own.as_ref().map(os_paper::Paper::as_virtual))
            .unwrap_or(roll);
        PreviewPaper { virtual_paper, os_document, own }
    }

    /// Flush `printer_draft` to this shop's printers.json. Re-applies
    /// books-meta KOT and Standard sizes first so a stale Settings draft
    /// cannot clobber a Client-saved size.
    fn save_printer_draft(&mut self) -> Result<(), String> {
        self.reapply_kot_slip_format_onto_printer_draft();
        self.reapply_standard_print_em_onto_printer_draft();
        let base = self
            .printers_base()
            .ok_or_else(|| "No store path to save printers".to_string())?;
        print_share::save_device_printers(&base, &self.printer_draft)
    }

    /// A paired device asks for the Server's books (tables, running orders,
    /// KOTs …); the phone worker fetches them and the screen reloads when
    /// they land. Never waits. No-op on the Server.
    fn pull_from_server(&mut self) {
        if self.device_role == DeviceRole::Client {
            phone::want_sync();
        }
    }

    /// Punch ± qty onto the open table's pending lines (Server SoT).
    /// No table selected: caller keeps lines in the local cart only.
    fn bump_table_pending(
        &mut self,
        product_id: &str,
        delta_milli: i64,
        done: &str,
    ) -> Result<Acted, String> {
        let table_id = self
            .selected_table_id
            .clone()
            .ok_or_else(|| "Open a table first".to_string())?;
        let area = self.current_area();
        // A dish new on the table goes to the remembered kitchen, as on the
        // counter: it used to be written with no station, and every dish
        // on a table went back to "Kitchen (no station)".
        let station_id = (delta_milli > 0).then(|| self.remembered_kot_station()).filter(|s| !s.is_empty());
        self.table_action(
            net::RunningAction::BumpPending {
                table_id,
                product_id: product_id.to_string(),
                delta_milli,
                area,
                station_id,
            },
            "",
            done,
            phone::Follow::Refresh,
        )
    }

    /// One more `product` on the open table: onto the order (where the books
    /// are) and onto its ticket.
    fn pick_onto_open_table(&mut self, product: &Product, area: &str) -> Result<(), String> {
        self.cart.check_can_add(product, product.price_in_area(area))?;
        let step = if product.is_weight_unit() { 100 } else { 1000 };
        let acted = self.bump_table_pending(&product.id, step, &format!("{} added", product.name))?;
        // skip_reload: the books already have the line; keep the ticket in step.
        let _ = self.cart.add_in_area_in_stock(product, area);
        if matches!(acted, Acted::Here(_)) {
            self.name_pick_line(&product.id);
        }
        Ok(())
    }

    /// After a pick on this till's own books, the ticket line it went onto
    /// names the order's line, as a reload would. Without the id, what was
    /// written on that line before Send had no line on the order to go to:
    /// a note or options seated the dish a second time (sent to the kitchen
    /// and billed twice), and a Hold stayed on this screen while the dish
    /// went to the kitchen with the next KOT. An extra till's ticket gets
    /// its ids when the shop device's answer comes back and it reloads.
    fn name_pick_line(&mut self, product_id: &str) {
        let (Some(tid), Some(store)) = (self.selected_table_id.as_deref(), self.store.as_ref()) else {
            return;
        };
        let Ok(Some(id)) = store.pick_line_id(tid, product_id) else {
            return;
        };
        if self.cart.lines.iter().any(|l| l.running_line_id == id) {
            return;
        }
        if let Some(line) = self.cart.pick_line(product_id).and_then(|i| self.cart.lines.get_mut(i))
            && line.running_line_id.is_empty()
        {
            line.running_line_id = id;
        }
    }

    /// Sales: close the picked sale's panel. After a void or refund the sale
    /// is finished; leaving its Amend / Void / Refund buttons up invited a
    /// second press on a sale that is already gone.
    fn close_sale_detail(&mut self) {
        self.selected_sale_id = None;
        self.amend_cart = Cart::default();
        self.sale_revisions.clear();
        self.open_cart_line = None;
    }

    /// Hold / Unhold ticket line `index`: it skips the next Send KOT. A line
    /// on the table's order is held there (`HoldLine`), so a reload keeps it
    /// and the Send leaves it in the books. What to say, or "" for nothing.
    fn toggle_line_hold(&mut self, index: usize) -> Result<String, String> {
        let Some(line) = self.cart.lines.get_mut(index) else {
            return Ok(String::new());
        };
        if line.is_sent() {
            return Err("Only unsent lines can be held".into());
        }
        let new_held = !line.hold_send;
        let rid = line.running_line_id.clone();
        let on_table = !rid.is_empty() && rid != "counter" && !rid.starts_with(QUEUED_LINE);
        if !on_table {
            line.hold_send = new_held;
            return Ok(if new_held { self.t("hold_send_meta") } else { self.t("hold_send") });
        }
        match self.table_action(
            net::RunningAction::HoldLine { line_id: rid, held: new_held },
            "",
            if new_held { "Line held" } else { "Line unheld" },
            phone::Follow::Refresh,
        )? {
            Acted::Sent => Ok(if new_held { "Holding…".into() } else { "Unholding…".into() }),
            Acted::Here(_) => {
                if let Some(l) = self.cart.lines.get_mut(index) {
                    l.hold_send = new_held;
                }
                Ok(if new_held { self.t("hold_send_meta") } else { self.t("hold_send") })
            }
        }
    }

    /// Open a table on the Order desk from the Server running order (pending +
    /// sent). First-seat / Change-table side-effects live in `open_table`.
    fn load_table_cart(&mut self, table_id: &str) -> Result<(), String> {
        let same_table = self.selected_table_id.as_deref() == Some(table_id);
        if !same_table {
            self.split_mode = false;
            self.split_pick.clear();
            // A redeem applied on another table (or the counter) is not this
            // table's.
            self.drop_till_redeem();
        }
        // The bill's discount and typed total live only on the ticket. A
        // reload of the same table (another till wrote, a Send, a sync)
        // took them off, and the bill was paid without the discount just
        // given, or a redeem was debited with none on the bill. The typed
        // total stays only while the dishes still add up to what it was
        // typed over. Only for the same order: once the table was paid or
        // cleared elsewhere, the next guests there get no discount of theirs.
        let was_lines: std::collections::HashSet<String> = self
            .cart
            .lines
            .iter()
            .map(|l| l.running_line_id.clone())
            .filter(|id| !id.is_empty())
            .collect();
        let kept_discount = same_table.then(|| self.cart.discount.clone()).flatten();
        let kept_total = same_table
            .then(|| self.cart.charge_total.map(|t| (t, self.cart.applied_total())))
            .flatten();
        let mut lines = self
            .store
            .as_ref()
            .ok_or("Storage not ready")?
            .running_order(table_id)?
            .map(|o| o.to_cart_lines())
            .unwrap_or_default();
        // A dish in a KOT on its way from this till to the shop device shows
        // once: waiting to send until the order has the KOT, then sent under
        // it. Shown as not sent yet as well, it looked unsent, and a second
        // Send ordered it twice.
        let mut waiting = self.queued_kot_lines(table_id);
        let on_its_way: std::collections::HashSet<String> =
            waiting.iter().map(|(id, _)| id.clone()).filter(|id| !id.is_empty()).collect();
        let sent: std::collections::HashSet<String> =
            lines.iter().filter(|l| l.is_sent()).map(|l| l.running_line_id.clone()).collect();
        lines.retain(|l| l.is_sent() || !on_its_way.contains(&l.running_line_id));
        waiting.retain(|(id, _)| !sent.contains(id));
        // The ticket shows what the kitchen has first, KOT by KOT, and what
        // is not sent yet last. A dish on Hold keeps its place on the order
        // across a Send; shown there, it split "Not sent yet" in two around
        // the new KOT. (Stable: each part keeps the order's own order.)
        lines.sort_by_key(|l| !l.is_sent());
        // A note or options written on a dish not sent yet stay on it, and
        // an open line stays open (`domain::keep_ticket_writing`). An extra
        // till reloads on every change in the shop; the shop device reloads
        // the open Order ticket when another device writes (`BOOKS_CHANGED`).
        let placed = domain::keep_ticket_writing(&mut lines, &self.cart.lines);
        let open = self.open_cart_line.and_then(|i| placed.get(i).copied().flatten());
        self.row_typed.follow(self.open_cart_line, open);
        self.cart.clear();
        self.open_cart_line = open;
        self.cart.set_order_type(OrderType::DineIn);
        self.cart.lines = lines;
        self.cart.lines.extend(waiting.into_iter().map(|(_, line)| line));
        self.selected_table_id = Some(table_id.to_string());
        let same_order = self.cart.lines.iter().any(|l| was_lines.contains(&l.running_line_id));
        if same_order {
            self.cart.discount = kept_discount;
        } else {
            self.drop_till_redeem();
        }
        if let Some((total, over)) = kept_total
            && same_order
            && self.cart.applied_total() == over
        {
            self.cart.charge_total = Some(total);
        }
        let mut ids: Vec<String> = Vec::new();
        for l in &self.cart.lines {
            if !l.kot_id.is_empty() && !ids.contains(&l.kot_id) {
                ids.push(l.kot_id.clone());
            }
        }
        if let Some(store) = self.store.as_ref() {
            let mut station_by_kot = std::collections::HashMap::<String, String>::new();
            for (id, no, at, station_id) in store.kot_heads(&ids).unwrap_or_default() {
                // "2026-10-23T20:40:12+05:30" → "20:40"
                let time = at.get(11..16).unwrap_or("").to_string();
                if !station_id.trim().is_empty() {
                    station_by_kot.insert(id.clone(), station_id);
                }
                self.kot_heads.insert(id, (no, time));
            }
            // running_lines never stored station_id — restore from the ticket
            // so Print selected again hits the same printer as Send KOT.
            for line in &mut self.cart.lines {
                if line.station_id.trim().is_empty()
                    && let Some(sid) = station_by_kot.get(&line.kot_id) {
                        line.station_id = sid.clone();
                    }
            }
        }
        // Session picks (Client before Server ack, or mid-action): overlay the
        // order's stored station. Sent lines take theirs from the ticket above.
        // Do NOT fill empty from the menu — empty on the order means the waiter
        // cleared it to "Kitchen (no station)"; putting the menu back made
        // Don't use print that kitchen after the next reload.
        for line in &mut self.cart.lines {
            if line.running_line_id.is_empty() {
                continue;
            }
            if line.is_sent() {
                self.kot_line_station.remove(&line.running_line_id);
            } else if let Some(sid) = self.kot_line_station.get(&line.running_line_id) {
                line.station_id = sid.clone();
            }
        }
        self.apply_remembered_kot_to_unassigned();
        Ok(())
    }

    /// Take payment for the open table on the shop device: the bill must
    /// still be the table's order (`Store::check_table_bill`; the sale
    /// checks again). Another till can change the order between this
    /// ticket's reloads; then the ticket reloads here, so the person sees
    /// the order as it is before paying it. An extra till's books are a
    /// copy that can be behind its own outbox: the shop device checks its
    /// payment when it arrives, and a refusal goes to its "not accepted".
    fn check_table_bill(&mut self, draft: &domain::SaleDraft) -> Result<(), String> {
        if self.device_role == DeviceRole::Client {
            return Ok(());
        }
        let Some(tid) = self.selected_table_id.clone() else {
            return Ok(());
        };
        let checked = self.store.as_ref().ok_or("Storage not ready")?.check_table_bill(&tid, draft);
        if checked.is_err() {
            self.load_table_cart(&tid)?;
        }
        checked
    }

    /// First seat: write the desk's unsent lines onto `table_id` as pending.
    fn seat_cart_onto_table(&mut self, table_id: &str) -> Result<(), String> {
        let to_seat: Vec<CartLine> = self
            .cart
            .lines
            .iter()
            .filter(|l| !l.is_sent() && l.qty_milli > 0)
            .cloned()
            .collect();
        if to_seat.is_empty() {
            return Ok(());
        }
        let actor = self.actor()?;
        if self.device_role == DeviceRole::Client {
            let _ = self.table_action(
                net::RunningAction::SeatPending {
                    table_id: table_id.to_string(),
                    lines: to_seat.clone(),
                },
                "",
                "Seated",
                phone::Follow::Refresh,
            )?;
            // Host may not have applied yet — keep punches visible until sync.
            self.selected_table_id = Some(table_id.to_string());
            self.cart.set_order_type(OrderType::DineIn);
            self.cart.lines = to_seat;
            self.order_seated_onto = Some(table_id.to_string());
            return Ok(());
        }
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        store.seat_unsent_lines(table_id, &to_seat, &actor)?;
        self.order_seated_onto = Some(table_id.to_string());
        Ok(())
    }

    /// A device's KOTs for this table still waiting to reach the Server,
    /// as ticket lines under "Waiting to send" (rebuilt from the saved
    /// order, so they show again after a restart), each with the line on
    /// the order it is ("" for a dish the order had not named).
    fn queued_kot_lines(&self, table_id: &str) -> Vec<(String, CartLine)> {
        if self.device_role != DeviceRole::Client {
            return Vec::new();
        }
        let Some(store) = self.store.as_ref() else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        for item in store.lan_outbox().unwrap_or_default() {
            if item.path != "/kot" || item.table_id != table_id {
                continue;
            }
            let Ok(req) = serde_json::from_str::<net::RemoteKotRequest>(&item.body) else {
                continue;
            };
            for l in req.draft.lines.into_iter().filter(|l| !l.kot_sent) {
                lines.push((l.running_line_id.clone(), CartLine {
                    product_id: l.product_id,
                    name: l.name,
                    unit_price: Money(l.unit_price_paise),
                    qty: l.qty,
                    qty_milli: l.qty_milli,
                    unit_label: l.unit_label,
                    note: l.note,
                    base_unit_paise: l.unit_price_paise,
                    running_line_id: format!("{QUEUED_LINE}{}", item.id),
                    kot_id: QUEUED_KOT.into(),
                    ..CartLine::default()
                }));
            }
        }
        lines
    }

    /// Unit @ / Applied / note as typed on ticket row `index`, into the cart
    /// (with `amend`, into the sale being amended on Sales, which shares the
    /// open row with Order). Two rules keep a dish's price:
    /// - Only the open row shows its fields. A closed row's fields hold
    ///   whatever they last showed, and a row never opened still holds the
    ///   "0" it is built with. Reading those on a tap of a line's + or its
    ///   name sold the dish at ₹0, and a sent table line also sent that ₹0
    ///   to the shop's books.
    /// - Only a field the person typed in is applied (`RowTyped`). The
    ///   Applied total under a new Unit @ still shows the old total.
    ///
    /// Returns whether anything was applied.
    fn commit_row_texts(
        &mut self,
        amend: bool,
        index: usize,
        unit: &str,
        total: &str,
        note: &str,
    ) -> Result<bool, String> {
        let len = if amend { self.amend_cart.lines.len() } else { self.cart.lines.len() };
        if self.open_cart_line != Some(index) || index >= len {
            return Ok(false);
        }
        let currency = self.locale.currency.clone();
        let cart = if amend { &mut self.amend_cart } else { &mut self.cart };
        let mut priced = false;
        let mut applied = false;
        // One mark at a time: a Unit @ that does not parse leaves the
        // Applied and the note it was typed with for the next commit.
        if self.row_typed.take(index, RowField::Unit) {
            cart.set_unit_price(index, Money(locale::parse_major_input(unit, &currency)?))?;
            priced = true;
        }
        if self.row_typed.take(index, RowField::Total) {
            cart.set_line_total(index, Money(locale::parse_major_input(total, &currency)?))?;
            priced = true;
        }
        if self.row_typed.take(index, RowField::Note) {
            cart.set_note(index, note)?;
            applied = true;
        }
        if priced && !amend {
            self.persist_cart_line_pricing(index)?;
        }
        Ok(priced || applied)
    }

    /// Push Unit @ / Applied from the open cart row onto the running line
    /// (so Print bill / Refresh keep the seller's pricing).
    fn persist_cart_line_pricing(&mut self, index: usize) -> Result<(), String> {
        let (line_id, unit_price_paise, line_total_paise) = {
            let line = self
                .cart
                .lines
                .get(index)
                .ok_or_else(|| "Missing cart line".to_string())?;
            let line_id = line.running_line_id.trim();
            if line_id.is_empty() || line_id == "counter" || line_id.starts_with(QUEUED_LINE) {
                return Ok(());
            }
            let line_total_paise = line.line_total_override.map(|m| m.paise()).unwrap_or(-1);
            (
                line_id.to_string(),
                line.unit_price.paise(),
                line_total_paise,
            )
        };
        // Local table_action skips load_table_cart for SetLinePricing so the
        // open line stays open. Clients still Follow::Refresh when the books
        // bump — Applied is restored from running_lines.line_total_paise.
        self.table_action(
            net::RunningAction::SetLinePricing {
                line_id,
                unit_price_paise,
                line_total_paise,
            },
            "",
            "",
            phone::Follow::Refresh,
        )?;
        Ok(())
    }

    /// Run a table action where the books are: on the Server directly, or
    /// over the LAN from a paired device. Rights are checked by the Server
    /// either way. `done` is what to say once it is done; a device says it
    /// when the Server's answer comes back. A refusal is said with the
    /// request's own name, never with `done` ("Merged into T5: …").
    fn table_action(
        &mut self,
        action: net::RunningAction,
        approval_pin: &str,
        done: &str,
        follow: phone::Follow,
    ) -> Result<Acted, String> {
        let actor = self.actor()?;
        if self.device_role == DeviceRole::Client {
            let asked = action.request_name().to_string();
            self.lan_job(
                "/running",
                &net::RemoteRunningRequest {
                    approval_pin: approval_pin.trim().to_string(),
                    request: action,
                },
                asked,
                done.to_string(),
                follow,
                false,
            )?;
            return Ok(Acted::Sent);
        }
        let bill_table = match &action {
            net::RunningAction::PrintBill { table_id } => Some(table_id.clone()),
            _ => None,
        };
        let skip_reload = net::running_action_skips_full_reload(&action);
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let pin = Some(approval_pin).filter(|p| !p.trim().is_empty());
        let done = net::apply_running_action(store, &actor, pin, &action)?;
        // Cancel slip / fired course: paper once the books have it. A
        // printer that did not take it is said on this screen
        // (print_share::take_problems), after the action's own status.
        if let Some(problem) = net::print_sent_kots(store, &done.kots) {
            crate::print_share::report_problem(problem);
        }
        let text = done.text;
        if skip_reload {
            // Qty −/+, Hold, Unit @ / Applied / station already live in the
            // open cart. Full reload_all froze the till on every tap; publish
            // the books off-thread so paired devices still wake without
            // blocking −/+. Floor badges refresh cheaply below.
            let db_path = store.db_path().to_path_buf();
            std::thread::Builder::new()
                .name("khaynjo-publish".into())
                .spawn(move || {
                    if let Ok(s) = crate::store::Store::open_path(&db_path) {
                        net::publish_books(&s);
                    }
                })
                .ok();
            self.refresh_live_lists();
            if let Some(tid) = bill_table
                && self.selected_table_id.as_deref() == Some(tid.as_str()) {
                    let _ = self.load_table_cart(&tid);
                }
            return Ok(Acted::Here(text));
        }
        // Other devices on `/wait` see the bump / seat / cancel at once.
        net::publish_books(store);
        self.reload_all()?;
        if let Some(tid) = self.selected_table_id.clone() {
            self.load_table_cart(&tid)?;
        }
        Ok(Acted::Here(text))
    }

    /// An order with no table (Counter / Takeaway / Delivery) is open on the
    /// Order desk with something on it — it gets the same order actions as
    /// a table's (split, fire, hold, cancel / NC, move to a table).
    fn counter_order_open(&self) -> bool {
        self.selected_table_id.is_none() && self.screen == Screen::Pos && !self.cart.lines.is_empty()
    }

    /// How a ticket line is named by Split / the line panel: its running
    /// line on a table; its place on the ticket with no table (a counter
    /// order's sent lines share their KOT's marker, so that names none).
    fn cart_line_key(&self, index: usize) -> String {
        if self.selected_table_id.is_none() {
            format!("#{index}")
        } else {
            self.cart
                .lines
                .get(index)
                .map(|l| l.running_line_id.clone())
                .unwrap_or_default()
        }
    }

    /// The ticket line `key` ([`Self::cart_line_key`]) names, if still there.
    fn cart_line_index(&self, key: &str) -> Option<usize> {
        if let Some(n) = key.strip_prefix('#') {
            return n.parse::<usize>().ok().filter(|i| *i < self.cart.lines.len());
        }
        if key.is_empty() {
            return None;
        }
        self.cart.lines.iter().position(|l| l.running_line_id == key)
    }

    /// A sent ticket line that Cancel / NC / Move can act on: on a table, one
    /// the Server's running order holds; with no table, one whose KOT the
    /// shop device has (not still on its way from this tablet).
    fn line_takes_action(&self, line: &CartLine) -> bool {
        if !line.is_sent() || line.kot_id == QUEUED_KOT {
            return false;
        }
        self.selected_table_id.is_none()
            || (!line.running_line_id.is_empty()
                && line.running_line_id != "counter"
                && !line.running_line_id.starts_with(QUEUED_LINE))
    }

    /// Run a change to an order with no table where the books are, then
    /// make it on this till's cart (which holds the order until payment).
    /// A paired tablet changes its cart once the Server agrees.
    fn counter_action(
        &mut self,
        action: net::RunningAction,
        edit: CounterEdit,
        approval_pin: &str,
        done: &str,
    ) -> Result<Acted, String> {
        let follow = phone::Follow::Counter(edit.clone());
        let acted = self.table_action(action, approval_pin, done, follow)?;
        if matches!(acted, Acted::Here(_)) {
            self.cart.apply_counter_edit(&edit);
            if let CounterEdit::ToTable(table_id) = &edit {
                self.active_counter_draft_id = None;
                self.split_mode = false;
                self.split_pick.clear();
                self.selected_table_id = Some(table_id.clone());
                self.load_table_cart(table_id)?;
            }
        }
        Ok(acted)
    }

    /// Park `cart` as a new draft — a separate bill split off an order with
    /// no table. It is paid on its own from Drafts, as a companion table is.
    fn park_counter_cart(&mut self, cart: Cart) -> Result<(), String> {
        let snap = CounterDeskSnapshot {
            cart,
            selected_customer_id: None,
            customer_label: String::new(),
        };
        let actor = self.actor()?;
        if self.device_role == DeviceRole::Client {
            let req = net::RemoteParkCounterDraftRequest { id: None, snapshot: snap };
            self.lan_job(
                "/counter_draft",
                &req,
                self.t("split_bill"),
                self.t("split_counter_done"),
                phone::Follow::Refresh,
                false,
            )?;
            return Ok(());
        }
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        store.park_counter_draft_from_snapshot(None, snap, &actor)?;
        Ok(())
    }

    /// Split an order with no table: each of `groups` (ticket line indexes)
    /// goes to a separate bill in Drafts; the rest stays on this ticket.
    fn split_counter_groups(&mut self, groups: &[Vec<usize>]) -> Result<usize, String> {
        let taken: Vec<usize> = groups.iter().flatten().copied().collect();
        if taken.is_empty() {
            return Err(self.t("split_pick_some"));
        }
        if taken.len() >= self.cart.lines.len() {
            return Err(self.t("split_keep_one"));
        }
        let before = self.cart.clone();
        let bills: Vec<Cart> = groups
            .iter()
            .filter(|g| !g.is_empty())
            .map(|g| before.clone().split_off_lines(g))
            .collect();
        let _ = self.cart.split_off_lines(&taken);
        for (n, bill) in bills.iter().enumerate() {
            if let Err(e) = self.park_counter_cart(bill.clone()) {
                if n == 0 {
                    self.cart = before;
                }
                return Err(e);
            }
        }
        self.split_mode = false;
        self.split_pick.clear();
        self.open_cart_line = None;
        if self.device_role == DeviceRole::Client {
            self.pull_from_server();
        } else {
            let _ = self.refresh_counter_drafts();
        }
        Ok(bills.len())
    }

    /// Split bill → Make separate bill, with no table: the picked dishes
    /// go to a separate bill in Drafts.
    fn split_counter_picked(&mut self) -> Result<String, String> {
        let picks: Vec<usize> = self
            .split_pick
            .iter()
            .filter_map(|k| self.cart_line_index(k))
            .collect();
        self.split_counter_groups(&[picks])?;
        Ok(self.t("split_counter_done"))
    }

    /// Split evenly, with no table: as a table does, dish by dish over the
    /// bills (up to 8) — this ticket keeps the first share, the others go
    /// to Drafts.
    fn split_counter_evenly(&mut self) -> Result<String, String> {
        let count = self.cart.lines.len();
        let n = count.clamp(2, 8);
        if count < n {
            return Err("Need at least as many items as guests to split evenly".into());
        }
        let groups: Vec<Vec<usize>> = (1..n)
            .map(|g| (0..count).filter(|i| i % n == g).collect())
            .collect();
        let made = self.split_counter_groups(&groups)?;
        Ok(self
            .t("split_evenly_counter_done")
            .replace("{n}", &(made + 1).to_string()))
    }

    /// Floor area of the table open on the Order desk ("" = counter / no
    /// area), for area prices.
    fn current_area(&self) -> String {
        self.selected_table_id
            .as_ref()
            .and_then(|id| self.tables.iter().find(|t| &t.id == id))
            .map(|t| t.area.clone())
            .unwrap_or_default()
    }

    /// What a "type or pick" field can offer, before narrowing.
    fn suggest_candidates(&self, field: SuggestField) -> Vec<suggest::SuggestRow> {
        if field.is_printer_pick() && self.printer_draft.printers.is_empty() {
            return vec![suggest::SuggestRow::new(self.t("find_printers"), FIND_PRINTERS_ROW)];
        }
        use suggest::SuggestRow;
        let lang = self.locale.language.clone();
        // `which`: who may be offered here (Order: customers; Buy: suppliers).
        let parties = |suppliers_first: bool, which: fn(&Customer) -> bool| {
            let mut v: Vec<&Customer> = self.customers.iter().filter(|c| c.active && which(c)).collect();
            if suppliers_first {
                v.sort_by_key(|c| !c.kind_label.to_lowercase().contains("supplier"));
            }
            v.into_iter()
                .map(|c| {
                    let sub = [c.kind_label.trim(), c.phone.trim()]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    SuggestRow::new(c.name.clone(), sub)
                })
                .collect::<Vec<_>>()
        };
        let units = || {
            let all = self
                .store
                .as_ref()
                .and_then(|s| s.list_units().ok())
                .unwrap_or_default();
            // Shop-enabled units only; still offer a unit already on the
            // product being edited so a disabled code stays editable.
            let editing = self
                .editing_product_id
                .as_ref()
                .and_then(|id| self.products.iter().find(|p| &p.id == id))
                .map(|p| p.unit_label.trim().to_ascii_lowercase())
                .filter(|u| !u.is_empty());
            let keep = |code: &str| {
                all.iter().any(|u| {
                    u.code == code
                        && (u.picker_enabled || editing.as_ref().is_some_and(|e| e == code))
                }) || (!code.is_empty() && all.iter().all(|u| u.code != code))
            };
            let mut v: Vec<SuggestRow> = all
                .iter()
                .filter(|u| u.picker_enabled || editing.as_ref().is_some_and(|e| e == &u.code))
                .map(|u| SuggestRow::new(u.code.clone(), u.name.clone()))
                .collect();
            // What the menu already uses comes first.
            let mut used: Vec<SuggestRow> = self
                .products
                .iter()
                .map(|p| p.unit_label.trim().to_string())
                .filter(|u| !u.is_empty() && keep(u))
                .map(|u| SuggestRow::new(u, ""))
                .collect();
            used.append(&mut v);
            used
        };
        match field {
            SuggestField::MoveTable | SuggestField::LineTable => {
                let current = self.selected_table_id.clone();
                self.tables
                    .iter()
                    .filter(|t| Some(&t.id) != current.as_ref())
                    .map(|t| {
                        let state = locale::t(&lang, t.floor_state.tile_key());
                        let sub = if t.area.is_empty() { state } else { format!("{} · {state}", t.area) };
                        SuggestRow::new(t.name.clone(), sub)
                    })
                    .collect()
            }
            SuggestField::TableArea => {
                let enabled: Vec<String> = self
                    .store
                    .as_ref()
                    .and_then(|s| s.list_picker_areas().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(_, on)| *on)
                    .map(|(n, _)| n)
                    .collect();
                let mut areas: Vec<String> = Vec::new();
                for t in &self.tables {
                    if !t.area.is_empty() && !areas.contains(&t.area)
                        && (enabled.is_empty() || enabled.iter().any(|e| e.eq_ignore_ascii_case(&t.area)))
                        {
                            areas.push(t.area.clone());
                        }
                }
                for a in enabled {
                    if !areas.iter().any(|x| x.eq_ignore_ascii_case(&a)) {
                        areas.push(a);
                    }
                }
                areas
                    .into_iter()
                    .map(|a| {
                        let n = self.tables.iter().filter(|t| t.area == a).count();
                        SuggestRow::new(a, format!("{n}"))
                    })
                    .collect()
            }
            SuggestField::MenuStation => self
                .store
                .as_ref()
                .and_then(|s| s.list_picker_stations().ok())
                .unwrap_or_else(|| self.stations.clone())
                .into_iter()
                .map(|st| SuggestRow::new(st.name.clone(), ""))
                .collect(),
            // All stations (incl. picker-off) — remove needs the full list.
            SuggestField::StationRemove | SuggestField::SettingsStationRemove => self
                .stations
                .iter()
                .map(|st| SuggestRow::new(st.name.clone(), ""))
                .collect(),
            // Order desk: stations already on unsent dishes show Don't use
            // (clear), others show Use. Unassigned dishes get a Don't use row
            // that holds them off this KOT (same as Hold on the line).
            SuggestField::KotStation => {
                let mut stations = self
                    .store
                    .as_ref()
                    .and_then(|s| s.list_picker_stations().ok())
                    .unwrap_or_else(|| self.stations.clone());
                // Person rights: only kitchens this signed-in user may use.
                if let Some(session) = self.session.as_ref() {
                    let feats = session.effective_features();
                    stations.retain(|s| feats.allows_kot_station(&s.id));
                }
                // ↑↓ print priority: listed ids first, then any new stations.
                if !self.kot_station_priority.is_empty() {
                    let mut ordered = Vec::with_capacity(stations.len());
                    for id in &self.kot_station_priority {
                        if let Some(i) = stations.iter().position(|s| &s.id == id) {
                            ordered.push(stations.remove(i));
                        }
                    }
                    ordered.append(&mut stations);
                    stations = ordered;
                }
                let mut counts: std::collections::HashMap<String, usize> =
                    std::collections::HashMap::new();
                let mut unassigned_n = 0usize;
                let mut unsent_n = 0usize;
                for line in self.cart.lines.iter().filter(|l| !l.is_sent() && !l.hold_send) {
                    unsent_n += 1;
                    let sid = line.kitchen_station_id(&self.products);
                    if sid.is_empty() {
                        unassigned_n += 1;
                    } else {
                        *counts.entry(sid.to_string()).or_default() += 1;
                    }
                }
                let use_l = self.t("use");
                let clear_l = self.t("dont_use");
                let mut rows = Vec::new();
                if unassigned_n > 0 {
                    rows.push(
                        SuggestRow::new(self.t("kot_unassigned"), format!("{unassigned_n}"))
                            .with_action(clear_l.clone()),
                    );
                }
                rows.extend(stations.into_iter().map(|st| {
                    let n = counts.get(&st.id).copied().unwrap_or(0);
                    // Ticked = this Send goes there — the same lines the Send
                    // button names. A remembered-but-unused kitchen used to
                    // show ticked while Send went elsewhere (2026-11-10).
                    // Nothing waiting to send: tick the kitchen the next dish
                    // will go to.
                    let selected = if unsent_n > 0 {
                        n > 0
                    } else {
                        self.kot_station_default == st.id
                    };
                    let sub = if n > 0 { format!("{n}") } else { String::new() };
                    if selected {
                        SuggestRow::new(st.name.clone(), sub).with_action(clear_l.clone())
                    } else {
                        SuggestRow::new(st.name.clone(), sub).with_action(use_l.clone())
                    }
                }));
                rows
            }
            // Team → selected person: every kitchen, checked = they may use it.
            SuggestField::TeamKotStations => {
                let use_l = self.t("use");
                let clear_l = self.t("dont_use");
                let feats = &self.draft_features;
                self.stations
                    .iter()
                    .map(|st| {
                        if feats.allows_kot_station(&st.id) {
                            SuggestRow::new(st.name.clone(), String::new())
                                .with_action(clear_l.clone())
                        } else {
                            SuggestRow::new(st.name.clone(), String::new())
                                .with_action(use_l.clone())
                        }
                    })
                    .collect()
            }
            SuggestField::MenuUnit | SuggestField::ConvFrom | SuggestField::ConvTo | SuggestField::BuyUnit => units(),
            SuggestField::MenuTax => self
                .store
                .as_ref()
                .and_then(|s| s.list_picker_tax_rates().ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|r| r.active)
                .map(|r| {
                    let pct = format!("{:.2}", r.bps as f64 / 100.0);
                    let pct = format!("{}%", pct.trim_end_matches('0').trim_end_matches('.'));
                    SuggestRow::new(r.name, pct)
                })
                .collect(),
            SuggestField::MenuGroup => self
                .products
                .iter()
                .filter(|p| !p.group_name.trim().is_empty())
                .map(|p| SuggestRow::new(p.group_name.trim(), ""))
                .collect(),
            // A restaurant buys raw material (and a few goods it resells) —
            // never its own dishes.
            SuggestField::BuyItem | SuggestField::InvItem => self
                .stock_items()
                .into_iter()
                .map(|p| {
                    let kind = locale::t(&lang, if p.is_raw() { "kind_raw" } else { "kind_resale" });
                    let unit = p.unit_label.trim();
                    let sub = format!(
                        "{kind} · {} {}{}",
                        p.stock_qty.max(0),
                        unit,
                        if unit.is_empty() { locale::t(&lang, "in_stock") } else { String::new() }
                    );
                    SuggestRow::new(p.name.clone(), sub.trim().to_string())
                })
                .collect(),
            SuggestField::BuySupplier => parties(true, Customer::can_be_supplier),
            SuggestField::CreditParty => parties(false, |_| true),
            SuggestField::TeamPick
            | SuggestField::TeamCopyHire
            | SuggestField::TeamCopyEdit => self
                .staff
                .iter()
                .filter(|m| m.active)
                .map(|m| {
                    // Value must be unique — bare display names can collide and
                    // rank() would drop duplicates, then pick the wrong person.
                    let login = m.login_id.trim();
                    let sub = if login.is_empty() {
                        m.name.clone()
                    } else {
                        format!("{} · {login}", m.name)
                    };
                    SuggestRow::new(m.lock_label_in(&self.locale.language), sub)
                })
                .collect(),
            // System printers found on this device (network address is typed).
            SuggestField::PrinterTarget => {
                let here = self.t("printers_heading");
                print_share::found_printers()
                    .into_iter()
                    .map(|name| SuggestRow::new(name, here.clone()))
                    .collect()
            }
            SuggestField::PrinterPlace => printer_place_choices(
                &self.stations,
                &self.printer_route_key,
                |k| self.t(k),
            )
            .into_iter()
            .map(|(_key, label, selected)| {
                // Title = place name (Bill / kitchen). Pick resolves the
                // route key from that label. ✓ marks the place being edited.
                let row = SuggestRow::new(label, String::new());
                if selected {
                    row.with_action("\u{2713}")
                } else {
                    row
                }
            })
            .collect(),
            SuggestField::PrinterAssign => printer_assign_suggest_rows(
                &self.printer_draft,
                self.printer_selected_id.as_deref(),
                |k| self.t(k),
            ),
            SuggestField::StationPrint => self
                .stations
                .iter()
                .map(|s| SuggestRow::new(s.name.clone(), s.name.clone()))
                .collect(),
            SuggestField::StationVps | SuggestField::BillPrinters => {
                station_virtual_printer_suggest_rows(
                    &self.printer_draft,
                    &self.printer_route_key,
                    |k| self.t(k),
                )
            }
            SuggestField::TestPrinters | SuggestField::KotTestPrinters => {
                test_printers_suggest_rows(
                    &self.printer_draft,
                    &self.test_printer_ids,
                    |k| self.t(k),
                )
            }
            // Every saved printer as `name · paper`; ✓ = the preview's.
            SuggestField::BillPreviewPaper | SuggestField::KotPreviewPaper => {
                let kot = field == SuggestField::KotPreviewPaper;
                ask_drivers(&self.printer_draft.printers);
                let active = self.preview_printer(kot).map(|p| p.id.clone());
                preview_paper_rows(&self.printer_draft.printers, active.as_deref(), |k| self.t(k))
                    .into_iter()
                    .map(|r| {
                        let row = SuggestRow::new(r.title, String::new());
                        if r.selected {
                            row.with_action("\u{2713}")
                        } else {
                            row
                        }
                    })
                    .collect()
            }
            SuggestField::BillPreviewSource => {
                let mut rows = vec![SuggestRow::new(
                    self.t("bill_preview_sample"),
                    "sample".to_string(),
                )];
                if let Some(store) = self.store.as_ref() {
                    if let Ok(orders) = store.list_running_orders() {
                        for order in orders.into_iter().take(12) {
                            let place = if order.table_id.trim().is_empty() {
                                order.id.chars().take(8).collect::<String>()
                            } else {
                                order.table_id.clone()
                            };
                            let n = order.live_lines().count();
                            rows.push(SuggestRow::new(
                                format!("{place} · {n}"),
                                format!("run:{}", order.id),
                            ));
                        }
                    }
                    for sale in self.recent_sales.iter().take(12) {
                        rows.push(SuggestRow::new(
                            format!("{} · {}", sale.bill_no(), sale.id),
                            format!("sale:{}", sale.id),
                        ));
                    }
                }
                rows
            }
            SuggestField::KotPreviewSource => {
                let mut rows = vec![SuggestRow::new(
                    self.t("kot_preview_sample"),
                    "sample".to_string(),
                )];
                if let Some(store) = self.store.as_ref()
                    && let Ok(tickets) = store.list_recent_kot_tickets(16) {
                        for (id, label) in tickets {
                            rows.push(SuggestRow::new(label, format!("kot:{id}")));
                        }
                    }
                rows
            }
            // Who took deliveries before, then the active staff.
            SuggestField::DeliveryBy => {
                let mut rows: Vec<SuggestRow> = self
                    .store
                    .as_ref()
                    .and_then(|s| s.delivery_people().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|n| SuggestRow::new(n, String::new()))
                    .collect();
                rows.extend(
                    self.staff
                        .iter()
                        .filter(|m| m.active)
                        .map(|m| SuggestRow::new(m.name.clone(), m.lock_label_in(&self.locale.language))),
                );
                rows
            }
            // Code to apply, country name beside it (typing either finds it).
            SuggestField::Country => fiscal::COUNTRY_PROFILES
                .iter()
                .map(|c| SuggestRow::new(c.code, c.name_en))
                .collect(),
            SuggestField::BranchSwitch => self
                .store
                .as_ref()
                .and_then(|s| s.list_branches().ok())
                .unwrap_or_default()
                .into_iter()
                .filter(|b| b.active)
                .map(|b| SuggestRow::new(b.name, b.code))
                .collect(),
            SuggestField::CustomerName => parties(false, Customer::can_be_customer),
            SuggestField::ResvTable => self
                .tables
                .iter()
                .map(|t| {
                    let state = locale::t(&lang, t.floor_state.tile_key());
                    let sub = if t.area.is_empty() {
                        state
                    } else {
                        format!("{} · {state}", t.area)
                    };
                    SuggestRow::new(t.name.clone(), sub)
                })
                .collect(),
            SuggestField::FloorWaiter => self
                .staff
                .iter()
                .filter(|m| m.active)
                .map(|m| SuggestRow::new(m.name.clone(), m.lock_label_in(&self.locale.language)))
                .collect(),
            SuggestField::BulkCat => self
                .categories
                .iter()
                .map(|c| SuggestRow::new(c.name.clone(), ""))
                .collect(),
            SuggestField::FloorColumns => {
                // Numbers only (1, 2, 3 …) — leave the field empty to fit the
                // screen. Widen to this area's table count (not every area).
                let area = self.floor_area_tab.as_str();
                let widest = self
                    .tables
                    .iter()
                    .filter(|t| t.area == area)
                    .count();
                let upto = widest.max(12).max(self.floor_columns.min(suggest::SUGGEST_LIMIT));
                (1..=upto)
                    .map(|n| SuggestRow::new(n.to_string(), String::new()))
                    .collect()
            }
        }
    }

    /// Open (or re-narrow) a field's list; closes every other picker.
    fn open_suggest(&mut self, field: SuggestField, query: &str) {
        self.dish_picker_open = false;
        self.category_picker_open = false;
        self.suggest_rows = suggest::rank(self.suggest_candidates(field), query);
        self.suggest_open = Some(field);
        self.suggest_rev = self.suggest_rev.wrapping_add(1);
    }

    /// Write Kitchen dropdown priority / multi-check / default into this
    /// device's books meta. Must be a **local** write — routing through
    /// Client `books_op` / LAN left the till's SQLite stale, so the next
    /// `reload_all` wiped the choice and Send KOT asked for a station again.
    fn persist_kot_station_prefs(&mut self) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let priority = self.kot_station_priority.join(",");
        let selected = self.kot_stations_selected.join(",");
        let default = self.kot_station_default.clone();
        if let Err(e) = (|| -> Result<(), String> {
            store.set_kot_station_priority_csv(&priority)?;
            store.set_kot_stations_selected_csv(&selected)?;
            store.set_kot_station_default(&default)?;
            Ok(())
        })() {
            self.status = e;
            return;
        }
        // Host: other tills learn the shop-wide priority / default on sync.
        if self.device_role.is_host() {
            net::publish_books(store);
        }
    }

    /// Check a station (multi-select): remember selection + default.
    /// Does **not** touch print priority — ↑↓ alone reorder the dropdown;
    /// appending here made a checkbox tap jump the row.
    fn select_kot_station(&mut self, station_id: &str) {
        let id = station_id.trim();
        if id.is_empty() || !self.stations.iter().any(|s| s.id == id) {
            return;
        }
        if !self.kot_stations_selected.iter().any(|s| s == id) {
            self.kot_stations_selected.push(id.to_string());
        }
        self.kot_station_default = id.to_string();
        self.persist_kot_station_prefs();
    }

    /// Uncheck a station (leave others checked). When it was the kitchen new
    /// dishes go to, new dishes now go nowhere until another is ticked —
    /// quietly promoting another station by print priority sent the next
    /// dish somewhere the waiter never picked.
    fn deselect_kot_station(&mut self, station_id: &str) {
        let id = station_id.trim();
        self.kot_stations_selected.retain(|s| s != id);
        if self.kot_station_default == id {
            self.kot_station_default.clear();
        }
        self.persist_kot_station_prefs();
    }

    /// The kitchen a new dish with no menu station goes to: the one last
    /// ticked in the Order dropdown, while the shop still has it and this
    /// person may send there; "" for none.
    fn remembered_kot_station(&self) -> String {
        let default = self.kot_station_default.trim().to_string();
        if default.is_empty() || !self.stations.iter().any(|s| s.id == default) {
            return String::new();
        }
        if let Some(session) = self.session.as_ref()
            && !session.effective_features().allows_kot_station(&default)
        {
            return String::new();
        }
        default
    }

    /// Put the remembered kitchen — the one the waiter last ticked — on
    /// desk punches that still have none (menu station, Hold, and a pick
    /// already made for that dish are left alone). Seated table lines keep
    /// whatever is on the order (including "" for no station) — filling them
    /// from the default after Don't use made the next Send print paper.
    /// Runs when a dish is added; Send itself never re-routes a dish.
    fn apply_remembered_kot_to_unassigned(&mut self) {
        let default = self.remembered_kot_station();
        if default.is_empty() {
            return;
        }
        let products = self.products.clone();
        let picked = &self.kot_line_station;
        for line in self
            .cart
            .lines
            .iter_mut()
            .filter(|l| !l.is_sent() && !l.hold_send)
        {
            if is_table_running_line(&line.running_line_id) {
                continue;
            }
            if picked.contains_key(&line.running_line_id) {
                continue;
            }
            if line.kitchen_station_id(&products).is_empty() {
                line.station_id = default.clone();
            }
        }
    }

    /// Where this Send goes: `(kitchen name, dish count)` for every unsent,
    /// unheld line, in print priority, with "Kitchen (no station)" for lines
    /// that have none. The Send button, the Kitchen dropdown face and its
    /// ticks all read this, and Send sends exactly these lines — one source,
    /// so the dropdown can no longer say one kitchen while Send uses another.
    fn kot_send_destinations(&self) -> Vec<(String, usize)> {
        let unassigned = self.t("kot_unassigned");
        pending_kot_destinations_ordered(
            &self.products,
            &self.stations,
            &self.cart.lines,
            &unassigned,
            &self.kot_station_priority,
        )
    }

    /// Hold unsent lines from the Order dropdown the way the line's own Hold
    /// does. The cart shows it at once; a dish seated on a table is also held
    /// on the order (`HoldLine`), so the next refresh keeps it held — a
    /// cart-only hold from the dropdown used to come back unheld and go out
    /// with the next Send. Lines are addressed by id: on the Server each
    /// table action reloads the cart, so indices do not survive the loop.
    fn hold_unsent_lines(&mut self, line_idxs: &[usize]) -> Result<(), String> {
        let mut seated: Vec<String> = Vec::new();
        for &i in line_idxs {
            if let Some(line) = self.cart.lines.get_mut(i) {
                if line.is_sent() {
                    continue;
                }
                line.hold_send = true;
                if is_table_running_line(&line.running_line_id) {
                    seated.push(line.running_line_id.clone());
                }
            }
        }
        for rid in seated {
            if let Acted::Sent = self.table_action(
                net::RunningAction::HoldLine {
                    line_id: rid.clone(),
                    held: true,
                },
                "",
                "Line held",
                phone::Follow::Refresh,
            )? {
                // Client: the Server holds it on the queued job; keep the
                // cart showing Held until the refresh brings the order back.
                if let Some(line) = self
                    .cart
                    .lines
                    .iter_mut()
                    .find(|l| l.running_line_id == rid)
                {
                    line.hold_send = true;
                }
            }
        }
        Ok(())
    }

    /// Same rule as `Store::station_gets_kot_paper`: no station → no slip
    /// while the shop has kitchens. Named kitchens still print on whatever
    /// device Settings → Printers maps for that route.
    fn station_gets_kot_paper(&self, station_id: &str) -> bool {
        !station_id.trim().is_empty() || self.stations.is_empty()
    }

    /// Remember a dropdown pick for a dish already seated on the table order
    /// (see [`Self::kot_line_station`]). Desk / counter lines live only in
    /// the cart, so they need no entry.
    fn remember_line_station(&mut self, running_line_id: &str, station_id: &str) {
        if is_table_running_line(running_line_id) {
            self.kot_line_station
                .insert(running_line_id.to_string(), station_id.to_string());
        }
    }

    /// Menu screen rows: indices into `products` matching the list search
    /// (all of them while it is empty). Search looks at the name, aliases /
    /// short codes, and dish group — same handles as the Order Add dishes
    /// window. Dishes whose *name* matches come first (exact, prefix, word,
    /// substring), then those matched only by an alias or group.
    fn menu_list_indices(&self) -> Vec<usize> {
        let q = self.menu_list_filter.trim();
        let unpriced_only = self.menu_unpriced_only;
        let candidates = self
            .products
            .iter()
            .enumerate()
            .filter(|(_, p)| !unpriced_only || p.price.0 == 0);
        if q.is_empty() {
            return candidates.map(|(i, _)| i).collect();
        }
        let mut ranked: Vec<(u8, usize)> = candidates
            .filter_map(|(i, p)| Some((menu_images::name_then_alias_rank(p, q)?, i)))
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        ranked.into_iter().map(|(_, i)| i).collect()
    }

    /// Dishes on the menu still at no price.
    fn unpriced_count(&self) -> usize {
        self.products.iter().filter(|p| p.price.0 == 0).count()
    }

    /// Categories that have at least one dish on the menu, in the shop's
    /// order — the order desk's chips (after All + Frequent).
    fn menu_categories(&self) -> Vec<domain::Category> {
        let mut cats: Vec<_> = self
            .categories
            .iter()
            .filter(|c| self.products.iter().any(|p| p.category_id == c.id))
            .cloned()
            .collect();
        cats.sort_by_key(|c| c.sort_order);
        cats.truncate(CATEGORY_CHIPS.len());
        cats
    }

    fn refresh_frequent_cache(&mut self) {
        let Some(store) = self.store.as_ref() else {
            self.frequent_ids.clear();
            self.frequent_days = 1;
            self.frequent_limit = 24;
            return;
        };
        let (days, limit) = store.frequent_config().unwrap_or((1, 24));
        self.frequent_days = days;
        self.frequent_limit = limit;
        self.frequent_ids = store
            .frequent_product_ids(days, limit)
            .unwrap_or_default();
    }

    /// The menu window's dish tiles: the picked category's dishes (all of
    /// them under "All items"), narrowed by what is typed — name, alias /
    /// short code, or dish group ("paneer" finds Paneer Tikka (Half) and
    /// (Full)). Best matches first: a short code typed exactly ("101") leads.
    /// Each size is an item of its own, so each is its own tile.
    /// Frequent ranks by recent completed sales (see Frequent config).
    fn visible_products(&self) -> Vec<Product> {
        self.visible_products_for(self.menu_category.as_deref())
    }

    /// Dish tiles for one menu category tab (or search across tabs when `q` is set).
    fn visible_products_for(&self, category: Option<&str>) -> Vec<Product> {
        let q = self.menu_filter.trim();
        let now = chrono::Local::now();
        if category == Some(MENU_FREQUENT) {
            let by_id: std::collections::HashMap<&str, &Product> =
                self.products.iter().map(|p| (p.id.as_str(), p)).collect();
            let mut out: Vec<Product> = self
                .frequent_ids
                .iter()
                .filter_map(|id| by_id.get(id.as_str()).copied())
                .filter(|p| {
                    let windows = p.schedule();
                    let vis: Vec<_> = windows.iter().filter(|w| w.price_paise.is_none()).collect();
                    vis.is_empty() || vis.iter().any(|w| w.contains(now))
                })
                .cloned()
                .collect();
            if !q.is_empty() {
                out.retain(|p| {
                    let aliases = p.aliases();
                    aliases.iter().any(|a| a.trim().eq_ignore_ascii_case(q))
                        || menu_images::match_rank(&p.name, q).is_some()
                        || (!p.group_name.is_empty()
                            && menu_images::match_rank(&p.group_name, q).is_some())
                        || aliases.iter().any(|a| menu_images::match_rank(a, q).is_some())
                });
            }
            return out;
        }
        // Added Item(s): dishes on this ticket (qty > 0), in cart order.
        if category == Some(MENU_ADDED) {
            let by_id: std::collections::HashMap<&str, &Product> =
                self.products.iter().map(|p| (p.id.as_str(), p)).collect();
            let mut seen = std::collections::HashSet::new();
            let mut out: Vec<Product> = Vec::new();
            for line in &self.cart.lines {
                let milli = if line.qty_milli > 0 {
                    line.qty_milli
                } else {
                    line.qty.saturating_mul(1000)
                };
                if milli <= 0 || !seen.insert(line.product_id.clone()) {
                    continue;
                }
                if let Some(p) = by_id.get(line.product_id.as_str()) {
                    out.push((*p).clone());
                }
            }
            if !q.is_empty() {
                out.retain(|p| {
                    let aliases = p.aliases();
                    aliases.iter().any(|a| a.trim().eq_ignore_ascii_case(q))
                        || menu_images::match_rank(&p.name, q).is_some()
                        || (!p.group_name.is_empty()
                            && menu_images::match_rank(&p.group_name, q).is_some())
                        || aliases.iter().any(|a| menu_images::match_rank(a, q).is_some())
                });
            }
            return out;
        }
        let in_category = |p: &&Product| match category {
            Some(cat) => p.category_id == cat,
            None => true,
        };
        // Schedule visibility (breakfast windows…); sold-out still dims.
        let on_menu_now = |p: &&Product| p.available_now(now) || !p.available;
        let base = self
            .products
            .iter()
            .filter(in_category)
            .filter(|p| {
                // Hide when outside visibility windows; keep sold-out for the
                // dimmed "Unavailable" face when they would otherwise show.
                let windows = p.schedule();
                let vis: Vec<_> = windows.iter().filter(|w| w.price_paise.is_none()).collect();
                if vis.is_empty() {
                    true
                } else {
                    vis.iter().any(|w| w.contains(now))
                }
            });
        let _ = on_menu_now;
        if q.is_empty() {
            return base.cloned().collect();
        }
        let mut ranked: Vec<(u8, &Product)> = base
            .filter_map(|p| Some((menu_images::name_then_alias_rank(p, q)?, p)))
            .collect();
        ranked.sort_by_key(|(rank, _)| *rank);
        ranked.into_iter().map(|(_, p)| p.clone()).collect()
    }

    /// Item lookup for the ops screens: exact name first, then unique-ish
    /// "contains" so sellers can type "chai" for "Masala Chai".
    /// What the restaurant buys and counts: raw materials first, then the
    /// menu items it resells (or already counts). Never its own dishes.
    fn stock_items(&self) -> Vec<Product> {
        let mut items = self.raw_materials.clone();
        items.extend(self.products.iter().filter(|p| p.is_bought()).cloned());
        items
    }

    /// The stock item this name means: an exact name / alias first, else a
    /// single partial match. `None` = nothing like it yet (a new raw
    /// material); an error when the name is ambiguous.
    fn find_stock_item(&self, name: &str) -> Result<Option<Product>, String> {
        let needle = name.trim();
        if needle.is_empty() {
            return Err("Type or pick the item first".into());
        }
        let items = self.stock_items();
        let exact: Vec<&Product> = items.iter().filter(|p| p.matches_label(needle)).collect();
        match exact.len() {
            1 => return Ok(Some(exact[0].clone())),
            n if n > 1 => {
                return Err(format!(
                    "More than one item is called \"{needle}\" — pick it from the list."
                ));
            }
            _ => {}
        }
        Ok(None)
    }

    fn refresh_inventory_text(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let mut lines = store.ops_panel_text().unwrap_or_default();
        let movements = store.list_stock_movements(12)?;
        if !movements.is_empty() {
            lines.push('\n');
            lines.push_str(&format!("{}:", self.t("recent_changes")));
            lines.push('\n');
            for m in &movements {
                let when = m.created_at.get(11..16).unwrap_or("");
                let sign = if m.delta_qty >= 0 { "+" } else { "" };
                let note = if m.note.trim().is_empty() {
                    String::new()
                } else {
                    format!(" · {}", m.note.trim())
                };
                lines.push_str(&format!(
                    "{when}  {}  {sign}{}{note}\n",
                    m.product_name, m.delta_qty
                ));
            }
        }
        self.ops_panel_text = lines;
        Ok(())
    }

    /// Today's cash-up, with the last recorded close underneath it so the owner
    /// can tell a fresh day from one already signed off.
    fn refresh_day_close_text(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let mut text = store.day_close_summary()?;
        match store.last_day_close_at()? {
            Some(at) => {
                let shown = at[..at.len().min(19)].replace('T', " ");
                text.push_str(&format!("\nLast recorded close: {shown}\n"));
            }
            None => text.push_str("\nNo day close recorded yet.\n"),
        }
        self.day_close_text = text;
        Ok(())
    }

    /// Books home: money in/out, AR/AP, cash vs bank (not sales-only day close).
    /// Its cards only: it once also wrote its text over Close day's report,
    /// which then showed "Today — books at a glance" (and Copy copied it).
    fn refresh_books_overview(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let o = store.books_overview()?;
        self.till_balance_label = store
            .till_balance_paise()
            .map(|v| self.money(Money(v)))
            .unwrap_or_default();
        self.books_cards = Some(o);
        Ok(())
    }

    /// Floor ops strip (open calls / waitlist) — separate from Inventory body.
    fn refresh_floor_ops_text(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        self.floor_ops_text = store.ops_panel_text().unwrap_or_default();
        Ok(())
    }

    /// Align Reports day lens with shop business-day default (view can still override).
    fn sync_report_day_lens_from_shop(&mut self) {
        let mode = self
            .store
            .as_ref()
            .and_then(|s| s.business_day_mode().ok())
            .unwrap_or(business_day::BusinessDayMode::UntilDayClose);
        self.report_day_lens = ReportDayLens::from_shop_mode(mode);
    }

    /// Load the bank-books body for [`Self::books_report_kind`] into `reports_text`.
    fn load_books_report(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let lens = self.report_day_lens;
        self.reports_text = match self.books_report_kind {
            BooksReportKind::Today => store.books_report_today_for_mode(lens.as_mode())?,
            BooksReportKind::Month => store.books_report_text("month")?,
            BooksReportKind::Aging => store.outstanding_pack_text()?,
            BooksReportKind::BalanceSheet => store.balance_sheet_text()?,
        };
        Ok(())
    }

    /// Reports screen body (bank books / day reports).
    fn refresh_reports_facet(&mut self) -> Result<(), String> {
        self.load_books_report()
    }

    fn refresh_branches_text(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or("Storage not ready")?;
        let org = store.org_name()?;
        let branches = store.list_branches()?;
        let active_id = store.active_branch_id()?;
        // Each branch is its own restaurant (vision §5): the rows are these books
        // and other branches' imported day snapshots. Data only — what the
        // list is belongs in the heading's ℹ (docs/DESIGN.md), not in a line here.
        let mut lines = vec![format!("Business: {org}"), String::new()];
        for b in &branches {
            let marker = if b.id == active_id { "●" } else { "○" };
            let state = if b.is_this_device || b.id == active_id {
                "selling from this device".to_string()
            } else if b.last_sync_at.trim().is_empty() {
                "no snapshot imported yet".to_string()
            } else {
                format!(
                    "snapshot {}",
                    &b.last_sync_at[..b.last_sync_at.len().min(16)]
                )
            };
            lines.push(format!("  {marker} {} · {state}", b.label()));
        }
        self.branches_text = lines.join("\n");
        Ok(())
    }

    /// Rebuild the category picker for what is typed in the Category field:
    /// the typed name as a new category (unless one already has that name),
    /// then the owner's categories. A blank field lists them all.
    fn refresh_category_picks(&mut self, query: &str) {
        let query = query.trim();
        let mut picks = Vec::new();
        let exact = self.categories.iter().any(|c| c.is_called(query));
        if !query.is_empty() && !exact {
            picks.push(CategoryPick::New(query.to_string()));
        }
        let mut mine: Vec<(u8, &str, &str)> = self
            .categories
            .iter()
            .filter_map(|c| {
                let rank = if query.is_empty() {
                    Some(0)
                } else {
                    menu_images::match_rank(&c.name, query).or_else(|| {
                        c.aliases()
                            .iter()
                            .filter_map(|a| menu_images::match_rank(a, query))
                            .min()
                    })
                };
                rank.map(|r| (r, c.name.as_str(), c.id.as_str()))
            })
            .collect();
        mine.sort();
        let mine: Vec<CategoryPick> = mine
            .into_iter()
            .map(|(_, _, id)| CategoryPick::Mine(id.to_string()))
            .collect();
        picks.extend(mine);
        self.category_picks = picks;
        self.category_picks_rev = self.category_picks_rev.wrapping_add(1);
    }

    /// Rebuild the item picker's rows for what is typed in the name field:
    /// your own name first (when something is typed), then matching items
    /// already on your menu.
    /// Rebuild the food photo grid for a search and the chosen category.
    fn refresh_food_photos(&mut self, query: &str) {
        let lang = self.locale.language.clone();
        let label = |folder: &str| {
            food_photos::category_key(folder)
                .map(|key| locale::t(&lang, key))
                .unwrap_or_default()
        };
        self.food_photo_hits = food_photos::search(query, self.food_photo_cat, &label);
        self.food_photo_rev = self.food_photo_rev.wrapping_add(1);
    }

    fn refresh_dish_picks(&mut self, query: &str) {
        let query = query.trim();
        let mut picks = Vec::new();
        if !query.is_empty() {
            picks.push(DishPick::Own(query.to_string()));
            let mut menu: Vec<(u8, &str, &str)> = self
                .products
                .iter()
                .filter_map(|p| {
                    // Names and the owner's aliases are search handles only —
                    // a hit offers the item; identity stays its UUID.
                    let aliases = p.aliases();
                    std::iter::once(p.name.as_str())
                        .chain(std::iter::once(p.group_name.as_str()).filter(|g| !g.is_empty()))
                        .chain(aliases.iter().map(String::as_str))
                        .filter_map(|text| menu_images::match_rank(text, query))
                        .min()
                        .map(|r| (r, p.name.as_str(), p.id.as_str()))
                })
                .collect();
            menu.sort();
            let menu: Vec<DishPick> = menu
                .into_iter()
                .map(|(_, _, id)| DishPick::Menu(id.to_string()))
                .collect();
            picks.extend(menu);
        }
        self.dish_picks = picks;
        self.dish_picks_rev = self.dish_picks_rev.wrapping_add(1);
    }

    /// The open shop was removed, or its setup wiped: nothing of it stays in
    /// memory — not its cart or sign-in (`reset_for_other_books`), and not
    /// its name or logo, which the header went on showing over the list of
    /// the shops that are left.
    fn forget_open_shop(&mut self) {
        self.reset_for_other_books();
        self.venue_title.clear();
        self.venue_icon_key = None;
        self.draft_venue_icon_path = None;
    }

    fn display_venue_title(&self) -> String {
        let t = self.venue_title.trim();
        if t.is_empty() {
            "Your shop".into()
        } else {
            t.to_string()
        }
    }

    /// Owner-chosen in-app mark only. Never falls back to the Kumkaj package icon.
    fn venue_icon_path(&self) -> Option<PathBuf> {
        match self.venue_icon_key.as_deref() {
            Some(key) if key.starts_with("custom:") => {
                let file = &key["custom:".len()..];
                self.store
                    .as_ref()
                    .and_then(|s| s.brand_images_dir().ok())
                    .map(|d| d.join(file))
                    .filter(|p| p.is_file())
            }
            _ => None,
        }
    }

    fn actor(&self) -> Result<StaffMember, String> {
        self.session
            .clone()
            .ok_or_else(|| "Unlock with PIN first".to_string())
    }

    /// Load this signed-in user's amount-visibility prefs (global across screens).
    fn reload_amount_visibility(&mut self) {
        let Some(store) = self.store.as_ref() else {
            return;
        };
        let Some(user) = self.session.as_ref().map(lan_key) else {
            self.snack_secs = SnackKind::DEFAULT_SECS;
            return;
        };
        self.amounts_screen_hidden = store.amounts_screen_hidden(&user).unwrap_or(false);
        self.amount_keys_hidden =
            parse_amount_keys_hidden(store.amount_keys_hidden_csv(&user).ok().flatten().as_deref());
        self.amount_keys_peek =
            parse_amount_keys_hidden(store.amount_keys_peek_csv(&user).ok().flatten().as_deref());
        self.snack_secs = store
            .snack_secs(&user)
            .unwrap_or(SnackKind::DEFAULT_SECS);
    }

    /// Unlock brings each person back to the nav item they last had
    /// selected on this device (owner, 2026-11-15). Written only when it
    /// changes, and never while a worker holds the books (the write would
    /// wait on it — a freeze); the next paint writes it then.
    fn remember_nav_tab(&mut self, tab: Option<NavTab>) {
        let Some(tab) = tab.filter(|t| *t != NavTab::Lock) else {
            return;
        };
        let Some(user) = self.session.as_ref().map(lan_key) else {
            return;
        };
        if self
            .last_nav_saved
            .as_ref()
            .is_some_and(|(u, t)| *u == user && *t == tab)
        {
            return;
        }
        if heavy_books_job() || client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let Some(store) = self.store.as_ref() else {
            return;
        };
        if store.set_last_nav_key(&user, nav_tab_key(tab)).is_ok() {
            self.last_nav_saved = Some((user, tab));
        }
    }

    /// The Language & currency card: the language and currency in use now,
    /// labelled in that language (`Language: हिन्दी (Hindi)` …).
    fn locale_card_line(&self) -> String {
        let lang = locale::language_by_code(&self.locale.language)
            .map(|l| format!("{} ({})", l.native_name, l.name_en))
            .unwrap_or_else(|| self.locale.language.clone());
        let cur = locale::currency_by_code(&self.locale.currency)
            .map(|c| format!("{} {} — {}", c.symbol, c.code, c.name_en))
            .unwrap_or_else(|| self.locale.currency.clone());
        format!(
            "{}: {}\n{}: {}",
            self.t("language"),
            lang,
            self.t("currency"),
            cur
        )
    }

    fn money(&self, m: Money) -> String {
        m.format_localized(&self.locale.currency, &self.fiscal)
    }

    /// Required Size / Crust (etc.) must be picked before Send KOT or pay.
    fn require_cart_modifiers(&self) -> Result<(), String> {
        let products = &self.products;
        let missing = self.cart.missing_required_modifiers(|id| {
            products
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.modifier_groups())
                .unwrap_or_default()
        });
        if missing.is_empty() {
            Ok(())
        } else {
            Err(missing.join(" · "))
        }
    }

    /// Decimal mark the seller's country writes money with. Edit fields are
    /// filled with it; parsing accepts either mark regardless.
    fn decimal_sep(&self) -> &str {
        self.fiscal.decimal_sep()
    }

    /// Tax portion of the open cart at the shop's pricing mode (extracted
    /// under Tax inside price; added on top under Tax added at till).
    fn cart_tax_estimate_paise(&self) -> i64 {
        let pricing = self.fiscal.tax_pricing;
        self.cart
            .lines
            .iter()
            .map(|line| {
                let bps = self
                    .products
                    .iter()
                    .find(|p| p.id == line.product_id)
                    .map(|p| p.tax_bps)
                    .unwrap_or(0);
                fiscal::tax_on_amount(line.applied_total().paise(), bps, pricing)
            })
            .sum()
    }

    /// One line under the totals strip: tax added at till changes pay; tax
    /// inside price shows the GST already inside the total. Numbers only —
    /// no advice on the till (owner, 2026-11-14: the "No GST rate on these
    /// dishes — on Menu set Tax rate…" line was clustered text; how tax
    /// rates work is in the ℹ of Settings → Country & tax). Empty when
    /// [`Store::show_tax_chrome`] is off (every shop's default) or when no
    /// dish carries a rate.
    fn cart_tax_estimate_line(&self) -> String {
        let show_tax = self
            .store
            .as_ref()
            .and_then(|s| s.show_tax_chrome().ok())
            .unwrap_or(false);
        if !show_tax {
            return " ".to_string();
        }
        let tax = self.cart_tax_estimate_paise();
        let service = self.fiscal.service_on(self.cart.line_sum().paise());
        let inside = self.fiscal.tax_pricing.is_inside_price();
        if tax <= 0 && service <= 0 {
            return " ".to_string();
        }
        if inside {
            let total = self.cart.rounded_total().paise();
            let taxable = fiscal::net_of_tax(total, tax, TaxPricing::InsidePrice);
            let mut parts = vec![
                format!(
                    "{} {} · {} {}",
                    self.t("taxable_value"),
                    self.money(Money(taxable)),
                    self.fiscal.tax_label(),
                    self.money(Money(tax))
                ),
                self.t("gst_inside_price_note")
                    .replace("{tax}", self.fiscal.tax_label()),
            ];
            if service > 0 {
                parts.push(format!("+ Service {}", self.money(Money(service))));
            }
            return parts.join(" · ");
        }
        let mut parts = Vec::new();
        if tax > 0 {
            parts.push(format!("+ {} {}", self.fiscal.tax_label(), self.money(Money(tax))));
        }
        if service > 0 {
            parts.push(format!("+ Service {}", self.money(Money(service))));
        }
        format!(
            "{} · pay {}",
            parts.join(" "),
            self.money(Money(self.cart.rounded_total().paise() + tax + service))
        )
    }

    /// This till sends the bill on WhatsApp on Take payment: its last
    /// choice, kept on this device (on until someone unticks it).
    fn till_wa_on(&self) -> bool {
        self.store.as_ref().is_none_or(|s| s.till_whatsapp_bill())
    }

    /// This till sends the bill as an SMS on Take payment: its last choice,
    /// kept on this device (off until someone ticks it).
    fn till_sms_on(&self) -> bool {
        self.store.as_ref().is_some_and(|s| s.till_sms_bill())
    }

    fn t(&self, key: &str) -> String {
        let tmpl = entity_template::resolve(&self.entity_template_id);
        locale::t_overlay(&self.locale.language, key, tmpl.label_overrides)
    }

    /// A status or error message as this person reads it, with the English
    /// it was written in (`locale::shown_message`).
    fn shown(&self, msg: &str) -> locale::Shown {
        locale::shown_message(&self.locale.language, msg)
    }

    /// Order's saved-customer list: indexes into `customers` of the parties
    /// that can be a bill's customer (never a supplier-only one).
    pub(crate) fn till_customer_rows(&self) -> Vec<usize> {
        self.customers
            .iter()
            .enumerate()
            .filter(|(_, c)| c.can_be_customer())
            .map(|(i, _)| i)
            .collect()
    }

    /// Whether a customer picked on `picked_on` (`None` = the counter) is
    /// still the bill's on `now`: the same table, or the counter order the
    /// till just seated on `now` (`seated`), which is the same order.
    fn customer_follows_bill(
        picked_on: &Option<String>,
        now: &Option<String>,
        seated: &Option<String>,
    ) -> bool {
        picked_on == now || (picked_on.is_none() && now.is_some() && seated == now)
    }

    /// The desk moved on to another bill, from `was` to `now` (each: its
    /// table, its parked draft, whether the cart is empty): another table
    /// or draft, or the cart emptied (paid, parked, Next order). Returns
    /// (bill changed, typed customer name and phone to be cleared): what
    /// was typed is the old bill's, except on the counter order the till
    /// just seated on `now`'s table (`seated`), which is the same order.
    fn desk_bill_moved(
        was: Option<&(Option<String>, Option<String>, bool)>,
        now: &(Option<String>, Option<String>, bool),
        seated: &Option<String>,
    ) -> (bool, bool) {
        let changed = was.is_some_and(|was| was.0 != now.0 || was.1 != now.1 || (!was.2 && now.2));
        let same_order = seated.is_some() && *seated == now.0 && !now.2;
        (changed, changed && !same_order)
    }

    /// Reset the order desk for the next order: empty cart, no table or
    /// customer attached. Called after a bill is paid / a KOT is sent.
    /// "Next order (clear desk)": a counter order with dishes on it is not
    /// paid (a paid one leaves the desk by itself), so it is parked in
    /// Drafts, never thrown away. The button wiped it with no word: at a
    /// shop test an order whose KOT had gone nowhere vanished this way,
    /// with no KOT, no sale and no draft. A table's dishes are on its
    /// order already, so that desk just clears. What to say, if anything;
    /// an Err leaves the desk as it was.
    fn next_order_keeping_unpaid(&mut self) -> Result<Option<String>, String> {
        let kept = if self.selected_table_id.is_none() && !self.cart.lines.is_empty() {
            self.park_counter_desk()?;
            Some(self.t("drafts_parked"))
        } else {
            None
        };
        self.clear_order_desk();
        Ok(kept)
    }

    fn clear_order_desk(&mut self) {
        self.cart.clear();
        self.drop_till_redeem();
        self.pay_choice = PayChoice::Cash;
        self.open_cart_line = None;
        self.selected_table_id = None;
        self.selected_customer_id = None;
        self.order_seated_onto = None;
        self.split_mode = false;
        self.split_pick.clear();
    }

    /// Let `who` in, or lock the till (`None`) — the one place `session`
    /// changes, so every unlock, lock and shop switch ends what was waiting
    /// on the lock screen: a cloud sign-in still on its way is dropped when
    /// it answers (`lock_epoch`), the typed cloud password is emptied, and a
    /// lock drops a sign-in held for the Owner's PIN. Unlocks go through
    /// [`Self::unlock`], which links or drops that held sign-in.
    fn set_session(&mut self, who: Option<StaffMember>) {
        // Save the outgoing person's unfinished counter order first.
        self.persist_counter_wip();
        // The desk is theirs: once their order is saved under them, the next
        // person starts with an empty one. It stayed on the desk after Lock,
        // and the next person saw it with its customer, discount and redeem,
        // and could charge it under their own name, while the first got it
        // back again at their next unlock (found 2026-12-29). Shop device
        // only: an extra till keeps no saved order, so its desk stays.
        let leaving = self
            .session
            .as_ref()
            .is_some_and(|s| who.as_ref().is_none_or(|w| w.id != s.id));
        if leaving && self.device_role == DeviceRole::Server {
            self.clear_order_desk();
            self.active_counter_draft_id = None;
        }
        if who.is_none() {
            self.pending_cloud_link = None;
            // A password shown for typing is hidden again for the next person.
            passwords_shown().lock().unwrap().clear();
        }
        self.session = who;
        self.lock_epoch = self.lock_epoch.wrapping_add(1);
        self.lock_cloud_password_stale = true;
    }

    /// `who` was let in. `by_own_pin`: they typed their own PIN here
    /// (first-run Owner setup and the new Owner PIN after a reset count) —
    /// not a login, an emergency PIN or login, or the cloud's own account.
    /// A cloud sign-in held for the Owner's PIN leaves memory either way; it
    /// is handed back to be linked only for the Owner's own PIN, on the shop
    /// device, for the shop it was made for, within ten minutes.
    fn unlock(&mut self, who: StaffMember, by_own_pin: bool) -> Option<PendingCloudLink> {
        let held = self.pending_cloud_link.take();
        let owner_pin = by_own_pin && who.is_owner();
        self.set_session(Some(who));
        self.restore_counter_wip();
        let open = self.store.as_ref().map(|s| s.db_path().to_path_buf());
        held.filter(|link| {
            owner_pin
                && self.device_role != DeviceRole::Client
                && open.as_deref() == Some(link.books.as_path())
                && link.at.elapsed() < HELD_CLOUD_SIGN_IN_TTL
        })
    }

    /// A cloud sign-in made at this locked till and held for the Owner's
    /// PIN (`LockSignIn::WaitForOwnerPin`), while the PIN may still link it:
    /// the line the lock screen shows in place of the sign-in buttons, so
    /// the person sees that the sign-in worked and what is left — the
    /// Owner's PIN once, after which this account opens the shop by itself.
    /// Before 2026-12-22 the only trace was the small line under Unlock
    /// (an Info toast is not shown while locked): on a phone, back from the
    /// browser, the screen looked as if nothing had happened.
    fn held_cloud_sign_in_line(&self) -> Option<String> {
        let link = self.pending_cloud_link.as_ref()?;
        if link.at.elapsed() >= HELD_CLOUD_SIGN_IN_TTL
            || self.session.is_some()
            || self.device_role == DeviceRole::Client
        {
            return None;
        }
        let open = self.store.as_ref().map(|s| s.db_path().to_path_buf());
        if open.as_deref() != Some(link.books.as_path()) {
            return None;
        }
        let who = self.t("cloud_signed_in_as").replace("{user}", &link.bootstrap.me.username);
        Some(format!("{who} — {}", self.t("enter_owner_passcode")))
    }

    /// Cancel on the lock screen while a sign-in is held for the Owner's
    /// PIN: it is dropped (nothing was saved). True when there was one.
    fn drop_held_cloud_sign_in(&mut self) -> bool {
        self.pending_cloud_link.take().is_some()
    }

    /// Continue was tapped on the lock screen (request `seq`): the ticket its
    /// answer must still match. `None` with no books open.
    fn start_cloud_sign_in(&mut self, seq: u64) -> Option<CloudSignInTicket> {
        let books = self.store.as_ref()?.db_path().to_path_buf();
        let ticket = CloudSignInTicket { books, seq, lock_epoch: self.lock_epoch };
        self.cloud_sign_in = Some(ticket.clone());
        Some(ticket)
    }

    /// Cancel: the sign-in on its way counts for nothing, and its password
    /// goes.
    fn cancel_cloud_sign_in(&mut self) {
        self.cloud_sign_in = None;
        self.lock_cloud_password_stale = true;
    }

    /// Cancel has something to drop: a request is still waited for
    /// (`waiting`), or a sign-in's ticket is outstanding — its answer may
    /// already be here (the wait is 0) while the screen still shows Cancel.
    fn cloud_cancel_has_work(&self, waiting: bool) -> bool {
        waiting || self.cloud_sign_in.is_some()
    }

    /// What Cancel does before the UI paints (`abandon_cloud_auth`): stop
    /// waiting for the in-flight request, clear its progress line, and drop
    /// the ticket / typed password. True when Cancel had work; false is a
    /// no-op. Tested without a Makepad `Cx` (W9).
    fn abandon_cloud_auth_work(&mut self) -> bool {
        if !self.cloud_cancel_has_work(cloud_auth_busy()) {
            return false;
        }
        cloud_auth_waiting().store(0, std::sync::atomic::Ordering::SeqCst);
        cloud_auth_progress().lock().unwrap().clear();
        self.cancel_cloud_sign_in();
        true
    }

    /// Settings → Khaynjo account → **Sign out**, by the Owner on the shop
    /// device (`cloud_auth::may_sign_out`). On this device, for the open
    /// shop: the session kept beside its books goes, so no sync round sends
    /// or fetches again; the shop's link to the account goes, so that
    /// account no longer opens the shop from the Lock screen; a sign-in
    /// still on its way counts for nothing (Cancel's work) and the typed
    /// fields empty; the loop stops following the shop and its sync line
    /// goes. Nothing in the cloud changes: the shop's copy stays under the
    /// account, and the Owner signing in again links it again. Tested
    /// without a Makepad `Cx`.
    fn sign_out_cloud_on_this_device(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let books = store.db_path().to_path_buf();
        let signed_in = cloud_auth::load_session(&books).is_some();
        let linked = store
            .cloud_firebase_uid()
            .ok()
            .flatten()
            .is_some_and(|uid| !uid.trim().is_empty());
        let owner = self.session.as_ref().is_some_and(StaffMember::is_owner);
        let client =
            self.device_role == DeviceRole::Client || local_servers::is_client_books(&books);
        if !cloud_auth::may_sign_out(client, owner, signed_in, linked) {
            return Err(self.t(if client {
                "cloud_sign_out_shop_device"
            } else if !owner {
                "cloud_sign_out_owner_only"
            } else {
                "cloud_sign_out_nothing"
            }));
        }
        // The session first: from here no round can send or fetch.
        cloud_auth::clear_session(&books);
        store.clear_cloud_account_meta()?;
        self.abandon_cloud_auth_work();
        self.pending_cloud_link = None;
        self.lock_cloud_fields_stale = true;
        stop_cloud_sync_for(&books);
        Ok(())
    }

    /// What a cloud sign-in may do for the open shop (`cloud_auth::lock_sign_in`),
    /// from who is unlocked here, the shop's link, what the books remember
    /// of its cloud owner, and the account's own list of cloud shops. Also
    /// the books it was decided for. Tested without a Makepad `Cx`.
    fn cloud_sign_in_verdict(
        &self,
        bootstrap: &cloud_api::CloudBootstrap,
    ) -> Result<(cloud_auth::LockSignIn, PathBuf), String> {
        if self.pin_reset_required {
            return Err("Owner must set a new PIN first".into());
        }
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let books = store.db_path().to_path_buf();
        let linked = store.cloud_firebase_uid().ok().flatten().unwrap_or_default();
        let owner_unlocked = self.session.as_ref().is_some_and(|m| m.is_owner());
        let uid = bootstrap.session.local_id.trim();
        let books_id = store.books_id().unwrap_or_default();
        let account_owns = !books_id.trim().is_empty()
            && bootstrap
                .shops
                .as_ref()
                .is_some_and(|list| list.iter().any(|s| s.books_id.trim() == books_id.trim()));
        let other_owner = store.cloud_refused(uid).unwrap_or(false)
            || store
                .cloud_owner()
                .ok()
                .flatten()
                .is_some_and(|(owner, _)| !uid.is_empty() && owner.trim() != uid);
        let is_client = self.device_role == DeviceRole::Client || local_servers::is_client_books(&books);
        Ok((
            cloud_auth::lock_sign_in(
                is_client,
                &linked,
                uid,
                owner_unlocked,
                cloud_auth::ShopOwnership {
                    account_owns,
                    other_owner,
                    free: bootstrap.claim.as_deref() == Some("free"),
                    kept_for_you: bootstrap.claim.as_deref() == Some("kept_for_you"),
                },
            ),
            books,
        ))
    }

    /// The words for `LockSignIn::OtherAccountsShop`, in the till's
    /// language: whose shop this is (when the books know), that nothing
    /// changed, and which buttons lead to the signed-in account's own shop.
    fn other_accounts_shop_line(&self, bootstrap: &cloud_api::CloudBootstrap) -> String {
        let user = bootstrap
            .me
            .email
            .clone()
            .or_else(|| bootstrap.session.email.clone())
            .filter(|e| !e.trim().is_empty())
            .unwrap_or_else(|| bootstrap.me.username.clone());
        let store = self.store.as_ref();
        let owner = store
            .and_then(|s| s.cloud_owner().ok().flatten())
            .and_then(|(_, email)| email)
            .or_else(|| {
                // Linked to another account: that account's email.
                store
                    .filter(|s| {
                        s.cloud_firebase_uid().ok().flatten().is_some_and(|l| {
                            !l.trim().is_empty() && l.trim() != bootstrap.session.local_id.trim()
                        })
                    })
                    .and_then(|s| s.cloud_email().ok().flatten())
            })
            .filter(|e| !e.trim().is_empty() && e.trim() != user.trim());
        let owner = owner.unwrap_or_else(|| self.t("cloud_another_account"));
        self.t(cloud_auth::KEY_OTHER_ACCOUNTS_SHOP)
            .replace("{owner}", &owner)
            .replace("{user}", &user)
            .replace("{back}", &self.t("back"))
            .replace("{create}", &self.t("create_new_server"))
            .replace("{restore}", &self.t("setup_cloud_restore"))
    }

    /// The words for `LockSignIn::RestoreDeletedFirst`: the shop was on an
    /// account this person deleted, kept for them; restore it on the
    /// website, then sign in here again.
    fn restore_deleted_first_line(&self, bootstrap: &cloud_api::CloudBootstrap) -> String {
        let user = bootstrap
            .me
            .email
            .clone()
            .or_else(|| bootstrap.session.email.clone())
            .filter(|e| !e.trim().is_empty())
            .unwrap_or_else(|| bootstrap.me.username.clone());
        self.t(cloud_auth::KEY_RESTORE_DELETED_FIRST)
            .replace("{user}", &user)
            .replace("{button}", &self.t("cloud_delete_or_restore"))
    }

    /// Sign-in `ticket` was answered. Whatever the answer, the typed password
    /// goes. True only when the answer may still be decided: it is the
    /// sign-in the screen waits for (the latest, not cancelled, not decided
    /// yet), its books are the open books, and nobody was let in and the
    /// till did not lock since it started.
    fn take_cloud_sign_in(&mut self, ticket: &CloudSignInTicket) -> bool {
        self.lock_cloud_password_stale = true;
        if self.cloud_sign_in.as_ref() != Some(ticket) {
            return false;
        }
        self.cloud_sign_in = None;
        ticket.lock_epoch == self.lock_epoch
            && self
                .store
                .as_ref()
                .is_some_and(|s| s.db_path() == ticket.books.as_path())
    }

    /// Another shop's books were just opened on this install. Drop everything
    /// that belonged to the previous shop and lived only in memory: who was
    /// signed in, the order being punched, the table / customer / bill that
    /// was picked, the open Settings section, texts worked out from its
    /// figures. The lists themselves come from the new books (`reload_all`).
    ///
    /// Ids are per books file, so a cart line or a picked table carried over
    /// would point at nothing — or at another dish — in the shop now open.
    /// The wrong-PIN wait is kept: switching shops is not a way around it.
    fn reset_for_other_books(&mut self) {
        self.cloud_sign_in = None;
        self.lock_cloud_fields_stale = true;
        // Also drops a sign-in held for the Owner's PIN and ends one on its
        // way (`set_session`).
        self.set_session(None);
        self.lock_staff_id = None;
        self.lock_as_owner = true;
        self.pin_buffer.clear();
        self.pin_visible = false;
        self.clear_team_edit_selection();
        self.clear_order_desk();
        self.amend_cart.clear();
        self.amend_pay = PayMethod::Cash;
        self.sale_revisions.clear();
        // One blank Cash way, as at start. Cleared to nothing, a new or
        // switched-to shop showed no Cash / UPI chips under Expense and its
        // first Save failed with "The ways add up to 0.00" (2026-12-28).
        self.pay_parts = vec![PayPart::default()];
        self.pending_loyalty_points = 0;
        self.pending_wallet_paise = 0;
        self.pending_voucher_code.clear();
        self.pending_voucher_paise = 0;
        self.active_counter_draft_id = None;
        self.counter_drafts_rows.clear();
        self.floor_focus_table_id = None;
        self.floor_waiter_filter.clear();
        self.floor_area_tab.clear();
        self.picking_table = false;
        self.picking_from_table_id = None;
        self.line_action = None;
        self.move_panel_open = false;
        self.discount_panel_open = false;
        self.kot_line_station.clear();
        self.kot_heads.clear();
        self.open_kots.clear();
        self.selected_sale_id = None;
        self.selected_expense_id = None;
        self.attach_pick = None;
        self.undo_sale_id = None;
        self.undo_snack_text.clear();
        self.snack_text.clear();
        self.last_receipt.clear();
        self.editing_product_id = None;
        self.form_category_id = None;
        self.form_category_label.clear();
        self.category_photo_id = None;
        self.menu_category = None;
        self.menu_filter.clear();
        self.menu_list_filter.clear();
        self.dish_picker_open = false;
        self.dish_picks.clear();
        self.food_photos_open = false;
        self.category_picker_open = false;
        self.category_picks.clear();
        self.menu_pick_open = false;
        self.printer_selected_id = None;
        self.bill_preview_printer = None;
        self.kot_preview_printer = None;
        self.virtual_printer_sel = None;
        self.test_printer_ids.clear();
        self.settings_panel = None;
        self.settings_panel_after_go = None;
        self.nav_tab_after_unlock = None;
        self.last_nav_saved = None;
        self.suggest_open = None;
        self.suggest_rows.clear();
        self.day_close_text.clear();
        self.reports_text.clear();
        self.books_cards = None;
        self.till_balance_label.clear();
        self.ops_panel_text.clear();
        self.floor_ops_text.clear();
        self.branches_text.clear();
        self.found_servers.clear();
        self.wa_note = None;
        self.today_cache.replace(None);
    }

    /// Money-lane chip words in the UI language (`lane_*_label` keys). The
    /// template's English copy stays for books / report text only.
    fn lane_declared_label(&self) -> String {
        self.t("lane_declared_label")
    }

    fn lane_owner_label(&self) -> String {
        self.t("lane_owner_label")
    }

    /// One-line “today” strip. Word prefixes and counts stay readable; only
    /// money slots go through [`display_money`].
    fn today_label(&self, amounts_visible: bool) -> String {
        // Fresh enough for a header line; a reload (any write here, a LAN
        // change, a Client sync) empties the cache first.
        const TODAY_FRESH: std::time::Duration = std::time::Duration::from_secs(5);
        let cached = self
            .today_cache
            .borrow()
            .as_ref()
            .filter(|(at, _, _)| at.elapsed() < TODAY_FRESH)
            .map(|(_, t, owed)| (t.clone(), *owed));
        let read = cached.or_else(|| {
            let store = self.store.as_ref()?;
            let t = store.today_totals().ok()?;
            let owed = store.outstanding_credit_total().unwrap_or(0);
            self.today_cache
                .replace(Some((std::time::Instant::now(), t.clone(), owed)));
            Some((t, owed))
        });
        match read {
            Some((t, outstanding)) => {
                let money = |m: Money| display_money(&self.money(m), amounts_visible);
                // One line on every screen: what came in today, and only the
                // ways it came in that are not zero. The bill-type split
                // lives on Day close and Reports.
                let mut parts = vec![format!(
                    "{}: {} · {}",
                    self.t("today_prefix"),
                    t.sale_count,
                    money(t.revenue())
                )];
                for (label, amount) in [
                    (self.t("cash"), t.cash()),
                    (self.t("upi"), t.upi()),
                    (self.t("card"), t.card()),
                    (self.t("pay_credit"), t.credit()),
                ] {
                    if amount.paise() != 0 {
                        parts.push(format!("{label} {}", money(amount)));
                    }
                }
                if outstanding != 0 {
                    parts.push(format!("{} {}", self.t("owed"), money(Money(outstanding))));
                }
                parts.join("   ·   ")
            }
            None => format!("{}: —", self.t("today_prefix")),
        }
    }

    fn capture_counter_desk_snapshot(&self) -> CounterDeskSnapshot {
        let customer_label = self
            .selected_customer_id
            .as_ref()
            .and_then(|id| {
                self.customers
                    .iter()
                    .find(|c| &c.id == id)
                    .map(|c| c.name.clone())
            })
            .unwrap_or_default();
        // Points, wallet and vouchers are debited when the bill is paid, from
        // what the till applied then: a bill put aside keeps no redeem
        // discount, or it came back off the bill with nothing debited.
        let mut cart = self.cart.clone();
        cart.drop_till_redeem();
        CounterDeskSnapshot {
            cart,
            selected_customer_id: self.selected_customer_id.clone(),
            customer_label,
        }
    }

    /// Keep the counter order being typed in (no table, not yet paid) in
    /// this device's books under the signed-in person, so closing the app,
    /// a crash or a power cut does not lose it. Server devices only: a
    /// Client's sale is charged on the Server, which cannot clear a Client's
    /// copy in the same step. Cheap to call often: writes only on a change.
    fn persist_counter_wip(&mut self) {
        if self.device_role != DeviceRole::Server {
            return;
        }
        let Some(staff_id) = self.session.as_ref().map(|s| s.id.clone()) else {
            return;
        };
        let json = if self.selected_table_id.is_none() && !self.cart.lines.is_empty() {
            let wip = CounterWip {
                snapshot: self.capture_counter_desk_snapshot(),
                draft_id: self.active_counter_draft_id.clone(),
            };
            serde_json::to_string(&wip).unwrap_or_default()
        } else {
            String::new()
        };
        let key = format!("{staff_id}\n{json}");
        if self.counter_wip_saved.as_deref() == Some(key.as_str()) {
            return;
        }
        if let Some(store) = self.store.as_ref()
            && store.save_counter_wip(&staff_id, &json).is_ok()
        {
            self.counter_wip_saved = Some(key);
        }
    }

    /// After unlock: bring back this person's unfinished counter order on
    /// this device, if the desk is empty. Never someone else's (the key is
    /// the person), never another shop's (it lives in that shop's books),
    /// never a paid one (paying deletes it in the sale's transaction), and
    /// never a parked draft that has since been paid or discarded.
    /// Returns true when an order came back.
    fn restore_counter_wip(&mut self) -> bool {
        self.counter_wip_saved = None;
        if self.device_role != DeviceRole::Server
            || self.selected_table_id.is_some()
            || !self.cart.lines.is_empty()
        {
            return false;
        }
        let Some(staff_id) = self.session.as_ref().map(|s| s.id.clone()) else {
            return false;
        };
        let Some(store) = self.store.as_ref() else {
            return false;
        };
        let Some(json) = store.load_counter_wip(&staff_id).ok().flatten() else {
            return false;
        };
        let Ok(wip) = serde_json::from_str::<CounterWip>(&json) else {
            let _ = store.save_counter_wip(&staff_id, "");
            return false;
        };
        if let Some(id) = wip.draft_id.as_deref() {
            let open = store
                .get_counter_draft(id)
                .ok()
                .flatten()
                .is_some_and(|d| d.status == "draft");
            if !open {
                let _ = store.save_counter_wip(&staff_id, "");
                return false;
            }
        }
        if wip.snapshot.cart.lines.is_empty() {
            return false;
        }
        self.apply_counter_desk_snapshot(&wip.snapshot);
        self.active_counter_draft_id = wip.draft_id;
        self.counter_wip_saved = Some(format!("{staff_id}\n{json}"));
        true
    }

    /// The loyalty, wallet or voucher applied on the bill being made belongs
    /// to that bill and its customer: dropped (with its discount) when the
    /// bill is paid, put aside, swapped for another or its customer changes.
    /// It stayed, and the next bill debited it with no discount on it.
    pub(crate) fn drop_till_redeem(&mut self) {
        self.pending_loyalty_points = 0;
        self.pending_wallet_paise = 0;
        self.pending_voucher_code.clear();
        self.pending_voucher_paise = 0;
        self.cart.drop_till_redeem();
    }

    fn apply_counter_desk_snapshot(&mut self, snap: &CounterDeskSnapshot) {
        self.cart = snap.cart.clone();
        // A redeem is applied on the bill being paid; one put aside comes
        // back without it (and the bill before it loses its own).
        self.drop_till_redeem();
        self.money_lane = snap.cart.money_lane;
        self.selected_customer_id = snap.selected_customer_id.clone();
        self.selected_table_id = None;
        self.open_cart_line = None;
        // A draft parked in 1.0.12 could carry a supplier (the party being
        // edited in Parties went on the bill): it opens and pays as before,
        // without them.
        self.drop_supplier_from_bill();
    }

    /// Take a supplier-only party off the bill being made, saying so. Returns
    /// whether one was taken off.
    pub(crate) fn drop_supplier_from_bill(&mut self) -> bool {
        let Some(name) = self
            .selected_customer_id
            .as_ref()
            .and_then(|id| self.customers.iter().find(|c| &c.id == id))
            .filter(|c| !c.can_be_customer())
            .map(|c| c.name.clone())
        else {
            return false;
        };
        self.selected_customer_id = None;
        self.status = domain::supplier_not_on_bill(&name);
        true
    }

    fn refresh_counter_drafts(&mut self) -> Result<(), String> {
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let mut cards = Vec::new();
        for d in store.list_open_counter_drafts()? {
            let snap = &d.snapshot;
            let line2 = self.t(match snap.cart.order_type {
                OrderType::DineIn => "dine_in",
                OrderType::Takeaway => "takeaway",
                OrderType::Delivery => "delivery",
                OrderType::Counter => "counter",
            });
            let line3 = if snap.cart.lines.is_empty() {
                self.t("drafts_card_no_lines")
            } else if snap.cart.lines.len() == 1 {
                self.t("drafts_card_one_line")
            } else {
                format!(
                    "{} {}",
                    snap.cart.lines.len(),
                    self.t("drafts_card_lines")
                )
            };
            cards.push(CounterDraftCard {
                id: d.id.clone(),
                title: d.title.clone(),
                line2,
                line3,
                amount_paise: snap.cart.rounded_total().paise(),
                at: d.updated_at.clone(),
            });
        }
        self.counter_drafts_rows = cards;
        Ok(())
    }

    fn park_counter_desk(&mut self) -> Result<(), String> {
        if self.selected_table_id.is_some() {
            return Err(self.t("drafts_park_counter_only"));
        }
        let snap = self.capture_counter_desk_snapshot();
        if snap.cart.lines.is_empty() {
            return Err(self.t("drafts_park_nothing"));
        }
        let actor = self.actor()?;
        let existing = self.active_counter_draft_id.clone();
        if self.device_role == DeviceRole::Client {
            let req = net::RemoteParkCounterDraftRequest {
                id: existing,
                snapshot: snap,
            };
            self.lan_job(
                "/counter_draft",
                &req,
                self.t("park_draft"),
                self.t("drafts_parked"),
                phone::Follow::Refresh,
                false,
            )?;
            self.active_counter_draft_id = None;
            self.pull_from_server();
            return Ok(());
        }
        let store = self.store.as_mut().ok_or_else(|| "Storage not ready".to_string())?;
        let _draft = store.park_counter_draft_from_snapshot(existing.as_deref(), snap, &actor)?;
        self.active_counter_draft_id = None;
        Ok(())
    }

    fn resume_counter_draft(&mut self, id: &str) -> Result<(), String> {
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        let draft = store
            .get_counter_draft(id)?
            .ok_or_else(|| self.t("drafts_gone"))?;
        if draft.status != "draft" {
            return Err(self.t("drafts_closed"));
        }
        self.apply_counter_desk_snapshot(&draft.snapshot);
        self.active_counter_draft_id = Some(draft.id);
        Ok(())
    }

    fn discard_counter_draft(&mut self, id: &str) -> Result<String, String> {
        let actor = self.actor()?;
        if self.device_role == DeviceRole::Client {
            let req = net::RemoteCounterDraftDiscardRequest {
                id: id.to_string(),
            };
            let done = self.t("drafts_discarded");
            self.lan_job(
                "/counter_draft_discard",
                &req,
                self.t("drafts_discard"),
                done.clone(),
                phone::Follow::Refresh,
                false,
            )?;
            if self.active_counter_draft_id.as_deref() == Some(id) {
                self.clear_order_desk();
                self.active_counter_draft_id = None;
            }
            self.pull_from_server();
            let _ = self.refresh_counter_drafts();
            return Ok(done);
        }
        let store = self.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
        store.discard_counter_draft(id, &actor)?;
        if self.active_counter_draft_id.as_deref() == Some(id) {
            self.clear_order_desk();
            self.active_counter_draft_id = None;
        }
        self.refresh_counter_drafts()?;
        Ok(self.t("drafts_discarded"))
    }
}
