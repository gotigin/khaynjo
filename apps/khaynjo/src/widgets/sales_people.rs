#[derive(Script, ScriptHook, Widget)]
struct SaleList {
    #[deref]
    view: View,
}

impl Widget for SaleList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (sales, currency, fiscal, lang) = {
            let st = app_state().lock().unwrap();
            (
                st.recent_sales.clone(),
                st.locale.currency.clone(),
                st.fiscal.clone(),
                st.locale.language.clone(),
            )
        };
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let row = *sale_row_height().lock().unwrap();
        let n = sales.len();
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 0.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(sale) = sales.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    // "11:57" today, "2026-10-21 19:05" before; by whom; and
                    // the status only when it is not an ordinary paid bill.
                    let at = sale.created_at.replace('T', " ");
                    let when = if at.get(..10) == Some(today.as_str()) {
                        at.get(11..16).unwrap_or("").to_string()
                    } else {
                        at.get(..16).unwrap_or(&at).to_string()
                    };
                    let mut sub = when;
                    if !sale.created_by_name.is_empty() {
                        sub.push_str(&format!(" · {}", sale.created_by_name));
                    }
                    if sale.status != "completed" {
                        sub.push_str(&format!(" · {}", sale.status));
                    }
                    let method = match sale.pay_method.as_str() {
                        "cash" => locale::t(&lang, "cash"),
                        "upi" => fiscal.digital_pay_label().to_string(),
                        "card" => locale::t(&lang, "card"),
                        "credit" => locale::t(&lang, "pay_credit"),
                        "split" => locale::t(&lang, "split"),
                        other => other.to_string(),
                    };
                    item.label(cx, ids!(sale_main)).set_text(cx, &method);
                    item.label(cx, ids!(label)).set_text(cx, &sub);
                    item.label(cx, ids!(sale_amount))
                        .set_text(cx, &Money(sale.total_paise).format_localized(&currency, &fiscal));
                    item.draw_all_unscoped(cx);
                }
                if n > 0 {
                    let extent = list.drawn_range_extent();
                    if extent > 1.0 {
                        measured_row = extent / n as f64;
                    }
                }
            }
        }
        remember_content_row(cx, &mut self.view, sale_row_height(), row, measured_row);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

#[derive(Script, ScriptHook, Widget)]
struct CustomerList {
    #[deref]
    view: View,
    /// Order's list (the bill's customer; suppliers left out) rather than
    /// Parties' (everyone, the one being edited ticked).
    #[live]
    till: bool,
}

impl Widget for CustomerList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let till = self.till;
        let (customers, currency, fiscal, selected_id, lang) = {
            let st = app_state().lock().unwrap();
            let customers: Vec<_> = if till {
                st.till_customer_rows().into_iter().filter_map(|i| st.customers.get(i).cloned()).collect()
            } else {
                st.customers.clone()
            };
            (
                customers,
                st.locale.currency.clone(),
                st.fiscal.clone(),
                if till { st.selected_customer_id.clone() } else { st.party_edit_id.clone() },
                st.locale.language.clone(),
            )
        };
        // Full content height + page scroll (SaleList rule). A 3-row capped
        // nested PortalList kept an inner scroll offset → blank gap under
        // "Saved parties" with rows stuck at the bottom of the viewport.
        let row = *customer_row_height().lock().unwrap();
        let n = customers.len();
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 0.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(c) = customers.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    let is_selected = selected_id.as_deref() == Some(c.id.as_str());
                    let mark = if is_selected { "✓ " } else { "" };
                    let text = if c.balance_paise > 0 {
                        format!(
                            "{}{} · {} {}",
                            mark,
                            c.name,
                            locale::t(&lang, "owes_word"),
                            Money(c.balance_paise).format_localized(&currency, &fiscal)
                        )
                    } else if c.balance_paise < 0 {
                        format!(
                            "{}{} · {} {}",
                            mark,
                            c.name,
                            locale::t(&lang, "advance"),
                            Money(-c.balance_paise).format_localized(&currency, &fiscal)
                        )
                    } else {
                        format!("{}{}", mark, c.name)
                    };
                    item.widget(cx, ids!(label)).set_text(cx, &plain_display_text(&text));
                    let sub = if c.kind_label.trim().is_empty() {
                        format!("ID: {}", c.id)
                    } else {
                        format!("ID: {} · {}", c.id, c.kind_label.trim())
                    };
                    item.widget(cx, ids!(sublabel))
                        .set_text(cx, &plain_display_text(&sub));
                    let pick_text = if is_selected {
                        locale::t(&lang, "selected_word")
                    } else {
                        locale::t(&lang, "pick")
                    };
                    item.button(cx, ids!(pick)).set_text(cx, &pick_text);
                    item.draw_all_unscoped(cx);
                }
                if n > 0 {
                    let extent = list.drawn_range_extent();
                    if extent > 1.0 {
                        measured_row = extent / n as f64;
                    }
                }
            }
        }
        remember_content_row(cx, &mut self.view, customer_row_height(), row, measured_row);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

