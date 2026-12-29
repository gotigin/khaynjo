-- Sales agent shares (the 10% of a shop's first cloud year), owner
-- 2026-12-29:
-- * A refunded year cancels the share that is not paid yet: status 'void',
--   with when and why, so the ledger still shows what was owed.
-- * A sales agent id forgotten at checkout can be added afterwards: by the
--   customer within SALES_AGENT_LATE_DAYS (30) of paying the shop's first
--   cloud year, later only by Gotigin. added_late_* says who and when.
-- * Gotigin's team records a share paid to the agent (bank or UPI, outside
--   Khaynjo): status 'paid' with the day, how and a reference. A paid share
--   is no longer owed, can't be marked paid twice, and a refund leaves it.

ALTER TABLE agent_commission_entries
    ADD COLUMN IF NOT EXISTS voided_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS void_reason TEXT,
    ADD COLUMN IF NOT EXISTS paid_on DATE,
    ADD COLUMN IF NOT EXISTS paid_method TEXT,
    ADD COLUMN IF NOT EXISTS paid_reference TEXT,
    ADD COLUMN IF NOT EXISTS paid_note TEXT,
    ADD COLUMN IF NOT EXISTS paid_recorded_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS added_late_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS added_late_by TEXT,
    ADD COLUMN IF NOT EXISTS added_late_note TEXT;

ALTER TABLE agent_commission_entries
    ADD CONSTRAINT agent_commission_paid_method_chk
        CHECK (paid_method IS NULL OR paid_method IN ('bank', 'upi')),
    ADD CONSTRAINT agent_commission_paid_fields_chk
        CHECK (status <> 'paid' OR (paid_on IS NOT NULL AND paid_method IS NOT NULL)),
    ADD CONSTRAINT agent_commission_added_late_by_chk
        CHECK (added_late_by IS NULL OR added_late_by IN ('customer', 'gotigin'));

INSERT INTO schema_meta (version) VALUES (29);
