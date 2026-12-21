//! View a shop on demand from another device (owner plan 2026-12-21,
//! step 10: "View on demand").
//!
//! Any signed-in device of the shop's owner can look at the shop without
//! pulling its whole copy: the cloud works out what one screen shows and
//! sends only that, a few KB.
//!
//! - `GET /v1/view/books/{id}/shop` — its name, currency and separators;
//! - `GET /v1/view/books/{id}/sales?from=&to=` — the period's totals, by
//!   payment method, the dishes that sold most, and its bills (newest first);
//! - `GET /v1/view/books/{id}/bills/{sale_id}` — one bill as it stands now,
//!   with its voids, refunds and changes;
//! - `GET /v1/view/books/{id}/items` — the menu and items, with stock on hand
//!   (the count the item's first upsert carried, moved by every stock row
//!   after it, those its sales carry included).
//!
//! Read only: nothing here writes, takes the writer lease or registers a
//! device. Not counted against the copy allowance (usage.rs): a screen is
//! KB. A period is a bill's own time (`book_events.business_at`), at most
//! [`MAX_DAYS`] long.

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::sync::Arc;
use uuid::Uuid;

use crate::api::{self, code, ApiPath, ApiQuery};
use crate::entitlement::SyncOp;
use crate::sync;
use crate::AppState;

/// The longest period one `sales` call reads.
pub const MAX_DAYS: i64 = 31;
/// Bills listed in one `sales` answer (newest first).
pub const MAX_BILLS: i64 = 200;
/// Dishes in the "sold most" list.
pub const TOP_ITEMS: i64 = 20;
/// Items in one `items` answer.
pub const MAX_ITEMS: i64 = 5_000;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/view/books/{books_id}/shop", get(view_shop))
        .route("/v1/view/books/{books_id}/sales", get(view_sales))
        .route("/v1/view/books/{books_id}/bills/{sale_id}", get(view_bill))
        .route("/v1/view/books/{books_id}/items", get(view_items))
}

/// The owner's shop, readable now (the pull gate: an ended year still reads).
async fn readable_shop(state: &AppState, headers: &HeaderMap, books_id_s: &str) -> Result<Uuid, Response> {
    let books_id = sync::owned_shop(state, headers, books_id_s).await?;
    sync::gate(&state.pool, books_id, SyncOp::Pull).await?;
    Ok(books_id)
}

fn internal(what: &'static str) -> impl FnOnce(sqlx::Error) -> Response {
    move |e| api::internal(what, e)
}

/// The shop's settings that a screen needs to show money and its name.
async fn view_shop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let books_id = readable_shop(&state, &headers, &books_id_s).await?;
    let name: Option<String> = sqlx::query_scalar("SELECT display_name FROM books WHERE books_id = $1")
        .bind(books_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal("read the shop"))?
        .flatten();
    let rows = sqlx::query(
        r#"
        SELECT DISTINCT ON (payload_json->'row'->>'key')
               payload_json->'row'->>'key' AS key, payload_json->'row'->>'value' AS value
        FROM book_events
        WHERE books_id = $1 AND event_type = 'row.put' AND payload_json->>'t' = 'meta'
          AND payload_json->'row'->>'key' IN ('currency', 'decimal_sep', 'thousands_sep', 'org_name', 'tax_label')
        ORDER BY payload_json->'row'->>'key', seq DESC
        "#,
    )
    .bind(books_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("read the shop's settings"))?;
    let mut settings = serde_json::Map::new();
    for r in rows {
        let key: Option<String> = r.get("key");
        let value: Option<String> = r.get("value");
        if let (Some(k), Some(v)) = (key, value) {
            settings.insert(k, Value::String(v));
        }
    }
    Ok(Json(json!({
        "books_id": books_id.to_string(),
        "name": name,
        "settings": settings,
    })))
}

#[derive(Deserialize)]
struct PeriodQuery {
    from: Option<String>,
    to: Option<String>,
}

