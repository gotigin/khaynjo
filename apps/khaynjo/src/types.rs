/// One row of the item form's category picker.
#[derive(Clone, Debug, PartialEq)]
enum CategoryPick {
    /// Use what was typed as a new category (created when the item saves).
    New(String),
    /// One of the owner's categories, by UUID.
    Mine(String),
}

/// How often the floor, kitchen and order desk ask for fresh books (seconds).
/// Kept short so a paired till sees the Server's KOTs / tables without a long wait.
const LIVE_REFRESH_SECS: f64 = 3.0;

/// How often the app asks again whether Meta approved the shop's WhatsApp
/// bill message, while it waits (seconds).
const WA_TEMPLATE_CHECK_SECS: f64 = 15.0 * 60.0;

/// Kitchen screen panel (tabs — not one long scroll burying Recall/Stations).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum KitchenPanel {
    #[default]
    Live,
    Recall,
    Stations,
}

/// What the ticket's action panel does to one sent line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineAction {
    /// Cancel after KOT (reason, cooked or not, quantity).
    Cancel,
    /// Cancel every line marked on the ticket — one reason, one slip per kitchen.
    CancelBatch,
    /// Make complimentary (NC) — or charge again when it already is.
    Complimentary,
    /// Move to another table.
    Move,
}

/// One floor row: an area heading, or a row of table tiles (indexes into
/// `tables`, as many as the chosen columns — no upper limit).
/// Production Floor paints one selected area tab; this shape stays for
/// unit tests of the older multi-area row algorithm.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
enum FloorRow {
    Area(String),
    Tiles(Vec<usize>),
}

/// Every floor table tile is this size (css px) at zoom 1.0. Zoom −/+ and
/// Auto scale width and height together (same aspect). More columns than
/// fit still scroll sideways.
const FLOOR_TILE_W: f64 = 280.0;
const FLOOR_TILE_H: f64 = 178.0;
/// Gap between tiles across, and between rows (the row's bottom padding).
const FLOOR_TILE_GAP: f64 = 10.0;
/// Manual / Auto floor zoom clamps (1.0 = [`FLOOR_TILE_W`] × [`FLOOR_TILE_H`]).
const FLOOR_ZOOM_MIN: f64 = 0.55;
const FLOOR_ZOOM_MAX: f64 = 1.75;
const FLOOR_ZOOM_STEP: f64 = 0.1;
/// Tile slots in one row template. Only the columns on screen are drawn into
/// them (the rest of a wide row is a spacer), so this bounds the columns
/// *visible at once* (24 × 290 ≈ 7000px), not the columns a row may have.
const FLOOR_ROW_SLOTS: usize = 24;

/// Content width the shell lays screens out at (set by `apply_shell_layout`).
fn content_width() -> &'static Mutex<f64> {
    static W: OnceLock<Mutex<f64>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(760.0))
}

/// Columns the floor grid last drew with (taps map through the same count).
fn floor_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(1))
}

/// The column the floor grid's first tile slot last drew (scrolled sideways,
/// slot 0 is not column 0) — taps map slot → column through it.
fn floor_first_col() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(0))
}

/// The Floor tables' sideways viewport: `(left, width)` of `floor_scroll`
/// on screen, set every event (like [`page_viewport`] for the page).
fn floor_hviewport() -> &'static Mutex<(f64, f64)> {
    static V: OnceLock<Mutex<(f64, f64)>> = OnceLock::new();
    V.get_or_init(|| Mutex::new((0.0, 0.0)))
}

/// One way an expense was paid: the method and the amount as typed (blank
/// = whatever is left of the total).
#[derive(Clone, Debug, PartialEq, Eq)]
struct PayPart {
    method: PayMethod,
    amount: String,
}

impl Default for PayPart {
    fn default() -> Self {
        Self { method: PayMethod::Cash, amount: String::new() }
    }
}

/// Methods an expense can be paid by, in chip order.
const PART_METHODS: [PayMethod; 4] = [PayMethod::Cash, PayMethod::Upi, PayMethod::Card, PayMethod::Bank];

/// Paise covered by pending loyalty / wallet / voucher on the till.
fn pending_till_redeem_paise(st: &AppState) -> i64 {
    st.pending_loyalty_points.saturating_mul(100)
        + st.pending_wallet_paise.max(0)
        + st.pending_voucher_paise.max(0)
}

/// Keep cart.discount in sync with pending till redemptions (Amount, no PIN).
fn apply_pending_till_discount(st: &mut AppState) {
    let paise = pending_till_redeem_paise(st);
    if paise <= 0 {
        if st
            .cart
            .discount
            .as_ref()
            .is_some_and(|d| d.reason.starts_with("Till redeem"))
        {
            st.cart.discount = None;
            st.cart.charge_total = None;
        }
        return;
    }
    let mut bits = Vec::new();
    if st.pending_loyalty_points > 0 {
        bits.push(format!("{} pts", st.pending_loyalty_points));
    }
    if st.pending_wallet_paise > 0 {
        bits.push(format!("wallet {}", st.money(Money(st.pending_wallet_paise))));
    }
    if st.pending_voucher_paise > 0 {
        bits.push(format!(
            "voucher {} {}",
            st.pending_voucher_code,
            st.money(Money(st.pending_voucher_paise))
        ));
    }
    st.cart.charge_total = None;
    st.cart.discount = Some(domain::BillDiscount {
        kind: domain::DiscountKind::Amount(paise),
        reason: format!("Till redeem · {}", bits.join(" · ")),
        approval_pin: String::new(),
    });
}

/// The parts as (method, paise), adding up to `total`. One part may be
/// blank: it takes what is left. Parts by the same way are merged.
fn settle_pay_parts(total: i64, parts: &[PayPart], currency: &str) -> Result<Vec<(PayMethod, i64)>, String> {
    if total <= 0 {
        return Err("Type the amount first".into());
    }
    // No ways at all is the one blank Cash way the form starts with.
    if parts.is_empty() {
        return Ok(vec![(PayMethod::Cash, total)]);
    }
    let mut known = 0i64;
    let mut blank: Option<PayMethod> = None;
    let mut out: Vec<(PayMethod, i64)> = Vec::new();
    for part in parts {
        if part.amount.trim().is_empty() {
            if blank.is_some() {
                return Err("Only one way can be left blank (it takes the rest)".into());
            }
            blank = Some(part.method);
            continue;
        }
        let paise = locale::parse_major_input(part.amount.trim(), currency)?;
        if paise <= 0 {
            return Err("Each way needs an amount above zero".into());
        }
        known += paise;
        out.push((part.method, paise));
    }
    match blank {
        Some(method) => {
            let rest = total - known;
            if rest <= 0 {
                return Err("The other ways already cover the amount — remove the blank one".into());
            }
            out.push((method, rest));
        }
        None if known != total => {
            return Err(format!(
                "The ways add up to {:.2}, not {:.2}",
                known as f64 / 100.0,
                total as f64 / 100.0
            ));
        }
        None => {}
    }
    let mut merged: Vec<(PayMethod, i64)> = Vec::new();
    for (m, a) in out {
        match merged.iter_mut().find(|(mm, _)| *mm == m) {
            Some(slot) => slot.1 += a,
            None => merged.push((m, a)),
        }
    }
    Ok(merged)
}

/// How the bill is paid, one tap on the ticket. A single method takes the
/// whole bill; Split opens the per-method amounts.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum PayChoice {
    #[default]
    Cash,
    Upi,
    Card,
    Credit,
    Split,
}

/// `SuggestRow::subtitle` of a printer checklist's only row when no printer
/// is saved: drawn as a Find printers button (`FindItem`), never a checkbox.
const FIND_PRINTERS_ROW: &str = "@find_printers";

/// A field whose value is usually something the shop already has. Each
/// has a [`SuggestList`] right under its input (see `suggest.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SuggestField {
    MoveTable,
    LineTable,
    TableArea,
    MenuStation,
    /// Order desk: station for unsent dishes that have none on the menu item.
    KotStation,
    MenuUnit,
    MenuTax,
    MenuGroup,
    BuyItem,
    BuySupplier,
    InvItem,
    CreditParty,
    TeamPick,
    /// Team → Add: copy role/title/features from an existing person.
    TeamCopyHire,
    /// Team → Edit: copy role/title/features onto the selected person.
    TeamCopyEdit,
    /// Team → selected person: which kitchen stations they may use (checklist).
    TeamKotStations,
    ConvFrom,
    ConvTo,
    BranchSwitch,
    BuyUnit,
    Country,
    DeliveryBy,
    PrinterTarget,
    /// Kitchen screen: pick a station to remove.
    StationRemove,
    /// Settings → Areas · stations: same list, own field.
    SettingsStationRemove,
    /// Order desk: customer / khata party name.
    CustomerName,
    /// Floor: reservation preferred table.
    ResvTable,
    /// Floor: filter tiles by waiter / staff name.
    FloorWaiter,
    /// Settings: bulk price by category name.
    BulkCat,
    /// Floor: tables per row (Fit screen, 1, 2 … or any typed number).
    FloorColumns,
    /// Settings → Printers: which place (Bill / kitchen) is being edited.
    PrinterPlace,
    /// Settings → Places: check printers (× format) for the focused place.
    PrinterAssign,
    /// Kitchen stations: pick which station gets virtual printers + First/All.
    StationPrint,
    /// Kitchen stations: multi-check virtual printers for the focused station.
    StationVps,
    /// Bill & KOT → Bill: real printers that may print the bill.
    BillPrinters,
    /// Settings → Printers: which pool printers get a test page.
    TestPrinters,
    /// Bill & KOT → KOT: which pool printers get a Test KOT.
    KotTestPrinters,
    /// Bill & KOT → Bill: the paper in each bill printer (OS document).
    BillPreviewPaper,
    /// Bill & KOT → KOT: the paper in each kitchen printer (OS document).
    KotPreviewPaper,
    /// Bill & KOT → Bill: sample vs real open order / settled sale for preview.
    BillPreviewSource,
    /// Bill & KOT → KOT: sample vs real kitchen ticket for preview.
    KotPreviewSource,
}

