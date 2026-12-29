# Khaynjo Cloud (API + DB)

**Own** AWS API + **own** Postgres. Never shared with other products.

Firebase Auth: `khaynjo-2b2a2`. Paddle: Chrome **MEARAJ (Gotigin)**.  
Billing modes: [`docs/BILLING_SANDBOX.md`](docs/BILLING_SANDBOX.md).

## Develop (this is all you need)

From the Kumkaj workspace root:

```bash
./khaynjo-dev              # local/LAN + Paddle sandbox checkout (pay / cancel / decline)
./khaynjo-dev fast         # same, re-serving the last built site (no wasm build)
./khaynjo-dev mock         # unpaid mock only (no payment overlay)
./khaynjo-dev stop         # stop a stack left running (Ctrl+C already stops it)
```

Then open **`http://127.0.0.1:8012`** or **`http://<your-LAN-IP>:8012`** on a phone/tablet.

Local uses only this machine: Auth Emulator `:9112`, this API `:18080` (debug build), your dev database
(docker compose `khaynjo-cloud-db`, dumped to `sites/khaynjo/.dev/db-backups/` before any migration),
Mailpit `http://127.0.0.1:8025`, and **Paddle sandbox** checkout
(pay / cancel / decline). No ngrok. After overlay pay, the site confirms via `/v1/billing/confirm`.  
`khaynjo.com` / `api.khaynjo.com` stay the hosted stack — you do not flip modes by hand.

Starting or stopping dev never touches AWS. The live API stays running.

First-time only: copy `.env.example` → `.env.development` with sandbox Paddle keys.  
If `sites/khaynjo/public/` is missing once: `./sites/khaynjo/scripts/preview-web.sh --no-serve`.

### Tests

`cargo test` runs the rules that need no database (sync gate, entitlement
state, messaging rule, pricing, the refusal body and its codes). Everything
that needs rows is tested against a real Postgres and is skipped unless asked
for — give it an **empty local** database (never the dev volume, never a
hosted one):

```bash
docker run --rm -d --name khaynjo-cloud-test-pg -e POSTGRES_PASSWORD=t -p 127.0.0.1:5439:5432 postgres:16-alpine
KHAYNJO_TEST_DATABASE_URL=postgres://postgres:t@127.0.0.1:5439/postgres cargo test -- --ignored pg_ --test-threads=1
docker stop khaynjo-cloud-test-pg
```

They apply every migration from scratch. `db.rs` checks the rows: one
account's shops are entitled separately (buying or renewing one never changes
another), another account cannot entitle a shop, the grace → retrieve-only →
closed windows after a term ends, payment activation (from the checkout row
only; superseded payments; the lock order), the support credit, the writer
lease (and the renewal a push ends with), revoked devices, and the shop list
with each shop's own entitlement. `http_tests.rs` serves the whole API on a
loopback port (mock billing, dev tokens, no mail; where Paddle is set up,
its API is a loopback stand-in) and asks it over HTTP: every refusal of
every route is the error body below with its code, a shop's entitlement is
readable by its owner only, `ensure` keeps a changed shop name, what the
entitlement gates, that one shop's pushes take turns (holding no connection
while they wait, refused at once when they would be refused, busy after
5 s) and what a push quarantines, and what confirm and the Paddle webhook
activate (and what they leave alone). The tests do not depend on each
other's rows, logs or lock waits, so they also pass run side by side
(without `--test-threads=1`).

`scripts/shop-smoke.sh` asks an API that is **already running** the same
per-shop contract with curl: two accounts, three shops, mock checkout, each
shop's own entitlement and what it opens and closes, destroy, and — with
`PSQL` set to a psql command for that API's database — a revoked device and
the grace, retrieve-only and ended windows. It needs a debug build started with
`DEV_AUTH_BYPASS=1` and mock billing, refuses any `BASE` other than
`127.0.0.1` / `localhost`, starts and stops nothing, and keeps every answer
under `target/khaynjo-cloud-smoke/`. A pass proves the harness only (dev
tokens, no payment gateway).

## API surface

Sign-in is `Authorization: Bearer <Firebase ID token>` on every route except
`/healthz` and the Paddle webhook (which is signed by Paddle).

