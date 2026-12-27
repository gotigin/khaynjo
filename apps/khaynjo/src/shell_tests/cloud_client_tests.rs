#[cfg(test)]
mod cloud_client_tests {
    //! Khaynjo's cloud on a Client till (review 2026-12-06, item 46). A
    //! Client's books are its cache of the shop's (`…/client/`), not a shop:
    //! the shop device syncs the shop. A till that kept a cloud session from
    //! an older build had the loop pointed back at that cache on the next UI
    //! signal, and "Cloud shop" (then "Cloud plans / shop") named the cache as the shop to buy
    //! for. No cloud is reached here: the loop is marked running, so none
    //! starts.
    use super::*;

    struct Books {
        st: AppState,
        dir: PathBuf,
    }

    impl Drop for Books {
        fn drop(&mut self) {
            self.st.store = None;
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Books opened at `place` (`client` or `servers/<id>`) under a data
    /// folder of their own, with a cloud session kept beside them.
    fn books(place: &str, role: DeviceRole) -> Books {
        let dir = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-cloud-client-{}", new_id()));
        let path = dir.join(place).join(local_servers::DB_FILENAME);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let store = Store::open_path(&path).unwrap();
        cloud_auth::save_session(
            &path,
            &cloud_auth::AuthSession {
                local_id: "uid".into(),
                email: None,
                display_name: None,
                id_token: "token".into(),
                refresh_token: "refresh".into(),
                expires_at: u64::MAX,
                origin: String::new(),
            },
        )
        .unwrap();
        let mut st = AppState::boot();
        st.store = Some(store);
        st.device_role = role;
        Books { st, dir }
    }

    fn open_path(books: &Books) -> PathBuf {
        books.st.store.as_ref().unwrap().db_path().to_path_buf()
    }

    /// The loop's target and its sync line are one each per process: the
    /// tests that aim them take turns, or one sees the other's shop.
    fn loop_turn() -> std::sync::MutexGuard<'static, ()> {
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn the_cloud_loop_follows_no_books_on_a_client() {
        let client = books("client", DeviceRole::Client);
        assert_eq!(cloud_loop_books(&client.st), None, "a Client's cache was followed");
        // Client Mode's books even while the role read from them lags.
        let lagging = books("client", DeviceRole::Server);
        assert_eq!(cloud_loop_books(&lagging.st), None, "the cache was followed under a Server role");
        let shop = books(&format!("servers/{}", new_id()), DeviceRole::Server);
        assert_eq!(cloud_loop_books(&shop.st), Some(open_path(&shop)));
    }

    #[test]
    fn the_cloud_loop_is_never_aimed_at_a_clients_cache() {
        let _turn = loop_turn();
        // As if the loop ran: no thread is started by this test.
        cloud_sync_loop_target().lock().unwrap().1 = true;
        let target = || cloud_sync_loop_target().lock().unwrap().0.clone();
        let client = books("client", DeviceRole::Client);
        let shop = books(&format!("servers/{}", new_id()), DeviceRole::Server);
        ensure_cloud_sync_loop(open_path(&shop));
        assert_eq!(target(), Some(open_path(&shop)));
        ensure_cloud_sync_loop(open_path(&client));
        assert_eq!(target(), None, "the loop was pointed at a Client's cache");
    }

    /// Back from buying live cloud on the website: the loop's quarter-hour
    /// wait is cut short when the window returns, at most once a minute, and
    /// never for a shop that is syncing anyway (it asks every 20 seconds).
    #[test]
    fn coming_back_to_the_window_asks_a_waiting_shop_again() {
        let t0 = std::time::Instant::now();
        let later = |s| t0 + Duration::from_secs(s);
        assert!(should_wake_on_return(true, false, None, t0), "first return after a refusal");
        assert!(!should_wake_on_return(true, false, Some(t0), later(30)), "twice in a minute");
        assert!(should_wake_on_return(true, false, Some(t0), later(60)));
        assert!(!should_wake_on_return(false, false, None, t0), "a syncing shop needs no wake");
    }

    /// Back from a Google sign-in in the browser, the last round had no
    /// answer (the phone's network was not up for the app while it was in
    /// the background): coming back asks again at once, so the account line
    /// does not say "Can't reach Khaynjo Cloud" for a whole wait.
    #[test]
    fn coming_back_after_no_answer_asks_again_at_once() {
        let t0 = std::time::Instant::now();
        let later = |s| t0 + Duration::from_secs(s);
        assert!(should_wake_on_return(false, true, None, t0));
        assert!(!should_wake_on_return(false, true, Some(t0), later(2)), "not on every focus flicker");
        assert!(should_wake_on_return(false, true, Some(t0), later(5)));
    }

    /// Settings → Khaynjo account → Sign out (privacy policy: "Sign out and
    /// unlink stop new sync"). By the Owner on the shop device: the session
    /// beside the books goes, so no round sends or fetches again; the shop's
    /// link to the account goes, so that account no longer opens the shop
    /// from the Lock screen; a sign-in on its way counts for nothing; the
    /// loop stops following the shop and its sync line goes. A cashier and
    /// a Client till change nothing. No cloud is reached: the loop is
    /// marked running, so none starts.
    #[test]
    fn the_owner_signs_a_shop_out_and_its_sync_stops_here() {
        let _turn = loop_turn();
        cloud_sync_loop_target().lock().unwrap().1 = true;
        let target = || cloud_sync_loop_target().lock().unwrap().0.clone();
        let mut shop = books(&format!("servers/{}", new_id()), DeviceRole::Server);
        let path = open_path(&shop);
        let (owner, cashier) = {
            let store = shop.st.store.as_ref().unwrap();
            store
                .save_cloud_account_meta("acct-1", "asha42", "uid", Some("asha@example.test"))
                .unwrap();
            let owner = store.list_staff().unwrap().into_iter().find(|m| m.is_owner()).unwrap();
            let cashier = StaffMember {
                id: new_id(),
                role: StaffRole::Cashier,
                role_title: "Cashier".into(),
                ..owner.clone()
            };
            (owner, cashier)
        };
        ensure_cloud_sync_loop(path.clone());
        remember_cloud_sync_line(&path, "Up to date".into());
        let untouched = |st: &AppState, who: &str| {
            assert!(cloud_auth::load_session(&path).is_some(), "{who} dropped the session");
            let store = st.store.as_ref().unwrap();
            assert_eq!(store.cloud_firebase_uid().unwrap().as_deref(), Some("uid"), "{who} unlinked the shop");
            assert_eq!(target(), Some(path.clone()), "{who} stopped the shop's sync");
            assert!(cloud_sync_line_for(&path).is_some(), "{who} dropped the sync line");
        };

        // Each refusal says why, in the shop's language (from the packs).
        shop.st.set_session(Some(cashier));
        let refused = shop.st.sign_out_cloud_on_this_device().unwrap_err();
        assert_eq!(refused, shop.st.t("cloud_sign_out_owner_only"));
        untouched(&shop.st, "a cashier");
        shop.st.set_session(Some(owner.clone()));
        shop.st.device_role = DeviceRole::Client;
        let refused = shop.st.sign_out_cloud_on_this_device().unwrap_err();
        assert_eq!(refused, shop.st.t("cloud_sign_out_shop_device"));
        untouched(&shop.st, "a Client till");

        shop.st.device_role = DeviceRole::Server;
        let ticket = shop.st.start_cloud_sign_in(7).unwrap();
        shop.st.sign_out_cloud_on_this_device().unwrap();
        assert!(cloud_auth::load_session(&path).is_none(), "the session stayed: sync goes on");
        assert!(!shop.st.take_cloud_sign_in(&ticket), "a sign-in on its way still counts");
        let store = shop.st.store.as_ref().unwrap();
        assert!(store.cloud_firebase_uid().unwrap().is_none(), "the shop is still linked");
        assert!(store.cloud_link_line().is_empty(), "the account line still shows");
        assert_eq!(target(), None, "the loop still follows the shop");
        assert_eq!(cloud_sync_line_for(&path), None, "the old sync line still shows");
        assert_eq!(
            cloud_auth::lock_sign_in(false, &store.cloud_firebase_uid().unwrap().unwrap_or_default(), "uid", false, Default::default()),
            cloud_auth::LockSignIn::WaitForOwnerPin,
            "the account still opens the shop from the Lock screen"
        );
        // Signed out already: nothing left to sign out of.
        let refused = shop.st.sign_out_cloud_on_this_device().unwrap_err();
        assert_eq!(refused, shop.st.t("cloud_sign_out_nothing"));
        assert_ne!(refused, "cloud_sign_out_nothing", "the key has English text");
    }

    /// The button is wired to that work, and shows by the same rule.
    #[test]
    fn settings_offers_sign_out_by_the_rule_the_action_keeps() {
        let handler = include_str!("../app/match_event.rs");
        let at = handler.find("ids!(settings_cloud_sign_out)").expect("Sign out handler");
        assert!(handler[at..at + 160].contains("self.sign_out_cloud(cx)"), "{}", &handler[at..at + 160]);
        let ui = include_str!("../app/impl_06.rs");
        let at = ui.find("fn sign_out_cloud(").expect("sign_out_cloud");
        let body = &ui[at..at + 900];
        assert!(body.contains("st.sign_out_cloud_on_this_device()"), "{body}");
        assert!(body.contains("app_t(\"cloud_signed_out\")"), "{body}");
        let painter = include_str!("../app/impl_04.rs");
        let at = painter.find("fn paint_settings_cloud_panel(").expect("cloud panel painter");
        let body = &painter[at..at + 1600];
        assert!(body.contains("cloud_auth::may_sign_out("), "{body}");
        assert!(body.contains("sign_out_btn.set_visible(cx, can_sign_out)"), "{body}");
        let state = include_str!("../app_state_impl.rs");
        let at = state.find("fn sign_out_cloud_on_this_device(").expect("state work");
        assert!(state[at..at + 1400].contains("cloud_auth::may_sign_out("), "the action keeps another rule");
    }

    #[test]
    fn cloud_plans_on_a_client_names_no_shop() {
        let client = books("client", DeviceRole::Client);
        assert_eq!(lock_cloud_shop_link(&client.st), kumkaj_khaynjo::endpoints::shop_url());
        let shop = books(&format!("servers/{}", new_id()), DeviceRole::Server);
        let books_id = shop.st.store.as_ref().unwrap().books_id().unwrap();
        assert_eq!(lock_cloud_shop_link(&shop.st), cloud_auth::shop_url_for_books(&books_id));
        assert!(lock_cloud_shop_link(&shop.st).contains("?books="));
    }

    /// Android has no browser bridge yet: the Cloud shop button must hand the
    /// owner the shop's link (copied, and on screen) instead of a dead end,
    /// and no provider sign-in may be offered there (it needs the browser).
    #[test]
    fn a_device_without_a_browser_gets_the_shop_link_copied() {
        let link = cloud_auth::shop_url_for_books("3f2c9a10-1111-4222-8333-abcdefabcdef");
        let status = cloud_auth::shop_link_copied_status(&link);
        assert!(status.ends_with(&link), "the whole link is on screen: {status}");
        let handler = include_str!("../app/match_event.rs");
        let at = handler.find("ids!(lock_cloud_shop)").expect("Cloud shop handler");
        let branch = &handler[at..at + 900];
        assert!(branch.contains("!cloud_auth::can_open_browser()"), "{branch}");
        assert!(branch.contains("cx.copy_to_clipboard(&link)"), "{branch}");
        assert!(branch.contains("shop_link_copied_status(&link)"), "{branch}");
        let providers = include_str!("../cloud_auth_inapp.rs");
        assert!(
            providers.contains("crate::cloud_auth::can_open_browser()\n            && self.configured()"),
            "Provider::available must require a browser"
        );
        assert_eq!(cloud_auth::can_open_browser(), !cfg!(target_os = "android"));
    }

    /// A sign-in the cloud will not renew stopped every backup with only a
    /// raw code (`TOKEN_EXPIRED`) in Settings and a retry every 20 seconds.
    /// Now the account line and one toast per saved sign-in say what to do.
    #[test]
    fn a_sign_in_that_ended_is_said_once_and_stays_on_the_line() {
        let _turn = loop_turn();
        let shop = books("servers/a", DeviceRole::Server);
        let path = open_path(&shop);
        let ended = cloud_auth::SIGN_IN_ENDED.to_string();
        let _ = cloud_sync_note().lock().unwrap().take();
        assert!(sign_in_ended_round(&path, "refresh-1", ended.clone()));
        assert_eq!(cloud_sync_note().lock().unwrap().take(), Some(Err(ended.clone())), "no toast");
        assert!(cloud_sync_line_for(&path).is_some_and(|l| l.ends_with(&ended)), "{:?}", cloud_sync_line_for(&path));
        // The next rounds keep the line and do not toast again…
        assert!(!sign_in_ended_round(&path, "refresh-1", ended.clone()));
        assert_eq!(cloud_sync_note().lock().unwrap().take(), None, "a toast every round");
        // …until a new sign-in ends in turn.
        assert!(sign_in_ended_round(&path, "refresh-2", ended.clone()));
        assert_eq!(cloud_sync_note().lock().unwrap().take(), Some(Err(ended.clone())));
        // In the shop's language, from the packs.
        assert_ne!(locale::shown_message("hi", &ended).text, ended, "no msg_ key for it");
    }

    /// Settings → Khaynjo account shows the last round's line under the
    /// account: its words read in the person's language (they were always
    /// English there), its time and its numbers as they were.
    #[test]
    fn the_last_rounds_line_reads_in_the_persons_language() {
        let held = cloud_sync::changes_held_message(2);
        let line = format!("10:42 · {held}");
        let shown = shown_cloud_sync_line("hi", &line);
        let hindi = locale::t("hi", "msg_cloud_changes_held").replace("{n}", "2");
        assert_eq!(shown, format!("10:42 · {hindi}"));
        assert_ne!(hindi, held, "no Hindi row for msg_cloud_changes_held");
        assert_eq!(shown_cloud_sync_line("en", &line), line);
        // The round's own state lines read in Hindi too (W6).
        assert_eq!(
            shown_cloud_sync_line("hi", "10:42 · Sync in progress…"),
            format!("10:42 · {}", locale::t("hi", "msg_cloud_sync_in_progress"))
        );
        // A line with no key of its own stays as written.
        assert_eq!(shown_cloud_sync_line("hi", "10:42 · gateway 502 xyz"), "10:42 · gateway 502 xyz");
        assert_eq!(shown_cloud_sync_line("hi", "no time"), "no time");
    }
}
