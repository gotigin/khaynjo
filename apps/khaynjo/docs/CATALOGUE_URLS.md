# Khaynjo catalogue URLs (`/v1/catalogue`)

> Packs **configure** a shop (menu + `shop_defaults`) for the same Khaynjo
> app — they do not justify hardcoding one client’s face into the binary.
> Agents: [`docs/CLIENT_TEMPLATES_AND_SETUP.md`](../../../docs/CLIENT_TEMPLATES_AND_SETUP.md).

Remote shop starters (menus + optional shop defaults) live on the **product
base**, not inside the install binary. Fonts stay packaged; catalogue photos
and named templates download after Server is chosen on first onboard.

Sibling apps reuse the same path grammar with their own host
(`moklanjo.com`, `kirano.shop`, `tabiyat.shop`). The list is public.
A paid, gated catalogue is a later feature; this document does not describe
a private code.

## Namespace

```text
https://khaynjo.com/
  download/                 # installers (planned)
  privacy/  terms/ …
  v1/
    catalogue/              # this feature — bump only `v1` on breaking changes
```

Default base (override with `KHAYNJO_CATALOGUE_BASE`):

```text
https://khaynjo.com/v1/catalogue
```

**In-repo static tree (same Firebase deploy as the Makepad site):**
`sites/khaynjo/static/v1/catalogue/` — layered onto the wasm package by
`./sites/khaynjo/scripts/deploy-firebase.sh` so
`https://khaynjo.com/v1/catalogue/…` sits on the same host as `/`,
`/privacy` (formatted from `apps/khaynjo/docs/PRIVACY.md`), and `/terms`.
Config: `sites/khaynjo/firebase.json`.

Offline / staging tests: `KHAYNJO_CATALOGUE_DIR` may point at that folder (or
any mirror with the same layout) so the app reads files without HTTP.

## Public vs client packs (do not mix)

**Public** (`/v1/catalogue/public/`) is only the **Khaynjo Full Template** photo
shelf. Anyone with the app can download it. Skip leaves an empty shop.

**Client packs** (Rajdhani and every other shop under
`catalogue/private-src/<client>/`) are **private**. They must never appear on
the public index or under `public/templates/<id>/`. Hand the folder to the
shop: **Settings → Brand → Shop templates → Import from this device**
(`template.json` + optional `shop_defaults.json`). Cloud login for private
packs is **not** in the app yet.

A 2026-11 design that retired “private catalogue codes” and used
`--public-rajdhani` put Rajdhani on the live public CDN by mistake — that
path is **forbidden** in `publish-catalogue.sh` (2026-12-17). Staging or
deploying a client pack to public is a product bug.

| Template | What | Where |
|---|---|---|
| **Khaynjo Full Template** | Full dish photo shelf (`kind: shelf`) | `public/index.json` → `khaynjo-items` only |
| **Client pack (e.g. Rajdhani)** | That shop’s menu + `shop_defaults.json` | `catalogue/private-src/<client>/` → **Import from this device** only |

Rajdhani is **not** shipped under `assets/templates/` and **not** on the
public CDN. Authoring: `apps/khaynjo/catalogue/private-src/rajdhani/`. The
install binary has no prestored Rajdhani menu or staff names.

Menu photos for Rajdhani: `apps/khaynjo/scripts/fix-rajdhani-images.sh`
(bash + jq) is the assign table: one row per category and dish, each decided
by looking at the picture. After a menu edit, add the rows, run the script,
then `--check` (product-cert `--tier=fast` runs it) and
`cargo test -p kumkaj-khaynjo menu_templates` — do **not** publish the pack
to public.

State on 2026-12-17: 9 categories + 121 dishes = 130 rows; 112 with a photo,
18 empty on purpose (their tiles show initials). The rule, written at the top
of the script: a row gets a photo only when a customer who orders it gets the
food in the picture: the same main ingredient and preparation, or a named
variant (B.B.Q. / Schezwan tikka share the tikka photo). A dish that only
looks a bit alike does not count, and a dish nobody here can picture stays
empty. The empty ones are Surti egg kali (three), mixture, gotalo, moglai,
hangama, schezwan, tawa tikka, tawa fry cheese, B.B.Q. and boil fry sada;
chicken pathani and dana; mutton choki (dry and gravy); chicken and mutton
tawa rice. That pass changed 36 photos. Among them: shakshuka on egg kali, an
omelette on egg tawa tikka, naan beside paneer on butter roti, lollipops on
tangdi, a thali on fish live masala, continental fillets on pomfret, and
biryanis whose meat cannot be seen on the chicken biryanis.

