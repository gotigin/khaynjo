-- Plane B: internal people + agent commission ledger (CLOUD_PLANS.md §2.4–2.5).
-- Never use these as customer `accounts`. Customer checkout may reference an
-- agent by public agent_id; commission rows are append-only.

CREATE TABLE internal_people (
    person_id UUID PRIMARY KEY,
    -- Public id the customer types at checkout (agents only). Unique when set.
    agent_id TEXT,
    login_email TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL DEFAULT '',
    -- location_staff | agent | salaried_remote | franchise
    kind TEXT NOT NULL,
    -- agents only: sales | support | sales_and_support
    agent_type TEXT,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT internal_people_kind_chk CHECK (
        kind IN ('location_staff', 'agent', 'salaried_remote', 'franchise')
    ),
    CONSTRAINT internal_people_status_chk CHECK (status IN ('active', 'suspended')),
    CONSTRAINT internal_people_agent_type_chk CHECK (
        agent_type IS NULL
        OR agent_type IN ('sales', 'support', 'sales_and_support')
    ),
    CONSTRAINT internal_people_agent_fields_chk CHECK (
        (kind = 'agent' AND agent_id IS NOT NULL AND agent_type IS NOT NULL)
        OR (kind <> 'agent' AND agent_id IS NULL AND agent_type IS NULL)
    )
);

CREATE UNIQUE INDEX idx_internal_people_agent_id
    ON internal_people (lower(agent_id))
    WHERE agent_id IS NOT NULL;

CREATE TABLE agent_commission_entries (
    entry_id UUID PRIMARY KEY,
    person_id UUID NOT NULL REFERENCES internal_people (person_id),
    checkout_id UUID NOT NULL,
    books_id UUID,
    -- Snapshot at pay time (never rewrite).
    purchase_role TEXT NOT NULL,
    rate_bps INT NOT NULL,
    selling_price_paise BIGINT NOT NULL,
    owed_paise BIGINT NOT NULL,
    -- pending | owed | paid | void
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT agent_commission_role_chk CHECK (
        purchase_role IN ('sales', 'support', 'sales_and_support')
    ),
    CONSTRAINT agent_commission_status_chk CHECK (
        status IN ('pending', 'owed', 'paid', 'void')
    ),
    CONSTRAINT agent_commission_checkout_uniq UNIQUE (checkout_id)
);

CREATE INDEX idx_agent_commission_person
    ON agent_commission_entries (person_id, created_at DESC);

ALTER TABLE billing_checkouts
    ADD COLUMN IF NOT EXISTS agent_person_id UUID REFERENCES internal_people (person_id),
    ADD COLUMN IF NOT EXISTS purchase_role TEXT,
    ADD COLUMN IF NOT EXISTS commission_rate_bps INT;

ALTER TABLE billing_checkouts DROP CONSTRAINT IF EXISTS billing_checkouts_purchase_role_chk;
ALTER TABLE billing_checkouts ADD CONSTRAINT billing_checkouts_purchase_role_chk CHECK (
    purchase_role IS NULL
    OR purchase_role IN ('sales', 'support', 'sales_and_support')
);

INSERT INTO schema_meta (version) VALUES (13)
ON CONFLICT (version) DO NOTHING;