fn period(q: &PeriodQuery) -> Result<(DateTime<Utc>, DateTime<Utc>), Response> {
    let read = |raw: &Option<String>| {
        raw.as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s.trim()).ok())
            .map(|t| t.with_timezone(&Utc))
    };
    let (Some(from), Some(to)) = (read(&q.from), read(&q.to)) else {
        return Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "from and to must be RFC 3339 times",
        ));
    };
    if to <= from || to - from > chrono::Duration::days(MAX_DAYS) {
        return Err(api::refuse(
            StatusCode::BAD_REQUEST,
            code::BAD_REQUEST,
            "the period must be after its start and at most 31 days",
        ));
    }
    Ok((from, to))
}

/// The period's bills as they stand now: the last amend of each, and the
/// status its last void, refund or undo gave it.
const PERIOD_BILLS: &str = r#"
    WITH found AS (
        SELECT DISTINCT ON (payload_json->>'id')
               payload_json->>'id' AS id, payload_json AS p, business_at AS at
        FROM book_events
        WHERE books_id = $1 AND event_type = 'sale.finalize'
          AND business_at >= $2 AND business_at < $3
        ORDER BY payload_json->>'id', seq
    ),
    amended AS (
        SELECT DISTINCT ON (payload_json->'sale'->>'id')
               payload_json->'sale'->>'id' AS id, payload_json->'sale' AS s
        FROM book_events
        WHERE books_id = $1 AND event_type = 'sale.amend'
          AND payload_json->'sale'->>'id' IN (SELECT id FROM found)
        ORDER BY payload_json->'sale'->>'id', seq DESC
    ),
    undone AS (
        SELECT DISTINCT ON (payload_json->>'sale_id')
               payload_json->>'sale_id' AS id, payload_json->>'status' AS status
        FROM book_events
        WHERE books_id = $1 AND event_type IN ('sale.void', 'sale.refund', 'sale.undo')
          AND payload_json->>'sale_id' IN (SELECT id FROM found)
        ORDER BY payload_json->>'sale_id', seq DESC
    ),
    bills AS (
        SELECT f.id, f.at, COALESCE(a.s, f.p) AS s,
               COALESCE(u.status, COALESCE(a.s, f.p)->>'status', '') AS status
        FROM found f
        LEFT JOIN amended a ON a.id = f.id
        LEFT JOIN undone u ON u.id = f.id
    )
"#;

/// A bill that still counts as takings (not voided, not refunded).
const COUNTS: &str = "status NOT IN ('voided', 'refunded')";

fn paise(field: &str) -> String {
    format!("COALESCE(NULLIF(s->>'{field}', '')::BIGINT, 0)")
}

