//! Onsite agent jobs: setup, templates and onsite support done by an agent
//! at the customer's shop (docs/CLOUD_PLANS.md §2.6; owner, 2026-12-24/25).
//!
//! The rules, as the owner decided them:
//!
//! - The customer and the agent agree the price of each job (distance,
//!   effort and other costs vary). The agent writes it as a quote of lines
//!   (work, travel, other) that add up to the total; Gotigin sees every
//!   line and approves it before the customer can pay.
//! - The same rules hold for every customer, with or without a cloud year
//!   or a shop: any signed-in account may ask.
//! - The customer pays **Gotigin in full**, never the agent. In Paddle
//!   Gotigin is the seller of "Khaynjo setup and onsite support" and the
//!   agent works for Gotigin, which Paddle's rules allow (a marketplace,
//!   where the agent would be the seller, they do not).
//! - Gotigin keeps a share of the whole total, travel included
//!   (`ONSITE_GOTIGIN_SHARE_BPS`, 25%). The rest is the agent's. Like the
//!   payment days and the quote maximum, the share is a default that
//!   Gotigin may change for one agent (`agent_terms`, owner 2026-12-28:
//!   such values change and differ from agent to agent) and for one job
//!   when approving its quote. A job keeps what it was approved with. The
//!   customer never sees the split.
//! - The agent is paid by Gotigin in parts, outside Paddle, by a payment
//!   plan that is an understanding with each agent (owner, 2026-12-25:
//!   pay later, it prevents abuse; the days may differ by agent). The
//!   default (`ONSITE_PAYOUT_PLAN`) is nothing at the start, 50% 20 days
//!   and 50% 45 days after the shop is running. Gotigin may set an agent's
//!   own plan, give one job its own at approval, and move a part earlier
//!   or later. Every part waits while a complaint is open. "Running" is the customer saying so, or
//!   saying nothing for `ONSITE_AUTO_RUNNING_DAYS` after the agent marked
//!   the work done.
//! - Support is part of the job and lasts at most 45 days
//!   (`ONSITE_MAX_SUPPORT_DAYS`), counted from "the shop is running". The
//!   agent's quote says how many days it includes. Help after that is a
//!   new job with its own quote.
//! - A customer who is not satisfied complains: every part not yet paid is
//!   held at once and Gotigin looks into it. Gotigin then resumes the job
//!   or refunds. A refund gives back **only the held parts**: Gotigin
//!   keeps its share and what it already paid the agent
//!   (`ONSITE_REFUND_GOTIGIN_SHARE=1` would add the same fraction of
//!   Gotigin's share). No refund is automatic: Gotigin decides each one.
//!   An agent who never came (`no_show`, only before the shop ran):
//!   Gotigin first sends another agent (`reassign`), and the first is
//!   paused; if none can go, the customer gets the whole total back. With
//!   the default plan nothing is paid before the shop runs, so Gotigin has
//!   paid that agent nothing. Payouts plus refunds never exceed what the customer paid.
//!
//! Share and parts are snapshotted on the job when Gotigin approves its
//! quote, so changing a setting never rewrites a job already priced.
//!
//! The agent has no sign-in on the website (customers only sign in there,
//! CLOUD_PLANS §2.5): each job mails the agent a private link
//! (`ONSITE_AGENT_URL#t=<token>`), and the cloud keeps only the token's
//! SHA-256. The token travels in a request body, never in a URL path, so
//! it is not written to any access log.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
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
use sqlx::{PgPool, Postgres, Row, Transaction};
use uuid::Uuid;

use crate::api::{self, code, ApiJson};
use crate::billing::{paddle, BillingConfig, Provider};
use crate::mail::MailConfig;
use crate::routes::{authed_account, require_ops};
use crate::AppState;

/// The `custom_data.kind` of a Paddle transaction that pays an onsite job.
pub const PADDLE_KIND: &str = "onsite_job";

/// Open jobs one account may have at a time (each one mails an agent).
pub const MAX_OPEN_JOBS: i64 = 5;

/// How often the background pass runs (auto "running", due parts).
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);

const OPEN_STATUSES: &[&str] = &["requested", "quoted", "approved", "paid", "done", "running", "complaint"];

// ---------------------------------------------------------------------------
// Settings and money
// ---------------------------------------------------------------------------

/// The owner's numbers, read once at start (`from_env`).
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Gotigin's share of the whole total, in basis points (2500 = 25%),
    /// unless the agent has their own or the job was approved with another.
    pub share_bps: i32,
    /// The default payment plan for an agent's pay (`ONSITE_PAYOUT_PLAN`);
    /// an agent's own plan, or the one a job is approved with, replaces it.
    pub plan: Plan,
    /// Most support days a quote may include (counted from "the shop is
    /// running"; the last part falls due when they end).
    pub max_support_days: i64,
    /// Days after the agent marked the work done before a customer who
    /// said nothing counts as "the shop is running".
    pub auto_running_days: i64,
    /// The most a quote may total before tax, in paise (owner, 2026-12-25:
    /// ₹10,000, travel included). Gotigin may allow more for one job.
    pub max_total_paise: i64,
    /// Whether a refund also gives back Gotigin's share of the held parts.
    pub refund_gotigin_share: bool,
    /// The agent's page on the website (the private link is this + `#t=`).
    pub agent_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            share_bps: 2_500,
            plan: Plan::owners_default(),
            max_total_paise: 10_000_00,
            max_support_days: 45,
            auto_running_days: 7,
            refund_gotigin_share: false,
            agent_url: "https://khaynjo.com/agent-job".into(),
        }
    }
}

impl Settings {
    pub fn from_env() -> Self {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// `lookup` gives a variable's value. A value that does not parse, or
    /// parts that do not add up to 100%, keep the default (and say so).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        let int = |key: &str, default: i64, lo: i64, hi: i64| -> i64 {
            match lookup(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                None => default,
                Some(v) => match v.parse::<i64>() {
                    Ok(n) if (lo..=hi).contains(&n) => n,
                    _ => {
                        tracing::error!(key, value = %v, default, "onsite setting not understood; the default is used");
                        default
                    }
                },
            }
        };
        let plan = match lookup("ONSITE_PAYOUT_PLAN").filter(|v| !v.trim().is_empty()) {
            None => d.plan.clone(),
            Some(raw) => Plan::parse(&raw).unwrap_or_else(|| {
                tracing::error!(value = %raw, "ONSITE_PAYOUT_PLAN not understood (like 50@running+20,50@running+45); the default is used");
                d.plan.clone()
            }),
        };
        Self {
            share_bps: int("ONSITE_GOTIGIN_SHARE_BPS", d.share_bps.into(), 0, 9_000) as i32,
            plan,
            max_support_days: int("ONSITE_MAX_SUPPORT_DAYS", d.max_support_days, 0, 365),
            max_total_paise: int("ONSITE_MAX_TOTAL_INR", d.max_total_paise / 100, 1, 1_00_00_000) * 100,
            auto_running_days: int("ONSITE_AUTO_RUNNING_DAYS", d.auto_running_days, 1, 90),
            refund_gotigin_share: matches!(
                lookup("ONSITE_REFUND_GOTIGIN_SHARE").unwrap_or_default().trim(),
                "1" | "true" | "yes" | "on"
            ),
            agent_url: lookup("ONSITE_AGENT_URL")
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| v.starts_with("http"))
                .unwrap_or(d.agent_url),
        }
    }
}

/// What a part of the agent's pay waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// The customer's payment.
    Paid,
    /// The customer confirming the shop is running.
    Running,
}

