impl App {
fn print_or_share_receipt(&mut self, cx: &mut Cx, text: &str) {
        // The printer gets each line's size, weight, and alignment marks.
        // A person (clipboard, share sheet, screen) gets the words only.
        let plain = print_share::strip_kot_style_marks(text);
        cx.copy_to_clipboard(&plain);
        let _ = print_share::copy_text(&plain);
        // Android: ACTION_SEND chooser, unless a network printer takes the
        // bill. Other platforms ignore this and open the file below.
        if !print_share::prints_here(print_share::PrintKind::Bill) {
            cx.share_text(&plain);
        }
        let app_files = cx.get_data_dir().map(PathBuf::from);
        let copies = app_state()
            .lock()
            .unwrap()
            .store
            .as_ref()
            .and_then(|s| s.bill_slip_format().ok())
            .map(|f| f.copies.clamp(1, 3))
            .unwrap_or(1);
        match print_share::print_route_copies(
            print_share::PrintKind::Bill,
            print_share::RouteKey::Bill,
            text,
            app_files.as_deref(),
            copies,
        ) {
            Ok(share) => {
                let mut st = app_state().lock().unwrap();
                st.last_receipt = plain;
                st.status = if share.opened {
                    format!("Receipt ready · {}", share.path.display())
                } else if cfg!(target_os = "android") {
                    format!("Share sheet opened · saved to {}", share.path.display())
                } else {
                    format!("Receipt copied · saved to {}", share.path.display())
                };
            }
            Err(e) => {
                let mut st = app_state().lock().unwrap();
                st.last_receipt = plain;
                st.status = format!("Receipt copied · file not saved ({e})");
            }
        }
        self.sync_chrome(cx);
    }

    /// Drop soft-keyboard + key focus (Android: tap dish/chip/outside, Back).
    fn dismiss_soft_keyboard(&mut self, cx: &mut Cx) {
        cx.set_key_focus(Area::Empty);
        // Latch dismissed — `hide_text_ime` clears that latch and let the next
        // focused draw re-open the IME without a tap (felt stuck / random).
        // The field lift itself is KeyboardView's alone: it drops to 0 on the
        // platform's DidHide. Never shift or estimate from here (DEV.md 6f).
        cx.text_ime_was_dismissed();
    }

    /// Scroll the active page so the focused field is inside the window again
    /// (scheduled when the window got shorter while a field had focus). Waits
    /// up to `left` more frames for the shorter layout to be drawn.
    fn reveal_focused_field(&mut self, cx: &mut Cx, left: u8) {
        *field_reveal_frame().lock().unwrap() = None;
        if !self.text_field_has_focus(cx) {
            return;
        }
        let field = cx.get_ime_area_rect();
        let screen = app_state().lock().unwrap().screen;
        let scroll = self.ui.view(cx, Self::screen_scroll_view(screen));
        let view = scroll.area().rect(cx);
        if view.size.y <= 1.0 || field.size.y <= 0.0 {
            if left > 0 {
                *field_reveal_frame().lock().unwrap() = Some((cx.new_next_frame(), left - 1));
            }
            return;
        }
        // Only a field that lives in this page's scroll view.
        if field.pos.x + field.size.x <= view.pos.x || field.pos.x >= view.pos.x + view.size.x {
            return;
        }
        const MARGIN: f64 = 16.0;
        let window_h = cx.windows[CxWindowPool::id_zero()].window_geom.inner_size.y;
        let view_bottom = view.pos.y + view.size.y;
        let visible_bottom = if window_h > 1.0 { view_bottom.min(window_h) } else { view_bottom };
        let bottom_limit = visible_bottom - MARGIN;
        let top_limit = view.pos.y + MARGIN;
        let field_bottom = field.pos.y + field.size.y;
        let delta = if field_bottom > bottom_limit {
            field_bottom - bottom_limit
        } else if field.pos.y < top_limit {
            field.pos.y - top_limit
        } else {
            0.0
        };
        let y = scroll.get_scroll_pos().y;
        let seen = scroll.get_scroll_view_visible().y.max(view.size.y);
        let max_y = (scroll.get_scroll_view_total().y - seen).max(0.0);
        let want = (y + delta).clamp(0.0, max_y);
        if (want - y).abs() > 0.5 {
            scroll.set_scroll_pos(cx, dvec2(scroll.get_scroll_pos().x, want));
            scroll.redraw(cx);
        }
        // The first pass can still see the taller layout: check again on the
        // next frames until it settles.
        if left > 0 {
            *field_reveal_frame().lock().unwrap() = Some((cx.new_next_frame(), left - 1));
        }
    }

    /// If any of these FieldInputs hold key focus, drop IME + focus so a
    /// soft-keyboard `sync_chrome` early-return cannot latch a closed panel.
    fn dismiss_if_fields_focused(&mut self, cx: &mut Cx, fields: &[&[LiveId]]) {
        for id in fields {
            let field = self.ui.text_input(cx, id);
            let area = field.area();
            if cx.field_has_focus(area) {
                self.dismiss_soft_keyboard(cx);
                return;
            }
        }
    }

    /// Bill discount expand/collapse. Must run on the soft-keyboard
    /// `sync_chrome` early-return too: that path skips the till body paint, so
    /// a focused amount/reason/PIN field left the panel stuck open forever.
    /// Closing also clears focus so the early-return cannot latch.
    fn paint_discount_panel(&mut self, cx: &mut Cx) {
        let open = app_state().lock().unwrap().discount_panel_open;
        self.ui.view(cx, ids!(discount_panel)).set_visible(cx, open);
        if !open {
            self.dismiss_if_fields_focused(
                cx,
                &[
                    ids!(discount_input),
                    ids!(discount_reason_input),
                    ids!(discount_pin_input),
                ],
            );
        }
    }

    /// Move / merge table panel (target + PIN fields).
    fn paint_move_panel(&mut self, cx: &mut Cx) {
        let (table_open, move_open) = {
            let st = app_state().lock().unwrap();
            let table_open = st.selected_table_id.is_some()
                && st.screen == Screen::Pos
                && st.cart.lines.iter().any(|l| l.is_sent());
            (table_open || st.counter_order_open(), st.move_panel_open)
        };
        let show = table_open && move_open;
        self.ui.view(cx, ids!(table_move_panel)).set_visible(cx, show);
        if !show {
            self.dismiss_if_fields_focused(
                cx,
                &[ids!(move_target_input), ids!(move_pin_input)],
            );
        }
    }

    /// Cancel / NC / move-line panel and its field wraps.
    fn paint_line_action_panel(&mut self, cx: &mut Cx) {
        let (action, cooked, line_nc) = {
            let st = app_state().lock().unwrap();
            let line_nc = st.line_action.as_ref().and_then(|(id, _)| {
                st.cart_line_index(id)
                    .and_then(|i| st.cart.lines.get(i))
                    .map(|l| l.complimentary)
            });
            (
                st.line_action.as_ref().map(|(_, a)| *a),
                st.line_cooked,
                line_nc.unwrap_or(false),
            )
        };
        self.ui
            .view(cx, ids!(line_action_panel))
            .set_visible(cx, action.is_some());
        if let Some(action) = action {
            let (reason, qty, cooked_btn, target) = match action {
                LineAction::Cancel => (true, true, true, false),
                LineAction::CancelBatch => (true, false, true, false),
                LineAction::Complimentary if line_nc => (false, false, false, false),
                LineAction::Complimentary => (true, false, false, false),
                LineAction::Move => (false, false, false, true),
            };
            self.ui.view(cx, ids!(line_reason_wrap)).set_visible(cx, reason);
            self.ui.view(cx, ids!(line_qty_wrap)).set_visible(cx, qty);
            self.ui.view(cx, ids!(line_cooked_wrap)).set_visible(cx, cooked_btn);
            self.ui.view(cx, ids!(line_target_wrap)).set_visible(cx, target);
            if cooked_btn {
                self.paint_choice_pair(
                    cx,
                    ids!(line_cooked_raw),
                    ids!(line_cooked_raw_on),
                    !cooked,
                );
                self.paint_choice_pair(
                    cx,
                    ids!(line_cooked_done),
                    ids!(line_cooked_done_on),
                    cooked,
                );
            }
            if !reason {
                self.dismiss_if_fields_focused(
                    cx,
                    &[ids!(line_reason_input), ids!(line_pin_input)],
                );
            }
            if !qty {
                self.dismiss_if_fields_focused(cx, &[ids!(line_qty_input)]);
            }
            if !target {
                self.dismiss_if_fields_focused(cx, &[ids!(line_target_input)]);
            }
        } else {
            self.dismiss_if_fields_focused(
                cx,
                &[
                    ids!(line_reason_input),
                    ids!(line_qty_input),
                    ids!(line_target_input),
                    ids!(line_pin_input),
                ],
            );
        }
    }

