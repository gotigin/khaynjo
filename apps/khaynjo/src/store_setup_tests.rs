//! Shop setup files: the owner's rules, shop by shop
//! (`docs/SHOP_SETUP_FILES.md`).

use super::*;
use crate::domain::{Cart, Money, PayMethod, Product};

fn books(tag: &str) -> Store {
    let path = crate::test_dirs::run_root().join(format!("khaynjo-setup-{tag}-{}", new_id())).join("books.sqlite3");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    Store::open_path(&path).unwrap()
}

fn owner(store: &Store) -> StaffMember {
    store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap()
}

fn dish(store: &Store, name: &str, rupees: i64) -> Product {
    let p = Product::new_basic(new_id(), name, Money::from_rupees(rupees));
    store.upsert_product(&p).unwrap();
    p
}

fn product_named(store: &Store, name: &str) -> Option<Product> {
    store.list_products(true).unwrap().into_iter().find(|p| p.name == name)
}

fn sell(store: &Store, p: &Product) {
    let mut cart = Cart::default();
    cart.add_or_bump(p);
    let o = owner(store);
    store.finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &o).unwrap();
}

fn round_trip(file: &SetupFile) -> SetupFile {
    SetupFile::from_bytes(&file.to_bytes().unwrap()).unwrap()
}

fn plan(store: &Store, file: &SetupFile, fresh: bool) -> SetupPlan {
    store.plan_setup(file, &HashMap::new(), fresh).unwrap()
}

fn field_change<'a>(plan: &'a SetupPlan, label: &str, field: &str) -> Option<&'a SetupChange> {
    plan.changes.iter().find(|c| {
        plan.records[c.record].label == label && matches!(&c.action, ChangeAction::Field { field: f, .. } if f == field)
    })
}

fn add_change<'a>(plan: &'a SetupPlan, label: &str) -> Option<&'a SetupChange> {
    plan.changes
        .iter()
        .find(|c| plan.records[c.record].label == label && c.action == ChangeAction::Add)
}

fn webp(seed: u8) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
    b.resize(3_000, seed);
    b
}

/// The agent's shop, prepared on their own device.
fn prepared_shop() -> Store {
    let s = books("agent");
    s.set_org_name("Rajdhani Non-Veg Caterers").unwrap();
    let cat = s.add_category("Chicken Gravy").unwrap();
    let st = s.add_station("Tandoor").unwrap();
    let mut masala = Product::new_basic(new_id(), "Chicken Masala", Money::from_rupees(150));
    masala.category_id = cat.id.clone();
    masala.station_id = st.id.clone();
    masala.aliases_json = r#"["ચીકન મસાલા"]"#.into();
    let name = format!("{}.webp", masala.id);
    std::fs::write(s.item_images_dir().unwrap().join(&name), webp(1)).unwrap();
    masala.image_key = Some(format!("custom:{name}"));
    s.upsert_product(&masala).unwrap();
    let mut roti = Product::new_basic(new_id(), "Butter Roti", Money::from_rupees(20));
    roti.category_id = cat.id.clone();
    s.upsert_product(&roti).unwrap();
    let o = owner(&s);
    s.add_staff("Salim", StaffRole::Waiter, "", "1111", &o).unwrap();
    s.add_staff("Arif", StaffRole::Waiter, "", "2222", &o).unwrap();
    s.add_table("AC 1").unwrap();
    s
}

