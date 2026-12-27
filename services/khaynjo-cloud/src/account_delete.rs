//! Deleting an account, and coming back (owner decisions 2026-12-24).
//!
//! The person deletes their Khaynjo account from the website (the app opens
//! the same page). With a fresh sign-in they choose what happens to their
//! shops' cloud data: it goes now, or it is kept, locked, for a number of
//! days they pick (at most until their latest paid year ends, or
//! [`UNPAID_KEEP_DAYS`] without one). Then:
//!
//! 1. Here, the account becomes a tombstone at once: its Firebase user id,
//!    username, email, phone and name are taken off, so no sign-in reaches
//!    it any more, and the same sign-in would make a new, empty account.
//! 2. The page deletes the Firebase user itself (the cloud holds no Firebase
//!    admin key). If that step never happens, the old sign-in still works;
//!    it is recognised by `old_firebase_uid` and told to finish.
//! 3. The shops' data is purged now or on the chosen day ([`run`]): events
//!    (sales, staff, sealed PINs, customers, settings), photos and their
//!    files, devices, leases, WhatsApp sends and the shop's link to Wadhu
//!    Connect, usage, reminders and the shops' names. Safe to run again: each
//!    step deletes what is still there.
//! 4. Kept for good: payment records (`billing_checkouts`, `billing_events`;
//!    Paddle, the seller, keeps its own invoices). Kept while a paid year
//!    lasts: a bare shop row with its paid-year row, the verified email and
//!    the recovery code's hash, so the same person can take the remaining
//!    time back. When the year ends, those go too ([`scrub_finished`]).
//!
//! Coming back: signing in again never restores anything by itself. A new
//! account whose *verified* email is the one kept, or anyone who gives the
//! recovery code shown at deletion, is offered the kept shops: Restore
//! (they move to the new account), or Delete it now. A phone number alone
//! never matches: numbers are given to other people again.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::OsRng;
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{self, code, ApiJson};
use crate::auth::FirebaseClaims;
use crate::db;
use crate::AppState;

/// The longest data is kept for an account with no paid year running.
pub const UNPAID_KEEP_DAYS: i64 = 30;

/// How recent the sign-in must be to delete (seconds): the page asks for
/// the password or provider again just before. Firebase itself refuses to
/// delete a user whose sign-in is older than about five minutes.
pub const FRESH_SIGN_IN_SECS: i64 = 10 * 60;

/// How often kept data is checked for its day.
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/me/deletion", get(deletion_view))
        .route("/v1/me/delete", post(delete_account))
        .route("/v1/me/deleted/find", post(find_by_code))
        .route("/v1/me/deleted/restore", post(restore))
        .route("/v1/me/deleted/purge", post(purge_now))
        .route("/v1/sync/books/{books_id}/claim", get(claim_state))
}

/// `GET /v1/sync/books/{books_id}/claim`: may the signed-in account take
/// this shop id, as the app asks when someone signs in on a shop whose books
/// remember another account (`cloud_auth::ShopOwnership`)?
///
/// - `yours`: the caller's shop.
/// - `free`: no account holds it (never registered, or its account was
///   deleted and nothing is kept): registering it makes it the caller's.
/// - `kept_for_you`: a deleted account of the caller's verified email keeps
///   it: restore that account first (`/v1/me/deleted/restore`).
/// - `taken`: another account's (also a deleted account that is not the
///   caller's).
///
/// Only an app that already holds the shop's id (a random UUID) asks.
async fn claim_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    crate::api::ApiPath(books_id_s): crate::api::ApiPath<String>,
) -> Result<Response, Response> {
    let (claims, account) = signed_in(&state, &headers).await?;
    let books_id = crate::sync::parse_books_id(&books_id_s)?;
    let row = sqlx::query(
        "SELECT b.account_id, a.deleted_at, a.recover_email FROM books b \
         JOIN accounts a ON a.account_id = b.account_id WHERE b.books_id = $1",
    )
    .bind(books_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| api::internal("read the shop's owner", e))?;
    let answer = match row {
        None => "free",
        Some(r) if r.get::<Uuid, _>("account_id") == account.account_id => "yours",
        Some(r) => {
            let deleted: Option<DateTime<Utc>> = r.get("deleted_at");
            let kept: Option<String> = r.get("recover_email");
            match (deleted, kept, verified_email(&claims)) {
                (Some(_), Some(kept), Some(mine)) if kept == mine => "kept_for_you",
                _ => "taken",
            }
        }
    };
    Ok(Json(json!({ "books_id": books_id.to_string(), "state": answer })).into_response())
}