async fn view_sales(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
    ApiQuery(q): ApiQuery<PeriodQuery>,
) -> Result<impl IntoResponse, Response> {
    let books_id = readable_shop(&state, &headers, &books_id_s).await?;
    let (from, to) = period(&q)?;

    let by_status = sqlx::query(&format!(
        "{PERIOD_BILLS} SELECT status, COUNT(*) AS n, SUM({total})::BIGINT AS total, SUM({tax})::BIGINT AS tax, SUM({net})::BIGINT AS net
         FROM bills GROUP BY status",
        total = paise("total_paise"),
        tax = paise("tax_paise"),
        net = paise("net_paise"),
    ))
    .bind(books_id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("total the period's bills"))?;
    let (mut bills, mut total, mut tax, mut net) = (0i64, 0i64, 0i64, 0i64);
    let (mut voided, mut voided_total, mut refunded, mut refunded_total) = (0i64, 0i64, 0i64, 0i64);
    for r in &by_status {
        let status: String = r.get("status");
        let n: i64 = r.get("n");
        let t: i64 = r.get::<Option<i64>, _>("total").unwrap_or(0);
        match status.as_str() {
            "voided" => {
                voided += n;
                voided_total += t;
            }
            "refunded" => {
                refunded += n;
                refunded_total += t;
            }
            _ => {
                bills += n;
                total += t;
                tax += r.get::<Option<i64>, _>("tax").unwrap_or(0);
                net += r.get::<Option<i64>, _>("net").unwrap_or(0);
            }
        }
    }

    let methods = sqlx::query(&format!(
        "{PERIOD_BILLS} SELECT COALESCE(s->>'pay_method', '') AS method, COUNT(*) AS n, SUM({total})::BIGINT AS total
         FROM bills WHERE {COUNTS} GROUP BY 1 ORDER BY 3 DESC",
        total = paise("total_paise"),
    ))
    .bind(books_id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("total the period by payment method"))?
    .into_iter()
    .map(|r| {
        json!({
            "method": r.get::<String, _>("method"),
            "bills": r.get::<i64, _>("n"),
            "total_paise": r.get::<Option<i64>, _>("total").unwrap_or(0),
        })
    })
    .collect::<Vec<_>>();

    let top = sqlx::query(&format!(
        "{PERIOD_BILLS} SELECT COALESCE(l->>'name', '') AS name, COALESCE(l->>'unit_label', '') AS unit,
                SUM(CASE WHEN COALESCE(NULLIF(l->>'qty_milli', '')::BIGINT, 0) > 0
                         THEN (l->>'qty_milli')::BIGINT
                         ELSE COALESCE(NULLIF(l->>'qty', '')::BIGINT, 0) * 1000 END)::BIGINT AS qty_milli,
                SUM(COALESCE(NULLIF(l->>'line_total_paise', '')::BIGINT, 0))::BIGINT AS total
         FROM bills, jsonb_array_elements(CASE WHEN jsonb_typeof(s->'lines') = 'array' THEN s->'lines' ELSE '[]'::jsonb END) AS l
         WHERE {COUNTS}
         GROUP BY 1, 2 ORDER BY 4 DESC, 1 LIMIT {TOP_ITEMS}"
    ))
    .bind(books_id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("find the period's best sellers"))?
    .into_iter()
    .map(|r| {
        json!({
            "name": r.get::<String, _>("name"),
            "unit": r.get::<String, _>("unit"),
            "qty_milli": r.get::<Option<i64>, _>("qty_milli").unwrap_or(0),
            "total_paise": r.get::<Option<i64>, _>("total").unwrap_or(0),
        })
    })
    .collect::<Vec<_>>();

    let list = sqlx::query(&format!(
        "{PERIOD_BILLS} SELECT id, at, COALESCE(s->>'invoice_no', '') AS no, {total} AS total,
                COALESCE(s->>'pay_method', '') AS method, status,
                COALESCE(s->>'created_by_name', '') AS by_name,
                COALESCE(s->>'user_at', s->>'created_at', '') AS local_at
         FROM bills ORDER BY at DESC, id LIMIT {limit}",
        total = paise("total_paise"),
        limit = MAX_BILLS + 1,
    ))
    .bind(books_id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("list the period's bills"))?;
    let more = list.len() as i64 > MAX_BILLS;
    let list = list
        .into_iter()
        .take(MAX_BILLS as usize)
        .map(|r| {
            json!({
                "id": r.get::<String, _>("id"),
                "at": r.get::<DateTime<Utc>, _>("at").to_rfc3339(),
                "local_at": r.get::<String, _>("local_at"),
                "invoice_no": r.get::<String, _>("no"),
                "total_paise": r.get::<i64, _>("total"),
                "pay_method": r.get::<String, _>("method"),
                "status": r.get::<String, _>("status"),
                "by": r.get::<String, _>("by_name"),
            })
        })
        .collect::<Vec<_>>();

    Ok(Json(json!({
        "from": from.to_rfc3339(),
        "to": to.to_rfc3339(),
        "bills": bills,
        "total_paise": total,
        "tax_paise": tax,
        "net_paise": net,
        "voided": { "bills": voided, "total_paise": voided_total },
        "refunded": { "bills": refunded, "total_paise": refunded_total },
        "by_method": methods,
        "top_items": top,
        "list": list,
        "more": more,
    })))
}