#[test]
fn a_new_shop_loads_the_prepared_setup_with_no_pins() {
    let agent = prepared_shop();
    let file = round_trip(&agent.export_setup(SetupKind::Setup, "Imran (Gotigin)").unwrap());
    // PINs, usernames and the Owner are never in a file.
    let raw = String::from_utf8_lossy(&file.to_bytes().unwrap()).to_string();
    assert!(!raw.contains("pin_hash"));
    assert!(file.records.iter().all(|r| !(r.kind == "staff" && text_of(&r.fields, "role") == "owner")));

    let shop = books("new");
    let p = plan(&shop, &file, true);
    assert!(p.changes.iter().all(|c| !c.sensitive || c.kind == "setting"), "{:#?}", p.changes);
    let ticked = p.ticked_keys();
    let o = owner(&shop);
    let (_id, n) = shop.apply_setup(&file, &p, &ticked, false, &o).unwrap();
    assert!(n > 5, "{n}");
    let masala = product_named(&shop, "Chicken Masala").expect("the dish is here");
    assert_eq!(masala.price, Money::from_rupees(150));
    let cat = shop.list_categories().unwrap().into_iter().find(|c| c.name == "Chicken Gravy").unwrap();
    assert_eq!(masala.category_id, cat.id);
    // The photo came with it, as the shop's own file.
    let key = masala.image_key.clone().unwrap();
    let path = shop.item_images_dir().unwrap().join(key.trim_start_matches("custom:"));
    assert_eq!(std::fs::read(path).unwrap(), webp(1));
    // Staff came without a PIN: the Owner gives a first one.
    let salim = shop.list_staff().unwrap().into_iter().find(|s| s.name == "Salim").unwrap();
    assert!(!salim.has_pin());
    shop.set_first_staff_pin(&salim.id, "4321", &o).unwrap();
    assert_eq!(shop.meta_get("org_name").unwrap().as_deref(), Some("Rajdhani Non-Veg Caterers"));
    // The starter floor gave way to the file's.
    let tables: Vec<String> = shop.list_tables().unwrap().into_iter().map(|t| t.name).collect();
    assert!(tables.contains(&"AC 1".to_string()), "{tables:?}");
    // Loaded again: nothing left to change.
    let again = plan(&shop, &file, false);
    assert!(again.loaded_before.is_some());
    assert!(again.changes.iter().all(|c| !c.ticked), "{:#?}", again.changes);
}

#[test]
fn a_running_shop_gets_two_more_waiters_and_keeps_its_own() {
    let agent = prepared_shop();
    let file = agent.export_setup(SetupKind::Setup, "Imran").unwrap();
    let shop = books("running");
    let o = owner(&shop);
    shop.add_staff("Raju", StaffRole::Waiter, "", "3333", &o).unwrap();
    shop.add_staff("Imran", StaffRole::Waiter, "", "4444", &o).unwrap();
    let tea = dish(&shop, "Masala Tea", 20);
    sell(&shop, &tea);
    let p = plan(&shop, &file, false);
    assert!(add_change(&p, "Salim").is_some_and(|c| c.ticked && !c.sensitive));
    assert!(add_change(&p, "Arif").is_some_and(|c| c.ticked));
    shop.apply_setup(&file, &p, &p.ticked_keys(), false, &o).unwrap();
    let names: Vec<String> = shop.list_staff().unwrap().into_iter().map(|s| s.name).collect();
    for n in ["Raju", "Imran", "Salim", "Arif"] {
        assert!(names.contains(&n.to_string()), "{names:?}");
    }
    // Nothing the file did not mention went away; the sale is untouched.
    assert!(product_named(&shop, "Masala Tea").is_some_and(|p| !p.archived));
    assert_eq!(shop.recent_sales(10).unwrap().len(), 1);
}

