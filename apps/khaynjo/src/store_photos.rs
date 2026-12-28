//! What this device knows of its photos in Khaynjo Cloud (owner plan step 8).
//!
//! A shop's photos are files: dish and category photos in `item_images/`,
//! its own images (logo, stamp, payment QR) in `brand_images/`. The till
//! sends each one to the cloud once, and again when it changes; a photo
//! deleted here is deleted there. `cloud_photo_state` remembers, per shop id,
//! which file went up (or came down) at which size and time: a file whose
//! size or time no longer match went up as it was, a row whose file is gone
//! is a photo to delete. Rows are kept per shop id so a new shop never
//! deletes another shop's photos.
//!
//! A restore (or a till's first pull) asks for the cloud's photos once
//! (`photos_fetch_wanted`) and fetches the ones missing here.

use super::Store;
use rusqlite::params;
use std::collections::HashMap;
use std::path::PathBuf;

/// The largest photo the cloud keeps (owner, 2026-12-21).
pub const MAX_CLOUD_PHOTO_BYTES: u64 = 500 * 1024;
/// The largest attached file the cloud keeps (2026-12-27).
pub const MAX_CLOUD_ATTACHMENT_BYTES: u64 = 5 * 1024 * 1024;
/// What files can be attached to in the cloud's names.
const ATTACHMENT_ENTITIES: [&str; 4] = ["sale", "party", "expense", "purchase"];

const META_FETCH: &str = "cloud_photos_fetch_v1";
const META_FILES_REFUSED: &str = "cloud_attachments_refused_at";

/// A file on this device the cloud keeps: a photo, or an attached file.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalPhoto {
    /// `item`, `brand` or `attachment`.
    pub kind: &'static str,
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    /// Modified time, seconds since 1970.
    pub mtime: i64,
}

/// What went up or came down: size and time of the file then.
pub type SentPhotos = HashMap<(String, String), (u64, i64)>;

pub(super) fn install(conn: &rusqlite::Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS cloud_photo_state (
            books_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            size INTEGER NOT NULL,
            mtime INTEGER NOT NULL,
            sha256 TEXT NOT NULL DEFAULT '',
            PRIMARY KEY (books_id, kind, name)
        )",
    )
    .map_err(|e| e.to_string())
}

/// A file the cloud takes: a plain name, `.webp` or `.avif`.
pub fn cloud_photo_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && (name.ends_with(".webp") || name.ends_with(".avif"))
}

/// The cloud's name for a file attached to an entry:
/// `<entity>.<entity_id>.<file>`, or `None` when the parts are not plain
/// (such a file stays on this device only).
pub fn cloud_attachment_name(entity: &str, entity_id: &str, file: &str) -> Option<String> {
    let plain = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    let (stem, ext) = file.rsplit_once('.')?;
    let ok = ATTACHMENT_ENTITIES.contains(&entity)
        && plain(entity_id)
        && plain(stem)
        && matches!(ext, "pdf" | "txt" | "webp");
    let name = format!("{entity}.{entity_id}.{file}");
    (ok && name.len() <= 200).then_some(name)
}

/// Where an attached file named by the cloud lives here, below
/// `attachments/`: `<entity>/<entity_id>/<file>`.
pub fn attachment_path_parts(name: &str) -> Option<(String, String, String)> {
    let mut parts = name.splitn(3, '.');
    let (entity, id, file) = (parts.next()?, parts.next()?, parts.next()?);
    (cloud_attachment_name(entity, id, file).as_deref() == Some(name))
        .then(|| (entity.to_string(), id.to_string(), file.to_string()))
}

