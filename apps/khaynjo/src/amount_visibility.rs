/// The app's default order: every nav item by its name in the app language,
/// dictionary order ignoring case (owner, 2026-11-15). The owner can still
/// reorder; this is only where a list starts.
fn default_nav_order(lang: &str) -> Vec<NavTab> {
    let mut order = NAV_TABS.to_vec();
    order.sort_by_cached_key(|t| locale::t(lang, nav_tab_label_key(*t, false)).to_lowercase());
    order
}

/// Defaults the app shipped before the name order: a saved order equal to
/// one of these was never arranged by the owner, so it takes today's default.
const SHIPPED_NAV_ORDERS: [&str; 2] = [
    "books,sell,buy,menu,floor,kitchen,sales,day_close,reports,inventory,branches,credit,settings,lock",
    "set_language,set_country,set_tills,set_brand,set_units,set_pickers,set_printers,set_bill,set_selling,team,set_alerts,set_backup,set_diag,set_privacy,books,sell,buy,menu,floor,kitchen,sales,day_close,reports,inventory,branches,credit,settings,lock",
];

/// The owner's saved order wins; unknown keys are dropped and a tab missing
/// from the saved list takes its place in the default order: right after the
/// nearest tab before it there that the saved list has, or first when none
/// is — so an older saved order never hides a newer tab. No saved order, or
/// one the app shipped and the owner never changed: the default order.
fn parse_nav_order(csv: Option<&str>, lang: &str) -> Vec<NavTab> {
    let default = default_nav_order(lang);
    let csv = csv.map(str::trim).filter(|c| !c.is_empty());
    let untouched = csv.is_none_or(|c| {
        let keys: String = c.split(',').map(str::trim).collect::<Vec<_>>().join(",");
        SHIPPED_NAV_ORDERS.contains(&keys.as_str())
    });
    if untouched {
        return default;
    }
    let mut order: Vec<NavTab> = Vec::with_capacity(NAV_TABS.len());
    for key in csv.unwrap_or("").split(',') {
        let key = key.trim();
        if let Some(tab) = NAV_TABS.iter().find(|t| nav_tab_key(**t) == key)
            && !order.contains(tab)
        {
            order.push(*tab);
        }
    }
    for (i, tab) in default.iter().enumerate() {
        if order.contains(tab) {
            continue;
        }
        let after = default[..i]
            .iter()
            .rev()
            .find_map(|prev| order.iter().position(|t| t == prev));
        order.insert(after.map_or(0, |p| p + 1), *tab);
    }
    order
}

/// Order and hidden tabs from the saved CSVs. A tab that starts hidden
/// ([`nav_tab_default_hidden`]) and is not in the saved order was never
/// shown to this shop's owner — it is hidden, so an upgrade adds no slots to
/// the rail / bottom bar. Saving the layout writes it into both lists.
fn parse_nav_layout(
    order_csv: Option<&str>,
    hidden_csv: Option<&str>,
    lang: &str,
) -> (Vec<NavTab>, Vec<NavTab>) {
    let order = parse_nav_order(order_csv, lang);
    let mut hidden = parse_nav_hidden(hidden_csv);
    let saved: Vec<&str> = order_csv
        .map(|c| c.split(',').map(str::trim).collect())
        .unwrap_or_default();
    for tab in NAV_TABS {
        if nav_tab_default_hidden(tab) && !saved.contains(&nav_tab_key(tab)) && !hidden.contains(&tab) {
            hidden.push(tab);
        }
    }
    (order, hidden)
}

fn nav_order_csv(order: &[NavTab]) -> String {
    order.iter().map(|t| nav_tab_key(*t)).collect::<Vec<_>>().join(",")
}

/// Floor area tab order from books meta. Empty fields are the unnamed area.
fn parse_floor_area_order(csv: Option<&str>) -> Vec<String> {
    let Some(csv) = csv else {
        return Vec::new();
    };
    // Keep empty tokens (unnamed area); trim only non-empty names.
    csv.split(',')
        .map(|p| {
            let t = p.trim();
            if t.is_empty() {
                String::new()
            } else {
                t.to_string()
            }
        })
        .collect()
}

fn floor_area_order_csv(order: &[String]) -> String {
    order.join(",")
}

