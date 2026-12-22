#[cfg(test)]
mod nav_order_tests {
    use super::*;

    /// The app's tests never open this machine's books or printers and
    /// never print: they once loaded the shop's printers.json through
    /// `boot` and sent real tickets to its printer on every run (2026-11-15).
    #[test]
    fn app_tests_never_reach_this_machines_printers() {
        let st = AppState::boot();
        assert!(st.data_base.is_none(), "boot opened this machine's data folder");
        assert!(st.store.is_none(), "boot opened this machine's books");
        assert_eq!(print_share::sink(), print_share::PrintSink::Capture);
        assert!(print_share::printers().printers.is_empty(), "this machine's printers loaded");
    }

    /// Unlock lands where each person last was on this device; the first
    /// time on their first item; never a fixed screen, never Lock; an item
    /// they may no longer open → their first item (owner, 2026-11-15).
    #[test]
    fn unlock_returns_each_person_to_their_last_item() {
        let path = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-last-nav-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        let cash_id = store
            .add_staff("Cash", StaffRole::Cashier, "Cashier", "1111", &owner)
            .unwrap();
        let cashier = store.list_staff().unwrap().into_iter().find(|m| m.id == cash_id).unwrap();
        // The app's default layout, whatever `boot` started with.
        let fresh = |st: &mut AppState| {
            st.nav_order = default_nav_order("en");
            st.nav_hidden = parse_nav_layout(None, None, "en").1;
            st.venue_mode = VenueMode::Restaurant;
        };
        let mut st = AppState::boot();
        fresh(&mut st);
        st.store = Some(store);
        st.session = Some(owner.clone());
        let first = first_allowed_work_tab(&st).unwrap();
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(first));
        assert_eq!(st.nav_tab_after_unlock, Some(first));
        // Another item on the bar, then a Settings section (not on the
        // bar): back there each time.
        let pick = nav_chrome_order_from(&st)
            .into_iter()
            .rfind(|t| *t != first && *t != NavTab::Lock && !nav_tab_default_hidden(*t))
            .unwrap();
        st.remember_nav_tab(Some(pick));
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(pick));
        assert_eq!(st.nav_tab_after_unlock, Some(pick));
        st.remember_nav_tab(Some(NavTab::SetPrinters));
        st.remember_nav_tab(Some(NavTab::Lock));
        assert_eq!(unlocked_home_from(&mut st), Screen::Settings);
        assert_eq!(st.nav_tab_after_unlock, Some(NavTab::SetPrinters));
        // The cashier has their own: first time their first item.
        st.session = Some(cashier.clone());
        let cash_first = first_allowed_work_tab(&st).unwrap();
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(cash_first));
        let other = nav_chrome_order_from(&st)
            .into_iter()
            .find(|t| {
                *t != cash_first
                    && *t != NavTab::Lock
                    && !nav_tab_default_hidden(*t)
                    && !nav_tab_always_visible(*t)
            })
            .unwrap();
        st.remember_nav_tab(Some(other));
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(other));
        // Taken off the bar: their first item again, not a dead end.
        st.nav_hidden.push(other);
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(cash_first));
        // A Settings section without the rights for it: first item too.
        st.remember_nav_tab(Some(NavTab::SetBill));
        assert_eq!(unlocked_home_from(&mut st), screen_for_nav_tab(cash_first));
        // The owner's survives a restart of the app on the same books.
        let store = st.store.take().unwrap();
        let mut again = AppState::boot();
        fresh(&mut again);
        again.store = Some(store);
        again.session = Some(owner);
        assert_eq!(unlocked_home_from(&mut again), Screen::Settings);
        assert_eq!(again.nav_tab_after_unlock, Some(NavTab::SetPrinters));
        again.store = None;
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn saved_order_wins_and_missing_tabs_take_their_default_place() {
        let order = parse_nav_order(Some("credit,books,bogus,credit"), "en");
        assert_eq!(order.len(), NAV_TABS.len());
        // Every tab appears exactly once.
        for tab in NAV_TABS {
            assert_eq!(order.iter().filter(|t| **t == tab).count(), 1);
        }
        let at = |t: NavTab| order.iter().position(|x| *x == t).unwrap();
        // The owner's two keep their order.
        assert!(at(NavTab::Credit) < at(NavTab::Books));
        // A missing tab sits right after its nearest default predecessor
        // that the saved list has (or first).
        let default = default_nav_order("en");
        for (i, tab) in default.iter().enumerate() {
            if matches!(tab, NavTab::Credit | NavTab::Books) {
                continue;
            }
            let prev = default[..i].iter().rev().find(|p| matches!(p, NavTab::Credit | NavTab::Books));
            if let Some(prev) = prev {
                assert!(at(*tab) > at(*prev), "{tab:?} after {prev:?}");
            }
        }
        // Round-trip through CSV is stable.
        assert_eq!(parse_nav_order(Some(&nav_order_csv(&order)), "en"), order);
    }

    /// The app's default order is the names in dictionary order, ignoring
    /// case (owner, 2026-11-15); a saved order the app shipped and the owner
    /// never changed takes it too, an arranged one stays as arranged.
    #[test]
    fn default_order_is_the_names_in_dictionary_order() {
        for lang in ["en", "hi", "gu", "ar"] {
            let order = default_nav_order(lang);
            let names: Vec<String> = order
                .iter()
                .map(|t| locale::t(lang, nav_tab_label_key(*t, false)).to_lowercase())
                .collect();
            let mut sorted = names.clone();
            sorted.sort();
            assert_eq!(names, sorted, "{lang}: not in dictionary order");
            assert_eq!(order.len(), NAV_TABS.len());
        }
        let en = default_nav_order("en");
        assert_eq!(parse_nav_order(None, "en"), en);
        assert_eq!(parse_nav_order(Some(""), "en"), en);
        for shipped in SHIPPED_NAV_ORDERS {
            assert_eq!(parse_nav_order(Some(shipped), "en"), en, "untouched shipped order");
        }
        let arranged = parse_nav_order(Some("lock,settings,books"), "en");
        let at = |t: NavTab| arranged.iter().position(|x| *x == t).unwrap();
        assert!(at(NavTab::Lock) < at(NavTab::Settings) && at(NavTab::Settings) < at(NavTab::Books));
    }

    /// Settings sections became nav items (owner, 2026-11-15). On an older
    /// shop they are hidden on the bars, so its rail and bottom bar keep the
    /// same items; a saved layout keeps them as the owner set them.
    #[test]
    fn settings_sections_join_older_layouts_hidden_on_the_bars() {
        let arranged = "credit,books,sell,buy,menu,floor,kitchen,sales,day_close,reports,inventory,branches,settings,lock";
        let (order, hidden) = parse_nav_layout(Some(arranged), Some("buy"), "en");
        let sections: Vec<NavTab> = NAV_TABS.iter().copied().filter(|t| nav_tab_default_hidden(*t)).collect();
        for t in &sections {
            assert!(hidden.contains(t), "{t:?} hidden on the bars");
        }
        assert!(hidden.contains(&NavTab::Buy));
        assert!(!hidden.contains(&NavTab::Books));
        let caps = NavCaps { sell: true, items: true, sales: true, credit: true, inventory: true,
            branches: true, is_owner: true, shop_settings: true, team_screen: true, signed_in: true,
            floor: true, kitchen: true, floor_on: true, branch_count: 2 };
        let bars = nav_chrome_order(&order, &hidden, caps);
        let mut screens: Vec<NavTab> = arranged
            .split(',')
            .filter_map(|k| NAV_TABS.iter().copied().find(|t| nav_tab_key(*t) == k))
            .filter(|t| *t != NavTab::Buy)
            .collect();
        // Drafts (2026-11-20) is a work screen, not a Settings section: a
        // layout saved before it existed gets it shown, at its place in the
        // default order — hidden, a parked cart could not be found again.
        let after_day_close = screens.iter().position(|t| *t == NavTab::DayClose).unwrap() + 1;
        screens.insert(after_day_close, NavTab::Drafts);
        assert!(!hidden.contains(&NavTab::Drafts), "Drafts joins shown");
        assert_eq!(bars, screens, "the bars keep the owner's screens, in the owner's order");
        // Once the owner shows Printers and saves, it stays shown.
        let mut shown = hidden.clone();
        shown.retain(|t| *t != NavTab::SetPrinters);
        let (order2, hidden2) =
            parse_nav_layout(Some(&nav_order_csv(&order)), Some(&nav_hidden_csv(&shown)), "en");
        assert_eq!(order2, order);
        assert!(!hidden2.contains(&NavTab::SetPrinters));
        assert!(nav_chrome_order(&order2, &hidden2, caps).contains(&NavTab::SetPrinters));
        // A new shop: sections hidden too.
        let (_, fresh) = parse_nav_layout(None, None, "en");
        assert!(sections.iter().all(|t| fresh.contains(t)));
        // Staff without shop Settings never get a section slot.
        let staff = NavCaps { shop_settings: false, team_screen: true, ..caps };
        assert!(!nav_chrome_order(&order2, &hidden2, staff).contains(&NavTab::SetPrinters));
    }

    /// Rail and bottom-bar slot icons are drawn by code for the tab each slot
    /// holds (`paint_nav_icons`). A layout `src:` on a slot Image loads on its
    /// first draw and replaces the icon the code set before it, and the
    /// loader then thinks its icon is up: with hidden or reordered tabs every
    /// slot kept its layout icon — Order wore Day book's (2026-11-14).
    #[test]
    fn slot_icons_have_no_layout_picture() {
        let ui = include_str!("../ui_script.rs");
        let mut slots = 0;
        let mut rest = ui;
        while let Some(i) = rest.find("_icon := Image{") {
            let head_start = rest[..i].rfind(char::is_whitespace).map_or(0, |j| j + 1);
            let id = &rest[head_start..i];
            let body_end = rest[i..].find('}').map_or(rest.len(), |j| i + j);
            if id.starts_with("rail_") || id.starts_with("nav_") {
                slots += 1;
                assert!(!rest[i..body_end].contains("src:"), "{id}_icon has a layout src");
            }
            rest = &rest[body_end..];
        }
        assert!(slots >= 2 * 12, "found only {slots} slot icons");
    }

    #[test]
    fn no_saved_order_is_default() {
        assert_eq!(parse_nav_order(None, "en"), default_nav_order("en"));
        assert_eq!(parse_nav_order(Some(""), "en"), default_nav_order("en"));
    }

    /// Every button inside `header` must be in HEADER_CONTROLS, or the desktop
    /// window drag (WindowDragQuery → Caption) eats its press — the collapsed
    /// sidebar's `>` never opened on Windows / Linux (2026-11-10).
    #[test]
    fn header_buttons_are_not_window_drag() {
        let ui = include_str!("../ui_script.rs");
        let start = ui.find("header := SolidView{").expect("header block in ui_script.rs");
        let mut depth = 0i32;
        let mut end = ui.len();
        for (i, ch) in ui[start..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = start + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let block = &ui[start..end];
        let mut buttons = Vec::new();
        for line in block.lines() {
            let Some((name, rest)) = line.trim().split_once(" := ") else {
                continue;
            };
            let ty = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            if ty.ends_with("Btn") || ty.contains("Button") {
                buttons.push(name.trim().to_string());
            }
        }
        assert!(!buttons.is_empty(), "no buttons found in header — parser drifted");
        for name in &buttons {
            assert!(
                HEADER_CONTROLS.contains(&name.as_str()),
                "header button `{name}` is missing from HEADER_CONTROLS (desktop window drag would eat its press)"
            );
        }
        for name in HEADER_CONTROLS {
            assert!(buttons.iter().any(|b| b == name), "HEADER_CONTROLS lists `{name}`, which is not a header button");
        }
    }

    /// The sidebar's empty corner and the space under its rows move the
    /// window (owner, 2026-11-14). Every button in `nav_rail` must sit in a
    /// nav row (`rail_*_slot`, never a drag) or be in RAIL_CONTROLS, or a
    /// desktop press on it would move the window instead of pressing it.
    #[test]
    fn rail_controls_are_not_window_drag() {
        let ui = include_str!("../ui_script.rs");
        let start = ui.find("nav_rail := SolidView{").expect("nav_rail block in ui_script.rs");
        let mut depth = 0i32;
        let mut slot_depth: Option<i32> = None;
        let mut loose = Vec::new();
        let mut in_slots = 0usize;
        for line in ui[start..].lines() {
            let t = line.trim();
            if let Some((name, rest)) = t.split_once(" := ") {
                let ty = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
                if name.trim().ends_with("_slot") && slot_depth.is_none() {
                    slot_depth = Some(depth);
                } else if ty.contains("Btn") || ty.contains("Button") {
                    if slot_depth.is_some() {
                        in_slots += 1;
                    } else {
                        loose.push(name.trim().to_string());
                    }
                }
            }
            depth += t.matches('{').count() as i32 - t.matches('}').count() as i32;
            if slot_depth.is_some_and(|d| depth <= d) {
                slot_depth = None;
            }
            if depth <= 0 && line.contains('}') {
                break;
            }
        }
        assert!(in_slots >= 2 * NAV_TABS.len(), "rail rows not found — parser drifted ({in_slots})");
        for name in &loose {
            assert!(
                RAIL_CONTROLS.contains(&name.as_str()),
                "sidebar button `{name}` is outside a nav row and missing from RAIL_CONTROLS (a press would move the window)"
            );
        }
        for name in RAIL_CONTROLS {
            assert!(loose.iter().any(|b| b == name), "RAIL_CONTROLS lists `{name}`, which is not a sidebar button");
        }
    }

    /// A window-filling Modal not in INSET_SHEETS draws under the status and
    /// gesture bars on an edge-to-edge phone; an anchored one must stay out.
    #[test]
    fn every_modal_is_an_inset_sheet_or_anchored() {
        const ANCHORED: &[&str] = &["nav_drag_modal", "floor_cols_dd_modal"];
        let ui = include_str!("../ui_script.rs");
        let modals: Vec<&str> = ui
            .lines()
            .filter_map(|l| l.trim().strip_suffix(" := Modal{"))
            .collect();
        assert!(!modals.is_empty(), "no Modal found — parser drifted");
        for name in &modals {
            assert!(
                INSET_SHEETS.contains(name) || ANCHORED.contains(name),
                "Modal `{name}`: add it to INSET_SHEETS (fills the window) or ANCHORED here"
            );
        }
        for name in INSET_SHEETS {
            assert!(modals.contains(name), "INSET_SHEETS lists `{name}`, which is not a Modal");
        }
    }

    /// Every nav slot the shell paints, and the panel of every Settings
    /// section a nav item opens, is a widget of the UI script. `ids!` does
    /// not check names: a slot or panel id the script lacks paints nothing,
    /// and the item it stands for cannot be reached — the Khaynjo account
    /// (cloud) section among them, where the owner signs in and links the
    /// shop.
    #[test]
    fn every_nav_slot_and_settings_panel_is_in_the_ui() {
        let ui = include_str!("../ui_script.rs");
        let shell = include_str!("../app/impl_04.rs");
        let declared = |name: &str| ui.contains(&format!("{name} :="));
        for f in [
            "fn bottom_nav_pairs",
            "fn rail_nav_pairs",
            "fn bottom_nav_icon_ids",
            "fn rail_nav_icon_ids",
            "fn nav_slot_wrappers",
        ] {
            let start = shell.find(f).unwrap_or_else(|| panic!("{f} is not in app/impl_04.rs"));
            let body = &shell[start..];
            let body = &body[..body.find("\n    }\n").expect("the end of the fn")];
            let ids: Vec<&str> = body
                .match_indices("ids!(")
                .map(|(i, _)| {
                    let rest = &body[i + "ids!(".len()..];
                    &rest[..rest.find(')').expect("ids!( closes")]
                })
                .collect();
            assert!(ids.len() >= NAV_TABS.len(), "{f}: {} ids for {} nav items", ids.len(), NAV_TABS.len());
            for id in ids {
                assert!(declared(id), "{f} names `{id}`, which ui_script.rs does not declare");
            }
        }
        for tab in NAV_TABS {
            let Some(panel) = nav_tab_settings_panel(tab) else { continue };
            let id = format!("settings_panel_{panel}");
            assert!(declared(&id), "{tab:?} opens `{panel}`, but ui_script.rs has no `{id}`");
            assert!(
                shell.contains(&format!("(ids!({id}), \"{panel}\")")),
                "{tab:?}: `{id}` is not in the settings panel table, so it never shows"
            );
            assert_eq!(nav_tab_for_settings_panel(panel), Some(tab), "{panel}");
        }
        assert_eq!(nav_tab_settings_panel(NavTab::SetCloud), Some("cloud"));
        for id in [
            "settings_cloud_linked",
            "settings_cloud_email",
            "settings_cloud_password",
            "settings_cloud_ok",
            "settings_cloud_forgot",
            "settings_cloud_shop",
        ] {
            assert!(declared(id), "the Khaynjo account panel lost `{id}`");
        }
    }

    /// The grouped Settings home (owner, 2026-12-22): every section and Team
    /// sits in exactly one card, each card and row exists in the layout and
    /// has a click, and the cards go three, two or one across.
    #[test]
    fn settings_groups_cover_every_section() {
        let ui = include_str!("../ui_script.rs");
        let clicks = include_str!("../app/match_event.rs");
        let declared = |name: &str| ui.contains(&format!("{name} :="));
        let mut seen: Vec<NavTab> = Vec::new();
        for (gi, (head_key, tabs)) in SETTINGS_GROUPS.iter().enumerate() {
            assert_ne!(locale::t("en", head_key), *head_key, "{head_key} has English");
            let _ = settings_group_card_ids(gi);
            for tab in tabs.iter().copied() {
                assert!(!seen.contains(&tab), "{tab:?} is in two cards");
                seen.push(tab);
                assert!(settings_group_row_id(tab).is_some(), "{tab:?} has no row");
            }
        }
        for tab in NAV_TABS {
            let wanted = tab == NavTab::Team || nav_tab_settings_panel(tab).is_some();
            assert_eq!(seen.contains(&tab), wanted, "{tab:?}");
        }
        for name in [
            "sg_card_shop", "sg_card_selling", "sg_card_printing", "sg_card_people",
            "sg_card_devices", "sg_card_cloud", "sg_brand", "sg_country", "sg_language",
            "sg_pickers", "sg_units", "sg_selling", "sg_printers", "sg_bill", "sg_team",
            "sg_privacy", "sg_tills", "sg_backup", "sg_diag", "sg_alerts", "sg_whatsapp",
            "sg_sms", "sg_cloud", "sg_side_menu", "settings_panel_sidemenu",
        ] {
            assert!(declared(name), "ui_script.rs has no `{name}`");
        }
        assert!(clicks.contains("settings_group_row_id(tab)"), "rows open their section");
        assert!(clicks.contains("ids!(sg_side_menu.btn)"), "Sidebar row opens");
        // The show / order list moved off the home onto the Sidebar page.
        let page = &ui[ui.find("settings_panel_sidemenu :=").unwrap()..];
        let page = &page[..page.find("settings_panel_language :=").unwrap()];
        assert!(page.contains("sidebar_nav_list :=") && page.contains("sidebar_enable_all :="));
        assert_eq!(settings_group_columns(1200.0), 3);
        assert_eq!(settings_group_columns(700.0), 2);
        assert_eq!(settings_group_columns(360.0), 1);
    }
}
