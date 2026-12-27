# Khaynjo Sync Spec

**Promise:** Customers must feel their books are safe even when they mess up.
Recovery, corruption resistance, and honest sync status are product
responsibilities — not optional polish.

Canonical architecture discussion: [`CLOUD_AND_SYNC_DISCUSSION.md`](CLOUD_AND_SYNC_DISCUSSION.md),
plans/commercial: [`CLOUD_PLANS.md`](CLOUD_PLANS.md).
Offline vs cloud wipe / duress: [`KHAYNJO_CLOUD_VS_OFFLINE.md`](KHAYNJO_CLOUD_VS_OFFLINE.md).

## Non‑negotiables

1. Offline till + LAN always work; cloud never hostages the till.
2. Sync is a **diary of events**, not whole-file replace.
3. **Mutual incompleteness is normal** — device and cloud can each miss
   pages. Default fix is **bilateral catch-up** (push *and* pull) until
   both share the same append-only facts.
4. Empty local **never** uploads over non-empty cloud.
5. Unsent local work is never discarded without an explicit typed confirm.
6. True forks (two live histories) require a human pick-live; archive
   imports stay **labeled** so day/Z reports stay honest.
7. UI never claims “fully up to date” while unsent or unpulled &gt; 0.
8. Freshness always shows: last upload device/time + unsent + unpulled.

## Incomplete vs conflict

| Situation | Meaning | Action |
| --- | --- | --- |
| Missing pages | Each side has unique `event_id`s | Bilateral union |
| Disagreeing page | Same `event_id`, different payload | Quarantine |
| Parallel live tills | Same `books_id`, divergent heads after dual write | Fork → pick live |

## Identity

| Id | Meaning |
| --- | --- |
| `account_id` | Cloud person (Firebase) |
| `books_id` | Permanent shop-file lineage |
| `branch_id` | Outlet inside one books file |
| `device_id` | This install (revocable) |
| `event_id` | Idempotent diary line |

**Clone as new shop** assigns a new `books_id`. USB copy keeps the old one
(fork risk on connect).

## Event envelope

```json
{
  "event_id": "uuid",
  "books_id": "uuid",
  "device_id": "uuid",
  "branch_id": "",
  "event_type": "sale.finalize",
  "schema_ver": 1,
  "hlc": "…",
  "payload": { }
}
```

Unknown `schema_ver` → quarantine; do not skip the cursor past it.

## Money

- Finalize is immutable.
- Void / refund / adjust = **new** compensating events.
- Stock on hand = sum of movements (never sync absolute qty as truth).
- Every movement travels: a sale's rows inside its `sale.finalize`
  (`stock_moves`), every other row (goods received, count, waste, transfer,
  and a bill undone, voided, refunded or amended, with what its recipes put
  back) as `stock.move`. A device that pulls them writes the same rows (same
  ids) once; an item not counted there keeps no count; a count stops at 0.
  Starting to count an item travels with its `product.upsert`.
- Compensating money: `sale.void` / `sale.refund` / `sale.undo` / `sale.amend`
  travel as new diary events (status, credit reversals, amend lines /
  revision). Import must **not** move stock — those rows already travel as
  `stock.move`.
- Recipes / reorder / carry: `recipe.set`, `stock.reorder_level`, and
  `stock.carry` (fractional unit already used) travel so every device keeps
  the same recipe book and low-stock thresholds.

## Orientation matrix

| Local | Cloud | Default |
| --- | --- | --- |
| Empty | Has data | Restore (never upload empty) |
| Has data | Empty | Seed after confirm |
| Both have unique events | — | Bilateral catch-up |
| Destructive replace requested | — | Confirm + discard rules |

## Restore after reinstall (new device)

The first-run screen has **Restore from Khaynjo Cloud** next to Server,
Client and Restore backup. No local shop is needed to sign in.

1. Sign in (email and password, Google, Microsoft or GitHub). This never
   creates an account.
2. The app lists the account's cloud shops (`GET /v1/sync/books`). Each row
   shows the shop's name as typed, the first 8 characters of its id, and
   whether it can come back: paid until a date, cloud on with no end date (custom),
   plan ended but still restorable (grace or retrieve-only), cannot be
   restored (ended, no plan, support only) or already on this device.
