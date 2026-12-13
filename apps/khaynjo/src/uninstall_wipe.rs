//! Desktop uninstall / "Delete books data" helpers.
//!
//! Three independent categories (owner-facing):
//! - **trading** — business records (sales, payments, day books); keeps shop setup
//! - **schema** — shop setup databases (products, stations, staff, brand, empty books)
//! - **ui** — screen preferences (sidebar, amount eyes, window size, language)
//!
//! Invoked as `kumkaj-khaynjo.exe --uninstall-wipe <trading|schema|ui|…>`
//! before the MSI removes the exe (CustomAction runs Before="RemoveFiles").
//!
//! Two scopes:
//! - [`run`] — the whole install (uninstall: the app itself is going away).
//! - [`run_for_books`] — the one shop that is open (Settings → Backup). One
//!   install may hold several shops, each with its own Owner PIN; a PIN proves
//!   ownership of one shop only, so that wipe never reaches a sibling's books.

use crate::local_servers::{self, DB_FILENAME};
use crate::store::{self, Store};
use std::fs;
use std::path::{Path, PathBuf};

pub const ARG: &str = "--uninstall-wipe";

/// If argv requests an uninstall wipe, run it and return `true` (caller exits).
pub fn try_run() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some(ARG) {
        return false;
    }
    let mut trading = false;
    let mut schema = false;
    let mut ui = false;
    for a in args {
        match a.as_str() {
            "trading" | "data" | "records" => trading = true,
            "schema" | "setup" => schema = true,
            "ui" | "prefs" | "preferences" => ui = true,
            "all" => {
                trading = true;
                schema = true;
                ui = true;
            }
            _ => {}
        }
    }
    if !trading && !schema && !ui {
        return true;
    }
    let _ = run(trading, schema, ui);
    true
}

pub fn run(trading: bool, schema: bool, ui: bool) -> Result<(), String> {
    let base = store::data_dir()?;
    if !base.exists() {
        return Ok(());
    }
    if schema {
        wipe_schema(&base)?;
    } else if trading {
        wipe_trading(&base)?;
    }
    if ui {
        wipe_ui(&base, /*dbs_remain*/ !schema)?;
    }
    let _ = remove_dir_if_empty(&base);
    Ok(())
}

/// In-app Owner wipe: only the shop whose books file is `db`.
///
/// The caller has already checked that shop's Owner PIN and, for a `schema`
/// wipe, dropped its open `Store` (the files are deleted). Other shops on
/// this install keep their books, backups, attachments and screen preferences.
pub fn run_for_books(
    base: &Path,
    db: &Path,
    trading: bool,
    schema: bool,
    ui: bool,
) -> Result<(), String> {
    // Files in the install-level `backups/` folder carry no shop id (older
    // "Back up now" copies, outlet snapshots). They go only when no other
    // shop on this install could have written them.
    let only_shop = other_shops_on_install(base, db)? == 0;
    if schema {
        wipe_schema_for_books(base, db)?;
    } else if trading {
        wipe_trading_for_books(db)?;
    }
    if (schema || trading) && only_shop {
        let _ = remove_tree(base.join("backups"));
    }
    if ui {
        // Install-level screen prefs (language, window size, last Server/Client
        // hint, diagnostics) carry no shop id — clear them only when this is
        // the only shop left. In-books UI prefs still belong to the open shop.
        if only_shop {
            wipe_ui_device_files(base);
        }
        if !schema {
            Store::open_path(db)?.uninstall_wipe_ui_prefs()?;
        }
    }
    Ok(())
}

/// Registered shops on this install other than the one at `db`.
fn other_shops_on_install(base: &Path, db: &Path) -> Result<usize, String> {
    Ok(local_servers::list_local_servers(base)?
        .iter()
        .filter(|s| local_servers::server_db_path(base, &s.id) != db)
        .count())
}

fn wipe_trading_for_books(db: &Path) -> Result<(), String> {
    Store::open_path(db)?.uninstall_wipe_trading_data()?;
    if let Some(dir) = db.parent() {
        let _ = remove_tree(dir.join("attachments"));
        let _ = remove_tree(dir.join("backups"));
        let _ = remove_tree(dir.join("labels"));
    }
    Ok(())
}

fn wipe_schema_for_books(base: &Path, db: &Path) -> Result<(), String> {
    if let Some(id) = local_servers::server_id_for_db(base, db)? {
        // Registry row + `servers/{id}/`: books, backups, attachments, printers.
        return local_servers::delete_local_server(base, &id);
    }
    if db == local_servers::client_db_path(base) {
        return remove_tree(base.join("client")).map_err(|e| e.to_string());
    }
    // Books outside the registry (older layouts): the file and its sidecars.
    for suffix in ["", "-wal", "-shm"] {
        let mut name = db.as_os_str().to_os_string();
        name.push(suffix);
        let _ = fs::remove_file(PathBuf::from(name));
    }
    Ok(())
}

