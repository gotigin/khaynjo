//! Khaynjo Cloud configure pricing — docs/CLOUD_PLANS.md.
//! Same formulas for all four products; Khaynjo enforces them first.
//!
//! Owner decision 2026-12-21 (replaces the GB + Mbps unit formula of
//! 2026-12-15): live cloud is priced on **storage quota only**.
//! - **₹5,000**/yr ex-tax for the first **10 GB** (the minimum).
//! - **₹300**/yr ex-tax for each extra GB.
//! - Speed is **not sold**: it costs us nothing on its own (data sent is
//!   what costs, and the quota bounds it). Older clients still send a
//!   `speed_mbps`; it is accepted, never priced, and stored as the old
//!   minimum so rows keep their shape.

/// ₹5,000 / yr for the base quota (10 GB).
pub const BASE_PAISE: i64 = 500_000;
/// ₹300 / GB-yr above the base quota.
pub const QUOTA_PAISE_PER_GB: i64 = 30_000;
/// Speed is not priced (kept for the public JSON shape).
pub const SPEED_PAISE_PER_MBPS: i64 = 0;

/// Absorbed into the base — kept at 0 so older breakdown JSON stays shaped.
pub const FLOOR_PAISE: i64 = 0;
/// Absorbed into the base (kept at 0 so older breakdown JSON stays shaped).
pub const SUPPORT_PAISE: i64 = 0;

pub const MIN_QUOTA_GB: i32 = 10;
pub const STEP_QUOTA_GB: i32 = 1;
/// Stored on new rows for shape only; never priced or enforced.
pub const MIN_SPEED_MBPS: f64 = 2.5;

/// Sanity ceiling — far above any purchase and not a product limit (the
/// shop page has its own slider range). A larger number is a mistake or an
/// attack, never an order; refusing it keeps every sum inside the integer
/// range.
pub const MAX_QUOTA_GB: i32 = 1_000_000;

