-- Onsite agent jobs (docs/CLOUD_PLANS.md §2.6, owner 2026-12-24/25).
--
-- A customer asks an agent for onsite help (setup, templates, support).
-- The agent quotes the total agreed with the customer; Gotigin checks it;
-- the customer pays Gotigin in full (Paddle: Gotigin is the seller, the
-- agent works for Gotigin); Gotigin pays the agent in parts outside Paddle.
-- A complaint holds every part not yet paid; a refund gives back only
-- those held parts.
--
-- Money is in paise, before tax (Paddle adds tax at checkout). The share
-- and the parts are snapshotted when Gotigin approves the quote, so a
-- later change of the settings never rewrites a job.

CREATE TABLE onsite_jobs (
    job_id UUID PRIMARY KEY,
    -- Short reference people read and type ("J7K3F9Q").
    job_ref TEXT NOT NULL UNIQUE,
    account_id UUID NOT NULL REFERENCES accounts (account_id),
    -- The shop it is for, when it exists already. A job may come before
    -- the shop (first setup), so this is optional.
    books_id UUID,
    agent_person_id UUID NOT NULL REFERENCES internal_people (person_id),
    -- What the customer wrote when asking. Given to the agent and Gotigin.
    contact_name TEXT NOT NULL,
    contact_phone TEXT NOT NULL,
    place TEXT NOT NULL,
    needs TEXT NOT NULL,
    -- requested | quoted | approved | paid | done | running | complaint
    -- | closed | refunded | cancelled | declined
    status TEXT NOT NULL DEFAULT 'requested',
    -- Status before a complaint, to go back to when Gotigin resumes.
    status_before_complaint TEXT,
    -- SHA-256 (hex) of the agent's private link token.
    agent_token_sha256 TEXT NOT NULL,
    -- The agent's quote: lines that add up to the total the customer pays.
    work_paise BIGINT,
    travel_paise BIGINT,
    other_paise BIGINT,
    total_paise BIGINT,
    -- Days of support after the shop is running, included in the price
    -- (at most 45, owner 2026-12-25). The agent's last part falls due when
    -- they end without an open complaint.
    support_days INT,
    quote_note TEXT NOT NULL DEFAULT '',
    quoted_at TIMESTAMPTZ,
    -- Set by Gotigin's approval (snapshot of the settings then).
    gotigin_share_bps INT,
    gotigin_paise BIGINT,
    agent_paise BIGINT,
    approved_at TIMESTAMPTZ,
    -- Last word from Gotigin, the customer or the agent on a send-back,
    -- a new-quote request or a decline.
    last_note TEXT NOT NULL DEFAULT '',
    -- Payment.
    provider TEXT,
    payment_ref TEXT,
    paid_at TIMESTAMPTZ,
    paid_payload JSONB,
    -- Visit and after.
    work_done_at TIMESTAMPTZ,
    work_done_note TEXT NOT NULL DEFAULT '',
    running_at TIMESTAMPTZ,
    -- 'customer' | 'auto' (no answer after the agent marked the work done)
    running_by TEXT,
    complaint_at TIMESTAMPTZ,
    complaint_text TEXT NOT NULL DEFAULT '',
    resolved_at TIMESTAMPTZ,
    resolution_note TEXT NOT NULL DEFAULT '',
    -- unpaid_parts: the agent's parts not yet paid (Gotigin keeps its
    -- share); no_show: the agent never came, everything goes back and
    -- Gotigin recovers what it had paid the agent.
    refund_kind TEXT,
    refund_paise BIGINT,
    refund_ref TEXT,
    refund_status TEXT,
    closed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT onsite_jobs_status_chk CHECK (status IN (
        'requested', 'quoted', 'approved', 'paid', 'done', 'running',
        'complaint', 'closed', 'refunded', 'cancelled', 'declined'
    )),
    CONSTRAINT onsite_jobs_support_days_chk CHECK (support_days IS NULL OR support_days BETWEEN 0 AND 365),
    CONSTRAINT onsite_jobs_refund_kind_chk CHECK (refund_kind IS NULL OR refund_kind IN ('unpaid_parts', 'no_show')),
    CONSTRAINT onsite_jobs_quote_adds_up CHECK (
        total_paise IS NULL
        OR total_paise = COALESCE(work_paise, 0) + COALESCE(travel_paise, 0) + COALESCE(other_paise, 0)
    ),
    CONSTRAINT onsite_jobs_split_adds_up CHECK (
        gotigin_paise IS NULL OR agent_paise IS NULL
        OR gotigin_paise + agent_paise = total_paise
    )
);

CREATE INDEX idx_onsite_jobs_account ON onsite_jobs (account_id, created_at DESC);
CREATE INDEX idx_onsite_jobs_status ON onsite_jobs (status, updated_at DESC);
CREATE UNIQUE INDEX idx_onsite_jobs_agent_token ON onsite_jobs (agent_token_sha256);
CREATE UNIQUE INDEX idx_onsite_jobs_payment_ref ON onsite_jobs (payment_ref)
    WHERE payment_ref IS NOT NULL;

-- The agent's pay, in parts. Written when the customer pays.
CREATE TABLE onsite_job_payouts (
    job_id UUID NOT NULL REFERENCES onsite_jobs (job_id),
    part_no INT NOT NULL,
    -- Share of the agent's amount, in basis points (snapshot).
    part_bps INT NOT NULL,
    amount_paise BIGINT NOT NULL,
    -- waiting | held | paid | refunded | reclaim | recovered. "Due" is
    -- waiting with due_at passed. reclaim: paid to an agent who never
    -- came (no-show refund), to be paid back to Gotigin; recovered: it was.
    status TEXT NOT NULL DEFAULT 'waiting',
    -- When it falls due; NULL until the step that makes it due happens.
    due_at TIMESTAMPTZ,
    -- Support was told it is due (once).
    due_mailed_at TIMESTAMPTZ,
    paid_at TIMESTAMPTZ,
    -- Bank / UPI reference Gotigin wrote when paying it.
    paid_ref TEXT,
    -- When and how a reclaimed part came back from the agent.
    recovered_at TIMESTAMPTZ,
    recovered_ref TEXT,
    PRIMARY KEY (job_id, part_no),
    CONSTRAINT onsite_job_payouts_status_chk CHECK (
        status IN ('waiting', 'held', 'paid', 'refunded', 'reclaim', 'recovered')
    )
);

CREATE INDEX idx_onsite_job_payouts_due ON onsite_job_payouts (status, due_at);

-- What happened to a job, in order, by whom. Append only.
CREATE TABLE onsite_job_events (
    event_id BIGSERIAL PRIMARY KEY,
    job_id UUID NOT NULL REFERENCES onsite_jobs (job_id),
    at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- customer | agent | gotigin | system | payment
    actor TEXT NOT NULL,
    kind TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT ''
);

CREATE INDEX idx_onsite_job_events_job ON onsite_job_events (job_id, event_id);

INSERT INTO schema_meta (version) VALUES (24) ON CONFLICT DO NOTHING;
