//! Shop setup files: a shop's configuration, never its trading, in one
//! file that moves between a shop and the person preparing it
//! (`docs/SHOP_SETUP_FILES.md`).
//!
//! Three kinds, one format:
//!
//! - **Setup** — a shop prepared on someone's own device (a new customer's
//!   menu, floor, staff…). Loads into any shop: a new one while it is being
//!   created, or a running one, where records are matched by name.
//! - **Copy** — a running shop's configuration, sent out for help. It holds
//!   no sales, dues, customers, PINs or passwords. It opens on the helper's
//!   device as a *setup copy*, never into a shop.
//! - **Changes** — what the helper changed in a setup copy: each changed
//!   field with the value it had when the copy was sent (`base`) and the
//!   value it has now. Loads only into the shop the copy came from.
//!
//! On disk: [`MAGIC`], the SHA-256 of the body in hex and a newline, then
//! the body: gzip of the JSON [`SetupFile`]. The checksum catches a damaged
//! file; it is not a signature (anyone can edit and re-hash a file), so the
//! owner's review of every change is the guard against a tampered one.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};

/// First bytes of every setup file.
pub const MAGIC: &[u8] = b"KHAYNJO-SETUP\n";
/// The format this build writes. A file with a higher number is refused.
pub const FORMAT_VERSION: u32 = 1;
/// File name ending offered when saving.
pub const EXTENSION: &str = "khaynjo-setup";
/// Biggest body (unpacked) a file may have: 1,459 photos at the app's
/// 400 px WebP size are under 20 MB, so this leaves plenty of room while
/// a hostile file cannot fill the memory.
const MAX_BODY: u64 = 256 * 1024 * 1024;
/// Biggest single photo a file may carry.
pub const MAX_PHOTO: usize = 4 * 1024 * 1024;

/// What a setup file is for (see the module doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupKind {
    Setup,
    Copy,
    Changes,
}

/// One record of the shop's configuration: a dish, a table, a staff member,
/// a setting… `fields` holds the values to have; for a Changes file, `base`
/// holds the values the same fields had when the copy was sent out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SetupRecord {
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub fields: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<BTreeMap<String, Value>>,
    /// Taken away in the setup copy on purpose (Changes files only).
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// A file's `made_at` on this device's clock. The file carries world time
/// (it may come from another country); a person reads their own.
pub fn made_at_here(made_at: &str) -> String {
    made_at_in(made_at, &chrono::Local)
}

fn made_at_in<Tz: chrono::TimeZone>(made_at: &str, zone: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    match chrono::DateTime::parse_from_rfc3339(made_at) {
        Ok(at) => at.with_timezone(zone).to_rfc3339(),
        Err(_) => made_at.to_string(),
    }
}

/// The whole file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SetupFile {
    /// Always `"khaynjo-setup"`.
    pub format: String,
    pub version: u32,
    pub kind: SetupKind,
    /// New for every file saved; a shop remembers the ids it loaded.
    pub file_id: String,
    pub made_at: String,
    /// The shop the file was made from (its books id). A Changes file only
    /// loads there.
    pub shop_id: String,
    /// The shop's name as typed, to show the person loading the file.
    #[serde(default)]
    pub shop_name: String,
    /// Who prepared it, as typed (shown on the review and in the audit log).
    #[serde(default)]
    pub prepared_by: String,
    /// The app version that wrote it.
    #[serde(default)]
    pub app_version: String,
    pub records: Vec<SetupRecord>,
    /// Photos by the hex SHA-256 of their bytes, base64. A field holding a
    /// photo holds `"photo:<sha>"`.
    #[serde(default)]
    pub photos: BTreeMap<String, String>,
}

impl SetupFile {
    pub fn new(kind: SetupKind, shop_id: &str, shop_name: &str, prepared_by: &str) -> Self {
        Self {
            format: "khaynjo-setup".into(),
            version: FORMAT_VERSION,
            kind,
            file_id: uuid::Uuid::new_v4().to_string(),
            made_at: chrono::Utc::now().to_rfc3339(),
            shop_id: shop_id.to_string(),
            shop_name: shop_name.to_string(),
            prepared_by: prepared_by.to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            records: Vec::new(),
            photos: BTreeMap::new(),
        }
    }

    /// Keep `bytes` as a photo of the file; the value a field holds for it.
    pub fn add_photo(&mut self, bytes: &[u8]) -> String {
        let sha = sha_hex(bytes);
        self.photos.entry(sha.clone()).or_insert_with(|| base64_encode(bytes));
        format!("{PHOTO_PREFIX}{sha}")
    }

    /// The bytes of a `"photo:<sha>"` value, checked against their hash.
    pub fn photo_bytes(&self, value: &str) -> Option<Vec<u8>> {
        let sha = value.strip_prefix(PHOTO_PREFIX)?;
        let bytes = base64_decode(self.photos.get(sha)?)?;
        (bytes.len() <= MAX_PHOTO && sha_hex(&bytes) == sha).then_some(bytes)
    }

