//! Khaynjo Cloud configure pricing — docs/CLOUD_PLANS.md.
//! Same formulas for all four products; Khaynjo enforces them first.
//!
//! Commercial revise 2026-12-15:
//! - Min live cloud **₹10,000**/yr ex-tax at 10 GB + 2.5 Mbps.
//! - Keep the old **speed∶data** component ratio at that floor:
//!   ₹1,500∶₹3,000 = **1∶2** (speed share ∶ data share).
//! - So of ₹10,000: data **⅔** (₹6,666.67 / 10 GB), speed **⅓** (₹3,333.33 / 2.5 Mbps).
//! - Floor + dedicated support are **folded into** those rates (not sold as
//!   separate lines). Standalone `support_only` is no longer a self-serve offer.
//! - One pricing "unit" = 1 GB or 0.5 Mbps; unit = ₹666.67 (66_667 paise).

/// One GB-yr or one 0.5 Mbps-yr step (keeps speed∶data = 1∶2 at the minimum).
pub const UNIT_PAISE: i64 = 66_667;
/// ₹666.67 / GB-yr (= UNIT_PAISE).
pub const QUOTA_PAISE_PER_GB: i64 = UNIT_PAISE;
/// ₹1,333.34 / Mbps-yr (= 2 × UNIT_PAISE).
pub const SPEED_PAISE_PER_MBPS: i64 = UNIT_PAISE * 2;

/// Absorbed into unit rates — kept at 0 so older breakdown JSON stays shaped.
pub const FLOOR_PAISE: i64 = 0;
/// Absorbed into unit rates (kept at 0 so older breakdown JSON stays shaped).
pub const SUPPORT_PAISE: i64 = 0;

pub const MIN_QUOTA_GB: i32 = 10;
pub const STEP_QUOTA_GB: i32 = 1;
pub const MIN_SPEED_MBPS: f64 = 2.5;
pub const STEP_SPEED_MBPS: f64 = 0.5;

/// Sanity ceilings — far above any purchase and not a product limit (the
/// shop page has its own slider range). A larger number is a mistake or an
/// attack, never an order; refusing it keeps every sum inside the integer
/// range.
pub const MAX_QUOTA_GB: i32 = 1_000_000;
pub const MAX_SPEED_MBPS: f64 = 100_000.0;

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
        "floor_paise": FLOOR_PAISE,
        "quota_paise_per_gb": QUOTA_PAISE_PER_GB,
        "speed_paise_per_mbps": SPEED_PAISE_PER_MBPS,
        "support_paise": SUPPORT_PAISE,
        "unit_paise": UNIT_PAISE,
        "min_quota_gb": MIN_QUOTA_GB,
        "step_quota_gb": STEP_QUOTA_GB,
        "min_speed_mbps": MIN_SPEED_MBPS,
        "step_speed_mbps": STEP_SPEED_MBPS,
        "min_live_total_paise": min_live_total_paise(),
        "speed_to_data_ratio_at_min": "1:2",
        "formula": "unit=66667 paise; total=(GB + Mbps/0.5)*unit (floor+support folded in; min ≈ ₹10,000)",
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

pub fn normalize_live_config(quota_gb: i32, speed_mbps: f64) -> Result<LiveConfig, String> {
    if quota_gb < MIN_QUOTA_GB {
        return Err(format!("quota_gb must be >= {MIN_QUOTA_GB}"));
    }
    if quota_gb > MAX_QUOTA_GB {
        return Err(format!("quota_gb must be <= {MAX_QUOTA_GB}"));
    }
    if quota_gb % STEP_QUOTA_GB != 0 {
        return Err(format!("quota_gb must step by {STEP_QUOTA_GB} GB"));
    }
    if !(speed_mbps >= MIN_SPEED_MBPS) {
        return Err(format!("speed_mbps must be >= {MIN_SPEED_MBPS}"));
    }
    // Not a number, infinite, or beyond the ceiling: refused before any
    // arithmetic (an infinite speed passes every comparison below).
    if !speed_mbps.is_finite() || speed_mbps > MAX_SPEED_MBPS {
        return Err(format!("speed_mbps must be <= {MAX_SPEED_MBPS}"));
    }
    let half_steps = (speed_mbps / STEP_SPEED_MBPS).round();
    let snapped = half_steps * STEP_SPEED_MBPS;
    if (snapped - speed_mbps).abs() > 1e-6 {
        // (The sentence goes to the client as it is: limits only, never
        // the number that was sent.)
        return Err(format!("speed_mbps must step by {STEP_SPEED_MBPS}"));
    }
    if snapped < MIN_SPEED_MBPS {
        return Err(format!("speed_mbps must be >= {MIN_SPEED_MBPS}"));
    }
    Ok(LiveConfig {
        quota_gb,
        speed_mbps: snapped,
    })
}

