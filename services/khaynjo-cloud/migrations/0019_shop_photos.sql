-- Photo sync (owner plan 2026-12-21, step 8): one row per photo a shop keeps
-- in the cloud. The file itself is in object storage (S3 `PHOTO_BUCKET`, or
-- `PHOTO_DIR` in development) at shops/<books_id>/<kind>/<name>.
-- kind: 'item' (dish and category photos) or 'brand' (logo, stamp, QR).
-- Only WebP and AVIF, at most 500 KB (src/photos.rs). Its bytes count
-- against the shop's quota (shop_usage.stored_bytes).

CREATE TABLE shop_photos (
    books_id UUID NOT NULL REFERENCES books (books_id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('item', 'brand')),
    name TEXT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes > 0 AND bytes <= 512000),
    sha256 TEXT NOT NULL,
    content_type TEXT NOT NULL CHECK (content_type IN ('image/webp', 'image/avif')),
    device_id UUID,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (books_id, kind, name)
);

INSERT INTO schema_meta (version) VALUES (19) ON CONFLICT DO NOTHING;
