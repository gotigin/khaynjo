# khaynjo.com — website plan

> **Redesign (2026-11-12):** khaynjo.com is now **one scrolling page**, not a
> 10-slide deck: sticky red top bar (section links on wide windows, gold
> **Get it free** CTA), then hero (headline, Play + WhatsApp CTAs, trust
> lines, the live **floor toy** as the hero visual) → **Menus** (199-country
> world parade) → **How a service runs** (5 steps with Example props in the
> visit colours) → **Features** (app's own sidebar icons) → starter menu /
> photo-shelf cards → **Offline** (red band) → **Pricing** (₹0 forever;
> Khaynjo Cloud configure — [`CLOUD.md`](CLOUD.md)) → **FAQ** → closing CTA + footer
> (Privacy · Terms · Google Play · kumkaj.com). Why: the deck clipped every
> chapter to one screen (phones and short laptops lost content) and flipped
> a whole chapter per wheel tick. Deep links: `#how`, `#features`, `#menus`,
> `#offline`, `#pricing`, `#faq`, `#start`; old chapter links (`#kot`, `#3`)
> map to their section. The AI marketing banners are **not** used: they show a
> mock dashboard, and device screens must be real captures (`WEBSITES.md`
> §5 step 6). Real captures need a neutral demo shop — every capture in
> `assets/Screenshots/` shows the private client's menu or staff names.
>
> **Status:** Phase 1 live in-tree as a local demo (2026-11-07) —
> `sites/khaynjo` (package `khaynjo-site`), copied from `sites/kumkaj`
> and diverged: the §3 service story as 10 Makepad chapters, table tiles
> in the visit colours as chapter nav, a working floor toy (tap a table
> through its visit), and Download / WhatsApp CTAs behind owner switches
> (WhatsApp number: **TODO owner**). Run
> `./sites/khaynjo/scripts/run-web.sh` → http://127.0.0.1:8012 (native:
> `run-desktop.sh`). **Hosting:** Firebase Hosting for **khaynjo.com** —
> one deploy of the Makepad wasm package plus static shell
> (`/privacy`, `/terms`, `/v1/catalogue/`, Analytics) via
> `./sites/khaynjo/scripts/deploy-firebase.sh`. **Media now:** public dish
> shelf + app screenshots on the CDN / site chapters. Full Makepad **3D
> room** (PBR / glTF) remains Phase 2
> ([`docs/WEBSITES.md`](../../../docs/WEBSITES.md) §7). Optional AI
> atmosphere video slots under `sites/khaynjo/static/media/` when authored.
> **Scope:** Khaynjo's instantiation of
> [`docs/WEBSITES.md`](../../../docs/WEBSITES.md) (Makepad 2 fullpage).
> This file holds audience, story chapters, tools and claim sources.
> **Code:** `sites/khaynjo/` — Makepad crate only; no shared site engine
> with kumkaj.com or moklanjo.com.

------------------------------------------------------------------------

## 1. Who it is for, and the promise

**Visitors:** owners and managers of dine-in restaurants, QSRs, cafés,
counter shops and bakeries **anywhere** — Khaynjo is built in India and
ships India-first features (₹, UPI, Indic scripts) as the first wave,
not as a world-excluding product. Also captains/waiters and kitchen
leads; owners already on a cloud POS who want the same daily mechanics
with no internet and more control
([`RESTAURANT_MARKET_RESEARCH.md`](RESTAURANT_MARKET_RESEARCH.md) §1).

**Promise (headline candidates, English):**

- "Lunch rush. No internet. No problem."
- "From table to kitchen to bill — on your own devices."

