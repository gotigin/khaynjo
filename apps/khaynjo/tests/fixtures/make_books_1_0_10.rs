// NOT BUILT HERE. Kept so anyone can see how books-1.0.10.sqlite3.gz was
// made. It compiles only against the Khaynjo 1.0.10 tree: in
// gotigin/kumkaj-monorepo, `git checkout 9734ac3`, `./scripts/setup-makepad.sh`,
// copy this file to apps/khaynjo/tests/, then
//   A6_OUT=/tmp/books-1.0.10.sqlite3 cargo test -p kumkaj-khaynjo --test make_books_1_0_10 -- --nocapture
// and `gzip -9` the file. Cargo does not build files in tests/fixtures/.
use kumkaj_khaynjo::domain::{new_id, Cart, Money, PayMethod, Product, StaffRole};
use kumkaj_khaynjo::store::Store;

#[test]
fn make_books_like_a_shop() {
    let Ok(out) = std::env::var("A6_OUT") else { return };
    let path = std::path::PathBuf::from(out);
    let _ = std::fs::remove_file(&path);
    let store = Store::open_path(&path).unwrap();
    let owner = store.list_staff().unwrap().into_iter().next().unwrap();
    store.add_staff("Mona", StaffRole::Manager, "Manager", "9999", &owner).unwrap();
    store.add_staff("Cash", StaffRole::Cashier, "Cashier", "1111", &owner).unwrap();
    store.add_staff("Wasim", StaffRole::Waiter, "Captain", "2222", &owner).unwrap();
    let staff = store.list_staff().unwrap();
    let who = |n: &str| staff.iter().find(|s| s.name == n).unwrap().clone();
    let (cashier, waiter) = (who("Cash"), who("Wasim"));

    for (name, rupees) in [("Thali", 200), ("Chaas", 30), ("Paneer Tikka", 260), ("Gulab Jamun", 60)] {
        store.upsert_product(&Product::new_basic(new_id(), name, Money::from_rupees(rupees))).unwrap();
    }
    let products = store.list_products(false).unwrap();
    let dish = |n: &str| products.iter().find(|p| p.name == n).unwrap().clone();
    store.add_tables_range("D", 1, 4, "Dine In").unwrap();
    let table = |n: &str| store.list_tables().unwrap().into_iter().find(|t| t.name == n).unwrap();
    let cart_of = |items: &[(&str, usize)]| {
        let mut cart = Cart::default();
        for (n, k) in items {
            for _ in 0..*k {
                cart.add_or_bump(&dish(n));
            }
        }
        cart
    };

    // Stock: Gulab Jamun counted, then bought in.
    store.set_product_stock_qty(&dish("Gulab Jamun").id, 40_000).unwrap();
    store
        .record_purchase("Mithai Bhandar", &[(dish("Gulab Jamun").id.clone(), 20_000, 2_500)], "Diwali stock", &owner)
        .unwrap();

    // Counter sales: cash, UPI, a split, one voided, one refunded.
    let cash = store
        .finalize_sale(&cart_of(&[("Chaas", 2), ("Gulab Jamun", 3)]).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &cashier)
        .unwrap();
    let upi = store
        .finalize_sale(&cart_of(&[("Thali", 1)]).to_sale_draft().unwrap(), PayMethod::Upi, None, None, &cashier)
        .unwrap();
    let split_draft = cart_of(&[("Paneer Tikka", 1), ("Chaas", 1)]).to_sale_draft().unwrap();
    let split_total = split_draft.total_paise;
    store
        .finalize_sale_tenders(&split_draft, &[(PayMethod::Cash, 10_000), (PayMethod::Card, split_total - 10_000)], None, None, &cashier)
        .unwrap();
    let voided = store
        .finalize_sale(&cart_of(&[("Chaas", 1)]).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &cashier)
        .unwrap();
    store.void_sale(&voided.id, "rang up twice", &owner).unwrap();
    let refunded = store
        .finalize_sale(&cart_of(&[("Gulab Jamun", 1)]).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &cashier)
        .unwrap();
    store.refund_sale(&refunded.id, "guest returned it", &owner).unwrap();

    // A credit customer: two bills on account, part settled.
    let sharma = store.add_customer_kind("Sharma Family", "9800000001", "Customer").unwrap();
    store
        .finalize_sale(&cart_of(&[("Thali", 2)]).to_sale_draft().unwrap(), PayMethod::Credit, None, Some(&sharma.id), &cashier)
        .unwrap();
    store
        .finalize_sale(&cart_of(&[("Paneer Tikka", 1)]).to_sale_draft().unwrap(), PayMethod::Credit, None, Some(&sharma.id), &cashier)
        .unwrap();
    store.settle_credit(&sharma.id, 30_000, PayMethod::Upi, &owner, "part payment").unwrap();

    // Tables: D1 sent twice and paid; D2 sent and still eating; D3 picked, not sent.
    let d1 = table("D1");
    store.send_kot(&cart_of(&[("Thali", 2)]).to_kot_draft().unwrap(), Some(&d1.id), &waiter).unwrap();
    store.send_kot(&cart_of(&[("Chaas", 2)]).to_kot_draft().unwrap(), Some(&d1.id), &waiter).unwrap();
    let order = store.running_order(&d1.id).unwrap().unwrap();
    let mut bill = Cart::default();
    bill.lines = order.to_cart_lines();
    store.finalize_sale(&bill.to_sale_draft().unwrap(), PayMethod::Cash, Some(&d1.id), None, &cashier).unwrap();
    let d2 = table("D2");
    store.send_kot(&cart_of(&[("Paneer Tikka", 1), ("Chaas", 1)]).to_kot_draft().unwrap(), Some(&d2.id), &waiter).unwrap();
    let d3 = table("D3");
    store.bump_pending_product(&d3.id, &dish("Thali"), 1000, "", &waiter).unwrap();

    // Money out.
    store.add_expense(45_000, "Gas", "cylinder", &owner).unwrap();

    // Close yesterday's day, then one more cash sale after it.
    store.commit_day_close(&owner).unwrap();
    store
        .finalize_sale(&cart_of(&[("Chaas", 1)]).to_sale_draft().unwrap(), PayMethod::Cash, None, None, &cashier)
        .unwrap();

    let sales = store.recent_sales(500).unwrap();
    println!("A6 schema {}", store.schema_version().unwrap());
    println!("A6 sales {}", sales.len());
    for s in &sales {
        println!("A6 sale {} {} {} {} lines={}", s.invoice_no, s.total_paise, s.status, s.id, store.sale_lines(&s.id).unwrap().len());
    }
    for t in store.list_tables().unwrap() {
        if let Some(o) = store.running_order(&t.id).unwrap() {
            println!("A6 open {} live={} total={}", t.name, o.live_lines().count(), t.running_total_paise);
        }
    }
    println!("A6 sharma {}", store.customer_balance(&sharma.id).unwrap());
    println!("A6 cash upi {} {}", cash.id, upi.id);
    println!("A6 voided {} refunded {}", voided.id, refunded.id);
    println!("A6 audit {}", store.list_audit(100_000).unwrap().len());
    drop(store);
}
