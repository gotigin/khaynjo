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
        assert!(should_wake_on_return(true, None, t0), "first return after a refusal");
        assert!(!should_wake_on_return(true, Some(t0), later(30)), "twice in a minute");
        assert!(should_wake_on_return(true, Some(t0), later(60)));
        assert!(!should_wake_on_return(false, None, t0), "a syncing shop needs no wake");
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
            providers.contains("crate::cloud_auth::can_open_browser()\n            && self.client().is_some()"),
            "Provider::available must require a browser"
        );
        assert_eq!(cloud_auth::can_open_browser(), !cfg!(target_os = "android"));
    }
}