**Main actions:** **Get it on Google Play**
(https://play.google.com/store/apps/details?id=com.khaynjo — live),
**Get it on Microsoft Store**
(https://apps.microsoft.com/detail/9P797D4TZJ9R — the company account's app; listed there as KhaynjoPinjo), and
**WhatsApp for a demo** (prefilled: "Khaynjo demo — restaurant type,
tables, city"; number still TODO). Linux packages follow later.

**What these visitors check first** (from the client's own service
video, research §3): does a table show time and amount at a glance;
does the KOT print in the kitchen without anyone carrying it; can the
waiter's tablet order but not take money; does settle handle change,
tip, part payment and Due; does it keep going when the internet drops.
The home story answers them in that order.

------------------------------------------------------------------------

## 2. Pages

| Path | Content | Notes |
|---|---|---|
| `/` | The service story (§3) | **Live** (local) in `sites/khaynjo`; 3D room Phase 2 |
| `/features` | One page, anchored: Order desk · Floor & tables · Kitchen & KOT · Menu · Billing & settle · Day end & shift · Stock & purchases · Team & rights · Reports · Devices & printers · Languages | Split when a section outgrows the page |
| `/for/dine-in` | Areas, running tables, captains on tablets, coursing, split by seat, reservations & waitlist | |
| `/for/quick-service` | Counter, takeaway, token display, kiosk on the shop Wi-Fi, combos, happy-hour prices — QSR, café, bakery | |
| `/switch` | "Moving from a cloud POS": the mechanics that stay the same (running tables, KOT per station, settle with change and tip, rights "with password"), what changes (no internet needed, no subscription), how the menu comes over | Names no other product |
| `/tools/gst-bill-calculator` | §4 | Search magnet (Phase 5) |
| `/download` | Android (Play when listed, APK), Windows MSI, Linux; SHA-256; system needs; first-run steps | Reads `releases.toml` |
| `/guide` | Getting started: first menu, tables, a waiter tablet, first service, day close | Screenshots from the real app |
| `/pricing` | Free forever on your devices; Khaynjo Cloud configure model (min ₹9k/yr ex-tax) — [`CLOUD.md`](CLOUD.md) | Links kumkaj.com/principles |
| `/present` | Presenter mode, works offline after one visit | The native build is the presenter today (`run-desktop.sh`, PgDn / clicker); offline web presenter Phase 4 |
| `/privacy`, `/terms`, `/contact` | Legal + WhatsApp / email | |

No `/for/cloud-kitchen` page until aggregator orders are more than a
file import (§6).

------------------------------------------------------------------------

## 3. Home story — "One table, one service"

**Stage:** a warm, isometric restaurant in Khaynjo colours — cream
walls, deep-red accents, gold light — one dining area, a parcel shelf,
a counter and the kitchen pass. The cloche from the app icon is the
recurring object. The room is illustration; **every device screen in
the scene shows a real capture of Khaynjo**, never mock UI
(`WEBSITES.md` §5 step 6).

The chapters walk a table through the app's real visit colours
(Free → Seated → In kitchen → Food ready → Served → Bill printed →
Free on payment) — the visitor learns the product's model by watching
it.

| # | Chapter | On stage | Says (draft) | Claim ids |
|---|---|---|---|---|
| 1 | **Lunch rush** (hero) | Camera glides over a full room. Each table glows in its visit colour with minutes and running amount floating above it (labels pinned to tables). **Toy:** tap a table to step it through its colours (HTML fallback: the same steps as buttons) | "Every table, its time and its bill — at a glance." | `floor-states`, `table-cards` |
| 2 | **Seated, order taken** | A captain's tablet: the table turns Seated; dishes added; a size picked, toppings added; "less spicy" typed as a note | "Take the order at the table. Sizes, add-ons and notes, right there." | `seated`, `variations`, `captain-tablet` |
| 3 | **The KOT prints itself** | Send → the order travels along the shop Wi-Fi line to the kitchen; tickets print at the right station (Hot, Cold) — waiter's name, table, notes, **no prices**; dish names printed in Gujarati | "Send, and the kitchen already has it. In your kitchen's language." | `kot-station`, `kot-autoprint`, `kot-no-prices`, `kot-script` |
| 4 | **Kitchen in step** | Kitchen screen cards move New → Preparing → Ready; older tickets warm in colour; "To cook now" totals; mains held until starters go | "The kitchen sees what to cook now — and what can wait." | `kds`, `all-day-counts`, `coursing` |
| 5 | **Service changes** | Guests move: the table's order slides to another table, two tables merge; an item cancelled after the KOT prints a cancel slip in the kitchen with a reason; a complimentary dish stays on the bill at ₹0 | "Move, merge, cancel or comp — never silently. Who, when and why is kept." | `move-merge`, `kot-cancel`, `nc` |
| 6 | **Settle** | Bill printed (table turns Bill printed). Split by seat into two bills; one pays cash + UPI (QR with the amount baked in), change to return shown, tip kept apart; the other goes on the customer's khata as Due. Only then the table turns Free | "Cash, UPI, part, Due, tip — and the table frees only when it's paid." | `split`, `settle`, `upi-qr`, `due-khata`, `free-on-pay` |
| 7 | **Close the day** | The drawer counts against float + cash taken + cash tips − cash paid out; short/over named; shift slip prints; the day report opens by staff, hour and dish | "Day end you can trust: expected, counted, and the difference named." | `shift-close`, `day-report` |
| 8 | **Your menu, your way** | **World parade** — 199 countries (193 UN + 6), one famous dish each: **country (English) · native country · native dish** + English dish; public-domain / CC0 photo or an honest "Photo coming" tile. Continuous horizontal flow past the counter (not pages): play/pause, ←/→ direction, search (search pauses; clear restores last play/pause). Data + photos from `sites/khaynjo/scripts/build-world-shelf.sh` | "Every country at your counter." (lede: your words, your codes, your prices) | `aliases-short-codes`, `area-prices`, `menu-timings`, `languages` |
| 9 | **Internet down? Service goes on.** | The router turns red; the counter, captains' tablets and kitchen screen keep working together on the shop Wi-Fi | "No internet needed. Your tablets and kitchen screens work on your own Wi-Fi." | `offline-lan` |
| 10 | **Close** | The room at rest, cloche on the pass | "Free forever on your devices." → Download · WhatsApp | `free-local` |

**Props built in code** (`WEBSITES.md` §5 step 6): tables and chairs,
plates and cloche, kitchen pass, thermal ticket printer + paper
ticket, bill printer, tablets, kitchen screen, cash drawer, UPI QR
stand, router with status light, menu cards. glTF only for diners,
captains and cooks (simple, faceless, stylised).

**Phase 1 build (2026-11-07, 2D):** the ten chapters ship as text plus 2D
props, not device screens: the **floor toy** (six tables in Khaynjo's
own tile colours and words; tap → next visit step; Bill printed → Paid →
Free, as `free_table` allows); an order card with a size, an add-on and
notes; a KOT in a monospace face with no prices; New / Preparing / Ready
kitchen columns with ageing colours; move / merge / cancel / comp cards;
a settle card (paid, return, tip apart); a drawer count; Gujarati and
Hindi menu names with short codes, an AC-room price and a happy-hour
price. Props are marked **Example** — no client names, menus, staff or
dish photos. Chapter 3's headline is the ungated "One ticket per kitchen
station. Never a price on it."; "prints itself" (`kot-autoprint`) and the
tablets + kitchen screen line (`offline-lan`) sit behind
`LAN_PILOT_PASSED`. Device screens with real captures replace the props in
Phase 2.

------------------------------------------------------------------------

## 4. GST bill calculator (`/tools/gst-bill-calculator`)

Phase 5 (not built yet). Mirrors the app's two tax modes
(`docs/README.md` "Sell cart totals"; vision §23):

- **In-site tool, Makepad like the rest of the site:** amount, tax rate
  (presets 5 / 12 / 18 % and a free field — the page says which rate
  applies is for the owner's accountant, it does not advise), mode **Tax
  inside price** or **Tax added at till**, intra-state (CGST + SGST
  halves) or inter-state (IGST).
- Output: taxable value, each tax line, total, rounding — with one line
  of working.
- Runs entirely on the visitor's device; nothing is sent.
- Rounding and split rules re-implemented in Rust inside the site crate
  (copy, not import) with tests that pin the app's own worked examples
  from `src/fiscal.rs` — the same pattern as Moklanjo's weight toy
  (`sites/moklanjo/src/weight.rs`). Crawlable text comes with the
  Phase 3 shell.
- Ends with "Khaynjo does this on every bill" → Download.

------------------------------------------------------------------------

## 5. Claim sources (seed for `content/claims.toml`)

Sources are rows in [`KHAYNJO.md`](KHAYNJO.md) §4b (marked **Have /
Done / In <date>**) and §4d (**Done**) unless noted. `gate` marks a
claim held back until the owner's real-hardware pilot passes
(`docs/PRODUCTION_STATE_FOR_OFFLINE_USAGE.md` §3).

| Claim id | Sentence on the site | Source | Gate |
|---|---|---|---|
| `floor-states` | Visit colours every device agrees on | §4b "Table states in colour…"; §4d "Table colours" | — |
| `table-cards` | Minutes and running amount on each table | §4b "Table cards that show elapsed time…" | — |
| `seated` | Mark a table Seated before any dish | §4b "Mark a table Occupied…" | — |
| `variations` | Sizes (pick one) and add-ons (optional, with a max), notes per dish | §4b "Variation / add-on choices…" | — |
| `captain-tablet` | Captains order on tablets; payment is a right they don't have by default | §4d "Captain app on a tablet, LAN", "Captain can't settle" | `lan-pilot` |
| `kot-station` | One KOT per kitchen station, numbered per day, with who sent it | §4d "KOT per station / category printer" | — |
| `kot-autoprint` | The KOT prints in the kitchen the moment it's sent | §5 Phase 2 "KOT auto-print on send" | `lan-pilot` |
| `kot-no-prices` | KOTs carry table, waiter and notes — never prices | §4b "KOT carries the waiter's name…"; vision §9 | — |
| `kot-script` | Tickets print in Gujarati, Hindi, Arabic… | `docs/DEV.md` print table (ESC/POS raster); `src/receipt_raster.rs` | `lan-pilot` |
| `kds` | Kitchen screen New → Preparing → Ready, ageing colours, recall | §4d "Kitchen display on a tablet", "KDS timers + recall" | — |
| `all-day-counts` | "To cook now" totals | §4b "Kitchen expediting…" | — |
| `coursing` | Hold and fire courses | §4b "Kitchen expediting…"; research §6 | — |
| `move-merge` | Move items, move or merge tables | §4d "Move KOT / items, move table, merge tables" | — |
| `kot-cancel` | Cancel after KOT with reason, wastage and approver; cancel slip to kitchen | §4d "KOT cancellation…" | — |
| `nc` | Complimentary at ₹0 with reason and approver | §4d "NC (No Charge / complimentary) items" | — |
| `split` | Split a bill by item, by seat or evenly | §4d "Split one bill into two" | — |
| `settle` | Customer paid, change to return, tip apart, part payment | §4b "Settle with tender…"; §4d "Settle: customer paid, return, tip" | — |
| `upi-qr` | UPI QR with the bill amount | §4d "Customer UPI QR" | — |
| `due-khata` | Due goes on the customer's khata | §4b "Part payment and Due (credit)…" | — |
| `free-on-pay` | A table frees only when its bill is paid | §4b "Table states…" (`free_table` refuses) | — |
| `shift-close` | Float, expected vs counted, short/over named, shift slip | §4d "Opening float + shift handover slip" | — |
| `day-report` | Day report by staff, order type, hour, dish; cancels, NC, tips | §4d "Item-wise / staff-wise / hourly reports", "Day end: cancellations, NC, tips" | — |
| `aliases-short-codes` | Search by name or short code; aliases in another language | §4d "Search by name / short code" | — |
| `area-prices` | A dearer price in the AC room | §4d "Area-wise prices" | — |
| `menu-timings` | Breakfast menus and happy-hour prices | §4d "Menu timings / happy hour" | — |
| `rights` | Per-person rights: allowed / with manager PIN / not allowed | §4d "User rights matrix…" | — |
| `languages` | 115 languages, Arabic/Urdu right-to-left | §4c | — |
| `offline-lan` | Works with no internet; devices work together on the shop Wi-Fi | §4b "Orders and kitchen keep working with no internet"; vision §6, §20 | `lan-pilot` for the multi-device half |
| `free-local` | Free forever on your devices | vision §21 | — |

Until `lan-pilot` passes, chapters 3 and 9 run with the gated
sentences removed (single-device wording only); the claims check
enforces it.

------------------------------------------------------------------------

## 6. Do not say / do not show (until the source changes)

- **The client's name, menu, prices, staff names or photos** (the
  Rajdhani template and Rajdhani App Template are a client's **private**
  pack) — never on the public site or in `public/index.json`; only with
  written consent, and never staff names or PINs.
- **Private catalogue codes** — do not publish guessable private paths.
- **A drawn floor-plan editor** — removed from Floor; the face is a
  colour grid by area. The 3D room is illustration; screens show the
  grid / real captures.

- **Live delivery-aggregator integration** — today a file import;
  live SaaS skipped (needs Cloud). Never name aggregators.
- **Guest QR ordering over mobile data** — QR, kiosk and token pages
  work on the restaurant's Wi-Fi only.
- **SMS delivery, campaigns** — SMS delivery planned
  (`docs/SMS_MESSAGING.md`); WhatsApp share ships.
- **Live multi-outlet dashboard** — cloud, later; branches compare by
  exported snapshots today.
- **GST filing, e-invoice IRN/QR** — never; the calculator and bills do
  arithmetic and wording only.
- **Coupons, priced variation matrix** — later.
- **Hardware specifics** (printer models, "tested with …") — after the
  real-hardware pilot, and then only what was tested.
- **iOS / macOS store listing** — the product includes both. Signed
  packages and the on-device check wait until a Mac is here to build,
  sign, and test. Do not claim an App Store download before that.
- **Competitor names** — none (`WEBSITES.md` §1 rule 6); `/switch`
  describes mechanics, not brands.

## 7. World shelf (chapters 1 + 8) — data, photos, honesty

- **Source:** the world-food research pack under gitignored
  `local/khaynjo/world-food-research/` (199 countries, English + native
  names, PD / CC0 photos). The site never reads `local/`:
  `./sites/khaynjo/scripts/build-world-shelf.sh` writes
  `sites/khaynjo/src/world_shelf.rs` (generated table) and
  `sites/khaynjo/resources/dishes/world/<country>.webp` (600 × 400, q80,
  ~40 KB each) plus `SOURCES.md` (every photo's source, and every research
  photo **not** shown with the reason).
- **Reviewed rejects:** research photos that do not show the plated dish
  (people, shop fronts, signs, landscapes, packaging, clip-art, raw flour)
  or come from a sub-280 px thumbnail are dropped in the script; those
  countries show "Photo coming". Never fill a gap with another country's
  dish or an unrelated still.
- **Counts in copy come from the data** (`paint_world_counts`), never
  hand-typed ("199 countries … 81 with photos").
- **Scripts:** chapter 8 uses its own `WorldFont` (TextFont + Armenian,
  Ethiopic, Georgian, Khmer, Lao, Myanmar, Sinhala, Thaana, Tibetan and a
  12 KB CJK subset). On wasm that does **not** defer them: every font a
  site declares is fetched before the first frame (measured 2026-11-21 —
  all 22 files, 1.39 MB, on every first visit; see `docs/WEBSITES.md`
  § The shell around the wasm). The saving is the subsetting done when
  the tree is staged (`sites/khaynjo/scripts/subset-fonts.sh`: 4.4 MB →
  0.57 MB), not the separate family. The build script fails if a Han /
  kana / Hangul character is missing from the CJK subset.
- **Photos load per page** (only the cards on screen). On wasm they are
  fetched and decoded synchronously — Makepad's async image decode needs a
  thread pool the `--no-threads` build lacks.
- **Chapter 1** keeps four curated stills (one row when wide, two on a
  phone) so the Play / WhatsApp CTA stays above the fold at 1280 × 800 and
  1024 × 768.
