use chrono::{DateTime, Utc};
use sqlx::postgres::{PgPoolOptions, PgRow};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::FirebaseClaims;

pub async fn connect_and_migrate(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;
    let migrator = migrator();
    migrator.run(&pool).await?;
    let known = migrator.iter().map(|m| m.version).max().unwrap_or(0);
    let newer: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE version > $1")
        .bind(known)
        .fetch_one(&pool)
        .await?;
    if newer > 0 {
        tracing::warn!(
            newer,
            known,
            "database has changes from a newer cloud version; running as the older version (a rollback)"
        );
    }
    Ok(pool)
}

/// The cloud's migrations. A database that already holds migrations this
/// build does not know (a newer version ran, then the service went back to
/// this one) is accepted: every migration only adds tables and columns, so an
/// older version runs on the newer schema. Without this, going back to the
/// previous task definition needed rows set aside by hand first
/// (docs/LIVE_STATE.md, "Going back").
pub fn migrator() -> sqlx::migrate::Migrator {
    let mut migrator = sqlx::migrate!("./migrations");
    migrator.set_ignore_missing(true);
    migrator
}

#[derive(Debug, Clone)]
pub struct Account {
    pub account_id: Uuid,
    pub username: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub display_name: Option<String>,
    pub email_verified_hint: bool,
    /// A house account (`crate::house`): set by the sign-in check, never
    /// read from the database.
    pub house: bool,
}

#[derive(Debug, Clone)]
pub struct PlanRow {
    pub plan_id: String,
    pub sort_order: i32,
    pub title: String,
    pub quota_gb: Option<i32>,
    pub bandwidth_band: String,
    pub price_inr_paise: Option<i64>,
    pub includes_live_cloud: bool,
    pub paddle_price_id: Option<String>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct CheckoutRow {
    pub checkout_id: Uuid,
    pub account_id: Uuid,
    pub plan_id: String,
    pub provider: String,
    pub status: String,
    pub external_id: Option<String>,
    pub quota_gb: Option<i32>,
    pub speed_mbps: Option<f64>,
    pub price_inr_paise: Option<i64>,
    pub support_credit_paise: i64,
    /// Shop this live_cloud checkout attaches to (optional for support_only).
    pub books_id: Option<Uuid>,
    pub agent_person_id: Option<Uuid>,
    pub purchase_role: Option<String>,
    pub commission_rate_bps: Option<i32>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ShopEntitlementRow {
    pub books_id: Uuid,
    pub account_id: Uuid,
    pub plan_id: String,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub quota_gb: Option<i32>,
    pub speed_mbps: Option<f64>,
    pub support_included: bool,
    pub includes_live_cloud: bool,
}

impl ShopEntitlementRow {
    /// What the entitlement rules look at.
    pub fn snap(&self) -> crate::entitlement::EntitlementSnap {
        crate::entitlement::EntitlementSnap {
            includes_live_cloud: self.includes_live_cloud,
            status: self.status.clone(),
            ends_at: self.ends_at,
        }
    }
}

/// A shop as its owner reads it: how much its cloud diary holds, and its
/// entitlement row if it has one.
#[derive(Debug, Clone)]
pub struct BookOverview {
    pub books_id: Uuid,
    pub display_name: Option<String>,
    pub event_count: i64,
    pub head_seq: i64,
    pub entitlement: Option<ShopEntitlementRow>,
}

/// Why a shop's entitlement was not written.
#[derive(Debug)]
pub enum ShopWriteError {
    /// The shop, or the row it already has, belongs to another account.
    OtherAccount,
    /// The cloud has never seen this shop (no `books` row).
    NotRegistered,
    /// The write would have reached another shop's row.
    SiblingOverwrite,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for ShopWriteError {
    fn from(value: sqlx::Error) -> Self {
        Self::Db(value)
    }
}

#[derive(Debug, Clone)]
pub struct SubscriptionRow {
    pub plan_id: String,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub title: String,
    pub quota_gb: Option<i32>,
    pub bandwidth_band: String,
    pub price_inr_paise: Option<i64>,
    pub includes_live_cloud: bool,
    pub speed_mbps: Option<f64>,
    pub support_included: bool,
    pub configured_price_inr_paise: Option<i64>,
}

/// What a checkout row carries, as tests write one directly
/// (`insert_checkout`).
#[cfg(test)]
#[derive(Debug, Clone)]
pub struct CheckoutConfig {
    pub quota_gb: Option<i32>,
    pub speed_mbps: Option<f64>,
    pub price_inr_paise: i64,
    pub support_credit_paise: i64,
}

pub async fn ensure_account(
    pool: &PgPool,
    product_code: &str,
    auth_issuer: &str,
    claims: &FirebaseClaims,
) -> Result<Account, sqlx::Error> {
    if let Some(existing) = find_by_firebase_uid(pool, &claims.uid).await? {
        return Ok(Account {
            email_verified_hint: claims.email_verified,
            ..existing
        });
    }

    let account_id = Uuid::new_v4();
    // Two first requests of a new sign-in may race here (the website reads
    // the account and its shops side by side). Both pick the same free
    // username, so the loser hits either the unique firebase_uid or the
    // unique username. Either way it takes the row the winner made; only a
    // username taken by someone else makes it pick again.
    let mut attempt = 0;
    let (mut tx, username) = loop {
        attempt += 1;
        let username = unique_username(pool, claims).await?;
        let mut tx = pool.begin().await?;
        let inserted = sqlx::query(
            r#"
            INSERT INTO accounts (
                account_id, firebase_uid, username, email, phone, display_name,
                product_code, auth_issuer
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT DO NOTHING
            "#,
        )
        .bind(account_id)
        .bind(&claims.uid)
        .bind(&username)
        .bind(&claims.email)
        .bind(&claims.phone)
        .bind(&claims.name)
        .bind(product_code)
        .bind(auth_issuer)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 1 {
            break (tx, username);
        }
        tx.rollback().await?;
        if let Some(existing) = find_by_firebase_uid(pool, &claims.uid).await? {
            return Ok(Account {
                email_verified_hint: claims.email_verified,
                ..existing
            });
        }
        if attempt >= 5 {
            return Err(sqlx::Error::RowNotFound);
        }
    };

    sqlx::query(
        r#"
        INSERT INTO subscriptions (account_id, plan_id, status)
        VALUES ($1, 'free', 'active')
        "#,
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Account {
        account_id,
        username,
        email: claims.email.clone(),
        phone: claims.phone.clone(),
        display_name: claims.name.clone(),
        email_verified_hint: claims.email_verified,
        house: false,
    })
}

async fn find_by_firebase_uid(
    pool: &PgPool,
    firebase_uid: &str,
) -> Result<Option<Account>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT account_id, username, email, phone, display_name
        FROM accounts WHERE firebase_uid = $1
        "#,
    )
    .bind(firebase_uid)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(map_account_row))
}

pub async fn account_by_id(
    pool: &PgPool,
    account_id: Uuid,
) -> Result<Option<Account>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT account_id, username, email, phone, display_name
        FROM accounts WHERE account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(map_account_row))
}

fn map_account_row(r: PgRow) -> Account {
    Account {
        account_id: r.get("account_id"),
        username: r.get("username"),
        email: r.get("email"),
        phone: r.get("phone"),
        display_name: r.get("display_name"),
        email_verified_hint: false,
        house: false,
    }
}

async fn unique_username(pool: &PgPool, claims: &FirebaseClaims) -> Result<String, sqlx::Error> {
    let base = username_base(claims);
    for n in 0..50 {
        let candidate = if n == 0 {
            base.clone()
        } else {
            format!("{base}{n}")
        };
        let taken: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM accounts WHERE username = $1)")
                .bind(&candidate)
                .fetch_one(pool)
                .await?;
        if !taken {
            return Ok(candidate);
        }
    }
    Ok(format!("user_{}", &Uuid::new_v4().to_string()[..8]))
}

fn username_base(claims: &FirebaseClaims) -> String {
    let raw = claims
        .email
        .as_deref()
        .and_then(|e| e.split('@').next())
        .or(claims.phone.as_deref())
        .or(claims.name.as_deref())
        .unwrap_or("user");
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() {
        "user".into()
    } else {
        s.chars().take(32).collect()
    }
}

fn plan_from_row(r: &PgRow) -> PlanRow {
    PlanRow {
        plan_id: r.get("plan_id"),
        sort_order: r.get("sort_order"),
        title: r.get("title"),
        quota_gb: r.get("quota_gb"),
        bandwidth_band: r.get("bandwidth_band"),
        price_inr_paise: r.get("price_inr_paise"),
        includes_live_cloud: r.get("includes_live_cloud"),
        paddle_price_id: r.try_get("paddle_price_id").ok().flatten(),
    }
}

pub async fn list_plans(pool: &PgPool) -> Result<Vec<PlanRow>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT plan_id, sort_order, title, quota_gb, bandwidth_band,
               price_inr_paise, includes_live_cloud,
               paddle_price_id
        FROM plans WHERE active = TRUE
        ORDER BY sort_order
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.iter().map(plan_from_row).collect())
}

pub async fn plan_by_id(pool: &PgPool, plan_id: &str) -> Result<Option<PlanRow>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT plan_id, sort_order, title, quota_gb, bandwidth_band,
               price_inr_paise, includes_live_cloud,
               paddle_price_id
        FROM plans WHERE plan_id = $1 AND active = TRUE
        "#,
    )
    .bind(plan_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(plan_from_row))
}

/// A checkout row written directly (tests; the service goes through
/// `reserve_checkout`).
#[cfg(test)]
pub async fn insert_checkout(
    pool: &PgPool,
    checkout_id: Uuid,
    account_id: Uuid,
    plan_id: &str,
    provider: &str,
    external_id: &str,
    checkout_url: &str,
    cfg: &CheckoutConfig,
    books_id: Option<Uuid>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO billing_checkouts (
            checkout_id, account_id, plan_id, provider, status, external_id, checkout_url,
            quota_gb, speed_mbps, price_inr_paise, support_credit_paise, books_id
        ) VALUES ($1, $2, $3, $4, 'pending', $5, $6, $7, $8, $9, $10, $11)
        "#,
    )
    .bind(checkout_id)
    .bind(account_id)
    .bind(plan_id)
    .bind(provider)
    .bind(external_id)
    .bind(checkout_url)
    .bind(cfg.quota_gb)
    .bind(cfg.speed_mbps)
    .bind(cfg.price_inr_paise)
    .bind(cfg.support_credit_paise)
    .bind(books_id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Lock the account's template row for the rest of the transaction. Taken
/// first by both things that decide about an account's money — reserving a
/// checkout and activating a payment — so they are decided one after the
/// other, and both lock in one order: the account, then a checkout, then a
/// shop.
pub async fn lock_account_template(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT 1 FROM subscriptions WHERE account_id = $1 FOR UPDATE")
        .bind(account_id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Write the pending checkout row before the gateway is asked, and settle
/// what it carries. `list_paise` is the offer's price before any credit.
/// Returns the price to charge and the support credit granted (paise).
///
/// A live-cloud checkout may take the unused part of a support-only year off
/// its price (`billing::support_credit`). That is decided here, from rows
/// read with the account's template row locked: a payment being activated
/// for the account has then either committed or not begun.
///
/// A credit is promised to one pending checkout of its source at a time
/// (within a day): the shop's own support year, or the account's. A second
/// checkout that would take the same credit — another shop's, from the
/// account's year — pays the full price; a shop's own year is never taken
/// by another shop's checkout. Asking again for the same shop and offer is a
/// retry: the older attempt is closed and the new one takes its place.
pub async fn reserve_checkout(
    pool: &PgPool,
    checkout_id: Uuid,
    account_id: Uuid,
    plan_id: &str,
    provider: &str,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    list_paise: i64,
    books_id: Option<Uuid>,
) -> Result<(i64, i64), sqlx::Error> {
    let mut tx = pool.begin().await?;
    lock_account_template(&mut tx, account_id).await?;
    sqlx::query(
        r#"
        UPDATE billing_checkouts SET status = 'expired'
        WHERE account_id = $1 AND status = 'pending' AND plan_id = $2
          AND books_id IS NOT DISTINCT FROM $3
        "#,
    )
    .bind(account_id)
    .bind(plan_id)
    .bind(books_id)
    .execute(&mut *tx)
    .await?;
    let credit = if plan_id == crate::pricing::OFFER_LIVE_CLOUD {
        let this_shop = match books_id {
            Some(bid) => shop_entitlement_for(&mut *tx, bid).await?,
            None => None,
        };
        let template = subscription_for(&mut *tx, account_id).await?;
        let shop_rows = active_shop_books(&mut *tx, account_id).await?.len();
        crate::billing::support_credit(
            Utc::now(),
            account_id,
            books_id,
            this_shop.as_ref(),
            template.as_ref(),
            shop_rows,
        )
    } else {
        None
    };
    let credit = match credit {
        Some(credit) if !support_credit_held(&mut tx, account_id, &credit.source).await? => Some(credit),
        _ => None,
    };
    let (price, credit_paise, source) = match &credit {
        Some(credit) => (
            list_paise.saturating_sub(credit.paise).max(0),
            credit.paise,
            Some(credit.source.as_str()),
        ),
        None => (list_paise, 0, None),
    };
    sqlx::query(
        r#"
        INSERT INTO billing_checkouts (
            checkout_id, account_id, plan_id, provider, status, external_id, checkout_url,
            quota_gb, speed_mbps, price_inr_paise, support_credit_paise, books_id,
            support_credit_source
        ) VALUES ($1, $2, $3, $4, 'pending', '', '', $5, $6, $7, $8, $9, $10)
        "#,
    )
    .bind(checkout_id)
    .bind(account_id)
    .bind(plan_id)
    .bind(provider)
    .bind(quota_gb)
    .bind(speed_mbps)
    .bind(price)
    .bind(credit_paise)
    .bind(books_id)
    .bind(source)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((price, credit_paise))
}

/// Whether a pending checkout of the account (made within a day) already
/// carries the credit of `source`. One made before migration 0011 has no
/// source on record and holds the account's credit whatever its source, as
/// it did then.
async fn support_credit_held(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
    source: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM billing_checkouts
            WHERE account_id = $1 AND status = 'pending' AND support_credit_paise > 0
              AND created_at > now() - interval '24 hours'
              AND (support_credit_source = $2 OR support_credit_source IS NULL)
        )
        "#,
    )
    .bind(account_id)
    .bind(source)
    .fetch_one(&mut *conn)
    .await
}

/// The gateway answered: keep its id and the page to pay on.
pub async fn finish_checkout_start(
    pool: &PgPool,
    checkout_id: Uuid,
    external_id: &str,
    checkout_url: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE billing_checkouts SET external_id = $2, checkout_url = $3 WHERE checkout_id = $1")
        .bind(checkout_id)
        .bind(external_id)
        .bind(checkout_url)
        .execute(pool)
        .await?;
    Ok(())
}

/// The gateway could not start this checkout: it frees whatever it reserved.
pub async fn fail_checkout(pool: &PgPool, checkout_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE billing_checkouts SET status = 'failed' WHERE checkout_id = $1 AND status = 'pending'")
        .bind(checkout_id)
        .execute(pool)
        .await?;
    Ok(())
}

const CHECKOUT_COLUMNS: &str = "checkout_id, account_id, plan_id, provider, status, external_id, \
     quota_gb, speed_mbps, price_inr_paise, support_credit_paise, books_id, \
     agent_person_id, purchase_role, commission_rate_bps";

fn checkout_from_row(r: &PgRow) -> CheckoutRow {
    CheckoutRow {
        checkout_id: r.get("checkout_id"),
        account_id: r.get("account_id"),
        plan_id: r.get("plan_id"),
        provider: r.get("provider"),
        status: r.get("status"),
        external_id: r.get("external_id"),
        quota_gb: r.try_get("quota_gb").ok().flatten(),
        speed_mbps: r.try_get("speed_mbps").ok().flatten(),
        price_inr_paise: r.try_get("price_inr_paise").ok().flatten(),
        support_credit_paise: r.try_get("support_credit_paise").unwrap_or(0),
        books_id: r.try_get("books_id").ok().flatten(),
        agent_person_id: r.try_get("agent_person_id").ok().flatten(),
        purchase_role: r.try_get("purchase_role").ok().flatten(),
        commission_rate_bps: r.try_get("commission_rate_bps").ok().flatten(),
    }
}

/// Active agent looked up by the public agent id the customer types.
#[derive(Debug, Clone)]
pub struct InternalAgent {
    pub person_id: Uuid,
    pub agent_id: String,
    pub agent_type: String,
    pub display_name: String,
}

pub async fn active_agent_by_public_id(
    pool: &PgPool,
    agent_id: &str,
) -> Result<Option<InternalAgent>, sqlx::Error> {
    let id = agent_id.trim();
    if id.is_empty() {
        return Ok(None);
    }
    let row = sqlx::query(
        r#"
        SELECT person_id, agent_id, agent_type, display_name
        FROM internal_people
        WHERE kind = 'agent' AND status = 'active'
          AND lower(agent_id) = lower($1)
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| InternalAgent {
        person_id: r.get("person_id"),
        agent_id: r.get("agent_id"),
        agent_type: r.get("agent_type"),
        display_name: r.get("display_name"),
    }))
}

