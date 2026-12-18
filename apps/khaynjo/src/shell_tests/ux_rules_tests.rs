#[cfg(test)]
mod ux_rules_tests {
    use super::*;

    /// No explanations in the layout (owner, 2026-11-13 and again 2026-11-14:
    /// "use the toolbar ℹ … avoid clustering texts"). A label's literal text
    /// is a title, a value or a short state — never a paragraph or an
    /// instruction; those go in the heading's InfoHelp `tip:`. 60+ characters
    /// in a WrapLabel / Label body fails here; DESIGN.md "Explanations live
    /// in ℹ" has the rule, `scripts/ui-text-inventory.sh` the visible check.
    #[test]
    fn layout_labels_carry_no_explanations() {
        const LONGEST: usize = 60;
        let ui = include_str!("../ui_script.rs");
        let mut long = Vec::new();
        let mut rest = ui;
        while let Some(i) = rest.find(" := ") {
            let after = &rest[i + 4..];
            let is_label = after.starts_with("WrapLabel{") || after.starts_with("Label{");
            let id_start = rest[..i].rfind(char::is_whitespace).map_or(0, |j| j + 1);
            let id = &rest[id_start..i];
            if is_label {
                let block = &after[..after.find("\n}").or_else(|| after.find('}')).unwrap_or(after.len())];
                for key in ["body: \"", "text: \""] {
                    if let Some(k) = block.find(key) {
                        let lit = &block[k + key.len()..];
                        let end = lit.find('"').unwrap_or(lit.len());
                        if lit[..end].chars().count() >= LONGEST {
                            long.push(format!("{id}: {}", &lit[..end]));
                        }
                    }
                }
            }
            rest = &rest[i + 4..];
        }
        assert!(long.is_empty(), "inline explanations (make them ℹ tips): {long:#?}");
    }

    fn part(method: PayMethod, amount: &str) -> PayPart {
        PayPart { method, amount: amount.into() }
    }

    /// Change table must not seat/move the previous ticket onto the new one.
    #[test]
    fn change_table_opens_only_first_choose_seats_cart() {
        assert!(pick_seats_desk_cart(None), "first Choose a table seats desk cart");
        assert!(
            !pick_seats_desk_cart(Some("table-a")),
            "Change table must not drag lines onto the picked table"
        );
    }

    #[test]
    fn one_blank_way_takes_the_rest_and_same_ways_merge() {
        let parts = [part(PayMethod::Cash, "300"), part(PayMethod::Upi, ""), part(PayMethod::Cash, "50")];
        let got = settle_pay_parts(50_000, &parts, "INR").unwrap();
        assert_eq!(got, vec![(PayMethod::Cash, 35_000), (PayMethod::Upi, 15_000)]);
    }

    #[test]
    fn ways_must_add_up_and_only_one_may_be_blank() {
        assert!(settle_pay_parts(50_000, &[part(PayMethod::Cash, "100"), part(PayMethod::Card, "100")], "INR").is_err());
        assert!(settle_pay_parts(50_000, &[part(PayMethod::Cash, ""), part(PayMethod::Card, "")], "INR").is_err());
        assert_eq!(
            settle_pay_parts(50_000, &[part(PayMethod::Bank, "")], "INR").unwrap(),
            vec![(PayMethod::Bank, 50_000)]
        );
    }

    #[test]
    fn a_report_reads_as_headings_rows_and_lines() {
        let rows = parse_report(
            "Rajdhani — day close\nSales: 1\nRevenue ₹120.00\nPeriod 2026-10-24 → 2026-10-24\n\nTop items\n  Masala Dosa · 1 · ₹120.00\n-----",
        );
        assert_eq!(
            rows,
            vec![
                ReportRow::Head("Rajdhani — day close".into()),
                ReportRow::Kv("Sales".into(), "1".into()),
                ReportRow::Kv("Revenue".into(), "₹120.00".into()),
                ReportRow::Line("Period 2026-10-24 → 2026-10-24".into()),
                ReportRow::Gap,
                ReportRow::Head("Top items".into()),
                ReportRow::Sub("Masala Dosa · 1 · ₹120.00".into()),
            ]
        );
    }

