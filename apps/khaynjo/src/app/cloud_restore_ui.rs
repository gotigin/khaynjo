// First run (and the server list): bring a shop back from Khaynjo Cloud.
//
// The owner signs in before any shop exists here, sees the account's shops
// in the cloud, and picks one; `cloud_restore` (the library module) makes the
// shop and downloads it on the role-open worker, so the busy line, Cancel
// and the Owner PIN that follows are the ones every other shop open uses.
// The sign-in lives only in this panel's memory until a shop is restored:
// then it is kept with that shop, which goes on syncing.

// `cloud_restore` comes in with the other library modules at the top of
// main.rs: a `use kumkaj_khaynjo::…` here does not build for Android, where
// this file is part of the library itself.

#[derive(Default)]
struct CloudRestoreUi {
    open: bool,
    /// A sign-in or the list is on its way.
    busy: bool,
    /// The sign-in the list was read with, and its account.
    signed_in: Option<(cloud_auth::AuthSession, cloud_api::MeResponse)>,
    shops: Vec<cloud_api::CloudShop>,
    /// Shop ids already on this install.
    on_device: std::collections::HashSet<String>,
    /// Bumped when the panel closes: an answer from before is dropped.
    generation: u64,
    /// "View only" is chosen: a picked shop is viewed, not restored.
    view_mode: bool,
    /// The shop being viewed (`cloud_view_ui.rs`).
    viewing: Option<Viewing>,
}

fn cloud_restore_ui() -> &'static Mutex<CloudRestoreUi> {
    static UI: OnceLock<Mutex<CloudRestoreUi>> = OnceLock::new();
    UI.get_or_init(|| Mutex::new(CloudRestoreUi::default()))
}

enum CloudRestoreAnswer {
    SignedIn(Result<(cloud_auth::AuthSession, cloud_api::MeResponse, Vec<cloud_api::CloudShop>), String>),
    Forgot(Result<(), String>),
    /// A screen of the shop being viewed (its read number, the answer).
    View(u64, Result<ViewAnswer, String>),
}

fn cloud_restore_once() -> &'static Mutex<Option<(u64, CloudRestoreAnswer)>> {
    static SLOT: OnceLock<Mutex<Option<(u64, CloudRestoreAnswer)>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn cloud_restore_open() -> bool {
    cloud_restore_ui().try_lock().map(|ui| ui.open).unwrap_or(false)
}

fn cloud_restore_busy() -> bool {
    cloud_restore_ui().try_lock().map(|ui| ui.open && ui.busy).unwrap_or(false)
}

/// Sign in (no account is ever created here), then read who it is and the
/// account's shops — on a worker; the answer comes back by Signal.
fn cloud_restore_sign_in_job(
    generation: u64,
    work: impl FnOnce() -> Result<cloud_auth::AuthSession, String> + Send + 'static,
) {
    let _ = std::thread::Builder::new()
        .name("khaynjo-cloud-restore-sign-in".into())
        .spawn(move || {
            let result = (|| {
                let session = cloud_auth::ensure_fresh_id_token(&work()?)?;
                let me = cloud_api::fetch_me(&session.id_token)?;
                let shops = cloud_api::sync_list_books(&session.id_token)?;
                Ok((session, me, shops))
            })();
            *cloud_restore_once().lock().unwrap() = Some((generation, CloudRestoreAnswer::SignedIn(result)));
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// Make the shop and download it, on the role-open worker.
fn server_cloud_restore_job(
    base: PathBuf,
    session: cloud_auth::AuthSession,
    me: cloud_api::MeResponse,
    shop: cloud_api::CloudShop,
) {
    let busy = app_shown(cloud_restore::MSG_DOWNLOADING).text;
    if !role_open_start(&busy) {
        return;
    }
    let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
    let _ = std::thread::Builder::new()
        .name("khaynjo-server-cloud-restore".into())
        .spawn(move || {
            net::stop_server();
            let result = (|| -> Result<RoleOpenReady, String> {
                let restored =
                    cloud_restore::restore_cloud_shop(&base, &session, &me, &shop, &|| role_open_stale(open_gen))?;
                Ok(RoleOpenReady::ServerFromCloud {
                    store: restored.store,
                    status: restored.status,
                    note: restored.note,
                })
            })();
            role_open_finish(open_gen, result);
        });
}

/// One row per shop of the account: its own name (as typed), its short id,
/// and where it stands (`cloud_restore::shop_row_line`).
#[derive(Script, ScriptHook, Widget)]
struct CloudShopList {
    #[deref]
    view: View,
}

impl Widget for CloudShopList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let lines: Vec<String> = {
            let ui = cloud_restore_ui().lock().unwrap();
            let st = app_state().lock().unwrap();
            ui.shops
                .iter()
                .map(|shop| {
                    let state = cloud_restore::shop_state(shop, &ui.on_device);
                    cloud_restore::shop_row_line(shop, state, |key| st.t(key))
                })
                .collect()
        };
        let row = *locale_row_height().lock().unwrap();
        let n = lines.len();
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 0.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(line) = lines.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    item.button(cx, ids!(pick)).set_text(cx, &plain_display_text(line));
                    item.draw_all_unscoped(cx);
                    drew += 1;
                }
                if drew > 0 {
                    let extent = list.drawn_range_extent();
                    if extent > 1.0 {
                        measured_row = extent / drew as f64;
                    }
                }
            }
        }
        remember_content_row(cx, &mut self.view, locale_row_height(), row, measured_row);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

