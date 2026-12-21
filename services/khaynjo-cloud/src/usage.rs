//! Metering: what each shop stores against its quota, and what the cloud
//! sends it (owner plan, 2026-12-21).
//!
//! - **Stored**: every accepted event adds its payload text plus
//!   [`EVENT_OVERHEAD_BYTES`]; destroying the cloud copy sets it to 0.
//!   Going over the quota never refuses a push (the business never stops):
//!   it alerts.
//! - **Sent**: each pull is split by the age of what it sends. Changes from
//!   the last [`FRESH_DAYS`] days are normal sync ("new"), never limited.
//!   Older history sent again is a "copy" (a restore, a new Server, a device
//!   that was away for long). Copies have a yearly allowance of
//!   [`COPY_ALLOWANCE_PER_QUOTA`] × the quota; past it they are slowed to
//!   [`SLOW_BITS_PER_SEC`], never refused.
//! - **Alerts**: support and the shop's owner are mailed when storage or the
//!   copy allowance reaches 80% and 100%; support again once a day while it
//!   stays over 100%. The status route shows the same to the app.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::Row;
use std::time::Duration;
use uuid::Uuid;

use crate::mail::MailConfig;

/// Bytes counted for an event's row besides its payload text.
pub const EVENT_OVERHEAD_BYTES: i64 = 200;
/// Events younger than this are normal sync when sent, never a copy.
pub const FRESH_DAYS: i64 = 30;
/// Yearly copy allowance, in multiples of the shop's quota.
pub const COPY_ALLOWANCE_PER_QUOTA: i64 = 4;
/// How fast copies go once the year's allowance is used.
pub const SLOW_BITS_PER_SEC: i64 = 2_000_000;
/// The longest one pull is held back.
pub const MAX_SLOW: Duration = Duration::from_secs(30);
/// One GB of quota, in bytes (binary GB: the customer gets the larger one).
pub const GB: i64 = 1 << 30;
/// Quota used when a shop's row names none (the smallest that is sold).
pub const DEFAULT_QUOTA_GB: i64 = 10;

/// The alert level for `used` of `limit`: 0, 80 or 100.
pub fn level(used: i64, limit: i64) -> i16 {
    if limit <= 0 {
        return 0;
    }
    // used/limit >= 1.0, or >= 0.8, in integers.
    if used >= limit {
        100
    } else if used.saturating_mul(10) >= limit.saturating_mul(8) {
        80
    } else {
        0
    }
}

pub fn quota_bytes(quota_gb: Option<i32>) -> i64 {
    quota_gb.map(i64::from).filter(|g| *g > 0).unwrap_or(DEFAULT_QUOTA_GB).saturating_mul(GB)
}

pub fn copy_allowance_bytes(quota_gb: Option<i32>) -> i64 {
    quota_bytes(quota_gb).saturating_mul(COPY_ALLOWANCE_PER_QUOTA)
}

/// How long to hold a pull that sends `copy_now` copy bytes, when the year's
/// copies came to `copy_after` with it. Only the part past the allowance is
/// slowed, at [`SLOW_BITS_PER_SEC`], and never more than [`MAX_SLOW`].
pub fn slow_delay(copy_now: i64, copy_after: i64, allowance: i64) -> Duration {
    let over = (copy_after - allowance).min(copy_now).max(0);
    if over == 0 {
        return Duration::ZERO;
    }
    let ms = over.saturating_mul(8).saturating_mul(1000) / SLOW_BITS_PER_SEC;
    Duration::from_millis(ms as u64).min(MAX_SLOW)
}

/// Add the bytes of newly stored events, in the push's transaction.
pub async fn add_stored(
    conn: &mut sqlx::PgConnection,
    books_id: Uuid,
    bytes: i64,
) -> Result<(), sqlx::Error> {
    if bytes == 0 {
        return Ok(());
    }
    sqlx::query(
        r#"
        INSERT INTO shop_usage (books_id, stored_bytes) VALUES ($1, $2)
        ON CONFLICT (books_id) DO UPDATE SET
            stored_bytes = shop_usage.stored_bytes + EXCLUDED.stored_bytes,
            updated_at = now()
        "#,
    )
    .bind(books_id)
    .bind(bytes)
    .execute(conn)
    .await?;
    Ok(())
}

