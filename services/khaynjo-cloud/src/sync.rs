//! Khaynjo cloud sync hub — books identity, writer lease, bilateral event diary.
//!
//! Cloud stores events; it does not replace the till. Empty clients never wipe
//! cloud. Push is idempotent on `event_id`. Pull is cursor by `seq`.
//!
//! What a shop's entitlement gates: orientation (`fingerprint`), `pull`,
//! `push` and the writer `lease`. Registering — the shop itself, a device —
//! is open, because a shop must exist here before it can be bought for; so
//! are the list and a shop's status, which is how an unpaid shop learns that
//! it is unpaid.

use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{self, code, ApiJson, ApiPath, ApiQuery};
use crate::db;
use crate::entitlement::{self, SyncOp};
use crate::pin_seal;
use crate::usage;
use crate::AppState;

const LEASE_TTL_SECS: i64 = 90;
const MAX_PUSH_BATCH: usize = 200;
const MAX_PULL_BATCH: i64 = 200;
/// A shop's name is a label; a longer one is cut.
const MAX_SHOP_NAME_CHARS: usize = 120;

const MSG_INVALID_BOOKS_ID: &str = "books_id is not a shop id";
const MSG_INVALID_DEVICE_ID: &str = "device_id is not a device id";
const MSG_DEVICE_REVOKED: &str = "this device was revoked for this shop";
const MSG_DEVICE_NOT_REGISTERED: &str = "device is not registered for this shop";
const MSG_SHOP_BUSY: &str = "another change to this shop's cloud copy is being written: try again in a moment";

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/sync/books", get(list_books).post(ensure_book))
        .route("/v1/sync/books/{books_id}/fingerprint", get(fingerprint))
        .route("/v1/sync/books/{books_id}/devices", post(register_device))
        .route("/v1/sync/books/{books_id}/lease", post(acquire_lease))
        .route("/v1/sync/books/{books_id}/push", post(push_events))
        .route("/v1/sync/books/{books_id}/pull", get(pull_events))
        .route("/v1/sync/books/{books_id}/status", get(sync_status))
        // Intentional Backup policy 3 only — never from duress paths.
        .route("/v1/sync/books/{books_id}", delete(destroy_book))
}

pub(crate) async fn require_account(state: &AppState, headers: &HeaderMap) -> Result<db::Account, Response> {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .unwrap_or("")
        .trim();
    if token.is_empty() {
        return Err(api::unauthorized("no bearer token"));
    }
    let claims = state
        .verifier
        .verify(token)
        .await
        .map_err(api::unauthorized)?;
    let account = db::ensure_account(
        &state.pool,
        state.product_code,
        &format!(
            "https://securetoken.google.com/{}",
            state.firebase_project_id
        ),
        &claims,
    )
    .await
    .map_err(|e| api::internal("find or create the account", e))?;
    Ok(crate::house::on_sign_in(&state.house, &claims, account))
}

fn bad_request(message: &'static str) -> Response {
    api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, message)
}

pub(crate) fn parse_books_id(raw: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(raw).map_err(|_| bad_request(MSG_INVALID_BOOKS_ID))
}

fn parse_device_id(raw: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(raw.trim()).map_err(|_| bad_request(MSG_INVALID_DEVICE_ID))
}

/// Unknown, or another account's: the same answer, so a stranger cannot
/// tell which shop ids exist.
fn books_not_found() -> Response {
    api::refuse(
        StatusCode::NOT_FOUND,
        code::BOOKS_NOT_FOUND,
        "no such shop on this account",
    )
}

async fn assert_book_owner(
    pool: &sqlx::PgPool,
    account_id: Uuid,
    books_id: Uuid,
) -> Result<(), Response> {
    let owned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM books WHERE books_id = $1 AND account_id = $2)",
    )
    .bind(books_id)
    .bind(account_id)
    .fetch_one(pool)
    .await
    .map_err(|e| api::internal("check the shop's owner", e))?;
    if !owned {
        return Err(books_not_found());
    }
    Ok(())
}

/// Orientation, push, pull, and writer lease require this shop's entitlement.
///
/// Paid live cloud (the configured floor and above) and the one-month grace
/// allow all of them. The following month is retrieve-only: fingerprint and
/// pull stay open, push and lease return 402. Support-only is 403. Missing
/// or closed is 402. The answer carries the denial's own code and sentence
/// (`entitlement::Denial`).
/// `ensure` stays open so a shop can be registered before it is paid for —
/// checkout refuses a books_id that has no books row.
async fn assert_sync_entitlement(
    pool: &sqlx::PgPool,
    books_id: Uuid,
    op: SyncOp,
) -> Result<(), Response> {
    let gate = db::sync_decision(pool, books_id, op)
        .await
        .map_err(|e| api::internal("read the shop's entitlement", e))?;
    match gate {
        entitlement::SyncGate::Allow => Ok(()),
        entitlement::SyncGate::Deny(denial) => {
            let status =
                StatusCode::from_u16(denial.http_status).unwrap_or(StatusCode::PAYMENT_REQUIRED);
            Err(api::refuse(status, denial.code, denial.message))
        }
    }
}