`menu_templates::rajdhani_photos_match_the_dish` pins those rows and every
empty one. It also checks two rules on every row: the meat in the name
matches the photo (egg keema never gets mutton keema), and so does the kind
of dish (a roti shows a roti, a tawa rice shows rice).

A shop that imported Rajdhani earlier keeps the photos it has: Import never
replaces a dish's photo. To take a corrected one, open the dish, **Clear
photo**, save, and import the pack again. Import fills a photo only for a
dish that has none (2026-12-17; before that, a dish the shop already had was
skipped whole).

Pack `images/` holds the Rajdhani-only shots (see that folder’s
`SOURCES.md`). Twelve earlier shelf files whose pictures lied (empty pans as
kadai chicken, a raw egg as egg curry, …) were replaced in place — see
`assets/items/SOURCES.md`, which also lists the shelf files this pass found
doubtful. The rest of the shelf has not been checked picture by picture.

## Layout

```text
{base}/
  public/
    index.json                   # shelf only — never client packs
    templates/
      khaynjo-items/             # Full Template pointer (shelf)
        manifest.json
        template.json            # stub
    items/
      index.json
      {folder}/{file}.webp

# Not on the CDN — hand to the shop offline:
apps/khaynjo/catalogue/private-src/rajdhani/
  template.json
  shop_defaults.json
  images/{file}.webp
```

## `public/index.json` (schema 1)

```json
{
  "schema": 1,
  "templates": [
    {
      "id": "khaynjo-items",
      "title": "Khaynjo Full Template",
      "blurb": "Full public dish photo shelf (~1459 dishes). Optional — Skip leaves an empty shop.",
      "kind": "shelf",
      "bytes": 134542458
    }
  ]
}
```

`bytes` is the shelf size from its manifest. Client packs are **not** rows here.

## `manifest.json` (schema 1)

| Field | Meaning |
|---|---|
| `kind` | `app_template` or `shelf` |
| `visibility` | `public` for everything this script publishes |
| `applies_shop_defaults` | When true, onboarding applies pack-local `shop_defaults`. Menu import ignores it |
| `shop_defaults` | Relative path (usually `shop_defaults.json`) |
| `shop_defaults_id` | Legacy; unused — do not hardcode client ids in the app |
| `template` | `template.json` (empty for shelf) |
| `items_index` | For shelf: path to `public/items/index.json` |
| `bytes` / `files` | Download size + resume listing |

## App helpers

| Helper | URL |
|---|---|
| Public index | `{base}/public/index.json` |
| Public pack | `{base}/public/templates/{id}/` |

## Device cache

```text
{data}/catalogue/public/templates/{id}/
{data}/catalogue/public/items/
```

Downloads stage under `{dir}.part/` and resume on the next attempt (Cancel,
drop, crash, or re-Import). HTTP body reads poll Cancel between chunks with
short timeouts — a dead socket must not ignore Cancel for tens of seconds.
Brief `Network:` outages retry the current file in the same job so progress
can continue when the link returns; Import again still resumes from disk.
Missing shelf files are fetched several at a time (not one WebP RTT after
another) so a fast link is not idle on serial requests.

## Publish

```text
./apps/khaynjo/scripts/publish-catalogue.sh
```

Stages the Full Template + items shelf only. Strips leftover client packs under
`public/templates/`. `--public-rajdhani` / `--public=<folder>` are **refused**.
Deploy (owner approval): `./sites/khaynjo/scripts/deploy-firebase.sh --i-approve-firebase-deploy`.

Checks: `cargo test -p kumkaj-khaynjo --lib catalogue_remote` and
`cargo test -p kumkaj-khaynjo --lib staged_ -- --include-ignored`.

### Shop name and logo in a client pack (2026-11-14)

`shop_defaults.json` may carry `"shop_name"` (the venue title) and
`"logo_base64"` (the shop mark: a WebP / PNG / JPEG, base64). Applying via
**Import from this device** writes both — the Owner PIN screen and Set up
Khaynjo show them. Encode logos at most 512 px (`Store::VENUE_ICON_MAX_EDGE`):

