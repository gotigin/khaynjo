# Khaynjo — Restaurant Operating System

> **Product / domain:** Khaynjo · khaynjo.com ("Khaynjo" = food in Memoni).
> Gotigin is the trademark; GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED
> is the company; Kumkaj is the brand; Khaynjo is the product.
> **What ships:** the Kumkaj restaurant product — a concrete business
> operating system for restaurants and like food businesses, under the
> Kumkaj brand alongside Moklanjo, Kirano and Tabiyat.
> **Platform ids:** production `com.khaynjo` · development
> `com.khaynjo.debug`
> **Naming:** Khaynjo belongs to the Kumkaj brand, but its domain is
> its own — **khaynjo.com**, not a path under kumkaj.com. Moklanjo
> likewise uses **moklanjo.com** / `com.moklanjo`. Khaynjo's id root is
> simply `com.khaynjo` (the package id follows the product domain),
> with `.debug` for dev exactly like Moklanjo's split. Data dirs,
> Android application id, iOS/macOS bundle id (when signed), and the
> desktop packager identifier all use this root. Do not re-tie
> Khaynjo ids to `com.kumkaj.*`.
> **Doctrine:** [`docs/KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md`](../../../docs/KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md)
> (concrete products in a common workspace — same Makepad 2, no Kumkaj
> core / shared product code; local-first; free local,
> usage-based cloud). This brief only says what is restaurant-specific.

## 1. What Khaynjo is

A complete restaurant operating system adaptable to most restaurants
and like businesses: dine-in restaurants, QSRs, cafés, counter shops,
cloud kitchens, bakeries and food courts. One app, progressive depth:

```text
Sell + credit + day totals
  → menu/categories, stock, expenses, reports, printing
  → tables & kitchen (floor, KOT/KDS, stations)
  → team, permissions, audit, backup
  → extra tills / clients on the shop LAN
  → optional Khaynjo Cloud (live sync, yearly quota + speed; see CLOUD.md)
```

Floor and Kitchen stay on the Restaurant venue. Hide them from
Settings → Sidebar, or from Team rights, when a counter never uses
tables. A waiter never has to cross the books to send a KOT.

## 2. Principles

Khaynjo follows the Kumkaj-wide principles — they are canonical in
the root docs and are **not restated here** (edit them there, once):

- Local-first / offline-first / free forever locally; optional cloud
  can never block billing — vision §§6, 20–21.
- One Server (sole writer) with paired LAN Clients — vision §20;
  books concepts in [`BUSINESS_BOOKS.md`](../../../docs/BUSINESS_BOOKS.md).
- The service day is the owner's; `user_at` drives the day book —
  `BUSINESS_BOOKS.md` § Triple timestamps. Stamps stay year-first
  RFC3339 inside; Settings → Country & tax sets date order + 12h/24h
  appearance for bills, KOT, and chrome.
- Money as it actually moved (Actual / Applied / Rounded, split
  tenders, party credit as a core book) — vision §18,
  `BUSINESS_BOOKS.md` § Ground-truth settlement.
- India-first, global by country packs — vision §23; units and
  chained custom conversions — [`UNITS_AND_CONVERSIONS.md`](../../../docs/UNITS_AND_CONVERSIONS.md).
- Auditable history; owner-controlled retention/backup — vision
  §§18–19.

**Published data contract:** once Khaynjo is on Play / Windows Store /
AUR, every upgrade must open existing books, migrate forward safely, or
refuse with a clear message — never crash, never pin a newer schema
down, never delete client data to “fix” an upgrade. Rules, checklist,
and schema table: [`DATA_COMPAT.md`](DATA_COMPAT.md). Publish guides:
[`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md),
[`PUBLISH_WINDOWS_STORE.md`](PUBLISH_WINDOWS_STORE.md),
[`PUBLISH_AUR.md`](PUBLISH_AUR.md); release index [`RELEASE_1_0_0.md`](RELEASE_1_0_0.md).

Khaynjo-specific delta on top of those: India-first also means
**GST, UPI, and veg/non-veg marking** are first-class in the
restaurant face from day one.

## 3. What was copied from Moklanjo (do not reinvent)

Khaynjo's crate is a copy of `apps/moklanjo`, renamed. Already working
and covered by Moklanjo's hard-won fixes + tests:

| Area | Where |
|---|---|
| Local store, schema, backup/restore | `src/store.rs` |
| LAN server/client (sole writer, pairing, snapshot sync, manual refresh) | `src/net.rs`, `src/local_servers.rs` |
| Money, triple timestamps, Actual/Applied/Rounded | `src/domain.rs` |
| Country/fiscal packs, tax wording | `src/fiscal.rs` |
| Tables, kitchen stations, KOT (`New → Preparing → Ready → Completed`) | `src/domain.rs`, `src/store.rs` |
| Staff PIN / login, roles, permissions, audit | `src/store.rs`, `src/main.rs` |
| Makepad 2 shell, nav faces, locales | `src/main.rs`, `src/locale.rs` |
| Tables/KOT already in schema before Khaynjo existed | `tables_dining`, `kot_tickets`, `kitchen_stations` |

This copy is Khaynjo's own code now — change it freely for restaurants
without touching Moklanjo. When a future product needs the same logic,
it copies from whichever app fits best and diverges the same way:
never extract into shared code, and never create a Kumkaj core that
would make one app's change impact another.

## 4. Khaynjo-specific state today

- Locked product face: `khaynjo_restaurant` (`src/entity_template.rs`,
  `VenueMode::Restaurant`, Tax invoice / Cash memo lanes, no seed
  catalogue — the owner adds their own menu and parties).
- Fresh shops use the Restaurant venue (reload keeps it Restaurant): KOT creation on,
  tables T1..T24 plus Parcel P1..P24 seeded once (a floor the owner
  clears stays clear), kitchen stations empty until the owner adds them.
  Floor → ADD TABLES →
  **Remove these tables** takes them off by range or name (`T1-T24`,
  `P1-P24`); a table in use — guests seated or an open order — is kept
  and named (`remove_tables_named`).
- **The copied courier product has been removed, not hidden**
  (2026-10-22): no booking desk, AWB, zones/slabs, carriers,
  manifests, COD register, riders, or public tracking anywhere in
  Khaynjo code, UI, locale strings, or party roles. Parties are
  **Customer** (khata/AR) and **Supplier** (AP) — role labels on the
  one party UUID (identity by UUID, names as aliases:
  [`IDENTITY_AND_NAMES.md`](../../../docs/IDENTITY_AND_NAMES.md)).
  What remains from
  the copy is Khaynjo's own books/billing code from §3 — store, sync, money,
  fiscal packs, staff/roles, shell — copied from Moklanjo and now free
  to diverge; it is not shared with Moklanjo.
- Owner logo is in place (`assets/khaynjo-app-icon.png`); the full
  icon set and in-app marks are generated from it, and the shell
  theme is sampled from its colors (deep red `#9A0E10`, maroon
  `#69090C`, red-orange `#D64D21`, gold `#F69D2C`, warm cream
  `#F9F4F0` — `docs/DESIGN.md` § Color tokens — Khaynjo).
- The header shows only names the owner saved (2026-10-26): the
  restaurant's name and business name (both under Settings → Your brand;
  place name shows **Khaynjo** until one is saved; business name shows
  nothing until one is saved — the old "My business" placeholder is never
  shown) and who is signed in, name and role
  ("Rajdhani Foods · Owner (Owner)"). Nothing is written for the owner
  (`Store::saved_org_name`). A local server made without a name is labelled
  "Server af76697b" in the server list only — that label is never taken as
  the restaurant's name, and books that took it earlier read as unnamed
  (`is_generated_server_label`). The server list on DeviceSetup (several
  restaurants on one install, 2026-12-05) otherwise names each restaurant
  as its owner does: the listed name is refreshed from the books each time
  that restaurant is opened (`local_servers::open_server`,
  `Store::listing_name`).
- Image upload follows Moklanjo's idea, copied with the crate:
  menu-item/party photos are user-picked (or shelf) files re-encoded
  to WebP (`src/media.rs`), item/category photos capped at 768 px
  (`ITEM_PHOTO_EDGE`), with name-initials fallback
  (`src/menu_images.rs`). Lists never decode a full photo: they show
  a 192 px thumb made off the UI thread (`src/thumbs.rs`) and show
  initials until it lands.