impl App {
    /// The panel's words in the person's language (with the other setup texts).
    fn paint_cloud_restore_texts(&mut self, cx: &mut Cx, s: &dyn Fn(&str) -> String) {
        self.ui
            .button(cx, ids!(device_role_cloud_restore))
            .set_text(cx, &s("setup_cloud_restore"));
        self.ui
            .widget(cx, ids!(cloud_restore_title))
            .set_text(cx, &plain_display_text(&s("setup_cloud_restore_title")));
        {
            let help = self.ui.widget(cx, ids!(cloud_restore_help)).as_info_help();
            help.set_title(cx, "");
            help.set_tip(&plain_display_text(&s("setup_cloud_restore_help")));
        }
        self.ui
            .text_input(cx, ids!(cloud_restore_email))
            .set_empty_text(cx, s("cloud_email_ph"));
        self.ui
            .text_input(cx, ids!(cloud_restore_password))
            .set_empty_text(cx, s("cloud_password_ph"));
        self.ui
            .button(cx, ids!(cloud_restore_sign_in))
            .set_text(cx, &s("setup_cloud_sign_in"));
        self.ui
            .button(cx, ids!(cloud_restore_forgot))
            .set_text(cx, &s("cloud_forgot"));
        for (path, provider) in [
            (ids!(cloud_restore_google), cloud_auth_inapp::Provider::Google),
            (ids!(cloud_restore_microsoft), cloud_auth_inapp::Provider::Microsoft),
            (ids!(cloud_restore_github), cloud_auth_inapp::Provider::GitHub),
        ] {
            self.ui
                .button(cx, path)
                .set_text(cx, &s("cloud_continue_with").replace("{provider}", provider.name()));
        }
        self.ui
            .widget(cx, ids!(cloud_restore_pick))
            .set_text(cx, &plain_display_text(&s("setup_cloud_pick")));
        self.ui.button(cx, ids!(cloud_restore_back)).set_text(cx, &s("back"));
        self.paint_cloud_view_texts(cx, s);
    }

