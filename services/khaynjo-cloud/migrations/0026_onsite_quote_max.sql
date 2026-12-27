-- Onsite jobs, owner's rule 2026-12-25: a quote may total at most
-- ₹10,000 before tax, travel included. Only Gotigin can allow more,
-- one job at a time, before the quote is approved.

-- The most this job may cost before tax, when Gotigin allowed more than
-- the usual maximum (ONSITE_MAX_TOTAL_INR) for it.
ALTER TABLE onsite_jobs ADD COLUMN max_total_paise BIGINT CHECK (max_total_paise > 0);

INSERT INTO schema_meta (version) VALUES (26);
