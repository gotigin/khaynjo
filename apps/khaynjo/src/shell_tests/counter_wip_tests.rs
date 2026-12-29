#[cfg(test)]
mod counter_wip_tests {
    //! A counter order typed in but not yet paid or parked survives closing
    //! the app (2026-12-22 shop walk-through: three dishes on Order, app
    //! closed, reopened, Order was empty). It comes back only for the person
    //! who typed it, on the shop device, never once it is paid, and never
    //! from a parked draft that was paid or discarded since.
    use super::*;

    struct Shop {
        path: std::path::PathBuf,
        owner: StaffMember,
        cashier: StaffMember,
        dal: Product,
    }

    impl Drop for Shop {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl Shop {
        fn new() -> Self {
            let path = kumkaj_khaynjo::test_dirs::run_root()
                .join(format!("khaynjo-counter-wip-{}.sqlite3", new_id()));
            let store = Store::open_path(&path).unwrap();
            store.set_device_role("server").unwrap();
            let owner = store.list_staff().unwrap().into_iter().find(|m| m.is_owner()).unwrap();
            let cashier_id = store
                .add_staff("Ravi", StaffRole::Cashier, "Cashier", "4321", &owner)
                .unwrap();
            let cashier = store.list_staff().unwrap().into_iter().find(|m| m.id == cashier_id).unwrap();
            let dal = Product::new_basic(new_id(), "Dal Makhani", Money::from_rupees(220));
            store.upsert_product(&dal).unwrap();
            Shop { path, owner, cashier, dal }
        }

        /// The app as it opens: the books, this device's role, nobody in.
        fn open(&self, role: DeviceRole) -> AppState {
            let store = Store::open_path(&self.path).unwrap();
            let mut st = AppState::boot();
            st.products = store.list_products(false).unwrap();
            st.store = Some(store);
            st.device_role = role;
            st
        }

        /// `who` types two Dal Makhani at the counter; the app then closes.
        fn type_two_dal_and_close(&self, who: &StaffMember) -> AppState {
            let mut st = self.open(DeviceRole::Server);
            let _ = st.unlock(who.clone(), true);
            st.cart.add_or_bump(&self.dal);
            st.cart.add_or_bump(&self.dal);
            st.persist_counter_wip();
            st
        }
    }

    fn dal_qty(st: &AppState) -> i64 {
        st.cart.lines.iter().map(|l| l.qty).sum()
    }

    #[test]
    fn the_same_person_gets_the_order_back_after_a_restart() {
        let shop = Shop::new();
        drop(shop.type_two_dal_and_close(&shop.owner));
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        assert_eq!(dal_qty(&st), 2, "the counter order was lost on restart");
        assert!(st.selected_table_id.is_none());
    }

    #[test]
    fn another_person_never_gets_it() {
        let shop = Shop::new();
        drop(shop.type_two_dal_and_close(&shop.owner));
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.cashier.clone(), true);
        assert!(st.cart.lines.is_empty(), "the Owner's order opened under the cashier");
        // A lock and the Owner's PIN still bring it back.
        st.set_session(None);
        st.cart.clear();
        let _ = st.unlock(shop.owner.clone(), true);
        assert_eq!(dal_qty(&st), 2);
    }

    #[test]
    fn a_paid_order_never_comes_back() {
        let shop = Shop::new();
        let st = shop.type_two_dal_and_close(&shop.owner);
        let draft = st.cart.to_sale_draft().unwrap();
        let total = draft.total_paise;
        // The sale's own transaction drops the saved order, before the
        // desk is cleared: a crash right after paying cannot bring it back.
        st.store
            .as_ref()
            .unwrap()
            .finalize_sale_tenders(&draft, &[(PayMethod::Cash, total)], None, None, &shop.owner)
            .unwrap();
        drop(st);
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        assert!(st.cart.lines.is_empty(), "a paid counter order came back to be charged again");
    }

    #[test]
    fn a_table_order_or_an_empty_desk_clears_it() {
        let shop = Shop::new();
        let mut st = shop.type_two_dal_and_close(&shop.owner);
        st.cart.clear();
        st.persist_counter_wip();
        drop(st);
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        assert!(st.cart.lines.is_empty(), "a cleared desk came back full");
    }

    #[test]
    fn a_draft_paid_or_discarded_since_does_not_come_back() {
        let shop = Shop::new();
        let mut st = shop.type_two_dal_and_close(&shop.owner);
        let snap = st.capture_counter_desk_snapshot();
        let store = st.store.as_ref().unwrap();
        let parked = store.park_counter_draft_from_snapshot(None, snap, &shop.owner).unwrap();
        st.active_counter_draft_id = Some(parked.id.clone());
        st.persist_counter_wip();
        st.store.as_ref().unwrap().discard_counter_draft(&parked.id, &shop.owner).unwrap();
        drop(st);
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        assert!(st.cart.lines.is_empty(), "a discarded draft came back on Order");
    }

    #[test]
    fn an_extra_till_keeps_nothing() {
        let shop = Shop::new();
        let mut st = shop.open(DeviceRole::Client);
        st.set_session(Some(shop.owner.clone()));
        st.cart.add_or_bump(&shop.dal);
        st.persist_counter_wip();
        let saved = st.store.as_ref().unwrap().load_counter_wip(&shop.owner.id).unwrap();
        assert!(saved.is_none(), "an extra till's order is charged on the shop device");
    }