/// Screen preferences kept beside the books for the whole device (window
/// size, app language, last Server/Client hint, diagnostics).
fn wipe_ui_device_files(base: &Path) {
    let _ = fs::remove_file(base.join("window_geom.json"));
    let _ = fs::remove_file(base.join("app_language.json"));
    let _ = fs::remove_file(base.join("last_session_mode.json"));
    crate::diag::wipe_dir(base);
}

fn wipe_ui(base: &Path, clear_db_meta: bool) -> Result<(), String> {
    wipe_ui_device_files(base);
    if clear_db_meta {
        for db in books_db_paths(base) {
            if let Ok(store) = Store::open_path(&db) {
                let _ = store.uninstall_wipe_ui_prefs();
            }
        }
    }
    Ok(())
}

fn wipe_trading(base: &Path) -> Result<(), String> {
    for db in books_db_paths(base) {
        if let Ok(store) = Store::open_path(&db) {
            let _ = store.uninstall_wipe_trading_data();
        }
        if let Some(dir) = db.parent() {
            let _ = remove_tree(dir.join("attachments"));
            let _ = remove_tree(dir.join("backups"));
            let _ = remove_tree(dir.join("labels"));
        }
    }
    let _ = remove_tree(base.join("backups"));
    Ok(())
}

fn wipe_schema(base: &Path) -> Result<(), String> {
    let _ = remove_tree(base.join("servers"));
    let _ = remove_tree(base.join("client"));
    let _ = fs::remove_file(base.join("servers.json"));
    let _ = remove_tree(base.join("backups"));
    if let Ok(entries) = fs::read_dir(base) {
        for e in entries.flatten() {
            let p = e.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with(".sqlite3")
                || name.ends_with(".sqlite3-wal")
                || name.ends_with(".sqlite3-shm")
            {
                let _ = fs::remove_file(&p);
            }
        }
    }
    Ok(())
}