/// The bytes are what a file of `kind` named `name` may be in the cloud:
/// photos WebP or AVIF of at most 500 KB; attached files WebP, PDF or UTF-8
/// text of at most 5 MB.
pub fn cloud_file_ok(kind: &str, name: &str, bytes: &[u8]) -> bool {
    if kind != "attachment" {
        return bytes.len() as u64 <= MAX_CLOUD_PHOTO_BYTES && is_webp_or_avif(bytes);
    }
    bytes.len() as u64 <= MAX_CLOUD_ATTACHMENT_BYTES
        && !bytes.is_empty()
        && if name.ends_with(".webp") {
            is_webp_or_avif(bytes) && bytes.starts_with(b"RIFF")
        } else if name.ends_with(".pdf") {
            bytes.starts_with(b"%PDF-")
        } else if name.ends_with(".txt") {
            std::str::from_utf8(bytes).is_ok() && !bytes.contains(&0)
        } else {
            false
        }
}

/// The largest file of `kind` the cloud keeps.
pub fn max_cloud_bytes(kind: &str) -> u64 {
    if kind == "attachment" {
        MAX_CLOUD_ATTACHMENT_BYTES
    } else {
        MAX_CLOUD_PHOTO_BYTES
    }
}

/// The bytes are WebP or AVIF.
pub fn is_webp_or_avif(bytes: &[u8]) -> bool {
    (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || (bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(&bytes[8..12], b"avif" | b"avis"))
}

fn mtime_of(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Attached files: `attachments/<entity>/<entity_id>/<file>`.
fn attachments_in(dir: &std::path::Path, out: &mut Vec<LocalPhoto>) {
    let names = |d: &std::path::Path| -> Vec<(String, PathBuf)> {
        std::fs::read_dir(d)
            .map(|rd| rd.flatten().map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect())
            .unwrap_or_default()
    };
    for (entity, entity_dir) in names(dir) {
        for (id, id_dir) in names(&entity_dir) {
            for (file, path) in names(&id_dir) {
                let Ok(meta) = std::fs::metadata(&path) else { continue };
                let Some(name) = cloud_attachment_name(&entity, &id, &file) else { continue };
                if meta.is_file() {
                    out.push(LocalPhoto { kind: "attachment", name, path, size: meta.len(), mtime: mtime_of(&meta) });
                }
            }
        }
    }
}

fn files_in(dir: &std::path::Path, kind: &'static str, out: &mut Vec<LocalPhoto>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !cloud_photo_name(&name) {
            continue;
        }
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        out.push(LocalPhoto {
            kind,
            name,
            path: entry.path(),
            size: meta.len(),
            mtime,
        });
    }
}

impl Store {
    /// This shop's files the cloud keeps: photos (top level of
    /// `item_images/` and `brand_images/`; caches in folders below are not
    /// photos of the shop), then attached files (`attachments/`).
    pub fn local_photo_files(&self) -> Result<Vec<LocalPhoto>, String> {
        let mut out = Vec::new();
        files_in(&self.item_images_dir()?, "item", &mut out);
        files_in(&self.brand_images_dir()?, "brand", &mut out);
        attachments_in(&self.attachments_dir()?, &mut out);
        out.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
        Ok(out)
    }

