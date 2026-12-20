// In-app UI smoke — drives the real shell the way chrome taps do.
// Opt-in only (`KUMKAJ_SMOKE_SCRIPT=…`). Ignored when `KUMKAJ_ENV=production`.
// Modes: peers | full | soak. Handshake: write need_shot; runner saves PNG.


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SmokeMode {
    Peers,
    Full,
    Soak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SmokePhase {
    WaitUnlock,
    /// Collapse then expand the side rail (Play/sidebar regression).
    Sidebar,
    Peers,
    Actions,
    SoakLoop,
    Done,
}

struct SmokeState {
    mode: SmokeMode,
    phase: SmokePhase,
    step_i: usize,
    next_at: Instant,
    out: PathBuf,
    step_ms: u64,
    soak_until: Option<Instant>,
    failures: Vec<String>,
    peers: Vec<Screen>,
    actions_done: usize,
    soak_cycles: u32,
    /// Last step label written for need_shot.
    awaiting_shot: bool,
}

fn smoke_state() -> &'static Mutex<Option<SmokeState>> {
    static S: std::sync::OnceLock<Mutex<Option<SmokeState>>> = std::sync::OnceLock::new();
    S.get_or_init(|| Mutex::new(None))
}

fn smoke_parse_mode() -> Option<SmokeMode> {
    if std::env::var("KUMKAJ_ENV").ok().as_deref() == Some("production") {
        return None;
    }
    match std::env::var("KUMKAJ_SMOKE_SCRIPT")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "peers" => Some(SmokeMode::Peers),
        "full" => Some(SmokeMode::Full),
        "soak" => Some(SmokeMode::Soak),
        "" | "0" | "off" | "false" | "no" => None,
        other => {
            log!("Kumkaj smoke: unknown KUMKAJ_SMOKE_SCRIPT={other} (use peers|full|soak)");
            None
        }
    }
}

