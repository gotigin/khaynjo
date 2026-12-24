//! Staff PIN hashes in the shop's diary, sealed.
//!
//! A shop's `staff` rows travel as `row.put` events. Since 2026-12-24 they
//! carry the PIN's hash (never the PIN), so a shop restored from the cloud
//! opens with the PINs its team already knows. A short PIN is quickly
//! guessed from its hash, so the hash is never kept as it came: it is sealed
//! (ChaCha20-Poly1305) with a key held outside the database
//! (`PIN_SEAL_KEY`, 64 hex characters, from SSM in production), bound to
//! the shop and the staff member, and opened again only when the shop's own
//! account pulls its diary. Without a key the hash is not kept at all (the
//! team sets PINs again after a restore, as before).
//!
//! A new PIN, or a removed staff member, leaves no older hash behind: the
//! earlier events of that person have theirs blanked ([`forget_older`]).

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use serde_json::Value;
use uuid::Uuid;

/// Sealed values start with this.
const SEALED: &str = "seal1:";
const FIELD: &str = "pin_hash";

fn key() -> Option<ChaCha20Poly1305> {
    let hex_key = std::env::var("PIN_SEAL_KEY").ok()?;
    let bytes = hex::decode(hex_key.trim()).ok()?;
    (bytes.len() == 32).then(|| ChaCha20Poly1305::new(Key::from_slice(&bytes)))
}

/// Whether PIN hashes are kept (the key is set and readable).
pub fn enabled() -> bool {
    key().is_some()
}

/// The staff row of a `row.put`, if this event is one.
fn staff_row_mut<'a>(event_type: &str, payload: &'a mut Value) -> Option<&'a mut serde_json::Map<String, Value>> {
    if event_type.trim() != "row.put" || payload.get("t").and_then(Value::as_str) != Some("staff") {
        return None;
    }
    payload.get_mut("row")?.as_object_mut()
}

fn aad(books_id: Uuid, staff_id: &str) -> Vec<u8> {
    format!("khaynjo-pin|{books_id}|{staff_id}").into_bytes()
}

/// The payload as it is kept: a staff row's PIN hash sealed (or dropped
/// without a key); a password hash never kept. Other events unchanged.
pub fn seal(books_id: Uuid, event_type: &str, payload: &Value) -> Value {
    let mut out = payload.clone();
    let Some(row) = staff_row_mut(event_type, &mut out) else {
        return out;
    };
    row.remove("password_hash");
    let staff_id = row.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let Some(Value::String(hash)) = row.get(FIELD).cloned() else {
        return out;
    };
    if hash.is_empty() {
        return out;
    }
    let sealed = key().and_then(|cipher| {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ct = cipher
            .encrypt(&nonce, Payload { msg: hash.as_bytes(), aad: &aad(books_id, &staff_id) })
            .ok()?;
        Some(format!("{SEALED}{}:{}", hex::encode(nonce), hex::encode(ct)))
    });
    match sealed {
        Some(s) => row.insert(FIELD.into(), Value::String(s)),
        None => row.remove(FIELD),
    };
    out
}

/// The payload as the shop's own account receives it: a sealed hash opened.
/// One that does not open (another key) goes as none.
pub fn open(books_id: Uuid, event_type: &str, payload: &mut Value) {
    let Some(row) = staff_row_mut(event_type, payload) else {
        return;
    };
    let staff_id = row.get("id").and_then(Value::as_str).unwrap_or("").to_string();
    let Some(Value::String(sealed)) = row.get(FIELD).cloned() else {
        return;
    };
    let Some(rest) = sealed.strip_prefix(SEALED) else {
        return;
    };
    let opened = (|| {
        let (n, ct) = rest.split_once(':')?;
        let nonce = hex::decode(n).ok().filter(|n| n.len() == 12)?;
        let ct = hex::decode(ct).ok()?;
        let plain = key()?
            .decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad(books_id, &staff_id) })
            .ok()?;
        String::from_utf8(plain).ok()
    })();
    match opened {
        Some(hash) => row.insert(FIELD.into(), Value::String(hash)),
        None => row.remove(FIELD),
    };
}

/// The payload without any PIN hash: two pushes of one event compare equal
/// whatever became of the hash (sealed with a new nonce, or blanked since).
pub fn without_pin(event_type: &str, payload: &Value) -> Value {
    let mut out = payload.clone();
    if let Some(row) = staff_row_mut(event_type, &mut out) {
        row.remove(FIELD);
        row.remove("password_hash");
    }
    out
}

/// The staff member a stored event names, when it is a staff row change.
pub fn staff_id_of(event_type: &str, payload: &Value) -> Option<String> {
    let t = event_type.trim();
    if (t != "row.put" && t != "row.del") || payload.get("t").and_then(Value::as_str) != Some("staff") {
        return None;
    }
    let src = if t == "row.put" { payload.get("row") } else { payload.get("key") };
    src?.get("id").and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty())
}

/// Blank the PIN hash in this shop's earlier events of one staff member:
/// the newest event holds the only hash the cloud keeps.
pub async fn forget_older(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    books_id: Uuid,
    staff_id: &str,
    newest_event: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE book_events
        SET payload_json = payload_json #- '{row,pin_hash}'
        WHERE books_id = $1 AND event_type = 'row.put'
          AND payload_json->>'t' = 'staff'
          AND payload_json->'row'->>'id' = $2
          AND payload_json->'row' ? 'pin_hash'
          AND event_id <> $3
        "#,
    )
    .bind(books_id)
    .bind(staff_id)
    .bind(newest_event)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Env is process-wide: one test sets the key and checks all the cases.
    #[test]
    fn a_pin_hash_is_kept_sealed_and_opens_only_for_its_shop_and_person() {
        let books = Uuid::new_v4();
        let ev = json!({"t": "staff", "row": {"id": "s1", "name": "Raju", "pin_hash": "sha256:aa:bb", "password_hash": "x"}});
        // SAFETY: tests in this module only.
        std::env::remove_var("PIN_SEAL_KEY");
        let none = seal(books, "row.put", &ev);
        assert!(none["row"].get("pin_hash").is_none(), "without a key nothing is kept");
        assert!(none["row"].get("password_hash").is_none());
        std::env::set_var("PIN_SEAL_KEY", "11".repeat(32));
        let kept = seal(books, "row.put", &ev);
        let s = kept["row"]["pin_hash"].as_str().unwrap();
        assert!(s.starts_with(SEALED) && !s.contains("sha256"), "{s}");
        assert!(kept["row"].get("password_hash").is_none());
        assert_eq!(without_pin("row.put", &kept), without_pin("row.put", &ev));
        let mut back = kept.clone();
        open(books, "row.put", &mut back);
        assert_eq!(back["row"]["pin_hash"], "sha256:aa:bb");
        // Another shop, or the hash moved to another person: it does not open.
        let mut other = kept.clone();
        open(Uuid::new_v4(), "row.put", &mut other);
        assert!(other["row"].get("pin_hash").is_none());
        let mut moved = kept.clone();
        moved["row"]["id"] = json!("s2");
        open(books, "row.put", &mut moved);
        assert!(moved["row"].get("pin_hash").is_none());
        // Other events pass as they are.
        let sale = json!({"id": "x", "pin_hash": "sha256:1"});
        assert_eq!(seal(books, "sale.finalize", &sale), sale);
        assert_eq!(staff_id_of("row.del", &json!({"t": "staff", "key": {"id": "s1"}})).as_deref(), Some("s1"));
        std::env::remove_var("PIN_SEAL_KEY");
    }
}
