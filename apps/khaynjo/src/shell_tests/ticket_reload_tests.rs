#[cfg(test)]
mod ticket_reload_tests {
    //! A table's ticket reloads from its order: an extra till on every change
    //! in the shop (any till's pick, any sale), the shop device on
    //! `BOOKS_CHANGED` and after a Send, a cancel or a move. A note or
    //! options written on a dish not sent yet are on the ticket only until
    //! Send, so a reload took them off. The dish went to the kitchen without
    //! them, and the line the waiter was writing on closed under their hands.
    //!
    //! Each test goes through the ticket's own reload (`load_table_cart`, as
    //! a sync or an action calls it) and Send KOT into the shop device's
    //! books, the way its `/kot` takes an extra till's request.
    use super::*;

    /// The shop device (`counter`) and an extra till that mirrors its books
    /// as a sync does. Dal Makhani (₹220), Chaas (₹30); D5 is open on both,
    /// and D1 is another table. The owner is signed in on both.
    struct Shop {
        counter: AppState,
        till: AppState,
        dir: std::path::PathBuf,
        d5: String,
        d1: String,
        dal: Product,
        chaas: Product,
    }

    impl Drop for Shop {
        fn drop(&mut self) {
            self.counter.store = None;
            self.till.store = None;
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Shop {
        fn new() -> Self {
            let dir = kumkaj_khaynjo::test_dirs::run_root()
                .join(format!("khaynjo-ticket-reload-{}", new_id()));
            std::fs::create_dir_all(&dir).unwrap();
            let books = Store::open_path(&dir.join("shop.sqlite3")).unwrap();
            let owner = books.list_staff().unwrap().into_iter().next().unwrap();
            let dal = Product::new_basic(new_id(), "Dal Makhani", Money::from_rupees(220));
            let chaas = Product::new_basic(new_id(), "Chaas", Money::from_rupees(30));
            books.upsert_product(&dal).unwrap();
            books.upsert_product(&chaas).unwrap();
            let d5 = books.add_table_in_area("D5", "Dine In").unwrap().id;
            let d1 = books.add_table_in_area("D1", "Dine In").unwrap().id;
            let mut counter = AppState::boot();
            counter.products = books.list_products(false).unwrap();
            counter.session = Some(owner.clone());
            counter.store = Some(books);
            counter.load_table_cart(&d5).unwrap();
            let device = Store::open_path(&dir.join("till.sqlite3")).unwrap();
            device.prepare_as_client_terminal().unwrap();
            device.set_device_role("client").unwrap();
            let mut till = AppState::boot();
            till.store = Some(device);
            till.device_role = DeviceRole::Client;
            till.session = Some(owner);
            let mut shop = Shop { counter, till, dir, d5, d1, dal, chaas };
            shop.sync();
            shop
        }

        fn books(&self) -> &Store {
            self.counter.store.as_ref().unwrap()
        }

        /// A change on the shop device reaches the till: its books take the
        /// shop's, and its open ticket reloads (`take_lan_answers`).
        fn sync(&mut self) {
            let (json, _) = net::snapshot_json_public(self.books()).unwrap();
            let snap: net::SyncSnapshot = serde_json::from_str(&json).unwrap();
            net::apply_snapshot(self.till.store.as_ref().unwrap(), &snap).unwrap();
            self.till.reload_all().unwrap();
            let d5 = self.d5.clone();
            self.till.load_table_cart(&d5).unwrap();
        }

        /// A pick on `table` that reached the shop device (from either till).
        fn picked_on(&mut self, table: &str, dish: &Product) {
            let actor = self.counter.session.clone().unwrap();
            self.books().bump_pending_product(table, dish, 1000, "", &actor).unwrap();
            self.sync();
        }

        /// The till's Send KOT, as the shop device's `/kot` takes it.
        fn send_from_till(&mut self) {
            let request = net::RemoteKotRequest {
                draft: self.till.cart.to_kot_draft().unwrap(),
                table_name: Some("D5".into()),
                table_id: Some(self.d5.clone()),
            };
            let request: net::RemoteKotRequest =
                serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
            let actor = self.counter.session.clone().unwrap();
            self.books().send_kot(&request.draft, Some(&self.d5), &actor).unwrap();
            self.sync();
        }

        /// Send KOT on the shop device: the ticket's draft, then its reload.
        fn send_from_counter(&mut self) {
            let draft = self.counter.cart.to_kot_draft().unwrap();
            let actor = self.counter.session.clone().unwrap();
            self.books().send_kot(&draft, Some(&self.d5), &actor).unwrap();
            let d5 = self.d5.clone();
            self.counter.load_table_cart(&d5).unwrap();
        }

        /// The till's Send KOT while the shop device is not reached yet: the
        /// request waits in the till's outbox, and the ticket shows its
        /// dishes waiting to send (as the Send handler does).
        fn queue_send_from_till(&mut self) -> String {
            let request = net::RemoteKotRequest {
                draft: self.till.cart.to_kot_draft().unwrap(),
                table_name: Some("D5".into()),
                table_id: Some(self.d5.clone()),
            };
            let job = new_id();
            let staff_id = self.counter.session.as_ref().unwrap().id.clone();
            self.till
                .store
                .as_ref()
                .unwrap()
                .enqueue_lan(&store::LanQueued {
                    id: job.clone(),
                    path: "/kot".into(),
                    body: serde_json::to_string(&request).unwrap(),
                    label: "KOT for D5".into(),
                    table_id: self.d5.clone(),
                    staff_id,
                    attempts: 0,
                    last_error: String::new(),
                })
                .unwrap();
            for line in self.till.cart.lines.iter_mut().filter(|l| !l.is_sent()) {
                line.running_line_id = format!("{QUEUED_LINE}{job}");
                line.kot_id = QUEUED_KOT.into();
            }
            job
        }

        /// The waiting request reaches the shop device (`/kot`), and the
        /// books' change reaches the till before the answer does.
        fn deliver(&mut self, job: &str) {
            let outbox = self.till.store.as_ref().unwrap().lan_outbox().unwrap();
            let item = outbox.iter().find(|i| i.id == job).unwrap();
            let request: net::RemoteKotRequest = serde_json::from_str(&item.body).unwrap();
            let actor = self.counter.session.clone().unwrap();
            self.books().send_kot(&request.draft, Some(&self.d5), &actor).unwrap();
            self.sync();
        }

        /// The till's ticket as (dish, where it is), sorted.
        fn ticket(&self) -> Vec<(String, &'static str)> {
            let mut lines: Vec<_> = self
                .till
                .cart
                .lines
                .iter()
                .map(|l| {
                    let at = if l.kot_id == QUEUED_KOT {
                        "waiting"
                    } else if l.is_sent() {
                        "sent"
                    } else {
                        "not sent"
                    };
                    (l.name.clone(), at)
                })
                .collect();
            lines.sort();
            lines
        }

        fn line_of(st: &AppState, dish: &Product) -> usize {
            st.cart.lines.iter().position(|l| l.product_id == dish.id).unwrap()
        }

        /// D5's live lines on the shop's books as (dish, note, qty, sent).
        fn order(&self) -> Vec<(String, String, i64, bool)> {
            let order = self.books().running_order(&self.d5).unwrap().unwrap();
            let mut lines: Vec<_> = order
                .live_lines()
                .map(|l| (l.name.clone(), l.note.clone(), l.qty_milli, !l.kot_id.is_empty()))
                .collect();
            lines.sort();
            lines
        }

        fn total(&self) -> Money {
            let tables = self.books().list_tables().unwrap();
            Money(tables.iter().find(|t| t.id == self.d5).unwrap().running_total_paise)
        }
    }

    fn line(name: &str, note: &str, qty_milli: i64, sent: bool) -> (String, String, i64, bool) {
        (name.into(), note.into(), qty_milli, sent)
    }

    fn butter() -> domain::ModifierOption {
        domain::ModifierOption {
            name: "Extra butter".into(),
            price_paise: Money::from_rupees(25).paise(),
            group: String::new(),
        }
    }

    /// A waiter on the extra till writes "less oil" on D5's Dal and is
    /// still in the line when another till picks Chaas on D5 and someone
    /// orders on D1. The note stays on the Dal, the line stays open on it,
    /// what was being typed still goes in, and the kitchen gets the note.
    #[test]
    fn a_sync_keeps_a_note_on_a_dish_not_sent_yet() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let (d1, d5) = (shop.d1.clone(), shop.d5.clone());
        shop.picked_on(&d5, &dal);
        let i = Shop::line_of(&shop.till, &dal);
        shop.till.open_cart_line = Some(i);
        shop.till.cart.set_note(i, "less oil").unwrap();
        shop.till.row_typed.mark(i, RowField::Note);
        shop.picked_on(&d5, &chaas);
        shop.picked_on(&d1, &dal);
        let i = Shop::line_of(&shop.till, &dal);
        assert_eq!(shop.till.cart.lines[i].note, "less oil");
        assert_eq!(shop.till.open_cart_line, Some(i), "the line being written stays open");
        assert!(shop.till.row_typed.take(i, RowField::Note), "and what is typed in it still applies");
        shop.send_from_till();
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "less oil", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
    }

