-- Terms agreed with one agent, when they differ from the defaults (owner,
-- 2026-12-28: such values may change, and may differ from agent to agent).
-- An empty column means the default from the cloud's settings:
--   gotigin_share_bps  Gotigin's share of an onsite job's whole total
--                      (ONSITE_GOTIGIN_SHARE_BPS, 2500 = 25%)
--   max_total_paise    the most an onsite quote may total before tax
--                      (ONSITE_MAX_TOTAL_INR, ₹10,000)
--   sales_rate_bps     the sales agent's part of a shop's first cloud year
--                      (SALES_COMMISSION_BPS, 1000 = 10%)
-- The payment days have their own table (onsite_agent_plans, 0025).
-- Nothing already agreed changes with these: an onsite job keeps the share
-- and payment plan it was approved with (onsite_jobs), and a purchase keeps
-- the rate its checkout was made with (billing_checkouts.commission_rate_bps).

CREATE TABLE agent_terms (
    person_id UUID PRIMARY KEY REFERENCES internal_people (person_id),
    gotigin_share_bps INTEGER,
    max_total_paise BIGINT,
    sales_rate_bps INTEGER,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT agent_terms_share_chk CHECK (gotigin_share_bps IS NULL OR gotigin_share_bps BETWEEN 0 AND 9000),
    CONSTRAINT agent_terms_max_chk CHECK (max_total_paise IS NULL OR max_total_paise > 0),
    CONSTRAINT agent_terms_sales_chk CHECK (sales_rate_bps IS NULL OR sales_rate_bps BETWEEN 0 AND 5000)
);

INSERT INTO schema_meta (version) VALUES (28);