#[test]
fn a_name_that_fits_two_or_only_looks_alike_is_asked_never_guessed() {
    let agent = books("agent-names");
    let o = owner(&agent);
    agent.add_staff("Raju", StaffRole::Waiter, "", "1111", &o).unwrap();
    dish(&agent, "Panner Tikka", 220);
    dish(&agent, "chicken  65", 280);
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();

    let shop = books("shop-names");
    let so = owner(&shop);
    shop.add_staff("Raju", StaffRole::Waiter, "", "3333", &so).unwrap();
    shop.add_staff("Raju", StaffRole::Kitchen, "", "4444", &so).unwrap();
    let paneer = dish(&shop, "Paneer Tikka", 220);
    let c65 = dish(&shop, "Chicken 65", 260);
    let p = plan(&shop, &file, false);
    let raju = p.records.iter().find(|r| r.label == "Raju").unwrap();
    assert_eq!(raju.target, RecordTarget::Undecided);
    assert_eq!(raju.candidates.len(), 2);
    let tikka = p.records.iter().find(|r| r.label == "Panner Tikka").unwrap();
    assert_eq!(tikka.target, RecordTarget::Undecided);
    assert!(tikka.similar);
    // Case and spaces do not matter: the same dish, its price offered.
    let c = field_change(&p, "chicken  65", "price_paise").expect("price offered");
    assert!(c.ticked);
    assert!(matches!(&p.records[c.record].target, RecordTarget::Existing(id) if *id == c65.id));
    // The owner says the Tikka is the same dish.
    let mut choices = HashMap::new();
    choices.insert(tikka.file_id.clone(), RecordChoice::Same(paneer.id.clone()));
    let p2 = shop.plan_setup(&file, &choices, false).unwrap();
    let t2 = p2.records.iter().find(|r| r.label == "Panner Tikka").unwrap();
    assert_eq!(t2.target, RecordTarget::Existing(paneer.id.clone()));
    // Its name differs: offered as a rename, ticked.
    assert!(field_change(&p2, "Panner Tikka", "name").is_some());
}

