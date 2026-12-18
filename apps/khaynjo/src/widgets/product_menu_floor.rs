#[derive(Script, ScriptHook, Widget)]
struct ProductList {
    #[deref]
    view: View,
    /// `menu_pick_rev` this grid last drew; a new one (another category, a
    /// new search, the window opened again) scrolls back to the top.
    #[rust]
    drawn_rev: u64,
    /// When set (Add dishes horizontal pages), draw this tab instead of `menu_category`.
    #[rust]
    page_category: Option<String>,
    /// This grid's page in the Add dishes pager. Pages away from the window
    /// keep their room but draw nothing (`menu_pick_page_near`).
    #[rust]
    pager_page: Option<usize>,
}

#[derive(Script, ScriptHook, Widget)]
struct MenuPickPager {
    #[deref]
    view: View,
    #[rust]
    last_scroll_x: f64,
    /// A press on the dish pages, until it is a swipe, a scroll or a tap.
    #[rust]
    swipe: Option<PagerSwipe>,
}

/// One press on the dish pages. The dish list takes the press for its own
/// up/down scroll, so the pager reads the raw pointer: once the travel is
/// sideways it moves the strip with the finger / mouse, and the release
/// lands on the next or previous category (owner, 2026-11-15).
#[derive(Clone, Copy, Debug)]
struct PagerSwipe {
    start: DVec2,
    start_time: f64,
    start_x: f64,
    /// `None` until the press travelled `PAGER_SWIPE_DECIDE`; then sideways
    /// (`true`, the pager's) or up/down (`false`, the list's).
    sideways: Option<bool>,
}

/// Travel before a press counts as a swipe (under the 24 px tap travel, so
/// a short sideways swipe is never also a dish tap).
const PAGER_SWIPE_DECIDE: f64 = 12.0;
/// Release past this share of a page, or a flick, turns the page.
const PAGER_SWIPE_TURN_SHARE: f64 = 0.2;
const PAGER_FLICK_PX: f64 = 30.0;
const PAGER_FLICK_SPEED: f64 = 400.0;

/// Page a swipe lands on: the next / previous one when the release went far
/// enough or flicked, else back to where it started.
fn pager_swipe_target(start_page: usize, dx: f64, secs: f64, page_w: f64, pages: usize) -> usize {
    let speed = if secs > 0.0 { dx.abs() / secs } else { 0.0 };
    let turn = dx.abs() >= page_w * PAGER_SWIPE_TURN_SHARE
        || (dx.abs() >= PAGER_FLICK_PX && speed >= PAGER_FLICK_SPEED);
    let last = pages.saturating_sub(1);
    if !turn {
        start_page.min(last)
    } else if dx < 0.0 {
        (start_page + 1).min(last)
    } else {
        start_page.saturating_sub(1)
    }
}

/// How much of each dish the open order already has (milli-units), for the
/// cards' − n + and for telling a card tap from a miss.
fn cart_qty_by_product(lines: &[domain::CartLine]) -> std::collections::HashMap<String, i64> {
    let mut by = std::collections::HashMap::new();
    for line in lines {
        let milli = if line.qty_milli > 0 { line.qty_milli } else { line.qty.saturating_mul(1000) };
        *by.entry(line.product_id.clone()).or_insert(0) += milli;
    }
    by
}