#[derive(Script, ScriptHook, Widget)]
struct LanguageList {
    #[deref]
    view: View,
}

impl Widget for LanguageList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let selected = app_state().lock().unwrap().locale.language.clone();
        // Cap so the page can still scroll past the list; keep short on
        // tablets so nested drag does not eat the whole viewport.
        let walk = Walk {
            height: Size::Fixed(220.0),
            ..walk
        };
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, LANGUAGES.len());
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(lang) = LANGUAGES.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    let mark = if lang.code == selected { "✓ " } else { "" };
                    item.button(cx, ids!(pick)).set_text(
                        cx,
                        &format!(
                            "{mark}{} · {} · {}",
                            lang.native_name, lang.name_en, lang.region
                        ),
                    );
                    item.draw_all_unscoped(cx);
                }
            }
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // Pointer over this capped list = inner owns the wheel; page must not move.
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// LAN discover results on ClientPair — tap Use to fill the host field.
/// Full content height so the page `ScrollYView` owns the wheel (SaleList rule).
#[derive(Script, ScriptHook, Widget)]
struct FoundServerList {
    #[deref]
    view: View,
}

impl Widget for FoundServerList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (found, use_label) = {
            let st = app_state().lock().unwrap();
            (st.found_servers.clone(), st.t("use"))
        };
        let row = *locale_row_height().lock().unwrap();
        let n = found.len();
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
                    let Some(server) = found.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    // Discovery already sent listing_name (venue, else org). Empty
                    // → address only — never invent the product name.
                    let line = if server.venue.trim().is_empty() {
                        format!("{} · {}", use_label, server.host)
                    } else {
                        format!("{} · {} · {}", server.venue.trim(), server.host, use_label)
                    };
                    item.button(cx, ids!(pick))
                        .set_text(cx, &plain_display_text(&line));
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

#[derive(Script, ScriptHook, Widget)]
struct ServerList {
    #[deref]
    view: View,
}