/// The sales rate agreed with this agent, when it is not the default.
pub async fn agent_sales_rate_bps(pool: &PgPool, person_id: Uuid) -> Result<Option<i32>, sqlx::Error> {
    let v: Option<Option<i32>> = sqlx::query_scalar("SELECT sales_rate_bps FROM agent_terms WHERE person_id = $1")
        .bind(person_id)
        .fetch_optional(pool)
        .await?;
    Ok(v.flatten())
}

/// Insert an active agent (ops / local seed). Fails if agent_id or login_email collide.
pub async fn insert_internal_agent(
    pool: &PgPool,
    agent_id: &str,
    login_email: &str,
    display_name: &str,
    agent_type: &str,
) -> Result<InternalAgent, sqlx::Error> {
    let person_id = Uuid::new_v4();
    let agent_id = agent_id.trim();
    let login_email = login_email.trim().to_ascii_lowercase();
    let display_name = display_name.trim();
    sqlx::query(
        r#"
        INSERT INTO internal_people (
            person_id, agent_id, login_email, display_name, kind, agent_type, status
        ) VALUES ($1, $2, $3, $4, 'agent', $5, 'active')
        "#,
    )
    .bind(person_id)
    .bind(agent_id)
    .bind(&login_email)
    .bind(display_name)
    .bind(agent_type)
    .execute(pool)
    .await?;
    Ok(InternalAgent {
        person_id,
        agent_id: agent_id.to_string(),
        agent_type: agent_type.to_string(),
        display_name: display_name.to_string(),
    })
}

#[derive(Debug, Clone)]
pub struct CommissionOwedRow {
    pub entry_id: Uuid,
    pub person_id: Uuid,
    pub agent_id: String,
    pub checkout_id: Uuid,
    pub books_id: Option<Uuid>,
    pub purchase_role: String,
    pub rate_bps: i32,
    pub selling_price_paise: i64,
    pub owed_paise: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub paid_on: Option<chrono::NaiveDate>,
    pub paid_method: Option<String>,
    pub paid_reference: Option<String>,
    pub paid_note: Option<String>,
    pub voided_at: Option<DateTime<Utc>>,
    pub void_reason: Option<String>,
}

/// Which agent shares a list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommissionFilter {
    /// Still to pay (`pending` / `owed`): the default.
    Unpaid,
    Paid,
    /// Cancelled by a refund.
    Void,
    All,
}

impl CommissionFilter {
    pub fn parse(raw: Option<&str>) -> Option<Self> {
        match raw.map(str::trim).unwrap_or("") {
            "" | "unpaid" | "owed" => Some(Self::Unpaid),
            "paid" => Some(Self::Paid),
            "void" | "cancelled" => Some(Self::Void),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    fn statuses(self) -> &'static [&'static str] {
        match self {
            Self::Unpaid => &["pending", "owed"],
            Self::Paid => &["paid"],
            Self::Void => &["void"],
            Self::All => &["pending", "owed", "paid", "void"],
        }
    }
}

const COMMISSION_COLUMNS: &str = "e.entry_id, e.person_id, p.agent_id, e.checkout_id, e.books_id, \
     e.purchase_role, e.rate_bps, e.selling_price_paise, e.owed_paise, e.status, e.created_at, \
     e.paid_on, e.paid_method, e.paid_reference, e.paid_note, e.voided_at, e.void_reason";

fn commission_from_row(r: &PgRow) -> CommissionOwedRow {
    CommissionOwedRow {
        entry_id: r.get("entry_id"),
        person_id: r.get("person_id"),
        agent_id: r.try_get::<Option<String>, _>("agent_id").ok().flatten().unwrap_or_default(),
        checkout_id: r.get("checkout_id"),
        books_id: r.get("books_id"),
        purchase_role: r.get("purchase_role"),
        rate_bps: r.get("rate_bps"),
        selling_price_paise: r.get("selling_price_paise"),
        owed_paise: r.get("owed_paise"),
        status: r.get("status"),
        created_at: r.get("created_at"),
        paid_on: r.try_get("paid_on").ok().flatten(),
        paid_method: r.try_get("paid_method").ok().flatten(),
        paid_reference: r.try_get("paid_reference").ok().flatten(),
        paid_note: r.try_get("paid_note").ok().flatten(),
        voided_at: r.try_get("voided_at").ok().flatten(),
        void_reason: r.try_get("void_reason").ok().flatten(),
    }
}

/// Sales agent shares, newest first (unpaid by default).
pub async fn list_commission_owed(
    pool: &PgPool,
    filter: CommissionFilter,
    limit: i64,
) -> Result<Vec<CommissionOwedRow>, sqlx::Error> {
    let limit = limit.clamp(1, 500);
    let statuses: Vec<String> = filter.statuses().iter().map(|s| s.to_string()).collect();
    let rows = sqlx::query(&format!(
        "SELECT {COMMISSION_COLUMNS} FROM agent_commission_entries e \
         JOIN internal_people p ON p.person_id = e.person_id \
         WHERE e.status = ANY($1) ORDER BY e.created_at DESC LIMIT $2"
    ))
    .bind(&statuses)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(commission_from_row).collect())
}

/// How a share was paid to the agent (outside Khaynjo).
#[derive(Debug, Clone)]
pub struct CommissionPayment {
    pub paid_on: chrono::NaiveDate,
    /// `bank` or `upi`.
    pub method: String,
    pub reference: String,
    pub note: String,
}

#[derive(Debug)]
pub enum MarkCommissionPaidError {
    NotFound,
    AlreadyPaid(CommissionOwedRow),
    /// Cancelled by a refund: nothing is owed.
    Cancelled,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for MarkCommissionPaidError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

async fn commission_by_id(conn: &mut sqlx::PgConnection, entry_id: Uuid) -> Result<CommissionOwedRow, sqlx::Error> {
    let row = sqlx::query(&format!(
        "SELECT {COMMISSION_COLUMNS} FROM agent_commission_entries e \
         JOIN internal_people p ON p.person_id = e.person_id WHERE e.entry_id = $1"
    ))
    .bind(entry_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(commission_from_row(&row))
}

/// Record that an unpaid share was paid to its agent. Only once: a share
/// already paid, or cancelled by a refund, is refused and left as it is.
pub async fn mark_commission_paid(
    pool: &PgPool,
    entry_id: Uuid,
    payment: &CommissionPayment,
) -> Result<CommissionOwedRow, MarkCommissionPaidError> {
    let mut tx = pool.begin().await?;
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM agent_commission_entries WHERE entry_id = $1 FOR UPDATE")
            .bind(entry_id)
            .fetch_optional(&mut *tx)
            .await?;
    match status.as_deref() {
        None => return Err(MarkCommissionPaidError::NotFound),
        Some("paid") => return Err(MarkCommissionPaidError::AlreadyPaid(commission_by_id(&mut tx, entry_id).await?)),
        Some("void") => return Err(MarkCommissionPaidError::Cancelled),
        Some(_) => {}
    }
    sqlx::query(
        r#"
        UPDATE agent_commission_entries
        SET status = 'paid', paid_on = $2, paid_method = $3, paid_reference = $4,
            paid_note = NULLIF($5, ''), paid_recorded_at = now()
        WHERE entry_id = $1
        "#,
    )
    .bind(entry_id)
    .bind(payment.paid_on)
    .bind(&payment.method)
    .bind(&payment.reference)
    .bind(&payment.note)
    .execute(&mut *tx)
    .await?;
    let row = commission_by_id(&mut tx, entry_id).await?;
    tx.commit().await?;
    tracing::info!(%entry_id, agent_id = %row.agent_id, owed_paise = row.owed_paise, method = %payment.method, "ops: an agent share was recorded as paid");
    Ok(row)
}

pub async fn set_checkout_agent(
    pool: &PgPool,
    checkout_id: Uuid,
    person_id: Uuid,
    purchase_role: &str,
    rate_bps: i32,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE billing_checkouts
        SET agent_person_id = $2, purchase_role = $3, commission_rate_bps = $4
        WHERE checkout_id = $1 AND status = 'pending'
        "#,
    )
    .bind(checkout_id)
    .bind(person_id)
    .bind(purchase_role)
    .bind(rate_bps)
    .execute(pool)
    .await?;
    Ok(())
}

/// Append-only commission row for a completed checkout (idempotent on checkout_id).
pub async fn insert_commission_for_checkout(
    conn: &mut sqlx::PgConnection,
    checkout: &CheckoutRow,
) -> Result<(), sqlx::Error> {
    let (Some(person_id), Some(role), Some(rate_bps)) = (
        checkout.agent_person_id,
        checkout.purchase_role.as_deref(),
        checkout.commission_rate_bps,
    ) else {
        return Ok(());
    };
    let selling = checkout.price_inr_paise.unwrap_or(0);
    let owed = selling.saturating_mul(i64::from(rate_bps)) / 10_000;
    sqlx::query(
        r#"
        INSERT INTO agent_commission_entries (
            entry_id, person_id, checkout_id, books_id, purchase_role, rate_bps,
            selling_price_paise, owed_paise, status
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'pending')
        ON CONFLICT (checkout_id) DO NOTHING
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(person_id)
    .bind(checkout.checkout_id)
    .bind(checkout.books_id)
    .bind(role)
    .bind(rate_bps)
    .bind(selling)
    .bind(owed)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn checkout_by_id(
    pool: &PgPool,
    checkout_id: Uuid,
) -> Result<Option<CheckoutRow>, sqlx::Error> {
    let row = sqlx::query(&format!(
        "SELECT {CHECKOUT_COLUMNS} FROM billing_checkouts WHERE checkout_id = $1"
    ))
    .bind(checkout_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(checkout_from_row))
}

/// This service's Paddle checkout for a transaction: the row `start_checkout`
/// wrote, keeping the transaction id Paddle answered with. `None`: no
/// checkout of this service carries that id — a payment Paddle charged on
/// its own (a renewal), another app's, or one this service never started.
pub async fn paddle_checkout_by_transaction(
    pool: &PgPool,
    transaction_id: &str,
) -> Result<Option<CheckoutRow>, sqlx::Error> {
    // A checkout Paddle has not answered yet carries '' — never a match.
    if transaction_id.is_empty() {
        return Ok(None);
    }
    let row = sqlx::query(&format!(
        "SELECT {CHECKOUT_COLUMNS} FROM billing_checkouts \
         WHERE provider = 'paddle' AND external_id = $1 \
         ORDER BY created_at LIMIT 1"
    ))
    .bind(transaction_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.as_ref().map(checkout_from_row))
}

pub async fn mark_checkout_completed(conn: &mut sqlx::PgConnection, checkout_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE billing_checkouts
        SET status = 'completed', completed_at = now()
        WHERE checkout_id = $1
        "#,
    )
    .bind(checkout_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Paid, and changed nothing: a person owes a credit or a refund.
pub async fn mark_checkout_superseded(
    conn: &mut sqlx::PgConnection,
    checkout_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE billing_checkouts
        SET status = 'superseded', completed_at = now()
        WHERE checkout_id = $1
        "#,
    )
    .bind(checkout_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Lock a checkout row for the rest of the transaction: its status and when
/// it was made. A second event for the same checkout waits here and then
/// sees it completed.
pub async fn lock_checkout(
    conn: &mut sqlx::PgConnection,
    checkout_id: Uuid,
) -> Result<Option<(String, DateTime<Utc>)>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT status, created_at FROM billing_checkouts WHERE checkout_id = $1 FOR UPDATE",
    )
    .bind(checkout_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(|r| (r.get("status"), r.get("created_at"))))
}

/// Whether this billing event was processed to the end before (asked inside
/// the activation's transaction).
pub async fn billing_event_done(
    conn: &mut sqlx::PgConnection,
    provider: &str,
    event_id: &str,
) -> Result<bool, sqlx::Error> {
    let row: Option<(bool,)> =
        sqlx::query_as("SELECT processed FROM billing_events WHERE provider = $1 AND event_id = $2")
            .bind(provider)
            .bind(event_id)
            .fetch_optional(&mut *conn)
            .await?;
    Ok(row.map(|r| r.0).unwrap_or(false))
}

/// A shop's current entitlement as a payment for the shop is decided.
#[derive(Debug, Clone)]
pub struct ShopTerm {
    /// When the checkout behind it was made (the row's own start when it
    /// came from none).
    pub origin: DateTime<Utc>,
    pub includes_live_cloud: bool,
    pub status: String,
    pub ends_at: Option<DateTime<Utc>>,
}

/// The shop's current entitlement (`None`: none yet). Locks the shop (its
/// `books` row, which exists before any entitlement) for the rest of the
/// transaction, so two payments for one shop are decided one after the
/// other.
pub async fn lock_shop_term(
    conn: &mut sqlx::PgConnection,
    books_id: Uuid,
) -> Result<Option<ShopTerm>, sqlx::Error> {
    sqlx::query("SELECT 1 FROM books WHERE books_id = $1 FOR UPDATE")
        .bind(books_id)
        .execute(&mut *conn)
        .await?;
    let row = sqlx::query(
        r#"
        SELECT COALESCE(c.created_at, e.started_at) AS origin,
               p.includes_live_cloud, e.status, e.ends_at
        FROM shop_entitlements e
        JOIN plans p ON p.plan_id = e.plan_id
        LEFT JOIN billing_checkouts c ON c.checkout_id = e.last_checkout_id
        WHERE e.books_id = $1
        "#,
    )
    .bind(books_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(|r| ShopTerm {
        origin: r.get("origin"),
        includes_live_cloud: r.get("includes_live_cloud"),
        status: r.get("status"),
        ends_at: r.get("ends_at"),
    }))
}

/// The same for the account's checkout template row (locks that row).
pub async fn template_origin(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    sqlx::query_scalar::<_, DateTime<Utc>>(
        r#"
        SELECT COALESCE(c.created_at, s.started_at)
        FROM subscriptions s
        LEFT JOIN billing_checkouts c ON c.checkout_id = s.last_checkout_id
        WHERE s.account_id = $1
        FOR UPDATE OF s
        "#,
    )
    .bind(account_id)
    .fetch_optional(&mut *conn)
    .await
}

/// Returns true if this event was newly inserted (false = already seen).
pub async fn record_billing_event(
    conn: &mut sqlx::PgConnection,
    provider: &str,
    event_id: &str,
    payload: &serde_json::Value,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        INSERT INTO billing_events (provider, event_id, payload)
        VALUES ($1, $2, $3)
        ON CONFLICT (provider, event_id) DO NOTHING
        "#,
    )
    .bind(provider)
    .bind(event_id)
    .bind(payload)
    .execute(&mut *conn)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn mark_billing_event_processed(
    conn: &mut sqlx::PgConnection,
    provider: &str,
    event_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE billing_events SET processed = TRUE
        WHERE provider = $1 AND event_id = $2
        "#,
    )
    .bind(provider)
    .bind(event_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Keep a payment event this service does nothing with — a payment no
/// checkout of this service carries — as handled, so a replay is a no-op.
/// True when it was not on record yet.
pub async fn record_handled_billing_event(
    pool: &PgPool,
    provider: &str,
    event_id: &str,
    payload: &serde_json::Value,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        INSERT INTO billing_events (provider, event_id, payload, processed)
        VALUES ($1, $2, $3, TRUE)
        ON CONFLICT (provider, event_id) DO NOTHING
        "#,
    )
    .bind(provider)
    .bind(event_id)
    .bind(payload)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Whether `subscription_id` is the Paddle subscription of one of this
/// service's paid checkouts (completed or superseded): a payment event of
/// that checkout's own transaction names it. Confirm keeps the transaction
/// as Paddle's API gave it (`id`, `subscription_id`); a webhook keeps the
/// whole notification (`data.id`, `data.subscription_id`).
pub async fn paddle_subscription_is_ours(
    pool: &PgPool,
    subscription_id: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1
            FROM billing_events ev
            JOIN billing_checkouts c
              ON c.provider = 'paddle'
             AND c.status IN ('completed', 'superseded')
             AND c.external_id = COALESCE(ev.payload #>> '{data,id}', ev.payload ->> 'id')
            WHERE ev.provider = 'paddle'
              AND COALESCE(ev.payload #>> '{data,subscription_id}', ev.payload ->> 'subscription_id') = $1
        )
        "#,
    )
    .bind(subscription_id)
    .fetch_one(pool)
    .await
}

pub async fn upsert_paid_subscription(
    conn: &mut sqlx::PgConnection,
    account_id: Uuid,
    plan_id: &str,
    provider: &str,
    external_subscription_id: Option<&str>,
    checkout_id: Option<Uuid>,
    started_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    support_included: bool,
    configured_price_inr_paise: Option<i64>,
) -> Result<(), sqlx::Error> {
    // Account checkout template only. Does not write shop_entitlements, so a
    // second shop's purchase cannot replace a sibling shop's paid row.
    sqlx::query(
        r#"
        INSERT INTO subscriptions (
            account_id, plan_id, status, started_at, ends_at,
            provider, external_subscription_id, last_checkout_id,
            quota_gb, speed_mbps, support_included, configured_price_inr_paise
        ) VALUES ($1, $2, 'active', $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (account_id) DO UPDATE SET
            plan_id = EXCLUDED.plan_id,
            status = 'active',
            started_at = EXCLUDED.started_at,
            ends_at = EXCLUDED.ends_at,
            provider = EXCLUDED.provider,
            external_subscription_id = EXCLUDED.external_subscription_id,
            last_checkout_id = EXCLUDED.last_checkout_id,
            quota_gb = EXCLUDED.quota_gb,
            speed_mbps = EXCLUDED.speed_mbps,
            support_included = EXCLUDED.support_included,
            configured_price_inr_paise = EXCLUDED.configured_price_inr_paise
        "#,
    )
    .bind(account_id)
    .bind(plan_id)
    .bind(started_at)
    .bind(ends_at)
    .bind(provider)
    .bind(external_subscription_id)
    .bind(checkout_id)
    .bind(quota_gb)
    .bind(speed_mbps)
    .bind(support_included)
    .bind(configured_price_inr_paise)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Books ids that already have a non-free entitlement for this account.
pub async fn active_shop_books<'e>(
    db: impl sqlx::PgExecutor<'e>,
    account_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        SELECT books_id FROM shop_entitlements
        WHERE account_id = $1 AND status = 'active' AND plan_id <> 'free'
        ORDER BY books_id
        "#,
    )
    .bind(account_id)
    .fetch_all(db)
    .await
}

/// Empty a shop's cloud copy: events, quarantine, leases, and the devices
/// that were not revoked — one transaction, which takes its turn with the
/// shop's pushes (`begin_shop_diary`), so no push is cut in two. A revoked
/// device's row is kept: the device stays revoked and cannot register again
/// as new. The shop itself stays (its `books` row, and so its owner and its
/// entitlement): a paid year does not go with the diary, and the id cannot
/// be taken by another account. The caller has checked that the account
/// owns the shop. `false`: another writer held the diary for all of
/// `SHOP_DIARY_WAIT`, and nothing was deleted.
pub async fn destroy_book_copy(pool: &PgPool, books_id: Uuid) -> Result<bool, sqlx::Error> {
    let Some(mut tx) = begin_shop_diary(pool, books_id, SHOP_DIARY_WAIT).await? else {
        return Ok(false);
    };
    for sql in [
        "DELETE FROM event_quarantine WHERE books_id = $1",
        "DELETE FROM book_events WHERE books_id = $1",
        "DELETE FROM writer_leases WHERE books_id = $1",
        "DELETE FROM devices WHERE books_id = $1 AND revoked_at IS NULL",
        // Nothing stored any more. What was sent this year still counts.
        "UPDATE shop_usage SET stored_bytes = 0, updated_at = now() WHERE books_id = $1",
    ] {
        sqlx::query(sql).bind(books_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// The key of a shop's diary lock (a Postgres advisory lock): the books id's
/// two halves folded into 64 bits. Two shops whose ids fold to one key only
/// take turns with each other.
pub fn shop_diary_lock_key(books_id: Uuid) -> i64 {
    let id = books_id.as_u128();
    ((id >> 64) as u64 ^ id as u64) as i64
}

/// How long a writer of a shop's diary — a push, or destroying the cloud
/// copy — waits for its turn before it is told the shop is busy (503
/// `shop_busy`: try again).
pub const SHOP_DIARY_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Begin a transaction that holds the shop's diary lock until it ends: one
/// transaction at a time writes a shop's diary — a push storing its batch,
/// or destroying the cloud copy. A push's events therefore take sequence
/// numbers above every event of the shop already stored, and appear
/// together when it commits: a pull (`seq > after_seq`) never moves its
/// cursor past an event that is still being written.
///
/// `None`: another writer held the lock for all of `wait`. A writer waiting
/// for its turn holds none of the pool's connections: it tries the lock
/// (`pg_try_advisory_xact_lock`) in a transaction of its own and gives the
/// connection back between tries, a little longer apart each time (at most
/// 100 ms). It used to wait inside the database (`pg_advisory_xact_lock`),
/// holding a connection for as long as that took: ten pushes of one shop
/// held the whole pool, and every other request of every account failed
/// after 30 s.
pub async fn begin_shop_diary(
    pool: &PgPool,
    books_id: Uuid,
    wait: std::time::Duration,
) -> Result<Option<sqlx::Transaction<'static, sqlx::Postgres>>, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + wait;
    let mut pause = std::time::Duration::from_millis(10);
    loop {
        let mut tx = pool.begin().await?;
        let turn: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1)")
            .bind(shop_diary_lock_key(books_id))
            .fetch_one(&mut *tx)
            .await?;
        if turn {
            return Ok(Some(tx));
        }
        tx.rollback().await?;
        let left = deadline.saturating_duration_since(tokio::time::Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        tokio::time::sleep(pause.min(left)).await;
        pause = (pause * 2).min(std::time::Duration::from_millis(100));
    }
}

/// What asking for a shop's writer lease came to.
#[derive(Debug, Clone, PartialEq)]
pub enum LeaseTake {
    /// This device holds the lease until `expires_at`. `stolen`: another
    /// device held a lease that counted (`lease_counts!`) and `steal` took it.
    Held { expires_at: DateTime<Utc>, stolen: bool },
    /// Another device holds it until `expires_at`.
    HeldByOther { holder: Uuid, expires_at: DateTime<Utc> },
    /// The device was never registered (`POST …/devices` comes first).
    DeviceNotRegistered,
    /// The device was revoked for this shop.
    DeviceRevoked,
}

/// Whether the writer lease row `l` counts: it has not run out, and its
/// device is not revoked. A lease that does not count is free. Every lease
/// decision is made with this one condition — `take_lease`, the renewal a
/// push ends with, and the push's own check (`lease_held_by_other`).
/// `statement_timestamp()`, not `now()`: a push asks at the end of its
/// transaction, which may have begun by waiting for the shop's diary lock.
macro_rules! lease_counts {
    () => {
        "(l.expires_at > statement_timestamp() AND NOT EXISTS (
            SELECT 1 FROM devices h
            WHERE h.books_id = l.books_id AND h.device_id = l.device_id AND h.revoked_at IS NOT NULL
        ))"
    };
}

/// Whether a device other than `$2` holds the lease of shop `$1`, and it counts.
macro_rules! held_by_other {
    () => {
        concat!(
            "EXISTS (SELECT 1 FROM writer_leases l WHERE l.books_id = $1 AND l.device_id <> $2 AND ",
            lease_counts!(),
            ")"
        )
    };
}

/// Write `device_id`'s lease of `books_id`, to end `ttl_secs` from now, when
/// it may: this device holds the lease, the lease does not count
/// (`lease_counts!`), or `steal`. Only ever for a device registered for the
/// shop and not revoked (so never a foreign-key failure either). One
/// statement decides, so of two devices asking at the same moment exactly
/// one is given it (a read followed by a write let both be told "yours").
/// `Some((expires_at, stolen))` when it was written; `stolen`: another
/// device held a lease that counted.
async fn write_lease<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
    device_id: Uuid,
    steal: bool,
    ttl_secs: i64,
) -> Result<Option<(DateTime<Utc>, bool)>, sqlx::Error> {
    let row = sqlx::query(concat!(
        r#"
        WITH old AS (
            -- as it was when the statement began (no row lock here: a lock
            -- would skip the row once the upsert below has touched it)
            SELECT "#,
        held_by_other!(),
        r#" AS held_by_other
        ), taken AS (
            INSERT INTO writer_leases AS l (books_id, device_id, expires_at, updated_at)
            SELECT d.books_id, d.device_id,
                   statement_timestamp() + make_interval(secs => $3), statement_timestamp()
            FROM devices d
            WHERE d.books_id = $1 AND d.device_id = $2 AND d.revoked_at IS NULL
            ON CONFLICT (books_id) DO UPDATE SET
                device_id = EXCLUDED.device_id,
                expires_at = EXCLUDED.expires_at,
                updated_at = EXCLUDED.updated_at
            WHERE l.device_id = EXCLUDED.device_id OR $4 OR NOT "#,
        lease_counts!(),
        r#"
            RETURNING l.expires_at
        )
        SELECT taken.expires_at, old.held_by_other AS stolen FROM taken CROSS JOIN old
        "#
    ))
    .bind(books_id)
    .bind(device_id)
    .bind(ttl_secs as f64)
    .bind(steal)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| (r.get("expires_at"), r.get("stolen"))))
}

/// The lease renewal a push ends with: `take_lease`'s condition without
/// steal, in the same statement (`write_lease`). This device's own lease is
/// extended and a lease that does not count (run out, or its device
/// revoked) is taken; another device's lease that counts is left alone — a
/// device that was given it, or stole it, while the push ran keeps it.
/// Nothing for a device that is not registered or was revoked.
/// `Some(expires_at)`: this device holds the lease now. (It used to write
/// the lease whatever it was: whichever push ended last held it.)
pub async fn renew_lease_after_push<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
    device_id: Uuid,
    ttl_secs: i64,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    Ok(write_lease(db, books_id, device_id, false, ttl_secs)
        .await?
        .map(|(expires_at, _stolen)| expires_at))
}