| Method | Path | Shop entitlement | Purpose |
| --- | --- | --- | --- |
| GET | `/healthz` | — | liveness (no sign-in) |
| GET | `/v1/me` | — | ensure account |
| GET | `/v1/plans` | — | offer catalog (free / live_cloud / legacy support_only / custom); self-serve checkout is live_cloud only |
| GET | `/v1/pricing` | — | configure rates (base for 10 GB, ₹ per extra GB, steps; speed is not priced) |
| GET | `/v1/me/deletion` | — | for the deletion page: the account's shops, `max_keep_days`, `unfinished` (this sign-in's account was deleted but the sign-in was not), `kept` (deleted accounts this verified email may take back) |
| POST | `/v1/me/delete` | — | delete the account now `{confirm: "DELETE", keep_days}` (fresh sign-in only); answers `data_kept_until`, `recovery_code` (once) — see "Deleting an account" |
| POST | `/v1/me/deleted/find` | — | the deleted account a `recovery_code` opens |
| POST | `/v1/me/deleted/restore` | — | `{deleted_account_id, recovery_code?}`: its shops (data, or the paid time left) move to the signed-in account |
| GET | `/v1/sync/books/{books_id}/claim` | — | may the caller take this shop id: `yours`, `free` (no account holds it), `kept_for_you` (a deleted account of the caller's verified email keeps it: restore first), `taken` |
| POST | `/v1/me/deleted/purge` | — | `{deleted_account_id, recovery_code?}`: delete its kept data now |
| GET | `/v1/me/subscription` | — | the account's latest checkout (a template — **not** a shop's entitlement; read that from `/v1/sync/books`) |
| GET | `/v1/agents/{agent_id}` | — | signed-in lookup: agent type + `allowed_roles` (optional `?books_id=` for already-purchased filter) |
| POST | `/v1/ops/agents` | — | **ops** (`X-Ops-Token` / `Bearer ops:…` = `KHAYNJO_OPS_TOKEN`): create an internal agent |
| GET | `/v1/ops/commissions` | — | **ops**: sales agent shares (the 10% of a shop's first cloud year); `?status=unpaid` (default), `paid`, `void` (cancelled by a refund) or `all`; `&limit=` |
| GET | `/v1/sales-agent` | Bearer | each shop of the account: its sales agent `recorded`, `can_add` (`until`), `ask_support` (past `SALES_AGENT_LATE_DAYS`, default 30, of paying the first cloud year) or `none` |
| POST | `/v1/sales-agent` | Bearer | the owner adds the sales agent forgotten at checkout `{books_id, agent_id}`: once, within the window, for the shop's first paid year (as if entered at checkout) |
| GET/POST | `/v1/ops/commissions/late` | — | **ops**: a shop's state `?books_id=`; add its sales agent after the window `{books_id, agent_id, note?}` (once the owner agreed) |
| POST | `/v1/ops/commissions/{entry_id}/paid` | — | **ops**: record a share paid to its agent outside Khaynjo `{paid_on: "YYYY-MM-DD", method: "bank"\|"upi", reference, note?}`; only once, never for a cancelled share |
| POST | `/v1/ops/entitlements/move` | — | **ops**: move a shop's paid year to another shop of the same account `{from_books_id, to_books_id}` (the target must have none) |
| POST | `/v1/ops/entitlements/remove` | — | **ops**: remove a shop's entitlement `{books_id, keep_agent_share?}` (after a refund); the year's unpaid sales agent share is cancelled with it (`agent_share_cancelled`), one already paid is only listed (`agent_share_already_paid`) |
| GET | `/v1/billing/config` | — | sandbox/live + providers; `paddle_customer_id` (ctm_…) of the account's last paid Paddle checkout, for Paddle.js `pwCustomer` |
| POST | `/v1/billing/checkout` | — | start Paddle (or mock): `plan_id`, and for `live_cloud` the shop's `books_id` (+ `quota_gb`, `speed_mbps`); optional `agent_id` + `purchase_role` |
| POST | `/v1/billing/confirm` | — | activate after overlay pay: `transaction_id` of a checkout this account started here, then asked of Paddle's API; answers `ok`, `plan_id`, `ends_at`, `outcome` |
| POST | `/v1/billing/sandbox/complete` | — | complete a mock checkout: `checkout_id` (sandbox + `BILLING_ALLOW_MOCK=1` only); answers `ok`, `plan_id`, `status`, `ends_at`, `outcome` |
| POST | `/v1/billing/webhooks/paddle` | — | hosted/webhook activation (`Paddle-Signature`, no sign-in; sender must be on Paddle's `/ips` list, see below): `transaction.completed` of a checkout this service made; any other signed event is answered 200 and changes nothing |
| GET | `/v1/sync/books` | open | the account's shops, each with its `entitlement` and `messaging_allowed` |
| POST | `/v1/sync/books` | open | register a shop (`books_id`), keep its `display_name` |
| POST | `/v1/sync/books/{books_id}/devices` | open | register a device for the shop |
| GET | `/v1/sync/books/{books_id}/status` | open | diary size, lease, `display_name`, `entitlement`, `messaging_allowed`, `usage` (stored bytes vs quota, full-copy bytes vs the yearly allowance, levels 0/80/100, `copies_slowed`; docs/CLOUD_PLANS.md "Metering") |
| GET | `/v1/shops/{books_id}/whatsapp` | open (owner) | WhatsApp through Wadhu Connect: `available`, `messaging_allowed`, `connected`, the number's name, `bill_template` status (`?refresh=1` asks Meta) |
| POST | `/v1/shops/{books_id}/whatsapp/link` | **messaging** | a one-time Connect sign-up link `{url}` for the shop's own WhatsApp Business number |
| DELETE | `/v1/shops/{books_id}/whatsapp` | open (owner) | disconnect the shop's number |
| POST | `/v1/shops/{books_id}/whatsapp/bill` | **messaging** | send a bill PDF `{request_id, to, bill_no, shop_name, pdf_base64}` as the shop's number; a repeated `request_id` is not resent; answers `{send_id, status, message_id, repeat}` |
| GET | `/v1/shops/{books_id}/whatsapp/sends?ids=…` | open (owner) | status of earlier sends by `request_id` (`accepted` → `sent` → `delivered` → `read`, or `failed` / `unknown`) |
| GET | `/v1/sync/books/{books_id}/fingerprint` | **gated** like pull | orientation: what the cloud holds |
| GET | `/v1/sync/books/{books_id}/pull` | **gated** (pull) | events after `after_seq`; older than 30 days counts as a full copy, slowed past the yearly allowance (never refused) |
| POST | `/v1/sync/books/{books_id}/lease` | **gated** (lease) | take / renew the writer lease |
| POST | `/v1/sync/books/{books_id}/push` | **gated** (push) | append events (200 at most); one push of a shop at a time |
| DELETE | `/v1/sync/books/{books_id}` | open | destroy the shop's cloud copy (the shop, its entitlement and its revoked devices stay) |

Every `/v1/sync/books/{books_id}/…` route is for the account that owns the
shop. Anyone else — and anyone asking for an id that does not exist — gets
404 `books_not_found`; another account's shop is never in a list.

### What the entitlement gates

A shop syncs by **its own** entitlement row (one per `books_id`; an account
may own many shops). The rule is `entitlement::gate_sync`:

| The shop's row | fingerprint, pull | push, lease |
| --- | --- | --- |
| none, or not active and not live cloud | 402 `no_entitlement` | 402 `no_entitlement` |
| support only (no live cloud) | 403 `no_live_sync` | 403 `no_live_sync` |
| live cloud: paid term, the month of grace after it, or an open-ended term | allowed | allowed |
| live cloud: the second month after the end | allowed | 402 `retrieve_only` |
| live cloud: later, or a row that is not active | 402 `ended` | 402 `ended` |

Left open on purpose, whatever the entitlement: registering (`POST
/v1/sync/books`, `…/devices`) — a shop has to exist here before it can be
bought for — and reading (`GET /v1/sync/books`, `…/status`) — that is how an
unpaid or lapsed shop learns its state. `DELETE` is open to the owner too.
None of this ever reaches the till: local and LAN work the same, paid or not.

### The writer lease, pushes and destroy

- **A lease counts** until it runs out (90 seconds), and not at all once its
  device is revoked; a lease that does not count is free. Devices are
  revoked by hand in the database — no route does it yet.
- **`POST …/lease`** gives the lease to the device that holds it, to any
  device when no lease counts, or with `steal: true` (`stolen` says a lease
  of another device that counted was taken). One statement decides, so of
  two devices asking at the same moment exactly one gets it. A device not
  registered for the shop gets 400 `device_not_registered`; a revoked one
  gets 403 `device_revoked`, even with `steal`.
- **One push of a shop at a time.** A push is one transaction. It takes
  the shop's diary lock (a Postgres advisory lock keyed on the books id) and
  holds it until it commits. So a push's events get sequence numbers above
  every event of the shop already stored, and they appear together: a pull
  (`seq > after_seq`) never skips an event that was still being written.
- **Waiting for its turn** holds no database connection: the push tries the
  lock, gives the connection back, and tries again a little later. After
  5 s it answers 503 `shop_busy` (with `Retry-After`) and has changed
  nothing; the till pushes again later. So pushes queued for one shop never
  take the connections every other request needs.
- **What a push checks:** the device is registered for the shop (400
  `device_not_registered`) and not revoked (403 `device_revoked`), and no
  other device holds a lease that counts (409 `lease_held`). These are
  asked before the push waits for its turn — a push to be refused is
  refused at once — and again in its turn. A till whose lease ran out may
  still push what it has.
- **What a push stores:** a new event id is stored. An id the shop's diary
  already holds is a duplicate; if its payload differs, the new copy is
  quarantined and the first write is kept. An event that cannot be stored is
  quarantined in a savepoint, and the rest of the batch is stored all the
  same. That covers an id that is not a UUID, an unknown `schema_ver`, an
  empty type, and anything the database refuses (a text with a NUL).
- **How a push ends:** it renews the lease on the condition `…/lease` uses
  without `steal`. Its own lease is extended and a free one is taken. A lease
  of another device that counts is left alone: a device given or stealing
  the lease while the push ran keeps it. The answer is `accepted`,
  `duplicates`, `quarantined`, `quarantined_ids` and `head_seq`.
  `quarantined_ids` names each quarantined event id as the till sent it, so
  the till can set those changes aside and mark the rest of its batch sent
  (with counts alone it kept the whole batch and sent it again every round).
- **Destroy** (`DELETE /v1/sync/books/{books_id}`) takes its turn the same
  way (503 `shop_busy` after 5 s). It empties the cloud copy in one
  transaction: events, quarantine, leases, and the devices that were not
  revoked. A revoked device's row is kept, so the device stays revoked and
  cannot register again as new. The shop's photos go too.

### Photos

A shop's photos (`item`: dish and category photos; `brand`: logo, stamp,
payment QR) and, since 2026-12-27, its attached files (`attachment`: bill
photos, PDFs and text files of sales, parties, expenses and purchases,
named `<entity>.<entity_id>.<file>`) are files in object storage: S3 when `PHOTO_BUCKET` is set
(region from the usual AWS settings; the task role needs `s3:PutObject`,
`s3:GetObject` and `s3:DeleteObject` on `shops/*`), else the folder
`PHOTO_DIR`, else off (503 `photos_off`). The table `shop_photos` keeps one
row per photo.

- `GET /v1/sync/books/{books_id}/photos`: the list (`kind`, `name`, `bytes`,
  `sha256`, `updated_at`). Pull gate.
- `PUT …/photos/{kind}/{name}?device_id=…`: the raw file. WebP or AVIF by
  its bytes, at most 500 KB, a plain name ending in `.webp` / `.avif`
  (`photo_invalid` otherwise); 5,000 photos a shop at most. Push gate, and
  the device must be allowed to push (registered, not revoked, no other
  lease). The same bytes again change nothing (`stored: false`). An
  `attachment` is WebP, PDF (`%PDF-`) or UTF-8 text by its bytes, matching
  its name, at most 5 MB (`MAX_ATTACHMENT_BYTES`; the route takes bodies up
  to that), 100,000 a shop; photos are counted apart.
- `GET …/photos/{kind}/{name}`: the file, with `Content-Type` and
  `x-photo-sha256`. Pull gate.
- `DELETE …/photos/{kind}/{name}?device_id=…`: push gate.
- `DELETE …/photos?device_id=…`: every photo of the shop (the owner's
  "Delete photos"); attached files stay. Push gate. Deleting the shop's
  copy or the account takes attached files too.

### Staff PINs

A `staff` row's `pin_hash` (a salted hash, never the PIN) is kept sealed
with `PIN_SEAL_KEY` (64 hex characters; `src/pin_seal.rs`), bound to the shop
and the person; only the newest per person stays, and only the shop's own
pull opens it. Without the key it is not kept. A `password_hash` is never
kept. Production key: `scripts/live-billing-flip.sh pins` (docs/LIVE_BILLING.md).

### Clearing part of the history

`POST /v1/sync/books/{books_id}/clear` (push gate, a device that may push,
the shop's diary turn as a push) deletes the events the Server names:
`{"device_id", "sale_ids": […], "move_ids": […], "rows": [{"t", "key", "ids"}]}`
— each sale's `sale.finalize` and its `sale.void` / `sale.refund` /
`sale.undo` / `sale.amend`; `stock.move` events by id; `row.put` / `row.del`
events of table `t` whose row's column `key` is one of `ids`. 5,000 ids a
call at most (`batch_too_large`). Answers `deleted` and `freed_bytes`, which
come off the shop's storage. The Server pushes the opening balances at the
cut-off before it asks (`docs/KHAYNJO_SYNC_SPEC.md`, "Clearing cloud
history").

Metering as for events: a stored photo counts against the quota; a photo
sent counts as normal sync when it changed in the last 30 days, as a copy
when older, and past the copy allowance it is sent slower, never refused.

### Viewing a shop from another device

Read-only routes for the app's "View only" mode. Same sign-in, ownership and
entitlement as a pull; not metered (a few KB each). Bills are matched by
`book_events.business_at` (migration 0020: the bill's `user_at`, else
`created_at`).

- `GET /v1/view/books/{books_id}/shop`: name and the settings the screens
  need (`currency`, `decimal_sep`, `thousands_sep`, `org_name`, `tax_label`).
- `GET /v1/view/books/{books_id}/sales?from=…&to=…` (RFC 3339, at most 31
  days): `bills`, `total_paise`, `tax_paise`, `net_paise`, `voided` and
  `refunded` (`bills`, `total_paise`), `by_method`, `top_items` (20 by
  quantity) and `list` (the 200 newest bills).
- `GET /v1/view/books/{books_id}/bills/{sale_id}`: the bill as last amended,
  its `status` and `changes` (`kind`, `reason`, `by`, `at`); 404 if unknown.
- `GET /v1/view/books/{books_id}/items`: every product with price,
  availability, category, kind, unit and `on_hand` (null when untracked).

### A shop's entitlement

`GET /v1/sync/books` (per book) and `GET /v1/sync/books/{books_id}/status`
carry:

```json
{
  "entitlement": {
    "plan_id": "live_cloud",
    "includes_live_cloud": true,
    "includes_support": true,
    "state": "live",
    "ends_at": "2027-12-06T10:00:00+00:00",
    "quota_gb": 10,
    "speed_mbps": 2.5
  },
  "messaging_allowed": true
}
```

- `entitlement` is `null` when nothing was bought for the shop.
- `state` is `live` (inside the paid term, or an open-ended one), `grace`,
  `retrieve_only` or `ended` — worked out by the same function the gate uses
  (`entitlement::coverage`), so it says what sync will do. A support-only
  year has no grace or retrieve window: it is `live` until its end, then
  `ended` (`includes_live_cloud: false` says there is no sync either way). A
  row that is not active is `ended`.
- `ends_at` is `null` for an open-ended term (custom); `quota_gb` and
  `speed_mbps` are `null` where the plan has none.
- `messaging_allowed`: whether paid messaging (WhatsApp through Wadhu
  Connect, Cloud SMS) may be sent for this shop — live cloud (or Custom) in
  its term or in grace; not in the retrieve window or after, not for
  support-only, not without a row. It is the rule only
  (`entitlement::messaging_allowed`); no route sends anything yet.

### What a payment activates

A payment activates the checkout row this service wrote when the checkout
was made — its account, plan, shop, quota, speed and price (any support
credit already taken off) — and nothing else. A Paddle transaction's
`custom_data` is never read for that: a buyer can write it.

- **Confirm** (`POST /v1/billing/confirm`) looks up this service's checkout
  for the `transaction_id` first: none → 404 `checkout_not_found`, another
  account's → 403 `transaction_other_account`, and Paddle is not asked.
  Only then is Paddle's API asked whether the transaction is `completed` or
  `paid`.
- **Webhook**: only `transaction.completed` activates, for the checkout that
  carries its transaction id (`data.id`). Answered 200 and changing
  nothing: `subscription.*`; any event whose `custom_data.product` is
  another app's (the apps share one Paddle seller account); and a completed
  payment no checkout of this service carries — kept as handled (a replay
  is a no-op) and logged as a warning with its transaction id, subscription
  id and product. When its subscription is the one a paid checkout of this
  service started, the warning says it is a **renewal that was charged and
  NOT applied**: only a checkout made while the price was still recurring
  (before 2026-12-20) can renew; cancel that subscription in Paddle and
  refund the payment.
- **Webhook sender:** the webhook is taken only from the addresses Paddle
  lists at `GET {Paddle API}/ips` (`data.ipv4_cidrs`; live and sandbox have
  their own lists), fetched by the service and refreshed hourly, never
  written into the code. Behind the AWS load balancer the sender is the
  LAST `X-Forwarded-For` entry (the one the balancer appended), and only
  when the connection comes from a private address; a direct caller is
  judged by its connection. An address not on the list is fetched for once
  more (Paddle may just have added it) and then refused with 403
  `not_paddle_sender`; a correctly signed event refused this way is logged
  as an error. When the list cannot be fetched the signature alone decides
  and that is logged: a real payment is never lost to the list. The
  signature is checked in every case. `PADDLE_WEBHOOK_IP_CHECK=0` turns the
  gate off.
- **A year is prepaid once** (owner's decision 7, 2026-12-20): the Paddle
  price has no billing cycle, so Paddle never charges the card again by
  itself. A year bought while the shop's live cloud is still in its term
  starts where that term ends (the days already paid for are kept) and the
  new size applies at once; bought after the term ended, it starts that day.
- **The amount is compared:** a Paddle payment pays its checkout only when
  it was in INR and its subtotal less any discount (before tax) is at least
  the checkout's price. The price is sent tax exclusive (`tax_mode:
  external`), so that subtotal is the price. Otherwise the checkout is
  `superseded` and a warning is logged (a person refunds or settles it).
- **Startup guard:** with `BILLING_ENABLED=1`, the API refuses to start in
  `BILLING_MODE=live` unless the Paddle API key is a live one
  (`pdl_live_…`), the client token is live (`live_…`), the webhook secret
  and `PADDLE_PRODUCT_ID` (`pro_…`) are set, `BILLING_ALLOW_MOCK` is off and
  `BILLING_SUCCESS_URL`, `BILLING_CANCEL_URL` and `PUBLIC_API_BASE` are
  `https://`. In sandbox it refuses live keys.
- `outcome` in the answer of confirm and sandbox complete says what the call
  did: `activated` (the entitlement was written; the plan mail is sent),
  `already_active` (activated before; nothing changed), or `superseded`.
  **Superseded**: paid, and nothing changed — the checkout was made before
  the shop's current entitlement began; or it is support only for a shop
  whose live cloud is in its term or grace; or it is support only for the
  account (no shop), older than the account's latest checkout or paid while
  the account's plan has support in force (live cloud in its term or grace,
  or a support-only year). Support only is not sold since 2026-12-15 —
  checkout refuses it as `unknown_offer` — so these rules are for the
  payment of a support-only checkout made before then, which is recorded
  (activated or superseded), never refused. Its row says
  `superseded`, a warning is logged, no mail is sent; a person credits or
  refunds it. It answers `superseded` again, and writes nothing, every time
  it arrives.
- **Support credit**: since 2026-12-15 a support-only year takes nothing
  off a live-cloud price (`pricing::support_credit_paise` is 0; floor and
  support are folded into the unit rates, docs/CLOUD_PLANS.md), so every
  live-cloud checkout is the list price. The rule the code still keeps, for
  whatever the credit is: a live-cloud checkout may take the unused part of
  a support-only year — the shop's own year, or the account's unattached
  one while no shop has an entitlement. It is decided when the
  checkout row is written, with the account locked (an activation locks the
  account first too), and held by one pending checkout of that source at a
  time for 24 hours: another shop's checkout never takes a shop's own year,
  and the account's year is promised once. Asking again for the same shop
  and offer replaces the older pending checkout.
- Paddle charges live cloud an amount worked out for its configuration,
  against `PADDLE_PRODUCT_ID`; a `paddle_price_id` on the `live_cloud` row is
  ignored. Support only may use its fixed price id.

### Onsite agent jobs

Setup, templates and onsite help, sold by Gotigin and done by an agent
(rules and settings: docs/CLOUD_PLANS.md §2.6; code `src/onsite.rs`).
Customer routes need the sign-in; the agent has no sign-in and sends the
token of their private link (`ONSITE_AGENT_URL#t=…`) in the body; ops routes
take `X-Ops-Token` (`scripts/onsite-jobs.sh` wraps them).

| Method | Path | Who | Purpose |
| --- | --- | --- | --- |
| GET | `/v1/onsite/jobs` | customer | their jobs (newest first) and the `rules`; the quote shows once Gotigin approved it, Gotigin's share never |
| POST | `/v1/onsite/jobs` | customer | ask an agent `{agent_id, contact_name, contact_phone, place, needs, books_id?}`; the agent must be `support` or `sales_and_support` (`agent_not_onsite`), at most 5 open (`too_many_jobs`) |
| POST | `/v1/onsite/jobs/{id}/cancel` · `requote` | customer | before paying: cancel, or ask the agent for a new quote |
| POST | `/v1/onsite/jobs/{id}/checkout` | customer | Paddle transaction for the approved total (needs `PADDLE_ONSITE_PRODUCT_ID`), or mock in sandbox |
| POST | `/v1/onsite/jobs/{id}/confirm` | customer | `{transaction_id}` after Paddle's window; the webhook does the same |
| POST | `/v1/onsite/jobs/{id}/sandbox/complete` | customer | complete a mock payment (sandbox + `BILLING_ALLOW_MOCK=1`) |
| POST | `/v1/onsite/jobs/{id}/running` | customer | "my shop is running": support days start; each part of the agent's pay that waits for "running" falls due its days later |
| POST | `/v1/onsite/jobs/{id}/complaint` | customer | `{text}`: the agent's unpaid parts are held, support is mailed |
| POST | `/v1/onsite/agent/view` · `quote` · `decline` · `done` | agent | `{token, …}`; quote = `{work_paise, travel_paise, other_paise, support_days, note}` |
| GET | `/v1/ops/onsite/jobs?status=open\|due\|<status>` | ops | list (`due` = a part owed to an agent now) |
| GET | `/v1/ops/onsite/jobs/{ref}` | ops | everything, with parts and events |
| POST | `/v1/ops/onsite/jobs/{ref}/approve` · `send-back {note}` | ops | release the quote to the customer (`{note?, plan?}`: a plan here is this job's own), or back to the agent |
| POST | `/v1/ops/onsite/jobs/{ref}/max` | ops | `{max_inr, note?}`: allow this job more (or less) than the usual maximum, before approval; 0 = the usual one |
| POST | `/v1/ops/onsite/jobs/{ref}/payouts/{part}/due` | ops | `{due_at: "now"\|RFC 3339, note?}`: pay a part earlier or later, as agreed with the agent |
| POST | `/v1/ops/onsite/jobs/{ref}/payouts/{part}/paid` · `recovered` | ops | `{reference}` of the bank / UPI payment (to, or back from, the agent) |
| POST | `/v1/ops/onsite/jobs/{ref}/resume` | ops | `{note}`: close a complaint, held parts go on |
| POST | `/v1/ops/onsite/jobs/{ref}/refund` | ops | `{note, no_show?, adjustment_id?}`: refund the held parts through Paddle (partial adjustment), or everything for a no-show |
| POST | `/v1/ops/onsite/jobs/{ref}/agent-link` | ops | a new private link for the agent (the old one stops working) |
| POST | `/v1/ops/onsite/jobs/{ref}/reassign` | ops | `{agent_id, note}`: the agent did not come (shop not yet running): the paid job goes to another agent at the same price; the first is paused |
| POST | `/v1/ops/onsite/agents/{agent_id}/plan` | ops | `{plan}`: the payment plan agreed with this agent for jobs approved from now on; empty = the default |
| POST | `/v1/ops/onsite/agents/{agent_id}/pause` · `unpause` | ops | a paused agent takes no new onsite jobs (a no-show refund or a reassign pauses them) |

The agent's pay follows a payment plan (`ONSITE_PAYOUT_PLAN`, default
`50@running+20,50@running+45`: nothing at payment, 50% 20 and 50% 45 days
after the shop is running), replaced by the agent's own plan or the one
the job was approved with. Each part waits for the payment (`paid`) or for
"running", plus its days, and always while a complaint is open. A no-show
refund is possible only before "running", so with the default plan Gotigin
has paid the agent nothing; payouts plus refunds
never exceed what the customer paid. Nothing is refunded without support's
decision. An hourly run marks a job running after
`ONSITE_AUTO_RUNNING_DAYS` of customer silence once the agent said done, and
mails support once for each part that falls due. Live refunds need `adjustment.write` on the Paddle API
key (Paddle approves live refunds before they go out); without it, refund in
Paddle's dashboard and pass its `adj_…` as `adjustment_id`.

### Deleting an account

The website's `/account/delete` page (the app opens it) deletes an account.
With a sign-in entered in the last 10 minutes it calls `POST /v1/me/delete`,
then deletes the Firebase user itself (this service holds no Firebase admin
key). At once the account row becomes a tombstone: its Firebase id,
username, email, phone and name are taken off, so the same sign-in only ever
makes a new, empty account. The person chooses `keep_days`: 0 deletes the
shops' cloud data now; up to the latest paid year's end (30 days without
one) keeps it locked until then. An hourly run (`account_delete::run`)
purges what reached its day: events (sales, staff, sealed PINs, customers,
settings), photos and their files, devices and leases, WhatsApp sends and the
shop's link at Wadhu Connect, usage, reminders and shop names. Each step
deletes what is still there, so a run stopped halfway is finished by the
next.

Kept for good: the tombstone and its payment records (`billing_checkouts`,
`billing_events`). Kept while a paid year lasts: a bare shop row and its
`shop_entitlements` row, the verified email (lower case) and the SHA-256 of
the recovery code shown once at deletion, so the same person can take the
remaining time back; when the year ends they go too.

Coming back never happens by itself. `GET /v1/me/deletion` lists, under
`kept`, deleted accounts whose kept email is the caller's **verified** email;
a recovery code finds one for anyone holding it. A phone number never
matches (numbers are given to other people again). `restore` moves the shops,
their entitlements and devices to the caller's account; the app then finds
the shop under the account (`GET /v1/sync/books`) and links it again. A
sign-in whose Firebase user was never deleted (the page closed halfway) is
recognised by `old_firebase_uid` and answered `unfinished: true`, so the
page can finish.

### Error body

Every answer that is not 2xx, from every route, is JSON:

```json
{ "error": "shop has no live cloud entitlement", "code": "no_entitlement" }
```

`code` is stable — branch on it (and on the status). `error` is a fixed
English sentence for a person; its wording may change. What the database or
the payment gateway said is never in either: it is logged (error level) and
the client gets `internal` or `gateway`.

### Error codes

| Code | Status | Meaning |
| --- | --- | --- |
| `unauthorized` | 401 | no token, or the token was not accepted |
| `bad_request` | 400 (a body the route cannot read: 400 / 415 / 422) | a body, query, path or id that is not what the route takes; also a webhook whose signature was not accepted |
| `not_found` | 404 | no such route |
| `method_not_allowed` | 405 | the route does not take this method |
| `internal` | 500 | the service failed (the database, mostly); detail is in the log |
| `gateway` | 502 | the payment gateway failed or answered something unusable — and a payment whose entitlement could not be written; detail is in the log |
| `no_entitlement` | 402 | sync gate: nothing was bought for this shop |
| `ended` | 402 | sync gate: live cloud was bought and is over (past the retrieve window, or the row is not active) |
| `no_live_sync` | 403 | sync gate: the shop's plan (support only) has no live sync |
| `retrieve_only` | 402 | sync gate: second month after the end — fingerprint and pull work, push and lease do not |
| `books_not_found` | 404 | no such shop on this account (unknown, or another account's) |
| `books_other_account` | 409 on `POST /v1/sync/books`, 400 in billing | the shop is registered to another account |
| `device_revoked` | 403 | the device was revoked for this shop: registering it, its lease (even with `steal`) and its push |
| `device_not_registered` | 400 | lease or push for a device not registered for this shop (`…/devices` comes first) |
| `lease_held` | 409 | push while another device holds the writer lease, and it counts (not run out, its device not revoked) |
| `batch_too_large` | 400 | more than 200 events in one push, or more than 5,000 ids in one clear |
| `shop_busy` | 503 (with `Retry-After`) | push or destroy: another change to the shop's cloud copy held it for 5 s; nothing was changed — try again |
| `photo_invalid` | 400 | photo upload: not WebP or AVIF, over 500 KB, badly named, or the shop has 5,000 photos already |
| `photos_off` | 503 | photo storage is not set up on this API (`PHOTO_BUCKET` / `PHOTO_DIR` unset) |
| `billing_disabled` | 503 | billing is switched off on this API |
| `provider_unavailable` | 503 or 400 | the payment provider (or the sandbox mock) is not set up on this API for what was asked |
| `not_paddle_sender` | 403 | Paddle webhook from an address not on Paddle's `/ips` list (only when that list could be fetched) |
| `unknown_offer` | 400 | not an offer sold through self-serve checkout (`live_cloud` only) |
| `agent_not_found` | 400 / 404 | checkout named an agent id that is unknown, suspended, or not an agent; lookup 404 when no active agent |
| `agent_role_not_allowed` | 400 | purchase role not allowed for that agent type and shop state |
| `ops_disabled` | 503 | ops routes need `KHAYNJO_OPS_TOKEN` (unset) |
| `entitlement_exists` | 409 | ops: the shop a paid year would move to has an entitlement already |
| `whatsapp_unavailable` | 503 | WhatsApp is not set up on this API (`WADHU_CONNECT_KEY` unset) |
| `messaging_not_allowed` | 403 | WhatsApp link or bill for a shop with no live cloud year now (CLOUD_PLANS §6) |
| `whatsapp_not_connected` | 409 | bill for a shop that has not connected a WhatsApp number |
| `whatsapp_template_pending` | 409 | Meta has not approved the shop's bill template yet and the customer has not written in the last 24 hours |
| `whatsapp_refused` | 422 | WhatsApp did not take the message (a number not on WhatsApp, mostly); Meta's code is in the log |
| `books_id_required` | 400 | `live_cloud` is bought for one shop: send its `books_id` |
| `books_not_registered` | 400 | the shop is not registered yet (`POST /v1/sync/books` comes first) |
| `invalid_books_id` | 400 | checkout: `books_id` is not a shop id |
| `price_out_of_range` | 400 | quota below the minimum, off its step, or absurdly large (speed is accepted and ignored) |
| `checkout_not_found` | 400 on sandbox complete, 404 on confirm | sandbox complete: no such checkout; confirm: no checkout of this service carries that transaction (Paddle is not asked) |
| `checkout_other_account` | 400 | sandbox complete: the checkout belongs to another account |
| `payment_not_completed` | 400 | confirm: the gateway says the payment is not completed yet |
| `transaction_other_account` | 403 | confirm: the transaction's checkout belongs to another account (Paddle is not asked) |
| `invalid_transaction_id` | 400 | confirm: not a Paddle transaction id (`txn_…`) |
| `no_subscription` | 404 | `/v1/me/subscription`: the account has no row |
| `sign_in_again` | 403 | `/v1/me/delete`: the sign-in was entered more than 10 minutes ago; sign in again first |
| `keep_too_long` | 400 | `/v1/me/delete`: `keep_days` is negative or past the most allowed (the latest paid year's end, or 30 days) |
| `deleted_account_not_found` | 404 | nothing deleted is kept for this verified email or recovery code (or it was restored or purged already) |
| `job_not_found` | 404 | onsite job: no job with that id on this account (ops: no job with that reference) |
| `job_state` | 409 | onsite job: the job is not at a step where that can be done (e.g. paying before Gotigin approved the quote) |
| `agent_not_onsite` | 400 | onsite job: the agent id names a sales-only agent; onsite jobs need a support agent |
| `quote_invalid` | 400 | onsite job: a quote line is negative, or the total is 0 |
| `agent_link_invalid` | 404 | onsite job: the agent's private link is unknown or was replaced by a newer one |
| `payout_not_due` | 409 | ops: that part of the agent's pay is not due yet, is held by a complaint, or was paid already |
| `too_many_jobs` | 409 | onsite job: the account already has 5 open jobs |
| `quote_over_max` | 400 | onsite job: the quote's total is above the job's maximum (`ONSITE_MAX_TOTAL_INR`, ₹10,000, unless support allowed more for the job) |
| `agent_share_not_found` | 404 | ops: no sales agent share with that entry id |
| `agent_share_already_paid` | 409 | ops: the agent share is already recorded as paid (it is never paid twice) |
| `agent_share_cancelled` | 409 | ops: the agent share was cancelled by a refund; nothing is owed |
| `sales_agent_not_open` | 409 | the shop has no paid first cloud year in force that a sales agent could be added to (never bought, a free house year, refunded) |
| `sales_agent_recorded` | 409 | the shop's year already has its sales agent (it is never replaced here) |
| `sales_agent_too_late` | 409 | a forgotten sales agent can be added on the account page within `SALES_AGENT_LATE_DAYS` (30) days of paying; after that Gotigin adds it |
| `amount_not_payable` | 422 | onsite job: Paddle refused to charge the approved amount; support is mailed and changes the quote with the agent |

## AWS deploy

See [`scripts/deploy-aws.md`](scripts/deploy-aws.md). Ops profile: Gotigin / `ap-south-1`.
