//! Books written by the published Khaynjo 1.0.10 open under this build
//! (readiness A6, `docs/DATA_COMPAT.md`).
//!
//! `fixtures/books-1.0.10.sqlite3.gz` is not a hand-made schema-1 file: the
//! 1.0.10 store itself wrote it (gotigin/kumkaj-monorepo at 9734ac3, the
//! commit that set version 1.0.10 / Play version_code 8), through
//! `fixtures/make_books_1_0_10.rs` — counter sales in cash, UPI and a split,
//! a void, a refund, a credit customer part settled, table D1 sent twice and
//! paid, D2 sent and still eating, D3 picked and not sent, stock counted
//! and bought in, an expense and a day close. Never regenerate it with this
//! build: its worth is that an older build wrote it.
use flate2::read::GzDecoder;
use kumkaj_khaynjo::domain::{new_id, Cart, PayMethod, RunningOrder, StaffMember};
use kumkaj_khaynjo::store::{check_backup_file, Store, SCHEMA_VERSION};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// sha256 of the uncompressed file as 1.0.10 left it.
const FIXTURE_SHA256: &str = "6c1feb7cd19a542eeeb107e6eec8489262d9fe5111cc62dff8e14ca5da8bf97f";

/// A fresh folder holding an untouched copy of the 1.0.10 books.
fn books_from_1_0_10() -> (PathBuf, PathBuf) {
    let gz = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/books-1.0.10.sqlite3.gz");
    let mut bytes = Vec::new();
    GzDecoder::new(std::fs::File::open(&gz).unwrap()).read_to_end(&mut bytes).unwrap();
    assert_eq!(hex::encode(Sha256::digest(&bytes)), FIXTURE_SHA256, "the 1.0.10 fixture was changed");
    let dir = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-1.0.10-{}", new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("books.sqlite3");
    std::fs::write(&path, bytes).unwrap();
    (dir, path)
}

fn staff(store: &Store, name: &str) -> StaffMember {
    store.list_staff().unwrap().into_iter().find(|s| s.name == name).unwrap()
}

fn table_id(store: &Store, name: &str) -> String {
    store.list_tables().unwrap().into_iter().find(|t| t.name == name).unwrap().id
}

/// The till's ticket for a table: its running order as a cart.
fn order_cart(order: &RunningOrder) -> Cart {
    Cart { lines: order.to_cart_lines(), ..Default::default() }
}

fn pre_migrate_snapshots(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.join("backups")) else { return Vec::new() };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("pre-migrate-v1-to-v"))
        .collect()
}