3. Picking a shop makes a new local Server, gives it the cloud shop id
   (`Store::adopt_cloud_books_id`) and the branch id its history was written
   under (`Store::adopt_cloud_branch_id`, else restored sales stay hidden),
   then pulls with `bilateral_catch_up` (pull only, no seed, no steal) and
   applies everything. The paid year stays with the shop id, so it comes
   back with it.
4. The restore only counts once the pull cursor reaches the cloud's head.
   Any failure or cancel deletes the half-made Server and says the shop is
   still safe in the cloud.
5. The person then enters the Owner PIN that came back, or chooses a new
   one (having just signed in to the shop's account is the proof). Staff
   PINs come back as they were; printers and extra tills are set up again. If another device still holds the writer lease, this one is told
   it only receives changes until that device stops.

Code: `apps/khaynjo/src/cloud_restore.rs` (logic) and
`apps/khaynjo/src/app/cloud_restore_ui.rs` (screen). The real reinstall
test is `cloud_restore::local_cloud_tests::a_reinstalled_app_brings_the_shop_back_from_the_cloud`
(ignored by default; run it against a local cloud with
`KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<port> cargo test -p kumkaj-khaynjo --lib a_reinstalled_app -- --ignored`,
cloud started with `DEV_AUTH_BYPASS=1 BILLING_ENABLED=1 BILLING_ALLOW_MOCK=1`).

## One shop, one account (2026-12-22)

A shop on a device is its books file; signing in to Khaynjo Cloud with
another account never changes which shop is open. The cloud keeps each shop
under the account that first registered it, refuses it to every other account
(404 on every route that names a shop, 409 `books_other_account` on
registering, 400 on checkout), and so does the app:

- `cloud_auth::lock_sign_in` refuses (`OtherAccountsShop`) an account when the
  shop is linked to another one, or its cloud copy is known to be another's
  (`cloud_owner_uid`, noted when the cloud accepts the shop's registration, kept
  through Sign out; `cloud_refused_uids`, noted on a 409). Nothing is saved,
  linked, held for the Owner PIN or opened; the till says whose shop it is and
  that Back → Create new server or Restore from Khaynjo Cloud gives the
  signed-in account its own shop. The account the cloud lists the shop under
  (`GET /v1/sync/books` at sign-in) may link it again with the Owner PIN.
- A shop that an older build relinked to the wrong account is repaired by the
  next sync round: the 409 drops that link and its session
  (`cloud_sync::drop_link_the_cloud_refused`), says so once
  (`msg_cloud_link_dropped`), and never touches the shop's data, its cloud copy
  or its paid year.

## Writer lease

One device uploads at a time. Steal requires warn: previous writer may
still have unsent work. Pull-only devices may restore/report without the lease.

How the cloud keeps it (details:
[`services/khaynjo-cloud/README.md`](../services/khaynjo-cloud/README.md)
§ The writer lease, pushes and destroy):

- A lease counts until it runs out (90 s), and not at all once its device is
  revoked. `POST …/lease` gives it to the device that holds it, to any device
  when none counts, or with `steal`. A revoked device is refused with 403
  `device_revoked`, even with `steal`, as its push is.
- A push ends by renewing the lease on that same condition, without steal.
  A device that was given the lease, or stole it, while the push ran keeps
  it.
- One shop's pushes take turns: each is one transaction holding a per-shop
  lock. A pull by `seq` therefore never skips an event that was still being
  written. An event the cloud cannot store is quarantined, and the rest of
  its batch is stored. The answer names each quarantined event id
  (`quarantined_ids`): the till holds those changes (kept in its books,
  never pushed again, never shown as backed up; the sync line says how many)
  and marks the rest sent, so newer changes go on backing up. A push waiting for its turn holds no database
  connection; after 5 s it is answered 503 `shop_busy` (nothing stored) and
  the till pushes again later. A push the cloud would refuse (device, lease)
  is refused at once.
- Destroying the cloud copy keeps the rows of revoked devices, so a revoked
  device stays revoked and cannot come back as new.

## Entitlement gate

The cloud syncs a shop by **that shop's** entitlement (one row per
`books_id`; an account may own many shops) —
[`CLOUD_PLANS.md`](CLOUD_PLANS.md) §5. The till never waits on any of this.