/// Whether a device other than `device_id` holds the shop's writer lease,
/// and it counts (`lease_counts!`). A push from `device_id` is refused then.
pub async fn lease_held_by_other<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
    device_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(concat!("SELECT ", held_by_other!()))
        .bind(books_id)
        .bind(device_id)
        .fetch_one(db)
        .await
}

/// Take (or renew) the writer lease of `books_id` for `device_id`
/// (`write_lease`). A device that is not registered for the shop, or was
/// revoked for it, is told so and given nothing — a revoked device used to
/// be given the lease, and keep it with `steal`.
pub async fn take_lease(
    pool: &PgPool,
    books_id: Uuid,
    device_id: Uuid,
    steal: bool,
    ttl_secs: i64,
) -> Result<LeaseTake, sqlx::Error> {
    // Twice at most: the holder's row can vanish between the refusal and the
    // look at who holds it (the shop's cloud copy was destroyed just then).
    for _ in 0..2 {
        match device_standing(pool, books_id, device_id).await? {
            DeviceStanding::NotRegistered => return Ok(LeaseTake::DeviceNotRegistered),
            DeviceStanding::Revoked => return Ok(LeaseTake::DeviceRevoked),
            DeviceStanding::Active => {}
        }
        if let Some((expires_at, stolen)) = write_lease(pool, books_id, device_id, steal, ttl_secs).await? {
            return Ok(LeaseTake::Held { expires_at, stolen });
        }
        let holder = sqlx::query("SELECT device_id, expires_at FROM writer_leases WHERE books_id = $1")
            .bind(books_id)
            .fetch_optional(pool)
            .await?;
        if let Some(row) = holder {
            return Ok(LeaseTake::HeldByOther {
                holder: row.get("device_id"),
                expires_at: row.get("expires_at"),
            });
        }
    }
    Err(sqlx::Error::RowNotFound)
}

/// Where a device stands with a shop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceStanding {
    /// No row for this shop and device (`POST …/devices` comes first).
    NotRegistered,
    /// Revoked for this shop (by hand — no route revokes): it registers,
    /// pushes and takes the lease no more, and destroying the cloud copy
    /// keeps its row.
    Revoked,
    /// Registered, not revoked.
    Active,
}

/// Where `device_id` stands with shop `books_id` — its own row for that shop.
pub async fn device_standing<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
    device_id: Uuid,
) -> Result<DeviceStanding, sqlx::Error> {
    let row: Option<Option<DateTime<Utc>>> =
        sqlx::query_scalar("SELECT revoked_at FROM devices WHERE books_id = $1 AND device_id = $2")
            .bind(books_id)
            .bind(device_id)
            .fetch_optional(db)
            .await?;
    Ok(match row {
        None => DeviceStanding::NotRegistered,
        Some(Some(_revoked_at)) => DeviceStanding::Revoked,
        Some(None) => DeviceStanding::Active,
    })
}

/// What registering a device for a shop came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRegistration {
    Registered,
    /// The device was revoked for this shop.
    Revoked,
}

/// Register (or touch) a device for a shop — that shop's own row for the
/// device id, never another shop's. The caller has checked that the
/// account owns the shop.
pub async fn register_device(
    pool: &PgPool,
    account_id: Uuid,
    books_id: Uuid,
    device_id: Uuid,
    label: Option<&str>,
) -> Result<DeviceRegistration, sqlx::Error> {
    if device_standing(pool, books_id, device_id).await? == DeviceStanding::Revoked {
        return Ok(DeviceRegistration::Revoked);
    }
    sqlx::query(
        r#"
        INSERT INTO devices (device_id, account_id, books_id, label, last_seen_at)
        VALUES ($1, $2, $3, $4, now())
        ON CONFLICT (books_id, device_id) DO UPDATE SET
            last_seen_at = now(),
            label = COALESCE(EXCLUDED.label, devices.label)
        "#,
    )
    .bind(device_id)
    .bind(account_id)
    .bind(books_id)
    .bind(label)
    .execute(pool)
    .await?;
    Ok(DeviceRegistration::Registered)
}

/// The payload this shop's diary already holds for an event id, if any.
pub async fn event_payload<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
    event_id: Uuid,
) -> Result<Option<serde_json::Value>, sqlx::Error> {
    sqlx::query_scalar("SELECT payload_json FROM book_events WHERE books_id = $1 AND event_id = $2")
        .bind(books_id)
        .bind(event_id)
        .fetch_optional(db)
        .await
}

pub async fn book_owner(pool: &PgPool, books_id: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar("SELECT account_id FROM books WHERE books_id = $1")
        .bind(books_id)
        .fetch_optional(pool)
        .await
}

