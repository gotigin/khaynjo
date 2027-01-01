/// Under a "type or pick" field (see `suggest.rs`): closed it draws
/// nothing; open it is a capped scrolling list of what the shop already
/// has for that field. `field` names which [`SuggestField`] it serves.
#[derive(Script, ScriptHook, Widget)]
struct SuggestList {
    #[deref]
    view: View,
    #[live]
    field: String,
    #[rust]
    drawn_rev: u64,
    /// Rows kept while the close height tween finishes.
    #[rust]
    hold_rows: Vec<suggest::SuggestRow>,
}

impl SuggestList {
    fn is_open(&self) -> bool {
        app_state().lock().unwrap().suggest_open.map(|f| f.key()) == Some(self.field.as_str())
    }

    fn anim_key(&self) -> String {
        format!("suggest:{}", self.field)
    }
}

impl Widget for SuggestList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let cols_menu = self.field == "floor_cols";
        // Paper lists mark the paper in use (✓) like a dropdown's pick.
        let paper_menu = self.field == "bill_preview_paper" || self.field == "kot_preview_paper";
        let (open, rows, rev, lang, selected_cols) = {
            let st = app_state().lock().unwrap();
            (
                st.suggest_open.map(|f| f.key()) == Some(self.field.as_str()),
                st.suggest_rows.clone(),
                st.suggest_rev,
                st.locale.language.clone(),
                st.floor_columns,
            )
        };
        // hold_rows is only for the *close* height tween. While open, always
        // follow live `suggest_rows` — including empty (no matches). Keeping
        // the last unfiltered set when the query matches nothing made typing
        // look broken (field query with zero matches still showed every row).
        if open {
            self.hold_rows = rows.clone();
        }
        let draw_rows = if open {
            &rows
        } else {
            &self.hold_rows
        };
        let logic_open = open && !rows.is_empty();
        let row_h = *suggest_row_height().lock().unwrap();
        let n = draw_rows.len();
        let full_h = if n == 0 {
            0.0
        } else {
            list_content_height(n, row_h, 6.0).min(SUGGEST_MAX_HEIGHT)
        };
        // Inside an AnchoredPopup (popup.rs): full height at once (the list
        // floats, nothing below it moves), capped to the room the popup has
        // between the field and the window edge — the rest scrolls.
        let (height, should_draw) = if let Some(limit) = popup_draw_limit() {
            if logic_open {
                (full_h.min(limit), true)
            } else {
                (0.0, false)
            }
        } else {
            let tweened = list_height_tween(&self.anim_key(), logic_open, full_h);
            if list_height_tweening(&self.anim_key())
            {
                schedule_ui_tween_frame(cx);
            }
            tweened
        };
        if !should_draw || height < 0.5 || draw_rows.is_empty() {
            if !should_draw {
                self.hold_rows.clear();
            }
            return DrawStep::done();
        }
        let walk = Walk {
            height: Size::Fixed(height),
            ..walk
        };
        let use_text = locale::t(&lang, "use");
        let new_rev = self.drawn_rev != rev && open;
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                // Always open from the top so every value is reachable by scroll.
                if new_rev {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, n);
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(row) = draw_rows.get(item_id) else {
                        continue;
                    };
                    let selected = (cols_menu
                        && selected_cols >= 1
                        && row.value.parse::<usize>().ok() == Some(selected_cols))
                        || (paper_menu && row.action == "\u{2713}");
                    // The selected row is its own template (its background is
                    // the selected wash); hit Button hover sits on top.
                    let template = if selected { id!(ItemSel) } else { id!(Item) };
                    let item = list.item(cx, item_id, template);
                    item.widget(cx, ids!(title)).set_text(cx, &row.value);
                    item.widget(cx, ids!(subtitle)).set_text(cx, &row.subtitle);
                    item.widget(cx, ids!(subtitle)).set_visible(cx, !row.subtitle.is_empty());
                    if cols_menu || paper_menu {
                        item.label(cx, ids!(action)).set_visible(cx, selected);
                        item.label(cx, ids!(action)).set_text(
                            cx,
                            if selected { "\u{2713}" } else { "" },
                        );
                    } else {
                        let action = if row.action.trim().is_empty() {
                            use_text.as_str()
                        } else {
                            row.action.as_str()
                        };
                        item.label(cx, ids!(action)).set_visible(cx, true);
                        item.label(cx, ids!(action)).set_text(cx, action);
                    }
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
        remember_content_row(cx, &mut self.view, suggest_row_height(), row_h, measured_row);
        self.drawn_rev = rev;
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let live = list_height_tweening(&self.anim_key());
        if self.is_open() || live {
            // Keep NextFrame pumping while this list is tweening.
            if live {
                schedule_ui_tween_frame(cx);
            }
            claim_list_nested_scroll(cx, &self.view, event);
            self.view.handle_event(cx, event, scope);
            claim_list_nested_scroll(cx, &self.view, event);
        }
    }
}