impl Anchor {
    pub fn as_str(self) -> &'static str {
        match self {
            Anchor::Paid => "paid",
            Anchor::Running => "running",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanPart {
    /// Share of the agent's amount, in basis points.
    pub bps: i32,
    pub anchor: Anchor,
    /// Days after the anchor.
    pub days: i32,
}

/// How an agent's pay is split and when each part falls due (always only
/// with no open complaint). An understanding with each agent, not a fixed
/// rule (owner, 2026-12-25), written like `50@running+20,50@running+45`
/// or `25@paid,75@running+30`.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan(pub Vec<PlanPart>);

impl Plan {
    /// Owner, 2026-12-25: nothing at the start, 50% 20 days and 50% 45
    /// days after the shop is running.
    pub fn owners_default() -> Self {
        Plan(vec![
            PlanPart { bps: 5_000, anchor: Anchor::Running, days: 20 },
            PlanPart { bps: 5_000, anchor: Anchor::Running, days: 45 },
        ])
    }

    /// `None` unless 1 to 6 parts above 0% that add up to 100%, each
    /// `PERCENT@paid[+DAYS]` or `PERCENT@running[+DAYS]` (days 0..=365).
    pub fn parse(raw: &str) -> Option<Self> {
        let mut parts = Vec::new();
        for item in raw.split(',') {
            let (pct, when) = item.trim().split_once('@')?;
            let pct: f64 = pct.trim().trim_end_matches('%').parse().ok()?;
            let bps = (pct * 100.0).round() as i32;
            let (anchor, days) = match when.trim().split_once('+') {
                Some((a, d)) => (a.trim(), d.trim().trim_end_matches('d').parse::<i32>().ok()?),
                None => (when.trim(), 0),
            };
            let anchor = match anchor {
                "paid" => Anchor::Paid,
                "running" => Anchor::Running,
                _ => return None,
            };
            if bps <= 0 || !(0..=365).contains(&days) {
                return None;
            }
            parts.push(PlanPart { bps, anchor, days });
        }
        (!parts.is_empty() && parts.len() <= 6 && parts.iter().map(|p| p.bps).sum::<i32>() == 10_000).then_some(Plan(parts))
    }

    pub fn bps(&self) -> Vec<i32> {
        self.0.iter().map(|p| p.bps).collect()
    }

    /// For mails: "50% 20 days after the shop is running, 50% 45 days after".
    pub fn describe(&self) -> String {
        self.0
            .iter()
            .map(|p| {
                let what = match p.anchor {
                    Anchor::Paid => "the customer's payment",
                    Anchor::Running => "the shop is running",
                };
                if p.days == 0 {
                    format!("{}% when {what}", f64::from(p.bps) / 100.0).replace("when the customer's payment", "at the customer's payment")
                } else {
                    format!("{}% {} days after {what}", f64::from(p.bps) / 100.0, p.days)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl std::fmt::Display for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let items: Vec<String> = self
            .0
            .iter()
            .map(|p| {
                let pct = f64::from(p.bps) / 100.0;
                if p.days == 0 {
                    format!("{pct}@{}", p.anchor.as_str())
                } else {
                    format!("{pct}@{}+{}", p.anchor.as_str(), p.days)
                }
            })
            .collect();
        write!(f, "{}", items.join(","))
    }
}

/// The plan a job follows: the one it was approved with, else its agent's
/// own, else the default.
pub fn job_plan(job: &Job, s: &Settings) -> Plan {
    job.payout_plan
        .as_deref()
        .and_then(Plan::parse)
        .or_else(|| job.agent_plan.as_deref().and_then(Plan::parse))
        .unwrap_or_else(|| s.plan.clone())
}

/// Gotigin's share for this job: what it was approved with, else the one
/// agreed with its agent, else the default.
pub fn job_share(job: &Job, s: &Settings) -> i32 {
    job.gotigin_share_bps.or(job.agent_share_bps).unwrap_or(s.share_bps)
}

/// Gotigin's share and the agent's amount of `total` (half a paisa rounds
/// up to Gotigin). They always add up to `total`.
pub fn split(total_paise: i64, share_bps: i32) -> (i64, i64) {
    let gotigin = (total_paise * i64::from(share_bps) + 5_000) / 10_000;
    (gotigin, total_paise - gotigin)
}

/// The agent's amount in parts; the last part takes what rounding left.
pub fn part_amounts(agent_paise: i64, parts_bps: &[i32]) -> Vec<i64> {
    let mut out: Vec<i64> = parts_bps
        .iter()
        .map(|bps| agent_paise * i64::from(*bps) / 10_000)
        .collect();
    let before_last: i64 = out.iter().rev().skip(1).sum();
    if let Some(last) = out.last_mut() {
        *last = agent_paise - before_last;
    }
    out
}

/// What a refund gives back: the held parts of the agent's pay, plus (only
/// with `with_share`) the same fraction of Gotigin's share.
pub fn refund_amount(held_paise: i64, gotigin_paise: i64, agent_paise: i64, with_share: bool) -> i64 {
    if !with_share || agent_paise <= 0 {
        return held_paise;
    }
    held_paise + gotigin_paise * held_paise / agent_paise
}

/// A quote's support days: 0 to the settings' most.
pub fn check_support_days(s: &Settings, days: i64) -> Result<i32, String> {
    if days < 0 || days > s.max_support_days {
        return Err(format!("support days must be between 0 and {}", s.max_support_days));
    }
    Ok(days as i32)
}

/// A quote's lines: each 0 or more, and a total above 0. No minimum
/// beyond that (owner, 2026-12-25); if Paddle cannot charge an amount, the
/// checkout says so (`amount_not_payable`). The most is the job's maximum
/// (`job_max`), checked by the caller.
pub fn check_quote(work: i64, travel: i64, other: i64) -> Result<i64, String> {
    if work < 0 || travel < 0 || other < 0 {
        return Err("quote lines cannot be negative".into());
    }
    let total = work
        .checked_add(travel)
        .and_then(|t| t.checked_add(other))
        .ok_or("quote total too large")?;
    if total <= 0 {
        return Err("the total must be above 0".into());
    }
    Ok(total)
}

// ---------------------------------------------------------------------------
// Tokens and references
// ---------------------------------------------------------------------------

fn new_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn token_sha(token: &str) -> String {
    hex::encode(Sha256::digest(token.trim().as_bytes()))
}

/// "J" and six letters or digits people do not confuse (no 0/O, 1/I/L).
fn new_job_ref() -> String {
    const ABC: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
    let mut bytes = [0u8; 6];
    OsRng.fill_bytes(&mut bytes);
    let mut out = String::from("J");
    for b in bytes {
        out.push(ABC[usize::from(b) % ABC.len()] as char);
    }
    out
}

fn agent_link(s: &Settings, token: &str) -> String {
    format!("{}#t={token}", s.agent_url)
}

/// ₹ with Indian grouping, for mails: 1234567_89 → "₹12,34,567.89".
pub fn rupees(paise: i64) -> String {
    let neg = paise < 0;
    let p = paise.abs();
    let (r, ps) = (p / 100, p % 100);
    let digits = r.to_string();
    let grouped = if digits.len() <= 3 {
        digits
    } else {
        let (head, tail) = digits.split_at(digits.len() - 3);
        let mut parts = Vec::new();
        let mut h = head.to_string();
        while h.len() > 2 {
            let cut = h.len() - 2;
            parts.insert(0, h[cut..].to_string());
            h.truncate(cut);
        }
        if !h.is_empty() {
            parts.insert(0, h);
        }
        format!("{},{tail}", parts.join(","))
    };
    let sign = if neg { "-" } else { "" };
    if ps == 0 {
        format!("{sign}₹{grouped}")
    } else {
        format!("{sign}₹{grouped}.{ps:02}")
    }
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Job {
    pub job_id: Uuid,
    pub job_ref: String,
    pub account_id: Uuid,
    pub books_id: Option<Uuid>,
    pub agent_person_id: Uuid,
    pub agent_id: String,
    pub agent_name: String,
    pub agent_email: String,
    pub customer_email: Option<String>,
    pub contact_name: String,
    pub contact_phone: String,
    pub place: String,
    pub needs: String,
    pub status: String,
    pub status_before_complaint: Option<String>,
    pub work_paise: Option<i64>,
    pub travel_paise: Option<i64>,
    pub other_paise: Option<i64>,
    pub total_paise: Option<i64>,
    pub support_days: Option<i32>,
    /// Gotigin allowed this job more than the usual maximum.
    pub max_total_paise: Option<i64>,
    pub quote_note: String,
    pub quoted_at: Option<DateTime<Utc>>,
    pub gotigin_share_bps: Option<i32>,
    pub gotigin_paise: Option<i64>,
    pub agent_paise: Option<i64>,
    pub approved_at: Option<DateTime<Utc>>,
    pub payout_plan: Option<String>,
    pub agent_plan: Option<String>,
    /// Gotigin's share agreed with this agent, when it is not the default.
    pub agent_share_bps: Option<i32>,
    /// The quote maximum agreed with this agent, when it is not the default.
    pub agent_max_paise: Option<i64>,
    pub last_note: String,
    pub provider: Option<String>,
    pub payment_ref: Option<String>,
    pub paid_at: Option<DateTime<Utc>>,
    pub work_done_at: Option<DateTime<Utc>>,
    pub work_done_note: String,
    pub running_at: Option<DateTime<Utc>>,
    pub running_by: Option<String>,
    pub complaint_at: Option<DateTime<Utc>>,
    pub complaint_text: String,
    pub resolved_at: Option<DateTime<Utc>>,
    pub resolution_note: String,
    pub refund_kind: Option<String>,
    pub refund_paise: Option<i64>,
    pub refund_ref: Option<String>,
    pub refund_status: Option<String>,
    pub closed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct Payout {
    pub part_no: i32,
    pub part_bps: i32,
    pub amount_paise: i64,
    pub status: String,
    pub due_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub paid_ref: Option<String>,
    pub due_anchor: String,
    pub due_after_days: i32,
}

impl Payout {
    /// Waiting and its day has come.
    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        self.status == "waiting" && self.due_at.is_some_and(|d| d <= now)
    }

    /// What a person reads: due, waiting, held, paid or refunded.
    pub fn shown_status(&self, now: DateTime<Utc>) -> &'static str {
        match self.status.as_str() {
            "waiting" if self.is_due(now) => "due",
            "waiting" => "waiting",
            "held" => "held",
            "paid" => "paid",
            "reclaim" => "reclaim",
            "recovered" => "recovered",
            _ => "refunded",
        }
    }
}

const JOB_SELECT: &str = r#"
    SELECT j.*, p.agent_id, p.display_name AS agent_name, p.login_email AS agent_email,
           a.email AS customer_email, ap.plan AS agent_plan,
           t.gotigin_share_bps AS agent_share_bps, t.max_total_paise AS agent_max_paise
    FROM onsite_jobs j
    JOIN internal_people p ON p.person_id = j.agent_person_id
    JOIN accounts a ON a.account_id = j.account_id
    LEFT JOIN onsite_agent_plans ap ON ap.person_id = j.agent_person_id
    LEFT JOIN agent_terms t ON t.person_id = j.agent_person_id
"#;

fn job_from(r: &sqlx::postgres::PgRow) -> Job {
    Job {
        job_id: r.get("job_id"),
        job_ref: r.get("job_ref"),
        account_id: r.get("account_id"),
        books_id: r.get("books_id"),
        agent_person_id: r.get("agent_person_id"),
        agent_id: r.get("agent_id"),
        agent_name: r.get("agent_name"),
        agent_email: r.get("agent_email"),
        customer_email: r.get("customer_email"),
        contact_name: r.get("contact_name"),
        contact_phone: r.get("contact_phone"),
        place: r.get("place"),
        needs: r.get("needs"),
        status: r.get("status"),
        status_before_complaint: r.get("status_before_complaint"),
        work_paise: r.get("work_paise"),
        travel_paise: r.get("travel_paise"),
        other_paise: r.get("other_paise"),
        total_paise: r.get("total_paise"),
        support_days: r.get("support_days"),
        max_total_paise: r.get("max_total_paise"),
        quote_note: r.get("quote_note"),
        quoted_at: r.get("quoted_at"),
        gotigin_share_bps: r.get("gotigin_share_bps"),
        gotigin_paise: r.get("gotigin_paise"),
        agent_paise: r.get("agent_paise"),
        approved_at: r.get("approved_at"),
        payout_plan: r.get("payout_plan"),
        agent_plan: r.get("agent_plan"),
        agent_share_bps: r.get("agent_share_bps"),
        agent_max_paise: r.get("agent_max_paise"),
        last_note: r.get("last_note"),
        provider: r.get("provider"),
        payment_ref: r.get("payment_ref"),
        paid_at: r.get("paid_at"),
        work_done_at: r.get("work_done_at"),
        work_done_note: r.get("work_done_note"),
        running_at: r.get("running_at"),
        running_by: r.get("running_by"),
        complaint_at: r.get("complaint_at"),
        complaint_text: r.get("complaint_text"),
        resolved_at: r.get("resolved_at"),
        resolution_note: r.get("resolution_note"),
        refund_kind: r.get("refund_kind"),
        refund_paise: r.get("refund_paise"),
        refund_ref: r.get("refund_ref"),
        refund_status: r.get("refund_status"),
        closed_at: r.get("closed_at"),
        created_at: r.get("created_at"),
    }
}

async fn job_where(
    ex: impl sqlx::PgExecutor<'_>,
    clause: &str,
    bind: impl ToString,
) -> Result<Option<Job>, sqlx::Error> {
    let sql = format!("{JOB_SELECT} WHERE {clause}");
    let row = sqlx::query(&sql).bind(bind.to_string()).fetch_optional(ex).await?;
    Ok(row.as_ref().map(job_from))
}

async fn job_by_id(pool: &PgPool, job_id: Uuid) -> Result<Option<Job>, sqlx::Error> {
    job_where(pool, "j.job_id = $1::uuid", job_id).await
}

async fn job_by_ref(pool: &PgPool, job_ref: &str) -> Result<Option<Job>, sqlx::Error> {
    job_where(pool, "upper(j.job_ref) = upper($1)", job_ref.trim()).await
}

async fn job_by_token(pool: &PgPool, token: &str) -> Result<Option<Job>, sqlx::Error> {
    if token.trim().len() < 32 {
        return Ok(None);
    }
    job_where(pool, "j.agent_token_sha256 = $1", token_sha(token)).await
}

/// The job, locked for this transaction.
async fn lock_job(tx: &mut Transaction<'_, Postgres>, job_id: Uuid) -> Result<Option<Job>, sqlx::Error> {
    sqlx::query("SELECT 1 FROM onsite_jobs WHERE job_id = $1 FOR UPDATE")
        .bind(job_id)
        .fetch_optional(&mut **tx)
        .await?;
    job_where(&mut **tx, "j.job_id = $1::uuid", job_id).await
}

async fn payouts_of(ex: impl sqlx::PgExecutor<'_>, job_id: Uuid) -> Result<Vec<Payout>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT part_no, part_bps, amount_paise, status, due_at, paid_at, paid_ref, due_anchor, due_after_days \
         FROM onsite_job_payouts WHERE job_id = $1 ORDER BY part_no",
    )
    .bind(job_id)
    .fetch_all(ex)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Payout {
            part_no: r.get("part_no"),
            part_bps: r.get("part_bps"),
            amount_paise: r.get("amount_paise"),
            status: r.get("status"),
            due_at: r.get("due_at"),
            paid_at: r.get("paid_at"),
            paid_ref: r.get("paid_ref"),
            due_anchor: r.get("due_anchor"),
            due_after_days: r.get("due_after_days"),
        })
        .collect())
}

async fn log_event(
    ex: impl sqlx::PgExecutor<'_>,
    job_id: Uuid,
    actor: &str,
    kind: &str,
    detail: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO onsite_job_events (job_id, actor, kind, detail) VALUES ($1, $2, $3, $4)")
        .bind(job_id)
        .bind(actor)
        .bind(kind)
        .bind(detail)
        .execute(ex)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// What each side may do now
// ---------------------------------------------------------------------------

/// What the customer may do with the job now.
pub struct CustomerCan {
    pub cancel: bool,
    pub requote: bool,
    pub pay: bool,
    pub running: bool,
    pub complain: bool,
}

pub fn customer_can(job: &Job, payouts: &[Payout]) -> CustomerCan {
    let s = job.status.as_str();
    let unpaid = payouts.iter().any(|p| p.status == "waiting");
    CustomerCan {
        cancel: matches!(s, "requested" | "quoted" | "approved"),
        requote: s == "approved",
        pay: s == "approved",
        running: matches!(s, "paid" | "done"),
        complain: matches!(s, "paid" | "done" | "running") && unpaid,
    }
}

/// The parts not yet paid to the agent (what a complaint would hold and a
/// refund give back).
fn unpaid_paise(payouts: &[Payout]) -> i64 {
    payouts
        .iter()
        .filter(|p| matches!(p.status.as_str(), "waiting" | "held"))
        .map(|p| p.amount_paise)
        .sum()
}

fn opt_time(t: Option<DateTime<Utc>>) -> Value {
    t.map(|t| Value::String(t.to_rfc3339())).unwrap_or(Value::Null)
}

fn quote_json(job: &Job) -> Value {
    match job.total_paise {
        None => Value::Null,
        Some(total) => json!({
            "work_paise": job.work_paise.unwrap_or(0),
            "travel_paise": job.travel_paise.unwrap_or(0),
            "other_paise": job.other_paise.unwrap_or(0),
            "total_paise": total,
            "support_days": job.support_days.unwrap_or(0),
            "note": job.quote_note,
            "quoted_at": opt_time(job.quoted_at),
        }),
    }
}

fn payouts_json(payouts: &[Payout], now: DateTime<Utc>) -> Value {
    Value::Array(
        payouts
            .iter()
            .map(|p| {
                json!({
                    "part": p.part_no,
                    "percent": f64::from(p.part_bps) / 100.0,
                    "amount_paise": p.amount_paise,
                    "status": p.shown_status(now),
                    "due_at": opt_time(p.due_at),
                    "paid_at": opt_time(p.paid_at),
                    "reference": p.paid_ref,
                    "after": p.due_anchor,
                    "days": p.due_after_days,
                })
            })
            .collect(),
    )
}

/// The parts a job will be paid in, before it is paid (for the agent's
/// preview): from the job's snapshot, or the settings while unapproved.
fn planned_parts(job: &Job, s: &Settings) -> Value {
    let agent = match job.agent_paise {
        Some(a) => a,
        None => match job.total_paise {
            Some(t) => split(t, job_share(job, s)).1,
            None => return Value::Array(vec![]),
        },
    };
    let plan = job_plan(job, s);
    let amounts = part_amounts(agent, &plan.bps());
    Value::Array(
        plan.0
            .iter()
            .zip(amounts)
            .enumerate()
            .map(|(i, (p, amount))| {
                json!({ "part": i + 1, "percent": f64::from(p.bps) / 100.0, "amount_paise": amount, "after": p.anchor.as_str(), "days": p.days })
            })
            .collect(),
    )
}

/// When the job's support ends (from "the shop is running").
fn support_ends(job: &Job) -> Value {
    match job.running_at {
        Some(r) => Value::String((r + Duration::days(i64::from(job.support_days.unwrap_or(0)))).to_rfc3339()),
        None => Value::Null,
    }
}

fn when_running_auto(job: &Job, s: &Settings) -> Value {
    match (job.status.as_str(), job.work_done_at) {
        ("done", Some(done)) => Value::String((done + Duration::days(s.auto_running_days)).to_rfc3339()),
        _ => Value::Null,
    }
}

/// The customer's view. The quote shows only once Gotigin approved it;
/// how the total is split between Gotigin and the agent is not shown.
fn customer_json(job: &Job, payouts: &[Payout], s: &Settings) -> Value {
    let can = customer_can(job, payouts);
    let quote_visible = job.approved_at.is_some();
    json!({
        "job_id": job.job_id.to_string(),
        "job_ref": job.job_ref,
        "status": job.status,
        "created_at": job.created_at.to_rfc3339(),
        "books_id": job.books_id.map(|b| b.to_string()),
        "agent": { "agent_id": job.agent_id, "display_name": job.agent_name },
        "contact_name": job.contact_name,
        "contact_phone": job.contact_phone,
        "place": job.place,
        "needs": job.needs,
        "quote": if quote_visible { quote_json(job) } else { Value::Null },
        "last_note": job.last_note,
        "paid_at": opt_time(job.paid_at),
        "work_done_at": opt_time(job.work_done_at),
        "work_done_note": job.work_done_note,
        "running_at": opt_time(job.running_at),
        "running_by": job.running_by,
        "running_auto_at": when_running_auto(job, s),
        "complaint_at": opt_time(job.complaint_at),
        "complaint_text": job.complaint_text,
        "resolution_note": job.resolution_note,
        "refund_kind": job.refund_kind,
        "refund_paise": job.refund_paise,
        "refund_status": job.refund_status,
        "support_ends_at": support_ends(job),
        "refundable_now_paise": if can.complain || job.status == "complaint" {
            Some(refund_amount(
                unpaid_paise(payouts),
                job.gotigin_paise.unwrap_or(0),
                job.agent_paise.unwrap_or(0),
                s.refund_gotigin_share,
            ))
        } else {
            None
        },
        "can": {
            "cancel": can.cancel,
            "requote": can.requote,
            "pay": can.pay,
            "running": can.running,
            "complain": can.complain,
        },
    })
}

/// The agent's view: the customer's request and contact, the quote, what
/// the agent receives and in which parts.
fn agent_json(job: &Job, payouts: &[Payout], s: &Settings, now: DateTime<Utc>) -> Value {
    let share_bps = job_share(job, s);
    let cancelled = matches!(job.status.as_str(), "cancelled" | "declined");
    json!({
        "job_ref": job.job_ref,
        "status": job.status,
        "created_at": job.created_at.to_rfc3339(),
        "agent": { "agent_id": job.agent_id, "display_name": job.agent_name },
        // Whom to visit: hidden again once the job was called off.
        "contact_name": if cancelled { "" } else { job.contact_name.as_str() },
        "contact_phone": if cancelled { "" } else { job.contact_phone.as_str() },
        "place": if cancelled { "" } else { job.place.as_str() },
        "needs": job.needs,
        "quote": quote_json(job),
        "last_note": job.last_note,
        "gotigin_share_percent": f64::from(share_bps) / 100.0,
        "agent_paise": job.agent_paise.or_else(|| job.total_paise.map(|t| split(t, share_bps).1)),
        "parts": if payouts.is_empty() { planned_parts(job, s) } else { payouts_json(payouts, now) },
        "paid_at": opt_time(job.paid_at),
        "work_done_at": opt_time(job.work_done_at),
        "running_at": opt_time(job.running_at),
        "complaint_at": opt_time(job.complaint_at),
        "complaint_text": job.complaint_text,
        "resolution_note": job.resolution_note,
        "can": {
            "quote": matches!(job.status.as_str(), "requested" | "quoted"),
            "decline": matches!(job.status.as_str(), "requested" | "quoted"),
            "done": job.status == "paid",
        },
        "rules": {
            "share_percent": f64::from(share_bps) / 100.0,
            "payout_plan": job_plan(job, s).to_string(),
            "max_total_paise": job_max(job, s),
            "max_support_days": s.max_support_days,
            "auto_running_days": s.auto_running_days,
        },
    })
}

async fn events_json(pool: &PgPool, job_id: Uuid) -> Result<Value, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT at, actor, kind, detail FROM onsite_job_events WHERE job_id = $1 ORDER BY event_id",
    )
    .bind(job_id)
    .fetch_all(pool)
    .await?;
    Ok(Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "at": r.get::<DateTime<Utc>, _>("at").to_rfc3339(),
                    "actor": r.get::<String, _>("actor"),
                    "kind": r.get::<String, _>("kind"),
                    "detail": r.get::<String, _>("detail"),
                })
            })
            .collect(),
    ))
}