fn books_db_paths(base: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let servers = base.join("servers");
    if let Ok(entries) = fs::read_dir(&servers) {
        for e in entries.flatten() {
            let db = e.path().join(DB_FILENAME);
            if db.is_file() {
                out.push(db);
            }
        }
    }
    let client = local_servers::client_db_path(base);
    if client.is_file() {
        out.push(client);
    }
    if let Ok(entries) = fs::read_dir(base) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("sqlite3") && p.is_file() {
                if !out.iter().any(|x| x == &p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn remove_tree(path: PathBuf) -> std::io::Result<()> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn remove_dir_if_empty(path: &Path) -> std::io::Result<()> {
    if path.is_dir() && fs::read_dir(path)?.next().is_none() {
        fs::remove_dir(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_base() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = crate::test_dirs::run_root().join(format!("khaynjo-uninstall-wipe-{nanos}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn schema_wipe_keeps_ui_files() {
        let base = temp_base();
        fs::write(base.join("window_geom.json"), "{}").unwrap();
        fs::write(base.join("app_language.json"), "{}").unwrap();
        let (info, store) = local_servers::create_local_server(&base, "Desk").unwrap();
        drop(store);
        assert!(local_servers::server_db_path(&base, &info.id).is_file());
        wipe_schema(&base).unwrap();
        assert!(!base.join("servers").exists());
        assert!(!base.join("servers.json").exists());
        assert!(base.join("window_geom.json").is_file());
        assert!(base.join("app_language.json").is_file());
        let _ = fs::remove_dir_all(base);
    }

    /// One shop with a dish and a paid bill; returns the bill's id.
    fn shop_with_a_sale(store: &Store) -> String {
        use crate::domain::{new_id, Cart, Money, PayMethod, Product};

        let owner = store.list_staff().unwrap().into_iter().next().unwrap();
        store
            .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(120)))
            .unwrap();
        let dish = store.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&dish);
        store
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap()
            .id
    }

    /// The in-app wipe belongs to one shop. With two shops on one install,
    /// wiping the first one's records and then its setup leaves the second
    /// shop's books, backups and the shared backups folder exactly as they were.
    #[test]
    fn books_wipe_leaves_other_shops_alone() {
        let base = temp_base();
        let (a, store_a) = local_servers::create_local_server(&base, "Tea stall").unwrap();
        let (b, store_b) = local_servers::create_local_server(&base, "Restaurant desk").unwrap();
        let sale_a = shop_with_a_sale(&store_a);
        let sale_b = shop_with_a_sale(&store_b);
        store_b.set_nav_order_csv("sell,books").unwrap();
        let db_a = store_a.db_path().to_path_buf();
        let db_b = store_b.db_path().to_path_buf();
        let own_a = store_a.auto_backup_dir().join("kumkaj-backup-a.sqlite3");
        let own_b = store_b.auto_backup_dir().join("kumkaj-backup-b.sqlite3");
        store_a.backup_to(&own_a).unwrap();
        store_b.backup_to(&own_b).unwrap();
        let shared = base.join("backups").join("branch_snapshot_CITY_2026-12-05.json");
        fs::create_dir_all(shared.parent().unwrap()).unwrap();
        fs::write(&shared, "{}").unwrap();
        drop(store_a);
        drop(store_b);

        // Business records of the tea stall only.
        run_for_books(&base, &db_a, true, false, false).unwrap();
        let store_a = Store::open_path(&db_a).unwrap();
        assert!(store_a.get_sale(&sale_a).unwrap().is_none());
        assert_eq!(store_a.list_products(false).unwrap().len(), 1, "setup is kept");
        assert!(!own_a.exists(), "its own backups hold those records too");
        drop(store_a);
        let store_b = Store::open_path(&db_b).unwrap();
        assert!(store_b.get_sale(&sale_b).unwrap().is_some());
        drop(store_b);
        assert!(own_b.is_file());
        assert!(shared.is_file(), "the shared folder may be the other shop's");

        // Install-level screen prefs must survive while another shop remains.
        fs::write(base.join("window_geom.json"), "{}").unwrap();
        fs::write(base.join("app_language.json"), "{\"language\":\"hi\"}").unwrap();
        fs::write(base.join("last_session_mode.json"), "server").unwrap();

        // Shop setup (and this shop's screen preferences) of the tea stall only.
        run_for_books(&base, &db_a, false, true, true).unwrap();
        assert!(!db_a.exists());
        assert!(!db_a.parent().unwrap().exists());
        let left = local_servers::list_local_servers(&base).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, b.id);
        assert_ne!(left[0].id, a.id);
        let store_b = Store::open_path(&db_b).unwrap();
        assert!(store_b.get_sale(&sale_b).unwrap().is_some());
        assert_eq!(store_b.list_products(false).unwrap().len(), 1);
        assert_eq!(store_b.nav_order_csv().unwrap().as_deref(), Some("sell,books"));
        drop(store_b);
        assert!(own_b.is_file());
        assert!(shared.is_file());
        assert!(
            base.join("window_geom.json").is_file(),
            "window size is install-wide; other shop still needs it"
        );
        assert!(
            base.join("app_language.json").is_file(),
            "app language is install-wide; other shop still needs it"
        );
        assert!(base.join("last_session_mode.json").is_file());
        let _ = fs::remove_dir_all(base);
    }

    /// With a single shop on the install the in-app wipe still clears the
    /// install-level backups folder: nobody else could have written it.
    #[test]
    fn books_wipe_of_the_only_shop_clears_shared_backups() {
        let base = temp_base();
        fs::write(base.join("window_geom.json"), "{}").unwrap();
        let (_info, store) = local_servers::create_local_server(&base, "Desk").unwrap();
        let sale = shop_with_a_sale(&store);
        store.set_nav_order_csv("sell,books").unwrap();
        let db = store.db_path().to_path_buf();
        let old_manual = base.join("backups").join("kumkaj-backup-20261101-101010.sqlite3");
        store.backup_to(&old_manual).unwrap();
        drop(store);

        run_for_books(&base, &db, true, false, true).unwrap();
        assert!(!base.join("backups").exists());
        assert!(!base.join("window_geom.json").exists());
        let store = Store::open_path(&db).unwrap();
        assert!(store.get_sale(&sale).unwrap().is_none());
        assert!(store.nav_order_csv().unwrap().is_none());
        drop(store);

        run_for_books(&base, &db, false, true, false).unwrap();
        assert!(!db.exists());
        assert!(local_servers::list_local_servers(&base).unwrap().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    /// A Client's cache is not a registered shop: its wipe removes `client/`
    /// and leaves the shop servers on the same install alone.
    #[test]
    fn books_wipe_of_client_cache_leaves_servers_alone() {
        let base = temp_base();
        let (info, server) = local_servers::create_local_server(&base, "Desk").unwrap();
        drop(server);
        let client = local_servers::open_client_store(&base).unwrap();
        let client_db = client.db_path().to_path_buf();
        drop(client);
        assert!(client_db.is_file());

        run_for_books(&base, &client_db, false, true, false).unwrap();
        assert!(!base.join("client").exists());
        assert!(local_servers::server_db_path(&base, &info.id).is_file());
        assert_eq!(local_servers::list_local_servers(&base).unwrap().len(), 1);
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn ui_wipe_removes_json_and_meta() {
        let base = temp_base();
        fs::write(base.join("window_geom.json"), "{}").unwrap();
        let (_info, store) = local_servers::create_local_server(&base, "Desk").unwrap();
        store.set_nav_order_csv("sell,books").unwrap();
        let db = store.db_path().to_path_buf();
        drop(store);
        wipe_ui(&base, true).unwrap();
        assert!(!base.join("window_geom.json").exists());
        let store = Store::open_path(&db).unwrap();
        assert!(store.nav_order_csv().unwrap().is_none());
        let _ = fs::remove_dir_all(base);
    }
}
