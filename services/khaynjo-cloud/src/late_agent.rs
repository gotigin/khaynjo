//! A sales agent id forgotten at checkout (owner, 2026-12-29).
//!
//! The sales agent's share (10% unless agreed otherwise) is earned by a
//! shop's first cloud year. When the customer paid that year without
//! entering the agent's id, they may add it themselves on the account page
//! within `SALES_AGENT_LATE_DAYS` (30) days of paying; after that only
//! Gotigin adds it (`POST /v1/ops/commissions/late`), once the owner agrees.
//! The share is worked out as if the id had been entered at checkout: the
//! year's price at the agent's rate (their own terms, else the default).
//! Only once per shop, never for a house (free) year, never for a refunded
//! one. Onsite agent jobs have no such window: they are asked for any time.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::api::{self, code, ApiJson};
use crate::db;
use crate::AppState;

/// Days after paying a shop's first cloud year in which its owner may add
/// the sales agent themselves (`SALES_AGENT_LATE_DAYS`, 0 to 365; 0 = only
/// Gotigin adds one). Read once.
pub fn late_days() -> i64 {
    static DAYS: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *DAYS.get_or_init(|| parse_late_days(std::env::var("SALES_AGENT_LATE_DAYS").ok().as_deref()))
}

pub fn parse_late_days(raw: Option<&str>) -> i64 {
    const DEFAULT: i64 = 30;
    match raw.map(str::trim).filter(|v| !v.is_empty()) {
        None => DEFAULT,
        Some(v) => match v.parse::<i64>() {
            Ok(n) if (0..=365).contains(&n) => n,
            _ => {
                tracing::error!(value = %v, "SALES_AGENT_LATE_DAYS not understood (0 to 365); 30 is used");
                DEFAULT
            }
        },
    }
}

/// Where a shop stands for adding its sales agent afterwards.
#[derive(Debug, Clone, PartialEq)]
pub enum LateState {
    /// The shop's year already has its sales agent.
    Recorded { agent_id: String, display_name: String },
    /// The owner may add one until then.
    CanAdd { checkout_id: Uuid, until: DateTime<Utc> },
    /// Too late for the owner: Gotigin can add one.
    AskGotigin { checkout_id: Uuid },
    /// Nothing to add: no paid first year in force (never bought, a free
    /// house year, refunded, or bought again after a refund).
    NotOpen,
}

impl LateState {
    fn checkout_id(&self) -> Option<Uuid> {
        match self {
            Self::CanAdd { checkout_id, .. } | Self::AskGotigin { checkout_id } => Some(*checkout_id),
            _ => None,
        }
    }
}

pub async fn state_for(pool: &PgPool, books_id: Uuid, now: DateTime<Utc>) -> Result<LateState, sqlx::Error> {
    // Only a year in force: none bought, removed after a refund or ended = nothing.
    let in_force = match db::shop_entitlement_for(pool, books_id).await? {
        Some(ent) => {
            ent.includes_live_cloud
                && ent.status == "active"
                && crate::entitlement::coverage(now, ent.ends_at).is_covered()
        }
        None => false,
    };
    if !in_force {
        return Ok(LateState::NotOpen);
    }
    // A share of this shop that stands (not cancelled).
    if let Some(r) = sqlx::query(
        r#"
        SELECT p.agent_id, p.display_name
        FROM agent_commission_entries e JOIN internal_people p USING (person_id)
        WHERE e.books_id = $1 AND e.status <> 'void'
        ORDER BY e.created_at LIMIT 1
        "#,
    )
    .bind(books_id)
    .fetch_optional(pool)
    .await?
    {
        return Ok(LateState::Recorded {
            agent_id: r.try_get::<Option<String>, _>("agent_id").ok().flatten().unwrap_or_default(),
            display_name: r.get("display_name"),
        });
    }
    // A cancelled share: that year was refunded, it earns nothing.
    let refunded: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM agent_commission_entries WHERE books_id = $1 AND status = 'void')",
    )
    .bind(books_id)
    .fetch_one(pool)
    .await?;
    if refunded {
        return Ok(LateState::NotOpen);
    }
    // The shop's live years, oldest first. The first one paid is the one an
    // agent's share is for; a house year first means no share at all.
    let rows = sqlx::query(
        r#"
        SELECT checkout_id, provider, completed_at
        FROM billing_checkouts
        WHERE books_id = $1 AND plan_id = 'live_cloud' AND status = 'completed'
        ORDER BY completed_at NULLS LAST, created_at
        "#,
    )
    .bind(books_id)
    .fetch_all(pool)
    .await?;
    let Some(first) = rows.first() else {
        return Ok(LateState::NotOpen);
    };
    let provider: String = first.get("provider");
    if provider == "house" {
        return Ok(LateState::NotOpen);
    }
    let checkout_id: Uuid = first.get("checkout_id");
    let paid_at: Option<DateTime<Utc>> = first.get("completed_at");
    let until = paid_at.unwrap_or(now) + Duration::days(late_days());
    if now < until {
        Ok(LateState::CanAdd { checkout_id, until })
    } else {
        Ok(LateState::AskGotigin { checkout_id })
    }
}