/// Count bytes a pull sent. The allowance year starts again when the shop's
/// paid term changed (`term_ends_at`, a renewal) or after 365 days. Returns
/// the year's copy bytes with this pull.
pub async fn add_sent(
    pool: &sqlx::PgPool,
    books_id: Uuid,
    new_bytes: i64,
    copy_bytes: i64,
    term_ends_at: Option<DateTime<Utc>>,
) -> Result<i64, sqlx::Error> {
    // Every SET expression reads the row as it was: `restart` is asked of
    // the old row each time.
    const RESTART: &str = "(shop_usage.period_term_ends_at IS DISTINCT FROM EXCLUDED.period_term_ends_at \
        OR shop_usage.period_started_at < now() - interval '365 days')";
    let sql = format!(
        r#"
        INSERT INTO shop_usage (books_id, sent_new_bytes, sent_copy_bytes, period_term_ends_at)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (books_id) DO UPDATE SET
            sent_new_bytes = CASE WHEN {r} THEN EXCLUDED.sent_new_bytes
                ELSE shop_usage.sent_new_bytes + EXCLUDED.sent_new_bytes END,
            sent_copy_bytes = CASE WHEN {r} THEN EXCLUDED.sent_copy_bytes
                ELSE shop_usage.sent_copy_bytes + EXCLUDED.sent_copy_bytes END,
            copy_alert_level = CASE WHEN {r} THEN 0 ELSE shop_usage.copy_alert_level END,
            copy_alerted_at = CASE WHEN {r} THEN NULL ELSE shop_usage.copy_alerted_at END,
            period_started_at = CASE WHEN {r} THEN now() ELSE shop_usage.period_started_at END,
            period_term_ends_at = EXCLUDED.period_term_ends_at,
            updated_at = now()
        RETURNING sent_copy_bytes
        "#,
        r = RESTART
    );
    let copy_after: i64 = sqlx::query_scalar(&sql)
    .bind(books_id)
    .bind(new_bytes)
    .bind(copy_bytes)
    .bind(term_ends_at)
    .fetch_one(pool)
    .await?;
    Ok(copy_after)
}

/// A shop's usage as the status route shows it.
#[derive(Debug, Serialize, PartialEq)]
pub struct UsageOut {
    pub stored_bytes: i64,
    pub quota_bytes: i64,
    /// 0, 80 or 100: how full the quota is.
    pub storage_level: i16,
    pub copy_bytes: i64,
    pub copy_allowance_bytes: i64,
    pub copy_level: i16,
    /// Copies (old history sent again) are slowed now.
    pub copies_slowed: bool,
    pub period_started_at: Option<String>,
}

pub fn view(
    stored: i64,
    copy: i64,
    period_started_at: Option<DateTime<Utc>>,
    quota_gb: Option<i32>,
) -> UsageOut {
    let quota = quota_bytes(quota_gb);
    let allowance = copy_allowance_bytes(quota_gb);
    UsageOut {
        stored_bytes: stored,
        quota_bytes: quota,
        storage_level: level(stored, quota),
        copy_bytes: copy,
        copy_allowance_bytes: allowance,
        copy_level: level(copy, allowance),
        copies_slowed: copy >= allowance,
        period_started_at: period_started_at.map(|t| t.to_rfc3339()),
    }
}

