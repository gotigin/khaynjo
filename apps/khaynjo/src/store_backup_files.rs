//! The shop's files inside a backup (owner, 2026-12-27).
//!
//! The books are one SQLite file, but a shop also keeps files beside it:
//! dish and category photos in `item_images/`, its own pictures (logo,
//! stamp, payment QR, shop mark) in `brand_images/`, pictures and files
//! attached to sales, parties and expenses in `attachments/`, and its
//! printer setup in `printers.json`. A backup that held only the books gave
//! a shop restored on a new device every dish without its photo.
//!
//! A backup now carries those files in one extra table, `backup_files`,
//! written into the backup file after `VACUUM INTO`. A restore copies the
//! whole file into the books, so the table arrives with them; the next open
//! of the books writes the files out beside them and drops the table. Books
//! restored by an older build keep the table until this build opens them,
//! and get their files then. A backup made before this has no table: the
//! restore says how many pictures it is missing.

use super::Store;
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Component, Path, PathBuf};

const TABLE: &str = "backup_files";
/// Meta key: pictures the books point to that an old backup did not have.
const META_MISSING: &str = "restore_pictures_missing";
const META_FILES_MISSING: &str = "restore_files_missing_cloud";

/// One kind of file a backup carries, and the folder it lives in beside the books.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Item,
    Brand,
    Attachment,
    Printers,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Item, Kind::Brand, Kind::Attachment, Kind::Printers];

    fn key(self) -> &'static str {
        match self {
            Kind::Item => "item",
            Kind::Brand => "brand",
            Kind::Attachment => "attachment",
            Kind::Printers => "printers",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == s)
    }

    /// Where files of this kind go, under the books' folder.
    fn dir(self, shop_dir: &Path) -> PathBuf {
        match self {
            Kind::Item => shop_dir.join("item_images"),
            Kind::Brand => shop_dir.join("brand_images"),
            Kind::Attachment => shop_dir.join("attachments"),
            Kind::Printers => shop_dir.to_path_buf(),
        }
    }
}

/// A path read from a backup: plain names only, never `..`, a root or a drive.
fn safe_relative(rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.contains('\\') || rel.contains(':') {
        return None;
    }
    let path = PathBuf::from(rel);
    let mut parts = 0;
    for part in path.components() {
        match part {
            Component::Normal(name) if !name.to_string_lossy().starts_with('.') => parts += 1,
            _ => return None,
        }
    }
    (parts > 0).then_some(path)
}

/// Files in `dir`, as `/`-joined paths below it. `deep` walks folders below
/// (attachments live in `<entity>/<id>/`); photos are only the top level —
/// `item_images/lan/` is a till's copy of the Server's photos, not the shop's.
fn files_below(dir: &Path, deep: bool) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut todo = vec![(dir.to_path_buf(), String::new())];
    while let Some((here, prefix)) = todo.pop() {
        let Ok(entries) = fs::read_dir(&here) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name.ends_with(".tmp") {
                continue;
            }
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if deep {
                    todo.push((entry.path(), rel));
                }
            } else if meta.is_file() && safe_relative(&rel).is_some() {
                out.push((rel, entry.path()));
            }
        }
    }
    out.sort();
    out
}

fn has_table(conn: &Connection) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        params![TABLE],
        |r| r.get::<_, i64>(0),
    )
    .is_ok_and(|n| n > 0)
}

/// True when the backup file at `path` carries the shop's files (made by
/// this build or a later one).
pub fn backup_has_files(path: &Path) -> bool {
    Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .is_ok_and(|conn| has_table(&conn))
}

/// The printer setup in `printers.json` names no printer (or there is none):
/// a restore may put the backup's in. A till that already has its printers
/// keeps them — they are this device's USB and Bluetooth printers.
fn printers_unset(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else { return true };
    serde_json::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|v| v.get("printers").and_then(|p| p.as_array()).map(|a| a.is_empty()))
        .unwrap_or(true)
}