    /// Show the panel as it stands: signed out (the sign-in), busy, or the
    /// account's shops. While it is open the Server / Client choice and the
    /// setup cards above it step aside, as for the server list.
    fn paint_cloud_restore(&mut self, cx: &mut Cx) {
        let role_busy = role_open_busy().load(std::sync::atomic::Ordering::SeqCst);
        let (open, busy, who, empty, viewing) = {
            let ui = cloud_restore_ui().lock().unwrap();
            (
                ui.open,
                ui.busy,
                ui.signed_in.as_ref().map(|(session, me)| {
                    me.email
                        .clone()
                        .or_else(|| session.email.clone())
                        .unwrap_or_else(|| me.username.clone())
                }),
                ui.shops.is_empty(),
                ui.viewing.is_some(),
            )
        };
        let show = open && !role_busy;
        self.ui.view(cx, ids!(cloud_restore_section)).set_visible(cx, show);
        if open {
            for path in [
                ids!(setup_hero_wrap),
                ids!(setup_band),
                ids!(setup_brand_card),
                ids!(setup_lang_card),
            ] {
                self.ui.view(cx, path).set_visible(cx, false);
            }
            self.ui.view(cx, ids!(device_role_actions)).set_visible(cx, false);
            self.ui.button(cx, ids!(device_role_new_server)).set_visible(cx, false);
        }
        let signed_in = who.is_some();
        self.ui
            .view(cx, ids!(cloud_restore_sign_in_box))
            .set_visible(cx, show && !signed_in && !busy);
        for (path, provider) in [
            (ids!(cloud_restore_google), cloud_auth_inapp::Provider::Google),
            (ids!(cloud_restore_microsoft), cloud_auth_inapp::Provider::Microsoft),
            (ids!(cloud_restore_github), cloud_auth_inapp::Provider::GitHub),
        ] {
            self.ui.button(cx, path).set_visible(cx, provider.available());
        }
        // Painted from the busy chrome too, which may run while the app
        // state is held: its words only when it is free.
        if let Ok(st) = app_state().try_lock() {
            // A page open in the browser: its countdown, not a still line.
            let progress = browser_sign_in_line(&*st)
                .filter(|_| busy)
                .unwrap_or_else(|| st.t("cloud_signing_in"));
            self.ui.button(cx, ids!(cloud_restore_reopen)).set_text(cx, &st.t("cloud_open_page_again"));
            let who_line = who
                .as_ref()
                .map(|who| st.t("cloud_signed_in_as").replace("{user}", who))
                .unwrap_or_default();
            drop(st);
            self.ui.widget(cx, ids!(cloud_restore_progress)).set_text(cx, &plain_display_text(&progress));
            self.ui.widget(cx, ids!(cloud_restore_who)).set_text(cx, &plain_display_text(&who_line));
        }
        self.ui.widget(cx, ids!(cloud_restore_progress)).set_visible(cx, show && busy);
        let browser_open = browser_sign_in().lock().unwrap().is_some();
        self.ui.button(cx, ids!(cloud_restore_reopen)).set_visible(cx, show && busy && browser_open);
        self.ui.widget(cx, ids!(cloud_restore_who)).set_visible(cx, show && signed_in);
        let show_list = show && signed_in && !empty && !viewing;
        self.ui.widget(cx, ids!(cloud_restore_pick)).set_visible(cx, show_list);
        self.ui.widget(cx, ids!(cloud_restore_list)).set_visible(cx, show_list);
        self.paint_cloud_view(cx, show_list);
        self.ui.widget(cx, ids!(cloud_restore_list)).redraw(cx);
        self.ui.redraw(cx);
    }