/// Read a shop's usage row (zeros when it has none).
pub async fn read(
    pool: &sqlx::PgPool,
    books_id: Uuid,
    quota_gb: Option<i32>,
) -> Result<UsageOut, sqlx::Error> {
    let row = sqlx::query(
        "SELECT stored_bytes, sent_copy_bytes, period_started_at FROM shop_usage WHERE books_id = $1",
    )
    .bind(books_id)
    .fetch_optional(pool)
    .await?;
    Ok(match row {
        Some(r) => view(
            r.get("stored_bytes"),
            r.get("sent_copy_bytes"),
            Some(r.get("period_started_at")),
            quota_gb,
        ),
        None => view(0, 0, None, quota_gb),
    })
}

/// Which limit an alert is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Storage,
    Copies,
}

/// What to send for one limit: `Some(level)` when the level rose since the
/// last alert, or it is 100 and support was last told a day or more ago.
/// `owner` is whether the owner gets it too (only when the level rose).
pub fn alert_due(
    now_level: i16,
    last_level: i16,
    last_at: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<(i16, bool)> {
    if now_level > last_level {
        return Some((now_level, true));
    }
    if now_level == 100 && last_at.is_none_or(|t| now - t >= chrono::Duration::hours(24)) {
        return Some((100, false));
    }
    None
}

/// Check both limits of a shop and send what is due. Runs after a push or
/// pull answered, off the request. A level that fell (the owner cleared
/// history, or a new year began) is written down so the next rise alerts
/// again. Errors are logged; the next check tries again.
pub async fn check_alerts(pool: sqlx::PgPool, mail: MailConfig, books_id: Uuid) {
    if let Err(e) = check_alerts_inner(&pool, &mail, books_id).await {
        tracing::warn!(%books_id, error = %e, "usage alert check failed; tried again next time");
    }
}

async fn check_alerts_inner(pool: &sqlx::PgPool, mail: &MailConfig, books_id: Uuid) -> Result<(), String> {
    let row = sqlx::query(
        r#"
        SELECT u.stored_bytes, u.sent_copy_bytes,
               u.storage_alert_level, u.storage_alerted_at,
               u.copy_alert_level, u.copy_alerted_at,
               b.display_name, a.email, e.quota_gb
        FROM shop_usage u
        JOIN books b ON b.books_id = u.books_id
        JOIN accounts a ON a.account_id = b.account_id
        LEFT JOIN shop_entitlements e ON e.books_id = u.books_id
        WHERE u.books_id = $1
        "#,
    )
    .bind(books_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    let Some(row) = row else { return Ok(()) };
    let quota_gb: Option<i32> = row.get("quota_gb");
    let shop: Option<String> = row.get("display_name");
    let owner: Option<String> = row.get("email");
    let now = Utc::now();
    for kind in [Kind::Storage, Kind::Copies] {
        let (used, limit, last_level, last_at, col) = match kind {
            Kind::Storage => (
                row.get::<i64, _>("stored_bytes"),
                quota_bytes(quota_gb),
                row.get::<i16, _>("storage_alert_level"),
                row.get::<Option<DateTime<Utc>>, _>("storage_alerted_at"),
                "storage",
            ),
            Kind::Copies => (
                row.get::<i64, _>("sent_copy_bytes"),
                copy_allowance_bytes(quota_gb),
                row.get::<i16, _>("copy_alert_level"),
                row.get::<Option<DateTime<Utc>>, _>("copy_alerted_at"),
                "copy",
            ),
        };
        let now_level = level(used, limit);
        if now_level < last_level {
            // Fell back: remember it, so a new rise alerts again.
            sqlx::query(&format!(
                "UPDATE shop_usage SET {col}_alert_level = $2 WHERE books_id = $1 AND {col}_alert_level = $3"
            ))
            .bind(books_id)
            .bind(now_level)
            .bind(last_level)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
            continue;
        }
        let Some((lvl, tell_owner)) = alert_due(now_level, last_level, last_at, now) else { continue };
        // Claim the alert first, so two checks at once send it once.
        let claimed = sqlx::query(&format!(
            "UPDATE shop_usage SET {col}_alert_level = $2, {col}_alerted_at = now() \
             WHERE books_id = $1 AND {col}_alert_level = $3 \
             AND {col}_alerted_at IS NOT DISTINCT FROM $4"
        ))
        .bind(books_id)
        .bind(lvl)
        .bind(last_level)
        .bind(last_at)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?
        .rows_affected()
            == 1;
        if !claimed {
            continue;
        }
        let owner_to = if tell_owner { owner.as_deref() } else { None };
        if let Err(e) =
            crate::mail::send_usage_alert(mail, owner_to, &books_id.to_string(), shop.as_deref(), kind, lvl, used, limit)
                .await
        {
            tracing::warn!(%books_id, ?kind, error = %e, "usage alert not (fully) sent");
        } else {
            tracing::warn!(%books_id, ?kind, level = lvl, used, limit, "usage alert sent");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_0_80_100() {
        assert_eq!(level(0, 100), 0);
        assert_eq!(level(79, 100), 0);
        assert_eq!(level(80, 100), 80);
        assert_eq!(level(99, 100), 80);
        assert_eq!(level(100, 100), 100);
        assert_eq!(level(500, 100), 100);
        assert_eq!(level(5, 0), 0);
        assert_eq!(level(i64::MAX, i64::MAX), 100);
    }

    #[test]
    fn quota_and_allowance() {
        assert_eq!(quota_bytes(Some(10)), 10 * GB);
        assert_eq!(quota_bytes(None), 10 * GB);
        assert_eq!(quota_bytes(Some(0)), 10 * GB);
        assert_eq!(copy_allowance_bytes(Some(10)), 40 * GB);
        // Each extra GB of quota adds 4 GB of copies.
        assert_eq!(copy_allowance_bytes(Some(11)) - copy_allowance_bytes(Some(10)), 4 * GB);
    }

    #[test]
    fn only_copies_past_the_allowance_are_slowed() {
        let a = 40 * GB;
        // Under the allowance: no wait.
        assert_eq!(slow_delay(1_000_000, a - 1, a), Duration::ZERO);
        // Exactly at it: none past it.
        assert_eq!(slow_delay(1_000_000, a, a), Duration::ZERO);
        // 250 KB past it at 2 Mbps: 1 s.
        assert_eq!(slow_delay(250_000, a + 250_000, a), Duration::from_secs(1));
        // A pull that crosses it is slowed only for its part past it.
        assert_eq!(slow_delay(1_000_000, a + 250_000, a), Duration::from_secs(1));
        // Capped.
        assert_eq!(slow_delay(100_000_000, a + 100_000_000, a), MAX_SLOW);
        // No copy bytes in this pull: never slowed, even over.
        assert_eq!(slow_delay(0, a * 2, a), Duration::ZERO);
    }

    #[test]
    fn alerts_on_a_rise_and_daily_when_over() {
        let now = Utc::now();
        assert_eq!(alert_due(0, 0, None, now), None);
        assert_eq!(alert_due(80, 0, None, now), Some((80, true)));
        assert_eq!(alert_due(80, 80, Some(now), now), None);
        assert_eq!(alert_due(100, 80, Some(now), now), Some((100, true)));
        assert_eq!(alert_due(100, 0, None, now), Some((100, true)));
        // Still over: support once a day, not the owner.
        assert_eq!(alert_due(100, 100, Some(now - chrono::Duration::hours(3)), now), None);
        assert_eq!(alert_due(100, 100, Some(now - chrono::Duration::hours(24)), now), Some((100, false)));
    }

    #[test]
    fn the_view_a_client_reads() {
        let v = view(9 * GB, 41 * GB, None, Some(10));
        assert_eq!(v.storage_level, 80);
        assert_eq!(v.copy_level, 100);
        assert!(v.copies_slowed);
        let v = view(0, 0, None, Some(20));
        assert_eq!((v.quota_bytes, v.copy_allowance_bytes), (20 * GB, 80 * GB));
        assert!(!v.copies_slowed);
    }
}
