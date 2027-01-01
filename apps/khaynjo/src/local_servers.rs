//! Local multi-server registry: one SQLite books file per shop on this install.
//!
//! One install may hold several shops (outlets or separate businesses). Each
//! is its own books file under `servers/{id}/` with its own menu, prices,
//! staff, Owner PIN, printers and backups; nothing is shared or merged between
//! them (vision §5). Server Mode creates the first server, or lists them so
//! the owner can open one or create another. Only one is open at a time, so
//! only one answers on the LAN. Client Mode uses a separate `client/` cache
//! and does not appear here.
//!
//! `servers.json` holds the list and which server was opened last (`active_id`).

use crate::domain::new_id;
use crate::store::{self, Store};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Books file name under `servers/{id}/` and `client/`.
pub const DB_FILENAME: &str = "khaynjo.sqlite3";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocalServerInfo {
    pub id: String,
    pub name: String,
    pub created_at: String,
    /// The id this shop shows under its name on every screen and gives its
    /// Clients (`lan_server_id`). The list tags a row with it, so two shops
    /// of one name can be told apart by the same id their header shows.
    /// Empty for a row listed before this was kept; filled when it is opened.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub shop_id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct RegistryFile {
    #[serde(default)]
    active_id: Option<String>,
    #[serde(default)]
    servers: Vec<LocalServerInfo>,
}

fn registry_path(base: &Path) -> PathBuf {
    base.join("servers.json")
}

fn servers_root(base: &Path) -> PathBuf {
    base.join("servers")
}

pub fn server_db_path(base: &Path, server_id: &str) -> PathBuf {
    servers_root(base).join(server_id).join(DB_FILENAME)
}

pub fn client_db_path(base: &Path) -> PathBuf {
    base.join("client").join(DB_FILENAME)
}

/// Whether `db_path` is Client Mode's cache of a shop's books
/// ([`client_db_path`]) rather than a shop's own books under `servers/`.
pub fn is_client_books(db_path: &Path) -> bool {
    db_path
        .parent()
        .and_then(|dir| dir.file_name())
        .is_some_and(|name| name == "client")
}

/// App-global language choice: ONE per install, shared by every shop
/// (server DB) and every staff role on this device. It deliberately lives
/// outside the per-shop books file — language is a property of the app on
/// this device, not of a business or a user. `follow_platform` true means
/// "follow the OS language"; otherwise `language` is a fixed catalogue code.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct AppLanguagePref {
    follow_platform: bool,
    language: String,
}

fn app_language_path(base: &Path) -> PathBuf {
    base.join("app_language.json")
}

/// The remembered app-global language choice, if the user has made one.
pub fn load_app_language(base: &Path) -> Option<(bool, String)> {
    let raw = fs::read_to_string(app_language_path(base)).ok()?;
    let pref: AppLanguagePref = serde_json::from_str(&raw).ok()?;
    Some((pref.follow_platform, pref.language))
}

/// Remember the language choice for the whole app on this device.
pub fn save_app_language(base: &Path, follow_platform: bool, language: &str) -> Result<(), String> {
    fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let pref = AppLanguagePref {
        follow_platform,
        language: language.into(),
    };
    let raw = serde_json::to_string_pretty(&pref).map_err(|e| e.to_string())?;
    fs::write(app_language_path(base), raw).map_err(|e| e.to_string())
}

/// Soft hint only: which mode this install used last (`server` / `client`).
/// Lives beside `app_language.json` — not inside either books file — so opening
/// Server never implies Client pairing is gone, and opening Client never implies
/// local Server books are gone. Both slots stay on disk independently.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct LastSessionModePref {
    mode: String,
}

fn last_session_mode_path(base: &Path) -> PathBuf {
    base.join("last_session_mode.json")
}

/// Last Server/Client *session* on this install, if any.
pub fn load_last_session_mode(base: &Path) -> Option<String> {
    let raw = fs::read_to_string(last_session_mode_path(base)).ok()?;
    let pref: LastSessionModePref = serde_json::from_str(&raw).ok()?;
    match pref.mode.trim() {
        "server" | "client" => Some(pref.mode.trim().to_string()),
        _ => None,
    }
}