/// Preferred order first (that still exist), then any new areas in discovery order.
fn order_floor_areas(present: &[String], preferred: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(present.len());
    for p in preferred {
        if present.iter().any(|a| a == p) && !out.iter().any(|a| a == p) {
            out.push(p.clone());
        }
    }
    for a in present {
        if !out.iter().any(|x| x == a) {
            out.push(a.clone());
        }
    }
    out
}

/// Peers that must stay on the chrome (cannot be hidden in Sidebar settings).
fn nav_tab_always_visible(tab: NavTab) -> bool {
    matches!(tab, NavTab::Settings | NavTab::Lock)
}

fn parse_nav_hidden(csv: Option<&str>) -> Vec<NavTab> {
    let mut hidden = Vec::new();
    if let Some(csv) = csv {
        for key in csv.split(',') {
            let key = key.trim();
            if let Some(tab) = NAV_TABS.iter().find(|t| nav_tab_key(**t) == key)
                && !nav_tab_always_visible(*tab)
                && !hidden.contains(tab)
            {
                hidden.push(*tab);
            }
        }
    }
    hidden
}

fn nav_hidden_csv(hidden: &[NavTab]) -> String {
    hidden
        .iter()
        .filter(|t| !nav_tab_always_visible(**t))
        .map(|t| nav_tab_key(*t))
        .collect::<Vec<_>>()
        .join(",")
}

fn nav_tab_is_visible(hidden: &[NavTab], tab: NavTab) -> bool {
    nav_tab_always_visible(tab) || !hidden.contains(&tab)
}

/// Chrome slot order: `nav_order` with hidden peers removed.
fn nav_display_order(order: &[NavTab], hidden: &[NavTab]) -> Vec<NavTab> {
    order
        .iter()
        .copied()
        .filter(|t| nav_tab_is_visible(hidden, *t))
        .collect()
}

/// What the signed-in **person** may open in the chrome (job/screens/rights —
/// not DeviceRole). Client vs Server only changes how writes reach the books.
#[derive(Clone, Copy, Debug, Default)]
struct NavCaps {
    sell: bool,
    items: bool,
    sales: bool,
    credit: bool,
    floor: bool,
    kitchen: bool,
    inventory: bool,
    branches: bool,
    is_owner: bool,
    /// Shop Settings sections (Printers, Bill & KOT, Backup, …).
    shop_settings: bool,
    /// Team screen: manage staff, or only one's own PIN.
    team_screen: bool,
    /// Any unlocked session — Settings shell (My PIN) even without shop admin.
    signed_in: bool,
    /// Floor / Kitchen peers: Khaynjo always runs tables and kitchen
    /// (`VenueMode::Restaurant`). Hide them from Settings → Sidebar.
    floor_on: bool,
    branch_count: usize,
}

impl NavCaps {
    fn from_session(
        session: Option<&StaffMember>,
        floor_on: bool,
        branch_count: usize,
    ) -> Self {
        match session {
            Some(s) => Self {
                sell: s.can_access_sell(),
                items: s.can_access_items(),
                sales: s.can_access_sales(),
                credit: s.can_access_credit(),
                floor: s.can_access_floor() || s.is_owner(),
                kitchen: s.can_access_kitchen() || s.is_owner(),
                inventory: s.can_access_inventory() || s.is_owner(),
                branches: s.can_access_branches() || s.is_owner(),
                is_owner: s.is_owner(),
                shop_settings: s.can_access_settings(),
                team_screen: s.can_manage_team() || s.can_change_own_credentials(),
                signed_in: true,
                floor_on,
                branch_count,
            },
            None => Self {
                floor_on,
                branch_count,
                ..Self::default()
            },
        }
    }

    fn books_ok(self) -> bool {
        self.sales || self.is_owner || self.items
    }

    fn buy_ok(self) -> bool {
        self.inventory || self.sales || self.is_owner
    }
}

/// Day totals strip ("Today: …") — Owner and anyone with Sales access.
/// Waiters / cashiers by default never see the shop's day's business.
fn session_may_see_today(session: Option<&StaffMember>) -> bool {
    match session {
        Some(s) => s.is_owner() || s.can_access_sales(),
        None => false,
    }
}