impl SuggestField {
    const ALL: [SuggestField; 41] = [
        SuggestField::MoveTable,
        SuggestField::LineTable,
        SuggestField::TableArea,
        SuggestField::MenuStation,
        SuggestField::KotStation,
        SuggestField::MenuUnit,
        SuggestField::MenuTax,
        SuggestField::MenuGroup,
        SuggestField::BuyItem,
        SuggestField::BuySupplier,
        SuggestField::InvItem,
        SuggestField::CreditParty,
        SuggestField::TeamPick,
        SuggestField::TeamCopyHire,
        SuggestField::TeamCopyEdit,
        SuggestField::TeamKotStations,
        SuggestField::ConvFrom,
        SuggestField::ConvTo,
        SuggestField::BranchSwitch,
        SuggestField::BuyUnit,
        SuggestField::Country,
        SuggestField::DeliveryBy,
        SuggestField::PrinterTarget,
        SuggestField::StationRemove,
        SuggestField::SettingsStationRemove,
        SuggestField::CustomerName,
        SuggestField::ResvTable,
        SuggestField::FloorWaiter,
        SuggestField::BulkCat,
        SuggestField::FloorColumns,
        SuggestField::PrinterPlace,
        SuggestField::PrinterAssign,
        SuggestField::StationPrint,
        SuggestField::StationVps,
        SuggestField::BillPrinters,
        SuggestField::TestPrinters,
        SuggestField::KotTestPrinters,
        SuggestField::BillPreviewPaper,
        SuggestField::KotPreviewPaper,
        SuggestField::BillPreviewSource,
        SuggestField::KotPreviewSource,
    ];

    /// The `field:` a `SuggestList` names in the DSL.
    fn key(self) -> &'static str {
        match self {
            SuggestField::MoveTable => "move_table",
            SuggestField::LineTable => "line_table",
            SuggestField::TableArea => "table_area",
            SuggestField::MenuStation => "menu_station",
            SuggestField::KotStation => "kot_station",
            SuggestField::MenuUnit => "menu_unit",
            SuggestField::MenuTax => "menu_tax",
            SuggestField::MenuGroup => "menu_group",
            SuggestField::BuyItem => "buy_item",
            SuggestField::BuySupplier => "buy_supplier",
            SuggestField::InvItem => "inv_item",
            SuggestField::CreditParty => "credit_party",
            SuggestField::TeamPick => "team_pick",
            SuggestField::TeamCopyHire => "team_copy_hire",
            SuggestField::TeamCopyEdit => "team_copy_edit",
            SuggestField::TeamKotStations => "team_kot_stations",
            SuggestField::ConvFrom => "conv_from",
            SuggestField::ConvTo => "conv_to",
            SuggestField::BranchSwitch => "branch_switch",
            SuggestField::BuyUnit => "buy_unit",
            SuggestField::Country => "country",
            SuggestField::DeliveryBy => "delivery_by",
            SuggestField::PrinterTarget => "printer_target",
            SuggestField::StationRemove => "station_remove",
            SuggestField::SettingsStationRemove => "settings_station_remove",
            SuggestField::CustomerName => "customer_name",
            SuggestField::ResvTable => "resv_table",
            SuggestField::FloorWaiter => "floor_waiter",
            SuggestField::BulkCat => "bulk_cat",
            SuggestField::FloorColumns => "floor_cols",
            SuggestField::PrinterPlace => "printer_place",
            SuggestField::PrinterAssign => "printer_assign",
            SuggestField::StationPrint => "station_print",
            SuggestField::StationVps => "station_vps",
            SuggestField::BillPrinters => "bill_printers",
            SuggestField::TestPrinters => "test_printers",
            SuggestField::KotTestPrinters => "kot_test_printers",
            SuggestField::BillPreviewPaper => "bill_preview_paper",
            SuggestField::KotPreviewPaper => "kot_preview_paper",
            SuggestField::BillPreviewSource => "bill_preview_source",
            SuggestField::KotPreviewSource => "kot_preview_source",
        }
    }

    fn input(self) -> &'static [LiveId] {
        match self {
            SuggestField::MoveTable => ids!(move_target_input),
            SuggestField::LineTable => ids!(line_target_input),
            SuggestField::TableArea => ids!(table_area_input),
            SuggestField::MenuStation => ids!(menu_station_input),
            SuggestField::KotStation => ids!(kot_station_input),
            SuggestField::MenuUnit => ids!(menu_unit_input),
            SuggestField::MenuTax => ids!(menu_tax_input),
            SuggestField::MenuGroup => ids!(menu_group_input),
            SuggestField::BuyItem => ids!(buy_item_input),
            SuggestField::BuySupplier => ids!(buy_supplier_input),
            SuggestField::InvItem => ids!(inv_item_input),
            SuggestField::CreditParty => ids!(credit_limit_party),
            SuggestField::TeamPick => ids!(team_pick_input),
            SuggestField::TeamCopyHire => ids!(staff_copy_hire_input),
            SuggestField::TeamCopyEdit => ids!(staff_copy_edit_input),
            SuggestField::TeamKotStations => ids!(team_stations_anchor),
            SuggestField::ConvFrom => ids!(conv_from_input),
            SuggestField::ConvTo => ids!(conv_to_input),
            SuggestField::BranchSwitch => ids!(branch_switch_input),
            SuggestField::BuyUnit => ids!(buy_unit_input),
            SuggestField::Country => ids!(country_code_input),
            SuggestField::DeliveryBy => ids!(delivery_by_input),
            SuggestField::PrinterTarget => ids!(printer_target_input),
            SuggestField::StationRemove => ids!(station_remove_input),
            SuggestField::SettingsStationRemove => ids!(settings_station_remove_input),
            SuggestField::CustomerName => ids!(customer_name_input),
            SuggestField::ResvTable => ids!(resv_table_input),
            SuggestField::FloorWaiter => ids!(floor_waiter_filter),
            SuggestField::BulkCat => ids!(bulk_cat_input),
            SuggestField::FloorColumns => ids!(floor_cols_input),
            SuggestField::PrinterPlace => ids!(printer_place_input),
            SuggestField::PrinterAssign => ids!(printer_assign_input),
            SuggestField::StationPrint => ids!(station_print_input),
            SuggestField::StationVps => ids!(station_vps_input),
            SuggestField::BillPrinters => ids!(bill_printers_input),
            SuggestField::TestPrinters => ids!(printers_test_input),
            SuggestField::KotTestPrinters => ids!(kot_test_printers_input),
            SuggestField::BillPreviewPaper => ids!(bill_preview_paper_input),
            SuggestField::KotPreviewPaper => ids!(kot_preview_paper_input),
            SuggestField::BillPreviewSource => ids!(bill_preview_source_input),
            SuggestField::KotPreviewSource => ids!(kot_preview_source_input),
        }
    }

    fn list(self) -> &'static [LiveId] {
        match self {
            SuggestField::MoveTable => ids!(move_target_suggest),
            SuggestField::LineTable => ids!(line_target_suggest),
            SuggestField::TableArea => ids!(table_area_suggest),
            SuggestField::MenuStation => ids!(menu_station_suggest),
            SuggestField::KotStation => ids!(kot_station_suggest),
            SuggestField::MenuUnit => ids!(menu_unit_suggest),
            SuggestField::MenuTax => ids!(menu_tax_suggest),
            SuggestField::MenuGroup => ids!(menu_group_suggest),
            SuggestField::BuyItem => ids!(buy_item_suggest),
            SuggestField::BuySupplier => ids!(buy_supplier_suggest),
            SuggestField::InvItem => ids!(inv_item_suggest),
            SuggestField::CreditParty => ids!(credit_party_suggest),
            SuggestField::TeamPick => ids!(team_pick_suggest),
            SuggestField::TeamCopyHire => ids!(staff_copy_hire_suggest),
            SuggestField::TeamCopyEdit => ids!(staff_copy_edit_suggest),
            SuggestField::TeamKotStations => ids!(team_stations_list),
            SuggestField::ConvFrom => ids!(conv_from_suggest),
            SuggestField::ConvTo => ids!(conv_to_suggest),
            SuggestField::BranchSwitch => ids!(branch_switch_suggest),
            SuggestField::BuyUnit => ids!(buy_unit_suggest),
            SuggestField::Country => ids!(country_suggest),
            SuggestField::DeliveryBy => ids!(delivery_by_suggest),
            SuggestField::PrinterTarget => ids!(printer_target_suggest),
            SuggestField::StationRemove => ids!(station_remove_suggest),
            SuggestField::SettingsStationRemove => ids!(settings_station_remove_suggest),
            SuggestField::CustomerName => ids!(customer_name_suggest),
            SuggestField::ResvTable => ids!(resv_table_suggest),
            SuggestField::FloorWaiter => ids!(floor_waiter_suggest),
            SuggestField::BulkCat => ids!(bulk_cat_suggest),
            SuggestField::FloorColumns => ids!(floor_cols_suggest),
            SuggestField::PrinterPlace => ids!(printer_place_suggest),
            SuggestField::PrinterAssign => ids!(printer_assign_suggest),
            SuggestField::StationPrint => ids!(station_print_suggest),
            SuggestField::StationVps => ids!(station_vps_suggest),
            SuggestField::BillPrinters => ids!(bill_printers_suggest),
            SuggestField::TestPrinters => ids!(printers_test_suggest),
            SuggestField::KotTestPrinters => ids!(kot_test_printers_suggest),
            SuggestField::BillPreviewPaper => ids!(bill_preview_paper_suggest),
            SuggestField::KotPreviewPaper => ids!(kot_preview_paper_suggest),
            SuggestField::BillPreviewSource => ids!(bill_preview_source_suggest),
            SuggestField::KotPreviewSource => ids!(kot_preview_source_suggest),
        }
    }

    /// The dropdown button that opens and closes this list, for lists that
    /// a button opens rather than a type-in field. A press on it is "inside"
    /// the list: it toggles the list itself, so the outside-press rule must
    /// not close it first and let the button open it again.
    fn opener(self) -> Option<&'static [LiveId]> {
        match self {
            SuggestField::KotStation => Some(ids!(kot_station_dd)),
            SuggestField::FloorColumns => Some(ids!(floor_cols_dd)),
            SuggestField::PrinterPlace => Some(ids!(printer_place_dd)),
            SuggestField::PrinterAssign => Some(ids!(printer_assign_dd)),
            SuggestField::StationVps => Some(ids!(station_vps_dd)),
            SuggestField::BillPrinters => Some(ids!(bill_printers_dd)),
            SuggestField::TestPrinters => Some(ids!(printers_test_dd)),
            SuggestField::KotTestPrinters => Some(ids!(kot_test_printers_dd)),
            SuggestField::BillPreviewPaper => Some(ids!(bill_preview_paper_dd)),
            SuggestField::KotPreviewPaper => Some(ids!(kot_preview_paper_dd)),
            SuggestField::BillPreviewSource => Some(ids!(bill_preview_source_dd)),
            SuggestField::KotPreviewSource => Some(ids!(kot_preview_source_dd)),
            _ => None,
        }
    }

    /// A list that its own chrome opens (a dropdown button, or always shown
    /// while its owner is selected) — never a tap or typing in a field.
    /// A checklist of this device's saved printers (bill, kitchen station,
    /// test page / KOT, assign). With none saved its one row is a Find
    /// printers button that opens the Printers sheet (owner 2026-11-14).
    fn is_printer_pick(self) -> bool {
        matches!(
            self,
            SuggestField::PrinterAssign
                | SuggestField::StationVps
                | SuggestField::BillPrinters
                | SuggestField::TestPrinters
                | SuggestField::KotTestPrinters
        )
    }

    fn opens_by_chrome(self) -> bool {
        self.opener().is_some() || self == SuggestField::TeamKotStations
    }

    /// Stays open while its screen shows it (Team station checklist): an
    /// outside press or a focus change does not close it.
    fn stays_open(self) -> bool {
        self == SuggestField::TeamKotStations
    }

    /// The whole list on open, not only the rows matching what the field
    /// already shows (a pick-a-number dropdown, not a search).
    fn opens_unfiltered(self) -> bool {
        self == SuggestField::FloorColumns
    }
}