| Call | Gated |
| --- | --- |
| `GET …/fingerprint` (orientation), `GET …/pull` | yes — as pull |
| `POST …/lease`, `POST …/push` | yes — as push |
| `POST /v1/sync/books` (ensure), `POST …/devices` (register) | no: a shop registers before it can be bought for |
| `GET /v1/sync/books` (list), `GET …/status` | no: this is how a shop reads its state |

The refusals — JSON `{"error": "<sentence>", "code": "<code>"}`, like every
refusal of the API; a client branches on the status and `code`:

| Status | `code` | When | For the client |
| --- | --- | --- | --- |
| 402 | `no_entitlement` | nothing was bought for this shop | stop asking; say the shop has no live cloud |
| 403 | `no_live_sync` | the shop's plan is support only | stop asking |
| 402 | `retrieve_only` | second month after the term ended; on lease and push only | pull without the lease; do not push |
| 402 | `ended` | later than that, or the row is not active | stop asking |

Paid term and the month of grace after it: everything is allowed. A refusal
is a state, not a fault — retrying every round does not change it; the list
or the status says when it has (`entitlement.state`: `live`, `grace`,
`retrieve_only`, `ended`; `entitlement: null` = nothing bought).

All codes: [`services/khaynjo-cloud/README.md`](../services/khaynjo-cloud/README.md)
§ Error codes.

## The rest of the shop: rows (built 2026-12-21)

Owner plan 2026-12-21 step 7. Everything a restore needs beyond sales,
items, stock and recipes travels as `row.put` / `row.del`
(`apps/khaynjo/src/store_rows.rs`). SQLite triggers write them, so no
write path can forget one.

| What | Travels | Stays on the device |
| --- | --- | --- |
| Floor areas, tables, categories, kitchen stations, tax rates, units and conversions, schemes, customers, staff | Put and delete | A table's live state (status, open sale, waiter, times); staff sign-in password hashes |
| Credit and supplier ledgers, expenses and their payments, purchases and orders, money movements, split payments, delivery details, shift closes, time clock, stock counts, reservations, feedback, gift vouchers, branches, audit log | Put only (ledgers are never deleted through sync) | A void's credit reversal travels with its `sale.void` |
| Shop settings (meta) | Put, for a fixed list of shop keys (bill and KOT formats, pay methods, tax face, currency, names, UPI…) | This device's role, language, sign-in, sync cursor, screen layout |
| Printers and print routes, pairing, LAN sessions, outboxes | — | Always |

Rules:

- An update that changes only device-kept columns sends nothing.
- Work that must not travel runs `Store::quietly`: applying pulled
  changes, local wipes (clear history, uninstall wipe), history clean-up.
  An extra till (Client) never queues rows.
- Apply: last change in the cloud's order wins; this device's own rows
  coming back are skipped; unknown columns are ignored; a row that meets
  another with the same name here (two "Dine In"s) keeps the one here.
- One Owner: a pulled Owner row with another id names the Owner here and
  keeps this device's id and PIN; while a restored shop's Owner has not
  chosen a PIN, the cloud's comes with it.
- PINs (user decision 2026-12-24): a staff row carries its PIN's salted
  hash, never the PIN. The cloud seals it (ChaCha20-Poly1305, key
  `PIN_SEAL_KEY` outside the database, bound to the shop and the person),
  keeps only each person's newest, blanks a removed person's, and opens it
  only in the shop's own pull. Without the key it keeps none. A pulled row
  without a PIN leaves the one here. Setup files never carry PINs.
- Restore: a fresh device's seed (default floor, units…) is set aside and
  not sent before the first pull; a table the cloud brings nothing for
  gets its seed back once everything has landed.
- First upload: books from before this build (and a cloud copy that starts
  again after "Delete cloud too" or a new shop id) queue every row once.
  Sales and other trading go before rows, and a round sends up to 20
  batches, so a long first upload never holds a sale back.
- Size, measured 2026-12-21: a one-dish cash bill now sends its
  `sale.finalize` (895 B) plus its payment row (162 B) and audit row
  (284 B), about 1.8 KB stored with the cloud's per-event overhead.

## Photos (built 2026-12-21)

Photos are files, not events. The shop's Server sends each photo file to
Khaynjo Cloud and the cloud keeps it in object storage (S3), outside the
diary. Code: `apps/khaynjo/src/cloud_photos.rs`, `store_photos.rs`; cloud
`services/khaynjo-cloud/src/photos.rs` (routes in its README, "Photos").

