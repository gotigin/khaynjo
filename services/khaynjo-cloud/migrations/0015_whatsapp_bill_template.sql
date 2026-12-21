-- What Meta last said about each connected shop's bill message (the
-- khaynjo_bill template), so the cloud can check it by itself and tell
-- support once when Meta rejects it or has not approved it after a day.

CREATE TABLE whatsapp_bill_templates (
    books_id UUID PRIMARY KEY REFERENCES books (books_id) ON DELETE CASCADE,
    -- Meta's status: APPROVED, PENDING, REJECTED, PAUSED, DISABLED, ...
    status TEXT NOT NULL,
    -- Since when it has been waiting (reset when it stops being approved).
    waiting_since TIMESTAMPTZ NOT NULL DEFAULT now(),
    checked_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- When support was told; cleared once it is approved.
    alerted_at TIMESTAMPTZ
);

INSERT INTO schema_meta (version) VALUES (15) ON CONFLICT DO NOTHING;
