#[cfg(test)]
mod cart_row_fields_tests {
    //! A ticket line's Unit @, Applied and note are typed in its editor, and
    //! only the open line shows its editor. Two faults sold dishes at the
    //! wrong price:
    //! - A tap on a closed line's + or on its name read that line's hidden
    //!   fields as if typed. A line never opened still held the "0" its
    //!   fields are built with, so the dish was sold at ₹0, and on a table
    //!   that ₹0 went into the books.
    //! - A new Unit @ typed without Enter, then Take payment (or Send KOT,
    //!   Print bill, a tap on the line): the Applied field still showed the
    //!   old total and was read too, so 2 × ₹200 charged ₹440.
    //!
    //! Only the open line's fields the person typed in are applied.
    use super::*;

    /// A shop on a temp file with Dal Makhani at ₹220 and table D5; owner
    /// signed in.
    struct Shop {
        st: AppState,
        path: std::path::PathBuf,
        table_id: String,
        dal: Product,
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
                .join(format!("khaynjo-cart-row-fields-{}.sqlite3", new_id()));
            let store = Store::open_path(&path).unwrap();
            let owner = store.list_staff().unwrap().into_iter().next().unwrap();
            let dal = Product::new_basic(new_id(), "Dal Makhani", Money::from_rupees(220));
            store.upsert_product(&dal).unwrap();
            let table = store.add_table_in_area("D5", "Dine In").unwrap();
            let mut st = AppState::boot();
            st.products = store.list_products(false).unwrap();
            st.session = Some(owner);
            st.store = Some(store);
            Shop { st, path, table_id: table.id, dal }
        }

        /// Two Dal Makhani seated on D5 and its ticket open, as the Floor
        /// opens it.
        fn seat_two_dal(&mut self) {
            self.st.cart.add_or_bump(&self.dal);
            self.st.cart.add_or_bump(&self.dal);
            let owner = self.st.session.clone().unwrap();
            let lines = self.st.cart.lines.clone();
            self.st
                .store
                .as_ref()
                .unwrap()
                .seat_unsent_lines(&self.table_id, &lines, &owner)
                .unwrap();
            let tid = self.table_id.clone();
            self.st.load_table_cart(&tid).unwrap();
        }

        /// The table's line as the books hold it, read afresh.
        fn reload(&mut self) -> CartLine {
            let tid = self.table_id.clone();
            self.st.load_table_cart(&tid).unwrap();
            self.st.cart.lines[0].clone()
        }

