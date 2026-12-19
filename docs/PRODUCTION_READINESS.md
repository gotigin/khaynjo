# Kumkaj — what is pending for every product to be production ready

Written **2026-12-07**, after the multi-server messaging wave landed on `main`
(PRs #7 and #8). This is the one place that lists, across **all four apps, the
cloud services, the five websites, messaging, translations and distribution**:
what is done, what is pending right now, and what is pending as per the plan
for each product to be called production ready. It does not restate product
doctrine — each row links to the document that owns the idea.

**Who** column: **Agent** = an agent can do it now, no owner input. **Words** =
an agent can do it once the owner settles the words (a new UI text goes into
`en()` and all 110 packs, translated once). **Decide** = the owner chooses
first. **Owner** = only the owner can do it (hardware, accounts, signing,
deploys). **Ext** = waits on something outside this repo (Wadhu, Meta, a
store).

**How sure each line is.** Lines marked ✔ were checked against the code or
the tests on 2026-12-07. Lines marked ◇ come from an older document (named in
the line) and were **not** re-checked today; re-check before relying on them.

**Rules that still hold** (owner, locked): no deploy without being approved by
name (AWS, Firebase Hosting, live billing — `BILLING_MODE=live`); no shared
product or core crate between apps (copy, then diverge); several shops on one
install, one open at a time, never merged into one books file; Docs are the
source of truth, no invented product shape. See
[`MULTI_SERVER_MESSAGING_WAVE.md`](MULTI_SERVER_MESSAGING_WAVE.md) § Rules.

---

## 1. Where each product stands

| | Khaynjo (restaurant) | Moklanjo (courier) | Kirano (grocery) | Tabiyat (pharmacy) |
|---|---|---|---|---|
| **App version** ✔ | 1.0.10 (Play code 8) | 0.1.0 (code 1) | 0.1.0 (code 1) | 0.1.0 (code 1) |
| **Several shops per install** ✔ | Built, desktop-checked, full suite green | same | same | same |
| **Local SMS** ✔ | Built; seen against the lab gateway, no SIM | same | same | same |
| **Lock-screen cloud sign-in safe** ✔ | Fixed, suites green | Fixed | Fixed | Fixed |
| **Settings → Khaynjo account** ✔ | In-app email/password + phone/providers scaffolding (`cloud_auth_inapp.rs`); no website dump CTA | — | — | — |
| **Cloud service** | Per-shop entitlements, hardened, proven on an isolated stack; **not deployed, live billing off** ✔ | Milestone 1 only (account + `/v1/me`) ◇ `services/moklanjo-cloud/README.md` | same ◇ | same ◇ |
| **Cloud client in the app** | Sync round vs isolated API ✔; wakes on return; agent checkout on site ✔ | None with a shop id ◇ tracker decision 9 | None ◇ | None ◇ |
| **Play Store** | Published (per `WEBSITES.md` § 8 ◇); next release not cut | Listing not created; upload key exists ◇ | Listing not created; **no upload key** ◇ `STORE.md` | Listing not created; **no upload key** ◇ `STORE.md` |
| **Microsoft Store / Windows** | MSIX; signing is an owner step ◇ | MSIX built unsigned, Store re-signs ◇ | MSIX script ready ◇ | MSIX script ready ◇ |
| **Other channels** | Arch AUR (`PUBLISH_AUR.md`) ◇ | — | — | — |
| **Website** | khaynjo.com, `DOWNLOADS_LIVE = true` ✔ | moklanjo.com, `DOWNLOADS_LIVE = false` ✔ | kirano.shop, `false` ✔ | tabiyat.shop, `false` ✔ |

Also: **kumkaj.com** (the brand site; no downloads switch) ✔. All five sites
ship `LAN_PILOT_PASSED = false`, and the four product sites ship
`WHATSAPP_NUMBER = None` ✔.

---

## 2. Pending right now — the finish of the wave

Agent leftovers from the two-tills wave (W11–W16, Hold→Fire course, shop-device ticket reload, L6 rights refusals) are on `main`. Still open for an agent: the rest of L6 (Settings / Menu / Parties / Kitchen / printers / backups status lines, then `store.rs`). What is left:

### 2.1 Agent work, small

| # | Item | Who | Notes |
|---|---|---|---|
| W1 | The sent-SMS lot query parses JSON for every sent row, every pass (grows with sent rows; 50,000 rows ≈ 0.03 s vs 0.01 s). Limit that lot to the report window | Agent | **Done 2026-12-14 (Khaynjo):** `list_sms_work(now)` loads only `submitted` rows with `sms_handed_at` inside `REPORT_WINDOW_SECS`. Test `sent_lot_query_stops_at_the_report_window`. Sibling apps are separate repos now. |
| W2 | Khaynjo `cargo test -p khaynjo-site`: 3 known failures (duplicate English "Live cloud"; one `ui.rs` line with no key; 19 site texts that are English stand-ins in 110 packs, 8 changed ones keep old words, five still say Steady / Swift / Priority) | Words | **Done 2026-12-14:** site suite green (38). Five Steady/Swift/Priority keys rewritten to live-cloud / dedicated-support copy across all packs; SiteCJK recut; th/lo/km/my word marks. Native-speaker review still Words (decision 17). **Broke again 2026-12-16** (the 14 `acct_agent_*` keys landed as stand-ins: `every_catalogue_language_translates_every_key` red on `main`). **Fixed 2026-12-17:** those keys translated in all 110 packs (no native read yet, L1); rows stored in display order (ar 7, fa 6, he 7, dv 6 site rows; 10 dv rows of the app's Cloud sign-in panel) rewritten in reading order; `u200d`/`u200c` spelled out as text (si, ml, te) replaced by the characters; new guard `every_row_is_stored_as_typed` (site) and `every_translation_is_stored_as_typed` (app); SiteCJK recut. Site suite 40 pass. |
| W3 | The site's `real-api.mjs` check against an isolated API was not run after the last site changes | Agent | **Done 2026-12-14:** `sites/khaynjo/scripts/real-api-smoke.sh` + `real-api.mjs` — throwaway Postgres, Auth Emulator, mock API, headless Chromium. `REAL-API SITE RUN OK (19 checks)`. |
| W4 | Khaynjo's two eight-letter tags for one shop (the header shows the LAN id, the cloud line and the website show the first letters of the cloud id) | Decide | Tracker item 10 note |
| W5 | The older Khaynjo Settings → WhatsApp panel (the shop's own Meta token): Test and Send block the UI thread up to 45 s; the bill PDF shows `?` for ₹ and non-Latin text; a send that ended "Unknown" can never be repeated; the consent toggle never turns on at a Client; "Share WhatsApp" on Android only copies the link | Decide | Tracker decision 4 first (keep both, replace or hide) |
| W6 | Per-shop cloud state on screen: whether the open shop is paid, and when it last synced | Words | Tracker item 10 |
| W7 | Site: pick a shop from the account's list, one plan per shop on the account page, the cloud's reason instead of "Checkout failed", slider maxima (support-only self-serve card removed 2026-12-17) | Words | Tracker item 19 |
| W8 | Cloud: undo, void, refund and amend do not travel as money (new compensating event types); recipes, reorder levels and `stock_carry` do not travel | Agent | **Done 2026-12-14** — `sale.void` / `sale.refund` / `sale.undo` / `sale.amend` + `recipe.set` / `stock.reorder_level` / `stock.carry` (`store_sync_money.rs`, `store_recipes.rs`). Import does not move stock. |
| W9 | The Cancel test in the four apps covers `cloud_cancel_has_work` and `cancel_cloud_sign_in`, not `abandon_cloud_auth` itself (needs a UI context) | Agent | **Done 2026-12-14 (Khaynjo):** `abandon_cloud_auth_work` is the Cancel state path; UI `abandon_cloud_auth` only paints after it. Tests cover waiting/ticket/progress/late answer + a source guard that Cancel still calls the helper. |
| W10 | Desktop Linux: a list row stayed lit after the mouse wheel scrolled it away from a still pointer (X11), and the last row the pointer was on stayed lit after it left the window (X11 and Wayland) | Agent | **Done 2026-12-18 (Khaynjo):** `patches/makepad/pointer_leave_and_wheel_release.rs.patch` — the wheel's button release is no longer a mouse-up (it emptied the hover record without telling the row), and leaving the window sends MouseLeave, as on Windows. `scripts/check-pointer-hover.sh` drives a real X pointer on Xvfb and reads the screen's pixels: 1 row lit under the pointer, 1 after three wheel detents, 0 off the window (the old build: 3 and 3). The cert ui tier runs it. Wayland checked by hand under weston nested in Xvfb. macOS and Windows not touched. See `docs/DEV.md`. |
| W11 | Order and Sales (amend): a dish's price changed without anyone typing it. Pressing a line's + or −, Hold, or a tap to open it sold the dish at ₹0 (1 × ₹220 became 2 × ₹0.00 on +), and on a table line that ₹0 also went to the shop's books. Typing a new Unit @ without Enter and then Take payment, Send → Kitchen, Print bill or a tap on the line kept the old Applied total as an override: 2 × ₹200 charged ₹440. Both were on `main` | Agent | **Done 2026-12-18 (Khaynjo):** Makepad's `has_key_focus` compares areas. A field never drawn (in a closed line) has an empty area, and so does the focus when nothing holds it, so a closed line's fields were never filled and kept the "0" they are built with. Every focus check in the app now goes through `field_has_focus`, which calls an undrawn field unfocused; the Tab order, the bill and KOT format boxes and the Rounded total asked the same question and go through it too. A line's fields are applied only while its editor is open, and only the fields the person typed in (`RowTyped`, from the field's changed action, which setting its text never sends). Tests: `cart_row_fields_tests` (9); on the old code they read ₹0, ₹440 for ₹400, and ₹440 in the books for ₹300. Seen on a virtual screen with fresh demo books: + gives 2 × ₹220; the editor opens on Unit @ 220 / Applied 440; Unit @ 200 then a tap gives ₹400; Unit @ 180 then Take payment recorded a ₹360 sale; the amend list does the same. |
| W12 | Order on a table: a dish picked from the menu went onto the shop's books at once, but its line on the ticket did not know which line on the order it was until the ticket reloaded. So what was written on it before Send had nowhere to go. A note or options sent the dish twice, to the kitchen and onto the bill: D1 at ₹250, with Hara Bhara Kabab (₹160) and Idli Sambar (₹80) picked and a note on the kabab, became ₹650, and the card listed the kabab twice. Hold kept the dish back on screen only, so it went with the next KOT anyway. On `main` | Agent | **Done 2026-12-18 (Khaynjo):** after a pick on the shop device, the ticket line takes the id of the order's line it went onto (`Store::pick_line_id`, the same rule `bump_pending_product` picks by), as a reload would. So a note, options, a price or a Hold on it reach that line. Send puts each ticket line onto the line it already is: by id, then by dish and note, then by its pick, which covers an extra till whose pick has not come back yet. Only a line found by none of these is seated as new. When another till picked the same dish, only this ticket's quantity takes the note. A pick after a Hold starts a new line, as on the order, and the ticket shows what is not sent yet together, after the KOTs. Tests: `picked_dish_tests` (6, through the till's own pick and Hold), 6 in `store::running`, and 1 in `domain`; with any one part of the fix taken out, its tests fail. Follow-up 2026-12-18: Send's dish+note pass now also runs `write_ticket_onto`, so an unnamed extra-till Unit @ (same empty note as the pick) reaches the books (`an_unnamed_ticket_line_sends_its_typed_unit_price`); without it the bill kept the menu price. Checked on a virtual screen with fresh demo books: D1 comes to ₹490, and its card lists each dish once with "(no onion, extra chutney)". A held Fresh Lime Soda stays off KOT 8 and stays held after the reload. Picked again, it gets a line of its own under the same "Not sent yet". Follow-up 2026-12-18: Hold with no course yet writes course 1, so Fire course sends that line (`hold_without_course_fires_as_course_1`). |
| W13 | Order on a table: an Applied total stayed on a dish's line when its quantity changed. On the ticket, + and − drop it (`Cart::bump_qty`), but the order kept it. A pick of one more, a − on the ticket, a Send of more of the same dish, a note on part of the line, or part of it cancelled left the bill at the total typed for the old quantity: 2 Thali typed at ₹350, one more picked, and the bill charged ₹350 for 3 while the ticket showed ₹600; one of the two cancelled, and the one left was billed ₹350. On `main` | Agent | **Done 2026-12-18 (Khaynjo):** every write that changes the quantity of a dish's line on the order drops its Applied total: a pick or − (`bump_pending_product`), a Send onto the same line (`seat_unsent_lines`), the split when only part of the line takes a note (`seat_draft_unsent`), and a part cancel (`cancel_running_line`). A total that should stay is typed again for the new quantity, as on the ticket. Tests in `store::running`: `a_new_quantity_drops_the_applied_total_typed_for_the_old_one`, `a_note_on_part_of_a_line_drops_the_applied_total_typed_for_all_of_it` and `a_part_cancel_drops_the_applied_total_typed_for_the_whole_line`. On the old code they read ₹350 for ₹600, ₹550 for ₹400 and ₹350 for ₹200, and with any one of the four writes put back, its test fails. |
| W14 | Order on a table: a note or options written on a dish not sent yet were lost whenever the ticket reloaded. They live on the ticket until Send. An extra till reloads the open table on every change in the shop (another till's pick, a sale on any table), so a waiter's "less oil" vanished, often while they were still typing it: the line they were writing on closed, and the Dal went to the kitchen without the note. The shop device reloads after a Send, so a held Chaas lost "no ice" before it was let go; a cancel or a move did the same. Marks for Cancel marked and Print selected on sent dishes went too. On `main` | Agent | **Done 2026-12-18 (Khaynjo):** a reload keeps the ticket's note and options on each dish that is still the same line on the order and still not sent, with the price the options make (`domain::keep_ticket_writing`). Quantities, Hold and typed prices come from the order, where they went as they were pressed. Sent dishes keep their marks. The open line stays open on its dish, a row up or down if the ticket moved, and what was typed in it still goes in. A dish another till sent meanwhile shows as the kitchen got it, without a note that never went, and its line closes. Tests: `ticket_reload_tests` (6), with an extra till mirroring the shop device's books through real snapshots, and Send through a `/kot` request round trip. On the old code 5 fail (the sixth guards the dish sent meanwhile), and with any one part of the fix taken out, its test fails. Not covered: a pick the shop device has not taken yet is not on the order either; it comes back with the reload that names it, without anything written on it in that moment. Switching to another table and back still clears what was written on the first, as before. |
| W15 | Extra till: after its Send KOT, until the shop device had the KOT, a sync (any change in the shop) showed the table's dishes twice: under the KOT waiting to send, and again as not sent yet, from the order where they were still pending. A waiter who saw them as not sent and pressed Send again ordered them twice. Once the shop device had the KOT and before its answer came back, the dishes showed sent and still waiting, twice again. On `main` | Agent | **Done 2026-12-18 (Khaynjo):** a KOT waiting in the till's outbox names the order's lines it carries (`SaleLine::running_line_id`, from W12). The reload hides those lines while the KOT is on its way, and drops a waiting dish once the order shows it sent. Test `a_kot_on_its_way_shows_its_dishes_once` (a real outbox item, the shop device's `/kot` and snapshots): on the old code the ticket read Chaas and Dal each "not sent" and "waiting"; with either part taken out, it fails. Not covered: a dish the order had not named when Send was pressed has no line to hide. Two tills sending the same table one after the other ordered a dish twice: see W16. |
| W16 | Order on a table: when two tills (or a till and the shop device) sent the same table one after the other, the later Send ordered every dish again: the kitchen cooked it twice and the bill charged it twice. The later ticket still showed the dishes not sent; the shop device found no waiting line for them and seated each as a new dish. The shop device's own ticket does not reload when an extra till writes, so it was the later one whenever a waiter's tablet sent a table the shop device had open. An extra till's KOT that waited in its outbox while the shop device sent the table did the same. A dish moved to another table, cancelled or paid for meanwhile was ordered again too, and on a paid table that opened a new order nobody asked for. On `main` | Agent | **Done 2026-12-18 (Khaynjo):** a ticket line that names an order line the books still have (sent, moved, cancelled or paid for) is not seated again. Only a named line that is off the books (taken off with −) is still looked for as one the ticket does not name, so a dish is never left off a KOT for its id. Send opens no order for a ticket whose dishes all went another way. If nothing is left to send and those dishes are on this table's order, sent, the Send is taken with no new KOT: the kitchen has them. Refused, an extra till's KOT would go to its "not accepted" list, and the waiter would order the dishes again. Otherwise it says "That item is no longer on the order" and changes nothing. Store tests `a_dish_another_till_sent_first_is_not_sent_again` (also over the wifi), `a_late_ticket_sends_only_its_new_dishes` and `a_late_send_of_a_dish_moved_cancelled_or_paid_changes_nothing`; in `ticket_reload_tests`, `the_shop_device_does_not_send_again_what_the_till_sent` and `a_kot_that_waited_finds_its_dishes_sent`. All five fail on the old code: every dish twice, a second KOT, and a new order for a dish that was moved. With each of five parts taken out in turn (the skip, the early answer, and each of the three checks that the dishes are in this table's kitchen), a test fails. Not covered: a note or options written on the later ticket do not reach the kitchen when the other till sent the dish first (the ticket then shows the dish as the kitchen has it, W14). A dish taken off with − on one till still goes when another till sends a ticket that shows it. **Follow-up 2026-12-18:** on BOOKS_CHANGED the shop device reloads the open Order ticket (`load_table_cart`) so a till's write shows before the next Send; `keep_ticket_writing` keeps a note or options still being typed. |
| W17 | Take payment on a table: paying closes the table's whole order, and the books charged whatever bill the till sent, with no look at the order. Another till could change the table while that bill was on a screen: a dish added and sent meanwhile was never billed (its order closed with the payment), a cancelled or moved dish was charged, and a table already paid was paid again (₹400 in the books for a ₹200 table). An extra till's payment can wait in its outbox while the counter takes the table, and the shop device's ticket reloads only after another till's write reaches its screen (W16 follow-up). On `main` | Agent | **Done 2026-12-19 (Khaynjo):** paying a table checks the bill against the table's order in the books, inside the sale's own transaction (`Store::check_table_bill`): the same dishes in the same quantities. A bill names the order line each dish bills (`SaleLine::running_line_id`, which `to_sale_draft` now keeps; never stored with the sale). A line that names an order line the books have anywhere else (cancelled, on another table, on a paid order) is refused; lines that name none the books know (an extra till's dishes still on their way, a till from an older build) are matched by dish and quantity. Prices and free (NC) marks are not compared, because offers and a typed price change them at payment. A table with no open order still takes a bill that names none of its lines (a dine-in sale with no order behind it). Refused, nothing changes and the till says "This table's order has changed — check it, then Take payment" (`msg_table_order_changed`, in all 110 packs). The shop device checks before it charges and reloads the ticket, so the cashier sees the order as it is; an extra till's refused payment goes to its "not accepted" list. Tests: in `store::running`, `a_bill_the_order_has_moved_on_from_is_not_charged` (a dish added, cancelled, part cancelled, moved), `a_table_already_paid_is_not_paid_again` (also once the next guests sit down) and `a_bill_of_the_same_dishes_is_charged_at_its_own_price` (a typed price, and bills that name no line); `net::a_tablet_payment_for_a_table_that_changed_is_refused` (the shop device's `/sale`); in `ticket_reload_tests`, `the_shop_device_does_not_charge_a_ticket_another_till_changed` and `a_payment_behind_a_kot_on_its_way_is_taken`. With each of six parts taken out in turn (the check in the sale, bills naming their lines, the shop device's reload, the quantity check, the look for a line elsewhere, the dish-by-dish match), a test fails. Not covered: a price or NC mark changed on another till is still charged as the bill shows it. A tablet payment refused at the shop device was usually taken from the guest already: the waiter takes payment again for the order as it is now and settles the difference with the guest. |

### 2.2 Owner decisions that block work

Full text in [`MULTI_SERVER_MESSAGING_WAVE.md`](MULTI_SERVER_MESSAGING_WAVE.md)
§ Left — needs the owner; this is the index.

| Decision | Blocks |
|---|---|
| 1 Moklanjo's `Track:` link in its booking alert is LAN-only | The Moklanjo SMS text |
| 2 "Share WhatsApp" also sends the bill by SMS | Bill SMS in three apps |
| 3 Failed and waiting SMS are not visible (Moklanjo has no outbox screen) | An SMS screen |
| 4 Khaynjo's own-token WhatsApp panel vs Connect | W5; Phase 3a |
| 5 WhatsApp through Connect: per shop or per account; included or priced; where sign-up happens | Phase 3a |
| 6 Cloud SMS: provider, pricing model, DLT sender ids and templates, when local vs cloud, CRM campaigns by cloud | Phase 3c |
| 7 Buying again before the year ends; yearly auto-renewal or a prepaid year | Cloud billing, live flip |
| 8 A paid year when the shop's cloud copy is destroyed or the shop starts fresh | Cloud billing |
| 9 The three sibling clouds: now, or after Khaynjo is proven | Section 3.3 |
| 10 Khaynjo copies the install's old shared printers into a shop that has none | Printers |
| 11 The error bar covers the bottom button (worst in Moklanjo) | A UI fix |
| 12 The Local SMS and WhatsApp settings icons are copies of the Alerts bell | New icons |
| 13 Cloud items 23 and the 24-hour part of 24, the credit-hold rule, comparing the paid amount and currency | Cloud billing, live flip |
| 14 Relinking a shop to another account (47); item 51 (queued messages brought back by a restore) | Khaynjo sync; SMS |
| 15 Site duplicate tabs (N5) | Site |
| 16 A new site message while the Paddle overlay is open in another tab | Site |
| 17 Native-speaker review of the 20 new Khaynjo cloud texts | Translation quality |
| 18 Should the Owner's own login (not only the Owner's PIN) link a held cloud sign-in? Today it does not (the fix shape names the PIN and the setup/reset paths only) | Lock-screen policy |

---

## 3. Pending as per the plan — to production ready

### 3.1 The apps

| # | Item | Who | Source / note |
|---|---|---|---|
| A1 | **Real-hardware LAN pilot**: any mix of supported devices as Server and Clients (Windows, Linux, Android on the machines we have; macOS and iOS when a Mac is here), lunch-service and extra-device acceptance, the realtime checklist (same build everywhere). Before a release of the platforms we can run, each of those has been the Server once with a Client of another platform | Owner | ✔ `PRODUCTION_STATE_FOR_OFFLINE_USAGE.md` § 3; `LAN_QUICK_START.md` |
| A2 | **Several shops on every supported platform**: two shops, open one, switch to the other, remove, wipe, per app. Run it on Windows, Linux, and Android now; macOS and iOS when a Mac is here. Only a desktop screen was seen so far | Owner | ✔ Tracker § Owner's test round 2 |
| A3 | **Rebuild `dist/` and install on clean machines** (Windows MSI/MSIX, Linux package, Android APK/AAB) — nothing in `dist/` was rebuilt this wave; the last clean-machine install is not on record | Owner | ✔ Tracker; ◇ production-state doc. **Linux, 2026-12-17 (agent, container):** `package-linux.sh` release build, `install.sh` into an empty HOME, first start on Xvfb: Server → templates offline (Skip for now) → Owner PIN → Set up → a dish → a cash sale → Day book shows it; SIGTERM exits cleanly; uninstall keeps the books when not asked on a terminal. Found and fixed on the way: the README named the builder's HOME, the window was titled "Kumkaj", the dish/category picker drew “name” as mojibake. Still owner: a real desktop (Wayland/X11 with a GPU), Windows MSI (needs msitools 0.106; the container's 0.103 cannot), Android on a device |
| A4 | **WACK on a real Windows machine** (`scripts/windows/run-wack.ps1`); only the Linux pre-check passed | Owner | ◇ `APP_MATURITY.md` row 8 |
| A5 | **Store cert** (`./scripts/product-cert.sh <app> --tier=store`) re-run for all four on the release tree, with a real Android device attached (the last pass skipped Android for some apps) | Owner + Agent | ◇ `MOKLANJO_RELEASE.md` § Cert runs |
| A6 | **Khaynjo release gate (published app, forever data contract).** Schema went from 1 to 2 since 1.0.10 (`migrate_1_to_2`); open a **real 1.0.10 books file** with the next build, confirm the pre-migrate snapshot and that old sales remain; cut the version, Play release notes, MSIX/AUR | Owner + Agent | ✔ schema; `apps/khaynjo/docs/DATA_COMPAT.md`. **Agent part done 2026-12-19:** books written by the 1.0.10 store itself (kumkaj-monorepo `9734ac3`) open under this build — `tests/books_from_1_0_10.rs` over `tests/fixtures/books-1.0.10.sqlite3.gz`: one pre-migrate snapshot (schema 1, passes the restore checks), all 9 sales with lines, totals, void and refund, staff PINs, a credit balance, reports; a table left open is paid with the next invoice number, an unsent dish goes to the kitchen once, a second open upgrades nothing. Removing the snapshot turns it red. **Owner:** pick the next version (Cargo `version` and Play `version_code` 9 — schema 2 must not ship as 1.0.10, rule 10), release notes, then MSIX/AUR. The AUR `PKGBUILD` still says `pkgver=1.0.6` (`aur-check.sh` fails) and this repo has no `v*` tags yet: the AUR `source=` clones tag `v<pkgver>` from gotigin/khaynjo, so the release needs that tag here. |
| A7 | **First public versions for Moklanjo, Kirano, Tabiyat** (0.1.0, code 1): owner picks the version | Decide | ◇ `MOKLANJO_RELEASE.md` A7 |
| A8 | **Export template** in Moklanjo, Kirano, Tabiyat (Khaynjo has it; "Khaynjo first, then the other three") | Decide, then Agent | ◇ `APP_MATURITY.md` owner queue |
| A9 | **A real SIM**: pair a phone, send one SMS, watch it arrive, in each of the four apps. Sent messages stay "submitted" (the gateway does not report delivery) | Owner | Tracker § Owner's test round 1 |
| A10 | **Cloud client in Moklanjo, Kirano, Tabiyat** with a shop id, per-shop sign-in state and entitlement, after their clouds are ported (3.3) | Decide, then Agent | Tracker decision 9 |
| A11 | **Clippy** on Khaynjo: `cargo clippy -p kumkaj-khaynjo --all-targets` clean; no `#[allow(clippy::…)]` — large enums boxed, fat arg lists folded into param structs | Agent | ✔ done |
| A12 | **Apple (iOS/macOS)**: stay in the product and keep writing the code (`./scripts/package-apple-scaffold.sh`). Signed packages and the on-device check wait until a Mac is here — lack of that hardware is why the store listing is later, not a reason to leave Apple out | Ext + Agent | ✔ `DEV.md` § Publish checklist 7 |
| A13 | Deliberately not done: encrypted backups / DB at rest, mDNS / IPv6 / other subnets, hash-chained audit, zero-downtime migration, GSTR/e-invoice, FIFO valuation | — | ◇ `PRODUCTION_STATE_FOR_OFFLINE_USAGE.md` § 4 "Deliberately not done" — a lost USB stick exposes the books; say so to the owner |
| A14 | **Android browser hand-off**: `MakepadActivity.openUrl` (`ACTION_VIEW`) opens the Cloud shop and provider sign-in (2026-12-18). Owner: confirm on a real device after an APK that ran `apply-android-activity-bridge.sh` | Agent + Owner (device) | **Done 2026-12-18 (agent):** bridge + `cloud_auth::open_url`; ◇ device check — `CLOUD.md` |

### 3.2 Distribution (stores and signing)

| # | Item | Who | Source / note |
|---|---|---|---|
| D1 | Play listing for Moklanjo, Kirano, Tabiyat (text, screenshots, privacy URL) and the Play developer account | Owner | ◇ each app's `STORE.md` / `MOKLANJO_RELEASE.md` |
| D2 | **Upload keys**: Kirano and Tabiyat have none (`$HOME/<app>-release.jks` + `.password`; back them up outside the repo; a lost key means no more updates). Khaynjo and Moklanjo keys exist on the owner's machine | Owner | ◇ `STORE.md`; ✔ key files present |
| D3 | Microsoft Store: Partner Center reservation, Publisher CN and `signtool` signing per app; identities `MearajBhagad.Khaynjo/Moklanjo/Kirano/Tabiyat` must not be renamed after publish | Owner | ◇ |
| D4 | Next Khaynjo release on all its channels (Play, Microsoft Store, AUR), with the multi-shop and Local SMS changes called out in release notes | Owner + Agent | ◇ `PUBLISH_*.md`, `PLAY_RELEASE_NOTES_*.md` |
| D5 | Tell shops never to uninstall to "update" (it wipes the books) | Agent (copy) | ✔ Play / Windows / AUR publish notes + Play listing BACKUP + privacy + site FAQ (`on_your_own_device_in`) |

### 3.3 Cloud services (`services/*-cloud`)

| # | Item | Who | Source / note |
|---|---|---|---|
| C1 | **Live billing flip**: only after local/LAN is green and the owner approves `BILLING_MODE=live`; live Paddle catalog (quota/speed, min ₹10,000/yr ex-tax; speed∶data 1∶2 at that floor), live API key, client token, notification URL to `/v1/billing/webhooks/paddle`, live `paddle_price_id`s, SSM secrets, `BILLING_ALLOW_MOCK=0`, SES production sending for `noreply@khaynjo.com` | Owner | ◇ `CLOUD_NEXT_OWNER.md` |
| C2 | One real card end to end on `khaynjo.com` / `api.khaynjo.com` after the flip | Owner | ◇ |
| C3 | Compare the paid amount and currency with the checkout's price (not compared on purpose until the owner decides) | Decide | Tracker item 21, decision 13 |
| C4 | Cloud items 23 and 24 (retrieve-only month; credit hold) | Decide | Tracker decision 13 |
| C5 | **Port per-shop entitlements, sync hardening and the error shape to Moklanjo, Kirano, Tabiyat clouds** (they still sell Steady / Swift / Priority per account); copy, then diverge | Decide, then Agent | Tracker decision 9 |
| C6 | Hosted bring-up of the four clouds (AWS ECS, Postgres) and the dev stack after copying the owner's dev database | Owner | Tracker § Owner's test round 3; this wave never touched AWS |
| C7 | The cloud's **Postgres suite, unit tests and shop smoke** stay green (unit 30, Postgres 41, smoke 97/97 on 2026-12-07): rerun before any deploy | Agent | **Re-run 2026-12-14:** unit 30 pass / 41 `#[ignore]` (Postgres needs Docker — not available on this host). Shop smoke not re-run (needs hosted stack). Re-run Postgres + smoke before any deploy. Agent attribution pg tests: `pg_agent_attribution_and_commission`, `pg_ops_disabled_without_token` (2026-12-16). **Re-run 2026-12-19 (main `fe23b84`):** `cargo test -- --include-ignored` against a throwaway local Postgres 16: **82 passed, 0 failed, 0 ignored** (unit and Postgres). Shop smoke against the debug API on that Postgres (no Docker here, so started by hand): it had gone stale — it still bought support only, which checkout refuses since that offer stopped being sold (`unknown_offer`), and wanted a floor and support price above 0, which are now folded into the unit rates. Updated to the rules in `pricing.rs` (support only refused for both shops, the stale checkout c1 is a live-cloud checkout at the minimum, A2 stays a shop with nothing bought: pull and push 402, `entitlement` null); **94 passed, 0 failed, 0 skipped**. Still to re-run before a deploy: the same against the hosted stack's build. |
| C8 | No documentation was found for cloud monitoring, backups of the hosted Postgres, alerting, or an on-call routine. Decide whether production needs them before the flip | Decide | ✔ searched `docs/` and `services/*/docs/` |

### 3.4 Messaging

| # | Item | Who | Source / note |
|---|---|---|---|
| M1 | **Local SMS with a real SIM**, and how a shop gets the SMS Gateway Android app (the app is built outside this repo; its key is `smsgateway-release.jks`) | Owner | A9 |
| M2 | **WhatsApp through Wadhu Connect (Job 1)** — not started on the Kumkaj side. Wadhu has not written onboarding, status, template or relay; only the send request shape exists, and today's open route would send a shop's bill from Gotigin's own number | Ext, Decide | Tracker decisions 4, 5 |
| M3 | **Cloud SMS** — not started; no provider, no price, no rule for local vs cloud; gate is "live cloud or Custom" | Decide | Tracker decision 6 |
| M4 | SMS outbox visible in every app (Moklanjo has none) | Decide, then Words | Tracker decision 3 |
| M5 | USB modem / Bluetooth send is still open for Local SMS | Agent after decision | ◇ `SMS_MESSAGING.md` |

### 3.5 Websites

Five sites, each its own Makepad crate and its own Firebase project.

| Site | Project | `DOWNLOADS_LIVE` | `WHATSAPP_NUMBER` | Pending |
|---|---|---|---|---|
| khaynjo.com | `khaynjo-2b2a2` | true | None | Shop and account pages (items 19, 20); Phase 2+ |
| kumkaj.com | `kumkaj-b32abc` | — | — | The Kumkaj mark (a wordmark today); legal and contact details |
| moklanjo.com | `moklanjo-com` | false | None | Attach the custom domain in Console; downloads after its listing/installers |
| kirano.shop | `kirano-shop` | false | None | Downloads after a listing/installer |
| tabiyat.shop | `tabiyat-shop` | false | None | Downloads after a listing/installer |

| # | Item | Who | Source / note |
|---|---|---|---|
| S1 | Gotigin legal, contact and **grievance** details for footers and the privacy pages | Owner | ◇ `WEBSITES.md` § 8 #2 |
| S2 | WhatsApp Business number per product | Owner | ◇ § 8 #4 |
| S3 | Flip `LAN_PILOT_PASSED` only after the real-hardware pilot (A1); flip `DOWNLOADS_LIVE` only after a clean-machine install passes | Owner | ◇ § 7 launch gates |
| S4 | Roadmap Phase 2 (3D chapters, real app captures on device screens, size budgets), Phase 4 (offline presenter, Hindi / Gujarati copy with a native review), Phase 5 (tools pages, case studies, Cloud pages when Cloud exists) | Agent, Owner | ◇ `WEBSITES.md` § 7 |
| S5 | Hindi / Gujarati native-speaker review | Owner | ◇ § 8 #8 |
| S6 | Real shop photos / testimonials with consent — or none; never invented | Owner | ◇ § 8 #9 |
| S7 | Windows code-signing certificate and the Play developer account | Owner | ◇ § 8 #7 |
| S8 | **Any site deploy** (Firebase Hosting) is approved by name; follow `WEBSITES.md` § Firebase deploy policy (quota / cost) | Owner | ◇ |
| S9 | Shop and account pages for Moklanjo, Kirano, Tabiyat once their clouds are per shop (C5) | Agent after C5 | — |

### 3.6 Languages and words

| # | Item | Who | Source / note |
|---|---|---|---|
| L1 | Native-speaker read of Khaynjo cloud texts — including the **2026-12-15** ₹10k / no-support_only / no customer-facing agent-commission revise (11 keys stay correct English in every pack until retranslated: `PENDING_L1` in `sites/khaynjo/src/locale.rs`). Weakest first: brx, bo, dv, doi, awa, bho, as, kha, gn, ks, mni, lus, qu, trp, sat, tcy, and the Burmese "cloud" word in `my`. `DELETE CLOUD` stays literal. **Also for that read (2026-12-17):** the 14 `acct_agent_*` site keys, the app's Settings sign-out texts (`cloud_sign_out`, `cloud_signed_out`, `cloud_sign_out_shop_device`, `cloud_sign_out_owner_only`, `cloud_sign_out_nothing`), the first-run statuses (`owner_ready`, `shop_ready`), the 276 status and error messages of L6 wave 1 (`msg_*`) and the 53 rows rewritten out of another script (L5) were translated by an agent, not a native speaker; `shop_books_id` reads as a reading-book id or an ID card in several packs (it is the shop's books, the ledger); the `sa` app pack says भुक्ति (eating) for payment and the `brx` app pack बायनाय (buying) for sales; the ks / ps / sd app packs hold 121 / 22 / 43 rows identical to Urdu; the mag / hne / awa / raj app packs hold their whole Cloud sign-in panel in Hindi (570 / 618 / 207 / 175 rows identical to `hi` overall) and trp its cloud rows in Bengali | Owner | ✔ tracker decision 17; ◇ 2026-12-15 commercial EN pending native packs |
| L2 | Site stand-ins (W2) and the Steady / Swift / Priority words in five translated site texts | Words | **Done 2026-12-14** with W2 — no Steady/Swift/Priority left in site packs for those five keys |
| L3 | Texts that are still unread by a native reader in the app packs | Owner | ◇ `DEV.md` § Languages |
| L4 | Every new text for the rest of this plan (SMS outbox screen, per-shop cloud state, site messages) goes in all 110 packs, in all four apps | Words | Rule |
| L5 | Text that reached the screen unreadable | Agent | **Done 2026-12-17:** 53 app-pack rows were in another language's script — the Lock-screen Cloud sign-in of kha and lus (Latin) in Hindi Devanagari, 20 bill/KOT-preview and Owner rows of trp in Devanagari, one sat row in Devanagari, "unlock" spelt with a Thai syllable in three lo rows, a Lao syllable in a km bill tip — rewritten in each pack's own script; seven more rows held one look-alike letter of another script (a Bengali ল in Marathi "अनलॉक" and "नवीन", a Cyrillic К opening Armenian "Կանչել", Gujarati or Gurmukhi letters in Assamese, Punjabi and Dogri words) and are fixed; guard `every_pack_is_written_in_its_own_script` (no letter of another script but Latin). **Follow-up 2026-12-18:** eight L6 wave-2 rows still mixed another script (am `msg_not_allowed_test_page` Arabic; dv credit / emergency-server rows Gujarati or Kannada; ml aggregator Telugu; or test-page Bengali; sat and tcy settle-payables Odia / Telugu / Tamil) and were rewritten in each pack's own script. The dish/category picker drew “name” and "On the menu · ₹" as mojibake (`widgets/pick_lists.rs` saved as UTF-8 read back as Latin-1 since the first commit): file restored; `mojibake_flaw` joins `stored_text_flaw` in the app and the site, and `every_source_file_is_stored_as_typed` scans the app's own `.rs` / `.md` files |
| L6 | **Status lines and error messages written in code were English only** — the pack gate checks `en()` keys, and some 1,200 `Err("…")` / status / toast texts in code had none. The first-run three (after the Owner PIN, Start fresh, Done — open books) go through the packs since 2026-12-17 (`first_run_statuses_come_from_the_packs`) | Agent | **Wave 1 done 2026-12-17:** the Lock screen (PIN, staff names, pairing an extra till, Khaynjo account sign-in), Order and Floor (cart, payment and its parts, credit customer, loyalty / wallet / voucher, tables, kitchen tickets, cancel and NC, bill print, undo / amend / void / refund) and the Day book (opening cash, shift and day close) — 276 `msg_*` keys, in all 110 packs. A message stays written in English where it happens (most are deep in the books code, which knows no language); `locale::shown_message` translates it on its way to the status line or toast, values carried over (a value that is itself a message too), and the toast takes its colour from the English — a Hindi "wrong PIN" is still red and still shows on the locked screen (`a_wrong_pin_reads_in_the_persons_language_and_stays_an_error`, `toasts_read_in_the_persons_language_and_keep_their_colour`). A message translated where it was made (`t(…)`) now gets its colour from its English too; it used to be guessed from the translated words. "No store" and "No data directory" (107 places) now say "Storage not ready". A PIN under 4 digits was told "Enter at least 4 digits, then OK", but the button reads Unlock; the message now says "then Unlock", and switching language no longer sets that button to OK. With no internet, Khaynjo account sign-in, the token refresh and the sync line under the account showed the network error as it came — the request URL with its key, and for the cloud API a developer setting to check; they now say "Can't reach Khaynjo Cloud — check the internet connection" (`msg_cloud_unreachable`), and the detail goes to the device log (`a_cloud_that_does_not_answer_reads_as_plain_words`, `sign_in_with_no_answer_reads_as_plain_words`). **A check of the translators' notes against the code (2026-12-17)** found 19 wrong notes. Examples: "Ticket moved on" (a success) had gone out as "already moved" in about 60 languages; "Added {name}" as "party added" (it is any record); "{dish}: pick {group}" as a count; an invoice number as money. It also found 13 English texts that named a button the person does not see: "Send KOT" (the button reads "Send → Kitchen"), "Floor ops", "the toolbar", and "OK" on the Lock screen. Those rows were rewritten in every pack, the English now names what is on screen, and the holes say what they hold. Two matching faults came out of the same check and are fixed. First, a hole that holds an amount now only takes a number: "Each part must be > 0, paid by cash…" had read as "{who} paid {amount}", and "AP paid" (the shop paying suppliers) has its own key. Second, a refused extra-till request reads as its name, then the reason, each translated on its own; read as one line, the reason landed inside the name, mid-sentence (`an_amount_hole_takes_only_a_number`, `a_refused_request_reads_its_name_then_the_reason`). A list of like messages is read one part at a time too: when two cart lines still need an option, "Burger: pick Size · Pizza: pick Crust" had stacked the verbs at the end in Hindi, Urdu, Japanese and every other language that ends with its verb (`a_list_of_like_messages_reads_one_part_at_a_time`). The extra-till waiting list is translated too. Guards: `every_message_key_is_written_in_code` (a key holds the code's own words), `english_only_messages_only_go_down` (806 English-only messages left in the error / status / toast paths, counted per file; a file may only go down). ◇ next waves: Settings, Menu & items, Parties, Kitchen, printers and backups, then the books code (`store.rs` ~243); and the report bodies the books code writes, which are text, not messages (the Close day card reads its rows in the person's language since 2026-12-18, below — the other reports do not yet); and the role in a person's label — "Name (Owner)" in the header, the Lock screen list and Team — is English in every language (`Staff::lock_label`; the staff picker matches typed text against that label and the books keep it as who did what, so it wants matching by id before it is translated); and "{what} on the shop device — this is an extra till" is translated but its {what} ("Send a KOT", "Restore a backup"…, 174 places) stays English until the wave of that screen. **Fixed 2026-12-18, found by that check:** a refused request on an extra till reads as its own name, "Merge tables: <reason>", not as its success text "Merged into T5" (`RunningAction::request_name`, 22 `msg_req_*` keys; `a_refused_table_action_is_named_by_what_was_asked`). "Can't reach the shop's server" (`LanError::Offline`) and the bill's no-paper notes (no bill printer, the table or order is on Bill now, "paper: …") go through the packs (`an_extra_tills_notes_about_the_shop_read_in_the_persons_language`). The Close day card reads its row names, headings, bill counts and order types in the person's language and keeps the shop's own words — its name, its word for credit, its tax, its staff, dishes and schemes (`locale::report_label`, `locale::report_sub_row`, 24 `dc_*` keys; `every_close_day_row_name_reads_in_the_persons_language` fails when a new row has no key); who sold stays "Name (Role)" as the books recorded it, the role in English (above). A waiter call shows on its table's Floor tile with how long ago it was made, on every till, and the same button (now "Clear waiter call") or the ✓ on the tile clears it; the call moves and merges with the guests and ends with their visit, so "Open waiter calls" in the shop report counts only calls still waiting (`a_waiter_call_shows_on_its_table_until_answered_and_leaves_with_the_guests`, `a_tablets_floor_shows_the_servers_waiter_and_open_call`). An extra till's Floor also lost each table's waiter and layout in the sync, so its waiter filter found no tables; the sync now carries them. The Close day row "Lines" held the money total of the items sold, not a count; it reads "Items total" (`dc_items_total`). A table's kitchen ticket reads one dish per line on the Kitchen card and on paper: the card split the ticket on " · " only, so it showed the table ("D1") as a dish and every dish on one line with a mangled count; a note or an allergen list with a comma in it broke into dishes of its own ("no onion)"); and the x in a dish's name was taken for the count's mark (a cancelled "Mexican Rice" read "×1 Me  ican Rice"). The card and the ticket print now read the list through one parser (`domain::kot_summary_dishes`; `kitchen_card_reads_tickets_as_the_store_writes_them`). **Found in a hand check on a virtual screen (Hindi, Bengali, Urdu), fixed the same day:** with amounts hidden, an Urdu (or any right-to-left) Close day hid its bill counts as well — "‏3 بل" became "●● بل", the direction mark before the count taken for a currency sign (`direction_marks_are_not_money`; `hidden_amounts_keep_the_close_day_bill_counts` now checks every language). The Language & currency card kept the old language and currency after a pick on that screen, until the app was opened again (`AppState::locale_card_line`). After the Lock tab the Lock screen said "Locked" in English in every language (`locked_word`; the message table reads only `msg_*` keys). Close day and Reports shared one report text: the Day book's overview wrote over it, so after a restart Close day could show "Today — books at a glance" and its Copy copied that; Back from Close day showed Close day's report under the Reports heading; and a sale while Close day was open emptied it until the next tap. Each screen now keeps its own report and reads it afresh when shown again (`each_report_screen_keeps_its_own_report`, `facet_dirty_off_books_drops_day_book_cache`). **Wave 2 2026-12-18:** Settings / Menu / Parties rights refusals in `books_op` and `match_event` (43 `msg_not_allowed_*` / `msg_owner_*` keys) go through the packs. Still open: the rest of Settings/Menu/Parties/Kitchen/printers/backups status lines; Reports bodies (period books, aging, balance sheet) are English in every language (above); `store.rs` (~243) |

**For the L1 read: existing app-pack labels that the L6 wave-1 translators flagged (2026-12-17).** The messages copy these labels so a person can find the button, which means a fix belongs in the label first:
- **Fire course reads as a training course:** af, cy, tk, cs, sk, et, hu, is, kha, lo, mg, my, sa, raj, si, sv, yo, ms, fil, sw, so, zu (xh's says "section" or "episode"). It reads as a fire in ps ("firefighting course"), sd ("course of fire") and sat ("flame course"), as "next step" in awa, bho, mai and ne, and as "throw the dish" in eu. In vi it starts with the same verb as the send button, so the two are easy to confuse; in zh and zh-Hant (上菜) it says serving the dishes at the table.
- **Table buttons read as orders to the person, or the wrong verb:**
  - Move, Merge into and Recall: pl, cs, sk, hu, be, sr, mk, is, sv, et, ka (hu also in the informal te form, where the pack says Ön).
  - Move means "remove" in hi, mai and bho, "walk" in raj, doi and sa, "go (from) here" in si and tcy, and maybe "hide here" in mni.
  - Recall means "remind" or "warning" in lv, et, ky and si, and "remember" in yo, mg and zu.
  - Hold reads "take from the kitchen" in yo and "hold in the kitchen" in zu (the opposite of what it does).
  - Merge into it reads "mix" in mg and "flow into it" in be.
- **Undo and Void are one word:** ro, sl, sr, tg, ka, uz, ha, mg. Undo and Recall are one word in xh, Pick and Move in yo. The messages for a voided and an undone sale ("Sale voided…", "Voiding…") read the same as their Undo pair in fr, it, uz and mg.
- **Print again and Print cancelled (kitchen) read as statements** ("print was chosen again", "all prints cancelled"): doi, raj, mk, sr, cs, sk, tcy, si; sa reprint_kot; pl, kha and si print_cancelled_kot_client; kha's `*_kot_client` rows call the kitchen a dining room. Their confirmations (`*_kot_ok`) say crockery for dishes in mk, sr, pl, cs and sk. raj's two `*_kot_client` rows are garbled, and so is tr's reprint_kot_client; zh and zh-Hant call the Server (the shop device) a waiter in it.
- **Waiter call reads "phone the waiter":** doi, kok, is, ka, et, bo, pl, lo (half English); af says "phone the server"; tk only says "Waiter"; sw is half English; mg says "servant" where its messages say waiter.
- **Paying suppliers (AP) reads wrong:** ga and ha pay_ap_heading say "what they owe us" (the other way round), and ga on_account_ap "Ar chúis" wants "Ar cuntas"; mt pay_ap_heading says "…we respect them", and its pay_ap_* buttons use the noun Ħlas for the verb Ħallas; cy pay_ap_heading is ungrammatical; my pay_ap_heading says "pay what is left with us", and ps's "what we lend them". Write off AP reads "write AP" in ps, ks and tcy. ps and sd pay_ap_upi have the words out of order, as if copied in display order. Pay AP by card reads "pay the AP card" in af, sv, ka, et, hu, tk, sr and bo, and is a noun, not a button, in be and sk; bo's cash button has no word for cash; mn misspells төлөх as төлех in all four pay_ap_* rows; be and mk mix Latin AP and Cyrillic АП; af pay_ap_cash reads "pay the AP till", et pay_ap_cash makes AP the payee, and hu pay_ap_upi drops AP.
- **Take payment reads as the customer's side:** trp ("give money"), gn ("takes the payment away"), mg ("make a payment").
- **Seat guests (`msg_req_seat_guests`) is garbled or speaks to the guests:** garbled in mt, ga and is; "sit, guests" in sv, et and ka. Floor tiles themselves are icon-only.
- **Stray characters at the end of a label:** qu send_kot, send_kot_to, pay_ap_heading, pay_ap_upi and purchases_cogs (" ."); gn pay_ap_heading, pay_ap_upi and on_account_ap (" ."); sa send_kot_to and pay_ap_upi (" ."), credit_customers ("२."); doi send_kot_to ("ऐ"), inventory ("दी"); kok credit_customers (" .", and खाटा for खातें).
- **Hindi in place of the language:** sa pay_ap_cash; many hne and mag labels (hne print_bill, waiter_call, pay_ap_cash).
- **One word, several things:** trp uses one word for AP and app; for Split, Loyalty and auto-print; for Free and Emergency; and for Occupied and Optional.
- **Rounded total is wrong or meaningless:** bg, ga, lo, mg, my, tk, is.
- **Transliterated English:**
  - Pick and Card: sr; Pick: qu; Card: sk.
  - Pick is "pickaxe" in hu (a mistranslation, not a transliteration).
  - Several labels in ks.
  - The ops panel: the Latin word "ops" in lo, kha, sa, id, ms, fil, yo, zu, cs and sk; tk's is garbled and be's cut off ("Мясцовыя ап"); it reads "housework" in ha, "national" in si, "local industry" in af, "internal work" in tg and "local office" in bo.
  - The extra till is still the English "Client": my, el, ks, sd; bo's reads "supply method".
  - Unlock on the Lock screen: si; in qu it is still Spanish ("Desbloquear").
  - trp spells Fire course, Team and loanwords such as ticket, screen, drawer and cancel letter by letter.
  - sat spells UPI in Ol Chiki in pay_ap_upi; its other rows keep it in Latin.
- **Print bill is wrong:** mt, gn, qu, yo, tcy ("printing bill").
- **One thing, two words:**
  - shop in tr; item in ky; table in ga;
  - manager in af; Client and customer in uz; bill and debt in xh; owner in yo;
  - the extra till in lus (a restaurant table) and in sv ("bags").
- **Single rows:**
  - ps lan_offline, a typo;
  - brx: cloud_continue is in Hindi, and cancel_pick has a typo;
  - hr cloud_continue; hi Continue; kok right_complimentary;
  - my: applied and undo;
  - zu menu_items repeats itself;
  - ms nav_settings is in lower case;
  - is: Aukatill and menu_items;
  - ps and dv: send_kot (dv's reads as a sentence); dv move_here starts with a stray "_";
  - credit (Parties): ar says customers only, but the screen also holds suppliers; ru, uk and be read "sides";
  - pl: tables reads "dining-room furniture";
  - bn: role_help_both says "Sender + Carrier" for customer + supplier, and credit_customers leaves out suppliers;
  - kha: pin_hint_paired and pin_hint_pair_first word the extra till oddly and have a space before the ".";
  - tcy: nc_item_title says "congratulations" for complimentary;
  - te: waiter_call spells వేటర్ where the messages say వెయిటర్;
  - si: right_complimentary ("supplementary"), applied ("applied for");
  - sat: amend may read "publish", right_complimentary reads "praise";
  - trp: counter reads "counted";
  - my: unlock does not mean unlock (the pack's own messages say သော့ဖွင့်ပါ), and the short-PIN message quotes it; print_bill has "burst"; credit reads "political parties"; send_kot and send_kot_to use an odd noun form;
  - bo: ok is a question ("OK?");
  - sw: send_kot_to «Iwasilize» is not a Swahili word, and the messages quote it;
  - mg: nav_lock reads "eraser";
  - yo: pay_credit reads "on the news";
  - lo: take_payment is a word-for-word calque; credit «ຝ່າຍ» while the messages say ຄູ່ຄ້າ; sidebar_settings_help makes the side rail a railway;
  - mni: the word for "actual" and "real" (ꯑꯁꯣꯌꯕ) may read "fault", in actual, actual_total_cap and the printer rows.
- **Whole pack:** much of tcy is Kannada, not Tulu.

**Also flagged by the translators of the floor-fixes wave (2026-12-18).** The request names in that wave copy the table buttons exactly, so these labels are fixed first and the request rows after them:
- **Fire course** also reads as a course of study in be, mk, sr ("курс"), bo, gn and qu; it is the English words in another script in dv, kok and ks, and a "course of fire" in sat and trp (trp spells course letter by letter).
- **Waiter call** reads "phone the waiter" in zu too; "call service" in mni; trp spells waiter letter by letter where its messages write ওয়েটার; nl's "Roep ober" is stiff; fa's button says "calling" where its messages say "request".
- **Cancel marked (batch_cancel) reads as a statement** ("cancellation marked", "has been cancelled"): be, mk, cs, sk, et, zu, kha, tk, af, raj, doi, kok, ks, sat, trp; "cancel the mark" in sd and maybe pa; ungrammatical in ka; brx writes "marked" as मार्च, the month March.
- **Split bill reads as a noun** ("a split bill"): sv, is, pl, yo, ka, raj; tk's says only "divide", trp's "do the bill" and sd's "lost bill"; ks print_bill and split_bill are English in Arabic letters. **Change table** reads "changed table" in ga and "table of change" in mt; in ky it is a polite command while the other buttons are verbal nouns.
- **Seat guests (`msg_req_seat_guests`):** also wrong or unnatural in nl, no, mk, sr, pl, hr, bs, yo, sa, dv and tcy; it reads "sit" in zu and rw, and is a state ("guests seated") in ps. **Free table** (`msg_req_free_table`) reads "empty dining table" in cs and sk and is a state in so and ps. he writes both as plural commands where its other buttons are singular. **Undo bill** (`msg_req_undo_bill`) says "invoice" in sv and sk, "change the bill" in kha, is half Spanish in qu and ungrammatical in sa. Floor tiles are icon-only; these strings still name the extra-till request.
- **"Till" reads "until"** in raj, lo, kha, tcy, ps, sat and trp cash_in_hand (ps also has a typo, الس for لاس; sat till_to_bank reads "until the bank"; trp's tax_chrome rows read "2019 জরা"); kok writes "(तिल) .", sesame with a stray dot, and its till_to_bank keeps the English "To".
- **Day close is a command, not a name,** in kn and tcy, so the Close day title has no noun to use; af's "Dag sluit" is not idiomatic as a noun.
- **tax_added_till** reads "unique" in kok, "special" in ks and "exclusive" in sat (spelt in Ol Chiki).
- **Complimentary:** "praise" in bo, kok (with a stray "1.1."), ks and sat right_complimentary, not "free" in trp, "paid" in tk right_complimentary, English in zu right_complimentary, "compatibility" in yo. **Dish group** reads "dishware" in sr, "plate group" in my and "satellite" in yo. **Schemes** is a calque in mt, eu and sq.
- **One word for two things:** rw uses Hagarika for Cancel and Hold; zu's inani is both price and quantity; zu's rounding word is an adverb.
- **The word for "bill" changes from row to row:** my (three spellings, and its bill word has a U+200B inside the syllable, so a line can break before the final consonant), bo, fil, ps (split_bill بیل, elsewhere بل), sa; caption_bills uses another word in mg ("papers"), sa ("papers"), es, pt, fr, it (invoices), ja, ko, dv (English "bills") and kha ("KI BIL").
- **Mechanical slips:** mk writes "сè" with a Latin è (U+00E8) 36 times; zh-Hant right_move_table writes 並桌 for 併桌; raj bill_total_grand doubles a word ("कुल कुल"); doi, sa and kok actual_total_cap hold the English "ACTUAL TOTAL"; doi settings_sec_bill has a stray "च" and right_complimentary a stray "ऐ।"; sa writes the Latin "min"; sw bill_printers_dd is nonsense and zu settings_sec_bill is garbled; mg tax_added_till reads "not divisible".
- **Server in two scripts:** km and tg keep the Latin "server" in find_server and write it in their own script in msg_cant_reach_server.
- **trp, the weakest pack:** staff reads "Kokborok"; discount is garbled (its messages write ডিসকাউন্ট); change_table uses তাবলে where the messages say মেজা; some help rows (shop_login_help, cloud_name_ph) are Bengali, not Kokborok.
- **mni:** `msg_req_seat_guests` writes "ever/never" for guests; one word (ꯐꯝ, place) for till and table; find_server keeps the Latin "Server".
- **Unsure, for the native read:** fr and it till labels are masculine (inclus/exclus) while TVA/IVA are feminine; kk's tip word Шайоқ (usually шайпұл); ks caption_bills (gender); mni right_complimentary (ꯃꯈꯥ ꯉꯥꯏꯗꯕ) may not mean free of charge; brx verb forms; and every lus, tcy and trp row of this wave.

### 3.7 Quality and security

| # | Item | Who | Source / note |
|---|---|---|---|
| Q1 | Full suites of all four apps, the cloud and the site, re-run on the release tree: `env -u KUMKAJ_PRINT_SINK ./scripts/check-tests-never-print.sh <app> -- --no-fail-fast`; lock-guard scan; `./scripts/check-ui-translations.sh --app <app>` | Agent | **Re-run 2026-12-14 (Khaynjo):** app no-print suite green (577+95+9); lock-guard clean; UI translations OK; `khaynjo-site` 38 pass. Sibling apps are separate repos. **Re-run 2026-12-19 (Khaynjo, main `fe23b84` + the W17 payment check):** no-print suite 641 + 136 + 9 pass, 0 failed; lock-guard clean; UI translations complete; clippy clean; `khaynjo-site` 40 pass. |
| Q2 | An independent review of the cloud + site + lock-screen boundary again after C3, C4, C5 land. Two reviews so far produced 52 numbered findings (tracker); every one is repaired except the owner's choices (decisions 13, 14) | Agent | ✔ tracker |
| Q3 | The lock screen: a cloud sign-in never opens a shop it is not linked to; an Owner PIN is required to link (rule in `.cursor/rules/multi-server-isolated-books.mdc`) | Agent | ✔ fixed, tested |
| Q4 | A lost USB stick exposes the books (backups are plain copies): the owner should tell shops | Owner | ◇ deliberate |

---

## 4. The way to production — in order

| Gate | What must be true | Who does it |
|---|---|---|
| **G0 — wave closed** (now) | The wave is on `main`; suites green; this document and the tracker are current | Done |
| **G1 — owner test round** | A9 (real SIM), A2 (several shops on every supported platform we can run), A3 (rebuild `dist/`, clean install), tracker test round 3 (dev stack after a database copy) | Owner |
| **G2 — decisions** | Section 2.2 answered (at least 1–9, 13, 14, 18); words settled for W2, W6, W7 | Owner |
| **G3 — Khaynjo ready** | A6 (real 1.0.10 upgrade), A4 (WACK), A5 (cert), W2 closed, C3/C4 decided; then D4 (release on all Khaynjo channels) | Agent + Owner |
| **G4 — Khaynjo cloud live** | C1, C2, C6, C8, S8; billing flip approved by name | Owner |
| **G5 — siblings ready** | A7, A8, A10, C5 done; A4, A5, A1 per app; D1–D3 (keys, listings, signing) | Agent + Owner |
| **G6 — sites ready** | S1–S3, S5, S9; site deploys approved by name; downloads and WhatsApp switches flipped | Owner + Agent |
| **G7 — messaging complete** | M2 and M3 decided and built (WhatsApp through Connect; Cloud SMS) — each depends on decisions 4–6 and on Wadhu | Decide, Ext, Agent |

## 5. "Production ready" means, per product

A product is production ready when every line is true for it:

1. Full suites, lock-guard scan, translation check and store cert pass on the release tree (A5, Q1).
2. The real-hardware LAN pilot passed and the clean-machine install passed on every supported platform we can run (Windows, Linux, Android now; macOS and iOS when a Mac is here) (A1, A3, A12).
3. Several shops, Local SMS and the lock-screen sign-in were seen working on a real device with data (A2, A9).
4. A published app's books open under the new build, forward only (A6 for Khaynjo; the others have no published books yet).
5. Its store listing, upload key and signing are in place (D1–D3), and its website's download link is live (S3).
6. Its cloud service is per shop and its live billing is on, if it sells cloud (C1, C5).
7. Every UI text it shows is in all 110 packs and has had a native read for the weakest languages (L1, L2).
8. The owner's decisions in section 2.2 that touch it are answered.

## 6. Sources

- [`MULTI_SERVER_MESSAGING_WAVE.md`](MULTI_SERVER_MESSAGING_WAVE.md) — the wave tracker, the numbered findings, test verdicts, the resume prompt
- [`APP_MATURITY.md`](APP_MATURITY.md) — the four apps' maturity rows
- [`PRODUCTION_STATE_FOR_OFFLINE_USAGE.md`](PRODUCTION_STATE_FOR_OFFLINE_USAGE.md) — the LAN pilot checklist and what was deliberately not done (dated 2026-10-31)
- [`CLOUD_NEXT_OWNER.md`](CLOUD_NEXT_OWNER.md), [`CLOUD_PLANS.md`](CLOUD_PLANS.md) — the live flip and the commercial model
- [`WEBSITES.md`](WEBSITES.md) — site roadmap, owner inputs, deploy policy
- [`SMS_MESSAGING.md`](SMS_MESSAGING.md) — Local SMS, Cloud SMS
- [`DEV.md`](DEV.md) § Publish checklist; `apps/<app>/docs/STORE.md`, `PUBLISH_*.md`, `MOKLANJO_RELEASE.md`
- `apps/khaynjo/docs/DATA_COMPAT.md` — the forever contract on published books