#[test]
fn a_copy_comes_back_with_the_agents_changes_and_the_owner_decides_conflicts() {
    // The owner's running shop.
    let shop = books("owner");
    shop.set_org_name("Asha Tea Stall").unwrap();
    let o = owner(&shop);
    let biryani = dish(&shop, "Chicken Biryani", 210);
    let vada = dish(&shop, "Vada", 35);
    let old_dish = dish(&shop, "Old Special", 90);
    shop.add_customer("Mehta", "98450 11111").unwrap();
    sell(&shop, &biryani);
    let copy = round_trip(&shop.export_setup(SetupKind::Copy, "").unwrap());
    // Customers never leave in a copy; neither do sales.
    assert!(copy.records.iter().all(|r| r.kind != "customer"));
    // A copy does not load into a shop.
    assert_eq!(shop.plan_setup(&copy, &HashMap::new(), false).unwrap_err(), ERR_IS_COPY);

    // The agent opens it as a setup copy on their device and works on it.
    let agent = books("agent-copy");
    let ao = owner(&agent);
    agent.open_setup_copy(&copy, &ao).unwrap();
    assert!(agent.is_setup_copy());
    let mut b = product_named(&agent, "Chicken Biryani").unwrap();
    assert_eq!(b.id, biryani.id, "ids are kept");
    b.price = Money::from_rupees(220);
    let name = format!("{}.webp", b.id);
    std::fs::write(agent.item_images_dir().unwrap().join(&name), webp(7)).unwrap();
    b.image_key = Some(format!("custom:{name}"));
    agent.upsert_product(&b).unwrap();
    let mut v = product_named(&agent, "Vada").unwrap();
    v.price = Money::from_rupees(25); // more than 20% cheaper
    agent.upsert_product(&v).unwrap();
    dish(&agent, "Mutton Raan", 1400);
    let gone = product_named(&agent, "Old Special").unwrap();
    agent.archive_product(&gone.id).unwrap();
    agent.meta_set("upi_vpa", "someone@bank").unwrap();
    let changes = round_trip(&agent.export_setup_changes("Imran").unwrap());
    assert_eq!(changes.kind, SetupKind::Changes);
    assert_eq!(changes.shop_id, shop.books_id().unwrap());

    // Meanwhile the owner raised the biryani to ₹230.
    let mut ob = shop.get_product(&biryani.id).unwrap().unwrap();
    ob.price = Money::from_rupees(230);
    shop.upsert_product(&ob).unwrap();

    // A Changes file only loads where it came from.
    let other = books("other");
    assert_eq!(other.plan_setup(&changes, &HashMap::new(), false).unwrap_err(), ERR_WRONG_SHOP);

    let p = plan(&shop, &changes, false);
    let price = field_change(&p, "Chicken Biryani", "price_paise").unwrap();
    assert!(price.conflict && !price.ticked, "both changed: the owner's ₹230 stays unless picked");
    let photo = field_change(&p, "Chicken Biryani", "image_key").unwrap();
    assert!(photo.ticked && !photo.conflict, "only the agent changed the photo");
    let cheaper = field_change(&p, "Vada", "price_paise").unwrap();
    assert!(cheaper.sensitive && !cheaper.ticked);
    assert!(add_change(&p, "Mutton Raan").is_some_and(|c| c.ticked));
    let removal = p
        .changes
        .iter()
        .find(|c| c.action == ChangeAction::Remove && p.records[c.record].label == "Old Special")
        .unwrap();
    assert!(!removal.ticked, "a removal is never ticked for the owner");
    let upi = p
        .changes
        .iter()
        .find(|c| c.kind == SETTING && p.records[c.record].file_id == "upi_vpa")
        .unwrap();
    assert!(upi.sensitive && !upi.ticked);

    // Ticking a sensitive one without the separate yes is refused.
    let mut ticked = p.ticked_keys();
    ticked.insert(upi.key.clone());
    assert_eq!(shop.apply_setup(&changes, &p, &ticked, false, &o).unwrap_err(), ERR_NEEDS_YES);
    // Applied as ticked: nothing else.
    let outbox_before = shop.list_pending_outbox(100_000).unwrap().len();
    let (import, _) = shop.apply_setup(&changes, &p, &p.ticked_keys(), false, &o).unwrap();
    let after = shop.get_product(&biryani.id).unwrap().unwrap();
    assert_eq!(after.price, Money::from_rupees(230));
    assert_ne!(after.image_key, ob.image_key);
    assert!(product_named(&shop, "Mutton Raan").is_some());
    assert_eq!(shop.get_product(&vada.id).unwrap().unwrap().price, Money::from_rupees(35));
    assert!(!shop.get_product(&old_dish.id).unwrap().unwrap().archived);
    assert_ne!(shop.meta_get("upi_vpa").unwrap().as_deref(), Some("someone@bank"));
    // The cloud hears of it like any change.
    let outbox = shop.list_pending_outbox(100_000).unwrap();
    assert!(outbox.len() > outbox_before);
    assert!(outbox.iter().any(|(_, _, t, p)| t == "product.upsert" && p.contains("Mutton Raan")));
    // The past bill is as it was.
    let sales = shop.recent_sales(10).unwrap();
    assert_eq!(sales.len(), 1);
    assert_eq!(sales[0].total_paise, Money::from_rupees(210).paise());

    // A sale after the import, then undo: the sale stays.
    sell(&shop, &after);
    let report = shop.undo_setup_import(&import, &o).unwrap();
    assert!(report.restored > 0);
    assert_eq!(shop.get_product(&biryani.id).unwrap().unwrap().image_key, ob.image_key);
    assert!(product_named(&shop, "Mutton Raan").is_some_and(|p| p.archived));
    assert_eq!(shop.recent_sales(10).unwrap().len(), 2);
    assert_eq!(shop.undo_setup_import(&import, &o).unwrap_err(), ERR_UNDONE);
}