    /// Pay method wraps + Split/Cash amount panels + Tax invoice chip row.
    /// Coerces disabled methods / Cash-memo-only lane while IME is up so the
    /// early-return path cannot leave a closed panel on screen.
    fn paint_pay_panels(&mut self, cx: &mut Cx) {
        let (choice, show_tax_invoice, pay_cash, pay_upi, pay_card, pay_credit, pay_split) = {
            let mut st = app_state().lock().unwrap();
            let en = |key: &str| {
                st.store
                    .as_ref()
                    .and_then(|s| s.pay_method_enabled(key).ok())
                    .unwrap_or(true)
            };
            let pay_cash = en("cash");
            let pay_upi = en("upi");
            let pay_card = en("card");
            let pay_credit = en("credit");
            let pay_split = en("split");
            let show_tax_invoice = st
                .store
                .as_ref()
                .and_then(|s| s.show_tax_invoice().ok())
                .unwrap_or(true);
            let choice = match st.pay_choice {
                PayChoice::Upi if !pay_upi => PayChoice::Cash,
                PayChoice::Card if !pay_card => PayChoice::Cash,
                PayChoice::Credit if !pay_credit => PayChoice::Cash,
                PayChoice::Split if !pay_split => PayChoice::Cash,
                other => other,
            };
            st.pay_choice = choice;
            if !show_tax_invoice {
                st.money_lane = MoneyLane::Owner;
                st.cart.money_lane = MoneyLane::Owner;
            }
            (
                choice,
                show_tax_invoice,
                pay_cash,
                pay_upi,
                pay_card,
                pay_credit,
                pay_split,
            )
        };
        self.ui
            .view(cx, ids!(lane_declared_wrap))
            .set_visible(cx, show_tax_invoice);
        self.ui
            .view(cx, ids!(lane_owner_wrap))
            .set_visible(cx, show_tax_invoice);
        for (wrap, idle, on, c, on_row) in [
            (ids!(pm_cash_wrap), ids!(pm_cash), ids!(pm_cash_on), PayChoice::Cash, pay_cash),
            (ids!(pm_upi_wrap), ids!(pm_upi), ids!(pm_upi_on), PayChoice::Upi, pay_upi),
            (ids!(pm_card_wrap), ids!(pm_card), ids!(pm_card_on), PayChoice::Card, pay_card),
            (ids!(pm_credit_wrap), ids!(pm_credit), ids!(pm_credit_on), PayChoice::Credit, pay_credit),
            (ids!(pm_split_wrap), ids!(pm_split), ids!(pm_split_on), PayChoice::Split, pay_split),
        ] {
            self.ui.view(cx, wrap).set_visible(cx, on_row);
            if on_row {
                self.paint_choice_pair(cx, idle, on, choice == c);
            }
        }
        let split_on = choice == PayChoice::Split;
        let cash_on = matches!(choice, PayChoice::Cash | PayChoice::Split);
        self.ui.view(cx, ids!(split_panel)).set_visible(cx, split_on);
        self.ui.view(cx, ids!(cash_panel)).set_visible(cx, cash_on);
        if !split_on {
            self.dismiss_if_fields_focused(
                cx,
                &[
                    ids!(mix_cash_input),
                    ids!(mix_upi_input),
                    ids!(mix_card_input),
                    ids!(mix_credit_input),
                ],
            );
        }
        if !cash_on {
            self.dismiss_if_fields_focused(cx, &[ids!(tendered_input), ids!(tip_input)]);
        }
    }

    /// Customer / delivery extras under the ticket. The customer is
    /// optional on every bill (credit, delivery or not), so the box shows as
    /// soon as there is something on the ticket.
    fn paint_ticket_extras(&mut self, cx: &mut Cx) {
        let typed_phone = self
            .ui
            .text_input(cx, ids!(customer_phone_input))
            .text()
            .trim()
            .to_string();
        let (extras, delivery, wa_row, wa_on, sms_row, sms_on) = {
            let st = app_state().lock().unwrap();
            let extras = !st.cart.is_empty();
            let delivery = st.cart.order_type == OrderType::Delivery;
            // WhatsApp bills go once the shop's number is connected, to a
            // customer with a phone; a counter device's go through the shop
            // device.
            let wa_connected = st.store.as_ref().is_some_and(|s| s.whatsapp_bills_on());
            // A customer who once said no to WhatsApp bills keeps that
            // choice; the till offers no Yes/No for them.
            let said_no = |id: &str| {
                st.store
                    .as_ref()
                    .and_then(|s| s.party_whatsapp_choice(id).ok().flatten())
                    == Some(false)
            };
            // The tick shows once WhatsApp is connected, number or not (a
            // bill without a number is paid as usual and sends nothing),
            // except for a customer on record as saying no.
            let picked_no = st.selected_customer_id.as_deref().is_some_and(said_no);
            let typed_no = !typed_phone.is_empty()
                && st
                    .store
                    .as_ref()
                    .and_then(|s| s.find_customer_by_phone(&typed_phone).ok().flatten())
                    .is_some_and(|c| said_no(&c.id));
            let wa_row = extras && wa_connected && !picked_no && !typed_no;
            // SMS: once a gateway phone is paired with the shop device.
            let sms_row = extras && st.store.as_ref().is_some_and(|s| s.sms_bills_on());
            (extras, delivery, wa_row, st.till_wa_on(), sms_row, st.till_sms_on())
        };
        self.ui.view(cx, ids!(ticket_extras)).set_visible(cx, extras);
        self.ui.view(cx, ids!(till_customer_box)).set_visible(cx, extras);
        // The box, not only the field: the ComboField's frame stays otherwise.
        self.ui.view(cx, ids!(delivery_by_box)).set_visible(cx, delivery);
        self.ui.view(cx, ids!(till_send_row)).set_visible(cx, wa_row || sms_row);
        self.ui.view(cx, ids!(till_wa_box)).set_visible(cx, wa_row);
        self.ui.view(cx, ids!(till_sms_box)).set_visible(cx, sms_row);
        if wa_row {
            self.ui.view(cx, ids!(till_wa_check_on)).set_visible(cx, wa_on);
            self.ui.view(cx, ids!(till_wa_check_off)).set_visible(cx, !wa_on);
        }
        if sms_row {
            self.ui.view(cx, ids!(till_sms_check_on)).set_visible(cx, sms_on);
            self.ui.view(cx, ids!(till_sms_check_off)).set_visible(cx, !sms_on);
        }
        if !delivery {
            self.dismiss_if_fields_focused(cx, &[ids!(delivery_by_input)]);
        }
        if !extras {
            self.dismiss_if_fields_focused(
                cx,
                &[ids!(customer_name_input), ids!(customer_phone_input)],
            );
        }
    }

    /// Frequent-category days/limit strip in the dish picker.
    fn paint_frequent_config(&mut self, cx: &mut Cx) {
        let on = {
            let st = app_state().lock().unwrap();
            st.menu_category.as_deref() == Some(MENU_FREQUENT)
        };
        self.ui.view(cx, ids!(frequent_config)).set_visible(cx, on);
        if !on {
            self.dismiss_if_fields_focused(
                cx,
                &[ids!(frequent_days_input), ids!(frequent_limit_input)],
            );
        }
    }

    /// Split-bill pick bar (no fields — visibility only).
    fn paint_split_bar(&mut self, cx: &mut Cx) {
        let show = {
            let st = app_state().lock().unwrap();
            let table_open = st.selected_table_id.is_some()
                && st.screen == Screen::Pos
                && st.cart.lines.iter().any(|l| l.is_sent());
            let may_settle = session_may_settle(st.session.as_ref());
            (table_open || st.counter_order_open()) && st.split_mode && may_settle
        };
        self.ui.view(cx, ids!(split_bar)).set_visible(cx, show);
    }

    /// Every till expand/collapse that soft-keyboard early-return used to skip.
    fn paint_till_focus_chrome(&mut self, cx: &mut Cx) {
        self.paint_discount_panel(cx);
        self.paint_move_panel(cx);
        self.paint_line_action_panel(cx);
        self.paint_pay_panels(cx);
        self.paint_ticket_extras(cx);
        self.paint_frequent_config(cx);
        self.paint_split_bar(cx);
    }

