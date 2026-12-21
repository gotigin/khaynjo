/// Settings / post-setup full app-template import waiting on Owner wipe confirm.
#[derive(Clone, Debug)]
pub(crate) enum AppTemplateImportPending {
    Public { id: String },
    PackDir { dir: std::path::PathBuf, title: String },
}

/// Bill format side preview / Test bill content source.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub(crate) enum BillPreviewSource {
    #[default]
    Sample,
    /// Running order id.
    Running(String),
    /// Settled sale id.
    Sale(String),
}


/// KOT format side preview / Test KOT content source.
#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(Default)]
pub(crate) enum KotPreviewSource {
    #[default]
    Sample,
    /// Kitchen ticket id.
    Ticket(String),
}


/// A cloud sign-in made on the lock screen by an account this shop is not
/// linked to. Kept in memory only: the Owner's own PIN turns it into the
/// shop's link; any other unlock, a lock or a shop switch drops it
/// (`AppState::unlock`, `AppState::set_session`).
struct PendingCloudLink {
    /// The shop it was made for.
    books: PathBuf,
    bootstrap: cloud_api::CloudBootstrap,
    status_msg: String,
    at: std::time::Instant,
}

/// What a lock-screen cloud sign-in was started for, taken when Continue is
/// tapped (`AppState::start_cloud_sign_in`). Its answer is decided
/// (`cloud_auth::lock_sign_in`) only if, when it arrives, the same books are
/// open, nobody has been let in and the till has not locked since
/// (`lock_epoch`), and it is the latest sign-in started and was not
/// cancelled (`AppState::take_cloud_sign_in`). Otherwise nothing of it is
/// kept.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CloudSignInTicket {
    books: PathBuf,
    /// The request's number (`begin_cloud_auth_request`).
    seq: u64,
    lock_epoch: u64,
}