| What | Where here | Kind in the cloud |
|------|-----------|-------------------|
| Dish and category photos | `item_images/` (top level) | `item` |
| Logo, bill logo, stamp, payment QR | `brand_images/` | `brand` |
| Bill photos, PDFs and text files attached to sales, parties, expenses, purchases (2026-12-27) | `attachments/<entity>/<id>/<file>` | `attachment`, named `<entity>.<id>.<file>` |

- **Photos: only WebP and AVIF, at most 500 KB.** The app stores photos as WebP
  sized to fit, so this is every photo it makes. Any other file stays on
  the device and is counted as skipped.
- **Sent once, again when changed.** `cloud_photo_state` keeps, per shop id,
  the size and time of each file when it went up (or came down). A file
  whose size or time changed goes up again; the same bytes again change
  nothing in the cloud.
- **Deleted here, deleted there.** A row whose file is gone is a delete.
  Rows are per shop id, so a new shop id never deletes another shop's photos.
- **Only the writer sends or deletes** (the device holding the lease; never a
  Client till). Fetching follows the pull gate.
- **Restore brings them back.** A first pull (cursor 0: a restore, a new
  Server) marks the cloud's photos to fetch; the ones missing here come down
  after the rows, 40 a round, until none are missing.
- **A round moves at most 20 sends or deletes.** A whole menu's first upload
  goes over a few rounds. A failure is logged and tried next round; it never
  stops the sale sync.
- **Metered like events.** A photo stored counts against the quota; sent
  back within 30 days of its change is normal sync, older is a copy.
- **Deleting the cloud copy deletes its photos**, and the till sends them all
  again when sync starts again.
- **Attached files (2026-12-27)** go after the photos, at most 5 MB each,
  WebP, PDF or UTF-8 text (`MAX_ATTACHMENT_BYTES` in the cloud,
  `MAX_CLOUD_ATTACHMENT_BYTES` in the app). Their records and the notes
  travel as `row.put` / `row.del` of `entry_attachments` (queued once for
  older shops, `cloud_rows_added_v3`). "Delete photos" leaves them; deleting
  the cloud copy or the account takes them. A cloud from before them answers
  `photo_invalid`: the app leaves attached files for a day
  (`cloud_attachments_refused_at`) and tries again, and the rest syncs as
  before. An app from before them skips the kind when it lists and ignores
  the rows. After a restore the owner is told how many attached files are
  neither on the device nor in the cloud (`cloud_restore_files_missing`).

## Clearing cloud history (built 2026-12-21)

The owner can make the cloud copy smaller. Settings → Backup → "Cloud copy"
on the shop's Server, with the Owner PIN and the typed words on the button.
None of these touch this device's own books. Code:
`apps/khaynjo/src/cloud_controls.rs`, `store_cloud_clear.rs`; cloud
`services/khaynjo-cloud/src/clear.rs` (route in its README).

| Control | Typed words | What happens in the cloud |
|---------|-------------|---------------------------|
| Clear history before a date | `CLEAR CLOUD` | Sales, ledgers and stock moves before the date are deleted; opening balances take their place |
| Delete photos | `DELETE PHOTOS` | Every photo file of the shop is deleted |
| Delete cloud shop | `DELETE CLOUD SHOP` | The whole cloud shop is deleted and this shop signs out of the cloud |

