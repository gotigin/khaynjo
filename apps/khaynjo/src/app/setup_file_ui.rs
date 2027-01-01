// Shop setup files on screen (store_setup.rs, docs/SHOP_SETUP_FILES.md).
//
// Settings → Backup: save the shop's setup as a file, send a copy for setup
// help, load a file (a review of every change first), undo the last import;
// in a setup copy, save the changes as a file. First run, before the Owner
// PIN: load the setup someone prepared for this new shop. DeviceSetup: open
// a setup copy (a helper's own books for that shop's copy).
//
// Words the shop typed (names, prices as typed) are shown as they are; every
// built-in word is a language-pack key.
//
// `setup_file` and `store::setup` come in with the other library modules at
// the top of main.rs (a `use kumkaj_khaynjo::…` here does not build for
// Android, where this file is part of the library itself).

/// What a row of the review does when tapped.
#[derive(Clone, Debug)]
enum SetupRowAct {
    /// Tick or untick a change.
    Toggle(String),
    /// Pick which record here this one of the file is (or a new one).
    Choose(usize),
}

/// A picked file under review.
struct SetupReview {
    file: setup_file::SetupFile,
    plan: store::setup::SetupPlan,
    choices: std::collections::HashMap<String, store::setup::RecordChoice>,
    ticked: std::collections::HashSet<String>,
    /// Keys the person has seen: their tick is theirs, kept across re-plans.
    seen: std::collections::HashSet<String>,
    sensitive_yes: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum SetupPickFor {
    #[default]
    Load,
    /// First run, before the Owner PIN: a new shop.
    Fresh,
    /// DeviceSetup: a copy sent for setup help.
    OpenCopy,
}

#[derive(Default)]
struct SetupUi {
    review: Option<SetupReview>,
    /// The file picked on the lock screen of a new shop.
    fresh: Option<(setup_file::SetupFile, store::setup::SetupPlan)>,
    /// A file made and waiting for where to save it.
    pending_save: Option<Vec<u8>>,
    pick_for: SetupPickFor,
    /// The review's rows, as drawn, and what each does.
    lines: Vec<String>,
    acts: Vec<SetupRowAct>,
}

fn setup_ui() -> &'static Mutex<SetupUi> {
    static UI: OnceLock<Mutex<SetupUi>> = OnceLock::new();
    UI.get_or_init(|| Mutex::new(SetupUi::default()))
}

/// The shown name of a record kind.
fn setup_kind_word(st: &AppState, kind: &str) -> String {
    match kind {
        "unit" | "conversion" | "tax_rate" | "station" | "category" | "area" | "table" | "offer" | "dish"
        | "staff" | "customer" | "setting" => st.t(&format!("setup_kind_{kind}")),
        other => other.to_string(),
    }
}

/// A setting that only decides how a bill, KOT, WhatsApp bill or SMS bill
/// looks or prints (the "Only print settings" choice when loading).
fn is_print_setting(key: &str) -> bool {
    key.starts_with("print_format.")
        || key.starts_with("bill_")
        || key.starts_with("kot_")
        || ["whatsapp_slip_format", "sms_bill_text", "standard_print_em", "print_stamp_key"].contains(&key)
}

/// The shown name of a field (a setting: its group).
fn setup_field_word(st: &AppState, kind: &str, field: &str) -> String {
    if kind == "setting" {
        let group = if field.starts_with("print_format.") || field == "standard_print_em" {
            "print"
        } else if field.starts_with("bill_") || field == "whatsapp_slip_format" || field == "sms_bill_text" {
            "bill"
        } else if field.starts_with("kot_") {
            "kot"
        } else if field.contains("tax") || field == "service_charge_bps" || field == "fssai_no" || field == "business_id_label" {
            "tax"
        } else if ["pay_methods", "upi_vpa", "upi_payee", "payment_qr_key", "digital_pay_label", "allow_zero_sales", "credit_label"]
            .contains(&field)
        {
            "pay"
        } else if field == "org_name" || field.starts_with("venue_") || field == "print_stamp_key" {
            "shop"
        } else if field.starts_with("ui_nav") || field.starts_with("frequent_") || field == "show_today_bar" {
            "screens"
        } else {
            "other"
        };
        return st.t(&format!("setup_set_{group}"));
    }
    let key = match field {
        "name" | "code" | "from_code" | "to_code" => "name",
        "price_paise" => "price",
        "image_key" => "photo",
        "category_id" => "category",
        "station_id" => "station",
        "tax_rate_id" | "tax_bps" => "tax",
        "bps" | "factor_milli" => "rate",
        "aliases_json" => "aliases",
        "available" => "available",
        "role" | "role_title" => "role",
        "features_json" => "rights",
        "phone" => "phone",
        "note" => "note",
        "active" | "picker_enabled" => "active",
        "recipe" => "recipe",
        "track_stock" => "stock",
        "sort_order" => "order",
        "area" => "area",
        _ => "details",
    };
    st.t(&format!("setup_field_{key}"))
}

