//! A shop's photos in Khaynjo Cloud (owner plan 2026-12-21, step 8).
//!
//! Dish and category photos (`item`) and the shop's own images (`brand`:
//! logo, stamp, payment QR) are kept as files in object storage, never in
//! the database: S3 in production (`PHOTO_BUCKET`), a folder in development
//! (`PHOTO_DIR`). The database keeps one row per photo (`shop_photos`) with
//! its size and hash. Only WebP and AVIF, at most 500 KB each.
//!
//! Metering is the diary's: a stored photo counts against the shop's quota,
//! a photo sent counts as normal sync when it changed in the last 30 days
//! and as a copy when older (a restore); past the copy allowance it is sent
//! slower, never refused.
//!
//! Gates are the diary's too: uploading and deleting need the push gate and
//! the writer's turn (`sync::refuse_push`), listing and fetching the pull
//! gate.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{self, code, ApiPath, ApiQuery};
use crate::entitlement::SyncOp;
use crate::sync;
use crate::usage;
use crate::AppState;

/// The largest photo kept: 500 KB (owner, 2026-12-21).
pub const MAX_PHOTO_BYTES: usize = 500 * 1024;
const MAX_NAME_CHARS: usize = 100;
/// Photos in one shop. A menu of a few hundred dishes is far below it.
const MAX_PHOTOS_PER_SHOP: i64 = 5_000;

const MSG_PHOTOS_OFF: &str = "photo storage is not set up on this service";
const MSG_PHOTO_INVALID: &str = "a photo must be a WebP or AVIF file of at most 500 KB, named like name.webp";
const MSG_PHOTO_NOT_FOUND: &str = "no such photo in this shop's cloud copy";
const MSG_TOO_MANY: &str = "this shop keeps 5000 photos at most in the cloud";

/// Where photo files live.
#[derive(Clone)]
pub enum PhotoStore {
    /// Neither `PHOTO_BUCKET` nor `PHOTO_DIR`: photo routes answer 503.
    Off,
    /// A folder (development and tests).
    Dir(PathBuf),
    S3 {
        client: aws_sdk_s3::Client,
        bucket: String,
    },
}

impl PhotoStore {
    /// `PHOTO_BUCKET` (S3, region from the usual AWS settings) wins over
    /// `PHOTO_DIR`.
    pub async fn from_env() -> PhotoStore {
        let var = |k: &str| {
            std::env::var(k)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        if let Some(bucket) = var("PHOTO_BUCKET") {
            let cfg = aws_config::defaults(aws_config::BehaviorVersion::latest())
                .load()
                .await;
            return PhotoStore::S3 {
                client: aws_sdk_s3::Client::new(&cfg),
                bucket,
            };
        }
        match var("PHOTO_DIR") {
            Some(dir) => PhotoStore::Dir(PathBuf::from(dir)),
            None => PhotoStore::Off,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            PhotoStore::Off => "off".into(),
            PhotoStore::Dir(d) => format!("folder {}", d.display()),
            PhotoStore::S3 { bucket, .. } => format!("s3://{bucket}"),
        }
    }

    fn is_off(&self) -> bool {
        matches!(self, PhotoStore::Off)
    }

    async fn put(&self, key: &str, bytes: Bytes, content_type: &str) -> Result<(), String> {
        match self {
            PhotoStore::Off => Err("photo storage off".into()),
            PhotoStore::Dir(root) => {
                let path = root.join(key);
                if let Some(parent) = path.parent() {
                    tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
                }
                // Write beside, then rename: a reader never sees half a file.
                let tmp = path.with_extension("part");
                tokio::fs::write(&tmp, &bytes).await.map_err(|e| e.to_string())?;
                tokio::fs::rename(&tmp, &path).await.map_err(|e| e.to_string())
            }
            PhotoStore::S3 { client, bucket } => client
                .put_object()
                .bucket(bucket)
                .key(key)
                .content_type(content_type)
                .body(bytes.to_vec().into())
                .send()
                .await
                .map(|_| ())
                .map_err(|e| format!("{e:?}")),
        }
    }

    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        match self {
            PhotoStore::Off => Ok(None),
            PhotoStore::Dir(root) => match tokio::fs::read(root.join(key)).await {
                Ok(b) => Ok(Some(b)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.to_string()),
            },
            PhotoStore::S3 { client, bucket } => {
                match client.get_object().bucket(bucket).key(key).send().await {
                    Ok(out) => out
                        .body
                        .collect()
                        .await
                        .map(|b| Some(b.into_bytes().to_vec()))
                        .map_err(|e| e.to_string()),
                    Err(e) => {
                        if e.as_service_error().is_some_and(|s| s.is_no_such_key()) {
                            Ok(None)
                        } else {
                            Err(format!("{e:?}"))
                        }
                    }
                }
            }
        }
    }

