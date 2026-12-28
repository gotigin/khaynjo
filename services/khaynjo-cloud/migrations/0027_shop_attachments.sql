-- Attached files in Khaynjo Cloud (2026-12-27): the bill photos, PDFs and
-- text files attached to sales, parties, expenses and purchases go up like
-- the shop's photos, so a restored shop gets them back. They share
-- shop_photos with kind 'attachment'; the file is at
-- shops/<books_id>/attachment/<entity>.<entity_id>.<file> in object storage.
-- At most 5 MB each (src/photos.rs MAX_ATTACHMENT_BYTES); photos stay at
-- 500 KB, WebP or AVIF. Their bytes count against the shop's quota.
--
-- Only widens checks: an older cloud version runs on this schema unchanged
-- and never sees an attachment row it would not list as a photo kind the
-- app knows (apps skip kinds they do not know).

ALTER TABLE shop_photos DROP CONSTRAINT shop_photos_kind_check;
ALTER TABLE shop_photos ADD CONSTRAINT shop_photos_kind_check
    CHECK (kind IN ('item', 'brand', 'attachment'));

ALTER TABLE shop_photos DROP CONSTRAINT shop_photos_bytes_check;
ALTER TABLE shop_photos ADD CONSTRAINT shop_photos_bytes_check
    CHECK (bytes > 0 AND bytes <= CASE WHEN kind = 'attachment' THEN 5242880 ELSE 512000 END);

ALTER TABLE shop_photos DROP CONSTRAINT shop_photos_content_type_check;
ALTER TABLE shop_photos ADD CONSTRAINT shop_photos_content_type_check
    CHECK (
        (kind <> 'attachment' AND content_type IN ('image/webp', 'image/avif'))
        OR (kind = 'attachment' AND content_type IN ('image/webp', 'application/pdf', 'text/plain'))
    );

INSERT INTO schema_meta (version) VALUES (27);