impl Widget for ServerList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (servers, open_label, remove_label) = {
            let st = app_state().lock().unwrap();
            (
                st.local_servers.clone(),
                st.t("open_server"),
                st.t("remove"),
            )
        };
        // Viewport shows up to 3 ServerRows; the pitch is this list's own
        // measure (`server_row_height`), never another list's shorter rows.
        let row = *server_row_height().lock().unwrap();
        let n = servers.len().max(1);
        let want = list_content_height(n.clamp(1, 3), row, 0.0).max(row + 16.0);
        let walk = Walk {
            height: Size::Fixed(want.min(360.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, servers.len());
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(server) = servers.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    // The id the shop's own header shows (its LAN id); the
                    // books folder id only for a row never opened since.
                    let tag = if server.shop_id.trim().is_empty() {
                        server.id.as_str()
                    } else {
                        server.shop_id.as_str()
                    };
                    let short = tag.chars().take(8).collect::<String>();
                    item.widget(cx, ids!(label)).set_text(
                        cx,
                        &plain_display_text(&format!("{} · {short}", server.name)),
                    );
                    item.button(cx, ids!(pick)).set_text(cx, &open_label);
                    item.button(cx, ids!(remove)).set_text(cx, &remove_label);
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
        remember_content_row(cx, &mut self.view, server_row_height(), row, measured_row);
        // A name that wraps (phone width) makes the row taller than the pitch
        // this pass used: paint once more at the measured pitch, or the row's
        // lower edge stays cut until the next event. Grow only — a shorter
        // measure waits for the next paint, so this cannot ping-pong. (A plain
        // `redraw` is dropped while a draw is running.)
        if measured_row > row + 1.0 {
            let area = self.view.area();
            cx.redraw_area_in_draw(area);
        }
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// Devices paired to this Server. Forget = that device must pair again
/// (lost phone, staff left); its sign-ins stop at once.
#[derive(Script, ScriptHook, Widget)]
struct PairedList {
    #[deref]
    view: View,
}

impl Widget for PairedList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (devices, forget, seen, now_on, fiscal) = {
            let st = app_state().lock().unwrap();
            (
                st.lan_devices.clone(),
                st.t("forget_device"),
                st.t("last_seen"),
                st.t("connected_now"),
                st.fiscal.clone(),
            )
        };
        let row = *locale_row_height().lock().unwrap();
        let n = devices.len();
        // Full list. The settings page scrolls. A 300px cap clipped the last
        // till while the page under the list was empty.
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 10.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(device) = devices.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    // "2026-10-24T18:40:12+05:30" → "24 Oct 18:40"; a device
                    // holding a `/wait` open is seen every half minute.
                    let seen_at = chrono::DateTime::parse_from_rfc3339(&device.last_seen_at).ok();
                    let recent = seen_at.is_some_and(|t| {
                        chrono::Local::now().signed_duration_since(t)
                            < chrono::Duration::seconds(3 * store::LAN_SEEN_EVERY_SECS)
                    });
                    let when = if seen_at.is_some() {
                        fiscal.format_datetime(&device.last_seen_at)
                    } else {
                        String::new()
                    };
                    let line = if recent {
                        format!("{} · {now_on}", device.name)
                    } else {
                        format!("{} · {seen} {when}", device.name)
                    };
                    item.widget(cx, ids!(label)).set_text(cx, &plain_display_text(&line));
                    item.button(cx, ids!(pick)).set_text(cx, &forget);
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
        claim_list_nested_scroll(cx, &self.view, event);
        self.view.handle_event(cx, event, scope);
        claim_list_nested_scroll(cx, &self.view, event);
    }
}

/// Settings → Printers: the saved printers as `name · paper`, one list in two
/// parts around the open printer's Width / Length — `part: "before"` holds the
/// printers up to and including the open one (all of them while none is
/// open), `part: "after"` the rest. Any number of printers (owner,
/// 2026-11-16: "this shouldn't be restricted"); only the rows on screen draw.
#[derive(Script, ScriptHook, Widget)]
struct PrinterPaperRows {
    #[deref]
    view: View,
    #[live]
    part: String,
    /// Measured row pitch (a long name wraps at phone width).
    #[rust]
    row_px: f64,
}

/// The printers one part shows: its first printer's index, their lines and
/// which printer is open.
fn printer_paper_part(after: bool) -> (usize, Vec<String>, Option<usize>) {
    let st = app_state().lock().unwrap();
    let printers = &st.printer_draft.printers;
    let open = st
        .printer_paper_open
        .as_deref()
        .and_then(|id| printers.iter().position(|p| p.id == id));
    let range = match (after, open) {
        (false, Some(o)) => 0..o + 1,
        (false, None) => 0..printers.len(),
        (true, Some(o)) => o + 1..printers.len(),
        (true, None) => 0..0,
    };
    let start = range.start;
    let lines = printers[range]
        .iter()
        .map(|p| printer_paper_line(p, |k| st.t(k)))
        .collect();
    (start, lines, open)
}

impl PrinterPaperRows {
    /// The printer a row of this part stands for.
    fn printer_index(&self, item_id: usize) -> usize {
        printer_paper_part(self.part == "after").0 + item_id
    }
}