/// The tile slots of one floor row (`FloorList` `Item`), left to right:
/// slot `k` shows column `floor_first_col() + k`.
const FLOOR_SLOT_IDS: [&[LiveId]; FLOOR_ROW_SLOTS] = [
    ids!(t0), ids!(t1), ids!(t2), ids!(t3), ids!(t4), ids!(t5),
    ids!(t6), ids!(t7), ids!(t8), ids!(t9), ids!(t10), ids!(t11),
    ids!(t12), ids!(t13), ids!(t14), ids!(t15), ids!(t16), ids!(t17),
    ids!(t18), ids!(t19), ids!(t20), ids!(t21), ids!(t22), ids!(t23),
];

/// Bill format: one row per item column, in print order.
const BILL_COL_ROWS: [LiveId; 4] = [id!(bill_col_row_0), id!(bill_col_row_1), id!(bill_col_row_2), id!(bill_col_row_3)];
/// Bill format: where each total prints, one block a total in
/// `print_share::BillTotalKind::ALL` order (Total qty, Sub total, Grand total).
const BILL_TOTAL_PLACES: [LiveId; 3] = [id!(bill_total_place_qty), id!(bill_total_place_sub), id!(bill_total_place_grand)];
/// A total's place block: the item column each of its segments stands for
/// (segment box, idle face, lit face) — for the number, then the caption.
const BILL_TOTAL_NUMBER_COLS: [(LiveId, LiveId, LiveId, print_share::BillItemCol); 4] = [
    (id!(tp_n_name_box), id!(tp_n_name), id!(tp_n_name_on), print_share::BillItemCol::Name),
    (id!(tp_n_qty_box), id!(tp_n_qty), id!(tp_n_qty_on), print_share::BillItemCol::Qty),
    (id!(tp_n_price_box), id!(tp_n_price), id!(tp_n_price_on), print_share::BillItemCol::Price),
    (id!(tp_n_amount_box), id!(tp_n_amount), id!(tp_n_amount_on), print_share::BillItemCol::Amount),
];
const BILL_TOTAL_CAPTION_COLS: [(LiveId, LiveId, LiveId, print_share::BillItemCol); 4] = [
    (id!(tp_c_name_box), id!(tp_c_name), id!(tp_c_name_on), print_share::BillItemCol::Name),
    (id!(tp_c_qty_box), id!(tp_c_qty), id!(tp_c_qty_on), print_share::BillItemCol::Qty),
    (id!(tp_c_price_box), id!(tp_c_price), id!(tp_c_price_on), print_share::BillItemCol::Price),
    (id!(tp_c_amount_box), id!(tp_c_amount), id!(tp_c_amount_on), print_share::BillItemCol::Amount),
];
/// Bill format: the row wrappers before the open line (print order).
const BILL_PICK_ROWS: [&[LiveId]; 20] = [ids!(bill_pick_row_0), ids!(bill_pick_row_1), ids!(bill_pick_row_2), ids!(bill_pick_row_3), ids!(bill_pick_row_4), ids!(bill_pick_row_5), ids!(bill_pick_row_6), ids!(bill_pick_row_7), ids!(bill_pick_row_8), ids!(bill_pick_row_9), ids!(bill_pick_row_10), ids!(bill_pick_row_11), ids!(bill_pick_row_12), ids!(bill_pick_row_13), ids!(bill_pick_row_14), ids!(bill_pick_row_15), ids!(bill_pick_row_16), ids!(bill_pick_row_17), ids!(bill_pick_row_18), ids!(bill_pick_row_19)];
/// Bill format: the row buttons before the open line. Slot i shows the i-th
/// line of the print order whatever its name in the layout.
const BILL_PICK_BTNS: [(&[LiveId], &[LiveId]); 20] = [
    (ids!(bill_pick_shop), ids!(bill_pick_shop_on)),
    (ids!(bill_pick_header), ids!(bill_pick_header_on)),
    (ids!(bill_pick_fssai), ids!(bill_pick_fssai_on)),
    (ids!(bill_pick_title), ids!(bill_pick_title_on)),
    (ids!(bill_pick_customer), ids!(bill_pick_customer_on)),
    (ids!(bill_pick_billno), ids!(bill_pick_billno_on)),
    (ids!(bill_pick_time), ids!(bill_pick_time_on)),
    (ids!(bill_pick_cashier), ids!(bill_pick_cashier_on)),
    (ids!(bill_pick_table), ids!(bill_pick_table_on)),
    (ids!(bill_pick_items), ids!(bill_pick_items_on)),
    (ids!(bill_pick_total), ids!(bill_pick_total_on)),
    (ids!(bill_pick_footer), ids!(bill_pick_footer_on)),
    (ids!(bill_pick_upi), ids!(bill_pick_upi_on)),
    (ids!(bill_pick_13), ids!(bill_pick_13_on)),
    (ids!(bill_pick_14), ids!(bill_pick_14_on)),
    (ids!(bill_pick_15), ids!(bill_pick_15_on)),
    (ids!(bill_pick_16), ids!(bill_pick_16_on)),
    (ids!(bill_pick_17), ids!(bill_pick_17_on)),
    (ids!(bill_pick_18), ids!(bill_pick_18_on)),
    (ids!(bill_pick_19), ids!(bill_pick_19_on)),
];
/// Bill format: the row wrappers after the open line.
const BILL_AFTER_ROWS: [&[LiveId]; 20] = [ids!(bill_after_row_0), ids!(bill_after_row_1), ids!(bill_after_row_2), ids!(bill_after_row_3), ids!(bill_after_row_4), ids!(bill_after_row_5), ids!(bill_after_row_6), ids!(bill_after_row_7), ids!(bill_after_row_8), ids!(bill_after_row_9), ids!(bill_after_row_10), ids!(bill_after_row_11), ids!(bill_after_row_12), ids!(bill_after_row_13), ids!(bill_after_row_14), ids!(bill_after_row_15), ids!(bill_after_row_16), ids!(bill_after_row_17), ids!(bill_after_row_18), ids!(bill_after_row_19)];
/// Bill format: the row buttons after the open line.
const BILL_AFTER_BTNS: [(&[LiveId], &[LiveId]); 20] = [
    (ids!(bill_after_0), ids!(bill_after_0_on)),
    (ids!(bill_after_1), ids!(bill_after_1_on)),
    (ids!(bill_after_2), ids!(bill_after_2_on)),
    (ids!(bill_after_3), ids!(bill_after_3_on)),
    (ids!(bill_after_4), ids!(bill_after_4_on)),
    (ids!(bill_after_5), ids!(bill_after_5_on)),
    (ids!(bill_after_6), ids!(bill_after_6_on)),
    (ids!(bill_after_7), ids!(bill_after_7_on)),
    (ids!(bill_after_8), ids!(bill_after_8_on)),
    (ids!(bill_after_9), ids!(bill_after_9_on)),
    (ids!(bill_after_10), ids!(bill_after_10_on)),
    (ids!(bill_after_11), ids!(bill_after_11_on)),
    (ids!(bill_after_12), ids!(bill_after_12_on)),
    (ids!(bill_after_13), ids!(bill_after_13_on)),
    (ids!(bill_after_14), ids!(bill_after_14_on)),
    (ids!(bill_after_15), ids!(bill_after_15_on)),
    (ids!(bill_after_16), ids!(bill_after_16_on)),
    (ids!(bill_after_17), ids!(bill_after_17_on)),
    (ids!(bill_after_18), ids!(bill_after_18_on)),
    (ids!(bill_after_19), ids!(bill_after_19_on)),
];

