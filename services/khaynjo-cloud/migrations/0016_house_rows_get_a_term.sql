-- House accounts are customers like any other (owner's decision,
-- 2026-12-21): only the price differs. Rows written before that had no end
-- date and no size; give each the term a free checkout writes now: a year
-- from when it started, at the smallest live cloud (10 GB, 2.5 Mbps), price 0.

UPDATE shop_entitlements
SET ends_at = started_at + interval '365 days',
    quota_gb = coalesce(quota_gb, 10),
    speed_mbps = coalesce(speed_mbps, 2.5),
    configured_price_inr_paise = 0
WHERE provider = 'house' AND ends_at IS NULL;

-- A house account's free checkout is a checkout row like any other, with
-- provider 'house' and price 0.
ALTER TABLE billing_checkouts DROP CONSTRAINT IF EXISTS billing_checkouts_provider_chk;
ALTER TABLE billing_checkouts ADD CONSTRAINT billing_checkouts_provider_chk
    CHECK (provider IN ('mock', 'stripe', 'paddle', 'house'));

INSERT INTO schema_meta (version) VALUES (16) ON CONFLICT DO NOTHING;
