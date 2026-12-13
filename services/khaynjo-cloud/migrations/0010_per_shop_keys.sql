-- Keys that were global become per shop (2026-12-06, multi-server wave).
--
-- A copied shop — a restore into another shop, "start fresh", a clone — gets a
-- new books_id but keeps the outbox event ids and the device id of the books
-- file it was copied from. With event ids unique across all shops the copy was
-- told "duplicate" for events only its original held; with one device row per
-- device id the row was re-pointed at whichever shop registered last, and the
-- other shop's lease then pointed at a row saying "the other shop".

-- An event id is unique within its shop.
ALTER TABLE book_events DROP CONSTRAINT book_events_event_id_key;
ALTER TABLE book_events
    ADD CONSTRAINT book_events_books_event_key UNIQUE (books_id, event_id);

-- One device row per (shop, device); a lease points at that pair.
ALTER TABLE writer_leases DROP CONSTRAINT writer_leases_device_id_fkey;
ALTER TABLE devices DROP CONSTRAINT devices_pkey;
ALTER TABLE devices ADD PRIMARY KEY (books_id, device_id);
-- A lease whose device row was re-pointed at another shop has no row to
-- point at any more. Leases last 90 seconds; the device asks again.
DELETE FROM writer_leases l
WHERE NOT EXISTS (
    SELECT 1 FROM devices d
    WHERE d.books_id = l.books_id AND d.device_id = l.device_id
);
ALTER TABLE writer_leases
    ADD CONSTRAINT writer_leases_device_fkey
    FOREIGN KEY (books_id, device_id) REFERENCES devices (books_id, device_id);

INSERT INTO schema_meta (version) VALUES (10) ON CONFLICT DO NOTHING;