    async fn delete(&self, key: &str) -> Result<(), String> {
        match self {
            PhotoStore::Off => Ok(()),
            PhotoStore::Dir(root) => match tokio::fs::remove_file(root.join(key)).await {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            },
            PhotoStore::S3 { client, bucket } => client
                .delete_object()
                .bucket(bucket)
                .key(key)
                .send()
                .await
                .map(|_| ())
                .map_err(|e| format!("{e:?}")),
        }
    }
}

impl PhotoStore {
    /// Delete every file kept under `prefix`, also any a failed upload left
    /// without its row. Returns how many were deleted.
    async fn delete_prefix(&self, prefix: &str) -> Result<u64, String> {
        match self {
            PhotoStore::Off => Ok(0),
            PhotoStore::Dir(root) => {
                let dir = root.join(prefix);
                let mut n = 0u64;
                let mut stack = vec![dir.clone()];
                while let Some(d) = stack.pop() {
                    let mut entries = match tokio::fs::read_dir(&d).await {
                        Ok(e) => e,
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(e.to_string()),
                    };
                    while let Some(entry) = entries.next_entry().await.map_err(|e| e.to_string())? {
                        let path = entry.path();
                        if entry.file_type().await.map_err(|e| e.to_string())?.is_dir() {
                            stack.push(path);
                        } else {
                            tokio::fs::remove_file(&path).await.map_err(|e| e.to_string())?;
                            n += 1;
                        }
                    }
                }
                match tokio::fs::remove_dir_all(&dir).await {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                    _ => Ok(n),
                }
            }
            PhotoStore::S3 { client, bucket } => {
                let mut n = 0u64;
                loop {
                    // Listed again after each page is deleted: what is left
                    // is always the next page.
                    let page = client
                        .list_objects_v2()
                        .bucket(bucket)
                        .prefix(prefix)
                        .send()
                        .await
                        .map_err(|e| format!("{e:?}"))?;
                    let keys: Vec<String> = page.contents().iter().filter_map(|o| o.key().map(str::to_string)).collect();
                    if keys.is_empty() {
                        return Ok(n);
                    }
                    for key in keys {
                        client
                            .delete_object()
                            .bucket(bucket)
                            .key(&key)
                            .send()
                            .await
                            .map_err(|e| format!("{e:?}"))?;
                        n += 1;
                    }
                }
            }
        }
    }
}

/// Every photo file and row of a shop, for an account deleted for good:
/// the files under the shop's folder first (also any a failed upload left
/// without a row), then the rows. A failure leaves the rows, so the next
/// run tries again.
///
/// Listing the folder needs `s3:ListBucket`, which the live task role was
/// not given (it has get/put/delete on `shops/*`). Without it, each file a
/// row names is deleted instead, and a failure still leaves the rows.
pub async fn purge_shop_photos(state: &AppState, books_id: Uuid) -> Result<u64, String> {
    let n = match state.photos.delete_prefix(&format!("shops/{books_id}/")).await {
        Ok(n) => n,
        Err(e) => {
            tracing::info!(%books_id, error = %e, "photo folder not listed; deleting the files the rows name");
            let names: Vec<(String, String)> =
                sqlx::query_as("SELECT kind, name FROM shop_photos WHERE books_id = $1")
                    .bind(books_id)
                    .fetch_all(&state.pool)
                    .await
                    .map_err(|e| e.to_string())?;
            for (kind, name) in &names {
                state.photos.delete(&object_key(books_id, kind, name)).await?;
            }
            names.len() as u64
        }
    };
    delete_rows(&state.pool, books_id, None).await.map_err(|e| e.to_string())?;
    Ok(n)
}