/// Why support could not move or remove a shop's paid year.
#[derive(Debug)]
pub enum OpsEntitlementError {
    /// A shop id the cloud has never seen.
    NotRegistered(Uuid),
    /// The two shops belong to different accounts.
    OtherAccount,
    /// The shop has no entitlement to move or remove.
    NoEntitlement(Uuid),
    /// The shop it would move to has an entitlement row already.
    TargetHasEntitlement(Uuid),
    /// The same shop twice.
    SameShop,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for OpsEntitlementError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// The owner of a shop, its row locked (`FOR UPDATE`) for the transaction.
async fn lock_book_owner(conn: &mut sqlx::PgConnection, books_id: Uuid) -> Result<Uuid, OpsEntitlementError> {
    sqlx::query_scalar("SELECT account_id FROM books WHERE books_id = $1 FOR UPDATE")
        .bind(books_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(OpsEntitlementError::NotRegistered(books_id))
}

/// Support moves a shop's paid year to another shop of the same account
/// (the owner started that shop afresh under a new id: owner's decision 8,
/// 2026-12-20 — the year stays with its shop id and is moved only by hand).
/// The row moves whole: plan, size, price and end date. The shop it moves to
/// must have no entitlement row; remove that first if it should go.
/// Locks as an activation does: the account's template row, then the shops
/// (in id order).
pub async fn ops_move_shop_entitlement(
    pool: &PgPool,
    from: Uuid,
    to: Uuid,
) -> Result<ShopEntitlementRow, OpsEntitlementError> {
    if from == to {
        return Err(OpsEntitlementError::SameShop);
    }
    let owner = book_owner(pool, from).await?.ok_or(OpsEntitlementError::NotRegistered(from))?;
    let mut tx = pool.begin().await?;
    lock_account_template(&mut tx, owner).await?;
    let (first, second) = if from < to { (from, to) } else { (to, from) };
    let a = lock_book_owner(&mut tx, first).await?;
    let b = lock_book_owner(&mut tx, second).await?;
    if a != owner || b != owner {
        return Err(OpsEntitlementError::OtherAccount);
    }
    if shop_entitlement_for(&mut *tx, from).await?.is_none() {
        return Err(OpsEntitlementError::NoEntitlement(from));
    }
    if shop_entitlement_for(&mut *tx, to).await?.is_some() {
        return Err(OpsEntitlementError::TargetHasEntitlement(to));
    }
    sqlx::query("UPDATE shop_entitlements SET books_id = $2 WHERE books_id = $1")
        .bind(from)
        .bind(to)
        .execute(&mut *tx)
        .await?;
    let moved = shop_entitlement_for(&mut *tx, to)
        .await?
        .ok_or(OpsEntitlementError::NoEntitlement(to))?;
    tx.commit().await?;
    tracing::warn!(%from, %to, account_id = %owner, "ops: a shop's paid year was moved to another shop");
    Ok(moved)
}

/// What a refund did to the shop's sales agent share.
#[derive(Debug, Clone, Default)]
pub struct RefundedAgentShares {
    /// Not paid yet: now cancelled (`void`).
    pub cancelled: Vec<CommissionOwedRow>,
    /// Already paid to the agent: left as it is. Getting it back is a
    /// matter between Gotigin and the agent.
    pub already_paid: Vec<CommissionOwedRow>,
}

/// Support removes a shop's entitlement (a refunded payment or a charge
/// back: a refund in Paddle does not take the year away by itself). The
/// shop's cloud copy stays; its sync is refused as for a shop that never
/// bought, and it can buy again. Gives back the row that was removed.
///
/// A refunded year earns its sales agent nothing (owner, 2026-12-29): the
/// shop's agent share that is not paid yet (`pending` / `owed`) and whose
/// year had not ended is set to `void` in the same transaction, unless
/// `keep_agent_share` (the year being taken away is not the agent's one).
/// A share already marked `paid` is never touched, only reported. Gives
/// back what was cancelled and what was already paid.
pub async fn ops_remove_shop_entitlement(
    pool: &PgPool,
    books_id: Uuid,
    keep_agent_share: bool,
) -> Result<(ShopEntitlementRow, RefundedAgentShares), OpsEntitlementError> {
    let owner = book_owner(pool, books_id).await?.ok_or(OpsEntitlementError::NotRegistered(books_id))?;
    let mut tx = pool.begin().await?;
    lock_account_template(&mut tx, owner).await?;
    lock_book_owner(&mut tx, books_id).await?;
    let row = shop_entitlement_for(&mut *tx, books_id)
        .await?
        .ok_or(OpsEntitlementError::NoEntitlement(books_id))?;
    // The payment behind the year: a year moved here from another shop
    // keeps the shop id it was paid for on its checkout and its share.
    let last_checkout: Option<Uuid> =
        sqlx::query_scalar("SELECT last_checkout_id FROM shop_entitlements WHERE books_id = $1")
            .bind(books_id)
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("DELETE FROM shop_entitlements WHERE books_id = $1")
        .bind(books_id)
        .execute(&mut *tx)
        .await?;
    let shares = if keep_agent_share {
        RefundedAgentShares::default()
    } else {
        cancel_unpaid_agent_share(&mut tx, books_id, last_checkout).await?
    };
    tx.commit().await?;
    tracing::warn!(%books_id, account_id = %owner, plan_id = %row.plan_id, ends_at = ?row.ends_at, "ops: a shop's entitlement was removed");
    for c in &shares.cancelled {
        tracing::warn!(%books_id, agent_id = %c.agent_id, checkout_id = %c.checkout_id, owed_paise = c.owed_paise, "ops: a refunded year's unpaid agent share was cancelled");
    }
    for c in &shares.already_paid {
        tracing::warn!(%books_id, agent_id = %c.agent_id, checkout_id = %c.checkout_id, owed_paise = c.owed_paise, "ops: a refunded year's agent share was already paid; left as it is");
    }
    Ok((row, shares))
}

/// Void the shop's unpaid agent share whose year (a year from the payment
/// that earned it) has not ended, and list the one already paid. An agent
/// share is only ever earned by a shop's first live year, so a later year
/// refunded after that one ended leaves the agent's share as it is.
async fn cancel_unpaid_agent_share(
    conn: &mut sqlx::PgConnection,
    books_id: Uuid,
    last_checkout: Option<Uuid>,
) -> Result<RefundedAgentShares, sqlx::Error> {
    // $1 the shop, $2 the payment behind its year.
    let in_year = "(e.books_id = $1 OR e.checkout_id = $2) \
         AND e.checkout_id IN (SELECT c.checkout_id FROM billing_checkouts c \
             WHERE (c.books_id = $1 OR c.checkout_id = $2) \
               AND COALESCE(c.completed_at, c.created_at) + interval '1 year' > now())";
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "UPDATE agent_commission_entries e \
         SET status = 'void', voided_at = now(), void_reason = 'year refunded' \
         WHERE {in_year} AND e.status IN ('pending', 'owed') RETURNING e.entry_id"
    ))
    .bind(books_id)
    .bind(last_checkout)
    .fetch_all(&mut *conn)
    .await?;
    let rows = sqlx::query(&format!(
        "SELECT {COMMISSION_COLUMNS} FROM agent_commission_entries e \
         JOIN internal_people p ON p.person_id = e.person_id \
         WHERE (e.entry_id = ANY($3)) OR ({in_year} AND e.status = 'paid') \
         ORDER BY e.created_at"
    ))
    .bind(books_id)
    .bind(last_checkout)
    .bind(&ids)
    .fetch_all(&mut *conn)
    .await?;
    let mut out = RefundedAgentShares::default();
    for r in &rows {
        let row = commission_from_row(r);
        if row.status == "paid" {
            out.already_paid.push(row);
        } else {
            out.cancelled.push(row);
        }
    }
    Ok(out)
}

/// Whether `account_id` owns the shop `books_id`.
pub async fn book_owned_by(
    pool: &PgPool,
    account_id: Uuid,
    books_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let owner = book_owner(pool, books_id).await?;
    Ok(owner == Some(account_id))
}

/// Attach or refresh entitlement for one shop. The write set is that
/// `books_id` only — a sibling shop's paid row is not updated.
pub async fn upsert_shop_entitlement(
    conn: &mut sqlx::PgConnection,
    books_id: Uuid,
    account_id: Uuid,
    plan_id: &str,
    provider: &str,
    external_subscription_id: Option<&str>,
    checkout_id: Option<Uuid>,
    started_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    quota_gb: Option<i32>,
    speed_mbps: Option<f64>,
    support_included: bool,
    configured_price_inr_paise: Option<i64>,
) -> Result<(), ShopWriteError> {
    let siblings: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT books_id FROM shop_entitlements
        WHERE account_id = $1 AND books_id <> $2 AND plan_id <> 'free'
        "#,
    )
    .bind(account_id)
    .bind(books_id)
    .fetch_all(&mut *conn)
    .await?;
    let touched = [books_id];
    if siblings.iter().any(|id| touched.contains(id)) {
        return Err(ShopWriteError::SiblingOverwrite);
    }
    crate::entitlement::assert_shop_write_isolated(books_id, &touched)
        .map_err(|_| ShopWriteError::SiblingOverwrite)?;

    // Guard: another account must not overwrite this books_id.
    let existing_owner: Option<Uuid> =
        sqlx::query_scalar("SELECT account_id FROM shop_entitlements WHERE books_id = $1")
            .bind(books_id)
            .fetch_optional(&mut *conn)
            .await?;
    if let Some(owner) = existing_owner {
        if owner != account_id {
            return Err(ShopWriteError::OtherAccount);
        }
    }
    let book_owner: Option<Uuid> =
        sqlx::query_scalar("SELECT account_id FROM books WHERE books_id = $1")
            .bind(books_id)
            .fetch_optional(&mut *conn)
            .await?;
    match book_owner {
        Some(owner) if owner == account_id => {}
        Some(_) => return Err(ShopWriteError::OtherAccount),
        None => return Err(ShopWriteError::NotRegistered),
    }

    sqlx::query(
        r#"
        INSERT INTO shop_entitlements (
            books_id, account_id, plan_id, status, started_at, ends_at,
            provider, external_subscription_id, last_checkout_id,
            quota_gb, speed_mbps, support_included, configured_price_inr_paise
        ) VALUES ($1, $2, $3, 'active', $4, $5, $6, $7, $8, $9, $10, $11, $12)
        ON CONFLICT (books_id) DO UPDATE SET
            plan_id = EXCLUDED.plan_id,
            status = 'active',
            started_at = EXCLUDED.started_at,
            ends_at = EXCLUDED.ends_at,
            provider = EXCLUDED.provider,
            external_subscription_id = EXCLUDED.external_subscription_id,
            last_checkout_id = EXCLUDED.last_checkout_id,
            quota_gb = EXCLUDED.quota_gb,
            speed_mbps = EXCLUDED.speed_mbps,
            support_included = EXCLUDED.support_included,
            configured_price_inr_paise = EXCLUDED.configured_price_inr_paise
        WHERE shop_entitlements.account_id = EXCLUDED.account_id
        "#,
    )
    .bind(books_id)
    .bind(account_id)
    .bind(plan_id)
    .bind(started_at)
    .bind(ends_at)
    .bind(provider)
    .bind(external_subscription_id)
    .bind(checkout_id)
    .bind(quota_gb)
    .bind(speed_mbps)
    .bind(support_included)
    .bind(configured_price_inr_paise)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Shop entitlement row, including expired and support-only, so the sync
/// gate can tell "missing" from "grace" / "retrieve" / "ended".
pub async fn shop_entitlement_for<'e>(
    db: impl sqlx::PgExecutor<'e>,
    books_id: Uuid,
) -> Result<Option<ShopEntitlementRow>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT e.books_id, e.account_id, e.plan_id, e.status, e.started_at, e.ends_at,
               e.quota_gb, e.speed_mbps, e.support_included,
               p.includes_live_cloud
        FROM shop_entitlements e
        JOIN plans p ON p.plan_id = e.plan_id
        WHERE e.books_id = $1
        "#,
    )
    .bind(books_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|r| ShopEntitlementRow {
        books_id: r.get("books_id"),
        account_id: r.get("account_id"),
        plan_id: r.get("plan_id"),
        status: r.get("status"),
        started_at: r.get("started_at"),
        ends_at: r.get("ends_at"),
        quota_gb: r.get("quota_gb"),
        speed_mbps: r.try_get("speed_mbps").ok().flatten(),
        support_included: r.try_get("support_included").unwrap_or(false),
        includes_live_cloud: r.get("includes_live_cloud"),
    }))
}

pub async fn sync_decision(
    pool: &PgPool,
    books_id: Uuid,
    op: crate::entitlement::SyncOp,
) -> Result<crate::entitlement::SyncGate, sqlx::Error> {
    let row = shop_entitlement_for(pool, books_id).await?;
    let snap = row.as_ref().map(ShopEntitlementRow::snap);
    Ok(crate::entitlement::gate_sync(Utc::now(), snap.as_ref(), op))
}

/// The shops of one account, oldest first, each with its entitlement row —
/// or only `only`, when that shop is this account's. Another account's shop
/// is never in the result: the list and the status of a shop are both read
/// through here, so neither can show a shop to someone who does not own it.
pub async fn books_overview(
    pool: &PgPool,
    account_id: Uuid,
    only: Option<Uuid>,
) -> Result<Vec<BookOverview>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT b.books_id, b.display_name,
               COALESCE((SELECT COUNT(*) FROM book_events ev WHERE ev.books_id = b.books_id), 0) AS event_count,
               COALESCE((SELECT MAX(seq) FROM book_events ev WHERE ev.books_id = b.books_id), 0) AS head_seq,
               e.account_id AS ent_account_id, e.plan_id, e.status, e.started_at, e.ends_at,
               e.quota_gb, e.speed_mbps, e.support_included,
               p.includes_live_cloud
        FROM books b
        LEFT JOIN shop_entitlements e ON e.books_id = b.books_id
        LEFT JOIN plans p ON p.plan_id = e.plan_id
        WHERE b.account_id = $1 AND ($2::uuid IS NULL OR b.books_id = $2)
        ORDER BY b.created_at, b.books_id
        "#,
    )
    .bind(account_id)
    .bind(only)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let books_id: Uuid = r.get("books_id");
            // No entitlement row: every column of the join is NULL.
            let entitlement = r.get::<Option<String>, _>("plan_id").map(|plan_id| ShopEntitlementRow {
                books_id,
                account_id: r.get("ent_account_id"),
                plan_id,
                status: r.get("status"),
                started_at: r.get("started_at"),
                ends_at: r.get("ends_at"),
                quota_gb: r.get("quota_gb"),
                speed_mbps: r.get("speed_mbps"),
                support_included: r.get("support_included"),
                includes_live_cloud: r.get("includes_live_cloud"),
            });
            BookOverview {
                books_id,
                display_name: r.get("display_name"),
                event_count: r.get("event_count"),
                head_seq: r.get("head_seq"),
                entitlement,
            }
        })
        .collect())
}

/// What registering a shop came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookEnsured {
    Created,
    /// Already this account's shop.
    Existing,
    /// Another account registered this id first: it stays theirs.
    OtherAccount,
}

/// Register a shop for an account, or meet it again. The first account to
/// present an id owns it (one statement decides, so two first calls at the
/// same moment cannot both insert). `display_name` — already cleaned by the
/// caller — is kept for a new shop, and for a known one when it is given and
/// differs from the stored name; a name that did not change leaves the row
/// alone.
pub async fn ensure_book(
    pool: &PgPool,
    account_id: Uuid,
    books_id: Uuid,
    display_name: Option<&str>,
) -> Result<BookEnsured, sqlx::Error> {
    // No conflict target: the table has two unique keys (the id, and the
    // id with its account) and a second caller may meet either.
    let created = sqlx::query(
        r#"
        INSERT INTO books (books_id, account_id, display_name)
        VALUES ($1, $2, $3)
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(books_id)
    .bind(account_id)
    .bind(display_name)
    .execute(pool)
    .await?
    .rows_affected()
        > 0;
    if created {
        return Ok(BookEnsured::Created);
    }
    if book_owner(pool, books_id).await? != Some(account_id) {
        return Ok(BookEnsured::OtherAccount);
    }
    if let Some(name) = display_name {
        sqlx::query(
            r#"
            UPDATE books SET display_name = $3, updated_at = now()
            WHERE books_id = $1 AND account_id = $2 AND display_name IS DISTINCT FROM $3
            "#,
        )
        .bind(books_id)
        .bind(account_id)
        .bind(name)
        .execute(pool)
        .await?;
    }
    Ok(BookEnsured::Existing)
}

pub async fn subscription_for<'e>(
    db: impl sqlx::PgExecutor<'e>,
    account_id: Uuid,
) -> Result<Option<SubscriptionRow>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT s.plan_id, s.status, s.started_at, s.ends_at,
               p.title, p.bandwidth_band, p.includes_live_cloud,
               COALESCE(s.quota_gb, p.quota_gb) AS quota_gb,
               s.speed_mbps,
               s.support_included,
               COALESCE(s.configured_price_inr_paise, p.price_inr_paise) AS price_inr_paise,
               s.configured_price_inr_paise
        FROM subscriptions s
        JOIN plans p ON p.plan_id = s.plan_id
        WHERE s.account_id = $1
        "#,
    )
    .bind(account_id)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|r| SubscriptionRow {
        plan_id: r.get("plan_id"),
        status: r.get("status"),
        started_at: r.get("started_at"),
        ends_at: r.get("ends_at"),
        title: r.get("title"),
        quota_gb: r.get("quota_gb"),
        bandwidth_band: r.get("bandwidth_band"),
        price_inr_paise: r.get("price_inr_paise"),
        includes_live_cloud: r.get("includes_live_cloud"),
        speed_mbps: r.try_get("speed_mbps").ok().flatten(),
        support_included: r.try_get("support_included").unwrap_or(false),
        configured_price_inr_paise: r.try_get("configured_price_inr_paise").ok().flatten(),
    }))
}

/// Per-shop entitlement against a real Postgres (the gate's own rules have
/// unit tests in `entitlement.rs`; these prove the rows behind it).
///
/// Not part of a plain `cargo test`: it needs an empty local database.
///
/// ```text
/// KHAYNJO_TEST_DATABASE_URL=postgres://… cargo test -- --ignored pg_
/// ```
#[cfg(test)]
mod pg_tests {
    use super::*;
    use crate::entitlement::{
        MSG_ENDED, MSG_NO_ENTITLEMENT, MSG_NO_LIVE_SYNC, MSG_RETRIEVE_ONLY, SyncGate, SyncOp,
    };
    use chrono::Duration;

    async fn pool() -> PgPool {
        let url = std::env::var("KHAYNJO_TEST_DATABASE_URL")
            .expect("set KHAYNJO_TEST_DATABASE_URL to an empty local Postgres database");
        connect_and_migrate(&url).await.expect("connect + migrate")
    }