    /// Bug 8a: closed cart pitch and open-details extra stay separate — a
    /// stale open index or an open-tall sample must not reserve cream above
    /// Kitchen, and the closed max stays below the open seed.
    #[test]
    fn cart_open_extra_not_reserved_when_closed_or_stale() {
        const {
            assert!(CART_CLOSED_ROW_SEED <= CART_CLOSED_ROW_MAX);
            assert!(
                CART_CLOSED_ROW_MAX < 320.0,
                "closed max must stay below the open-details seed"
            );
        }
        assert_eq!(cart_open_extra_reserved(None, 3, 320.0), 0.0);
        assert_eq!(cart_open_extra_reserved(Some(0), 3, 320.0), 320.0);
        assert_eq!(
            cart_open_extra_reserved(Some(9), 3, 320.0),
            0.0,
            "stale index past cart length"
        );
        assert_eq!(
            cart_closed_pitch_from_sample(460.0, 280.0),
            CART_CLOSED_ROW_SEED,
            "open-tall sample snaps to seed, never stays as closed pitch"
        );
        assert_eq!(
            cart_closed_pitch_from_sample(150.0, 140.0),
            150.0.clamp(CART_CLOSED_ROW_MIN, CART_CLOSED_ROW_MAX)
        );
    }

    /// Print `\t` columns (bill Item|Qty|Price|Amount) become real Cols rows —
    /// never a Line that paints tofu tabs or misaligned monospace.
    #[test]
    fn bill_tab_columns_become_report_cols() {
        let rows = parse_report(
            "08/11/2026 08:30\tTable: T1\nItem\tQty.\tPrice\tAmount\nથાળી\t2\t₹350.00\t₹700.00\n",
        );
        assert_eq!(
            rows,
            vec![
                ReportRow::Cols(vec!["08/11/2026 08:30".into(), "Table: T1".into()]),
                ReportRow::Cols(vec![
                    "Item".into(),
                    "Qty.".into(),
                    "Price".into(),
                    "Amount".into()
                ]),
                ReportRow::Cols(vec![
                    "થાળી".into(),
                    "2".into(),
                    "₹350.00".into(),
                    "₹700.00".into()
                ]),
            ]
        );
    }