fn object_key(books_id: Uuid, kind: &str, name: &str) -> String {
    format!("shops/{books_id}/{kind}/{name}")
}

/// What the bytes are: `image/webp`, `image/avif`, or neither.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" && matches!(&bytes[8..12], b"avif" | b"avis") {
        return Some("image/avif");
    }
    None
}

/// A photo's kind and file name are path parts in storage: only plain names.
pub fn valid_name(kind: &str, name: &str) -> bool {
    matches!(kind, "item" | "brand")
        && !name.is_empty()
        && name.chars().count() <= MAX_NAME_CHARS
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        && (name.ends_with(".webp") || name.ends_with(".avif"))
}

fn invalid() -> Response {
    api::refuse(StatusCode::BAD_REQUEST, code::PHOTO_INVALID, MSG_PHOTO_INVALID)
}

fn photos_off() -> Response {
    api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::PHOTOS_OFF, MSG_PHOTOS_OFF)
}

fn not_found() -> Response {
    api::refuse(StatusCode::NOT_FOUND, code::NOT_FOUND, MSG_PHOTO_NOT_FOUND)
}

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/sync/books/{books_id}/photos", get(list_photos).delete(delete_every_photo))
        .route(
            "/v1/sync/books/{books_id}/photos/{kind}/{name}",
            get(get_photo).put(put_photo).delete(delete_photo),
        )
}

#[derive(Serialize)]
struct PhotoOut {
    kind: String,
    name: String,
    bytes: i64,
    sha256: String,
    updated_at: String,
}

async fn list_photos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Pull).await?;
    let rows = sqlx::query(
        "SELECT kind, name, bytes, sha256, updated_at FROM shop_photos WHERE books_id = $1 ORDER BY kind, name",
    )
    .bind(books_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| api::internal("list the shop's photos", e))?;
    let photos: Vec<PhotoOut> = rows
        .into_iter()
        .map(|r| PhotoOut {
            kind: r.get("kind"),
            name: r.get("name"),
            bytes: r.get::<i32, _>("bytes") as i64,
            sha256: r.get("sha256"),
            updated_at: r.get::<chrono::DateTime<chrono::Utc>, _>("updated_at").to_rfc3339(),
        })
        .collect();
    Ok(Json(serde_json::json!({ "photos": photos })))
}

#[derive(Deserialize)]
struct WriterQuery {
    device_id: String,
}

async fn put_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath((books_id_s, kind, name)): ApiPath<(String, String, String)>,
    ApiQuery(q): ApiQuery<WriterQuery>,
    body: Bytes,
) -> Result<impl IntoResponse, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Push).await?;
    if state.photos.is_off() {
        return Err(photos_off());
    }
    if !valid_name(&kind, &name) || body.is_empty() || body.len() > MAX_PHOTO_BYTES {
        return Err(invalid());
    }
    let content_type = sniff(&body).ok_or_else(invalid)?;
    if !name.ends_with(content_type.trim_start_matches("image/")) {
        return Err(invalid());
    }
    let device_id = sync::writer_device(&state.pool, books_id, &q.device_id).await?;
    let sha = hex::encode(Sha256::digest(&body));
    let bytes = body.len() as i64;

    let had: Option<(i32, String)> = sqlx::query_as(
        "SELECT bytes, sha256 FROM shop_photos WHERE books_id = $1 AND kind = $2 AND name = $3",
    )
    .bind(books_id)
    .bind(&kind)
    .bind(&name)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| api::internal("read the photo's row", e))?;
    if had.as_ref().is_some_and(|(_, s)| *s == sha) {
        return Ok(Json(serde_json::json!({ "ok": true, "sha256": sha, "stored": false })));
    }
    if had.is_none() {
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM shop_photos WHERE books_id = $1")
            .bind(books_id)
            .fetch_one(&state.pool)
            .await
            .map_err(|e| api::internal("count the shop's photos", e))?;
        if count >= MAX_PHOTOS_PER_SHOP {
            return Err(api::refuse(StatusCode::BAD_REQUEST, code::PHOTO_INVALID, MSG_TOO_MANY));
        }
    }

    // The file first, then its row: a row never names a file that is not
    // there. A file whose row never came is written again by the next try.
    state
        .photos
        .put(&object_key(books_id, &kind, &name), body, content_type)
        .await
        .map_err(|e| api::internal("store the photo", e))?;

    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| api::internal("record the photo", e))?;
    let old: Option<i32> = sqlx::query_scalar(
        r#"
        WITH old AS (
            SELECT bytes FROM shop_photos WHERE books_id = $1 AND kind = $2 AND name = $3 FOR UPDATE
        ), up AS (
            INSERT INTO shop_photos (books_id, kind, name, bytes, sha256, content_type, device_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (books_id, kind, name) DO UPDATE SET
                bytes = EXCLUDED.bytes, sha256 = EXCLUDED.sha256,
                content_type = EXCLUDED.content_type, device_id = EXCLUDED.device_id,
                updated_at = now()
        )
        SELECT bytes FROM old
        "#,
    )
    .bind(books_id)
    .bind(&kind)
    .bind(&name)
    .bind(bytes as i32)
    .bind(&sha)
    .bind(content_type)
    .bind(device_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| api::internal("record the photo", e))?;
    usage::add_stored(&mut tx, books_id, bytes - old.unwrap_or(0) as i64)
        .await
        .map_err(|e| api::internal("count the shop's storage", e))?;
    tx.commit()
        .await
        .map_err(|e| api::internal("record the photo", e))?;
    tokio::spawn(usage::check_alerts(state.pool.clone(), state.mail.clone(), books_id));
    Ok(Json(serde_json::json!({ "ok": true, "sha256": sha, "stored": true })))
}