/// Gotigin's view: everything, with the split and the history.
async fn ops_json(pool: &PgPool, job: &Job, payouts: &[Payout], s: &Settings, now: DateTime<Utc>) -> Result<Value, sqlx::Error> {
    let mut v = customer_json(job, payouts, s);
    v["quote"] = quote_json(job);
    v["customer_email"] = json!(job.customer_email);
    v["agent"]["email"] = json!(job.agent_email);
    v["gotigin_share_bps"] = json!(job.gotigin_share_bps);
    v["share_bps_now"] = json!(job_share(job, s));
    v["gotigin_paise"] = json!(job.gotigin_paise);
    v["agent_paise"] = json!(job.agent_paise);
    v["provider"] = json!(job.provider);
    v["payment_ref"] = json!(job.payment_ref);
    v["refund_ref"] = json!(job.refund_ref);
    v["agent"]["person_id"] = json!(job.agent_person_id.to_string());
    v["status_before_complaint"] = json!(job.status_before_complaint);
    v["resolved_at"] = opt_time(job.resolved_at);
    v["closed_at"] = opt_time(job.closed_at);
    v["payouts"] = if payouts.is_empty() { planned_parts(job, s) } else { payouts_json(payouts, now) };
    v["unpaid_to_agent_paise"] = json!(unpaid_paise(payouts));
    let plan = job_plan(job, s);
    v["payout_plan"] = json!(plan.to_string());
    v["payout_plan_text"] = json!(plan.describe());
    v["events"] = events_json(pool, job.job_id).await?;
    Ok(v)
}

// ---------------------------------------------------------------------------
// Mail (best effort: a failure is logged, never refused)
// ---------------------------------------------------------------------------

async fn mail(cfg: &MailConfig, to: Option<&str>, subject: &str, text: &str) {
    let Some(to) = to.filter(|t| t.contains('@')) else { return };
    if let Err(e) = crate::mail::send(cfg, to, subject, text).await {
        tracing::warn!(error = %e, %subject, "onsite job mail not sent");
    }
}

fn quote_lines(job: &Job) -> String {
    format!(
        "Work: {}\nTravel: {}\nOther: {}\nTotal: {} (before tax; tax is added at checkout)\nSupport included: {} days after the shop is running\n{}",
        rupees(job.work_paise.unwrap_or(0)),
        rupees(job.travel_paise.unwrap_or(0)),
        rupees(job.other_paise.unwrap_or(0)),
        rupees(job.total_paise.unwrap_or(0)),
        job.support_days.unwrap_or(0),
        if job.quote_note.trim().is_empty() { String::new() } else { format!("Note: {}\n", job.quote_note) },
    )
}

fn job_facts(job: &Job) -> String {
    format!(
        "Job: {r}\nCustomer: {name}, {phone}\nPlace: {place}\nWhat they need: {needs}\n",
        r = job.job_ref,
        name = job.contact_name,
        phone = job.contact_phone,
        place = job.place,
        needs = job.needs,
    )
}

async fn mail_support(state: &AppState, subject: &str, text: &str) {
    let to = state.mail.support_to.clone();
    mail(&state.mail, Some(&to), subject, text).await;
}

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        // The customer (signed in on khaynjo.com/account).
        .route("/v1/onsite/jobs", get(customer_list).post(customer_create))
        .route("/v1/onsite/jobs/{job_id}/cancel", post(customer_cancel))
        .route("/v1/onsite/jobs/{job_id}/requote", post(customer_requote))
        .route("/v1/onsite/jobs/{job_id}/checkout", post(customer_checkout))
        .route("/v1/onsite/jobs/{job_id}/confirm", post(customer_confirm))
        .route("/v1/onsite/jobs/{job_id}/sandbox/complete", post(customer_sandbox_complete))
        .route("/v1/onsite/jobs/{job_id}/running", post(customer_running))
        .route("/v1/onsite/jobs/{job_id}/complaint", post(customer_complaint))
        // The agent (private link, no sign-in).
        .route("/v1/onsite/agent/view", post(agent_view))
        .route("/v1/onsite/agent/quote", post(agent_quote))
        .route("/v1/onsite/agent/decline", post(agent_decline))
        .route("/v1/onsite/agent/done", post(agent_done))
        // Gotigin (`KHAYNJO_OPS_TOKEN`).
        .route("/v1/ops/onsite/jobs", get(ops_list))
        .route("/v1/ops/onsite/jobs/{job_ref}", get(ops_get))
        .route("/v1/ops/onsite/jobs/{job_ref}/approve", post(ops_approve))
        .route("/v1/ops/onsite/jobs/{job_ref}/max", post(ops_job_max))
        .route("/v1/ops/onsite/jobs/{job_ref}/send-back", post(ops_send_back))
        .route("/v1/ops/onsite/jobs/{job_ref}/payouts/{part}/paid", post(ops_payout_paid))
        .route("/v1/ops/onsite/jobs/{job_ref}/payouts/{part}/recovered", post(ops_payout_recovered))
        .route("/v1/ops/onsite/jobs/{job_ref}/resume", post(ops_resume))
        .route("/v1/ops/onsite/jobs/{job_ref}/refund", post(ops_refund))
        .route("/v1/ops/onsite/jobs/{job_ref}/agent-link", post(ops_agent_link))
        .route("/v1/ops/onsite/jobs/{job_ref}/reassign", post(ops_reassign))
        .route("/v1/ops/onsite/agents/{agent_id}/pause", post(ops_pause))
        .route("/v1/ops/onsite/agents/{agent_id}/plan", post(ops_agent_plan))
        .route("/v1/ops/agents/{agent_id}/terms", get(ops_agent_terms_get).post(ops_agent_terms))
        .route("/v1/ops/onsite/jobs/{job_ref}/payouts/{part}/due", post(ops_payout_due))
        .route("/v1/ops/onsite/agents/{agent_id}/unpause", post(ops_unpause))
}

fn job_not_found() -> Response {
    api::refuse(StatusCode::NOT_FOUND, code::JOB_NOT_FOUND, "no onsite job with that id on this account")
}

fn job_state(why: &str) -> Response {
    api::refuse(StatusCode::CONFLICT, code::JOB_STATE, why)
}

fn bad(why: &str) -> Response {
    api::refuse(StatusCode::BAD_REQUEST, code::BAD_REQUEST, why)
}

/// A text field: trimmed, at most `max` characters; `required` refuses empty.
fn text_field(raw: Option<&str>, name: &str, max: usize, required: bool) -> Result<String, Response> {
    let v = raw.unwrap_or("").trim();
    if required && v.is_empty() {
        return Err(bad(&format!("{name} is required")));
    }
    if v.chars().count() > max {
        return Err(bad(&format!("{name} is too long (at most {max} characters)")));
    }
    Ok(v.to_string())
}

/// The signed-in customer's own job, or the refusal to send.
async fn own_job(state: &AppState, headers: &HeaderMap, raw_id: &str) -> Result<(crate::db::Account, Job), Response> {
    let account = authed_account(state, headers).await?;
    let Ok(job_id) = Uuid::parse_str(raw_id.trim()) else { return Err(job_not_found()) };
    match job_by_id(&state.pool, job_id).await {
        Ok(Some(job)) if job.account_id == account.account_id => Ok((account, job)),
        Ok(_) => Err(job_not_found()),
        Err(e) => Err(api::internal("read an onsite job", e)),
    }
}

async fn customer_reply(state: &AppState, job_id: Uuid) -> Response {
    let job = match job_by_id(&state.pool, job_id).await {
        Ok(Some(j)) => j,
        Ok(None) => return job_not_found(),
        Err(e) => return api::internal("read an onsite job", e),
    };
    match payouts_of(&state.pool, job_id).await {
        Ok(p) => Json(json!({ "ok": true, "job": customer_json(&job, &p, &state.onsite) })).into_response(),
        Err(e) => api::internal("read an onsite job's parts", e),
    }
}

// ----- customer -------------------------------------------------------------

#[derive(Deserialize)]
struct CreateBody {
    agent_id: String,
    #[serde(default)]
    books_id: Option<String>,
    #[serde(default)]
    contact_name: Option<String>,
    #[serde(default)]
    contact_phone: Option<String>,
    #[serde(default)]
    place: Option<String>,
    #[serde(default)]
    needs: Option<String>,
}

async fn customer_create(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    ApiJson(body): ApiJson<CreateBody>,
) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let fields = (|| -> Result<_, Response> {
        Ok((
            text_field(body.contact_name.as_deref(), "contact_name", 100, true)?,
            text_field(body.contact_phone.as_deref(), "contact_phone", 32, true)?,
            text_field(body.place.as_deref(), "place", 300, true)?,
            text_field(body.needs.as_deref(), "needs", 2000, true)?,
        ))
    })();
    let (name, phone, place, needs) = match fields {
        Ok(f) => f,
        Err(r) => return r,
    };
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &body.agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => {
            return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id")
        }
        Err(e) => return api::internal("look up the agent", e),
    };
    let paused = match is_paused(&state.pool, agent.person_id).await {
        Ok(p) => p,
        Err(e) => return api::internal("check the agent", e),
    };
    if paused || !matches!(agent.agent_type.as_str(), "support" | "sales_and_support") {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::AGENT_NOT_ONSITE,
            "this agent does not take onsite jobs",
        );
    }
    let books_id = match body.books_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(raw) => {
            let Ok(id) = Uuid::parse_str(raw) else {
                return api::refuse(StatusCode::BAD_REQUEST, code::INVALID_BOOKS_ID, "books_id is not a shop id");
            };
            match crate::db::book_owned_by(&state.pool, account.account_id, id).await {
                Ok(true) => Some(id),
                Ok(false) => {
                    return api::refuse(StatusCode::NOT_FOUND, code::BOOKS_NOT_FOUND, "no such shop on this account")
                }
                Err(e) => return api::internal("check the shop", e),
            }
        }
    };
    let open: i64 = match sqlx::query_scalar(
        "SELECT count(*) FROM onsite_jobs WHERE account_id = $1 AND status = ANY($2)",
    )
    .bind(account.account_id)
    .bind(OPEN_STATUSES)
    .fetch_one(&state.pool)
    .await
    {
        Ok(n) => n,
        Err(e) => return api::internal("count open onsite jobs", e),
    };
    if open >= MAX_OPEN_JOBS {
        return api::refuse(StatusCode::CONFLICT, code::TOO_MANY_JOBS, "this account already has 5 open onsite jobs");
    }

    let token = new_token();
    let job_id = Uuid::new_v4();
    let mut job_ref = new_job_ref();
    let mut tries = 0;
    loop {
        let res = sqlx::query(
            "INSERT INTO onsite_jobs (job_id, job_ref, account_id, books_id, agent_person_id, contact_name, \
             contact_phone, place, needs, agent_token_sha256) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(job_id)
        .bind(&job_ref)
        .bind(account.account_id)
        .bind(books_id)
        .bind(agent.person_id)
        .bind(&name)
        .bind(&phone)
        .bind(&place)
        .bind(&needs)
        .bind(token_sha(&token))
        .execute(&state.pool)
        .await;
        match res {
            Ok(_) => break,
            Err(e) if tries < 5 && e.as_database_error().and_then(|d| d.code()).as_deref() == Some("23505") => {
                tries += 1;
                job_ref = new_job_ref();
            }
            Err(e) => return api::internal("create an onsite job", e),
        }
    }
    let _ = log_event(&state.pool, job_id, "customer", "requested", &needs).await;

    if let Ok(Some(job)) = job_by_id(&state.pool, job_id).await {
        let link = agent_link(&state.onsite, &token);
        let text = format!(
            "A customer has asked you for onsite help through Khaynjo.\n\n{facts}\n\
Talk to the customer, agree the price, then write it on this private page:\n{link}\n\n\
Gotigin keeps {share}% of the total, travel included; the page shows what you receive. \
Gotigin checks the quote, the customer pays Gotigin, and Gotigin pays you in parts. \
Keep this link to yourself: it is how you see and update the job.\n\n{company}\n",
            facts = job_facts(&job),
            share = f64::from(job_share(&job, &state.onsite)) / 100.0,
            company = state.mail.company_name,
        );
        mail(&state.mail, Some(&job.agent_email), &format!("New onsite job {} for you", job.job_ref), &text).await;
    }
    customer_reply(&state, job_id).await
}

async fn customer_list(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let account = match authed_account(&state, &headers).await {
        Ok(a) => a,
        Err(r) => return r,
    };
    let sql = format!("{JOB_SELECT} WHERE j.account_id = $1 ORDER BY j.created_at DESC LIMIT 50");
    let rows = match sqlx::query(&sql).bind(account.account_id).fetch_all(&state.pool).await {
        Ok(r) => r,
        Err(e) => return api::internal("list onsite jobs", e),
    };
    let mut jobs = Vec::new();
    for r in &rows {
        let job = job_from(r);
        let payouts = match payouts_of(&state.pool, job.job_id).await {
            Ok(p) => p,
            Err(e) => return api::internal("read an onsite job's parts", e),
        };
        jobs.push(customer_json(&job, &payouts, &state.onsite));
    }
    Json(json!({ "ok": true, "jobs": jobs, "rules": rules_json(&state.onsite) })).into_response()
}

/// What the customer page says about how jobs work.
/// The most this job's quote may total before tax.
pub fn job_max(job: &Job, s: &Settings) -> i64 {
    job.max_total_paise.or(job.agent_max_paise).unwrap_or(s.max_total_paise)
}

fn rules_json(s: &Settings) -> Value {
    json!({
        "max_total_paise": s.max_total_paise,
        "default_payout_plan": s.plan.to_string(),
        "max_support_days": s.max_support_days,
        "auto_running_days": s.auto_running_days,
        "refund_gotigin_share": s.refund_gotigin_share,
        "max_open_jobs": MAX_OPEN_JOBS,
    })
}

#[derive(Deserialize, Default)]
struct NoteBody {
    #[serde(default)]
    note: Option<String>,
}

/// Move a job from one of `from` to `to` with `sets` (SQL after SET),
/// logging `kind`. `Ok(false)`: it was not in one of `from`.
async fn transition(
    pool: &PgPool,
    job_id: Uuid,
    from: &[&str],
    to: &str,
    sets: &str,
    note: &str,
    actor: &str,
    kind: &str,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let sql = format!(
        "UPDATE onsite_jobs SET status = $2, last_note = $3, updated_at = now(){sets} \
         WHERE job_id = $1 AND status = ANY($4)"
    );
    let n = sqlx::query(&sql)
        .bind(job_id)
        .bind(to)
        .bind(note)
        .bind(from)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    log_event(&mut *tx, job_id, actor, kind, note).await?;
    tx.commit().await?;
    Ok(true)
}

async fn customer_cancel(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    ApiJson(body): ApiJson<NoteBody>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let note = match text_field(body.note.as_deref(), "note", 2000, false) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match transition(&state.pool, job.job_id, &["requested", "quoted", "approved"], "cancelled", ", closed_at = now()", &note, "customer", "cancelled").await {
        Ok(true) => {}
        Ok(false) => return job_state("only a job not yet paid can be cancelled"),
        Err(e) => return api::internal("cancel an onsite job", e),
    }
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {} was cancelled by the customer", job.job_ref),
        &format!("The customer cancelled job {} before paying. Nothing more to do.\n{}\n", job.job_ref, note),
    )
    .await;
    customer_reply(&state, job.job_id).await
}