    /// Going back to an older cloud: the database already holds a migration
    /// this build does not know, and the start still succeeds.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_starts_on_a_database_with_newer_migrations() {
        let url = std::env::var("KHAYNJO_TEST_DATABASE_URL").unwrap();
        let pool = pool().await;
        let future = migrator().iter().map(|m| m.version).max().unwrap() + 1000;
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES ($1, 'from a newer cloud', true, '\\x00'::bytea, 0)",
        )
        .bind(future)
        .execute(&pool)
        .await
        .unwrap();
        let again = connect_and_migrate(&url).await;
        sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
            .bind(future)
            .execute(&pool)
            .await
            .unwrap();
        again.expect("an older cloud starts on a newer database");
    }

    async fn account(pool: &PgPool) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO accounts (account_id, firebase_uid, username, auth_issuer) VALUES ($1, $2, $3, 'test')",
        )
        .bind(id)
        .bind(format!("uid-{id}"))
        .bind(format!("user-{id}"))
        .execute(pool)
        .await
        .unwrap();
        id
    }

    async fn book(pool: &PgPool, account_id: Uuid) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO books (books_id, account_id, display_name) VALUES ($1, $2, 'shop')")
            .bind(id)
            .bind(account_id)
            .execute(pool)
            .await
            .unwrap();
        id
    }

    async fn entitle(
        pool: &PgPool,
        books_id: Uuid,
        account_id: Uuid,
        plan: &str,
        ends_at: DateTime<Utc>,
    ) -> Result<(), ShopWriteError> {
        let mut conn = pool.acquire().await?;
        upsert_shop_entitlement(
            &mut conn,
            books_id,
            account_id,
            plan,
            "mock",
            None,
            None,
            Utc::now(),
            ends_at,
            Some(10),
            Some(2.5),
            plan == "support_only",
            None,
        )
        .await
    }

    /// A new person's first sign-in reads the account and its shops side by
    /// side (the website): two `ensure_account` for the same uid at once give
    /// one account, not a unique-key error for the second request.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_two_first_requests_at_once_make_one_account() {
        let pool = pool().await;
        let uid = format!("race-{}", Uuid::new_v4());
        let claims = FirebaseClaims {
            uid: uid.clone(),
            email: Some(format!("{uid}@example.com")),
            phone: None,
            name: None,
            email_verified: true,
            auth_time: None,
        };
        let go = || ensure_account(&pool, "khaynjo", "test", &claims);
        let (a, b, c, d) = tokio::join!(go(), go(), go(), go());
        let accounts: Vec<Account> = [a, b, c, d]
            .into_iter()
            .map(|r| r.expect("every request gets the account"))
            .collect();
        assert!(accounts.iter().all(|a| a.account_id == accounts[0].account_id));
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE firebase_uid = $1")
            .bind(&uid)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(rows, 1);
        let subs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM subscriptions WHERE account_id = $1")
            .bind(accounts[0].account_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(subs, 1);
    }

    /// "Destroy this shop's cloud copy" empties the diary. It used to delete the
    /// shop's row as well, and the paid entitlement went with it (ON DELETE
    /// CASCADE): a shop with 300 paid days left answered "no live cloud
    /// entitlement" afterwards, and its id was free for another account.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_destroying_the_cloud_copy_keeps_the_shop_and_its_paid_term() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        entitle(&pool, shop, owner, "live_cloud", Utc::now() + Duration::days(300))
            .await
            .unwrap();
        let device = Uuid::new_v4();
        sqlx::query("INSERT INTO devices (device_id, account_id, books_id) VALUES ($1, $2, $3)")
            .bind(device)
            .bind(owner)
            .bind(shop)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO book_events (event_id, books_id, device_id, event_type, payload_json) VALUES ($1, $2, $3, 'sale.finalize', '{}'::jsonb)",
        )
        .bind(Uuid::new_v4())
        .bind(shop)
        .bind(device)
        .execute(&pool)
        .await
        .unwrap();

        assert!(destroy_book_copy(&pool, shop).await.unwrap(), "the destroy did not get its turn");

        for table in ["book_events", "devices", "writer_leases", "event_quarantine"] {
            let left: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE books_id = $1"))
                .bind(shop)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(left, 0, "{table} still holds rows of the destroyed copy");
        }
        assert_eq!(book_owner(&pool, shop).await.unwrap(), Some(owner), "the shop is still this account's");
        assert_eq!(
            sync_decision(&pool, shop, SyncOp::Push).await.unwrap(),
            SyncGate::Allow,
            "the paid term went with the diary"
        );
    }

    async fn device(pool: &PgPool, account_id: Uuid, books_id: Uuid) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO devices (device_id, account_id, books_id) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(account_id)
            .bind(books_id)
            .execute(pool)
            .await
            .unwrap();
        id
    }

    /// One device uploads at a time. A device that never registered used to
    /// break the lease insert (a 500 with the database's own words); and the
    /// lease was read, then written, so two devices asking at the same moment
    /// could both be told "yours".
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_the_writer_lease_goes_to_exactly_one_device() {
        let pool = pool().await;
        let owner = account(&pool).await;

        // Never registered: a plain answer, not a database error.
        let shop = book(&pool, owner).await;
        assert_eq!(
            take_lease(&pool, shop, Uuid::new_v4(), false, 90).await.unwrap(),
            LeaseTake::DeviceNotRegistered
        );

        // Held, renewed by the holder, refused to another, then stolen.
        let till = device(&pool, owner, shop).await;
        let other = device(&pool, owner, shop).await;
        assert!(matches!(
            take_lease(&pool, shop, till, false, 90).await.unwrap(),
            LeaseTake::Held { stolen: false, .. }
        ));
        assert!(matches!(
            take_lease(&pool, shop, till, false, 90).await.unwrap(),
            LeaseTake::Held { stolen: false, .. }
        ));
        match take_lease(&pool, shop, other, false, 90).await.unwrap() {
            LeaseTake::HeldByOther { holder, .. } => assert_eq!(holder, till),
            got => panic!("the second device was given the lease: {got:?}"),
        }
        assert!(matches!(
            take_lease(&pool, shop, other, true, 90).await.unwrap(),
            LeaseTake::Held { stolen: true, .. }
        ));

        // An expired lease is free: taking it is not a steal.
        sqlx::query("UPDATE writer_leases SET expires_at = now() - interval '1 second' WHERE books_id = $1")
            .bind(shop)
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            take_lease(&pool, shop, till, false, 90).await.unwrap(),
            LeaseTake::Held { stolen: false, .. }
        ));

        // Two devices ask at the same moment, many times over: one winner each time.
        for _ in 0..40 {
            let shop = book(&pool, owner).await;
            let a = device(&pool, owner, shop).await;
            let b = device(&pool, owner, shop).await;
            let (ra, rb) = tokio::join!(
                take_lease(&pool, shop, a, false, 90),
                take_lease(&pool, shop, b, false, 90)
            );
            let held = [ra.unwrap(), rb.unwrap()]
                .iter()
                .filter(|r| matches!(r, LeaseTake::Held { .. }))
                .count();
            assert_eq!(held, 1, "two devices asked at once and {held} hold the lease");
        }
    }

    /// A checkout row as `start_checkout` leaves it (mock provider).
    async fn checkout(pool: &PgPool, account_id: Uuid, plan: &str, books_id: Option<Uuid>) -> Uuid {
        let id = Uuid::new_v4();
        let live = plan == "live_cloud";
        insert_checkout(
            pool,
            id,
            account_id,
            plan,
            "mock",
            &format!("mock_{id}"),
            "http://127.0.0.1/none",
            &CheckoutConfig {
                quota_gb: live.then_some(10),
                speed_mbps: live.then_some(2.5),
                price_inr_paise: if live { 1_000_005 } else { 300_000 },
                support_credit_paise: 0,
            },
            books_id,
        )
        .await
        .unwrap();
        id
    }

    /// A payment of the (mock) checkout arrives as `event_id`. The account
    /// and plan are what the test expects that checkout to be: activation
    /// takes both from the checkout's row.
    async fn activate(
        pool: &PgPool,
        account_id: Uuid,
        plan: &str,
        checkout_id: Uuid,
        event_id: &str,
    ) -> Result<crate::billing::Activation, crate::billing::BillingError> {
        let row = checkout_by_id(pool, checkout_id).await.unwrap().expect("the test's checkout");
        assert_eq!((row.account_id, row.plan_id.as_str()), (account_id, plan), "the test names another checkout");
        crate::billing::activate_subscription(
            pool,
            crate::billing::Provider::Mock,
            checkout_id,
            None,
            event_id,
            serde_json::json!({ "checkout_id": checkout_id }),
        )
        .await
    }

    /// One payment reaches the service several times: the confirm call, and a
    /// webhook for each of three event types — four different event ids for
    /// one checkout. Each used to activate again and move the year's dates.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_checkout_activates_once_whatever_arrives_for_it() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let paid = checkout(&pool, owner, "live_cloud", Some(shop)).await;

        let first_call = activate(&pool, owner, "live_cloud", paid, &format!("confirm.{paid}")).await.unwrap();
        assert_eq!(first_call, crate::billing::Activation::Activated);
        let first = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert_eq!(first.plan_id, "live_cloud");

        for event in ["transaction.completed", "subscription.created", "subscription.activated", "confirm"] {
            let again = activate(&pool, owner, "live_cloud", paid, &format!("{event}.{paid}")).await.unwrap();
            assert_eq!(again, crate::billing::Activation::AlreadyActive, "{event}: only the first call may say it activated (it sends the mail)");
        }
        let after = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert_eq!(after.started_at, first.started_at, "a second event for the same checkout moved the start");
        assert_eq!(after.ends_at, first.ends_at, "a second event for the same checkout moved the end");
    }

    /// A checkout made earlier and paid (or reported) later must not replace
    /// what the shop bought since: support-only arriving after live cloud
    /// used to turn the shop's row into support-only — sync refused, year paid.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_an_older_checkout_never_replaces_a_newer_entitlement() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let older = checkout(&pool, owner, "support_only", Some(shop)).await;
        let newer = checkout(&pool, owner, "live_cloud", Some(shop)).await;

        activate(&pool, owner, "live_cloud", newer, &format!("pay.{newer}")).await.unwrap();
        assert_eq!(sync_decision(&pool, shop, SyncOp::Push).await.unwrap(), SyncGate::Allow);

        let late = activate(&pool, owner, "support_only", older, &format!("pay.{older}")).await.unwrap();
        assert_eq!(late, crate::billing::Activation::SupersededNow);
        let row = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert_eq!(row.plan_id, "live_cloud", "the older checkout replaced the newer entitlement");
        assert_eq!(sync_decision(&pool, shop, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        // The late payment is on record as superseded — a payment that changed
        // nothing, for a person to credit or refund. It was "completed", like
        // an applied one: after log rotation nothing said a refund was owed.
        assert_eq!(checkout_by_id(&pool, older).await.unwrap().unwrap().status, "superseded");

        // Reported again (another event, or the same one): superseded again,
        // and nothing is written. (The events counted are this checkout's —
        // every event id here ends with its id — so a test running beside
        // this one cannot change the count.)
        let snapshot = |pool: PgPool| async move {
            sqlx::query_as::<_, (String, Option<DateTime<Utc>>, i64)>(
                "SELECT status, completed_at, (SELECT count(*) FROM billing_events WHERE event_id LIKE '%' || $1::text) FROM billing_checkouts WHERE checkout_id = $1",
            )
            .bind(older)
            .fetch_one(&pool)
            .await
            .unwrap()
        };
        let before = snapshot(pool.clone()).await;
        for event in [format!("pay.{older}"), format!("transaction.completed.{older}")] {
            let again = activate(&pool, owner, "support_only", older, &event).await.unwrap();
            assert_eq!(again, crate::billing::Activation::Superseded, "{event}");
            assert_eq!(snapshot(pool.clone()).await, before, "{event}: a repeat for a superseded checkout wrote something");
        }

        // A checkout made after the current term began does replace it (a renewal).
        let renewal = checkout(&pool, owner, "live_cloud", Some(shop)).await;
        activate(&pool, owner, "live_cloud", renewal, &format!("pay.{renewal}")).await.unwrap();
        let renewed = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert!(renewed.started_at > row.started_at, "a newer checkout did not take effect");
    }

    /// The payment event and the entitlement are written together or not at
    /// all. A failure after the event row was in used to block that payment
    /// for good: every retry met "seen but not processed yet".
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_failed_activation_leaves_nothing_and_a_retry_works() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let paid = checkout(&pool, owner, "live_cloud", Some(shop)).await;
        let event = format!("pay.{paid}");

        // Make the shop write fail for this shop only.
        let tag = shop.simple().to_string();
        sqlx::query(&format!(
            "CREATE FUNCTION fail_{tag}() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'disk full'; END $$ LANGUAGE plpgsql"
        ))
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(&format!(
            "CREATE TRIGGER fail_{tag} BEFORE INSERT ON shop_entitlements FOR EACH ROW WHEN (NEW.books_id = '{shop}') EXECUTE FUNCTION fail_{tag}()"
        ))
        .execute(&pool)
        .await
        .unwrap();

        assert!(activate(&pool, owner, "live_cloud", paid, &event).await.is_err());
        let seen: i64 = sqlx::query_scalar("SELECT count(*) FROM billing_events WHERE event_id = $1")
            .bind(&event)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(seen, 0, "the event stayed on record although nothing was activated");
        assert_eq!(checkout_by_id(&pool, paid).await.unwrap().unwrap().status, "pending");
        assert!(shop_entitlement_for(&pool, shop).await.unwrap().is_none());

        sqlx::query(&format!("DROP TRIGGER fail_{tag} ON shop_entitlements")).execute(&pool).await.unwrap();
        sqlx::query(&format!("DROP FUNCTION fail_{tag}()")).execute(&pool).await.unwrap();

        let retried = activate(&pool, owner, "live_cloud", paid, &event).await.expect("the retry of the same event");
        assert_eq!(retried, crate::billing::Activation::Activated);
        assert_eq!(sync_decision(&pool, shop, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        assert_eq!(checkout_by_id(&pool, paid).await.unwrap().unwrap().status, "completed");
    }

    async fn push_event(pool: &PgPool, books_id: Uuid, device_id: Uuid, event_id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO book_events (event_id, books_id, device_id, event_type, payload_json) VALUES ($1, $2, $3, 'sale.finalize', '{\"n\":1}'::jsonb)",
        )
        .bind(event_id)
        .bind(books_id)
        .bind(device_id)
        .execute(pool)
        .await
        .map(|_| ())
    }

    /// A copied shop (new books id, same outbox ids) pushes events its
    /// original pushed too. The event id was unique across ALL shops and the
    /// "seen before?" lookup did not name the shop: the copy was told
    /// "duplicate", marked its rows as sent, and its cloud diary never had them.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_two_shops_can_hold_the_same_event_id() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let original = book(&pool, owner).await;
        let copy = book(&pool, owner).await;
        let till = Uuid::new_v4();
        for shop in [original, copy] {
            assert_eq!(
                register_device(&pool, owner, shop, till, None).await.unwrap(),
                DeviceRegistration::Registered
            );
        }
        let event = Uuid::new_v4();
        push_event(&pool, original, till, event).await.unwrap();
        assert!(event_payload(&pool, original, event).await.unwrap().is_some());
        assert!(
            event_payload(&pool, copy, event).await.unwrap().is_none(),
            "the copy was told it already holds an event only the original has"
        );
        push_event(&pool, copy, till, event)
            .await
            .expect("the copy keeps its own row for the same event id");
        // Within one shop the id is still unique (a retry is a duplicate).
        assert!(push_event(&pool, copy, till, event).await.is_err());
    }

    /// A copied books file carries its device id to the copy. There was one
    /// device row per device id, re-pointed at whichever shop registered
    /// last: the first shop's lease then pointed at a row that said "the
    /// other shop", and destroying the copy's cloud data failed on it.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_device_id_on_two_shops_is_registered_for_each() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let original = book(&pool, owner).await;
        let copy = book(&pool, owner).await;
        let till = Uuid::new_v4();
        register_device(&pool, owner, original, till, Some("Counter")).await.unwrap();
        assert!(matches!(
            take_lease(&pool, original, till, false, 90).await.unwrap(),
            LeaseTake::Held { .. }
        ));
        register_device(&pool, owner, copy, till, None).await.unwrap();

        let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM devices WHERE device_id = $1")
            .bind(till)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(rows, 2, "one row per shop for the same device id");

        assert!(destroy_book_copy(&pool, copy).await.expect("destroying the copy's cloud data"));
        // The original keeps its device and its lease.
        assert!(matches!(
            take_lease(&pool, original, till, false, 90).await.unwrap(),
            LeaseTake::Held { .. }
        ));
        // And a device registered for one shop holds no lease on another.
        let third = book(&pool, owner).await;
        assert_eq!(
            take_lease(&pool, third, till, false, 90).await.unwrap(),
            LeaseTake::DeviceNotRegistered
        );

        // Another account presenting the same device id for its own shop
        // does not touch this account's row.
        let stranger = account(&pool).await;
        let theirs = book(&pool, stranger).await;
        register_device(&pool, stranger, theirs, till, Some("Theirs")).await.unwrap();
        let (acct, label): (Uuid, Option<String>) =
            sqlx::query_as("SELECT account_id, label FROM devices WHERE device_id = $1 AND books_id = $2")
                .bind(till)
                .bind(original)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(acct, owner);
        assert_eq!(label.as_deref(), Some("Counter"));
    }

    /// The shop's writer lease as it is stored: holder and end.
    async fn lease_row(pool: &PgPool, books_id: Uuid) -> Option<(Uuid, DateTime<Utc>)> {
        sqlx::query_as("SELECT device_id, expires_at FROM writer_leases WHERE books_id = $1")
            .bind(books_id)
            .fetch_optional(pool)
            .await
            .unwrap()
    }

    /// Move the end of the shop's lease to `secs` from now (negative: past).
    async fn lease_ends_in(pool: &PgPool, books_id: Uuid, secs: i64) {
        sqlx::query("UPDATE writer_leases SET expires_at = now() + make_interval(secs => $2) WHERE books_id = $1")
            .bind(books_id)
            .bind(secs as f64)
            .execute(pool)
            .await
            .unwrap();
    }

    /// Revoke a device for a shop, as a person does by hand (no route does).
    async fn revoke(pool: &PgPool, books_id: Uuid, device_id: Uuid) {
        sqlx::query("UPDATE devices SET revoked_at = now() WHERE books_id = $1 AND device_id = $2")
            .bind(books_id)
            .bind(device_id)
            .execute(pool)
            .await
            .unwrap();
    }

    /// A push ends by renewing the writer lease, and only as taking it
    /// would: this device holds it, or it has run out. It used to write the
    /// lease whatever it was: a device that stole the lease while another
    /// device's push ran lost it again when that push ended, and a lease its
    /// holder had just been given went to whichever push finished last.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_push_renews_only_a_lease_it_may_take() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let (pusher, other) = (device(&pool, owner, shop).await, device(&pool, owner, shop).await);

        // Another device's live lease (taken, or stolen, while the push ran) is left alone.
        assert!(matches!(
            take_lease(&pool, shop, other, false, 90).await.unwrap(),
            LeaseTake::Held { .. }
        ));
        let theirs = lease_row(&pool, shop).await;
        let renewed = renew_lease_after_push(&pool, shop, pusher, 90).await.unwrap();
        assert_eq!(lease_row(&pool, shop).await, theirs, "a push took the live lease of another device");
        assert_eq!(renewed, None, "the push says it holds a lease another device holds");

        // An expired lease is taken.
        lease_ends_in(&pool, shop, -1).await;
        let taken = renew_lease_after_push(&pool, shop, pusher, 90).await.unwrap();
        assert!(taken.is_some(), "a push did not take an expired lease");
        assert_eq!(lease_row(&pool, shop).await.map(|l| l.0), Some(pusher));

        // Its own lease is extended.
        lease_ends_in(&pool, shop, 5).await;
        let (_, before) = lease_row(&pool, shop).await.unwrap();
        let extended = renew_lease_after_push(&pool, shop, pusher, 90).await.unwrap().expect("its own lease");
        assert!(extended > before + Duration::seconds(60), "its own lease was not extended: {before} → {extended}");
        assert_eq!(lease_row(&pool, shop).await, Some((pusher, extended)));

        // No lease at all: the push takes it.
        let free = book(&pool, owner).await;
        let till = device(&pool, owner, free).await;
        assert!(renew_lease_after_push(&pool, free, till, 90).await.unwrap().is_some());
        assert_eq!(lease_row(&pool, free).await.map(|l| l.0), Some(till));
    }

    /// A revoked device writes nothing for its shop: it is refused the lease
    /// (as it is refused a push), and a lease it held when it was revoked
    /// stops counting — another device takes it without stealing, and so
    /// does that device's push. It used to be given the lease and keep it
    /// with `steal`, and every other device's push was refused.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_revoked_device_neither_takes_nor_keeps_the_lease() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let (gone, till) = (device(&pool, owner, shop).await, device(&pool, owner, shop).await);
        assert!(matches!(
            take_lease(&pool, shop, gone, false, 90).await.unwrap(),
            LeaseTake::Held { .. }
        ));
        revoke(&pool, shop, gone).await;

        for steal in [false, true] {
            assert_eq!(
                take_lease(&pool, shop, gone, steal, 90).await.unwrap(),
                LeaseTake::DeviceRevoked,
                "steal: {steal}"
            );
        }
        assert_eq!(renew_lease_after_push(&pool, shop, gone, 90).await.unwrap(), None);
        assert_eq!(lease_row(&pool, shop).await.map(|l| l.0), Some(gone));

        // Its lease no longer counts: another device takes it, and that is no steal.
        assert!(matches!(
            take_lease(&pool, shop, till, false, 90).await.unwrap(),
            LeaseTake::Held { stolen: false, .. }
        ));
        // Nor does it stop another device's push from renewing.
        sqlx::query("UPDATE writer_leases SET device_id = $2, expires_at = now() + interval '60 seconds' WHERE books_id = $1")
            .bind(shop)
            .bind(gone)
            .execute(&pool)
            .await
            .unwrap();
        assert!(renew_lease_after_push(&pool, shop, till, 90).await.unwrap().is_some());
        assert_eq!(lease_row(&pool, shop).await.map(|l| l.0), Some(till));

        // A free lease is not given to it either.
        sqlx::query("DELETE FROM writer_leases WHERE books_id = $1").bind(shop).execute(&pool).await.unwrap();
        assert_eq!(renew_lease_after_push(&pool, shop, gone, 90).await.unwrap(), None);
        assert_eq!(take_lease(&pool, shop, gone, false, 90).await.unwrap(), LeaseTake::DeviceRevoked);
        assert_eq!(lease_row(&pool, shop).await, None);
    }

    /// Destroying a shop's cloud copy forgets its devices, but not that one
    /// was revoked. The revoked device's row went with the rest, and the
    /// device registered again as if it were new.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_revoked_device_stays_revoked_after_a_destroy() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let (gone, till) = (device(&pool, owner, shop).await, device(&pool, owner, shop).await);
        assert!(matches!(
            take_lease(&pool, shop, till, false, 90).await.unwrap(),
            LeaseTake::Held { .. }
        ));
        revoke(&pool, shop, gone).await;

        assert!(destroy_book_copy(&pool, shop).await.unwrap(), "the destroy did not get its turn");

        assert_eq!(
            register_device(&pool, owner, shop, gone, None).await.unwrap(),
            DeviceRegistration::Revoked,
            "a revoked device registered again after the destroy"
        );
        let kept: Vec<Uuid> = sqlx::query_scalar("SELECT device_id FROM devices WHERE books_id = $1")
            .bind(shop)
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(kept, vec![gone], "only the revoked device's row is kept");
        assert_eq!(lease_row(&pool, shop).await, None);
        // The other device starts again as new.
        assert_eq!(
            register_device(&pool, owner, shop, till, None).await.unwrap(),
            DeviceRegistration::Registered
        );
        assert_eq!(take_lease(&pool, shop, gone, true, 90).await.unwrap(), LeaseTake::DeviceRevoked);
    }

    /// An account whose template is an unattached support-only year with
    /// 264 days left, and no shop entitlement yet: a live-cloud checkout for
    /// any of its shops may take that year's unused part.
    async fn account_with_support_year(pool: &PgPool) -> Uuid {
        let owner = signed_up(pool).await;
        sqlx::query(
            "UPDATE subscriptions SET plan_id = 'support_only', status = 'active', started_at = now() - interval '100 days', ends_at = now() + interval '265 days', support_included = TRUE WHERE account_id = $1",
        )
        .bind(owner)
        .execute(pool)
        .await
        .unwrap();
        owner
    }

    /// A support-only year takes nothing off a live-cloud price since
    /// 2026-12-15: `pricing::support_credit_paise` is 0 (floor and support
    /// are folded into the unit rates — docs/CLOUD_PLANS.md). Until then the
    /// unused part was credited, and this test held that the credit was
    /// promised to one pending checkout only. Whatever support year the
    /// account or the shop still has, every checkout is the list price and
    /// names no credit source: the first, a second shop's, a retry, one after
    /// a failed checkout, and one beside a credited checkout an older build
    /// left pending.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_support_year_takes_nothing_off_live_cloud() {
        let pool = pool().await;
        let list = crate::pricing::min_live_total_paise();
        let reserve = |owner: Uuid, shop: Uuid| {
            let pool = pool.clone();
            async move {
                let id = Uuid::new_v4();
                let got = reserve_checkout(&pool, id, owner, "live_cloud", "mock", Some(10), Some(2.5), list, Some(shop))
                    .await
                    .unwrap();
                let source: Option<String> =
                    sqlx::query_scalar("SELECT support_credit_source FROM billing_checkouts WHERE checkout_id = $1")
                        .bind(id)
                        .fetch_one(&pool)
                        .await
                        .unwrap();
                assert_eq!(source, None, "the checkout names a credit source: {got:?}");
                (id, got)
            }
        };
        // The account's unattached support year (its template row).
        let owner = account_with_support_year(&pool).await;
        let (shop_a, shop_b) = (book(&pool, owner).await, book(&pool, owner).await);
        let (first_a, got_a) = reserve(owner, shop_a).await;
        assert_eq!(got_a, (list, 0), "the account's support year was credited");
        let (_, got_b) = reserve(owner, shop_b).await;
        assert_eq!(got_b, (list, 0), "a second shop's checkout was credited");
        // Asking again for the same shop is a retry: the older attempt is
        // closed and the new one is the list price too.
        let (_, again_a) = reserve(owner, shop_a).await;
        assert_eq!(again_a, (list, 0));
        assert_eq!(checkout_by_id(&pool, first_a).await.unwrap().unwrap().status, "expired");

        // A shop's own support year, and a checkout after a failed one.
        let other = signed_up(&pool).await;
        let theirs = book(&pool, other).await;
        entitle(&pool, theirs, other, "support_only", Utc::now() + Duration::days(200)).await.unwrap();
        let (failed, got) = reserve(other, theirs).await;
        assert_eq!(got, (list, 0), "the shop's own support year was credited");
        fail_checkout(&pool, failed).await.unwrap();
        let (_, got) = reserve(other, theirs).await;
        assert_eq!(got, (list, 0), "after a failed checkout: {got:?}");

        // Beside a credited checkout an older build left pending (made before
        // migration 0011 kept the credit's source).
        let third = account_with_support_year(&pool).await;
        let (old_shop, new_shop) = (book(&pool, third).await, book(&pool, third).await);
        let before_0011 = CheckoutConfig {
            quota_gb: Some(10),
            speed_mbps: Some(2.5),
            price_inr_paise: 700_000,
            support_credit_paise: 200_000,
        };
        insert_checkout(&pool, Uuid::new_v4(), third, "live_cloud", "mock", "", "", &before_0011, Some(old_shop))
            .await
            .unwrap();
        let (_, got) = reserve(third, new_shop).await;
        assert_eq!(got, (list, 0));
    }

    /// An account as the service makes it: its template row comes with it.
    async fn signed_up(pool: &PgPool) -> Uuid {
        let id = account(pool).await;
        sqlx::query("INSERT INTO subscriptions (account_id, plan_id, status) VALUES ($1, 'free', 'active')")
            .bind(id)
            .execute(pool)
            .await
            .unwrap();
        id
    }

    fn signed_in(account_id: Uuid) -> Account {
        Account {
            account_id,
            username: format!("user-{account_id}"),
            email: None,
            phone: None,
            display_name: None,
            email_verified_hint: false,
            house: false,
        }
    }

    /// `POST /v1/billing/checkout` as the route calls it: mock provider.
    async fn start(
        pool: &PgPool,
        account_id: Uuid,
        plan: &str,
        books_id: Option<Uuid>,
    ) -> crate::billing::CheckoutResponse {
        let cfg = crate::billing::BillingConfig::from_env_map([
            ("BILLING_ENABLED", "1"),
            ("BILLING_MODE", "sandbox"),
            ("BILLING_ALLOW_MOCK", "1"),
        ]);
        let req = crate::billing::CheckoutRequest {
            plan_id: plan.into(),
            quota_gb: None,
            speed_mbps: None,
            books_id: books_id.map(|b| b.to_string()),
            agent_id: None,
            purchase_role: None,
        };
        crate::billing::start_checkout(pool, &cfg, &signed_in(account_id), &req, crate::billing::Provider::Mock)
            .await
            .unwrap()
    }

    /// A Paddle checkout for 10 GB / 2.5 Mbps (₹9,000) as `start_checkout`
    /// leaves it once Paddle answered with transaction `txn` — written
    /// through the service's own functions; Paddle is never asked.
    async fn paddle_checkout(pool: &PgPool, account_id: Uuid, books_id: Uuid, txn: &str) -> Uuid {
        let id = Uuid::new_v4();
        let got = reserve_checkout(pool, id, account_id, "live_cloud", "paddle", Some(10), Some(2.5), 1_000_005, Some(books_id))
            .await
            .unwrap();
        assert_eq!(got, (1_000_005, 0), "a checkout with no support year to credit");
        finish_checkout_start(pool, id, txn, "https://sandbox-checkout.example/none").await.unwrap();
        id
    }

    /// The session `conn` is (for `until_blocked_by`).
    async fn backend_pid(conn: &mut sqlx::PgConnection) -> i32 {
        sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(conn).await.unwrap()
    }

    /// Waits until a session waits for a lock that session `holder` holds
    /// (`pg_blocking_pids`). Any session waiting for any lock used to do: a
    /// test running beside this one could end the wait before this test's
    /// own session waited, and the checks after it then tested nothing.
    async fn until_blocked_by(pool: &PgPool, holder: i32) {
        for _ in 0..200 {
            let waiting: i64 =
                sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))")
                    .bind(holder)
                    .fetch_one(pool)
                    .await
                    .unwrap();
            if waiting > 0 {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("no session waited for a lock of session {holder} within 5 seconds");
    }

    /// Confirm after Paddle was asked — the transaction is made up here, so
    /// nothing reaches Paddle. It used to activate whatever the transaction's
    /// custom_data named: any completed payment of the seller account (the
    /// buyer writes custom_data in Paddle.js) chose its plan, shop, size and
    /// price.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_confirm_activates_the_checkout_as_it_was_made() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let (shop, other) = (book(&pool, owner).await, book(&pool, owner).await);
        let txn = format!("txn_01{}", Uuid::new_v4().simple());
        let made = paddle_checkout(&pool, owner, shop, &txn).await;
        let lies = serde_json::json!({
            "account_id": owner, "plan_id": "support_only", "books_id": other,
            "quota_gb": 1_000_000, "speed_mbps": 100_000.0, "price_inr_paise": 100, "product": "khaynjo"
        });
        let paddle_says = |status: &str| {
            serde_json::json!({ "id": txn, "status": status, "subscription_id": "sub_01made", "custom_data": lies, "currency_code": "INR", "details": { "totals": { "subtotal": "1000005", "discount": "0", "tax": "180001" } } })
        };
        let me = signed_in(owner);

        // Not paid yet: refused, nothing written.
        let err = crate::billing::confirm_fetched_transaction(&pool, &me, &txn, &paddle_says("ready"))
            .await
            .expect_err("an unpaid transaction was activated");
        assert_eq!(err.code(), "payment_not_completed");
        assert!(shop_entitlement_for(&pool, shop).await.unwrap().is_none());

        // Paid: the shop is entitled to what was ordered, whatever custom_data says.
        let (plan, ends, outcome) =
            crate::billing::confirm_fetched_transaction(&pool, &me, &txn, &paddle_says("completed"))
                .await
                .unwrap();
        assert_eq!((plan.as_str(), outcome), ("live_cloud", crate::billing::Activation::Activated));
        let row = shop_entitlement_for(&pool, shop).await.unwrap().expect("the shop the checkout was for");
        assert_eq!((row.plan_id.as_str(), row.quota_gb, row.speed_mbps), ("live_cloud", Some(10), Some(2.5)));
        assert_eq!(ends, row.ends_at.map(|t| t.to_rfc3339()));
        let price: Option<i64> =
            sqlx::query_scalar("SELECT configured_price_inr_paise FROM shop_entitlements WHERE books_id = $1")
                .bind(shop)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(price, Some(1_000_005), "the price is the checkout's");
        assert!(shop_entitlement_for(&pool, other).await.unwrap().is_none(), "custom_data chose the shop");
        assert_eq!(checkout_by_id(&pool, made).await.unwrap().unwrap().status, "completed");

        // Another account cannot confirm it.
        let stranger = signed_up(&pool).await;
        let err = crate::billing::confirm_fetched_transaction(&pool, &signed_in(stranger), &txn, &paddle_says("completed"))
            .await
            .expect_err("another account confirmed this transaction");
        assert_eq!((err.status().as_u16(), err.code()), (403, "transaction_other_account"));
    }

    /// A Paddle payment pays its checkout only in full and in INR. Paddle's
    /// amount was never compared: a payment in another currency, a discount
    /// code, or any lower amount activated the year it was made for.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_payment_short_of_its_checkout_pays_nothing() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let me = signed_in(owner);
        let paid = |txn: &str, currency: &str, subtotal: &str, discount: &str| {
            serde_json::json!({
                "id": txn, "status": "completed", "currency_code": currency,
                "details": { "totals": { "subtotal": subtotal, "discount": discount } }
            })
        };
        for (what, currency, subtotal, discount) in [
            ("another currency", "USD", "1000005", "0"),
            ("a discount", "INR", "1000005", "500000"),
            ("a lower amount", "INR", "1000004", "0"),
        ] {
            let shop = book(&pool, owner).await;
            let txn = format!("txn_01{}", Uuid::new_v4().simple());
            let made = paddle_checkout(&pool, owner, shop, &txn).await;
            let (_, _, outcome) =
                crate::billing::confirm_fetched_transaction(&pool, &me, &txn, &paid(&txn, currency, subtotal, discount))
                    .await
                    .unwrap();
            assert_eq!(outcome, crate::billing::Activation::SupersededNow, "{what}");
            assert!(shop_entitlement_for(&pool, shop).await.unwrap().is_none(), "{what} entitled the shop");
            assert_eq!(checkout_by_id(&pool, made).await.unwrap().unwrap().status, "superseded", "{what}");
        }
        // The full price in INR pays.
        let shop = book(&pool, owner).await;
        let txn = format!("txn_01{}", Uuid::new_v4().simple());
        paddle_checkout(&pool, owner, shop, &txn).await;
        let (_, _, outcome) = crate::billing::confirm_fetched_transaction(&pool, &me, &txn, &paid(&txn, "INR", "1000005", "0"))
            .await
            .unwrap();
        assert_eq!(outcome, crate::billing::Activation::Activated);
    }

    /// A year bought while the shop's year still runs starts where that year
    /// ends (owner's decision 7, 2026-12-20), with the new size at once. It
    /// used to restart the year on the day of payment: the days already paid
    /// for were lost. A year bought after the term ended starts that day.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_buying_again_keeps_the_days_already_paid_for() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let me = signed_in(owner);
        let shop = book(&pool, owner).await;
        let pay = |txn: String| {
            let me = me.clone();
            let pool = pool.clone();
            async move {
                let data = serde_json::json!({
                    "id": txn, "status": "completed", "currency_code": "INR",
                    "details": { "totals": { "subtotal": "1000005", "discount": "0" } }
                });
                crate::billing::confirm_fetched_transaction(&pool, &me, &txn, &data).await.unwrap()
            }
        };
        let first = format!("txn_01{}", Uuid::new_v4().simple());
        paddle_checkout(&pool, owner, shop, &first).await;
        pay(first).await;
        // 100 days of the first year are left.
        let end = Utc::now() + Duration::days(100);
        sqlx::query("UPDATE shop_entitlements SET ends_at = $2 WHERE books_id = $1")
            .bind(shop)
            .bind(end)
            .execute(&pool)
            .await
            .unwrap();

        let second = format!("txn_01{}", Uuid::new_v4().simple());
        paddle_checkout(&pool, owner, shop, &second).await;
        let (_, ends, outcome) = pay(second).await;
        assert_eq!(outcome, crate::billing::Activation::Activated);
        let row = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        let new_end = row.ends_at.unwrap();
        assert!(
            (new_end - (end + Duration::days(365))).num_seconds().abs() < 2,
            "the second year did not start at the first one's end: {new_end} vs {end} + 365 days"
        );
        assert_eq!(ends, Some(new_end.to_rfc3339()), "confirm answered another end than the shop's");

        // Ended (past its term): the next year starts on the day of payment.
        sqlx::query("UPDATE shop_entitlements SET ends_at = $2 WHERE books_id = $1")
            .bind(shop)
            .bind(Utc::now() - Duration::days(3))
            .execute(&pool)
            .await
            .unwrap();
        let third = format!("txn_01{}", Uuid::new_v4().simple());
        paddle_checkout(&pool, owner, shop, &third).await;
        pay(third).await;
        let after = shop_entitlement_for(&pool, shop).await.unwrap().unwrap().ends_at.unwrap();
        assert!(
            (after - (Utc::now() + Duration::days(365))).num_seconds().abs() < 5,
            "a year bought after the term ended did not start today: {after}"
        );
    }

    /// Support only bought for a shop after live cloud, both unpaid, both
    /// paid in that order: the support-only payment was "newer" and replaced
    /// the live-cloud year (sync refused, the year paid for). Support only
    /// is not sold since 2026-12-15; a checkout of it made before then can
    /// still be paid, and its payment must be recorded — activated or
    /// superseded — not refused (it was refused as an unknown offer from
    /// 2026-12-15 to 2026-12-17: money taken, nothing on record).
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_support_payment_never_replaces_live_cloud_in_force() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let shop = book(&pool, owner).await;
        let live = checkout(&pool, owner, "live_cloud", Some(shop)).await;
        let support = checkout(&pool, owner, "support_only", Some(shop)).await;
        let paid = activate(&pool, owner, "live_cloud", live, &format!("pay.{live}")).await.unwrap();
        assert_eq!(paid, crate::billing::Activation::Activated);
        let year = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();

        let late = activate(&pool, owner, "support_only", support, &format!("pay.{support}")).await.unwrap();
        assert_eq!(late, crate::billing::Activation::SupersededNow, "support only replaced live cloud in force");
        let row = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert_eq!((row.plan_id.as_str(), row.ends_at, row.quota_gb), ("live_cloud", year.ends_at, Some(10)));
        assert_eq!(sync_decision(&pool, shop, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        assert_eq!(checkout_by_id(&pool, support).await.unwrap().unwrap().status, "superseded");

        // In its month of grace live cloud is still in force.
        sqlx::query("UPDATE shop_entitlements SET ends_at = now() - interval '10 days' WHERE books_id = $1")
            .bind(shop)
            .execute(&pool)
            .await
            .unwrap();
        let in_grace = checkout(&pool, owner, "support_only", Some(shop)).await;
        let got = activate(&pool, owner, "support_only", in_grace, &format!("pay.{in_grace}")).await.unwrap();
        assert_eq!(got, crate::billing::Activation::SupersededNow, "support only replaced live cloud in its grace");
        assert_eq!(shop_entitlement_for(&pool, shop).await.unwrap().unwrap().plan_id, "live_cloud");

        // Once live cloud has ended, support only is what the shop has.
        sqlx::query("UPDATE shop_entitlements SET ends_at = now() - interval '70 days' WHERE books_id = $1")
            .bind(shop)
            .execute(&pool)
            .await
            .unwrap();
        let after = checkout(&pool, owner, "support_only", Some(shop)).await;
        let got = activate(&pool, owner, "support_only", after, &format!("pay.{after}")).await.unwrap();
        assert_eq!(got, crate::billing::Activation::Activated);
        assert_eq!(shop_entitlement_for(&pool, shop).await.unwrap().unwrap().plan_id, "support_only");
    }

    /// Support only bought for the account (no shop) writes the account's
    /// template only, and not when a newer checkout wrote it: such a payment
    /// wrote nothing, was marked completed and answered "activated" — so the
    /// "plan active" mail went out, and no line said a refund was owed.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_an_account_support_payment_that_writes_nothing_is_superseded() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let shop = book(&pool, owner).await;
        let support = checkout(&pool, owner, "support_only", None).await;
        let live = checkout(&pool, owner, "live_cloud", Some(shop)).await;
        activate(&pool, owner, "live_cloud", live, &format!("pay.{live}")).await.unwrap();
        let template = |pool: PgPool| async move {
            sqlx::query_as::<_, (String, Option<Uuid>, Option<DateTime<Utc>>)>(
                "SELECT plan_id, last_checkout_id, ends_at FROM subscriptions WHERE account_id = $1",
            )
            .bind(owner)
            .fetch_one(&pool)
            .await
            .unwrap()
        };
        let before = template(pool.clone()).await;
        assert_eq!((before.0.as_str(), before.1), ("live_cloud", Some(live)));

        let late = activate(&pool, owner, "support_only", support, &format!("pay.{support}")).await.unwrap();
        assert_eq!(late, crate::billing::Activation::SupersededNow, "a payment that wrote nothing said it activated");
        assert_eq!(template(pool.clone()).await, before);
        assert_eq!(shop_entitlement_for(&pool, shop).await.unwrap().unwrap().plan_id, "live_cloud");
        assert_eq!(checkout_by_id(&pool, support).await.unwrap().unwrap().status, "superseded");
    }

    /// Support only for the account (no shop) is refused at checkout — not
    /// sold since 2026-12-15 (before then: while the account's plan had
    /// support in force) — and the payment of one made before that changes
    /// nothing while live cloud or support only is in force. It answered "activated": the account's
    /// live-cloud template became support only and the plan mail went out,
    /// with no line saying a refund was owed.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_account_support_never_replaces_a_plan_that_has_support() {
        use crate::billing::Activation::{Activated, SupersededNow as Superseded};
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let shop = book(&pool, owner).await;
        let live = checkout(&pool, owner, "live_cloud", Some(shop)).await;
        // Made while the account had nothing, so checkout allowed it.
        let support = checkout(&pool, owner, "support_only", None).await;
        assert_eq!(activate(&pool, owner, "live_cloud", live, &format!("pay.{live}")).await.unwrap(), Activated);
        let template = |pool: PgPool| async move {
            sqlx::query_as::<_, (String, Option<Uuid>, Option<DateTime<Utc>>)>(
                "SELECT plan_id, last_checkout_id, ends_at FROM subscriptions WHERE account_id = $1",
            )
            .bind(owner)
            .fetch_one(&pool)
            .await
            .unwrap()
        };
        let year = template(pool.clone()).await;
        assert_eq!((year.0.as_str(), year.1), ("live_cloud", Some(live)));
        let move_end = |days: i64| {
            let pool = pool.clone();
            async move {
                sqlx::query("UPDATE subscriptions SET ends_at = now() - make_interval(days => $2) WHERE account_id = $1")
                    .bind(owner)
                    .bind(days as i32)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
        };

        // A new one is refused now: support only is not sold any more…
        let cfg = crate::billing::BillingConfig::from_env_map([
            ("BILLING_ENABLED", "1"),
            ("BILLING_MODE", "sandbox"),
            ("BILLING_ALLOW_MOCK", "1"),
        ]);
        let req = crate::billing::CheckoutRequest {
            plan_id: "support_only".into(),
            quota_gb: None,
            speed_mbps: None,
            books_id: None,
            agent_id: None,
            purchase_role: None,
        };
        let no = crate::billing::start_checkout(&pool, &cfg, &signed_in(owner), &req, crate::billing::Provider::Mock)
            .await
            .expect_err("account-wide support was sold");
        assert_eq!(no.code(), "unknown_offer");
        // …and the payment of the one made before changes nothing.
        let late = activate(&pool, owner, "support_only", support, &format!("pay.{support}")).await.unwrap();
        assert_eq!(late, Superseded, "account-wide support replaced the account's live cloud");
        assert_eq!(template(pool.clone()).await, year);
        assert_eq!(checkout_by_id(&pool, support).await.unwrap().unwrap().status, "superseded");
        assert_eq!(shop_entitlement_for(&pool, shop).await.unwrap().unwrap().plan_id, "live_cloud");

        // In its month of grace live cloud still includes support.
        move_end(10).await;
        let in_grace = checkout(&pool, owner, "support_only", None).await;
        let got = activate(&pool, owner, "support_only", in_grace, &format!("pay.{in_grace}")).await.unwrap();
        assert_eq!(got, Superseded, "account-wide support replaced live cloud in its grace");
        assert_eq!(template(pool.clone()).await.1, Some(live));

        // Once live cloud has ended (its retrieve month), support only is what the account has.
        move_end(45).await;
        let after = checkout(&pool, owner, "support_only", None).await;
        let got = activate(&pool, owner, "support_only", after, &format!("pay.{after}")).await.unwrap();
        assert_eq!(got, Activated);
        let now_support = template(pool.clone()).await;
        assert_eq!((now_support.0.as_str(), now_support.1), ("support_only", Some(after)));

        // While that support year runs, another one paid changes nothing.
        let again = checkout(&pool, owner, "support_only", None).await;
        let got = activate(&pool, owner, "support_only", again, &format!("pay.{again}")).await.unwrap();
        assert_eq!(got, Superseded, "a second account-wide support year replaced the first");
        assert_eq!(template(pool.clone()).await, now_support);
    }

    /// Activation takes the account's template row first, as a checkout
    /// does. It used to lock the checkout and the shop and only then the
    /// account's row — while a checkout of the same account held that row and
    /// waited for the shop or that checkout: a deadlock, and one of the two
    /// failed with a 500.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_activation_locks_the_account_before_the_checkout_and_the_shop() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let shop = book(&pool, owner).await;
        let paid = checkout(&pool, owner, "live_cloud", Some(shop)).await;

        // A checkout of the same account is being reserved: it holds the account's row.
        let mut reserving = pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM subscriptions WHERE account_id = $1 FOR UPDATE")
            .bind(owner)
            .execute(&mut *reserving)
            .await
            .unwrap();
        let holder = backend_pid(&mut reserving).await;
        let activation = tokio::spawn({
            let pool = pool.clone();
            async move { activate(&pool, owner, "live_cloud", paid, &format!("pay.{paid}")).await }
        });
        until_blocked_by(&pool, holder).await;

        // The activation waits for the account's row holding neither the checkout nor the shop.
        for (what, sql, id) in [
            ("the checkout", "SELECT 1 FROM billing_checkouts WHERE checkout_id = $1 FOR UPDATE NOWAIT", paid),
            ("the shop", "SELECT 1 FROM books WHERE books_id = $1 FOR UPDATE NOWAIT", shop),
        ] {
            let mut probe = pool.begin().await.unwrap();
            let got = sqlx::query(sql).bind(id).execute(&mut *probe).await;
            probe.rollback().await.unwrap();
            assert!(got.is_ok(), "waiting for the account's row, the activation already held {what}: {got:?}");
        }
        reserving.commit().await.unwrap();
        assert_eq!(activation.await.unwrap().unwrap(), crate::billing::Activation::Activated);
    }

    /// The credit is decided under the account's lock. It was read before
    /// that: a checkout that read "the account's support year is unused"
    /// just before another shop's credited payment was activated kept the
    /// credit — one support year credited twice. Since 2026-12-15 a support
    /// year is credited nothing (`pricing::support_credit_paise`), so both
    /// checkouts are the list price; B's checkout still waits for A's
    /// activation, the order any credit would be decided in.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_the_credit_is_decided_under_the_accounts_lock() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        // An unattached support-only year on the account's template, no shop rows yet.
        sqlx::query(
            "UPDATE subscriptions SET plan_id = 'support_only', status = 'active', started_at = now() - interval '100 days', ends_at = now() + interval '265 days', support_included = TRUE WHERE account_id = $1",
        )
        .bind(owner)
        .execute(&pool)
        .await
        .unwrap();
        let (shop_a, shop_b) = (book(&pool, owner).await, book(&pool, owner).await);
        let a = start(&pool, owner, "live_cloud", Some(shop_a)).await;
        assert_eq!(
            (a.support_credit_paise, a.price_inr_paise),
            (0, crate::pricing::min_live_total_paise()),
            "the template's support year was credited: {a:?}"
        );
        let a_id = Uuid::parse_str(&a.checkout_id).unwrap();

        // A's payment is being activated: the account's row is locked, A's
        // shop row written, A's checkout completed — not committed yet.
        let mut activation = pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM subscriptions WHERE account_id = $1 FOR UPDATE")
            .bind(owner)
            .execute(&mut *activation)
            .await
            .unwrap();
        upsert_shop_entitlement(
            &mut activation,
            shop_a,
            owner,
            "live_cloud",
            "mock",
            None,
            Some(a_id),
            Utc::now(),
            Utc::now() + Duration::days(365),
            Some(10),
            Some(2.5),
            true,
            Some(a.price_inr_paise),
        )
        .await
        .unwrap();
        mark_checkout_completed(&mut activation, a_id).await.unwrap();
        let holder = backend_pid(&mut activation).await;

        // B's checkout starts meanwhile and reaches the lock.
        let b = tokio::spawn({
            let pool = pool.clone();
            async move { start(&pool, owner, "live_cloud", Some(shop_b)).await }
        });
        until_blocked_by(&pool, holder).await;
        activation.commit().await.unwrap();
        let b = b.await.unwrap();
        assert_eq!(b.support_credit_paise, 0, "the support year was credited to A and again to B: {b:?}");
        assert_eq!(b.price_inr_paise, crate::pricing::min_live_total_paise());
    }

    /// Each shop's own support year was its own credit, and the promise was
    /// kept per account: while one shop's credited checkout was pending,
    /// another shop's checkout lost that shop's own credit. Since 2026-12-15
    /// no support year is credited: two shops, each with its own support
    /// year, both pay the list price, whichever checkout is pending.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_each_shops_support_year_leaves_its_price_alone() {
        let pool = pool().await;
        let owner = signed_up(&pool).await;
        let (shop_a, shop_b) = (book(&pool, owner).await, book(&pool, owner).await);
        let support_ends = Utc::now() + Duration::days(200);
        for shop in [shop_a, shop_b] {
            entitle(&pool, shop, owner, "support_only", support_ends).await.unwrap();
        }
        let list = crate::pricing::min_live_total_paise();
        let a = start(&pool, owner, "live_cloud", Some(shop_a)).await;
        assert_eq!((a.support_credit_paise, a.price_inr_paise), (0, list), "A's own support year: {a:?}");
        let b = start(&pool, owner, "live_cloud", Some(shop_b)).await;
        assert_eq!(
            (b.support_credit_paise, b.price_inr_paise),
            (0, list),
            "B's price moved while A's checkout was pending: {b:?}"
        );
    }

    /// The denial the tests name by its status and sentence.
    fn deny(http_status: u16, message: &'static str) -> SyncGate {
        use crate::entitlement::{ENDED, NO_ENTITLEMENT, NO_LIVE_SYNC, RETRIEVE_ONLY};
        let denial = [NO_ENTITLEMENT, ENDED, NO_LIVE_SYNC, RETRIEVE_ONLY]
            .into_iter()
            .find(|d| d.message == message)
            .expect("a denial the gate makes");
        assert_eq!(denial.http_status, http_status, "{message}");
        SyncGate::Deny(denial)
    }

    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_one_account_two_shops_are_entitled_separately() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop_a = book(&pool, owner).await;
        let shop_b = book(&pool, owner).await;
        let year = Utc::now() + Duration::days(300);

        // Nothing bought: neither shop syncs.
        for shop in [shop_a, shop_b] {
            assert_eq!(
                sync_decision(&pool, shop, SyncOp::Push).await.unwrap(),
                deny(402, MSG_NO_ENTITLEMENT)
            );
        }

        // Shop A buys live cloud: A syncs, B still does not.
        entitle(&pool, shop_a, owner, "live_cloud", year).await.unwrap();
        for op in [SyncOp::Push, SyncOp::Pull, SyncOp::Lease] {
            assert_eq!(sync_decision(&pool, shop_a, op).await.unwrap(), SyncGate::Allow);
        }
        assert_eq!(
            sync_decision(&pool, shop_b, SyncOp::Pull).await.unwrap(),
            deny(402, MSG_NO_ENTITLEMENT)
        );
        assert_eq!(active_shop_books(&pool, owner).await.unwrap(), vec![shop_a]);

        // Shop B takes support only: no live sync for B, and A's row is untouched.
        let a_before = shop_entitlement_for(&pool, shop_a).await.unwrap().unwrap();
        entitle(&pool, shop_b, owner, "support_only", year).await.unwrap();
        assert_eq!(
            sync_decision(&pool, shop_b, SyncOp::Push).await.unwrap(),
            deny(403, MSG_NO_LIVE_SYNC)
        );
        // ... then B upgrades with another term; A keeps its own plan and end.
        let b_term = Utc::now() + Duration::days(30);
        entitle(&pool, shop_b, owner, "live_cloud", b_term).await.unwrap();
        assert_eq!(sync_decision(&pool, shop_b, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        let a_after = shop_entitlement_for(&pool, shop_a).await.unwrap().unwrap();
        assert_eq!(a_after.plan_id, a_before.plan_id);
        assert_eq!(a_after.ends_at, a_before.ends_at);
        assert_eq!(a_after.started_at, a_before.started_at);
        let mut both = vec![shop_a, shop_b];
        both.sort();
        assert_eq!(active_shop_books(&pool, owner).await.unwrap(), both);
    }

    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_a_shop_is_entitled_only_by_its_own_account() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let stranger = account(&pool).await;
        let shop = book(&pool, owner).await;
        let year = Utc::now() + Duration::days(300);

        // Another account cannot buy for (or take over) this shop.
        assert!(entitle(&pool, shop, stranger, "live_cloud", year).await.is_err());
        assert!(shop_entitlement_for(&pool, shop).await.unwrap().is_none());
        entitle(&pool, shop, owner, "live_cloud", year).await.unwrap();
        assert!(entitle(&pool, shop, stranger, "support_only", year).await.is_err());
        let row = shop_entitlement_for(&pool, shop).await.unwrap().unwrap();
        assert_eq!((row.account_id, row.plan_id.as_str()), (owner, "live_cloud"));

        // A shop the cloud has never seen cannot be entitled.
        assert!(entitle(&pool, Uuid::new_v4(), owner, "live_cloud", year).await.is_err());
    }

    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_after_the_term_grace_then_retrieve_only_then_closed() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let shop = book(&pool, owner).await;
        let ended = |days: i64| Utc::now() - Duration::days(days);

        // Inside the one-month grace: still live.
        entitle(&pool, shop, owner, "live_cloud", ended(20)).await.unwrap();
        assert_eq!(sync_decision(&pool, shop, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        // Second month: the books can be fetched, nothing new goes up.
        entitle(&pool, shop, owner, "live_cloud", ended(45)).await.unwrap();
        assert_eq!(sync_decision(&pool, shop, SyncOp::Pull).await.unwrap(), SyncGate::Allow);
        assert_eq!(
            sync_decision(&pool, shop, SyncOp::Push).await.unwrap(),
            deny(402, MSG_RETRIEVE_ONLY)
        );
        assert_eq!(
            sync_decision(&pool, shop, SyncOp::Lease).await.unwrap(),
            deny(402, MSG_RETRIEVE_ONLY)
        );
        // After that: closed.
        entitle(&pool, shop, owner, "live_cloud", ended(70)).await.unwrap();
        assert_eq!(
            sync_decision(&pool, shop, SyncOp::Pull).await.unwrap(),
            deny(402, MSG_ENDED)
        );
    }

    /// What an owner reads (`GET /v1/sync/books`, and `…/status` for one
    /// shop): each shop of the account with its own entitlement row, a shop
    /// nothing was bought for with none — and nothing at all of them for
    /// another account. No route returned a shop's entitlement before.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_the_shop_list_carries_each_shops_own_entitlement() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let stranger = account(&pool).await;
        let paid = book(&pool, owner).await;
        let unpaid = book(&pool, owner).await;
        let ends = Utc::now() + Duration::days(300);
        entitle(&pool, paid, owner, "live_cloud", ends).await.unwrap();
        let till = device(&pool, owner, paid).await;
        for _ in 0..2 {
            push_event(&pool, paid, till, Uuid::new_v4()).await.unwrap();
        }

        let list = books_overview(&pool, owner, None).await.unwrap();
        assert_eq!(
            list.iter().map(|b| b.books_id).collect::<Vec<_>>(),
            vec![paid, unpaid],
            "the account's shops, oldest first"
        );
        let (first, second) = (&list[0], &list[1]);
        assert_eq!(first.display_name.as_deref(), Some("shop"));
        assert_eq!(first.event_count, 2);
        assert!(first.head_seq > 0);
        let row = first.entitlement.as_ref().expect("the paid shop's row");
        assert_eq!((row.books_id, row.account_id), (paid, owner));
        assert_eq!((row.plan_id.as_str(), row.status.as_str()), ("live_cloud", "active"));
        assert!(row.includes_live_cloud);
        assert_eq!((row.quota_gb, row.speed_mbps), (Some(10), Some(2.5)));
        let end = row.ends_at.expect("an end date");
        assert!((end - ends).num_milliseconds().abs() < 1, "{end} is not {ends}");
        // What the list says is what the gate does, and what messaging may do.
        let now = Utc::now();
        assert_eq!(crate::entitlement::term_state(now, &row.snap()).as_str(), "live");
        assert_eq!(sync_decision(&pool, paid, SyncOp::Push).await.unwrap(), SyncGate::Allow);
        assert!(crate::entitlement::messaging_allowed(now, Some(&row.snap())));

        assert!(second.entitlement.is_none(), "a shop nothing was bought for has no entitlement");
        assert_eq!((second.event_count, second.head_seq), (0, 0));
        assert!(!crate::entitlement::messaging_allowed(now, None));

        // One shop (the status route): the same row, and only for its owner.
        let one = books_overview(&pool, owner, Some(paid)).await.unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].books_id, paid);
        assert_eq!(one[0].entitlement.as_ref().map(|e| e.plan_id.as_str()), Some("live_cloud"));

        // Another account sees neither shop — in its list, or asked for by id.
        assert!(books_overview(&pool, stranger, None).await.unwrap().is_empty());
        for shop in [paid, unpaid] {
            assert!(
                books_overview(&pool, stranger, Some(shop)).await.unwrap().is_empty(),
                "another account was shown a shop it does not own"
            );
        }
        let theirs = book(&pool, stranger).await;
        let list = books_overview(&pool, stranger, None).await.unwrap();
        assert_eq!(list.iter().map(|b| b.books_id).collect::<Vec<_>>(), vec![theirs]);
        assert!(list[0].entitlement.is_none());

        // Support only shows as what it is: a row without live cloud.
        entitle(&pool, unpaid, owner, "support_only", ends).await.unwrap();
        let list = books_overview(&pool, owner, None).await.unwrap();
        let row = list[1].entitlement.as_ref().expect("the support-only row");
        assert_eq!(row.plan_id, "support_only");
        assert!(!row.includes_live_cloud && row.support_included);
        assert!(!crate::entitlement::messaging_allowed(now, Some(&row.snap())));
        // ... and the first shop's row is still its own.
        assert_eq!(list[0].entitlement.as_ref().map(|e| e.plan_id.as_str()), Some("live_cloud"));
    }

    /// `POST /v1/sync/books`: the first account to present an id owns the
    /// shop; its name is kept when it is given and differs. The name used to
    /// be written on every call (an empty one blanked it), and the shop was
    /// looked up and then inserted, so two first calls could collide.
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_ensuring_a_shop_keeps_its_owner_and_a_changed_name() {
        let pool = pool().await;
        let owner = account(&pool).await;
        let stranger = account(&pool).await;
        let shop = Uuid::new_v4();
        let stored = |pool: PgPool| async move {
            sqlx::query_as::<_, (Uuid, Option<String>, DateTime<Utc>)>(
                "SELECT account_id, display_name, updated_at FROM books WHERE books_id = $1",
            )
            .bind(shop)
            .fetch_one(&pool)
            .await
            .unwrap()
        };

        assert_eq!(ensure_book(&pool, owner, shop, Some("Tea Stall")).await.unwrap(), BookEnsured::Created);
        let first = stored(pool.clone()).await;
        assert_eq!((first.0, first.1.as_deref()), (owner, Some("Tea Stall")));

        // No name, or the same name: the row is left alone.
        for name in [None, Some("Tea Stall")] {
            assert_eq!(ensure_book(&pool, owner, shop, name).await.unwrap(), BookEnsured::Existing);
            assert_eq!(stored(pool.clone()).await, first, "ensure with {name:?} touched the row");
        }
        // A changed name is stored.
        assert_eq!(
            ensure_book(&pool, owner, shop, Some("Tea Stall & Snacks")).await.unwrap(),
            BookEnsured::Existing
        );
        let renamed = stored(pool.clone()).await;
        assert_eq!(renamed.1.as_deref(), Some("Tea Stall & Snacks"));
        assert!(renamed.2 > first.2);

        // Another account: refused, and nothing of the shop changes.
        assert_eq!(
            ensure_book(&pool, stranger, shop, Some("Mine now")).await.unwrap(),
            BookEnsured::OtherAccount
        );
        assert_eq!(stored(pool.clone()).await, renamed);

        // Two first calls at the same moment: one creates, the other meets
        // the shop — whether it is the same account or another.
        for _ in 0..20 {
            let id = Uuid::new_v4();
            let (a, b) = tokio::join!(ensure_book(&pool, owner, id, None), ensure_book(&pool, owner, id, None));
            let mut got = [a.unwrap(), b.unwrap()];
            got.sort_by_key(|g| *g != BookEnsured::Created);
            assert_eq!(got, [BookEnsured::Created, BookEnsured::Existing]);

            let id = Uuid::new_v4();
            let (a, b) = tokio::join!(ensure_book(&pool, owner, id, None), ensure_book(&pool, stranger, id, None));
            let (a, b) = (a.unwrap(), b.unwrap());
            let winner = match (a, b) {
                (BookEnsured::Created, BookEnsured::OtherAccount) => owner,
                (BookEnsured::OtherAccount, BookEnsured::Created) => stranger,
                other => panic!("two accounts asked for one new shop id: {other:?}"),
            };
            assert_eq!(book_owner(&pool, id).await.unwrap(), Some(winner));
        }
    }
}