/// A shop's entitlement as its owner reads it.
#[derive(Serialize)]
struct EntitlementOut {
    plan_id: String,
    includes_live_cloud: bool,
    includes_support: bool,
    /// `live`, `grace`, `retrieve_only` or `ended` — `entitlement::term_state`.
    state: &'static str,
    /// `null`: an open-ended term.
    ends_at: Option<String>,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
}

/// The `entitlement` object and `messaging_allowed` for a shop's row — or
/// for a shop without one — at `now`. Both are worked out by the rules in
/// `entitlement.rs` that the gate itself uses; there is no date rule here.
fn entitlement_view(
    now: DateTime<Utc>,
    row: Option<&db::ShopEntitlementRow>,
) -> (Option<EntitlementOut>, bool) {
    let snap = row.map(db::ShopEntitlementRow::snap);
    let messaging_allowed = entitlement::messaging_allowed(now, snap.as_ref());
    let out = row.zip(snap.as_ref()).map(|(row, snap)| EntitlementOut {
        plan_id: row.plan_id.clone(),
        includes_live_cloud: row.includes_live_cloud,
        includes_support: row.support_included,
        state: entitlement::term_state(now, snap).as_str(),
        ends_at: row.ends_at.map(|t| t.to_rfc3339()),
        quota_gb: row.quota_gb,
        speed_mbps: row.speed_mbps,
    });
    (out, messaging_allowed)
}

#[derive(Serialize)]
struct BookRowOut {
    books_id: String,
    display_name: Option<String>,
    event_count: i64,
    head_seq: i64,
    /// `null`: nothing was bought for this shop.
    entitlement: Option<EntitlementOut>,
    messaging_allowed: bool,
}

async fn list_books(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books = db::books_overview(&state.pool, account.account_id, None)
        .await
        .map_err(|e| api::internal("list the account's shops", e))?;

    let now = Utc::now();
    let out: Vec<BookRowOut> = books
        .into_iter()
        .map(|b| {
            let (entitlement, messaging_allowed) = entitlement_view(now, b.entitlement.as_ref());
            BookRowOut {
                books_id: b.books_id.to_string(),
                display_name: b.display_name,
                event_count: b.event_count,
                head_seq: b.head_seq,
                entitlement,
                messaging_allowed,
            }
        })
        .collect();
    Ok(Json(serde_json::json!({ "books": out })))
}

#[derive(Deserialize)]
struct EnsureBookBody {
    books_id: Option<String>,
    display_name: Option<String>,
}

/// The shop's name as it is kept: trimmed, at most 120 characters. `None`
/// when nothing is left — an empty name never replaces a stored one.
fn clean_shop_name(raw: Option<&str>) -> Option<String> {
    let name = raw?.trim();
    if name.is_empty() {
        return None;
    }
    let cut: String = name.chars().take(MAX_SHOP_NAME_CHARS).collect();
    Some(cut.trim_end().to_string())
}

/// Register this shop's lineage, and keep its name: a `display_name` that is
/// given, not empty and not the stored one is stored. Not entitlement-gated:
/// the book must exist before checkout can attach a paid row, and local/LAN
/// never waits on cloud.
async fn ensure_book(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<EnsureBookBody>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = match body.books_id.as_deref() {
        Some(s) if !s.trim().is_empty() => parse_books_id(s.trim())?,
        _ => Uuid::new_v4(),
    };
    let name = clean_shop_name(body.display_name.as_deref());

    let ensured = db::ensure_book(&state.pool, account.account_id, books_id, name.as_deref())
        .await
        .map_err(|e| api::internal("register the shop", e))?;
    let (status, created) = match ensured {
        db::BookEnsured::Created => {
            // First link of this shop: its owner gets the pay link by mail
            // (the Play build only names the website).
            tokio::spawn(crate::renewal::shop_linked(
                state.mail.clone(),
                account.email.clone(),
                books_id,
                name.clone(),
            ));
            (StatusCode::CREATED, true)
        }
        db::BookEnsured::Existing => (StatusCode::OK, false),
        // Another account already owns this lineage: no silent steal.
        db::BookEnsured::OtherAccount => {
            return Err(api::refuse(
                StatusCode::CONFLICT,
                code::BOOKS_OTHER_ACCOUNT,
                "this shop is registered to another account",
            ))
        }
    };
    Ok((
        status,
        Json(serde_json::json!({ "books_id": books_id.to_string(), "created": created })),
    ))
}