impl Widget for ProductList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        // Away from the window: keep the page's room, draw nothing.
        if let Some(page) = self.pager_page {
            let page_w = *menu_pick_viewport_w().lock().unwrap();
            let x = *menu_pick_scroll_now().lock().unwrap();
            if !menu_pick_page_near(page, x, page_w) {
                cx.walk_turtle(walk);
                return DrawStep::done();
            }
        }
        let _span = stall_span("dish_grid_draw");
        let (products, area, currency, fiscal, lang, in_cart, rev) = {
            let st = app_state().lock().unwrap();
            let cat = self
                .page_category
                .as_deref()
                .or(st.menu_category.as_deref());
            (
                // Taps map through the same list (`add_product_to_cart`).
                st.visible_products_for(cat),
                st.current_area(),
                st.locale.currency.clone(),
                st.fiscal.clone(),
                st.locale.language.clone(),
                cart_qty_by_product(&st.cart.lines),
                st.menu_pick_rev,
            )
        };
        // As many tiles across as fit the window the grid sits in (never
        // fewer than two); taps read back the same count.
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = product_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        *product_grid_cols().lock().unwrap() = cols;
        let rows = products.len().div_ceil(cols);
        let new_rev = self.drawn_rev != rev;
        let slots: [&[LiveId]; 6] = [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if new_rev {
                    list.set_first_id_and_scroll(0, 0.0);
                }
                list.set_item_range(cx, 0, rows);
                while let Some(item_id) = list.next_visible_item(cx) {
                    // PortalList keeps asking until its viewport is full; a
                    // zero-height row past the end would never fill it.
                    if item_id >= rows {
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    for (col, path) in slots.iter().enumerate() {
                        let slot = item.widget(cx, path);
                        // Slots past the column count take no room; an empty
                        // slot in the last row keeps its share so the last
                        // tiles stay the same width as the rows above.
                        slot.set_visible(cx, col < cols);
                        if col >= cols {
                            continue;
                        }
                        let tile = slot.view(cx, ids!(tile));
                        let Some(product) = products.get(item_id * cols + col) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        tile.set_visible(cx, true);
                        let qty = in_cart.get(&product.id).copied().unwrap_or(0);
                        let on_order = qty > 0;
                        tile.view(cx, ids!(dim)).set_visible(cx, !product.available);
                        tile.view(cx, ids!(edge)).set_visible(cx, !on_order);
                        tile.view(cx, ids!(edge_on)).set_visible(cx, on_order);
                        tile.view(cx, ids!(stepper)).set_visible(cx, on_order);
                        tile.widget(cx, ids!(name))
                            .set_text(cx, &plain_display_text(&product.name));
                        paint_first_alias(cx, &tile, product.first_alias().as_deref());
                        let price = tile.label(cx, ids!(price));
                        let price_off = tile.label(cx, ids!(price_off));
                        price.set_visible(cx, product.available);
                        price_off.set_visible(cx, !product.available);
                        if product.available {
                            let now = chrono::Local::now();
                            price.set_text(
                                cx,
                                &product
                                    .price_now(&area, now)
                                    .format_localized(&currency, &fiscal),
                            );
                        } else {
                            price_off.set_text(cx, &locale::t(&lang, "sold_out"));
                        }
                        if on_order {
                            let shown = if qty % 1000 == 0 {
                                format!("{}", qty / 1000)
                            } else {
                                format!("{:.2}", qty as f64 / 1000.0)
                                    .trim_end_matches('0')
                                    .to_string()
                            };
                            tile.label(cx, ids!(step_qty)).set_text(cx, &shown);
                        }
                        load_product_card_photo(cx, &tile, product);
                        // The plate only when it carries initials (no photo)
                        // and the − n + is not in its place.
                        let initials = tile.label(cx, ids!(thumb_initials)).text();
                        tile.view(cx, ids!(initials_plate))
                            .set_visible(cx, !on_order && !initials.is_empty());
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        self.drawn_rev = rev;
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // The grid lives in the menu window, which holds the page behind it
        // still: the wheel and swipes scroll the grid alone.
        self.view.handle_event(cx, event, scope);
    }
}

impl MenuPickPager {
    /// Swipe the dish pages sideways with a finger or a mouse press-drag
    /// (owner, 2026-11-15): the strip follows the pointer; the release turns
    /// to the next / previous category or springs back, and the category
    /// tab follows. Returns true for a sideways move it took.
    fn pager_swipe(&mut self, cx: &mut Cx, scroll: &ViewRef, event: &Event) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let Some(pointer) = popup_pointer(event) else {
            return false;
        };
        let pages = self.page_count();
        match pointer {
            PopupPointer::Press { abs, time } => {
                MENU_PICK_SWIPE_TOOK_PRESS.store(false, Relaxed);
                MENU_PICK_SWIPE_HELD.store(false, Relaxed);
                let on_pages = scroll.area().rect(cx).contains(abs);
                self.swipe = (pages > 1 && on_pages && !menu_pick_scroll_programmatic()).then(|| {
                    PagerSwipe {
                        start: abs,
                        start_time: time,
                        start_x: scroll.get_scroll_pos().x,
                        sideways: None,
                    }
                });
                false
            }
            PopupPointer::Move { abs } => {
                let Some(swipe) = self.swipe.as_mut() else {
                    return false;
                };
                let d = abs - swipe.start;
                if swipe.sideways.is_none() {
                    if d.length() < PAGER_SWIPE_DECIDE {
                        return false;
                    }
                    let sideways = d.x.abs() > d.y.abs();
                    swipe.sideways = Some(sideways);
                    if sideways {
                        MENU_PICK_SWIPE_HELD.store(true, Relaxed);
                        MENU_PICK_SWIPE_TOOK_PRESS.store(true, Relaxed);
                    }
                }
                if swipe.sideways != Some(true) {
                    return false;
                }
                let page_w = *menu_pick_viewport_w().lock().unwrap();
                let max_x = (page_w * pages.saturating_sub(1) as f64).max(0.0);
                let x = (swipe.start_x - d.x).clamp(0.0, max_x);
                scroll.set_scroll_pos(cx, dvec2(x, 0.0));
                *menu_pick_scroll_now().lock().unwrap() = x;
                self.view.redraw(cx);
                true
            }
            PopupPointer::Release { abs, time } => {
                let Some(swipe) = self.swipe.take() else {
                    return false;
                };
                if swipe.sideways == Some(true) {
                    let page_w = *menu_pick_viewport_w().lock().unwrap();
                    if page_w > 8.0 {
                        let start_page = (swipe.start_x / page_w).round() as usize;
                        let target = pager_swipe_target(
                            start_page,
                            abs.x - swipe.start.x,
                            time - swipe.start_time,
                            page_w,
                            pages,
                        );
                        let x = target as f64 * page_w;
                        scroll.set_scroll_pos(cx, dvec2(x, 0.0));
                        *menu_pick_scroll_now().lock().unwrap() = x;
                        self.last_scroll_x = x;
                        queue_menu_pick_tab_from_scroll(target);
                    }
                    MENU_PICK_SWIPE_HELD.store(false, Relaxed);
                    self.view.redraw(cx);
                }
                // The list and the card under the press still see the
                // release (their drag ends; the card's tap is refused by
                // `menu_pick_swipe_took_press`).
                false
            }
        }
    }

    fn page_count(&self) -> usize {
        let st = app_state().lock().unwrap();
        if !st.menu_filter.trim().is_empty() {
            return 1;
        }
        menu_pick_tab_keys(&st).len().min(MENU_PICK_PAGE_MAX)
    }

    fn snap_scroll_and_sync_tab(&mut self, cx: &mut Cx) {
        if menu_pick_scroll_programmatic() {
            return;
        }
        let searching = !app_state().lock().unwrap().menu_filter.trim().is_empty();
        if searching {
            return;
        }
        let vp_w = *menu_pick_viewport_w().lock().unwrap();
        if vp_w < 8.0 {
            return;
        }
        let scroll = self.view.view(cx, ids!(pick_scroll));
        let n = self.page_count().max(1);
        let x = scroll.get_scroll_pos().x;
        let idx = ((x / vp_w).round() as usize).min(n - 1);
        let snap_x = idx as f64 * vp_w;
        if (snap_x - x).abs() > 0.5 {
            scroll.set_scroll_pos(cx, dvec2(snap_x, 0.0));
        }
        queue_menu_pick_tab_from_scroll(idx);
        self.view.redraw(cx);
    }
}

impl Widget for MenuPickPager {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (keys, searching, sel_idx, rev) = {
            let st = app_state().lock().unwrap();
            let keys = menu_pick_tab_keys(&st);
            let searching = !st.menu_filter.trim().is_empty();
            let sel_idx = menu_pick_tab_index(&keys, &st.menu_category);
            (keys, searching, sel_idx, st.menu_pick_rev)
        };
        let n = if searching {
            1
        } else {
            keys.len().min(MENU_PICK_PAGE_MAX)
        };
        let vp_w = cx.turtle().next_walk_width(walk.width, walk.margin);
        if vp_w.is_finite() && vp_w > 8.0 {
            *menu_pick_viewport_w().lock().unwrap() = vp_w;
        }
        let scroll = self.view.view(cx, ids!(pick_scroll));
        let strip = scroll.view(cx, ids!(pick_strip));
        // The grids live inside the scroll: hiding it while searching hid
        // the one results page too, so no dish ever matched (regression
        // 33e663d, owner 2026-11-14). Searching = one page, no paging.
        scroll.set_visible(cx, true);
        if let Some(mut strip_v) = strip.borrow_mut() {
            strip_v.walk.width = Size::Fixed(vp_w * n as f64);
        }
        for (i, grid_path) in MENU_PICK_GRIDS.iter().enumerate() {
            let grid = strip.widget(cx, grid_path);
            let show = i < n;
            grid.set_visible(cx, show);
            if let Some(mut pl) = grid.borrow_mut::<ProductList>() {
                pl.walk.width = Size::Fixed(vp_w.max(1.0));
                pl.pager_page = Some(i);
                let key = keys.get(i).cloned().flatten();
                pl.page_category = if searching {
                    None
                } else {
                    key.clone()
                };
                if pl.drawn_rev != rev {
                    pl.drawn_rev = 0;
                }
            }
        }
        if !searching && !menu_pick_scroll_programmatic() {
            let want_x = sel_idx as f64 * vp_w;
            let cur = scroll.get_scroll_pos().x;
            if (cur - want_x).abs() > 1.0
                && menu_pick_scroll_anim().lock().unwrap().is_none()
                && !menu_pick_swipe_held()
                // A swipe's release queued its page: the category follows
                // on the next frame — do not pull the strip back first.
                && pending_menu_pick_tab().lock().unwrap().is_none()
            {
                scroll.set_scroll_pos(cx, dvec2(want_x, 0.0));
                self.last_scroll_x = want_x;
            }
        }
        *menu_pick_scroll_now().lock().unwrap() = scroll.get_scroll_pos().x;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            let _ = step;
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        let scroll = self.view.view(cx, ids!(pick_scroll));
        // A sideways move of a held swipe is the pager's alone: the list
        // under it must not scroll up/down with the finger's wobble.
        if self.pager_swipe(cx, &scroll, event) {
            return;
        }
        let before = scroll.get_scroll_pos().x;
        self.view.handle_event(cx, event, scope);
        let after = scroll.get_scroll_pos().x;
        if matches!(event, Event::Scroll(_)) {
            apply_hstrip_wheel(cx, &scroll, event);
        }
        if (after - before).abs() > 0.5 && !menu_pick_scroll_programmatic() {
            let vp_w = *menu_pick_viewport_w().lock().unwrap();
            if vp_w > 8.0 {
                let idx = ((after / vp_w).round() as usize).min(self.page_count().saturating_sub(1));
                queue_menu_pick_tab_from_scroll(idx);
            }
        }
        if let Event::Actions(actions) = event
            && scroll.finger_up(actions).is_some() {
                self.last_scroll_x = after;
                self.snap_scroll_and_sync_tab(cx);
            }
    }
}