async fn signed_in(state: &AppState, headers: &HeaderMap) -> Result<(FirebaseClaims, db::Account), Response> {
    let token = crate::routes::bearer_token(headers).ok_or_else(|| api::unauthorized("no bearer token"))?;
    let claims = state.verifier.verify(&token).await.map_err(api::unauthorized)?;
    let account = db::ensure_account(&state.pool, state.product_code, &state.verifier.issuer(), &claims)
        .await
        .map_err(|e| api::internal("find or create the account", e))?;
    Ok((claims, account))
}

/// The email a deleted account may be found by: only one the sign-in
/// proved, in lower case.
fn verified_email(claims: &FirebaseClaims) -> Option<String> {
    claims
        .email
        .as_deref()
        .map(str::trim)
        .filter(|e| claims.email_verified && e.contains('@'))
        .map(str::to_lowercase)
}

/// A recovery code: 16 letters and digits in four groups, without the ones
/// people mix up (0/O, 1/I/L). About 79 bits.
fn new_recovery_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    let chars: Vec<char> = bytes.iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect();
    chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

/// The code as typed: case, spaces and dashes do not matter.
fn code_hash(typed: &str) -> Option<String> {
    let clean: String = typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (clean.len() == 16).then(|| hex::encode(Sha256::digest(clean.as_bytes())))
}

/// The latest end of a paid year among the account's shops, when one is
/// still running.
async fn latest_paid_end(pool: &PgPool, account_id: Uuid, now: DateTime<Utc>) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT MAX(e.ends_at) FROM shop_entitlements e JOIN books b ON b.books_id = e.books_id \
         WHERE b.account_id = $1 AND e.ends_at > $2",
    )
    .bind(account_id)
    .bind(now)
    .fetch_one(pool)
    .await
}

/// The most days the account's data may be kept from `now`.
pub fn max_keep_days(now: DateTime<Utc>, paid_end: Option<DateTime<Utc>>) -> i64 {
    let paid = paid_end.map(|end| (end - now).num_seconds().max(0).div_euclid(86_400)).unwrap_or(0);
    paid.max(UNPAID_KEEP_DAYS)
}

/// An account's shops as the deletion pages show them: id, name as typed
/// (never translated), and the end of a paid year still running.
async fn shops_of(pool: &PgPool, account_id: Uuid, now: DateTime<Utc>) -> Result<Vec<Value>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT b.books_id, b.display_name, e.ends_at FROM books b \
         LEFT JOIN shop_entitlements e ON e.books_id = b.books_id \
         WHERE b.account_id = $1 ORDER BY b.created_at, b.books_id",
    )
    .bind(account_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let ends: Option<DateTime<Utc>> = r.get("ends_at");
            json!({
                "books_id": r.get::<Uuid, _>("books_id").to_string(),
                "display_name": r.get::<Option<String>, _>("display_name"),
                "paid_until": ends.filter(|e| *e > now).map(|e| e.to_rfc3339()),
            })
        })
        .collect())
}

/// A deleted account the caller may restore, as shown to them.
async fn kept_view(pool: &PgPool, row: &sqlx::postgres::PgRow, now: DateTime<Utc>) -> Result<Value, sqlx::Error> {
    let id: Uuid = row.get("account_id");
    let deleted_at: DateTime<Utc> = row.get("deleted_at");
    let kept_until: Option<DateTime<Utc>> = row.get("data_kept_until");
    let purged: Option<DateTime<Utc>> = row.get("data_purged_at");
    Ok(json!({
        "deleted_account_id": id.to_string(),
        "deleted_at": deleted_at.to_rfc3339(),
        "data_kept_until": kept_until.filter(|_| purged.is_none()).map(|t| t.to_rfc3339()),
        "data_kept": purged.is_none(),
        "shops": shops_of(pool, id, now).await?,
    }))
}

const KEPT_COLUMNS: &str = "account_id, deleted_at, data_kept_until, data_purged_at";

/// Deleted accounts that still hold something to give back (kept data, or
/// a shop with paid time left).
const HAS_SOMETHING: &str = "deleted_at IS NOT NULL AND restored_to IS NULL AND contact_scrubbed_at IS NULL \
    AND (data_purged_at IS NULL OR EXISTS (SELECT 1 FROM books b JOIN shop_entitlements e ON e.books_id = b.books_id \
         WHERE b.account_id = accounts.account_id AND e.ends_at > now()))";