struct AppState {
    /// See [`PendingCloudLink`].
    pending_cloud_link: Option<PendingCloudLink>,
    /// The lock-screen cloud sign-in the screen waits for: the latest one
    /// started, until it is answered or cancelled ([`CloudSignInTicket`]).
    cloud_sign_in: Option<CloudSignInTicket>,
    /// Counts every unlock, lock and shop switch (`set_session`): a cloud
    /// sign-in's answer counts only in the lock period it was started in.
    lock_epoch: u64,
    /// The lock screen's cloud password is emptied at the next repaint: a
    /// sign-in ended (answered or cancelled), or someone was let in, or the
    /// till locked. The e-mail stays.
    lock_cloud_password_stale: bool,
    /// Another shop was opened: the lock screen's cloud fields (one set for the
    /// whole install) are emptied at the next repaint.
    lock_cloud_fields_stale: bool,
    store: Option<Store>,
    products: Vec<Product>,
    cart: Cart,
    /// Editable copy of the selected sale for owner/manager amend.
    amend_cart: Cart,
    amend_pay: PayMethod,
    sale_revisions: Vec<SaleRevision>,
    selected_table_id: Option<String>,
    /// Floor: table the toolbar (Print / View bill) applies to. Tap a tile
    /// to focus; Open / Print / View use this without needing Order open.
    floor_focus_table_id: Option<String>,
    selected_customer_id: Option<String>,
    /// Open counter-desk draft being edited (resume or re-park updates this row).
    active_counter_draft_id: Option<String>,
    /// Drafts screen cards (open counter drafts only).
    counter_drafts_rows: Vec<CounterDraftCard>,
    /// Drafts grid column preference (`0` → three columns).
    counter_drafts_columns: u8,
    customers: Vec<Customer>,
    /// Parties → Guests & messages: which CRM segment is previewed.
    crm_segment: store::CrmSegment,
    /// Order till: loyalty points to redeem on Take payment (1 pt = ₹1).
    pending_loyalty_points: i64,
    /// Order till: wallet paise to spend on Take payment.
    pending_wallet_paise: i64,
    /// Order till: voucher code + paise to redeem on Take payment.
    pending_voucher_code: String,
    pending_voucher_paise: i64,
    tables: Vec<DiningTable>,
    recent_sales: Vec<Sale>,
    staff: Vec<StaffMember>,
    session: Option<StaffMember>,
    /// Lock screen: Owner PIN vs selected Staff PIN.
    lock_as_owner: bool,
    /// Selected non-owner staff id when unlocking as Staff.
    lock_staff_id: Option<String>,
    /// Hire card only: Job chips / Add staff / hire-copy (never edit selection).
    hire_staff_role: StaffRole,
    hire_features: StaffFeatures,
    /// Edit draft for the selected person (`team_staff_id`) — screens/rights/Save.
    draft_staff_role: StaffRole,
    draft_features: StaffFeatures,
    /// Staff id selected on Team for feature edits.
    team_staff_id: Option<String>,
    /// Whether this device holds the books (shop/server) or is an extra till.
    device_role: DeviceRole,
    /// True only until the owner picks shop or extra till once.
    must_confirm_device_role: bool,
    /// DeviceSetup / Settings: follow OS language vs a fixed catalogue pick.
    language_follow_platform: bool,
    /// True while Server Mode shows the servers on this install (open one,
    /// create another, remove one).
    picking_server: bool,
    /// True while a brand-new server offers remote catalogue templates (before Owner PIN).
    awaiting_app_template: bool,
    /// Cached public catalogue rows (id, title, blurb) for Shop templates and Menu.
    catalogue_public: Vec<(String, String, String)>,
    /// Last public-index fetch error (empty when ok / idle).
    catalogue_public_error: String,
    /// Private code last successfully peeked (12 digits).
    catalogue_private_code: String,
    /// Title from private manifest peek (empty until code resolves).
    catalogue_private_title: String,
    /// Optional shop-defaults id from private/public manifest (`rajdhani`, …).
    catalogue_pending_defaults: String,
    /// Selected public template id (chip), if any.
    catalogue_selected_public_id: Option<String>,
    /// Settings → Brand: selected public app-template id (full shop import).
    settings_app_template_selected_id: Option<String>,
    /// Next folder dialog is for an app-template pack, not backup dir.
    folder_pick_for_app_template: bool,
    /// Settings import armed — Continue/Cancel before wipe + apply (`None` = idle).
    app_template_wipe_pending: Option<AppTemplateImportPending>,
    /// Settings → Brand full app-template import in flight (not Menu items-only).
    app_template_settings_import: bool,
    /// Local servers registered on this install (one books file per shop).
    local_servers: Vec<LocalServerInfo>,
    /// Settings → Backup wipe checkboxes (Owner; same categories as Windows
    /// uninstall, but only for the shop that is open).
    wipe_sel_trading: bool,
    wipe_sel_schema: bool,
    wipe_sel_ui: bool,
    /// Devices paired to this Server (Settings → Extra tills).
    lan_devices: Vec<store::LanDevice>,
    /// App data root (desktop `data_dir` or Android files dir).
    data_base: Option<PathBuf>,
    /// Settings → Printers: pool + routes being edited (saved on Save printers).
    printer_draft: print_share::DevicePrinters,
    /// Which route is focused: `bill`, `kot:` (default kitchen), or `kot:<station_id>`.
    printer_route_key: String,
    /// Settings hub: `None` = section list; `Some(id)` = that panel (printers, brand, …).
    settings_panel: Option<&'static str>,
    /// A Settings section nav item was tapped: open this section once the
    /// Settings screen is up (the switch may wait a frame for the loading veil).
    settings_panel_after_go: Option<&'static str>,
    /// Unlock lands as a tap on this nav item would (`unlocked_home_from`);
    /// `sync_chrome` runs it once.
    nav_tab_after_unlock: Option<NavTab>,
    /// Whose last selected nav item is written to the books, and which (a
    /// repaint does not write it again).
    last_nav_saved: Option<(String, NavTab)>,
    /// Settings → Printers: real printer selected (for new / edit virtual).
    printer_selected_id: Option<String>,
    /// Which saved printer's paper the Bill / KOT preview is drawn on (not
    /// a setting: the preview only; docs/PRINTER.md § Paper and preview).
    bill_preview_printer: Option<String>,
    kot_preview_printer: Option<String>,
    /// The printer open on Settings → Printers (its Width / Length shown).
    printer_paper_open: Option<String>,
    /// Pool printers checked for "Print a test page" / "Test KOT" (multi-select).
    test_printer_ids: Vec<String>,
    /// Draft values for virtual printer create/edit (inline on the VP).
    printer_vp_landscape: bool,
    printer_vp_em: f32,
    printer_vp_line: u32,
    printer_vp_side: f32,
    printer_vp_delivery: String,
    /// Content width (mm) on the virtual printer being edited.
    printer_vp_paper_width_mm: u32,
    /// Settings → Printers: selected virtual printer id (edit/delete).
    virtual_printer_sel: Option<String>,
    /// Legacy place focus key (runtime routes); not shown on Printers screen.
    printer_route_sel: Option<String>,
    /// Shop device: extra tills may pair on LAN. Off for a new shop.
    extra_tills_allowed: bool,
    /// False until Owner finishes first-run PIN setup (Server shop).
    owner_setup_complete: bool,
    /// False until Fresh/Book onboarding finishes.
    onboarding_complete: bool,
    venue_mode: VenueMode,
    client_paired: bool,
    /// Book-import wizard step: 0=choose, 1=items hint, 2=credit opening.
    onboard_step: u8,
    /// Active start template id (`custom`, `khaynjo_restaurant`, …).
    entity_template_id: String,
    /// Bill type for the open cart (Tax invoice vs Cash memo).
    money_lane: MoneyLane,
    /// Buy tab: purchase posts to AP when true.
    buy_on_account: bool,
    /// The Close day screen's report (`refresh_day_close_text`), and what its
    /// Copy copies. Nothing else writes it: shared with Reports, Back showed
    /// one screen's report on the other.
    day_close_text: String,
    /// The Reports screen's body (`load_books_report`), and what its Copy copies.
    reports_text: String,
    /// Books home stat cards (`refresh_books_overview`).
    books_cards: Option<domain::BooksOverview>,
    /// Till figure for the Books home card (same refresh as `books_cards`).
    till_balance_label: String,
    /// Inventory screen body (low stock + recent movements).
    ops_panel_text: String,
    /// Floor ops panel body (waiter filter / open calls) — not the inventory text.
    floor_ops_text: String,
    /// Floor: show only tables assigned to this waiter name (empty = all).
    floor_waiter_filter: String,
    /// Selected floor area tab (table `area` string; empty = unnamed / Other).
    floor_area_tab: String,
    /// Preferred Floor area-tab order (drag-to-swap); unknown areas append.
    floor_area_order: Vec<String>,
    /// Floor: tables per row on this device. 0 = as many as fit the screen.
    floor_columns: usize,
    /// Floor tile zoom (1.0 = default size). Used when Auto is off.
    floor_zoom: f64,
    /// When true, tiles grow/shrink to fill the visible Floor width (clamped).
    floor_zoom_auto: bool,
    /// Branches screen body (org, branch list, roll-up).
    branches_text: String,
    screen: Screen,
    status: String,
    last_receipt: String,
    /// Sale id eligible for the post-charge undo snackbar (cleared on dismiss/timeout/undo).
    undo_sale_id: Option<String>,
    undo_snack_text: String,
    undo_timer: Timer,
    /// General snackbar (info / success / warn / error) — separate from undo.
    snack_text: String,
    snack_kind: SnackKind,
    snack_timer: Timer,
    /// Auto-dismiss seconds for snacks (per signed-in user; default 10).
    snack_secs: f64,
    /// Settings → WhatsApp: why the last look at the cloud could not show
    /// the shop's number (signed out, no live cloud year, no service). None
    /// when it could.
    wa_note: Option<wa_connect::Fail>,
    /// The WhatsApp look under way was started by opening the panel, not by
    /// a tap: its answer only repaints the panel.
    wa_quiet_check: bool,
    /// Keeps the floor and kitchen live: every few seconds the tables'
    /// visit states (and minutes) refresh; a tablet pulls from the Server.
    live_timer: Timer,
    /// Every few minutes: while Meta has not approved the open shop's bill
    /// message, ask the cloud again, so the panel turns to "on" by itself.
    wa_check_timer: Timer,
    pin_buffer: String,
    /// When true, lock screen shows digits instead of bullets.
    pin_visible: bool,
    selected_sale_id: Option<String>,
    /// Last logged expense (for attaching bill photo/PDF).
    selected_expense_id: Option<String>,
    /// Pending file-dialog target for entry attachments.
    attach_pick: Option<AttachPickTarget>,
    locale: LocaleSettings,
    /// Country pack in force: tax wording and maths, pay-rail name, id label.
    fiscal: FiscalSettings,
    /// Code the seller is browsing with ‹ › on Settings, before they apply
    /// it. Empty means the hint describes the pack actually in force.
    country_browse: String,
    /// In-app venue name (empty → neutral "Your shop"). OS / package name stays Kumkaj.
    venue_title: String,
    /// `custom:…` under brand_images/, or None when no in-app mark is set.
    venue_icon_key: Option<String>,
    /// Sidebar / bottom-bar arrangement (drag to swap; saved in the books).
    nav_order: Vec<NavTab>,
    /// Chrome peers hidden from rail / bottom bar (Settings + Lock stay shown).
    nav_hidden: Vec<NavTab>,
    /// Top eye for the signed-in user (persisted, applies on every screen).
    /// Hidden → mask all money values except [`amount_keys_peek`].
    /// Visible → apply each figure’s [`amount_keys_hidden`].
    amounts_screen_hidden: bool,
    /// Keys this user hid while the screen eye is showing (persisted per user).
    amount_keys_hidden: Vec<String>,
    /// Keys this user keeps visible while the screen eye is hiding (persisted
    /// per user). Same list across screens for that user.
    amount_keys_peek: Vec<String>,
    /// Books home accordion: which section bodies are open (`today`, `bills`, …).
    books_sections_open: Vec<String>,
    /// Floor secondary accordions (`floor_ops`, `waitlist`, `resv`, `floor_add`).
    floor_sections_open: Vec<String>,
    /// Order ticket foot accordion (`table_actions`). Collapsed by default.
    order_sections_open: Vec<String>,
    /// Settings → Bill & KOT: draft kitchen-slip options (preview before Save).
    kot_slip_draft: print_share::KotSlipFormat,
    /// Which KOT kind's field typography is being edited (Bill & KOT format).
    kot_edit_kind: print_share::KotSlipKind,
    /// Which field's size/weight is focused for the selected kind.
    kot_style_field: print_share::KotStyleField,
    /// Settings → Bill & KOT format: Bill tab vs KOT tab (under the section header).
    bill_kot_tab_kot: bool,
    /// Kitchen screen: Live tickets / Recall / Stations (mutually exclusive panels).
    kitchen_panel: KitchenPanel,
    /// Draft bill lines (preview and Test bill) before Save.
    bill_slip_draft: print_share::BillSlipFormat,
    /// Which bill line's show / size / weight / align is open.
    bill_style_field: print_share::BillStyleField,
    /// When set, the open editor is a custom text line (`custom:{id}`), not
    /// [`Self::bill_style_field`].
    bill_custom_id: Option<String>,
    /// When set, the open KOT editor is a custom text line (`custom:{id}`), not
    /// [`Self::kot_style_field`].
    kot_custom_id: Option<String>,
    /// Bill format preview source: sample, or a real running order / sale id.
    bill_preview_source: BillPreviewSource,
    /// KOT format preview source: sample, or a real ticket id.
    kot_preview_source: KotPreviewSource,
    /// DeviceSetup accordions (`language`, `role`, `public_templates`).
    device_setup_sections_open: Vec<String>,
    /// Pending custom icon path from picker (before Save brand).
    draft_venue_icon_path: Option<PathBuf>,
    /// Android: a fresh backup waiting for "Save a backup copy" to be told
    /// where it goes.
    pending_backup_copy: Option<PathBuf>,
    /// Diagnostics single-file bundle waiting for Save (all platforms).
    pending_diag_export: Option<PathBuf>,
    /// None = auto-detect from name; Some(key) = built-in or custom:…
    draft_image_key: Option<String>,
    /// Expense form: how it was paid, one row per way (as many as it took).
    pay_parts: Vec<PayPart>,
    /// Open KOTs for the Kitchen screen (refreshed when the screen shows).
    open_kots: Vec<domain::KotTicket>,
    /// Kitchen stations for the Kitchen screen filter/labels.
    stations: Vec<domain::KitchenStation>,
    /// Shop categories for the Menu screen list (photo or initials avatar).
    categories: Vec<domain::Category>,
    /// Item-form picker under the name field: whether it is open, and the
    /// rows it lists for the typed name (see [`DishPick`]).
    dish_picker_open: bool,
    dish_picks: Vec<DishPick>,
    /// Bumped whenever `dish_picks` is rebuilt, so the list scrolls to the top.
    dish_picks_rev: u64,
    /// Category picker under the item form's Category field (same shape as
    /// the item picker: open/closed, rows, scroll-to-top revision).
    category_picker_open: bool,
    category_picks: Vec<CategoryPick>,
    category_picks_rev: u64,
    /// A shelf folder's photo waiting to become the photo of the category
    /// the item is filed under — kept with the name it belongs to, so it is
    /// dropped the moment the owner types a different category.
    form_category_photo: Option<(String, PathBuf)>,
    /// The Category field was filled by the app (from a picked dish), not
    /// typed — the next pick may replace it; a typed one is never replaced.
    form_category_auto: bool,
    /// Order desk search: name, alias or short code ("" = whole menu).
    menu_filter: String,
    /// Order desk: the menu dropdown under the search box is open.
    menu_pick_open: bool,
    /// Bumped when the dropdown's rows change, so it scrolls back to the top.
    menu_pick_rev: u64,
    /// The sent line the ticket's action panel is working on, and what to do
    /// with it (cancel / complimentary / move). `None` = panel closed.
    line_action: Option<(String, LineAction)>,
    /// The ticket line whose details (price, note, Cancel / NC / Move) are
    /// open. One at a time; every other line stays a single compact row.
    open_cart_line: Option<usize>,
    /// Which of the open line's fields the person typed in: only those are
    /// applied (see `RowTyped`).
    row_typed: RowTyped,
    /// Order −/+ busy chrome: `(line_index, removing)`. Progress + Cancel
    /// replace the stepper until the deferred bump finishes or Cancel.
    cart_qty_busy: Option<(usize, bool)>,
    /// Applied on `cart_qty_timer` so Progress paints before books work.
    pending_cart_bump: Option<(usize, i64)>,
    cart_qty_timer: Timer,
    /// Bill & KOT format autosave: a short timer restarted by each edit;
    /// when it fires (or the person leaves the screen) the marked drafts are
    /// written. No Save buttons to forget (owner, 2026-11-14).
    format_save_timer: Timer,
    format_save_bill: bool,
    format_save_kot: bool,
    /// Floor opened from Order to Choose / Change table. A tap returns to
    /// Order. Floor from nav does not set this — it only opens that ticket.
    picking_table: bool,
    /// `Some` = Change table (we left this table; pick opens the new ticket
    /// only). `None` = first Choose a table (seat unsent desk punches).
    picking_from_table_id: Option<String>,
    /// The field whose "type or pick" list is open, and its rows.
    /// Kept for a later paid gate. The Menu and Shop template screens do not
    /// ask for a code; a public pack imported from Menu is items-only because
    /// onboarding (`awaiting_app_template`) is the only place that applies
    /// shop settings.
    menu_priv_code: String,
    menu_priv_title: String,
    menu_priv_origin: bool,
    /// Menu → Item templates accordions that are open (`menu_public_tmpl`).
    /// Closed by default — header + ℹ only.
    menu_tmpl_open: Vec<String>,
    /// Menu → Templates: the selected public catalogue id (shows Import selected).
    menu_selected_id: Option<String>,
    /// Open Copy / Select all menu (selection_menu.rs), read at draw time.
    sel_menu: Option<SelMenuOpen>,
    suggest_open: Option<SuggestField>,
    suggest_rows: Vec<suggest::SuggestRow>,
    /// Bumped on every refresh so the list scrolls back to the top.
    suggest_rev: u64,
    /// Order-desk Kitchen dropdown: station ids in drag-drop print priority
    /// (first = highest). Persisted.
    kot_station_priority: Vec<String>,
    /// Kitchen stations currently checked (multi-select). Print order follows
    /// [`kot_station_priority`] among these. Persisted.
    kot_stations_selected: Vec<String>,
    /// The kitchen the waiter last ticked in the Order dropdown: new dishes
    /// without a menu station go there. Persisted so the next ticket does not
    /// require reopening the dropdown. Print priority never overrides it.
    kot_station_default: String,
    /// Session overlay for Kitchen dropdown picks on seated unsent lines
    /// (running line id → station id; "" = cleared). The order also stores
    /// `running_lines.station_id`; this map covers Client-before-ack and
    /// mid-action before the next reload.
    kot_line_station: std::collections::HashMap<String, String>,
    /// A staff name was picked from the list: select them on this pass.
    team_select_pending: bool,
    /// Hire form: copy setup from the named person on this pass.
    team_copy_hire_pending: bool,
    /// Edit form: copy setup from the named person onto the selected staff.
    team_copy_edit_pending: bool,
    pay_choice: PayChoice,
    /// Menu: "Import complete template" (full shelf) was tapped; asking to confirm.
    template_confirm: bool,
    /// Menu screen: the list's search ("Find in your menu").
    menu_list_filter: String,
    /// Menu screen: list only the dishes still at no price (the template
    /// imports every dish at 0 for the owner to price).
    menu_unpriced_only: bool,
    /// Item form: a good bought and sold as is (not a dish cooked here).
    form_resale: bool,
    /// KOT number and send time by KOT id, for the ticket's group headers.
    kot_heads: std::collections::HashMap<String, (i64, String)>,
    /// Raw materials the kitchen buys and uses up (never on the menu).
    raw_materials: Vec<Product>,
    /// Reorder levels the owner set (item id → whole units); others use
    /// [`store::DEFAULT_REORDER_AT`].
    reorder_levels: std::collections::HashMap<String, i64>,
    /// "Rice 0 kg, Paneer 1 kg" — what is at or below its reorder level.
    low_stock_line: String,
    /// Kitchen: "5 × Thali · 3 × Chaas" still to cook over open tickets.
    kitchen_counts_line: String,
    /// Today's totals + credit outstanding for the header line, read at most
    /// every few seconds instead of on every repaint (the outstanding sum
    /// loads every customer). Cleared whenever the books are reloaded, so a
    /// sale or a waiter's payment shows at once.
    today_cache: std::cell::RefCell<Option<(std::time::Instant, domain::DayTotals, i64)>>,
    /// Table bookings still to come (Floor screen).
    reservations: Vec<store::Reservation>,
    /// Order desk category chip (category id); `None` = all items;
    /// `Some(MENU_FREQUENT)` = Frequent strip.
    menu_category: Option<String>,
    /// Cached Frequent ranking (product ids, most sold first) + config.
    frequent_ids: Vec<String>,
    frequent_days: u32,
    frequent_limit: u32,
    /// Cancel panel: the kitchen had already cooked it (wastage).
    line_cooked: bool,
    /// Ticket's Move / merge table panel is open.
    move_panel_open: bool,
    /// Splitting the table's bill: taps on sent lines pick them
    /// (`split_pick`, running line ids) for a separate bill.
    split_mode: bool,
    split_pick: Vec<String>,
    /// Ticket's discount panel is open.
    discount_panel_open: bool,
    /// Last form FieldInput that held key focus (Tab chain; survives NavControl).
    form_tab_anchor: Option<LiveId>,
    /// Shop servers found on this Wi‑Fi (Connect screen → Find server).
    found_servers: Vec<net::FoundServer>,
    /// Category whose photo is being picked (file-dialog round trip).
    category_photo_id: Option<String>,
    /// Items taken off the menu (archived, not deleted). The Menu screen
    /// shows them with a Restore button so Remove is always reversible —
    /// the shelf's dishes are app-provided art that the app never removes.
    removed_products: Vec<domain::Product>,
    /// Category chosen via the Categories list's Use button: carried
    /// by UUID (identity), with the label it had when chosen. The
    /// form's text field is only a display of it — if the owner
    /// retypes the field, name resolution takes over again.
    form_category_id: Option<String>,
    form_category_label: String,
    /// Catalogue id loaded into the Items form. None means the form will add.
    editing_product_id: Option<String>,
    /// True from the moment a charge starts until it succeeds or fails. A
    /// double-tapped Cash button used to bill the cart twice.
    pay_in_flight: bool,
    /// A device's PIN is with the Server; a second OK waits for the answer.
    lan_sign_in_busy: bool,
    /// What the last pairing try said, on the pairing screen.
    pair_note: String,
    /// The link state the header last showed (redraw when it changes).
    lan_shown: phone::LinkState,
    /// Consecutive wrong PINs on this process. Reset by any success.
    failed_unlocks: u32,
    /// While set, unlock is refused — brute-forcing a short PIN should not be
    /// a matter of seconds. In memory only: the till is local, and a restart
    /// costing an attacker the shop's own downtime is fine.
    unlock_blocked_until: Option<std::time::Instant>,
    /// Owner must choose a new PIN before the till opens (post-migration reset).
    pin_reset_required: bool,
    /// Drill-down history (Settings → Team, …). Chrome peers use
    /// Visit history for Back / mouse / swipe / Android (`navigate_back`).
    /// Peer chrome and drill-downs push; Lock / first-run clear.
    nav_back: Vec<Screen>,
    nav_forward: Vec<Screen>,
    /// User-resized side rail width (css px). Clamped in `apply_shell_layout`.
    rail_width: f64,
    /// Tablet/desktop: side rail hidden (zero width). Bottom nav unchanged.
    rail_collapsed: bool,
    /// Which bank-books report chip is selected (must match `reports_text` body).
    books_report_kind: BooksReportKind,
    /// Reports “Today” view lens (day-close vs midnight) — not shop meta.
    report_day_lens: ReportDayLens,
}

/// Wrong PINs tolerated before [`UNLOCK_BLOCK`] kicks in.
const UNLOCK_ATTEMPT_LIMIT: u32 = 5;
const UNLOCK_BLOCK: Duration = Duration::from_secs(30);