#[derive(Script, ScriptHook, Widget)]
struct MenuList {
    #[deref]
    view: View,
}

impl Widget for MenuList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (products, currency, fiscal, lang) = {
            let st = app_state().lock().unwrap();
            let all = st.products.clone();
            (
                st.menu_list_indices().into_iter().map(|i| all[i].clone()).collect::<Vec<_>>(),
                st.locale.currency.clone(),
                st.fiscal.clone(),
                st.locale.language.clone(),
            )
        };
        let count = products.len();
        // Same column rule as Add dishes. A row is one line of cards, not
        // one dish — taps map with `menu_grid_cols`.
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = product_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        *menu_grid_cols().lock().unwrap() = cols;
        let grid_rows = count.div_ceil(cols.max(1));
        // MenuCard outer is 188 (176 tile + 12 gap band). PortalList ignores
        // layout.spacing between items — the empty band is the visible gap.
        const ROW: f64 = 188.0;
        const GAP: f64 = 0.0;
        let (first, last) = page_window(cx.turtle().pos().y, grid_rows, ROW, GAP);
        let walk = Walk {
            height: Size::Fixed(list_content_height(grid_rows, ROW, GAP)),
            ..walk
        };
        if let Some(mut gap) = self.view.view(cx, ids!(top_gap)).borrow_mut() {
            gap.walk.height = Size::Fixed(first as f64 * (ROW + GAP));
        }
        if let Some(mut boxv) = self.view.view(cx, ids!(list_box)).borrow_mut() {
            boxv.walk.height = Size::Fixed(list_content_height(last.saturating_sub(first), ROW, GAP));
        }
        let editing_id = app_state().lock().unwrap().editing_product_id.clone();
        let slots: [&[LiveId]; 6] = [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, first, last);
                list.set_first_id_and_scroll(first, 0.0);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id < first || item_id >= last {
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
                        let Some(product) = products.get(item_id * cols + col) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        tile.set_visible(cx, true);
                        tile.view(cx, ids!(dim)).set_visible(cx, !product.available);
                        let shown_name = if editing_id.as_deref() == Some(product.id.as_str()) {
                            format!("✓ {}", product.name)
                        } else {
                            product.name.clone()
                        };
                        tile.widget(cx, ids!(name))
                            .set_text(cx, &plain_display_text(&shown_name));
                        paint_first_alias(cx, &tile, product.first_alias().as_deref());
                        tile.label(cx, ids!(price))
                            .set_text(cx, &product.price.format_localized(&currency, &fiscal));
                        let stock_line = if product.tracks_stock() {
                            format!(
                                "{} {}",
                                product.stock_qty,
                                locale::t(&lang, "in_stock")
                            )
                        } else if product.available {
                            locale::t(&lang, "not_tracked")
                        } else {
                            locale::t(&lang, "marked_sold_out")
                        };
                        tile.widget(cx, ids!(stock))
                            .set_text(cx, &plain_display_text(&stock_line));
                        load_product_card_photo(cx, &tile, product);
                        let initials = tile.label(cx, ids!(thumb_initials)).text();
                        tile.view(cx, ids!(initials_plate))
                            .set_visible(cx, !initials.is_empty());
                        tile.button(cx, ids!(sold_out)).set_visible(cx, true);
                        tile.button(cx, ids!(sold_out)).set_text(
                            cx,
                            &locale::t(
                                &lang,
                                if product.available { "sold_out" } else { "restock" },
                            ),
                        );
                        tile.button(cx, ids!(remove)).set_visible(cx, true);
                        tile.button(cx, ids!(restore)).set_visible(cx, false);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // Virtualized rows: redraw only when the page actually scrolls.
        // NextFrame / MouseMove here scheduled endless frames and froze the UI.
        if matches!(event, Event::Scroll(_)) {
            self.view.redraw(cx);
        }
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

/// Items taken off the menu. Same card as [`MenuList`], one action: Restore.
/// Remove archives the row (it is never deleted), so restoring brings the item
/// back exactly as it was — including dishes copied from the app's shelf.
#[derive(Script, ScriptHook, Widget)]
struct RemovedList {
    #[deref]
    view: View,
}

impl Widget for RemovedList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (products, currency, fiscal, lang) = {
            let st = app_state().lock().unwrap();
            (
                st.removed_products.clone(),
                st.locale.currency.clone(),
                st.fiscal.clone(),
                st.locale.language.clone(),
            )
        };
        let count = products.len();
        let width = cx.turtle().next_walk_width(walk.width, walk.margin);
        let cols = product_columns(if width.is_finite() && width > 0.0 {
            width
        } else {
            *content_width().lock().unwrap()
        });
        *removed_grid_cols().lock().unwrap() = cols;
        let grid_rows = count.div_ceil(cols.max(1));
        // Same pitch as MenuList (176 tile + 12 gap band).
        const ROW: f64 = 188.0;
        const GAP: f64 = 0.0;
        let walk = Walk {
            height: Size::Fixed(list_content_height(grid_rows, ROW, GAP)),
            ..walk
        };
        let restore_text = locale::t(&lang, "restore_item");
        let slots: [&[LiveId]; 6] = [ids!(c0), ids!(c1), ids!(c2), ids!(c3), ids!(c4), ids!(c5)];
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, grid_rows);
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
                        let Some(product) = products.get(item_id * cols + col) else {
                            tile.set_visible(cx, false);
                            continue;
                        };
                        tile.set_visible(cx, true);
                        tile.view(cx, ids!(dim)).set_visible(cx, false);
                        tile.widget(cx, ids!(name))
                            .set_text(cx, &plain_display_text(&product.name));
                        paint_first_alias(cx, &tile, product.first_alias().as_deref());
                        tile.label(cx, ids!(price))
                            .set_text(cx, &product.price.format_localized(&currency, &fiscal));
                        tile.widget(cx, ids!(stock))
                            .set_text(cx, &plain_display_text(&locale::t(&lang, "removed_items")));
                        load_product_card_photo(cx, &tile, product);
                        let initials = tile.label(cx, ids!(thumb_initials)).text();
                        tile.view(cx, ids!(initials_plate))
                            .set_visible(cx, !initials.is_empty());
                        tile.button(cx, ids!(sold_out)).set_visible(cx, false);
                        tile.button(cx, ids!(remove)).set_visible(cx, false);
                        tile.button(cx, ids!(restore)).set_visible(cx, true);
                        tile.button(cx, ids!(restore)).set_text(cx, &restore_text);
                    }
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