/// A value as the review shows it: money as money, a switch as on / off;
/// typed words as typed; anything longer only as "changed".
fn setup_value_text(st: &AppState, field: &str, v: &serde_json::Value) -> String {
    use serde_json::Value;
    let on_off = |on: bool| st.t(if on { "setup_val_on" } else { "setup_val_off" });
    match v {
        Value::Null => st.t("setup_val_empty"),
        Value::Bool(b) => on_off(*b),
        Value::Number(n) => {
            let n = n.as_i64().unwrap_or(0);
            match field {
                "price_paise" => st.money(Money(n)),
                "bps" | "tax_bps" | "service_charge_bps" => {
                    format!("{}%", locale::format_percent_bps(n, st.fiscal.decimal_sep()))
                }
                "available" | "active" | "picker_enabled" | "track_stock" => on_off(n != 0),
                _ => n.to_string(),
            }
        }
        Value::String(s) if s.is_empty() => st.t("setup_val_empty"),
        Value::String(s) if s.starts_with(setup_file::PHOTO_PREFIX) || field.ends_with("_key") => st.t("setup_val_photo"),
        Value::String(s) if field.ends_with("_json") || field.ends_with("_id") || field == "recipe" || s.chars().count() > 40 => {
            st.t("setup_val_changed")
        }
        Value::String(s) => format!("“{s}”"),
        _ => st.t("setup_val_changed"),
    }
}

/// The label of a print layout change (`print_format.<id>`), from the
/// file's value or, failing that, the layout's id.
fn setup_print_layout_name(c: &store::setup::SetupChange, key: &str) -> Option<String> {
    let id = key.strip_prefix("print_format.")?;
    if c.kind != "setting" {
        return None;
    }
    let from = |v: &serde_json::Value| {
        v.as_str()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .and_then(|j| j.get("label").and_then(|l| l.as_str()).map(|l| l.trim().to_string()))
            .filter(|l| !l.is_empty())
    };
    let name = match &c.action {
        store::setup::ChangeAction::Field { new, old, .. } => from(new).or_else(|| from(old)),
        _ => None,
    };
    Some(name.unwrap_or_else(|| id.to_string()))
}

/// The review's rows: first what to choose, then every change.
fn setup_review_rows(st: &AppState, review: &SetupReview) -> (Vec<String>, Vec<SetupRowAct>) {
    use store::setup::{ChangeAction, RecordChoice};
    let mut lines = Vec::new();
    let mut acts = Vec::new();
    for c in &review.plan.changes {
        let Some(rec) = review.plan.records.get(c.record) else { continue };
        let kind = setup_kind_word(st, &c.kind);
        // A setting's name is the app's own key: its group is shown instead.
        let head = if let Some(name) = setup_print_layout_name(c, &rec.label) {
            // A print layout is named by its own label (a name the owner typed).
            format!("{kind} · {}: {name}", setup_field_word(st, "setting", &rec.label))
        } else if c.kind == "setting" {
            format!("{kind} · {}", setup_field_word(st, "setting", &rec.label))
        } else {
            format!("{kind} · {}", rec.label)
        };
        if c.action == ChangeAction::Choose {
            let picked = match review.choices.get(&rec.file_id) {
                Some(RecordChoice::New) => st.t("setup_line_new"),
                Some(RecordChoice::Same(id)) => {
                    let name = rec.candidates.iter().find(|(c, _)| *c == *id).map(|(_, n)| n.as_str()).unwrap_or("");
                    st.t("setup_line_same").replace("{name}", name)
                }
                None => String::from("?"),
            };
            lines.push(format!("? {head}: {picked}"));
            acts.push(SetupRowAct::Choose(c.record));
            continue;
        }
        // The app's mark for "chosen" (✓), as in its other lists.
        let tick = if review.ticked.contains(&c.key) { "✓ " } else { "" };
        let warn = if c.sensitive { "⚠ " } else { "" };
        // Old value first, new value last, read in the language's direction:
        // in right-to-left text "→" would show the change backwards.
        let arrow = if locale::is_rtl(&st.locale.language) { "←" } else { "→" };
        let what = match &c.action {
            ChangeAction::Add => st.t("setup_line_add"),
            ChangeAction::Remove => st.t("setup_line_remove"),
            ChangeAction::Field { field, old, new, .. } if c.kind == "setting" => format!(
                "{} {arrow} {}",
                setup_value_text(st, &rec.label, old),
                setup_value_text(st, &rec.label, new)
            ),
            ChangeAction::Field { field, old, new, .. } => format!(
                "{}: {} {arrow} {}",
                setup_field_word(st, &c.kind, field),
                setup_value_text(st, field, old),
                setup_value_text(st, field, new)
            ),
            ChangeAction::Choose => String::new(),
        };
        let conflict = if c.conflict { format!(" ({})", st.t("setup_line_conflict")) } else { String::new() };
        lines.push(format!("{tick}{warn}{head}: {what}{conflict}"));
        acts.push(SetupRowAct::Toggle(c.key.clone()));
    }
    (lines, acts)
}