#[derive(Serialize)]
struct FingerprintOut {
    books_id: String,
    event_count: i64,
    head_seq: i64,
    head_event_id: Option<String>,
    has_data: bool,
}

async fn fingerprint(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    // Orientation is gated like pull: a retrieve-only shop may still find
    // out what the cloud holds (and fetch it); an unpaid one is told so.
    assert_sync_entitlement(&state.pool, books_id, SyncOp::Pull).await?;

    let row = sqlx::query(
        r#"
        SELECT
          COALESCE((SELECT COUNT(*) FROM book_events WHERE books_id = $1), 0) AS event_count,
          COALESCE((SELECT MAX(seq) FROM book_events WHERE books_id = $1), 0) AS head_seq,
          (SELECT event_id::text FROM book_events WHERE books_id = $1 ORDER BY seq DESC LIMIT 1) AS head_event_id
        "#,
    )
    .bind(books_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| api::internal("read the shop's fingerprint", e))?;

    let event_count: i64 = row.get("event_count");
    Ok(Json(FingerprintOut {
        books_id: books_id.to_string(),
        event_count,
        head_seq: row.get("head_seq"),
        head_event_id: row.get("head_event_id"),
        has_data: event_count > 0,
    }))
}

#[derive(Deserialize)]
struct RegisterDeviceBody {
    device_id: String,
    label: Option<String>,
}

async fn register_device(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiJson(body): ApiJson<RegisterDeviceBody>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    let device_id = parse_device_id(&body.device_id)?;

    let registered = db::register_device(
        &state.pool,
        account.account_id,
        books_id,
        device_id,
        body.label.as_deref(),
    )
    .await
    .map_err(|e| api::internal("register the device", e))?;
    if registered == db::DeviceRegistration::Revoked {
        return Err(api::refuse(StatusCode::FORBIDDEN, code::DEVICE_REVOKED, MSG_DEVICE_REVOKED));
    }

    Ok(Json(serde_json::json!({
        "device_id": device_id.to_string(),
        "books_id": books_id.to_string(),
        "ok": true
    })))
}

#[derive(Deserialize)]
struct LeaseBody {
    device_id: String,
    /// When true, take the lease even if another device holds it (warn client-side first).
    steal: Option<bool>,
}

#[derive(Serialize)]
struct LeaseOut {
    ok: bool,
    holder_device_id: String,
    expires_at: String,
    stolen: bool,
}

async fn acquire_lease(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiJson(body): ApiJson<LeaseBody>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    assert_sync_entitlement(&state.pool, books_id, SyncOp::Lease).await?;
    let device_id = parse_device_id(&body.device_id)?;

    let take = db::take_lease(
        &state.pool,
        books_id,
        device_id,
        body.steal.unwrap_or(false),
        LEASE_TTL_SECS,
    )
    .await
    .map_err(|e| api::internal("take the writer lease", e))?;
    match take {
        db::LeaseTake::Held { expires_at, stolen } => Ok(Json(LeaseOut {
            ok: true,
            holder_device_id: device_id.to_string(),
            expires_at: expires_at.to_rfc3339(),
            stolen,
        })),
        db::LeaseTake::HeldByOther { holder, expires_at } => Ok(Json(LeaseOut {
            ok: false,
            holder_device_id: holder.to_string(),
            expires_at: expires_at.to_rfc3339(),
            stolen: false,
        })),
        db::LeaseTake::DeviceNotRegistered => Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::DEVICE_NOT_REGISTERED,
            MSG_DEVICE_NOT_REGISTERED,
        )),
        db::LeaseTake::DeviceRevoked => Err(api::refuse(StatusCode::FORBIDDEN, code::DEVICE_REVOKED, MSG_DEVICE_REVOKED)),
    }
}

#[derive(Deserialize)]
struct PushBody {
    device_id: String,
    events: Vec<PushEvent>,
}

#[derive(Deserialize, Serialize)]
struct PushEvent {
    event_id: String,
    branch_id: Option<String>,
    event_type: String,
    schema_ver: Option<i32>,
    hlc: Option<String>,
    payload: Value,
}

#[derive(Serialize)]
struct PushResult {
    accepted: usize,
    duplicates: usize,
    quarantined: usize,
    /// The event ids this push quarantined, as the till sent them. A till
    /// sets those changes aside and marks the rest of its batch sent: with
    /// counts alone it could not tell which change was held, kept the whole
    /// batch, and pushed it again every round — nothing newer was backed up.
    /// (A till from before this field ignores it.)
    quarantined_ids: Vec<String>,
    head_seq: i64,
}

