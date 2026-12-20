# Multi-server + messaging wave — tracker

Owner plan of 2026-12-05 ("1B / 2C"), for all four apps — Khaynjo, Moklanjo,
Kirano, Tabiyat:

1. one install holds **several shops, each with its own books**, one open at a
   time;
2. the cloud **entitles and syncs each shop on its own** — one account may own
   many shops;
3. messages leave three ways: **Local SMS** (the shop's own phone),
   **WhatsApp through Wadhu Connect**, and **Cloud SMS**.

This file is the tracker. Whoever continues — a person or an agent — starts at
the first open row and keeps the rows honest: what was checked, how, and what
was not.

Work so far alternated between a Cursor session and Claude sessions. The branch
is `multi-server-messaging-wave`; nothing of it is deployed anywhere.

## Rules for this work (owner — locked)

- **Local / LAN first.** No AWS bring-up, no Firebase Hosting deploy, no live
  `BILLING_MODE` until the change is tested locally **and** the owner confirms
  *that* deploy. `./khaynjo-dev` itself calls AWS (it scales the hosted API
  down): a test run that must make no AWS call uses the isolated recipe in
  § How to continue.
- **No shared product crate.** Copy, then diverge — per app and per cloud
  service.
- **Docs are the source of truth; do not invent product shape.** Messaging
  contracts are Wadhu's (another workspace, read only):
  `wadhu-workspace/apps/wadhu-connect/docs/{INTEGRATOR,STATUS}.md`,
  `wadhu-workspace/docs/{LOCAL_SMS,TRANSPORTS}.md`,
  `wadhu-workspace/crates/wadhu-sms-client`. Kumkaj's own:
  [`SMS_MESSAGING.md`](SMS_MESSAGING.md), [`CLOUD_PLANS.md`](CLOUD_PLANS.md),
  [`KHAYNJO_SYNC_SPEC.md`](KHAYNJO_SYNC_SPEC.md).
- **Several shops on one install = isolated books files.** Never two outlets
  in one books file; wipe / backup / restore / remove act on the open shop
  only — `.cursor/rules/multi-server-isolated-books.mdc`.
- **WhatsApp:** do not reopen Meta App Review; do not present
  `connect.wadhu.com/onboard` as the finished client path; do not call today's
  open, unauthenticated Connect send as if it were multi-tenant.
- **Tests never touch the owner's display, printers or data** (private
  display, `KUMKAJ_PRINT_SINK=off`, `./scripts/check-tests-never-print.sh`).

## Where it stands (2026-12-07)