/// Write `bytes` to `dest` through a temporary file, so a cut-off write
/// never leaves half a photo.
fn write_whole(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension(format!(
        "{}.tmp",
        dest.extension().and_then(|e| e.to_str()).unwrap_or("")
    ));
    fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

impl Store {
    fn shop_dir(&self) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).to_path_buf()
    }

    /// The shop's files a backup carries, by kind and path below its folder.
    fn files_for_backup(&self) -> Vec<(Kind, String, PathBuf)> {
        let shop = self.shop_dir();
        let mut out = Vec::new();
        for kind in Kind::ALL {
            match kind {
                Kind::Printers => {
                    let file = shop.join("printers.json");
                    if file.is_file() {
                        out.push((kind, "printers.json".to_string(), file));
                    }
                }
                _ => {
                    let deep = kind == Kind::Attachment;
                    for (rel, path) in files_below(&kind.dir(&shop), deep) {
                        out.push((kind, rel, path));
                    }
                }
            }
        }
        out
    }

    /// Put the shop's files into the backup just written at `dest`. A file
    /// that cannot be read (removed a moment ago) is left out; the backup is
    /// still the books.
    pub(super) fn add_files_to_backup(&self, dest: &Path) -> Result<(), String> {
        let mut conn = Connection::open(dest).map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {TABLE} (
                kind TEXT NOT NULL,
                path TEXT NOT NULL,
                bytes BLOB NOT NULL,
                PRIMARY KEY (kind, path)
            )"
        ))
        .map_err(|e| e.to_string())?;
        {
            let mut put = tx
                .prepare(&format!("INSERT OR REPLACE INTO {TABLE}(kind, path, bytes) VALUES(?1, ?2, ?3)"))
                .map_err(|e| e.to_string())?;
            for (kind, rel, path) in self.files_for_backup() {
                let Ok(bytes) = fs::read(&path) else { continue };
                put.execute(params![kind.key(), rel, bytes]).map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        // Always DELETE journal in a backup: one file, nothing beside it.
        conn.execute_batch("PRAGMA journal_mode=DELETE;").map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Books that arrived with a backup's files: write them out beside the
    /// books, then drop the table so the books are only books again.
    /// Returns how many files were written. Called on every open; books
    /// without the table cost one lookup.
    pub(super) fn unpack_backup_files(&self) -> Result<usize, String> {
        if !has_table(&self.conn) {
            return Ok(0);
        }
        let shop = self.shop_dir();
        let rows: Vec<(String, String, Vec<u8>)> = {
            let mut stmt = self
                .conn
                .prepare(&format!("SELECT kind, path, bytes FROM {TABLE}"))
                .map_err(|e| e.to_string())?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        };
        let mut written = 0;
        for (kind, rel, bytes) in rows {
            let (Some(kind), Some(rel)) = (Kind::parse(&kind), safe_relative(&rel)) else {
                continue;
            };
            let dest = kind.dir(&shop).join(&rel);
            if kind == Kind::Printers && (rel != Path::new("printers.json") || !printers_unset(&dest)) {
                continue;
            }
            write_whole(&dest, &bytes)?;
            written += 1;
        }
        self.conn
            .execute_batch(&format!("DROP TABLE {TABLE};"))
            .map_err(|e| e.to_string())?;
        // The pictures made the books file large; give the space back.
        let _ = self.conn.execute_batch("VACUUM;");
        Ok(written)
    }

    /// Photos and attached files the books point to that are not on this
    /// device: dish and category photos, shop pictures, attachments.
    pub fn missing_picture_count(&self) -> Result<usize, String> {
        Ok(self.missing_photo_count()? + self.missing_attachment_count()?)
    }

    /// Dish, category and shop pictures the books point to that are not here.
    pub fn missing_photo_count(&self) -> Result<usize, String> {
        let shop = self.shop_dir();
        let exists = |kind: Kind, name: &str| safe_relative(name).is_some_and(|rel| kind.dir(&shop).join(rel).is_file());
        let mut missing = 0;
        for sql in [
            "SELECT image_key FROM products WHERE image_key LIKE 'custom:%'",
            "SELECT image_key FROM categories WHERE image_key LIKE 'custom:%'",
        ] {
            let keys: Vec<String> = {
                let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
                stmt.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?
            };
            missing += keys.iter().filter(|k| !exists(Kind::Item, &k["custom:".len()..])).count();
        }
        let brand: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT value FROM meta WHERE value LIKE 'custom:%' AND key LIKE '%_key'")
                .map_err(|e| e.to_string())?;
            stmt.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?
        };
        missing += brand.iter().filter(|k| !exists(Kind::Brand, &k["custom:".len()..])).count();
        Ok(missing)
    }

    /// Attached files (bill photos, PDFs, notes files) of sales, parties and
    /// expenses that are not here.
    pub fn missing_attachment_count(&self) -> Result<usize, String> {
        Ok(self.missing_attachment_names()?.len())
    }

    /// The missing attached files, by the cloud's name for each
    /// (`sale.<id>.<file>`); one the cloud cannot name is listed as its path.
    pub fn missing_attachment_names(&self) -> Result<Vec<String>, String> {
        let shop = self.shop_dir();
        let exists = |kind: Kind, name: &str| safe_relative(name).is_some_and(|rel| kind.dir(&shop).join(rel).is_file());
        let files: Vec<(String, String, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT entity_kind, entity_id, stored_name FROM entry_attachments WHERE stored_name != ''")
                .map_err(|e| e.to_string())?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?
                .collect::<Result<_, _>>()
                .map_err(|e| e.to_string())?
        };
        Ok(files
            .iter()
            .filter(|(kind, id, name)| !exists(Kind::Attachment, &format!("{kind}/{}/{name}", id.trim())))
            .map(|(kind, id, name)| {
                super::photos::cloud_attachment_name(kind, id.trim(), name)
                    .unwrap_or_else(|| format!("{kind}/{}/{name}", id.trim()))
            })
            .collect())
    }

    /// After restoring a backup made before backups carried the shop's
    /// files: remember how many pictures are missing, for the restore to say.
    pub(super) fn note_pictures_missing_after_restore(&self, backup_had_files: bool) -> Result<(), String> {
        let missing = if backup_had_files { 0 } else { self.missing_picture_count()? };
        if missing > 0 {
            self.meta_set(META_MISSING, &missing.to_string())
        } else {
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_MISSING])
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }

    /// After a restore from Khaynjo Cloud: how many attached files the cloud
    /// does not hold either, for the restore to say once.
    pub fn note_files_missing_after_cloud_restore(&self, n: usize) -> Result<(), String> {
        if n > 0 {
            self.meta_set(META_FILES_MISSING, &n.to_string())
        } else {
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_FILES_MISSING])
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }

    /// [`Self::note_files_missing_after_cloud_restore`], read once.
    pub fn take_files_missing_after_cloud_restore(&self) -> Result<usize, String> {
        let n = self
            .meta_get(META_FILES_MISSING)?
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if n > 0 {
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_FILES_MISSING])
                .map_err(|e| e.to_string())?;
        }
        Ok(n)
    }

    /// Pictures a just-restored old backup did not have, once: the restore's
    /// message reads it and it is forgotten.
    pub fn take_pictures_missing_after_restore(&self) -> Result<usize, String> {
        let n = self
            .meta_get(META_MISSING)?
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0);
        if n > 0 {
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_MISSING])
                .map_err(|e| e.to_string())?;
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{new_id, Money, Product};

    /// A shop folder of its own: files live beside the books.
    fn shop_books() -> PathBuf {
        let dir = crate::test_dirs::run_root().join(format!("backup-files-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join("khaynjo.sqlite3")
    }

    fn webp(fill: u8, len: usize) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        b.resize(len, fill);
        b
    }

    const PRINTERS: &str = r#"{"printers":[{"id":"kitchen","name":"Kitchen 1"}],"formats":[]}"#;

    /// A shop with a dish photo, a category photo, a bill logo, a photo
    /// attached to a sale and its printer setup.
    fn shop_with_files() -> (Store, PathBuf) {
        let path = shop_books();
        let store = Store::open_path(&path).unwrap();
        let shop = store.shop_dir();
        let mut samosa = Product::new_basic(new_id(), "Samosa", Money::from_rupees(15));
        samosa.image_key = Some(format!("custom:{}.webp", samosa.id));
        fs::write(store.item_images_dir().unwrap().join(format!("{}.webp", samosa.id)), webp(1, 20_000)).unwrap();
        store.upsert_product(&samosa).unwrap();
        let cat = store.list_categories().unwrap().into_iter().next();
        if let Some(cat) = cat {
            fs::write(store.item_images_dir().unwrap().join("cat-snacks.webp"), webp(2, 4_000)).unwrap();
            store.set_category_image(&cat.id, "custom:cat-snacks.webp").unwrap();
        }
        fs::write(store.brand_images_dir().unwrap().join("bill_logo.webp"), webp(3, 3_000)).unwrap();
        store.meta_set("bill_logo_key", "custom:bill_logo.webp").unwrap();
        let att = store.attachments_dir().unwrap().join("sale").join("sale-1");
        fs::create_dir_all(&att).unwrap();
        fs::write(att.join("receipt.webp"), webp(4, 5_000)).unwrap();
        store
            .conn
            .execute(
                "INSERT INTO entry_attachments(id, entity_kind, entity_id, created_at, kind, stored_name)
                 VALUES('a1', 'sale', 'sale-1', '2026-12-27T10:00:00+05:30', 'image', 'receipt.webp')",
                [],
            )
            .unwrap();
        // A till's copy of the Server's photos is not the shop's.
        fs::create_dir_all(store.item_images_dir().unwrap().join("lan")).unwrap();
        fs::write(store.item_images_dir().unwrap().join("lan").join("x.webp"), webp(5, 100)).unwrap();
        fs::write(shop.join("printers.json"), PRINTERS).unwrap();
        (store, shop)
    }

    fn same_file(a: &Path, b: &Path) {
        assert_eq!(fs::read(a).unwrap(), fs::read(b).unwrap(), "{} differs from {}", b.display(), a.display());
    }

    #[test]
    fn a_shop_restored_on_a_new_device_gets_its_photos_and_files_back() {
        let (store, old) = shop_with_files();
        let backup = old.join("copy.sqlite3");
        store.backup_to(&backup).unwrap();
        assert!(backup_has_files(&backup));
        assert_eq!(store.missing_picture_count().unwrap(), 0);

        // A new device: an empty shop folder, nothing but the backup.
        let fresh = shop_books();
        let restored = Store::restore_from_to_path(&backup, &fresh).unwrap();
        let new = restored.shop_dir();
        assert_eq!(restored.missing_picture_count().unwrap(), 0, "a photo or file did not come back");
        let samosa = restored.list_products(true).unwrap().into_iter().find(|p| p.name == "Samosa").unwrap();
        let photo = samosa.image_key.unwrap()["custom:".len()..].to_string();
        same_file(&old.join("item_images").join(&photo), &new.join("item_images").join(&photo));
        same_file(&old.join("brand_images/bill_logo.webp"), &new.join("brand_images/bill_logo.webp"));
        same_file(&old.join("attachments/sale/sale-1/receipt.webp"), &new.join("attachments/sale/sale-1/receipt.webp"));
        same_file(&old.join("printers.json"), &new.join("printers.json"));
        assert!(!new.join("item_images/lan").exists(), "a till's photo cache went into the backup");
        // The books are only books again, and nothing is said about missing photos.
        assert!(!has_table(&restored.conn), "the files stayed inside the books");
        assert_eq!(restored.take_pictures_missing_after_restore().unwrap(), 0);
        // A backup of the restored shop carries them on.
        let again = new.join("again.sqlite3");
        restored.backup_to(&again).unwrap();
        assert!(backup_has_files(&again));
    }

    #[test]
    fn an_old_backup_without_photos_still_restores_and_says_what_is_missing() {
        let (store, old) = shop_with_files();
        // How every backup was made before: the books alone.
        let backup = old.join("old.sqlite3");
        store.conn.execute("VACUUM INTO ?1", params![backup.to_string_lossy().as_ref()]).unwrap();
        assert!(!backup_has_files(&backup));

        let fresh = shop_books();
        let restored = Store::restore_from_to_path(&backup, &fresh).unwrap();
        assert!(restored.list_products(true).unwrap().iter().any(|p| p.name == "Samosa"), "the books did not come back");
        let expected = restored.missing_picture_count().unwrap();
        assert!(expected >= 3, "dish photo, logo and attachment are all missing: {expected}");
        assert_eq!(restored.take_pictures_missing_after_restore().unwrap(), expected);
        assert_eq!(restored.take_pictures_missing_after_restore().unwrap(), 0, "said only once");

        // Restored on the device that still has the photos: nothing to say.
        drop(store);
        let books = old.join("khaynjo.sqlite3");
        let same = Store::restore_from_to_path(&backup, &books).unwrap();
        assert_eq!(same.take_pictures_missing_after_restore().unwrap(), 0);
    }

    #[test]
    fn missing_photos_and_attached_files_are_counted_apart() {
        // A cloud restore brings photos back but no attached files: the
        // warning after it counts only the attached files.
        let (store, shop) = shop_with_files();
        assert_eq!(store.missing_photo_count().unwrap(), 0);
        assert_eq!(store.missing_attachment_count().unwrap(), 0);
        fs::remove_dir_all(shop.join("attachments")).unwrap();
        assert_eq!(store.missing_attachment_count().unwrap(), 1);
        assert_eq!(store.missing_photo_count().unwrap(), 0);
        fs::remove_dir_all(shop.join("brand_images")).unwrap();
        assert_eq!(store.missing_photo_count().unwrap(), 1);
        assert_eq!(store.missing_picture_count().unwrap(), 2);
    }

    #[test]
    fn a_till_with_its_own_printers_keeps_them() {
        let (store, old) = shop_with_files();
        let backup = old.join("copy.sqlite3");
        store.backup_to(&backup).unwrap();
        let fresh = shop_books();
        let mine = r#"{"printers":[{"id":"usb","name":"My USB"}],"formats":[]}"#;
        fs::write(fresh.parent().unwrap().join("printers.json"), mine).unwrap();
        Store::restore_from_to_path(&backup, &fresh).unwrap();
        assert_eq!(fs::read_to_string(fresh.parent().unwrap().join("printers.json")).unwrap(), mine);
    }

    #[test]
    fn books_an_older_build_restored_get_their_files_on_the_next_open() {
        let (store, old) = shop_with_files();
        let backup = old.join("copy.sqlite3");
        store.backup_to(&backup).unwrap();
        // An older build copies the file in as it is and never looks inside.
        let fresh = shop_books();
        fs::copy(&backup, &fresh).unwrap();
        let opened = Store::open_path(&fresh).unwrap();
        assert_eq!(opened.missing_picture_count().unwrap(), 0);
        assert!(!has_table(&opened.conn));
    }

    #[test]
    fn a_backup_path_never_leaves_the_shop_folder() {
        assert!(safe_relative("tea.webp").is_some());
        assert!(safe_relative("sale/abc/bill.pdf").is_some());
        for bad in ["", "../x.webp", "/etc/passwd", "a/../../b", "C:\\x", "c:x", "a\\b", ".hidden", "sale/.x"] {
            assert!(safe_relative(bad).is_none(), "{bad}");
        }
    }
}