/// Counter (Take payment) dock — Settle right not Denied (Owner always may).
fn session_may_settle(session: Option<&StaffMember>) -> bool {
    match session {
        Some(s) => !matches!(
            s.rights().level(domain::Right::Settle),
            domain::RightLevel::Denied
        ),
        None => false,
    }
}

/// Print the bill **again** — Reprint right not Denied.
/// First print does not use this; see [`session_may_print_bill`].
fn session_may_reprint(session: Option<&StaffMember>) -> bool {
    match session {
        Some(s) => !matches!(
            s.rights().level(domain::Right::Reprint),
            domain::RightLevel::Denied
        ),
        None => false,
    }
}

/// Print bill on Order / Floor: first print allowed without Reprint;
/// printing again requires Reprint not Denied. Store still checks PIN when
/// WithApproval on a reprint (`print_running_bill`).
fn session_may_print_bill(session: Option<&StaffMember>, already_printed: bool) -> bool {
    if already_printed {
        session_may_reprint(session)
    } else {
        session.is_some()
    }
}

/// True when this peer may appear for the signed-in person on this device.
fn nav_tab_permitted(tab: NavTab, caps: NavCaps) -> bool {
    match tab {
        NavTab::Lock => true,
        // Signed-in → Settings shell (My PIN at minimum). Shop-admin hub rows
        // stay gated by can_access_settings inside the screen.
        NavTab::Settings => caps.signed_in,
        NavTab::Sell | NavTab::Drafts => caps.sell,
        NavTab::Books => caps.books_ok(),
        NavTab::Buy => caps.buy_ok(),
        NavTab::Menu => caps.items,
        NavTab::Floor => caps.floor && caps.floor_on,
        NavTab::Kitchen => caps.kitchen && caps.floor_on,
        NavTab::Sales => caps.sales,
        NavTab::DayClose | NavTab::Reports => caps.sales || caps.is_owner,
        NavTab::Inventory => caps.inventory,
        NavTab::Branches => caps.branches && caps.branch_count > 1,
        NavTab::Credit => caps.credit,
        // Team & PINs: staff who manage others, or only their own PIN.
        NavTab::Team => caps.team_screen,
        NavTab::SetLanguage
        | NavTab::SetCountry
        | NavTab::SetTills
        | NavTab::SetBrand
        | NavTab::SetUnits
        | NavTab::SetPickers
        | NavTab::SetPrinters
        | NavTab::SetBill
        | NavTab::SetSelling
        | NavTab::SetAlerts
        | NavTab::SetWhatsapp
        | NavTab::SetSms
        | NavTab::SetCloud
        | NavTab::SetBackup
        | NavTab::SetDiag
        | NavTab::SetUpdates
        | NavTab::SetPrivacy => caps.shop_settings,
    }
}

/// Chrome slots: preference order, minus user-hidden, minus no-access peers.
fn nav_chrome_order(order: &[NavTab], hidden: &[NavTab], caps: NavCaps) -> Vec<NavTab> {
    nav_display_order(order, hidden)
        .into_iter()
        .filter(|t| nav_tab_permitted(*t, caps))
        .collect()
}

/// Live chrome order for paint / click mapping (preference + rights).
fn current_nav_chrome_order() -> Vec<NavTab> {
    let st = app_state().lock().unwrap();
    nav_chrome_order_from(&st)
}

fn nav_caps_from(st: &AppState) -> NavCaps {
    let branch_count = st
        .store
        .as_ref()
        .and_then(|s| s.list_branches().ok())
        .map(|b| b.len())
        .unwrap_or(1);
    NavCaps::from_session(
        st.session.as_ref(),
        st.venue_mode.creates_kot(),
        branch_count,
    )
}

fn nav_chrome_order_from(st: &AppState) -> Vec<NavTab> {
    nav_chrome_order(&st.nav_order, &st.nav_hidden, nav_caps_from(st))
}