pub const OFFER_FREE: &str = "free";
pub const OFFER_LIVE_CLOUD: &str = "live_cloud";
/// Legacy id only — not sold through self-serve checkout anymore.
pub const OFFER_SUPPORT_ONLY: &str = "support_only";
pub const OFFER_CUSTOM: &str = "custom";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveConfig {
    pub quota_gb: i32,
    pub speed_mbps: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceBreakdown {
    pub floor_paise: i64,
    pub quota_paise: i64,
    pub speed_paise: i64,
    pub support_paise: i64,
    pub total_paise: i64,
}

pub fn pricing_public_json() -> serde_json::Value {
    serde_json::json!({
        "currency": "INR",
        "tax": "exclusive",
        "base_paise": BASE_PAISE,
        "base_quota_gb": MIN_QUOTA_GB,
        "quota_paise_per_gb": QUOTA_PAISE_PER_GB,
        "speed_paise_per_mbps": SPEED_PAISE_PER_MBPS,
        "floor_paise": FLOOR_PAISE,
        "support_paise": SUPPORT_PAISE,
        "min_quota_gb": MIN_QUOTA_GB,
        "step_quota_gb": STEP_QUOTA_GB,
        "min_live_total_paise": min_live_total_paise(),
        "speed_priced": false,
        "formula": "total = 500000 paise for 10 GB + 30000 paise per extra GB (quota only; speed not sold)",
    })
}

pub fn min_live_total_paise() -> i64 {
    live_cloud_breakdown(LiveConfig {
        quota_gb: MIN_QUOTA_GB,
        speed_mbps: MIN_SPEED_MBPS,
    })
    .expect("min live config is valid")
    .total_paise
}

/// A quota as it can be bought. `speed_mbps` is whatever an older client
/// sent; it is ignored (speed is not sold) and the stored value is always
/// [`MIN_SPEED_MBPS`].
pub fn normalize_live_config(quota_gb: i32, _speed_mbps: f64) -> Result<LiveConfig, String> {
    if quota_gb < MIN_QUOTA_GB {
        return Err(format!("quota_gb must be >= {MIN_QUOTA_GB}"));
    }
    if quota_gb > MAX_QUOTA_GB {
        return Err(format!("quota_gb must be <= {MAX_QUOTA_GB}"));
    }
    if quota_gb % STEP_QUOTA_GB != 0 {
        return Err(format!("quota_gb must step by {STEP_QUOTA_GB} GB"));
    }
    Ok(LiveConfig {
        quota_gb,
        speed_mbps: MIN_SPEED_MBPS,
    })
}

pub fn live_cloud_breakdown(cfg: LiveConfig) -> Result<PriceBreakdown, String> {
    let cfg = normalize_live_config(cfg.quota_gb, cfg.speed_mbps)?;
    // Checked sums: an overflow is a refusal, never a wrapped (smaller) price.
    let too_big = || "price is out of range".to_string();
    let extra_gb = i64::from(cfg.quota_gb - MIN_QUOTA_GB);
    let quota_paise = extra_gb
        .checked_mul(QUOTA_PAISE_PER_GB)
        .and_then(|x| x.checked_add(BASE_PAISE))
        .ok_or_else(too_big)?;
    Ok(PriceBreakdown {
        floor_paise: FLOOR_PAISE,
        quota_paise,
        speed_paise: 0,
        support_paise: SUPPORT_PAISE,
        total_paise: quota_paise,
    })
}

/// Legacy helper — standalone support is not sold; returns 0.
pub fn support_only_paise() -> i64 {
    0
}

/// Unused support-only credit toward live cloud. Always 0 now that
/// `support_only` is not sold (existing rows may still exist in the DB).
pub fn support_credit_paise(_days_left: i64) -> i64 {
    0
}

pub fn is_self_serve_offer(plan_id: &str) -> bool {
    matches!(plan_id, OFFER_LIVE_CLOUD)
}

/// Offers a checkout row of this service may name, so a payment for it is
/// recorded: what self-serve sells today, and `support_only`, sold until
/// 2026-12-15. A support-only checkout made before then can still be paid
/// (an open gateway page, a late or repeated webhook); its payment must be
/// activated or kept as superseded, never refused — a refusal left money
/// taken with nothing on record. New checkouts ask `is_self_serve_offer`.
pub fn is_checkout_offer(plan_id: &str) -> bool {
    is_self_serve_offer(plan_id) || plan_id == OFFER_SUPPORT_ONLY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_live_is_5000_inr_for_10_gb() {
        let b = live_cloud_breakdown(LiveConfig {
            quota_gb: 10,
            speed_mbps: 2.5,
        })
        .unwrap();
        assert_eq!(b.total_paise, 500_000);
        assert_eq!(b.quota_paise, 500_000);
        assert_eq!((b.floor_paise, b.speed_paise, b.support_paise), (0, 0, 0));
        assert_eq!(min_live_total_paise(), 500_000);
    }

    #[test]
    fn each_extra_gb_adds_300_inr_and_speed_never_changes_the_price() {
        let cases = [(10, 500_000), (11, 530_000), (20, 800_000), (25, 950_000), (50, 1_700_000)];
        for (gb, want) in cases {
            for mbps in [0.0, 2.5, 2.7, 10.0, 1e19, f64::NAN, f64::INFINITY] {
                let b = live_cloud_breakdown(LiveConfig {
                    quota_gb: gb,
                    speed_mbps: mbps,
                })
                .unwrap();
                assert_eq!(b.total_paise, want, "{gb} GB at {mbps} Mbps");
            }
        }
    }

    #[test]
    fn quota_has_a_minimum_and_speed_is_stored_as_the_old_minimum() {
        assert!(normalize_live_config(9, 2.5).is_err());
        assert_eq!(normalize_live_config(12, 7.5).unwrap().speed_mbps, MIN_SPEED_MBPS);
    }

    #[test]
    fn support_credit_is_zero_without_support_only_sku() {
        assert_eq!(support_credit_paise(365), 0);
        assert_eq!(support_credit_paise(0), 0);
        assert_eq!(support_only_paise(), 0);
        assert!(is_self_serve_offer(OFFER_LIVE_CLOUD));
        assert!(!is_self_serve_offer(OFFER_SUPPORT_ONLY));
    }

    /// Support only is not sold, but a checkout of it made before 2026-12-15
    /// is still paid for: activation knows the offer, checkout does not.
    #[test]
    fn a_legacy_support_checkout_is_still_an_offer_a_payment_may_name() {
        assert!(is_checkout_offer(OFFER_LIVE_CLOUD));
        assert!(is_checkout_offer(OFFER_SUPPORT_ONLY));
        assert!(!is_self_serve_offer(OFFER_SUPPORT_ONLY));
        for never in [OFFER_FREE, OFFER_CUSTOM, "", "Live_Cloud", "support"] {
            assert!(!is_checkout_offer(never), "{never}");
        }
    }

    /// A quota no shop could mean must be refused, not priced; the largest
    /// accepted one is priced exactly, never wrapped below the minimum.
    #[test]
    fn absurd_numbers_are_refused_not_priced() {
        for quota in [MAX_QUOTA_GB + 1, i32::MAX] {
            let priced = live_cloud_breakdown(LiveConfig {
                quota_gb: quota,
                speed_mbps: 2.5,
            });
            assert!(priced.is_err(), "quota {quota} was priced: {priced:?}");
        }
        let top = live_cloud_breakdown(LiveConfig {
            quota_gb: MAX_QUOTA_GB,
            speed_mbps: f64::INFINITY,
        })
        .unwrap();
        assert_eq!(
            top.total_paise,
            BASE_PAISE + i64::from(MAX_QUOTA_GB - MIN_QUOTA_GB) * QUOTA_PAISE_PER_GB
        );
        assert!(top.total_paise > min_live_total_paise());
    }
}