    /// Options on the extra till: kept through a sync at the price they
    /// make, and sent once at that price.
    #[test]
    fn a_sync_keeps_options_at_their_price() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        let (d1, d5) = (shop.d1.clone(), shop.d5.clone());
        shop.picked_on(&d5, &dal);
        let i = Shop::line_of(&shop.till, &dal);
        assert!(shop.till.cart.toggle_modifier(i, &butter()).unwrap());
        shop.picked_on(&d1, &dal);
        let line_now = &shop.till.cart.lines[Shop::line_of(&shop.till, &dal)];
        assert_eq!(line_now.applied_modifiers, [butter()]);
        assert_eq!(line_now.unit_price, Money::from_rupees(245));
        assert_eq!(line_now.kitchen_note(), "Extra butter");
        shop.send_from_till();
        assert_eq!(shop.order(), [line("Dal Makhani", "Extra butter", 1000, true)]);
        assert_eq!(shop.total(), Money::from_rupees(245));
    }

    /// Another till sent D5's dishes before this one did: the Dal went to
    /// the kitchen without this till's note. The ticket shows it sent as
    /// the kitchen has it, not with a note that never went, and the line
    /// being written closes.
    #[test]
    fn a_dish_sent_meanwhile_shows_what_the_kitchen_got() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        let i = Shop::line_of(&shop.till, &dal);
        shop.till.open_cart_line = Some(i);
        shop.till.cart.set_note(i, "less oil").unwrap();
        shop.counter.load_table_cart(&d5).unwrap();
        shop.send_from_counter();
        shop.sync();
        let sent = &shop.till.cart.lines[Shop::line_of(&shop.till, &dal)];
        assert!(sent.is_sent());
        assert_eq!(sent.note, "");
        assert_eq!(shop.till.open_cart_line, None);
        assert_eq!(shop.order(), [line("Dal Makhani", "", 1000, true)]);
    }

    /// On the shop device: a held Chaas with "no ice" stays back when the
    /// Dal is sent, and keeps its note through that Send's reload, so it
    /// goes to the kitchen with it once it is let go.
    #[test]
    fn a_held_dish_keeps_its_note_through_a_send() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        shop.counter.pick_onto_open_table(&dal, "").unwrap();
        shop.counter.pick_onto_open_table(&chaas, "").unwrap();
        let i = Shop::line_of(&shop.counter, &chaas);
        shop.counter.toggle_line_hold(i).unwrap();
        shop.counter.cart.set_note(i, "no ice").unwrap();
        shop.send_from_counter();
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, false), line("Dal Makhani", "", 1000, true)]
        );
        let i = Shop::line_of(&shop.counter, &chaas);
        let held = &shop.counter.cart.lines[i];
        assert!(held.hold_send && !held.is_sent());
        assert_eq!(held.note, "no ice");
        shop.counter.toggle_line_hold(i).unwrap();
        shop.send_from_counter();
        assert_eq!(
            shop.order(),
            [line("Chaas", "no ice", 1000, true), line("Dal Makhani", "", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
    }

    /// On the shop device: the sent Dal is cancelled while the Chaas (not
    /// sent, with a note) is open. The ticket reloads with the Chaas a row
    /// higher; the open line is still the Chaas, and its note stays.
    #[test]
    fn a_cancel_keeps_the_open_line_on_its_dish() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        shop.counter.pick_onto_open_table(&dal, "").unwrap();
        shop.send_from_counter();
        shop.counter.pick_onto_open_table(&chaas, "").unwrap();
        let i = Shop::line_of(&shop.counter, &chaas);
        assert_eq!(i, 1);
        shop.counter.open_cart_line = Some(i);
        shop.counter.cart.set_note(i, "no ice").unwrap();
        shop.counter.row_typed.mark(i, RowField::Note);
        let dal_line = shop.counter.cart.lines[Shop::line_of(&shop.counter, &dal)].running_line_id.clone();
        shop.counter
            .table_action(
                net::RunningAction::Cancel {
                    line_id: dal_line,
                    qty_milli: None,
                    reason: "guest changed mind".into(),
                    prepared: false,
                },
                "",
                "Cancelled",
                phone::Follow::Refresh,
            )
            .unwrap();
        let i = Shop::line_of(&shop.counter, &chaas);
        assert_eq!(i, 0);
        assert_eq!(shop.counter.open_cart_line, Some(0));
        assert!(shop.counter.row_typed.take(0, RowField::Note), "what is typed in it goes in there");
        assert_eq!(shop.counter.cart.lines[0].note, "no ice");
        shop.send_from_counter();
        assert_eq!(shop.order(), [line("Chaas", "no ice", 1000, true)]);
        assert_eq!(shop.total(), Money::from_rupees(30));
    }

    /// Sent dishes marked for Cancel marked, or left out of Print selected,
    /// keep their marks when the extra till syncs.
    #[test]
    fn a_sync_keeps_the_marks_on_sent_dishes() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let (d1, d5) = (shop.d1.clone(), shop.d5.clone());
        shop.picked_on(&d5, &dal);
        shop.picked_on(&d5, &chaas);
        shop.send_from_till();
        let (i, j) = (Shop::line_of(&shop.till, &dal), Shop::line_of(&shop.till, &chaas));
        shop.till.cart.lines[i].cancel_pick = true;
        shop.till.cart.lines[j].reprint_skip = true;
        shop.picked_on(&d1, &dal);
        let (i, j) = (Shop::line_of(&shop.till, &dal), Shop::line_of(&shop.till, &chaas));
        assert!(shop.till.cart.lines[i].cancel_pick && !shop.till.cart.lines[i].reprint_skip);
        assert!(shop.till.cart.lines[j].reprint_skip && !shop.till.cart.lines[j].cancel_pick);
    }

    /// The extra till's Send is on its way to the shop device when another
    /// change reaches the till. Its dishes show once, waiting to send: shown
    /// under "Not sent yet" as well, they looked unsent, and a second Send
    /// ordered them twice. Once the shop device has the KOT, they show sent,
    /// once, before its answer is back and after.
    #[test]
    fn a_kot_on_its_way_shows_its_dishes_once() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let (d1, d5) = (shop.d1.clone(), shop.d5.clone());
        shop.picked_on(&d5, &dal);
        shop.picked_on(&d5, &chaas);
        let job = shop.queue_send_from_till();
        shop.picked_on(&d1, &dal);
        let waiting = [("Chaas".to_string(), "waiting"), ("Dal Makhani".to_string(), "waiting")];
        assert_eq!(shop.ticket(), waiting);
        shop.deliver(&job);
        let sent = [("Chaas".to_string(), "sent"), ("Dal Makhani".to_string(), "sent")];
        assert_eq!(shop.ticket(), sent);
        shop.till.store.as_ref().unwrap().lan_outbox_done(&job).unwrap();
        shop.sync();
        assert_eq!(shop.ticket(), sent);
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
    }

    /// The shop device has D5 open when the till sends D5's dishes. A later
    /// Send used to seat each again: the kitchen cooked them twice and the
    /// bill came to ₹500 for ₹250. That Send now finds them sent, and the
    /// shop's ticket shows each once, sent. The open ticket also reloads
    /// on BOOKS_CHANGED, so a till write shows before the next Send.
    #[test]
    fn the_shop_device_does_not_send_again_what_the_till_sent() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        shop.picked_on(&d5, &chaas);
        shop.counter.load_table_cart(&d5).unwrap();
        shop.send_from_till();
        shop.send_from_counter();
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
        assert_eq!(shop.counter.cart.lines.len(), 2);
        assert!(shop.counter.cart.lines.iter().all(|l| l.is_sent()));
    }

    /// The till's Send waits in its outbox while the shop device is out of
    /// reach, and meanwhile the shop device sends D5 (its Send takes every
    /// dish on the table). When the waiting KOT arrives, its dishes are in
    /// the kitchen: it seated them again, cooked and billed twice. It is
    /// now taken with nothing new to send (refused, it would tell the
    /// waiter the dishes did not go), and the till shows each once, sent.
    #[test]
    fn a_kot_that_waited_finds_its_dishes_sent() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        shop.picked_on(&d5, &chaas);
        let job = shop.queue_send_from_till();
        shop.counter.load_table_cart(&d5).unwrap();
        shop.send_from_counter();
        shop.sync();
        shop.deliver(&job);
        shop.till.store.as_ref().unwrap().lan_outbox_done(&job).unwrap();
        shop.sync();
        assert_eq!(
            shop.ticket(),
            [("Chaas".to_string(), "sent"), ("Dal Makhani".to_string(), "sent")]
        );
        assert_eq!(
            shop.order(),
            [line("Chaas", "", 1000, true), line("Dal Makhani", "", 1000, true)]
        );
        assert_eq!(shop.total(), Money::from_rupees(250));
    }

    const ORDER_CHANGED: &str = "This table's order has changed — check it, then Take payment";

    /// Take payment on the shop device while its ticket is behind the
    /// books: the till sent a Chaas to D5 while D5's ₹220 bill was on the
    /// shop device's screen. Charged, it closed the whole order and the
    /// Chaas was never billed. The shop device checks the bill against the
    /// order first now: it refuses, and the ticket shows the order as it
    /// is, ready to be paid.
    #[test]
    fn the_shop_device_does_not_charge_a_ticket_another_till_changed() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        shop.counter.load_table_cart(&d5).unwrap();
        shop.send_from_counter();
        shop.sync();
        let stale = shop.counter.cart.to_sale_draft().unwrap();
        shop.picked_on(&d5, &chaas);
        shop.send_from_till();
        assert_eq!(shop.counter.check_table_bill(&stale), Err(ORDER_CHANGED.to_string()));
        let mut on_screen: Vec<_> =
            shop.counter.cart.lines.iter().map(|l| (l.name.clone(), l.is_sent())).collect();
        on_screen.sort();
        assert_eq!(on_screen, [("Chaas".to_string(), true), ("Dal Makhani".to_string(), true)]);
        let bill = shop.counter.cart.to_sale_draft().unwrap();
        assert_eq!(shop.counter.check_table_bill(&bill), Ok(()));
        let actor = shop.counter.session.clone().unwrap();
        let sale = shop.books().finalize_sale(&bill, PayMethod::Cash, Some(&d5), None, &actor).unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(250).paise());
    }

    /// The till takes payment while its KOT for D5 is still on its way: its
    /// bill names those dishes by the KOT that carries them, not by lines
    /// on the order. The payment follows the KOT, and once the KOT is in,
    /// the bill is the order's and is taken.
    #[test]
    fn a_payment_behind_a_kot_on_its_way_is_taken() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        shop.picked_on(&d5, &chaas);
        let job = shop.queue_send_from_till();
        let bill = shop.till.cart.to_sale_draft().unwrap();
        shop.deliver(&job);
        let actor = shop.counter.session.clone().unwrap();
        let sale = shop.books().finalize_sale(&bill, PayMethod::Cash, Some(&d5), None, &actor).unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(250).paise());
        assert!(shop.books().running_order(&d5).unwrap().is_none());
    }

    fn discount(paise: i64, reason: &str) -> Option<domain::BillDiscount> {
        Some(domain::BillDiscount {
            kind: domain::DiscountKind::Amount(paise),
            reason: reason.into(),
            approval_pin: String::new(),
        })
    }

    /// The discount given on D5's bill is on the ticket only. Another till's
    /// pick reloaded the ticket and took it off, so the bill was paid in
    /// full (found 2026-12-29). It stays for the same order, and the next
    /// guests at D5 do not get it once the bill is paid.
    #[test]
    fn a_bills_discount_stays_through_a_reload_of_its_order() {
        let mut shop = Shop::new();
        let (dal, chaas) = (shop.dal.clone(), shop.chaas.clone());
        let d5 = shop.d5.clone();
        shop.picked_on(&d5, &dal);
        shop.counter.load_table_cart(&d5).unwrap();
        shop.counter.cart.discount = discount(2000, "regular guest");
        shop.picked_on(&d5, &chaas);
        shop.counter.load_table_cart(&d5).unwrap();
        assert_eq!(shop.counter.cart.lines.len(), 2);
        assert_eq!(shop.counter.cart.discount_paise(), 2000);
        // The same on the extra till, which reloads on every change.
        shop.till.cart.discount = discount(1000, "regular guest");
        shop.sync();
        assert_eq!(shop.till.cart.discount_paise(), 1000);

        let actor = shop.counter.session.clone().unwrap();
        let bill = shop.counter.cart.to_sale_draft().unwrap();
        let sale = shop.books().finalize_sale(&bill, PayMethod::Cash, Some(&d5), None, &actor).unwrap();
        assert_eq!(sale.total_paise, Money::from_rupees(230).paise());
        shop.picked_on(&d5, &dal);
        shop.counter.load_table_cart(&d5).unwrap();
        assert!(shop.counter.cart.discount.is_none());
        assert!(shop.till.cart.discount.is_none());
    }

    /// Points applied on D5's bill are D5's: opening D1 drops them and their
    /// discount, so D1's bill never debits D5's guest.
    #[test]
    fn a_redeem_stays_with_its_table() {
        let mut shop = Shop::new();
        let dal = shop.dal.clone();
        let (d5, d1) = (shop.d5.clone(), shop.d1.clone());
        shop.picked_on(&d5, &dal);
        shop.counter.load_table_cart(&d5).unwrap();
        shop.counter.pending_loyalty_points = 10;
        apply_pending_till_discount(&mut shop.counter);
        assert_eq!(shop.counter.cart.discount_paise(), 1000);
        shop.counter.load_table_cart(&d5).unwrap();
        assert_eq!(shop.counter.cart.discount_paise(), 1000);
        assert_eq!(shop.counter.pending_loyalty_points, 10);
        shop.counter.load_table_cart(&d1).unwrap();
        assert_eq!(shop.counter.pending_loyalty_points, 0);
        assert!(shop.counter.cart.discount.is_none());
    }
}