/// Migrations that have run on the live database must never change: sqlx
/// compares each one with the checksum it recorded and the API refuses to
/// start on a mismatch (`Migrate(VersionMismatch(1))`, the 2026-12-20
/// redeploy: 0001's seed prices had been edited in place). Fix data with a
/// new migration instead. Pinned here: 0001-0005, as the build running on
/// AWS since 2026-11-23 carries them. Add a migration's hash here once a
/// build that ran it is live.
#[cfg(test)]
mod applied_migrations_tests {
    use sha2::{Digest, Sha256};

    const APPLIED: &[(&str, &[u8], &str)] = &[
        ("0001_init.sql", include_bytes!("../migrations/0001_init.sql"), "a0b58a4225480b7ccdc7666c7d255e3182f167661d0ace7a27453ea3c0be6020"),
        ("0002_billing.sql", include_bytes!("../migrations/0002_billing.sql"), "d9c414b5b43a8abb57a29faef82e52841d07e1c3bc1466bb9165eb8d4356dc96"),
        ("0003_sandbox_stripe_prices.sql", include_bytes!("../migrations/0003_sandbox_stripe_prices.sql"), "bfad2394c715da1179b6d80537e7236d6b28b0ee9844fd7d14cd4b965d110671"),
        ("0004_clear_stripe_price_ids.sql", include_bytes!("../migrations/0004_clear_stripe_price_ids.sql"), "63ba36900c3a1f5406caf9b56b25df610ef7d5ab3ec8ece2c9ff79dfb4db1685"),
        ("0005_paddle_product_prices.sql", include_bytes!("../migrations/0005_paddle_product_prices.sql"), "492fa461f3e33db9e4a8ae69eca6a6a373fd912de55d1e1ef04ab756ca4d3ece"),
    ];

    #[test]
    fn migrations_the_live_database_ran_are_unchanged() {
        for (name, bytes, pinned) in APPLIED {
            let got = hex::encode(Sha256::digest(bytes));
            assert_eq!(
                &got, pinned,
                "{name} changed after it ran on the live database: the API would not start there. Put it back and write a new migration"
            );
        }
    }
}

/// Paddle's customer (`ctm_…`) who paid this checkout.
pub async fn set_checkout_paddle_customer(
    conn: &mut sqlx::PgConnection,
    checkout_id: Uuid,
    customer_id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE billing_checkouts SET paddle_customer_id = $2 WHERE checkout_id = $1")
        .bind(checkout_id)
        .bind(customer_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// The Paddle customer of the account's latest paid Paddle checkout.
pub async fn latest_paddle_customer(pool: &PgPool, account_id: Uuid) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        SELECT paddle_customer_id FROM billing_checkouts
        WHERE account_id = $1 AND provider = 'paddle' AND paddle_customer_id IS NOT NULL
        ORDER BY created_at DESC
        LIMIT 1
        "#,
    )
    .bind(account_id)
    .fetch_optional(pool)
    .await
}
