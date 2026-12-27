# Kumkaj --- Product Vision & Requirements

> **Brand / domain:** Kumkaj · kumkaj.com\
> **What ships:** a **family of concrete business operating system apps**
> under the Kumkaj brand (courier desk, counter shop, food floor,
> personal books, …) — each product feels purpose-built for that user.\
> **Platform ids (current flagship):** production `com.moklanjo` ·
> development `com.moklanjo.debug` (reverse-DNS under moklanjo.com; see
> [`DEV.md`](DEV.md)). Sibling products use their own domains (e.g.
> Khaynjo: `com.khaynjo`) under the same Kumkaj brand.\
> **Document purpose:** Consolidate product ideas, requirements,
> principles, scope, and scaling so development stays focused on
> shipping concrete apps users understand — not tooling theatre.\
> **Decision rule:** When earlier edition or pricing plans conflict with
> later finalized decisions in this document, **the later decision
> wins**. In particular, Community / Professional trial / annual
> entitlement pricing is superseded by free-forever local use and
> yearly cloud (configure quota + speed + support, or Custom —
> [`CLOUD_PLANS.md`](CLOUD_PLANS.md)). When earlier “one generic app for everyone”
> wording conflicts with **concrete products in a common workspace**, the
> concrete-products model wins. When earlier “shared internals / extract
> into shared code” wording conflicts with **no Kumkaj core — each app
> owns duplicated, independently-evolving code** (§1), the no-core model
> wins.

------------------------------------------------------------------------

## 1. What Kumkaj Is

**Kumkaj is the brand** for a set of **concrete business operating system
apps**. Real users only adopt software that already feels like *their*
trade or household. We therefore ship (and market) distinct products —
for example a courier counter app, a retail/counter app, a food-floor
app, a personal/household books app — not one vague “works for anyone”
SKU that forces the owner to invent their own meaning.

Each concrete product is still a **business operating system** for that
entity: money in and out, parties, day/period books, receipts/invoices,
and the ops that trade needs — not a dumb cash register.

Examples of **concrete products under the brand** (illustrative):

-   **Moklanjo / courier-logistics desk** — parties (consignor / carrier), kg
    rates, account vs cash booking, day book, bank book, expense
    vouchers, debtors/creditors, P&L; later booking-desk ops (AWB,
    labels/scan) as that product needs them.
-   **Counter / retail shop** — fast catalogue sell, credit, stock,
    day totals.
-   **Food / café / restaurant** — sell plus optional tables, KOT/KDS,
    stations.
-   **Personal / household books** — money in/out and people on account
    without shop chrome.
-   **Multi-branch owner** — the same concrete product, one instance
    (one set of books) per branch, compared through exported snapshots
    (§5).

**How we build (internals):** focus on the concrete product the user
sees. **The only shared thing is the common workspace.** Every Kumkaj
app is implemented on the same **Makepad 2** (`vendor/makepad`) with
similar libraries, because business operating systems have similar
requirements (money in/out, parties, day/period books, receipts,
reports). That similarity is why the apps live in one workspace — it
is **not** a reason to share product/business code.

**There is no Kumkaj core** — no shared crate, shared books engine, or
shared product code that more than one app depends on, and none should
be created. Each app under `apps/<app>/` owns all of its own code
(domain, store, fiscal, locale, net, UI), even when it started as a
copy of a sibling app. Party, line, unit, charge, ledger, day book and
document are common **concepts and vocabulary** that each app
implements in its own code — not shared primitives to extract.

Reuse happens by **copy-then-diverge**: copy a sibling app's proven
code as a starting point, then change the copy freely for that trade.
A change made for one app must not impact another app. If a future
need would require changing shared core code in a way that affects
other apps, avoid that implementation — **duplicate the code into the
app that needs it instead**. Duplication is preferable to coupling,
and divergent per-app code is expected, not a defect.

Workspace-level sharing is only: Cargo workspace membership, the
vendored Makepad 2 tree and its patches, similar dependency versions /
`Cargo.lock`, and root build/packaging tooling parameterised per app.
Those are deliberate platform choices, not a channel for product
logic; if a root tool/script change for one app would break another,
fork that tool/script per app instead.

The central idea is therefore:

> **Concrete apps under the Kumkaj brand for users, in one common
> workspace on Makepad 2; no shared Kumkaj core underneath. Users
> never have to learn a foreign trade to fit the software, and one
> app's changes never ripple into another app.**

A courier owner should not have to understand kitchen routing. A small
counter should not have to understand franchise AWB manifests. Extra
tills stay “same shop, LAN on” — not a different cloud product type.

------------------------------------------------------------------------

## 2. Product Philosophy: Simple at the Bottom, Powerful at the Top

**Standing rule — users first:**

> **Software should adapt to users — not the other way around.**

Software is for the users; users are not for the software. Each Kumkaj
product bends toward how that trade or household already works — people
should not bend their work to fit a generic UI.

**Granular control is part of that rule.** Where a person can today
cancel, cut, correct or re-total something by hand in a paper book, the
app must offer the same freedom: sensible defaults everywhere, but the
user can override units, conversions, divisors, slabs, rates, labels
and totals at the point of work. A default the user cannot change is a
restriction; restrictions need a statutory or integrity reason (e.g.
not silently rewriting posted history), never "the first market does
it this way". Design settings as *seeds the shop edits*, not as
constants the shop obeys.

**Build order:** implement the **concrete product** first (flows, labels,
packaging, capabilities that trade needs). When the same logic is needed
by another product, **copy it into that product and let the copies
diverge** — never extract it into shared code (see §1: no Kumkaj core).
Progressive complexity
still applies *inside* each product: hide unused capability; grow from
day book + booking to deeper ops without enterprise on day one.

For most products the shell still makes **money in, money out, parties,
cash, and day/period books** feel like peers — IA along the lines of
**Books · Sell/Booking · Buy/Pay out · More** with **product-specific
names** (see [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md),
[`DESIGN.md`](DESIGN.md)). Do not treat a till grid as the whole product
identity.

A food product may additionally enable:

**Tables → orders → KOT/KDS → Kitchen → Billing → Inventory →
Expenses → Reports**

A multi-branch owner runs one instance per branch (§5) and may
additionally use:

**Branch snapshots → Owner roll-up → (optional Cloud) Remote dashboard →
Offsite backup**

Features that are irrelevant to that product stay out of the way.

**Client signal → concrete capability:** when a client describes something
in vertical language (courier parties, kg credit, salon chairs, household
expense buckets), implement it in the concrete product, in that app's
own code. When a second product needs the same idea, implement the
common **concept** (party, unit on a line, ledger, day book, charge,
document) again in that product's own code — copying the first app's
code as a starting point is welcome. Do not create a shared primitive
or shared schema that couples the products.

**Start templates / product defaults:** each concrete product may bake
its own default labels and feature defaults (e.g. Account booking vs Cash
booking). Templates and defaults **never pre-load sample catalogue or
parties** — the owner adds their own. A generic / unset face may still
offer **None** (bare minimal) as default (`custom`) for experimentation.

**Client / app templates configure; they do not make the app that
client.** Authored packs, Export template, Settings, and Team rights are
how one product (e.g. Khaynjo) serves many shop layouts — hide Kitchen
when counter and kitchen sit together, cash-only pay chips, no Floor,
etc. — without forking a one-client binary. Agents must not hardcode one
client’s face into the product. Doctrine, desk-rush models (Khaynjo
Floor/Parcel vs Moklanjo Next booking + Ops), and an implementation
checklist: [`CLIENT_TEMPLATES_AND_SETUP.md`](CLIENT_TEMPLATES_AND_SETUP.md).
Cursor: `.cursor/rules/templates-configure-not-hardcode.mdc`.