/// Floor: one card per dining table. Cream face, dark ink (contrast law);
/// occupied tables say so in deep-red text and the button opens their bill.
#[derive(Script, ScriptHook, Widget)]
struct FloorList {
    #[deref]
    view: View,
}

/// FA solid icons on the tile action button (no long labels).
fn floor_act_icon(state: domain::FloorState, total_paise: i64) -> Option<&'static str> {
    use domain::FloorState as F;
    match state {
        // user-plus — seat guests
        F::Free => Some("\u{f234}"),
        // check — free table
        F::Seated | F::Paid => Some("\u{f00c}"),
        F::BillPrinted if total_paise <= 0 => Some("\u{f00c}"),
        // undo — undo bill
        F::BillPrinted => Some("\u{f0e2}"),
        // file — request bill / payment pending
        F::InKitchen | F::FoodReady | F::Eating => Some("\u{f15b}"),
    }
}

/// What one Floor tile says, worked out once per table.
struct FloorTileText {
    name: String,
    /// The visit's state and how long it has run ("Eating · 12 min").
    words: String,
    /// The open bill's amount (empty when nothing is billed yet).
    meta: String,
    action: Option<&'static str>,
    state: domain::FloorState,
    bill_tools: bool,
    /// "Waiter called · 3 min" — empty when nobody is waiting.
    call: String,
}