#[test]
fn undo_keeps_a_field_the_owner_changed_again() {
    let agent = prepared_shop();
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();
    let shop = books("undo-again");
    let o = owner(&shop);
    let p = plan(&shop, &file, false);
    let (import, _) = shop.apply_setup(&file, &p, &p.ticked_keys(), false, &o).unwrap();
    let mut m = product_named(&shop, "Chicken Masala").unwrap();
    m.name = "Chicken Masala Special".into();
    shop.upsert_product(&m).unwrap();
    shop.set_org_name("My own name").unwrap();
    let report = shop.undo_setup_import(&import, &o).unwrap();
    assert!(report.kept.iter().any(|k| k == "org_name"), "{:?}", report.kept);
    assert_eq!(shop.meta_get("org_name").unwrap().as_deref(), Some("My own name"));
}

#[test]
fn new_staff_who_handle_money_and_offers_switched_on_need_the_separate_yes() {
    let agent = books("agent-money");
    let o = owner(&agent);
    agent.add_staff("Kavita", StaffRole::Cashier, "", "1111", &o).unwrap();
    agent.add_staff("Nawaz", StaffRole::Waiter, "", "2222", &o).unwrap();
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();
    let shop = books("shop-money");
    let p = plan(&shop, &file, false);
    assert!(add_change(&p, "Kavita").is_some_and(|c| c.sensitive && !c.ticked));
    assert!(add_change(&p, "Nawaz").is_some_and(|c| !c.sensitive && c.ticked));
    // Raised rights for someone already here.
    let so = owner(&shop);
    shop.add_staff("Nawaz", StaffRole::Kitchen, "", "3333", &so).unwrap();
    agent.add_staff("Nawaz2", StaffRole::Waiter, "", "4444", &o).unwrap();
    let mut f2 = agent.export_setup(SetupKind::Setup, "").unwrap();
    for r in f2.records.iter_mut().filter(|r| r.kind == "staff" && text_of(&r.fields, "name") == "Nawaz") {
        r.fields.insert("role".into(), Value::from("manager"));
    }
    let p2 = plan(&shop, &f2, false);
    let role = field_change(&p2, "Nawaz", "role").unwrap();
    assert!(role.sensitive && !role.ticked);
}

#[test]
fn a_scratch_file_never_clears_what_the_shop_has() {
    let agent = books("agent-blank");
    dish(&agent, "Chai", 0);
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();
    let shop = books("shop-blank");
    let cat = shop.add_category("Hot drinks").unwrap();
    let mut chai = Product::new_basic(new_id(), "Chai", Money::from_rupees(15));
    chai.category_id = cat.id;
    shop.upsert_product(&chai).unwrap();
    let p = plan(&shop, &file, false);
    assert!(field_change(&p, "Chai", "price_paise").is_none(), "a ₹0 price in a scratch file is not a price");
    assert!(field_change(&p, "Chai", "category_id").is_none());
}

#[test]
fn a_tax_rate_change_waits_for_open_orders() {
    let agent = books("agent-tax");
    agent.add_tax_rate("GST 5", "GST", 500).unwrap();
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();
    let shop = books("shop-tax");
    shop.add_tax_rate("GST 5", "GST", 1200).unwrap();
    let p = plan(&shop, &file, false);
    let bps = field_change(&p, "GST 5", "bps").unwrap();
    assert!(bps.sensitive);
    let mut ticked = p.ticked_keys();
    ticked.insert(bps.key.clone());
    shop.conn
        .execute(
            "INSERT INTO running_orders(id, table_id, status, opened_at) VALUES('o1', 't1', 'running', '2026-12-24T00:00:00Z')",
            [],
        )
        .unwrap();
    assert_eq!(shop.open_order_count().unwrap(), 1);
    let o = owner(&shop);
    assert_eq!(shop.apply_setup(&file, &p, &ticked, true, &o).unwrap_err(), ERR_OPEN_ORDERS);
    // Without the tax change the rest goes in.
    ticked.remove(&bps.key);
    shop.apply_setup(&file, &p, &ticked, true, &o).unwrap();
}