/// Remember which mode was opened (hint for DeviceSetup status — both modes
/// stay available; this does not lock the device to one role).
pub fn save_last_session_mode(base: &Path, mode: &str) -> Result<(), String> {
    let mode = match mode.trim() {
        "server" | "client" => mode.trim(),
        _ => return Err("last session mode must be server or client".into()),
    };
    fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let pref = LastSessionModePref {
        mode: mode.into(),
    };
    let raw = serde_json::to_string_pretty(&pref).map_err(|e| e.to_string())?;
    fs::write(last_session_mode_path(base), raw).map_err(|e| e.to_string())
}

fn load_registry(base: &Path) -> Result<RegistryFile, String> {
    let path = registry_path(base);
    if !path.exists() {
        return Ok(RegistryFile::default());
    }
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

fn save_registry(base: &Path, reg: &RegistryFile) -> Result<(), String> {
    fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let path = registry_path(base);
    let raw = serde_json::to_string_pretty(reg).map_err(|e| e.to_string())?;
    fs::write(&path, raw).map_err(|e| e.to_string())
}

pub fn list_local_servers(base: &Path) -> Result<Vec<LocalServerInfo>, String> {
    Ok(load_registry(base)?.servers)
}

pub fn active_server_id(base: &Path) -> Result<Option<String>, String> {
    Ok(load_registry(base)?.active_id)
}

pub fn set_active_server_id(base: &Path, id: &str) -> Result<(), String> {
    let mut reg = load_registry(base)?;
    if !reg.servers.iter().any(|s| s.id == id) {
        return Err("Server not found".into());
    }
    reg.active_id = Some(id.into());
    save_registry(base, &reg)
}

/// Create a new local server (own directory + empty books), register it and
/// make it the active one. Servers already on this install are left untouched.
pub fn create_local_server(base: &Path, name: &str) -> Result<(LocalServerInfo, Store), String> {
    let id = new_id();
    let db = server_db_path(base, &id);
    if let Some(parent) = db.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let store = Store::open_path(&db)?;
    let _ = store.set_device_role("server");
    // The id this shop shows under its name (header, Clients, list row).
    let shop_id = store.lan_server_id().unwrap_or_default();
    let label = {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            // An unnamed shop is listed by that same id, not by its folder's
            // (the row read "Server 164dff1f · eb51f20a").
            let shown = if shop_id.is_empty() { id.as_str() } else { shop_id.as_str() };
            let short = shown.chars().take(8).collect::<String>();
            format!("Server {short}")
        } else {
            trimmed.to_string()
        }
    };
    // A typed name is the restaurant's; the generated label only names the
    // server in the list (it once leaked into the header and the bills).
    if !name.trim().is_empty() && store.venue_title().unwrap_or_default().trim().is_empty() {
        let _ = store.set_venue_title(&label);
    }
    let info = LocalServerInfo {
        id: id.clone(),
        name: label,
        created_at: Local::now().to_rfc3339(),
        shop_id,
    };
    let mut reg = load_registry(base)?;
    reg.servers.push(info.clone());
    reg.active_id = Some(id);
    save_registry(base, &reg)?;
    Ok((info, store))
}

/// First-run: create the first Server by restoring a verified backup.
///
/// Reuses [`store::check_backup_file`] (meta.app = khaynjo, refuse newer schema)
/// and [`Store::restore_from_to_path`]. Refuses when a Server already exists —
/// Settings → Backup → Restore is the path once books are open.
pub fn create_local_server_from_backup(
    base: &Path,
    backup: &Path,
) -> Result<(LocalServerInfo, Store), String> {
    store::check_backup_file(backup)?;
    if !load_registry(base)?.servers.is_empty() {
        return Err(
            "This install already has a shop server — use Settings → Backup → Restore backup."
                .into(),
        );
    }
    let (info, empty) = create_local_server(base, "")?;
    let dest = empty.db_path().to_path_buf();
    drop(empty);
    let store = match Store::restore_from_to_path(backup, &dest) {
        Ok(store) => store,
        Err(e) => {
            // A restore that fails part-way must not leave an empty Server
            // behind: it would hide first-run Restore and block a retry.
            let _ = delete_local_server(base, &info.id);
            return Err(e);
        }
    };
    let _ = store.set_device_role("server");
    // Restored books already have a menu / Owner PIN — skip the template offer.
    let _ = store.set_app_template_offer_done();
    Ok((info, store))
}