/// `GET /v1/me/deletion`: what the deletion page needs. The signed-in
/// account's shops and how long their data may be kept; whether this very
/// sign-in belongs to an account deleted halfway (`unfinished`); and the
/// deleted accounts this verified email may take back (`kept`).
async fn deletion_view(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Result<Response, Response> {
    let (claims, account) = signed_in(&state, &headers).await?;
    let now = Utc::now();
    let paid_end = latest_paid_end(&state.pool, account.account_id, now)
        .await
        .map_err(|e| api::internal("read the paid years", e))?;
    let shops = shops_of(&state.pool, account.account_id, now)
        .await
        .map_err(|e| api::internal("read the shops", e))?;
    let unfinished: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM accounts WHERE old_firebase_uid = $1)")
        .bind(&claims.uid)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| api::internal("check an earlier deletion", e))?;
    let mut kept = Vec::new();
    if let Some(email) = verified_email(&claims) {
        let rows = sqlx::query(&format!(
            "SELECT {KEPT_COLUMNS} FROM accounts WHERE recover_email = $1 AND {HAS_SOMETHING} ORDER BY deleted_at DESC"
        ))
        .bind(&email)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| api::internal("find deleted accounts", e))?;
        for row in &rows {
            kept.push(kept_view(&state.pool, row, now).await.map_err(|e| api::internal("read a deleted account", e))?);
        }
    }
    let max_days = max_keep_days(now, paid_end);
    Ok(Json(json!({
        "email": claims.email,
        "email_verified": claims.email_verified,
        "shops": shops,
        "max_keep_days": max_days,
        "max_keep_until": (now + Duration::days(max_days)).to_rfc3339(),
        "paid_until": paid_end.map(|t| t.to_rfc3339()),
        "unfinished": unfinished,
        "kept": kept,
    }))
    .into_response())
}

#[derive(Deserialize)]
struct DeleteBody {
    /// Must be `"DELETE"`: the page's typed confirmation.
    confirm: String,
    /// Days to keep the shops' data, locked; 0 or absent: delete it now.
    #[serde(default)]
    keep_days: i64,
}

/// `POST /v1/me/delete`: close the signed-in account now. Answers the date
/// the data goes, and the recovery code when there is anything to come
/// back for (shown once; only its hash is kept).
async fn delete_account(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<DeleteBody>,
) -> Result<Response, Response> {
    let (claims, account) = signed_in(&state, &headers).await?;
    if body.confirm != "DELETE" {
        return Err(api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "type DELETE to confirm"));
    }
    let now = Utc::now();
    let fresh = claims.auth_time.is_some_and(|t| now.timestamp() - t <= FRESH_SIGN_IN_SECS);
    if !fresh {
        return Err(api::refuse(
            StatusCode::FORBIDDEN,
            code::SIGN_IN_AGAIN,
            "sign in again just before deleting the account",
        ));
    }
    let paid_end = latest_paid_end(&state.pool, account.account_id, now)
        .await
        .map_err(|e| api::internal("read the paid years", e))?;
    let max_days = max_keep_days(now, paid_end);
    if body.keep_days < 0 || body.keep_days > max_days {
        return Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::KEEP_TOO_LONG,
            "the shop data can be kept only until the latest paid year ends, or 30 days without one",
        ));
    }
    let keep_until = (body.keep_days > 0).then(|| now + Duration::days(body.keep_days));
    let email = verified_email(&claims);
    // A code is worth having only when something is kept to come back for.
    let something_kept = keep_until.is_some() || paid_end.is_some();
    let recovery = something_kept.then(new_recovery_code);
    let closed = sqlx::query(
        r#"
        UPDATE accounts SET
            deleted_at = $2,
            data_kept_until = $3,
            old_firebase_uid = firebase_uid,
            firebase_uid = 'deleted:' || account_id::text,
            username = 'deleted-' || account_id::text,
            email = NULL, phone = NULL, display_name = NULL,
            recover_email = CASE WHEN $6 THEN $4 ELSE NULL END,
            recovery_code_sha256 = $5,
            updated_at = $2
        WHERE account_id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(account.account_id)
    .bind(now)
    .bind(keep_until)
    .bind(&email)
    .bind(recovery.as_deref().and_then(code_hash))
    .bind(something_kept)
    .execute(&state.pool)
    .await
    .map_err(|e| api::internal("close the account", e))?;
    if closed.rows_affected() != 1 {
        return Err(api::internal("close the account", "account row not found"));
    }
    tracing::info!(account = %account.account_id, keep_days = body.keep_days, "account deleted");

    if keep_until.is_none() {
        // Delete now: what fails here, the hourly run finishes.
        if let Err(e) = purge_account(&state, account.account_id).await {
            tracing::warn!(account = %account.account_id, error = %e, "purge left for the next run");
        }
        let _ = scrub_finished(&state.pool, Utc::now()).await;
    }
    if let Some(to) = claims.email.as_deref().filter(|e| e.contains('@')) {
        let mail = state.mail.clone();
        let (to, code) = (to.to_string(), recovery.clone());
        let (kept, paid) = (keep_until.map(|t| t.to_rfc3339()), paid_end.map(|t| t.to_rfc3339()));
        tokio::spawn(async move {
            if let Err(e) = crate::mail::send_account_deleted(&mail, &to, kept.as_deref(), paid.as_deref(), code.as_deref()).await {
                tracing::warn!(error = %e, "account deletion mail not sent");
            }
        });
    }
    Ok(Json(json!({
        "ok": true,
        "deleted_at": now.to_rfc3339(),
        "data_kept_until": keep_until.map(|t| t.to_rfc3339()),
        "paid_until": paid_end.map(|t| t.to_rfc3339()),
        "recovery_code": recovery,
        "recover_by_email": email.is_some() && something_kept,
    }))
    .into_response())
}