async fn customer_requote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    ApiJson(body): ApiJson<NoteBody>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let note = match text_field(body.note.as_deref(), "note", 2000, false) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let sets = ", approved_at = NULL, gotigin_share_bps = NULL, gotigin_paise = NULL, agent_paise = NULL";
    match transition(&state.pool, job.job_id, &["approved"], "requested", sets, &note, "customer", "asked_new_quote").await {
        Ok(true) => {}
        Ok(false) => return job_state("a new quote can be asked only while the quote waits for payment"),
        Err(e) => return api::internal("ask for a new quote", e),
    }
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {}: the customer asks for a new quote", job.job_ref),
        &format!(
            "The customer of job {} asks for a changed quote.\nTheir note: {}\n\nWrite the new quote on your private page (the link in the first mail of this job).\n",
            job.job_ref,
            if note.is_empty() { "(none)" } else { &note }
        ),
    )
    .await;
    customer_reply(&state, job.job_id).await
}

#[derive(Deserialize, Default)]
struct CheckoutBody {
    #[serde(default)]
    provider: Option<String>,
}

/// Which way this API takes a job's payment: Paddle when it is set up with
/// the onsite product, else the sandbox mock where allowed.
fn pick_provider(cfg: &BillingConfig, asked: Option<&str>) -> Result<Provider, Response> {
    let unavailable = || {
        api::refuse(
            StatusCode::SERVICE_UNAVAILABLE,
            code::PROVIDER_UNAVAILABLE,
            "onsite job payments are not set up on this API",
        )
    };
    if !cfg.enabled {
        return Err(api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::BILLING_DISABLED, crate::billing::MSG_BILLING_DISABLED));
    }
    let paddle_ok = cfg.provider_enabled(Provider::Paddle)
        && cfg.paddle_onsite_product_id.as_deref().is_some_and(|p| !p.is_empty());
    let mock_ok = cfg.provider_enabled(Provider::Mock);
    match asked.map(|a| a.trim().to_ascii_lowercase()) {
        Some(a) if a == "paddle" => paddle_ok.then_some(Provider::Paddle).ok_or_else(unavailable),
        Some(a) if a == "mock" => mock_ok.then_some(Provider::Mock).ok_or_else(unavailable),
        Some(_) => Err(bad("provider must be mock or paddle")),
        None if cfg.default_provider == Provider::Mock && mock_ok => Ok(Provider::Mock),
        None if paddle_ok => Ok(Provider::Paddle),
        None if mock_ok => Ok(Provider::Mock),
        None => Err(unavailable()),
    }
}

async fn customer_checkout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    ApiJson(body): ApiJson<CheckoutBody>,
) -> Response {
    let (account, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if job.status != "approved" {
        return job_state("this job cannot be paid now: Gotigin has not approved its quote, or it is paid already");
    }
    let Some(cfg) = state.billing.as_ref() else {
        return api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::BILLING_DISABLED, crate::billing::MSG_BILLING_DISABLED);
    };
    let provider = match pick_provider(cfg, body.provider.as_deref()) {
        Ok(p) => p,
        Err(r) => return r,
    };
    let total = job.total_paise.unwrap_or(0);
    match provider {
        Provider::Mock => Json(json!({
            "ok": true,
            "provider": "mock",
            "job_id": job.job_id.to_string(),
            "total_paise": total,
        }))
        .into_response(),
        Provider::House => job_state("onsite jobs are always paid"),
        Provider::Paddle => match paddle_transaction(cfg, &account, &job).await {
            Ok(txn) => {
                let _ = log_event(&state.pool, job.job_id, "customer", "checkout_opened", &txn).await;
                Json(json!({
                    "ok": true,
                    "provider": "paddle",
                    "transaction_id": txn,
                    "job_id": job.job_id.to_string(),
                    "total_paise": total,
                }))
                .into_response()
            }
            Err(PaddleErr::Refused(why)) => {
                // Paddle answered and would not charge this amount (a 4xx):
                // trying again will not help, so support is told to change
                // the quote with the agent.
                tracing::error!(%why, job = %job.job_ref, "onsite job: Paddle refused the amount");
                let _ = log_event(&state.pool, job.job_id, "payment", "amount_not_payable", &why.chars().take(500).collect::<String>()).await;
                mail_support(
                    &state,
                    &format!("[action] onsite job {}: Paddle refused the amount {}", job.job_ref, rupees(total)),
                    &format!(
                        "The customer pressed Pay on onsite job {} ({} before tax) and Paddle would not create the payment.\n\n\
Paddle said: {why}\n\nSpeak to the customer and the agent, then send the quote back (onsite-jobs.sh send-back {} <note>) for an amount Paddle takes.\n",
                        job.job_ref,
                        rupees(total),
                        job.job_ref,
                    ),
                )
                .await;
                api::refuse(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    code::AMOUNT_NOT_PAYABLE,
                    "the payment service cannot take this amount; support has been told and will contact you",
                )
            }
            Err(PaddleErr::Unavailable(why)) => {
                tracing::error!(%why, job = %job.job_ref, "onsite job: Paddle transaction not made");
                api::refuse(StatusCode::BAD_GATEWAY, code::GATEWAY, "the payment provider did not answer; try again")
            }
        },
    }
}

/// A Paddle transaction for the job's total: Gotigin sells "Khaynjo setup
/// and onsite support", one item, tax added by Paddle. Its custom_data
/// names the job, so the webhook and the confirm find it.
enum PaddleErr {
    /// Paddle answered 4xx (other than auth / rate limits): it will not
    /// charge this; trying again does not help.
    Refused(String),
    /// No answer, a 5xx, or our own setup is missing.
    Unavailable(String),
}

async fn paddle_transaction(cfg: &BillingConfig, account: &crate::db::Account, job: &Job) -> Result<String, PaddleErr> {
    let un = |m: &str| PaddleErr::Unavailable(m.to_string());
    let api_key = cfg.paddle_api_key.as_deref().ok_or_else(|| un("no PADDLE_API_KEY"))?;
    let product_id = cfg.paddle_onsite_product_id.as_deref().ok_or_else(|| un("no PADDLE_ONSITE_PRODUCT_ID"))?;
    let total = job.total_paise.ok_or_else(|| un("job has no total"))?;
    let client = reqwest::Client::new();
    let mut body = json!({
        "items": [{
            "quantity": 1,
            "price": {
                "name": format!("Khaynjo setup and onsite support · job {}", job.job_ref),
                "description": format!("Onsite job {} by Gotigin (agent {}), tax exclusive", job.job_ref, job.agent_id),
                "product_id": product_id,
                "unit_price": { "amount": total.to_string(), "currency_code": "INR" },
                "tax_mode": "external",
                "quantity": { "minimum": 1, "maximum": 1 }
            }
        }],
        "custom_data": {
            "product": "khaynjo",
            "kind": PADDLE_KIND,
            "job_id": job.job_id.to_string(),
            "job_ref": job.job_ref,
            "account_id": account.account_id.to_string(),
            "total_paise": total,
        },
        "collection_mode": "automatic",
    });
    if let Some(email) = account.email.as_deref().filter(|e| e.contains('@')) {
        match paddle::paddle_customer_for(&client, cfg, api_key, email).await {
            Ok(Some(c)) => body["customer_id"] = Value::String(c),
            Ok(None) => {}
            Err(why) => tracing::info!(%why, "paddle: buyer's email not filled in (customer lookup)"),
        }
    }
    let res = client
        .post(format!("{}/transactions", cfg.paddle_api_base))
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .json(&body)
        .send()
        .await
        .map_err(|e| PaddleErr::Unavailable(format!("paddle request failed: {e}")))?;
    let status = res.status();
    let got: Value = res.json().await.map_err(|e| PaddleErr::Unavailable(format!("paddle decode failed: {e}")))?;
    if !status.is_success() {
        let why = format!("paddle transaction error {status}: {got}");
        let ours = matches!(status.as_u16(), 401 | 403 | 404 | 408 | 429);
        return Err(if status.is_client_error() && !ours { PaddleErr::Refused(why) } else { PaddleErr::Unavailable(why) });
    }
    got.pointer("/data/id")
        .and_then(Value::as_str)
        .filter(|id| paddle::is_transaction_id(id))
        .map(str::to_string)
        .ok_or_else(|| PaddleErr::Unavailable("paddle response missing data.id".into()))
}

#[derive(Deserialize)]
struct ConfirmBody {
    transaction_id: String,
}

async fn customer_confirm(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    ApiJson(body): ApiJson<ConfirmBody>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::BILLING_DISABLED, crate::billing::MSG_BILLING_DISABLED);
    };
    let txn_id = body.transaction_id.trim();
    if !paddle::is_transaction_id(txn_id) {
        return api::refuse(StatusCode::BAD_REQUEST, code::INVALID_TRANSACTION_ID, "transaction_id is not a Paddle transaction id");
    }
    let txn = match paddle::fetch_transaction(cfg, txn_id).await {
        Ok(t) => t,
        Err(e) => return e.into_response(),
    };
    if txn.pointer("/custom_data/job_id").and_then(Value::as_str) != Some(job.job_id.to_string().as_str()) {
        return api::refuse(StatusCode::FORBIDDEN, code::TRANSACTION_OTHER_ACCOUNT, "that transaction does not pay this job");
    }
    let status = txn.get("status").and_then(Value::as_str).unwrap_or("");
    if !matches!(status, "completed" | "paid") {
        return api::refuse(StatusCode::BAD_REQUEST, code::PAYMENT_NOT_COMPLETED, "the payment is not completed yet");
    }
    if let Err(r) = settle_payment(&state, job.job_id, Provider::Paddle, txn_id, &txn, "the account page's confirm").await {
        return r;
    }
    customer_reply(&state, job.job_id).await
}

async fn customer_sandbox_complete(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let Some(cfg) = state.billing.as_ref() else {
        return api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::BILLING_DISABLED, crate::billing::MSG_BILLING_DISABLED);
    };
    if !cfg.provider_enabled(Provider::Mock) {
        return api::refuse(StatusCode::BAD_REQUEST, code::PROVIDER_UNAVAILABLE, "the sandbox mock is not set up on this API");
    }
    let reference = format!("mock_job_{}", job.job_id);
    let payload = json!({ "mock": true, "details": { "totals": { "subtotal": job.total_paise.unwrap_or(0).to_string(), "currency_code": "INR" } }, "currency_code": "INR" });
    if let Err(r) = settle_payment(&state, job.job_id, Provider::Mock, &reference, &payload, "sandbox complete").await {
        return r;
    }
    customer_reply(&state, job.job_id).await
}

/// What a completed payment did to its job.
#[derive(Debug, PartialEq, Eq)]
pub enum Paid {
    /// The job is paid now; part 1 of the agent's pay is due.
    Now,
    /// This payment was recorded already (a replay, or webhook and confirm).
    Again,
    /// The job was paid by another payment, or is not waiting for payment
    /// (cancelled, sent back): a person must refund or apply this one.
    NotApplied(String),
    /// Less than the quote, or not in INR: held for a person.
    Short(String),
}

/// Record a completed payment of `job_id`. Writes the agent's parts with
/// part 1 due at once. Every outcome but `Again` is told to support.
pub async fn record_payment(
    pool: &PgPool,
    s: &Settings,
    job_id: Uuid,
    provider: Provider,
    reference: &str,
    txn: &Value,
) -> Result<(Paid, Option<Job>), sqlx::Error> {
    let mut tx = pool.begin().await?;
    let Some(job) = lock_job(&mut tx, job_id).await? else {
        return Ok((Paid::NotApplied("no such job".into()), None));
    };
    if job.payment_ref.as_deref() == Some(reference) {
        return Ok((Paid::Again, Some(job)));
    }
    if job.status != "approved" {
        let why = format!("job {} is {} (paid by {:?})", job.job_ref, job.status, job.payment_ref);
        log_event(&mut *tx, job_id, "payment", "payment_not_applied", &format!("{reference}: {why}")).await?;
        tx.commit().await?;
        return Ok((Paid::NotApplied(why), Some(job)));
    }
    let total = job.total_paise.unwrap_or(0);
    if let Some(why) = paddle::payment_shortfall(total, txn) {
        log_event(&mut *tx, job_id, "payment", "payment_short", &format!("{reference}: {why}")).await?;
        tx.commit().await?;
        return Ok((Paid::Short(why), Some(job)));
    }
    let now = Utc::now();
    sqlx::query(
        "UPDATE onsite_jobs SET status = 'paid', provider = $2, payment_ref = $3, paid_at = $4, \
         paid_payload = $5, updated_at = now() WHERE job_id = $1",
    )
    .bind(job_id)
    .bind(provider.as_str())
    .bind(reference)
    .bind(now)
    .bind(txn)
    .execute(&mut *tx)
    .await?;
    let agent = job.agent_paise.unwrap_or_else(|| split(total, job_share(&job, s)).1);
    // The plan the job was approved with. A part that waits for "running"
    // gets its day when the shop runs (mark_running); with the default
    // plan nothing is due at payment, so an agent who never comes has been
    // paid nothing.
    let plan = job_plan(&job, s);
    for (i, (part, amount)) in plan.0.iter().zip(part_amounts(agent, &plan.bps())).enumerate() {
        let due = (part.anchor == Anchor::Paid).then(|| now + Duration::days(part.days.into()));
        sqlx::query(
            "INSERT INTO onsite_job_payouts (job_id, part_no, part_bps, amount_paise, due_anchor, due_after_days, due_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(job_id)
        .bind(i as i32 + 1)
        .bind(part.bps)
        .bind(amount)
        .bind(part.anchor.as_str())
        .bind(part.days)
        .bind(due)
        .execute(&mut *tx)
        .await?;
    }
    log_event(&mut *tx, job_id, "payment", "paid", &format!("{} {reference}", provider.as_str())).await?;
    tx.commit().await?;
    let job = job_by_id(pool, job_id).await?;
    Ok((Paid::Now, job))
}

/// Record a payment and tell whoever needs to hear. `Err`: the refusal for
/// the caller (a database failure).
async fn settle_payment(
    state: &AppState,
    job_id: Uuid,
    provider: Provider,
    reference: &str,
    txn: &Value,
    found_by: &str,
) -> Result<Paid, Response> {
    let (paid, job) = record_payment(&state.pool, &state.onsite, job_id, provider, reference, txn)
        .await
        .map_err(|e| api::internal("record an onsite job payment", e))?;
    let Some(job) = job else { return Ok(paid) };
    match &paid {
        Paid::Again => {}
        Paid::Now => {
            mail(
                &state.mail,
                job.customer_email.as_deref(),
                &format!("We received your payment for onsite job {}", job.job_ref),
                &format!(
                    "Thank you. Your payment of {} (before tax) for onsite job {} has reached Gotigin.\n\n\
{agent} will now come and do the work. When your shop is running, press \"My shop is running\" on {url}. \
If nobody comes, or you are not satisfied, press \"I'm not satisfied\" there: the agent's payments not yet made stop at once and we look into it.\n\n{company}\n",
                    rupees(job.total_paise.unwrap_or(0)),
                    job.job_ref,
                    agent = job.agent_name,
                    url = state.mail.account_url,
                    company = state.mail.company_name,
                ),
            )
            .await;
            mail(
                &state.mail,
                Some(&job.agent_email),
                &format!("Onsite job {} is paid: go ahead", job.job_ref),
                &format!(
                    "The customer has paid Gotigin for job {}. Go ahead with the work.\n\n{}\n\
When the work is done, press \"Work done\" on your private page. Gotigin pays you by bank or UPI as agreed: \
{}, each part only if there is no open complaint.\n",
                    job.job_ref,
                    job_facts(&job),
                    job_plan(&job, &state.onsite).describe(),
                ),
            )
            .await;
        }
        Paid::NotApplied(why) | Paid::Short(why) => {
            mail_support(
                state,
                &format!("[action] onsite job payment to apply or refund: {reference}"),
                &format!(
                    "A payment for onsite job {} changed nothing: {why}.\nApply it or refund it in Paddle, and write to the payer.\n\nReference: {reference}\nFound by: {found_by}\nCustomer: {}\n",
                    job.job_ref,
                    job.customer_email.as_deref().unwrap_or("(no email)"),
                ),
            )
            .await;
        }
    }
    Ok(paid)
}

/// A Paddle `transaction.completed` whose custom_data names an onsite job
/// (`custom_data.kind = onsite_job`), from the webhook.
pub async fn on_paddle_completed(state: &AppState, data: &Value, event_id: &str) -> Result<(), Response> {
    let Some(job_id) = data
        .pointer("/custom_data/job_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        tracing::warn!(event_id, "paddle: onsite job payment without a job id; nothing applied");
        return Ok(());
    };
    let reference = data.get("id").and_then(Value::as_str).unwrap_or(event_id).to_string();
    settle_payment(state, job_id, Provider::Paddle, &reference, data, "the Paddle webhook").await?;
    Ok(())
}

async fn customer_running(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    match mark_running(&state.pool, job.job_id, "customer", Utc::now()).await {
        Ok(true) => {}
        Ok(false) => return job_state("only a paid job can be marked running"),
        Err(e) => return api::internal("mark an onsite job running", e),
    }
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {}: the customer says the shop is running", job.job_ref),
        &format!(
            "Good work. The customer of job {} says the shop is running. Your {} days of support start today. \
Your pay as agreed: {}, each part only if there is no open complaint.\n",
            job.job_ref,
            job.support_days.unwrap_or(0),
            job_plan(&job, &state.onsite).describe(),
        ),
    )
    .await;
    notify_due(&state).await;
    customer_reply(&state, job.job_id).await
}