/// One bill as it stands now, and what happened to it after it was made.
async fn view_bill(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath((books_id_s, sale_id)): ApiPath<(String, String)>,
) -> Result<impl IntoResponse, Response> {
    let books_id = readable_shop(&state, &headers, &books_id_s).await?;
    let sale_id = sale_id.trim().to_string();
    let rows = sqlx::query(
        r#"
        SELECT event_type, payload_json
        FROM book_events
        WHERE books_id = $1 AND (
              (event_type = 'sale.finalize' AND payload_json->>'id' = $2)
           OR (event_type = 'sale.amend' AND payload_json->'sale'->>'id' = $2)
           OR (event_type IN ('sale.void', 'sale.refund', 'sale.undo') AND payload_json->>'sale_id' = $2))
        ORDER BY seq
        "#,
    )
    .bind(books_id)
    .bind(&sale_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("read the bill"))?;
    let mut sale: Option<Value> = None;
    let mut status: Option<String> = None;
    let mut changes = Vec::new();
    for r in rows {
        let event_type: String = r.get("event_type");
        let p: Value = r.get("payload_json");
        let text = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match event_type.as_str() {
            "sale.finalize" => {
                if sale.is_none() {
                    status = p.get("status").and_then(Value::as_str).map(str::to_string);
                    sale = Some(p);
                }
            }
            "sale.amend" => {
                changes.push(json!({
                    "kind": "amend", "reason": text("reason"), "by": text("actor_name"), "at": text("at"),
                }));
                if let Some(s) = p.get("sale").cloned() {
                    sale = Some(s);
                }
            }
            other => {
                let kind = other.trim_start_matches("sale.").to_string();
                changes.push(json!({
                    "kind": kind, "reason": text("reason"), "by": text("actor_name"), "at": text("at"),
                }));
                let st = text("status");
                if !st.is_empty() {
                    status = Some(st);
                }
            }
        }
    }
    let Some(sale) = sale else {
        return Err(api::refuse(StatusCode::NOT_FOUND, code::NOT_FOUND, "no such bill in the cloud copy"));
    };
    Ok(Json(json!({
        "sale": sale,
        "status": status.unwrap_or_default(),
        "changes": changes,
    })))
}