fn floor_tile_labels(st: &AppState, t: &DiningTable) -> FloorTileText {
    use domain::FloorState as F;
    let now = chrono::Local::now();
    let minutes_since = |at: &str| {
        chrono::DateTime::parse_from_rfc3339(at)
            .map(|at| {
                now.signed_duration_since(at.with_timezone(&chrono::Local))
                    .num_minutes()
                    .max(0)
            })
            .unwrap_or(0)
    };
    let minutes = |at: &str| st.t("minutes_short").replace("{n}", &minutes_since(at).to_string());
    let state = t.floor_state;
    let words = match state {
        F::Free => st.t(state.tile_key()),
        F::Paid => format!("{} · {}", st.t(state.tile_key()), minutes(&t.paid_at)),
        _ => format!("{} · {}", st.t(state.tile_key()), minutes(&t.occupied_at)),
    };
    let call = if t.waiter_called_at.is_empty() {
        String::new()
    } else {
        // Bell, then the words in the person's language.
        format!(
            "\u{f0f3} {}",
            st.t("tile_waiter_called")
                .replace("{n}", &minutes_since(&t.waiter_called_at).to_string())
        )
    };
    let meta = if t.running_total_paise > 0 {
        st.money(Money(t.running_total_paise))
    } else {
        String::new()
    };
    let action = floor_act_icon(state, t.running_total_paise);
    // Print / view when the table has a running order to bill.
    let bill_tools = t.running_total_paise > 0
        && matches!(
            state,
            F::InKitchen | F::FoodReady | F::Eating | F::BillPrinted | F::Seated
        );
    FloorTileText {
        name: t.name.clone(),
        words,
        meta,
        action,
        state,
        bill_tools,
        call,
    }
}

fn floor_filtered_tables(st: &AppState) -> Vec<DiningTable> {
    let filter = st.floor_waiter_filter.trim().to_lowercase();
    if filter.is_empty() {
        return st.tables.clone();
    }
    // Runs from the Floor's draw: the waiter is already on each loaded
    // table and the team is in memory — no SQL per table per frame (two
    // queries × every table, every frame, while a filter was typed).
    let matching: Vec<&str> = st
        .staff
        .iter()
        .filter(|s| s.name.to_lowercase().contains(&filter))
        .map(|s| s.id.as_str())
        .collect();
    st.tables
        .iter()
        .filter(|t| !t.waiter_staff_id.is_empty() && matching.contains(&t.waiter_staff_id.as_str()))
        .cloned()
        .collect()
}

struct FloorTileFace<'a> {
    name: &'a str,
    words: &'a str,
    meta: &'a str,
    action: Option<&'a str>,
    state: domain::FloorState,
    bill_tools: bool,
    focused: bool,
    /// The open waiter call, with its ✓ to clear it ("" hides the row).
    call: &'a str,
}