/// KOT format: one row per item column (Dish name, Qty).
const KOT_COL_ROWS: [LiveId; 2] = [id!(kot_col_row_0), id!(kot_col_row_1)];
/// KOT format: the row wrappers before the open line (print order).
const KOT_PICK_ROWS: [&[LiveId]; 14] = [ids!(kot_row_0), ids!(kot_row_1), ids!(kot_row_2), ids!(kot_row_3), ids!(kot_row_4), ids!(kot_row_5), ids!(kot_row_6), ids!(kot_row_7), ids!(kot_row_8), ids!(kot_row_9), ids!(kot_row_10), ids!(kot_row_11), ids!(kot_row_12), ids!(kot_row_13)];
/// KOT format: the row buttons before the open line.
const KOT_PICK_BTNS: [(&[LiveId], &[LiveId]); 14] = [
    (ids!(kot_pick_0), ids!(kot_pick_0_on)),
    (ids!(kot_pick_1), ids!(kot_pick_1_on)),
    (ids!(kot_pick_2), ids!(kot_pick_2_on)),
    (ids!(kot_pick_3), ids!(kot_pick_3_on)),
    (ids!(kot_pick_4), ids!(kot_pick_4_on)),
    (ids!(kot_pick_5), ids!(kot_pick_5_on)),
    (ids!(kot_pick_6), ids!(kot_pick_6_on)),
    (ids!(kot_pick_7), ids!(kot_pick_7_on)),
    (ids!(kot_pick_8), ids!(kot_pick_8_on)),
    (ids!(kot_pick_9), ids!(kot_pick_9_on)),
    (ids!(kot_pick_10), ids!(kot_pick_10_on)),
    (ids!(kot_pick_11), ids!(kot_pick_11_on)),
    (ids!(kot_pick_12), ids!(kot_pick_12_on)),
    (ids!(kot_pick_13), ids!(kot_pick_13_on)),
];
/// KOT format: the row wrappers after the open line.
const KOT_AFTER_ROWS: [&[LiveId]; 14] = [ids!(kot_after_row_0), ids!(kot_after_row_1), ids!(kot_after_row_2), ids!(kot_after_row_3), ids!(kot_after_row_4), ids!(kot_after_row_5), ids!(kot_after_row_6), ids!(kot_after_row_7), ids!(kot_after_row_8), ids!(kot_after_row_9), ids!(kot_after_row_10), ids!(kot_after_row_11), ids!(kot_after_row_12), ids!(kot_after_row_13)];
/// KOT format: the row buttons after the open line.
const KOT_AFTER_BTNS: [(&[LiveId], &[LiveId]); 14] = [
    (ids!(kot_after_0), ids!(kot_after_0_on)),
    (ids!(kot_after_1), ids!(kot_after_1_on)),
    (ids!(kot_after_2), ids!(kot_after_2_on)),
    (ids!(kot_after_3), ids!(kot_after_3_on)),
    (ids!(kot_after_4), ids!(kot_after_4_on)),
    (ids!(kot_after_5), ids!(kot_after_5_on)),
    (ids!(kot_after_6), ids!(kot_after_6_on)),
    (ids!(kot_after_7), ids!(kot_after_7_on)),
    (ids!(kot_after_8), ids!(kot_after_8_on)),
    (ids!(kot_after_9), ids!(kot_after_9_on)),
    (ids!(kot_after_10), ids!(kot_after_10_on)),
    (ids!(kot_after_11), ids!(kot_after_11_on)),
    (ids!(kot_after_12), ids!(kot_after_12_on)),
    (ids!(kot_after_13), ids!(kot_after_13_on)),
];