```bash
# from the client's square logo (local/khaynjo/clients/<client>/…)
magick logo.jpeg -resize 512x512 -quality 88 logo.webp
# then set "logo_base64" in catalogue/private-src/<client>/shop_defaults.json to: base64 -w0 logo.webp
```

Do **not** publish that folder to the public catalogue.

## Export template — a client's own setup as a pack (2026-11-14)

We can't ask a client for every font size, KOT field and setting. They set the
shop up on their own device; the shop is then exported as a pack — the same
tree `catalogue/private-src/<client>/` holds — and that folder is handed to
new devices via **Import from this device** (never the public CDN). Khaynjo
only so far; how the client sends the file to us is still open (owner,
2026-11-14), so today the export runs on our side from their books:

```bash
# a copy is made first — opening books can upgrade them; theirs never change
./target/debug/kumkaj-khaynjo --export-template <books.sqlite3 | books folder> \
  apps/khaynjo/catalogue/private-src/<client>
./target/debug/kumkaj-khaynjo --check-template apps/khaynjo/catalogue/private-src/<client> \
  [path/to/another/pack]
```

Round-trip checks for **exported** packs (format 2) compare two private-src
trees — not `public/templates/`. The hand-written Rajdhani pack cannot pass a
content-hash photo round-trip: its rows name shelf photos (`shelf:…`), which
an export renames by content, and its `shop_defaults.json` is the older shape.

**Format 2.** Exported packs carry `"format": 2, "app": "khaynjo"` in both
files (`menu_templates::PACK_FORMAT`). Every new field is optional, so a
hand-written pack (format 0, like Rajdhani's) reads as before; an app refuses a
pack for another app or a newer format rather than half-apply it. Code:
`store_template.rs` (export, apply, lint, diff), `menu_templates.rs` (item
fields), `template_cli.rs`.

| File | Carries |
|---|---|
| `template.json` | categories (aliases, photo) and items: price (`price_paise` when not whole rupees), kind, on/off the menu, unit, group, **station**, **tax rate**, tax bps, stock tracked (never the count), reorder level, size / add-on groups, area prices, timings, allergens, recipe; uncategorised items under `items` |
| `shop_defaults.json` | `shop_name`, `logo_base64`; owner name / username; `staff` with their screens, rights and stations (**no PINs, no passwords**); `prefs` (the settings in `store::template_pref_keys()` — every `SHOP_PREF_KEYS` setting plus country and tax wording, document names, the Floor's look); `stations`, `tax_rates`, `units`, `unit_conversions`, `areas`, `tables` (area, waiter, layout), `schemes`; `bill_format`, `kot_format`, `print_formats` (layouts only); `payment_qr_base64`, `stamp_base64` |
| `images/` | menu photos, named by their content hash |

Stations, tax rates, areas, recipe items, scheme items and waiters are
**named**, never ids. Never in a pack: customers and suppliers, sales, money,
stock counts, the audit log, PINs and passwords, pairing and devices, a
device's printers and print routes, the device language.

**Applying** (`Store::apply_app_template_pack`) goes in order: stations, tax
rates, units, areas → menu → staff, tables, schemes, settings, faces, layouts,
QR and stamp. For each list the pack's list is the list: what the new shop has
and the pack lacks (seeded GST rates, T1–T24) is removed when nothing uses it,
switched off otherwise. A Menu → Templates import stays items-only.

**No PINs.** People come in without a PIN and cannot sign in until the Owner
gives each a first one: Team → pick the person → *Starting PIN* (shown only
while they have none) → Save (`set_first_staff_pin`, `BooksOp::SetFirstStaffPin`).
After that only they change it, as before. Clients learn who has a PIN from
`domain::PIN_ON_SERVER`, never from a hash.

**The guard.** `an_exported_shop_applied_to_a_fresh_shop_exports_the_same_pack`
sets up a demo shop with something in every section (plus a customer and a
sale), exports, applies to a fresh shop, exports again and requires identical
files — a field the export writes but the import drops fails it. A new
setting that changes what a shop looks like goes in `SHOP_PREF_KEYS` or
`TEMPLATE_PREF_EXTRA_KEYS` (and so into packs); a new kind of setup data gets a
pack field and a line in that test's shop.
