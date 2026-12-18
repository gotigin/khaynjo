#[cfg(test)]
mod picked_dish_tests {
    //! A dish picked on an open table goes onto the table's order at once
    //! (the shop device's books), and onto its ticket. The ticket line did
    //! not know which line on the order it was until the ticket reloaded,
    //! so what was written on it before Send had nowhere to go:
    //! - a note or options: Send found no line with that note and seated
    //!   the dish again. Both went to the kitchen and onto the bill.
    //! - Hold: it stayed on this screen, and the dish went to the kitchen
    //!   with the next KOT anyway.
    //!
    //! Each test goes through the till's own pick and Hold, and then what
    //! Send KOT does on the shop device: the ticket's KOT draft into the
    //! books.
    use super::*;

    /// A shop on a temp file with Dal Makhani (₹220), Chaas (₹30) and table
    /// D5 open on the Order desk; owner signed in on the shop device.
    struct Shop {
        st: AppState,
        path: std::path::PathBuf,
        table_id: String,
        dal: Product,
        chaas: Product,
    }

    impl Drop for Shop {
        fn drop(&mut self) {
            self.st.store = None;
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl Shop {
        fn new() -> Self {
            let path = kumkaj_khaynjo::test_dirs::run_root()
                .join(format!("khaynjo-picked-dish-{}.sqlite3", new_id()));
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            let dal = Product::new_basic(new_id(), "Dal Makhani", Money::from_rupees(220));
            let chaas = Product::new_basic(new_id(), "Chaas", Money::from_rupees(30));
            store.upsert_product(&dal).unwrap();
            store.upsert_product(&chaas).unwrap();
            let table = store.add_table_in_area("D5", "Dine In").unwrap();
            let mut st = AppState::boot();
            st.products = store.list_products(false).unwrap();
            st.session = Some(owner);
            st.store = Some(store);
            st.load_table_cart(&table.id).unwrap();
            Shop { st, path, table_id: table.id, dal, chaas }
        }

        fn pick(&mut self, dish: &Product) {
            let dish = dish.clone();
            self.st.pick_onto_open_table(&dish, "").unwrap();
        }

        fn line_of(&self, dish: &Product) -> usize {
            self.st.cart.lines.iter().position(|l| l.product_id == dish.id).unwrap()
        }

        /// Send KOT on the shop device: the ticket's draft into the books.
        fn send(&mut self) {
            let draft = self.st.cart.to_kot_draft().unwrap();
            let actor = self.st.session.clone().unwrap();
            let tid = self.table_id.clone();
            self.st.store.as_ref().unwrap().send_kot(&draft, Some(&tid), &actor).unwrap();
            self.st.load_table_cart(&tid).unwrap();
        }

        /// The order's live lines as (dish, note, qty, sent), sorted.
        fn order(&self) -> Vec<(String, String, i64, bool)> {
            let order = self.st.store.as_ref().unwrap().running_order(&self.table_id).unwrap().unwrap();
            let mut lines: Vec<_> = order
                .live_lines()
                .map(|l| (l.name.clone(), l.note.clone(), l.qty_milli, !l.kot_id.is_empty()))
                .collect();
            lines.sort();
            lines
        }

        fn total(&self) -> Money {
            let tables = self.st.store.as_ref().unwrap().list_tables().unwrap();
            Money(tables.iter().find(|t| t.id == self.table_id).unwrap().running_total_paise)
        }
    }

    fn line(name: &str, note: &str, qty_milli: i64, sent: bool) -> (String, String, i64, bool) {
        (name.into(), note.into(), qty_milli, sent)
    }

    #[test]
    fn a_picked_dish_names_its_line_on_the_order() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        shop.pick(&dal);
        shop.pick(&dal);
        let books = shop.st.store.as_ref().unwrap().pick_line_id(&shop.table_id, &dal.id).unwrap();
        assert_eq!(shop.st.cart.lines.len(), 1);
        assert_eq!(shop.st.cart.lines[0].qty_milli, 2000);
        assert_eq!(Some(&shop.st.cart.lines[0].running_line_id), books.as_ref());
    }

    #[test]
    fn a_note_on_a_picked_dish_sends_it_once() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        shop.pick(&dal);
        shop.pick(&chaas);
        let i = shop.line_of(&dal);
        shop.st.cart.set_note(i, "less oil, no onion").unwrap();
        shop.send();
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "less oil, no onion", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
    }

    #[test]
    fn options_on_a_picked_dish_send_it_once_at_its_price() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        shop.pick(&dal);
        let butter = domain::ModifierOption {
            name: "Extra butter".into(),
            price_paise: Money::from_rupees(25).paise(),
            group: String::new(),
        };
        assert!(shop.st.cart.toggle_modifier(0, &butter).unwrap());
        shop.send();
        assert_eq!(shop.order(), [line("Dal Makhani", "Extra butter", 1000, true)]);
        assert_eq!(shop.total(), Money::from_rupees(245));
    }

    #[test]
    fn a_held_picked_dish_stays_off_the_kitchen_ticket() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        shop.pick(&dal);
        shop.pick(&chaas);
        let i = shop.line_of(&dal);
        shop.st.toggle_line_hold(i).unwrap();
        shop.send();
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "", 1000, false)]
        );
        // Still held on the ticket after it reloads from the books.
        let i = shop.line_of(&dal);
        assert!(shop.st.cart.lines[i].hold_send && !shop.st.cart.lines[i].is_sent());
    }

    /// A pick after a Hold is a new dish for the next KOT: the ticket shows
    /// it as a line of its own, as the order holds it, and Send sends it
    /// while the held one waits.
    #[test]
    fn a_pick_after_a_hold_goes_with_the_next_kot() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        shop.pick(&dal);
        shop.st.toggle_line_hold(0).unwrap();
        shop.pick(&dal);
        let ticket: Vec<_> = shop
            .st
            .cart
            .lines
            .iter()
            .map(|l| (l.qty_milli, l.hold_send, l.running_line_id.is_empty()))
            .collect();
        assert_eq!(ticket, [(1000, true, false), (1000, false, false)]);
        shop.send();
        assert_eq!(
            shop.order(),
            [line("Dal Makhani", "", 1000, false), line("Dal Makhani", "", 1000, true)]
        );
    }

    /// A dish on Hold waits across a Send. The ticket shows what the kitchen
    /// has first and everything not sent yet together after it, so one
    /// "Not sent yet" heading covers the held dish and the new ones.
    #[test]
    fn a_held_dish_waits_with_the_dishes_not_sent_yet() {
        fn ticket(st: &AppState) -> Vec<(String, bool, bool)> {
            st.cart.lines.iter().map(|l| (l.name.clone(), l.is_sent(), l.hold_send)).collect()
        }
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        shop.pick(&chaas);
        shop.pick(&dal);
        let i = shop.line_of(&chaas);
        shop.st.toggle_line_hold(i).unwrap();
        shop.send();
        shop.pick(&dal);
        let want: Vec<(String, bool, bool)> = [
            ("Dal Makhani", true, false),
            ("Chaas", false, true),
            ("Dal Makhani", false, false),
        ]
        .into_iter()
        .map(|(name, sent, held)| (name.to_string(), sent, held))
        .collect();
        assert_eq!(ticket(&shop.st), want);
        // Reloaded from the books, as after any Send or refresh.
        let tid = shop.table_id.clone();
        shop.st.load_table_cart(&tid).unwrap();
        assert_eq!(ticket(&shop.st), want);
    }
}