async fn push_events(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiJson(body): ApiJson<PushBody>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    assert_sync_entitlement(&state.pool, books_id, SyncOp::Push).await?;
    let device_id = parse_device_id(&body.device_id)?;

    if body.events.len() > MAX_PUSH_BATCH {
        return Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::BATCH_TOO_LARGE,
            "too many events in one push (200 at most)",
        ));
    }

    // Safety: refuse push from empty-feeling clients that somehow send wipe markers.
    // (Client orientation handles empty DB; this is belt-and-braces.)

    // A push to be refused is refused at once, not after waiting for the
    // shop's turn.
    let mut conn = state
        .pool
        .acquire()
        .await
        .map_err(|e| api::internal("look the device up", e))?;
    refuse_push(&mut conn, books_id, device_id).await?;
    drop(conn);

    // One push of a shop at a time: one transaction, holding the shop's diary
    // lock until it commits (`db::begin_shop_diary`), so a pull never moves
    // its cursor past an event still being written. Each event used to be an
    // insert of its own — two pushes for one shop at once could commit seq 101
    // before seq 100, and a device that pulled in between never got 100. A
    // push waiting for its turn holds no connection, and waits 5 s at most:
    // then it is told the shop is busy, and tries again later.
    let mut tx = db::begin_shop_diary(&state.pool, books_id, db::SHOP_DIARY_WAIT)
        .await
        .map_err(|e| api::internal("wait for the shop's diary", e))?
        .ok_or_else(shop_busy)?;
    // The same refusals in the push's turn: they see what the push before
    // this one left.
    refuse_push(&mut tx, books_id, device_id).await?;

    let mut result = PushResult {
        accepted: 0,
        duplicates: 0,
        quarantined: 0,
        quarantined_ids: Vec::new(),
        head_seq: 0,
    };
    let mut stored_bytes = 0i64;
    for ev in &body.events {
        match store_event(&mut tx, books_id, device_id, ev)
            .await
            .map_err(|e| api::internal("store the pushed events", e))?
        {
            Stored::Accepted(bytes) => {
                result.accepted += 1;
                stored_bytes += bytes;
            }
            Stored::Duplicate => result.duplicates += 1,
            Stored::Quarantined => {
                result.quarantined += 1;
                result.quarantined_ids.push(ev.event_id.clone());
            }
        }
    }

    // Metering: what this shop stores now. Over its quota is never refused
    // (the business never stops); it alerts, after the answer.
    usage::add_stored(&mut tx, books_id, stored_bytes)
        .await
        .map_err(|e| api::internal("count the shop's storage", e))?;

    // Extend the lease on a successful drain — or take it, as `POST …/lease`
    // would without steal: a device that took or stole it while this push
    // ran keeps it. Then touch the device.
    let renewed = db::renew_lease_after_push(&mut *tx, books_id, device_id, LEASE_TTL_SECS)
        .await
        .map_err(|e| api::internal("renew the writer lease", e))?;
    if renewed.is_none() {
        tracing::info!(%books_id, %device_id, "push: another device holds the writer lease now; not renewed");
    }
    sqlx::query("UPDATE devices SET last_seen_at = now() WHERE books_id = $1 AND device_id = $2")
        .bind(books_id)
        .bind(device_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| api::internal("touch the device", e))?;
    result.head_seq = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM book_events WHERE books_id = $1")
        .bind(books_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| api::internal("read the shop's head", e))?;
    tx.commit()
        .await
        .map_err(|e| api::internal("store the pushed events", e))?;
    if stored_bytes > 0 {
        tokio::spawn(usage::check_alerts(state.pool.clone(), state.mail.clone(), books_id));
    }

    Ok(Json(result))
}