/// The shop is running (`by`: customer or auto): each part falls due its
/// days from now. `Ok(false)`: not paid or done.
pub async fn mark_running(pool: &PgPool, job_id: Uuid, by: &str, now: DateTime<Utc>) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let n = sqlx::query(
        "UPDATE onsite_jobs SET status = 'running', running_at = $2, running_by = $3, updated_at = now() \
         WHERE job_id = $1 AND status IN ('paid', 'done')",
    )
    .bind(job_id)
    .bind(now)
    .bind(by)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE onsite_job_payouts SET due_at = $2 + make_interval(days => due_after_days) \
         WHERE job_id = $1 AND status = 'waiting' AND due_anchor = 'running' AND due_at IS NULL",
    )
    .bind(job_id)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    log_event(&mut *tx, job_id, if by == "auto" { "system" } else { "customer" }, "running", by).await?;
    tx.commit().await?;
    Ok(true)
}

#[derive(Deserialize)]
struct ComplaintBody {
    #[serde(default)]
    text: Option<String>,
}

async fn customer_complaint(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_id): Path<String>,
    ApiJson(body): ApiJson<ComplaintBody>,
) -> Response {
    let (_, job) = match own_job(&state, &headers, &job_id).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let text = match text_field(body.text.as_deref(), "text", 2000, true) {
        Ok(t) => t,
        Err(r) => return r,
    };
    match hold_for_complaint(&state.pool, job.job_id, &text).await {
        Ok(true) => {}
        Ok(false) => return job_state("a complaint can be made while some of the agent's pay is not yet paid"),
        Err(e) => return api::internal("record a complaint", e),
    }
    let payouts = payouts_of(&state.pool, job.job_id).await.unwrap_or_default();
    let held = unpaid_paise(&payouts);
    let before_running = job.running_at.is_none();
    mail_support(
        &state,
        &format!(
            "[action] {} on onsite job {}",
            if before_running { "complaint before the shop ran (possible no-show)" } else { "complaint" },
            job.job_ref
        ),
        &format!(
            "The customer of onsite job {} is not satisfied. The agent's unpaid parts ({}) are held.\n{}\
Speak to both sides, then decide (scripts/onsite-jobs.sh): resume, reassign <ref> <agent> to send another agent \
(the first is paused), or refund (only what is not paid to the agent; --no-show refunds everything and pauses the agent).\n\
Nothing is refunded until you decide.\n\nComplaint: {text}\n\n{}Agent: {} <{}>\nCustomer email: {}\n",
            job.job_ref,
            rupees(held),
            match (job.work_done_at, before_running) {
                (_, false) => "The customer had confirmed the shop is running, so this is not a no-show.\n".to_string(),
                (Some(t), true) => format!("The agent said the work was done at {}; the customer had not confirmed the shop runs.\n", t.to_rfc3339()),
                (None, true) => "The agent had not said the work was done.\n".to_string(),
            },
            job_facts(&job),
            job.agent_name,
            job.agent_email,
            job.customer_email.as_deref().unwrap_or("(none)"),
        ),
    )
    .await;
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {}: the customer has complained", job.job_ref),
        &format!(
            "The customer of job {} is not satisfied, so your payments not yet made are on hold while Gotigin looks into it. Gotigin will contact you.\n\nComplaint: {text}\n",
            job.job_ref
        ),
    )
    .await;
    mail(
        &state.mail,
        job.customer_email.as_deref(),
        &format!("We received your complaint about onsite job {}", job.job_ref),
        &format!(
            "We are sorry the job did not go well. The agent's payments not yet made are stopped, and we will contact you.\n\
If we refund, you get back the part not yet paid to the agent: {} before tax now.\n\n{}\n",
            rupees(refund_amount(held, job.gotigin_paise.unwrap_or(0), job.agent_paise.unwrap_or(0), state.onsite.refund_gotigin_share)),
            state.mail.company_name,
        ),
    )
    .await;
    customer_reply(&state, job.job_id).await
}

/// Hold every unpaid part. `Ok(false)`: no complaint is possible now.
pub async fn hold_for_complaint(pool: &PgPool, job_id: Uuid, text: &str) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let Some(job) = lock_job(&mut tx, job_id).await? else { return Ok(false) };
    let payouts = payouts_of(&mut *tx, job_id).await?;
    if !customer_can(&job, &payouts).complain {
        return Ok(false);
    }
    sqlx::query(
        "UPDATE onsite_jobs SET status = 'complaint', status_before_complaint = status, complaint_at = now(), \
         complaint_text = $2, updated_at = now() WHERE job_id = $1",
    )
    .bind(job_id)
    .bind(text)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE onsite_job_payouts SET status = 'held' WHERE job_id = $1 AND status = 'waiting'")
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    log_event(&mut *tx, job_id, "customer", "complaint", text).await?;
    tx.commit().await?;
    Ok(true)
}

// ----- agent ----------------------------------------------------------------

#[derive(Deserialize)]
struct AgentBody {
    token: String,
    #[serde(default)]
    work_paise: Option<i64>,
    #[serde(default)]
    travel_paise: Option<i64>,
    #[serde(default)]
    other_paise: Option<i64>,
    #[serde(default)]
    support_days: Option<i64>,
    #[serde(default)]
    note: Option<String>,
}

async fn agent_job(state: &AppState, token: &str) -> Result<Job, Response> {
    match job_by_token(&state.pool, token).await {
        Ok(Some(job)) => Ok(job),
        Ok(None) => Err(api::refuse(
            StatusCode::NOT_FOUND,
            code::AGENT_LINK_INVALID,
            "this link is not known, or a newer one replaced it",
        )),
        Err(e) => Err(api::internal("read an onsite job by its link", e)),
    }
}

async fn agent_reply(state: &AppState, job_id: Uuid) -> Response {
    let job = match job_by_id(&state.pool, job_id).await {
        Ok(Some(j)) => j,
        Ok(None) => return job_not_found(),
        Err(e) => return api::internal("read an onsite job", e),
    };
    match payouts_of(&state.pool, job_id).await {
        Ok(p) => Json(json!({ "ok": true, "job": agent_json(&job, &p, &state.onsite, Utc::now()) })).into_response(),
        Err(e) => api::internal("read an onsite job's parts", e),
    }
}

async fn agent_view(State(state): State<Arc<AppState>>, ApiJson(body): ApiJson<AgentBody>) -> Response {
    match agent_job(&state, &body.token).await {
        Ok(job) => agent_reply(&state, job.job_id).await,
        Err(r) => r,
    }
}

async fn agent_quote(State(state): State<Arc<AppState>>, ApiJson(body): ApiJson<AgentBody>) -> Response {
    let job = match agent_job(&state, &body.token).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    if !matches!(job.status.as_str(), "requested" | "quoted") {
        return job_state("the quote can be changed only before Gotigin approves it");
    }
    let (work, travel, other) = (body.work_paise.unwrap_or(0), body.travel_paise.unwrap_or(0), body.other_paise.unwrap_or(0));
    let total = match check_quote(work, travel, other) {
        Ok(t) => t,
        Err(why) => return api::refuse(StatusCode::BAD_REQUEST, code::QUOTE_INVALID, &why),
    };
    let max = job_max(&job, &state.onsite);
    if total > max {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::QUOTE_OVER_MAX,
            &format!("the total may be at most {} before tax for this job", rupees(max)),
        );
    }
    let support_days = match body.support_days.map(|d| check_support_days(&state.onsite, d)) {
        Some(Ok(d)) => d,
        Some(Err(why)) => return api::refuse(StatusCode::BAD_REQUEST, code::QUOTE_INVALID, &why),
        None => return api::refuse(StatusCode::BAD_REQUEST, code::QUOTE_INVALID, "say how many days of support the price includes (support_days)"),
    };
    let note = match text_field(body.note.as_deref(), "note", 2000, false) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("quote an onsite job", e),
    };
    let n = sqlx::query(
        "UPDATE onsite_jobs SET status = 'quoted', work_paise = $2, travel_paise = $3, other_paise = $4, \
         total_paise = $5, quote_note = $6, support_days = $7, quoted_at = now(), updated_at = now() \
         WHERE job_id = $1 AND status IN ('requested', 'quoted')",
    )
    .bind(job.job_id)
    .bind(work)
    .bind(travel)
    .bind(other)
    .bind(total)
    .bind(&note)
    .bind(support_days)
    .execute(&mut *tx)
    .await;
    match n {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return job_state("the quote can be changed only before Gotigin approves it"),
        Err(e) => return api::internal("quote an onsite job", e),
    }
    let detail = format!("work={work} travel={travel} other={other} total={total} support_days={support_days} {note}");
    if let Err(e) = log_event(&mut *tx, job.job_id, "agent", "quoted", &detail).await {
        return api::internal("quote an onsite job", e);
    }
    if let Err(e) = tx.commit().await {
        return api::internal("quote an onsite job", e);
    }
    if let Ok(Some(job)) = job_by_id(&state.pool, job.job_id).await {
        let share_bps = job_share(&job, &state.onsite);
        let (g, a) = split(total, share_bps);
        mail_support(
            &state,
            &format!("[action] onsite job {} quote to check: {}", job.job_ref, rupees(total)),
            &format!(
                "Agent {} <{}> quoted onsite job {}.\n\n{}\n{}\nGotigin {}: {}\nAgent: {}\n\n\
Check it with the customer if needed, then approve it or send it back (scripts/onsite-jobs.sh approve {} / send-back {}).\n",
                job.agent_name,
                job.agent_email,
                job.job_ref,
                job_facts(&job),
                quote_lines(&job),
                format!("{}%", f64::from(share_bps) / 100.0),
                rupees(g),
                rupees(a),
                job.job_ref,
                job.job_ref,
            ),
        )
        .await;
    }
    agent_reply(&state, job.job_id).await
}

async fn agent_decline(State(state): State<Arc<AppState>>, ApiJson(body): ApiJson<AgentBody>) -> Response {
    let job = match agent_job(&state, &body.token).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = match text_field(body.note.as_deref(), "note", 2000, false) {
        Ok(n) => n,
        Err(r) => return r,
    };
    match transition(&state.pool, job.job_id, &["requested", "quoted"], "declined", ", closed_at = now()", &note, "agent", "declined").await {
        Ok(true) => {}
        Ok(false) => return job_state("a job can be declined only before Gotigin approves its quote"),
        Err(e) => return api::internal("decline an onsite job", e),
    }
    mail(
        &state.mail,
        job.customer_email.as_deref(),
        &format!("Onsite job {}: the agent cannot take it", job.job_ref),
        &format!(
            "{} cannot take onsite job {}. Nothing was paid. You can ask another agent on {}.\n{}\n",
            job.agent_name,
            job.job_ref,
            state.mail.account_url,
            if note.is_empty() { String::new() } else { format!("Their note: {note}") },
        ),
    )
    .await;
    agent_reply(&state, job.job_id).await
}

async fn agent_done(State(state): State<Arc<AppState>>, ApiJson(body): ApiJson<AgentBody>) -> Response {
    let job = match agent_job(&state, &body.token).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = match text_field(body.note.as_deref(), "note", 2000, false) {
        Ok(n) => n,
        Err(r) => return r,
    };
    let sets = ", work_done_at = now(), work_done_note = $3";
    match transition(&state.pool, job.job_id, &["paid"], "done", sets, &note, "agent", "work_done").await {
        Ok(true) => {}
        Ok(false) => return job_state("work can be marked done only on a paid job"),
        Err(e) => return api::internal("mark an onsite job done", e),
    }
    mail(
        &state.mail,
        job.customer_email.as_deref(),
        &format!("Onsite job {}: the agent says the work is done", job.job_ref),
        &format!(
            "{} says the work of onsite job {} is done.\n{}\n\
Please open {} and press \"My shop is running\", or \"I'm not satisfied\" if something is wrong. \
If you press neither in {} days, we take it that the shop is running.\n\n{}\n",
            job.agent_name,
            job.job_ref,
            if note.is_empty() { String::new() } else { format!("Their note: {note}\n") },
            state.mail.account_url,
            state.onsite.auto_running_days,
            state.mail.company_name,
        ),
    )
    .await;
    agent_reply(&state, job.job_id).await
}

// ----- Gotigin (ops) --------------------------------------------------------

#[derive(Deserialize)]
struct OpsListQuery {
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn ops_job(state: &AppState, headers: &HeaderMap, job_ref: &str) -> Result<Job, Response> {
    require_ops(state, headers)?;
    match job_by_ref(&state.pool, job_ref).await {
        Ok(Some(j)) => Ok(j),
        Ok(None) => Err(api::refuse(StatusCode::NOT_FOUND, code::JOB_NOT_FOUND, "no onsite job with that reference")),
        Err(e) => Err(api::internal("read an onsite job", e)),
    }
}

async fn ops_reply(state: &AppState, job_id: Uuid) -> Response {
    let job = match job_by_id(&state.pool, job_id).await {
        Ok(Some(j)) => j,
        Ok(None) => return job_not_found(),
        Err(e) => return api::internal("read an onsite job", e),
    };
    let payouts = match payouts_of(&state.pool, job_id).await {
        Ok(p) => p,
        Err(e) => return api::internal("read an onsite job's parts", e),
    };
    match ops_json(&state.pool, &job, &payouts, &state.onsite, Utc::now()).await {
        Ok(v) => Json(json!({ "ok": true, "job": v })).into_response(),
        Err(e) => api::internal("read an onsite job's history", e),
    }
}

async fn ops_list(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<OpsListQuery>) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let now = Utc::now();
    let (sql, status) = match q.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // "due": jobs with a part of the agent's pay to make now.
        Some("due") => (
            format!(
                "{JOB_SELECT} WHERE j.status <> 'complaint' AND EXISTS (SELECT 1 FROM onsite_job_payouts o \
                 WHERE o.job_id = j.job_id AND o.status = 'waiting' AND o.due_at <= now()) \
                 ORDER BY j.updated_at DESC LIMIT $1"
            ),
            None,
        ),
        Some("open") => (format!("{JOB_SELECT} WHERE j.status = ANY($2) ORDER BY j.updated_at DESC LIMIT $1"), Some(OPEN_STATUSES.iter().map(|s| s.to_string()).collect::<Vec<_>>())),
        Some(s) => (format!("{JOB_SELECT} WHERE j.status = ANY($2) ORDER BY j.updated_at DESC LIMIT $1"), Some(vec![s.to_string()])),
        None => (format!("{JOB_SELECT} ORDER BY j.updated_at DESC LIMIT $1"), None),
    };
    let mut query = sqlx::query(&sql).bind(limit);
    if let Some(list) = status {
        query = query.bind(list);
    }
    let rows = match query.fetch_all(&state.pool).await {
        Ok(r) => r,
        Err(e) => return api::internal("list onsite jobs", e),
    };
    let mut jobs = Vec::new();
    for r in &rows {
        let job = job_from(r);
        let payouts = payouts_of(&state.pool, job.job_id).await.unwrap_or_default();
        let due: i64 = payouts.iter().filter(|p| p.is_due(now)).map(|p| p.amount_paise).sum();
        jobs.push(json!({
            "job_ref": job.job_ref,
            "status": job.status,
            "agent_id": job.agent_id,
            "customer": job.contact_name,
            "place": job.place,
            "total_paise": job.total_paise,
            "agent_paise": job.agent_paise,
            "due_to_agent_paise": due,
            "unpaid_to_agent_paise": unpaid_paise(&payouts),
            "updated": job.created_at.to_rfc3339(),
        }));
    }
    Json(json!({ "ok": true, "jobs": jobs })).into_response()
}