fn screen_for_nav_tab(tab: NavTab) -> Screen {
    match tab {
        NavTab::Books => Screen::Books,
        NavTab::Sell => Screen::Pos,
        NavTab::Drafts => Screen::Drafts,
        NavTab::Buy => Screen::Buy,
        NavTab::Menu => Screen::Menu,
        NavTab::Floor => Screen::Floor,
        NavTab::Kitchen => Screen::Kitchen,
        NavTab::Sales => Screen::Sales,
        NavTab::DayClose => Screen::DayClose,
        NavTab::Reports => Screen::Reports,
        NavTab::Inventory => Screen::Inventory,
        NavTab::Branches => Screen::Branches,
        NavTab::Credit => Screen::Credit,
        NavTab::Team => Screen::Team,
        NavTab::Settings => Screen::Settings,
        NavTab::Lock => Screen::Lock,
        // Settings sections open on the Settings screen.
        _ => Screen::Settings,
    }
}

/// The nav item this person last had selected on this device, while they
/// may still open it: on the bar, or a Settings item they have the rights
/// for. Lock is never kept.
fn remembered_nav_tab(st: &AppState) -> Option<NavTab> {
    let user = st.session.as_ref().map(lan_key)?;
    let key = st.store.as_ref()?.last_nav_key(&user).ok().flatten()?;
    let tab = NAV_TABS
        .iter()
        .copied()
        .find(|t| nav_tab_key(*t) == key.trim())?;
    let open = nav_chrome_order_from(st).contains(&tab)
        || (nav_tab_default_hidden(tab) && nav_tab_permitted(tab, nav_caps_from(st)));
    (tab != NavTab::Lock && open).then_some(tab)
}

/// The first item this person may open: never Lock, never a Settings
/// section or Team even when the owner put one first on the bar (staff
/// without Books rights must not land on Day book with every hub row) —
/// unless that is all they may open.
fn first_allowed_work_tab(st: &AppState) -> Option<NavTab> {
    let order = nav_chrome_order_from(st);
    let work = order
        .iter()
        .copied()
        .find(|t| *t != NavTab::Lock && !nav_tab_default_hidden(*t));
    work.or_else(|| order.iter().copied().find(|t| *t != NavTab::Lock))
}

/// Where Unlock lands: the nav item this person last had selected on this
/// device; the first time, the first item they may open. Never a fixed
/// screen such as Day book — the owner sets the order, each person picks
/// their item (owner, 2026-11-15). `sync_chrome` then runs the landing as
/// a tap on that item would.
fn unlocked_home_from(st: &mut AppState) -> Screen {
    let tab = remembered_nav_tab(st).or_else(|| first_allowed_work_tab(st));
    st.nav_tab_after_unlock = tab;
    tab.map(screen_for_nav_tab).unwrap_or(Screen::Lock)
}

/// Where a brand-new shop lands when setup is done: Menu, the first job
/// (add the dishes), when this person may open it. Before 2026-12-22 a
/// new shop opened on the first item of the side bar in alphabetical
/// order, "Buy / Goods received". Later unlocks use [`unlocked_home_from`].
fn new_shop_home_from(st: &mut AppState) -> Screen {
    if remembered_nav_tab(st).is_none() && nav_chrome_order_from(st).contains(&NavTab::Menu) {
        st.nav_tab_after_unlock = Some(NavTab::Menu);
        return Screen::Menu;
    }
    unlocked_home_from(st)
}

/// After roster sync updates session features: may they remain on `screen`?
/// Lock / DeviceSetup / Onboard / ClientPair are never bounced.
fn session_may_stay_on(screen: Screen, st: &AppState) -> bool {
    if matches!(
        screen,
        Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
    ) {
        return true;
    }
    let Some(session) = st.session.as_ref() else {
        return false;
    };
    let caps = nav_caps_from(st);
    match screen {
        Screen::Pos | Screen::Drafts => caps.sell,
        Screen::Menu => caps.items,
        Screen::Books => caps.books_ok(),
        Screen::Buy => caps.buy_ok(),
        Screen::Floor => caps.floor && caps.floor_on,
        Screen::Kitchen => caps.kitchen && caps.floor_on,
        Screen::Sales => caps.sales,
        Screen::DayClose | Screen::Reports => caps.sales || caps.is_owner,
        Screen::Inventory => caps.inventory,
        Screen::Branches => caps.branches && caps.branch_count > 1,
        Screen::Credit => caps.credit,
        Screen::Team => session.can_manage_team() || session.can_change_own_credentials(),
        Screen::Settings => session.can_open_settings_shell(),
        Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair => true,
    }
}