    fn open_cloud_restore(&mut self, cx: &mut Cx) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.resolve_data_base(cx);
        {
            let mut ui = cloud_restore_ui().lock().unwrap();
            ui.open = true;
        }
        app_state().lock().unwrap().picking_server = false;
        self.paint_role_open_busy_chrome(cx);
        self.paint_cloud_restore(cx);
    }

    /// Back: the panel closes and the sign-in made in it is forgotten.
    fn close_cloud_restore(&mut self, cx: &mut Cx) {
        {
            let mut ui = cloud_restore_ui().lock().unwrap();
            let generation = ui.generation + 1;
            *ui = CloudRestoreUi {
                generation,
                ..CloudRestoreUi::default()
            };
        }
        cloud_idp_cancel().store(true, std::sync::atomic::Ordering::SeqCst);
        self.ui.text_input(cx, ids!(cloud_restore_password)).set_text(cx, "");
        self.paint_role_open_busy_chrome(cx);
        self.paint_cloud_restore(cx);
        self.sync_chrome(cx);
    }

    /// Start a sign-in from the panel; `None` when one is already on its way.
    fn begin_cloud_restore_sign_in(&mut self, cx: &mut Cx) -> Option<u64> {
        let generation = {
            let mut ui = cloud_restore_ui().lock().unwrap();
            if ui.busy || !ui.open {
                return None;
            }
            ui.busy = true;
            ui.generation
        };
        // A new try: the last one's toast (an error) no longer speaks for it.
        self.clear_snack(cx);
        self.paint_cloud_restore(cx);
        Some(generation)
    }

    fn handle_cloud_restore_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.button(cx, ids!(device_role_cloud_restore)).clicked(actions) {
            self.open_cloud_restore(cx);
        }
        if !cloud_restore_open() {
            return;
        }
        if self.ui.button(cx, ids!(cloud_restore_reopen)).clicked(actions) {
            self.reopen_browser_sign_in(cx);
        }
        if self.ui.button(cx, ids!(cloud_restore_back)).clicked(actions) {
            self.close_cloud_restore(cx);
            return;
        }
        if self.ui.button(cx, ids!(cloud_restore_sign_in)).clicked(actions)
            || self.ui.text_input(cx, ids!(cloud_restore_password)).returned(actions).is_some()
        {
            let email = self.ui.text_input(cx, ids!(cloud_restore_email)).text();
            let password = self.ui.text_input(cx, ids!(cloud_restore_password)).text();
            if let Some(generation) = self.begin_cloud_restore_sign_in(cx) {
                self.ui.text_input(cx, ids!(cloud_restore_password)).set_text(cx, "");
                // The last try's "Email or password is wrong." goes now:
                // this try's own answer is the one shown when it comes.
                self.show_work_status(cx, app_t("cloud_signing_in"));
                cloud_restore_sign_in_job(generation, move || cloud_auth::sign_in_email(&email, &password));
            }
        }
        if self.ui.button(cx, ids!(cloud_restore_forgot)).clicked(actions) {
            let email = self.ui.text_input(cx, ids!(cloud_restore_email)).text();
            if let Some(generation) = self.begin_cloud_restore_sign_in(cx) {
                self.show_work_status(cx, app_t("cloud_sending_reset"));
                let _ = std::thread::Builder::new()
                    .name("khaynjo-cloud-restore-forgot".into())
                    .spawn(move || {
                        let result = cloud_auth::send_password_reset(&email);
                        *cloud_restore_once().lock().unwrap() = Some((generation, CloudRestoreAnswer::Forgot(result)));
                        makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
                    });
            }
        }
        for (path, provider) in [
            (ids!(cloud_restore_google), cloud_auth_inapp::Provider::Google),
            (ids!(cloud_restore_microsoft), cloud_auth_inapp::Provider::Microsoft),
            (ids!(cloud_restore_github), cloud_auth_inapp::Provider::GitHub),
        ] {
            if !self.ui.button(cx, path).clicked(actions) || !provider.available() {
                continue;
            }
            if let Some(generation) = self.begin_cloud_restore_sign_in(cx) {
                cloud_idp_cancel().store(false, std::sync::atomic::Ordering::SeqCst);
                self.show_work_status(cx, app_t("cloud_finish_in_browser").replace("{provider}", provider.name()));
                cloud_restore_sign_in_job(generation, move || {
                    sign_in_in_browser(provider).map(|(session, _created)| session)
                });
                self.start_browser_wait_ticks(cx);
            }
        }
        self.handle_cloud_view_actions(cx, actions);
        if cloud_restore_ui().lock().unwrap().viewing.is_some() {
            return;
        }
        let picked = {
            let widget = self.ui.widget(cx, ids!(cloud_restore_list));
            let list = widget.portal_list(cx, ids!(list));
            list.items_with_actions(actions)
                .into_iter()
                .find(|(_, item)| item.button(cx, ids!(pick)).clicked(actions))
                .map(|(item_id, _)| item_id)
        };
        if let Some(item_id) = picked {
            if cloud_restore_ui().lock().unwrap().view_mode {
                self.start_cloud_view(cx, item_id);
            } else {
                self.restore_picked_cloud_shop(cx, item_id);
            }
        }
    }

    /// A row was tapped: say why it cannot come back, or bring it back.
    fn restore_picked_cloud_shop(&mut self, cx: &mut Cx, item_id: usize) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let picked = {
            let ui = cloud_restore_ui().lock().unwrap();
            match (ui.signed_in.clone(), ui.shops.get(item_id).cloned()) {
                (Some((session, me)), Some(shop)) => {
                    Some((session, me, cloud_restore::shop_state(&shop, &ui.on_device), shop))
                }
                _ => None,
            }
        };
        let Some((session, me, state, shop)) = picked else {
            return;
        };
        if let Some(why) = state.refusal() {
            self.set_status(cx, why);
            return;
        }
        let base = app_state().lock().unwrap().data_base.clone();
        let Some(base) = base else {
            self.set_status(cx, "Storage not ready");
            return;
        };
        server_cloud_restore_job(base, session, me, shop);
        self.paint_role_open_busy_chrome(cx);
        self.paint_cloud_restore(cx);
    }

    /// The panel's worker answered (on Signal).
    fn take_cloud_restore_answer(&mut self, cx: &mut Cx) {
        let Some((generation, answer)) = cloud_restore_once().lock().unwrap().take() else {
            return;
        };
        let answer = match answer {
            CloudRestoreAnswer::View(asked, result) => {
                if cloud_restore_ui().lock().unwrap().generation == generation {
                    self.take_cloud_view_answer(cx, asked, result);
                }
                return;
            }
            other => other,
        };
        let base = app_state().lock().unwrap().data_base.clone();
        let said: Option<String> = {
            let mut ui = cloud_restore_ui().lock().unwrap();
            if ui.generation != generation || !ui.open {
                return;
            }
            ui.busy = false;
            match answer {
                CloudRestoreAnswer::SignedIn(Ok((session, me, shops))) => {
                    ui.on_device = base
                        .as_deref()
                        .map(cloud_restore::books_ids_on_install)
                        .unwrap_or_default();
                    let none = shops.is_empty();
                    ui.shops = shops;
                    ui.signed_in = Some((session, me));
                    none.then(|| cloud_restore::MSG_NO_SHOPS.to_string())
                }
                CloudRestoreAnswer::SignedIn(Err(e)) => Some(e),
                CloudRestoreAnswer::Forgot(Ok(())) => Some(app_t("cloud_forgot_sent")),
                CloudRestoreAnswer::Forgot(Err(e)) => Some(e),
                CloudRestoreAnswer::View(..) => None,
            }
        };
        self.clear_stale_work_status(cx);
        self.paint_cloud_restore(cx);
        if let Some(said) = said {
            self.set_status(cx, said);
        }
    }

    /// A shop restored from the cloud is open: the panel closes and the
    /// owner reads what came back (and what to do next).
    fn finish_server_from_cloud_opened(
        &mut self,
        cx: &mut Cx,
        store: Store,
        status: String,
        note: Option<&'static str>,
    ) {
        {
            let mut ui = cloud_restore_ui().lock().unwrap();
            let generation = ui.generation + 1;
            *ui = CloudRestoreUi {
                generation,
                ..CloudRestoreUi::default()
            };
        }
        self.finish_server_restored_opened(cx, store);
        self.paint_cloud_restore(cx);
        let done = app_shown(&status);
        let shown = match note {
            Some(note) => {
                let note = app_shown(note);
                locale::Shown {
                    english: format!("{} {}", done.english, note.english),
                    text: format!("{} {}", done.text, note.text),
                }
            }
            None => done,
        };
        // Attached files the cloud never held do not come back: say how many,
        // so the owner does not find out only when opening one. The rest
        // come down with the photos over the next sync rounds.
        let missing = {
            let st = app_state().lock().unwrap();
            let n = st.store.as_ref().and_then(|s| s.take_files_missing_after_cloud_restore().ok()).unwrap_or(0);
            (n > 0).then(|| st.t("cloud_restore_files_missing").replace("{n}", &n.to_string()))
        };
        match missing {
            Some(warn) => {
                let text = format!("{} {}", shown.text, warn);
                app_state().lock().unwrap().status = text.clone();
                self.put_status_line(cx, &text);
                self.put_snack(cx, SnackKind::Warn, text);
            }
            None => {
                app_state().lock().unwrap().status = shown.text.clone();
                self.show_shown(cx, shown);
            }
        }
    }
}
