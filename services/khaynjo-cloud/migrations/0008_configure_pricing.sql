-- Configure pricing (docs/CLOUD_PLANS.md 2026-12-03):
-- floor + quota GB + speed Mbps + obligatory support; support-only SKU.
-- Legacy Steady/Swift/Priority deactivated (rows kept for existing FKs).

ALTER TABLE subscriptions
    ADD COLUMN IF NOT EXISTS quota_gb INT,
    ADD COLUMN IF NOT EXISTS speed_mbps DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS support_included BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS configured_price_inr_paise BIGINT;

ALTER TABLE billing_checkouts
    ADD COLUMN IF NOT EXISTS quota_gb INT,
    ADD COLUMN IF NOT EXISTS speed_mbps DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS price_inr_paise BIGINT,
    ADD COLUMN IF NOT EXISTS support_credit_paise BIGINT NOT NULL DEFAULT 0;

COMMENT ON COLUMN subscriptions.quota_gb IS
    'Configured yearly quota (GB) for live_cloud; null for free/support_only/custom.';
COMMENT ON COLUMN subscriptions.speed_mbps IS
    'Configured sync speed cap (Mbps) for live_cloud.';
COMMENT ON COLUMN subscriptions.configured_price_inr_paise IS
    'Yearly raw list (ex-tax) charged for this configuration, before gateway tax.';

-- Map legacy fixed plans onto subscription entitlement columns (best effort).
UPDATE subscriptions s
SET
    quota_gb = COALESCE(s.quota_gb, p.quota_gb),
    speed_mbps = COALESCE(
        s.speed_mbps,
        CASE p.plan_id
            WHEN 'steady' THEN 2.5
            WHEN 'swift' THEN 5.0
            WHEN 'priority' THEN 7.5
            ELSE NULL
        END
    ),
    support_included = CASE
        WHEN p.plan_id IN ('steady', 'swift', 'priority', 'custom') THEN TRUE
        ELSE s.support_included
    END,
    configured_price_inr_paise = COALESCE(s.configured_price_inr_paise, p.price_inr_paise)
FROM plans p
WHERE p.plan_id = s.plan_id
  AND p.plan_id IN ('steady', 'swift', 'priority');

UPDATE plans SET active = FALSE
WHERE plan_id IN ('steady', 'swift', 'priority');

INSERT INTO plans (
    plan_id, sort_order, title, quota_gb, bandwidth_band,
    price_inr_paise, includes_live_cloud, active
) VALUES
    (
        'live_cloud', 2, 'Live cloud', 10, 'configure',
        900000, TRUE, TRUE
    ),
    (
        'support_only', 3, 'Dedicated support', NULL, 'none',
        300000, FALSE, TRUE
    )
ON CONFLICT (plan_id) DO UPDATE SET
    sort_order = EXCLUDED.sort_order,
    title = EXCLUDED.title,
    quota_gb = EXCLUDED.quota_gb,
    bandwidth_band = EXCLUDED.bandwidth_band,
    price_inr_paise = EXCLUDED.price_inr_paise,
    includes_live_cloud = EXCLUDED.includes_live_cloud,
    active = TRUE;

-- Custom stays quote-only; bump sort after support_only.
UPDATE plans SET sort_order = 4 WHERE plan_id = 'custom';

-- Clear legacy Paddle price ids on deactivated SKUs (new configure uses
-- dynamic amount + optional PADDLE_PRODUCT_ID, or mock).
UPDATE plans SET paddle_price_id = NULL
WHERE plan_id IN ('steady', 'swift', 'priority');

INSERT INTO schema_meta (version) VALUES (8)
ON CONFLICT (version) DO NOTHING;