/// Bill / KOT format, form beside preview: (split, form column, open-line
/// editor, preview column, the spacer that moves the preview down).
type SlipPreviewAlignIds = (&'static [LiveId], &'static [LiveId], &'static [LiveId], &'static [LiveId], &'static [LiveId]);
const SLIP_PREVIEW_ALIGN: [SlipPreviewAlignIds; 2] = [
    (
        ids!(bill_split),
        ids!(bill_form_col),
        ids!(bill_line_editor),
        ids!(bill_preview_col),
        ids!(bill_preview_lead),
    ),
    (
        ids!(kot_split),
        ids!(kot_form_col),
        ids!(kot_line_editor),
        ids!(kot_preview_col),
        ids!(kot_preview_lead),
    ),
];

/// Settings → Where things print: tap one of these to put that pool printer
/// on the focused route (Bill / station). Slots match the DSL below.
const ROUTE_ADD_PRINTER_BTNS: [&[LiveId]; 16] = [
    ids!(route_add_prn_0),
    ids!(route_add_prn_1),
    ids!(route_add_prn_2),
    ids!(route_add_prn_3),
    ids!(route_add_prn_4),
    ids!(route_add_prn_5),
    ids!(route_add_prn_6),
    ids!(route_add_prn_7),
    ids!(route_add_prn_8),
    ids!(route_add_prn_9),
    ids!(route_add_prn_10),
    ids!(route_add_prn_11),
    ids!(route_add_prn_12),
    ids!(route_add_prn_13),
    ids!(route_add_prn_14),
    ids!(route_add_prn_15),
];

/// Bill + kitchen stations to edit (one place at a time).
/// Idle/active SegBtn pairs — selection by visibility, never by rewriting
/// Stack* labels (set_text on Fill+wrap freezes Settings; DEV.md bug 7).
const ROUTE_PLACE_BTNS: [(&[LiveId], &[LiveId]); 8] = [
    (ids!(route_place_0), ids!(route_place_0_on)),
    (ids!(route_place_1), ids!(route_place_1_on)),
    (ids!(route_place_2), ids!(route_place_2_on)),
    (ids!(route_place_3), ids!(route_place_3_on)),
    (ids!(route_place_4), ids!(route_place_4_on)),
    (ids!(route_place_5), ids!(route_place_5_on)),
    (ids!(route_place_6), ids!(route_place_6_on)),
    (ids!(route_place_7), ids!(route_place_7_on)),
];

/// Sentinel for the Frequent chip (not a real category id).
const MENU_FREQUENT: &str = "__frequent__";
/// Sentinel for the Added Item(s) chip — dishes currently on this order.
const MENU_ADDED: &str = "__added__";

/// Max category pages in Add dishes (All, Frequent, Added, + 24 category slots).
const MENU_PICK_PAGE_MAX: usize = 27;

/// Horizontal scroller inside Add dishes (`MenuPickPager` under `product_list`).
const MENU_PICK_SCROLL: &[LiveId] = &[ids!(product_list)[0], ids!(pick_scroll)[0]];

/// One `ProductList` per horizontal page in the Add dishes pager (`pick_grid_*`).
const MENU_PICK_GRIDS: [&[LiveId]; MENU_PICK_PAGE_MAX] = [
    ids!(pick_grid_0),
    ids!(pick_grid_1),
    ids!(pick_grid_2),
    ids!(pick_grid_3),
    ids!(pick_grid_4),
    ids!(pick_grid_5),
    ids!(pick_grid_6),
    ids!(pick_grid_7),
    ids!(pick_grid_8),
    ids!(pick_grid_9),
    ids!(pick_grid_10),
    ids!(pick_grid_11),
    ids!(pick_grid_12),
    ids!(pick_grid_13),
    ids!(pick_grid_14),
    ids!(pick_grid_15),
    ids!(pick_grid_16),
    ids!(pick_grid_17),
    ids!(pick_grid_18),
    ids!(pick_grid_19),
    ids!(pick_grid_20),
    ids!(pick_grid_21),
    ids!(pick_grid_22),
    ids!(pick_grid_23),
    ids!(pick_grid_24),
    ids!(pick_grid_25),
    ids!(pick_grid_26),
];

/// Order desk category chip slots in DSL order (`cat_0`…`cat_23`).
const CATEGORY_CHIPS: [(&[LiveId], &[LiveId]); 24] = [
    (ids!(cat_0), ids!(cat_0_on)),
    (ids!(cat_1), ids!(cat_1_on)),
    (ids!(cat_2), ids!(cat_2_on)),
    (ids!(cat_3), ids!(cat_3_on)),
    (ids!(cat_4), ids!(cat_4_on)),
    (ids!(cat_5), ids!(cat_5_on)),
    (ids!(cat_6), ids!(cat_6_on)),
    (ids!(cat_7), ids!(cat_7_on)),
    (ids!(cat_8), ids!(cat_8_on)),
    (ids!(cat_9), ids!(cat_9_on)),
    (ids!(cat_10), ids!(cat_10_on)),
    (ids!(cat_11), ids!(cat_11_on)),
    (ids!(cat_12), ids!(cat_12_on)),
    (ids!(cat_13), ids!(cat_13_on)),
    (ids!(cat_14), ids!(cat_14_on)),
    (ids!(cat_15), ids!(cat_15_on)),
    (ids!(cat_16), ids!(cat_16_on)),
    (ids!(cat_17), ids!(cat_17_on)),
    (ids!(cat_18), ids!(cat_18_on)),
    (ids!(cat_19), ids!(cat_19_on)),
    (ids!(cat_20), ids!(cat_20_on)),
    (ids!(cat_21), ids!(cat_21_on)),
    (ids!(cat_22), ids!(cat_22_on)),
    (ids!(cat_23), ids!(cat_23_on)),
];

/// Floor area tab chips (`floor_area_0`…`floor_area_23`) — one selected area
/// at a time; that tab's body owns Columns + tables.
const FLOOR_AREA_CHIPS: [(&[LiveId], &[LiveId]); 24] = [
    (ids!(floor_area_0), ids!(floor_area_0_on)),
    (ids!(floor_area_1), ids!(floor_area_1_on)),
    (ids!(floor_area_2), ids!(floor_area_2_on)),
    (ids!(floor_area_3), ids!(floor_area_3_on)),
    (ids!(floor_area_4), ids!(floor_area_4_on)),
    (ids!(floor_area_5), ids!(floor_area_5_on)),
    (ids!(floor_area_6), ids!(floor_area_6_on)),
    (ids!(floor_area_7), ids!(floor_area_7_on)),
    (ids!(floor_area_8), ids!(floor_area_8_on)),
    (ids!(floor_area_9), ids!(floor_area_9_on)),
    (ids!(floor_area_10), ids!(floor_area_10_on)),
    (ids!(floor_area_11), ids!(floor_area_11_on)),
    (ids!(floor_area_12), ids!(floor_area_12_on)),
    (ids!(floor_area_13), ids!(floor_area_13_on)),
    (ids!(floor_area_14), ids!(floor_area_14_on)),
    (ids!(floor_area_15), ids!(floor_area_15_on)),
    (ids!(floor_area_16), ids!(floor_area_16_on)),
    (ids!(floor_area_17), ids!(floor_area_17_on)),
    (ids!(floor_area_18), ids!(floor_area_18_on)),
    (ids!(floor_area_19), ids!(floor_area_19_on)),
    (ids!(floor_area_20), ids!(floor_area_20_on)),
    (ids!(floor_area_21), ids!(floor_area_21_on)),
    (ids!(floor_area_22), ids!(floor_area_22_on)),
    (ids!(floor_area_23), ids!(floor_area_23_on)),
];

/// The page's visible window in screen coordinates (top, height): set by
/// the app every event, read by lists that draw only what is on screen.
fn page_viewport() -> &'static Mutex<(f64, f64)> {
    static V: OnceLock<Mutex<(f64, f64)>> = OnceLock::new();
    V.get_or_init(|| Mutex::new((0.0, 0.0)))
}

/// Rows `first..last` of a page-scrolled list that are inside the page's
/// window, given where the list starts on screen (`top`) and its fixed row
/// pitch. Lists draw only these and stand in for the rest with empty height.
fn page_window(top: f64, rows: usize, row_h: f64, gap: f64) -> (usize, usize) {
    let pitch = row_h + gap;
    let (vp_top, vp_h) = *page_viewport().lock().unwrap();
    if vp_h <= 1.0 {
        return (0, rows.min(8));
    }
    let from = ((vp_top - top) / pitch).floor().max(0.0) as usize;
    let to = (((vp_top + vp_h - top) / pitch).ceil().max(0.0) as usize + 1).min(rows);
    (from.min(rows), to)
}

/// Floor grid pitch: area headings are short; tile rows are a tile + gap.
/// Production FloorList windows by area-block height; these helpers keep the
/// older FloorRow pitch algorithm under test.
#[cfg(test)]
fn floor_row_pitch(row: &FloorRow) -> f64 {
    match row {
        FloorRow::Area(_) => 34.0,
        FloorRow::Tiles(_) => FLOOR_TILE_H + FLOOR_TILE_GAP,
    }
}

fn floor_zoom_clamp(scale: f64) -> f64 {
    if !scale.is_finite() {
        return 1.0;
    }
    scale.clamp(FLOOR_ZOOM_MIN, FLOOR_ZOOM_MAX)
}

/// Tile width × height at `scale` (aspect of [`FLOOR_TILE_W`] / [`FLOOR_TILE_H`]).
fn floor_tile_wh(scale: f64) -> (f64, f64) {
    let s = floor_zoom_clamp(scale);
    (FLOOR_TILE_W * s, FLOOR_TILE_H * s)
}

/// Width of a floor row of `cols` tiles at `scale`.
fn floor_grid_width(cols: usize, scale: f64) -> f64 {
    let cols = cols.max(1) as f64;
    let (tw, _) = floor_tile_wh(scale);
    cols * tw + (cols - 1.0) * FLOOR_TILE_GAP
}

/// Scale that fills `viewport_w` with `cols` tiles (same aspect), clamped.
/// Each tile gets its share of the row: dividing the whole row by one tile's
/// width made every tile row-wide (clamped to the max zoom), so Auto drew
/// three 490 px tiles in a 1090 px window and cut the last column off.
fn floor_auto_scale_for(cols: usize, viewport_w: f64) -> f64 {
    let cols = cols.max(1) as f64;
    if !(viewport_w.is_finite() && viewport_w > 1.0) {
        return 1.0;
    }
    let usable = (viewport_w - (cols - 1.0) * FLOOR_TILE_GAP).max(1.0);
    floor_zoom_clamp(usable / cols / FLOOR_TILE_W)
}

fn floor_effective_scale(auto: bool, zoom: f64, cols: usize, viewport_w: f64) -> f64 {
    if auto {
        floor_auto_scale_for(cols, viewport_w)
    } else {
        floor_zoom_clamp(zoom)
    }
}

