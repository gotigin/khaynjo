-- Live cloud min ₹10,000/yr ex-tax (10 GB + 2.5 Mbps); speed∶data 1∶2.
-- Standalone support_only is no longer sold on self-serve (row kept for
-- existing entitlements / FKs). See docs/CLOUD_PLANS.md 2026-12-15.

UPDATE plans
SET
    price_inr_paise = 1000005,
    title = 'Live cloud',
    quota_gb = 10,
    bandwidth_band = 'configure',
    active = TRUE
WHERE plan_id = 'live_cloud';

UPDATE plans
SET
    active = FALSE,
    price_inr_paise = 0,
    title = 'Dedicated support only (legacy)'
WHERE plan_id = 'support_only';

INSERT INTO schema_meta (version) VALUES (12)
ON CONFLICT (version) DO NOTHING;