    /// Where a file the cloud names lives here (its folder made), or
    /// `None` for a kind or name this app does not keep.
    pub fn cloud_file_path(&self, kind: &str, name: &str) -> Result<Option<PathBuf>, String> {
        match kind {
            "item" | "brand" if cloud_photo_name(name) => Ok(Some(self.photo_dir(kind)?.join(name))),
            "attachment" => match attachment_path_parts(name) {
                Some((entity, id, file)) => {
                    let dir = self.attachments_dir()?.join(entity).join(id);
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    Ok(Some(dir.join(file)))
                }
                None => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// Where a photo of `kind` lives here: `brand` in `brand_images/`,
    /// `item` (and anything else) in `item_images/`.
    pub fn photo_dir(&self, kind: &str) -> Result<PathBuf, String> {
        if kind == "brand" {
            self.brand_images_dir()
        } else {
            self.item_images_dir()
        }
    }

    pub fn sent_photos(&self, books_id: &str) -> Result<SentPhotos, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT kind, name, size, mtime FROM cloud_photo_state WHERE books_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![books_id], |r| {
                Ok(((r.get::<_, String>(0)?, r.get::<_, String>(1)?), (r.get::<_, i64>(2)? as u64, r.get::<_, i64>(3)?)))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
    }

    pub fn mark_photo_sent(&self, books_id: &str, p: &LocalPhoto, sha: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO cloud_photo_state(books_id, kind, name, size, mtime, sha256)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(books_id, kind, name) DO UPDATE SET
                    size = excluded.size, mtime = excluded.mtime, sha256 = excluded.sha256",
                params![books_id, p.kind, p.name, p.size as i64, p.mtime, sha],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn forget_photo_sent(&self, books_id: &str, kind: &str, name: &str) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM cloud_photo_state WHERE books_id = ?1 AND kind = ?2 AND name = ?3",
                params![books_id, kind, name],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// The cloud copy starts again from nothing: every photo goes up again.
    pub(super) fn forget_all_photos_sent(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM cloud_photo_state", [])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// When the cloud last refused an attached file as a kind it does not
    /// keep (a cloud from before attached files), seconds since 1970.
    pub fn cloud_files_refused_at(&self) -> Option<i64> {
        self.meta_get(META_FILES_REFUSED).ok().flatten().and_then(|v| v.trim().parse().ok())
    }

    pub fn set_cloud_files_refused_at(&self, at: i64) -> Result<(), String> {
        self.meta_set(META_FILES_REFUSED, &at.to_string())
    }

    /// The cloud's photos are to be fetched (a restore, a first pull).
    pub fn photos_fetch_wanted(&self) -> Result<bool, String> {
        Ok(self.meta_get(META_FETCH)?.is_some())
    }

    pub fn set_photos_fetch_wanted(&self, wanted: bool) -> Result<(), String> {
        if wanted {
            self.meta_set(META_FETCH, "1")
        } else {
            self.conn
                .execute("DELETE FROM meta WHERE key = ?1", params![META_FETCH])
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_webp_and_avif_names_go_to_the_cloud() {
        assert!(cloud_photo_name("p-1_a.webp"));
        assert!(cloud_photo_name("bill_logo.avif"));
        assert!(!cloud_photo_name("a.png"));
        assert!(!cloud_photo_name(".webp"));
        assert!(!cloud_photo_name("a b.webp"));
        assert!(is_webp_or_avif(b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(is_webp_or_avif(b"\0\0\0\x1cftypavif"));
        assert!(!is_webp_or_avif(b"\x89PNG\r\n\x1a\n\0\0\0\r"));
    }

    #[test]
    fn an_attached_file_has_a_plain_cloud_name() {
        assert_eq!(cloud_attachment_name("sale", "s-1", "a1.pdf").as_deref(), Some("sale.s-1.a1.pdf"));
        assert_eq!(attachment_path_parts("sale.s-1.a1.pdf"), Some(("sale".into(), "s-1".into(), "a1.pdf".into())));
        assert_eq!(cloud_attachment_name("staff", "s", "a.pdf"), None);
        assert_eq!(cloud_attachment_name("sale", "s.1", "a.pdf"), None);
        assert_eq!(cloud_attachment_name("sale", "s", "a.b.pdf"), None);
        assert_eq!(cloud_attachment_name("sale", "s", "a.exe"), None);
        assert_eq!(attachment_path_parts("sale.s/../x.a.pdf"), None);
        assert!(cloud_file_ok("attachment", "sale.s.a.pdf", b"%PDF-1.7"));
        assert!(cloud_file_ok("attachment", "sale.s.a.txt", "UPI ✓".as_bytes()));
        assert!(!cloud_file_ok("attachment", "sale.s.a.pdf", b"RIFF\0\0\0\0WEBPVP8 "));
        assert!(!cloud_file_ok("item", "a.webp", b"%PDF-1.7"));
    }
}
