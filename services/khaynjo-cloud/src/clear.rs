//! Clear part of a shop's history from its cloud copy (owner plan
//! 2026-12-21, step 9: "Clear history for a period").
//!
//! The shop's Server decides what goes: it knows its books, the cloud does
//! not read a sale's date. It first pushes opening balances at the cut-off
//! (a `stock.move` per item, a credit and a payable row per party, so stock
//! and dues stay right), then names what to delete here, a part at a time:
//!
//! - `sale_ids`: their `sale.finalize`, and every `sale.void`, `sale.refund`,
//!   `sale.undo` and `sale.amend` of them;
//! - `move_ids`: `stock.move` events;
//! - `rows`: `row.put` / `row.del` events of a table, by the value of one
//!   column of the row (its key, or the parent it belongs to).
//!
//! In the shop's diary turn (as a push), so a pull never sees half of it.
//! What goes is taken off the shop's storage. Nothing else is touched: the
//! menu, photos, staff and settings stay.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::api::{self, code, ApiJson, ApiPath};
use crate::db;
use crate::entitlement::SyncOp;
use crate::sync;
use crate::usage;
use crate::AppState;

/// Ids named in one call, all lists together.
pub const MAX_CLEAR_IDS: usize = 5_000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/v1/sync/books/{books_id}/clear", post(clear_events))
}

#[derive(Deserialize)]
struct RowIds {
    /// The table, as the till names it in `row.put` (`"t"`).
    t: String,
    /// The column of the row the ids are of.
    key: String,
    ids: Vec<String>,
}

#[derive(Deserialize)]
struct ClearBody {
    device_id: String,
    #[serde(default)]
    sale_ids: Vec<String>,
    #[serde(default)]
    move_ids: Vec<String>,
    #[serde(default)]
    rows: Vec<RowIds>,
}

fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

async fn clear_events(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiJson(body): ApiJson<ClearBody>,
) -> Result<impl IntoResponse, Response> {
    let books_id = sync::owned_shop(&state, &headers, &books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Push).await?;
    let named = body.sale_ids.len() + body.move_ids.len() + body.rows.iter().map(|r| r.ids.len()).sum::<usize>();
    if named > MAX_CLEAR_IDS {
        return Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::BATCH_TOO_LARGE,
            "too many ids in one clear (5000 at most)",
        ));
    }
    if body.rows.iter().any(|r| !plain(&r.t) || !plain(&r.key)) {
        return Err(api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "a table or column name is not plain"));
    }
    sync::writer_device(&state.pool, books_id, &body.device_id).await?;

    let mut tx = db::begin_shop_diary(&state.pool, books_id, db::SHOP_DIARY_WAIT)
        .await
        .map_err(|e| api::internal("wait for the shop's diary", e))?
        .ok_or_else(sync::shop_busy)?;
    let mut deleted = 0i64;
    let mut freed = 0i64;
    let mut take = |(n, b): (i64, Option<i64>)| {
        deleted += n;
        freed += b.unwrap_or(0);
    };
    if !body.sale_ids.is_empty() || !body.move_ids.is_empty() {
        take(
            sqlx::query_as(
                r#"
                WITH gone AS (
                    DELETE FROM book_events
                    WHERE books_id = $1 AND (
                        (event_type = 'sale.finalize' AND payload_json->>'id' = ANY($2))
                        OR (event_type IN ('sale.void', 'sale.refund', 'sale.undo')
                            AND payload_json->>'sale_id' = ANY($2))
                        OR (event_type = 'sale.amend' AND payload_json->'sale'->>'id' = ANY($2))
                        OR (event_type = 'stock.move' AND payload_json->>'id' = ANY($3))
                    )
                    RETURNING payload_json
                )
                SELECT count(*), SUM(octet_length(payload_json::text) + $4)::BIGINT FROM gone
                "#,
            )
            .bind(books_id)
            .bind(&body.sale_ids)
            .bind(&body.move_ids)
            .bind(usage::EVENT_OVERHEAD_BYTES)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| api::internal("clear the shop's events", e))?,
        );
    }
    for r in &body.rows {
        if r.ids.is_empty() {
            continue;
        }
        take(
            sqlx::query_as(
                r#"
                WITH gone AS (
                    DELETE FROM book_events
                    WHERE books_id = $1 AND event_type IN ('row.put', 'row.del')
                      AND payload_json->>'t' = $2
                      AND payload_json->'row'->>$3 = ANY($4)
                    RETURNING payload_json
                )
                SELECT count(*), SUM(octet_length(payload_json::text) + $5)::BIGINT FROM gone
                "#,
            )
            .bind(books_id)
            .bind(&r.t)
            .bind(&r.key)
            .bind(&r.ids)
            .bind(usage::EVENT_OVERHEAD_BYTES)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| api::internal("clear the shop's rows", e))?,
        );
    }
    if freed > 0 {
        sqlx::query(
            "UPDATE shop_usage SET stored_bytes = GREATEST(stored_bytes - $2, 0), updated_at = now() WHERE books_id = $1",
        )
        .bind(books_id)
        .bind(freed)
        .execute(&mut *tx)
        .await
        .map_err(|e| api::internal("count the shop's storage", e))?;
    }
    tx.commit()
        .await
        .map_err(|e| api::internal("clear the shop's events", e))?;
    Ok(Json(serde_json::json!({ "ok": true, "deleted": deleted, "freed_bytes": freed })))
}