#[derive(Deserialize)]
struct CodeBody {
    recovery_code: String,
}

/// `POST /v1/me/deleted/find`: the deleted account a recovery code opens.
async fn find_by_code(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CodeBody>,
) -> Result<Response, Response> {
    signed_in(&state, &headers).await?;
    let hash = code_hash(&body.recovery_code).ok_or_else(no_such_deleted)?;
    let row = sqlx::query(&format!(
        "SELECT {KEPT_COLUMNS} FROM accounts WHERE recovery_code_sha256 = $1 AND {HAS_SOMETHING}"
    ))
    .bind(&hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| api::internal("find a deleted account", e))?
    .ok_or_else(no_such_deleted)?;
    let view = kept_view(&state.pool, &row, Utc::now())
        .await
        .map_err(|e| api::internal("read a deleted account", e))?;
    Ok(Json(view).into_response())
}

fn no_such_deleted() -> Response {
    api::refuse(
        StatusCode::NOT_FOUND,
        code::DELETED_ACCOUNT_NOT_FOUND,
        "nothing kept for this email or code",
    )
}

#[derive(Deserialize)]
struct KeptBody {
    deleted_account_id: String,
    #[serde(default)]
    recovery_code: Option<String>,
}

/// The deleted account named in `body`, when the caller may act on it: its
/// kept email is the caller's verified one, or the body carries its code.
async fn claimable(state: &AppState, claims: &FirebaseClaims, body: &KeptBody) -> Result<Uuid, Response> {
    let id = Uuid::parse_str(body.deleted_account_id.trim()).map_err(|_| no_such_deleted())?;
    let email = verified_email(claims);
    let hash = body.recovery_code.as_deref().and_then(code_hash);
    if email.is_none() && hash.is_none() {
        return Err(no_such_deleted());
    }
    let ok: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE account_id = $1 AND {HAS_SOMETHING} \
         AND ((recover_email IS NOT NULL AND recover_email = $2) \
              OR (recovery_code_sha256 IS NOT NULL AND recovery_code_sha256 = $3)))"
    ))
    .bind(id)
    .bind(&email)
    .bind(&hash)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| api::internal("check a deleted account", e))?;
    if ok {
        Ok(id)
    } else {
        Err(no_such_deleted())
    }
}

