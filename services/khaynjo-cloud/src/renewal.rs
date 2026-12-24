//! Emails that carry the pay link (owner decision 2026-12-23). Google Play
//! lets an app that sells nothing inside name the website only, without a
//! link, but developers may write to their users outside the app about
//! other ways to pay. So the cloud sends the link:
//!
//! - once, when a shop made on a device is first linked to an account
//!   ([`shop_linked`], from `POST /v1/sync/books`);
//! - 30, 7 and 1 days before the shop's paid year ends ([`run`]).
//!
//! Every mail goes to the account's own email; one that has none gets none.

use chrono::{DateTime, Duration, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::mail::MailConfig;

/// How long before the end of the year each reminder goes, in days.
pub const REMINDER_DAYS: [i32; 3] = [30, 7, 1];

/// How often the reminder check runs.
const CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// The reminder due for a year that ends at `ends_at`: the nearest window
/// it has entered (30, 7 or 1 days). A year bought with 5 days left gets
/// only the 7-day one, never the 30-day one late. `None`: not yet 30 days
/// away, or already over.
pub fn due_reminder(ends_at: DateTime<Utc>, now: DateTime<Utc>) -> Option<i32> {
    let left = ends_at - now;
    if left <= Duration::zero() {
        return None;
    }
    REMINDER_DAYS
        .iter()
        .rev()
        .copied()
        .find(|d| left <= Duration::days(i64::from(*d)))
}

/// A shop was first linked to `to`'s account: tell its owner where its
/// cloud year is bought. Best-effort; a failure is logged.
pub async fn shop_linked(mail: MailConfig, to: Option<String>, books_id: Uuid, shop: Option<String>) {
    let Some(to) = to.filter(|e| e.contains('@')) else { return };
    match crate::mail::send_shop_linked(&mail, &to, &books_id.to_string(), shop.as_deref()).await {
        Ok(()) => tracing::info!(%books_id, "shop linked mail sent"),
        Err(e) => tracing::warn!(%books_id, error = %e, "shop linked mail not sent"),
    }
}

/// The reminder loop: one check now, then every hour.
pub async fn run(pool: PgPool, mail: MailConfig) {
    loop {
        match check_once(&pool, &mail, Utc::now()).await {
            Ok(0) => {}
            Ok(n) => tracing::info!(sent = n, "renewal reminders sent"),
            Err(e) => tracing::warn!(error = %e, "renewal reminder check failed"),
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

/// Send every reminder due at `now` that has not gone yet. Returns how many
/// were sent.
pub async fn check_once(pool: &PgPool, mail: &MailConfig, now: DateTime<Utc>) -> Result<usize, String> {
    let rows = sqlx::query(
        r#"
        SELECT e.books_id, e.ends_at, b.display_name, a.email
        FROM shop_entitlements e
        JOIN plans p ON p.plan_id = e.plan_id
        JOIN books b ON b.books_id = e.books_id
        JOIN accounts a ON a.account_id = b.account_id
        WHERE e.status = 'active'
          AND p.includes_live_cloud
          AND e.ends_at IS NOT NULL
          AND e.ends_at > $1
          AND e.ends_at <= $1 + make_interval(days => $2)
          AND a.email IS NOT NULL
          AND a.deleted_at IS NULL
        "#,
    )
    .bind(now)
    .bind(REMINDER_DAYS[0])
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut sent = 0;
    for row in rows {
        let books_id: Uuid = row.get("books_id");
        let ends_at: DateTime<Utc> = row.get("ends_at");
        let shop: Option<String> = row.get("display_name");
        let email: String = row.get("email");
        let Some(days) = due_reminder(ends_at, now) else { continue };
        // Claim it first: of two servers, one sends.
        let claimed = sqlx::query(
            "INSERT INTO renewal_reminders (books_id, ends_at, days_before) VALUES ($1, $2, $3) \
             ON CONFLICT DO NOTHING",
        )
        .bind(books_id)
        .bind(ends_at)
        .bind(days as i16)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?
        .rows_affected()
            == 1;
        if !claimed {
            continue;
        }
        let ends = ends_at.to_rfc3339();
        match crate::mail::send_renewal_reminder(mail, &email, &books_id.to_string(), shop.as_deref(), &ends, days).await
        {
            Ok(()) => sent += 1,
            Err(e) => {
                tracing::warn!(%books_id, days, error = %e, "renewal reminder not sent; will try again");
                sqlx::query("DELETE FROM renewal_reminders WHERE books_id = $1 AND ends_at = $2 AND days_before = $3")
                    .bind(books_id)
                    .bind(ends_at)
                    .bind(days as i16)
                    .execute(pool)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_window_is_due() {
        let now = Utc::now();
        let at = |d: i64, h: i64| now + Duration::days(d) + Duration::hours(h);
        assert_eq!(due_reminder(at(31, 0), now), None);
        assert_eq!(due_reminder(at(30, 0), now), Some(30));
        assert_eq!(due_reminder(at(8, 0), now), Some(30));
        assert_eq!(due_reminder(at(7, 0), now), Some(7));
        assert_eq!(due_reminder(at(5, 0), now), Some(7));
        assert_eq!(due_reminder(at(1, 0), now), Some(1));
        assert_eq!(due_reminder(at(0, 2), now), Some(1));
        assert_eq!(due_reminder(at(0, 0), now), None);
        assert_eq!(due_reminder(at(-1, 0), now), None);
    }

    /// KHAYNJO_TEST_DATABASE_URL=postgres://… cargo test -- --ignored pg_
    #[tokio::test]
    #[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
    async fn pg_each_reminder_goes_once_and_a_failed_one_again() {
        let url = std::env::var("KHAYNJO_TEST_DATABASE_URL").expect("KHAYNJO_TEST_DATABASE_URL");
        let pool = crate::db::connect_and_migrate(&url).await.unwrap();
        let shop = |email: Option<String>, plan: &'static str, ends: DateTime<Utc>| {
            let pool = pool.clone();
            async move {
                let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
                sqlx::query("INSERT INTO accounts (account_id, firebase_uid, username, email, auth_issuer) VALUES ($1, $2, $3, $4, 'test')")
                    .bind(a).bind(format!("uid-{a}")).bind(format!("user-{a}")).bind(email)
                    .execute(&pool).await.unwrap();
                sqlx::query("INSERT INTO books (books_id, account_id, display_name) VALUES ($1, $2, 'Tea Stall')")
                    .bind(b).bind(a).execute(&pool).await.unwrap();
                sqlx::query("INSERT INTO shop_entitlements (books_id, account_id, plan_id, ends_at) VALUES ($1, $2, $3, $4)")
                    .bind(b).bind(a).bind(plan).bind(ends).execute(&pool).await.unwrap();
                b
            }
        };
        let sent_for = |b: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_scalar::<_, i16>("SELECT days_before FROM renewal_reminders WHERE books_id = $1 ORDER BY days_before")
                    .bind(b).fetch_all(&pool).await.unwrap()
            }
        };
        let now = Utc::now();
        // A fresh database per run (the suite's rule), but other tests leave
        // shops behind: count only this test's own rows.
        let paid = shop(Some("owner@example.com".into()), "live_cloud", now + Duration::days(5)).await;
        let far = shop(Some("far@example.com".into()), "live_cloud", now + Duration::days(200)).await;
        let no_mail = shop(None, "live_cloud", now + Duration::days(5)).await;
        let ended = shop(Some("ended@example.com".into()), "live_cloud", now - Duration::days(1)).await;

        let quiet = crate::mail::MailConfig { enabled: false, ..crate::mail::MailConfig::from_env() };
        check_once(&pool, &quiet, now).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![7], "5 days left: the 7-day one, not a late 30-day one");
        for b in [far, no_mail, ended] {
            assert!(sent_for(b).await.is_empty(), "{b}");
        }
        // The next hour sends nothing new.
        check_once(&pool, &quiet, now + Duration::hours(1)).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![7]);

        // A mail that fails is not marked sent, so it goes at the next check.
        let late = now + Duration::days(4) + Duration::hours(13);
        let broken = crate::mail::MailConfig {
            enabled: true,
            smtp_url: Some("smtp://127.0.0.1:9".into()),
            ..crate::mail::MailConfig::from_env()
        };
        check_once(&pool, &broken, late).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![7]);
        check_once(&pool, &quiet, late).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![1, 7]);

        // Renewed: the new end date gets its own reminders later.
        sqlx::query("UPDATE shop_entitlements SET ends_at = ends_at + interval '365 days' WHERE books_id = $1")
            .bind(paid).execute(&pool).await.unwrap();
        check_once(&pool, &quiet, late).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![1, 7]);
        check_once(&pool, &quiet, now + Duration::days(345)).await.unwrap();
        assert_eq!(sent_for(paid).await, vec![1, 7, 30]);
    }
}
