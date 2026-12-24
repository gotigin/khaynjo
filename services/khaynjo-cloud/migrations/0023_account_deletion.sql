-- Account deletion (2026-12-24). The person deletes their account; the
-- sign-in account goes at once. Their shops' cloud data goes at once too,
-- or on a date they chose (kept locked until then). The accounts row stays
-- as a tombstone: payment records (billing_checkouts) hang off it, and a
-- remaining paid year can be given back to the same person.

ALTER TABLE accounts
    -- When the person deleted the account. NULL: a live account.
    ADD COLUMN deleted_at TIMESTAMPTZ,
    -- Kept shop data is purged at this time. NULL with deleted_at set:
    -- "delete everything now".
    ADD COLUMN data_kept_until TIMESTAMPTZ,
    -- When the shops' data was purged (events, photos, devices, WhatsApp).
    ADD COLUMN data_purged_at TIMESTAMPTZ,
    -- The Firebase user id it had, until the purge: a sign-in that still
    -- carries it was not deleted (the page closed halfway), and is told
    -- to finish.
    ADD COLUMN old_firebase_uid TEXT,
    -- The verified email the person may come back with (lower case), kept
    -- only while there is kept data or a paid year to give back.
    ADD COLUMN recover_email TEXT,
    -- SHA-256 (hex) of the recovery code shown once at deletion: the way
    -- back without that email (phone-only accounts, a lost mailbox).
    ADD COLUMN recovery_code_sha256 TEXT,
    -- The account the shops went back to.
    ADD COLUMN restored_to UUID REFERENCES accounts (account_id),
    -- When email, recovery code and old uid were wiped for good.
    ADD COLUMN contact_scrubbed_at TIMESTAMPTZ;

CREATE INDEX idx_accounts_deleted_recover_email
    ON accounts (recover_email)
    WHERE deleted_at IS NOT NULL AND recover_email IS NOT NULL;
CREATE INDEX idx_accounts_deleted_recovery_code
    ON accounts (recovery_code_sha256)
    WHERE recovery_code_sha256 IS NOT NULL;
CREATE INDEX idx_accounts_deleted_old_uid
    ON accounts (old_firebase_uid)
    WHERE old_firebase_uid IS NOT NULL;
CREATE INDEX idx_accounts_deleted_pending
    ON accounts (deleted_at)
    WHERE deleted_at IS NOT NULL AND contact_scrubbed_at IS NULL;

INSERT INTO schema_meta (version) VALUES (23) ON CONFLICT DO NOTHING;