------------------------------------------------------------------------

## 3. Minimal sell and credit path

The smallest useful path must stay fast and understandable without
training. Many entities do not need tables, kitchen screens, staff
roles, or cloud dashboards on day one. They do often need party memory:
who bought on **credit**, how much is outstanding, and when that party
paid later.

Core counter workflow:

1.  Tap an item.
2.  Change quantity if needed.
3.  See line and bill totals immediately (**Actual** / **Applied** on
    each line; **Actual** / **Applied** / **Rounded** on the bill).
4.  Optionally adjust a line's `@` unit price, that line's **Applied**
    amount, or the bill **Rounded Total** before paying (catalogue price
    stays the default; `@` is never rewritten by a line Applied edit).
5.  Record cash/UPI/other payment **or** put the sale on a party's
    credit.
6.  Finish the sale — the **recorded history** of that moment is kept
    forever; the owner may later amend the live order with a tracked
    revision (who / when / why / previous values).
7.  Optionally print a receipt.
8.  At the end of the day, see sales, payment totals, and **who still
    owes money**.
9.  When a credit party pays later, record the settlement against that
    balance without inventing a fake new sale.

Credit must not force a full CRM setup: a name (and maybe a phone note)
should be enough to start a credit account. Ordinary sales must not
require an internet connection or enterprise setup before the first
bill.

------------------------------------------------------------------------

## 4. Optional depth (tables, kitchen, ops)

The same product must support fuller operations when the entity enables
them — without forcing that depth on everyone.

That may include:

-   dine-in and takeaway orders;
-   table management;
-   waiter/cashier workflows;
-   menu categories, variants/modifiers and pricing;
-   KOT generation;
-   kitchen display/status workflows;
-   different kitchen stations;
-   order status tracking;
-   discounts with permissions;
-   cash, card, UPI and split-payment recording;
-   receipts and invoices;
-   staff roles;
-   inventory and purchases;
-   stock movements and adjustments;
-   expenses;
-   daily closing and operational reports;
-   manager approvals and audit history;
-   backup and recovery.

The interface should expose these capabilities when they are needed
without damaging the speed of the sell workflow.

------------------------------------------------------------------------

## 5. Multi-branch: every branch is its own business