#[derive(Debug)]
pub enum AddError {
    NotOpen,
    AlreadyRecorded { agent_id: String },
    TooLate,
    AgentNotFound,
    NotASalesAgent,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for AddError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// Who adds the agent: the owner (only within the window) or Gotigin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddedBy {
    Customer,
    Gotigin,
}

impl AddedBy {
    fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Gotigin => "gotigin",
        }
    }
}

/// Write the share for the shop's first paid year, as if the agent had been
/// entered at checkout. Gives back the new share.
pub async fn add(
    pool: &PgPool,
    books_id: Uuid,
    agent_id: &str,
    by: AddedBy,
    note: &str,
) -> Result<db::CommissionOwedRow, AddError> {
    let state = state_for(pool, books_id, Utc::now()).await?;
    let checkout_id = match (&state, by) {
        (LateState::Recorded { agent_id, .. }, _) => {
            return Err(AddError::AlreadyRecorded { agent_id: agent_id.clone() })
        }
        (LateState::NotOpen, _) => return Err(AddError::NotOpen),
        (LateState::AskGotigin { .. }, AddedBy::Customer) => return Err(AddError::TooLate),
        _ => state.checkout_id().ok_or(AddError::NotOpen)?,
    };
    let agent = db::active_agent_by_public_id(pool, agent_id).await?.ok_or(AddError::AgentNotFound)?;
    let agent_type = crate::agents::AgentType::parse(&agent.agent_type).ok_or(AddError::AgentNotFound)?;
    if !crate::agents::role_allowed(agent_type, false, crate::agents::PurchaseRole::Sales) {
        return Err(AddError::NotASalesAgent);
    }
    let rate = db::agent_sales_rate_bps(pool, agent.person_id)
        .await?
        .unwrap_or_else(crate::agents::default_sales_rate_bps);
    let checkout = db::checkout_by_id(pool, checkout_id).await?.ok_or(AddError::NotOpen)?;
    let selling = checkout.price_inr_paise.unwrap_or(0);
    let owed = selling.saturating_mul(i64::from(rate)) / 10_000;
    // One share per payment (the ledger's unique checkout id): two adds at
    // once leave one.
    let entry_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        INSERT INTO agent_commission_entries (
            entry_id, person_id, checkout_id, books_id, purchase_role, rate_bps,
            selling_price_paise, owed_paise, status,
            added_late_at, added_late_by, added_late_note
        ) VALUES ($1, $2, $3, $4, 'sales', $5, $6, $7, 'pending', now(), $8, NULLIF($9, ''))
        ON CONFLICT (checkout_id) DO NOTHING
        RETURNING entry_id
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(agent.person_id)
    .bind(checkout_id)
    .bind(books_id)
    .bind(rate)
    .bind(selling)
    .bind(owed)
    .bind(by.as_str())
    .bind(note)
    .fetch_optional(pool)
    .await?;
    let Some(entry_id) = entry_id else {
        return match state_for(pool, books_id, Utc::now()).await? {
            LateState::Recorded { agent_id, .. } => Err(AddError::AlreadyRecorded { agent_id }),
            _ => Err(AddError::NotOpen),
        };
    };
    tracing::info!(%books_id, %checkout_id, agent_id = %agent.agent_id, owed_paise = owed, by = by.as_str(), "a sales agent was added to a shop's paid year afterwards");
    let rows = db::list_commission_owed(pool, db::CommissionFilter::Unpaid, 500).await?;
    rows.into_iter()
        .find(|r| r.entry_id == entry_id)
        .ok_or(AddError::Db(sqlx::Error::RowNotFound))
}

fn add_err(e: AddError) -> Response {
    match e {
        AddError::NotOpen => api::refuse(
            StatusCode::CONFLICT,
            code::SALES_AGENT_NOT_OPEN,
            "this shop has no paid first cloud year in force that a sales agent could be added to",
        ),
        AddError::AlreadyRecorded { agent_id } => api::refuse(
            StatusCode::CONFLICT,
            code::SALES_AGENT_RECORDED,
            &format!("this shop's year already has its sales agent ({agent_id})"),
        ),
        AddError::TooLate => api::refuse(
            StatusCode::CONFLICT,
            code::SALES_AGENT_TOO_LATE,
            &format!(
                "a sales agent can be added here within {} days of paying; after that, write to support@gotigin.com with the shop id and the agent id",
                late_days()
            ),
        ),
        AddError::AgentNotFound => {
            api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id")
        }
        AddError::NotASalesAgent => api::refuse(
            StatusCode::BAD_REQUEST,
            code::AGENT_ROLE_NOT_ALLOWED,
            "this agent does not sell cloud years (only onsite help)",
        ),
        AddError::Db(e) => api::internal("add sales agent", e),
    }
}

