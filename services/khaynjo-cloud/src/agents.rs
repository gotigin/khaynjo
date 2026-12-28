//! Agent capability + purchase-role attribution (docs/CLOUD_PLANS.md §2.4–2.5).
//!
//! Agent **type** = what the person may offer (stable).
//! Purchase **role** = what the customer picks on that payment (drives %).
//!
//! Since 2026-12-24 only **Sales** (10%, a shop's first live-cloud year) is
//! offered. Onsite support and shop setup are quoted per job instead
//! (CLOUD_PLANS.md §2.4), so the Support and Sales & Support roles are never
//! offered or accepted again. The variants stay so old ledger rows and old
//! requests still parse; `rate_bps` keeps what those rows were written with.

use serde::{Deserialize, Serialize};

/// Capability on the internal agent profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentType {
    Sales,
    Support,
    SalesAndSupport,
}

/// What the customer selects for this payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PurchaseRole {
    Sales,
    Support,
    SalesAndSupport,
}

impl AgentType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sales => "sales",
            Self::Support => "support",
            Self::SalesAndSupport => "sales_and_support",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sales" => Some(Self::Sales),
            "support" => Some(Self::Support),
            "sales_and_support" | "sales-and-support" => Some(Self::SalesAndSupport),
            _ => None,
        }
    }
}

impl PurchaseRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sales => "sales",
            Self::Support => "support",
            Self::SalesAndSupport => "sales_and_support",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "sales" => Some(Self::Sales),
            "support" => Some(Self::Support),
            "sales_and_support" | "sales-and-support" => Some(Self::SalesAndSupport),
            _ => None,
        }
    }

    /// Basis points of selling price (ex-tax list). Only Sales is still
    /// offered; the other two are what old rows were written with.
    pub fn rate_bps(self) -> i32 {
        match self {
            Self::Sales | Self::Support => 1_000,
            Self::SalesAndSupport => 2_000,
        }
    }
}

/// The sales agent's part of a shop's first cloud year when nothing else
/// is agreed with that agent (`SALES_COMMISSION_BPS`, 1000 = 10%; 0 to
/// 5000). Read once. An agent's own rate is in `agent_terms`.
pub fn default_sales_rate_bps() -> i32 {
    static RATE: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    *RATE.get_or_init(|| parse_sales_rate(std::env::var("SALES_COMMISSION_BPS").ok().as_deref()))
}

pub fn parse_sales_rate(raw: Option<&str>) -> i32 {
    match raw.map(str::trim).filter(|v| !v.is_empty()) {
        None => PurchaseRole::Sales.rate_bps(),
        Some(v) => match v.parse::<i32>() {
            Ok(n) if (0..=5_000).contains(&n) => n,
            _ => {
                tracing::error!(value = %v, "SALES_COMMISSION_BPS not understood (0 to 5000); 10% is used");
                PurchaseRole::Sales.rate_bps()
            }
        },
    }
}

/// Roles the customer may pick for this agent + shop state.
///
/// `already_purchased`: shop already has live cloud in term or grace.
/// Only Sales, only on the shop's first live-cloud year, and only for an
/// agent whose type includes sales. Support is quoted per job, never here.
pub fn allowed_purchase_roles(
    agent_type: AgentType,
    already_purchased: bool,
) -> Vec<PurchaseRole> {
    if already_purchased {
        return vec![];
    }
    match agent_type {
        AgentType::Sales | AgentType::SalesAndSupport => vec![PurchaseRole::Sales],
        AgentType::Support => vec![],
    }
}

pub fn role_allowed(
    agent_type: AgentType,
    already_purchased: bool,
    role: PurchaseRole,
) -> bool {
    allowed_purchase_roles(agent_type, already_purchased).contains(&role)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ROLES: [PurchaseRole; 3] = [
        PurchaseRole::Sales,
        PurchaseRole::Support,
        PurchaseRole::SalesAndSupport,
    ];

    #[test]
    fn the_sales_rate_setting() {
        assert_eq!(parse_sales_rate(None), 1_000);
        assert_eq!(parse_sales_rate(Some(" 1500 ")), 1_500);
        assert_eq!(parse_sales_rate(Some("9000")), 1_000);
        assert_eq!(parse_sales_rate(Some("ten")), 1_000);
    }

    #[test]
    fn old_rows_keep_their_rates() {
        assert_eq!(PurchaseRole::Sales.rate_bps(), 1_000);
        assert_eq!(PurchaseRole::Support.rate_bps(), 1_000);
        assert_eq!(PurchaseRole::SalesAndSupport.rate_bps(), 2_000);
    }

    #[test]
    fn sales_agent_first_buy_only() {
        assert_eq!(
            allowed_purchase_roles(AgentType::Sales, false),
            vec![PurchaseRole::Sales]
        );
        assert!(allowed_purchase_roles(AgentType::Sales, true).is_empty());
    }

    #[test]
    fn sales_and_support_agent_offers_sales_only() {
        assert_eq!(
            allowed_purchase_roles(AgentType::SalesAndSupport, false),
            vec![PurchaseRole::Sales]
        );
        assert!(allowed_purchase_roles(AgentType::SalesAndSupport, true).is_empty());
    }

    #[test]
    fn support_agent_has_no_purchase_role() {
        assert!(allowed_purchase_roles(AgentType::Support, false).is_empty());
        assert!(allowed_purchase_roles(AgentType::Support, true).is_empty());
    }

    #[test]
    fn support_roles_are_never_allowed() {
        for agent in [AgentType::Sales, AgentType::Support, AgentType::SalesAndSupport] {
            for already in [false, true] {
                for role in [PurchaseRole::Support, PurchaseRole::SalesAndSupport] {
                    assert!(!role_allowed(agent, already, role), "{agent:?} {already} {role:?}");
                }
            }
        }
        for role in ALL_ROLES {
            assert!(!role_allowed(AgentType::Sales, true, role));
        }
    }
}
