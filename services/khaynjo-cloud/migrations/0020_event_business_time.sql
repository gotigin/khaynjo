-- View on demand (owner plan 2026-12-21, step 10): a bill's own time.
-- The envelope's hlc is empty, so the diary had no business time; another
-- device reading a day's sales needs one. Set on insert for sale.finalize
-- from the sale's user_at (or created_at); NULL for everything else.

ALTER TABLE book_events ADD COLUMN business_at TIMESTAMPTZ;

-- Bills already in the cloud: their own time, when it reads as one.
UPDATE book_events
SET business_at = (COALESCE(NULLIF(payload_json->>'user_at', ''), payload_json->>'created_at'))::timestamptz
WHERE event_type = 'sale.finalize'
  AND COALESCE(NULLIF(payload_json->>'user_at', ''), payload_json->>'created_at')
      ~ '^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}(:?\d{2})?)$';

CREATE INDEX idx_book_events_bills ON book_events (books_id, business_at)
    WHERE event_type = 'sale.finalize';

INSERT INTO schema_meta (version) VALUES (20) ON CONFLICT DO NOTHING;
