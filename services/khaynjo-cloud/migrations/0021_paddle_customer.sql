-- Paddle's customer id (ctm_…) of a paid Paddle checkout, written when the
-- payment arrives. The account page passes the latest one to Paddle.js as
-- `pwCustomer` (Paddle Retain). Older rows stay NULL: some of them are
-- sandbox payments, whose customer ids mean nothing to the live account.
ALTER TABLE billing_checkouts ADD COLUMN paddle_customer_id TEXT;

INSERT INTO schema_meta (version) VALUES (21) ON CONFLICT DO NOTHING;
