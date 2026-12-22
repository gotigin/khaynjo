# WhatsApp through Wadhu Connect (Khaynjo)

Decided by the owner on 2026-12-20:

- **Included with live cloud.** Any shop with a paid live cloud year can
  connect its own WhatsApp Business number at no extra price. Meta bills
  the shop for its messages directly (the shop's own WABA).
- **Connect replaces the old panel.** Settings → WhatsApp is now a
  *Connect WhatsApp* button and the number's state. The old panel, where a
  shop pasted its own Meta token on the shop device (W5), is gone; an old
  token left on a device is deleted when the panel opens.

## How it works

```
Khaynjo app (shop device)  ──Firebase ID token──▶  Khaynjo Cloud  ──product key──▶  Wadhu Connect  ──▶  Meta
```

1. **Connect WhatsApp** asks the cloud for a one-time sign-up link
   (`POST /v1/shops/{books_id}/whatsapp/link`, live cloud only). The app
   opens it in the browser: Connect's own page runs Meta's Embedded Signup,
   where the owner picks or adds the shop's number. The link works once, for
   30 minutes.
2. **Check again** (and each time the panel opens) reads
   `GET /v1/shops/{books_id}/whatsapp?refresh=1`: connected, the number,
   Meta's business name, and the bill message's review state. The first
   read after connecting asks Meta for the bill message (`khaynjo_bill`,
   English, UTILITY: a PDF header and "Hello, your bill {{1}} from {{2}} is
   attached. Thank you for your purchase.").
3. **The bill's customer on the Order ticket** (owner, 2026-12-22): the
   customer is optional on every bill. Under the ticket the counter types a
   phone, a name or both and taps "Add / use this name" (or just takes
   payment): the shop device picks the saved customer with that phone (last
   10 digits), else that name (giving it the phone when it had none), else
   adds a new one (`Store::till_customer`, `store_till_customer.rs`). An
   extra till picks a saved one or adds it on the shop. Once WhatsApp is
   connected and the customer has a phone, "Send via WhatsApp: No / Yes"
   shows (Yes by default, back to Yes after each bill). With Yes, Take
   payment records the customer's WhatsApp consent (giving the number for
   this bill) and sends the bill at once (`send_whatsapp_bill`). Sales →
   **Send via WhatsApp** sends (or resends) any bill.
4. **Sending a bill** (shop device, customer with a phone and WhatsApp
   consent): the app draws the bill as a PDF with the bundled fonts
   (₹ and every script), writes an outbox row, and on a worker thread sends
   `POST /v1/shops/{books_id}/whatsapp/bill` with the row id as `request_id`.
   The cloud sends one bill once per id. Until Meta approves the bill
   message, a bill reaches only customers who wrote in the last 24 hours
   (`whatsapp_template_pending` otherwise). That is only the first hours
   after connecting: once Meta approves it, a bill reaches any number.
   - The cloud keeps Meta's answer per shop (`whatsapp_bill_templates`) and
     asks again every 15 minutes while it is not approved. If Meta refuses
     it, or it is still not approved after 24 hours, support
     (`MAIL_SUPPORT_TO`) gets one email, and the shop's status says
     `bill_template_late`.
   - The app's WhatsApp card says "Bills on WhatsApp start once Meta
     approves…" while it waits, "Bills on WhatsApp are on." once approved,
     and that support was told when it is late. It asks the cloud again by
     itself every 15 minutes while it waits. It never tells the owner that
     customers must write first.
5. The cloud polls Connect's events every 15 s and moves each send on to
   sent / delivered / read / failed (`GET …/whatsapp/sends?ids=`).
6. **Disconnect** removes the shop's connection at Connect.

No Meta token, app secret or Connect key is ever on a shop device or in an
app build. The cloud holds one Connect product key (`WADHU_CONNECT_KEY`).

## Checked by the agent (2026-12-20)

- Wadhu: `cargo test -p wadhu-connect` (client API, sign-up once only, two
  shops on two numbers, media, template example, webhook relay, disconnect).
- Cloud: `pg_whatsapp_bills_go_through_connect_for_live_shops_only` and,
  against a real dev Wadhu Connect with its fake Meta Graph,
  `pg_whatsapp_end_to_end_with_a_dev_wadhu_connect` (set
  `KHAYNJO_E2E_CONNECT_URL=http://127.0.0.1:<port>`): link → sign-up →
  connected → template asked → bill accepted → repeat not resent → signed
  delivery webhook → delivered → disconnect.
- App: bill PDF, number with country code, cloud refusals, outbox rows, the
  panel in all 110 language packs.

## Owner steps (final stage, before production)

1. Make a Connect product key: `openssl rand -hex 32`. Put
   `CONNECT_PRODUCT_KEYS=khaynjo=<key>` in Wadhu Connect's git-ignored
   `.env` and deploy Connect (`apps/wadhu-connect/scripts/deploy-cloudrun.sh`
   in gotigin/wadhu; it stays at one instance).
2. Give the same key to Khaynjo Cloud:
   `services/khaynjo-cloud/scripts/live-billing-flip.sh whatsapp` (asks for it hidden, stores it
   in SSM), then `… live-billing-flip.sh ecs --cluster C --service S` (new
   task definition with the key, then deploy). See `docs/LIVE_BILLING.md`.
3. On a real phone with a real number: Settings → WhatsApp → Connect
   WhatsApp, finish Meta's sign-up, Check again. Send a bill to your own
   WhatsApp (write to the shop's number first while the bill message is in
   review). Wait for Meta to approve `khaynjo_bill`, then send one more
   without writing first.