    /// True when a text field holds key focus / soft keyboard (any screen).
    ///
    /// Prefer the live IME area TextInput registers while focused+drawn. Do
    /// **not** treat bare key_focus as a field — Buttons also call
    /// `set_key_focus`, which would stall `sync_chrome`.
    fn text_field_has_focus(&mut self, cx: &mut Cx) -> bool {
        // Makepad never clears its IME area: after a field loses focus (or its
        // screen is gone) `get_ime_area_rect` still returns that field's last
        // rect, and every sync_chrome took the typing early-return — the
        // header kept "Locked" after a PIN unlock, the Menu private-template
        // card never repainted. Count the IME only while the focused area is
        // the field that owns it (TextInput focuses and shows the IME with
        // the same draw_bg area).
        let ime = cx.get_ime_area_rect();
        let focus = cx.key_focus();
        if ime.size.y > 0.0 && !focus.is_empty() && focus.rect(cx) == ime {
            return true;
        }
        // Before the first IME rect / DidShow: known FieldInputs + cart lines.
        let top_level = [
            ids!(amend_total_input),
            ids!(approval_pin_input),
            ids!(area_new_input),
            ids!(bank_amount_input),
            ids!(bank_clear_input),
            ids!(bank_note_input),
            ids!(bill_field_size_input),
            ids!(bill_field_value),
            ids!(bill_logo_height_input),
            ids!(bill_logo_width_input),
            ids!(bill_preview_paper_input),
            ids!(bill_printers_input),
            ids!(bill_total_grand_label_input),
            ids!(bill_total_paid_label_input),
            ids!(bill_total_qty_label_input),
            ids!(bill_total_subtotal_label_input),
            ids!(branch_code_input),
            ids!(branch_name_input),
            ids!(branch_switch_input),
            ids!(bulk_cat_input),
            ids!(bulk_pct_input),
            ids!(bulk_set_input),
            ids!(business_tax_id_input),
            ids!(buy_cost_input),
            ids!(buy_expense_amount),
            ids!(buy_expense_note),
            ids!(buy_item_input),
            ids!(buy_note_input),
            ids!(buy_party_kind),
            ids!(buy_qty_input),
            ids!(buy_supplier_input),
            ids!(buy_unit_input),
            ids!(cart_total_input),
            ids!(client_code_input),
            ids!(client_host_input),
            ids!(client_name_input),
            ids!(content_width_input),
            ids!(conv_factor_input),
            ids!(conv_from_input),
            ids!(conv_to_input),
            ids!(country_code_input),
            ids!(credit_add_birthday),
            ids!(credit_add_kind),
            ids!(credit_add_name),
            ids!(credit_add_phone),
            ids!(credit_limit_input),
            ids!(credit_limit_party),
            ids!(crm_message_input),
            ids!(customer_name_input),
            ids!(customer_phone_input),
            ids!(day_close_counted_input),
            ids!(delivery_by_input),
            ids!(discount_input),
            ids!(discount_pin_input),
            ids!(discount_reason_input),
            ids!(duress_pin_confirm),
            ids!(duress_pin_input),
            ids!(floor_cols_input),
            ids!(floor_waiter_filter),
            ids!(frequent_days_input),
            ids!(frequent_limit_input),
            ids!(history_hours_input),
            ids!(inv_item_input),
            ids!(inv_note_input),
            ids!(inv_qty_input),
            ids!(inv_reorder_input),
            ids!(kot_banner_input),
            ids!(kot_field_size_input),
            ids!(kot_footer_input),
            ids!(kot_item_prefix_input),
            ids!(kot_preview_paper_input),
            ids!(kot_station_input),
            ids!(kot_test_printers_input),
            ids!(kot_title_input),
            ids!(line_pin_input),
            ids!(line_qty_input),
            ids!(line_reason_input),
            ids!(line_target_input),
            ids!(line_total),
            ids!(lock_login_id),
            ids!(lock_login_password),
            ids!(lock_pin_input),
            ids!(menu_aliases_input),
            ids!(menu_area_prices_input),
            ids!(menu_category_input),
            ids!(menu_group_input),
            ids!(menu_list_search),
            ids!(menu_modifiers_input),
            ids!(menu_name_input),
            ids!(menu_price_input),
            ids!(menu_recipe_input),
            ids!(menu_schedule_input),
            ids!(menu_search_input),
            ids!(menu_station_input),
            ids!(menu_tax_input),
            ids!(menu_unit_input),
            ids!(menu_variations_input),
            ids!(mix_card_input),
            ids!(mix_cash_input),
            ids!(mix_credit_input),
            ids!(mix_upi_input),
            ids!(move_pin_input),
            ids!(move_target_input),
            ids!(my_password_input),
            ids!(my_pin_input),
            ids!(note),
            ids!(onboard_cust_bal),
            ids!(onboard_cust_name),
            ids!(onboard_item_name),
            ids!(onboard_item_price),
            ids!(onboard_org_input),
            ids!(onboard_venue_input),
            ids!(opening_float_input),
            ids!(org_name_input),
            ids!(part_amount),
            ids!(party_attach_note),
            ids!(payable_amount_input),
            ids!(payable_bill_input),
            ids!(printer_assign_input),
            ids!(printer_head_input),
            ids!(printer_place_input),
            ids!(printer_paper_l_input),
            ids!(printer_paper_w_input),
            ids!(printer_target_input),
            ids!(printers_test_input),
            ids!(profile_name_input),
            ids!(reason_input),
            ids!(recall_kot_input),
            ids!(resv_guests_input),
            ids!(resv_name_input),
            ids!(resv_phone_input),
            ids!(resv_table_input),
            ids!(resv_when_input),
            ids!(sale_attach_note),
            ids!(scheme_bogo_input),
            ids!(server_name_input),
            ids!(server_remove_pin),
            ids!(service_bps_input),
            ids!(settings_station_name_input),
            ids!(settings_station_remove_input),
            ids!(settle_amount_input),
            ids!(settle_bill_input),
            ids!(shift_counted_input),
            ids!(snack_secs_input),
            ids!(staff_copy_edit_input),
            ids!(staff_copy_hire_input),
            ids!(staff_edit_login_input),
            ids!(staff_edit_name_input),
            ids!(staff_edit_password_input),
            ids!(staff_edit_pin_input),
            ids!(staff_login_input),
            ids!(staff_name_input),
            ids!(staff_password_input),
            ids!(staff_pin_input),
            ids!(staff_title_input),
            ids!(station_group_name_input),
            ids!(station_name_input),
            ids!(station_print_input),
            ids!(station_remove_input),
            ids!(station_vps_input),
            ids!(std_size_input),
            ids!(table_area_input),
            ids!(table_name_input),
            ids!(table_range_input),
            ids!(table_remove_input),
            ids!(team_pick_input),
            ids!(team_stations_anchor),
            ids!(tendered_input),
            ids!(till_loyalty_input),
            ids!(till_voucher_amt_input),
            ids!(till_voucher_input),
            ids!(till_voucher_issue_amt_input),
            ids!(till_voucher_issue_code),
            ids!(till_wallet_input),
            ids!(till_wallet_topup_input),
            ids!(tip_input),
            ids!(unit_code_input),
            ids!(unit_name_input),
            ids!(unit_price),
            ids!(venue_title_input),
            ids!(vp_paper_width_input),
            ids!(wait_mins_input),
            ids!(wait_name_input),
            ids!(wait_party_input),
            ids!(wipe_owner_pin),
            ids!(cloud_clear_date),
            ids!(cloud_ctl_pin),
            ids!(cloud_ctl_confirm),
            ids!(writeoff_amount_input),
            ids!(writeoff_reason_input),
        ];
        for path in top_level {
            let field = self.ui.text_input(cx, path);
            let area = field.area();
            if cx.field_has_focus(area) {
                return true;
            }
        }
        // Bill / KOT format item columns: four boxes per column row.
        for row in BILL_COL_ROWS.into_iter().chain(KOT_COL_ROWS) {
            for input in [id!(col_header), id!(col_width), id!(col_start), id!(col_end)] {
                let area = self.ui.text_input(cx, &[row, input]).area();
                if cx.field_has_focus(area) {
                    return true;
                }
            }
        }
        let (cart_n, amend_n) = {
            let st = app_state().lock().unwrap();
            (st.cart.lines.len(), st.amend_cart.lines.len())
        };
        for (list_path, n) in [
            (ids!(cart_list), cart_n),
            (ids!(amend_cart_list), amend_n),
        ] {
            let host = self.ui.widget(cx, list_path);
            let list = host.portal_list(cx, ids!(list));
            for i in 0..n {
                // Only rows that exist can hold focus: `item` built every
                // cart line on each call (sync_chrome runs this often).
                let Some((_, item)) = list.get_item(i) else {
                    continue;
                };
                for field_id in [ids!(unit_price), ids!(line_total), ids!(note)] {
                    let field = item.text_input(cx, field_id);
                    let area = field.area();
                    if cx.field_has_focus(area) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Natural back: dismiss soft-keyboard when a text field is focused,
    /// else nested in-screen layers (Settings panel → hub), else pop screen
    /// history (mouse Back / left-edge swipe / Android back).
    fn navigate_back(&mut self, cx: &mut Cx) -> bool {
        if role_open_busy().load(std::sync::atomic::Ordering::SeqCst) {
            request_role_open_cancel();
            self.set_status(cx, app_t("cancelled"));
            self.paint_role_open_busy_chrome(cx);
            return true;
        }
        if client_pair_busy().load(std::sync::atomic::Ordering::SeqCst) {
            self.abandon_client_pair(cx);
            return true;
        }
        // Add dishes: Back first hides the keyboard (if search focused), then
        // closes the window — never both in one press.
        if app_state().lock().unwrap().menu_pick_open {
            if self.text_field_has_focus(cx) {
                self.dismiss_soft_keyboard(cx);
                return true;
            }
            self.close_menu_window(cx);
            return true;
        }
        // The UPI QR sheet covers the order: Back closes it, and only it.
        // Android Back also reaches the modal itself, which closes on the
        // same event; leaving the screen under an open sheet stranded it.
        if self.ui.modal(cx, ids!(upi_qr_modal)).is_open() {
            self.ui.modal(cx, ids!(upi_qr_modal)).close(cx);
            return true;
        }
        if self.ui.modal(cx, ids!(printers_modal)).is_open() {
            self.close_printers_modal(cx);
            return true;
        }
        if self.ui.modal(cx, ids!(lock_staff_modal)).is_open() {
            self.ui.modal(cx, ids!(lock_staff_modal)).close(cx);
            return true;
        }
        // Soft keyboard: on Android outside auth/setup, one Back dismisses
        // IME first and stops. On desktop (every screen), blur then continue
        // — a focused search/PIN/rate field must not swallow mouse Back,
        // Alt+←, or header ‹ (looked broken on Lock and everywhere else).
        // Auth/setup on Android also blur then continue so Back still leaves
        // Lock / ClientPair / DeviceSetup.
        if self.text_field_has_focus(cx) {
            self.dismiss_soft_keyboard(cx);
            let auth = matches!(
                app_state().lock().unwrap().screen,
                Screen::Lock
                    | Screen::Onboard
                    | Screen::ClientPair
                    | Screen::DeviceSetup
            );
            // Only while the keyboard is really up. A field can keep focus
            // with the keyboard down (Team right after Add staff); stopping
            // there swallowed every Back and the header ‹ (emulator,
            // 2026-12-24). The blur above already dropped that focus.
            #[cfg(target_os = "android")]
            if !auth && soft_keyboard_up().swap(false, std::sync::atomic::Ordering::SeqCst) {
                return true;
            }
            let _ = auth;
        }
        // In-screen layers before screen history (native / mouse / Android back).
        // Suggest lists, Floor Columns floater, Menu dish/category pickers —
        // dismiss first (including Team station checklists that stay open on
        // an outside press).
        if self.dismiss_open_list_for_nav(cx) {
            self.sync_chrome(cx);
            return true;
        }
        {
            let mut st = app_state().lock().unwrap();
            if st.picking_server {
                st.picking_server = false;
                drop(st);
                self.sync_chrome(cx);
                return true;
            }
            // DeviceSetup nested accordion (Language open) closes before leaving.
            if st.screen == Screen::DeviceSetup
                && st
                    .device_setup_sections_open
                    .iter()
                    .any(|k| k == "language")
            {
                st.device_setup_sections_open.retain(|k| k != "language");
                drop(st);
                self.sync_chrome(cx);
                return true;
            }
            // Onboard nested: Bring my book → back to Start fresh choice.
            if st.screen == Screen::Onboard && st.onboard_step == 2 {
                st.onboard_step = 1;
                drop(st);
                self.sync_chrome(cx);
                return true;
            }
            // Order-desk layers only while on Pos (same scope as ‹ predicate).
            if st.screen == Screen::Pos && st.line_action.is_some() {
                st.line_action = None;
                drop(st);
                self.paint_till_focus_chrome(cx);
                self.sync_chrome(cx);
                return true;
            }
            if st.screen == Screen::Pos && st.move_panel_open {
                st.move_panel_open = false;
                drop(st);
                self.paint_till_focus_chrome(cx);
                self.sync_chrome(cx);
                return true;
            }
            if st.screen == Screen::Pos && st.split_mode {
                st.split_mode = false;
                st.split_pick.clear();
                drop(st);
                self.paint_till_focus_chrome(cx);
                self.sync_chrome(cx);
                return true;
            }
            // Floor pick-table drill-down: cancel pick (same as "Back to order").
            if st.screen == Screen::Floor && st.picking_table {
                st.picking_table = false;
                if let Some(from) = st.picking_from_table_id.take() {
                    let _ = st.load_table_cart(&from);
                }
                drop(st);
                if !self.navigate_back(cx) {
                    self.go_peer(cx, Screen::Pos);
                }
                return true;
            }
            // Settings nested section → hub (never jump straight to Day book).
            if st.screen == Screen::Settings && st.settings_panel.is_some() {
                drop(st);
                self.open_settings_panel(cx, None);
                return true;
            }
        }
        // Leaving Lock (Back button, Esc, mouse or Android Back): a sign-in
        // still waiting in the browser, or held for the Owner PIN, stops as
        // with Cancel, so the next shop's lock screen starts clean.
        if app_state().lock().unwrap().screen == Screen::Lock {
            self.abandon_cloud_auth(cx);
        }
        let dest = {
            let mut st = app_state().lock().unwrap();
            if let Some(prev) = st.nav_back.pop() {
                let current = st.screen;
                // Never put Onboard on Forward — once Server/Client
                // (DeviceSetup) is open, shop setup must not return via Forward.
                if current != Screen::Onboard {
                    st.nav_forward.push(current);
                    if st.nav_forward.len() > 32 {
                        st.nav_forward.remove(0);
                    }
                }
                Some(prev)
            } else {
                // Empty stack: setup screens have a fixed parent.
                // Peers with no history stay put (platform Back is a no-op).
                match st.screen {
                    Screen::Lock | Screen::ClientPair | Screen::Onboard => {
                        st.nav_forward.clear();
                        st.must_confirm_device_role = true;
                        st.pin_buffer.clear();
                        st.status = match st.screen {
                            Screen::Onboard => {
                                "Pick Server Mode or Client Mode — Back left shop setup".into()
                            }
                            Screen::ClientPair => {
                                "Pick Server Mode or Client Mode — Back left Client pairing".into()
                            }
                            _ => "Pick Server Mode or Client Mode — Back left unlock".into(),
                        };
                        Some(Screen::DeviceSetup)
                    }
                    _ => None,
                }
            }
        };
        if let Some(prev) = dest {
            clear_exit_back_arm();
            {
                let mut st = app_state().lock().unwrap();
                if prev == Screen::DeviceSetup {
                    st.must_confirm_device_role = true;
                    // Role picker is a fence: drop Forward (esp. Onboard) and
                    // any Onboard still under Back.
                    st.nav_forward.clear();
                    st.nav_back.retain(|s| *s != Screen::Onboard);
                }
                if prev != Screen::Floor {
                    let restore = if st.picking_table {
                        st.picking_from_table_id.take()
                    } else {
                        None
                    };
                    st.picking_table = false;
                    st.picking_from_table_id = None;
                    if let Some(from) = restore {
                        let _ = st.load_table_cart(&from);
                    }
                }
                if st.screen == Screen::Team && prev != Screen::Team {
                    st.team_staff_id = None;
                    if st.suggest_open == Some(SuggestField::TeamKotStations) {
                        st.suggest_open = None;
                    }
                }
                self.set_screen(&mut st, prev, false);
                if prev == Screen::Pos
                    && let Some(tid) = st.selected_table_id.clone()
                {
                    let _ = st.load_table_cart(&tid);
                }
            }
            self.sync_chrome(cx);
            true
        } else {
            // Visit root (DeviceSetup / main peer with empty stack): Android-style
            // "Press back again to exit" on every native OS.
            match note_exit_back_press(cx) {
                Ok(true) => {
                    self.show_snack(cx, SnackKind::Info, app_t("press_back_again_exit"));
                    true
                }
                Ok(false) => false, // Android: unhandled → moveTaskToBack
                Err(()) => true,    // desktop: quit requested
            }
        }
    }

    /// Mouse Forward / right-edge swipe / Alt+Right — redo a screen we backed out of.
    fn navigate_forward(&mut self, cx: &mut Cx) -> bool {
        let dest = {
            let mut st = app_state().lock().unwrap();
            // Skip Onboard — shop setup is never restored by Forward after
            // Server/Client mode.
            loop {
                let Some(next) = st.nav_forward.pop() else {
                    break None;
                };
                if next == Screen::Onboard {
                    continue;
                }
                let current = st.screen;
                st.nav_back.push(current);
                if st.nav_back.len() > 32 {
                    st.nav_back.remove(0);
                }
                break Some(next);
            }
        };
        if let Some(next) = dest {
            {
                let mut st = app_state().lock().unwrap();
                if next != Screen::Floor {
                    st.picking_table = false;
                }
                self.set_screen(&mut st, next, false);
            }
            self.sync_chrome(cx);
            true
        } else {
            false
        }
    }

    fn window_inner_size(&self, cx: &Cx) -> DVec2 {
        let size = self.ui.window(cx, ids!(main_window)).get_inner_size(cx);
        dvec2(
            if size.x > 1.0 { size.x } else { 1024.0 },
            if size.y > 1.0 { size.y } else { 768.0 },
        )
    }

    /// Desktop only: stash last size/position and apply it before CreateWindow.
    /// Every start, first run included, names the window after the app
    /// (`APP_LABEL`): the task bar, Alt-Tab and the drawn caption bar. Only
    /// the saved-size path set it before, so a fresh install's window was
    /// titled after the old monorepo ("Kumkaj").
    fn restore_window_geom(&self, cx: &mut Cx) {
        self.ui.window(cx, ids!(main_window)).set_title(cx, store::APP_LABEL);
        if cfg!(target_os = "android") {
            return;
        }
        if let Some(size) = smoke_window_override() {
            let prefs = store::WindowGeomPrefs {
                width: size.x,
                height: size.y,
                x: 0.0,
                y: 0.0,
            };
            *pending_window_geom().lock().unwrap() = Some(prefs);
            self.ui.window(cx, ids!(main_window)).configure_window(
                cx,
                size,
                dvec2(0.0, 0.0),
                false,
                store::APP_LABEL.to_string(),
            );
            return;
        }
        let Some(prefs) = store::load_window_geom() else {
            *pending_window_geom().lock().unwrap() = None;
            return;
        };
        let min = store::MIN_DESKTOP_WINDOW_CSS;
        let prefs = store::WindowGeomPrefs {
            width: prefs.width.max(min),
            height: prefs.height.max(min),
            x: prefs.x,
            y: prefs.y,
        };
        *pending_window_geom().lock().unwrap() = Some(prefs);
        self.ui.window(cx, ids!(main_window)).configure_window(
            cx,
            dvec2(prefs.width, prefs.height),
            dvec2(prefs.x, prefs.y),
            false,
            store::APP_LABEL.to_string(),
        );
    }

    /// After the OS window exists, force the saved size if create used the DSL default.
    /// Returns true when a restore resize was requested (skip persisting that frame).
    fn apply_pending_window_geom_after_create(&self, cx: &mut Cx) -> bool {
        if cfg!(target_os = "android") {
            return false;
        }
        let Some(prefs) = pending_window_geom().lock().unwrap().take() else {
            return false;
        };
        let win = self.ui.window(cx, ids!(main_window));
        let size = win.get_inner_size(cx);
        let pos = win.get_position(cx);
        let size_mismatch =
            (size.x - prefs.width).abs() > 1.0 || (size.y - prefs.height).abs() > 1.0;
        let pos_mismatch = (pos.x - prefs.x).abs() > 1.0 || (pos.y - prefs.y).abs() > 1.0;
        if size_mismatch {
            win.resize(cx, dvec2(prefs.width, prefs.height));
        }
        if pos_mismatch {
            win.reposition(cx, dvec2(prefs.x, prefs.y));
        }
        size_mismatch || pos_mismatch
    }

    /// Desktop (Windows / Linux / macOS): never allow inner size below the layout floor.
    fn enforce_min_desktop_window_size(&self, cx: &mut Cx) {
        if cfg!(target_os = "android") || smoke_window_override().is_some() {
            return;
        }
        let win = self.ui.window(cx, ids!(main_window));
        let size = win.get_inner_size(cx);
        let min = store::MIN_DESKTOP_WINDOW_CSS;
        let w = size.x.max(min);
        let mut h = size.y.max(min);
        // Full-monitor height covers the top bar. Pull it into the work area.
        if store::window_height_covers_panel(h) {
            h = store::fit_window_geom_below_panel(store::WindowGeomPrefs {
                width: w,
                height: h,
                x: 0.0,
                y: 0.0,
            })
            .height;
        }
        if (w - size.x).abs() > 0.5 || (h - size.y).abs() > 0.5 {
            win.resize(cx, dvec2(w, h));
        }
    }

    fn persist_window_geom(&self, cx: &Cx) {
        if cfg!(target_os = "android") {
            return;
        }
        // Don't clobber a good saved size with the pre-restore create size.
        if pending_window_geom().lock().unwrap().is_some() {
            return;
        }
        let win = self.ui.window(cx, ids!(main_window));
        // Never persist maximized/fullscreen geometry. A large floating
        // window is a real size and must be kept.
        if win.is_fullscreen(cx) {
            return;
        }
        let size = win.get_inner_size(cx);
        let pos = win.get_position(cx);
        let min = store::MIN_DESKTOP_WINDOW_CSS;
        // Full-bleed height covers the panel and must not replace the last
        // real floating size. `enforce_min_desktop_window_size` shrinks it.
        if store::window_height_covers_panel(size.y) {
            return;
        }
        store::save_window_geom(store::WindowGeomPrefs {
            width: size.x.max(min),
            height: size.y.max(min),
            x: pos.x,
            y: pos.y,
        });
    }

    fn window_inner_width(&self, cx: &Cx) -> f64 {
        self.window_inner_size(cx).x
    }

    /// Caption-bar WxH (left of the Kumkaj title). Controlled by
    /// `KUMKAJ_SHOW_SIZE_BADGE` in this crate's `env/development.env` (not Cargo profile —
    /// Android dev builds use `--release` but still load development.env).
    fn sync_dev_size(&mut self, cx: &mut Cx) {
        let show = store::SHOW_SIZE_BADGE;
        self.ui.view(cx, ids!(dev_size_badge)).set_visible(cx, show);
        if !show {
            return;
        }
        let size = self.window_inner_size(cx);
        // Compact: fits the caption row next to the title without clipping.
        let text = format!("{:.0}×{:.0}", size.x, size.y);
        self.ui.label(cx, ids!(dev_size_label)).set_text(cx, &text);
    }

    fn edge_swipe_nav(
        &mut self,
        cx: &mut Cx,
        start: DVec2,
        end: DVec2,
        edge: SwipeNav,
    ) -> bool {
        let dx = end.x - start.x;
        let dy = (end.y - start.y).abs();
        match edge {
            SwipeNav::Back if dx > 56.0 && dx > dy * 1.25 => self.navigate_back(cx),
            SwipeNav::Forward if dx < -56.0 && (-dx) > dy * 1.25 => self.navigate_forward(cx),
            _ => false,
        }
    }

    /// Drag the rail divider; clamp so rail ≥ [`RAIL_WIDTH_MIN`] and main ≥ [`MAIN_CONTENT_MIN`].
    fn pointer_rail_resize(&mut self, cx: &mut Cx, event: &Event) -> bool {
        const DIVIDER_W: f64 = 6.0;
        let unlocked_rail = {
            let st = app_state().lock().unwrap();
            let unlocked = !matches!(
                st.screen,
                Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
            );
            let wide = self.window_inner_width(cx) >= store::TABLET_SHELL_BREAKPOINT_CSS;
            unlocked && wide && !st.rail_collapsed && rail_width_anim().lock().unwrap().is_none()
        };
        match event {
            Event::MouseDown(e) if e.button.is_primary() && unlocked_rail => {
                // Cancel any leftover tween so drag owns the width.
                *rail_width_anim().lock().unwrap() = None;
                let rail_w = app_state().lock().unwrap().rail_width;
                let x = e.abs.x;
                if x >= rail_w - 2.0 && x <= rail_w + DIVIDER_W + 8.0 {
                    *rail_resize_drag().lock().unwrap() = Some(x - rail_w);
                    *mouse_swipe_origin().lock().unwrap() = None;
                    cx.set_cursor(MouseCursor::ColResize);
                    true
                } else {
                    false
                }
            }
            Event::MouseMove(e) if rail_resize_drag().lock().unwrap().is_some() => {
                let grab = rail_resize_drag().lock().unwrap().unwrap_or(0.0);
                let window_w = self.window_inner_width(cx);
                let max_rail = (window_w - MAIN_CONTENT_MIN - DIVIDER_W).max(RAIL_WIDTH_MIN);
                let new_w = (e.abs.x - grab).clamp(RAIL_WIDTH_MIN, max_rail);
                {
                    app_state().lock().unwrap().rail_width = new_w;
                }
                cx.set_cursor(MouseCursor::ColResize);
                self.apply_shell_layout(cx, true);
                true
            }
            Event::MouseMove(e) if unlocked_rail => {
                // Hover affordance even when SolidView HoverIn was wiped by
                // window-edge leave or a peer SetCursor.
                let rail_w = app_state().lock().unwrap().rail_width;
                let x = e.abs.x;
                if x >= rail_w - 2.0 && x <= rail_w + DIVIDER_W + 8.0 {
                    cx.set_cursor(MouseCursor::ColResize);
                }
                false
            }
            Event::MouseUp(e) if e.button.is_primary() => {
                if rail_resize_drag().lock().unwrap().take().is_some() {
                    self.apply_shell_layout(cx, true);
                    true
                } else {
                    false
                }
            }
            // A finger is wider than the 6px divider, and a touch screen
            // never sends MouseDown for it.
            Event::TouchUpdate(e) => {
                let mut handled = false;
                for t in &e.touches {
                    match t.state {
                        TouchState::Start if unlocked_rail => {
                            *rail_width_anim().lock().unwrap() = None;
                            let rail_w = app_state().lock().unwrap().rail_width;
                            let x = t.abs.x;
                            if x >= rail_w - 12.0 && x <= rail_w + DIVIDER_W + 22.0 {
                                *rail_resize_drag().lock().unwrap() = Some(x - rail_w);
                                *mouse_swipe_origin().lock().unwrap() = None;
                                handled = true;
                            }
                        }
                        TouchState::Move if rail_resize_drag().lock().unwrap().is_some() => {
                            let grab = rail_resize_drag().lock().unwrap().unwrap_or(0.0);
                            let window_w = self.window_inner_width(cx);
                            let max_rail =
                                (window_w - MAIN_CONTENT_MIN - DIVIDER_W).max(RAIL_WIDTH_MIN);
                            let new_w = (t.abs.x - grab).clamp(RAIL_WIDTH_MIN, max_rail);
                            app_state().lock().unwrap().rail_width = new_w;
                            self.apply_shell_layout(cx, true);
                            handled = true;
                        }
                        TouchState::Stop
                            if rail_resize_drag().lock().unwrap().take().is_some() => {
                                self.apply_shell_layout(cx, true);
                                handled = true;
                            }
                        _ => {}
                    }
                }
                handled
            }
            _ => false,
        }
    }

    /// Books home accordion bodies + header chevrons from `books_sections_open`.
    /// Skips visibility/height while a section is mid-animation.
    /// Waiters / no-Sales sessions never see money sections (same as today bar).
    fn sync_books_sections(&mut self, cx: &mut Cx) {
        let (open, lang, may_see) = {
            let st = app_state().lock().unwrap();
            (
                st.books_sections_open.clone(),
                st.locale.language.clone(),
                session_may_see_today(st.session.as_ref()),
            )
        };
        let is_open = |key: &str| open.iter().any(|k| k == key);
        let s = |k: &str| locale::t(&lang, k);
        let animating = accordion_anims().lock().unwrap();
        let sections: &[(&str, &[LiveId], &[LiveId], &str)] = &[
            (
                "today",
                ids!(books_sec_today_hdr),
                ids!(books_sec_today_body),
                "caption_today",
            ),
            (
                "bills",
                ids!(books_sec_bills_hdr),
                ids!(books_sec_bills_body),
                "caption_bills",
            ),
            (
                "payments",
                ids!(books_sec_payments_hdr),
                ids!(books_sec_payments_body),
                "caption_payments_today",
            ),
            (
                "outstanding",
                ids!(books_sec_outstanding_hdr),
                ids!(books_sec_outstanding_body),
                "caption_outstanding",
            ),
            (
                "bank",
                ids!(books_sec_bank_hdr),
                ids!(books_sec_bank_body),
                "caption_bank",
            ),
        ];
        for (key, hdr, body, caption_key) in sections {
            self.ui.button(cx, hdr).set_visible(cx, may_see);
            if !may_see {
                self.ui.view(cx, body).set_visible(cx, false);
                continue;
            }
            let open = is_open(key);
            let mark = if open {
                ACCORDION_MARK_OPEN
            } else {
                ACCORDION_MARK_CLOSED
            };
            self.ui
                .button(cx, hdr)
                .set_text(cx, &format!("{mark}  {}", s(caption_key)));
            if animating.contains_key(*key) {
                continue;
            }
            self.ui.view(cx, body).set_visible(cx, open);
            if let Some(mut v) = self.ui.view(cx, body).borrow_mut() {
                v.walk.height = Size::fit();
            }
        }
    }

    /// LiveId path for any animated accordion body (books / floor / order / setup).
    fn section_body_id(key: &str) -> Option<&'static [LiveId]> {
        match key {
            "today" => Some(ids!(books_sec_today_body)),
            "bills" => Some(ids!(books_sec_bills_body)),
            "payments" => Some(ids!(books_sec_payments_body)),
            "outstanding" => Some(ids!(books_sec_outstanding_body)),
            "bank" => Some(ids!(books_sec_bank_body)),
            "floor_ops" => Some(ids!(floor_ops_body)),
            "waitlist" => Some(ids!(waitlist_body)),
            "resv" => Some(ids!(resv_body)),
            "floor_add" => Some(ids!(floor_add_body)),
            "stations" => Some(ids!(stations_body)),
            "table_actions" => Some(ids!(table_actions_body)),
            "language" => Some(ids!(setup_lang_body)),
            "role" => Some(ids!(setup_role_body)),
            _ => None,
        }
    }

    fn set_section_body_height(&mut self, cx: &mut Cx, body: &[LiveId], height: Option<f64>) {
        if let Some(mut v) = self.ui.view(cx, body).borrow_mut() {
            v.walk.height = match height {
                Some(h) => Size::Fixed(h.max(0.0)),
                None => Size::fit(),
            };
        }
        self.ui.view(cx, body).redraw(cx);
    }

    /// Start a height tween for one accordion body (`will_open` after state flip).
    fn start_section_height_anim(&mut self, cx: &mut Cx, key: &str, will_open: bool) {
        let Some(body) = Self::section_body_id(key) else {
            return;
        };
        let measured = self.ui.view(cx, body).area().rect(cx).size.y;
        let content_h = if measured > 1.0 {
            measured
        } else {
            accordion_estimate_h(key)
        };
        let (from, to) = if will_open { (0.0, 1.0) } else { (1.0, 0.0) };
        if will_open {
            self.ui.view(cx, body).set_visible(cx, true);
            self.set_section_body_height(cx, body, Some(0.0));
        } else {
            self.set_section_body_height(cx, body, Some(content_h));
        }
        accordion_anims().lock().unwrap().insert(
            key.to_string(),
            AccordionAnim {
                from,
                to,
                content_h,
                started: std::time::Instant::now(),
            },
        );
        schedule_ui_tween_frame(cx);
        self.tick_ui_state_anims(cx);
    }

    /// Drive accordion height + rail width tweens; call from `Event::NextFrame`.
    fn tick_ui_state_anims(&mut self, cx: &mut Cx) {
        let now = std::time::Instant::now();
        let mut done_keys = Vec::new();
        let mut any_live = false;
        {
            let mut anims = accordion_anims().lock().unwrap();
            for (key, anim) in anims.iter_mut() {
                let Some(body) = Self::section_body_id(key) else {
                    done_keys.push(key.clone());
                    continue;
                };
                let (progress, done) = accordion_anim_progress(anim, now);
                let h = anim.content_h * progress;
                self.ui.view(cx, body).set_visible(cx, true);
                self.set_section_body_height(cx, body, Some(h));
                if done {
                    done_keys.push(key.clone());
                } else {
                    any_live = true;
                }
            }
            for key in &done_keys {
                let Some(anim) = anims.remove(key) else {
                    continue;
                };
                let Some(body) = Self::section_body_id(key) else {
                    continue;
                };
                if anim.to <= 0.0 {
                    self.ui.view(cx, body).set_visible(cx, false);
                    self.set_section_body_height(cx, body, None);
                } else {
                    self.ui.view(cx, body).set_visible(cx, true);
                    self.set_section_body_height(cx, body, None);
                }
            }
            any_live = any_live || !anims.is_empty();
        }
        if self.tick_rail_width_anim(cx, now) {
            any_live = true;
        }
        if list_height_anims_live() {
            any_live = true;
        }
        if any_live {
            schedule_ui_tween_frame(cx);
        } else {
            *accordion_frame().lock().unwrap() = None;
        }
        self.ui.redraw(cx);
    }

    /// Returns true while a rail width tween is still running.
    fn tick_rail_width_anim(&mut self, cx: &mut Cx, now: std::time::Instant) -> bool {
        let (done, to) = {
            let slot = rail_width_anim().lock().unwrap();
            let Some(anim) = slot.as_ref() else {
                return false;
            };
            let t = now.duration_since(anim.started).as_secs_f64() * 1000.0 / ACCORDION_ANIM_MS;
            (t >= 1.0, anim.to)
        };
        if done {
            *rail_width_anim().lock().unwrap() = None;
            if to > 0.0 {
                app_state().lock().unwrap().rail_width = to;
            }
        }
        let unlocked = {
            let st = app_state().lock().unwrap();
            !matches!(
                st.screen,
                Screen::Lock | Screen::DeviceSetup | Screen::Onboard | Screen::ClientPair
            )
        };
        self.apply_shell_layout(cx, unlocked);
        !done
    }

    fn start_rail_width_anim(&mut self, cx: &mut Cx, from: f64, to: f64) {
        *rail_width_anim().lock().unwrap() = Some(RailWidthAnim {
            from,
            to,
            started: std::time::Instant::now(),
        });
        schedule_ui_tween_frame(cx);
        self.tick_ui_state_anims(cx);
    }

    /// Top (screen) eye — persisted per signed-in user; applies on every screen.
    fn toggle_amounts_screen(&mut self, cx: &mut Cx) {
        {
            let mut st = app_state().lock().unwrap();
            st.amounts_screen_hidden = !st.amounts_screen_hidden;
            if let (Some(store), Some(user)) =
                (st.store.as_ref(), st.session.as_ref().map(lan_key))
            {
                let _ = store.set_amounts_screen_hidden(&user, st.amounts_screen_hidden);
            }
        }
        self.sync_chrome(cx);
    }

    /// Per-figure eye for one amount key (persisted per user):
    /// - Screen **hidden** → add / remove the key in `amount_keys_peek` (still visible).
    /// - Screen **visible** → add / remove the key in `amount_keys_hidden`.
    fn toggle_amount_key(&mut self, cx: &mut Cx, key: &str) {
        toggle_amount_key_prefs(key);
        self.sync_chrome(cx);
    }

    /// Canonical paint path for a discrete money figure + its eye control.
    /// Uses [`amount_key_visible`] + [`display_money`] — pass **only** the money
    /// string; keep the label widget separate and always visible.
    fn paint_amount_value(
        &mut self,
        cx: &mut Cx,
        value_id: &[LiveId],
        eye_id: &[LiveId],
        key: &str,
        text: &str,
    ) {
        let (screen_hidden, keys_hidden, keys_peek) = {
            let st = app_state().lock().unwrap();
            (
                st.amounts_screen_hidden,
                st.amount_keys_hidden.clone(),
                st.amount_keys_peek.clone(),
            )
        };
        let visible = amount_key_visible(screen_hidden, &keys_hidden, &keys_peek, key);
        self.ui
            .widget(cx, value_id)
            .set_text(cx, &plain_display_text(&display_money(text, visible)));
        self.ui.button(cx, eye_id).set_text(cx, eye_glyph(visible));
    }

    fn toggle_books_section(&mut self, cx: &mut Cx, key: &str) {
        if Self::section_body_id(key).is_none() {
            return;
        }
        let will_open = {
            let mut st = app_state().lock().unwrap();
            let open = if let Some(i) = st.books_sections_open.iter().position(|k| k == key) {
                st.books_sections_open.remove(i);
                false
            } else {
                st.books_sections_open.push(key.to_string());
                true
            };
            if let Some(store) = st.store.as_ref() {
                let _ = store.set_books_sections_csv(&books_sections_csv(&st.books_sections_open));
            }
            open
        };
        self.start_section_height_anim(cx, key, will_open);
        self.sync_books_sections(cx);
    }

    fn sync_floor_sections(&mut self, cx: &mut Cx) {
        let open = app_state().lock().unwrap().floor_sections_open.clone();
        let is_open = |key: &str| open.iter().any(|k| k == key);
        let lang = app_state().lock().unwrap().locale.language.clone();
        let s = |k: &str| locale::t(&lang, k);
        let animating = accordion_anims().lock().unwrap();
        let sections: &[(&str, &[LiveId], &[LiveId], &str)] = &[
            (
                "floor_ops",
                ids!(floor_ops_hdr),
                ids!(floor_ops_body),
                "ops_panel",
            ),
            (
                "waitlist",
                ids!(waitlist_hdr),
                ids!(waitlist_body),
                "waitlist",
            ),
            ("resv", ids!(resv_hdr), ids!(resv_body), "resv_heading"),
            (
                "floor_add",
                ids!(floor_add_hdr),
                ids!(floor_add_body),
                "add_a_table",
            ),
            (
                "stations",
                ids!(stations_hdr),
                ids!(stations_body),
                "stations_heading",
            ),
        ];
        for (key, hdr, body, caption_key) in sections {
            let open = is_open(key);
            let mark = if open {
                ACCORDION_MARK_OPEN
            } else {
                ACCORDION_MARK_CLOSED
            };
            let caption = s(caption_key).to_uppercase();
            self.ui
                .button(cx, hdr)
                .set_text(cx, &format!("{mark}  {caption}"));
            if animating.contains_key(*key) {
                continue;
            }
            self.ui.view(cx, body).set_visible(cx, open);
            if let Some(mut v) = self.ui.view(cx, body).borrow_mut() {
                v.walk.height = Size::fit();
            }
        }
    }

    fn toggle_floor_section(&mut self, cx: &mut Cx, key: &str) {
        let will_open = {
            let mut st = app_state().lock().unwrap();
            if let Some(i) = st.floor_sections_open.iter().position(|k| k == key) {
                st.floor_sections_open.remove(i);
                false
            } else {
                st.floor_sections_open.push(key.to_string());
                true
            }
        };
        self.start_section_height_anim(cx, key, will_open);
        self.sync_floor_sections(cx);
    }

    fn sync_order_sections(&mut self, cx: &mut Cx) {
        let open = app_state().lock().unwrap().order_sections_open.clone();
        let is_open = |key: &str| open.iter().any(|k| k == key);
        let (lang, no_table) = {
            let st = app_state().lock().unwrap();
            (st.locale.language.clone(), st.selected_table_id.is_none())
        };
        let s = |k: &str| locale::t(&lang, k);
        let animating = accordion_anims().lock().unwrap();
        let open = is_open("table_actions");
        let mark = if open {
            ACCORDION_MARK_OPEN
        } else {
            ACCORDION_MARK_CLOSED
        };
        // Same actions with no table; only the heading says so.
        let caption = s(if no_table { "order_actions" } else { "table_actions" }).to_uppercase();
        self.ui
            .button(cx, ids!(table_actions_hdr))
            .set_text(cx, &format!("{mark}  {caption}"));
        if !animating.contains_key("table_actions") {
            self.ui
                .view(cx, ids!(table_actions_body))
                .set_visible(cx, open);
            if let Some(mut v) = self.ui.view(cx, ids!(table_actions_body)).borrow_mut() {
                v.walk.height = Size::fit();
            }
        }
    }

    fn toggle_order_section(&mut self, cx: &mut Cx, key: &str) {
        let will_open = {
            let mut st = app_state().lock().unwrap();
            if let Some(i) = st.order_sections_open.iter().position(|k| k == key) {
                st.order_sections_open.remove(i);
                false
            } else {
                st.order_sections_open.push(key.to_string());
                true
            }
        };
        self.start_section_height_anim(cx, key, will_open);
        self.sync_order_sections(cx);
    }

    fn sync_device_setup_sections(&mut self, cx: &mut Cx) {
        let open = app_state()
            .lock()
            .unwrap()
            .device_setup_sections_open
            .clone();
        let is_open = |key: &str| open.iter().any(|k| k == key);
        let lang = app_state().lock().unwrap().locale.language.clone();
        let s = |k: &str| locale::t(&lang, k);
        let animating = accordion_anims().lock().unwrap();
        let sections: &[(&str, &[LiveId], &[LiveId], &str)] = &[
            (
                "language",
                ids!(setup_lang_hdr),
                ids!(setup_lang_body),
                "language",
            ),
            (
                "role",
                ids!(setup_role_hdr),
                ids!(setup_role_body),
                "this_device",
            ),
        ];
        for (key, hdr, body, caption_key) in sections {
            let open = is_open(key);
            let mark = if open {
                ACCORDION_MARK_OPEN
            } else {
                ACCORDION_MARK_CLOSED
            };
            let caption = s(caption_key).to_uppercase();
            self.ui
                .button(cx, hdr)
                .set_text(cx, &format!("{mark}  {caption}"));
            if animating.contains_key(*key) {
                continue;
            }
            self.ui.view(cx, body).set_visible(cx, open);
            if let Some(mut v) = self.ui.view(cx, body).borrow_mut() {
                v.walk.height = Size::fit();
            }
        }
    }

    fn toggle_device_setup_section(&mut self, cx: &mut Cx, key: &str) {
        let will_open = {
            let mut st = app_state().lock().unwrap();
            if let Some(i) = st.device_setup_sections_open.iter().position(|k| k == key) {
                st.device_setup_sections_open.remove(i);
                false
            } else {
                st.device_setup_sections_open.push(key.to_string());
                true
            }
        };
        self.start_section_height_anim(cx, key, will_open);
        self.sync_device_setup_sections(cx);
        // Language accordion is a nested setup layer — show/hide header ‹.
        self.paint_header_back_chrome(cx);
    }

    /// Docs / debug / LOCAL badges stay out of the day-to-day work surface.
    /// Useful tips use InfoHelp ℹ (floor_help, kitchen_help, settings_lan_help, …).
    fn hide_docs_and_debug_chrome(&mut self, cx: &mut Cx) {
        let help_ids: &[&[LiveId]] = &[
            ids!(h_other_devices_help),
            ids!(h_other_devices_help_heading),
            // h_duress_help is InfoHelp ℹ — Owner must see it on Team (vision §17).
            ids!(h_optional_login_help),
            ids!(h_feature_access_help),
            ids!(h_rights_help),
            ids!(crm_help),
            ids!(removed_help),
            ids!(h_units_help),
            ids!(h_units_picker_help),
            ids!(sibling_pickers_help),
            ids!(h_language_setup_hint),
            ids!(h_currency_use_help),
            ids!(h_country_pack_help),
            ids!(h_brand_shown_help),
            ids!(h_printers_help),
            ids!(h_printers_routes_help),
            ids!(h_restore_help),
            ids!(categories_help),
            ids!(split_help),
            ids!(move_help),
            ids!(order_help),
            ids!(upi_qr_help),
            ids!(h_mix_type_hint_khaynjo),
            ids!(cart_round_hint),
            ids!(amend_round_hint),
            ids!(approval_hint),
            ids!(frequent_config_help),
            ids!(db_path_label),
            ids!(h_product_only_khaynjo),
            ids!(device_use_question),
            ids!(h_fresh_book_khaynjo),
            ids!(h_later_country_pack),
        ];
        for id in help_ids {
            self.ui.widget(cx, id).set_visible(cx, false);
        }
        for id in [
            ids!(h_local_badge),
            ids!(h_local_badge_2),
            ids!(h_local_badge_3),
        ] {
            self.ui.label(cx, id).set_visible(cx, false);
        }
    }

    /// Settings → Sidebar: pill toggles + Enable/Disable All.
    fn handle_sidebar_nav_list_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        // The list lives on Settings → Side menu (was the Settings hub).
        {
            let st = app_state().lock().unwrap();
            if st.screen != Screen::Settings || st.settings_panel != Some("sidemenu") {
                return;
            }
        }
        if self.ui.button(cx, ids!(sidebar_enable_all)).clicked(actions) {
            self.set_all_sidebar_visibility(cx, true);
            return;
        }
        if self.ui.button(cx, ids!(sidebar_disable_all)).clicked(actions) {
            self.set_all_sidebar_visibility(cx, false);
            return;
        }
        let widget = self.ui.widget(cx, ids!(sidebar_nav_list));
        // A drag-reorder release over a toggle must not also flip visibility.
        let suppress = widget
            .as_sidebar_nav_list()
            .borrow()
            .map(|w| w.suppress_face_click)
            .unwrap_or(false);
        if suppress {
            if let Some(mut w) = widget.as_sidebar_nav_list().borrow_mut() {
                w.suppress_face_click = false;
            }
            return;
        }
        let list = widget.portal_list(cx, ids!(list));
        let order_len = app_state().lock().unwrap().nav_order.len();
        let mut changed_vis = false;
        let mut changed_order = false;
        for (item_id, item) in list.items_with_actions(actions) {
            if item_id >= order_len {
                continue;
            }
            let up = item.button(cx, ids!(move_up)).clicked(actions);
            let down = item.button(cx, ids!(move_down)).clicked(actions);
            if up || down {
                let mut st = app_state().lock().unwrap();
                let target = if up {
                    item_id.checked_sub(1)
                } else if item_id + 1 < st.nav_order.len() {
                    Some(item_id + 1)
                } else {
                    None
                };
                if let Some(target) = target {
                    st.nav_order.swap(item_id, target);
                    let done = st.t("sidebar_order_saved");
                    let _ = st.save_nav_layout(done);
                    changed_order = true;
                }
                break;
            }
            if item.button(cx, ids!(face)).clicked(actions) {
                // A row opens its screen, rights checked like the rail (owner,
                // 2026-11-14); the switch and ↑↓ keep their own hits on top.
                let tab = app_state().lock().unwrap().nav_order[item_id];
                self.open_nav_tab(cx, tab);
                return;
            }
            if !item.button(cx, ids!(toggle_hit)).clicked(actions) {
                continue;
            }
            let mut st = app_state().lock().unwrap();
            let tab = st.nav_order[item_id];
            if nav_tab_always_visible(tab) {
                continue;
            }
            if let Some(i) = st.nav_hidden.iter().position(|t| *t == tab) {
                st.nav_hidden.remove(i);
            } else {
                st.nav_hidden.push(tab);
            }
            let done = st.t("sidebar_visibility_saved");
            let _ = st.save_nav_layout(done);
            changed_vis = true;
            break;
        }
        if changed_order {
            let msg = app_state().lock().unwrap().t("sidebar_order_saved");
            self.set_status(cx, msg);
            self.sync_chrome(cx);
        } else if changed_vis {
            let msg = app_state().lock().unwrap().t("sidebar_visibility_saved");
            self.set_status(cx, msg);
            self.sync_chrome(cx);
        }
    }

    /// Show or hide every chrome peer that is allowed to toggle
    /// (Settings and Lock stay on the bar).
    fn set_all_sidebar_visibility(&mut self, cx: &mut Cx, enable: bool) {
        {
            let mut st = app_state().lock().unwrap();
            st.nav_hidden = if enable {
                Vec::new()
            } else {
                NAV_TABS
                    .iter()
                    .copied()
                    .filter(|t| !nav_tab_always_visible(*t))
                    .collect()
            };
            let done = st.t("sidebar_visibility_saved");
            let _ = st.save_nav_layout(done);
        }
        let msg = app_state().lock().unwrap().t("sidebar_visibility_saved");
        self.set_status(cx, msg);
        self.sync_chrome(cx);
    }

    fn place_nav_ghost(&mut self, cx: &mut Cx, pos: DVec2) {
        let ghost = self.ui.widget(cx, ids!(nav_drag_ghost));
        if let Some(mut view) = ghost.borrow_mut::<View>() {
            view.walk.abs_pos = Some(pos);
        }
        ghost.redraw(cx);
    }

    /// Floor area chip ghost — same modal as nav, label only (no peer icon).
    fn show_floor_area_ghost(&mut self, cx: &mut Cx, label: &str, pos: DVec2) {
        self.ui
            .widget(cx, ids!(nav_drag_ghost_label))
            .set_text(cx, label);
        self.ui
            .image(cx, ids!(nav_drag_ghost_icon))
            .set_visible(cx, false);
        self.place_nav_ghost(cx, pos);
        self.ui.view(cx, ids!(nav_drag_ghost)).set_visible(cx, true);
        self.ui.modal(cx, ids!(nav_drag_modal)).open(cx);
        cx.redraw_all();
    }

    fn hide_nav_ghost(&mut self, cx: &mut Cx) {
        self.ui.modal(cx, ids!(nav_drag_modal)).close(cx);
        self.ui.view(cx, ids!(nav_drag_ghost)).set_visible(cx, false);
    }

    /// Slot under the pointer on the Floor area ChipStrip (exact hit, pad 0 —
    /// padding would turn lane swipes into swaps).
    fn floor_area_slot_at(&mut self, cx: &mut Cx, abs: DVec2) -> Option<usize> {
        let n = self.floor_area_tab_names().len().min(FLOOR_AREA_CHIPS.len());
        for (i, (idle, on)) in FLOOR_AREA_CHIPS.iter().enumerate().take(n) {
            for face in [idle, on] {
                let rect = self.ui.button(cx, face).area().rect(cx);
                if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
                    continue;
                }
                if abs.x >= rect.pos.x
                    && abs.x <= rect.pos.x + rect.size.x
                    && abs.y >= rect.pos.y
                    && abs.y <= rect.pos.y + rect.size.y
                {
                    return Some(i);
                }
            }
        }
        None
    }

    fn floor_area_drop_slot(&mut self, cx: &mut Cx, drag: &FloorAreaDrag, pos: DVec2) -> Option<usize> {
        let scroll = self
            .ui
            .view(cx, ids!(floor_area_strip.tabs))
            .get_scroll_pos();
        let pos = DVec2 {
            x: pos.x + scroll.x,
            y: pos.y + scroll.y,
        };
        let mut first_rect: Option<Rect> = None;
        let mut last_rect: Option<Rect> = None;
        for (slot, rect) in drag.rects.iter().enumerate() {
            if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
                continue;
            }
            if first_rect.is_none() {
                first_rect = Some(*rect);
            }
            last_rect = Some(*rect);
            let hit = pos.x >= rect.pos.x - 2.0
                && pos.x <= rect.pos.x + rect.size.x + 2.0
                && pos.y >= rect.pos.y - 5.0
                && pos.y <= rect.pos.y + rect.size.y + 5.0;
            if hit {
                return Some(slot);
            }
        }
        if let (Some(first), Some(last)) = (first_rect, last_rect) {
            let last_slot = drag.rects.len().saturating_sub(1);
            let in_band = pos.y >= first.pos.y - 28.0
                && pos.y <= first.pos.y + first.size.y + 28.0;
            if in_band && pos.x >= last.pos.x + last.size.x {
                return Some(last_slot);
            }
            if in_band && pos.x <= first.pos.x {
                return Some(0);
            }
        }
        None
    }