- **By record ids, not by time.** Most events carry no business time in the
  cloud (the envelope `hlc` is empty; only bills got one later, see "View on
  demand"), so the Server sends the ids it wants gone:
  sales (finalize, void, refund, undo, amend by sale id), stock moves by id,
  and rows (`row.put`/`row.del`) by table and key. Dated rows go by their own
  date; child rows go with their parent (a sale's lines with the sale).
  Setup rows (menu, staff, customers, settings) are never cleared.
- **Openings first.** Before anything is deleted the Server sends, as normal
  events: one `stock.move` per product with the summed change before the date
  (reason `cloud_opening`, dated the cut-off), and one `opening` row per
  customer in `credit_ledger` and per party in `payable_ledger` with the
  balance. A restore from the cleared copy then shows the same stock and dues.
  The Server skips its own opening moves when they come back.
- **Each clear starts where the last one ended.** `cloud_cleared_before`
  keeps the cut-off; a date not after it is refused ("already cleared"). So
  openings never count the same history twice.
- **Interrupted is finished next time.** `cloud_clear_pending` is set once the
  openings are queued; the next press finishes that clear first.
- **Only the writer, with nothing unsent.** The Server takes the writer turn
  without stealing it and sends every waiting change first; if another
  device writes, or changes are still waiting, it asks to try again later.
- **At most 5,000 ids a call** (the app sends 4,000). The cloud deletes
  inside the shop's diary lock and lowers the stored size by what it freed.
- **Deleting the cloud shop** also forgets the local sync state (cursor,
  inbox, photo and clear marks) and signs out, so nothing uploads again by
  itself. Signing in and turning sync on uploads the whole shop afresh.
- Tax law may require keeping records for years (India typically 6–8). The
  screen says so; this device keeps everything, and a backup is advised first.

## View on demand (built 2026-12-21)

Another device (a second laptop, the owner's phone) can look at a shop
without becoming its Server and without pulling the history. On the
"Restore from Khaynjo Cloud" screen the owner picks **View only** instead of
**Restore here**, then a shop. Nothing is written to this device's books and
nothing is downloaded beyond the one screen asked for. Code:
`apps/khaynjo/src/cloud_view.rs`, `app/cloud_view_ui.rs`; cloud
`services/khaynjo-cloud/src/view.rs` (routes in its README).

- **One day's sales** (date box, previous / next day): bills, total, tax,
  voided and refunded counts, takings by payment method, the 20 best sellers
  and the 200 newest bills. The cloud adds it all up in SQL; the answer is a
  few KB.
- **One bill**: as last amended, with its status and every change after it
  (amend, void, refund, undo) with reason, who and when.
- **Items and stock**: every product with price, category and on-hand stock
  (first `product.upsert` stock plus every later stock move and sale line).
- **Bills carry a business time now.** Migration 0020 adds
  `book_events.business_at`, set on insert for `sale.finalize` from the
  payload's `user_at` (else `created_at`); older bills were back-filled the
  same way. A day is this device's local midnight to midnight, sent as UTC.
- **Not metered.** Views are reads of a few KB, not copies, so they do not
  count against the re-download allowance. They need the same sign-in,
  ownership and entitlement as a pull.
- The view is read-only by design: to bill on a second device, make it a
  Client till on the shop's LAN or restore it as the Server.

## Invariants (must stay green)

See plan `khaynjo_cloud_sync` invariants 1–17 (empty-wipe, idempotency,
compensating money, stock ledger, quarantine, revoke, lease, labeled
archive, clone, offline sell, freshness honesty, mutual-incompleteness
union, no auto-P5-on-both-data).

## Implementation map (this tree)

| Layer | Location |
| --- | --- |
| Spec (this doc) | `docs/KHAYNJO_SYNC_SPEC.md` |
| Cloud schema | `services/khaynjo-cloud/migrations/0007_sync_books.sql` |
| Cloud HTTP | `services/khaynjo-cloud/src/sync.rs` — `/v1/sync/books…` |
| Lease, diary lock, destroy | `services/khaynjo-cloud/src/db.rs` — `take_lease`, `renew_lease_after_push`, `begin_shop_diary`, `destroy_book_copy` |
| Entitlement gate | `services/khaynjo-cloud/src/entitlement.rs` — `gate_sync`, `term_state` |
| Local identity + inbox | `apps/khaynjo/src/store.rs` — `books_id`, `device_id`, `sync_inbox` (schema 2) |
| Client API | `apps/khaynjo/src/cloud_api.rs` — `sync_*`, `view_get` |
| View on demand | `services/khaynjo-cloud/src/view.rs` — `/v1/view/books…`; app `cloud_view.rs` |
| Bilateral catch-up | `apps/khaynjo/src/cloud_sync.rs` — `orient` + `bilateral_catch_up` |
| Continuous sync | `ensure_cloud_sync_loop` — ~20s push/pull + lease heartbeat while session exists |
| After sign-in | Lock cloud continue → start loop + immediate catch-up + honest status |

Money events (`sale.finalize`) already enqueue on finalize. Catalog / stock /
blob event types apply next; unknown types stay in the inbox until a build
understands them (cursor does not skip unknown `schema_ver`).
