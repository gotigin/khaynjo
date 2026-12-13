//! Kumkaj Cloud configure pricing — docs/CLOUD_PLANS.md (2026-12-03).
//! Same formulas for all four products; Khaynjo enforces them first.

/// Live cloud seat (not sold alone).
pub const FLOOR_PAISE: i64 = 150_000;
/// ₹300 / GB-yr.
pub const QUOTA_PAISE_PER_GB: i64 = 30_000;
/// ₹600 / Mbps-yr.
pub const SPEED_PAISE_PER_MBPS: i64 = 60_000;
/// Dedicated support (obligatory on live cloud; also sold alone).
pub const SUPPORT_PAISE: i64 = 300_000;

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
        "min_quota_gb": MIN_QUOTA_GB,
        "step_quota_gb": STEP_QUOTA_GB,
        "min_speed_mbps": MIN_SPEED_MBPS,
        "step_speed_mbps": STEP_SPEED_MBPS,
        "min_live_total_paise": min_live_total_paise(),
        "formula": "4500_00 + 300_00*GB + 600_00*Mbps (paise), support included on live",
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
    // ₹600/Mbps = ₹300 per 0.5 Mbps step → half_steps * 30_000 paise.
    let half_steps = (cfg.speed_mbps / STEP_SPEED_MBPS).round() as i64;
    let speed_paise = half_steps
        .checked_mul(SPEED_PAISE_PER_MBPS / 2)
        .ok_or_else(too_big)?;
    let total = FLOOR_PAISE
        .checked_add(quota_paise)
        .and_then(|t| t.checked_add(speed_paise))
        .and_then(|t| t.checked_add(SUPPORT_PAISE))
        .ok_or_else(too_big)?;
    Ok(PriceBreakdown {
        floor_paise: FLOOR_PAISE,
        quota_paise,
        speed_paise,
        support_paise: SUPPORT_PAISE,
        total_paise: total,
    })
}

pub fn support_only_paise() -> i64 {
    SUPPORT_PAISE
}

/// Unused support-only credit toward live cloud: 3000 × (days_left / 365).
pub fn support_credit_paise(days_left: i64) -> i64 {
    if days_left <= 0 {
        return 0;
    }
    let days = days_left.min(365);
    SUPPORT_PAISE.saturating_mul(days) / 365
}

pub fn is_self_serve_offer(plan_id: &str) -> bool {
    matches!(plan_id, OFFER_LIVE_CLOUD | OFFER_SUPPORT_ONLY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn min_live_is_9000_inr() {
        let b = live_cloud_breakdown(LiveConfig {
            quota_gb: 10,
            speed_mbps: 2.5,
        })
        .unwrap();
        assert_eq!(b.total_paise, 900_000);
        assert_eq!(b.floor_paise, 150_000);
        assert_eq!(b.quota_paise, 300_000);
        assert_eq!(b.speed_paise, 150_000);
        assert_eq!(b.support_paise, 300_000);
    }

    #[test]
    fn speed_steps_half_mbps() {
        assert!(normalize_live_config(10, 3.0).is_ok());
        assert!(normalize_live_config(10, 2.5).is_ok());
        assert!(normalize_live_config(10, 2.7).is_err());
        assert!(normalize_live_config(9, 2.5).is_err());
    }

    #[test]
    fn support_credit_full_year() {
        assert_eq!(support_credit_paise(365), SUPPORT_PAISE);
        assert_eq!(support_credit_paise(0), 0);
        assert_eq!(support_credit_paise(100), SUPPORT_PAISE * 100 / 365);
    }

    /// A speed no shop could mean must be refused, not priced. Without a
    /// ceiling 1e19 Mbps overflowed the sum: a total under the minimum, or
    /// zero, in a release build and a panic in a debug one.
    #[test]
    fn absurd_numbers_are_refused_not_priced() {
        for speed in [1e19, f64::INFINITY, f64::NAN, 288230376151711744.0, MAX_SPEED_MBPS + 0.5] {
            let priced = live_cloud_breakdown(LiveConfig { quota_gb: 10, speed_mbps: speed });
            assert!(priced.is_err(), "speed {speed} was priced: {priced:?}");
        }
        for quota in [MAX_QUOTA_GB + 1, i32::MAX] {
            let priced = live_cloud_breakdown(LiveConfig { quota_gb: quota, speed_mbps: 2.5 });
            assert!(priced.is_err(), "quota {quota} was priced: {priced:?}");
        }
        // The largest accepted order is priced exactly — never under the minimum.
        let top = live_cloud_breakdown(LiveConfig { quota_gb: MAX_QUOTA_GB, speed_mbps: MAX_SPEED_MBPS }).unwrap();
        assert_eq!(
            top.total_paise,
            FLOOR_PAISE
                + i64::from(MAX_QUOTA_GB) * QUOTA_PAISE_PER_GB
                + (MAX_SPEED_MBPS as i64) * SPEED_PAISE_PER_MBPS
                + SUPPORT_PAISE
        );
        assert!(top.total_paise > min_live_total_paise());
    }
}