    fn floor_area_drag_press(&mut self, cx: &mut Cx, abs: DVec2, finger: Option<u64>) {
        *floor_area_drag().lock().unwrap() = None;
        if app_state().lock().unwrap().screen != Screen::Floor {
            return;
        }
        if let Some(slot) = self.floor_area_slot_at(cx, abs) {
            self.hide_nav_ghost(cx);
            let scroll = self
                .ui
                .view(cx, ids!(floor_area_strip.tabs))
                .get_scroll_pos();
            let mut origin = abs;
            let mut rects = Vec::with_capacity(FLOOR_AREA_CHIPS.len());
            let n = self.floor_area_tab_names().len().min(FLOOR_AREA_CHIPS.len());
            for (i, (idle, on)) in FLOOR_AREA_CHIPS.iter().enumerate().take(n) {
                let mut found = Rect::default();
                for face in [idle, on] {
                    let rect = self.ui.button(cx, face).area().rect(cx);
                    if rect.size.x > 0.0 && rect.size.y > 0.0 {
                        found = Rect {
                            pos: DVec2 {
                                x: rect.pos.x + scroll.x,
                                y: rect.pos.y + scroll.y,
                            },
                            size: rect.size,
                        };
                        if i == slot {
                            origin = rect.pos;
                        }
                        break;
                    }
                }
                rects.push(found);
            }
            *floor_area_drag().lock().unwrap() = Some(FloorAreaDrag {
                slot,
                start: abs,
                last: abs,
                origin,
                rects,
                active: false,
                hover: Some(slot),
                finger,
            });
        }
    }

