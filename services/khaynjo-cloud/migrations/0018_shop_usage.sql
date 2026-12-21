-- Metering (owner plan 2026-12-21): each shop's stored bytes against its
-- quota, and the bytes the cloud sent it, by kind. "New" = changes from the
-- last 30 days (normal sync, never counted against anything); "copy" = older
-- history sent again (a restore, a new Server). Copies have a yearly
-- allowance of 4x the quota; past it they are slowed, never refused.
-- Alerts (support + owner) at 80% and 100%, support daily while over.

CREATE TABLE shop_usage (
    books_id UUID PRIMARY KEY REFERENCES books (books_id) ON DELETE CASCADE,
    stored_bytes BIGINT NOT NULL DEFAULT 0,
    -- The allowance year: starts again when the paid term changes (renewal)
    -- or after 365 days.
    period_started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    period_term_ends_at TIMESTAMPTZ,
    sent_new_bytes BIGINT NOT NULL DEFAULT 0,
    sent_copy_bytes BIGINT NOT NULL DEFAULT 0,
    -- Last alert level sent (0, 80 or 100) and when support was last told.
    storage_alert_level SMALLINT NOT NULL DEFAULT 0,
    storage_alerted_at TIMESTAMPTZ,
    copy_alert_level SMALLINT NOT NULL DEFAULT 0,
    copy_alerted_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- What each shop stores today: payload text plus a fixed 200 bytes per event
-- for its row (src/usage.rs EVENT_OVERHEAD_BYTES).
INSERT INTO shop_usage (books_id, stored_bytes)
SELECT books_id, SUM(octet_length(payload_json::text) + 200)
FROM book_events
GROUP BY books_id
ON CONFLICT (books_id) DO NOTHING;

INSERT INTO schema_meta (version) VALUES (18) ON CONFLICT DO NOTHING;
