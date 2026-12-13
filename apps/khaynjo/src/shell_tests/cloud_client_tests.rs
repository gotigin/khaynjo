#[cfg(test)]
mod cloud_client_tests {
    //! Khaynjo's cloud on a Client till (review 2026-12-06, item 46). A
    //! Client's books are its cache of the shop's (`…/client/`), not a shop:
    //! the shop device syncs the shop. A till that kept a cloud session from
    //! an older build had the loop pointed back at that cache on the next UI
    //! signal, and "Cloud plans / shop" named the cache as the shop to buy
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

    #[test]
    fn cloud_plans_on_a_client_names_no_shop() {
        let client = books("client", DeviceRole::Client);
        assert_eq!(lock_cloud_shop_link(&client.st), kumkaj_khaynjo::endpoints::shop_url());
        let shop = books(&format!("servers/{}", new_id()), DeviceRole::Server);
        let books_id = shop.st.store.as_ref().unwrap().books_id().unwrap();
        assert_eq!(lock_cloud_shop_link(&shop.st), cloud_auth::shop_url_for_books(&books_id));
        assert!(lock_cloud_shop_link(&shop.st).contains("?books="));
    }
}
