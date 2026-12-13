-- Khaynjo Sync Phase A/B: books lineage, devices, leases, event diary, quarantine.
-- Cloud is a durable hub for events — not the boss of the till.

INSERT INTO schema_meta (version) VALUES (7);

CREATE TABLE books (
    books_id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts (account_id) ON DELETE CASCADE,
    display_name TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (account_id, books_id)
);

CREATE INDEX idx_books_account ON books (account_id);

CREATE TABLE devices (
    device_id UUID PRIMARY KEY,
    account_id UUID NOT NULL REFERENCES accounts (account_id) ON DELETE CASCADE,
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    label TEXT,
    revoked_at TIMESTAMPTZ,
    last_seen_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_devices_books ON devices (books_id);
CREATE INDEX idx_devices_account ON devices (account_id);

CREATE TABLE writer_leases (
    books_id UUID PRIMARY KEY REFERENCES books (books_id) ON DELETE CASCADE,
    device_id UUID NOT NULL REFERENCES devices (device_id),
    expires_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Append-only event diary. event_id is globally unique for idempotent push.
CREATE TABLE book_events (
    seq BIGSERIAL PRIMARY KEY,
    event_id UUID NOT NULL UNIQUE,
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    device_id UUID NOT NULL,
    branch_id TEXT NOT NULL DEFAULT '',
    event_type TEXT NOT NULL,
    schema_ver INT NOT NULL DEFAULT 1,
    hlc TEXT NOT NULL DEFAULT '',
    payload_json JSONB NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_book_events_books_seq ON book_events (books_id, seq);
CREATE INDEX idx_book_events_books_type ON book_events (books_id, event_type);

CREATE TABLE event_quarantine (
    id UUID PRIMARY KEY,
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    event_id UUID,
    reason TEXT NOT NULL,
    payload_json JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_event_quarantine_books ON event_quarantine (books_id);