    /// The file as bytes to save.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let json = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&json).map_err(|e| e.to_string())?;
        let body = gz.finish().map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(body.len() + 80);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(sha_hex(&body).as_bytes());
        out.push(b'\n');
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// Read a file, refusing anything that is not a whole, unchanged setup
    /// file this build understands. The error is a key of the language packs.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SetupFileError> {
        let rest = bytes.strip_prefix(MAGIC).ok_or(SetupFileError::NotSetup)?;
        if rest.len() < 65 || rest[64] != b'\n' {
            return Err(SetupFileError::Damaged);
        }
        let (sum, body) = (&rest[..64], &rest[65..]);
        if !sum.eq_ignore_ascii_case(sha_hex(body).as_bytes()) {
            return Err(SetupFileError::Damaged);
        }
        let mut json = Vec::new();
        flate2::read::GzDecoder::new(body)
            .take(MAX_BODY + 1)
            .read_to_end(&mut json)
            .map_err(|_| SetupFileError::Damaged)?;
        if json.len() as u64 > MAX_BODY {
            return Err(SetupFileError::Damaged);
        }
        // The version first, so a newer file says so instead of "damaged".
        let head: Value = serde_json::from_slice(&json).map_err(|_| SetupFileError::Damaged)?;
        if head.get("format").and_then(Value::as_str) != Some("khaynjo-setup") {
            return Err(SetupFileError::NotSetup);
        }
        let version = head.get("version").and_then(Value::as_u64).unwrap_or(0);
        if version > FORMAT_VERSION as u64 {
            return Err(SetupFileError::Newer);
        }
        let mut file: SetupFile = serde_json::from_value(head).map_err(|_| SetupFileError::Damaged)?;
        // A setup file never touches the Owner (docs/SHOP_SETUP_FILES.md):
        // Khaynjo never writes one, and one written by hand is left out, so
        // no file can add a second Owner or make someone the Owner.
        file.records.retain(|r| !is_owner_record(r));
        Ok(file)
    }
}

/// A staff record that claims the Owner's role.
fn is_owner_record(r: &SetupRecord) -> bool {
    r.kind == "staff"
        && r.fields
            .get("role")
            .and_then(Value::as_str)
            .is_some_and(|role| role.trim().eq_ignore_ascii_case("owner"))
}

/// Why a file could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupFileError {
    /// Not a Khaynjo setup file at all.
    NotSetup,
    /// Cut short or changed since it was saved.
    Damaged,
    /// Made by a newer Khaynjo.
    Newer,
}

impl SetupFileError {
    /// The sentence to show (English; a `msg_*` key translates it).
    pub fn message(self) -> &'static str {
        match self {
            Self::NotSetup => "This is not a Khaynjo setup file.",
            Self::Damaged => "This setup file is damaged or incomplete. Ask for it again.",
            Self::Newer => "This setup file was made by a newer Khaynjo. Update the app first.",
        }
    }
}

/// Field values that hold a photo start with this.
pub const PHOTO_PREFIX: &str = "photo:";

pub fn sha_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(bytes: &[u8]) -> String {
    // The base64 crate (built optimized): this crate's own loop took seconds
    // on a 37 MB file in a debug build, with nothing on screen.
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(test)]
fn base64_encode_slow(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(B64[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(text) {
        return Some(bytes);
    }
    // Anything the strict decoder refuses (no padding, text after "=")
    // reads as before.
    base64_decode_lenient(text)
}

fn base64_decode_lenient(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in text.bytes() {
        if c == b'=' {
            break;
        }
        let v = B64.iter().position(|&x| x == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_there_and_back() {
        for len in 0..40 {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 % 256) as u8).collect();
            // Files written by older versions read the same.
            assert_eq!(base64_encode(&data), base64_encode_slow(&data), "len {len}");
            let unpadded = base64_encode_slow(&data).trim_end_matches('=').to_string();
            assert_eq!(base64_decode(&unpadded).unwrap(), data, "unpadded len {len}");
            assert_eq!(base64_decode(&base64_encode(&data)).unwrap(), data, "len {len}");
        }
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
    }

    #[test]
    fn the_time_a_file_was_made_is_shown_on_the_readers_clock() {
        let india = chrono::FixedOffset::east_opt(5 * 3600 + 1800).unwrap();
        assert_eq!(made_at_in("2026-12-25T13:22:07+00:00", &india), "2026-12-25T18:52:07+05:30");
        // The date moves with it.
        assert_eq!(made_at_in("2026-12-25T20:00:00+00:00", &india), "2026-12-26T01:30:00+05:30");
        let brazil = chrono::FixedOffset::west_opt(3 * 3600).unwrap();
        assert_eq!(made_at_in("2026-12-25T01:00:00Z", &brazil), "2026-12-24T22:00:00-03:00");
        // Anything else is shown as it is.
        assert_eq!(made_at_in("yesterday", &india), "yesterday");
    }

    #[test]
    fn a_saved_file_reads_back_and_a_changed_one_is_refused() {
        let mut f = SetupFile::new(SetupKind::Setup, "shop-1", "Asha Tea", "Imran");
        let photo = f.add_photo(b"RIFFxxxxWEBP");
        f.records.push(SetupRecord {
            kind: "dish".into(),
            id: "d1".into(),
            fields: [("name".to_string(), Value::from("Chai")), ("image".to_string(), Value::from(photo.clone()))]
                .into_iter()
                .collect(),
            ..Default::default()
        });
        let bytes = f.to_bytes().unwrap();
        let back = SetupFile::from_bytes(&bytes).unwrap();
        assert_eq!(back.records, f.records);
        assert_eq!(back.photo_bytes(&photo).unwrap(), b"RIFFxxxxWEBP");
        // One byte changed anywhere in the body.
        let mut bad = bytes.clone();
        let last = bad.len() - 3;
        bad[last] ^= 1;
        assert_eq!(SetupFile::from_bytes(&bad).unwrap_err(), SetupFileError::Damaged);
        // Cut short.
        assert_eq!(SetupFile::from_bytes(&bytes[..bytes.len() / 2]).unwrap_err(), SetupFileError::Damaged);
        // Not ours.
        assert_eq!(SetupFile::from_bytes(b"PK\x03\x04").unwrap_err(), SetupFileError::NotSetup);
        // A newer format.
        let mut newer = f.clone();
        newer.version = FORMAT_VERSION + 1;
        assert_eq!(SetupFile::from_bytes(&newer.to_bytes().unwrap()).unwrap_err(), SetupFileError::Newer);
    }
}