/// `POST /v1/me/deleted/restore`: the kept shops — their data, or only the
/// paid time left — move to the signed-in account. The deleted account is
/// then closed for good.
async fn restore(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<KeptBody>,
) -> Result<Response, Response> {
    let (claims, account) = signed_in(&state, &headers).await?;
    let old = claimable(&state, &claims, &body).await?;
    let now = Utc::now();
    let mut tx = state.pool.begin().await.map_err(|e| api::internal("restore", e))?;
    // Claimed in the same statement that checks: of two restores, one wins.
    let claimed = sqlx::query(
        "UPDATE accounts SET restored_to = $2, updated_at = $3 WHERE account_id = $1 AND restored_to IS NULL",
    )
    .bind(old)
    .bind(account.account_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| api::internal("restore", e))?;
    if claimed.rows_affected() != 1 {
        return Err(no_such_deleted());
    }
    let purged: bool = sqlx::query_scalar("SELECT data_purged_at IS NOT NULL FROM accounts WHERE account_id = $1")
        .bind(old)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| api::internal("restore", e))?;
    if purged {
        // Only a paid year comes back: a shop whose year has ended has
        // nothing left in it.
        sqlx::query(
            "DELETE FROM books b WHERE b.account_id = $1 AND NOT EXISTS \
             (SELECT 1 FROM shop_entitlements e WHERE e.books_id = b.books_id AND e.ends_at > $2)",
        )
        .bind(old)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| api::internal("restore", e))?;
    }
    for sql in [
        "UPDATE books SET account_id = $2, updated_at = now() WHERE account_id = $1",
        "UPDATE shop_entitlements SET account_id = $2 WHERE account_id = $1",
        "UPDATE devices SET account_id = $2 WHERE account_id = $1",
    ] {
        sqlx::query(sql)
            .bind(old)
            .bind(account.account_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| api::internal("move the shops", e))?;
    }
    let shops = shops_of_tx(&mut tx, account.account_id).await.map_err(|e| api::internal("restore", e))?;
    sqlx::query(
        "UPDATE accounts SET recover_email = NULL, recovery_code_sha256 = NULL, old_firebase_uid = NULL, \
         data_kept_until = NULL, data_purged_at = COALESCE(data_purged_at, $2), contact_scrubbed_at = $2 \
         WHERE account_id = $1",
    )
    .bind(old)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| api::internal("restore", e))?;
    tx.commit().await.map_err(|e| api::internal("restore", e))?;
    tracing::info!(from = %old, to = %account.account_id, "deleted account restored");
    Ok(Json(json!({ "ok": true, "data_restored": !purged, "books_ids": shops })).into_response())
}

async fn shops_of_tx(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, account_id: Uuid) -> Result<Vec<String>, sqlx::Error> {
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT books_id FROM books WHERE account_id = $1 ORDER BY created_at")
        .bind(account_id)
        .fetch_all(&mut **tx)
        .await?;
    Ok(ids.into_iter().map(|i| i.to_string()).collect())
}

