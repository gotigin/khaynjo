//! House accounts: the company's own accounts (support, staff tests), named
//! by email in `HOUSE_ACCOUNTS`. Every shop a house account owns has live
//! cloud with no end date, and its checkouts complete free, without the
//! payment gateway, agent commission or revenue.
//!
//! An account is a house account only when its sign-in says the email is
//! verified and that email, and the one the account was made with, are on
//! the list. Ownership is the cloud's own `books` row: a house account
//! cannot lend its status to a shop another account registered.
//!
//! The status is written as an ordinary entitlement row (provider `house`,
//! `ends_at` null), so the sync gate, WhatsApp and the shop list read it by
//! the same rules as a paid year. `close_former` ends the rows of an account
//! taken off the list.

use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::FirebaseClaims;
use crate::db::Account;

/// The entitlement `provider` of a house row.
pub const PROVIDER: &str = "house";

/// Who is a house account when `HOUSE_ACCOUNTS` is not set.
pub const DEFAULT_LIST: &str = "support@gotigin.com";

/// The house emails, lower case.
#[derive(Debug, Clone, Default)]
pub struct HouseAccounts(Vec<String>);

impl HouseAccounts {
    /// `HOUSE_ACCOUNTS`: emails separated by commas. Unset: `DEFAULT_LIST`.
    /// Set to `none` or to nothing: no house accounts.
    pub fn from_env() -> Self {
        Self::parse(std::env::var("HOUSE_ACCOUNTS").ok().as_deref())
    }

    pub fn parse(raw: Option<&str>) -> Self {
        let raw = raw.unwrap_or(DEFAULT_LIST).trim();
        if raw.eq_ignore_ascii_case("none") {
            return Self::default();
        }
        Self(
            raw.split(',')
                .map(|e| e.trim().to_ascii_lowercase())
                .filter(|e| e.contains('@'))
                .collect(),
        )
    }

    pub fn emails(&self) -> &[String] {
        &self.0
    }

    fn lists(&self, email: Option<&str>) -> bool {
        email.is_some_and(|e| {
            let e = e.trim().to_ascii_lowercase();
            self.0.iter().any(|h| *h == e)
        })
    }

    /// Whether this sign-in is a house account: verified email, on the list,
    /// and the account's own email is that one too.
    pub fn is_house(&self, claims: &FirebaseClaims, account: &Account) -> bool {
        claims.email_verified
            && self.lists(claims.email.as_deref())
            && self.lists(account.email.as_deref())
            && claims
                .email
                .as_deref()
                .zip(account.email.as_deref())
                .is_some_and(|(a, b)| a.trim().eq_ignore_ascii_case(b.trim()))
    }
}

/// After sign-in: mark a house account as one, and keep its shops live.
pub async fn on_sign_in(
    pool: &PgPool,
    house: &HouseAccounts,
    claims: &FirebaseClaims,
    mut account: Account,
) -> Result<Account, sqlx::Error> {
    if house.is_house(claims, &account) {
        keep_shops_live(pool, account.account_id).await?;
        account.house = true;
    }
    Ok(account)
}

/// Give every shop this account owns an open-ended house row. Rows that are
/// already house rows are left alone, so a signed-in house account costs one
/// statement that writes nothing.
pub async fn keep_shops_live(pool: &PgPool, account_id: Uuid) -> Result<u64, sqlx::Error> {
    let done = sqlx::query(
        r#"
        INSERT INTO shop_entitlements (
            books_id, account_id, plan_id, status, started_at, ends_at,
            provider, external_subscription_id, last_checkout_id,
            quota_gb, speed_mbps, support_included, configured_price_inr_paise
        )
        SELECT b.books_id, b.account_id, 'live_cloud', 'active', now(), NULL,
               $2, NULL, NULL, NULL, NULL, TRUE, 0
        FROM books b
        WHERE b.account_id = $1
        ON CONFLICT (books_id) DO UPDATE SET
            plan_id = EXCLUDED.plan_id,
            status = 'active',
            started_at = EXCLUDED.started_at,
            ends_at = NULL,
            provider = EXCLUDED.provider,
            external_subscription_id = NULL,
            last_checkout_id = NULL,
            quota_gb = NULL,
            speed_mbps = NULL,
            support_included = TRUE,
            configured_price_inr_paise = 0
        WHERE shop_entitlements.account_id = EXCLUDED.account_id
          AND (shop_entitlements.provider IS DISTINCT FROM EXCLUDED.provider
               OR shop_entitlements.status <> 'active'
               OR shop_entitlements.ends_at IS NOT NULL)
        "#,
    )
    .bind(account_id)
    .bind(PROVIDER)
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

/// End, from now, the house rows of accounts that are no longer on the list
/// (an email taken off `HOUSE_ACCOUNTS`). They then run out like any year
/// that ended: grace, then retrieve only.
pub async fn close_former(pool: &PgPool, house: &HouseAccounts) -> Result<u64, sqlx::Error> {
    let done = sqlx::query(
        r#"
        UPDATE shop_entitlements e SET ends_at = now()
        FROM accounts a
        WHERE e.account_id = a.account_id
          AND e.provider = $1
          AND e.ends_at IS NULL
          AND NOT (lower(trim(coalesce(a.email, ''))) = ANY($2))
        "#,
    )
    .bind(PROVIDER)
    .bind(house.emails())
    .execute(pool)
    .await?;
    Ok(done.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(email: Option<&str>, verified: bool) -> FirebaseClaims {
        FirebaseClaims {
            uid: "u".into(),
            email: email.map(str::to_string),
            phone: None,
            name: None,
            email_verified: verified,
        }
    }

    fn account(email: Option<&str>) -> Account {
        Account {
            account_id: Uuid::nil(),
            username: "u".into(),
            email: email.map(str::to_string),
            phone: None,
            display_name: None,
            email_verified_hint: false,
            house: false,
        }
    }

    #[test]
    fn the_list_defaults_to_support_and_can_be_emptied() {
        assert_eq!(HouseAccounts::parse(None).emails(), ["support@gotigin.com"]);
        assert!(HouseAccounts::parse(Some("none")).emails().is_empty());
        assert!(HouseAccounts::parse(Some("  ")).emails().is_empty());
        assert_eq!(
            HouseAccounts::parse(Some(" A@x.test, ,b@y.test,not-an-email")).emails(),
            ["a@x.test", "b@y.test"]
        );
    }

    #[test]
    fn only_a_verified_listed_email_is_a_house_account() {
        let house = HouseAccounts::parse(None);
        let s = Some("support@gotigin.com");
        assert!(house.is_house(&claims(s, true), &account(s)));
        assert!(house.is_house(&claims(Some("Support@Gotigin.com"), true), &account(s)));
        // Not verified: pays like anyone.
        assert!(!house.is_house(&claims(s, false), &account(s)));
        // Not on the list, or no email.
        let other = Some("owner@gotigin.com");
        assert!(!house.is_house(&claims(other, true), &account(other)));
        assert!(!house.is_house(&claims(None, true), &account(None)));
        // Look-alikes are not the house email.
        for near in ["support@gotigin.com.evil.test", "xsupport@gotigin.com", "support@gotigin.co"] {
            assert!(!house.is_house(&claims(Some(near), true), &account(Some(near))), "{near}");
        }
        // The sign-in and the stored account must agree.
        assert!(!house.is_house(&claims(s, true), &account(other)));
        assert!(!house.is_house(&claims(other, true), &account(s)));
        // No list: nobody.
        assert!(!HouseAccounts::parse(Some("none")).is_house(&claims(s, true), &account(s)));
    }
}