The wave's code is on `main`. **For everything still pending to make all
four apps, the clouds and the five websites production ready — with who does
each item and the order of the gates — read
[`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md).** This tracker keeps the
wave's detail (findings, fix shapes, test verdicts).

| Phase | What | State |
|---|---|---|
| 0 | Docs and rule say "several shops per install" | **Done** |
| 1 | Several shops per install, all four apps; printers per shop | **Done**, seen working on a desktop screen in all four. The same check is still required on every supported platform: Windows, Linux, and Android on the machines we have; macOS and iOS when a Mac is here. Apple stays in the product and in the code |
| 2 | Cloud per shop (Khaynjo's cloud first) | Server rules written, the review's defects 11–17 fixed with tests first, and the per-shop contract asked over HTTP on an isolated stack (88 checks); Khaynjo's own sync round passes against it (unpaid → mock purchase → push → pull, stock kept). The three sibling clouds are untouched |
| 3b | Local SMS, all four apps | **Built**, seen working against the real SMS Gateway service with no SIM; the defects found afterwards (items 1–3) are fixed and seen again on screen (26 messages). Not yet with a real SIM |
| 3a | WhatsApp through Wadhu Connect | **Built** in Khaynjo (2026-12-20): sign-up, state, bill send and delivery, checked against a dev Connect and its fake Meta. The other three apps are not started. Owner steps: `docs/WHATSAPP_CONNECT.md` |
| 3c | Cloud SMS | **Not started.** Price, provider and the rules are not decided |
| 4 | Live billing, hosted deploys | **Owner only** |

## Done, and how it was checked

### Phase 0 — docs and rule

Vision §5, `DESIGN.md` (DeviceSetup — Server Mode), `DEV.md` (Branches), and the
rule `.cursor/rules/multi-server-isolated-books.mdc`, which replaced the old
"one Server per install" rule.

### Phase 1 — several shops on one install (all four apps)

- `servers.json` (the list) + `servers/{id}/<app>.sqlite3` (one books file per
  shop). Server Mode: no shop → create the first; one → open it; several → a
  list with Open / Remove / Create new server.
- One shop open at a time; opening another closes the previous books and stops
  the LAN first.
- Remove asks for **that** shop's Owner PIN. The Owner wipe (Settings →
  Backup) acts on the open shop only. Backups and Restore are per shop.
- Per shop beside its books: printers (`printers.json`), the SMS phone
  (`sms_gateway.json`), backups. Moklanjo was the last app still sharing one
  printers file for the whole install (moved 2026-12-06).
- Found on screen and fixed (the unit tests had been green): Kirano's server
  list was a blank page; after Remove or wipe of the open shop its name stayed
  in the header; a refused Open / Remove / wipe was not shown as an error.

Checked: every test target of each app (verdicts below); on a private desktop
display in all four — first shop, second shop, restart, list, open, another
shop's PIN refused, Remove with no / wrong / right PIN, shop-setup wipe with
wrong / right PIN (the other shops and the device files stay), the list at
360 px wide.

Not checked: Android, Windows, the packages in `dist/` (not rebuilt).

### Phase 2 — cloud per shop (Khaynjo's cloud, `services/khaynjo-cloud`)

- Migrations `0007` (sync: books, devices, leases, events), `0008` (configure
  pricing: floor + GB + Mbps + support), `0009` (`shop_entitlements`, one row
  per shop).
- `entitlement.rs`: push / pull / lease are allowed for a shop by **that
  shop's** row — paid term, one month of grace, then retrieve-only for one
  more month, then closed.
- Checkout carries the shop (`books_id`); a payment entitles that one shop.
- The Khaynjo site's shop and account pages were changed for several shops per
  account (`sites/khaynjo/client/*`).

Checked: `cargo test` in the service; three Postgres-backed tests on a
throwaway local database (two shops of one account are entitled separately,
another account cannot entitle a shop, the windows after the term ends);
migrations 0001–0009 apply from scratch.

~~Not checked: any route through a running API; the site in a browser; the app
against it.~~ All three checked 2026-12-06 on an isolated stack (§ Test
verdicts: the HTTP smoke, the site's real pages, Khaynjo's sync round). Not
checked: real Firebase Auth, the Paddle overlay, anything hosted.

### Phase 3b — Local SMS (all four apps)

Settings → Local SMS: the app finds the shop's phone (Wadhu SMS Gateway) on
the Wi-Fi, pairs with the 6-digit Allow code shown on the phone, and a
background worker hands queued SMS to it. Each app has its own copy
(`sms_gateway.rs`, `store_sms.rs`, and the panel). The pairing is kept beside
that shop's books, so each shop pairs its own phone. With no phone paired, or
the phone not answering, messages wait and the counter never waits.

Checked on screen in each app against the real gateway service on a desktop
(no SIM): a short and a wrong code are refused as errors, the right code
pairs, a queued SMS is accepted with its row id as the idempotency key, the
phone's status is written back, a row with no text fails locally, an email row
is left alone, Forget phone leaves new SMS queued.

Not checked: a message leaving a real phone with a SIM; Android builds.

## Found, not yet fixed

Found on 2026-12-06 by reading the code against Wadhu's gateway source and by
eight read-only reviews (their full reports, with file and line for every
item, are in `target/ms-wave/scout/*.md` — not in git). Severity is as
reported; an item is not "confirmed" until a failing test shows it.

**Apps — Local SMS**

1. **Local SMS stops after 20 sent messages (all four apps).** The gateway
   does not report "delivered" yet (its plan: "Delivery reports … Not yet"),
   so a sent message stays `submitted`. The worker looked at the 20 oldest
   unfinished rows only, and asked the phone about them every 8 seconds for
   ever; once 20 had been sent, a new SMS was never handed over.
   **Fixed in all four apps, 2026-12-06** (see § In progress).
2. **The bill SMS carries the printer's marks** (Khaynjo, Kirano, Tabiyat):
   "Share WhatsApp" also queues the bill as an SMS, with the raw print text;
   a row is queued even with no customer phone, on a Client too, and once per
   tap. **Fixed in all three, 2026-12-06.**
3. A pairing answer that arrives after another shop was opened was shown (and
   saved) for the wrong shop; a shop removed while a pairing or a send was in
   flight could get its folder back. **Fixed in all four, 2026-12-06.**

**Apps — cloud sign-in and sync (older than this wave, all in the app-side
cloud code)**

4. ~~**A cloud sign-in on the lock screen opens the shop as Owner (all four
   apps).** Any account — even one registered that moment — unlocks the till
   without the Owner PIN, becomes the shop's linked account, and (Khaynjo)
   starts uploading the shop's diary to it.~~ **Fixed 2026-12-06 in all four**
   (`cloud_auth::lock_sign_in`, § Fix shapes). Checked by unit tests of the
   rule, the full suites and by reading; **not** exercised on screen — the
   apps sign in against Google's real Firebase Auth, which this work may not
   call.
5. ~~Khaynjo: a pulled `product.upsert` overwrites on-hand stock, including the
   device's own echo (the spec says "never sync absolute qty as truth").~~
   **Fixed 2026-12-06:** a product that is here keeps its count on hand; the
   device's own change coming back is skipped; a product that is not here (a
   restore) is taken whole. Test
   `a_pulled_product_change_never_rewrites_stock_on_hand` (failed first).
6. ~~Khaynjo: wipe policy 2 "Keep cloud · restore" does not restore (the pull
   cursor is not reset)~~ — **fixed 2026-12-06**, test
   `wipe_policy_two_pulls_from_the_start_again` (failed first). Still open:
   after a duress wipe the pause cannot be lifted from the screen (showing
   the Restore buttons then could tip off — owner decision).
7. ~~Khaynjo: the app handles no status code — "not entitled" (402 / 403) reads
   "Cloud HTTP 402", is retried every ~20 s for ever, and in the
   retrieve-only month a till that still has books cannot pull (it asks for
   the lease first and stops at the refusal).~~ **Fixed 2026-12-06:** the app
   reads the cloud's codes (and an older server's bare 402): "this shop has
   no live cloud" is a state said once, asked again every 15 minutes, never
   an error; in the retrieve-only month the till pulls and sends nothing.
   The four new status lines are English, like the other sync lines.
8. ~~Khaynjo: the sync loop is woken by almost every UI signal (a round about
   every second on a busy counter); a refreshed token is never saved.~~
   **Fixed 2026-12-06:** the loop wakes only when it is re-aimed; a renewed
   token is kept.
9. ~~Khaynjo: opening Client Mode leaves the cloud / backup / SMS workers on
   the Server shop that was open; a Client till can sign in and becomes a
   phantom cloud shop.~~ **Fixed 2026-12-06 in all four apps** (the workers are
   pointed away; the three siblings also drop what was in memory for the
   shop, as Khaynjo did); seen on a private display in Kirano and Moklanjo
   (Server shop → Client Mode → back, own PIN). A Client's sign-in links
   nothing (item 4).
10. ~~Nothing on screen says whether the open shop is signed in, as whom, or
    which cloud shop it is.~~ **Done 2026-12-06, a first wordless version in all
    four apps:** each shop's lock screen shows, under the account heading, the
    user name of the account it is linked to — in Khaynjo followed by the
    first eight letters of the shop's cloud id, the same eight the website
    shows in the cart (e.g. `asha42 · 7966e018`); nothing when the shop is not
    linked. Seen on a private display in all four at 1280 and 360 wide.
    Also done: the shop's name is
    sent to the cloud, the "Cloud plans / shop" link carries the shop's id
    (`?books=`), and the app's own checkout call can name the shop.
    Still open (needs words): whether that shop is paid, and when it last
    synced. Note for the owner: Khaynjo's header shows the shop's LAN id while
    the cloud line and the website show the first letters of its cloud id —
    two different eight-letter tags for one shop.

**Khaynjo cloud service** (`services/khaynjo-cloud`)

11. ~~The price formula has no upper bound on speed / quota: a crafted checkout
    can come out under the minimum, or at zero.~~ **Fixed 2026-12-06:** sanity
    ceilings and checked sums in `pricing.rs`; the test
    `absurd_numbers_are_refused_not_priced` first failed with "attempt to
    multiply with overflow". `cargo test`: "test result: ok. 14 passed; 0
    failed; 3 ignored".
12. ~~An older, unpaid checkout that completes later overwrites the shop's newer
    entitlement; one payment can activate up to four times (confirm + three
    webhook types), each moving the dates.~~ **Fixed 2026-12-06:** activation
    is idempotent per checkout, and a checkout made before the shop's current
    entitlement began is recorded as paid and changes nothing (a warning is
    logged so a person can credit or refund it).
13. ~~A failure between "payment event recorded" and "entitlement written"
    blocks that payment for good (no transaction).~~ **Fixed 2026-12-06:** one
    transaction around the event, the shop row, the account template and the
    checkout. Tests for 12 and 13 (each failed on the old code first):
    `pg_a_checkout_activates_once_whatever_arrives_for_it`,
    `pg_an_older_checkout_never_replaces_a_newer_entitlement`,
    `pg_a_failed_activation_leaves_nothing_and_a_retry_works`.
14. ~~Destroying a shop's cloud copy also deletes its paid entitlement.~~ **Fixed
    2026-12-06:** destroy empties the copy and keeps the shop's row and its
    entitlement (`db::destroy_book_copy`); the Postgres test
    `pg_destroying_the_cloud_copy_keeps_the_shop_and_its_paid_term` failed
    first, then "test result: ok. 4 passed; 0 failed".
15. ~~An event id is unique across all shops, so a copied shop cannot hold an
    event its original already pushed; one device row per device id breaks
    "destroy" when a copied books file shares the device id, and a device row
    is updated without checking the account.~~ **Fixed 2026-12-06:** migration
    `0010_per_shop_keys.sql` — events unique per (shop, event id), one device
    row per (shop, device), leases point at that pair; tests
    `pg_two_shops_can_hold_the_same_event_id`,
    `pg_a_device_id_on_two_shops_is_registered_for_each` (both failed first).
    The migration was also applied by hand to a database that already held
    a re-pointed device and a stale lease.
16. ~~A support-only credit can be used by two checkouts made before either is
    paid.~~ **Fixed 2026-12-06:** the checkout row is written before the
    gateway is asked (`db::reserve_checkout`, one transaction with the
    account locked) and a credit is promised to one pending checkout at a
    time; a retry for the same shop closes the older attempt; a checkout the
    gateway could not start frees it. Test
    `pg_a_support_credit_is_promised_to_one_pending_checkout` (failed first).
17. ~~Smaller: the Paddle transaction id goes into a URL unescaped; raw
    database errors reach the client; sync errors are plain text, so the app
    cannot read them; no route returns a shop's entitlement; `local-smoke.sh`
    still buys the removed `steady` plan; several "plan is active" mails per
    purchase; a lease for an unregistered device is a 500, and two devices
    asking at once could both get the lease.~~ **All fixed 2026-12-06.**
    The transaction id: `paddle::is_transaction_id`. One mail per purchase:
    only the call that activated mails. The lease: `db::take_lease`, one
    statement (`pg_the_writer_lease_goes_to_exactly_one_device`). The rest:
    every refusal of every route is JSON `{"error", "code"}` with a stable
    code (README § Error codes; a test keeps that table and the code list
    equal); database and gateway text goes to the log only; `GET
    /v1/sync/books` and `…/status` carry each shop's `entitlement` (plan,
    state live / grace / retrieve_only / ended, end, quota, speed) and
    `messaging_allowed` (live cloud or Custom, in term or grace — the rule
    only, no send route); `ensure` stores a changed shop name; `fingerprint`
    is gated like pull; `scripts/shop-smoke.sh` asks a running API the
    per-shop contract over HTTP and `local-smoke.sh` calls it instead of
    buying `steady`. The HTTP tests (`http_tests.rs`) were written against
    the old service and failed there first. Taken by the agent, say if you
    want them otherwise: a support-only term reads `live` until its end, then
    `ended` (no grace window, as checkout already treats it); three codes
    beyond the brief (`not_found`, `method_not_allowed`, `no_subscription`);
    a database failure while a paid shop row is written stays 502
    `gateway`. Found while checking it and ~~fixed 2026-12-06~~: a push
    from a device not registered for the shop was stored (only "not revoked"
    was checked) and its lease renewal then failed silently; it is now
    refused like the lease (400 `device_not_registered`; the app always
    registers first). Test `pg_a_push_from_an_unregistered_device_is_refused`
    (failed first: "was not refused (200 …)").

**Khaynjo site**

18. ~~The built pages (`static/js/shop.js`, `account.js`) are older than their
    sources and do not send the shop id.~~ **Fixed 2026-12-06:** rebuilt; a
    fresh build of each source is byte-equal to the tracked bundle (rebuild
    with `npm run build` in `sites/khaynjo` and check `git status` shows
    nothing new). `sites/khaynjo/public/` (the staged copy) still holds the
    old bundles until the next `preview-web.sh` / deploy copies them.
19. A shop is picked by typing its 36-character id by hand; ~~Checkout pays
    the first cart line only and never removes it (the next Checkout pays the
    same shop again)~~; the account page shows one plan for the whole
    account; refusals show only "Checkout failed"; ~~a visitor who signs in
    during checkout is sent back to the shop~~. **Fixed 2026-12-06, without
    new texts:** the app's "Cloud plans / shop" link (`/shop?books=<id>`)
    fills the shop's id, keeps it for the tab and takes it out of the
    address; each cart line has its own Checkout (the existing "Checkout"
    text) and a paid line leaves the cart (after the mock completion or
    Paddle's confirm, not on a refusal); Remove takes the line itself, not
    its row number (two tabs); a shop id is one shop in any letter case;
    cart rows are built as page elements, never from stored text, and a
    stored cart is checked when read; a sign-in during checkout stays on the
    account page and pays once; the checkout request leaves the address only
    once the cloud has answered; quota and speed are snapped like the
    sliders. Checked: `catalog.test.mjs` (tests for each rule) and a scratch
    headless-browser run of the real pages against a stand-in API — 63
    checks pass, and 27 of them fail on the pages built from the old sources
    (`target/ms-wave/site/site.md`). **Still open, all need words or an owner
    choice:** picking from a list of the account's shops (the list route now
    carries each shop's entitlement); one plan per shop on the account page;
    the cloud's reason instead of "Checkout failed" (the codes now exist);
    the support-only card using the id typed for live cloud; slider maxima
    on the account page; support-only cart lines carry no shop tag, so two
    of them read the same.
20. 19 new site texts are English stand-ins in all 110 packs and 8 changed
    ones keep old translations (five still say Steady / Swift / Priority);
    the live-cloud blurb in `client/shop-catalog.js` ("…for one shop. … Add
    another line for each extra shop.") is longer than its EN row, so other
    languages miss the sentence on how to buy for a second shop. `cargo test
    -p khaynjo-site` 2026-12-06: "test result: FAILED. 27 passed; 3 failed"
    — `keys_are_unique_and_english_is_unique` ("duplicate English "Live
    cloud""), `every_ui_string_is_keyed_or_skipped` (the `ui.rs` line "Shop
    plans at /shop · sign in at /account" has no key) and
    `every_catalogue_language_translates_every_key` ("19 rows still hold the
    scaffold's English stand-in" in each pack). The fourth predicted red,
    `html_and_script_copy_match_en`, passes since the shop page's empty-cart
    line was set to its EN text.

**Second review, 2026-12-06** — three fresh read-only reviews of everything
since `e9a364d8` (reports: `target/ms-wave/review/{cloud,site,apps}.md`, not
in git). Severity as reported; "→ repair" items were handed to a repair run
(each test first) — see § In progress.

**Status 2026-12-07 — items 21–52.** All repaired and merged to `main`
(PRs #7, #8), each with its own test, except these, which wait for the owner:
**23** and the 24-hour / credit-hold part of **24**, the paid-amount and
currency comparison in **21**, **47** (what relinking a shop to another
account means), **51** (queued messages brought back by a restore), and site
N5. **45** (Khaynjo stock moves) is repaired for what travels; compensating
money + recipes / reorder / carry landed later as **W8** (2026-12-14 —
see `KHAYNJO_SYNC_SPEC.md` § Money). Everything that remains pending
across all products is in
[`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md).

*Cloud service*

21. **High — a payment is activated from data the buyer controls.** The
    webhook and `/v1/billing/confirm` take account, plan, shop, quota, speed
    and price from Paddle's `custom_data` and never tie the payment to a
    checkout this service created: a checkout opened with Paddle.js for any
    cheap catalogue price in the seller account, with hand-written
    `custom_data`, would buy a year of the largest live cloud. → repair: a
    Paddle payment activates only through its own checkout row (same account,
    `external_id` = the transaction id), everything is taken from that row,
    `subscription.*` events activate nothing.
22. **High — a support-only payment replaces a live-cloud year paid just
    before it** (both checkouts made while the shop had nothing). → repair:
    support-only never replaces live cloud that still covers (superseded,
    logged).
23. Medium — buying support-only in the **retrieve-only month** replaces the
    live-cloud row, so the copy can no longer be fetched (CLOUD_PLANS §5
    promises that month). **Owner decision:** refuse support-only in that
    month, or keep support apart from the live-cloud row.
24. Medium — a **support credit can be spent twice**: a pending checkout
    holds the credit for 24 hours only, but stays payable after that; and the
    credit is decided outside the account lock (a race). → repair the race;
    **owner decision:** hold a credit until its checkout is paid or cancelled
    (an abandoned checkout then blocks it), or keep 24 hours (a credit can be
    used twice).
25. Medium — one shop's pending credited checkout takes away **another shop's
    own** credit (the hold is per account, not per credit). → repair: hold
    per credit source.
26. Medium — an unscoped support-only payment that writes nothing still reads
    "activated" and mails. → repair (superseded, logged).
27. Low — a superseded payment leaves no mark in the database and the payer
    reads "ok". → repair: checkout status `superseded` (migration 0011), and
    confirm / mock-complete say the outcome.
28. Low — checkout and activation take their locks in opposite orders
    (deadlock → 500, a retry works). → repair.
29. Low — a push re-takes the writer lease whatever happened meanwhile (a
    steal is undone). → repair.
30. Low — a revoked device can still take the lease; destroying the cloud
    copy forgets revocations. → repair.
31. Low (latent) — a `paddle_price_id` on the `live_cloud` row would charge
    that fixed price for any configuration. → repair.
32. Low — the webhook does not check which app a Paddle event is for (the
    four apps share one seller account). → repair.
33. Low (older) — two overlapping pushes for one shop can make a till's pull
    skip an event. → repair: one shop's pushes are serialised.

Also found, for decision 7 (renewal): the Paddle checkout is created as a
**yearly recurring price**, so Paddle will charge again every year — and
since one activation per checkout (12), that renewal changes nothing: the
customer is charged and the shop is not extended. After 21 it is logged as a
renewal "charged, not applied". This must be decided before live billing:
one-off prepaid year, or renewals that extend. And a second live-cloud
payment for a shop that is still covered restarts the year (decision 7 as
well).

*Khaynjo site*

34. **High — Back + reload after a sign-in during checkout pays the same
    line again** (the sign-in adds a history entry that still holds the
    checkout request, and the page pays what the address asks without
    looking at the cart). → repair: start only a line the cart still holds;
    the sign-in adds no history entry.
35. **High — a confirm that fails or is cut off leaves the paid line in the
    cart** to be paid again; nothing records the payment. → repair: the line
    leaves at Paddle's "completed", the confirm is kept and retried.
36. Medium — **open redirect** after sign-in through `?next=` (`/\evil…`).
    → repair.
37. Medium — a sign-in in one tab starts the same line's checkout in every
    tab waiting on it. → repair: a line being paid is marked for 10 minutes.
38. Low — the Paddle callback confirms with the first account that opened
    an overlay on the page. → repair.
39. Low — a shop id spelled without hyphens is paid as "no shop". → repair.
40. Low — a line changed in another tab is removed by the payment of its
    older configuration. → repair.
41. Low (older) — when `/v1/me` fails the visitor who came to pay is told
    nothing, and a later render can start the checkout by itself. → repair.

*Apps* (all four unless named)

42. **High — the cloud password stays on the lock screen after a failed or
    cancelled sign-in** (no internet, a timeout, Cancel). The fields are one
    set for the install; later anyone can tap Continue, and if it is the
    shop's linked account the shop opens as Owner without a PIN. → repair:
    the password is emptied on every answer, on Cancel and on every unlock.
43. Medium — a sign-in is judged by who is unlocked **when its answer
    arrives**: an unlock in those seconds (even the emergency PIN) links the
    stranger's account. → repair: any unlock, lock or shop switch after a
    sign-in started drops its answer.
44. Medium — a held sign-in survives an explicit Lock and the Owner's own
    cloud unlock, and the Owner's next PIN links the stranger. → repair: a
    lock and every unlock that does not settle it drop it.
45. Medium — Khaynjo: **stock rebuilt from the cloud never takes sales
    off** (Clear history with "Keep cloud · restore", or a new device that
    restores): a sale lowers stock here but reaches the cloud only as a sale,
    and a pulled sale changes no stock. → repair, as the sync spec says
    ("stock on hand = sum of movements"): an imported sale or refund changes
    stock as the same one made here does.
46. Low — Khaynjo: on a Client till that kept a session from an older
    build, the cloud loop is pointed back at the till's cache at the next UI
    signal; "Cloud plans / shop" on a Client names the cache. → repair.
47. Low — Khaynjo: a shop relinked to **another account** never syncs again
    and nothing says so (409 every 20 s); a token renewal can write the old
    account's session back. → repair the pacing and the race; **owner
    decision:** what relinking a shop to another account means for its cloud
    copy (the cloud keeps it under the first account).
48. Low — Local SMS: an unlock can wait up to ~0.5 s for the SMS worker
    (it is re-aimed while the app state is held). → repair.
49. Low — Local SMS: Forget phone, or a wipe, does not stop a round already
    handing messages over. → repair.
50. Low — Local SMS: the "sent" lot is picked by creation time but followed
    for two minutes from its handoff (no effect until the gateway reports
    delivery). → repair.
51. Low — Local SMS: messages that were queued in a restored backup are
    handed over again (only the phone's memory of the key stops a second
    send). **Owner decision:** what a queued message brought back by a
    restore should do.
52. Low — sign-in answers can be mixed up (Continue, Cancel, Continue with
    another account) or lost; in Khaynjo a sync status can overwrite a
    sign-in answer. → repair.

**Older WhatsApp panel in Khaynjo** (Settings → WhatsApp, the shop's own Meta
token; not part of this wave — listed so it is not lost): Test and Send block
the UI thread for up to 45 s; the bill PDF shows `?` for ₹ and for any
non-Latin text; a send that ended "Unknown" can never be repeated; the
consent toggle never turns on at a Client; "Share WhatsApp" on Android only
copies the link.

## In progress at the handover (2026-12-06)

- **Local SMS fixes (items 1–3), all four apps** — `sms_gateway.rs`,
  `store_sms.rs`, the pairing answer (`app/main_impl.rs` in Khaynjo,
  `app/sms_panel.rs` in the others) and the bill SMS (`app/match_event.rs`;
  Moklanjo has none). The worker takes
  its work in three separate lots (to hand over · still on the phone · sent
  and waiting for a report), asks about a sent row for two minutes only,
  settles a message the phone does not know as `indeterminate`, gives up a
  pass at the first call the phone does not answer, opens the books only for
  two short looks under a gate that `watch()` also takes (so a removed shop is
  never opened again), and never re-aims itself from a late `poke`. Unit tests:
  among them `sent_rows_never_hold_up_new_ones` (fifty queued, all fifty
  handed over once) — verdicts in § Test verdicts. Seen on a private display
  in all four apps: 26 queued SMS, all 26 handed to the lab gateway in
  order, each with its row id as the key. The lab has no radio, so each
  ended `failed` with the gateway's own reason ("Android-first app — run
  on a phone/tablet with a SIM"); the case of a real phone — sent messages
  that stay `submitted` — is proven by the unit test only. **Not yet:** a
  real SIM.
- **Cloud service hardening (items 11–17)** — done 2026-12-06, one small
  commit per fix, each test first: the price overflow (11), destroy keeps
  the paid term (14), the transaction id and the writer lease (17), payment
  activation in one transaction and once per checkout (12, 13), per-shop
  event and device keys (15), the support credit (16), the error bodies,
  the readable entitlement and the HTTP smoke (the rest of 17). The
  agreed shape of each fix is in § Fix shapes below. Open: an independent
  review of the whole service change (running 2026-12-06; reports go to
  `target/ms-wave/review/`).

- **Repairs of the second review** (items 21–41, without 23 and the
  24-hour part of 24) — **landed 2026-12-07**, each track checked by an
  adversarial reviewer, and the reviewers' findings fixed in turn:
  - **Cloud** (`services/khaynjo-cloud`): `15e81c9c` (21–33 and migration
    0011: each Paddle payment activates only its own checkout row, support
    never replaces live cloud on a shop row, superseded payments recorded,
    the support credit decided under the account lock, live cloud priced from
    its configuration, a push renews only a lease it may take, a revoked
    device stays revoked after destroy, one shop's pushes take turns);
    `b6f81fbf` (review N1: a waiting push holds no pool connection and answers
    503 `shop_busy` after 5 s, refusals come before the wait); `e2ccd147`
    (review N2: an account-wide support payment after live cloud is
    `superseded`, not `activated`); `c4cd9a4e` (review N3: the Postgres suite
    passes run side by side). Verified: unit 30 ok; Postgres 41 ok
    single-threaded on a fresh database and in parallel (8 runs); migration
    0011 over a database at 0010; shop smoke 97/97 against an isolated API.
    Report: `target/ms-wave/repair/cloud-final/REPORT.md`.
  - **Site** (`sites/khaynjo`, `sites/_shared/shop`): `d9dc35f1` (34–41 and
    the snapToStep minor; F1–F8 each re-checked in a headless browser on the
    committed tree); `7b2aa0c5` (review N1: a tab that gives up a checkout no
    longer holds that line for ten minutes, the mark is now a two-minute
    lease renewed while the checkout is open); `90879e70` (N2: a cart kept
    only in page memory can be paid again — a regression against HEAD);
    `63894695` (N3: a kept confirm no longer holds up the account page);
    `4d302e93` (N4: the payer who signs back in on the same page is confirmed
    at once); `9e66455f` (N6: a kept confirm is dropped once the cloud refuses
    it for good; a `payment_not_completed` stays kept). Final tree: every
    site check passes (catalog unit tests, static check, bundles byte-equal
    to a fresh build, the headless
    smokes `run`/`repair`/`verify`/`final`: 124 / 59 / 52 checks, F3 probe
    40/40). `cargo test -p khaynjo-site`: 27 pass, 3 fail — the known
    locale failures of item 20, not new. **Not run:** `real-api.mjs` (no
    isolated API started this round). **Owner decision:** N5 (a duplicated tab
    is the same tab) is left as decided. Reports:
    `target/ms-wave/repair/site-verify.md`, `target/ms-wave/repair/site-final/`.
  - **Test-harness notes for the next agent:** N1 Cancel state path is covered
    in Khaynjo via `abandon_cloud_auth_work` (W9, 2026-12-14); UI Cancel only
    paints after that helper. The site's
    `repair.mjs`, `verify.mjs` and `final.mjs` harnesses were adjusted for the
    new lease, and the stand-in transaction id was made to follow the real
    `txn_` rule; originals are kept beside them in `target/ms-wave/repair/site-final/`.
  - **Still open (low, the reviewer's list):** see § Found, not yet fixed.
    Owner's choices: item 23, the 24-hour part of 24, the credit-hold part,
    and the implementer's decision on duplicated tabs (N5).
- **Repairs of the app review** (items 42–52, without 51 and the relink
  meaning in 47) — started 2026-12-06 as a second workflow run: one agent
  per app at the same time (Khaynjo also 45–47), all four on the same fix
  shapes, then an adversarial check of Khaynjo and one of the three
  siblings, each running the full suites. Uncommitted changes under `apps/`
  are that run's. Reports: `target/ms-wave/repair/apps-*.md`.
  - **Siblings (Kirano, Tabiyat, Moklanjo) — verified and committed
    2026-12-07.** Items 42, 43, 44, 48, 49, 50, 52 in all three. The
    verifier (`target/ms-wave/repair/apps-siblings-verify.md`) ran each app's
    full suite green, the lock-guard scan, and the translation check. Two
    low findings, same in all four apps: a Cancel tapped in the instant after
    a cloud answer was ignored (N1) — **fixed in all four apps, `507b25ce`,
    each full suite re-run**; and the sent-lot query parses JSON for every
    sent row (N2) — **open, low**: it costs more as sent SMS pile up (50,000
    rows: 0.03 s vs 0.01 s), a later option is to limit that lot to the
    report window.
  - **Khaynjo (42–50, 52, and 45–47) — verified and committed 2026-12-07.**
    Its full suite is green (lib 563, shell 92, integration 9; no-print check
    clean; lock-guard scan clean; translation check clean). The one red it had
    — `no_text_is_left_in_english_in_most_packs`, 20 `duress_cloud_*` /
    cloud-wipe keys still English in all 110 packs — is fixed: the 20 keys are
    translated into every pack (`apps/khaynjo/translations/*.tsv`), with
    `DELETE CLOUD` kept literal (the store compares it). **Owner review:**
    brx, bo, dv, doi, awa, bho, as, kha, gn, ks, mni, lus, qu, trp, sat, tcy
    and my `ကလောက်` for cloud read weakest; have a native speaker read the
    cloud-wipe help text in those packs.

- **Three pieces were in flight when this line was written (2026-12-06).** If
  `git status` shows uncommitted files, they are unfinished work of one of
  these — look before keeping or discarding (`git diff`, the tests):
  1. ~~`apps/` — Khaynjo's cloud fixes (items 5–10) and, in all four apps,
     the workers pointed away when Client Mode opens~~ — landed 2026-12-06
     (`b009d7c0`, then the lock-screen commits `720ab97d`, `9f01e4fd`).
  2. ~~`services/khaynjo-cloud/` — the rest of item 17~~ — landed
     2026-12-06 (item 17). Report of that run:
     `target/ms-wave/cloud/contract.md`; its smoke stage stopped at a
     usage limit before writing a report, and the script it left was
     checked and run again by hand (§ Test verdicts).
  3. ~~`sites/khaynjo/client`, `sites/_shared/shop`, `sites/khaynjo/static/js`
     — items 18–19 without new texts~~ — landed 2026-12-06 (items 18–19).
     Report of that run: `target/ms-wave/site/site.md`.

## Fix shapes already worked out

So the next person does not have to derive them again. None of these takes a
product decision.

**Lock-screen cloud sign-in (item 4), all four apps**

- A sign-in opens the shop by itself only when it is the account the shop is
  already linked to (`meta.cloud_firebase_uid` equals the session's id).
- Any other sign-in — shop not linked yet, or linked to another account — is
  held in memory: nothing is saved, nothing is uploaded, the till stays
  locked, and the line says the Owner PIN is needed to link this shop to that
  account. When the Owner then unlocks with the PIN, the link is made
  (replacing an older one). Anyone else unlocking, a shop switch or a lock
  drops the held sign-in.
- On a Client the block does not link or sync at all (the shop device does).
- An emergency unlock (duress PIN, or the PIN typed as a login password)
  drops a held sign-in and links nothing.
- The answer of a sign-in is dropped when another shop is open by the time
  it arrives; the typed password is cleared once the cloud has answered.
- No new text was needed: the line shown is the translated "Signed in as
  …" followed by the translated "ENTER OWNER PIN".
- The lock screen's cloud fields (one set for the install) are emptied when
  another shop is opened — seen on a private display in Kirano: an e-mail
  and a password typed on one shop's lock screen were gone on the next
  shop's.
- Done 2026-12-06 in all four apps. Still open there: nothing on screen
  says a sign-in is waiting once the status line is gone.

**Cloud service (items 11–17)** — test first; schema changes only as a new
migration `0010`

- Price: reject non-finite numbers, generous sanity ceilings, checked
  arithmetic (an overflow is a 400).
- Activation: one database transaction around event row, shop row, account
  template row and checkout row; idempotent per **checkout** (a completed
  checkout changes nothing and sends no mail); a checkout created before the
  shop's current entitlement began is "superseded" — marked completed, no
  entitlement change, a warning logged for a person to credit or refund.
- Credit: while one pending checkout of the account (last 24 h) carries a
  support credit, another gets none — unless it is the same shop and plan (the
  older pending one is then marked expired).
- Destroy: empty the shop's cloud copy but keep the `books` row and its
  entitlement.
- Keys: events unique per (`books_id`, `event_id`); devices one row per
  (`books_id`, `device_id`), leases reference that pair; taking the lease is
  one atomic statement.
- Errors: every refusal is JSON `{"error": "...", "code": "..."}` with stable
  codes (`no_entitlement`, `ended`, `no_live_sync`, `retrieve_only`,
  `books_not_found`, `lease_held`, …); database text is logged, not returned.
- Readable entitlement: `GET /v1/sync/books` and `…/status` carry per shop
  `entitlement` (plan, state live / grace / retrieve_only / ended, end date,
  quota, speed) from the same function the gate uses, plus `messaging_allowed`
  (live cloud or Custom, in term or grace — the rule only, no send route);
  `POST /v1/sync/books` stores a changed `display_name`; `fingerprint` is
  gated like pull.
- A smoke test over HTTP against a running API (`scripts/shop-smoke.sh`, takes
  `BASE`), run on the isolated stack; `local-smoke.sh` calls it.
- Left as they are (owner): unused days when buying again mid-term, yearly
  auto-renewal, 365 days vs 12 months, the paid year on "start fresh".
- The complete brief for this work is `target/ms-wave/cloud/cloud-hardening-spec.js`
  (not in git; a workflow script whose prompts are the specification).

**After the service:** the app reads the codes (402 / 403 → stop the loop and
say "not paid" instead of retrying), pulls without the lease in the
retrieve-only month, sends the shop's name and its id with checkout, and shows
the link state; the site lists the account's shops from the API instead of
asking for a typed id, removes a paid line from the cart, and shows the
server's reason.

## Left — an agent can do it

In this order:

1. ~~Local SMS: fix, port, suites, on-screen check~~ — done 2026-12-06 (a real
   SIM is the owner's test).
2. ~~Lock-screen sign-in (item 4) in all four apps~~ — done 2026-12-06.
3. ~~Cloud service hardening (items 11–17), then the smoke on the isolated
   stack~~ — done 2026-12-06; an independent review of it is still to run.
4. Khaynjo app cloud fixes — items 5–9 done 2026-12-06; of item 10 the on-
   screen link state is left (needs words). ~~The end-to-end test of the
   app's sync round against the isolated API~~ — passed 2026-12-06 (§ Test
   verdicts).
5. ~~Khaynjo site (items 18–19)~~ — done without new texts 2026-12-06,
   checked headless against a stand-in API and against the isolated API
   (§ Test verdicts).
6. Words, once they are final: translate the new site texts (tracker item 20,
   `cargo test -p khaynjo-site`) in all 110 packs. ~~The 20 older English cloud
   texts in Khaynjo~~ — translated in all 110 packs 2026-12-07; a native
   read is the owner's (decision 17).
7. ~~Docs that still say "Steady+" for Cloud SMS~~ — `SMS_MESSAGING.md` and
   two stale status words in the vision corrected 2026-12-06 (the gate is
   "live cloud or Custom"). The plan file outside the repo still says
   "Steady+".

Not for an agent without the owner: WhatsApp through Connect beyond the server
gate (Wadhu has not written the onboarding, status, template or relay
contract; only the send request shape exists, and today's open route would
send a shop's bill from Gotigin's own number), and Cloud SMS (no provider, no
price, no rule for local versus cloud).

## Left — needs the owner

### Decisions

1. **Moklanjo's booking alert** ends with `Track: /track/<awb>` — a path that
   only opens on the desk's own Wi-Fi. With a phone paired it reaches
   customers as it is.
2. **"Share WhatsApp" also sends the bill by SMS** once a phone is paired
   (Khaynjo, Kirano, Tabiyat) — the whole receipt text, several SMS long. Keep
   it, make it a separate button, or shorten the text?
3. **Failed and waiting SMS are not visible** in any app; Moklanjo has no
   outbox screen at all.
4. **Khaynjo's existing Settings → WhatsApp** (the shop types its own Meta
   token; the app calls Meta directly) does not fit the Connect plan (the
   product's server sends; no Meta token on a device). Keep both, replace it,
   or hide it?
5. **WhatsApp through Connect:** one connection per shop or per account;
   included with live cloud or priced separately; where a shop owner completes
   Meta's sign-up from a desktop / Android app (needs Wadhu's answer too).
6. **Cloud SMS:** which provider; per SMS, prepaid credits or a bundle, and the
   prices; who registers sender ids and templates (India: DLT); when a message
   goes by cloud and when by the shop's phone; whether CRM campaigns may go by
   cloud at all.
7. **Buying again before the year ends** (raise quota, renew early): extend
   from the current end, prorate, or restart the year as the code does now.
   Yearly auto-renewal through Paddle, or a one-off prepaid year.
8. **A paid year when the shop's cloud copy is destroyed or the shop starts
   fresh** (new shop id): does the year follow the shop.
9. **The three sibling clouds** (Kirano, Moklanjo, Tabiyat) still sell Steady /
   Swift / Priority per account and their apps have no shop id. The docs say
   they follow "when their cloud ships" — now, or after Khaynjo is proven?
10. **Khaynjo copies the install's old shared printers** into any shop that has
    none (a new shop inherits them; removed printers come back) on installs
    that still have the old file. Moklanjo does not.
11. **The error bar covers the button at the bottom edge** in all four apps
    (worst in Moklanjo after a wrong wipe PIN).
12. **The Local SMS and WhatsApp settings icons** are copies of the Alerts
    bell.
13. **Review round 2, cloud (items 23 and 24):** item 23 and the 24-hour
    window part of 24 are the owner's; so is the credit-hold part of 24, and
    the review's point that a paid amount and currency are never compared
    with the price (not yet compared on purpose).
14. **Review round 2, app item 47 and 51:** what relinking a shop to another
    account should mean (47), and item 51 (the owner's call, unchanged).
15. **Review round 2, site N5:** a duplicated tab (the same browser session
    opened twice) is treated as the same tab. Accept, or make each tab count?
16. **Review round 2, site, a new visible message:** while the Paddle overlay
    is really open, another tab's Checkout for the same line still does
    nothing and shows no message. Showing one needs a new text — approve the
    words first.
17. **The 20 duress-cloud and cloud-wipe texts** were translated by agents
    into all 110 packs. Have a native speaker read the weakest: brx, bo, dv,
    doi, awa, bho, as, kha, gn, ks, mni, lus, qu, trp, sat, tcy, and the Burmese
    "cloud" word (`ကလောက်`) in `my`. The cloud-wipe help text must keep the
    literal `DELETE CLOUD`.
18. **Does the Owner's own login (not only the Owner's PIN) link a held cloud
    sign-in?** Today it does not: the fix shape names the Owner's PIN and
    the owner-setup / PIN-reset paths only, so a login unlock drops a held
    sign-in even when it is the Owner's. To let an Owner login link it, bring
    back the `emergency` flag in `try_unlock_with_login`, pass
    `st.unlock(member.clone(), !emergency)` and call `link_held_sign_in` after
    the guard; the emergency PIN typed into the login field must still pass
    `false`. Same in all four apps.

### Actions only the owner can take

- Pair a real phone with a SIM, send one SMS, watch it arrive.
- Try the builds on every supported platform we can run (Windows, Linux, and Android); rebuild the `dist/` packages. macOS and iOS are the same product: keep the Apple code; try those builds when a Mac is here.
- Approve each deploy by name (AWS, Firebase Hosting, live billing) — none is
  made without it.
- ~~Merge this branch into `main`.~~ Done 2026-12-07: PR #7 (merge commit 720d1203), at the owner's request. Self-approval is refused by GitHub, so it was merged without an independent review; the repo has no branch protection.

### The owner's test round (proposed 2026-12-06)

What the agents cannot test. The safe steps come first; nothing here calls
AWS or live billing unless the step says so.

1. **Local SMS with a real SIM** — any one app first, then the other three.
   An Android phone with a SIM running Wadhu's SMS Gateway, on the shop
   Wi-Fi. Settings → Local SMS → type the Allow code the phone shows → Pair.
   - Khaynjo, Kirano, Tabiyat: a sale with a customer phone → Share
     WhatsApp → one SMS arrives, plain text (no printer marks). A second tap
     while it waits sends nothing more.
   - Moklanjo: book a consignment with a notify phone → the alert arrives
     (it ends with the LAN-only `Track:` path — decision 1).
   - Phone off, or off the Wi-Fi → the message waits; phone back → it
     goes, once.
   - Watch for: a message sent twice, one that never leaves, the counter
     waiting for the phone.
2. **Several shops on every supported platform** (each app): two shops,
   open each, Remove one with its own Owner PIN, Owner wipe on the open
   one — the other shop, its printers and its paired phone stay. Run it
   on Windows, Linux, and Android now (desktop, laptop, tablet, or
   phone). macOS and iOS take the same check when a Mac is here; keep
   writing that code until then.
3. **Your own dev stack (`./khaynjo-dev`)** — first copy the dev database
   (`pg_dump` from the `khaynjo-cloud-db` container): at its next start the
   API applies the migrations this volume has not seen, up to 0010, which
   changes the event, device and lease keys. Then:
   - Khaynjo's lock screen: sign in with your account on a shop that is not
     linked → the line asks for the Owner PIN; unlock with it → under the
     account heading the shop shows your user name and the first 8 letters
     of its cloud id. A sign-in with another account does not open the
     shop.
   - "Cloud plans / shop" opens the shop page with that shop filled in →
     the Checkout on its row → Paddle sandbox: pay, cancel, decline. After
     pay the line leaves the cart, and the app's next round syncs.
   - A second shop on the same account: buy for it separately; each keeps
     its own term.
4. **Rebuild `dist/`** and try the packages — nothing in `dist/` was rebuilt
   in this wave.
5. **The decisions above** — most need a sentence or two.

## Test verdicts

**2026-12-07, the repair round (latest; the lines below are verbatim from
the runs).**
- Khaynjo, full suite on the commit `a85bb903` tree: lib `563 passed; 0
  failed; 6 ignored`, shell `92 passed`, integration `9 passed`; no-print
  check clean; lock-guard scan clean; `check-ui-translations.sh --app khaynjo`
  "UI translations complete for: khaynjo". After the Cancel fix (`507b25ce`),
  the same full suite again: lib `563 passed; 0 failed; 6 ignored`, shell
  `93 passed`.
- Kirano, Tabiyat, Moklanjo: full suites green on `47d6211f`, and again after
  the Cancel fix (`507b25ce`): Kirano lib 363 / bin 67 / integration 13,
  Tabiyat lib 364 / bin 67 / integration 13, Moklanjo lib 353 / bin 52 /
  integration 9, each `0 failed`.
- Cloud (`services/khaynjo-cloud`): unit `30 ok`; Postgres `41 ok` on a fresh
  database, single-threaded, and parallel (`--test-threads=8`, 8 runs); 0011
  over a database at 0010 by psql; shop smoke `97 passed, 0 failed, 0 skipped`
  against an isolated API. Logs: `target/ms-wave/repair/cloud-final/`.
- Site: `catalog.test.mjs OK`; `check-shop-static OK`; bundles byte-identical
  to a fresh build; headless smokes `run` (all pass), `repair` (124 checks),
  `verify` (59), `final` (52), `f3-probe` 40/40 ok. `cargo test -p
  khaynjo-site`: `27 passed; 3 failed` — the known locale failures (item 20).
  `real-api.mjs` not run.
- **Not run this round:** packaged builds for Windows, Linux, and Android, `dist/` packages,
  clippy, real SIM, real Firebase or Paddle, any cloud deploy.

2026-12-06, before the fixes listed above. Each app through
`./scripts/check-tests-never-print.sh <app> -- --no-fail-fast` (library, shell
tests in the binary, integration), verbatim:

- khaynjo: library "test result: FAILED. 532 passed; 1 failed; 5 ignored; 0
  measured; 0 filtered out; finished in 203.38s" — the one failure is
  `locale::tests::no_text_is_left_in_english_in_most_packs`, naming only the 20
  `duress_cloud_*` / `cloud_wipe_*` / `cloud_restore_btn` / `cloud_fresh_btn`
  keys (English stand-ins from before this wave; none of the SMS texts). Shell:
  "test result: ok. 82 passed; 0 failed; 0 ignored". Integration: "test result:
  ok. 9 passed; 0 failed".
- moklanjo: library "test result: ok. 339 passed; 0 failed; 3 ignored";
  shell "ok. 44 passed; 0 failed"; integration "ok. 9 passed; 0 failed".
- kirano: library "test result: ok. 349 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- tabiyat: library "test result: ok. 350 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- "no-print check clean: tests never reached lp / lpr / xdg-open" — all four.
- "lock-guard scan clean" — all four. `check-ui-translations.sh --app <app>`
  exit 0 — all four. Binaries build — all four.
- khaynjo-cloud: `cargo test` "test result: ok. 13 passed; 0 failed; 3
  ignored"; with a throwaway Postgres, `-- --ignored pg_`: "test result: ok. 3
  passed; 0 failed".

`ui-text-inventory.sh` (2026-12-06, on a copy of an empty test shop): Khaynjo
exit 1 with three texts outside an ℹ that are not in its allowlist —
`sms_status_label` "No phone paired — SMS stays queued" (this wave: shorten
it or allow it; the words are in 110 packs), and two older empty-state lines
an empty shop shows (`drafts_empty`, `stock_empty`). ~~Kirano exit 0~~ — that
run, like every run of the script in Kirano, Tabiyat and Moklanjo before
2026-12-06, walked **no screen**: the unlock clicked a fixed point that
missed their PIN field (a text field carries `"val"`, not `"t"`, so it could
not be clicked by id), and an empty walk still exited 0. Fixed in the script
(the PIN field is clicked by its id; an empty walk exits 2). Rerun the same
day on a copy of a new empty shop per app (logs `target/ms-wave/r15/inv/`):
Khaynjo exit 1, 23 screens, the same three lines; Kirano exit 0, 18
screens; Tabiyat exit 0, 19 screens; Moklanjo exit 0, 22 screens (these
three have no allowlist, so they cannot fail — their lists were read by
hand). This wave's only text outside an ℹ is `sms_status_label` (Kirano and
Tabiyat as in Khaynjo; Moklanjo's walk stops after Settings → Backup, so its
Local SMS row was not reached — same words). Older lines seen, not this
wave: `stock_empty` (Kirano, Tabiyat), `template_info` and
`client_template_info` (Kirano, Tabiyat), `country_hint` and the "type a
name and tap Start tracking" line in Moklanjo's inventory, and Moklanjo's
day close shows a raw value: "Business day: until_day_close · continues
until Record day close".

Not run: journey / visual-baseline / cert tiers,
Android, Windows, `dist/` packages (not rebuilt), the sites, anything hosted.

After the Khaynjo Local SMS fix (same day): `cargo test -p kumkaj-khaynjo --lib
sms` → "test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 527
filtered out"; `cargo build -p kumkaj-khaynjo --bins` exit 0, no warnings. The
full Khaynjo suite and the on-screen check were **not** run after it.

After the fix was ported to the other three (same day, logs in
`target/ms-wave/r10/`), every target per app, verbatim:

- kirano: library "test result: ok. 355 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- tabiyat: library "test result: ok. 356 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- moklanjo: library "test result: ok. 345 passed; 0 failed; 3 ignored"; shell
  "ok. 44 passed; 0 failed"; integration "ok. 9 passed; 0 failed".
- "no-print check clean" in the three; "lock-guard scan clean" in all four;
  the binaries of all four build.
- khaynjo-cloud after its fixes: `cargo test` "test result: ok. 15
  passed; 0 failed; 11 ignored"; on a fresh throwaway Postgres, `-- --ignored
  pg_`: "test result: ok. 11 passed; 0 failed".

- khaynjo, full suite after its fix: library "test result: FAILED. 538
  passed; 1 failed; 5 ignored; 0 measured; 0 filtered out; finished in
  204.36s" — the one failure is again
  `locale::tests::no_text_is_left_in_english_in_most_packs` (the same 20
  older English cloud texts, none of them SMS); shell "ok. 82 passed; 0
  failed"; integration "ok. 9 passed; 0 failed"; "no-print check clean".

After the lock-screen sign-in fix (same day, logs in `target/ms-wave/r11/`):

- khaynjo: library "test result: FAILED. 542 passed; 1 failed; 5 ignored" —
  the same one locale test; shell "ok. 82 passed; 0 failed"; integration
  "ok. 9 passed; 0 failed".
- kirano: library "test result: ok. 359 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- tabiyat: library "test result: ok. 360 passed; 0 failed; 3 ignored"; shell
  "ok. 59 passed; 0 failed"; integration "ok. 13 passed; 0 failed".
- moklanjo: library "test result: ok. 349 passed; 0 failed; 3 ignored"; shell
  "ok. 44 passed; 0 failed"; integration "ok. 9 passed; 0 failed".
- "no-print check clean" and "lock-guard scan clean" in all four; all four
  binaries build with no warnings.

After the app-side cloud fixes and the Client Mode fix (same day, logs in
`target/ms-wave/r12/`): khaynjo library "test result: FAILED. 548 passed; 1
failed; 6 ignored" (the same one locale test), shell "ok. 82 passed",
integration "ok. 9 passed"; kirano "ok. 359 passed; 0 failed; 3 ignored",
shell 59, integration 13; tabiyat "ok. 360 passed", shell 59, integration
13; moklanjo "ok. 349 passed", shell 44, integration 9; "no-print check
clean" and "lock-guard scan clean" in all four.

khaynjo-cloud after the rest of item 17 (same day, logs in
`target/ms-wave/cloud/verify/`): `cargo test` "test result: ok. 28 passed;
0 failed; 17 ignored" (the two old warnings, no new one); on a fresh
throwaway Postgres, `-- --ignored pg_ --test-threads=1`: "test result: ok.
17 passed; 0 failed"; `scripts/shop-smoke.sh` against a copy of the debug
API on its own port and its own fresh database (mock billing, dev tokens,
mail off, `PSQL` set): "checks: 88 passed, 0 failed, 0 skipped" — "SHOP
SMOKE PASSED (mock billing + dev tokens — proves this harness only)".
After the push from an unregistered device was refused (same day): `cargo
test` "test result: ok. 28 passed; 0 failed; 18 ignored"; Postgres "test
result: ok. 18 passed; 0 failed"; shop-smoke again "checks: 88 passed, 0
failed, 0 skipped".

Khaynjo's sync round against that isolated API (same day, a new account, a
shop with one item, `KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:18180
./scripts/check-tests-never-print.sh khaynjo -- --lib -- --ignored
against_a_local_cloud`): "test result: ok. 1 passed; 0 failed; 0 ignored; 0
measured; 555 filtered out"; "no-print check clean". The test walks: an
unpaid shop is a state, not an error, and sends nothing; a mock checkout
names the shop; the paid round sends what waited; a rename pushed and
pulled back keeps the count on hand (8); another account cannot take the
shop's id (409). Read back from the database: the account, the shop with
its name, 2 events, a `live_cloud` entitlement.

The Khaynjo site's real pages against that isolated API (same day, scratch
script `target/ms-wave/site/smoke/real-api.mjs`: headless Chromium, the
tracked `shop.js`, `account-app.js` bundled with a stand-in for Firebase
Auth that hands the API a dev token, no outside host reachable): "REAL-API
SITE RUN OK (15 checks)" — a shop registered as the app does it, opened by
`/shop?books=<id in capitals>`, paid through its row's Checkout and mock
completion, the line gone from the cart, and the API then reads that shop
as `live_cloud`, `live`, 10 GB, 2.5 Mbps, `messaging_allowed: true`; an id
the cloud does not know is refused ("Checkout failed", the line stays,
nothing made); another account's hand-made link to the shop is refused and
the shop's term does not move; no script error. Not covered: real Firebase
Auth, the Paddle overlay, translated pages.

Run these suites without `KUMKAJ_PRINT_SINK` in the environment: with
`KUMKAJ_PRINT_SINK=off` two printer tests fail by design (they expect the
test capture).

## How to continue

Read, in this order: this file; the rule
`.cursor/rules/multi-server-isolated-books.mdc`; [`SMS_MESSAGING.md`](SMS_MESSAGING.md);
`DEV.md` § "Settings is one list of nav items" (a new settings item needs a
rail slot, a bottom-bar slot and the `NAV_TABS` size); then Wadhu's contract
docs named above.

- **App tests:** `./scripts/check-tests-never-print.sh <app> -- --no-fail-fast`
  (the `--lib` run alone skips the shell tests).
- **Cloud tests:** `services/khaynjo-cloud/README.md` § Tests — an empty local
  Postgres, never the dev volume, never a hosted database.
- **On-screen checks** were made with throwaway helpers under
  `target/ms-wave/` (not in git): a private Xvfb display per app, the apps'
  `--remote` port, and a lab copy of the SMS Gateway service with no SIM.
  `target/ms-wave/HANDOVER.md` holds the detailed running notes.
- **The owner's dev database** (the Docker volume of `./khaynjo-dev`): on
  2026-12-10 07:57 UTC a Claude session building the local dev stack started
  this branch's API against it **without the pg_dump first**, so migrations
  0009–0011 are now applied there (no rows were lost: 0010 rekeyed tables that
  were empty; 0009/0011 add a table, columns and a check). A dump taken right
  after is in `Internal/db-backups/` (outside git). `main` has the same
  0001–0011, so this is the layout any current build would have given it;
  nothing needs bringing back. The API applies pending migrations at every
  start; `scripts/dev-stack.sh` now dumps the database to
  `sites/<site>/.dev/db-backups/` before any start that would apply one. Because a database remembers a checksum of each
  migration it applied, **never edit 0007–0010** — a schema fix is a new
  migration (0011 and up).
- **An isolated stack for tests** (no AWS call, no provider call, nothing of
  the owner's stack touched): a throwaway Postgres container on its own name
  and port with no volume, a copy of the debug API binary under another name
  started with `env -i` (mock billing, mail off, `DEV_AUTH_BYPASS=1` for
  API-level tests), and a copy of `sites/khaynjo/public/` served on a spare
  port with the two `window.__KUMKAJ_*` overrides injected. Do not call
  `./khaynjo-dev`, `dev-up.sh`, `local-smoke.sh` or `preview-web.sh` for this:
  they use the owner's containers, kill processes by name pattern and rewrite
  tracked files.

## Resume prompt (paste into the next agent)

```text
You are continuing the owner-approved "Multi-server + messaging wave" in
/home/four/Gotigin/Kumkaj/kumkaj-workspace, on branch
multi-server-messaging-wave, merged into main by PR #7 (merge commit 720d1203, 2026-12-07). Work from main now; new work goes on a new branch and a PR.

Read first, in this order:
0. docs/PRODUCTION_READINESS.md — everything still pending across all four
   apps, the clouds, the five websites, messaging and translations, with who
   does each item and the order of the gates. Pick agent items from it
   (Who = Agent, or Words once the owner settles them); leave Decide, Owner
   and Ext items.
1. docs/MULTI_SERVER_MESSAGING_WAVE.md — the tracker: what is done, what was
   found and is not fixed (numbered), what is in progress, the fix shapes
   already worked out, what needs the owner, how to test.
2. .cursor/rules/multi-server-isolated-books.mdc and docs/SMS_MESSAGING.md.
3. If they still exist (not in git): target/ms-wave/HANDOVER.md, the review
   reports target/ms-wave/scout/*.md (file:line evidence for every numbered
   item) and target/ms-wave/cloud/cloud-hardening-spec.js (the full brief for
   the cloud-service fixes).

Rules (owner, locked): local / LAN only — no AWS, no Firebase Hosting, no live
billing; never run ./khaynjo-dev, dev-up.sh, local-smoke.sh or preview-web.sh
(they call AWS, use the owner's dev database, kill processes by pattern and
rewrite tracked files) — use a throwaway Postgres and the isolated-stack
recipe in the tracker. No shared crate between apps or cloud services (copy,
then diverge). Docs are the source of truth; do not invent product shape —
owner decisions are listed in the tracker, leave them. Never edit cloud
migrations 0007–0009 (new migration 0010+). Do not edit the Wadhu workspace.
Tests never touch the owner's display, printers or data: private Xvfb,
KUMKAJ_PRINT_SINK=off, ./scripts/check-tests-never-print.sh <app> --
--no-fail-fast. Never pkill / pgrep -f. No Python. A new UI text must be in
all 110 packs (settle the words first, translate once).
Commit and push to this branch after each verified slice and update the
tracker in the same commit; never amend or force-push; never deploy.

Done, nothing left for an agent: Local SMS in all four apps (items 1–3);
the lock-screen sign-in (item 4); Khaynjo's app-side cloud fixes (items
5–9, 10 in its first wordless form); the cloud service hardening (items
11–17, smoke 88/88 on an isolated stack); the site's checkout fixes
without new texts (items 18–19; a headless run of the real pages against a
stand-in API, 63 checks); a push from an unregistered device refused;
Khaynjo's sync round against an isolated API (passed; rerun it after any
change to cloud_sync.rs: start the API as in § How to continue, then
`KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port>
./scripts/check-tests-never-print.sh khaynjo -- --lib -- --ignored
against_a_local_cloud`); the real site pages against that API (passed,
15 checks; scratch script target/ms-wave/site/smoke/real-api.mjs, run with
`API=http://127.0.0.1:<port> node real-api.mjs`).

Landed 2026-12-07 (all committed, pushed): the review repairs of the apps
(items 42–50, 52 in all four; 45–47 in Khaynjo; N1 Cancel fix in all four),
the review repairs of the cloud (21–33 and the verifier's N1–N3) and of the
site (34–41 and N1). Each has its own verifier report under
target/ms-wave/repair/. Khaynjo's full suite was green after its last
change; the 20 duress-cloud texts are translated in all 110 packs.

Do next, in this order — check `git status` and `git log` first, a step may
have landed since this was written:
1. If `git status` shows uncommitted changes, they belong to a run that did
   not finish. Read them, run their tests, and keep or drop them with a note
   in the tracker. (At the last update the tree was clean.)
2. Open items: the sent-lot query cost (the apps' N2, low); site N5 and the
   owner decisions listed in § Left — needs the owner (items 13–17 added
   2026-12-07); the cloud's items 23 and the 24-hour part of 24 are the
   owner's; `real-api.mjs` for the site was not run in the last round.
3. A final full run of each app's suite on the final tree
   (`env -u KUMKAJ_PRINT_SINK ./scripts/check-tests-never-print.sh <app> -- --no-fail-fast`),
   and the cloud's Postgres suite (single-threaded and parallel) on a fresh
   database, if anything in apps/ or services/ changed after the last run.
Report test verdicts verbatim and say what was not run. When everything an
agent can do is done, stop and list what the owner must decide (tracker §
Left — needs the owner, the choices the agents took in item 17 and in
target/ms-wave/site/site.md, and Khaynjo's `sms_status_label`) and propose
the owner's own test round.
```
