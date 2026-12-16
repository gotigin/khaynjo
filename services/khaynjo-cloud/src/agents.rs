//! Agent capability + purchase-role attribution (docs/CLOUD_PLANS.md §2.4–2.5).
//!
//! Agent **type** = what the person may offer (stable).
//! Purchase **role** = what the customer picks on that payment (drives %).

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

    /// Basis points of selling price (ex-tax list).
    pub fn rate_bps(self) -> i32 {
        match self {
            Self::Sales | Self::Support => 1_000,
            Self::SalesAndSupport => 2_000,
        }
    }
}

/// Roles the customer may pick for this agent + shop state.
///
/// `already_purchased`: shop already has live cloud in term or grace.
pub fn allowed_purchase_roles(
    agent_type: AgentType,
    already_purchased: bool,
) -> Vec<PurchaseRole> {
    if already_purchased {
        return match agent_type {
            AgentType::Sales => vec![],
            AgentType::Support | AgentType::SalesAndSupport => vec![PurchaseRole::Support],
        };
    }
    match agent_type {
        AgentType::Sales => vec![PurchaseRole::Sales],
        AgentType::Support => vec![PurchaseRole::Support],
        AgentType::SalesAndSupport => vec![
            PurchaseRole::Sales,
            PurchaseRole::Support,
            PurchaseRole::SalesAndSupport,
        ],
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

    #[test]
    fn rates_are_10_10_20() {
        assert_eq!(PurchaseRole::Sales.rate_bps(), 1_000);
        assert_eq!(PurchaseRole::Support.rate_bps(), 1_000);
        assert_eq!(PurchaseRole::SalesAndSupport.rate_bps(), 2_000);
    }

    #[test]
    fn sales_agent_first_buy() {
        assert_eq!(
            allowed_purchase_roles(AgentType::Sales, false),
            vec![PurchaseRole::Sales]
        );
        assert!(allowed_purchase_roles(AgentType::Sales, true).is_empty());
    }

    #[test]
    fn support_agent_always_support_only() {
        assert_eq!(
            allowed_purchase_roles(AgentType::Support, false),
            vec![PurchaseRole::Support]
        );
        assert_eq!(
            allowed_purchase_roles(AgentType::Support, true),
            vec![PurchaseRole::Support]
        );
    }

    #[test]
    fn sales_and_support_first_buy_offers_all_three() {
        assert_eq!(
            allowed_purchase_roles(AgentType::SalesAndSupport, false),
            vec![
                PurchaseRole::Sales,
                PurchaseRole::Support,
                PurchaseRole::SalesAndSupport,
            ]
        );
    }

    #[test]
    fn already_purchased_hides_sales_roles() {
        assert_eq!(
            allowed_purchase_roles(AgentType::SalesAndSupport, true),
            vec![PurchaseRole::Support]
        );
        assert!(!role_allowed(
            AgentType::SalesAndSupport,
            true,
            PurchaseRole::Sales
        ));
        assert!(!role_allowed(
            AgentType::SalesAndSupport,
            true,
            PurchaseRole::SalesAndSupport
        ));
    }
}