/// Columns `first..last` of a floor row that show in the sideways viewport
/// (`vp_left`, `vp_w`) when the row starts at `row_left` — at most
/// [`FLOOR_ROW_SLOTS`]. Before the viewport is known, the first columns.
fn floor_col_window(
    row_left: f64,
    vp_left: f64,
    vp_w: f64,
    cols: usize,
    scale: f64,
) -> (usize, usize) {
    if vp_w <= 1.0 {
        return (0, cols.min(FLOOR_ROW_SLOTS));
    }
    let (tw, _) = floor_tile_wh(scale);
    let pitch = tw + FLOOR_TILE_GAP;
    let first = ((vp_left - row_left) / pitch).floor().max(0.0) as usize;
    let first = first.min(cols);
    let last = ((vp_left + vp_w - row_left) / pitch).ceil().max(0.0) as usize;
    let last = last.clamp(first, cols).min(first + FLOOR_ROW_SLOTS);
    (first, last)
}

/// Page-window for Floor's mixed header/tile rows. Returns
/// `(first, last, height_before_first, height_of_drawn_slice)` so the list can
/// expand to full content height while only painting on-screen rows.
#[cfg(test)]
fn floor_page_window(top: f64, rows: &[FloorRow], gap: f64) -> (usize, usize, f64, f64) {
    let n = rows.len();
    if n == 0 {
        return (0, 0, 0.0, 0.0);
    }
    let pitches: Vec<f64> = rows.iter().map(floor_row_pitch).collect();
    let mut starts = Vec::with_capacity(n);
    let mut y = top;
    for (i, &h) in pitches.iter().enumerate() {
        starts.push(y);
        y += h + if i + 1 < n { gap } else { 0.0 };
    }
    let (vp_top, vp_h) = *page_viewport().lock().unwrap();
    let (first, last) = if vp_h <= 1.0 {
        (0, n.min(6))
    } else {
        let vp_bot = vp_top + vp_h;
        let mut first = 0;
        while first < n && starts[first] + pitches[first] < vp_top {
            first += 1;
        }
        let mut last = first;
        while last < n && starts[last] < vp_bot {
            last += 1;
        }
        (first.saturating_sub(1), (last + 1).min(n))
    };
    let before = if first == 0 {
        0.0
    } else {
        starts[first] - top
    };
    let slice = if last <= first {
        0.0
    } else {
        let end = starts[last - 1] + pitches[last - 1];
        end - starts[first]
    };
    (first, last, before, slice)
}

/// Narrowest a dish tile may get in the menu window.
/// Prefer two readable image|text cards over three cramped ones.
const PRODUCT_TILE_MIN_W: f64 = 300.0;
/// Dish tile slots per row in the DSL (`c0`…`c5`).
const PRODUCT_MAX_COLUMNS: usize = 6;

/// Horizontal gap between cards in a ProductList row (keep in sync with DSL).
const PRODUCT_TILE_GAP: f64 = 20.0;
/// Right pad on each ProductList row: the vertical scroll bar's lane
/// (`bar_size` 10 + 4), so the bar never covers the last card.
const PRODUCT_LIST_BAR_LANE: f64 = 14.0;

/// Cards across a list `width` wide (the row keeps the bar lane free).
fn product_columns(width: f64) -> usize {
    let room = (width - PRODUCT_LIST_BAR_LANE).max(0.0);
    (((room + PRODUCT_TILE_GAP) / (PRODUCT_TILE_MIN_W + PRODUCT_TILE_GAP)).floor() as usize)
        .clamp(1, PRODUCT_MAX_COLUMNS)
}

/// Width of one card in a row of `cols` across a list `width` wide.
fn product_card_width(width: f64, cols: usize) -> f64 {
    let cols = cols.max(1) as f64;
    ((width - PRODUCT_LIST_BAR_LANE - PRODUCT_TILE_GAP * (cols - 1.0)) / cols).max(0.0)
}

/// Menu-screen card photo strip: about two fifths of the card, so a wide
/// card (two across on a tablet) gets a bigger photo instead of a strip of
/// empty cream, and a narrow one still leaves the text side room for a
/// two-line name and a one-line "Mark unavailable".
fn menu_card_photo_width(card_w: f64) -> f64 {
    (card_w * 0.4).clamp(120.0, 210.0)
}

/// Tiles per row the menu window's grid last drew with (taps map a row and
/// column back to a dish with it).
fn product_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(2))
}

/// Columns the Menu screen's item grid last drew (sold-out / remove / open).
fn menu_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(2))
}

/// Columns the removed-items grid last drew (Restore).
fn removed_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(2))
}

/// Columns the item-form dish/category picker last drew (Use).
fn pick_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(2))
}

/// How many whole tiles fit across `width` (or the content width) at
/// zoom 1.0 — the "Fit screen" column count. At least 1.
fn floor_columns_for(width: f64) -> usize {
    let w = if width.is_finite() && width > 0.0 {
        width
    } else {
        *content_width().lock().unwrap()
    };
    (((w + FLOOR_TILE_GAP) / (FLOOR_TILE_W + FLOOR_TILE_GAP)).floor() as usize).max(1)
}

/// Columns the floor grid last drew (taps map through the same count).
fn floor_columns() -> usize {
    (*floor_grid_cols().lock().unwrap()).max(1)
}

/// Floor rows in order: each area's heading, then its tables in rows of
/// `cols` (the list is already sorted area by area, D1, D2 … D10).
#[cfg(test)]
fn floor_rows(tables: &[DiningTable], cols: usize) -> Vec<FloorRow> {
    let cols = cols.max(1);
    let named = tables.iter().any(|t| !t.area.is_empty());
    let mut rows = Vec::new();
    let mut i = 0;
    while i < tables.len() {
        let area = tables[i].area.clone();
        if named {
            rows.push(FloorRow::Area(area.clone()));
        }
        let group: Vec<usize> = (i..tables.len()).take_while(|&j| tables[j].area == area).collect();
        i += group.len();
        for chunk in group.chunks(cols) {
            rows.push(FloorRow::Tiles(chunk.to_vec()));
        }
    }
    rows
}

/// One row of the item form's picker (under the name field).
#[derive(Clone, Debug, PartialEq)]
enum DishPick {
    /// Keep what was typed as the owner's own item name.
    Own(String),
    /// An item already on the menu, by its UUID — opens it to edit.
    Menu(String),
}

/// File-dialog target after the user picks a photo or PDF for an entry.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AttachPickTarget {
    Image(AttachmentEntity),
    File(AttachmentEntity),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeviceRole {
    Unset,
    Server,
    Client,
}

impl DeviceRole {
    fn from_meta(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("server") => Self::Server,
            Some("client") => Self::Client,
            _ => Self::Unset,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Client => "client",
            Self::Unset => "",
        }
    }

    fn is_host(self) -> bool {
        matches!(self, Self::Server)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    DeviceSetup,
    Lock,
    Onboard,
    ClientPair,
    /// Books home — today's position (money in/out, owed, cash vs bank).
    Books,
    Pos,
    /// Counter desk drafts parked mid-order (not books).
    Drafts,
    /// Dining floor — tables grid; tap a table to open its order.
    Floor,
    /// Kitchen display — open KOTs, advance New → Preparing → Ready → Done.
    Kitchen,
    /// Money out — purchase + expense.
    Buy,
    Menu,
    Sales,
    Credit,
    Team,
    Settings,
    DayClose,
    Reports,
    Inventory,
    Branches,
}

/// A field of a ticket row's editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowField {
    /// Unit @.
    Unit,
    /// Applied (the line's total).
    Total,
    Note,
}

/// The open ticket row's fields that the person has typed in since each was
/// last applied. Only these are applied. A field nobody typed in can still
/// show the line as it was before another field changed it: the Applied
/// total under a new Unit @. Applying that put the old total back as an
/// override, so 2 × ₹200 charged ₹440. Marks come from the field's
/// `changed` action, which only typing sends (`set_text` never does).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RowTyped {
    row: Option<usize>,
    unit: bool,
    total: bool,
    note: bool,
}

impl RowTyped {
    fn slot(&mut self, field: RowField) -> &mut bool {
        match field {
            RowField::Unit => &mut self.unit,
            RowField::Total => &mut self.total,
            RowField::Note => &mut self.note,
        }
    }

    /// The person typed in `field` of `row`. Marks of another row are
    /// dropped: one row is open at a time.
    fn mark(&mut self, row: usize, field: RowField) {
        if self.row != Some(row) {
            *self = RowTyped { row: Some(row), ..RowTyped::default() };
        }
        *self.slot(field) = true;
    }

    /// The open row moved from `from` to `to` (the ticket reloaded and its
    /// line is there now): the marks go with it. `None`: it closed.
    fn follow(&mut self, from: Option<usize>, to: Option<usize>) {
        match to {
            Some(_) if self.row == from => self.row = to,
            Some(_) => {}
            None => *self = RowTyped::default(),
        }
    }