async fn ops_get(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(job_ref): Path<String>) -> Response {
    match ops_job(&state, &headers, &job_ref).await {
        Ok(job) => ops_reply(&state, job.job_id).await,
        Err(r) => r,
    }
}

#[derive(Deserialize)]
struct ApproveBody {
    #[serde(default)]
    note: Option<String>,
    /// This job's payment plan for the agent, when it differs from the
    /// agent's usual one (e.g. "25@paid,75@running+30").
    #[serde(default)]
    plan: Option<String>,
    /// Gotigin's share for this job only, in percent (e.g. 35), when it
    /// differs from the agent's usual one.
    #[serde(default)]
    gotigin_share_percent: Option<f64>,
}

/// A share in percent (0 to 90, two decimals at most) as basis points.
pub fn share_bps_of(percent: f64) -> Option<i32> {
    if !percent.is_finite() || !(0.0..=90.0).contains(&percent) {
        return None;
    }
    Some((percent * 100.0).round() as i32)
}

async fn ops_approve(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<ApproveBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = body.note.unwrap_or_default();
    let s = &state.onsite;
    let Some(total) = job.total_paise else { return job_state("the job has no quote yet") };
    if total > job_max(&job, s) {
        return api::refuse(
            StatusCode::BAD_REQUEST,
            code::QUOTE_OVER_MAX,
            &format!("the quote is above this job's maximum of {}; allow more first (max) or send it back", rupees(job_max(&job, s))),
        );
    }
    // This job's own share when Gotigin agreed one with the agent, else the
    // agent's usual one, else the default.
    let share_bps = match body.gotigin_share_percent {
        None => job_share(&job, s),
        Some(p) => match share_bps_of(p) {
            Some(b) => b,
            None => return bad("gotigin_share_percent: a number from 0 to 90"),
        },
    };
    let (g, a) = split(total, share_bps);
    let sets = format!(", approved_at = now(), gotigin_share_bps = {share_bps}, gotigin_paise = {g}, agent_paise = {a}");
    let plan = match body.plan.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        None => job_plan(&job, s),
        Some(raw) => match Plan::parse(raw) {
            Some(p) => p,
            None => return bad("plan: parts like 50@running+20,50@running+45 that add up to 100"),
        },
    };
    let kind_detail = format!("share_bps={share_bps} gotigin={g} agent={a} plan={plan} {note}");
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("approve an onsite job", e),
    };
    let sql = format!("UPDATE onsite_jobs SET status = 'approved', last_note = $2, payout_plan = $3, updated_at = now(){sets} WHERE job_id = $1 AND status = 'quoted'");
    match sqlx::query(&sql).bind(job.job_id).bind(&note).bind(plan.to_string()).execute(&mut *tx).await {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return job_state("only a quoted job can be approved"),
        Err(e) => return api::internal("approve an onsite job", e),
    }
    if let Err(e) = log_event(&mut *tx, job.job_id, "gotigin", "approved", &kind_detail).await {
        return api::internal("approve an onsite job", e);
    }
    if let Err(e) = tx.commit().await {
        return api::internal("approve an onsite job", e);
    }
    if let Ok(Some(job)) = job_by_id(&state.pool, job.job_id).await {
        mail(
            &state.mail,
            job.customer_email.as_deref(),
            &format!("Your quote for onsite job {} is ready", job.job_ref),
            &format!(
                "{} has quoted onsite job {} and Gotigin has checked it.\n\n{}\n\
You pay Gotigin, not the agent. Open {} to pay, ask for a change, or cancel.\n\n\
If you are not satisfied with the work, the agent's payments not yet made stop and that part is refunded to you.\n\n{}\n",
                job.agent_name,
                job.job_ref,
                quote_lines(&job),
                state.mail.account_url,
                state.mail.company_name,
            ),
        )
        .await;
        mail(
            &state.mail,
            Some(&job.agent_email),
            &format!("Onsite job {}: Gotigin approved your quote", job.job_ref),
            &format!(
                "Gotigin approved your quote of {} for job {}. You receive {}, paid as agreed: {} (each part only with no open complaint). \
We will tell you when the customer has paid; please wait for that mail before starting.\n",
                rupees(total),
                job.job_ref,
                rupees(a),
                plan.describe(),
            ),
        )
        .await;
    }
    ops_reply(&state, job.job_id).await
}

async fn ops_send_back(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<NoteBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = body.note.unwrap_or_default();
    if note.trim().is_empty() {
        return bad("say what should change (note)");
    }
    match transition(&state.pool, job.job_id, &["quoted"], "requested", "", &note, "gotigin", "sent_back").await {
        Ok(true) => {}
        Ok(false) => return job_state("only a quoted job can be sent back"),
        Err(e) => return api::internal("send an onsite quote back", e),
    }
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {}: please change your quote", job.job_ref),
        &format!("Gotigin sent your quote for job {} back.\n\n{note}\n\nWrite the changed quote on your private page.\n", job.job_ref),
    )
    .await;
    ops_reply(&state, job.job_id).await
}

#[derive(Deserialize)]
struct PaidBody {
    /// Bank / UPI reference of the payment to the agent.
    reference: String,
}

async fn ops_payout_paid(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((job_ref, part)): Path<(String, i32)>,
    ApiJson(body): ApiJson<PaidBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let reference = body.reference.trim();
    if reference.is_empty() || reference.len() > 200 {
        return bad("reference (the bank or UPI reference) is required");
    }
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("record an agent payout", e),
    };
    let n = sqlx::query(
        "UPDATE onsite_job_payouts SET status = 'paid', paid_at = now(), paid_ref = $3 \
         WHERE job_id = $1 AND part_no = $2 AND status = 'waiting' AND due_at <= now() \
         AND (SELECT status FROM onsite_jobs WHERE job_id = $1) <> 'complaint' \
         AND (SELECT COALESCE(SUM(o.amount_paise), 0) FROM onsite_job_payouts o \
              WHERE o.job_id = $1 AND o.status IN ('paid', 'reclaim')) + amount_paise \
             + (SELECT COALESCE(refund_paise, 0) FROM onsite_jobs WHERE job_id = $1) \
             <= (SELECT total_paise FROM onsite_jobs WHERE job_id = $1)",
    )
    .bind(job.job_id)
    .bind(part)
    .bind(reference)
    .execute(&mut *tx)
    .await;
    match n {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => {
            return api::refuse(
                StatusCode::CONFLICT,
                code::PAYOUT_NOT_DUE,
                "that part is not due, is held by a complaint, or was paid already",
            )
        }
        Err(e) => return api::internal("record an agent payout", e),
    }
    let _ = log_event(&mut *tx, job.job_id, "gotigin", "payout_paid", &format!("part {part}: {reference}")).await;
    // Every part paid: the job is finished.
    let left: Result<i64, _> = sqlx::query_scalar(
        "SELECT count(*) FROM onsite_job_payouts WHERE job_id = $1 AND status <> 'paid'",
    )
    .bind(job.job_id)
    .fetch_one(&mut *tx)
    .await;
    if matches!(left, Ok(0)) {
        let _ = sqlx::query("UPDATE onsite_jobs SET status = 'closed', closed_at = now(), updated_at = now() WHERE job_id = $1")
            .bind(job.job_id)
            .execute(&mut *tx)
            .await;
        let _ = log_event(&mut *tx, job.job_id, "system", "closed", "every part paid").await;
    }
    if let Err(e) = tx.commit().await {
        return api::internal("record an agent payout", e);
    }
    let payouts = payouts_of(&state.pool, job.job_id).await.unwrap_or_default();
    if let Some(p) = payouts.iter().find(|p| p.part_no == part) {
        mail(
            &state.mail,
            Some(&job.agent_email),
            &format!("Onsite job {}: part {part} paid", job.job_ref),
            &format!("Gotigin has paid you {} for job {} (part {part}). Reference: {reference}\n", rupees(p.amount_paise), job.job_ref),
        )
        .await;
    }
    ops_reply(&state, job.job_id).await
}

/// A part paid to an agent who never came (no-show refund) came back.
async fn ops_payout_recovered(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((job_ref, part)): Path<(String, i32)>,
    ApiJson(body): ApiJson<PaidBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let reference = body.reference.trim();
    if reference.is_empty() || reference.len() > 200 {
        return bad("reference (the bank or UPI reference) is required");
    }
    match sqlx::query(
        "UPDATE onsite_job_payouts SET status = 'recovered', recovered_at = now(), recovered_ref = $3 \
         WHERE job_id = $1 AND part_no = $2 AND status = 'reclaim'",
    )
    .bind(job.job_id)
    .bind(part)
    .bind(reference)
    .execute(&state.pool)
    .await
    {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return api::refuse(StatusCode::CONFLICT, code::PAYOUT_NOT_DUE, "that part is not one to recover"),
        Err(e) => return api::internal("record a recovered payout", e),
    }
    let _ = log_event(&state.pool, job.job_id, "gotigin", "payout_recovered", &format!("part {part}: {reference}")).await;
    ops_reply(&state, job.job_id).await
}

async fn ops_resume(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<NoteBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = body.note.unwrap_or_default();
    if note.trim().is_empty() {
        return bad("say what was found (note)");
    }
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("resume an onsite job", e),
    };
    let n = sqlx::query(
        "UPDATE onsite_jobs SET status = COALESCE(status_before_complaint, 'paid'), status_before_complaint = NULL, \
         resolved_at = now(), resolution_note = $2, updated_at = now() WHERE job_id = $1 AND status = 'complaint'",
    )
    .bind(job.job_id)
    .bind(&note)
    .execute(&mut *tx)
    .await;
    match n {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return job_state("only a job with a complaint can be resumed"),
        Err(e) => return api::internal("resume an onsite job", e),
    }
    if let Err(e) = sqlx::query("UPDATE onsite_job_payouts SET status = 'waiting' WHERE job_id = $1 AND status = 'held'")
        .bind(job.job_id)
        .execute(&mut *tx)
        .await
    {
        return api::internal("resume an onsite job", e);
    }
    let _ = log_event(&mut *tx, job.job_id, "gotigin", "resumed", &note).await;
    if let Err(e) = tx.commit().await {
        return api::internal("resume an onsite job", e);
    }
    for (to, who) in [(job.customer_email.as_deref(), "customer"), (Some(job.agent_email.as_str()), "agent")] {
        mail(
            &state.mail,
            to,
            &format!("Onsite job {}: the complaint is settled", job.job_ref),
            &format!(
                "Gotigin looked into the complaint on job {} and the job goes on.\n\n{note}\n{}",
                job.job_ref,
                if who == "agent" { "Your remaining parts are paid as before.\n" } else { "" }
            ),
        )
        .await;
    }
    notify_due(&state).await;
    ops_reply(&state, job.job_id).await
}

#[derive(Deserialize)]
struct RefundBody {
    #[serde(default)]
    note: Option<String>,
    /// A refund already made by hand in Paddle's dashboard (`adj_…`): it is
    /// recorded and Paddle is not asked again.
    #[serde(default)]
    adjustment_id: Option<String>,
    /// The agent never came: the whole total goes back (Gotigin's share
    /// too), and what was paid to the agent is to be recovered from them.
    #[serde(default)]
    no_show: bool,
}

