-- Per-shop cloud entitlement (owner decision 2026-12-05 multi-server wave).
--
-- Choice: new table `shop_entitlements` (books_id primary key). Account-level
-- `subscriptions` stays billing/checkout ownership — the person's latest
-- checkout template, still one row per account. Sync push/pull/lease read
-- `shop_entitlements` only, so one account may own several live shops.
--
-- Legacy rows: copy a non-free account subscription onto exactly one
-- entitlement when that account has exactly one books row. Zero books or
-- several books: leave the account subscription as an unattached template.
-- Do not fan one account row out across every shop; a later checkout that
-- carries books_id attaches explicitly. Renewing shop B never updates shop A
-- (the primary key is books_id).

ALTER TABLE billing_checkouts
    ADD COLUMN IF NOT EXISTS books_id UUID REFERENCES books (books_id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_billing_checkouts_books
    ON billing_checkouts (books_id)
    WHERE books_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS shop_entitlements (
    books_id UUID PRIMARY KEY REFERENCES books (books_id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES accounts (account_id) ON DELETE CASCADE,
    plan_id TEXT NOT NULL REFERENCES plans (plan_id),
    status TEXT NOT NULL DEFAULT 'active',
    started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    ends_at TIMESTAMPTZ,
    provider TEXT,
    external_subscription_id TEXT,
    last_checkout_id UUID,
    quota_gb INT,
    speed_mbps DOUBLE PRECISION,
    support_included BOOLEAN NOT NULL DEFAULT FALSE,
    configured_price_inr_paise BIGINT
);

CREATE INDEX IF NOT EXISTS idx_shop_entitlements_account
    ON shop_entitlements (account_id);

COMMENT ON TABLE shop_entitlements IS
    'Entitlement for one books_id (live cloud, custom, or support-only). Sync gates read this. Account may own many. Support-only does not include live sync.';

-- Exactly one books file + a non-free account sub → that shop inherits it.
-- Several books, or none: do not attach. The account row stays a template.
INSERT INTO shop_entitlements (
    books_id, account_id, plan_id, status, started_at, ends_at,
    provider, external_subscription_id, last_checkout_id,
    quota_gb, speed_mbps, support_included, configured_price_inr_paise
)
SELECT
    b.books_id,
    s.account_id,
    s.plan_id,
    s.status,
    s.started_at,
    s.ends_at,
    s.provider,
    s.external_subscription_id,
    s.last_checkout_id,
    s.quota_gb,
    s.speed_mbps,
    s.support_included,
    s.configured_price_inr_paise
FROM subscriptions s
JOIN LATERAL (
    SELECT books_id
    FROM books
    WHERE account_id = s.account_id
    ORDER BY created_at ASC
    LIMIT 1
) b ON TRUE
WHERE s.status = 'active'
  AND s.plan_id <> 'free'
  AND (
      SELECT COUNT(*) FROM books WHERE account_id = s.account_id
  ) = 1
ON CONFLICT (books_id) DO NOTHING;

INSERT INTO schema_meta (version) VALUES (9)
ON CONFLICT (version) DO NOTHING;