fn state_json(books_id: Uuid, state: &LateState) -> serde_json::Value {
    match state {
        LateState::Recorded { agent_id, display_name } => serde_json::json!({
            "books_id": books_id, "state": "recorded", "agent_id": agent_id, "display_name": display_name,
        }),
        LateState::CanAdd { until, .. } => serde_json::json!({
            "books_id": books_id, "state": "can_add", "until": until.to_rfc3339(),
        }),
        LateState::AskGotigin { .. } => serde_json::json!({ "books_id": books_id, "state": "ask_support" }),
        LateState::NotOpen => serde_json::json!({ "books_id": books_id, "state": "none" }),
    }
}

/// `GET /v1/sales-agent` — for each shop of the signed-in account: whether
/// its sales agent is recorded, can still be added here, or needs support.
pub async fn list_states(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let account = match crate::routes::authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let ids: Vec<Uuid> = match sqlx::query_scalar("SELECT books_id FROM books WHERE account_id = $1 ORDER BY created_at")
        .bind(account.account_id)
        .fetch_all(&state.pool)
        .await
    {
        Ok(ids) => ids,
        Err(e) => return api::internal("sales agent states", e),
    };
    let now = Utc::now();
    let mut shops = Vec::with_capacity(ids.len());
    for id in ids {
        match state_for(&state.pool, id, now).await {
            Ok(s) => shops.push(state_json(id, &s)),
            Err(e) => return api::internal("sales agent state", e),
        }
    }
    Json(serde_json::json!({ "ok": true, "late_days": late_days(), "shops": shops })).into_response()
}

#[derive(Deserialize)]
pub struct AddBody {
    books_id: String,
    agent_id: String,
    #[serde(default)]
    note: String,
}

fn parse_books_id(raw: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| api::refuse(StatusCode::BAD_REQUEST, code::INVALID_BOOKS_ID, "books_id is not a shop id"))
}

/// `POST /v1/sales-agent` — the owner adds the sales agent they forgot at
/// checkout, within the window.
pub async fn add_by_owner(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<AddBody>,
) -> Response {
    let account = match crate::routes::authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(resp) => return resp,
    };
    let books_id = match parse_books_id(&body.books_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match db::book_owned_by(&state.pool, account.account_id, books_id).await {
        Ok(true) => {}
        Ok(false) => {
            return api::refuse(StatusCode::NOT_FOUND, code::BOOKS_NOT_FOUND, "no shop with that id on this account")
        }
        Err(e) => return api::internal("add sales agent", e),
    }
    match add(&state.pool, books_id, &body.agent_id, AddedBy::Customer, "").await {
        Ok(row) => Json(serde_json::json!({
            "ok": true,
            "shop": state_json(books_id, &LateState::Recorded {
                agent_id: row.agent_id.clone(),
                display_name: display_name_of(&state.pool, row.person_id).await,
            }),
        }))
        .into_response(),
        Err(e) => add_err(e),
    }
}

async fn display_name_of(pool: &PgPool, person_id: Uuid) -> String {
    sqlx::query_scalar("SELECT display_name FROM internal_people WHERE person_id = $1")
        .bind(person_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// `POST /v1/ops/commissions/late` — Gotigin adds a shop's sales agent
/// after the owner's window, once the owner of Gotigin agreed.
pub async fn add_by_ops(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<AddBody>,
) -> Response {
    if let Err(resp) = crate::routes::require_ops(&state, &headers) {
        return resp;
    }
    let books_id = match parse_books_id(&body.books_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    if body.note.chars().count() > 1000 {
        return api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, "note is at most 1000 characters");
    }
    match add(&state.pool, books_id, &body.agent_id, AddedBy::Gotigin, body.note.trim()).await {
        Ok(row) => Json(serde_json::json!({ "ok": true, "entry": crate::routes::commission_json(&row) })).into_response(),
        Err(e) => add_err(e),
    }
}

#[derive(Deserialize)]
pub struct OpsStateQuery {
    books_id: String,
}

/// `GET /v1/ops/commissions/late?books_id=` — where one shop stands.
pub async fn state_by_ops(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<OpsStateQuery>,
) -> Response {
    if let Err(resp) = crate::routes::require_ops(&state, &headers) {
        return resp;
    }
    let books_id = match parse_books_id(&q.books_id) {
        Ok(id) => id,
        Err(r) => return r,
    };
    match state_for(&state.pool, books_id, Utc::now()).await {
        Ok(s) => Json(serde_json::json!({ "ok": true, "shop": state_json(books_id, &s) })).into_response(),
        Err(e) => api::internal("sales agent state", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_late_days_setting() {
        assert_eq!(parse_late_days(None), 30);
        assert_eq!(parse_late_days(Some(" 45 ")), 45);
        assert_eq!(parse_late_days(Some("0")), 0);
        assert_eq!(parse_late_days(Some("400")), 30);
        assert_eq!(parse_late_days(Some("x")), 30);
    }
}