async fn ops_refund(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<RefundBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    if job.status != "complaint" {
        return job_state("a refund follows a complaint: only a job with a complaint can be refunded");
    }
    let note = body.note.unwrap_or_default();
    let payouts = match payouts_of(&state.pool, job.job_id).await {
        Ok(p) => p,
        Err(e) => return api::internal("read an onsite job's parts", e),
    };
    let held: i64 = payouts.iter().filter(|p| p.status == "held").map(|p| p.amount_paise).sum();
    let paid_to_agent: i64 = payouts.iter().filter(|p| p.status == "paid").map(|p| p.amount_paise).sum();
    if body.no_show && job.running_at.is_some() {
        return job_state("a no-show refund is only possible before the customer confirmed the shop is running");
    }
    let (kind, amount) = if body.no_show {
        ("no_show", job.total_paise.unwrap_or(0))
    } else {
        ("unpaid_parts", refund_amount(held, job.gotigin_paise.unwrap_or(0), job.agent_paise.unwrap_or(0), state.onsite.refund_gotigin_share))
    };
    if amount <= 0 {
        return job_state("nothing is held, so there is nothing to refund");
    }
    // Never more out than came in: refund + what the agent was paid.
    if amount + paid_to_agent > job.total_paise.unwrap_or(0) {
        return job_state("this refund and what the agent was already paid would come to more than the customer paid");
    }
    let (refund_ref, refund_status) = match (job.provider.as_deref(), body.adjustment_id.as_deref().map(str::trim).filter(|s| !s.is_empty())) {
        (_, Some(adj)) => (adj.to_string(), "recorded".to_string()),
        (Some("mock"), None) => (format!("mock_refund_{}", job.job_id), "approved".to_string()),
        (Some("paddle"), None) => {
            let Some(cfg) = state.billing.as_ref() else {
                return api::refuse(StatusCode::SERVICE_UNAVAILABLE, code::BILLING_DISABLED, crate::billing::MSG_BILLING_DISABLED);
            };
            match paddle_refund(cfg, job.payment_ref.as_deref().unwrap_or(""), amount, &job.job_ref, body.no_show).await {
                Ok(v) => v,
                Err(why) => {
                    tracing::error!(%why, job = %job.job_ref, "onsite refund: Paddle did not take it");
                    return api::refuse(
                        StatusCode::BAD_GATEWAY,
                        code::GATEWAY,
                        "Paddle did not take the refund (see the log). Refund it in Paddle's dashboard and send its adjustment_id",
                    );
                }
            }
        }
        _ => return job_state("the job's payment is not one this API can refund"),
    };
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("record an onsite refund", e),
    };
    let res = sqlx::query(
        "UPDATE onsite_jobs SET status = 'refunded', refund_paise = $2, refund_ref = $3, refund_status = $4, \
         resolved_at = now(), resolution_note = $5, refund_kind = $6, closed_at = now(), updated_at = now() \
         WHERE job_id = $1 AND status = 'complaint'",
    )
    .bind(job.job_id)
    .bind(amount)
    .bind(&refund_ref)
    .bind(&refund_status)
    .bind(&note)
    .bind(kind)
    .execute(&mut *tx)
    .await;
    if let Err(e) = res {
        // Paddle may already be refunding: say so loudly, the reference is in the log.
        tracing::error!(error = %e, refund_ref, job = %job.job_ref, "onsite refund made but NOT recorded");
        return api::internal("record an onsite refund", e);
    }
    let _ = sqlx::query("UPDATE onsite_job_payouts SET status = 'refunded' WHERE job_id = $1 AND status = 'held'")
        .bind(job.job_id)
        .execute(&mut *tx)
        .await;
    if body.no_show {
        let _ = sqlx::query("UPDATE onsite_job_payouts SET status = 'reclaim' WHERE job_id = $1 AND status = 'paid'")
            .bind(job.job_id)
            .execute(&mut *tx)
            .await;
    }
    let _ = log_event(&mut *tx, job.job_id, "gotigin", "refunded", &format!("{kind} {amount} paise {refund_ref} {refund_status} {note}")).await;
    if body.no_show {
        let _ = pause_agent(&mut *tx, job.agent_person_id, &job.job_ref, &format!("no-show on job {}", job.job_ref)).await;
        let _ = log_event(&mut *tx, job.job_id, "gotigin", "agent_paused", &job.agent_id).await;
    }
    if let Err(e) = tx.commit().await {
        tracing::error!(error = %e, refund_ref, job = %job.job_ref, "onsite refund made but NOT recorded");
        return api::internal("record an onsite refund", e);
    }
    mail(
        &state.mail,
        job.customer_email.as_deref(),
        &format!("Refund for onsite job {}", job.job_ref),
        &format!(
            "We looked into your complaint on job {}. We are refunding {} before tax (the tax on it comes back too) to the way you paid. \
It can take a few working days to reach you.\n\n{note}\n\n{}\n",
            job.job_ref,
            rupees(amount),
            state.mail.company_name,
        ),
    )
    .await;
    let agent_text = if body.no_show {
        format!(
            "Gotigin found that the work of job {} was not done (no visit), so the customer got the whole amount back. \
Please pay back the {} Gotigin paid you for this job; Gotigin will contact you about it.\n\n{note}\n",
            job.job_ref,
            rupees(paid_to_agent),
        )
    } else {
        format!(
            "Gotigin looked into the complaint on job {} and refunded the customer the part of your pay not yet made ({}). What was paid to you stays yours.\n\n{note}\n",
            job.job_ref,
            rupees(held),
        )
    };
    mail(&state.mail, Some(&job.agent_email), &format!("Onsite job {} is closed with a refund", job.job_ref), &agent_text).await;
    if body.no_show && paid_to_agent > 0 {
        mail_support(
            &state,
            &format!("[action] recover {} from agent {} (onsite job {})", rupees(paid_to_agent), job.agent_id, job.job_ref),
            &format!(
                "Job {} was refunded in full as a no-show. Gotigin had paid the agent {}. Recover it, then record it: scripts/onsite-jobs.sh recovered {} <part> <reference>\n",
                job.job_ref,
                rupees(paid_to_agent),
                job.job_ref,
            ),
        )
        .await;
    }
    ops_reply(&state, job.job_id).await
}

/// A partial refund of the job's Paddle transaction: `amount` before tax,
/// Paddle adds the tax on it. Live refunds wait for Paddle's approval.
async fn paddle_refund(cfg: &BillingConfig, txn_id: &str, amount: i64, job_ref: &str, no_show: bool) -> Result<(String, String), String> {
    if !paddle::is_transaction_id(txn_id) {
        return Err(format!("not a Paddle transaction: {txn_id:?}"));
    }
    let api_key = cfg.paddle_api_key.as_deref().ok_or("no PADDLE_API_KEY")?;
    let txn = paddle::fetch_transaction(cfg, txn_id).await.map_err(|e| e.message().to_string())?;
    let item = txn
        .pointer("/details/line_items/0")
        .ok_or("the transaction has no line item")?;
    let item_id = item.get("id").and_then(Value::as_str).ok_or("line item without id")?;
    let subtotal: i64 = item
        .pointer("/totals/subtotal")
        .and_then(|v| v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_i64()))
        .unwrap_or(i64::MAX);
    let item_adj = if amount >= subtotal {
        json!({ "item_id": item_id, "type": "full" })
    } else {
        json!({ "item_id": item_id, "type": "partial", "amount": amount.to_string() })
    };
    let body = json!({
        "action": "refund",
        "transaction_id": txn_id,
        "reason": if no_show {
            format!("Onsite job {job_ref}: the agent never came; full refund")
        } else {
            format!("Onsite job {job_ref}: customer not satisfied; refund of the agent's unpaid parts")
        },
        "type": "partial",
        "tax_mode": "external",
        "items": [item_adj],
    });
    let res = reqwest::Client::new()
        .post(format!("{}/adjustments", cfg.paddle_api_base))
        .bearer_auth(api_key)
        .header("Paddle-Version", "1")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("paddle request failed: {e}"))?;
    let status = res.status();
    let got: Value = res.json().await.map_err(|e| format!("paddle decode failed: {e}"))?;
    if !status.is_success() {
        return Err(format!("paddle adjustment error {status}: {got}"));
    }
    let id = got.pointer("/data/id").and_then(Value::as_str).ok_or("no adjustment id")?.to_string();
    let st = got.pointer("/data/status").and_then(Value::as_str).unwrap_or("pending_approval").to_string();
    Ok((id, st))
}

async fn ops_agent_link(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(job_ref): Path<String>) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let token = new_token();
    if let Err(e) = sqlx::query("UPDATE onsite_jobs SET agent_token_sha256 = $2, updated_at = now() WHERE job_id = $1")
        .bind(job.job_id)
        .bind(token_sha(&token))
        .execute(&state.pool)
        .await
    {
        return api::internal("replace an agent link", e);
    }
    let _ = log_event(&state.pool, job.job_id, "gotigin", "agent_link_replaced", "").await;
    let link = agent_link(&state.onsite, &token);
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("New private link for onsite job {}", job.job_ref),
        &format!("Your private page for job {} has a new link; the old one no longer works:\n{link}\n", job.job_ref),
    )
    .await;
    Json(json!({ "ok": true, "job_ref": job.job_ref, "agent_link": link })).into_response()
}

// ---------------------------------------------------------------------------
// Background pass
// ---------------------------------------------------------------------------

/// The loop: one pass now, then every hour.
async fn is_paused(pool: &PgPool, person_id: Uuid) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM onsite_agent_pauses WHERE person_id = $1)")
        .bind(person_id)
        .fetch_one(pool)
        .await
}

async fn pause_agent(ex: impl sqlx::PgExecutor<'_>, person_id: Uuid, job_ref: &str, reason: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO onsite_agent_pauses (person_id, job_ref, reason) VALUES ($1, $2, $3) \
         ON CONFLICT (person_id) DO UPDATE SET paused_at = now(), job_ref = $2, reason = $3",
    )
    .bind(person_id)
    .bind(job_ref)
    .bind(reason)
    .execute(ex)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct ReassignBody {
    agent_id: String,
    #[serde(default)]
    note: Option<String>,
}

/// The agent did not come: give the paid job to another agent, at the same
/// price. The first agent is paused (no new jobs) and their link stops.
async fn ops_reassign(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<ReassignBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let note = body.note.unwrap_or_default();
    let before = if job.status == "complaint" { job.status_before_complaint.as_deref().unwrap_or("") } else { job.status.as_str() };
    if job.running_at.is_some() || !matches!(before, "paid" | "done") {
        return job_state("only a paid job whose shop is not yet running can go to another agent");
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &body.agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    let paused = match is_paused(&state.pool, agent.person_id).await {
        Ok(p) => p,
        Err(e) => return api::internal("check the agent", e),
    };
    if agent.person_id == job.agent_person_id || paused || !matches!(agent.agent_type.as_str(), "support" | "sales_and_support") {
        return api::refuse(StatusCode::BAD_REQUEST, code::AGENT_NOT_ONSITE, "that agent cannot take this job (same agent, paused, or not onsite)");
    }
    let payouts = payouts_of(&state.pool, job.job_id).await.unwrap_or_default();
    if payouts.iter().any(|p| matches!(p.status.as_str(), "paid" | "reclaim")) {
        return job_state("the first agent was already paid a part; settle that first");
    }
    let token = new_token();
    let mut tx = match state.pool.begin().await {
        Ok(t) => t,
        Err(e) => return api::internal("reassign an onsite job", e),
    };
    let res = sqlx::query(
        "UPDATE onsite_jobs SET agent_person_id = $2, agent_token_sha256 = $3, status = 'paid', \
         status_before_complaint = NULL, work_done_at = NULL, work_done_note = '', \
         last_note = $4, resolved_at = now(), resolution_note = $4, updated_at = now() \
         WHERE job_id = $1 AND running_at IS NULL",
    )
    .bind(job.job_id)
    .bind(agent.person_id)
    .bind(token_sha(&token))
    .bind(&note)
    .execute(&mut *tx)
    .await;
    if let Err(e) = res {
        return api::internal("reassign an onsite job", e);
    }
    let _ = sqlx::query("UPDATE onsite_job_payouts SET status = 'waiting', due_at = CASE WHEN due_anchor = 'paid' THEN now() + make_interval(days => due_after_days) END, due_mailed_at = NULL WHERE job_id = $1 AND status IN ('waiting', 'held')")
        .bind(job.job_id)
        .execute(&mut *tx)
        .await;
    let _ = pause_agent(&mut *tx, job.agent_person_id, &job.job_ref, &format!("did not come for job {}", job.job_ref)).await;
    let _ = log_event(&mut *tx, job.job_id, "gotigin", "reassigned", &format!("{} -> {} {note}", job.agent_id, agent.agent_id)).await;
    if let Err(e) = tx.commit().await {
        return api::internal("reassign an onsite job", e);
    }
    let Ok(Some(new_job)) = job_by_id(&state.pool, job.job_id).await else {
        return ops_reply(&state, job.job_id).await;
    };
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {} has gone to another agent", job.job_ref),
        &format!(
            "Gotigin found that you did not come for job {}, so it has gone to another agent and you take no new onsite jobs for now. \
Gotigin will contact you.\n\n{note}\n",
            job.job_ref
        ),
    )
    .await;
    mail(
        &state.mail,
        Some(&new_job.agent_email),
        &format!("Onsite job {} for you (already paid)", job.job_ref),
        &format!(
            "Gotigin has given you onsite job {}. The customer has already paid Gotigin {} before tax for it; you receive {}, in parts.\n\n{}\n\
Your private page: {}\nWhen the work is done, press \"Work done\" there.\n\n{note}\n",
            job.job_ref,
            rupees(new_job.total_paise.unwrap_or(0)),
            rupees(new_job.agent_paise.unwrap_or(0)),
            job_facts(&new_job),
            agent_link(&state.onsite, &token),
        ),
    )
    .await;
    mail(
        &state.mail,
        job.customer_email.as_deref(),
        &format!("Onsite job {}: another agent is coming", job.job_ref),
        &format!(
            "We are sorry the first agent did not come. {} will come instead, for the price you already paid.\n\n{note}\n\n{}\n",
            new_job.agent_name,
            state.mail.company_name,
        ),
    )
    .await;
    ops_reply(&state, job.job_id).await
}

async fn ops_pause(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    ApiJson(body): ApiJson<NoteBody>,
) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    if let Err(e) = pause_agent(&state.pool, agent.person_id, "", body.note.as_deref().unwrap_or("")).await {
        return api::internal("pause an agent", e);
    }
    Json(json!({ "ok": true, "agent_id": agent.agent_id, "paused": true })).into_response()
}

#[derive(Deserialize)]
struct MaxBody {
    /// Rupees before tax; 0 or missing = back to the usual maximum.
    #[serde(default)]
    max_inr: Option<i64>,
    #[serde(default)]
    note: Option<String>,
}

/// Allow one job more (or less) than the usual maximum, before it is
/// approved. Only Gotigin can; the agent's page then shows the new most.
async fn ops_job_max(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(job_ref): Path<String>,
    ApiJson(body): ApiJson<MaxBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let max = match body.max_inr {
        None | Some(0) => None,
        Some(r) if (1..=1_00_00_000).contains(&r) => Some(r * 100),
        Some(_) => return bad("max_inr: rupees from 1 to 1,00,00,000 (0 = the usual maximum)"),
    };
    let n = sqlx::query(
        "UPDATE onsite_jobs SET max_total_paise = $2, updated_at = now() WHERE job_id = $1 AND status IN ('requested', 'quoted')",
    )
    .bind(job.job_id)
    .bind(max)
    .execute(&state.pool)
    .await;
    match n {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return job_state("the maximum can change only before the quote is approved"),
        Err(e) => return api::internal("set a job's maximum", e),
    }
    let shown = rupees(max.unwrap_or(state.onsite.max_total_paise));
    let _ = log_event(&state.pool, job.job_id, "gotigin", "max_changed", &format!("{shown} {}", body.note.unwrap_or_default())).await;
    mail(
        &state.mail,
        Some(&job.agent_email),
        &format!("Onsite job {}: the quote may now be up to {shown}", job.job_ref),
        &format!("Gotigin set the most job {} may cost to {shown} before tax. Open your private page to quote.\n", job.job_ref),
    )
    .await;
    ops_reply(&state, job.job_id).await
}

#[derive(Deserialize)]
struct PlanBody {
    /// Empty: back to the default plan.
    #[serde(default)]
    plan: Option<String>,
}

/// The payment plan agreed with this agent, for their jobs approved from
/// now on (a job keeps the plan it was approved with).
async fn ops_agent_plan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    ApiJson(body): ApiJson<PlanBody>,
) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    let res = match body.plan.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        None => sqlx::query("DELETE FROM onsite_agent_plans WHERE person_id = $1").bind(agent.person_id).execute(&state.pool).await,
        Some(raw) => {
            let Some(plan) = Plan::parse(raw) else {
                return bad("plan: parts like 50@running+20,50@running+45 that add up to 100");
            };
            sqlx::query(
                "INSERT INTO onsite_agent_plans (person_id, plan) VALUES ($1, $2) \
                 ON CONFLICT (person_id) DO UPDATE SET plan = $2, updated_at = now()",
            )
            .bind(agent.person_id)
            .bind(plan.to_string())
            .execute(&state.pool)
            .await
        }
    };
    if let Err(e) = res {
        return api::internal("set an agent's plan", e);
    }
    let plan: Option<String> = sqlx::query_scalar("SELECT plan FROM onsite_agent_plans WHERE person_id = $1")
        .bind(agent.person_id)
        .fetch_optional(&state.pool)
        .await
        .ok()
        .flatten();
    let plan = plan.as_deref().and_then(Plan::parse).unwrap_or_else(|| state.onsite.plan.clone());
    Json(json!({ "ok": true, "agent_id": agent.agent_id, "plan": plan.to_string(), "plan_text": plan.describe() })).into_response()
}

#[derive(Deserialize)]
struct TermsBody {
    /// The agent's name as customers and Gotigin see it (a spelling
    /// fixed). The agent id customers type never changes.
    #[serde(default)]
    display_name: Option<String>,
    /// Gotigin's share of this agent's onsite jobs, in percent (0 to 90).
    #[serde(default)]
    gotigin_share_percent: Option<f64>,
    /// The most this agent's quotes may total before tax, in rupees.
    #[serde(default)]
    max_inr: Option<i64>,
    /// This agent's part of a shop's first cloud year, in percent (0 to 50).
    #[serde(default)]
    sales_percent: Option<f64>,
    /// Back to the default: any of "share", "max", "sales".
    #[serde(default)]
    reset: Vec<String>,
}