async fn get_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath((books_id_s, kind, name)): ApiPath<(String, String, String)>,
) -> Result<Response, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Pull).await?;
    if state.photos.is_off() {
        return Err(photos_off());
    }
    if !valid_name(&kind, &name) {
        return Err(not_found());
    }
    let row = sqlx::query(
        r#"
        SELECT sha256, content_type,
               updated_at < now() - make_interval(days => $4) AS is_copy
        FROM shop_photos WHERE books_id = $1 AND kind = $2 AND name = $3
        "#,
    )
    .bind(books_id)
    .bind(&kind)
    .bind(&name)
    .bind(usage::FRESH_DAYS as i32)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| api::internal("read the photo's row", e))?
    .ok_or_else(not_found)?;
    let bytes = state
        .photos
        .get(&object_key(books_id, &kind, &name))
        .await
        .map_err(|e| api::internal("read the photo", e))?
        .ok_or_else(not_found)?;

    // Metering, as for events: a photo changed in the last 30 days is normal
    // sync; an older one sent again is a copy.
    let n = bytes.len() as i64;
    let is_copy: bool = row.get("is_copy");
    let (new_bytes, copy_bytes) = if is_copy { (0, n) } else { (n, 0) };
    let term = crate::db::shop_entitlement_for(&state.pool, books_id)
        .await
        .map_err(|e| api::internal("read the shop's entitlement", e))?;
    let copy_after = usage::add_sent(
        &state.pool,
        books_id,
        new_bytes,
        copy_bytes,
        term.as_ref().and_then(|t| t.ends_at),
    )
    .await
    .map_err(|e| api::internal("count what the cloud sent", e))?;
    if copy_bytes > 0 {
        tokio::spawn(usage::check_alerts(state.pool.clone(), state.mail.clone(), books_id));
        let quota_gb = term.as_ref().and_then(|t| t.quota_gb);
        let wait = usage::slow_delay(copy_bytes, copy_after, usage::copy_allowance_bytes(quota_gb));
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }

    let content_type: String = row.get("content_type");
    let sha: String = row.get("sha256");
    let mut resp = bytes.into_response();
    let h = resp.headers_mut();
    if let Ok(v) = HeaderValue::from_str(&content_type) {
        h.insert(header::CONTENT_TYPE, v);
    }
    if let Ok(v) = HeaderValue::from_str(&sha) {
        h.insert("x-photo-sha256", v);
    }
    Ok(resp)
}