pub fn open_server(base: &Path, server_id: &str) -> Result<Store, String> {
    if !load_registry(base)?.servers.iter().any(|s| s.id == server_id) {
        return Err("Server not found".into());
    }
    let path = server_db_path(base, server_id);
    if !path.exists() {
        return Err("Server database missing".into());
    }
    let store = Store::open_path(&path)?;
    let _ = store.set_device_role("server");
    // The server list names a shop the way its owner does: it may have been
    // created without a name, or renamed in Settings since it was listed.
    let listed = store.listing_name().unwrap_or_default();
    let listed = listed.trim();
    let mut reg = load_registry(base)?;
    let Some(row) = reg.servers.iter_mut().find(|s| s.id == server_id) else {
        return Err("Server not found".into());
    };
    if !listed.is_empty() && row.name != listed {
        row.name = listed.to_string();
    }
    if let Ok(shop_id) = store.lan_server_id() {
        row.shop_id = shop_id;
    }
    reg.active_id = Some(server_id.into());
    save_registry(base, &reg)?;
    Ok(store)
}

/// The registered server whose books file is `db`, if any. Lets a wipe or a
/// restore act on exactly the shop that is open, never on a sibling.
pub fn server_id_for_db(base: &Path, db: &Path) -> Result<Option<String>, String> {
    Ok(load_registry(base)?
        .servers
        .into_iter()
        .find(|s| server_db_path(base, &s.id) == db)
        .map(|s| s.id))
}

/// Owner-only gate before wiping a local server (vision §17).
/// Incomplete first-run shops (no Owner PIN yet) may be removed without a PIN.
/// Otherwise the Owner PIN for **that** server's books is required.
///
/// Errors for the PIN gate are locale keys (`owner_pin_remove_server` /
/// `only_owner_remove_server`) so the caller can translate them.
pub fn assert_owner_may_delete(base: &Path, server_id: &str, pin: &str) -> Result<(), String> {
    let path = server_db_path(base, server_id);
    if !path.exists() {
        return Err("Server database missing".into());
    }
    let store = Store::open_path(&path)?;
    if !store.owner_setup_complete().unwrap_or(false) {
        return Ok(());
    }
    let pin = pin.trim();
    if pin.is_empty() {
        return Err("owner_pin_remove_server".into());
    }
    match store.authenticate_owner_pin(pin)? {
        Some(_) => Ok(()),
        None => Err("only_owner_remove_server".into()),
    }
}

