impl App {
    /// Send KOT: the ticket's new dishes go to their kitchens — a table's
    /// onto its running order, an order with no table marked sent on the
    /// till. Fire course with no table lets the held dishes go and comes
    /// here too.
    fn send_kot_now(&mut self, cx: &mut Cx) {
            // Send runs before the cart portal loop — commit open-line edits.
            self.commit_open_cart_line_fields(cx);
            // Station already applied via checkbox dropdown taps — no type-in
            // field to re-apply on Send.
            // Only the new lines go; what the kitchen already has stays on
            // the table's running order. A waiter's tablet sends to the
            // Server (it used to write the ticket into its own cache, which
            // the next sync erased — the kitchen never saw it).
            type KotSendExtra = Option<(Vec<String>, String, bool, bool)>;
            let kot_send = (|| -> Result<(SnackKind, String, KotSendExtra), String> {
                let mut st = app_state().lock().unwrap();
                // Send exactly what the button names. The remembered kitchen
                // goes on a dish when it is added (and when the table loads),
                // where the dropdown and this button show it — re-applying it
                // here sent "Kitchen (no station)" dishes to that kitchen's
                // printer behind the button's back (2026-11-10).
                let actor = st.actor()?;
                st.require_cart_modifiers()?;
                // Person rights: refuse send if any pending line's kitchen
                // is outside this user's allowed stations.
                {
                    let feats = actor.effective_features();
                    let products = st.products.clone();
                    for line in st.cart.lines.iter().filter(|l| !l.is_sent() && !l.hold_send) {
                        let sid = line.kitchen_station_id(&products);
                        if sid.is_empty() {
                            continue;
                        }
                        if !feats.allows_kot_station(sid) {
                            let name = st
                                .stations
                                .iter()
                                .find(|s| s.id == sid)
                                .map(|s| s.name.clone())
                                .unwrap_or_else(|| sid.to_string());
                            return Err(
                                st.t("kot_station_not_allowed")
                                    .replace("{station}", &name),
                            );
                        }
                    }
                }
                let draft = st.cart.to_kot_draft()?;
                let table_id = st.selected_table_id.clone();
                let unassigned = st.t("kot_unassigned");
                let dests = pending_kot_destinations(
                    &st.products,
                    &st.stations,
                    &st.cart.lines,
                    &unassigned,
                );
                let dest_line = format_kot_destinations(&dests);
                let kitchens = if dest_line.is_empty() {
                    st.t("kitchen")
                } else {
                    dest_line.clone()
                };
                // The kitchen new dishes go to stays the one the waiter ticked.
                // Send used to tick every station it hit and make the last of
                // them (by id) the new default, so the next dish went to a
                // kitchen nobody picked.
                if st.device_role == DeviceRole::Client {
                    let table_name = table_id.as_ref().and_then(|tid| {
                        st.tables.iter().find(|t| &t.id == tid).map(|t| t.name.clone())
                    });
                    let place = table_name.clone().unwrap_or_else(|| st.t("counter"));
                    let say = |key: &str| {
                        st.t(key)
                            .replace("{place}", &place)
                            .replace("{kitchens}", &kitchens)
                    };
                    let (job_label, job_done, queued_msg) =
                        (say("kot_job_label"), say("kot_job_reached"), say("kot_queued_shop"));
                    // Kitchen paper prints on the Server (its Settings → Printers),
                    // not from this till's local printer list.
                    let job = st.lan_job(
                        "/kot",
                        &net::RemoteKotRequest { draft, table_name, table_id: table_id.clone() },
                        job_label,
                        job_done,
                        phone::Follow::Refresh,
                        true,
                    )?;
                    if table_id.is_some() {
                        // On the table as "waiting to send" until the Server has it.
                        for line in st.cart.lines.iter_mut().filter(|l| !l.is_sent()) {
                            line.running_line_id = format!("{QUEUED_LINE}{job}");
                            line.kot_id = QUEUED_KOT.into();
                        }
                    } else {
                        // Queued until the shop device answers. `is_sent` is
                        // true so Send moves on; reprint waits for a real id.
                        st.cart.mark_new_lines_sent(QUEUED_KOT);
                        st.cart.bill_printed = false;
                    }
                    // Queued until the shop device answers — a pending state, so
                    // amber, as before (it used to be read off "shop device").
                    return Ok((SnackKind::Warn, queued_msg, None));
                }
                    let kot_ids = {
                        let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
                        store.send_kot(&draft, table_id.as_deref(), &actor)?
                    };
                    let store = st.store.as_ref().ok_or_else(|| "Storage not ready".to_string())?;
                    let auto_print = store.kot_auto_print();
                    let any_paper = kot_ids.iter().any(|id| store.kot_gets_paper(id));
                    let pending = (kot_ids.clone(), kitchens.clone(), auto_print, any_paper);
                    match &table_id {
                        // The table's order now holds them: show them as sent.
                        Some(tid) => {
                            st.refresh_after_running_order(Some(tid))?;
                        }
                        // Counter order paid after: keep the ticket to charge,
                        // but the kitchen must not be told twice at payment.
                        None => {
                            let marker = kot_ids.first().map(String::as_str).unwrap_or("counter");
                            st.cart.mark_new_lines_sent(marker);
                            // New dishes after the bill: a new bill, as on a table.
                            st.cart.bill_printed = false;
                            st.refresh_after_running_order(None)?;
                        }
                    }
                    Ok((SnackKind::Success, String::new(), Some(pending)))
            })();
            // Kitchen paper formats and spools off the `app_state` lock so the
            // UI can paint while the print worker connects.
            let result = match kot_send {
                Ok((_kind, _msg, Some((kot_ids, kitchens, auto_print, any_paper)))) => {
                    let db_path = app_state()
                        .lock()
                        .unwrap()
                        .store
                        .as_ref()
                        .map(|s| s.db_path().to_path_buf());
                    let paper = db_path.and_then(|path| {
                        Store::open_path(&path)
                            .ok()
                            .and_then(|store| net::print_sent_kots(&store, &kot_ids))
                    });
                    let st = app_state().lock().unwrap();
                    let status = kot_sent_status(
                        &|key: &str| st.t(key),
                        &kitchens,
                        auto_print && any_paper,
                        paper.as_deref(),
                    );
                    Ok(status)
                }
                Ok((kind, msg, None)) => Ok((kind, msg)),
                Err(e) => Err(e),
            };
            match result {
                Ok((SnackKind::Error, msg)) => self.show_error(cx, msg),
                Ok((SnackKind::Warn, msg)) => self.show_warn(cx, msg),
                Ok((kind, msg)) => match kind {
                    SnackKind::Error => self.show_error(cx, msg),
                    SnackKind::Warn => self.show_warn(cx, msg),
                    _ => self.show_ok(cx, msg),
                },
                Err(e) => self.set_status(cx, e),
            }
            self.schedule_deferred_till_sync(cx);
    }
}