async fn delete_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath((books_id_s, kind, name)): ApiPath<(String, String, String)>,
    ApiQuery(q): ApiQuery<WriterQuery>,
) -> Result<impl IntoResponse, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Push).await?;
    if !valid_name(&kind, &name) {
        return Ok(Json(serde_json::json!({ "ok": true, "deleted": false })));
    }
    sync::writer_device(&state.pool, books_id, &q.device_id).await?;
    let deleted = delete_rows(&state.pool, books_id, Some((&kind, &name)))
        .await
        .map_err(|e| api::internal("delete the photo", e))?;
    if deleted > 0 {
        if let Err(e) = state.photos.delete(&object_key(books_id, &kind, &name)).await {
            // The row is gone, so nothing names the file: it is only space.
            tracing::warn!(%books_id, kind, name, error = %e, "photo row deleted; file stays");
        }
    }
    Ok(Json(serde_json::json!({ "ok": true, "deleted": deleted > 0 })))
}

/// The owner's "Delete photos": every photo of the shop goes from the
/// cloud. The till keeps its files and does not send them again until one
/// changes.
async fn delete_every_photo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiQuery(q): ApiQuery<WriterQuery>,
) -> Result<impl IntoResponse, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Push).await?;
    sync::writer_device(&state.pool, books_id, &q.device_id).await?;
    let n = delete_all(&state, books_id)
        .await
        .map_err(|e| api::internal("delete the shop's photos", e))?;
    Ok(Json(serde_json::json!({ "ok": true, "deleted": n })))
}

/// Delete photo rows (one, or all of the shop's) and take their bytes off
/// the shop's storage. Returns how many went.
async fn delete_rows(
    pool: &sqlx::PgPool,
    books_id: Uuid,
    one: Option<(&str, &str)>,
) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let (n, bytes): (i64, Option<i64>) = sqlx::query_as(
        r#"
        WITH gone AS (
            DELETE FROM shop_photos
            WHERE books_id = $1 AND ($2::TEXT IS NULL OR (kind = $2 AND name = $3))
            RETURNING bytes
        )
        SELECT count(*), SUM(bytes)::BIGINT FROM gone
        "#,
    )
    .bind(books_id)
    .bind(one.map(|o| o.0))
    .bind(one.map(|o| o.1))
    .fetch_one(&mut *tx)
    .await?;
    if let Some(b) = bytes.filter(|b| *b > 0) {
        sqlx::query(
            "UPDATE shop_usage SET stored_bytes = GREATEST(stored_bytes - $2, 0), updated_at = now() WHERE books_id = $1",
        )
        .bind(books_id)
        .bind(b)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(n as u64)
}

/// Every photo of a shop goes: its rows, then its files. Part of deleting
/// the shop's cloud copy.
pub async fn delete_all(state: &AppState, books_id: Uuid) -> Result<u64, String> {
    let names: Vec<(String, String)> =
        sqlx::query_as("SELECT kind, name FROM shop_photos WHERE books_id = $1")
            .bind(books_id)
            .fetch_all(&state.pool)
            .await
            .map_err(|e| e.to_string())?;
    let n = delete_rows(&state.pool, books_id, None)
        .await
        .map_err(|e| e.to_string())?;
    for (kind, name) in names {
        if let Err(e) = state.photos.delete(&object_key(books_id, &kind, &name)).await {
            tracing::warn!(%books_id, kind, name, error = %e, "photo row deleted; file stays");
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_webp_and_avif_are_photos() {
        let mut webp = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        webp.extend([0u8; 8]);
        assert_eq!(sniff(&webp), Some("image/webp"));
        let avif = b"\0\0\0\x1cftypavif\0\0\0\0".to_vec();
        assert_eq!(sniff(&avif), Some("image/avif"));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"), None);
        assert_eq!(sniff(b"\xff\xd8\xff\xe0\0\x10JFIF\0\x01"), None);
        assert_eq!(sniff(b"RIFF"), None);
    }

    #[test]
    fn a_photo_name_is_a_plain_file_name() {
        assert!(valid_name("item", "p-12_a.webp"));
        assert!(valid_name("brand", "bill_logo.avif"));
        assert!(!valid_name("other", "a.webp"));
        assert!(!valid_name("item", "../a.webp"));
        assert!(!valid_name("item", ".webp"));
        assert!(!valid_name("item", "a.png"));
        assert!(!valid_name("item", "a b.webp"));
        assert!(!valid_name("item", &format!("{}.webp", "a".repeat(100))));
    }
}