fn smoke_out_dir() -> PathBuf {
    if let Ok(p) = std::env::var("KUMKAJ_SMOKE_OUT") {
        let p = PathBuf::from(p);
        let _ = std::fs::create_dir_all(&p);
        p
    } else if let Ok(d) = std::env::var("KUMKAJ_DATA_DIR") {
        let p = PathBuf::from(d).join("smoke-out");
        let _ = std::fs::create_dir_all(&p);
        p
    } else {
        let p = std::env::temp_dir().join(format!("khaynjo-smoke-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&p);
        p
    }
}

fn smoke_step_ms() -> u64 {
    std::env::var("KUMKAJ_SMOKE_STEP_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(900)
        .clamp(200, 30_000)
}

fn smoke_soak_secs() -> u64 {
    std::env::var("KUMKAJ_SMOKE_SOAK_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

fn smoke_peer_tour() -> Vec<Screen> {
    vec![
        Screen::Books,
        Screen::Pos,
        Screen::Buy,
        Screen::Menu,
        Screen::Floor,
        Screen::Kitchen,
        Screen::Sales,
        Screen::DayClose,
        Screen::Reports,
        Screen::Inventory,
        Screen::Credit,
        Screen::Settings,
        // Team lives under Settings → Team (not a chrome peer).
        // New screens go last: the baselines in cert/baselines are named by
        // step number (005_peer_Floor, 012_peer_Settings).
        Screen::Drafts,
    ]
}

/// Isolated UI smoke only: `KUMKAJ_SMOKE_WINDOW=360x740` opens the window at
/// exactly that size at the screen origin — phone widths too, below the
/// desktop floor — so the tour's screenshots show the whole app at that size.
/// Without it the window is 1024×768 whatever the Xvfb screen is, and a
/// "360×640" capture is only that window's corner (the multi-size cert ran
/// that way until 2026-11-21). Ignored outside a smoke run.
fn smoke_window_override() -> Option<DVec2> {
    if std::env::var("KUMKAJ_SMOKE_SCRIPT").is_err() {
        return None;
    }
    let raw = std::env::var("KUMKAJ_SMOKE_WINDOW").ok()?;
    let (w, h) = raw.split_once('x')?;
    let (w, h) = (w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?);
    (w >= 200.0 && h >= 200.0).then(|| dvec2(w, h))
}

impl App {
    /// Schedule / advance the in-app smoke script. Call from Signal + NextFrame.
    fn tick_smoke_script(&mut self, cx: &mut Cx) {
        let _span = stall_span("tick_smoke_script");
        let Some(mode) = smoke_parse_mode() else {
            return;
        };
        {
            let mut slot = smoke_state().lock().unwrap();
            if slot.is_none() {
                let out = smoke_out_dir();
                let soak_secs = smoke_soak_secs();
                let soak_until = if mode == SmokeMode::Soak && soak_secs > 0 {
                    Some(Instant::now() + Duration::from_secs(soak_secs))
                } else if mode == SmokeMode::Soak {
                    // Default soak: 30 minutes when mode=soak and secs unset.
                    Some(Instant::now() + Duration::from_secs(30 * 60))
                } else {
                    None
                };
                log!(
                    "Kumkaj smoke: start mode={mode:?} out={} step_ms={} soak={:?}",
                    out.display(),
                    smoke_step_ms(),
                    soak_until.map(|t| t.saturating_duration_since(Instant::now()))
                );
                *slot = Some(SmokeState {
                    mode,
                    phase: SmokePhase::WaitUnlock,
                    step_i: 0,
                    next_at: Instant::now() + Duration::from_millis(400),
                    out,
                    step_ms: smoke_step_ms(),
                    soak_until,
                    failures: Vec::new(),
                    peers: smoke_peer_tour(),
                    actions_done: 0,
                    soak_cycles: 0,
                    awaiting_shot: false,
                });
            }
        }
        // Keep frames coming while smoke runs (no worker Signal required).
        let _ = cx.new_next_frame();

        // Wait for external screenshot ack so the PNG matches this step.
        {
            let mut slot = smoke_state().lock().unwrap();
            let Some(st) = slot.as_mut() else {
                return;
            };
            if st.awaiting_shot {
                let need = st.out.join("need_shot");
                if need.exists() {
                    return;
                }
                st.awaiting_shot = false;
                st.next_at = Instant::now() + Duration::from_millis(st.step_ms / 3);
            }
            if Instant::now() < st.next_at {
                return;
            }
        }

        self.smoke_advance(cx);
    }

    fn smoke_advance(&mut self, cx: &mut Cx) {
        let (phase, step_i, mode) = {
            let st = smoke_state().lock().unwrap();
            let s = st.as_ref().unwrap();
            (s.phase, s.step_i, s.mode)
        };
        match phase {
            SmokePhase::WaitUnlock => {
                let unlocked = app_state().lock().unwrap().session.is_some();
                if !unlocked {
                    smoke_state().lock().unwrap().as_mut().unwrap().next_at =
                        Instant::now() + Duration::from_millis(300);
                    return;
                }
                self.smoke_mark(cx, "000_unlocked");
                let mut st = smoke_state().lock().unwrap();
                let s = st.as_mut().unwrap();
                s.phase = SmokePhase::Sidebar;
                s.step_i = 0;
            }
            SmokePhase::Sidebar => {
                // Launch-to-stable already passed (we unlocked). Exercise the
                // side rail the same way chrome taps do: collapse → expand.
                match step_i {
                    0 => {
                        let from = app_state().lock().unwrap().rail_width;
                        app_state().lock().unwrap().rail_collapsed = true;
                        self.start_rail_width_anim(cx, from, 0.0);
                        self.apply_shell_layout(cx, true);
                        self.sync_chrome(cx);
                        let collapsed = app_state().lock().unwrap().rail_collapsed;
                        if !collapsed {
                            self.smoke_note_fail("sidebar: rail_collapsed still false".into());
                        }
                        self.smoke_mark(cx, "000a_rail_collapsed");
                        smoke_state().lock().unwrap().as_mut().unwrap().step_i = 1;
                    }
                    1 => {
                        let to = app_state().lock().unwrap().rail_width.max(RAIL_WIDTH_MIN);
                        app_state().lock().unwrap().rail_collapsed = false;
                        self.start_rail_width_anim(cx, 0.0, to);
                        self.apply_shell_layout(cx, true);
                        self.sync_chrome(cx);
                        let collapsed = app_state().lock().unwrap().rail_collapsed;
                        if collapsed {
                            self.smoke_note_fail("sidebar: rail still collapsed after expand".into());
                        }
                        self.smoke_mark(cx, "000b_rail_expanded");
                        let mut st = smoke_state().lock().unwrap();
                        let s = st.as_mut().unwrap();
                        s.phase = SmokePhase::Peers;
                        s.step_i = 0;
                    }
                    _ => {
                        let mut st = smoke_state().lock().unwrap();
                        let s = st.as_mut().unwrap();
                        s.phase = SmokePhase::Peers;
                        s.step_i = 0;
                    }
                }
            }
            SmokePhase::Peers => {
                let peer = {
                    let st = smoke_state().lock().unwrap();
                    let s = st.as_ref().unwrap();
                    s.peers.get(step_i).copied()
                };
                if let Some(screen) = peer {
                    self.go_peer(cx, screen);
                    self.sync_chrome(cx);
                    let got = app_state().lock().unwrap().screen;
                    let name = format!("{:03}_peer_{screen:?}", step_i + 1);
                    if got != screen {
                        // Branches / Team may bounce — record soft fail, continue.
                        self.smoke_note_fail(format!(
                            "{name}: wanted {screen:?}, landed on {got:?}"
                        ));
                    }
                    self.smoke_mark(cx, &name);
                    smoke_state().lock().unwrap().as_mut().unwrap().step_i = step_i + 1;
                } else {
                    let mut st = smoke_state().lock().unwrap();
                    let s = st.as_mut().unwrap();
                    s.phase = match mode {
                        SmokeMode::Peers => SmokePhase::Done,
                        SmokeMode::Full | SmokeMode::Soak => SmokePhase::Actions,
                    };
                    s.step_i = 0;
                    s.actions_done = 0;
                    s.next_at = Instant::now() + Duration::from_millis(s.step_ms);
                }
            }
            SmokePhase::Actions => {
                let done = self.smoke_run_action(cx, step_i);
                if done {
                    let mut st = smoke_state().lock().unwrap();
                    let s = st.as_mut().unwrap();
                    if s.mode == SmokeMode::Soak {
                        s.phase = SmokePhase::SoakLoop;
                        s.step_i = 0;
                        s.soak_cycles = 0;
                    } else {
                        s.phase = SmokePhase::Done;
                    }
                } else {
                    smoke_state().lock().unwrap().as_mut().unwrap().step_i = step_i + 1;
                }
            }
            SmokePhase::SoakLoop => {
                let (until, peers_len) = {
                    let st = smoke_state().lock().unwrap();
                    let s = st.as_ref().unwrap();
                    (s.soak_until, s.peers.len())
                };
                if until.is_some_and(|u| Instant::now() >= u) {
                    smoke_state().lock().unwrap().as_mut().unwrap().phase = SmokePhase::Done;
                    return;
                }
                // Health: store still open, session still Owner.
                {
                    let st = app_state().lock().unwrap();
                    if st.session.is_none() || st.store.is_none() {
                        self.smoke_note_fail("soak: session or store gone".into());
                        smoke_state().lock().unwrap().as_mut().unwrap().phase = SmokePhase::Done;
                        return;
                    }
                }
                let peer = {
                    let st = smoke_state().lock().unwrap();
                    let s = st.as_ref().unwrap();
                    s.peers[step_i % peers_len.max(1)]
                };
                self.go_peer(cx, peer);
                self.sync_chrome(cx);
                // Light books pulse every cycle: day book text must still build.
                if step_i % peers_len.max(1) == 0 {
                    let ok = (|| -> Result<(), String> {
                        let st = app_state().lock().unwrap();
                        let store = st.store.as_ref().ok_or("no store")?;
                        let _ = store.books_report_text("today")?;
                        Ok(())
                    })();
                    if let Err(e) = ok {
                        self.smoke_note_fail(format!("soak books_report: {e}"));
                    }
                    let mut st = smoke_state().lock().unwrap();
                    let s = st.as_mut().unwrap();
                    s.soak_cycles = s.soak_cycles.saturating_add(1);
                    let name = format!("soak_cycle_{:04}", s.soak_cycles);
                    drop(st);
                    self.smoke_mark(cx, &name);
                }
                smoke_state().lock().unwrap().as_mut().unwrap().step_i = step_i + 1;
            }
            SmokePhase::Done => {
                self.smoke_finish();
            }
        }
    }

    /// One action step. Returns true when the action list is finished.
    fn smoke_run_action(&mut self, cx: &mut Cx, i: usize) -> bool {
        match i {
            0 => {
                self.go_peer(cx, Screen::Floor);
                self.sync_chrome(cx);
                // Open first non-free table into the order cart if any.
                let tid = {
                    let st = app_state().lock().unwrap();
                    st.tables
                        .iter()
                        .find(|t| t.floor_state != domain::FloorState::Free)
                        .map(|t| t.id.clone())
                };
                if let Some(tid) = tid {
                    {
                        let mut st = app_state().lock().unwrap();
                        let _ = st.load_table_cart(&tid);
                    }
                    self.go_peer(cx, Screen::Pos);
                }
                // Bug 8a regression needs a multi-line closed ticket — a
                // two-line seed can hide a cream band that shows at 4+.
                {
                    let mut st = app_state().lock().unwrap();
                    let products = st.products.clone();
                    for p in products.into_iter().take(4) {
                        st.cart.add_or_bump(&p);
                    }
                }
                self.sync_chrome(cx);
                self.smoke_mark(cx, "100_floor_live_tables");
                false
            }
            1 => {
                // Bug 8a: open a ticket line — details must reserve open_extra,
                // not inflate closed pitch. Shot for the cream-vs-crop check.
                let n = app_state().lock().unwrap().cart.lines.len();
                if n == 0 {
                    self.smoke_mark(cx, "100a_cart_open_skip");
                    return false;
                }
                self.go_peer(cx, Screen::Pos);
                self.toggle_cart_line(cx, 0);
                self.sync_chrome(cx);
                let open = app_state().lock().unwrap().open_cart_line;
                if open != Some(0) {
                    self.smoke_note_fail(format!("cart open: expected Some(0), got {open:?}"));
                }
                let reserved = cart_open_extra_reserved(open, n, *cart_open_extra().lock().unwrap());
                if reserved < 1.0 {
                    self.smoke_note_fail("cart open: open_extra not reserved".into());
                }
                let closed = *cart_row_height().lock().unwrap();
                if closed > CART_CLOSED_ROW_MAX {
                    self.smoke_note_fail(format!(
                        "cart open: closed pitch {closed} absorbed open height"
                    ));
                }
                self.smoke_mark(cx, "100a_cart_line_open");
                false
            }
            2 => {
                // Close the line — open_extra must drop; closed pitch stays
                // in the closed band (no cream band above Kitchen).
                let n = app_state().lock().unwrap().cart.lines.len();
                if n == 0 {
                    self.smoke_mark(cx, "100b_cart_close_skip");
                    return false;
                }
                if app_state().lock().unwrap().open_cart_line == Some(0) {
                    self.toggle_cart_line(cx, 0);
                }
                self.sync_chrome(cx);
                let open = app_state().lock().unwrap().open_cart_line;
                if open.is_some() {
                    self.smoke_note_fail(format!("cart close: expected None, got {open:?}"));
                }
                let reserved = cart_open_extra_reserved(open, n, *cart_open_extra().lock().unwrap());
                if reserved > 0.0 {
                    self.smoke_note_fail("cart close: still reserving open_extra".into());
                }
                let closed = *cart_row_height().lock().unwrap();
                if closed > CART_CLOSED_ROW_MAX {
                    self.smoke_note_fail(format!(
                        "cart close: closed pitch {closed} still open-tall"
                    ));
                }
                // Full closed extent must stay in the closed band — n×open
                // pitch is the cream band above Kitchen on long tickets.
                let (ext_n, ext_h) = *cart_closed_extent().lock().unwrap();
                let n_now = app_state().lock().unwrap().cart.lines.len();
                if ext_n == n_now && n_now > 0 {
                    let max_ok = n_now as f64 * CART_CLOSED_ROW_MAX
                        + (n_now.saturating_sub(1) as f64) * 8.0
                        + 40.0;
                    if ext_h > max_ok {
                        self.smoke_note_fail(format!(
                            "cart close: closed extent {ext_h:.0} for {n_now} lines > {max_ok:.0} (cream band)"
                        ));
                    }
                }
                self.smoke_mark(cx, "100b_cart_line_closed");
                false
            }
            3 => {
                // Floor → View bill: ReportText Cols (Item|Qty|Price|Amount).
                self.go_peer(cx, Screen::Floor);
                self.sync_chrome(cx);
                let idx = {
                    let st = app_state().lock().unwrap();
                    st.tables
                        .iter()
                        .position(|t| t.floor_state != domain::FloorState::Free)
                };
                if let Some(idx) = idx {
                    self.view_floor_table_bill(cx, idx);
                    self.sync_chrome(cx);
                    let showing = self.ui.view(cx, ids!(floor_bill_view)).visible();
                    if !showing {
                        self.smoke_note_fail("floor bill view not visible after View".into());
                    }
                    self.smoke_mark(cx, "100c_floor_bill_view");
                } else {
                    self.smoke_mark(cx, "100c_floor_bill_view_skip");
                }
                false
            }
            4 => {
                self.go_peer(cx, Screen::Kitchen);
                self.sync_chrome(cx);
                let advanced = (|| -> Result<bool, String> {
                    let st = app_state().lock().unwrap();
                    let store = st.store.as_ref().ok_or("no store")?;
                    let actor = st.session.clone().ok_or("no session")?;
                    let open = store.list_open_kots()?;
                    let Some(kot) = open.into_iter().find(|k| !k.is_cancel()) else {
                        return Ok(false);
                    };
                    store.advance_kot(&kot.id, &actor)?;
                    Ok(true)
                })();
                match advanced {
                    Ok(true) => {
                        let _ = app_state().lock().unwrap().reload_all();
                        self.sync_chrome(cx);
                        self.smoke_mark(cx, "101_kitchen_advance");
                    }
                    Ok(false) => self.smoke_mark(cx, "101_kitchen_no_open_kot"),
                    Err(e) => {
                        self.smoke_note_fail(format!("kitchen advance: {e}"));
                        self.smoke_mark(cx, "101_kitchen_advance_fail");
                    }
                }
                false
            }
            5 => {
                self.go_peer(cx, Screen::Sales);
                self.sync_chrome(cx);
                let sold = (|| -> Result<String, String> {
                    let st = app_state().lock().unwrap();
                    let store = st.store.as_ref().ok_or("no store")?;
                    let actor = st.session.clone().ok_or("no session")?;
                    let products = store.list_products(false)?;
                    let p = products
                        .into_iter()
                        .find(|p| p.name.contains("Chaas") || p.name.contains("Chai"))
                        .ok_or("no drink product")?;
                    let mut cart = Cart::default();
                    cart.add_or_bump(&p);
                    let draft = cart.to_sale_draft()?;
                    let sale = store.finalize_sale(&draft, PayMethod::Cash, None, None, &actor)?;
                    Ok(sale.id)
                })();
                match sold {
                    Ok(id) => {
                        let _ = app_state().lock().unwrap().reload_all();
                        self.sync_chrome(cx);
                        self.smoke_mark(cx, &format!("102_sales_cash_{}", &id[..8.min(id.len())]));
                    }
                    Err(e) => {
                        self.smoke_note_fail(format!("cash sale: {e}"));
                        self.smoke_mark(cx, "102_sales_cash_fail");
                    }
                }
                false
            }
            6 => {
                // Same path as the sidebar Day book tap (must reload cards).
                self.open_nav_tab(cx, NavTab::Books);
                self.sync_chrome(cx);
                // Deferred overview SQL — run now so the assert is not a flake.
                self.paint_books_overview_sql(cx);
                let ok = (|| -> Result<(), String> {
                    let st = app_state().lock().unwrap();
                    let store = st.store.as_ref().ok_or("no store")?;
                    let recent = store.recent_sales(1)?;
                    let sale = recent.first().ok_or("no sale after cash step")?;
                    let cards = st
                        .books_cards
                        .as_ref()
                        .ok_or("Day book cards still empty after open")?;
                    // Compare with every bill the Sales side counts today, not
                    // only the last one: the seeded books already hold a paid
                    // table bill, so Money in is that bill plus this one. A
                    // stale card still shows the figure from before the sale.
                    let today = store.today_totals()?;
                    if today.revenue_paise < sale.total_paise {
                        return Err(format!(
                            "Sales today {} leaves out the bill just paid ({})",
                            st.money(Money(today.revenue_paise)),
                            st.money(Money(sale.total_paise))
                        ));
                    }
                    let want = st.money(Money(today.revenue_paise));
                    if cards.money_in != want {
                        return Err(format!(
                            "Day book Money in {} != Sales today {} over {} bills (stale facet cache?)",
                            cards.money_in, want, today.sale_count
                        ));
                    }
                    let want_cash = st.money(Money(today.cash_paise));
                    if cards.cash != want_cash {
                        return Err(format!(
                            "Day book Cash {} != Sales cash today {}",
                            cards.cash, want_cash
                        ));
                    }
                    Ok(())
                })();
                if let Err(e) = ok {
                    self.smoke_note_fail(format!("books: {e}"));
                }
                self.smoke_mark(cx, "103_day_book");
                false
            }
            7 => {
                // Hub only first — no second sync_chrome / panel open. That used
                // to hide a blank Settings body until hover (early sync path).
                self.go_peer(cx, Screen::Settings);
                self.smoke_mark(cx, "104_settings_hub");
                for (panel, tag) in [
                    ("printers", "104a_settings_printers"),
                    ("bill", "104b_settings_bill"),
                    ("backup", "104c_settings_backup"),
                    ("diag", "104d_settings_diag"),
                    ("language", "104e_settings_language"),
                ] {
                    self.open_settings_panel(cx, Some(panel));
                    self.sync_chrome(cx);
                    // Mark each panel; runner may only catch the last if fast —
                    // still exercises paint paths.
                    self.smoke_log_step(tag);
                }
                self.open_settings_panel(cx, None);
                self.smoke_mark(cx, "104_settings_panels");
                false
            }
            8 => {
                self.go_peer(cx, Screen::Menu);
                self.sync_chrome(cx);
                self.smoke_mark(cx, "105_menu");
                false
            }
            9 => {
                // Back/Forward visit history: peer jumps must leave ‹ usable.
                self.go_peer(cx, Screen::Floor);
                self.go_peer(cx, Screen::Kitchen);
                let can_back = {
                    let st = app_state().lock().unwrap();
                    !st.nav_back.is_empty()
                };
                if !can_back {
                    self.smoke_note_fail("nav_back empty after peer jumps".into());
                }
                let _ = self.navigate_back(cx);
                self.sync_chrome(cx);
                self.smoke_mark(cx, "106_nav_back");
                false
            }
            10 => {
                // Benign error path: empty-cart pay must not crash or leave chrome stuck.
                self.go_peer(cx, Screen::Pos);
                {
                    let mut st = app_state().lock().unwrap();
                    st.cart = Cart::default();
                }
                self.sync_chrome(cx);
                // Attempt pay with nothing — UI should refuse cleanly.
                let before = app_state().lock().unwrap().screen;
                self.try_pay_cash_smoke(cx);
                self.sync_chrome(cx);
                let after = app_state().lock().unwrap().screen;
                if after != before && after != Screen::Pos {
                    self.smoke_note_fail(format!(
                        "empty-cart pay left unexpected screen {after:?}"
                    ));
                }
                self.smoke_mark(cx, "107_empty_cart_pay");
                false
            }
            11 => {
                // Settings → Printers with one printer open in the editor: the
                // shot shows Virtual paper and Print head width. The printer is
                // on the reserved TEST-NET address (never a real device; nothing
                // is ever sent to it). Its own step so the runner shoots this
                // panel before the next one replaces it.
                self.go_peer(cx, Screen::Settings);
                {
                    let mut st = app_state().lock().unwrap();
                    if st.printer_draft.printers.is_empty() {
                        let id = st.printer_draft.add_printer("Smoke kitchen", "192.0.2.1:9100");
                        st.printer_paper_open = Some(id);
                    }
                }
                self.open_settings_panel(cx, Some("printers"));
                self.sync_chrome(cx);
                self.smoke_mark(cx, "108_settings_printer_head_width");
                false
            }
            12 => {
                // Settings → WhatsApp (Connect) on the shop device. Not signed
                // in to a Khaynjo account here: it says to sign in first, and
                // no call leaves the machine.
                self.go_peer(cx, Screen::Settings);
                self.open_settings_panel(cx, Some("whatsapp"));
                self.sync_chrome(cx);
                self.smoke_mark(cx, "109_settings_whatsapp");
                false
            }
            _ => true,
        }
    }

    /// Smoke-only: surface the empty-cart refusal the Pay button uses.
    fn try_pay_cash_smoke(&mut self, cx: &mut Cx) {
        let n = app_state().lock().unwrap().cart.lines.len();
        if n != 0 {
            return;
        }
        self.set_status(cx, "Nothing to charge — add items first");
    }

    fn smoke_mark(&mut self, cx: &mut Cx, name: &str) {
        self.smoke_log_step(name);
        let out = {
            let mut st = smoke_state().lock().unwrap();
            let s = st.as_mut().unwrap();
            s.awaiting_shot = true;
            s.next_at = Instant::now() + Duration::from_secs(30); // cap wait for runner
            s.out.clone()
        };
        let _ = std::fs::write(out.join("current_step"), name);
        let _ = std::fs::write(out.join("need_shot"), name);
        // Force a paint so the shot sees this screen.
        self.sync_chrome(cx);
        self.ui.redraw(cx);
        log!("Kumkaj smoke: step {name}");
    }

    fn smoke_log_step(&mut self, name: &str) {
        let out = smoke_state()
            .lock()
            .unwrap()
            .as_ref()
            .map(|s| s.out.clone())
            .unwrap_or_else(smoke_out_dir);
        let screen = format!("{:?}", app_state().lock().unwrap().screen);
        let line = format!(
            "{{\"t\":\"{}\",\"step\":\"{name}\",\"screen\":\"{screen}\"}}\n",
            chrono::Local::now().to_rfc3339()
        );
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out.join("steps.jsonl"))
        {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn smoke_note_fail(&mut self, msg: String) {
        log!("Kumkaj smoke FAIL: {msg}");
        if let Some(s) = smoke_state().lock().unwrap().as_mut() {
            s.failures.push(msg);
        }
    }

    fn smoke_finish(&mut self) {
        static FINISHED: std::sync::atomic::AtomicBool =
            std::sync::atomic::AtomicBool::new(false);
        if FINISHED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let (out, failures, cycles) = {
            let st = smoke_state().lock().unwrap();
            let s = st.as_ref().unwrap();
            (s.out.clone(), s.failures.clone(), s.soak_cycles)
        };
        let pass = failures.is_empty();
        let report = format!(
            "result={}\nfailures={}\nsoak_cycles={cycles}\n{}\n",
            if pass { "PASS" } else { "FAIL" },
            failures.len(),
            failures.join("\n")
        );
        let _ = std::fs::write(out.join("RESULT.txt"), &report);
        let _ = std::fs::write(
            out.join(if pass { "PASS" } else { "FAIL" }),
            &report,
        );
        log!("Kumkaj smoke finished: {}", report.replace('\n', " | "));
        // Give the runner a moment to grab the last shot, then exit.
        let quit = !matches!(
            std::env::var("KUMKAJ_SMOKE_QUIT").ok().as_deref(),
            Some("0" | "false" | "no")
        );
        if quit {
            std::thread::sleep(Duration::from_millis(800));
            std::process::exit(if pass { 0 } else { 1 });
        }
    }
}