/// First main work peer this session may open (Sell/Floor/…), or Lock if none.
fn first_allowed_work_screen(st: &AppState) -> Screen {
    first_allowed_work_tab(st)
        .map(screen_for_nav_tab)
        .unwrap_or(Screen::Lock)
}

/// Password-style mask: every non-space character becomes a bullet so the
/// string keeps roughly the same width (no peek at figures when hidden).
/// **Only** for money values — never feed labels, headings, counts, or prose.
fn mask_sensitive_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_whitespace() || is_bidi_mark(c) { c } else { '●' })
        .collect()
}

/// An invisible direction mark (LRM, RLM, ALM, an embedding or an isolate).
/// Right-to-left packs start a phrase with RLM (`\u{200F}3 بل`, "3 bills"):
/// it is no currency, and it stays put when a figure is masked.
fn is_bidi_mark(c: char) -> bool {
    matches!(
        c,
        '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Show `text` or bullet-mask it. Prefer [`display_money`] at call sites.
fn display_sensitive(text: &str, visible: bool) -> String {
    if visible {
        text.to_string()
    } else {
        mask_sensitive_text(text)
    }
}

/// Canonical path for a **discrete money figure** (books value, today slot, etc.).
/// Labels / headings / placeholders / counts / prose must never go through this.
fn display_money(text: &str, visible: bool) -> String {
    display_sensitive(text, visible)
}

/// Split `₹50.00 (2)` → (`₹50.00`, Some(`(2)`)); plain values keep no count.
fn split_trailing_count(v: &str) -> (&str, Option<&str>) {
    let t = v.trim();
    if let Some((rest, count)) = t.rsplit_once(' ')
        && count.starts_with('(')
        && count.ends_with(')')
        && count.len() > 2
        && count[1..count.len() - 1]
            .chars()
            .all(|c| c.is_ascii_digit())
    {
        (rest, Some(count))
    } else {
        (t, None)
    }
}

/// True when `v` is a formatted money amount (`₹120.00`, `€1 234,50`, `CHF1'234.50`),
/// optionally with a trailing `(N)` count. Rejects bare counts (`"3"`), times
/// (`12:30`), prose (`3 parcels`), and invoice-like ids.
fn looks_like_money_value(v: &str) -> bool {
    let (core, _) = split_trailing_count(v);
    // Direction marks are invisible: `\u{200F}3` is a bare count, and a
    // mark before or after a figure (`₹1,200.00\u{200F}`) leaves it money.
    let core: String = core.chars().filter(|c| !is_bidi_mark(*c)).collect();
    let core = core.as_str();
    if core.is_empty() {
        return false;
    }
    let rest = core
        .strip_prefix('-')
        .or_else(|| core.strip_prefix('+'))
        .unwrap_or(core);
    let Some(digit_start) = rest.find(|c: char| c.is_ascii_digit()) else {
        return false;
    };
    let prefix = &rest[..digit_start];
    let number = &rest[digit_start..];
    // `{symbol}{number}` — symbol is short (₹, $, CHF, KSh, د.ك) and has no spaces.
    if prefix.is_empty()
        || prefix.chars().count() > 5
        || prefix.contains(|c: char| c.is_whitespace())
        || prefix.contains(':')
        || prefix.contains('·')
        || prefix.contains('→')
    {
        return false;
    }
    // One Latin letter is a table code (`D1`), not a currency (`₹`, `CHF`, `Rs.`).
    if prefix.chars().count() == 1 && prefix.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    number
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c == '.' || c == '\'' || c == ' ')
        && number.chars().any(|c| c.is_ascii_digit())
}

/// Mask only whitespace-separated money tokens; leave labels and prose.
fn mask_money_tokens(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|part| {
            let trimmed_end = part.trim_end();
            let ws = &part[trimmed_end.len()..];
            if looks_like_money_value(trimmed_end) {
                format!("{}{}", mask_sensitive_text(trimmed_end), ws)
            } else {
                part.to_string()
            }
        })
        .collect()
}

