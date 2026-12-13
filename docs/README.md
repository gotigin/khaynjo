# Kumkaj

> **Split note (2026-12-13).** This repository holds **Khaynjo** only (`gotigin/khaynjo`).
> The documents in this folder were written when Khaynjo, Moklanjo, Kirano, Tabiyat and
> the Kumkaj brand site shared one workspace, and they are kept here unchanged. Where
> they name a sibling product or a path such as `apps/moklanjo/…`, that code now lives in the
> sibling's own repository (`gotigin/moklanjo`, `gotigin/kirano`, `gotigin/tabiyat`, `gotigin/kumkaj`).
> The scripts in this repository act on Khaynjo only.

Kumkaj (kumkaj.com) — brand for a **family of concrete business operating system apps**. Local-first on Makepad 2. **Current focus: [Moklanjo](../apps/moklanjo/docs/MOKLANJO.md)** — full courier-agency BOS (books + booking desk, AWB/barcode, tracking as the app can own them); Khaynjo (restaurant OS) is the second concrete product. **The only shared thing is the common workspace** — same Makepad 2 and similar libraries, because BOS apps have similar requirements. There is **no Kumkaj core / shared product code**: each app owns duplicated, independently-evolving code, so a change in one app never impacts another (vision §1–2). **Software should adapt to users — not the other way around.**

**Workspace layout:** this `docs/` folder holds only **global** doctrine (vision, business-books concepts checklist, DEV, DESIGN). Each app owns its product code, docs and launch scripts: `apps/<app>/` (e.g. [`apps/moklanjo/docs/`](../apps/moklanjo/docs/MOKLANJO.md)). Root `scripts/` are build/packaging tooling only, parameterised per app (KUMKAJ_APP_DIR / app env files) — never product logic; fork a script per app rather than let one app's tooling change break another.

## Documentation system (read before adding or moving a doc)

All Kumkaj apps get their core ideas and vision from Kumkaj. Docs are
therefore organised by **scope**, with one canonical source per idea:

