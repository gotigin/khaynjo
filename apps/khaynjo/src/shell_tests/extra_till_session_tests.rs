#[cfg(test)]
mod extra_till_session_tests {
    //! An extra till stays signed in after its own work refreshes the books
    //! (a payment, a KOT), and still locks out a person the shop removed or
    //! blocked. The till keeps its own Owner row while the shop device signs
    //! the Owner in under the shop's Owner id (2026-12-22: every payment on
    //! an extra till went back to Lock).
    use super::*;

    struct Till {
        st: AppState,
        shop_owner: StaffMember,
        cashier: StaffMember,
    }

    /// A paired extra till whose roster came from the shop: the shop's
    /// cashier, and the till's own Owner row (never the shop's Owner).
    fn till() -> Till {
        let dir = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-till-session-{}", new_id()));
        let path = dir.join("client").join(local_servers::DB_FILENAME);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let store = Store::open_path(&path).unwrap();
        store.set_device_role("client").unwrap();
        store.set_client_device_pairing("http://192.0.2.10:7878", "device-1").unwrap();
        let own_owner = store.list_staff().unwrap().into_iter().find(|m| m.is_owner()).unwrap();
        // The shop device's Owner: same person, another id.
        let shop_owner = StaffMember { id: new_id(), ..own_owner.clone() };
        let cashier = StaffMember {
            id: new_id(),
            name: "Ravi".into(),
            role: StaffRole::Cashier,
            role_title: "Cashier".into(),
            ..own_owner.clone()
        };
        store
            .replace_staff_cache_from_sync(&[shop_owner.clone(), cashier.clone()])
            .unwrap();
        let mut st = AppState::boot();
        st.store = Some(store);
        st.device_role = DeviceRole::Client;
        st.client_paired = true;
        Till { st, shop_owner, cashier }
    }

    fn signed_in_after_refresh(st: &mut AppState) -> bool {
        st.reload_all().unwrap();
        st.session.is_some() && st.screen != Screen::Lock
    }

    #[test]
    fn the_owner_stays_signed_in_after_a_payment_on_an_extra_till() {
        let mut t = till();
        // What the shop device answers to the Owner's PIN.
        t.st.set_session(Some(t.shop_owner.clone()));
        t.st.screen = Screen::Pos;
        assert!(signed_in_after_refresh(&mut t.st), "the till locked after its own refresh");
        assert_eq!(
            t.st.session.as_ref().unwrap().id,
            t.shop_owner.id,
            "the session keeps the id the shop device knows"
        );
    }

    #[test]
    fn a_cashier_stays_signed_in_after_a_payment_on_an_extra_till() {
        let mut t = till();
        t.st.set_session(Some(t.cashier.clone()));
        t.st.screen = Screen::Pos;
        assert!(signed_in_after_refresh(&mut t.st));
    }

    #[test]
    fn a_person_the_shop_removed_is_locked_out() {
        let mut t = till();
        t.st.set_session(Some(t.cashier.clone()));
        t.st.screen = Screen::Pos;
        let roster = [t.shop_owner.clone()];
        t.st.store.as_ref().unwrap().replace_staff_cache_from_sync(&roster).unwrap();
        assert!(!signed_in_after_refresh(&mut t.st), "a removed cashier kept using the till");
        assert_eq!(t.st.screen, Screen::Lock);
    }

    #[test]
    fn a_person_the_shop_blocked_is_locked_out() {
        let mut t = till();
        t.st.set_session(Some(t.cashier.clone()));
        t.st.screen = Screen::Pos;
        let blocked = StaffMember { active: false, ..t.cashier.clone() };
        let roster = [t.shop_owner.clone(), blocked];
        t.st.store.as_ref().unwrap().replace_staff_cache_from_sync(&roster).unwrap();
        assert!(!signed_in_after_refresh(&mut t.st), "a blocked cashier kept using the till");
        assert_eq!(t.st.screen, Screen::Lock);
    }

    #[test]
    fn only_the_owner_is_found_by_role() {
        // A session the roster does not know is not let through because
        // the till has an Owner row.
        let mut t = till();
        let stranger = StaffMember { id: new_id(), ..t.cashier.clone() };
        t.st.set_session(Some(stranger));
        t.st.screen = Screen::Pos;
        assert!(!signed_in_after_refresh(&mut t.st));
    }

    #[test]
    fn on_the_shop_device_the_owner_is_still_found_by_id() {
        let path = kumkaj_khaynjo::test_dirs::run_root()
            .join(format!("khaynjo-shop-session-{}.sqlite3", new_id()));
        let store = Store::open_path(&path).unwrap();
        let owner = store.list_staff().unwrap().into_iter().find(|m| m.is_owner()).unwrap();
        let mut st = AppState::boot();
        st.store = Some(store);
        st.device_role = DeviceRole::Server;
        st.set_session(Some(StaffMember { id: new_id(), ..owner }));
        st.screen = Screen::Pos;
        assert!(!signed_in_after_refresh(&mut st), "the shop device let an unknown Owner id in");
    }
}