/// Read a picked file: Android hands back a `content://` URI.
fn setup_read_picked(cx: &mut Cx, path: &Path) -> Result<Vec<u8>, String> {
    let text = path.display().to_string();
    if text.starts_with("content://") {
        return cx.read_content_uri(&text).ok_or_else(|| setup_file::SetupFileError::Damaged.message().to_string());
    }
    std::fs::read(path).map_err(|_| setup_file::SetupFileError::Damaged.message().to_string())
}

/// One row per change of the file under review (same tap rule as
/// FoundServerRow: the whole row is the hit target).
#[derive(Script, ScriptHook, Widget)]
struct SetupChangeList {
    #[deref]
    view: View,
}

impl Widget for SetupChangeList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let lines: Vec<String> = setup_ui().lock().unwrap().lines.clone();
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
    /// The section's words in the person's language.
    fn paint_setup_file_texts(&mut self, cx: &mut Cx, s: &dyn Fn(&str) -> String) {
        self.ui.widget(cx, ids!(h_setup_files)).set_text(cx, &plain_display_text(&s("setup_files_title")));
        {
            let help = self.ui.widget(cx, ids!(setup_files_help)).as_info_help();
            help.set_title(cx, "");
            help.set_tip(&plain_display_text(&s("setup_files_help")));
        }
        for (path, key) in [
            (ids!(setup_changes_btn), "setup_changes_btn"),
            (ids!(setup_save_btn), "setup_save_btn"),
            (ids!(setup_help_btn), "setup_help_btn"),
            (ids!(setup_load_btn), "setup_load_btn"),
            (ids!(setup_undo_btn), "setup_undo_btn"),
            (ids!(setup_review_cancel), "cancel"),
            (ids!(setup_review_print_only), "setup_print_only"),
            (ids!(lock_setup_load), "setup_load_btn"),
            (ids!(lock_setup_apply), "setup_load_it"),
            (ids!(lock_setup_skip), "cancel"),
            (ids!(device_role_setup_copy), "setup_open_copy"),
        ] {
            self.ui.button(cx, path).set_text(cx, &s(key));
        }
        self.ui.widget(cx, ids!(setup_review_title)).set_text(cx, &plain_display_text(&s("setup_review_title")));
    }

    /// Settings → Backup's setup section as it stands, and the first-run
    /// card on the lock screen.
    fn paint_setup_files(&mut self, cx: &mut Cx) {
        let Ok(st) = app_state().try_lock() else { return };
        let host = st.device_role.is_host();
        let store = st.store.as_ref();
        let copy_of = store.filter(|s| s.is_setup_copy()).map(|s| s.setup_copy_shop_name().unwrap_or_default());
        let undo = host
            && copy_of.is_none()
            && store
                .and_then(|s| s.list_setup_imports().ok())
                .is_some_and(|l| l.iter().any(|i| i.undone_at.is_none()));
        let banner = copy_of.as_ref().map(|shop| st.t("setup_copy_banner").replace("{shop}", shop));
        // First run of a new shop: its Owner PIN not chosen yet, no PIN
        // back from the cloud, nothing sold.
        let new_shop = host
            && !st.owner_setup_complete
            && copy_of.is_none()
            && store.is_some_and(|s| {
                !s.owner_pin_came_back() && s.list_setup_imports().is_ok_and(|l| l.iter().all(|i| i.undone_at.is_some()))
            });
        let mut ui = setup_ui().lock().unwrap();
        let review = ui.review.as_ref().map(|r| {
            let (lines, acts) = setup_review_rows(&st, r);
            let ticked = r.plan.changes.iter().filter(|c| r.ticked.contains(&c.key)).count();
            let all = r.plan.changes.iter().filter(|c| c.action != store::setup::ChangeAction::Choose).count();
            let mut summary = st
                .t(if all == 1 { "setup_review_from_one" } else { "setup_review_from" })
                .replace("{who}", &r.plan.prepared_by)
                .replace("{when}", &short_when(&setup_file::made_at_here(&r.plan.made_at)))
                .replace("{n}", &ticked.to_string())
                .replace("{m}", &all.to_string());
            if r.plan.loaded_before.is_some() {
                summary.push(' ');
                summary.push_str(&st.t("setup_review_before"));
            }
            if r.plan.open_orders > 0 {
                summary.push(' ');
                summary.push_str(&st.t("setup_review_open_orders"));
            }
            summary.push(' ');
            summary.push_str(&st.t("setup_review_tap"));
            let sensitive = r.plan.changes.iter().any(|c| c.sensitive && r.ticked.contains(&c.key));
            let yes = st.t(if r.sensitive_yes { "setup_yes_on" } else { "setup_yes_off" });
            let apply = st.t("setup_apply").replace("{n}", &ticked.to_string());
            (lines, acts, summary, sensitive, yes, apply)
        });
        let fresh_line = ui.fresh.as_ref().map(|(f, plan)| {
            // A new shop takes every change (see apply_fresh_setup).
            let n = plan.changes.len();
            // What the changes are, in the file's order, each kind once: the
            // sentence used to list "menu, tables, staff and settings" for
            // every file, so 3 changes read as four things (emulator, 2026-12-24).
            let mut kinds: Vec<&str> = Vec::new();
            for c in &plan.changes {
                if !kinds.contains(&c.kind.as_str()) {
                    kinds.push(c.kind.as_str());
                }
            }
            let what = kinds.iter().map(|k| setup_kind_word(&st, k)).collect::<Vec<_>>().join(", ");
            st.t(if n == 1 { "setup_first_summary_one" } else { "setup_first_summary" })
                // A shop never given a name showed as “” (emulator, 2026-12-24).
                .replace(
                    "{shop}",
                    if f.shop_name.trim().is_empty() { st.t("shop") } else { f.shop_name.clone() }.as_str(),
                )
                .replace("{who}", &f.prepared_by)
                .replace("{n}", &n.to_string())
                .replace("{what}", &what)
        });
        drop(st);
        let reviewing = review.is_some();
        if let Some((lines, acts, ..)) = &review {
            ui.lines = lines.clone();
            ui.acts = acts.clone();
        } else {
            ui.lines.clear();
            ui.acts.clear();
        }
        drop(ui);
        self.ui.view(cx, ids!(setup_files_box)).set_visible(cx, host);
        self.ui.widget(cx, ids!(setup_copy_banner)).set_visible(cx, banner.is_some());
        if let Some(b) = &banner {
            self.ui.widget(cx, ids!(setup_copy_banner)).set_text(cx, &plain_display_text(b));
        }
        let in_copy = banner.is_some();
        self.ui.view(cx, ids!(setup_actions)).set_visible(cx, !reviewing);
        self.ui.button(cx, ids!(setup_changes_btn)).set_visible(cx, in_copy);
        for path in [ids!(setup_save_btn), ids!(setup_help_btn), ids!(setup_load_btn)] {
            self.ui.button(cx, path).set_visible(cx, !in_copy);
        }
        self.ui.button(cx, ids!(setup_undo_btn)).set_visible(cx, undo);
        self.ui.view(cx, ids!(setup_review)).set_visible(cx, reviewing);
        if let Some((_, _, summary, sensitive, yes, apply)) = review {
            self.ui.widget(cx, ids!(setup_review_summary)).set_text(cx, &plain_display_text(&summary));
            self.ui.button(cx, ids!(setup_review_yes)).set_visible(cx, sensitive);
            self.ui.button(cx, ids!(setup_review_yes)).set_text(cx, &plain_display_text(&yes));
            self.ui.button(cx, ids!(setup_apply_btn)).set_text(cx, &plain_display_text(&apply));
            self.ui.widget(cx, ids!(setup_review_list)).redraw(cx);
        }
        // Lock screen of a new shop.
        self.ui.view(cx, ids!(lock_setup_box)).set_visible(cx, new_shop);
        self.ui.button(cx, ids!(lock_setup_load)).set_visible(cx, new_shop && fresh_line.is_none());
        self.ui.view(cx, ids!(lock_setup_card)).set_visible(cx, new_shop && fresh_line.is_some());
        if let Some(line) = &fresh_line {
            self.ui.widget(cx, ids!(lock_setup_summary)).set_text(cx, &plain_display_text(line));
        }
    }

    fn handle_setup_file_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let mut changed = false;
        for action in actions.iter() {
            let Some(fd) = action.downcast_ref::<FileDialogAction>() else { continue };
            match fd {
                FileDialogAction::FileSelected { id, paths } if *id == live_id!(setup_file_pick) => {
                    if let Some(path) = paths.first() {
                        self.on_setup_file_picked(cx, path.clone());
                        changed = true;
                    }
                }
                FileDialogAction::SaveFileSelected { id, path } if *id == live_id!(setup_save_pick) => {
                    self.write_setup_file(cx, path.clone());
                }
                FileDialogAction::SaveFileCancelled { id } if *id == live_id!(setup_save_pick) => {
                    setup_ui().lock().unwrap().pending_save = None;
                }
                _ => {}
            }
        }
        if self.ui.button(cx, ids!(setup_save_btn)).clicked(actions) {
            self.begin_setup_save(cx, setup_file::SetupKind::Setup);
        }
        if self.ui.button(cx, ids!(setup_help_btn)).clicked(actions) {
            self.begin_setup_save(cx, setup_file::SetupKind::Copy);
        }
        if self.ui.button(cx, ids!(setup_changes_btn)).clicked(actions) {
            self.begin_setup_save(cx, setup_file::SetupKind::Changes);
        }
        if self.ui.button(cx, ids!(setup_load_btn)).clicked(actions) {
            self.pick_setup_file(cx, SetupPickFor::Load);
        }
        if self.ui.button(cx, ids!(lock_setup_load)).clicked(actions) {
            self.pick_setup_file(cx, SetupPickFor::Fresh);
        }
        if self.ui.button(cx, ids!(device_role_setup_copy)).clicked(actions) {
            self.pick_setup_file(cx, SetupPickFor::OpenCopy);
        }
        if self.ui.button(cx, ids!(setup_undo_btn)).clicked(actions) {
            self.undo_last_setup_import(cx);
            changed = true;
        }
        if self.ui.button(cx, ids!(setup_review_cancel)).clicked(actions) {
            setup_ui().lock().unwrap().review = None;
            changed = true;
        }
        if self.ui.button(cx, ids!(lock_setup_skip)).clicked(actions) {
            setup_ui().lock().unwrap().fresh = None;
            changed = true;
        }
        if self.ui.button(cx, ids!(lock_setup_apply)).clicked(actions) {
            let _ = self.apply_fresh_setup(cx);
            changed = true;
        }
        if self.ui.button(cx, ids!(setup_review_yes)).clicked(actions) {
            if let Some(r) = setup_ui().lock().unwrap().review.as_mut() {
                r.sensitive_yes = !r.sensitive_yes;
            }
            changed = true;
        }
        if self.ui.button(cx, ids!(setup_apply_btn)).clicked(actions) {
            self.apply_setup_review(cx);
            changed = true;
        }
        if self.ui.button(cx, ids!(setup_review_print_only)).clicked(actions) {
            // Only the bill, KOT, WhatsApp and SMS formats and the print
            // layouts: everything else in the file is left unticked.
            if let Some(r) = setup_ui().lock().unwrap().review.as_mut() {
                let keep: Vec<String> = r
                    .plan
                    .changes
                    .iter()
                    .filter(|c| !c.sensitive && c.kind == "setting")
                    .filter(|c| r.plan.records.get(c.record).is_some_and(|rec| is_print_setting(&rec.label)))
                    .map(|c| c.key.clone())
                    .collect();
                r.ticked = keep.into_iter().collect();
            }
            changed = true;
        }
        let tapped = {
            let widget = self.ui.widget(cx, ids!(setup_review_list));
            let list = widget.portal_list(cx, ids!(list));
            list.items_with_actions(actions)
                .into_iter()
                .find(|(_, item)| item.button(cx, ids!(pick)).clicked(actions))
                .map(|(item_id, _)| item_id)
        };
        if let Some(i) = tapped {
            self.tap_setup_row(cx, i);
            changed = true;
        }
        if changed {
            self.paint_setup_files(cx);
            self.ui.redraw(cx);
        }
    }

    fn pick_setup_file(&mut self, cx: &mut Cx, why: SetupPickFor) {
        if why == SetupPickFor::OpenCopy {
            self.resolve_data_base(cx);
        }
        setup_ui().lock().unwrap().pick_for = why;
        // A dialog's title is a plain line: no "…" (zenity refuses it where
        // the system has no UTF-8 locale).
        let title = app_t("setup_load_btn").trim_end_matches('…').to_string();
        cx.open_select_file_dialog(
            FileDialog::new()
                .set_title(title)
                .add_filter("Khaynjo setup".into(), vec![setup_file::EXTENSION.into()])
                .set_id(live_id!(setup_file_pick)),
        );
    }

    /// Make the file now (it is small: the setup, not the books) and ask
    /// where it goes.
    fn begin_setup_save(&mut self, cx: &mut Cx, kind: setup_file::SetupKind) {
        let made = (|| -> Result<(Vec<u8>, String), String> {
            let st = app_state().lock().unwrap();
            st.require_server_host("Save a setup file")?;
            let actor = st.actor()?;
            let store = st.store.as_ref().ok_or("Storage not ready")?;
            let file = match kind {
                setup_file::SetupKind::Changes => store.export_setup_changes(&actor.name)?,
                kind => store.export_setup(kind, &actor.name)?,
            };
            let bytes = file.to_bytes()?;
            let shop: String = file
                .shop_name
                .chars()
                .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
                .collect();
            let shop = shop.trim_matches('-').to_string();
            let what = match kind {
                setup_file::SetupKind::Setup => "setup",
                setup_file::SetupKind::Copy => "copy",
                setup_file::SetupKind::Changes => "changes",
            };
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
            let shop = if shop.is_empty() { "shop".to_string() } else { shop };
            Ok((bytes, format!("{shop}-{what}-{stamp}.{}", setup_file::EXTENSION)))
        })();
        match made {
            Ok((bytes, name)) => {
                setup_ui().lock().unwrap().pending_save = Some(bytes);
                cx.open_save_file_dialog(
                    FileDialog::new()
                        .set_title(app_t("setup_save_btn").trim_end_matches('…').to_string())
                        .set_filename(name)
                        .add_filter("Khaynjo setup".into(), vec![setup_file::EXTENSION.into()])
                        .set_id(live_id!(setup_save_pick)),
                );
            }
            Err(e) => self.show_refusal(cx, e),
        }
    }

    fn write_setup_file(&mut self, cx: &mut Cx, target: PathBuf) {
        let Some(bytes) = setup_ui().lock().unwrap().pending_save.take() else { return };
        let text = target.display().to_string();
        let written = if text.starts_with("content://") {
            cx.write_content_uri(&text, &bytes)
        } else {
            std::fs::write(&target, &bytes).is_ok()
        };
        if written {
            self.show_ok(cx, app_t("setup_saved"));
        } else {
            self.show_error(cx, app_t("setup_save_failed"));
        }
    }

    fn on_setup_file_picked(&mut self, cx: &mut Cx, path: PathBuf) {
        let why = setup_ui().lock().unwrap().pick_for;
        let file = setup_read_picked(cx, &path)
            .and_then(|bytes| setup_file::SetupFile::from_bytes(&bytes).map_err(|e| e.message().to_string()));
        let file = match file {
            Ok(f) => f,
            Err(e) => {
                self.show_refusal(cx, e);
                return;
            }
        };
        match why {
            SetupPickFor::OpenCopy => self.open_setup_copy_job(cx, file),
            SetupPickFor::Fresh => {
                let planned = {
                    let st = app_state().lock().unwrap();
                    st.store
                        .as_ref()
                        .ok_or_else(|| "Storage not ready".to_string())
                        .and_then(|s| s.plan_setup(&file, &std::collections::HashMap::new(), true))
                };
                match planned {
                    Ok(plan) => {
                        setup_ui().lock().unwrap().fresh = Some((file, plan));
                        // A refusal of an earlier pick stayed under Save.
                        app_state().lock().unwrap().status.clear();
                        self.ui.widget(cx, ids!(pin_status)).set_text(cx, " ");
                    }
                    Err(e) => self.show_refusal(cx, e),
                }
            }
            SetupPickFor::Load => {
                let planned = {
                    let st = app_state().lock().unwrap();
                    st.require_server_host("Load a setup file")
                        .and_then(|_| st.store.as_ref().ok_or_else(|| "Storage not ready".to_string()))
                        .and_then(|s| s.plan_setup(&file, &std::collections::HashMap::new(), false))
                };
                match planned {
                    Ok(plan) if plan.changes.is_empty() => self.show_ok(cx, app_t("setup_nothing")),
                    Ok(plan) => {
                        let ticked = plan.ticked_keys();
                        let seen = plan.changes.iter().map(|c| c.key.clone()).collect();
                        setup_ui().lock().unwrap().review = Some(SetupReview {
                            file,
                            plan,
                            choices: std::collections::HashMap::new(),
                            ticked,
                            seen,
                            sensitive_yes: false,
                        });
                    }
                    Err(e) => self.show_refusal(cx, e),
                }
            }
        }
        self.paint_setup_files(cx);
        self.ui.redraw(cx);
    }

    /// A row tapped: tick / untick, or the next answer to "which one?".
    fn tap_setup_row(&mut self, cx: &mut Cx, i: usize) {
        use store::setup::RecordChoice;
        let act = setup_ui().lock().unwrap().acts.get(i).cloned();
        let Some(act) = act else { return };
        let replan = {
            let mut ui = setup_ui().lock().unwrap();
            let Some(r) = ui.review.as_mut() else { return };
            match act {
                SetupRowAct::Toggle(key) => {
                    if !r.ticked.remove(&key) {
                        r.ticked.insert(key);
                    }
                    false
                }
                SetupRowAct::Choose(idx) => {
                    let Some(rec) = r.plan.records.get(idx) else { return };
                    let options: Vec<RecordChoice> = std::iter::once(RecordChoice::New)
                        .chain(rec.candidates.iter().map(|(id, _)| RecordChoice::Same(id.clone())))
                        .collect();
                    let next = match r.choices.get(&rec.file_id) {
                        None => options[0].clone(),
                        Some(now) => {
                            let at = options.iter().position(|o| o == now).unwrap_or(0);
                            options[(at + 1) % options.len()].clone()
                        }
                    };
                    r.choices.insert(rec.file_id.clone(), next);
                    true
                }
            }
        };
        if replan {
            let result = {
                let st = app_state().lock().unwrap();
                let ui = setup_ui().lock().unwrap();
                let r = ui.review.as_ref().unwrap();
                st.store
                    .as_ref()
                    .ok_or_else(|| "Storage not ready".to_string())
                    .and_then(|s| s.plan_setup(&r.file, &r.choices, false))
            };
            match result {
                Ok(plan) => {
                    let mut ui = setup_ui().lock().unwrap();
                    let r = ui.review.as_mut().unwrap();
                    for c in &plan.changes {
                        if r.seen.insert(c.key.clone()) && c.ticked {
                            r.ticked.insert(c.key.clone());
                        }
                    }
                    r.plan = plan;
                }
                Err(e) => self.show_refusal(cx, e),
            }
        }
        self.paint_setup_files(cx);
        self.ui.widget(cx, ids!(setup_review_list)).redraw(cx);
    }

    fn apply_setup_review(&mut self, cx: &mut Cx) {
        let result = {
            let mut st = app_state().lock().unwrap();
            let outcome = (|| -> Result<usize, String> {
                st.require_server_host("Load a setup file")?;
                let actor = st.actor()?;
                let ui = setup_ui().lock().unwrap();
                let r = ui.review.as_ref().ok_or("Nothing to apply")?;
                let store = st.store.as_ref().ok_or("Storage not ready")?;
                let (_id, n) = store.apply_setup(&r.file, &r.plan, &r.ticked, r.sensitive_yes, &actor)?;
                Ok(n)
            })();
            if outcome.is_ok() {
                let _ = st.reload_all();
            }
            outcome
        };
        match result {
            Ok(n) => {
                setup_ui().lock().unwrap().review = None;
                self.show_ok(cx, app_t(if n == 1 { "setup_applied_one" } else { "setup_applied" }).replace("{n}", &n.to_string()));
                self.sync_chrome(cx);
            }
            Err(e) => self.show_refusal(cx, e),
        }
    }

    /// First run: the whole prepared setup into this new shop. The Owner's
    /// tap on "Load it" is their yes for everything in it; so is saving the
    /// Owner PIN with the file still waiting (`try_unlock`). True when it
    /// loaded, or none was waiting.
    fn apply_fresh_setup(&mut self, cx: &mut Cx) -> bool {
        let Some((file, plan)) = setup_ui().lock().unwrap().fresh.take() else { return true };
        let result = {
            let mut st = app_state().lock().unwrap();
            let outcome = (|| -> Result<usize, String> {
                let store = st.store.as_ref().ok_or("Storage not ready")?;
                let owner = store
                    .list_staff()?
                    .into_iter()
                    .find(|s| s.is_owner())
                    .ok_or_else(|| "Owner account missing".to_string())?;
                let ticked: std::collections::HashSet<String> = plan
                    .changes
                    .iter()
                    .filter(|c| c.action != store::setup::ChangeAction::Choose)
                    .map(|c| c.key.clone())
                    .collect();
                let (_id, n) = store.apply_setup(&file, &plan, &ticked, true, &owner)?;
                Ok(n)
            })();
            if outcome.is_ok() {
                let _ = st.reload_all();
            }
            outcome
        };
        match result {
            Ok(n) => {
                self.show_ok(cx, app_t(if n == 1 { "setup_applied_one" } else { "setup_applied" }).replace("{n}", &n.to_string()));
                self.sync_chrome(cx);
                true
            }
            Err(e) => {
                self.show_refusal(cx, e);
                false
            }
        }
    }

    fn undo_last_setup_import(&mut self, cx: &mut Cx) {
        let result = {
            let mut st = app_state().lock().unwrap();
            let outcome = (|| -> Result<store::setup::UndoReport, String> {
                st.require_server_host("Undo a setup import")?;
                let actor = st.actor()?;
                let store = st.store.as_ref().ok_or("Storage not ready")?;
                let last = store
                    .list_setup_imports()?
                    .into_iter()
                    .find(|i| i.undone_at.is_none())
                    .ok_or_else(|| store::setup::ERR_UNDONE.to_string())?;
                store.undo_setup_import(&last.id, &actor)
            })();
            if outcome.is_ok() {
                let _ = st.reload_all();
            }
            outcome
        };
        match result {
            Ok(report) => {
                self.show_ok(
                    cx,
                    app_t("setup_undone")
                        .replace("{n}", &report.restored.to_string())
                        .replace("{k}", &report.kept.len().to_string()),
                );
                self.sync_chrome(cx);
            }
            Err(e) => self.show_refusal(cx, e),
        }
    }

    /// DeviceSetup: a new shop of its own on this install, holding the copy.
    fn open_setup_copy_job(&mut self, cx: &mut Cx, file: setup_file::SetupFile) {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        // A normal shop setup file, not a copy for editing: say what to do
        // with it, not only that it is the wrong kind (2027-01-01).
        if file.kind != setup_file::SetupKind::Copy {
            self.set_status(cx, app_t("setup_not_copy_open"));
            return;
        }
        let Some(base) = app_state().lock().unwrap().data_base.clone() else {
            self.set_status(cx, "Storage not ready");
            return;
        };
        if !role_open_start(&app_t("creating_server")) {
            return;
        }
        let open_gen = role_open_gen().load(std::sync::atomic::Ordering::SeqCst);
        let opened = app_t("setup_copy_opened").replace("{shop}", &file.shop_name);
        let _ = std::thread::Builder::new()
            .name("khaynjo-setup-copy".into())
            .spawn(move || {
                net::stop_server();
                let result = (|| -> Result<RoleOpenReady, String> {
                    if file.kind != setup_file::SetupKind::Copy {
                        return Err(store::setup::ERR_NOT_COPY.into());
                    }
                    let name = app_t("setup_copy_name").replace("{shop}", &file.shop_name);
                    let (info, store) = local_servers::create_local_server(&base, &name)?;
                    let owner = store
                        .list_staff()?
                        .into_iter()
                        .find(|s| s.is_owner())
                        .ok_or_else(|| "Owner account missing".to_string())?;
                    if let Err(e) = store.open_setup_copy(&file, &owner) {
                        drop(store);
                        let _ = local_servers::delete_local_server(&base, &info.id);
                        return Err(e);
                    }
                    if role_open_stale(open_gen) {
                        return Err("Cancelled".into());
                    }
                    Ok(RoleOpenReady::ServerFromCloud { store, status: opened, note: None })
                })();
                role_open_finish(open_gen, result);
            });
        self.paint_role_open_busy_chrome(cx);
    }
}