    /// Whether `field` of `row` was typed in since it was last applied; the
    /// mark is spent either way.
    fn take(&mut self, row: usize, field: RowField) -> bool {
        self.row == Some(row) && std::mem::take(self.slot(field))
    }
}

/// Day book / Reports / Ops / Floor facet bodies are cached so Signal spam does
/// not re-run SQL. When `FACET_DIRTY` is consumed on another screen, that cache
/// must be dropped — otherwise Sales can show a fresh bill while Day book still
/// paints yesterday's ₹0 (2026-12-16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FacetCache {
    BooksCards,
    OpsPanel,
    DayCloseText,
    ReportsText,
    FloorOps,
}

/// `true` = drop this cache when dirty is cleared while `screen` is showing.
fn drop_facet_cache_on_dirty(screen: Screen, cache: FacetCache) -> bool {
    match cache {
        FacetCache::BooksCards => !matches!(screen, Screen::Books),
        FacetCache::OpsPanel => !matches!(screen, Screen::Inventory),
        // Each report is its own screen's: Close day and Reports once shared
        // one text, so Back showed one's report on the other.
        FacetCache::DayCloseText => !matches!(screen, Screen::DayClose),
        FacetCache::ReportsText => !matches!(screen, Screen::Reports),
        FacetCache::FloorOps => !matches!(screen, Screen::Floor),
    }
}

/// Which chrome peer is selected. Former More hub items are first-class peers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavTab {
    Books,
    Sell,
    Drafts,
    Buy,
    Menu,
    Floor,
    Kitchen,
    Sales,
    DayClose,
    Reports,
    Inventory,
    Branches,
    Credit,
    Team,
    Settings,
    Lock,
    // Settings sections are nav items too (owner, 2026-11-15): one list on
    // Settings, each can be shown on the rail / bottom bar and reordered.
    SetLanguage,
    SetCountry,
    SetTills,
    SetBrand,
    SetUnits,
    SetPickers,
    SetPrinters,
    SetBill,
    SetSelling,
    SetAlerts,
    SetWhatsapp,
    SetSms,
    /// Khaynjo cloud account (sign in / link) — not only on Lock.
    SetCloud,
    SetBackup,
    SetDiag,
    /// App updates: this copy's version, look for a new one, put it in.
    SetUpdates,
    SetPrivacy,
}

/// Bank-books sub-selection on the Reports screen (highlight must match body text).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum BooksReportKind {
    #[default]
    Today,
    Month,
    Aging,
    BalanceSheet,
}

/// View-only Reports “Today” window — independent of shop `business_day_mode`.
/// Shop default still drives Day close / till; this only changes how Reports reads.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ReportDayLens {
    /// From last day close until now (keeps going past midnight).
    #[default]
    ByDayClose,
    /// Local calendar midnight → next midnight.
    ByCalendarMidnight,
}

impl ReportDayLens {
    fn from_shop_mode(mode: business_day::BusinessDayMode) -> Self {
        match mode {
            business_day::BusinessDayMode::UntilDayClose => Self::ByDayClose,
            business_day::BusinessDayMode::CalendarMidnight
            | business_day::BusinessDayMode::AtHour(_) => Self::ByCalendarMidnight,
        }
    }

    fn as_mode(self) -> business_day::BusinessDayMode {
        match self {
            Self::ByDayClose => business_day::BusinessDayMode::UntilDayClose,
            Self::ByCalendarMidnight => business_day::BusinessDayMode::CalendarMidnight,
        }
    }
}

/// Every nav item in its default order — the Settings list and the rail /
/// bottom bar (slots are positions; which tab a slot shows comes from
/// `AppState.nav_order`). Settings sections come first, as on the Settings
/// list; they start hidden on the bars ([`nav_tab_default_hidden`]).
/// The counter order being typed in on this device, saved so a restart
/// brings it back ([`AppState::persist_counter_wip`]). `draft_id`: the
/// parked draft it was resumed from, if any.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct CounterWip {
    snapshot: CounterDeskSnapshot,
    #[serde(default)]
    draft_id: Option<String>,
}

/// One row on the Drafts screen (open counter desk draft).
#[derive(Clone, Debug)]
struct CounterDraftCard {
    id: String,
    title: String,
    line2: String,
    line3: String,
    amount_paise: i64,
    at: String,
}

/// Column count for the Drafts grid, `grid_w` px wide. The owner's pick
/// (2 / 3 / 4) wins. With none yet (`0`): two columns on a phone — three
/// make cards about 100 px wide there — and three on anything wider.
fn counter_drafts_column_count(cols: u8, grid_w: f64) -> usize {
    match cols {
        2 => 2,
        3 => 3,
        4 => 4,
        _ if grid_w > 1.0 && grid_w < 520.0 => 2,
        _ => 3,
    }
}

/// Columns Drafts last drew with: taps go by the same count the cards were
/// laid out in.
fn counter_drafts_drawn_cols() -> &'static Mutex<usize> {
    static COLS: OnceLock<Mutex<usize>> = OnceLock::new();
    COLS.get_or_init(|| Mutex::new(3))
}

const NAV_TABS: [NavTab; 33] = [
    NavTab::SetLanguage,
    NavTab::SetCountry,
    NavTab::SetTills,
    NavTab::SetBrand,
    NavTab::SetUnits,
    NavTab::SetPickers,
    NavTab::SetPrinters,
    NavTab::SetBill,
    NavTab::SetSelling,
    NavTab::Team,
    NavTab::SetAlerts,
    NavTab::SetWhatsapp,
    NavTab::SetSms,
    NavTab::SetCloud,
    NavTab::SetBackup,
    NavTab::SetDiag,
    NavTab::SetUpdates,
    NavTab::SetPrivacy,
    NavTab::Books,
    NavTab::Sell,
    NavTab::Drafts,
    NavTab::Buy,
    NavTab::Menu,
    NavTab::Floor,
    NavTab::Kitchen,
    NavTab::Sales,
    NavTab::DayClose,
    NavTab::Reports,
    NavTab::Inventory,
    NavTab::Branches,
    NavTab::Credit,
    NavTab::Settings,
    NavTab::Lock,
];

/// The Settings section a nav item opens (`None` for screens).
fn nav_tab_settings_panel(tab: NavTab) -> Option<&'static str> {
    Some(match tab {
        NavTab::SetLanguage => "language",
        NavTab::SetCountry => "country",
        NavTab::SetTills => "tills",
        NavTab::SetBrand => "brand",
        NavTab::SetUnits => "units",
        NavTab::SetPickers => "pickers",
        NavTab::SetPrinters => "printers",
        NavTab::SetBill => "bill",
        NavTab::SetSelling => "selling",
        NavTab::SetAlerts => "alerts",
        NavTab::SetWhatsapp => "whatsapp",
        NavTab::SetSms => "sms",
        NavTab::SetCloud => "cloud",
        NavTab::SetBackup => "backup",
        NavTab::SetDiag => "diag",
        NavTab::SetUpdates => "updates",
        NavTab::SetPrivacy => "privacy",
        _ => return None,
    })
}

/// The nav item for a Settings section.
fn nav_tab_for_settings_panel(panel: &str) -> Option<NavTab> {
    NAV_TABS
        .iter()
        .copied()
        .find(|t| nav_tab_settings_panel(*t) == Some(panel))
}

/// Settings sections (and Team) start hidden on the rail / bottom bar, so a
/// shop's bars look as before until the owner switches one on.
fn nav_tab_default_hidden(tab: NavTab) -> bool {
    tab == NavTab::Team || nav_tab_settings_panel(tab).is_some()
}

/// The Settings home (owner, 2026-12-22): one card per group, its heading
/// key and the sections it opens, in the order shown. Every Settings section
/// and Team sits in exactly one card (`settings_groups_cover_every_section`).
const SETTINGS_GROUPS: [(&str, &[NavTab]); 6] = [
    ("settings_grp_shop", &[NavTab::SetBrand, NavTab::SetCountry, NavTab::SetLanguage]),
    ("settings_grp_selling", &[NavTab::SetPickers, NavTab::SetUnits, NavTab::SetSelling]),
    ("settings_grp_printing", &[NavTab::SetPrinters, NavTab::SetBill]),
    ("settings_grp_people", &[NavTab::Team, NavTab::SetPrivacy]),
    (
        "settings_grp_devices",
        &[NavTab::SetTills, NavTab::SetBackup, NavTab::SetUpdates, NavTab::SetDiag, NavTab::SetAlerts],
    ),
    ("settings_grp_cloud", &[NavTab::SetWhatsapp, NavTab::SetSms, NavTab::SetCloud]),
];

/// Cards side by side on the Settings home for a content `width`: three on
/// a wide screen, two on a tablet, one on a phone.
fn settings_group_columns(width: f64) -> usize {
    if width >= 900.0 {
        3
    } else if width >= 560.0 {
        2
    } else {
        1
    }
}