| Scope | Lives in | Contains | Examples |
|-------|----------|----------|----------|
| **Kumkaj-wide** | root `docs/` | Ideas, vision, principles and concepts that apply to every current/future app | Vision, [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md) (books concepts), [`UNITS_AND_CONVERSIONS.md`](UNITS_AND_CONVERSIONS.md), [`IDENTITY_AND_NAMES.md`](IDENTITY_AND_NAMES.md) (UUID identity, names as aliases), [`DESIGN.md`](DESIGN.md) (work-surface law), [`DEV.md`](DEV.md) (platform/agent rules), [`PRODUCTION_STATE_FOR_OFFLINE_USAGE.md`](PRODUCTION_STATE_FOR_OFFLINE_USAGE.md) (LAN pilot readiness for both apps), [`LAN_QUICK_START.md`](LAN_QUICK_START.md), [`SMS_MESSAGING.md`](SMS_MESSAGING.md) (SMS delivery: Local SMS through the shop's own phone — in all four apps; paid Cloud SMS — planned), [`MULTI_SERVER_MESSAGING_WAVE.md`](MULTI_SERVER_MESSAGING_WAVE.md) (tracker of the 2026-12 wave: several shops per install, cloud per shop, messaging — what is done, what is left, what needs the owner), [`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md) (what is pending now and what is pending per the plan for all four apps, the cloud services, the five websites, messaging and translations to be production ready — with who does each item and the order of the gates), [`CLOUD_PLANS.md`](CLOUD_PLANS.md) (Free forever + configure live cloud / support-only / Custom — same for all four products), [`CLOUD_AND_SYNC_DISCUSSION.md`](CLOUD_AND_SYNC_DISCUSSION.md) (Auth/sync engineering notes), [`WEBSITES.md`](WEBSITES.md) (kumkaj.com, moklanjo.com, khaynjo.com as Makepad 2 fullpage apps under `sites/`: architecture, agent preview loop, claim gates, owner inputs) |
| **App-specific** | `apps/<app>/docs/` | That trade's instantiation only: product brief, state, build plan, discovery evidence, tutorials, acceptance checks | [`MOKLANJO.md`](../apps/moklanjo/docs/MOKLANJO.md), [`MOKLANJO_CLIENTS_REQUIREMENTS.md`](../apps/moklanjo/docs/MOKLANJO_CLIENTS_REQUIREMENTS.md), [`COURIER_RESEARCH.md`](../apps/moklanjo/docs/COURIER_RESEARCH.md), [`KHAYNJO.md`](../apps/khaynjo/docs/KHAYNJO.md), [`KHAYNJO_CLIENTS_REQUIREMENTS.md`](../apps/khaynjo/docs/KHAYNJO_CLIENTS_REQUIREMENTS.md), [`RESTAURANT_RESEARCH.md`](../apps/khaynjo/docs/RESTAURANT_RESEARCH.md), [`MOKLANJO_WEBSITE.md`](../apps/moklanjo/docs/MOKLANJO_WEBSITE.md), [`KHAYNJO_WEBSITE.md`](../apps/khaynjo/docs/KHAYNJO_WEBSITE.md) |
| **App code** | `apps/<app>/src/` | That app's own implementation of the root ideas (no shared code, vision §1) | `apps/moklanjo/src/fiscal.rs`, `apps/khaynjo/src/store.rs` |

**Placement rules**

1. If an idea applies to more than one app — or would apply to a
   future app — its canonical text goes in root `docs/`, even if it
   was first discovered while building one app (e.g. units/chained
   conversions were first shipped in Moklanjo and now live in
   `UNITS_AND_CONVERSIONS.md`).
2. An app doc states only that app's defaults, labels, state and
   status for the idea, and **links** to the root doc. Never restate
   root text in an app doc — duplicated docs drift (the opposite of
   code, where duplication is preferred to coupling).
3. Discovery evidence stays with the app that discovered it
   (checklists, tutorials, market research), with a scope note
   pointing at the root concept it evidences. Evidence is not
   doctrine for other apps.
4. Only create a new root doc when a Kumkaj-wide topic is large and
   has no canonical home in the vision / `BUSINESS_BOOKS.md` /
   `DESIGN.md` / `DEV.md`. Otherwise extend the existing home and
   link. Keep this index updated in the same change.
5. When a root idea changes, update the root doc once, then update
   each affected app's own code/doc separately, app by app.

Offline use is free forever on the device. Extra tills are optional LAN joins. Cloud / ESC/POS / statutory e-invoicing are optional later.

**Moklanjo shell:** Day book · Booking · Pay out · More ([`MOKLANJO.md`](../apps/moklanjo/docs/MOKLANJO.md), [`DESIGN.md`](DESIGN.md), [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md)).

**UI:** Stitch *Tactile Countertop* (cool surface, navy chrome, terracotta accents). See [`DESIGN.md`](DESIGN.md); full pack at `../../stitch_tactile_countertop_design_system/`. Makepad 2 button selection + label rules for agents: [`DEV.md`](DEV.md) § Makepad 2 UI faces (agent guide). **Long work (pair, open books, find printers, backup, …):** replace the start CTA with **Progress + Cancel** and never block the UI thread — [`DEV.md`](DEV.md) bug **7b**, `.cursor/rules/busy-action-chrome.mdc`.

**Auth:** Owner hosts the shop; Staff unlock with their own PIN (or optional login) and owner-defined role title. Sale authorship is immutable. Extra tills pair on the outlet Wi‑Fi when the shop allows them — see [`DEV.md`](DEV.md).

**Package ids:** production `com.moklanjo` · development `com.moklanjo.debug` (labels Moklanjo / Moklanjo Dev). Same reverse-DNS id on Android, desktop data dirs, and (when signed) Apple bundles. Details and per-OS paths: [`DEV.md`](DEV.md) § Development vs production env.

**Scale**

- Every launch: language (platform default) + Server/Client on one screen ([`DESIGN.md`](DESIGN.md))
- **Offline cloudless LAN:** one install may hold **several** local Servers — each shop its own books file, **one open at a time** (owner decision 2026-12-05, replacing "one Server per install"). Server Mode: no shop yet → create it; one → open it; several → pick from the list. Works with no internet — not a cloud feature. Separate OS users still get separate data dirs.
- Shop device by default (extra tills off). Allow extra tills in Settings when another phone should sell.
- Tables & kitchen (tables, KOT) belong to Khaynjo (restaurant OS) — not shipped in Moklanjo
- Categories, named tax rates, modifiers on rates/items; Inventory & purchases when needed
- Parties: identity is UUID (names are aliases and may repeat) — [`IDENTITY_AND_NAMES.md`](IDENTITY_AND_NAMES.md); roles (Consignor / Carrier / …) may combine on one id; AR and AP stay separate with a net “who owes whom” view — [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md)
- Offline multi-outlet: every outlet is its own Server with its own books — several on one install, or a device / OS user per outlet (two outlets trading at the same hour need two devices). Nothing is shared between outlets; compare via exported day snapshots / roll-up (vision §5). Owner wipe of local data: Settings → Backup (records / shop setup / screen prefs), same categories as Windows uninstall, for the open shop only — a PIN proves ownership of one shop.
- A write-only sync outbox records each sale for a future Kumkaj Cloud drain; nothing reads that queue yet. Cloud syncs the shop books — extra tills are not a different cloud product.
- Books rows keep three clocks: user/business time, device write time, and cloud accept time (empty until synced) — see [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md).

**Country packs**

Apply a country in Settings to set the tax name and maths (VAT · GST · sales tax · IVA · BTW · SST · consumption tax), its usual rates, the instant-pay rail (UPI · Pix · PayNow · FPS · Interac · …), and the business-id label (GSTIN · VAT number · ABN · EIN · TRN · …). Prices can include tax or have it added at the till. Kumkaj does the arithmetic and wording only — **no statutory e-invoicing, fiscal printers, or tax filing** anywhere. Each app implements packs in its own `src/fiscal.rs` (e.g. [`apps/moklanjo/src/fiscal.rs`](../apps/moklanjo/src/fiscal.rs)); canonical wording: vision §23.

**Sell cart totals**

- Line: **Actual** (`@ × qty`) and **Applied** (editable; defaults to Actual)
- Bill: **Actual Total**, **Applied Total**, **Rounded Total** (editable charge; defaults to Applied)
- Tax at finalize: **Tax inside price** (extract taxable value + tax from the same charged total) or **Tax added at till** (add tax on top so the guest pays more). Tax *name* (GST / VAT / …) is the country pack label — separate from this mode.

**Ship:** see [`DEV.md`](DEV.md) packaging + publish checklist. Websites: **https://kumkaj.com** (`../web/kumkaj/`) · **https://moklanjo.com** (`../apps/moklanjo/web/`) · **https://khaynjo.com** (`../apps/khaynjo/web/`) — plan in [`WEBSITES.md`](WEBSITES.md). The App Store listing waits until a Mac is here to build and sign. iOS and macOS stay in the product, and the Apple code stays in the tree.

See [`MOKLANJO.md`](../apps/moklanjo/docs/MOKLANJO.md) (courier product), [`MOKLANJO_CLIENTS_REQUIREMENTS.md`](../apps/moklanjo/docs/MOKLANJO_CLIENTS_REQUIREMENTS.md) (courier client checklist), [`COURIER_RESEARCH.md`](../apps/moklanjo/docs/COURIER_RESEARCH.md), [`KHAYNJO.md`](../apps/khaynjo/docs/KHAYNJO.md) (restaurant product), [`KHAYNJO_CLIENTS_REQUIREMENTS.md`](../apps/khaynjo/docs/KHAYNJO_CLIENTS_REQUIREMENTS.md) (restaurant client checklist), [`RESTAURANT_RESEARCH.md`](../apps/khaynjo/docs/RESTAURANT_RESEARCH.md), [`PRODUCTION_STATE_FOR_OFFLINE_USAGE.md`](PRODUCTION_STATE_FOR_OFFLINE_USAGE.md), [`KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md`](KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md), [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md), and [`DEV.md`](DEV.md).