    /// Points applied on a counter bill go with that bill: Park draft drops
    /// them and their discount (the next bill debited them with no discount
    /// on it), and the parked bill comes back without a redeem discount
    /// nobody paid for (found 2026-12-29).
    #[test]
    fn a_redeem_does_not_outlive_its_bill() {
        let shop = Shop::new();
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        let guest = st.store.as_ref().unwrap().find_or_create_customer("Asha").unwrap();
        st.cart.add_or_bump(&shop.dal);
        st.selected_customer_id = Some(guest.id.clone());
        st.pending_loyalty_points = 10;
        apply_pending_till_discount(&mut st);
        assert_eq!(st.cart.discount_paise(), 1000);
        st.park_counter_desk().unwrap();
        st.clear_order_desk();
        assert_eq!(st.pending_loyalty_points, 0);
        let parked = st.store.as_ref().unwrap().list_open_counter_drafts().unwrap();
        assert_eq!(parked.len(), 1);
        assert!(parked[0].snapshot.cart.discount.is_none());
        // A typed discount is the bill's own and is parked with it.
        st.cart.add_or_bump(&shop.dal);
        st.cart.discount = Some(domain::BillDiscount {
            kind: domain::DiscountKind::Amount(500),
            reason: "regular".into(),
            approval_pin: String::new(),
        });
        st.pending_wallet_paise = 300;
        st.resume_counter_draft(&parked[0].id).unwrap();
        assert_eq!(st.pending_wallet_paise, 0);
        assert!(st.cart.discount.is_none());
    }

    /// Lock, then someone else unlocks: they start with an empty desk, not
    /// the last person's order with its customer and redeem; the last person
    /// gets theirs back at their own unlock (found 2026-12-29).
    #[test]
    fn the_next_person_after_lock_gets_an_empty_desk() {
        let shop = Shop::new();
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        let guest = st.store.as_ref().unwrap().find_or_create_customer("Asha").unwrap();
        st.cart.add_or_bump(&shop.dal);
        st.selected_customer_id = Some(guest.id);
        st.pending_wallet_paise = 500;
        st.set_session(None);
        let _ = st.unlock(shop.cashier.clone(), true);
        assert!(st.cart.lines.is_empty(), "the Owner's order was on the cashier's desk");
        assert!(st.selected_customer_id.is_none());
        assert_eq!(st.pending_wallet_paise, 0);
        st.set_session(None);
        let _ = st.unlock(shop.owner.clone(), true);
        assert_eq!(dal_qty(&st), 1, "the Owner's order did not come back");
    }

    #[test]
    fn a_counter_order_seated_on_a_table_keeps_its_customer() {
        let shop = Shop::new();
        let mut st = shop.open(DeviceRole::Server);
        let _ = st.unlock(shop.owner.clone(), true);
        let store = st.store.as_ref().unwrap();
        let d5 = store.add_table("D5").unwrap();
        let d6 = store.add_table("D6").unwrap();
        let guest = store.find_or_create_customer("Asha").unwrap();
        st.cart.add_or_bump(&shop.dal);
        st.selected_customer_id = Some(guest.id);
        // Choose a table: the counter order is seated on D5 and opened there.
        st.seat_cart_onto_table(&d5.id).unwrap();
        st.load_table_cart(&d5.id).unwrap();
        let seated = st.order_seated_onto.take();
        assert!(
            AppState::customer_follows_bill(&None, &st.selected_table_id, &seated),
            "the customer did not go with their own order to the table"
        );
        assert_eq!(dal_qty(&st), 1, "the order is on the table once");
        // The mark is read once: opening another table later is another order.
        let d6_id = Some(d6.id.clone());
        assert!(!AppState::customer_follows_bill(&None, &d6_id, &st.order_seated_onto));
        // Change table and a different table never take the customer along.
        assert!(!AppState::customer_follows_bill(&Some(d5.id.clone()), &d6_id, &d6_id));
        assert!(!AppState::customer_follows_bill(&Some(d5.id.clone()), &None, &None));
        assert!(AppState::customer_follows_bill(&Some(d5.id.clone()), &Some(d5.id.clone()), &None));
        // An empty desk seats nothing and marks nothing.
        st.clear_order_desk();
        st.seat_cart_onto_table(&d6.id).unwrap();
        assert!(st.order_seated_onto.is_none());
    }

    #[test]
    fn a_typed_customer_does_not_go_on_the_next_bill() {
        let k = |t: Option<&str>, d: Option<&str>, empty: bool| {
            (t.map(String::from), d.map(String::from), empty)
        };
        let moved = |was, now, seated: Option<&str>| {
            AppState::desk_bill_moved(Some(&was), &now, &seated.map(String::from))
        };
        // Next order / Park draft / Lock / paid: the cart empties.
        assert_eq!(moved(k(None, None, false), k(None, None, true), None), (true, true));
        // Another parked draft or another table opened.
        assert_eq!(moved(k(None, None, false), k(None, Some("dr2"), false), None), (true, true));
        assert_eq!(moved(k(Some("D1"), None, false), k(Some("D2"), None, false), None), (true, true));
        // The name being typed for this order stays: first dish, more dishes.
        assert_eq!(moved(k(None, None, true), k(None, None, false), None), (false, false));
        assert_eq!(moved(k(None, None, false), k(None, None, false), None), (false, false));
        // The counter order seated on D5 is the same order: name goes along.
        assert_eq!(moved(k(None, None, false), k(Some("D5"), None, false), Some("D5")), (true, false));
        // First paint: nothing to compare.
        assert_eq!(AppState::desk_bill_moved(None, &k(None, None, false), &None), (false, false));
    }
}