pub fn live_cloud_breakdown(cfg: LiveConfig) -> Result<PriceBreakdown, String> {
    let cfg = normalize_live_config(cfg.quota_gb, cfg.speed_mbps)?;
    // Checked sums: an overflow is a refusal, never a wrapped (smaller) price.
    let too_big = || "price is out of range".to_string();
    let quota_paise = i64::from(cfg.quota_gb)
        .checked_mul(QUOTA_PAISE_PER_GB)
        .ok_or_else(too_big)?;
    // 0.5 Mbps step = one UNIT (same as 1 GB) so min speed∶data stays 1∶2.
    let half_steps = (cfg.speed_mbps / STEP_SPEED_MBPS).round() as i64;
    let speed_paise = half_steps.checked_mul(UNIT_PAISE).ok_or_else(too_big)?;
    let total = quota_paise.checked_add(speed_paise).ok_or_else(too_big)?;
    Ok(PriceBreakdown {
        floor_paise: FLOOR_PAISE,
        quota_paise,
        speed_paise,
        support_paise: SUPPORT_PAISE,
        total_paise: total,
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
    fn min_live_is_about_10000_inr_with_1_to_2_speed_data_ratio() {
        let b = live_cloud_breakdown(LiveConfig {
            quota_gb: 10,
            speed_mbps: 2.5,
        })
        .unwrap();
        // 15 units × 66_667 = 1_000_005 paise (₹10,000.05).
        assert_eq!(b.total_paise, 1_000_005);
        assert_eq!(b.floor_paise, 0);
        assert_eq!(b.support_paise, 0);
        assert_eq!(b.quota_paise, 666_670);
        assert_eq!(b.speed_paise, 333_335);
        // Speed∶data = 1∶2 at the minimum.
        assert_eq!(b.speed_paise * 2, b.quota_paise);
    }

    #[test]
    fn requested_combos_follow_the_ratio() {
        let cases = [
            (10, 2.5, 1_000_005),
            (20, 2.5, 1_666_675),
            (20, 5.0, 2_000_010),
            (25, 5.0, 2_333_345),
            (40, 5.0, 3_333_350),
            (50, 5.0, 4_000_020),
            (40, 10.0, 4_000_020),
        ];
        for (gb, mbps, want) in cases {
            let b = live_cloud_breakdown(LiveConfig {
                quota_gb: gb,
                speed_mbps: mbps,
            })
            .unwrap();
            assert_eq!(b.total_paise, want, "{gb} GB + {mbps} Mbps");
        }
    }

    #[test]
    fn speed_steps_half_mbps() {
        assert!(normalize_live_config(10, 3.0).is_ok());
        assert!(normalize_live_config(10, 2.5).is_ok());
        assert!(normalize_live_config(10, 2.7).is_err());
        assert!(normalize_live_config(9, 2.5).is_err());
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

    /// A speed no shop could mean must be refused, not priced. Without a
    /// ceiling 1e19 Mbps overflowed the sum: a total under the minimum, or
    /// zero, in a release build and a panic in a debug one.
    #[test]
    fn absurd_numbers_are_refused_not_priced() {
        for speed in [
            1e19,
            f64::INFINITY,
            f64::NAN,
            288230376151711744.0,
            MAX_SPEED_MBPS + 0.5,
        ] {
            let priced = live_cloud_breakdown(LiveConfig {
                quota_gb: 10,
                speed_mbps: speed,
            });
            assert!(priced.is_err(), "speed {speed} was priced: {priced:?}");
        }
        for quota in [MAX_QUOTA_GB + 1, i32::MAX] {
            let priced = live_cloud_breakdown(LiveConfig {
                quota_gb: quota,
                speed_mbps: 2.5,
            });
            assert!(priced.is_err(), "quota {quota} was priced: {priced:?}");
        }
        // The largest accepted order is priced exactly — never under the minimum.
        let top = live_cloud_breakdown(LiveConfig {
            quota_gb: MAX_QUOTA_GB,
            speed_mbps: MAX_SPEED_MBPS,
        })
        .unwrap();
        let half_steps = (MAX_SPEED_MBPS / STEP_SPEED_MBPS).round() as i64;
        assert_eq!(
            top.total_paise,
            i64::from(MAX_QUOTA_GB) * QUOTA_PAISE_PER_GB + half_steps * UNIT_PAISE
        );
        assert!(top.total_paise > min_live_total_paise());
    }
}