**Decision (2026-10-23, overrides earlier "organization with branch
selector" wording):** a branch is a **separate business**, so in Kumkaj
it is a **separate instance of the product** — its own local server,
its own books, menu/catalogue, prices, tables, staff, rights, printers,
invoice series and day close. Prices, products and people really do
differ from branch to branch (a highway outlet is not the city outlet),
so nothing about one branch is shared with or inherited by another.

**Amendment (2026-12-05, overrides the 2026-11-04 rule "offline, one
local server per install; several servers on one install are cloud-only
later"):** one install may hold **several** local servers, one open at
a time. What a branch is has not changed — a separate business with its
own books; only where those books may sit has.

-   **One branch = one local server (its own books).** One install may
    hold several such servers — outlets of one owner or separate
    businesses — and opens **one at a time**. That works with no
    internet and is not a cloud feature. An owner with three
    restaurants runs three Servers: on one device, choosing which one
    to open, or on three devices (or OS users). A separate device or OS
    user per outlet remains a valid choice, and is what outlets trading
    at the same hour need — each needs its own running Server device.
    Each server stands alone and can be backed up, restored, wiped,
    sold or closed without touching the others: its Owner PIN proves
    ownership of that one business only (§17).
-   **No in-book branch switching.** One set of books never contains two
    branches, so data from one branch cannot leak into another (§27
    rule 9) and one branch's settings can never change another's.
-   **Starting a new branch** may copy another branch's menu as a
    starting point (export → import), after which the copies diverge —
    the same copy-then-diverge rule the apps follow (§1).
-   **The owner's combined view** without any cloud: each branch exports
    its day/period snapshot; the owner's device imports them into a
    read-only roll-up (totals per branch side by side). Snapshots are
    reports, never a second writer into a branch's books.
-   **Optional Kumkaj Cloud, later:** WAN snapshot exchange, remote
    dashboard, offsite backup — yearly cloud plans (§21,
    [`CLOUD_PLANS.md`](CLOUD_PLANS.md)). Planned, not built: one cloud
    account may own many branches, with entitlement, sync and messaging
    attached to each branch's own books, not to one subscription per
    account. Never required — not to hold several branches on one
    install, and a cloud outage never stops a branch from billing (§6).

What a "multi-branch owner" gets is therefore *the same concrete
product, N times*, plus a way to compare them — not an organization
layer inside one set of books.

**Grouping (compare / present):** same-type instances (outlets, books
snapshots, …) may be clustered so the owner can compare and present them.
That is a **dynamic presentation lens** (views / rules / named sets), not a
mandatory field that merges books, and **not** a Wadhu platform **org**.
Prefer UI words like **group** or **outlet group**. Wadhu **org** means
cloud multi-purchase / multi-member billing only — see Wadhu
`docs/IDENTITY_MODEL.md`.

------------------------------------------------------------------------

## 6. Local-First and Offline-First Operation

Reliable local operation is one of Kumkaj's strongest requirements.

Normal restaurant service must continue without the cloud or internet. A
network failure must not prevent:

-   creating an order;
-   modifying an active order according to permissions;
-   sending/maintaining kitchen work locally;
-   recording payment;
-   creating the final invoice/receipt;
-   accessing the local menu and required operational data;
-   viewing relevant local reports.

Completed orders and invoices must survive:

-   application restart;
-   machine restart;
-   temporary internet failure;
-   synchronization failure;
-   recoverable migration failure;
-   power interruption scenarios for which the local database has
    already durably committed the transaction.

Cloud functionality should enhance Kumkaj, not become a dependency for
serving a customer standing at the counter.

------------------------------------------------------------------------

## 7. Core POS / Ordering

The POS is the operational heart of Kumkaj.

It should support a fast flow for common operations:

-   start order;
-   choose dine-in/takeaway as applicable;
-   choose table where applicable;
-   search or tap menu/product items;
-   quantities;
-   **optional per-item notes** during the sale (e.g. "less sugar",
    "extra spicy") — never required;
-   **per-sale unit price edits** on cart lines (catalog price is only the
    default — the seller may charge a different `@` for this bill);
-   **per-line Actual vs Applied** — Actual is always `@ × qty`
    (read-only); Applied is editable and defaults to Actual; editing
    Applied never rewrites `@`;
-   **three bill totals** — Actual, Applied, and Rounded (see below);
-   modifiers/options;
-   order-level notes where useful;
-   taxes/configurable charges;
-   discounts subject to permissions;
-   order state;
-   payment (cash / UPI / card / **Credit**);
-   invoice/receipt.

### Lenient cart, durable history (not silent rewrites)

Small sellers routinely negotiate or round at the counter. Example:

-   4 × tea at ₹13 → line **Actual** ₹52;
-   seller may change `@` for this sale, or set this line's **Applied**
    (e.g. ₹50) without changing `@`;
-   seller may also set bill **Rounded Total** (e.g. ₹50) before
    recording payment.

These edits apply only to the **open cart**. The catalogue/menu price is
not rewritten by a one-off cart change unless the seller edits the item
in Items.

### Line totals (two values per cart line)

Always visible on each cart row:

-   **Actual** — `@ × qty` (true item math; read-only). Changing `@` or
    qty recalculates Actual and clears any line Applied override.
-   **Applied** — what this line contributes to the bill. Defaults to
    Actual. The seller may edit Applied (e.g. round this line to ₹50).
    **`@` is never rewritten** when Applied is edited.

Line-level difference (for transparency; not a separate DB column today):

> `line Applied − line Actual` (negative = round down on that line)

### Bill totals (three values on the open cart)

Always visible at the bottom of the cart:

-   **Actual Total** — sum of every line's **Actual** (`@ × qty`).
    Read-only.
-   **Applied Total** — sum of every line's **Applied**. Read-only on the
    bill (edit lines to change it). This is the bill before seller
    round-off.
-   **Rounded Total** — amount collected / written to the sale record.
    Editable. Defaults to Applied Total. The seller may edit it to round
    the whole bill (e.g. ₹52 → ₹50).

Bill-level rounding is stored explicitly so books stay reconcilable:

> `Applied Total (lines_total) + rounding = Rounded Total (total recorded)`

When the seller rounds ₹52 → ₹50 at bill level, Kumkaj must **not**
silently rewrite tea to ₹12.50. It must keep the true line amounts and
store an explicit **rounding adjustment** of −₹2, with **Rounded Total**
₹50.

A completed sale therefore retains at least:

-   each line's unit price (`@`), qty, **Applied** line total, and
    optional note;
-   `lines_total` — sum of line Applied (= bill Applied Total);
-   `rounding` — bill-level adjustment (`Rounded − Applied`; may be
    negative or positive);
-   `total` — amount actually collected (= **Rounded Total** =
    `lines_total + rounding`).

Day/owner visibility should be able to show money collected (Rounded),
gross from lines (Applied), Actual where useful, and rounding separately
so accounts can reconcile.

Window chrome (Wayland/Windows client-side decorations) uses cream
caption controls on the navy UI so min/max/close stay visible.

### What “immutable” means

**Immutable** means prior records and revision history are never erased or
silently overwritten. It does **not** mean the owner is locked out of
fixing mistakes.

After a sale is recorded:

-   the **current** order may be amended by the owner (and, where
    permitted, a manager) — lines, `@` prices, line Applied, bill
    Rounded Total / rounding, payment method, etc.;
-   every amendment must append a **revision history** entry with at
    least: previous snapshot, new values (or a full before-state),
    **who** changed it, **when**, and a **reason**;
-   void/refund remain available as stronger corrections and also leave
    an attributable trail;
-   there is no silent in-place rewrite without history.

So: history is append-only and trustworthy; the live order stays
fixable under permission.

A trained cashier should be able to begin an order, add common items,
tweak price/total if needed, record payment and produce a receipt
**without navigating through settings**.

Touch, keyboard and mouse operation should all be considered.

Repeated actions should feel immediate. The POS should prioritize
operational speed over decorative complexity.

------------------------------------------------------------------------

## 8. Tables and Dine-In

For restaurants that use tables, Kumkaj should support a complete
table/order lifecycle.

Conceptually:

-   available table;
-   occupied/active table;
-   current order;
-   additions to an existing table order;
-   send new items to kitchen;
-   settlement;
-   table becomes available again.

Table functionality should be optional. Entities that do not use tables
should never have to interact with it.

------------------------------------------------------------------------

## 9. KOT and Kitchen Display System (KDS)

Kitchen operation is a major restaurant capability.

Kumkaj should support kitchen tickets/KOT and a KDS-style workflow so
orders can move from counter/waiter to preparation without relying
entirely on paper.

Kitchen users should see the information needed to prepare the order
rather than unnecessary financial information. Printed KOTs are part of
**controlled printing** (§12): original / duplicate / modified /
cancelled kinds, owner-editable banners and item cues (prefix, strike),
per-item cancel slips, and batch print of cancelled dishes when the floor
needs a single kitchen list.

Typical states may include concepts such as:

**New → Preparing → Ready → Completed**

The exact workflow can evolve, but kitchen status must remain
operationally clear.

Future growth can include intelligent routing to different kitchen
stations/printers/displays.

------------------------------------------------------------------------

## 10. Menu and Product Management

Menu management should cover the needs of simple and complex businesses.

Potential concepts include:

-   products/items;
-   categories;
-   price;
-   tax configuration;
-   variants/modifiers;
-   combos;
-   availability;
-   archive/deactivate instead of destructive deletion where history
    depends on an item.

A small seller should be able to create a tiny menu quickly. A large
restaurant should be able to organize a large catalog without changing
the fundamental product.

------------------------------------------------------------------------

## 11. Payments and Billing

Initial payment scope is intentionally practical:

-   cash;
-   card as a recorded payment method;
-   UPI as a recorded payment method;
-   **credit** against a customer account;
-   split payments (including partly cash/UPI and partly credit).

Kumkaj does **not need to store card data** merely to record that a
bill was paid by card.

Putting a sale on credit is **not** the same as a completed cash-like
settlement: it records that goods/service were given and that money is
still owed. Later settlement of that debt must update the customer's
outstanding balance and remain auditable.

The first system should not make live payment-gateway settlement a
dependency for normal billing.

Invoices and finalized financial records must be durable and traceable.
A finalized invoice/payment should not simply disappear because someone
edited a database-backed screen.

Corrections, voids and refunds should be represented explicitly, with
permissions/reasons/audit history as appropriate. Credit balance
adjustments (settlements, write-offs) must be equally explicit.

------------------------------------------------------------------------

## 12. Receipts and Printing

Receipts and kitchen tickets are part of the real-world POS workflow.
**Controlled printing** is a required brand capability across Kumkaj
products — not an afterthought driver dialog.

Each concrete app owns its print paths, but the bar is the same:

-   owner-controlled layout for money documents and (where the trade uses
    them) kitchen slips — field show/order, type size, weight, alignment,
    content width, copies, and how the job is sent;
-   known thermal path (ESC/POS / raster with bundled fonts) plus OS
    document / system spooler fallback;
-   branded, durable slips: bills without silent corruption; kitchen KOTs
    without prices; cancel / modify / duplicate / reprint kinds with
    editable banners, optional item-name prefixes, and optional
    strike-through on cancelled dish names;
-   per-item cancel print and batch “print all cancelled” where the floor
    needs both;
-   expand hardware-specific integrations progressively without blocking
    the first usable product.

Hardware already considered for the local POS environment includes an
**80 mm thermal receipt printer** (Rugtek RP-82 Compact UE, USB +
Ethernet) and 80 mm thermal paper. Native raw ESC/POS, cash-drawer
integration, and broader device support continue after the controlled
layout and routes are solid.

------------------------------------------------------------------------

## 13. Barcode, Labels and Other Hardware

The broader POS direction includes hardware such as:

-   barcode/QR scanner;
-   receipt printer;
-   label printer;
-   KOT printer/display;
-   eventually cash drawer;
-   eventually weighing scale;
-   eventually customer-facing display.

Hardware should remain modular. A restaurant should not require hardware
that its business model does not use.

Devices previously considered for demonstrations/local deployment
include a PX40 wireless 1D/2D scanner and 4×6 label-printer options.

------------------------------------------------------------------------

## 14. Customers, Credit and CRM

**Party credit is core local capability**, not a later CRM module. Many
entities sell on account and settle later (daily, weekly, or when they
can). Kumkaj must support that on the same device as ordinary sales.

### Minimum credit capability

Even without a rich party module, the owner should be able to:

-   keep a short list of credit parties (name is enough; phone/notes
    optional);
-   finish a sale as **credit** against a chosen party;
-   see that party's **outstanding balance**;
-   see a simple list of **who owes how much** (today / all open);
-   record a later **settlement** (cash/UPI/card) that reduces the
    balance;
-   keep an attributable history of credit sales and settlements so
    totals remain trustworthy.

Few taps, no training, no mandatory cloud, no enterprise party-master
setup.

Credit sales still count as real sales for operational visibility, but
**cash/UPI/card day totals and credit outstanding must not be confused**.
The owner needs both: what came in today, and what is still owed.

### Broader customer / CRM (later / larger businesses)

As the business grows, customer management can additionally include:

-   richer profile/contact information where the business chooses to
    collect it;
-   order history beyond credit;
-   notes;
-   future loyalty/reward capabilities;
-   offers/feedback as later capabilities;
-   outbound SMS / WhatsApp from a local outbox (bills, reminders,
    birthday and loyalty messages) — queue first, never gate the till.

**SMS delivery** (the Android phone on the shop Wi-Fi is built in all four
apps; the rest is planned): approaches grouped offline vs online in
[`SMS_MESSAGING.md`](SMS_MESSAGING.md) — **offline / local** (shop pays
its mobile operator; no internet required to send): Android phone with
a SIM (Local SMS Gateway sibling over LAN/Bluetooth), USB GSM/LTE modem
with a SIM, or a supported multi-SIM modem / SMS device; **online /
internet**: optional paid **Cloud SMS** through a third-party SMS
gateway provider (per-SMS / prepaid / plan; internet and regulatory
compliance required). Local gateways are intended for all Kumkaj
products and, where useful, third parties. Cloud SMS must obey §21–22
(live cloud or Custom membership + never hostage local books;
[`CLOUD_PLANS.md`](CLOUD_PLANS.md)).

Kumkaj should collect only information actually required by the
business and should not make customer registration mandatory for an
ordinary **paid** counter sale. Credit, however, inherently needs a
customer identity --- keep that identity as light as possible.

------------------------------------------------------------------------

## 15. Inventory, Purchases and Expenses

A business operating system should eventually connect sales to the
broader operation. The **universal books checklist** (what almost every entity
must track) is catalogued in [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md) —
party, item/unit, sell, buy, expense, AR/AP, cash/bank, stock, tax,
day/period books — as common concepts only, each implemented in that
app's own code (never as shared primitives).

Core operational areas include:

-   inventory items;
-   stock movements;
-   purchases (goods for resale / use — cost feeds **COGS** in period books
    as that loop closes; see `BUSINESS_BOOKS.md` backlog);
-   suppliers as the same **party** concept (kind label) in that app's
    code, growing into payable balances — not a separate vertical schema;
-   low-stock visibility;
-   stock adjustments;
-   expenses (operating costs, distinct from purchases of goods);
-   wastage;
-   recipe/ingredient-based deduction as a deeper restaurant capability.

Stock corrections should be traceable. More advanced recipe production,
forecasting and supplier automation can evolve after the foundational
inventory model is trustworthy.

------------------------------------------------------------------------

## 16. Reports and Owner Visibility

Useful reporting should answer operational questions rather than merely
display charts. See also [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md).

Local reports can include:

-   daily sales and **day close** (tenders, credit taken, expenses, bank moves);
-   **business day** for “Today”: default **Until Day close** (keeps going past
    midnight) with optional **Calendar midnight** — owner chooses on Day close;
    see [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md) § Business day;
-   payment-method totals (cash / UPI / card / credit);
-   **lines Actual / Applied vs Rounded totals vs rounding adjustments**
    (so line overrides and bill round-offs remain reconcilable);
-   bill-type splits (**Tax invoice / Account booking** vs **Cash memo /
    Cash booking**) when the entity uses both tags;
-   open credit outstanding (by party and total) with **aging**;
-   credit settlements collected today;
-   tax totals;
-   item/product sales;
-   order counts;
-   average bill;
-   expenses;
-   **period books** (today / month) and operational **P&L** (revenue −
    COGS − expenses once COGS is wired; today: revenue − expenses);
-   bank / cashbook posts (till↔bank, bank in/out) and running bank balance;
-   stock/adjustments;
-   cash-session / counted-vs-expected drawer check as that capability lands.

For multi-branch businesses, the owner should additionally be able to
view branch-specific and consolidated information.

The dashboard should adapt to the scale of the user. A small counter may
only care about today's sales, cash/UPI totals, and **who still owes on
credit**; a restaurant-group owner may need branch comparisons,
device/sync health and consolidated operational data.

------------------------------------------------------------------------

## 17. Staff, Roles and Permissions

Initial role concepts discussed include:

-   **Owner** --- organization, branches, finance, users, settings and
    exports;
-   **Manager** --- controlled discounts, voids, stock adjustments and
    reports;
-   **Cashier** --- orders, payments and permitted customer actions;
-   **Kitchen** --- kitchen-order/status operations without unnecessary
    financial access.

Staff PINs are useful for fast local POS access.

**Emergency unlock PIN (duress) — offline cloudless LAN only:** the Owner
may optionally set a second PIN that is not anyone's unlock PIN. If that
PIN is typed at unlock, the app wipes **books entries only** (sales /
bookings / ledgers / audit / open floor work) and opens as Owner with
empty books, while **schema, config, and catalogue structure** remain
(items and prices, rates, parties, tables layout, staff, settings). It
does **not** delete the local server, the database schema, or shop setup.
The unlock must look like a normal successful login so a coercer is not
tipped off. Off by default; Owner-only; never required. Shown on Team when
unlocked as Owner — including on a paired Client till (the change is
written on the Server over LAN). This feature is for **local / offline
Server–Client shops**, not a cloud-account product behaviour.

Sensitive actions such as high discounts, refunds, voids or stock
corrections should be permission-controlled and recorded with a
reason/audit event where appropriate.

**Rights matrix (all apps):** the owner grants rights **per person**, as
plain switches the owner reads in their own trade's words. A right has
three levels:

| Level | Meaning |
|---|---|
| **Allowed** | The person may do it. |
| **With approval** | The person may start it; an Owner/Manager PIN is entered at that moment (the approver is recorded with the action). |
| **Not allowed** | The control is refused with a plain reason. |

Rights are checked in the books layer (the Server), not only hidden in
the UI, so a paired terminal or a skipped screen cannot bypass them. Any
right that reduces money or removes work already done (cancel, void,
complimentary, discount, edit after print/settle) also **requires a
reason**. Defaults follow the role preset; the owner edits them.

**Person drives the UI; device only how writes run.** What a signed-in
person sees and may start follows their capabilities — on the shop
Server **or** on a paired Client till. The Server remains the sole
SQLite writer; a Client asks over LAN (`POST /books` for shop admin,
plus the existing sell/floor routes). Do not hide Inventory, Branches,
Team hire, Settings shop rows, or day close from a capable person just
because the device is Client Mode. True **device exceptions** stay
host-local: extra tills / pairing / firewall / autostart, local backup
folder and restore paths, printer discovery on this machine, and this
till’s own pair/forget link. See `docs/DEV.md` § LAN Client / Server
(Person vs device).

**UI must match rights (do not regress):** chrome peers, Day book (or
Books) hub jumps, unlock home screen, and money strips/accordions all
use the same per-person capability gates. Never leave a Waiter (or any
limited role) on Day book with Expense / Day close / Bank & P&L /
Parties / TODAY money visible when those peers are hidden from nav.
Hiding the nav tab alone is not enough — see `docs/DEV.md` § Staff
rights vs chrome. **Self-service** (change own PIN / password) must stay
reachable for every signed-in person even when shop Settings / Team hire
are hidden — do not bury it behind Owner-only chrome.

------------------------------------------------------------------------

## 18. Auditability and Business Trust

Kumkaj handles money and operational records, so silent destructive
mutation is dangerous.

Important principles:

-   completed financial transactions are durable;
-   prior versions must never be silently deleted or rewritten without a
    trail;
-   cart leniency (edited `@`, line Applied, bill Rounded Total) is
    allowed on the open cart before finalize;
-   after finalize, the **owner may amend** the live order, but every
    amendment appends history (who, when, reason, previous snapshot);
-   void/refund/credit settlement remain explicit, attributable paths;
-   corrections should have an explicit history;
-   sensitive operational mutations should be attributable;
-   manager/owner approval should be meaningful, not merely a cosmetic
    UI flag;
-   the owner should be able to understand why totals changed and who
    changed them;
-   **work already sent onward is cancelled, never deleted** — a line
    sent to another station (a kitchen ticket, a dispatch, a pick list)
    is cancelled with reason, whether it was already worked on (wastage
    vs no loss), who asked and who approved; the original stays visible;
-   **zero-charge is explicit** — a complimentary line or bill keeps its
    real item, quantity and normal value with a reason and approver, so
    reports can show what was given away instead of hiding it.

This is particularly important as Kumkaj moves from a one-person shop
to a business with cashiers, managers and multiple branches.

### Ground truth: record money as it actually moved

In real trade, one obligation is often settled in a **mix**: part
through banked channels (bank transfer, cheque, UPI, card), part in
**cash in hand**; part may carry a bill, receipt, or bank trail, and
part may be settled in cash without any paper document. This is
ordinary ground reality across trades and countries — not an
exception, and not the app's business to judge.

Kumkaj's books are therefore the owner's **ground truth**:

- Record the **full amount that actually moved**, split by how it
  moved (multiple tenders on one entry). Cash that left the till is a
  payment in full — recording only the banked part makes the till
  unreconcilable, expenses understated, and profit a fiction.
- A bill, invoice, receipt, cheque, or bank reference is **evidence**
  attached to an entry (a note or a file) — never a **gate**. The app
  must not refuse, shrink, or hide an entry because no document exists
  for part of it or because a bank statement does not show it.
- Owner-facing views always show the **true position**: cash in hand,
  bank, who owes whom, expenses, and profit — computed from actual
  totals across all tenders, filterable by tender/channel, never
  silently excluding the cash-settled part. Book cash must be able to
  tally with physical cash.
- There is **one truth**; what leaves the shop is the owner's choice.
  Documents the app prints, shares, or exports are drawn from the
  record, the owner chooses what to issue, and a document makes clear
  the scope it covers. The app never fabricates a document for money
  that did not move, and never rewrites an amount or a payment method
  on paper.
- This truth stays **private**: on the owner's device, behind the
  owner's lock. Entries are described in neutral words — tender /
  channel, with or without a supporting document — never in slang or
  moral categories.
- Statutory or filing outputs, when they arrive, are **derived
  presentations with an explicit scope**, layered on the ground truth.
  They neither rewrite the owner's books nor borrow their authority:
  the management books do not masquerade as a filing, and a filing
  view does not shrink what the owner knows.

**Agent rule:** every money feature must accept multi-tender
settlement (one entry, several money movements), must not require a
bill/document reference to save, and must include cash-settled parts
in day book, P&L, aging, and till math by default. If a design only
works when every rupee is banked and billed, the design is wrong.

------------------------------------------------------------------------

## 19. Backup, Restore and Recovery

A backup is not useful merely because a file exists. Kumkaj should have
a **verified restore path**.

Requirements include:

-   safe local backup;
-   restoration onto a clean installation;
-   migration discipline;
-   data-integrity checking;
-   recovery after interrupted operations;
-   no dependence on cloud availability for local operation.

When a business uses Kumkaj Cloud, automatic encrypted cloud backups can
supplement---not replace---the local reliability model. Cloud backup is
part of paid cloud usage, never a requirement for local operation.

------------------------------------------------------------------------

## 20. Cloud and Synchronization

Cloud capabilities are optional enhancements for businesses that need
remote visibility, automatic offsite backup, multi-location
coordination over WAN, or other Kumkaj-hosted infrastructure.

Potential cloud responsibilities include:

-   organization/branch identity;
-   user/device management;
-   synchronization;
-   owner dashboard;
-   cross-branch reports;
-   backup;
-   remote health monitoring;
-   authenticated APIs;
-   plan entitlements and metering (quota + bandwidth;
    [`CLOUD_PLANS.md`](CLOUD_PLANS.md)).

Local multi-device coordination over a restaurant's own LAN does **not**
require Kumkaj Cloud and must remain available as part of free local
operation. A terminal joins the shop **without the internet**: it finds
the shop's server by scanning its own Wi‑Fi subnet (or the IP is typed),
and proves membership with the shop's pairing code shown on the server.
Some owners never want a cloud at all; for them every app must stay
complete with no account, no sync code from a website, and no online
step anywhere in setup or daily use.

Synchronization must be designed for unreliable networks:

-   local commits happen first;
-   changes are queued durably;
-   retry is safe;
-   duplicate retries must not create duplicate financial transactions;
-   sync state should be visible;
-   unresolved conflicts should not silently corrupt financial history.

------------------------------------------------------------------------

## 21. Commercial Model --- Free Local, Yearly Cloud Plans

### Final commercial decision (overrides earlier edition plans)

Earlier planning used **Community / Professional Evaluation
(14-day trial) / Professional Paid / Enterprise** entitlement tiers.
**That model is superseded.**

The finalized commercial identity for Kumkaj is:

> **Kumkaj is free to run locally, forever. Use the local product fully.
> If you want Kumkaj Cloud, configure a yearly live cloud (same sheet for
> everyone). You pick how much cloud data and sync speed you need; dedicated
> support is included. Software capability on the device is not what is sold.**

Core principle:

> **Local software capability is not the thing being sold. Cloud
> infrastructure (storage + live sync bandwidth) plus support is.**

Customer-facing offers (same for Khaynjo / Moklanjo / Kirano / Tabiyat).
Every paid cloud offer **includes** free forever local / LAN:

| # | Offer | Cloud |
| --- | --- | --- |
| 1 | **Free forever** | None required |
| 2 | **Live cloud (configure)** | **Quota (GB)** slider (₹5,000/yr for 10 GB, ₹300 per extra GB); **dedicated support included** |
| 3 | ~~Support only~~ | Not sold on self-serve since 2026-12-15 |
| 4 | **Custom** | As contracted |

Live cloud is **live** sync — do not restrict connection interval by spend.
Do **not** cap device / till count by configuration. Exact yearly formulas
(min ₹5,000/yr ex-tax), grace, and deletion:
[`CLOUD_PLANS.md`](CLOUD_PLANS.md).

Other paid sync add-ons (defined later) require **live cloud** or **Custom**.

A single-outlet shop and a larger group see the **same sheet**. Heavier
cloud use means more GB (or Custom) — not a different local
edition.

There is **no 14-day Professional trial**, no annual Pro/Enterprise
feature-tier entitlement as the primary product, and no artificially
crippled free local tier.

### Kumkaj Local --- Free Forever

Anyone may install and run Kumkaj offline / on their own devices and
local network at **₹0 recurring software or cloud cost**.

Local use must be **genuinely complete**, not a demo. Free local
operation must not withhold core restaurant capabilities merely because
the customer is not paying. Progressive complexity still hides
irrelevant UI, but **functionality is not gated by payment**.

Free local capabilities include (as implemented over time):

-   POS, menu, **customer credit**, customers, tables
    where needed;
-   orders, invoices, receipts;
-   employees / local roles and permissions;
-   inventory, purchases, expenses;
-   reports;
-   KOT / KDS;
-   local backup / restore;
-   multi-device operation over the restaurant's own LAN;
-   other local-only capabilities that do not consume Kumkaj
    infrastructure.

Do **not** charge for things that cost Kumkaj essentially nothing to
host, such as number of employees, menu items, tables, local orders,
local devices on a LAN, inventory features, KOT, or local reports.

A restaurant may run locally for years, never pay Kumkaj, and still
have a functioning system. Local data remains owned by the restaurant.

### Kumkaj Cloud --- Yearly configure (same sheet for all four products)

Cloud is optional. Customers who want hosted sync/backup configure a yearly
live cloud — see [`CLOUD_PLANS.md`](CLOUD_PLANS.md). Customer-facing knob
(owner decision 2026-12-21; speed is no longer sold, since only data sent
costs and the quota already bounds it):

-   **Storage quota** (₹5,000/yr for 10 GB, ₹300 per extra GB, or Custom);
-   **Remote-agent sales** (Gotigin → agent commission on selling
    price; not a shop SKU — see `CLOUD_PLANS.md` §2.4). Onsite support is
    a per-job fee agreed with the customer, not a commission (§2.6).

Cloud means **live** replication of the shop’s logical database (local
SQLite remains source of day-to-day truth; cloud is the hosted replica).
Do not sell batch-only intervals as the difference between configurations.

Related cloud-only capabilities (as implemented over time) sit behind
plan membership, for example:

-   cloud synchronization over WAN;
-   automatic encrypted cloud backup / restore from cloud;
-   remote access / owner dashboard;
-   cross-branch cloud reporting and remote sync monitoring;
-   authenticated cloud APIs;
-   optional **Cloud SMS** and similar — see
    [`SMS_MESSAGING.md`](SMS_MESSAGING.md); local SIM / modem paths stay
    free of Kumkaj Cloud charges (operator airtime only).

Internally Kumkaj may meter many resources. Externally: **free local
product; paid yearly cloud plan for quota + bandwidth; same plans for
everyone.** List prices are **tax-exclusive (raw)**; GST/VAT/sales tax
is applied at checkout by the **billing gateway** per buyer country —
see [`CLOUD_PLANS.md`](CLOUD_PLANS.md). Lifecycle (grace, retrieve,
delete) lives there too, not as scattered claims here.

Optional later services (SSO, on-premise managed deployments, custom
integrations) may exist as contracted offerings under **Custom** or as
add-ons that still require live cloud or Custom. They must **not** be advertised as
already implemented until evidence exists, and they must not reintroduce
feature-tier gating of the free local product.

### What this replaces

| Earlier plan | Current decision |
| --- | --- |
| Community Edition as a limited free tier | Full local Kumkaj free forever |
| 14-day Professional evaluation | Removed --- no trial of local software |
| Annual Professional / Enterprise entitlement | Replaced by configure live cloud / support-only / Custom ([`CLOUD_PLANS.md`](CLOUD_PLANS.md)) |
| Feature unlock by edition | Local features free; cloud quota + bandwidth billed |
| Branch / device ceilings as the main paid limit | No device caps; scale via cloud quota + bandwidth |
| “Activation” one-time gate as the primary SKU | Superseded by yearly cloud membership (Free forever + configure live cloud / support-only / Custom) |

------------------------------------------------------------------------

## 22. Safe Commercial / Cloud Continuity Principle

Billing and cloud account state must never hold a restaurant's
operational data hostage.

Non-negotiable rule:

> Stopping, pausing, or failing to pay for Kumkaj Cloud must not delete
> restaurant data or make the restaurant unable to access, operate, or
> export its own local information.

When cloud service is unavailable, unpaid, or deliberately stopped:

-   full local / offline operation continues;
-   cloud sync, remote dashboard, and other cloud-only controls pause
    (new cloud uploads may stop; retrieve rules in
    [`CLOUD_PLANS.md`](CLOUD_PLANS.md));
-   unsynchronized local events remain preserved for later reconnect;
-   local backups and exports remain available;
-   restoring cloud service resumes cloud features without destructive
    migration or data loss.

There is no “trial expiry that locks the POS.” Local Kumkaj does not
expire. Cloud billing affects cloud infrastructure only. Cloud data
deletion timing after subscription end is defined in
[`CLOUD_PLANS.md`](CLOUD_PLANS.md) — never immediate wipe at expiry.

------------------------------------------------------------------------

## 23. India-First, Without Locking the Architecture to India

**India-first is not India-only.** India is the first market, the source
of the default seeds, and where the first users are — the audience is
the world. Every default below is a starting point a shop can change,
never a restriction baked into the domain model. Any agent or developer
working on Kumkaj must treat a hard-coded Indian convention as a bug
unless it is genuinely India-statutory (and §23's country-pack paragraph
below limits even those claims).

The initial market is India and the product can be seeded with:

-   INR;
-   common cash/card/UPI payment recording;
-   India-friendly restaurant workflows.

However, currency and fiscal configuration should remain
per-business/configurable so the domain model is not unnecessarily
India-only.

The same rule applies to **measurement**. Shops measure parcels and
goods in the units their trade and country already use, so every
Kumkaj product ships **standard units with exact standard
conversions** and lets the shop define **custom units based on a
standard unit directly or indirectly** (through other custom units),
with books recording only each family's canonical anchor. Canonical
doctrine — families/anchors, chained custom units, loops and
cross-family refusal, entry/display conversion, and why currency is
not a unit: [`UNITS_AND_CONVERSIONS.md`](UNITS_AND_CONVERSIONS.md).
Trade constants around measurement (volumetric divisor, weight-slab
rounding, tax rates, pay-rail labels) stay **shop settings with
sensible local defaults**, not constants in code; each app's own doc
owns its defaults (e.g. Moklanjo's booking desk: cm + kg, ÷ 5000,
round up to 0.5 kg).

This is now implemented as **country packs** (`apps/moklanjo/src/fiscal.rs`).
A pack carries the tax system and its name (VAT, GST, sales tax, IVA,
BTW, SST, consumption tax — or a custom label), the pricing mode
(**`{tax} inclusive`** when quoted totals already include that tax vs
**`{tax} exclusive`** when tax is added on top — e.g. GST inclusive /
GST exclusive), the usual rates, any receipt split such
as India's CGST/SGST, the instant-pay rail label (UPI, Pix, PayNow, FPS,
Interac), the business-id label (GSTIN, VAT number, ABN, EIN, TRN) and the
date-order default. Clock appearance (24-hour vs 12-hour) is a separate
shop preference that survives a country change. India remains the default
pack, so seeding the product for its first market costs an existing shop
nothing.

Under **inclusive**, the charged total does not grow: tax is
*extracted* for the receipt (taxable value + tax = same total). Under
**exclusive**, tax is *added on top* of net prices. The tax name
on the pack does not change which arithmetic mode applies.

A country pack is seller-facing wording plus arithmetic defaults. It is
**not** a statutory filing engine. Kumkaj still does not claim
GST/e-invoicing, clearance e-invoicing, fiscal-printer support or any
other statutory compliance — in India or anywhere else — until those
exact workflows have been implemented, tested and appropriately
reviewed. The rates in a pack are starting points a seller edits, and
the seller remains responsible for their own filings.

The same “first market, not only market” rule applies to **language**.
Every Kumkaj app ships its static interface — labels, headings,
buttons, placeholders, hints, help text, the setup and lock screens —
fully translated for **every language in that app’s catalogue**
(`LANGUAGES` in `src/locale.rs`): English, India’s scheduled and
widely used languages (Hindi, Bengali, Telugu, Marathi, Tamil, Urdu,
Gujarati, Kannada, Malayalam, Odia, Punjabi, Assamese, Maithili,
Sanskrit, Kashmiri, Nepali, Sindhi, Konkani, Dogri, Manipuri,
Santali, Bodo, plus Bhojpuri, Awadhi, Magahi, Chhattisgarhi,
Rajasthani, Tulu, Kokborok, Mizo, Khasi, Goan Konkani, Tibetan),
South Asian neighbours, and a worldwide set (Chinese, Japanese,
Korean, Arabic, Hebrew, major European / African / American
languages, and more — about **110 picker entries**). On first launch
an app follows the device language; after that the per-device choice
wins. What an owner types — item names, party names, the shop’s own
name — is always shown exactly as typed. Generated books text
(receipt lines, day-book composition) is data, not chrome.

Each app owns its dictionary in its own `src/locale.rs` plus
`translations/<code>.tsv` packs (copy-then-diverge, §1–2 — there is
no shared Kumkaj core to translate once). `en()` is the English
source; every other catalogue language has a full TSV. A test in
every app (`every_catalogue_language_translates_every_key`) and the
packaging gate (`scripts/check-ui-translations.sh` via
`load_kumkaj_env`) fail if any static string is missing in any pack,
so a **new label must land with all of its translations** (scaffold +
fill — see `docs/DEV.md` § Languages). Aliases such as Portuguese
(Brazil) and Cantonese read another pack’s table.

Right-to-left languages (Arabic, Urdu, Persian, Hebrew, Dhivehi,
Pashto, Sindhi, Kashmiri, …) get real RTL rendering: Makepad shapes
the script and runs the Unicode bidirectional algorithm, and each app
right-aligns its static text and input fields while such a language
is active, restoring the designed alignment when switching back to
LTR. The window layout itself is deliberately not mirrored.

------------------------------------------------------------------------

## 24. UX Direction

An early capability map included a desktop dashboard/sidebar with areas
such as:

-   Dashboard
-   POS
-   Orders
-   Kitchen / KDS
-   Menu
-   Inventory
-   Billing
-   Customers
-   Reports
-   Settings
-   Users
-   Plugins

This should be treated as a **capability map**, not a requirement that
every user sees every module all the time.

Home and chrome should follow what the entity enabled and who is signed
in: sell/credit for a counter; tables/orders when food floor is on; KDS
for kitchen staff; books/reports for owners; organization and branch
controls when multi-branch is in use.

The interface should therefore be **role-aware and
capability-aware**.

**Design belongs to each product (2026-10-23).** Kumkaj apps do not
share a look or a flow. Each concrete product gets the design that gives
its own users the best experience; looking like a sibling app, or not,
is never a goal. What every app shares is the principles (this document)
and the technical lessons in [`DESIGN.md`](DESIGN.md) /
[`DEV.md`](DEV.md). When studying competitors and client material, the
aim is to **learn and do better**: cover all or most of the useful
features the best apps in that trade offer (cloud-only features aside
until Kumkaj Cloud), and design them for speed and clarity at the point
of work — not to clone their screens.

------------------------------------------------------------------------

## 25. Current Technical Direction

The current Kumkaj implementation is being developed as a **native Rust
application using Makepad**.

Current project structure is one **common workspace** holding several
independent concrete apps (see §1 — the workspace is the only shared
thing; there is no Kumkaj core crate):

``` text
workspace/
    ├── Cargo.toml          (workspace membership only — no shared product code)
    ├── vendor/makepad/     (Makepad 2, path-dep for every app)
    ├── apps/
    │   ├── moklanjo/       (Moklanjo — owns all of its code under src/,
    │   │                    its packaging and installers under scripts/)
    │   └── khaynjo/        (Khaynjo — the same, its own)
    ├── tools/              (per-app dev launchers)
    └── scripts/            (shared build/packaging tooling; names no app)
```

Each app declares the same Makepad 2 path-dep and similar libraries in
its own `Cargo.toml`, because BOS apps have similar requirements. No
app depends on another app or on any Kumkaj shared crate, so a change
in one app cannot impact another.

### Makepad version and source of truth

Kumkaj targets **Makepad version 2** from the official repository
**`main` branch** (`https://github.com/makepad/makepad.git`), **not** the
`dev` branch.

Important discipline:

-   Prefer APIs, widgets, DSL patterns, and Studio workflows that match
    the checked-out **Makepad 2 / `main`** revision used by this
    workspace.
-   Treat much of Makepad's older public material carefully: docs,
    tutorials, blog posts, and many examples still reflect **version 1**
    patterns and are often **deprecated or misleading** for current
    work.
-   When docs and live `main` code disagree, **the `main` source and the
    locked Cargo revision win**.
-   Do not copy v1 app structure, live macros, or widget idioms into
    Kumkaj without verifying them against the current Makepad 2 tree.
-   Pin/update Makepad deliberately; keep Kumkaj and Makepad Studio on
    compatible `main` revisions when possible.

### Recommended live-dev workflow (Cursor)

Primary coding stays in **Cursor**. For source ↔ UI live iteration, run:

```bash
cargo moklanjo-dev
```

which is an alias for:

```bash
cargo run -p kumkaj-moklanjo -- --hot --remote
```

Meaning of the flags:

-   `--hot` — watches `script_mod!` Splash DSL and applies UI changes on
    save without a full recompile (Rust/struct/`#(...)` placeholder
    changes still need a rebuild/restart).
-   `--remote` — enables the localhost remote control surface and the
    in-app Tweaker (**F12**) for live visual inspection/editing of the
    running UI.

Notes:

-   `--devtools` is **not** a Makepad flag on current `main`; it can be
    omitted.
-   **Makepad Studio** remains useful for Studio-centric or agent/remote
    bridge workflows, but it is a second editor. For day-to-day Kumkaj
    coding in Cursor, `cargo moklanjo-dev` is the more convenient path.
-   There is also a Cursor/VS Code task: **Kumkaj: live (--hot --remote)**.

Makepad Studio is tooling. **Kumkaj is the brand**; Moklanjo, Khaynjo, Kirano and Tabiyat are the products.

The product architecture should not be distorted merely to accommodate a
development-tool issue.

------------------------------------------------------------------------

## 26. Data Architecture Principles

Regardless of the final implementation details, the business domain
should clearly distinguish concepts such as:

-   organization;
-   branch/outlet;
-   device;
-   user/staff member;
-   role/permission;
-   menu/category/item/modifier;
-   customer;
-   customer credit balance and ledger entries;
-   table;
-   order/order item;
-   kitchen ticket;
-   payment (including credit settlement);
-   invoice;
-   sale Applied Total (`lines_total`) / rounding / Rounded Total
    (`total`) accounting identity;
-   sale revision history (append-only previous snapshots with actor,
    timestamp and reason);
-   inventory item;
-   stock movement;
-   purchase;
-   expense;
-   audit event;
-   synchronization/outbox event;
-   **triple timestamps** on books entries — user/business time
    (`user_at`), device write time (`device_at`), and cloud accept time
    (`server_at`, empty until synced). Stored as year-first RFC3339;
    bills/receipts/chrome use the shop’s date-order and 12h/24h
    appearance settings without rewriting storage.

Even the smallest deployment can use a subset of this model. Designing
branch and organization boundaries properly early prevents multi-branch
support from becoming a rewrite later.

**Identity (all of the above):** every entity's uniqueness is decided
by its **UUID (`id`)**, never by name — names are display labels /
aliases that may repeat and may be renamed without touching history.
Canonical doctrine: [`IDENTITY_AND_NAMES.md`](IDENTITY_AND_NAMES.md).

------------------------------------------------------------------------

## 27. Reliability Rules

Kumkaj is dealing with real businesses and money. The following should
be treated as non-negotiable engineering principles:

1.  A completed sale must not disappear after restart.
2.  Internet loss must not stop ordinary local billing.
3.  Cloud failure must not destroy or block local POS data.
4.  Duplicate clicks/retries must not accidentally duplicate financial
    transactions.
5.  Migrations must be versioned and recoverable.
6.  Backup restoration must actually be tested.
7.  Financial and important operational corrections must remain
    traceable.
8.  Error handling should preserve the cashier's work whenever possible.
9.  Data from one organization/branch must not leak into another.
10. Features can be delayed; data integrity should not be traded away to
    meet a deadline.

------------------------------------------------------------------------

## 28. Security and Privacy Baseline

Important previously established principles include:

-   least-privilege access;
-   secure password hashing;
-   owner authentication with stronger options such as passkeys where
    appropriate;
-   staff PINs designed for fast local access but protected against
    trivial abuse;
-   TLS for cloud communication;
-   secrets kept out of source code/logs;
-   tenant/organization isolation;
-   safe handling of customer data;
-   no unnecessary card data;
-   encrypted backup/cloud transport;
-   structured audit/security events;
-   owner-controlled export.

Production restaurant data should not automatically become AI training
data.

------------------------------------------------------------------------

## 29. Extensibility

Kumkaj should be capable of growing through optional
modules/integrations rather than accumulating hard dependencies.

Longer-term areas include:

-   raw ESC/POS;
-   cash drawers;
-   scanners;
-   weighing scales;
-   customer displays;
-   advanced label printing;
-   delivery aggregators;
-   payment-provider integrations;
-   advanced recipe/production inventory;
-   wastage and forecasting;
-   loyalty;
-   advanced approvals;
-   fraud/anomaly detection;
-   GST/e-invoicing modules;
-   custom APIs;
-   enterprise SSO;
-   on-premise deployments;
-   organization-level analytics.

These are **roadmap directions**, not claims that they already exist.

------------------------------------------------------------------------

## 30. Progressive enablement

Complexity is additive capability **within** each concrete Kumkaj
product. Separate store listings / package ids under the brand are fine;
so is each product having its own duplicated, independently-evolving
code (see §1 — there is no Kumkaj core to keep in sync).

Typical progression (within a product; food tools only when that
product enables them):

1.  **Sell + credit + day totals** — catalogue, pay/credit, receipt,
    who still owes; tables/KDS/team/branches/cloud off.
2.  **Structured ops** — categories, stock, expenses, reports, printing
    as needed.
3.  **Tables & kitchen** — Khaynjo ships Floor, KOT/KDS, stations and
    waiter/kitchen roles on the Restaurant venue; a shop hides Floor /
    Kitchen from Settings → Sidebar or Team rights when a counter never
    uses tables. Other products leave this pack off.
4.  **Team and control** — staff, permissions, approvals, audit, backup.
5.  **Extra tills and multi-branch** — LAN clients on the shop's own
    Wi‑Fi; one local server per branch (§5) + snapshot roll-up.
6.  **Optional Kumkaj Cloud** — WAN sync, remote visibility, hosted
    backup via yearly configure live cloud / support-only / Custom
    ([`CLOUD_PLANS.md`](CLOUD_PLANS.md)). Same sheet for all four products;
    heavier use means a higher plan. Each branch still runs free local
    Kumkaj. Cloud is additive, never required for counter service.

------------------------------------------------------------------------

## 31. What Kumkaj Should Avoid Becoming

Kumkaj should not become:

-   a cloud-only POS that stops when the internet stops;
-   an enterprise ERP forced onto a tiny shop or personal books;
-   a simple cash register that large restaurants immediately outgrow;
-   a collection of unrelated modules with inconsistent workflows;
-   a **Kumkaj core** — shared product/business code, a shared books
    engine, or a shared crate that every app depends on, so that serving
    one app forces changes (and regressions) in the others. Per-app
    duplicated code is *not* on this list: duplicating and diverging is
    the preferred way to reuse (see §1);
-   a single vague “works for everyone” SKU that forces owners to invent
    meaning before they can work;
-   a system where cloud billing failure or unpaid cloud usage threatens
    local data or local POS;
-   a crippled “free” product that withholds core local capabilities to
    force a subscription;
-   a system where financial history can be silently edited without
    retaining who/when/previous values;
-   a product that claims hardware/regulatory integrations before they
    are actually tested;
-   a UI designed around feature count instead of service speed.

------------------------------------------------------------------------

## 32. Product North Star

A useful way to judge Kumkaj is:

> **Does each concrete product feel purpose-built on first open — and
> can that product's own code still carry that owner as the entity grows
> (ops depth, branches, optional cloud), without changes to any other
> app?**

If the answer remains yes, the brand and architecture are moving in the
intended direction.

The smallest entity should receive simplicity, speed and reliability in
*their* product.

The largest entity should receive scale, control, visibility and
integration without abandoning the same brand family or local ownership.

Neither should have to sacrifice ownership of their data or the ability
to operate locally. Neither should have to pay for software capability
they can run on their own machines; payment applies to Kumkaj Cloud
resources they actually consume.

------------------------------------------------------------------------

## 33. Immediate Development Focus

**Current ship focus: Moklanjo** — see
[`MOKLANJO.md`](../apps/moklanjo/docs/MOKLANJO.md) and [`USE_CASES.md`](../apps/moklanjo/docs/USE_CASES.md).

Harden the concrete courier BOS that already ships (booking desk, AWB
label, rates/slabs, tracking/manifest/COD, LAN `/book` + `/track`). Deepen
reliability, money correctness, and packaging — not a greenfield desk.
Do not extract shared crates: when another brand product needs the same
logic, copy Moklanjo's code into that product and let it diverge (Khaynjo
was built exactly this way). Food tables/KOT live in Khaynjo, not Moklanjo.

**Existing Makepad codebase** carries day book, booking desk, parties, bank,
expenses, P&L, Account/Cash booking tags, units, and ESC/POS / OS document
print delivery. Treat courier-named UX and desk ops as the product work —
not a second generic “any entity” SKU. Books checklist:
[`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md); IA: [`DESIGN.md`](DESIGN.md).
Cloud and statutory e-invoicing remain optional later; cash-drawer kick
is still later (§12).

At every stage, keep these in view:

**Would this concrete product feel purpose-built on first open?**\
**Would this product's own code still carry a complex multi-branch entity?**\
**Are we keeping this change inside this one app — copying/duplicating
code where needed, never creating or changing a Kumkaj core that would
affect another app?**\
**Does the software adapt to the user — or is the user forced to adapt
to the software?** (§2)

That is the central design discipline for Kumkaj.