/// After a restore into an existing books path: if another registered shop on
/// this install already carries the same `books_id` (a sibling's backup was
/// restored into this shop), assign a fresh lineage so cloud sync cannot merge
/// two openable shops. USB/first-run restore into a brand-new sole server keeps
/// the backup's id (see `docs/KHAYNJO_SYNC_SPEC.md`).
///
/// Returns `true` when a new `books_id` was assigned.
pub fn ensure_unique_books_id_on_install(base: &Path, store: &Store) -> Result<bool, String> {
    let mine = store.books_id()?;
    let mine_path = store.db_path().to_path_buf();
    for row in list_local_servers(base)? {
        let path = server_db_path(base, &row.id);
        if path == mine_path || !path.exists() {
            continue;
        }
        let other = Store::open_path(&path)?;
        if other.books_id().ok().as_deref() == Some(mine.as_str()) {
            let _ = store.clone_as_new_shop_books_id()?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Where a shop's last backup goes when the shop is removed: beside the
/// `servers/` folder, so the removal (which deletes the shop's own folder,
/// its `backups/` included) cannot take it too.
pub fn removed_shops_dir(base: &Path) -> PathBuf {
    base.join("removed-shops")
}

/// Before a shop is removed, keep one full backup of it (books, photos,
/// attached files, printers) in [`removed_shops_dir`], so a removed shop can
/// be brought back with Restore backup (owner, 2027-01-01: servers are
/// removed and made again, and staff, printers and KOT format were lost).
/// `open` is the shop's open books when it is the one on screen. Returns the
/// file, or `None` when the books can't be opened at all (a damaged shop can
/// still be removed; there is nothing readable to keep).
pub fn keep_last_backup(
    base: &Path,
    server_id: &str,
    open: Option<&Store>,
) -> Result<Option<PathBuf>, String> {
    let name = load_registry(base)?
        .servers
        .into_iter()
        .find(|s| s.id == server_id)
        .map(|s| s.name)
        .unwrap_or_default();
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let short: String = server_id.chars().take(8).collect();
    let stem = if safe.is_empty() { short } else { format!("{safe}-{short}") };
    let dest = removed_shops_dir(base).join(format!(
        "{stem}-{}.sqlite3",
        Local::now().format("%Y%m%d-%H%M%S")
    ));
    let opened;
    let store = match open {
        Some(s) => s,
        None => {
            let path = server_db_path(base, server_id);
            match Store::open_path(&path) {
                Ok(s) => {
                    opened = s;
                    &opened
                }
                Err(_) => return Ok(None),
            }
        }
    };
    store.backup_to(&dest)?;
    Ok(Some(dest))
}

/// Drop a local server from the registry and delete its books directory.
/// Caller must close any open `Store` on that path first (SQLite file lock),
/// and must have passed [`assert_owner_may_delete`] (or equivalent) first.
pub fn delete_local_server(base: &Path, server_id: &str) -> Result<(), String> {
    let mut reg = load_registry(base)?;
    if !reg.servers.iter().any(|s| s.id == server_id) {
        return Err("Server not found".into());
    }
    reg.servers.retain(|s| s.id != server_id);
    if reg.active_id.as_deref() == Some(server_id) {
        reg.active_id = reg.servers.first().map(|s| s.id.clone());
    }
    save_registry(base, &reg)?;
    let dir = servers_root(base).join(server_id);
    if dir.exists() {
        crate::shop_lock::release(&dir);
        fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn open_client_store(base: &Path) -> Result<Store, String> {
    let path = client_db_path(base);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    Store::open_path(&path)
}

/// Client Mode open with Cancel: SQLite interrupt from the UI thread.
pub fn open_client_store_cancellable(
    base: &Path,
    register_interrupt: impl FnOnce(rusqlite::InterruptHandle),
) -> Result<Store, String> {
    let path = client_db_path(base);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    Store::open_path_cancellable(&path, register_interrupt)
}

/// The server opened last (`active_id`), else the first one in the list.
/// `None` when this install has no server yet.
pub fn active_or_first_server_id(base: &Path) -> Result<Option<String>, String> {
    let reg = load_registry(base)?;
    if let Some(id) = reg.active_id.clone()
        && reg.servers.iter().any(|s| s.id == id) {
            return Ok(Some(id));
        }
    Ok(reg.servers.first().map(|s| s.id.clone()))
}

/// Open the active server DB if one exists; otherwise `Err` so the shell can
/// wait for Server Mode create/pick (or Client Mode).
pub fn open_active_server(base: &Path) -> Result<Store, String> {
    let Some(id) = active_or_first_server_id(base)? else {
        return Err("No local server yet — choose Server Mode".into());
    };
    open_server(base, &id)
}

/// Resolve data dir then open active server (desktop boot).
pub fn open_default_server() -> Result<Store, String> {
    let dir = store::data_dir()?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_active_server(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// A restore that fails after the Server was created leaves the install
    /// at first run: no Server registered, nothing left on disk, retry allowed.
    #[test]
    fn failed_first_run_restore_leaves_no_server_behind() {
        let source_base = temp_base();
        let (_info, source) = create_local_server(&source_base, "Source desk").unwrap();
        let backup = source_base.join("other-page-size.sqlite3");
        source.backup_to(&backup).unwrap();
        drop(source);
        // A different page size passes the backup check, but SQLite cannot
        // copy it into WAL-mode books: a dependable mid-restore failure.
        {
            let conn = rusqlite::Connection::open(&backup).unwrap();
            conn.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA page_size=8192; VACUUM;")
                .unwrap();
        }
        assert!(store::check_backup_file(&backup).is_ok());

        let dest = temp_base();
        assert!(create_local_server_from_backup(&dest, &backup).is_err());
        assert!(active_or_first_server_id(&dest).unwrap().is_none());
        assert!(list_local_servers(&dest).unwrap().is_empty());
        let leftovers = fs::read_dir(servers_root(&dest)).map(|d| d.count()).unwrap_or(0);
        assert_eq!(leftovers, 0);
        let _ = fs::remove_dir_all(source_base);
        let _ = fs::remove_dir_all(dest);
    }

    fn temp_base() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = crate::test_dirs::run_root().join(format!("kumkaj-servers-{nanos}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn create_second_server_lists_both() {
        let base = temp_base();
        assert!(list_local_servers(&base).unwrap().is_empty());
        let (a, _) = create_local_server(&base, "Tea stall").unwrap();
        let (b, _) = create_local_server(&base, "Restaurant desk").unwrap();
        let list = list_local_servers(&base).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list.iter().any(|s| s.id == a.id && s.name == "Tea stall"));
        assert!(list.iter().any(|s| s.id == b.id && s.name == "Restaurant desk"));
        // The newest server is the active one until another is opened.
        assert_eq!(active_server_id(&base).unwrap().as_deref(), Some(b.id.as_str()));
        let opened = open_server(&base, &a.id).unwrap();
        assert!(opened.db_path().ends_with(DB_FILENAME));
        assert_eq!(active_server_id(&base).unwrap().as_deref(), Some(a.id.as_str()));
        assert_eq!(
            active_or_first_server_id(&base).unwrap().as_deref(),
            Some(a.id.as_str())
        );
        let _ = fs::remove_dir_all(base);
    }

    /// Two shops on one install are two books files: what one sells, names
    /// and locks with its Owner PIN never shows up in the other, and each
    /// keeps its own folder for backups and printers.
    #[test]
    fn two_servers_keep_separate_books() {
        use crate::domain::{Money, Product};

        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Tea stall").unwrap();
        let (b, store_b) = create_local_server(&base, "Restaurant desk").unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(store_a.db_path(), store_b.db_path());
        assert_ne!(store_a.books_id().unwrap(), store_b.books_id().unwrap());
        assert_ne!(store_a.auto_backup_dir(), store_b.auto_backup_dir());

        store_a
            .upsert_product(&Product::new_basic(new_id(), "Masala chai", Money::from_rupees(20)))
            .unwrap();
        store_a.complete_owner_setup("2468").unwrap();
        assert_eq!(store_a.list_products(false).unwrap().len(), 1);
        assert!(store_b.list_products(false).unwrap().is_empty());
        assert_eq!(store_a.venue_title().unwrap(), "Tea stall");
        assert_eq!(store_b.venue_title().unwrap(), "Restaurant desk");
        // A's Owner PIN is A's alone: B has no Owner yet and does not know it.
        assert!(store_a.owner_setup_complete().unwrap());
        assert!(!store_b.owner_setup_complete().unwrap());
        drop(store_a);
        drop(store_b);

        // Switching back and forth reopens each shop as it was left.
        let again_b = open_server(&base, &b.id).unwrap();
        assert!(again_b.list_products(false).unwrap().is_empty());
        drop(again_b);
        let again_a = open_server(&base, &a.id).unwrap();
        assert_eq!(again_a.list_products(false).unwrap().len(), 1);
        assert!(again_a.authenticate_owner_pin("2468").unwrap().is_some());
        assert_eq!(
            server_id_for_db(&base, again_a.db_path()).unwrap().as_deref(),
            Some(a.id.as_str())
        );
        let _ = fs::remove_dir_all(base);
    }

    /// The list must tell shops apart: a server made without a name shows its
    /// generated label only until the owner names the business, and a later
    /// rename shows the next time that shop is opened.
    #[test]
    fn server_list_shows_the_name_the_owner_gave() {
        let base = temp_base();
        let (unnamed, store) = create_local_server(&base, "").unwrap();
        assert!(store::is_generated_server_label(&unnamed.name));
        store.set_org_name("Rajdhani Foods").unwrap();
        drop(store);
        let (named, store) = create_local_server(&base, "Tea stall").unwrap();
        store.set_venue_title("Chai Point").unwrap();
        drop(store);

        drop(open_server(&base, &unnamed.id).unwrap());
        drop(open_server(&base, &named.id).unwrap());
        let list = list_local_servers(&base).unwrap();
        let name_of = |id: &str| list.iter().find(|s| s.id == id).unwrap().name.clone();
        assert_eq!(name_of(&unnamed.id), "Rajdhani Foods");
        assert_eq!(name_of(&named.id), "Chai Point");
        assert_eq!(active_server_id(&base).unwrap().as_deref(), Some(named.id.as_str()));
        let _ = fs::remove_dir_all(base);
    }

    /// The row's id tag is the one the shop's header shows (its LAN id), from
    /// the moment the shop is made — and a row written before the tag was
    /// kept gets it the next time that shop is opened.
    #[test]
    fn server_list_tags_a_row_with_the_id_its_header_shows() {
        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Chai Point").unwrap();
        let lan_a = store_a.lan_server_id().unwrap();
        drop(store_a);
        let (b, store_b) = create_local_server(&base, "Chai Point").unwrap();
        let lan_b = store_b.lan_server_id().unwrap();
        drop(store_b);
        assert_ne!(lan_a, lan_b);
        // An unnamed shop is listed by that id too, not by its folder's.
        let (c, store_c) = create_local_server(&base, "").unwrap();
        let lan_c: String = store_c.lan_server_id().unwrap().chars().take(8).collect();
        drop(store_c);
        assert_eq!(c.name, format!("Server {lan_c}"));
        assert!(store::is_generated_server_label(&c.name), "{}", c.name);
        let list = list_local_servers(&base).unwrap();
        let tag_of = |list: &[LocalServerInfo], id: &str| {
            list.iter().find(|s| s.id == id).unwrap().shop_id.clone()
        };
        assert_eq!(tag_of(&list, &a.id), lan_a);
        assert_eq!(tag_of(&list, &b.id), lan_b);

        // An older registry row carries no tag.
        let mut reg = load_registry(&base).unwrap();
        for row in reg.servers.iter_mut() {
            row.shop_id.clear();
        }
        save_registry(&base, &reg).unwrap();
        assert!(!fs::read_to_string(registry_path(&base)).unwrap().contains("shop_id"));
        drop(open_server(&base, &a.id).unwrap());
        let list = list_local_servers(&base).unwrap();
        assert_eq!(tag_of(&list, &a.id), lan_a);
        assert_eq!(tag_of(&list, &b.id), "");
        let _ = fs::remove_dir_all(base);
    }

    /// A removed shop leaves one full backup outside its own folder, and that
    /// backup opens with the shop's name and Owner PIN (it can be restored).
    #[test]
    fn removing_a_shop_keeps_a_last_backup_outside_its_folder() {
        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Rajdhani Non-Veg").unwrap();
        store_a.complete_owner_setup("1234").unwrap();
        store_a.set_org_name("Rajdhani Non-Veg").unwrap();
        drop(store_a);
        let kept = keep_last_backup(&base, &a.id, None).unwrap().unwrap();
        delete_local_server(&base, &a.id).unwrap();
        assert!(!server_db_path(&base, &a.id).exists());
        assert!(kept.is_file(), "{}", kept.display());
        assert!(kept.starts_with(removed_shops_dir(&base)));
        let name = kept.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("Rajdhani-Non-Veg-"), "{name}");
        let back = Store::open_path(&kept).unwrap();
        assert!(back.authenticate_owner_pin("1234").unwrap().is_some());
        // A shop whose books can't be opened can still go, with nothing kept.
        let (b, store_b) = create_local_server(&base, "Broken").unwrap();
        drop(store_b);
        fs::write(server_db_path(&base, &b.id), b"not a database").unwrap();
        assert!(keep_last_backup(&base, &b.id, None).unwrap().is_none());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn delete_server_drops_registry_and_files() {
        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Tea stall").unwrap();
        let (b, _) = create_local_server(&base, "Restaurant desk").unwrap();
        drop(store_a);
        assert_eq!(list_local_servers(&base).unwrap().len(), 2);
        // First-run incomplete: Owner PIN not required yet.
        assert_owner_may_delete(&base, &a.id, "").unwrap();
        delete_local_server(&base, &a.id).unwrap();
        let list = list_local_servers(&base).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, b.id);
        assert!(!server_db_path(&base, &a.id).exists());
        // The other shop's books are untouched and still the active ones.
        assert!(server_db_path(&base, &b.id).is_file());
        assert_eq!(active_server_id(&base).unwrap().as_deref(), Some(b.id.as_str()));
        let _ = fs::remove_dir_all(base);
    }

    /// Removing the server that was opened last hands "active" to one that is
    /// left; removing the last one leaves the install at first run.
    #[test]
    fn delete_active_server_falls_back_then_empties() {
        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Tea stall").unwrap();
        let (b, store_b) = create_local_server(&base, "Restaurant desk").unwrap();
        drop(store_a);
        drop(store_b);
        assert_eq!(active_server_id(&base).unwrap().as_deref(), Some(b.id.as_str()));
        delete_local_server(&base, &b.id).unwrap();
        assert_eq!(
            active_or_first_server_id(&base).unwrap().as_deref(),
            Some(a.id.as_str())
        );
        let reopened = open_active_server(&base).unwrap();
        assert_eq!(reopened.venue_title().unwrap(), "Tea stall");
        drop(reopened);
        delete_local_server(&base, &a.id).unwrap();
        assert!(list_local_servers(&base).unwrap().is_empty());
        assert!(active_or_first_server_id(&base).unwrap().is_none());
        assert!(open_active_server(&base).is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn delete_after_owner_setup_needs_owner_pin() {
        let base = temp_base();
        let (a, store) = create_local_server(&base, "Tea stall").unwrap();
        store.complete_owner_setup("2468").unwrap();
        drop(store);
        assert_eq!(
            assert_owner_may_delete(&base, &a.id, "").unwrap_err(),
            "owner_pin_remove_server"
        );
        assert_eq!(
            assert_owner_may_delete(&base, &a.id, "0000").unwrap_err(),
            "only_owner_remove_server"
        );
        assert_owner_may_delete(&base, &a.id, "2468").unwrap();
        delete_local_server(&base, &a.id).unwrap();
        assert!(list_local_servers(&base).unwrap().is_empty());
        let _ = fs::remove_dir_all(base);
    }

    /// Restoring shop A's backup into open shop B would otherwise leave two
    /// registered servers with the same cloud lineage.
    #[test]
    fn restore_into_sibling_rotates_colliding_books_id() {
        let base = temp_base();
        let (a, store_a) = create_local_server(&base, "Tea stall").unwrap();
        let id_a = store_a.books_id().unwrap();
        let backup = store_a.auto_backup_dir().join("a.sqlite3");
        store_a.backup_to(&backup).unwrap();
        drop(store_a);
        let (_b, store_b) = create_local_server(&base, "Restaurant desk").unwrap();
        let path_b = store_b.db_path().to_path_buf();
        let id_b_before = store_b.books_id().unwrap();
        assert_ne!(id_a, id_b_before);
        drop(store_b);
        let restored = Store::restore_from_to_path(&backup, &path_b).unwrap();
        assert_eq!(restored.books_id().unwrap(), id_a);
        assert!(ensure_unique_books_id_on_install(&base, &restored).unwrap());
        let id_b_after = restored.books_id().unwrap();
        assert_ne!(id_b_after, id_a);
        assert_ne!(id_b_after, id_b_before);
        // A's lineage is unchanged.
        let store_a = open_server(&base, &a.id).unwrap();
        assert_eq!(store_a.books_id().unwrap(), id_a);
        let _ = fs::remove_dir_all(base);
    }

    /// A server made without a name gets a generated label for the list,
    /// never as the restaurant's name (it once showed in the header and on
    /// bills as "Server af76697b"); books that already took it read as
    /// unnamed, and other devices list them by the business name.
    #[test]
    fn generated_server_label_is_not_the_restaurant_name() {
        let base = temp_base();
        let (unnamed, store) = create_local_server(&base, "").unwrap();
        assert!(store::is_generated_server_label(&unnamed.name), "{}", unnamed.name);
        assert_eq!(store.venue_title().unwrap(), "");
        assert_eq!(store.listing_name().unwrap(), "");
        store.set_org_name("Rajdhani Foods").unwrap();
        assert_eq!(store.listing_name().unwrap(), "Rajdhani Foods");
        store.set_venue_title(&unnamed.name).unwrap();
        assert_eq!(store.venue_title().unwrap(), "");
        drop(store);
        delete_local_server(&base, &unnamed.id).unwrap();
        let (_, named) = create_local_server(&base, "Rajdhani").unwrap();
        assert_eq!(named.venue_title().unwrap(), "Rajdhani");
        assert_eq!(named.listing_name().unwrap(), "Rajdhani");
        assert!(!store::is_generated_server_label("Server room"));
        assert!(!store::is_generated_server_label("Server af76697"));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn app_language_is_one_global_choice_per_install() {
        let base = temp_base();
        // Nothing picked yet: no remembered choice.
        assert!(load_app_language(&base).is_none());
        save_app_language(&base, false, "hi").unwrap();
        assert_eq!(load_app_language(&base), Some((false, "hi".to_string())));
        // Switching to follow-the-OS overwrites the same single slot.
        save_app_language(&base, true, "en").unwrap();
        assert_eq!(load_app_language(&base), Some((true, "en".to_string())));
        // Corrupt file reads as "no choice" instead of failing boot.
        fs::write(app_language_path(&base), "not json").unwrap();
        assert!(load_app_language(&base).is_none());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn last_session_mode_is_soft_hint_not_a_lock() {
        let base = temp_base();
        assert!(load_last_session_mode(&base).is_none());
        save_last_session_mode(&base, "client").unwrap();
        assert_eq!(load_last_session_mode(&base).as_deref(), Some("client"));
        save_last_session_mode(&base, "server").unwrap();
        assert_eq!(load_last_session_mode(&base).as_deref(), Some("server"));
        assert!(save_last_session_mode(&base, "owner").is_err());
        fs::write(last_session_mode_path(&base), "not json").unwrap();
        assert!(load_last_session_mode(&base).is_none());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn server_and_client_slots_coexist_on_one_install() {
        let base = temp_base();
        let (info, server) = create_local_server(&base, "Desk").unwrap();
        server
            .set_device_role("server")
            .unwrap();
        drop(server);
        let client = open_client_store(&base).unwrap();
        client.prepare_as_client_terminal().unwrap();
        client.set_device_role("client").unwrap();
        client
            .set_client_device_pairing("http://192.168.1.10:7847", "tok-1")
            .unwrap();
        client.set_paired_server_id("shop-a").unwrap();
        assert!(client.client_resume_ok().unwrap());
        drop(client);
        // Re-open Server books: Client pairing must still be on disk.
        let server = open_server(&base, &info.id).unwrap();
        assert_eq!(server.device_role().unwrap().as_deref(), Some("server"));
        drop(server);
        let client = open_client_store(&base).unwrap();
        assert!(client.client_resume_ok().unwrap());
        assert_eq!(
            client.server_url().unwrap().as_deref(),
            Some("http://192.168.1.10:7847")
        );
        assert_eq!(client.paired_server_id().unwrap().as_deref(), Some("shop-a"));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn client_cache_open_skips_floor_seed() {
        let base = temp_base();
        let store = open_client_store(&base).unwrap();
        assert!(store.is_client_cache_path());
        assert!(
            store.list_tables().unwrap().is_empty(),
            "client cache must not seed T1..T24 / parcels"
        );
        let _ = std::fs::remove_dir_all(base);
    }

    /// First-run restore: empty install → backup with a sale → Server books
    /// open with that sale; a second restore attempt is refused.
    #[test]
    fn first_run_restore_from_backup_opens_server_with_sale() {
        use crate::domain::{Cart, Money, PayMethod, Product};

        let source_base = temp_base();
        let (source_info, source) = create_local_server(&source_base, "Source desk").unwrap();
        let owner = source.list_staff().unwrap().into_iter().next().unwrap();
        source
            .upsert_product(&Product::new_basic(new_id(), "Thali", Money::from_rupees(120)))
            .unwrap();
        let p = source.list_products(false).unwrap().remove(0);
        let mut cart = Cart::default();
        cart.add_or_bump(&p);
        let sale = source
            .finalize_sale(&cart.to_sale_draft().unwrap(), PayMethod::Cash, None, None, &owner)
            .unwrap();
        let sale_id = sale.id.clone();
        let invoice = sale.invoice_no.clone();
        let backup = source_base.join("first-run-backup.sqlite3");
        source.backup_to(&backup).unwrap();
        drop(source);
        assert!(store::check_backup_file(&backup).is_ok());

        let dest = temp_base();
        assert!(active_or_first_server_id(&dest).unwrap().is_none());
        let (info, restored) = create_local_server_from_backup(&dest, &backup).unwrap();
        assert_ne!(info.id, source_info.id);
        assert_eq!(
            active_or_first_server_id(&dest).unwrap().as_deref(),
            Some(info.id.as_str())
        );
        let got = restored.get_sale(&sale_id).unwrap().expect("sale from backup");
        assert_eq!(got.invoice_no, invoice);
        assert_eq!(restored.sale_lines(&sale_id).unwrap().len(), 1);
        assert!(restored.app_template_offer_done().unwrap());
        assert_eq!(restored.device_role().unwrap().as_deref(), Some("server"));
        drop(restored);

        let err = match create_local_server_from_backup(&dest, &backup) {
            Err(e) => e,
            Ok(_) => panic!("second restore should fail"),
        };
        assert!(err.contains("already has a shop server"), "{err}");

        // Newer schema refused before any Server is created.
        let other = temp_base();
        let newer = other.join("newer.sqlite3");
        fs::copy(&backup, &newer).unwrap();
        {
            let conn = rusqlite::Connection::open(&newer).unwrap();
            conn.execute(
                "INSERT OR REPLACE INTO meta(key, value) VALUES('schema_version', '50')",
                [],
            )
            .unwrap();
        }
        let err = match create_local_server_from_backup(&other, &newer) {
            Err(e) => e,
            Ok(_) => panic!("newer schema should fail"),
        };
        assert!(err.contains("newer Khaynjo"), "{err}");
        assert!(active_or_first_server_id(&other).unwrap().is_none());

        let _ = fs::remove_dir_all(source_base);
        let _ = fs::remove_dir_all(dest);
        let _ = fs::remove_dir_all(other);
    }
}