    fn floor_area_drag_move(&mut self, cx: &mut Cx, abs: DVec2, finger: Option<u64>) -> bool {
        let mut repaint = false;
        let mut active = false;
        let mut ghost: Option<(bool, String, DVec2)> = None;
        {
            let mut guard = floor_area_drag().lock().unwrap();
            if let Some(d) = guard.as_mut() {
                if d.finger != finger {
                    return false;
                }
                let was_active = d.active;
                if !d.active && (abs - d.start).length() > 10.0 {
                    d.active = true;
                }
                if d.active {
                    active = true;
                    d.last = abs;
                    if !was_active {
                        *floor_area_autoscroll_frame().lock().unwrap() =
                            Some(cx.new_next_frame());
                    }
                    let hover = self.floor_area_drop_slot(cx, d, abs);
                    if hover != d.hover {
                        d.hover = hover;
                        repaint = true;
                    }
                    let label = {
                        let names = self.floor_area_tab_names();
                        names.get(d.slot).cloned().unwrap_or_default()
                    };
                    let show = if label.is_empty() {
                        app_state().lock().unwrap().t("tables")
                    } else {
                        label
                    };
                    ghost = Some((!was_active, show, d.origin + (abs - d.start)));
                }
            }
        }
        if active {
            cx.set_cursor(MouseCursor::Grabbing);
        }
        if let Some((first, label, pos)) = ghost {
            if first {
                self.show_floor_area_ghost(cx, &label, pos);
            } else {
                self.place_nav_ghost(cx, pos);
            }
        }
        if repaint {
            self.paint_floor_area_tabs(cx);
        }
        active
    }