/// The refusals of a push that do not depend on its events. The device must
/// be registered for this shop — as for the lease — and not revoked. (A
/// push from a device the shop never saw used to be stored, and its lease
/// renewal then failed on the (shop, device) key.) And no other device may
/// hold a lease that counts: the check is soft — a till whose lease ran out
/// or is missing may still drain unsent work — and a revoked device's lease
/// does not count either. Asked before a push waits for its shop's turn,
/// and again in its turn.
async fn refuse_push(
    conn: &mut sqlx::PgConnection,
    books_id: Uuid,
    device_id: Uuid,
) -> Result<(), Response> {
    match db::device_standing(&mut *conn, books_id, device_id)
        .await
        .map_err(|e| api::internal("look the device up", e))?
    {
        db::DeviceStanding::NotRegistered => {
            return Err(api::refuse(
                StatusCode::BAD_REQUEST,
                code::DEVICE_NOT_REGISTERED,
                MSG_DEVICE_NOT_REGISTERED,
            ))
        }
        db::DeviceStanding::Revoked => {
            return Err(api::refuse(StatusCode::FORBIDDEN, code::DEVICE_REVOKED, MSG_DEVICE_REVOKED))
        }
        db::DeviceStanding::Active => {}
    }
    if db::lease_held_by_other(&mut *conn, books_id, device_id)
        .await
        .map_err(|e| api::internal("read the writer lease", e))?
    {
        // (Who holds it is what `POST …/lease` answers.)
        return Err(api::refuse(
            StatusCode::CONFLICT,
            code::LEASE_HELD,
            "another device holds this shop's writer lease",
        ));
    }
    Ok(())
}

/// The signed-in owner's shop, from its id in the path: other routes of a
/// shop's cloud copy (`photos`) start here.
pub(crate) async fn owned_shop(state: &AppState, headers: &HeaderMap, books_id_s: &str) -> Result<Uuid, Response> {
    let account = require_account(state, headers).await?;
    let books_id = parse_books_id(books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    Ok(books_id)
}

/// The diary's entitlement gate, for other routes of a shop's cloud copy.
pub(crate) async fn gate(pool: &sqlx::PgPool, books_id: Uuid, op: SyncOp) -> Result<(), Response> {
    assert_sync_entitlement(pool, books_id, op).await
}

/// The device writing to a shop's cloud copy outside a push (a photo): it
/// must be registered, not revoked, and not shut out by another device's
/// lease, as for a push.
pub(crate) async fn writer_device(pool: &sqlx::PgPool, books_id: Uuid, raw: &str) -> Result<Uuid, Response> {
    let device_id = parse_device_id(raw)?;
    let mut conn = pool
        .acquire()
        .await
        .map_err(|e| api::internal("look the device up", e))?;
    refuse_push(&mut conn, books_id, device_id).await?;
    Ok(device_id)
}

/// Another writer of the shop's diary — a push, or a destroy — held it for
/// all of `db::SHOP_DIARY_WAIT`. Nothing was changed; try again in a moment.
pub(crate) fn shop_busy() -> Response {
    let mut answer = api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::SHOP_BUSY, MSG_SHOP_BUSY);
    answer
        .headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from_static("2"));
    answer
}

/// What became of one pushed event.
enum Stored {
    /// Stored now; the bytes it counts against the shop's quota.
    Accepted(i64),
    /// This shop's diary holds the event id already, with the same payload.
    Duplicate,
    Quarantined,
}