fn paint_floor_tile(cx: &mut Cx2d, tile: &WidgetRef, face: FloorTileFace<'_>) {
    use domain::FloorState as F;
    let backgrounds = [
        (F::Free, ids!(bg_free)),
        (F::Seated, ids!(bg_seated)),
        (F::InKitchen, ids!(bg_kitchen)),
        (F::FoodReady, ids!(bg_ready)),
        (F::Eating, ids!(bg_eating)),
        (F::BillPrinted, ids!(bg_bill)),
        (F::Paid, ids!(bg_paid)),
    ];
    for (s, bg) in &backgrounds {
        tile.view(cx, *bg).set_visible(cx, face.state == *s);
    }
    tile.view(cx, ids!(bg_focus)).set_visible(cx, face.focused);
    tile.label(cx, ids!(name)).set_text(cx, face.name);
    tile.label(cx, ids!(state)).set_text(cx, face.words);
    let meta_label = tile.label(cx, ids!(meta));
    meta_label.set_text(cx, face.meta);
    meta_label.set_visible(cx, !face.meta.is_empty());
    let act = tile.button(cx, ids!(act));
    act.set_visible(cx, face.action.is_some());
    if let Some(icon) = face.action {
        act.set_text(cx, icon);
    }
    tile.button(cx, ids!(print_ico)).set_visible(cx, face.bill_tools);
    tile.button(cx, ids!(view_ico)).set_visible(cx, face.bill_tools);
    tile.view(cx, ids!(call_row)).set_visible(cx, !face.call.is_empty());
    tile.label(cx, ids!(call)).set_text(cx, face.call);
}

/// Tables grouped by area (name, indices into the filtered tables list).
fn floor_area_groups(tables: &[DiningTable]) -> Vec<(String, Vec<usize>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tables.len() {
        let area = tables[i].area.clone();
        let group: Vec<usize> = (i..tables.len())
            .take_while(|&j| tables[j].area == area)
            .collect();
        i += group.len();
        out.push((area, group));
    }
    out
}

fn floor_area_block_height(n_tables: usize, cols: usize, scale: f64) -> f64 {
    let cols = cols.max(1);
    let n_rows = n_tables.div_ceil(cols).max(1);
    let (_, th) = floor_tile_wh(scale);
    // area_scroll pad (28+22 = Columns↔tables gap 10 + lane 18 + bottom 22)
    // + body pad (10+14) + tile rows + row gaps.
    // (Area name lives on the tab strip — no label height.)
    const SCROLL_PAD_Y: f64 = 28.0 + 22.0;
    const BODY_PAD_Y: f64 = 10.0 + 14.0;
    SCROLL_PAD_Y
        + BODY_PAD_Y
        + n_rows as f64 * (th + FLOOR_TILE_GAP)
        + 10.0 * n_rows.saturating_sub(1) as f64
}