/// Tallest a "type or pick" list gets before it scrolls (about six rows).
const SUGGEST_MAX_HEIGHT: f64 = 330.0;

/// Order-desk kitchen dropdown: same open/rows as [`SuggestList`] for
/// `kot_station`, but each row is a checkbox item (checked = station is on
/// unsent dishes / Don't use).
#[derive(Script, ScriptHook, Widget)]
struct StationCheckList {
    #[deref]
    view: View,
    #[live]
    field: String,
    /// True while the menu was drawn open last frame — scroll resets only
    /// on open, never on checkbox refresh (that felt like a jump).
    #[rust]
    was_open: bool,
    #[rust]
    hold_rows: Vec<suggest::SuggestRow>,
}

impl StationCheckList {
    fn is_open(&self) -> bool {
        app_state().lock().unwrap().suggest_open.map(|f| f.key()) == Some(self.field.as_str())
    }

    fn anim_key(&self) -> String {
        format!("station:{}", self.field)
    }
}

impl Widget for StationCheckList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (open, rows, lang) = {
            let st = app_state().lock().unwrap();
            (
                st.suggest_open.map(|f| f.key()) == Some(self.field.as_str()),
                st.suggest_rows.clone(),
                st.locale.language.clone(),
            )
        };
        // hold_rows is only for the *close* height tween. While open, always
        // follow live `suggest_rows` — including empty (no matches). Keeping
        // the last unfiltered set when the query matches nothing made typing
        // look broken (field query with zero matches still showed every row).
        if open {
            self.hold_rows = rows.clone();
        }
        let draw_rows = if open {
            &rows
        } else {
            &self.hold_rows
        };
        let logic_open = open && !rows.is_empty();
        let row_h = *suggest_row_height().lock().unwrap();
        let n = draw_rows.len();
        let full_h = if n == 0 {
            0.0
        } else {
            let full = list_content_height(n, row_h, 0.0);
            // Printer lists show every printer (3l, 2027-01-02: on Windows only
            // the first 6 of a capped list could be reached, and a list cut
            // at a row's edge gave no sign that more were below); the page
            // scrolls instead. Other lists stay capped, cut through a row so
            // the half row shows there is more.
            let printers = matches!(
                self.field.as_str(),
                "station_vps" | "bill_printers" | "test_printers" | "kot_test_printers" | "printer_assign"
            );
            if printers || full <= SUGGEST_MAX_HEIGHT {
                full
            } else {
                let step = row_h.max(1.0);
                ((SUGGEST_MAX_HEIGHT / step).floor() - 0.5).max(1.5) * step
            }
        };
        let (height, should_draw) = list_height_tween(&self.anim_key(), logic_open, full_h);
        if list_height_tweening(&self.anim_key())
        {
            schedule_ui_tween_frame(cx);
        }
        if !should_draw || height < 0.5 || draw_rows.is_empty() {
            if !should_draw {
                self.was_open = false;
                self.hold_rows.clear();
            }
            return DrawStep::done();
        }
        let just_opened = !self.was_open && open;
        self.was_open = true;
        let walk = Walk {
            height: Size::Fixed(height),
            ..walk
        };
        let use_l = locale::t(&lang, "use");
        let unassigned = locale::t(&lang, "kot_unassigned");
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if just_opened {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, n);
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(row) = draw_rows.get(item_id) else {
                        continue;
                    };
                    if row.subtitle == FIND_PRINTERS_ROW {
                        // No printer saved: one Find printers button, no box.
                        let item = list.item(cx, item_id, id!(FindItem));
                        let btn = item.button(cx, ids!(find_printers_row));
                        if btn.text() != row.value {
                            btn.set_text(cx, &row.value);
                        }
                        item.draw_all_unscoped(cx);
                        drew += 1;
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    let is_unassigned = row.value.eq_ignore_ascii_case(&unassigned);
                    item.widget(cx, ids!(title)).set_text(cx, &row.value);
                    let printer_assign = self.field == "printer_assign";
                    let station_vps = self.field == "station_vps"
                        || self.field == "bill_printers"
                        || self.field == "test_printers"
                        || self.field == "kot_test_printers";
                    let team_stations = self.field == "team_kot_stations";
                    // PrinterAssign / station VPs keep id in subtitle — never show it.
                    let sub = if printer_assign || station_vps {
                        String::new()
                    } else {
                        row.subtitle.clone()
                    };
                    item.widget(cx, ids!(subtitle)).set_text(cx, &sub);
                    item.widget(cx, ids!(subtitle)).set_visible(
                        cx,
                        !printer_assign && !station_vps && !row.subtitle.is_empty(),
                    );
                    let action = row.action.trim();
                    let checked = !action.is_empty() && action != use_l;
                    // Drawn box / filled+✓ — ☐ was missing from Noto (tofu).
                    item.view(cx, ids!(check_off)).set_visible(cx, !checked);
                    item.view(cx, ids!(check_on)).set_visible(cx, checked);
                    // Team person access: checkboxes only — no print-order ↑↓.
                    // Test-printer checklists are multi-check only (no priority).
                    let test_pick =
                        self.field == "test_printers" || self.field == "kot_test_printers";
                    if team_stations
                        || is_unassigned
                        || test_pick
                        || ((printer_assign || station_vps) && !checked)
                    {
                        item.label(cx, ids!(prio)).set_visible(cx, false);
                        item.button(cx, ids!(prio_up)).set_visible(cx, false);
                        item.button(cx, ids!(prio_down)).set_visible(cx, false);
                    } else {
                        let mut ord = 0usize;
                        let mut station_ids: Vec<usize> = Vec::new();
                        for (i, r) in draw_rows.iter().enumerate() {
                            if r.value.eq_ignore_ascii_case(&unassigned) {
                                continue;
                            }
                            if printer_assign || station_vps {
                                let a = r.action.trim();
                                if a.is_empty() || a == use_l {
                                    continue;
                                }
                            }
                            station_ids.push(i);
                            ord += 1;
                            if i == item_id {
                                break;
                            }
                        }
                        let can_up = station_ids.len() > 1 && station_ids.first() != Some(&item_id);
                        let can_down = {
                            let last = if printer_assign || station_vps {
                                draw_rows.iter().rposition(|r| {
                                    let a = r.action.trim();
                                    !a.is_empty() && a != use_l
                                })
                            } else {
                                draw_rows.iter().rposition(|r| {
                                    !r.value.eq_ignore_ascii_case(&unassigned)
                                })
                            };
                            last != Some(item_id)
                        };
                        item.label(cx, ids!(prio)).set_visible(cx, true);
                        item.label(cx, ids!(prio)).set_text(cx, &format!("#{ord}"));
                        item.button(cx, ids!(prio_up)).set_visible(cx, can_up);
                        item.button(cx, ids!(prio_down)).set_visible(cx, can_down);
                    }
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
        remember_content_row(cx, &mut self.view, suggest_row_height(), row_h, measured_row);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let live = list_height_tweening(&self.anim_key());
        if !self.is_open() && !live {
            return;
        }
        if live {
            schedule_ui_tween_frame(cx);
        }
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// The item form's category picker (see [`CategoryPick`]) — the item
/// picker's twin: closed it draws nothing; open it is a capped scrolling
/// viewport. Rows show the category's photo, else its initials; a shelf
/// folder shows one of its dishes.
#[derive(Script, ScriptHook, Widget)]
struct CategoryPickList {
    #[deref]
    view: View,
    #[rust]
    drawn_rev: u64,
    #[rust]
    hold_picks: Vec<CategoryPick>,
}

impl Widget for CategoryPickList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (open, picks, rev, categories, lang) = {
            let st = app_state().lock().unwrap();
            (
                st.category_picker_open,
                st.category_picks.clone(),
                st.category_picks_rev,
                st.categories.clone(),
                st.locale.language.clone(),
            )
        };
        if open && !picks.is_empty() {
            self.hold_picks = picks.clone();
        }
        let draw_picks = if open && !picks.is_empty() {
            &picks
        } else {
            &self.hold_picks
        };
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = product_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        if open {
            *pick_grid_cols().lock().unwrap() = cols;
        }
        let grid_rows = draw_picks.len().div_ceil(cols.max(1));
        let logic_open = open && !draw_picks.is_empty();
        let full_h = if draw_picks.is_empty() {
            0.0
        } else {
            list_content_height(grid_rows, DISH_ROW_H, DISH_ROW_GAP).min(DISH_PICK_MAX_HEIGHT)
        };
        let (height, should_draw) = list_height_tween("category_pick", logic_open, full_h);
        if list_height_tweening("category_pick")
        {
            schedule_ui_tween_frame(cx);
        }
        if !should_draw || height < 0.5 || draw_picks.is_empty() {
            if !should_draw {
                self.hold_picks.clear();
            }
            return DrawStep::done();
        }
        // Same card grid as the dish picker (and Add dishes).
        let walk = Walk {
            height: Size::Fixed(height),
            ..walk
        };
        let dir = item_images_dir();
        let use_text = locale::t(&lang, "use");
        let new_text = locale::t(&lang, "new_category_row");
        let mine_text = locale::t(&lang, "your_category");
        let new_rev = self.drawn_rev != rev && open;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if new_rev {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, grid_rows);
                let slots: [&[LiveId]; 6] =
                    [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id >= grid_rows {
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    for (col, path) in slots.iter().enumerate() {
                        let slot = item.widget(cx, path);
                        slot.set_visible(cx, col < cols);
                        if col >= cols {
                            continue;
                        }
                        let tile = slot.view(cx, ids!(tile));
                        let Some(pick) = draw_picks.get(item_id * cols + col) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        let (title, subtitle, initials_from, alias, photo) = match pick {
                            CategoryPick::New(name) => (
                                format!("“{name}”"),
                                new_text.clone(),
                                name.clone(),
                                None,
                                std::path::PathBuf::new(),
                            ),
                            CategoryPick::Mine(id) => {
                                match categories.iter().find(|c| &c.id == id) {
                                    Some(c) => (
                                        c.name.clone(),
                                        mine_text.clone(),
                                        c.name.clone(),
                                        c.first_alias(),
                                        if c.image_key.is_empty() {
                                            std::path::PathBuf::new()
                                        } else {
                                            image_key_path(Some(&c.image_key), &dir)
                                        },
                                    ),
                                    None => {
                                        tile.set_visible(cx, false);
                                        continue;
                                    }
                                }
                            }
                        };
                        tile.set_visible(cx, true);
                        apply_thumb_avatar_kind(
                            cx,
                            &tile,
                            &initials_from,
                            &photo,
                            thumbs::ThumbKind::Card,
                        );
                        let initials = tile.label(cx, ids!(thumb_initials)).text();
                        tile.view(cx, ids!(initials_plate))
                            .set_visible(cx, !initials.is_empty());
                        tile.widget(cx, ids!(title)).set_text(cx, &title);
                        paint_first_alias(cx, &tile, alias.as_deref());
                        tile.widget(cx, ids!(subtitle)).set_text(cx, &subtitle);
                        tile.label(cx, ids!(action)).set_text(cx, &use_text);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.drawn_rev = rev;
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let live = list_height_tweening("category_pick");
        if !app_state().lock().unwrap().category_picker_open && !live {
            return;
        }
        if live {
            schedule_ui_tween_frame(cx);
        }
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// The item form's picker (see [`DishPick`]). Closed, it draws nothing. Open,
/// it is a scrolling viewport of at most [`DISH_PICK_MAX_HEIGHT`], so only the
/// rows on screen draw and only their row-sized photo copies are asked for.
#[derive(Script, ScriptHook, Widget)]
struct DishPickList {
    #[deref]
    view: View,
    /// `dish_picks_rev` this list last drew; a new one scrolls back to the top.
    #[rust]
    drawn_rev: u64,
    #[rust]
    hold_picks: Vec<DishPick>,
}

/// Tallest the picker grows before it scrolls inside itself (css px).
const DISH_PICK_MAX_HEIGHT: f64 = 420.0;
/// Must match `PickCard` height and PortalList `spacing` on both pick lists.
const DISH_ROW_H: f64 = 176.0;
const DISH_ROW_GAP: f64 = 12.0;

impl Widget for DishPickList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (open, picks, rev, products, currency, fiscal, lang) = {
            let st = app_state().lock().unwrap();
            (
                st.dish_picker_open,
                st.dish_picks.clone(),
                st.dish_picks_rev,
                st.products.clone(),
                st.locale.currency.clone(),
                st.fiscal.clone(),
                st.locale.language.clone(),
            )
        };
        if open && !picks.is_empty() {
            self.hold_picks = picks.clone();
        }
        let draw_picks = if open && !picks.is_empty() {
            &picks
        } else {
            &self.hold_picks
        };
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = product_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        if open {
            *pick_grid_cols().lock().unwrap() = cols;
        }
        let grid_rows = draw_picks.len().div_ceil(cols.max(1));
        let logic_open = open && !draw_picks.is_empty();
        let full_h = if draw_picks.is_empty() {
            0.0
        } else {
            list_content_height(grid_rows, DISH_ROW_H, DISH_ROW_GAP).min(DISH_PICK_MAX_HEIGHT)
        };
        let (height, should_draw) = list_height_tween("dish_pick", logic_open, full_h);
        if list_height_tweening("dish_pick")
        {
            schedule_ui_tween_frame(cx);
        }
        if !should_draw || height < 0.5 || draw_picks.is_empty() {
            if !should_draw {
                self.hold_picks.clear();
            }
            return DrawStep::done();
        }
        // DishRow is a fixed card (thumb beside the name). PortalList spacing
        // matches DISH_ROW_GAP. Small results shrink the box; long ones scroll.
        let walk = Walk {
            height: Size::Fixed(height),
            ..walk
        };
        let dir = item_images_dir();
        let use_text = locale::t(&lang, "use");
        let edit_text = locale::t(&lang, "edit");
        let own_text = locale::t(&lang, "own_item_name");
        let on_menu_text = locale::t(&lang, "on_your_menu");
        let new_rev = self.drawn_rev != rev && open;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if new_rev {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, grid_rows);
                let slots: [&[LiveId]; 6] =
                    [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id >= grid_rows {
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    for (col, path) in slots.iter().enumerate() {
                        let slot = item.widget(cx, path);
                        slot.set_visible(cx, col < cols);
                        if col >= cols {
                            continue;
                        }
                        let tile = slot.view(cx, ids!(tile));
                        let Some(pick) = draw_picks.get(item_id * cols + col) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        let (title, subtitle, action, alias, photo) = match pick {
                            DishPick::Own(name) => (
                                format!("“{name}”"),
                                own_text.clone(),
                                use_text.clone(),
                                None,
                                std::path::PathBuf::new(),
                            ),
                            DishPick::Menu(id) => match products.iter().find(|p| &p.id == id) {
                                Some(p) => (
                                    p.name.clone(),
                                    format!(
                                        "{on_menu_text} · {}",
                                        p.price.format_localized(&currency, &fiscal)
                                    ),
                                    edit_text.clone(),
                                    p.first_alias(),
                                    image_key_path(p.image_key.as_deref(), &dir),
                                ),
                                None => {
                                    tile.set_visible(cx, false);
                                    continue;
                                }
                            },
                        };
                        tile.set_visible(cx, true);
                        let name_for_initials = match pick {
                            DishPick::Own(name) => name.as_str(),
                            _ => title.as_str(),
                        };
                        apply_thumb_avatar_kind(
                            cx,
                            &tile,
                            name_for_initials,
                            &photo,
                            thumbs::ThumbKind::Card,
                        );
                        let initials = tile.label(cx, ids!(thumb_initials)).text();
                        tile.view(cx, ids!(initials_plate))
                            .set_visible(cx, !initials.is_empty());
                        tile.widget(cx, ids!(title)).set_text(cx, &title);
                        paint_first_alias(cx, &tile, alias.as_deref());
                        tile.widget(cx, ids!(subtitle)).set_text(cx, &subtitle);
                        tile.label(cx, ids!(action)).set_text(cx, &action);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.drawn_rev = rev;
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let live = list_height_tweening("dish_pick");
        if !app_state().lock().unwrap().dish_picker_open && !live {
            return;
        }
        if live {
            schedule_ui_tween_frame(cx);
        }
        // Pointer over the picker = it owns the wheel; the page must not move.
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// A control that opens a pick list under it — a "type or pick" field or a
/// dropdown button — wrapped so it reads as a dropdown: after the control
/// draws, a chevron is painted at its right edge, ˅ while the list is
/// closed and ˄ while it is open. The open state is read from the list's
/// own flag on every draw (and checked on every event), so the mark can
/// never be left pointing the wrong way — the old "Done · …" button faces
/// stayed after a list closed some other way (owner, 2026-11-14).
/// An open list with no rows draws nothing, so it reads as closed.
/// `field` is the list's `SuggestField` key; `"category"` is the item
/// form's category picker. The mark is drawn, not a widget, so presses go
/// straight to the control inside (which keeps its own id).
#[derive(Script, ScriptHook, Widget)]
struct ComboField {
    #[deref]
    view: View,
    #[live]
    field: String,
    #[live]
    draw_closed: DrawQuad,
    #[live]
    draw_open: DrawQuad,
    /// Mark box width and its gap from the control's right edge.
    #[live(28.0)]
    mark_w: f64,
    #[live(10.0)]
    mark_right: f64,
    #[rust]
    drawn_open: Option<bool>,
}

impl ComboField {
    fn is_open(&self) -> bool {
        let st = app_state().lock().unwrap();
        match self.field.as_str() {
            "category" => st.category_picker_open && !st.category_picks.is_empty(),
            field => st.suggest_open.map(|f| f.key()) == Some(field) && !st.suggest_rows.is_empty(),
        }
    }
}

impl Widget for ComboField {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let open = self.is_open();
        self.drawn_open = Some(open);
        while self.view.draw_walk(cx, scope, walk).step().is_some() {}
        let rect = self.view.area().rect(cx);
        // Hidden or collapsed control (zero size): no mark either.
        if rect.size.x > self.mark_w * 2.0 && rect.size.y > 12.0 {
            let h = rect.size.y.min(36.0);
            let mark = Rect {
                pos: dvec2(
                    rect.pos.x + rect.size.x - self.mark_w - self.mark_right,
                    rect.pos.y + (rect.size.y - h) * 0.5,
                ),
                size: dvec2(self.mark_w, h),
            };
            if open {
                self.draw_open.draw_abs(cx, mark);
            } else {
                self.draw_closed.draw_abs(cx, mark);
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if self.drawn_open.is_some_and(|was| was != self.is_open()) {
            self.drawn_open = None;
            self.view.redraw(cx);
        }
    }
}

/// Menu → Photo → Food photos: the photos carried in the app, as a grid
/// of tiles (photo over its name), [`FOOD_TILE_MIN_W`] wide at least, so a
/// phone shows two or three a row and a wide window up to six. A capped
/// scrolling viewport: only the rows on screen draw, and each asks for a
/// row-sized copy made off the UI thread (see [`thumbs`]), so scrolling
/// through all 1,459 stays smooth. Taps are read in `match_event`.
#[derive(Script, ScriptHook, Widget)]
struct FoodPhotoGrid {
    #[deref]
    view: View,
    #[rust]
    drawn_rev: u64,
}

/// Tallest the grid grows before it scrolls inside itself (css px).
const FOOD_GRID_MAX_HEIGHT: f64 = 520.0;
/// Must match `FoodTile` height and the PortalList `spacing`.
const FOOD_ROW_H: f64 = 176.0;
const FOOD_ROW_GAP: f64 = 10.0;
const FOOD_TILE_MIN_W: f64 = 132.0;
const FOOD_TILE_GAP: f64 = 10.0;

/// Tiles per row for a grid `width` css px wide (2 to 6).
fn food_grid_columns(width: f64) -> usize {
    (((width - 14.0 + FOOD_TILE_GAP) / (FOOD_TILE_MIN_W + FOOD_TILE_GAP)).floor() as usize).clamp(2, 6)
}

/// Tiles per row the food photo grid last drew (taps map back with it).
fn food_grid_cols() -> &'static Mutex<usize> {
    static C: OnceLock<Mutex<usize>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(2))
}

/// Where bundled food photos are written as files for the thumb maker and
/// the item form: beside the shop's photos, not inside them.
fn food_photo_dir() -> std::path::PathBuf {
    let images = item_images_dir();
    images
        .parent()
        .map(|p| p.join("food_photos"))
        .unwrap_or_else(|| images.join("food_photos"))
}

impl Widget for FoodPhotoGrid {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (open, hits, rev) = {
            let st = app_state().lock().unwrap();
            (st.food_photos_open, st.food_photo_hits.clone(), st.food_photo_rev)
        };
        if !open || hits.is_empty() {
            return DrawStep::done();
        }
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = food_grid_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        *food_grid_cols().lock().unwrap() = cols;
        let grid_rows = hits.len().div_ceil(cols);
        let height = list_content_height(grid_rows, FOOD_ROW_H, FOOD_ROW_GAP).min(FOOD_GRID_MAX_HEIGHT);
        let walk = Walk {
            height: Size::Fixed(height),
            ..walk
        };
        let dir = food_photo_dir();
        let photos = food_photos::all();
        let new_rev = self.drawn_rev != rev;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if new_rev {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, grid_rows);
                let slots: [&[LiveId]; 6] =
                    [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id >= grid_rows {
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    for (col, path) in slots.iter().enumerate() {
                        let slot = item.widget(cx, path);
                        slot.set_visible(cx, col < cols);
                        if col >= cols {
                            continue;
                        }
                        let tile = slot.view(cx, ids!(tile));
                        let Some(photo) = hits.get(item_id * cols + col).and_then(|&i| photos.get(i).map(|p| (i, p))) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        tile.set_visible(cx, true);
                        let name = food_photos::dish_name(photo.1.slug);
                        let file = food_photos::file_for(photo.0, &dir).unwrap_or_default();
                        apply_thumb_avatar(cx, &tile, &name, &file);
                        tile.widget(cx, ids!(title)).set_text(cx, &name);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.drawn_rev = rev;
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if !app_state().lock().unwrap().food_photos_open {
            return;
        }
        // Pointer over the grid = it owns the wheel; the page must not move.
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// The food photo category chips: All, then [`food_photos::CATEGORIES`].
fn food_photo_chip_ids() -> [(&'static [LiveId], &'static [LiveId]); 26] {
    [
        (ids!(fp_cat_0), ids!(fp_cat_0_on)),
        (ids!(fp_cat_1), ids!(fp_cat_1_on)),
        (ids!(fp_cat_2), ids!(fp_cat_2_on)),
        (ids!(fp_cat_3), ids!(fp_cat_3_on)),
        (ids!(fp_cat_4), ids!(fp_cat_4_on)),
        (ids!(fp_cat_5), ids!(fp_cat_5_on)),
        (ids!(fp_cat_6), ids!(fp_cat_6_on)),
        (ids!(fp_cat_7), ids!(fp_cat_7_on)),
        (ids!(fp_cat_8), ids!(fp_cat_8_on)),
        (ids!(fp_cat_9), ids!(fp_cat_9_on)),
        (ids!(fp_cat_10), ids!(fp_cat_10_on)),
        (ids!(fp_cat_11), ids!(fp_cat_11_on)),
        (ids!(fp_cat_12), ids!(fp_cat_12_on)),
        (ids!(fp_cat_13), ids!(fp_cat_13_on)),
        (ids!(fp_cat_14), ids!(fp_cat_14_on)),
        (ids!(fp_cat_15), ids!(fp_cat_15_on)),
        (ids!(fp_cat_16), ids!(fp_cat_16_on)),
        (ids!(fp_cat_17), ids!(fp_cat_17_on)),
        (ids!(fp_cat_18), ids!(fp_cat_18_on)),
        (ids!(fp_cat_19), ids!(fp_cat_19_on)),
        (ids!(fp_cat_20), ids!(fp_cat_20_on)),
        (ids!(fp_cat_21), ids!(fp_cat_21_on)),
        (ids!(fp_cat_22), ids!(fp_cat_22_on)),
        (ids!(fp_cat_23), ids!(fp_cat_23_on)),
        (ids!(fp_cat_24), ids!(fp_cat_24_on)),
        (ids!(fp_cat_25), ids!(fp_cat_25_on)),
    ]
}

/// Linux desktops open files through a helper program (zenity, qarma,
/// matedialog or kdialog). With none on PATH, Makepad's dialog answers
/// "cancelled" and the person saw "Picker cancelled" for a tap they never
/// cancelled (found 2026-12-22): say what is missing instead.
fn file_chooser_missing() -> bool {
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        let Some(path) = std::env::var_os("PATH") else {
            return true;
        };
        !std::env::split_paths(&path).any(|dir| {
            ["zenity", "qarma", "matedialog", "kdialog"]
                .iter()
                .any(|bin| dir.join(bin).is_file())
        })
    }
    #[cfg(not(all(target_os = "linux", not(target_os = "android"))))]
    {
        false
    }
}
