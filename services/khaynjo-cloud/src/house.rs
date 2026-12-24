//! House accounts: the company's own accounts (support, staff tests), named
//! by email in `HOUSE_ACCOUNTS`. A house account is a customer like any
//! other (owner's decision, 2026-12-21): its shops have no cloud until it
//! buys, a year bought ends like anyone's, and it renews the same way. The
//! one difference is the price: its checkouts complete at once for 0,
//! without the payment gateway, revenue or agent commission
//! (`billing::house_checkout`).
//!
//! An account is a house account only when its sign-in says the email is
//! verified and that email, and the one the account was made with, are on
//! the list. Ownership is the cloud's own `books` row: a house account
//! cannot lend its status to a shop another account registered.
//!
//! What it buys is written by the same activation as a paid checkout
//! (provider `house`, price 0, a year from now or from the end of the year
//! in force), so the sync gate, WhatsApp, the shop list and the end date
//! read it by the same rules as a paid year. Taking an email off the list
//! changes nothing already bought: the next year is paid for.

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

/// After sign-in: mark a house account as one (its checkouts are free).
/// Nothing is written: its shops get cloud only by buying, as anyone's do.
pub fn on_sign_in(house: &HouseAccounts, claims: &FirebaseClaims, mut account: Account) -> Account {
    if house.is_house(claims, &account) {
        account.house = true;
    }
    account
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn claims(email: Option<&str>, verified: bool) -> FirebaseClaims {
        FirebaseClaims {
            uid: "u".into(),
            email: email.map(str::to_string),
            phone: None,
            name: None,
            email_verified: verified,
            auth_time: None,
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