/// Mask a Kv **value**: whole money figures (incl. space-grouped) → bullets;
/// keep trailing `(N)` counts and any non-money text.
fn mask_kv_amount(v: &str) -> String {
    let (core, count) = split_trailing_count(v);
    if looks_like_money_value(core) {
        let masked = mask_sensitive_text(core);
        match count {
            Some(c) => format!("{masked} {c}"),
            None => masked,
        }
    } else {
        mask_money_tokens(v)
    }
}

const BOOKS_SECTION_KEYS: &[&str] = &["today", "bills", "payments", "outstanding", "bank"];

fn parse_books_sections(csv: Option<&str>) -> Vec<String> {
    let Some(raw) = csv.filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in raw.split(',') {
        let key = key.trim();
        if BOOKS_SECTION_KEYS.contains(&key) && !out.iter().any(|k| k == key) {
            out.push(key.to_string());
        }
    }
    out
}

fn books_sections_csv(open: &[String]) -> String {
    open.join(",")
}

fn parse_amount_keys_hidden(csv: Option<&str>) -> Vec<String> {
    let Some(raw) = csv.filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in raw.split(',') {
        let key = key.trim();
        // Books slots (`books_in`, …) and report Kv keys (`kv:Bank`, …).
        // Commas cannot appear inside a key (CSV delimiter).
        if key.is_empty() {
            continue;
        }
        if !out.iter().any(|k| k == key) {
            out.push(key.to_string());
        }
    }
    out
}

/// Stable amount-visibility key for a ReportText Kv money row.
fn report_kv_amount_key(label: &str) -> String {
    format!("kv:{}", label.trim().replace(',', " "))
}

/// Persist a per-figure eye toggle for the signed-in user (no UI sync).
fn toggle_amount_key_prefs(key: &str) {
    let mut st = app_state().lock().unwrap();
    let user = st.session.as_ref().map(lan_key);
    if st.amounts_screen_hidden {
        if let Some(i) = st.amount_keys_peek.iter().position(|k| k == key) {
            st.amount_keys_peek.remove(i);
        } else {
            st.amount_keys_peek.push(key.to_string());
        }
        if let (Some(store), Some(user)) = (st.store.as_ref(), user.as_deref()) {
            let _ = store.set_amount_keys_peek_csv(
                user,
                &amount_keys_hidden_csv(&st.amount_keys_peek),
            );
        }
    } else {
        if let Some(i) = st.amount_keys_hidden.iter().position(|k| k == key) {
            st.amount_keys_hidden.remove(i);
        } else {
            st.amount_keys_hidden.push(key.to_string());
        }
        if let (Some(store), Some(user)) = (st.store.as_ref(), user.as_deref()) {
            let _ = store.set_amount_keys_hidden_csv(
                user,
                &amount_keys_hidden_csv(&st.amount_keys_hidden),
            );
        }
    }
}

fn amount_keys_hidden_csv(hidden: &[String]) -> String {
    hidden.join(",")
}

/// Whether one money **value** key should show its digits right now.
///
/// Encodes the screen-eye vs per-figure rules (see `docs/DEV.md` § Amount visibility):
/// - Screen icon **hidden** (`screen_hidden`) → values hidden by default; only keys in
///   `keys_peek` (session) are temporarily revealed.
/// - Screen icon **visible** → apply each figure's own persisted state: hide only keys
///   in `keys_hidden`. The screen eye does **not** force every figure visible.
///
/// Labels / headings / placeholders / counts / prose are out of scope — callers must
/// mask money only ([`display_money`], [`paint_amount_value`], ReportText Kv eyes).
fn amount_key_visible(
    screen_hidden: bool,
    keys_hidden: &[String],
    keys_peek: &[String],
    key: &str,
) -> bool {
    if screen_hidden {
        keys_peek.iter().any(|k| k == key)
    } else {
        !keys_hidden.iter().any(|k| k == key)
    }
}

/// Font Awesome solid (`WorldFonts` icons member).
/// Shown amounts: eye. Hidden amounts: lock (eye-slash looked odd at 14px).
const EYE_MARK_OPEN: &str = "\u{f06e}";
const EYE_MARK_HIDDEN: &str = "\u{f023}";