/// The items as the cloud copy has them, with stock on hand for the ones
/// that count stock.
async fn view_items(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiPath(books_id_s): ApiPath<String>,
) -> Result<impl IntoResponse, Response> {
    let books_id = readable_shop(&state, &headers, &books_id_s).await?;
    let rows = sqlx::query(&format!(
        r#"
        WITH items AS (
            SELECT DISTINCT ON (payload_json->>'id') payload_json AS p
            FROM book_events
            WHERE books_id = $1 AND event_type = 'product.upsert'
            ORDER BY payload_json->>'id', seq DESC
        ),
        cats AS (
            SELECT DISTINCT ON (COALESCE(payload_json->'row'->>'id', payload_json->'key'->>'id'))
                   COALESCE(payload_json->'row'->>'id', payload_json->'key'->>'id') AS id,
                   event_type, payload_json->'row'->>'name' AS name
            FROM book_events
            WHERE books_id = $1 AND event_type IN ('row.put', 'row.del') AND payload_json->>'t' = 'categories'
            ORDER BY COALESCE(payload_json->'row'->>'id', payload_json->'key'->>'id'), seq DESC
        ),
        -- An item's count starts at what its first upsert carried (as a
        -- device that pulls the copy does) and moves by every stock move
        -- after it.
        first_seen AS (
            SELECT DISTINCT ON (payload_json->>'id') payload_json->>'id' AS id, seq,
                   GREATEST(COALESCE(NULLIF(payload_json->>'stock_qty', '')::BIGINT, 0), 0) AS start_qty
            FROM book_events
            WHERE books_id = $1 AND event_type = 'product.upsert'
            ORDER BY payload_json->>'id', seq
        ),
        -- Every stock row: a stock.move of its own, or one a sale carries
        -- (`stock_moves`: its counted items and what its recipes used).
        stock_rows AS (
            SELECT seq, payload_json AS m
            FROM book_events
            WHERE books_id = $1 AND event_type = 'stock.move'
            UNION ALL
            SELECT e.seq, m
            FROM book_events e,
                 jsonb_array_elements(CASE WHEN jsonb_typeof(e.payload_json->'stock_moves') = 'array'
                                           THEN e.payload_json->'stock_moves' ELSE '[]'::jsonb END) AS m
            WHERE e.books_id = $1 AND e.event_type = 'sale.finalize'
        ),
        moves AS (
            SELECT f.id, f.start_qty + COALESCE(SUM(COALESCE(NULLIF(r.m->>'delta_qty', '')::BIGINT, 0)), 0)::BIGINT AS on_hand
            FROM first_seen f
            LEFT JOIN stock_rows r ON r.m->>'product_id' = f.id AND r.seq > f.seq
            GROUP BY f.id, f.start_qty
        )
        SELECT * FROM (
        SELECT p->>'id' AS id, COALESCE(p->>'name', '') AS name,
               COALESCE(NULLIF(p->>'price', '')::BIGINT, 0) AS price,
               COALESCE((p->>'available')::BOOLEAN, TRUE) AS available,
               COALESCE(NULLIF(p->>'stock_qty', '')::BIGINT, -1) >= 0 AS tracked,
               COALESCE(m.on_hand, 0)::BIGINT AS on_hand,
               COALESCE(p->>'unit_label', '') AS unit,
               COALESCE(p->>'kind', '') AS kind,
               CASE WHEN c.event_type = 'row.put' THEN COALESCE(c.name, '') ELSE '' END AS category
        FROM items
        LEFT JOIN cats c ON c.id = p->>'category_id'
        LEFT JOIN moves m ON m.id = p->>'id'
        WHERE NOT COALESCE((p->>'archived')::BOOLEAN, FALSE)
        ) listed
        -- Each category together, the items with none last.
        ORDER BY category = '', category, name
        LIMIT {MAX_ITEMS}
        "#
    ))
    .bind(books_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal("read the shop's items"))?;
    let items = rows
        .into_iter()
        .map(|r| {
            let tracked: bool = r.get("tracked");
            json!({
                "id": r.get::<Option<String>, _>("id").unwrap_or_default(),
                "name": r.get::<String, _>("name"),
                "price_paise": r.get::<i64, _>("price"),
                "available": r.get::<bool, _>("available"),
                "category": r.get::<String, _>("category"),
                "kind": r.get::<String, _>("kind"),
                "unit": r.get::<String, _>("unit"),
                "on_hand": if tracked { Some(r.get::<i64, _>("on_hand")) } else { None },
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({ "items": items })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(from: &str, to: &str) -> PeriodQuery {
        PeriodQuery { from: Some(from.into()), to: Some(to.into()) }
    }

    #[test]
    fn a_period_is_two_times_at_most_31_days_apart() {
        assert!(period(&q("2026-12-21T00:00:00+05:30", "2026-12-22T00:00:00+05:30")).is_ok());
        assert!(period(&q("2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z")).is_ok());
        assert!(period(&q("2026-12-01T00:00:00Z", "2027-01-02T00:00:00Z")).is_err());
        assert!(period(&q("2026-12-22T00:00:00Z", "2026-12-21T00:00:00Z")).is_err());
        assert!(period(&q("yesterday", "2026-12-21T00:00:00Z")).is_err());
        assert!(period(&PeriodQuery { from: None, to: None }).is_err());
    }

    #[test]
    fn a_bill_keeps_its_own_time_and_nothing_else_has_one() {
        let sale = json!({"id": "s1", "user_at": "2026-12-21T13:05:00+05:30", "created_at": "x"});
        let at = sync::business_at("sale.finalize", &sale).unwrap();
        assert_eq!(at.to_rfc3339(), "2026-12-21T07:35:00+00:00");
        let old = json!({"id": "s2", "user_at": "", "created_at": "2026-01-02T03:04:05Z"});
        assert!(sync::business_at("sale.finalize", &old).is_some());
        assert!(sync::business_at("sale.finalize", &json!({"user_at": "soon"})).is_none());
        assert!(sync::business_at("stock.move", &sale).is_none());
    }
}