/// Store one pushed event in the push's transaction. A new event id is
/// inserted; one this shop's diary holds already is not written again (ON
/// CONFLICT DO NOTHING) — a duplicate when its payload is the same,
/// quarantined when it is not. The insert runs in a savepoint: an event the
/// database will not take is quarantined, and the rest of the batch is
/// stored all the same. `Err`: the transaction itself failed.
async fn store_event(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    books_id: Uuid,
    device_id: Uuid,
    ev: &PushEvent,
) -> Result<Stored, sqlx::Error> {
    // A staff row's PIN hash is kept sealed, never as it came (`pin_seal`).
    let sealed = pin_seal::seal(books_id, &ev.event_type, &ev.payload);
    let Ok(event_id) = Uuid::parse_str(ev.event_id.trim()) else {
        let raw = serde_json::to_value(ev).unwrap_or(Value::Null);
        let raw = match raw {
            Value::Object(mut m) => {
                m.insert("payload".into(), sealed.clone());
                Value::Object(m)
            }
            other => other,
        };
        quarantine(tx, books_id, None, "invalid_event_id", &raw).await?;
        return Ok(Stored::Quarantined);
    };
    let schema_ver = ev.schema_ver.unwrap_or(1);
    if schema_ver != 1 {
        // Unknown future schema: quarantine, do not advance blindly.
        quarantine(tx, books_id, Some(event_id), "unknown_schema_ver", &sealed).await?;
        return Ok(Stored::Quarantined);
    }
    if ev.event_type.trim().is_empty() {
        quarantine(tx, books_id, Some(event_id), "empty_event_type", &sealed).await?;
        return Ok(Stored::Quarantined);
    }

    // An event id is unique within its shop's diary only: another shop may
    // hold the same one (a copied books file keeps its outbox ids).
    let mut savepoint = sqlx::Acquire::begin(&mut *tx).await?;
    let inserted: Result<Option<i64>, sqlx::Error> = sqlx::query_scalar(
        r#"
        INSERT INTO book_events (
            event_id, books_id, device_id, branch_id, event_type,
            schema_ver, hlc, payload_json, business_at
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        ON CONFLICT (books_id, event_id) DO NOTHING
        RETURNING octet_length(payload_json::text)::BIGINT
        "#,
    )
    .bind(event_id)
    .bind(books_id)
    .bind(device_id)
    .bind(ev.branch_id.as_deref().unwrap_or(""))
    .bind(ev.event_type.trim())
    .bind(schema_ver)
    .bind(ev.hlc.as_deref().unwrap_or(""))
    .bind(&sealed)
    .bind(business_at(ev.event_type.trim(), &ev.payload))
    .fetch_optional(&mut *savepoint)
    .await;
    match inserted {
        Ok(Some(payload_bytes)) => {
            savepoint.commit().await?;
            // The newest change of a person holds the only PIN hash kept.
            if let Some(staff_id) = pin_seal::staff_id_of(&ev.event_type, &ev.payload) {
                pin_seal::forget_older(tx, books_id, &staff_id, event_id).await?;
            }
            return Ok(Stored::Accepted(payload_bytes + usage::EVENT_OVERHEAD_BYTES));
        }
        Ok(None) => savepoint.commit().await?,
        Err(e) => {
            savepoint.rollback().await?;
            tracing::warn!(error = %e, %books_id, %event_id, "push insert failed");
            quarantine(tx, books_id, Some(event_id), "insert_failed", &sealed).await?;
            return Ok(Stored::Quarantined);
        }
    }

    // Seen before in this shop's diary. Idempotent: the same payload again
    // is a duplicate (safe). Payload mismatch → quarantine a copy for ops,
    // keep the first write.
    match db::event_payload(&mut **tx, books_id, event_id).await? {
        Some(first)
            if pin_seal::without_pin(&ev.event_type, &first) == pin_seal::without_pin(&ev.event_type, &ev.payload) =>
        {
            Ok(Stored::Duplicate)
        }
        _ => {
            quarantine(tx, books_id, Some(event_id), "payload_mismatch", &sealed).await?;
            Ok(Stored::Quarantined)
        }
    }
}

/// A bill's own time (its `user_at`, else `created_at`), kept beside the
/// event so another device can read a day's sales (`view.rs`). Only for
/// `sale.finalize`; a time that does not read is none.
pub(crate) fn business_at(event_type: &str, payload: &Value) -> Option<chrono::DateTime<Utc>> {
    if event_type != "sale.finalize" {
        return None;
    }
    let text = |k: &str| payload.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let raw = text("user_at").or_else(|| text("created_at"))?;
    chrono::DateTime::parse_from_rfc3339(raw).ok().map(|t| t.with_timezone(&Utc))
}

/// Keep a copy of a pushed event the diary did not take, for a person to
/// look at — in a savepoint of its own: a copy the database will not take
/// either (a payload jsonb refuses) is logged, and the push goes on.
async fn quarantine(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    books_id: Uuid,
    event_id: Option<Uuid>,
    reason: &str,
    payload: &Value,
) -> Result<(), sqlx::Error> {
    let mut savepoint = sqlx::Acquire::begin(&mut *tx).await?;
    let kept = sqlx::query(
        r#"
        INSERT INTO event_quarantine (id, books_id, event_id, reason, payload_json)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(books_id)
    .bind(event_id)
    .bind(reason)
    .bind(payload)
    .execute(&mut *savepoint)
    .await;
    match kept {
        Ok(_) => savepoint.commit().await,
        Err(e) => {
            tracing::warn!(error = %e, %books_id, ?event_id, reason, "push: not even a quarantine copy could be kept");
            savepoint.rollback().await
        }
    }
}

#[derive(Deserialize)]
struct PullQuery {
    after_seq: Option<i64>,
    limit: Option<i64>,
}

#[derive(Serialize)]
struct PullEventOut {
    seq: i64,
    event_id: String,
    device_id: String,
    branch_id: String,
    event_type: String,
    schema_ver: i32,
    hlc: String,
    payload: Value,
    received_at: String,
}

async fn pull_events(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiQuery(q): ApiQuery<PullQuery>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;
    assert_sync_entitlement(&state.pool, books_id, SyncOp::Pull).await?;

    let after = q.after_seq.unwrap_or(0).max(0);
    let limit = q.limit.unwrap_or(100).clamp(1, MAX_PULL_BATCH);

    let rows = sqlx::query(
        r#"
        SELECT seq, event_id, device_id, branch_id, event_type, schema_ver, hlc,
               payload_json, received_at,
               octet_length(payload_json::text)::BIGINT AS payload_bytes,
               received_at < now() - make_interval(days => $4) AS is_copy
        FROM book_events
        WHERE books_id = $1 AND seq > $2
        ORDER BY seq ASC
        LIMIT $3
        "#,
    )
    .bind(books_id)
    .bind(after)
    .bind(limit)
    .bind(usage::FRESH_DAYS as i32)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| api::internal("read the shop's events", e))?;

    // Metering: changes from the last 30 days are normal sync; older history
    // sent again is a copy, with a yearly allowance.
    let (mut new_bytes, mut copy_bytes) = (0i64, 0i64);
    for r in &rows {
        let bytes = r.get::<i64, _>("payload_bytes") + usage::EVENT_OVERHEAD_BYTES;
        if r.get::<bool, _>("is_copy") {
            copy_bytes += bytes;
        } else {
            new_bytes += bytes;
        }
    }
    let events: Vec<PullEventOut> = rows
        .into_iter()
        .map(|r| PullEventOut {
            seq: r.get("seq"),
            event_id: r.get::<Uuid, _>("event_id").to_string(),
            device_id: r.get::<Uuid, _>("device_id").to_string(),
            branch_id: r.get("branch_id"),
            event_type: r.get("event_type"),
            schema_ver: r.get("schema_ver"),
            hlc: r.get("hlc"),
            payload: {
                let event_type: String = r.get("event_type");
                let mut payload: Value = r.get("payload_json");
                pin_seal::open(books_id, &event_type, &mut payload);
                payload
            },
            received_at: r
                .get::<chrono::DateTime<Utc>, _>("received_at")
                .to_rfc3339(),
        })
        .collect();

    let head_seq: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM book_events WHERE books_id = $1")
            .bind(books_id)
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);

    if new_bytes + copy_bytes > 0 {
        let term = db::shop_entitlement_for(&state.pool, books_id)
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
        let quota_gb = term.as_ref().and_then(|t| t.quota_gb);
        if copy_bytes > 0 {
            tokio::spawn(usage::check_alerts(state.pool.clone(), state.mail.clone(), books_id));
        }
        // Past the year's copy allowance, copies go slower: never refused.
        let wait = usage::slow_delay(copy_bytes, copy_after, usage::copy_allowance_bytes(quota_gb));
        if !wait.is_zero() {
            tracing::info!(%books_id, ?wait, copy_bytes, "pull: copy allowance used; slowed");
            tokio::time::sleep(wait).await;
        }
    }

    Ok(Json(serde_json::json!({
        "books_id": books_id.to_string(),
        "after_seq": after,
        "events": events,
        "head_seq": head_seq,
        "has_more": !events.is_empty() && events.last().map(|e| e.seq).unwrap_or(0) < head_seq,
    })))
}