/// Everything a setup file must never touch: bills, payments, dues, open
/// orders, stock quantities and PINs, row by row.
fn trading(store: &Store) -> Vec<String> {
    let mut out = Vec::new();
    for (table, cols) in [
        ("sales", "*"),
        ("sale_lines", "*"),
        ("sale_payments", "*"),
        ("credit_ledger", "*"),
        ("payable_ledger", "*"),
        ("running_orders", "*"),
        ("running_lines", "*"),
        ("stock_movements", "*"),
        ("products", "id, stock_qty"),
        ("staff", "id, pin_hash, password_hash, role"),
    ] {
        let mut stmt = store.conn.prepare(&format!("SELECT {cols} FROM {table} ORDER BY 1")).unwrap();
        let n = stmt.column_count();
        let rows = stmt
            .query_map([], |r| {
                Ok((0..n)
                    .map(|i| match r.get_ref(i).unwrap() {
                        ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
                        other => format!("{other:?}"),
                    })
                    .collect::<Vec<_>>()
                    .join("|"))
            })
            .unwrap();
        for row in rows {
            out.push(format!("{table}: {}", row.unwrap()));
        }
    }
    out
}

/// Every row of `before` is still there, unchanged; what is new is only
/// what the import added (a dish not yet sold, staff with no PIN).
fn untouched(before: &[String], after: &[String], what: &str) {
    let missing: Vec<&String> = before.iter().filter(|r| !after.contains(r)).collect();
    assert!(missing.is_empty(), "{what} changed trading rows: {missing:#?}");
    for r in after.iter().filter(|r| !before.contains(r)) {
        let new_dish = r.starts_with("products: ") && r.ends_with("|Integer(-1)");
        let new_staff = r.starts_with("staff: ") && r.ends_with("|||waiter");
        assert!(new_dish || new_staff, "{what} added a trading row: {r}");
    }
}

#[test]
fn a_file_can_never_add_or_make_an_owner() {
    let agent = prepared_shop();
    let mut file = agent.export_setup(SetupKind::Setup, "").unwrap();
    // Written by hand: a second Owner, and Salim made the Owner.
    let mut boss = file.records.iter().find(|r| r.kind == "staff").unwrap().clone();
    boss.id = new_id();
    boss.fields.insert("name".into(), Value::from("Boss"));
    boss.fields.insert("role".into(), Value::from("owner"));
    file.records.push(boss);
    for r in file.records.iter_mut().filter(|r| text_of(&r.fields, "name") == "Salim") {
        r.fields.insert("role".into(), Value::from(" Owner "));
    }
    let file = round_trip(&file);
    assert!(file.records.iter().all(|r| !(r.kind == "staff" && text_of(&r.fields, "role").trim().eq_ignore_ascii_case("owner"))));

    let shop = books("no-owner");
    let o = owner(&shop);
    shop.add_staff("Salim", StaffRole::Waiter, "", "1111", &o).unwrap();
    let p = plan(&shop, &file, false);
    let mut ticked: HashSet<String> = p.changes.iter().map(|c| c.key.clone()).collect();
    ticked.retain(|k| !k.ends_with('?'));
    shop.apply_setup(&file, &p, &ticked, true, &o).unwrap();
    let owners: Vec<String> = shop.list_staff().unwrap().into_iter().filter(|s| s.is_owner()).map(|s| s.name).collect();
    assert_eq!(owners, vec![o.name.clone()]);
    let salim = shop.list_staff().unwrap().into_iter().find(|s| s.name == "Salim").unwrap();
    assert_eq!(salim.role, StaffRole::Waiter);
}

