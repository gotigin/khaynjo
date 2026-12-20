-- WhatsApp through Wadhu Connect (included with live cloud, owner decision
-- 2026-12-20). Connect keeps each shop's WhatsApp connection and token; the
-- cloud keeps only what it sent for a shop and what became of it.

CREATE TABLE whatsapp_sends (
    send_id UUID PRIMARY KEY,
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    -- The app's own id for the send (its outbox row): a repeat is not resent.
    request_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    to_addr TEXT NOT NULL,
    -- Meta's message id (wamid…) once Meta accepted it.
    message_id TEXT,
    -- sending | accepted | sent | delivered | read | failed | unknown
    status TEXT NOT NULL,
    error_code INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (books_id, request_id),
    CONSTRAINT whatsapp_sends_status_chk CHECK (
        status IN ('sending', 'accepted', 'sent', 'delivered', 'read', 'failed', 'unknown')
    ),
    CONSTRAINT whatsapp_sends_kind_chk CHECK (kind IN ('bill'))
);

CREATE INDEX idx_whatsapp_sends_message ON whatsapp_sends (message_id);

-- The last Connect event this service has read (one row).
CREATE TABLE connect_event_cursor (
    id SMALLINT PRIMARY KEY CHECK (id = 1),
    last_seq BIGINT NOT NULL DEFAULT 0,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
INSERT INTO connect_event_cursor (id, last_seq) VALUES (1, 0);

INSERT INTO schema_meta (version) VALUES (14) ON CONFLICT DO NOTHING;