fn eye_glyph(visible: bool) -> &'static str {
    if visible {
        EYE_MARK_OPEN
    } else {
        EYE_MARK_HIDDEN
    }
}

/// Placeholder like `Phone (+91)` from the active country pack.
fn phone_placeholder(label: &str, country_code: &str) -> String {
    let dial = fiscal::calling_code(country_code);
    if dial.is_empty() {
        label.to_string()
    } else {
        format!("{label} ({dial})")
    }
}

/// Prepend the pack's calling code when the typed phone has no `+`.
fn with_calling_code(phone: &str, country_code: &str) -> String {
    let p = phone.trim();
    if p.is_empty() {
        return String::new();
    }
    if p.starts_with('+') {
        return p.to_string();
    }
    let dial = fiscal::calling_code(country_code);
    if dial.is_empty() {
        return p.to_string();
    }
    let local = p.trim_start_matches('0').trim();
    if local.is_empty() {
        return p.to_string();
    }
    format!("{dial}{local}")
}

fn nav_tab_for(screen: Screen) -> Option<NavTab> {
    match screen {
        Screen::Books => Some(NavTab::Books),
        Screen::Pos => Some(NavTab::Sell),
        Screen::Drafts => Some(NavTab::Drafts),
        Screen::Floor => Some(NavTab::Floor),
        Screen::Kitchen => Some(NavTab::Kitchen),
        Screen::Buy => Some(NavTab::Buy),
        Screen::Menu => Some(NavTab::Menu),
        Screen::Sales => Some(NavTab::Sales),
        Screen::DayClose => Some(NavTab::DayClose),
        Screen::Reports => Some(NavTab::Reports),
        Screen::Inventory => Some(NavTab::Inventory),
        Screen::Branches => Some(NavTab::Branches),
        Screen::Credit => Some(NavTab::Credit),
        // Team lives under Settings (hub → Team); keep Settings highlighted.
        Screen::Team | Screen::Settings => Some(NavTab::Settings),
        Screen::Lock => Some(NavTab::Lock),
        Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair => None,
    }
}

/// Whether a screen may sit on (or receive) visit history.
/// Lock and Onboard never keep history — entering **or** leaving them
/// clears stacks (`set_screen`) so Back cannot reopen setup after the
/// main screen. Peer chrome and drill-downs both push via `go` / `go_peer`.
fn screen_keeps_history(screen: Screen) -> bool {
    !matches!(screen, Screen::Lock | Screen::Onboard)
}

/// Setup steps that sit under another step. The header ‹ is the back control
/// (same as every other nested screen). Lock stays bare (no header) but mouse
/// / Android Back still leaves via empty-stack → DeviceSetup.
fn setup_shows_header_back(st: &AppState) -> bool {
    match st.screen {
        Screen::Onboard => !st.onboarding_complete,
        Screen::ClientPair => true,
        Screen::DeviceSetup => {
            st.picking_server
                || st
                    .device_setup_sections_open
                    .iter()
                    .any(|k| k == "language")
                || !st.nav_back.is_empty()
        }
        _ => false,
    }
}

/// In-screen overlays Back dismisses **before** popping `nav_back`
/// (Settings section, Order sheets, Floor pick). Screen-scoped so a peer
/// jump cannot leave a phantom layer. Separate screens reached via `go`
/// (Team) relies on visit history for ‹.
fn in_screen_nested_layer(st: &AppState) -> bool {
    (st.screen == Screen::Settings && st.settings_panel.is_some())
        || (st.screen == Screen::Pos
            && (st.line_action.is_some() || st.move_panel_open || st.split_mode))
        || (st.screen == Screen::Floor && st.picking_table)
}

/// Header ‹ — browser-style. Show whenever Back can do something:
/// visit history non-empty, or an in-screen layer to dismiss, or nested
/// setup. Hide only on the visit root (first unlocked screen, empty stack,
/// no overlay). Same affordance on every OS; platform Back/Forward share
/// `navigate_back` / `navigate_forward`.
fn header_back_visible(st: &AppState) -> bool {
    let header_on = !matches!(
        st.screen,
        Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
    );
    if setup_shows_header_back(st) {
        return true;
    }
    if !header_on {
        return false;
    }
    in_screen_nested_layer(st) || !st.nav_back.is_empty()
}