#[test]
fn a_failure_halfway_through_leaves_the_shop_as_it_was() {
    let agent = prepared_shop();
    let mut file = agent.export_setup(SetupKind::Setup, "").unwrap();
    // The dish's photo went missing on the way: applying fails at that dish,
    // after the category and station before it were already written.
    file.photos.clear();
    let shop = books("halfway");
    let roti = dish(&shop, "Butter Roti", 25);
    sell(&shop, &roti);
    let before_trading = trading(&shop);
    let before_cats = shop.list_categories().unwrap().len();
    let before_outbox: i64 = shop.conn.query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
    let p = plan(&shop, &file, false);
    let ticked: HashSet<String> = p.changes.iter().filter(|c| c.action != ChangeAction::Choose).map(|c| c.key.clone()).collect();
    let o = owner(&shop);
    assert!(shop.apply_setup(&file, &p, &ticked, true, &o).is_err());
    assert_eq!(trading(&shop), before_trading);
    assert_eq!(shop.list_categories().unwrap().len(), before_cats);
    assert!(product_named(&shop, "Chicken Masala").is_none());
    assert_eq!(product_named(&shop, "Butter Roti").unwrap().price, Money::from_rupees(25));
    let outbox: i64 = shop.conn.query_row("SELECT COUNT(*) FROM sync_outbox", [], |r| r.get(0)).unwrap();
    assert_eq!(outbox, before_outbox);
    assert!(shop.list_setup_imports().unwrap().is_empty());
}

#[test]
fn import_and_undo_never_touch_bills_dues_stock_open_orders_or_pins() {
    let agent = prepared_shop();
    let file = agent.export_setup(SetupKind::Setup, "").unwrap();
    let shop = books("trading");
    let o = owner(&shop);
    let mut roti = dish(&shop, "Butter Roti", 25);
    roti.stock_qty = 40;
    shop.upsert_product(&roti).unwrap();
    shop.add_staff("Salim", StaffRole::Waiter, "", "1111", &o).unwrap();
    sell(&shop, &roti);
    shop.conn
        .execute(
            "INSERT INTO running_orders(id, table_id, status, opened_at) VALUES('o1', 't1', 'running', '2026-12-24T00:00:00Z')",
            [],
        )
        .unwrap();
    let before = trading(&shop);
    let p = plan(&shop, &file, false);
    let ticked: HashSet<String> = p.changes.iter().filter(|c| c.action != ChangeAction::Choose).map(|c| c.key.clone()).collect();
    let (import, _) = shop.apply_setup(&file, &p, &ticked, true, &o).unwrap();
    untouched(&before, &trading(&shop), "the import");
    assert_eq!(product_named(&shop, "Butter Roti").unwrap().price, Money::from_rupees(20));

    // New sales after the import, of an imported dish and of the shop's own.
    let masala = product_named(&shop, "Chicken Masala").unwrap();
    sell(&shop, &masala);
    sell(&shop, &product_named(&shop, "Butter Roti").unwrap());
    let after_sales = trading(&shop);
    shop.undo_setup_import(&import, &o).unwrap();
    untouched(&after_sales, &trading(&shop), "undo");
    assert_eq!(product_named(&shop, "Butter Roti").unwrap().price, Money::from_rupees(25));
    // The imported dish is archived, not deleted: its bill still points at it.
    assert!(shop.list_products(true).unwrap().iter().any(|p| p.id == masala.id && p.archived));
}

/// The WhatsApp bill format and the bill SMS text travel with the setup,
/// like the Bill format; a shop that never set them gets nothing new.
#[test]
fn the_whatsapp_bill_format_and_bill_sms_travel_with_the_setup() {
    let agent = prepared_shop();
    let mut wa = agent.bill_slip_format().unwrap();
    wa.header = "WhatsApp copy".into();
    agent.set_whatsapp_bill_format(Some(&wa)).unwrap();
    agent.set_sms_bill_text("Thanks from {shop}, bill {bill_no} {total}").unwrap();
    let file = round_trip(&agent.export_setup(SetupKind::Setup, "Imran (Gotigin)").unwrap());

    let shop = books("bill-messages");
    let p = plan(&shop, &file, true);
    let o = owner(&shop);
    shop.apply_setup(&file, &p, &p.ticked_keys(), false, &o).unwrap();
    assert!(shop.whatsapp_bill_format_own());
    assert_eq!(shop.sms_bill_text_own(), "Thanks from {shop}, bill {bill_no} {total}");

    let plain = round_trip(&prepared_shop().export_setup(SetupKind::Setup, "Imran").unwrap());
    let other = books("bill-messages-none");
    let p = plan(&other, &plain, true);
    other.apply_setup(&plain, &p, &p.ticked_keys(), false, &owner(&other)).unwrap();
    assert!(!other.whatsapp_bill_format_own(), "it follows the bill");
    assert_eq!(other.sms_bill_text_own(), "");
}