/// `POST /v1/me/deleted/purge`: delete the kept data now instead of on its
/// day. A paid year left stays claimable, as with "delete everything now".
async fn purge_now(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<KeptBody>,
) -> Result<Response, Response> {
    let (claims, _) = signed_in(&state, &headers).await?;
    let old = claimable(&state, &claims, &body).await?;
    sqlx::query("UPDATE accounts SET data_kept_until = NULL WHERE account_id = $1 AND data_purged_at IS NULL")
        .bind(old)
        .execute(&state.pool)
        .await
        .map_err(|e| api::internal("delete the kept data", e))?;
    if let Err(e) = purge_account(&state, old).await {
        tracing::warn!(account = %old, error = %e, "purge left for the next run");
    }
    let _ = scrub_finished(&state.pool, Utc::now()).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Purge one deleted account's shops. Every step deletes what is still
/// there, so a run stopped halfway is finished by the next. The account is
/// marked purged only when every shop is done.
pub async fn purge_account(state: &AppState, account_id: Uuid) -> Result<(), String> {
    let books: Vec<Uuid> = sqlx::query_scalar("SELECT books_id FROM books WHERE account_id = $1")
        .bind(account_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    for books_id in books {
        purge_shop(state, books_id).await?;
    }
    sqlx::query(
        "UPDATE accounts SET data_purged_at = now(), data_kept_until = NULL \
         WHERE account_id = $1 AND deleted_at IS NOT NULL AND data_purged_at IS NULL",
    )
    .bind(account_id)
    .execute(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    tracing::info!(account = %account_id, "deleted account's shop data purged");
    Ok(())
}

async fn purge_shop(state: &AppState, books_id: Uuid) -> Result<(), String> {
    // WhatsApp first: once the rows are gone nothing would remind us of
    // the shop's link at Wadhu Connect.
    if let Some(connect) = state.connect.as_ref() {
        let r = connect.disconnect(books_id).await;
        // Connect answers 404 for a shop it never linked.
        if !r.ok() && r.status != 404 {
            return Err(format!("WhatsApp disconnect answered {}", r.status));
        }
    }
    crate::photos::purge_shop_photos(state, books_id).await?;
    let Some(mut tx) = db::begin_shop_diary(&state.pool, books_id, db::SHOP_DIARY_WAIT)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Err("shop busy".into());
    };
    for sql in [
        "DELETE FROM event_quarantine WHERE books_id = $1",
        "DELETE FROM book_events WHERE books_id = $1",
        "DELETE FROM writer_leases WHERE books_id = $1",
        "DELETE FROM devices WHERE books_id = $1",
        "DELETE FROM whatsapp_sends WHERE books_id = $1",
        "DELETE FROM whatsapp_bill_templates WHERE books_id = $1",
        "DELETE FROM renewal_reminders WHERE books_id = $1",
        "DELETE FROM shop_usage WHERE books_id = $1",
        "UPDATE books SET display_name = NULL, updated_at = now() WHERE books_id = $1",
        // A shop with no paid time left has nothing to give back.
        "DELETE FROM books b WHERE b.books_id = $1 AND NOT EXISTS \
         (SELECT 1 FROM shop_entitlements e WHERE e.books_id = b.books_id AND e.ends_at > now())",
    ] {
        sqlx::query(sql).bind(books_id).execute(&mut *tx).await.map_err(|e| e.to_string())?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// Deleted accounts whose data is purged and whose paid years have all
/// ended: the email, the recovery code and the old sign-in id go, and the
/// bare shop rows with them. Only the tombstone and its payment records
/// stay. Returns how many accounts were finished.
pub async fn scrub_finished(pool: &PgPool, now: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM accounts a WHERE a.deleted_at IS NOT NULL AND a.data_purged_at IS NOT NULL \
         AND a.contact_scrubbed_at IS NULL AND NOT EXISTS (SELECT 1 FROM books b JOIN shop_entitlements e \
         ON e.books_id = b.books_id WHERE b.account_id = a.account_id AND e.ends_at > $1) FOR UPDATE SKIP LOCKED",
    )
    .bind(now)
    .fetch_all(&mut *tx)
    .await?;
    for id in &ids {
        sqlx::query("DELETE FROM books WHERE account_id = $1").bind(id).execute(&mut *tx).await?;
        // Onsite jobs stay as payment records; whom to visit and where goes.
        sqlx::query(
            "UPDATE onsite_jobs SET contact_name = '', contact_phone = '', place = '', updated_at = now() \
             WHERE account_id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE accounts SET recover_email = NULL, recovery_code_sha256 = NULL, old_firebase_uid = NULL, \
             contact_scrubbed_at = $2 WHERE account_id = $1",
        )
        .bind(id)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(ids.len() as u64)
}

/// One pass: purge every account whose kept data reached its day, then
/// finish those with nothing left to give back.
pub async fn check_once(state: &AppState, now: DateTime<Utc>) -> Result<(u64, u64), String> {
    let due: Vec<Uuid> = sqlx::query_scalar(
        "SELECT account_id FROM accounts WHERE deleted_at IS NOT NULL AND data_purged_at IS NULL \
         AND restored_to IS NULL AND (data_kept_until IS NULL OR data_kept_until <= $1)",
    )
    .bind(now)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    let mut purged = 0;
    for id in due {
        match purge_account(state, id).await {
            Ok(()) => purged += 1,
            Err(e) => tracing::warn!(account = %id, error = %e, "purge failed; tried again next run"),
        }
    }
    let scrubbed = scrub_finished(&state.pool, now).await.map_err(|e| e.to_string())?;
    Ok((purged, scrubbed))
}

/// Every hour, for as long as the server runs.
pub async fn run(state: Arc<AppState>) {
    loop {
        match check_once(&state, Utc::now()).await {
            Ok((0, 0)) => {}
            Ok((purged, scrubbed)) => tracing::info!(purged, scrubbed, "deleted accounts processed"),
            Err(e) => tracing::warn!(error = %e, "deleted account check failed"),
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_codes_read_back_however_typed() {
        let code = new_recovery_code();
        assert_eq!(code.len(), 19, "{code}");
        assert!(!code.contains('0') && !code.contains('O') && !code.contains('1') && !code.contains('I'));
        let typed = code.to_lowercase().replace('-', " ");
        assert_eq!(code_hash(&typed), code_hash(&code));
        assert!(code_hash("short").is_none());
        assert_ne!(new_recovery_code(), new_recovery_code());
    }

    #[test]
    fn data_is_kept_until_the_paid_year_ends_or_thirty_days() {
        let now = Utc::now();
        assert_eq!(max_keep_days(now, None), 30);
        assert_eq!(max_keep_days(now, Some(now + Duration::days(10))), 30);
        assert_eq!(max_keep_days(now, Some(now + Duration::days(200) + Duration::hours(3))), 200);
    }
}