#[test]
fn books_written_by_1_0_10_open_whole_and_keep_trading() {
    let (dir, path) = books_from_1_0_10();
    let store = Store::open_path(&path).unwrap();
    assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);

    // The upgrade left a copy of the books as they were, and that copy
    // passes the checks a restore makes.
    let snapshots = pre_migrate_snapshots(&dir);
    assert_eq!(snapshots.len(), 1, "{snapshots:?}");
    check_backup_file(&snapshots[0]).unwrap();
    let old: String = rusqlite::Connection::open(&snapshots[0])
        .unwrap()
        .query_row("SELECT value FROM meta WHERE key = 'schema_version'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(old, "1", "the snapshot is the books before the upgrade");

    // Every sale, with its lines, its total and its state.
    let mut sales = store.recent_sales(500).unwrap();
    sales.sort_by(|a, b| a.invoice_no.cmp(&b.invoice_no));
    let seen: Vec<(&str, i64, &str, usize)> = sales
        .iter()
        .map(|s| (s.invoice_no.as_str(), s.total_paise, s.status.as_str(), store.sale_lines(&s.id).unwrap().len()))
        .collect();
    assert_eq!(
        seen,
        [
            ("INV-MAIN-000001", 24_000, "completed", 2), // 2 Chaas + 3 Gulab Jamun, cash
            ("INV-MAIN-000002", 20_000, "completed", 1), // Thali, UPI
            ("INV-MAIN-000003", 29_000, "completed", 2), // Paneer Tikka + Chaas, cash + card
            ("INV-MAIN-000004", 3_000, "voided", 1),
            ("INV-MAIN-000005", 6_000, "refunded", 1),
            ("INV-MAIN-000006", 40_000, "completed", 1), // 2 Thali on account
            ("INV-MAIN-000007", 26_000, "completed", 1), // Paneer Tikka on account
            ("INV-MAIN-000008", 46_000, "completed", 2), // table D1
            ("INV-MAIN-000009", 3_000, "completed", 1),  // after the day close
        ]
    );

    // Staff still sign in with the PINs they had.
    let mona = staff(&store, "Mona");
    assert!(store.authenticate_staff_pin(&mona.id, "9999").unwrap().is_some());
    assert!(store.authenticate_staff_pin(&mona.id, "1234").unwrap().is_none());
    let (owner, cashier, waiter) = (
        store.list_staff().unwrap().into_iter().find(|s| s.is_owner()).unwrap(),
        staff(&store, "Cash"),
        staff(&store, "Wasim"),
    );
    assert!(store.authenticate_staff_pin(&waiter.id, "2222").unwrap().is_some());

    // The credit customer still owes ₹360 (₹660 on account, ₹300 paid).
    let sharma = store.list_customers().unwrap().into_iter().find(|c| c.name == "Sharma Family").unwrap();
    assert_eq!(store.customer_balance(&sharma.id).unwrap(), 36_000);

    // Reports read the old rows.
    store.today_totals().unwrap();
    store.day_close_summary().unwrap();
    store.books_overview().unwrap();
    assert!(!store.list_purchases(50).unwrap().is_empty());
    assert!(store.list_audit(100_000).unwrap().len() >= 23);

    // The tables left open under 1.0.10 carry on under this build.
    let d2 = table_id(&store, "D2");
    let order = store.running_order(&d2).unwrap().expect("D2 was still eating");
    assert_eq!(order.live_lines().count(), 2);
    let bill = order_cart(&order);
    let paid = store.finalize_sale(&bill.to_sale_draft().unwrap(), PayMethod::Cash, Some(&d2), None, &cashier).unwrap();
    assert_eq!((paid.total_paise, paid.invoice_no.as_str()), (29_000, "INV-MAIN-000010"), "numbering carries on");
    assert!(store.running_order(&d2).unwrap().is_none());

    let d3 = table_id(&store, "D3");
    let order = store.running_order(&d3).unwrap().expect("D3 had a dish picked");
    let kot = order_cart(&order);
    store.send_kot(&kot.to_kot_draft().unwrap(), Some(&d3), &waiter).unwrap();
    let order = store.running_order(&d3).unwrap().unwrap();
    assert!(order.live_lines().all(|l| !l.kot_id.is_empty()), "the dish went to the kitchen once");
    let bill = order_cart(&order);
    let paid = store.finalize_sale(&bill.to_sale_draft().unwrap(), PayMethod::Upi, Some(&d3), None, &cashier).unwrap();
    assert_eq!(paid.total_paise, 20_000);

    store.settle_credit(&sharma.id, 36_000, PayMethod::Cash, &owner, "settled").unwrap();
    assert_eq!(store.customer_balance(&sharma.id).unwrap(), 0);
    store.commit_day_close(&owner).unwrap();
    drop(store);

    // The upgraded books, opened as a new process would (a copy at a path this
    // process never opened): nothing more to upgrade, nothing to snapshot.
    let dir2 = kumkaj_khaynjo::test_dirs::run_root().join(format!("khaynjo-1.0.10-again-{}", new_id()));
    std::fs::create_dir_all(&dir2).unwrap();
    for ext in ["", "-wal", "-shm"] {
        let from = PathBuf::from(format!("{}{ext}", path.display()));
        if from.exists() {
            std::fs::copy(&from, dir2.join(format!("books.sqlite3{ext}"))).unwrap();
        }
    }
    let again = Store::open_path(&dir2.join("books.sqlite3")).unwrap();
    assert_eq!(again.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(again.recent_sales(500).unwrap().len(), 11);
    assert_eq!(again.customer_balance(&sharma.id).unwrap(), 0);
    drop(again);
    assert!(pre_migrate_snapshots(&dir2).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}