impl Widget for PrinterPaperRows {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (start, lines, open) = printer_paper_part(self.part == "after");
        if lines.is_empty() {
            return DrawStep::done();
        }
        let row = if self.row_px > 1.0 { self.row_px } else { 56.0 };
        let walk = Walk {
            height: Size::Fixed(list_content_height(lines.len(), row, 0.0)),
            ..walk
        };
        let mut measured = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, lines.len());
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(line) = lines.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    let is_open = open == Some(start + item_id);
                    item.button(cx, ids!(row)).set_text(cx, line);
                    item.button(cx, ids!(row_on)).set_text(cx, line);
                    item.button(cx, ids!(row)).set_visible(cx, !is_open);
                    item.button(cx, ids!(row_on)).set_visible(cx, is_open);
                    item.draw_all_unscoped(cx);
                    drew += 1;
                }
                if drew > 0 {
                    let extent = list.drawn_range_extent();
                    if extent > 1.0 {
                        measured = extent / drew as f64;
                    }
                }
            }
        }
        // Settles on the rows' own pitch (once; equal pitch draws no more).
        if measured > 1.0 && (measured - row).abs() > 1.0 {
            self.row_px = measured;
            self.view.redraw(cx);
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

/// Settings → Printers: each saved device with its own how-the-job-is-sent
/// choice (OS document / raw / ESC/POS). Format owns look; this owns send.
#[derive(Script, ScriptHook, Widget)]
struct PrinterDeliveryList {
    #[deref]
    view: View,
}

impl Widget for PrinterDeliveryList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let (printers, os_l, esc_l, empty) = {
            let st = app_state().lock().unwrap();
            (
                st.printer_draft.printers.clone(),
                st.t("vp_delivery_spooler"),
                st.t("vp_delivery_escpos"),
                st.t("printers_pool_empty"),
            )
        };
        let row = (*locale_row_height().lock().unwrap()).max(120.0);
        let n = printers.len().max(1);
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 0.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                if printers.is_empty() {
                    list.set_item_range(cx, 0, 1);
                    if let Some(item_id) = list.next_visible_item(cx) {
                        let item = list.item(cx, item_id, id!(Item));
                        item.widget(cx, ids!(name))
                            .set_text(cx, &plain_display_text(&empty));
                        for (idle, on) in [
                            (ids!(deliv_os), ids!(deliv_os_on)),
                            (ids!(deliv_escpos), ids!(deliv_escpos_on)),
                        ] {
                            item.button(cx, idle).set_visible(cx, false);
                            item.button(cx, on).set_visible(cx, false);
                        }
                        item.draw_all_unscoped(cx);
                    }
                } else {
                    list.set_item_range(cx, 0, printers.len());
                    let mut drew = 0usize;
                    while let Some(item_id) = list.next_visible_item(cx) {
                        let Some(p) = printers.get(item_id) else {
                            continue;
                        };
                        let item = list.item(cx, item_id, id!(Item));
                        // Empty → unset (follows place format). Never invent
                        // a send approach from the printer target.
                        let delivery = if p.delivery.trim().is_empty() {
                            None
                        } else {
                            Some(print_share::normalize_delivery(&p.delivery))
                        };
                        let line = if p.label.trim().is_empty() {
                            p.target.trim().to_string()
                        } else if p.target.trim().is_empty() || p.target.trim() == p.label.trim() {
                            p.label.trim().to_string()
                        } else {
                            format!("{} · {}", p.label.trim(), p.target.trim())
                        };
                        item.widget(cx, ids!(name))
                            .set_text(cx, &plain_display_text(&line));
                        item.button(cx, ids!(deliv_os)).set_text(cx, &os_l);
                        item.button(cx, ids!(deliv_os_on)).set_text(cx, &os_l);
                        item.button(cx, ids!(deliv_escpos)).set_text(cx, &esc_l);
                        item.button(cx, ids!(deliv_escpos_on)).set_text(cx, &esc_l);
                        let pairs = [
                            (
                                ids!(deliv_os),
                                ids!(deliv_os_on),
                                delivery.as_deref() == Some(print_share::DELIVERY_SYSTEM_SPOOLER),
                            ),
                            (
                                ids!(deliv_escpos),
                                ids!(deliv_escpos_on),
                                delivery.as_deref() == Some(print_share::DELIVERY_ESCPOS),
                            ),
                        ];
                        for (idle, on, active) in pairs {
                            item.button(cx, idle).set_visible(cx, !active);
                            item.button(cx, on).set_visible(cx, active);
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
