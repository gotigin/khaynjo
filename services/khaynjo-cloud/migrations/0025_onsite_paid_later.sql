-- Onsite jobs, owner's rules 2026-12-25: the agent's pay follows a payment
-- plan that is an understanding with each agent (default: nothing at the
-- start, 50% 20 days and 50% 45 days after the shop is running). Gotigin
-- sets a plan per agent, may change it per job when approving, and may move
-- a part earlier or later. An agent who did not come can be paused.

-- The plan the job was approved with ("50@running+20,50@running+45").
ALTER TABLE onsite_jobs ADD COLUMN payout_plan TEXT;

-- The most this job may cost before tax, when Gotigin allowed more than
-- the usual maximum (ONSITE_MAX_TOTAL_INR) for it.
ALTER TABLE onsite_jobs ADD COLUMN max_total_paise BIGINT CHECK (max_total_paise > 0);

-- What each part waits for: the payment ('paid') or "the shop is running"
-- ('running'), and how many days after that.
ALTER TABLE onsite_job_payouts
    ADD COLUMN due_anchor TEXT NOT NULL DEFAULT 'running',
    ADD COLUMN due_after_days INTEGER NOT NULL DEFAULT 0,
    ADD CONSTRAINT onsite_job_payouts_anchor_chk CHECK (due_anchor IN ('paid', 'running'));

-- An agent's own plan; without a row the default plan applies.
CREATE TABLE onsite_agent_plans (
    person_id UUID PRIMARY KEY REFERENCES internal_people (person_id),
    plan TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- An agent in this table takes no new onsite jobs and cannot be given one.
CREATE TABLE onsite_agent_pauses (
    person_id UUID PRIMARY KEY REFERENCES internal_people (person_id),
    paused_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    job_ref TEXT,
    reason TEXT NOT NULL DEFAULT ''
);

INSERT INTO schema_meta (version) VALUES (25);