/// Bill, KOT and print layouts travel in the setup file; the printers
/// themselves never do, and loading keeps the printers already here
/// (owner, 2027-01-01).
#[test]
fn print_layouts_move_with_the_setup_but_printers_stay() {
    use crate::print_share::{self as ps, DevicePrinters, NamedPrinter};
    let from = books("print-from");
    from.meta_set_for_test("bill_footer", Some("Thank you, visit again"));
    let base = ps::printers_dir_for_books(from.db_path());
    let mut printers = DevicePrinters::default();
    printers.printers.push(serde_json::from_value::<NamedPrinter>(serde_json::json!({"id": "p-old", "label": "Old RP80", "target": "RP80_Printer"})).unwrap());
    let mut small = printers.formats.iter().find(|f| f.id == ps::FORMAT_KOT).unwrap().clone();
    small.id = "kot-small".into();
    small.label = "Small KOT".into();
    small.em = 17.0;
    printers.formats.push(small);
    ps::write_device_printers(&base, &printers).unwrap();

    let file = round_trip(&from.export_setup(SetupKind::Setup, "Owner").unwrap());
    let text = serde_json::to_string(&file.records).unwrap();
    assert!(text.contains("Small KOT"));
    assert!(!text.contains("RP80_Printer") && !text.contains("Old RP80"), "a real printer went into the file");

    let to = books("print-to");
    let to_base = ps::printers_dir_for_books(to.db_path());
    let mut here = DevicePrinters::default();
    here.printers.push(serde_json::from_value::<NamedPrinter>(serde_json::json!({"id": "p-new", "label": "New Epson", "target": "EPSON"})).unwrap());
    ps::write_device_printers(&to_base, &here).unwrap();

    let p = plan(&to, &file, false);
    let layout = p
        .changes
        .iter()
        .find(|c| p.records[c.record].label == "print_format.kot-small")
        .expect("the print layout is offered");
    assert!(layout.ticked && !layout.sensitive);
    let o = owner(&to);
    let (import, _) = to.apply_setup(&file, &p, &p.ticked_keys(), false, &o).unwrap();
    let after = ps::load_device_printers(&to_base);
    assert!(after.formats.iter().any(|f| f.id == "kot-small" && f.em == 17.0));
    assert_eq!(after.printers.len(), 1);
    assert_eq!(after.printers[0].label, "New Epson");
    assert_eq!(to.bill_footer().unwrap(), "Thank you, visit again");

    to.undo_setup_import(&import, &o).unwrap();
    let undone = ps::load_device_printers(&to_base);
    assert!(!undone.formats.iter().any(|f| f.id == "kot-small"));
    assert_eq!(undone.printers[0].label, "New Epson");
}

/// A setup file from before print layouts were carried still loads.
#[test]
fn an_older_setup_file_without_print_layouts_still_loads() {
    let from = books("print-old");
    from.meta_set_for_test("bill_footer", Some("Old footer"));
    let mut file = from.export_setup(SetupKind::Setup, "Owner").unwrap();
    file.records.retain(|r| !r.id.starts_with("print_format."));
    let file = round_trip(&file);
    let to = books("print-old-to");
    let p = plan(&to, &file, false);
    let o = owner(&to);
    to.apply_setup(&file, &p, &p.ticked_keys(), false, &o).unwrap();
    assert_eq!(to.bill_footer().unwrap(), "Old footer");
}