    fn floor_area_drag_release(&mut self, cx: &mut Cx, abs: DVec2, finger: Option<u64>) -> bool {
        let taken = {
            let mut guard = floor_area_drag().lock().unwrap();
            match guard.as_ref() {
                Some(d) if d.finger == finger => guard.take(),
                _ => None,
            }
        };
        if let Some(mut d) = taken {
            self.hide_nav_ghost(cx);
            if d.active {
                let drop_at = if abs.x != 0.0 || abs.y != 0.0 {
                    abs
                } else {
                    d.last
                };
                d.hover = self.floor_area_drop_slot(cx, &d, drop_at);
                cx.set_cursor(if d.hover.is_some() {
                    MouseCursor::Hand
                } else {
                    MouseCursor::Default
                });
                let swapped = match d.hover {
                    Some(target) if target != d.slot => {
                        let mut names = self.floor_area_tab_names();
                        if d.slot < names.len() && target < names.len() {
                            names.swap(d.slot, target);
                            let mut st = app_state().lock().unwrap();
                            st.floor_area_order = names.clone();
                            if let Some(store) = st.store.as_ref() {
                                let _ = store.set_floor_area_order_csv(&floor_area_order_csv(&names));
                            }
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                };
                if swapped {
                    self.set_status(cx, "Area order saved");
                }
                self.sync_chrome(cx);
                return true;
            }
        }
        false
    }

    /// Floor area tabs: tap selects; press + move swaps (persists order).
    fn pointer_floor_area_drag(&mut self, cx: &mut Cx, event: &Event) -> bool {
        enum Phase {
            Press(DVec2, Option<u64>),
            Move(DVec2, Option<u64>),
            Release(DVec2, Option<u64>),
        }
        let phases: Vec<Phase> = match event {
            Event::MouseDown(e) if e.button.is_primary() => {
                vec![Phase::Press(e.abs, None)]
            }
            Event::MouseMove(e) => vec![Phase::Move(e.abs, None)],
            Event::MouseUp(e) if e.button.is_primary() => {
                vec![Phase::Release(e.abs, None)]
            }
            Event::TouchUpdate(e) => {
                let mut out = Vec::new();
                for t in &e.touches {
                    match t.state {
                        TouchState::Start => out.push(Phase::Press(t.abs, Some(t.uid))),
                        TouchState::Move | TouchState::Stable => {
                            out.push(Phase::Move(t.abs, Some(t.uid)))
                        }
                        TouchState::Stop => out.push(Phase::Release(t.abs, Some(t.uid))),
                    }
                }
                out
            }
            _ => return false,
        };
        let mut consumed = false;
        for phase in phases {
            match phase {
                Phase::Press(abs, finger) => {
                    self.floor_area_drag_press(cx, abs, finger);
                }
                Phase::Move(abs, finger) => {
                    if self.floor_area_drag_move(cx, abs, finger) {
                        consumed = true;
                    }
                }
                Phase::Release(abs, finger) => {
                    if self.floor_area_drag_release(cx, abs, finger) {
                        consumed = true;
                    }
                }
            }
        }
        consumed
    }

    fn floor_area_drag_autoscroll(&mut self, cx: &mut Cx) {
        let last = {
            let guard = floor_area_drag().lock().unwrap();
            match guard.as_ref() {
                Some(d) if d.active => d.last,
                _ => return,
            }
        };
        *floor_area_autoscroll_frame().lock().unwrap() = Some(cx.new_next_frame());
        let view = self.ui.view(cx, ids!(floor_area_strip.tabs));
        let rect = view.area().rect(cx);
        if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
            return;
        }
        const ZONE: f64 = 56.0;
        let near_start = (ZONE - (last.x - rect.pos.x)).clamp(0.0, ZONE);
        let near_end = (ZONE - (rect.pos.x + rect.size.x - last.x)).clamp(0.0, ZONE);
        let step = |depth: f64| {
            if depth > 0.0 {
                2.0 + depth / ZONE * 10.0
            } else {
                0.0
            }
        };
        let delta = step(near_end) - step(near_start);
        if delta == 0.0 {
            return;
        }
        let cur = view.get_scroll_pos();
        let total = view.get_scroll_view_total();
        let visible = view.get_scroll_view_visible();
        let next_x = (cur.x + delta).clamp(0.0, (total.x - visible.x).max(0.0));
        if (next_x - cur.x).abs() < 0.5 {
            return;
        }
        view.set_scroll_pos(cx, dvec2(next_x, cur.y));
        let mut repaint = false;
        {
            let mut guard = floor_area_drag().lock().unwrap();
            if let Some(d) = guard.as_mut() {
                let hover = self.floor_area_drop_slot(cx, d, d.last);
                if hover != d.hover {
                    d.hover = hover;
                    repaint = true;
                }
            }
        }
        if repaint {
            self.paint_floor_area_tabs(cx);
        }
    }

    fn virtual_printer_slot_at(&mut self, cx: &mut Cx, abs: DVec2) -> Option<usize> {
        let n = {
            let st = app_state().lock().unwrap();
            st.printer_draft.virtual_printers.len()
        };
        if n == 0 {
            return None;
        }
        let list = self
            .ui
            .widget(cx, ids!(route_assigned_list))
            .portal_list(cx, ids!(list));
        for i in 0..n {
            let item = list.item(cx, i, id!(Line));
            let rect = item.view(cx, ids!(row)).area().rect(cx);
            if rect.size.x > 0.0 && rect.size.y > 0.0 && rect.contains(abs) {
                return Some(i);
            }
        }
        None
    }

    /// Settings → Printers: tap a virtual-printer row to edit it. The rows
    /// are display text, so the tap is read from the pointer: a press and a
    /// release on the same row, less than a tap's travel apart (mouse or
    /// finger). A scroll that ends over a row is not a tap.
    fn pointer_route_printer_drag(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let (abs, is_release) = match event {
            Event::MouseDown(e) if e.button.is_primary() => (e.abs, false),
            Event::MouseUp(e) if e.button.is_primary() => (e.abs, true),
            Event::TouchUpdate(e) => {
                let mut hit = None;
                for t in &e.touches {
                    match t.state {
                        TouchState::Start => hit = Some((t.abs, false)),
                        TouchState::Stop => hit = Some((t.abs, true)),
                        _ => {}
                    }
                }
                match hit {
                    Some(h) => h,
                    None => return false,
                }
            }
            _ => return false,
        };
        let on_panel = app_state().lock().unwrap().screen == Screen::Settings
            && self.ui.view(cx, ids!(settings_panel_printers)).visible();
        if !on_panel {
            *vp_row_press().lock().unwrap() = None;
            return false;
        }
        let at = self.virtual_printer_slot_at(cx, abs);
        if !is_release {
            *vp_row_press().lock().unwrap() = at.map(|slot| (abs, slot));
            return false;
        }
        let pressed = vp_row_press().lock().unwrap().take();
        let slot = match (pressed, at) {
            (Some((from, s0)), Some(s1)) if s0 == s1 && (abs - from).length() < 24.0 => s1,
            _ => return false,
        };
        let msg = {
            let mut st = app_state().lock().unwrap();
            let loaded = st.printer_draft.virtual_printers.get(slot).map(|v| {
                (v.id.clone(), v.name.clone(), v.printer_id.clone(), v.values())
            });
            let Some((id, name, pid, vals)) = loaded else {
                return false;
            };
            st.virtual_printer_sel = Some(id);
            st.printer_selected_id = Some(pid);
            st.printer_vp_landscape = vals.landscape;
            st.printer_vp_em = vals.em;
            st.printer_vp_line = vals.line;
            st.printer_vp_side = vals.side;
            st.printer_vp_delivery = vals.delivery;
            st.printer_vp_paper_width_mm = vals.paper_width_mm;
            st.t("virtual_printer_selected").replace("{name}", &name)
        };
        self.set_status(cx, msg);
        self.paint_printers_panel(cx);
        true
    }

}

/// Where a press on a virtual-printer row began (position, row), cleared on
/// release.
fn vp_row_press() -> &'static Mutex<Option<(DVec2, usize)>> {
    static CELL: Mutex<Option<(DVec2, usize)>> = Mutex::new(None);
    &CELL
}