        /// The person opens line `row` and types in `fields`.
        fn type_in(&mut self, row: usize, fields: &[RowField]) {
            self.st.open_cart_line = Some(row);
            for field in fields {
                self.st.row_typed.mark(row, *field);
            }
        }
    }

    const ALL: [RowField; 3] = [RowField::Unit, RowField::Total, RowField::Note];

    #[test]
    fn a_closed_line_keeps_its_price_whatever_its_hidden_fields_hold() {
        let mut shop = Shop::new();
        shop.st.cart.add_or_bump(&shop.dal);
        assert_eq!(shop.st.open_cart_line, None);
        // What a line's fields hold before it is ever opened.
        let applied = shop.st.commit_row_texts(false, 0, "0", "0", "");
        let line = &shop.st.cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(220));
        assert_eq!(line.applied_total(), Money::from_rupees(220));
        assert_eq!(applied, Ok(false));
        // Marks left from when it was open do not count once it is closed,
        // nor with another line open.
        for field in ALL {
            shop.st.row_typed.mark(0, field);
        }
        let applied = shop.st.commit_row_texts(false, 0, "0", "0", "x");
        assert_eq!(shop.st.cart.lines[0].unit_price, Money::from_rupees(220));
        assert_eq!(applied, Ok(false));
        shop.st.cart.add_or_bump(&Product::new_basic(new_id(), "Chaas", Money::from_rupees(30)));
        shop.st.open_cart_line = Some(1);
        let applied = shop.st.commit_row_texts(false, 0, "0", "0", "x");
        let line = &shop.st.cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(220));
        assert_eq!(line.note, "");
        assert_eq!(applied, Ok(false));
    }

    #[test]
    fn the_open_line_takes_what_was_typed() {
        let mut shop = Shop::new();
        shop.st.cart.add_or_bump(&shop.dal);
        shop.type_in(0, &ALL);
        assert_eq!(shop.st.commit_row_texts(false, 0, "200", "200", "less oil"), Ok(true));
        let line = &shop.st.cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(200));
        assert_eq!(line.applied_total(), Money::from_rupees(200));
        assert_eq!(line.note, "less oil");
        // Applied once: the same marks do not apply again.
        assert_eq!(shop.st.commit_row_texts(false, 0, "1", "1", ""), Ok(false));
        assert_eq!(shop.st.cart.lines[0].unit_price, Money::from_rupees(200));
        // A free dish is typed as 0 on purpose, and is taken as typed.
        shop.type_in(0, &[RowField::Unit]);
        assert_eq!(shop.st.commit_row_texts(false, 0, "0", "200", "less oil"), Ok(true));
        assert_eq!(shop.st.cart.lines[0].unit_price, Money(0));
    }

    #[test]
    fn opening_a_line_and_leaving_it_untouched_changes_nothing() {
        let mut shop = Shop::new();
        shop.st.cart.add_or_bump(&shop.dal);
        shop.st.open_cart_line = Some(0);
        // Even fields that somehow still show the "0" they are built with.
        let applied = shop.st.commit_row_texts(false, 0, "0", "0", "");
        assert_eq!(shop.st.cart.lines[0].unit_price, Money::from_rupees(220));
        assert_eq!(applied, Ok(false));
    }

    #[test]
    fn a_new_unit_price_is_not_undone_by_the_applied_total_it_replaced() {
        let mut shop = Shop::new();
        shop.st.cart.add_or_bump(&shop.dal);
        shop.st.cart.add_or_bump(&shop.dal);
        assert_eq!(shop.st.cart.lines[0].applied_total(), Money::from_rupees(440));
        // Unit @ typed as 200; Applied still shows 440 (nobody typed there).
        shop.type_in(0, &[RowField::Unit]);
        let applied = shop.st.commit_row_texts(false, 0, "200", "440", "");
        let line = &shop.st.cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(200));
        assert_eq!(line.applied_total(), Money::from_rupees(400));
        assert_eq!(line.line_total_override, None);
        assert_eq!(applied, Ok(true));
        // Both typed: the Applied typed after the Unit @ stands.
        shop.type_in(0, &[RowField::Unit, RowField::Total]);
        assert_eq!(shop.st.commit_row_texts(false, 0, "210", "400", ""), Ok(true));
        let line = &shop.st.cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(210));
        assert_eq!(line.applied_total(), Money::from_rupees(400));
    }

    #[test]
    fn a_closed_table_line_never_sends_its_hidden_fields_to_the_books() {
        let mut shop = Shop::new();
        shop.seat_two_dal();
        assert_eq!(shop.st.open_cart_line, None);
        let applied = shop.st.commit_row_texts(false, 0, "0", "0", "");
        let line = shop.reload();
        assert_eq!(line.unit_price, Money::from_rupees(220));
        assert_eq!(line.applied_total(), Money::from_rupees(440));
        assert_eq!(applied, Ok(false));
        // Opened and a new Unit @ typed: the price reaches the books, and the
        // Applied it replaced does not come back as an override.
        shop.type_in(0, &[RowField::Unit]);
        assert_eq!(shop.st.commit_row_texts(false, 0, "150", "440", ""), Ok(true));
        let line = shop.reload();
        assert_eq!(line.unit_price, Money::from_rupees(150));
        assert_eq!(line.applied_total(), Money::from_rupees(300));
    }

    #[test]
    fn a_sale_being_amended_keeps_a_closed_line_price_too() {
        let mut shop = Shop::new();
        shop.st.amend_cart.add_or_bump(&shop.dal);
        shop.st.amend_cart.add_or_bump(&shop.dal);
        let applied = shop.st.commit_row_texts(true, 0, "0", "0", "");
        assert_eq!(shop.st.amend_cart.lines[0].unit_price, Money::from_rupees(220));
        assert_eq!(applied, Ok(false));
        shop.type_in(0, &[RowField::Unit]);
        assert_eq!(shop.st.commit_row_texts(true, 0, "180", "440", ""), Ok(true));
        let line = &shop.st.amend_cart.lines[0];
        assert_eq!(line.unit_price, Money::from_rupees(180));
        assert_eq!(line.applied_total(), Money::from_rupees(360));
    }

    #[test]
    fn a_typed_field_is_applied_once_and_only_for_its_own_row() {
        let mut typed = RowTyped::default();
        assert!(!typed.take(0, RowField::Unit), "nothing typed yet");
        typed.mark(0, RowField::Unit);
        assert!(!typed.take(0, RowField::Total), "only the Unit @ was typed in");
        assert!(!typed.take(1, RowField::Unit), "another row");
        assert!(typed.take(0, RowField::Unit));
        assert!(!typed.take(0, RowField::Unit), "applied once");
        typed.mark(0, RowField::Note);
        typed.mark(1, RowField::Total);
        assert!(!typed.take(0, RowField::Note), "typing on another row drops this row's marks");
        assert!(typed.take(1, RowField::Total));
    }

    /// The fill side of the first fault. A row's draw fills its fields
    /// unless the person is typing in one. Makepad's `has_key_focus` only
    /// compares areas, and an undrawn field and an unfocused window both
    /// have an empty one. So it called every hidden field focused, and the
    /// fill skipped them. Every focus check in the app goes through
    /// `FieldFocus::field_has_focus`, which calls an undrawn field unfocused.
    #[test]
    fn focus_checks_never_call_an_undrawn_field_focused() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let main = std::fs::read_to_string(src.join("main.rs")).unwrap();
        let mut files = vec!["main.rs".to_string()];
        files.extend(main.lines().filter_map(|line| {
            let file = line.trim().strip_prefix("include!(\"")?.strip_suffix("\");")?;
            (!file.starts_with("shell_tests/")).then(|| file.to_string())
        }));
        assert!(files.len() > 30, "include! list not found in main.rs");
        assert!(files.iter().any(|f| f == "widgets/catalog_cart.rs"));
        let mut wrong = Vec::new();
        for file in &files {
            let text = std::fs::read_to_string(src.join(file)).unwrap();
            for (n, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("");
                if code.contains("has_key_focus(") && !code.contains("self.has_key_focus(area)") {
                    wrong.push(format!("{file}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        assert!(wrong.is_empty(), "ask cx.field_has_focus(area) instead:\n{}", wrong.join("\n"));
        let helpers = std::fs::read_to_string(src.join("helpers.rs")).unwrap();
        assert!(
            helpers.contains("!area.is_empty() && self.has_key_focus(area)"),
            "field_has_focus must call an undrawn (empty) area unfocused"
        );
    }

    /// Every place that applies a ticket row's Unit @, Applied or note on
    /// Enter or on leaving the field asks `row_field_typed` first, on Order
    /// and on Sales alike.
    #[test]
    fn row_fields_are_applied_only_when_typed_in() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/match_event.rs");
        let text = std::fs::read_to_string(src).unwrap();
        let mut wrong = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let code = line.trim();
            for input in ["unit_input.", "line_total_input.", "note_input."] {
                if code.contains(&format!("{input}returned(")) || code.contains(&format!("{input}key_focus_lost(")) {
                    wrong.push(format!("match_event.rs:{}: {code}", n + 1));
                }
            }
        }
        assert!(wrong.is_empty(), "go through row_field_typed:\n{}", wrong.join("\n"));
        assert_eq!(text.matches("self.row_field_typed(actions, item_id, RowField::Unit").count(), 2);
        assert_eq!(text.matches("self.row_field_typed(actions, item_id, RowField::Total").count(), 2);
        assert_eq!(text.matches("self.row_field_typed(actions, item_id, RowField::Note").count(), 2);
    }
}
