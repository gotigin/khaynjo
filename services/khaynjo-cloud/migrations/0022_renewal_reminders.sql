-- Renewal reminders (owner decision 2026-12-23): the Play Store build may only
-- name khaynjo.com, so the pay link reaches the owner by email, 30, 7 and 1
-- days before a shop's paid year ends. One row per reminder sent: a renewal
-- moves ends_at, so the next year's reminders are new rows. The row is
-- written before the mail goes (two servers never send it twice) and taken
-- away again when the mail fails, so the next check tries again.

CREATE TABLE renewal_reminders (
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    ends_at TIMESTAMPTZ NOT NULL,
    days_before SMALLINT NOT NULL,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (books_id, ends_at, days_before)
);

INSERT INTO schema_meta (version) VALUES (22) ON CONFLICT DO NOTHING;