impl Widget for FloorList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        // One selected area tab at a time — that tab's Columns + tables.
        let (tables, tiles, focused, chosen, area_tab, zoom, zoom_auto): (
            Vec<DiningTable>,
            Vec<FloorTileText>,
            Vec<bool>,
            usize,
            String,
            f64,
            bool,
        ) = {
            let st = app_state().lock().unwrap();
            let tables = floor_filtered_tables(&st);
            let focus = st.floor_focus_table_id.clone();
            let focused = tables
                .iter()
                .map(|t| focus.as_ref() == Some(&t.id))
                .collect();
            let tiles = tables
                .iter()
                .map(|t| floor_tile_labels(&st, t))
                .collect();
            (
                tables,
                tiles,
                focused,
                st.floor_columns,
                st.floor_area_tab.clone(),
                st.floor_zoom,
                st.floor_zoom_auto,
            )
        };
        let (_vp_left, vp_w) = *floor_hviewport().lock().unwrap();
        let cols = if chosen >= 1 {
            chosen
        } else if vp_w > 1.0 {
            floor_columns_for(vp_w)
        } else {
            floor_columns_for(cx.turtle().next_walk_width(walk.width, walk.margin))
        };
        *floor_grid_cols().lock().unwrap() = cols;
        let all_areas = floor_area_groups(&tables);
        // Indices into `tables` / `tiles` for the selected area only.
        let idxs: Vec<usize> = all_areas
            .iter()
            .find(|(a, _)| *a == area_tab)
            .map(|(_, idxs)| idxs.clone())
            .or_else(|| all_areas.first().map(|(_, idxs)| idxs.clone()))
            .unwrap_or_default();
        // Single area body (tab already names it) — no stacked area headings.
        let n = if idxs.is_empty() { 0 } else { 1 };
        // Viewport for Auto: prefer live ScrollX width once known.
        let scale_vp = if vp_w > 1.0 {
            vp_w
        } else {
            cx.turtle()
                .next_walk_width(walk.width, walk.margin)
                .max(1.0)
        };
        let scale = floor_effective_scale(zoom_auto, zoom, cols, scale_vp);
        let height = if n == 0 {
            0.0
        } else {
            floor_area_block_height(idxs.len(), cols, scale)
        };
        let walk = Walk {
            width: Size::fill(),
            height: Size::Fixed(height.max(0.0)),
            ..walk
        };
        if let Some(mut gap) = self.view.view(cx, ids!(top_gap)).borrow_mut() {
            gap.walk.height = Size::Fixed(0.0);
        }
        if let Some(mut boxv) = self.view.view(cx, ids!(list_box)).borrow_mut() {
            boxv.walk.height = Size::Fixed(height.max(0.0));
        }
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                list.set_first_id_and_scroll(0, 0.0);
                while let Some(item_id) = list.next_visible_item(cx) {
                    if item_id >= n {
                        continue;
                    }
                    let item = list.item(cx, item_id, id!(Item));
                    // Area name lives on the tab strip, not above the tiles.
                    item.label(cx, ids!(area_label)).set_visible(cx, false);

                    let scroll = item.view(cx, ids!(area_scroll));
                    let body = item.view(cx, ids!(area_body));
                    // Body width = the Columns choice (or fewer if this area
                    // has fewer tables). Never the ScrollX viewport — Fill
                    // rows used to collapse to ~2 tiles on a phone so
                    // Columns=3 looked like 2 with the third clipped.
                    let cols_in_row = idxs.len().min(cols).max(1);
                    // Prefer the live ScrollX width for Auto so whitespace
                    // on wide boards grows tiles (same aspect).
                    let area_vp_w = {
                        let r = scroll.area().rect(cx);
                        if r.size.x > 1.0 {
                            r.size.x
                        } else {
                            scale_vp.max(1.0)
                        }
                    };
                    let scale = floor_effective_scale(zoom_auto, zoom, cols, area_vp_w);
                    let (tile_w, tile_h) = floor_tile_wh(scale);
                    let grid_w = floor_grid_width(cols_in_row, scale);
                    let n_rows = idxs.chunks(cols.max(1)).count().max(1);
                    // Body pad (top 10 + bottom 14) matches DSL — scroll lanes
                    // above/below the tiles inside the sideways strip.
                    const BODY_PAD_Y: f64 = 10.0 + 14.0;
                    // Must match area_scroll padding in ui_script (Columns gap
                    // + bottom bar lane). Without a Fixed scroll height the X
                    // bar sat in the Columns↔tables gap.
                    const SCROLL_PAD_Y: f64 = 28.0 + 22.0;
                    let body_h = n_rows as f64 * (tile_h + FLOOR_TILE_GAP)
                        + 10.0 * n_rows.saturating_sub(1) as f64
                        + BODY_PAD_Y;
                    let body_h = body_h.max(tile_h + BODY_PAD_Y);
                    if let Some(mut b) = body.borrow_mut() {
                        b.walk.width = Size::Fixed(grid_w);
                        b.walk.height = Size::Fixed(body_h);
                    }
                    if let Some(mut s) = scroll.borrow_mut() {
                        s.walk.height = Size::Fixed(body_h + SCROLL_PAD_Y);
                    }
                    let scroll_x = scroll.get_scroll_pos().x;
                    // When Columns fits in one slot row, paint every column so
                    // the Fit/Fixed row is truly N tiles wide (ScrollX pans).
                    // Only window when N exceeds FLOOR_ROW_SLOTS.
                    let (first_col, last_col) = if cols_in_row <= FLOOR_ROW_SLOTS {
                        (0, cols_in_row)
                    } else {
                        floor_col_window(0.0, scroll_x, area_vp_w, cols_in_row, scale)
                    };
                    *floor_first_col().lock().unwrap() = first_col;
                    let skipped = first_col as f64 * (tile_w + FLOOR_TILE_GAP);
                    while let Some(step) = item.draw_walk(cx, scope, Walk::default()).step() {
                        if let Some(mut rows_list) = step.as_portal_list().borrow_mut() {
                            rows_list.set_item_range(cx, 0, n_rows);
                            rows_list.set_first_id_and_scroll(0, 0.0);
                            while let Some(row_id) = rows_list.next_visible_item(cx) {
                                if row_id >= n_rows {
                                    continue;
                                }
                                let row_item = rows_list.item(cx, row_id, id!(Item));
                                // Pin the row to the Columns grid width so
                                // ScrollX can pan across all N tiles.
                                if let Some(mut row) = row_item.borrow_mut::<View>() {
                                    row.walk.width = Size::Fixed(grid_w);
                                }
                                let left_gap = row_item.view(cx, ids!(left_gap));
                                left_gap.set_visible(cx, first_col > 0);
                                if let Some(mut v) = left_gap.borrow_mut() {
                                    v.walk.width =
                                        Size::Fixed((skipped - FLOOR_TILE_GAP).max(0.0));
                                }
                                let chunk_start = row_id * cols.max(1);
                                for (slot, path) in FLOOR_SLOT_IDS.iter().enumerate() {
                                    let tile = row_item.view(cx, path);
                                    let col = first_col + slot;
                                    let shown = (col < last_col)
                                        .then(|| idxs.get(chunk_start + col))
                                        .flatten()
                                        .and_then(|i| tiles.get(*i).map(|t| (*i, t)));
                                    match shown {
                                        Some((ti, t)) => {
                                            tile.set_visible(cx, true);
                                            if let Some(mut v) = tile.borrow_mut() {
                                                v.walk.width = Size::Fixed(tile_w);
                                                v.walk.height = Size::Fixed(tile_h);
                                            }
                                            paint_floor_tile(
                                                cx,
                                                &tile,
                                                FloorTileFace {
                                                    name: t.name.as_str(),
                                                    words: t.words.as_str(),
                                                    meta: t.meta.as_str(),
                                                    action: t.action,
                                                    state: t.state,
                                                    bill_tools: t.bill_tools,
                                                    focused: focused
                                                        .get(ti)
                                                        .copied()
                                                        .unwrap_or(false),
                                                    call: t.call.as_str(),
                                                },
                                            );
                                        }
                                        None => tile.set_visible(cx, false),
                                    }
                                }
                                row_item.draw_all_unscoped(cx);
                            }
                        }
                    }
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if matches!(event, Event::Scroll(_)) {
            // Expand-to-content PortalList must not eat the wheel (page owns
            // Y). Apply X ourselves onto the area strip — claim alone left
            // the strip stuck while the page thought X was handled.
            let list = self.view.portal_list(cx, ids!(list));
            let item = list.item(cx, 0, id!(Item));
            let strip = item.view(cx, ids!(area_scroll));
            apply_hstrip_wheel(cx, &strip, event);
            self.view.redraw(cx);
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

/// Drawn floor: tables at persisted (layout_x, layout_y, layout_w, layout_h).
#[derive(Script, ScriptHook, Widget)]
struct FloorLayoutList {
    #[deref]
    view: View,
}

impl Widget for FloorLayoutList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let slots = [
            ids!(t0), ids!(t1), ids!(t2), ids!(t3), ids!(t4), ids!(t5),
            ids!(t6), ids!(t7), ids!(t8), ids!(t9), ids!(t10), ids!(t11),
            ids!(t12), ids!(t13), ids!(t14), ids!(t15), ids!(t16), ids!(t17),
            ids!(t18), ids!(t19), ids!(t20), ids!(t21), ids!(t22), ids!(t23),
        ];
        let (tiles, canvas_h, selected): (Vec<_>, f64, Option<String>) = {
            let st = app_state().lock().unwrap();
            let tables = floor_filtered_tables(&st);
            let mut max_b = FLOOR_LAYOUT_PACK_H;
            let tiles: Vec<_> = tables
                .into_iter()
                .take(FLOOR_LAYOUT_SLOTS)
                .map(|t| {
                    let w = if t.layout_w > 0.0 {
                        t.layout_w
                    } else {
                        FLOOR_LAYOUT_PACK_W
                    };
                    let h = if t.layout_h > 0.0 {
                        t.layout_h
                    } else {
                        FLOOR_LAYOUT_PACK_H
                    };
                    max_b = max_b.max(t.layout_y + h);
                    let labels = floor_tile_labels(&st, &t);
                    (t.id, t.layout_x, t.layout_y, w, h, labels)
                })
                .collect();
            (tiles, max_b + 16.0, st.floor_layout_sel.clone())
        };
        let canvas = self.view.view(cx, ids!(canvas));
        if let Some(mut c) = canvas.borrow_mut() {
            c.walk.height = Size::Fixed(canvas_h.max(120.0));
        }
        for (slot, path) in slots.iter().enumerate() {
            let tile = canvas.view(cx, *path);
            let Some((id, x, y, w, h, text)) = tiles.get(slot) else {
                tile.set_visible(cx, false);
                continue;
            };
            tile.set_visible(cx, true);
            if let Some(mut v) = tile.borrow_mut() {
                v.walk.width = Size::Fixed(*w);
                v.walk.height = Size::Fixed(*h);
                v.walk.margin = Inset {
                    left: *x,
                    top: *y,
                    right: 0.0,
                    bottom: 0.0,
                };
                v.walk.abs_pos = None;
            }
            let mark = if selected.as_deref() == Some(id.as_str()) {
                format!("● {}", text.name)
            } else {
                text.name.clone()
            };
            paint_floor_tile(
                cx,
                &tile,
                FloorTileFace {
                    name: &mark,
                    words: &text.words,
                    meta: &text.meta,
                    action: text.action,
                    state: text.state,
                    bill_tools: text.bill_tools,
                    focused: selected.as_deref() == Some(id.as_str()),
                    // A drawn tile (120×90) has no room for the call row.
                    call: "",
                },
            );
        }
        let walk = Walk {
            height: Size::Fixed(canvas_h.max(120.0)),
            ..walk
        };
        self.view.draw_walk(cx, scope, walk)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

#[cfg(test)]
mod menu_pick_pager_tests {
    use super::*;

    /// Owner, 2026-11-15: a sideways swipe on the dishes turns the category
    /// page (and its tab) like the tabs do; a short one springs back.
    #[test]
    fn a_swipe_turns_one_page_or_springs_back() {
        let w = 700.0;
        // Far enough left → next page; right → previous page.
        assert_eq!(pager_swipe_target(3, -200.0, 0.5, w, 10), 4);
        assert_eq!(pager_swipe_target(3, 200.0, 0.5, w, 10), 2);
        // A short slow drag springs back; a short quick flick turns.
        assert_eq!(pager_swipe_target(3, -60.0, 0.6, w, 10), 3);
        assert_eq!(pager_swipe_target(3, -60.0, 0.1, w, 10), 4);
        // Never past the first or the last page.
        assert_eq!(pager_swipe_target(0, 300.0, 0.2, w, 10), 0);
        assert_eq!(pager_swipe_target(9, -300.0, 0.2, w, 10), 9);
    }

    /// Only the page in the window and its neighbours draw — drawing every
    /// category page made each dish tap redraw ~200 tiles.
    #[test]
    fn only_pages_near_the_window_draw() {
        let w = 700.0;
        let near = |x: f64| (0..27).filter(|&p| menu_pick_page_near(p, x, w)).collect::<Vec<_>>();
        assert_eq!(near(0.0), vec![0, 1]);
        assert_eq!(near(5.0 * w), vec![4, 5, 6]);
        // Mid-swipe between 5 and 6: both, plus one each side.
        assert_eq!(near(5.5 * w), vec![4, 5, 6, 7]);
        // No width yet (first frame): draw everything rather than nothing.
        assert!(menu_pick_page_near(20, 0.0, 0.0));
    }
}