    /// Settings → Units: each family under its own heading from smallest to
    /// largest (a shop's own unit among them), unlinked units apart, and
    /// one conversions row per unit they start from.
    #[test]
    fn units_list_by_family_not_one_paragraph() {
        let home = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-units-{}", new_id()));
        std::fs::create_dir_all(&home).unwrap();
        let store = Store::open_path(&home.join("books.sqlite3")).unwrap();
        store.add_unit("bag", "Bag").unwrap();
        store.add_unit_conversion("bag", "kg", 25_000).unwrap();
        store.add_unit("tray", "Tray").unwrap();
        let t = |k: &str| match k {
            "unit_picker_on" => "On".into(),
            "unit_picker_off" => "Off".into(),
            _ => k.into(),
        };
        let rows = units_report_rows(&store, t);
        let heads: Vec<&str> = rows
            .iter()
            .filter_map(|r| match r {
                ReportRow::Head(h) => Some(h.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            heads,
            [
                "Weight (kg)",
                "Length (cm)",
                "Volume (ml)",
                "Count (pc)",
                "Not linked to a standard unit yet",
                "Conversions (1 from = factor to)",
            ]
        );
        // Picker state carries its dot (● On / ○ Off) since c98d4c2.
        let weight: Vec<&ReportRow> = rows.iter().skip(1).take_while(|r| !matches!(r, ReportRow::Head(_))).collect();
        assert_eq!(
            weight.first(),
            Some(&&ReportRow::Kv("g — Gram · 1 g = 0.001 kg".into(), "● On".into()))
        );
        let kg = weight
            .iter()
            .position(|r| **r == ReportRow::Kv("kg — Kilogram · base unit".into(), "● On".into()))
            .unwrap();
        assert_eq!(
            *weight[kg + 1],
            ReportRow::Kv("bag — Bag (custom) · 1 bag = 25 kg".into(), "● On".into())
        );
        assert!(rows.contains(&ReportRow::Kv("tray — Tray (custom)".into(), "● On".into())));
        assert!(rows.contains(&ReportRow::Line("1 bag = 25 kg".into())));
        let _ = std::fs::remove_dir_all(home);
    }

    /// Run-on figure lines split into rows; section titles and the words
    /// over figures become headings; a closing sentence stays a line.
    #[test]
    fn report_figures_never_run_on() {
        let rows = parse_report(
            "Cash ₹120.00 · UPI ₹0.00 · Card ₹5.00\nExpenses ₹50.00 (2)\n\nParty outstanding (aging)\nNo balances.\n\nAssets\nBank ₹0.00\nRavi · Customer · ₹500.00 · 3d · current\n\nNo day close recorded yet.",
        );
        assert_eq!(
            rows,
            vec![
                ReportRow::Kv("Cash".into(), "₹120.00".into()),
                ReportRow::Kv("UPI".into(), "₹0.00".into()),
                ReportRow::Kv("Card".into(), "₹5.00".into()),
                ReportRow::Kv("Expenses".into(), "₹50.00 (2)".into()),
                ReportRow::Gap,
                ReportRow::Head("Party outstanding (aging)".into()),
                ReportRow::Line("No balances.".into()),
                ReportRow::Gap,
                ReportRow::Head("Assets".into()),
                ReportRow::Kv("Bank".into(), "₹0.00".into()),
                ReportRow::Line("Ravi · Customer · ₹500.00 · 3d · current".into()),
                ReportRow::Gap,
                ReportRow::Line("No day close recorded yet.".into()),
            ]
        );
    }

    /// Kitchen Live card: cooks need one dish per line, not a · run-on that
    /// truncates mid-name (cancel slips and long KOTs).
    #[test]
    fn kitchen_card_body_one_dish_per_line() {
        let cancel = kitchen_card_body(
            "T1 · CANCEL x1 ચીકન ટંગડી · x1 ચીકન 65 · x1 મટન B.B.Q. — already cooked",
        );
        assert!(
            cancel.starts_with("T1\n"),
            "table on its own line: {cancel:?}"
        );
        assert!(
            cancel.contains("CANCEL  ×1  ચીકન ટંગડી"),
            "cancel item: {cancel:?}"
        );
        assert!(
            cancel.contains("\n×1  ચીકન 65\n"),
            "next item on its own line: {cancel:?}"
        );
        assert!(
            cancel.ends_with("already cooked"),
            "reason kept: {cancel:?}"
        );
        let cook = kitchen_card_body("[Tandoor] 2×Butter Naan, 1×Dal Fry");
        assert_eq!(cook, "[Tandoor]\n×2  Butter Naan\n×1  Dal Fry");
    }

    /// With amounts hidden, a Close day row still says how many bills it
    /// counts, in every language: only the money is masked. A count written
    /// like a price (`angu-3`) would be masked with it.
    #[test]
    fn hidden_amounts_keep_the_close_day_bill_counts() {
        for lang in locale::LANGUAGES.iter().map(|l| l.code) {
            for (section, row, count) in [
                ("By order type", "Dine-in · 3 bills · ₹1,200.00", "3"),
                ("By staff", "Counter · 1 bill · ₹100.00", "1"),
            ] {
                let read = locale::report_sub_row(lang, section, row);
                let shown = mask_money_tokens(&read);
                assert!(shown.contains(count), "{lang}: the bill count is masked: {read:?} → {shown:?}");
                assert!(!shown.contains("00"), "{lang}: the money shows: {read:?} → {shown:?}");
            }
        }
    }

    /// A direction mark is not money. Right-to-left packs start a phrase
    /// with RLM, and with amounts hidden Urdu's `\u{200F}3 بل` ("3 bills")
    /// showed as `●● بل`: the mark passed for a currency sign. A mark after
    /// a figure had the opposite effect: the figure stayed visible.
    #[test]
    fn direction_marks_are_not_money() {
        assert!(!looks_like_money_value("\u{200F}3"));
        assert!(looks_like_money_value("\u{200F}₹1,200.00"));
        assert!(looks_like_money_value("₹1,200.00\u{200F}"));
        assert_eq!(
            mask_money_tokens("\u{200F}3 بل · ₹1,200.00\u{200F}"),
            "\u{200F}3 بل · ●●●●●●●●●\u{200F}"
        );
    }

    /// The Kitchen card reads tickets exactly as the store writes them. A
    /// table's ticket is `D1 · [Tandoor] 2× Butter Naan, 1× Paneer Tikka
    /// (less spicy, no onion) [allergen: nuts, dairy]`: the card showed "D1"
    /// and then every dish on one line with a mangled count, because it
    /// split on " · " only. A cancelled "Mexican Rice" read "×1 Me  ican
    /// Rice": the x in the dish's name was taken for the count's mark.
    #[test]
    fn kitchen_card_reads_tickets_as_the_store_writes_them() {
        let path = kumkaj_khaynjo::test_dirs::run_root()
            .join(format!("khaynjo-kitchen-card-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        store.set_venue_mode(VenueMode::Restaurant).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let tandoor = store.add_station("Tandoor").unwrap();
        let mut naan = Product::new_basic(new_id(), "Butter Naan", Money::from_rupees(40));
        naan.station_id = tandoor.id.clone();
        let mut tikka = Product::new_basic(new_id(), "Paneer Tikka", Money::from_rupees(220));
        tikka.station_id = tandoor.id.clone();
        tikka.allergens = "nuts, dairy".into();
        let rice = Product::new_basic(new_id(), "Mexican Rice", Money::from_rupees(150));
        for p in [&naan, &tikka, &rice] {
            store.upsert_product(p).unwrap();
        }
        let d1 = store.add_table_in_area("D1", "Dine In").unwrap();
        let mut cart = Cart::default();
        for p in [&naan, &naan, &tikka, &rice] {
            cart.add_or_bump(p);
        }
        for line in &mut cart.lines {
            if line.name != "Mexican Rice" {
                line.station_id = tandoor.id.clone();
            }
            if line.name == "Paneer Tikka" {
                line.note = "less spicy, no onion".into();
            }
        }
        store.send_kot(&cart.to_kot_draft().unwrap(), Some(&d1.id), &owner).unwrap();
        let card = |pick: &dyn Fn(&domain::KotTicket) -> bool| {
            let kots = store.list_open_kots().unwrap();
            let kot = kots.iter().find(|k| pick(k)).expect("ticket on the Kitchen screen");
            kitchen_card_body(&kot.summary)
        };
        assert_eq!(
            card(&|k| !k.is_cancel() && k.summary.contains("[Tandoor]")),
            "D1\n[Tandoor]\n×2  Butter Naan\n×1  Paneer Tikka (less spicy, no onion) [allergen: nuts, dairy]"
        );
        assert_eq!(
            card(&|k| !k.is_cancel() && !k.summary.contains("[Tandoor]")),
            "D1\n×1  Mexican Rice"
        );

        let order = store.running_order(&d1.id).unwrap().unwrap();
        let line_id = |name: &str| order.live_lines().find(|l| l.name == name).unwrap().id.clone();
        store
            .cancel_running_line(&line_id("Mexican Rice"), None, "guest left", false, &owner, None)
            .unwrap();
        assert_eq!(
            card(&|k| k.is_cancel()),
            "D1\nCANCEL  ×1  Mexican Rice\nguest left"
        );
        store
            .cancel_running_lines_batch(
                &[line_id("Butter Naan"), line_id("Paneer Tikka")],
                "out of stock",
                false,
                &owner,
                None,
            )
            .unwrap();
        assert_eq!(
            card(&|k| k.is_cancel() && k.summary.contains("Naan")),
            "D1\nCANCEL  ×2  Butter Naan\n×1  Paneer Tikka (less spicy, no onion)\nout of stock"
        );
        drop(store);
        let _ = std::fs::remove_file(&path);
    }

    /// Kitchen: the whole ticket card advances like its button. Without a
    /// cursor the View never hears the finger, so match_event's card tap
    /// was dead code and only the small button worked.
    #[test]
    fn kitchen_card_is_one_tap_target() {
        let ui = include_str!("../ui_script.rs");
        let card = ui
            .split("let KotCard = View{")
            .nth(1)
            .and_then(|s| s.split("bg_ok :=").next())
            .unwrap_or("");
        assert!(card.contains("cursor: MouseCursor.Hand"), "KotCard needs a cursor to take the tap");
        let handler = include_str!("../app/match_event.rs");
        let tap = handler
            .split("Kitchen: advance a ticket")
            .nth(1)
            .and_then(|s| s.split("table_range_add").next())
            .unwrap_or("");
        assert!(
            tap.contains("ids!(kotcard))") && tap.contains(".finger_up(actions)"),
            "card tap is read"
        );
        assert!(tap.contains("finger_up_is_tap"), "a scroll drag is not a tap");
        assert!(tap.contains("advance_kot_from"), "the tap only leaves the state it showed");
    }

    /// A new shop's first minutes speak its language: the statuses after
    /// the Owner PIN, on Start fresh and on Done come from the packs. They
    /// were English literals until 2026-12-17 ("fresh_selected" was even
    /// translated in every pack and never shown).
    #[test]
    fn first_run_statuses_come_from_the_packs() {
        let events = include_str!("../app/match_event.rs");
        let owner = include_str!("../app/impl_06.rs");
        let st = AppState::boot();
        for (src, key) in [(events, "fresh_selected"), (events, "shop_ready"), (owner, "owner_ready")] {
            assert!(src.contains(&format!("st.status = st.t(\"{key}\");")), "{key} is not shown from the packs");
            assert_ne!(st.t(key), key, "{key} has no English text");
        }
        for literal in ["\"Fresh selected —", "\"Shop ready —", "\"Owner ready —"] {
            assert!(!events.contains(literal) && !owner.contains(literal), "{literal} is English-only");
        }
    }

    /// The window is the app's own from the first start: the task bar,
    /// Alt-Tab and the drawn caption read `APP_LABEL`. A fresh Linux install
    /// (2026-12-17) showed the old monorepo's "Kumkaj", because only the
    /// saved-size path of `restore_window_geom` renamed the window.
    #[test]
    fn the_window_is_named_after_the_app_from_the_first_start() {
        assert!(store::APP_LABEL.starts_with("Khaynjo"), "label {}", store::APP_LABEL);
        let ui = include_str!("../ui_script.rs");
        let window = ui
            .split("main_window := Window{")
            .nth(1)
            .and_then(|s| s.split("body +: {").next())
            .unwrap_or("");
        assert!(window.contains("window.title: \"Khaynjo\""), "the DSL default is the app's name");
        assert!(!window.contains("\"Kumkaj\""), "no Kumkaj title or caption");
        let geom = include_str!("../app/impl_05.rs");
        let restore = geom
            .split("fn restore_window_geom")
            .nth(1)
            .and_then(|s| s.split("fn apply_pending_window_geom_after_create").next())
            .unwrap_or("");
        let named = restore
            .find("set_title(cx, store::APP_LABEL)")
            .expect("startup names the window after the app");
        let first_return = restore.find("return;").unwrap_or(usize::MAX);
        assert!(named < first_return, "named before any early return: a first start has no saved size");
        let startup = include_str!("../app/main_impl.rs");
        let on_start = startup.split("if matches!(event, Event::Startup)").nth(1).unwrap_or("");
        assert!(on_start.contains("self.restore_window_geom(cx)"), "runs at Startup");
    }

    /// Status lines and toasts show in the person's language, and their
    /// colour comes from the English they were written in: a Hindi "wrong
    /// PIN" stays red, so it still shows on the locked screen (an Info toast
    /// does not), and the PIN keypad still clears it on the next digit.
    #[test]
    fn toasts_read_in_the_persons_language_and_keep_their_colour() {
        let shell = include_str!("../app/impl_01.rs");
        let set_status = shell
            .split("fn set_status(")
            .nth(1)
            .and_then(|rest| rest.split("\n    fn ").next())
            .expect("set_status");
        assert!(set_status.contains("let shown = app_shown(&msg);"), "translated on its way to the screen");
        assert!(set_status.contains("self.show_shown(cx, shown);"), "shown by show_shown");
        assert!(!set_status.contains("classify(&msg)"));
        // A message already read into the person's language (a refused
        // extra-till request) goes straight to show_shown: the colour is
        // set there, for both ways in.
        let show_shown = shell
            .split("fn show_shown(")
            .nth(1)
            .and_then(|rest| rest.split("\n    fn ").next())
            .expect("show_shown");
        assert!(show_shown.contains("snack::classify(&shown.english)"), "coloured by its English");
        assert!(!show_shown.contains("classify(&shown.text)"), "never by the translated words");
        let snackbar = shell.split("fn paint_app_snackbar(").nth(1).expect("paint_app_snackbar");
        assert!(
            snackbar.contains("snack::wants_find_printers(&st.shown(&text).english)"),
            "Find printers on a translated no-printer warning too"
        );
        let events = include_str!("../app/match_event.rs");
        assert!(events.contains("let said = st.shown(&st.status).english;"), "keypad clears a PIN complaint in any language");

        let shown = locale::shown_message("hi", "Wrong Owner PIN — 2 tries left");
        assert_ne!(shown.text, shown.english, "shown in Hindi");
        assert_eq!(snack::classify(&shown.english), SnackKind::Error);
        assert_eq!(snack::classify(&locale::shown_message("hi", &shown.text).english), SnackKind::Error);
    }

    /// Send KOT on the shop device: the line names the kitchens (no
    /// programmer "KOT(s)"), and a paper failure stays red in every language —
    /// the kind is set in code, not guessed from English words.
    #[test]
    fn kot_send_outcome_names_kitchens_and_keeps_paper_failures_red() {
        let en = |k: &str| locale::t("en", k);
        let (kind, msg) = kot_sent_status(&en, "Hot kitchen, Bar", true, None);
        assert_eq!(kind, SnackKind::Success);
        assert_eq!(msg, "KOT sent to Hot kitchen, Bar — printing");
        let (kind, msg) = kot_sent_status(&en, "Hot kitchen", true, Some("printer offline"));
        assert_eq!(kind, SnackKind::Error);
        assert!(msg.contains("printer offline") && msg.contains("Tell the kitchen"), "{msg}");
        let (kind, msg) = kot_sent_status(&en, "Hot kitchen", false, None);
        assert_eq!((kind, msg.as_str()), (SnackKind::Success, "KOT sent to Hot kitchen"));
        assert!(!msg.contains("KOT(s)"));

        let gu = |k: &str| locale::t("gu", k);
        let (kind, msg) = kot_sent_status(&gu, "Hot", true, Some("offline"));
        assert_eq!(kind, SnackKind::Error, "{msg}");
        assert!(!msg.contains("NOT printed") && msg.contains("Hot") && msg.contains("offline"), "{msg}");
        let (kind, msg) = kot_sent_status(&gu, "Hot", true, None);
        assert_eq!(kind, SnackKind::Success);
        assert_ne!(
            snack::classify(&msg),
            SnackKind::Success,
            "guessing from English words would not colour a Gujarati line: {msg}"
        );
    }

    /// Empty states are a short fact (owner, 2026-11-14): no instructions —
    /// the ℹ explains and the button beside it acts — and never a screen
    /// name a waiter cannot find on the rail ("Ordering screen", "Menu &
    /// items").
    #[test]
    fn empty_states_name_the_rail_screens() {
        for key in ["kitchen_empty", "empty_catalog"] {
            let text = locale::t("en", key);
            assert!(!text.contains("Ordering") && !text.contains("Menu & items"), "{text}");
            assert!(
                !text.contains("Open ") && !text.contains("Tap ") && !text.contains(" then ") && text.chars().count() <= 40,
                "instructions in an empty state: {text}"
            );
        }
        assert_eq!(locale::t("en", "nav_items"), "Menu");
        assert_eq!(locale::t("en", "sell"), "Order");
    }

    /// Settings → Areas · stations · tax rates shows names, never ids, and
    /// every row keeps its toggle target (keys line up index for index).
    #[test]
    fn sibling_pickers_show_names_and_keep_their_targets() {
        let path = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-pickers-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        store.add_station("Tandoor").unwrap();
        let rows = sibling_pickers_rows(&store, |k| locale::t("en", k));
        let keys = sibling_picker_keys(&store);
        assert_eq!(rows.len(), keys.len());
        for (row, key) in rows.iter().zip(&keys) {
            match (row, key) {
                (ReportRow::Head(_), None) => {}
                (ReportRow::Kv(name, _), Some(key)) => {
                    assert!(!name.contains(':'), "id leaked into the row: {name}");
                    assert!(
                        key.starts_with("area:") || key.starts_with("station:") || key.starts_with("tax:"),
                        "{key}"
                    );
                }
                _ => panic!("row / key mismatch"),
            }
        }
        assert!(rows.iter().any(|r| matches!(r, ReportRow::Kv(n, _) if n == "Tandoor")));
        drop(store);
        let _ = std::fs::remove_file(path);
    }

    /// Report lists whose rows are tapped (match_event: `ids!(row)` finger_up)
    /// must be `tappable` — the row View hears the finger only with a cursor;
    /// these taps were dead before (same class as the KotCard card tap).
    #[test]
    fn tapped_report_lists_are_tappable() {
        let ui = include_str!("../ui_script.rs");
        for id in ["sibling_pickers_label", "units_label"] {
            let decl = ui
                .split(&format!("{id} := mod.widgets.ReportText{{"))
                .nth(1)
                .and_then(|s| s.split('}').next())
                .unwrap_or("");
            assert!(decl.contains("tappable: true"), "{id} rows are tapped — set tappable: true");
        }
    }

    /// Settings → Printers is Find + the saved printers, nothing else (owner,
    /// 2026-11-13): no per-printer send-method chips, no test-page picker or
    /// button, no "(none yet — tap Find)" placeholder, no idle "Tap Find…" line.
    #[test]
    fn printers_screen_is_find_and_the_list_only() {
        let ui = include_str!("../ui_script.rs");
        for decl in [
            "printers_delivery_list := mod.widgets.PrinterDeliveryList{visible: false}",
            "printers_test_dd := ComboFace{text: \"Printers for a test page\" visible: false}",
            "printers_pool_label := mod.widgets.ReportText{visible: false}",
        ] {
            assert!(ui.contains(decl), "missing: {decl}");
        }
        let test_btn = ui
            .split("print_test_btn := ")
            .next()
            .and_then(|s| s.rsplit("ActionStack{").next())
            .unwrap_or("");
        assert!(test_btn.contains("visible: false"), "Print a test page must stay hidden");
        let paint = include_str!("../app/impl_03.rs");
        assert!(paint.contains("ids!(printers_test_dd)).set_visible(cx, false)"));
        assert!(paint.contains("ids!(print_test_btn)).set_visible(cx, false)"));
        let empty = print_share::DevicePrinters::default();
        assert!(printers_pool_rows(&empty, None, |k| locale::t("en", k)).is_empty());
    }

    /// A label/value row whose value is too wide for the row goes label
    /// above, value under it — Makepad has no flex-shrink, so the value kept
    /// its width and the label wrapped one letter per line (Moklanjo "Where
    /// things print" at 420 px, 2026-11-17). An amount beside its label
    /// stays where it was. DEV.md bug 7j.
    #[test]
    fn label_value_rows_stack_when_the_value_is_wide() {
        // A phone card is about 315 px wide inside its padding.
        assert!(kv_stacks(315.0, 330.0), "a value wider than the row");
        assert!(kv_stacks(315.0, 230.0), "a value that leaves the label under 96 px");
        assert!(!kv_stacks(315.0, 120.0), "an amount beside its label");
        assert!(!kv_stacks(1200.0, 330.0), "the same value on a desk");
        assert!(!kv_stacks(315.0, 0.0), "a value not measured yet");
        assert!(!kv_stacks(0.0, 330.0), "a row not measured yet");
        let ui = include_str!("../ui_script.rs");
        for face in ["KvStack := View{", "KvStackRtl := View{"] {
            let at = ui.find(face).unwrap_or_else(|| panic!("{face} is missing"));
            let end = ui[at..].find("\n                Line := View{").map_or(ui.len(), |e| at + e);
            let block = &ui[at..end];
            assert!(block.contains("flow: Down"), "{face} the label sits above the value");
            let v = &block[block.find("v := WrapLabel{").unwrap_or_else(|| panic!("{face} has no value"))..];
            let v = &v[..v.find('}').unwrap_or(v.len())];
            assert!(v.contains("width: Fill"), "{face} the value wraps at the row's width");
        }
    }

    /// Drafts grid: the owner's pick wins; before any pick a phone gets two
    /// columns (three made ~100 px cards there), anything wider three.
    #[test]
    fn drafts_columns_default_to_two_on_a_phone() {
        assert_eq!(counter_drafts_column_count(0, 328.0), 2, "360 px phone, no pick yet");
        assert_eq!(counter_drafts_column_count(0, 760.0), 3, "tablet, no pick yet");
        assert_eq!(counter_drafts_column_count(0, 0.0), 3, "width not known yet");
        for pick in [2u8, 3, 4] {
            assert_eq!(counter_drafts_column_count(pick, 328.0), pick as usize, "the pick wins on a phone");
            assert_eq!(counter_drafts_column_count(pick, 1400.0), pick as usize, "and on a desk");
        }
    }

    /// Bill columns on screen: on a phone-width card the name goes on its own
    /// line and the numbers under it; from a tablet up they sit side by side.
    #[test]
    fn bill_columns_stack_on_a_phone_card() {
        assert!(cols_stack(296.0), "a 360 px phone's bill card");
        assert!(cols_stack(347.0), "a 411 px phone's bill card");
        assert!(!cols_stack(520.0), "a tablet card");
        assert!(!cols_stack(1100.0), "a desk");
        assert!(!cols_stack(0.0), "a card not measured yet");
    }

    /// FACET_DIRTY consumed on Sales/Floor/etc must drop Day book cards — not
    /// leave Money in / cash / bank at the pre-sale figure (2026-12-16).
    #[test]
    fn facet_dirty_off_books_drops_day_book_cache() {
        assert!(
            drop_facet_cache_on_dirty(Screen::Sales, FacetCache::BooksCards),
            "sale on Sales must invalidate Day book cards"
        );
        assert!(
            drop_facet_cache_on_dirty(Screen::Floor, FacetCache::BooksCards),
            "sale from Floor must invalidate Day book cards"
        );
        assert!(
            !drop_facet_cache_on_dirty(Screen::Books, FacetCache::BooksCards),
            "while on Day book, keep cards for the in-place refresh"
        );
        assert!(drop_facet_cache_on_dirty(Screen::Sales, FacetCache::OpsPanel));
        assert!(drop_facet_cache_on_dirty(Screen::Sales, FacetCache::DayCloseText));
        assert!(drop_facet_cache_on_dirty(Screen::Sales, FacetCache::ReportsText));
        assert!(drop_facet_cache_on_dirty(Screen::Sales, FacetCache::FloorOps));
        assert!(!drop_facet_cache_on_dirty(Screen::Inventory, FacetCache::OpsPanel));
        // Close day and Reports each keep only their own report: one text
        // shared by both showed Close day's report under Reports after Back.
        assert!(!drop_facet_cache_on_dirty(Screen::DayClose, FacetCache::DayCloseText));
        assert!(!drop_facet_cache_on_dirty(Screen::Reports, FacetCache::ReportsText));
        assert!(drop_facet_cache_on_dirty(Screen::Reports, FacetCache::DayCloseText));
        assert!(drop_facet_cache_on_dirty(Screen::DayClose, FacetCache::ReportsText));
        assert!(drop_facet_cache_on_dirty(Screen::Books, FacetCache::DayCloseText));
        assert!(!drop_facet_cache_on_dirty(Screen::Floor, FacetCache::FloorOps));
    }

    /// Close day, Reports and the Day book each fill their own figures. The
    /// Day book's overview once wrote over Close day's report: after a
    /// restart Close day showed "Today — books at a glance", and its Copy
    /// copied that.
    #[test]
    fn each_report_screen_keeps_its_own_report() {
        let dir = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-report-texts-{}", new_id()));
        let path = dir.join("server").join(local_servers::DB_FILENAME);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let mut st = AppState::boot();
        st.store = Some(store);
        st.set_session(Some(owner));

        st.refresh_day_close_text().unwrap();
        let close_day = st.day_close_text.clone();
        assert!(close_day.contains(" — day close ("), "{close_day}");
        st.refresh_books_overview().unwrap();
        assert!(st.books_cards.is_some(), "the Day book has its cards");
        st.books_report_kind = BooksReportKind::Today;
        st.load_books_report().unwrap();
        assert_eq!(st.day_close_text, close_day, "the Day book and Reports leave Close day's report");
        let reports = st.reports_text.clone();
        assert!(reports.starts_with("=== Today"), "{reports}");
        st.refresh_day_close_text().unwrap();
        assert_eq!(st.reports_text, reports, "Close day leaves the Reports body");
        st.store = None;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