## 4b. What restaurant people need — Khaynjo feature map (Oct 2026)

Learned from the best restaurant business systems in India and
globally, and from watching a real restaurant run its lunch and
dinner service. The vision doc (§§1–4, 6–18, 23–24, 30–33) is the
law; the field only supplies proven mechanics that serve the
people doing the work. Everything below is stated as what the
user needs — In / Later, in Khaynjo's own terms:

| User need | Khaynjo call | Where |
|---|---|---|
| 3-tap billing: tap item → qty → pay | **In (P1)** — the minimal sell path of vision §3 | Order desk |
| Order types Counter / Dine-in / Takeaway / Delivery | **In (P1)** | Desk segmented grid; `OrderType` |
| Table floor: tap table → order, table frees when its bill is paid | **Have** — areas/rooms (Add area e.g. AC, then tables into it), D1–D20 ranges; **grid of colour tiles** (base 280×178, scaled by area Columns / Fit screen). **Area tabs** (horizontal ChipStrip + ‹ ›) — one selected area at a time; **drag a tab to swap** (same as nav; saved as `ui_floor_area_order`); that tab’s body has its own **Columns** dropdown (per device, per area: *Fit screen* or ≥ 1) and its tables; rows wider than the screen **scroll sideways** (mouse/touch press-drag over tiles, gaps, and pads — short press stays a tap). **Columns↔tables whitespace** lives inside `area_scroll` top pad (`floor_area_body` spacing 0) so that strip pans with the Area — not a dead parent gap. Print / view / seat-or-free icons on each card; active table = stronger border. Drawn Grid↔Layout map **removed** | Floor screen; `floor_area_strip`, `floor_area_body`, `pointer_floor_area_drag`, `floor_columns_for_area`, `FloorTile`, `floor_scroll` |
| Frequent dishes as a menu group (like Bakery Cafe) | **Have 2026-10-27** — Frequent chip next to All items; config on that view (days + count; default 1 day / 24); empty state when no completed sales in the window | Menu window; `frequent_product_ids` |
| ₹0 menu prices and ₹0 bills (complimentary / owner wish) | **Have 2026-10-27** — allowed by default; Settings → Zero-value sales can require a price above ₹0 | `allow_zero_sales` meta; finalize / Take payment |
| Table cards that show elapsed time and running amount at a glance | **Have** — name, amount, status · minutes; long status wraps ≤2 lines then ellipsis; tall cards with clear bottom padding | `FloorTile`, Floor |
| Busy counter: many unpaid waits / interrupt mid-order | **Have + Drafts** — (1) **Floor / Parcel** slots when Floor is shown: punch → Send KOT, leave payment; tiles show status · minutes · amount. (2) **Counter Park / Drafts** — mid-order Park saves the cart as a **desk draft** (not books); **Drafts** nav shows dynamic cards; tap → resume; Discard or Take payment closes; not wiped by day close. Floor on/off does **not** gate Counter drafts — both surfaces may be on together. See [`CLIENT_TEMPLATES_AND_SETUP.md`](../../../docs/CLIENT_TEMPLATES_AND_SETUP.md) §3 | Floor / Parcel; Order desk Park; Drafts |
| Table states in colour, one shared truth on every device: Free → **Seated** → In kitchen → Food ready → Served → Bill printed → Free on pay | **Have** — Seated without order (2026-10-27); **`free_table` refuses while the open bill still has money** — record payment (or NC / ₹0 settle when Zero-value sales allows) first; empty Seated / Paid / ₹0 Bill-printed can free; ghost In-kitchen after pay fixed same day | Floor + `Store::free_table` |
| Waiters take orders at the table on their own devices | **In (P2)** — waiters are paired Clients; they occupy tables, add items, send KOTs and request billing. Settling money is rights-gated (Take payment Allowed/WithApproval on the staff record — waiter preset Denied) | LAN service, role gates |
| KOT prints itself the moment an order is sent — no one carries paper to the kitchen | **In (P2)** — the server prints on send; Settings → Printers: pool + ordered fallback route per kitchen station (empty = don't print); hardware stays on the Server device | LAN service, print settings |
| KOT carries the waiter's name, table, item notes — and never prices | **In (P1/P2)** | KOT record + Kitchen |
| Kitchen display with ticket states New → Preparing → Ready → Completed, no prices (vision §9) | **In (P1)** | Kitchen screen |
| Variation / add-on choices and per-item special notes at order time (extra cheese, less spicy…) | **Have 2026-10-27** — Petpooja-style groups: `Size*: Small=199, Large=399 \| Toppings+3: Cheese=40` (`*` = pick one required; `+` / `+N` = add-ons, optional max N); flat list still works; free-text note; Send KOT / pay blocked until required variations picked; day report **Options sold (sizes & toppings)**; choices frozen on `sale_lines.modifiers_json`. Separate-item sizes (`Half=120, Full=200`) remain | Menu Options; `ModifierGroup`; cart chips; day report |
| Hold an order and come back to it | **In (2026-10-23)** — the table's **running order** is the ticket on the Server (pending + sent lines). Punch before Send KOT writes **pending** `running_lines` (empty `kot_id`); Floor ↔ Order bounce and other devices reopen the same Server order. **Change table** opens the picked table's ticket only (previous table keeps its lines; use Move / merge to relocate). First **Choose a table** seats unsent punches. Floor can also mark **Seated** with no order yet (2026-10-27); a live order still starts on first punch / KOT | `store_running.rs` (`bump_pending_product` / `send_kot` promote), Floor → Order / `seat_table` |
| Settle with tender, amount handed over, change to return, and tip | **In (2026-10-23)** — Customer paid → Return to customer; tip recorded apart from sales | Order desk settle; `Store::record_settlement` |
| Part payment and Due (credit) as normal ways to finish a bill | **In (P1)** — Due lands on the customer's khata in Parties, never a side note | Pay mix; Parties |
| Customer quick-pick at billing (name/phone) so Due and history attach to the right person | **In (P1)** | Order desk customer panel |
| Split tenders (cash + UPI + card on one bill) | **In (P1)**; merge / move tables **In (2026-10-23)**; split one bill into two **In (2026-10-25)** | Pay mix; ticket Move / merge / Split bill |
| Devices always show whether everything is synced | **In (P2)** — one plain status line, on every device | Chrome; LAN service |
| Orders and kitchen keep working with no internet, all day | **In by design** — local-first; the shop server on LAN is the hub | §2, P2/P3 |
| KOT with station/category routing | **In (P1)** — `station_id` per menu item, tickets grouped per station | Send KOT, Kitchen |
| Day close the owner trusts: tender totals, credit given/collected, item sales, profit view | **In** via Khaynjo's own books; depth over report count | Day book, Reports |
| Recipe-level stock deduction, low-stock alerts | **In (2026-10-25)** — recipe; reorder; running-low. Expiry/batch alerts + PO + stock variance **In (2026-10-27)** on Inventory ops. Inventory **+ Stock** on an untracked item starts counting it (quantity 0, then the adjust) | `store_recipes.rs`, `store_ops.rs` (`AdjustStock`) |
| Drawn floor-plan editor (shapes, X/Y positions) | **Removed** — colour **grid** is the face (areas + waitlist + waiter filter **Have**; coursing hold/fire **Have** on Kitchen/Order). Books still store `layout_x/y/w/h` for templates and older data | Floor grid; `store_ops` |
| Kitchen expediting: all-day item counts, fire/hold courses | **Have** — all-day counts; Hold on an unsent line keeps it off Send and, with no course yet, puts it on course 1 so **Fire course** sends it; an explicit course stays; expo `/expo`; allergens on KOT; ageing + recall | Kitchen; Order desk; `set_line_held`, `send_kot_filtered`, `fire_course` |
| Order desk: pick kitchen stations for unsent dishes + print order | **Have** — **Kitchen** multi-check dropdown (`StationCheckList`); drawn ☐/☑; ↑↓ reorder print priority among stations; tap applies / Don't use | Order ticket; `kot_station_*`, `kot_station_priority` |
| Recover a missed kitchen slip after several Sends (include/exclude dishes) | **Have 2026-11-02** — on each **sent** line: **In print** / **Skip**; **Print selected again** builds recovery slips (REPRINT header, no prices, by station) for included dishes only — not a new Send; Reprint right; shop device (Clients directed to the counter). Hold remains for **unsent** only | `reprint_skip`; `reprint_open_kots`; Order desk |
| Online delivery channels (aggregators) with payout reconciliation | **Partial** — **Have 2026-10-29** Local drop-file UX (`backups/import_aggregator_orders.json` → Settings → Schemes & sales); Net poll stub off by default; live SaaS **Skipped** (Cloud). Never gates counter | `store_ops` connectors |
| Guests ordering from a QR at the table | **Have** on Server Wi‑Fi (`GET /t/{table}`); guests on mobile data **Skipped** until Cloud | `net.rs` public LAN |
| The shop's own language, all day, on every screen | **In** — static UI fully translated in the full catalogue (115+ languages, 110 packs) incl. Arabic/Urdu RTL alignment (vision §23; `docs/WEBSITES.md`) | `locale.rs` |
| Owner controls what non-owners **see** (screens, money, reports), not only what they may **do** | **Done 2026-10-27** — Team Floor/Kitchen chips; nav gates `can_access_*` (Books/Buy/DayClose/Reports for money). **2026-11-04:** job-first Team hire; Settings shell always for signed-in (**My PIN**); hire/edit only `can_manage_team`; own PIN on Client via LAN `/staff_pin`. **Person-driven Client:** Inventory/Branches/Team/shop Settings follow person caps on an extra till too; shop writes use `POST /books` (`BooksOp`); host-only remain pairing/firewall/extra tills/autostart/local backup path+restore | Team; [`KHAYNJO_CLIENTS_REQUIREMENTS.md`](KHAYNJO_CLIENTS_REQUIREMENTS.md) §A; `docs/DEV.md` § Staff rights / LAN |
| Shop-narrowed pick-lists (units first; same pattern for areas, stations, tax rates, …) | **Done 2026-10-27** — units + areas/stations/tax On/Off in Settings; suggest lists filter | Settings; [`KHAYNJO_CLIENTS_REQUIREMENTS.md`](KHAYNJO_CLIENTS_REQUIREMENTS.md) §B |
| Mark a table **Occupied** when guests sit, before any dish is punched | **Done 2026-10-27** — `FloorState::Seated` + seat/free without order | Floor; [`KHAYNJO_CLIENTS_REQUIREMENTS.md`](KHAYNJO_CLIENTS_REQUIREMENTS.md) §C |
| Emergency unlock PIN if forced to open the till | **Done 2026-10-27** — **Offline cloudless LAN only.** Owner sets optional PIN on Team (ℹ tip); unlock runs the same full clear as Settings → Backup → **Clear history now** / day-close retention (`purge_trading_history_keep_setup`): all trading history gone, stock/loyalty/wallet/till back to zero defaults; schema/config/menu/prices/parties/tables/staff stay; opens as Owner looking normal — does not delete the shop server. Distinct from Settings → Backup uninstall wipe (which can also clear shop setup). Owner may set/clear it from a Client till (`BooksOp` → Server) | Team; `try_duress_unlock` |
| Order desk: Counter payment docked under scrolling cart lines (no Counter/Items chips) | **In (2026-10-27)** | Order desk `pos_ticket` / `counter_dock` |

Sanitized client tracker (must remain covered):
[`KHAYNJO_CLIENTS_REQUIREMENTS.md`](KHAYNJO_CLIENTS_REQUIREMENTS.md).
Competitor comparison (offline tags): [`RESTAURANT_RESEARCH.md`](RESTAURANT_RESEARCH.md).
LAN pilot readiness (both apps): [`PRODUCTION_STATE_FOR_OFFLINE_USAGE.md`](../../../docs/PRODUCTION_STATE_FOR_OFFLINE_USAGE.md).

## 4d. Petpooja parity — no cloud, more control (client, 2026-10-23)

A restaurant client runs Petpooja and wants its useful daily mechanics
with **no cloud at all** — learned from, done better, designed for
Khaynjo's users (vision §24), not cloned. Evidence: Petpooja deep-dive
[`RESTAURANT_MARKET_RESEARCH.md`](RESTAURANT_MARKET_RESEARCH.md); wider
market comparison [`RESTAURANT_RESEARCH.md`](RESTAURANT_RESEARCH.md).
Owner-control asks beyond Petpooja parity (staff visibility, units
pick-lists, occupy-without-order):
[`KHAYNJO_CLIENTS_REQUIREMENTS.md`](KHAYNJO_CLIENTS_REQUIREMENTS.md).
Kumkaj-wide rules this rests on (not restated): branch = separate
restaurant (vision §5), rights with approval + reason (vision §17),
cancel-not-delete and explicit zero-charge (vision §18), open orders
and shift cash (`BUSINESS_BOOKS.md`), finding the server without the
internet (vision §20).

| Petpooja mechanic | Khaynjo | Where |
|---|---|---|
| KOT → more KOTs → Print bill → Settle & Save | **Done** — running order per table; only new lines go on the next KOT; finalize never re-fires sent lines. **2026-11-07:** once every dish has reached the kitchen and the bill is not out, **Print bill** sits right under Send KOT (no need to open Table actions); a reprint stays in Table actions (Reprint right). **2026-11-15 (owner):** an order with no table (Counter, Takeaway, Delivery) takes the same step — Print bill under Send KOT once every dish reached the kitchen, the same bill with the order type where the table goes, printing again needs the Reprint right (it has no Table actions, so the same button prints again), new dishes sent clear it; a Client's counter bill prints at the shop device (`RunningAction::PrintCounterBill`) | `store_running.rs` (`send_kot`, `print_running_bill`, `print_counter_bill`), `write_sale`; Order desk `print_bill_quick`; test `a_counter_order_prints_its_bill_like_a_table` |
| KOT per station / category printer | **Done** — one ticket per station, numbered per day (`KOT No`), with who sent it. **2026-11-07:** Send KOT says where it went in the staff's language — "KOT sent to Hot kitchen — printing", or in red "…but NOT printed: *why*. Tell the kitchen, then fix the printer and print it again." The snack colour is set in code, not read off English words, so a Gujarati or Hindi failure is still red; a waiter's tablet says the shop device prints it | `send_kot`, `format_kot_text`, `kot_sent_status` |
| Table colours Blank / Running / Printed / Paid | **Done, redesigned 2026-10-23; clarified 2026-10-27; grid chrome 2026-11-01** — colour tiles by area (no Layout toggle). Visit colour: Free → **Seated** (no order) → In kitchen → Food ready → **Served** → Bill printed → Free on **payment** (or Free when bill is ₹0). Accidental Print bill → **Undo bill**. Icons on the card (seat / free / print / view); focus = border. **Bugfix 2026-10-27:** pay/free completes leftover open KOTs for *this* seating. Summary + colour key; refresh every 8 s. Floor **View bill** uses `ReportText` (same lines as print) | `FloorState`, `FloorTile`, Floor; `complete_open_kots_for_table` |
| Kitchen display on a tablet | **Done** — ticket Start/Ready/Done from a paired tablet reaches the Server (it used to change only the tablet's cache); **2026-10-27** ageing colours + Recall | Kitchen; `/kot_advance`, `/kot_recall` |
| Bill & KOT format + UPI QR | **Done** — header / FSSAI / footer; **2026-10-27** UPI VPA + counter QR for the bill amount; **Have 2026-10-29** print brand kit (stamp + static payment QR images on bill faces / LAN `/display`; dynamic amount UPI QR still used when no payment-QR image) | Settings → Bill & KOT format; Order desk Show UPI QR |
| Areas (AC / Garden / Parcel) | **Done** — area per table, headings on the floor, range add `D1-D20` | Floor, `add_tables_range` |
| Move KOT / items, move table, merge tables | **Done** — same order id moves; minutes travel with the guests | ticket Move / merge; `move_*`, `merge_tables` |
| KOT cancellation with reason, prep status, approver | **Done** — line kept as cancelled, partial qty, cooked = wastage; kitchen gets a cancel-kind slip (banner / `[CANCELLED]` prefix / strike from Bill & KOT kind chrome). **Print all cancelled** on the Order ticket prints one cancel slip per kitchen with every cancelled dish on the open order (keeps per-item cancel) | ticket Cancel; `cancel_running_line`; `print_cancelled_kots` |
| KOT kind chrome (banner, item prefix, strike) | **Done** — Settings → Bill & KOT → kind chips: editable banner, item-name prefix, strike-on/off; product defaults match common kitchen slips (Cancelled: `PARTIALLY SHIFTED/CANCELLED` + `[CANCELLED]` + strike; Modified: `MODIFIED/UPDATED KOT` + `[NEW]`) | `KotKindStyles`; `print_share` render + raster strike |
| NC (No Charge / complimentary) items | **Done** — dish stays on the bill at ₹0 with original value kept for reports; reason + approver; owner may also settle a whole bill at ₹0 when Zero-value sales allows | ticket NC; `set_running_line_complimentary`; `allow_zero_sales` |
| User rights matrix with "with password" | **Done** — per person: Take payment, Cancel sent item, NC, Move/merge, Print again (selective KOT recovery + bill reprint) → Allowed / With approval (manager PIN) / Not allowed; enforced on the Server | Team → Rights; `Store::check_right` |
| Captain can't settle | **Done** — Waiter preset: Take payment = Not allowed | `StaffRights::for_role` |
| Captain app on a tablet, LAN | **Done** — Send KOT from a paired tablet reaches the Server (it used to stay in the tablet's cache); table actions go over `/running`; refusals come back in words. **2026-11-07:** the Server prints a tablet's KOT / cancel slip / fired course / bill only after the books commit, waits up to 5 s for the printer, and the tablet's status says what did not print (`print_problem`) — see [`docs/PRINTER.md`](../../../docs/PRINTER.md) § Paper for a waiter's device | `net.rs` (`AfterWrite`, `ConfirmPaper`) |
| Find Server IP | **Done** — UDP broadcast + /24 scan fallback, lists restaurant names | Connect → Find the shop's server |
| What a restaurant buys | **Done 2026-10-24** — every item has a kind: **dish** (cooked and sold; never bought), **bought & resold** (bottled drinks; on the menu and in stock), **raw material** (rice, paneer, oil, gas; bought and used up; never on the menu or order desk). Buy and Inventory offer raw materials and resold goods only; a new name on Buy (or + Stock) becomes a raw material with its unit. Menu form: "Dish we make / Bought & resold" | `Product::kind`, `stock_items`, `stock_item_or_new` |
| Expense paid several ways | **Done** — one row per way (Cash / UPI / Card / Bank + amount), "+ Add another way", one blank amount takes the rest, live "Entered ₹300 of ₹500 · ₹200 left"; expenses are logged on Buy only (Reports only reports) | `PayPart`, `settle_pay_parts`, `PartsList` |
| Type or pick, everywhere | **Done** — every field that names something the shop has (table, area, station, unit, tax rate, dish group, stock item, supplier, party, staff, branch, country) opens a list on a tap and narrows as you type; an outside press, a pick, Back or leaving the screen closes it (mouse or finger, `docs/DEV.md` § Dropdowns); filled fields keep a small label | `suggest.rs`, `SuggestList`, `popup.rs`, Makepad patch `text_input_float_caption` |
| Reports on screen | **Done** — day close, books, settings summaries render as headings + label/value rows in a card, never one run-on paragraph. **2026-10-26:** every list that was still one paragraph is a card too — Units (by family, smallest first, then conversions), printers and where things print, printers found, audit, a sale's history, open bills, bank reconciliation, notes & attachments, a party's recent ledger, shift handover, the country pack being browsed, a tablet's waiting queue and servers found; run-on figure lines ("Cash ₹120 · UPI ₹0") split into rows. Right-to-left languages mirror the card (label right, value left) | `ReportText` (`set_text` → `parse_report`; lists built in code → `set_rows`) |
| Import the complete menu template | **Done 2026-10-24** — every catalogue folder becomes a category (with its photo) and every dish a menu item in it (price ₹0 for the owner to set; photo materialised into `item_images` as `custom:…` so Clients can sync). On Menu only ("Import complete template", with a confirm) — **not** first-run setup. Dishes the shop already has (same name) are kept; importing twice adds nothing. Big menus stay fast: the menu window's dish grid and the Menu list draw only the rows on screen; the Menu list has "Find in your menu". **2026-11-02:** desktop packages (Windows MSI / portable, Linux) ship `assets/items` — cards were missing on Windows when packaging omitted the shelf | `Store::import_catalogue`, `menu_images::shelf_key`, `MENU_LIST_MAX_HEIGHT`, `copy_app_menu_assets_if_present` |
| Item templates on Menu | **Done 2026-11-01; mirrors onboarding 2026-11-13; one public list 2026-11-18** — Menu → **Item templates** (ℹ) is the onboarding **Shop templates** pattern at menu-items level: **TEMPLATES** (ℹ = what the selected pack holds) with chips from the public catalogue → **Import selected**. The shelf chip is **Khaynjo Items Template**; an authored pack such as Rajdhani shows as "**Rajdhani Template**" once it is listed. Busy: progress line + **Cancel**. Menu imports add **menu items only** (`apply_app_template_pack(.., false)` — the pack's owner, staff, pay methods and hidden sections stay out even though its `shop_defaults.json` is there); the app stays on Menu. Naming: app level = "{name} **App** Template" (onboarding), menu level = "{name} Template" (`template_client_name` strips the published title's level words). The demo folders under `assets/templates/` are not offered. | `paint_menu_public_card`, `CatalogueFetchKind::DownloadPublic`, `Store::apply_app_template_pack` |
| Rajdhani App Template | **Done 2026-11-04; extended 2026-11-05; till chrome 2026-11-10** — DeviceSetup after first Server create, before Owner PIN. Apply = menu + **shop name "Rajdhani Non-Veg Caterers" and its logo** (`shop_defaults.json` `shop_name`, `logo_base64` — 2026-11-14; shown on the Owner PIN screen, and on Set up Khaynjo in the name field and beside Choose logo, where the Owner can replace either) + Owner **Jahir** (`jahir`) + Admin **Atif** (`atif`) + Waiter **Nawaz** (`nawaz`) — **no PINs in the pack since 2026-11-14**: the Owner gives each a first PIN in Team (`set_first_staff_pin`) + tax rates off + **no GST/tax labels on the order desk** (`show_tax_chrome=0`) + **no Tax invoice chip** (`show_tax_invoice=0`, Cash memo only) + **Cash-only pay chips** (`pay_methods=cash`) + cash-memo + `until_day_close` + history retention off + FOH sidebar hide + Today strip off + compact KOT; Owner re-enables tax labels / Tax invoice / UPI·Card·Credit·Split in Settings → Country & tax (features stay). **Since 2026-11-14 tax labels and Tax invoice are off by default for every shop** (owner), and every Client mirrors the shop's till chrome, pay chips and sidebar (`store::SHOP_PREF_KEYS`, DEV.md § LAN) — a tablet used to show them all. Skip → PIN without marking done (unfinished shops re-offer). Meta `rajdhani_app_template_done` only after Apply. Menu-only re-import: Menu → Item templates → the Rajdhani chip (menu items only), once the pack is on the public list | `apply_app_template_pack`, `MenuImportKind::AppTemplate` |
| Settings shop template re-import | **Done 2026-11-20** — Settings → Brand → **Shop templates** (Owner, shop device): public app-template chips + **Import selected** + **Import from this device** (`template.json` folder). **Continue/Cancel** wipes trading data then applies shop settings (`wipe_trading_data_keep_structure` + `apply_app_template_pack(.., true)`). DeviceSetup offer stays no-wipe (public, this-device, Skip). Menu → Item templates unchanged (items-only, lighter confirm). Cloud catalogue login/download = later (`docs/CLIENT_TEMPLATES_AND_SETUP.md` §4a) | `paint_settings_app_templates`, `AppTemplateImportPending` |
| Export template (a client's setup as a pack) | **Core done 2026-11-14; the client-side Export button / how the file reaches us is still open (owner)** — `Store::export_app_template` writes the shop as a format-2 pack (menu with every item field, stations, tax rates, units, areas, tables, schemes, team without PINs, settings, bill / KOT faces, print layouts, logo, QR, stamp); `apply_app_template_pack` applies it on a new device; we run `kumkaj-khaynjo --export-template` / `--check-template` and `publish-catalogue.sh --public=<folder>`. Guard: export → apply → export gives identical files. PIN-less people get a first PIN from the Owner in Team (*Starting PIN*). Saving a KOT face now marks the old one-shot KOT upgrades done (an imported face with its title shown was reset to the compact default) | `store_template.rs`, `template_cli.rs`, CATALOGUE_URLS.md "Export template" |
| Team: rename + copy setup | **Done 2026-11-04** — Owner renames display name (id stays). Hire: optional copy role/title/rights from an existing person (new id + name + PIN). Edit: copy another person's setup onto the selected staff (name/PIN/id unchanged). Owner role cannot be created or overwritten this way | `rename_staff`, `apply_staff_config`, Team copy fields |
| Favorites screen | **Removed 2026-10-24** — duplicated the order desk and confused staff | — |
| Order screen: the menu in its own window (owner's request, 2026-10-25) | **Done** — one **+ Add dishes** button opens a window over the order: search (name, alias / short code, dish group; a short code typed exactly comes first, then every name match, then alias / group-only matches — owner 2026-11-14, `menu_images::name_then_alias_rank`; the results page must never hide while searching, `searching_never_hides_the_results_page`), the category tabs (All items + the shop's categories, ‹ › when they overflow) and the dishes as cards, as many per row as fit and **never fewer than two**. **Card (redesigned 2026-10-27):** the dish's photo fills the whole card (cut to the card's shape off the UI thread, `thumbs::ThumbKind::Card`); with no photo, a red card with the initials on a frosted plate. A dark wash at the foot carries the name (up to 2 lines) and the price, always on the same line on every card. A tap anywhere on the card adds one; once the dish is on the order a **− n +** pill shows at the top and the card gets a gold edge (− never takes back what the kitchen already has — that stays a reasoned cancel on the ticket). Sold out: dimmed, "Unavailable" in place of the price, taps add nothing. Rows sit 14 px apart. The window stays open for the next dish and says "On this order: 3 dishes · ₹180" under its title. Typing looks through every category (a tab tapped afterwards narrows the results); Done, Escape, Back or a tap outside closes it and the next opening starts fresh. What is on the order shows only on the ticket (the separate "On this order" tiles were removed: they repeated the ticket) | `menu_modal`, `ProductList`, `visible_products`, `open_menu_window` |
| Billing screen: Dine In / Delivery / Take Away tabs, table button, category list, item tiles | **Done, redesigned 2026-10-23/24** (menu grid moved into the menu window above, 2026-10-25) — one page with one scroll (2026-10-24: two separately scrolling panes were rejected) — menu on top (search, category tabs with ‹ › chevrons, the first 3 rows of tiles + "Show all N dishes"), the order under it (lines + Send KOT left, bill + one-tap payment right). One segmented row Dine-in · Takeaway · Delivery · Counter. **Dine-in with no table opens the floor in "pick a table for this order · N items" mode**; a tap seats the order there with what was already punched and comes back (Back to order leaves it unseated). The ticket's table is a button: "Choose a table" / "D3 · Change table". Category chips (All + the shop's categories in use) above the grid; tiles are the button (tap = +1; since 2026-10-27 photo cards with a − n + pill, see the row above); as many across as fit (min 124 px). The ticket gets 1 : 1.25 of the width (a real bill pane). An empty ticket shows only its hint — no ₹0 totals, pay fields or Clear | `ProductCard`, `ProductList`, `pick_table_for_order`, Floor `floor_pick_bar` |
| Order ticket that stays readable on a busy table | **Done, redesigned 2026-10-23; cart scroll 2026-11-01; selective KOT recovery 2026-11-02; live reload 2026-12-18** — one compact row per dish: name · amount, then "2 × ₹250 · … · → station" with − qty + on lines not yet sent. Tap a row to open price, applied total, add-ons, note and Cancel / NC / Move (one row open at a time). **Hold** on unsent = skip next Send KOT; Fire course then sends those held lines. A note or options still being typed stay across a reload (`keep_ticket_writing`). The extra till reloads the open table on every shop change; the shop device reloads the open Order ticket when another device writes (`BOOKS_CHANGED`). **In print / Skip** on sent = include/exclude for recovery paper (not a new Send). **Print selected again** (Reprint right) prints only included dishes, one slip per kitchen, marked REPRINT — shop device only. **Kitchen** station multi-check + ↑↓; Send KOT auto-print unchanged. Cart **expand-to-content** | `CartRow`, `CartList`, `reprint_skip`, `StationCheckList`, Order desk |
| Settle: customer paid, return, tip | **Done** | Order desk |
| Search by name / short code | **Done** — aliases double as short codes | Order desk search |
| Bill & KOT format: header, GSTIN, FSSAI, footer | **Done** | Settings → Bill & KOT format |
| Day end: cancellations, NC, tips | **Done** on the day close text | `day_close_summary` |
| Branches | **Several restaurants on one install — owner decision 2026-12-05** (replaces the 2026-11-04 one-Server-per-install rule). Every restaurant is its own local Server with its own books — menu, prices, tables, staff, Owner PIN, printers, backups; nothing is shared and in-book branch switching stays hidden. Server Mode: none → create the first; one → open it; several → the server list (**Open** / **Remove** / **Create new server**). One restaurant is open at a time and only it answers on the LAN. A device (or OS user) per restaurant still works, and two restaurants trading at the same hour need two. Remove needs that restaurant's Owner PIN. Owner wipe: Settings → Backup (records / shop setup / screen prefs) acts on the open restaurant only; **Back up now** and the automatic backups sit beside its books | vision §5; `local_servers.rs`, `uninstall_wipe::run_for_books`; [`DEV.md`](../../../docs/DEV.md) § Branches |
| Sizes (Half/Full) | **Done — each size is an item of its own** (decided 2026-10-23): own UUID, price, photo, station, tax, stock, sold-out, area prices and short code, because each is sold, cooked, cancelled and reported on its own. Quick entry "Half=120, Full=200" on the item form creates "Paneer Tikka (Half)" / "(Full)" with the form's shared settings (not its area prices or short codes, which belong to one size); an optional **dish group** label ("Paneer Tikka") finds and totals them together — a label, never identity. Combos / BOGO / fixed combo **Done 2026-10-27** (components expand on Send KOT; combo price only) | Menu form; `Store::add_variant_items`, `Product::group_name`; day report "By dish group"; Settings → Schemes; `seat_fixed_combo` |
| Area-wise prices (AC dearer) | **Done** — "AC=220, Parcel=210" on the item; a table in that area bills that price, others the item price; the grid shows the open table's price | Menu form; `Product::price_in_area` |
| Menu timings / happy hour | **Done 2026-10-27** — windows on the item (`Mon-Fri 07:00-11:00`, `HappyHour 17:00-19:00=150`); desk uses `price_now` / hides outside visibility windows | Menu form; `Product::schedule_json` |
| Customer UPI QR | **Done 2026-10-27** — counter modal + LAN `GET /display` (order lines, total, UPI QR data-URI when paying) | Order desk; `upi_qr`; `display_order_html` |
| KDS timers + recall | **Done 2026-10-27** — age colours from station target mins; Recall on Recently done; LAN `/kot_recall`. **2026-11-07:** the whole ticket card is the tap target, same as its Start / Ready / Done button; a tap moves a ticket only from the state it showed (`/kot_advance` carries `from`): a second tap on a slow Wi‑Fi tablet, or a list re-sorted under the finger, never skips Preparing. A drag to scroll is not a tap | Kitchen; `kot_age_band`, `Store::recall_kot`, `Store::advance_kot_from` |
| Discount with reason / right | **Done** — bill discount 10 % or ₹50, reason required, its own right (cashier: with approval; waiter: not allowed), PIN checked on the Server at payment; spread over lines so tax is on what is charged; on the receipt and the day report. Coupons later | Ticket → Discount; `BillDiscount` |
| Opening float + shift handover slip | **Done** — opening cash per day; shift close counts the drawer against float + cash taken + cash tips − cash paid out, names short/over, prints the slip, starts the next shift; day close expects the float too | Day close; `store_service.rs` |
| Business day: keep going past midnight **or** cut at calendar 12:00 am | **Done** — default **Until Day close**; Owner picks **Calendar midnight** on Day close. Same on every Kumkaj app | Day close chips; `business_day`; [`BUSINESS_BOOKS.md`](../../../docs/BUSINESS_BOOKS.md) § Business day |
| Item-wise / staff-wise / hourly reports | **Done** on the day close: by staff, by order type, by hour, top items, discounts (plus cancellations, NC, tips) | `restaurant_day_report_text` |
| Split one bill into two | **Done 2026-10-25** — item pick split; **2026-10-27** Split evenly / by seat → companion bills | `split_running_lines`, `split_evenly`, `split_by_seat` |
| Delivery boy assignment, reservations, KDS all-day counts | **Done 2026-10-25** — Delivery by; Floor **Reservations**; Kitchen all-day counts. **2026-10-27** waitlist, token `/tokens`, expo `/expo`, kiosk `/kiosk`, QR `/t/{table}`, Share WhatsApp | `sale_delivery`, `reservations`, `store_ops`, `net` public LAN |
| Aggregators, SMS/WhatsApp campaigns, live multi-outlet Cloud | Aggregators / live multi-outlet **Skipped** (true Cloud). CRM queue + WhatsApp share **Have**. SMS **delivery** Planned (local SIM/modem + Cloud gateway) — [`SMS_MESSAGING.md`](../../../docs/SMS_MESSAGING.md); never gate counter | `notify`, connectors |

## 4c. Languages & RTL

Khaynjo’s static UI — every label, heading, button, placeholder,
hint, and the setup / lock / onboarding screens — ships fully
translated in the full catalogue (**115+ languages**, 110 packs;
list and doctrine: `docs/WEBSITES.md` § Language catalogue). The
dictionary is Khaynjo’s own copy (`src/locale.rs` +
`translations/<code>.tsv`). The
`every_catalogue_language_translates_every_key` test fails if any
key is missing from a pack, so new labels land with all
translations. First launch follows the device language; afterwards
the saved per-device choice wins
(`local_servers::{load,save}_app_language`). Guest- and owner-typed
names are never translated. Arabic and Urdu run right-to-left:
Makepad shapes and bidi-orders the script, and
`apply_text_alignment` in `main.rs` right-aligns static text and
input fields (vendor patch: `TextFlow::paragraph_align_x`,
`TextInput::label_align`); the window layout itself is not mirrored.

## 5. Build plan

1. **Phase 0 — Foundations (done).** Copied crate, Khaynjo identity
   (ids, labels, env), locked restaurant template, Restaurant venue,
   `khaynjo.sqlite3`, `cargo khaynjo-dev`, workspace wiring.
   Verified: `cargo test -p kumkaj-khaynjo` green.
2. **Phase 1 — Order, Floor, Kitchen, Bill (done, 2026-10-22).**
   The copied courier face is deleted and the restaurant face
   stands in its place: Order desk (order-type chips, menu grid,
   Actual/Applied/Rounded, pay / credit / split tenders, bill
   number on receipt), Floor (tap table → Order, occupied/free,
   table frees on **payment**), Kitchen (station-grouped KOTs,
   New → Preparing → Ready → Done, no prices), Menu (items with
   category + kitchen station). Later deepened: allergens/veg marks,
   per-line notes/variants, running-order additions on an occupied
   table (§4d / research §8).
3. **Phase 2 — Floor & kitchen, the service day.** Colour table grid
   (areas, visit colours incl. **Payment pending**, elapsed time,
   running amount; large responsive tiles), tap table → order → Send KOT → additions →
   bill → payment recorded at the counter → table released;
   station routing; **KOT auto-prints at the server on send**
   (printer per station; printing can follow the device that owns
   the printer); kitchen (KDS) list without prices; settle with
   change-return and tip.
   *First cut done 2026-10-22:* `TableStatus::PaymentPending`,
   running total + elapsed time on floor cards, bill request on the
   card (today: **Print bill** / View bill; waiter clients use
   `POST /table_billing`), release gated on payment in
   `Store::free_table`, KOT auto-print on send (host counter +
   server-side for client KOTs; Settings → Kitchen printing
   toggle). Test: `table_payment_pending_releases_only_after_payment`.
   *Running orders + Petpooja parity done 2026-10-23* (§4d): the
   table keeps its order between KOTs, print bill → 🟢, settle with
   change and tip, cancel/NC with reason and approver, move/merge,
   areas and ranges, rights matrix, tablet KOTs reach the Server,
   find-server. Tests: `store_running.rs` (9), `net.rs` (2),
   `floor_tests` (2).
   *Menu catalogue done 2026-10-22:* Item and category identity is
   the **UUID, never the name** — two dishes (or categories) may
   share a name and stay fully independent (price, photo,
   availability, category). *Item picker (2026-10-23):* the item
   form's name field is a search-as-you-type picker over the
   shipped photo shelf (`assets/items/<folder>/<dish>.webp`, 25
   folders, 1459 dishes) and the owner's own menu. It opens the
   moment the field is focused — empty, it browses the whole shelf,
   so an owner who would rather not type (or not type in English)
   just picks; "Pick from our items" toggles it, Escape closes it.
   **Add item / Save sits at the end of the form**, after every
   field and the photo. Rows, in order: the
   typed text itself ("Use this as your own item name" — a custom
   name is always one tap), items already on the menu (name or
   alias match → opens that item to edit, so nothing is duplicated
   by accident), then shelf dishes ranked exact → prefix → word →
   substring → all-words, plus whole shelf folders whose name
   matches (`menu_images::{match_rank, search_shelf}`). Tapping a
   dish copies name + photo **into the form** (nothing is written
   yet) and never sets a price. *Category (2026-10-23):* the dish's
   shelf folder is **suggested, editable** in the Category field — the
   owner's own category of that name when one exists (linked by
   UUID), else the folder's name, created on save with one of the
   folder's dish photos as its photo (only if the category has none).
   A category the owner typed is never replaced by a later pick;
   opening a menu item fills its own category. The Category field has
   the same picker as the name: a tap on the field opens it (blank =
   all), search as you type; rows = the typed text as a new category, the owner's
   categories (photo or initials), then shelf folders as suggestions
   (`CategoryPick`, `menu_images::shelf_folders`,
   `Store::set_category_photo_if_missing`).
   Keeping your own name drops a photo that came from a previously
   picked dish, but keeps one the owner picked from their files.
   **₹0 is a valid price** (blank = ₹0): complimentary items and
   dishes priced at the counter by their `@`. Menu form, onboarding
   and till agree — only a negative price is refused
   (`domain::menu_price_error`); a ₹0 line bills, and ₹0 bills are allowed
   by default (`allow_zero_sales`).    The shelf itself is **bundled,
   read-only art**: the app never writes, moves or deletes it, so
   a dish can always be found and added again.
   *Client menu templates (2026-11-01; public catalogue list 2026-11-18):*
   separate from the big shelf — concrete restaurant menus published on the
   public catalogue (Rajdhani today). On Menu they import as **items only**
   via Item templates → that pack's chip; the demo folders in
   `assets/templates/` are for local experiments only.
   Prefer `shelf:folder/dish.webp` for photos; optional `images/*.webp`
   only when the shelf has no match. Add another client by dropping a
   new folder — see [`assets/templates/README.md`](../assets/templates/README.md).
   *Rajdhani App Template (2026-11-04):* one-shot DeviceSetup offer after
   create server (before Owner PIN); v1 applies the same menu import.
   **Remove is an archive, not a delete** — the Menu screen's
   "Removed items" section lists what was taken off the menu with
   **Restore**, which puts the item back exactly as it was (price,
   photo, category, station) whether it came from the app's shelf
   or was typed by the owner (`Store::restore_product`, audit
   `menu.restore`). "Your categories" lists the owner's
   categories by UUID with a per-category photo; **Use** carries
   the category UUID into the item form (retyping the field
   falls back to find-or-create by name as a typing
   convenience). No photo → initials placeholder (one word:
   first two letters; two+ words: first letters of the first
   two words) for items and categories alike.
4. **Phase 3 — LAN service.** Role setup/pairing on restaurant
   screens (waiter Clients occupy/order/request-billing; counter
   settles and releases), plain sync status on every device,
   offline-then-resync; proven on one server + two clients with
   no duplicate tickets or bills.
   *Done in code 2026-10-24* (design and rules: `docs/DEV.md` § LAN
   Client / Server): tablets keep taking orders through a Wi‑Fi drop
   and send each KOT / payment once ("Offline · N waiting" in the
   header), never freeze waiting on the network, sign in with PINs the
   Server checks, can be forgotten by the owner; the Server stays
   awake, can start with the computer (`--serve`, Windows/Linux), backs
   up daily and opens its firewall from Settings (Windows, Linux
   firewalld/ufw). Any supported device is either role — Windows, Linux
   or Android, in any mix (`docs/LAN_QUICK_START.md` §5 lists what
   differs). Packages: Windows MSI (`apps/khaynjo/scripts/msi.sh`), Linux
   (`package-linux.sh`), Android APK (`package-android.sh`). Two devices
   + the counter writing at the same moment lose and double nothing
   (`two_tablets_and_the_counter_writing_at_once_lose_and_double_nothing`).
   *2026-10-26:* per-device printers (Settings → Printers on this device:
   system printer by name or a network ESC/POS printer by address, test
   page), print failures shown on screen, device clock checked against
   the Server, Android saves backup copies through the system dialog and
   restores from Downloads/USB; two devices of different supported platforms
   served a third device end to end on the emulator (pair, PIN on the Server,
   names synced).
   *2026-11-03:* Kitchen printing & printers UX — Find **auto-saves** every
   discovery (no pool Add/Remove); Places = InfoHelp + place dropdown +
   format chips + assign chips; **drag** to reorder, **tap** to remove.
   Settings “Not Responding” on place tap = `app_state` deadlock in
   `set_status` (DEV.md bug **7a**), not wrap/Fill.
   *2026-11-07:* Print model — **Printer** = OS device (Settings → Printers,
   Find). **Bill & KOT format** owns content width, portrait/landscape,
   how the job is sent (OS document / ESC/POS; Raw removed 2026-11-15), type
   size, and which printers print the bill or each kitchen. See
   [`PRINTER.md`](../../../docs/PRINTER.md).
   *2026-11-15:* the Bill and KOT tabs are one list of lines in print order,
   the open line edited where it sits, preview beside it on wide screens,
   every row responsive (PRINTER.md § How the Bill and KOT tabs are laid
   out, lesson 20). The Bill tab has a **Logo** line (picture, Width /
   Height px with blank following the picture, Solid / Shaded greys, blank
   space or none without a picture — PRINTER.md § Logo).
   *2026-11-03:* Device setup and Floor accordions keep ℹ **beside** the
   title; a Fill `_ext` sibling makes the rest of the card toggle too
   (DEV.md bug **7c**). Same generous-hit idea for checklist rows; sidebar
   pill switches stay an exception so drag-reorder still works.
   *2026-10-27:* research Local/LAN catch-up **done** — see
   [`RESTAURANT_RESEARCH.md`](RESTAURANT_RESEARCH.md) §8 (Cloud/Net/owner
   items only in “Still left”).
   *Still to do:* the same run on real hardware, on the devices the shop
   actually has — see §6.
   *Unpriced dishes (2026-10-24):* the template imports dishes at no
   price; Menu says "N dishes on your menu have no price yet" with
   "Show only dishes without a price", and the order desk says so when
   such a dish is tapped.
5. **Phase 4 — Books depth.** Purchases, expenses, stock, party
   ledgers, reports, day close on restaurant wording.
6. **Phase 5 — Control.** Permissions on discount/void/amend,
   verified restore, owner retention window. **Emergency unlock PIN
   done 2026-10-27** (offline cloudless LAN only; Owner-only, off by
   default): Team → set a PIN that is not anyone's unlock PIN; if typed
   at unlock, **books entries** wipe and the till opens as Owner looking
   normal — schema, config, menu, prices, tables and staff stay (does not
   delete the local server).
7. **Phase 6 — India polish, then country packs.** GST split and
   India completeness first; further packs on identical screens.
8. **Research Local/LAN catch-up — done 2026-10-27.** Everything from
   market/research that ships without Kumkaj Cloud is **Have**
   ([`RESTAURANT_RESEARCH.md`](RESTAURANT_RESEARCH.md) §8). Remaining:
   live aggregator SaaS, card-terminal confirmation, mobile-data guest
   order, live multi-outlet Cloud — optional Net stubs never gate the
   counter; real-hardware pilot is owner-only.
9. **Later, only when pulled.** Kumkaj Cloud (WAN sync, remote
   dashboard, hosted backup), live aggregators, cash drawer/scanner.

Platforms: Windows, Linux, Android, macOS, and iOS. Each can be the
Server or a Client. Windows, Linux, and Android build, package, and
pass the tests on the machines we have. macOS and iOS are the same
product: we keep writing that code (`./scripts/package-apple-scaffold.sh`).
Signed Apple packages and the on-device check wait until a Mac is here
to build, sign, and test.

## 5b. Layout & interaction law for Khaynjo screens (learned 2026-10-22)

Generic layout/interaction law for all Kumkaj apps is canonical in
[`docs/DESIGN.md`](../../../docs/DESIGN.md) § **Always responsive**
(narrow fit **and** graceful growth on desk — never leave Fit toolbars
stuck in phone stacks), § **Text selection & copy**, § Work-surface layout
& interaction, [`docs/DEV.md`](../../../docs/DEV.md) (state-guard and
agent-verification rules), and
[`.cursor/rules/responsive-graceful-wide.mdc`](../../../.cursor/rules/responsive-graceful-wide.mdc)
— not restated here. Below is only the restaurant instantiation
the first build broke and must not break again:

- **Order desk:** order-type chips stay pinned above; **Order** (title,
  total, table pick, + Add dishes, cart lines) and **Counter** (Total,
  tenders, Take payment) sit side by side, broad (mins 600 | 520); when
  they do not fit the desk pans sideways — mouse press-drag from anywhere
  (text included) or a swipe. No jump buttons; a narrower trial was
  reverted (2026-11-13). Waiters without settle rights see the Order pane only.

- **Order context lives on the ticket**: order-type chips (short
  labels only), table label, **Send KOT**, totals, tenders — one
  glance tells the waiter what this bill is.
- **Order type is exactly four choices → 2×2 segmented grid** of Fill
  chips on the ticket (all four visible at any width; a `ChipStrip`
  half-hid chips at 1024 px and a plain `Right` row clipped Delivery).
- Ticket header shows sale state + Clear (no books jargon mid-order);
  the state line is the ticket's own error strip, so it **wraps inside
  the ticket** (`width: Fill`; a `Fit` label pushed Clear past the
  right edge and clipped it to "Clea…" at 1024 px, 2026-10-22).
  An empty menu pane's next action is “Add dishes & items” (→ Menu).
- **A `PortalList` that sits inside a page `ScrollYView` gets a
  `Size::Fixed(list_content_height(...))` walk, never `Fit`/measured** —
  with `Fit` it collapses to 0 height and the whole list disappears:
  "nothing to scroll" (2026-10-22). Menu screen lists: CategoryRow 82 /
  MenuCard 160, plus the list's own `spacing`.
- **…but a content-height list draws every row.** Fine for the menu's
  own items; fatal for anything long or photo-heavy. The old shelf drew a
  whole folder (~100 dishes) and decoded every full-size photo
  synchronously in one frame — ~250 ms each in a dev build, so the Menu
  screen, the Order desk and anything showing item photos froze
  (2026-10-23). Long lists get their **own capped viewport** that scrolls
  inside the page (`DishPickList`, max 360 px, claims the wheel like
  Settings' lists), and every row photo goes through `thumbs` (192 px,
  made on worker threads, initials meanwhile) — never
  `load_image_file_by_path` on the original from a `draw_walk`.
- Item form errors and confirmations paint on the Menu screen's own
  status line (`menu_status`) — it had none, so "Name required" /
  "Set a price …" failed silently.
- The whole **table/KOT card is the tap target**; KOT summary on the
  card is capped at ≤ 140 chars (full text stays on the record).
- **A sent line has no ± on the ticket** — it changes only by Cancel
  (reasoned), NC or Move, in the ticket's action panel; a tap on the
  same dish starts a new line for the next KOT (2026-10-23).
- **LAN surface (Server, port 7847 + UDP 7848):** `/kot` (send KOT,
  lines join the table's running order), `/running` (cancel / NC /
  move / merge / print bill — rights checked on the Server, refusals
  return `{"error": …}`), `/books` (person-level shop writes as typed
  `BooksOp` — catalogue, staff, day close, settings meta, …),
  `/staff_pin` / `/staff_password`, `/hello` (open: app + restaurant
  name, for the scan), UDP `KHAYNJO_DISCOVER?` broadcast →
  `{app, venue, port}`. Snapshots carry `running_orders`. Person caps
  drive Client chrome; Server stays sole writer (`docs/DEV.md` § LAN).
- Khaynjo always runs the Restaurant venue (tables + KOT). Floor/Kitchen
  peers follow Team rights and Settings → Sidebar (hide Floor / Kitchen);
  unlock returns each person to the item they last had
  selected on this device (first time: the first item they may open; never
  a fixed Day book) — Day book hub rows and money sections use the same
  rights as nav (DEV.md § Staff rights vs chrome).
- **Floor tiles** base size is 280×178 (`FLOOR_TILE_W/H`); area Columns /
  Fit screen scales them (`floor_tile_wh`). **Areas are tabs**
  (`floor_area_strip` + ‹ ›); the selected tab’s body has that area’s
  **Columns** (`ui_floor_columns_by_area` JSON on this device; legacy
  `ui_floor_columns` is the fallback) — default **Fit screen (0)** when
  unset (2026-11-13; a fixed 4 cropped tiles on phones, tablets and 1280 px
  laptops); ≥ 1 when the owner chooses. Tile size − + Auto and the Columns
  pick share **one** quiet row (`floor_cols_row`). A cached viewport
  (`floor_hviewport`, `page_viewport`) that changes redraws its list —
  after a resize the Floor drew once at the old width and stayed cropped.
  Fit uses the Floor list’s turtle width (`floor_columns_for`). Only the
  selected area’s tables draw; sideways viewport columns use
  `floor_col_window` / `floor_first_col`.
  Columns + tables sit in `floor_area_body` (`spacing: 0`); the visual gap
  under Columns is `area_scroll` top pad so Area press-drag works there
  (`docs/DEV.md` bug **6e** / native input Floor note).
- **Display text is selectable** (`WrapLabel` / `ReportText`); only
  tap targets and chrome marks keep `selectable: false` / plain `Label`
  (DESIGN § Text selection). `main_column` is the selection root (a drag
  runs across blocks with wheel / edge auto-scroll, Ctrl/Cmd+A, Copy); Add dishes and UPI QR sheets are their own roots while open;
  right-click / desktop touch opens the translated Copy / Select all menu
  (`src/selection_menu.rs`).
- Side rail (≥720): **‹** collapses to zero width, **›** in the header
  restores (`rail_collapsed`); bottom tabs unchanged.
- Khaynjo's state-guard check: `apps/khaynjo/scripts/check-lock-guards.sh`
  (root rule: `docs/DEV.md` § Makepad 2 UI faces).

## 6. Acceptance checks per phase

- `apps/khaynjo/scripts/check-tests-never-print.sh` clean — the suite
  never reaches the OS printer (`docs/DEV.md` § Smoke tests).
- `cargo test -p kumkaj-khaynjo` green (engine tests plus
  Khaynjo-specific ones, e.g. `dine_in_sale_assigns_bill_no_table_and_receipt`).
- **No courier vocabulary in Khaynjo UI or strings** — no AWB,
  consignee/consignor, carrier, manifest, docket, zones, booking,
  riders, **gift wrap, fragile** or any other parcel-trade word —
  including `empty_text` placeholders and test fixtures (a dish
  form once suggested “Gift wrap=10”; grep `apps/khaynjo/src`
  incl. placeholders to prove it; the only tolerated hits are
  legacy DB columns in pre-existing dev databases, the
  `parcel` → Takeaway parse alias for old rows, and **"Parcel" as a
  restaurant's own floor-area name** — Indian restaurants say parcel
  for takeaway, and the owner names their areas (research §3)).
## Petpooja-shaped gaps (local / LAN / optional Net — no Cloud required)

Compared with Petpooja POSS marketing (menu variations/add-ons, KOT,
tables, inventory, CRM, reports). **Have** means Khaynjo already covers
the job locally; **Next** is worth building without Cloud; **Skip** needs
true multi-outlet Cloud or a third-party marketplace.

| Capability | Khaynjo | Note |
|---|---|---|
| Item variations + priced add-ons | **Have 2026-10-27** | Groups on the item; also separate-item sizes |
| Combos / BOGO | **Have** | Settings → Schemes |
| Station KOT / KDS / tables / areas | **Have** | |
| Multi-terminal LAN | **Have** | Server + paired Clients |
| Recipe stock, low-stock, purchases | **Have** (depth varies) | |
| Day close + item/staff/hour reports | **Have** | Fewer named reports than Petpooja’s 94 |
| Loyalty points on customer | **Have 2026-10-27** | Earn on pay; Order till redeem points / wallet / voucher; top-up & issue voucher |
| QR / kiosk / token / waitlist | **Have** (LAN pages) | |
| Aggregator sync / head-office menu push | **Skip / Partial** | **Have 2026-10-29** Local file import UX; live Zomato/Swiggy + HO push = Cloud |
| CRM segments + birthday SMS | **Have** queue 2026-10-27; **Planned** delivery | Parties → Guests & messages queues SMS/WhatsApp intents. Delivery: offline SIM/modem paths or paid Cloud / third-party gateway — [`SMS_MESSAGING.md`](../../../docs/SMS_MESSAGING.md) |
| Variation / add-on sales reports | **Have 2026-10-27** | Day report section from `sale_lines.modifiers_json` |
| Modifier max (e.g. 3 toppings) in UI | **Have 2026-10-27** | `Toppings+3:` in Options field |
| Captain upsell AI / Purchase Manager AI | **Skip** | Cloud / vendor marketplace |

- Lunch-service acceptance: fresh install → add menu items → Floor
  `D1-D20` (Dine In) + `P1-P20` (Parcel), **Remove these tables** `T1-T24`
  (restart: they stay gone) → tap D3 → add dishes →
  Send KOT → leave the table, come back: the dishes are still on it →
  add one more → Send KOT (only the new dish prints) → Cancel one
  sent dish as a cashier (asks a manager PIN; kitchen gets ✕ CANCEL)
  → NC (No Charge) the chaas → Skip one sent dish → **Print selected again**
  (only included dishes; REPRINT slip) → Print bill (D3 turns 🟢) → Customer paid 500 →
  Return to customer shown → Take payment split cash/UPI → table
  frees (cannot free while money is still due) — without the owner ever seeing a courier word.
- Extra-device acceptance: the Server and every Client are any supported
  device — Windows, Linux, Android, macOS, or iOS; desktop, laptop,
  tablet, or phone, in any mix. Client Mode → Find the shop's server →
  tap Use → Pair now with the six-digit code from that Server (Allow
  extra tills must have bound the port first) → as Waiter, open a table,
  Send KOT → it prints at the Server; Take payment is refused for the
  waiter. See [`LAN_QUICK_START.md`](../../../docs/LAN_QUICK_START.md).
- Manual UI smoke on real hardware from Phase 3 onward, on the devices
  the shop uses. Before a release of the platforms we can run now, each
  of Windows, Linux, and Android has been the Server once, with a Client
  of another platform. The same check on macOS and iOS is part of the
  Apple release, once a Mac is here. Keep writing the Apple code until
  then.
- Sell/KOT path stays immediate — operational speed over decoration.
