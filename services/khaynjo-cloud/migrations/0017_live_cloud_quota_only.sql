-- Live cloud is priced on storage quota only (owner decision 2026-12-21):
-- ₹5,000/yr ex-tax for 10 GB, then ₹300 per extra GB; speed is not sold.
-- `/v1/plans` reads the minimum from this row. Checkout prices come from
-- src/pricing.rs; rows already bought keep their own price.
-- (Numbered 0017: 0016 is taken by an open change.)

UPDATE plans
SET
    price_inr_paise = 500000,
    quota_gb = 10
WHERE plan_id = 'live_cloud';

INSERT INTO schema_meta (version) VALUES (17) ON CONFLICT DO NOTHING;
