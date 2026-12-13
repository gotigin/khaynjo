-- Second review of the cloud service (2026-12-06, multi-server wave).
--
-- 1. A payment that changed nothing is marked 'superseded', not 'completed'
--    like an applied one: its checkout was made before the shop's current
--    entitlement, or it is support only for a shop whose live cloud is in
--    force, or it is account-wide support older than the account's latest
--    checkout. The database itself then says a person owes a credit or a
--    refund (the warning in the log is not the only record).
ALTER TABLE billing_checkouts DROP CONSTRAINT billing_checkouts_status_chk;
ALTER TABLE billing_checkouts ADD CONSTRAINT billing_checkouts_status_chk
    CHECK (status IN ('pending', 'completed', 'expired', 'failed', 'superseded'));

-- 2. Where a checkout's support credit comes from: the shop's own
--    support-only year ('shop:<books_id>') or the account's unattached
--    support year on its template ('account:<account_id>'). A pending
--    checkout holds the credit of its own source only, so one shop's pending
--    credit no longer takes another shop's own. NULL: no credit — or a
--    checkout made before this migration (such a pending one still holds the
--    account's credit, as before).
ALTER TABLE billing_checkouts ADD COLUMN support_credit_source TEXT;
ALTER TABLE billing_checkouts ADD CONSTRAINT billing_checkouts_credit_source_chk
    CHECK (
        support_credit_source IS NULL
        OR support_credit_source ~ '^(shop|account):[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
    );

INSERT INTO schema_meta (version) VALUES (11) ON CONFLICT DO NOTHING;