/// One agent's terms (share, quote maximum, sales part) as they stand,
/// each with whether it is the agent's own or the default.
async fn terms_json(state: &AppState, person_id: Uuid, agent_id: &str) -> Result<Value, sqlx::Error> {
    let row = sqlx::query("SELECT gotigin_share_bps, max_total_paise, sales_rate_bps FROM agent_terms WHERE person_id = $1")
        .bind(person_id)
        .fetch_optional(&state.pool)
        .await?;
    let get_i32 = |k: &str| row.as_ref().and_then(|r| r.get::<Option<i32>, _>(k));
    let share = get_i32("gotigin_share_bps");
    let max = row.as_ref().and_then(|r| r.get::<Option<i64>, _>("max_total_paise"));
    let sales = get_i32("sales_rate_bps");
    let plan: Option<String> = sqlx::query_scalar("SELECT plan FROM onsite_agent_plans WHERE person_id = $1")
        .bind(person_id)
        .fetch_optional(&state.pool)
        .await?;
    let share_bps = share.unwrap_or(state.onsite.share_bps);
    let plan_now = plan.as_deref().and_then(Plan::parse).unwrap_or_else(|| state.onsite.plan.clone());
    let name: String = sqlx::query_scalar("SELECT display_name FROM internal_people WHERE person_id = $1")
        .bind(person_id)
        .fetch_one(&state.pool)
        .await?;
    Ok(json!({
        "agent_id": agent_id,
        "display_name": name,
        "gotigin_share_percent": f64::from(share_bps) / 100.0,
        "agent_share_percent": f64::from(10_000 - share_bps) / 100.0,
        "share_own": share.is_some(),
        "max_total_paise": max.unwrap_or(state.onsite.max_total_paise),
        "max_own": max.is_some(),
        "sales_percent": f64::from(sales.unwrap_or_else(crate::agents::default_sales_rate_bps)) / 100.0,
        "sales_own": sales.is_some(),
        "payout_plan": plan_now.to_string(),
        "payout_plan_text": plan_now.describe(),
        "plan_own": plan.is_some(),
    }))
}

/// What is agreed with one agent now.
async fn ops_agent_terms_get(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(agent_id): Path<String>) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    match terms_json(&state, agent.person_id, &agent.agent_id).await {
        Ok(v) => Json(json!({ "ok": true, "terms": v })).into_response(),
        Err(e) => api::internal("read an agent's terms", e),
    }
}

/// Set or reset what is agreed with one agent, for what is agreed from now
/// on: onsite jobs approved later, purchases started later. Jobs already
/// approved and purchases already made keep theirs.
async fn ops_agent_terms(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    ApiJson(body): ApiJson<TermsBody>,
) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    {
        let share = match body.gotigin_share_percent.map(share_bps_of) {
            Some(None) => return bad("gotigin_share_percent: a number from 0 to 90"),
            v => v.flatten(),
        };
        let max = match body.max_inr {
            Some(m) if !(1..=1_00_00_000).contains(&m) => return bad("max_inr: whole rupees above 0"),
            m => m.map(|m| m * 100),
        };
        let sales = match body.sales_percent {
            Some(p) if !p.is_finite() || !(0.0..=50.0).contains(&p) => return bad("sales_percent: a number from 0 to 50"),
            p => p.map(|p| (p * 100.0).round() as i32),
        };
        if let Some(name) = body.display_name.as_deref().map(str::trim) {
            if name.is_empty() || name.chars().count() > 100 {
                return bad("display_name: 1 to 100 characters");
            }
            if let Err(e) = sqlx::query("UPDATE internal_people SET display_name = $2, updated_at = now() WHERE person_id = $1")
                .bind(agent.person_id)
                .bind(name)
                .execute(&state.pool)
                .await
            {
                return api::internal("rename an agent", e);
            }
        }
        let mut reset = [false; 3];
        for r in &body.reset {
            match r.trim() {
                "share" => reset[0] = true,
                "max" => reset[1] = true,
                "sales" => reset[2] = true,
                _ => return bad("reset: any of share, max, sales"),
            }
        }
        let res = sqlx::query(
            "INSERT INTO agent_terms (person_id, gotigin_share_bps, max_total_paise, sales_rate_bps) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (person_id) DO UPDATE SET \
               gotigin_share_bps = CASE WHEN $5 THEN NULL ELSE COALESCE($2, agent_terms.gotigin_share_bps) END, \
               max_total_paise = CASE WHEN $6 THEN NULL ELSE COALESCE($3, agent_terms.max_total_paise) END, \
               sales_rate_bps = CASE WHEN $7 THEN NULL ELSE COALESCE($4, agent_terms.sales_rate_bps) END, \
               updated_at = now()",
        )
        .bind(agent.person_id)
        .bind(if reset[0] { None } else { share })
        .bind(if reset[1] { None } else { max })
        .bind(if reset[2] { None } else { sales })
        .bind(reset[0])
        .bind(reset[1])
        .bind(reset[2])
        .execute(&state.pool)
        .await;
        if let Err(e) = res {
            return api::internal("set an agent's terms", e);
        }
    }
    match terms_json(&state, agent.person_id, &agent.agent_id).await {
        Ok(v) => Json(json!({ "ok": true, "terms": v })).into_response(),
        Err(e) => api::internal("read an agent's terms", e),
    }
}

#[derive(Deserialize)]
struct DueBody {
    /// "now", or a time (RFC 3339) agreed with the agent.
    due_at: String,
    #[serde(default)]
    note: Option<String>,
}

/// Move a part earlier or later, as agreed with the agent. It still waits
/// while a complaint is open, and the total paid out still never passes
/// what the customer paid.
async fn ops_payout_due(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((job_ref, part)): Path<(String, i32)>,
    ApiJson(body): ApiJson<DueBody>,
) -> Response {
    let job = match ops_job(&state, &headers, &job_ref).await {
        Ok(j) => j,
        Err(r) => return r,
    };
    let at = match body.due_at.trim() {
        "now" => Utc::now(),
        raw => match DateTime::parse_from_rfc3339(raw) {
            Ok(t) => t.with_timezone(&Utc),
            Err(_) => return bad("due_at: \"now\" or a time like 2027-01-20T10:00:00+05:30"),
        },
    };
    let n = sqlx::query(
        "UPDATE onsite_job_payouts SET due_at = $3, due_mailed_at = NULL WHERE job_id = $1 AND part_no = $2 AND status IN ('waiting', 'held')",
    )
    .bind(job.job_id)
    .bind(part)
    .bind(at)
    .execute(&state.pool)
    .await;
    match n {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return api::refuse(StatusCode::CONFLICT, code::PAYOUT_NOT_DUE, "that part was paid or refunded already"),
        Err(e) => return api::internal("move a part's day", e),
    }
    let _ = log_event(&state.pool, job.job_id, "gotigin", "payout_moved", &format!("part {part} to {} {}", at.to_rfc3339(), body.note.unwrap_or_default())).await;
    ops_reply(&state, job.job_id).await
}

async fn ops_unpause(State(state): State<Arc<AppState>>, headers: HeaderMap, Path(agent_id): Path<String>) -> Response {
    if let Err(r) = require_ops(&state, &headers) {
        return r;
    }
    let agent = match crate::db::active_agent_by_public_id(&state.pool, &agent_id).await {
        Ok(Some(a)) => a,
        Ok(None) => return api::refuse(StatusCode::NOT_FOUND, code::AGENT_NOT_FOUND, "no active agent with that agent id"),
        Err(e) => return api::internal("look up the agent", e),
    };
    if let Err(e) = sqlx::query("DELETE FROM onsite_agent_pauses WHERE person_id = $1").bind(agent.person_id).execute(&state.pool).await {
        return api::internal("unpause an agent", e);
    }
    Json(json!({ "ok": true, "agent_id": agent.agent_id, "paused": false })).into_response()
}

pub async fn run(state: Arc<AppState>) {
    loop {
        if let Err(e) = check_once(&state, Utc::now()).await {
            tracing::warn!(error = %e, "onsite job pass failed");
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

/// A job the agent marked done that the customer left unanswered for
/// `auto_running_days` counts as running; then every newly due part is
/// told to support. Returns how many jobs turned running.
pub async fn check_once(state: &AppState, now: DateTime<Utc>) -> Result<usize, sqlx::Error> {
    let stale: Vec<(Uuid,)> = sqlx::query_as(
        "SELECT job_id FROM onsite_jobs WHERE status = 'done' AND work_done_at <= $1",
    )
    .bind(now - Duration::days(state.onsite.auto_running_days))
    .fetch_all(&state.pool)
    .await?;
    let mut n = 0;
    for (job_id,) in stale {
        if mark_running(&state.pool, job_id, "auto", now).await? {
            n += 1;
        }
    }
    notify_due_at(state, now).await?;
    Ok(n)
}

async fn notify_due(state: &AppState) {
    if let Err(e) = notify_due_at(state, Utc::now()).await {
        tracing::warn!(error = %e, "onsite: due parts not told");
    }
}

/// Mail support once for every part of an agent's pay that is due now.
async fn notify_due_at(state: &AppState, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    let rows = sqlx::query(
        "UPDATE onsite_job_payouts o SET due_mailed_at = $1 FROM onsite_jobs j \
         WHERE o.job_id = j.job_id AND o.status = 'waiting' AND o.due_at <= $1 AND o.due_mailed_at IS NULL \
         AND j.status <> 'complaint' RETURNING o.job_id, o.part_no, o.amount_paise",
    )
    .bind(now)
    .fetch_all(&state.pool)
    .await?;
    for r in rows {
        let job_id: Uuid = r.get("job_id");
        let part: i32 = r.get("part_no");
        let amount: i64 = r.get("amount_paise");
        let Some(job) = job_by_id(&state.pool, job_id).await? else { continue };
        mail_support(
            state,
            &format!("[action] pay agent {} {} for onsite job {} (part {part})", job.agent_id, rupees(amount), job.job_ref),
            &format!(
                "Part {part} of the agent's pay for onsite job {} is due: {}.\nAgent: {} <{}>\n\
Pay it by bank or UPI, then record it: scripts/onsite-jobs.sh paid {} {part} <reference>\n",
                job.job_ref,
                rupees(amount),
                job.agent_name,
                job.agent_email,
                job.job_ref,
            ),
        )
        .await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gotigin_keeps_a_quarter_of_the_whole_total() {
        // The owner's example: ₹12,000 → ₹3,000 Gotigin, ₹9,000 agent.
        assert_eq!(split(12_000_00, 2_500), (3_000_00, 9_000_00));
        // Rounding never loses a paisa.
        for total in [1, 3, 99, 100_01, 12_345_67] {
            let (g, a) = split(total, 2_500);
            assert_eq!(g + a, total);
        }
    }

    #[test]
    fn the_agent_is_paid_in_parts_that_add_up() {
        assert_eq!(part_amounts(9_000_00, &[2_500, 5_000, 2_500]), vec![2_250_00, 4_500_00, 2_250_00]);
        let odd = part_amounts(1_001, &[2_500, 5_000, 2_500]);
        assert_eq!(odd.iter().sum::<i64>(), 1_001);
    }

    #[test]
    fn a_refund_gives_back_only_the_agents_unpaid_part() {
        // Part 1 paid (₹2,250), parts 2 and 3 held (₹6,750).
        assert_eq!(refund_amount(6_750_00, 3_000_00, 9_000_00, false), 6_750_00);
        // With the share setting on, the same fraction of Gotigin's share too.
        assert_eq!(refund_amount(6_750_00, 3_000_00, 9_000_00, true), 6_750_00 + 2_250_00);
    }

    #[test]
    fn plans_must_add_up_to_a_hundred() {
        let p = Plan::parse("50@running+20, 50@running+45").unwrap();
        assert_eq!(p, Plan::owners_default());
        assert_eq!(p.to_string(), "50@running+20,50@running+45");
        let p = Plan::parse("25@paid,75@running+30").unwrap();
        assert_eq!(p.0[0], PlanPart { bps: 2_500, anchor: Anchor::Paid, days: 0 });
        assert_eq!(p.to_string(), "25@paid,75@running+30");
        assert_eq!(p.describe(), "25% at the customer's payment, 75% 30 days after the shop is running");
        assert_eq!(Plan::parse("100@running").unwrap().bps(), vec![10_000]);
        assert_eq!(Plan::parse("33.5@paid+3,66.5@running").unwrap().bps(), vec![3_350, 6_650]);
        for bad in ["25@running,50@running", "50,50", "50@later,50@running", "0@paid,100@running", "100@running+400", "", "x"] {
            assert_eq!(Plan::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn settings_read_the_owners_numbers() {
        let s = Settings::from_lookup(|_| None);
        assert_eq!(s, Settings::default());
        assert_eq!(s.share_bps, 2_500);
        // Owner, 2026-12-25: nothing at the start, 50% on day 20, 50% on day 45.
        assert_eq!(s.plan.to_string(), "50@running+20,50@running+45");
        // Owner, 2026-12-25: a quote may total at most ₹10,000 before tax.
        assert_eq!(s.max_total_paise, 10_000_00);
        let s = Settings::from_lookup(|k| match k {
            "ONSITE_GOTIGIN_SHARE_BPS" => Some("2000".into()),
            "ONSITE_PAYOUT_PLAN" => Some("25@running,75@running+30".into()),
            "ONSITE_MAX_SUPPORT_DAYS" => Some("30".into()),
            "ONSITE_MAX_TOTAL_INR" => Some("25000".into()),
            "ONSITE_REFUND_GOTIGIN_SHARE" => Some("1".into()),
            "ONSITE_AGENT_URL" => Some("http://127.0.0.1:8012/agent-job/".into()),
            _ => None,
        });
        assert_eq!(s.share_bps, 2_000);
        assert_eq!(s.plan.bps(), vec![2_500, 7_500]);
        assert_eq!(s.max_total_paise, 25_000_00);
        assert_eq!(s.max_support_days, 30);
        assert!(s.refund_gotigin_share);
        assert_eq!(s.agent_url, "http://127.0.0.1:8012/agent-job");
        // Nonsense keeps the default.
        let s = Settings::from_lookup(|k| (k == "ONSITE_GOTIGIN_SHARE_BPS" || k == "ONSITE_PAYOUT_PLAN").then(|| "x".into()));
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn quotes_are_checked() {
        assert_eq!(check_quote(9_000_00, 2_000_00, 1_000_00), Ok(12_000_00));
        // No price range (owner): small and very large totals are the
        // customer's and the agent's to agree, and Gotigin's to approve.
        assert_eq!(check_quote(50, 0, 0), Ok(50));
        assert_eq!(check_quote(50_00_00_000_00, 0, 0), Ok(50_00_00_000_00));
        assert!(check_quote(-1, 0, 0).is_err());
        assert!(check_quote(0, 0, 0).is_err());
        assert!(check_quote(i64::MAX, 1, 0).is_err());
    }

    #[test]
    fn rupees_are_written_the_indian_way() {
        assert_eq!(rupees(12_000_00), "₹12,000");
        assert_eq!(rupees(12_34_567_89), "₹12,34,567.89");
        assert_eq!(rupees(999), "₹9.99");
        assert_eq!(rupees(1_00_000_00), "₹1,00,000");
    }

    #[test]
    fn job_refs_are_easy_to_read() {
        for _ in 0..50 {
            let r = new_job_ref();
            assert_eq!(r.len(), 7);
            assert!(r.starts_with('J'));
            assert!(!r[1..].contains(['0', 'O', '1', 'I', 'L']), "{r}");
        }
        let t = new_token();
        assert_eq!(t.len(), 64);
        assert_ne!(token_sha(&t), t);
    }
}