/// Destroy this shop's cloud diary (events, quarantine, leases, devices). The
/// shop stays registered to its account and keeps its entitlement.
/// Account must own the books. Used only after typed confirm on device.
async fn destroy_book(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    assert_book_owner(&state.pool, account.account_id, books_id).await?;

    let destroyed = db::destroy_book_copy(&state.pool, books_id)
        .await
        .map_err(|e| api::internal("destroy the shop's cloud copy", e))?;
    if !destroyed {
        return Err(shop_busy());
    }
    // Its photos go with it: a copy brought back later must not show old ones.
    let photos = crate::photos::delete_all(&state, books_id)
        .await
        .map_err(|e| api::internal("delete the shop's photos", e))?;

    Ok(Json(serde_json::json!({
        "ok": true,
        "books_id": books_id.to_string(),
        "destroyed": true,
        "photos_deleted": photos,
    })))
}

/// A shop's state for its owner: the diary, the lease, and the shop's
/// entitlement. Open whatever the entitlement — this is where an unpaid or
/// lapsed shop reads that it is one.
async fn sync_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let account = require_account(&state, &headers).await?;
    let books_id = parse_books_id(&books_id_s)?;
    // The same query as the list, narrowed to this shop: only its owner
    // gets a row.
    let book = db::books_overview(&state.pool, account.account_id, Some(books_id))
        .await
        .map_err(|e| api::internal("read the shop's status", e))?
        .pop()
        .ok_or_else(books_not_found)?;
    let (entitlement, messaging_allowed) = entitlement_view(Utc::now(), book.entitlement.as_ref());

    let quarantine_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM event_quarantine WHERE books_id = $1")
            .bind(books_id)
            .fetch_one(&state.pool)
            .await
            .unwrap_or(0);
    let usage = usage::read(
        &state.pool,
        books_id,
        book.entitlement.as_ref().and_then(|e| e.quota_gb),
    )
    .await
    .map_err(|e| api::internal("read the shop's usage", e))?;
    let lease = sqlx::query("SELECT device_id, expires_at FROM writer_leases WHERE books_id = $1")
        .bind(books_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();

    Ok(Json(serde_json::json!({
        "books_id": books_id.to_string(),
        "display_name": book.display_name,
        "event_count": book.event_count,
        "head_seq": book.head_seq,
        "has_data": book.event_count > 0,
        "quarantine_count": quarantine_count,
        "entitlement": entitlement,
        "messaging_allowed": messaging_allowed,
        "usage": usage,
        "lease": lease.map(|r| serde_json::json!({
            "device_id": r.get::<Uuid, _>("device_id").to_string(),
            "expires_at": r.get::<chrono::DateTime<Utc>, _>("expires_at").to_rfc3339(),
        })),
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn row(plan: &str, live: bool, ends_at: Option<DateTime<Utc>>) -> db::ShopEntitlementRow {
        db::ShopEntitlementRow {
            books_id: Uuid::from_u128(1),
            account_id: Uuid::from_u128(2),
            plan_id: plan.to_string(),
            status: "active".to_string(),
            started_at: Utc::now() - Duration::days(400),
            ends_at,
            quota_gb: live.then_some(25),
            speed_mbps: live.then_some(4.5),
            support_included: true,
            includes_live_cloud: live,
        }
    }

    /// The object a client reads: its seven fields, `null` for an open end,
    /// and no object at all for a shop nothing was bought for.
    #[test]
    fn the_entitlement_a_client_reads() {
        let now = Utc::now();
        let (none, messaging) = entitlement_view(now, None);
        assert!(none.is_none());
        assert!(!messaging);
        assert_eq!(serde_json::to_value(&none).unwrap(), Value::Null);

        let ends = now + Duration::days(30);
        let (live, messaging) = entitlement_view(now, Some(&row("live_cloud", true, Some(ends))));
        assert!(messaging);
        assert_eq!(
            serde_json::to_value(&live).unwrap(),
            serde_json::json!({
                "plan_id": "live_cloud",
                "includes_live_cloud": true,
                "includes_support": true,
                "state": "live",
                "ends_at": ends.to_rfc3339(),
                "quota_gb": 25,
                "speed_mbps": 4.5,
            })
        );

        // Custom: open-ended. The key is there, and null.
        let (custom, messaging) = entitlement_view(now, Some(&row("custom", true, None)));
        let custom = serde_json::to_value(&custom).unwrap();
        assert!(messaging);
        assert_eq!(custom["state"], "live");
        assert!(custom.as_object().unwrap().contains_key("ends_at"));
        assert_eq!(custom["ends_at"], Value::Null);

        // Retrieve-only: still read, named, and no messaging.
        let lapsed = row("live_cloud", true, Some(now - Duration::days(45)));
        let (out, messaging) = entitlement_view(now, Some(&lapsed));
        assert_eq!(out.unwrap().state, "retrieve_only");
        assert!(!messaging);

        // Support only: a term, no live cloud, no messaging.
        let (support, messaging) = entitlement_view(now, Some(&row("support_only", false, Some(ends))));
        let support = serde_json::to_value(&support).unwrap();
        assert!(!messaging);
        assert_eq!(support["includes_live_cloud"], false);
        assert_eq!(support["state"], "live");
        assert_eq!((&support["quota_gb"], &support["speed_mbps"]), (&Value::Null, &Value::Null));

        // A row that is not active reads as ended, whatever its dates.
        let mut closed = row("live_cloud", true, Some(ends));
        closed.status = "cancelled".into();
        let (out, messaging) = entitlement_view(now, Some(&closed));
        assert_eq!(out.unwrap().state, "ended");
        assert!(!messaging);
    }

    #[test]
    fn a_shop_name_is_trimmed_and_cut_and_never_empty() {
        assert_eq!(clean_shop_name(None), None);
        assert_eq!(clean_shop_name(Some("")), None);
        assert_eq!(clean_shop_name(Some(" \t\n ")), None);
        assert_eq!(clean_shop_name(Some("  Tea Stall ")).as_deref(), Some("Tea Stall"));
        // 120 characters, counted as characters.
        assert_eq!(clean_shop_name(Some(&"x".repeat(121))).unwrap(), "x".repeat(120));
        let gujarati = clean_shop_name(Some(&"ચ".repeat(200))).unwrap();
        assert_eq!(gujarati.chars().count(), 120);
        // A cut that lands after a space leaves no space at the end.
        let cut = clean_shop_name(Some(&format!("{} tail", "y".repeat(119)))).unwrap();
        assert_eq!(cut, "y".repeat(119));
    }
}