/// Locale key of a nav item's label (rail, bottom bar, Settings list).
/// `my_pin_only`: Team reads "My PIN" for staff who manage only their own.
fn nav_tab_label_key(tab: NavTab, my_pin_only: bool) -> &'static str {
    match tab {
        NavTab::Books => "books",
        NavTab::Sell => "sell",
        NavTab::Drafts => "nav_drafts",
        NavTab::Buy => "buy",
        NavTab::Menu => "sidebar_menu_items",
        NavTab::Floor => "floor",
        NavTab::Kitchen => "kitchen",
        NavTab::Sales => "sales",
        NavTab::DayClose => "day_close",
        NavTab::Reports => "nav_reports",
        NavTab::Inventory => "inventory",
        NavTab::Branches => "branches",
        NavTab::Credit => "credit",
        NavTab::Team if my_pin_only => "my_pin_settings",
        NavTab::Team => "team_pins",
        NavTab::Settings => "nav_settings",
        NavTab::Lock => "nav_lock",
        NavTab::SetLanguage => "settings_sec_language",
        NavTab::SetCountry => "settings_sec_country",
        NavTab::SetTills => "settings_sec_tills",
        NavTab::SetBrand => "settings_sec_brand",
        NavTab::SetUnits => "settings_sec_units",
        NavTab::SetPickers => "settings_sec_pickers",
        NavTab::SetPrinters => "settings_sec_printers",
        NavTab::SetBill => "settings_sec_bill",
        NavTab::SetSelling => "settings_sec_selling",
        NavTab::SetAlerts => "settings_sec_alerts",
        NavTab::SetWhatsapp => "settings_sec_whatsapp",
        NavTab::SetSms => "settings_sec_sms",
        NavTab::SetCloud => "settings_sec_cloud",
        NavTab::SetBackup => "settings_sec_backup",
        NavTab::SetDiag => "settings_sec_diag",
        NavTab::SetUpdates => "settings_sec_updates",
        NavTab::SetPrivacy => "settings_sec_privacy",
    }
}

fn nav_tab_key(tab: NavTab) -> &'static str {
    match tab {
        NavTab::Books => "books",
        NavTab::Sell => "sell",
        NavTab::Drafts => "drafts",
        NavTab::Buy => "buy",
        NavTab::Menu => "menu",
        NavTab::Floor => "floor",
        NavTab::Kitchen => "kitchen",
        NavTab::Sales => "sales",
        NavTab::DayClose => "day_close",
        NavTab::Reports => "reports",
        NavTab::Inventory => "inventory",
        NavTab::Branches => "branches",
        NavTab::Credit => "credit",
        NavTab::Team => "team",
        NavTab::Settings => "settings",
        NavTab::Lock => "lock",
        NavTab::SetLanguage => "set_language",
        NavTab::SetCountry => "set_country",
        NavTab::SetTills => "set_tills",
        NavTab::SetBrand => "set_brand",
        NavTab::SetUnits => "set_units",
        NavTab::SetPickers => "set_pickers",
        NavTab::SetPrinters => "set_printers",
        NavTab::SetBill => "set_bill",
        NavTab::SetSelling => "set_selling",
        NavTab::SetAlerts => "set_alerts",
        NavTab::SetWhatsapp => "set_whatsapp",
        NavTab::SetSms => "set_sms",
        NavTab::SetCloud => "set_cloud",
        NavTab::SetBackup => "set_backup",
        NavTab::SetDiag => "set_diag",
        NavTab::SetUpdates => "set_updates",
        NavTab::SetPrivacy => "set_privacy",
    }
}

/// Bundled colored WebP for a nav tab (`resources/nav/<key>.webp`).
/// Makepad cannot paint Noto Color Emoji in colour — real images only.
fn nav_tab_icon_bytes(tab: NavTab) -> &'static [u8] {
    match tab {
        NavTab::Books => include_bytes!("../resources/nav/books.webp").as_slice(),
        NavTab::Sell => include_bytes!("../resources/nav/sell.webp").as_slice(),
        NavTab::Drafts => include_bytes!("../resources/nav/favorites.webp").as_slice(),
        NavTab::Buy => include_bytes!("../resources/nav/buy.webp").as_slice(),
        NavTab::Menu => include_bytes!("../resources/nav/menu.webp").as_slice(),
        NavTab::Floor => include_bytes!("../resources/nav/floor.webp").as_slice(),
        NavTab::Kitchen => include_bytes!("../resources/nav/kitchen.webp").as_slice(),
        NavTab::Sales => include_bytes!("../resources/nav/sales.webp").as_slice(),
        NavTab::DayClose => include_bytes!("../resources/nav/day_close.webp").as_slice(),
        NavTab::Reports => include_bytes!("../resources/nav/reports.webp").as_slice(),
        NavTab::Inventory => include_bytes!("../resources/nav/inventory.webp").as_slice(),
        NavTab::Branches => include_bytes!("../resources/nav/branches.webp").as_slice(),
        NavTab::Credit => include_bytes!("../resources/nav/credit.webp").as_slice(),
        NavTab::Team => include_bytes!("../resources/nav/team.webp").as_slice(),
        NavTab::Settings => include_bytes!("../resources/nav/settings.webp").as_slice(),
        NavTab::Lock => include_bytes!("../resources/nav/lock.webp").as_slice(),
        NavTab::SetLanguage => include_bytes!("../resources/settings/language.webp").as_slice(),
        NavTab::SetCountry => include_bytes!("../resources/settings/country.webp").as_slice(),
        NavTab::SetTills => include_bytes!("../resources/settings/tills.webp").as_slice(),
        NavTab::SetBrand => include_bytes!("../resources/settings/brand.webp").as_slice(),
        NavTab::SetUnits => include_bytes!("../resources/settings/units.webp").as_slice(),
        NavTab::SetPickers => include_bytes!("../resources/settings/pickers.webp").as_slice(),
        NavTab::SetPrinters => include_bytes!("../resources/settings/printers.webp").as_slice(),
        NavTab::SetBill => include_bytes!("../resources/settings/bill.webp").as_slice(),
        NavTab::SetSelling => include_bytes!("../resources/settings/selling.webp").as_slice(),
        NavTab::SetAlerts => include_bytes!("../resources/settings/alerts.webp").as_slice(),
        NavTab::SetWhatsapp => include_bytes!("../resources/settings/whatsapp.webp").as_slice(),
        NavTab::SetSms => include_bytes!("../resources/settings/sms.webp").as_slice(),
        NavTab::SetCloud => include_bytes!("../resources/settings/cloud.webp").as_slice(),
        NavTab::SetBackup => include_bytes!("../resources/settings/backup.webp").as_slice(),
        NavTab::SetDiag => include_bytes!("../resources/settings/diag.webp").as_slice(),
        NavTab::SetUpdates => include_bytes!("../resources/settings/updates.webp").as_slice(),
        NavTab::SetPrivacy => include_bytes!("../resources/settings/privacy.webp").as_slice(),
    }
}

/// Screen / nav label text. Colored mark sits in a sibling `Image`, not in the string.
fn nav_tab_caption(_tab: NavTab, label: &str) -> String {
    label.to_string()
}

/// Decode a nav WebP into `img` only when the tab (or empty image) changed.
/// Re-loading + `redraw` on every chrome sync scheduled endless frames.
/// Returns `true` when bytes were freshly loaded (caller may need a
/// follow-up redraw so the texture is visible).
fn load_nav_icon_once(cx: &mut Cx, img: &ImageRef, tab: NavTab) -> bool {
    static LOADED: OnceLock<Mutex<std::collections::HashMap<u64, &'static str>>> = OnceLock::new();
    let loaded = LOADED.get_or_init(|| Mutex::new(std::collections::HashMap::new()));
    let uid = img.widget_uid().0;
    let key = nav_tab_key(tab);
    {
        let map = loaded.lock().unwrap();
        if map.get(&uid).copied() == Some(key) {
            img.set_visible(cx, true);
            return false;
        }
    }
    let _ = img.load_image_from_data(cx, nav_tab_icon_bytes(tab));
    loaded.lock().unwrap().insert(uid, key);
    img.set_visible(cx, true);
    true
}

fn info_help_tooltip_options(widget_rect: Rect) -> CalloutTooltipOptions {
    // Prefer Bottom so long tips get the full readable wrap width. Only open
    // sideways when the icon is hard against an edge.
    let icon_right = widget_rect.pos.x + widget_rect.size.x;
    let position = if widget_rect.pos.x < 48.0 {
        TooltipPosition::Right
    } else if icon_right > 720.0 {
        TooltipPosition::Left
    } else {
        TooltipPosition::Bottom
    };
    CalloutTooltipOptions {
        position,
        text_color: vec4(1.0, 1.0, 1.0, 1.0),
        bg_color: vec4(0.412, 0.055, 0.063, 0.97), // #69090C
        triangle_height: 8.0,
    }
}

/// The owner's actions on the cloud copy (`cloud_controls`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloudControl {
    ClearHistory,
    DeletePhotos,
    DeleteShop,
}
