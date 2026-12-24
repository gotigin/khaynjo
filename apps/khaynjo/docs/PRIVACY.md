# Khaynjo privacy policy

_Last updated: 24 December 2026_

## Who we are

**Trademark:** Gotigin. **Company:** GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED.
**Brand:** Kumkaj. **Product:** Khaynjo — restaurant operating app.
Application id on Google Play: `com.khaynjo`. Website: [khaynjo.com](https://khaynjo.com).

## Local-first — what stays on your device

Khaynjo is built for **offline / local use**. Shop books — menu, tables, orders,
kitchen tickets, day book, sales, credit, staff, settings — are stored **on the
devices where you install Khaynjo**.

- You do **not** need a Khaynjo Cloud account to use the app locally.
- We do **not** require cloud sync for billing or day-to-day till use.
- Optional **Khaynjo Cloud** (live sync for one shop, a prepaid year priced
  by the storage you choose, or a Custom quote — see [`CLOUD.md`](https://github.com/gotigin/khaynjo/blob/main/apps/khaynjo/docs/CLOUD.md) and
  [khaynjo.com/shop](https://khaynjo.com/shop)) is separate and opt-in.

## What the app stores

Typical data on the device includes:

- Business setup (shop name, tax / country settings, printers)
- Menu, prices, photos you add
- Orders, payments, party credit, expenses, stock figures
- Staff names, roles, and **PIN / password hashes** (not plaintext PINs)
- Local backup copies under the app’s data folder

Uninstalling the Android app usually **deletes** this on-device data. To
**update**, use Google Play’s Update (or auto-update) — do **not** uninstall
and reinstall just to get a new version. Save a backup before you uninstall
on purpose or change phones.

## Backups you export

From Settings → Backup you can save a backup file (SQLite). That file is a
**full copy of the shop books** and is **not encrypted**. Treat it like the
cash box: store it only where the owner trusts (phone storage, USB, your Drive).
Anyone with the file can read trading history; short PIN hashes can be attacked
offline — change PINs if a backup leaks.

## What leaves the device

Data leaves the device only when **you** choose to, for example:

- **Save a backup copy…** / restore from a file you pick
- **Shop setup files** you save and send (for example to someone helping set up
  your shop): menu, prices, photos, tables, settings and staff names and roles
  — never PINs, passwords, bills or payments. A full setup file can also hold
  customer names and phone numbers; the copy you send for setup help does not.
  The file goes only where you send it.
- Share or print a bill / receipt (system share sheet or a printer you configure)
- Pair **extra tills on your shop LAN** (Server ↔ Client on your Wi‑Fi) — traffic
  stays on your network, not Khaynjo Cloud by default
- **Khaynjo Cloud** (opt-in): if you sign in (Settings → Khaynjo account or the
  Lock screen) and link this shop, encrypted sync traffic goes to Khaynjo’s
  cloud API for the books you chose to sync, under the plan you bought. This
  includes staff PIN **hashes** (never the PINs themselves), so a shop restored
  from the cloud opens with the PINs its team already knows; the cloud keeps
  them encrypted with a key held outside its database and gives them back
  only to the shop's own account. Sign-in passwords' hashes stay on the
  device. Sign out and unlink stop new sync. Account email / phone / OAuth identity for that
  login are processed by Firebase Auth for Khaynjo (project for khaynjo.com).
- Checkout on [khaynjo.com/account](https://khaynjo.com/account) (plan purchase)
  uses the billing provider you complete payment with; Gotigin does not store
  full card numbers in the Khaynjo books file.

We do not sell shop data or use it for advertising.

## This policy and the website

This is the **one** privacy policy for
the Khaynjo app and [khaynjo.com](https://khaynjo.com). Both present it as
**formatted Markdown** (headings, lists, links — not a source dump): the site
at [khaynjo.com/privacy](https://khaynjo.com/privacy), the app under
Settings → Privacy. Brand-level notes:
[kumkaj.com/privacy](https://kumkaj.com/privacy).

## Children

Khaynjo is a business till for restaurants. It is not directed at children.

## Contact / grievance

Under India's Digital Personal Data Protection Act, 2023:

- Support / privacy email: [support@gotigin.com](mailto:support@gotigin.com)
- Grievance officer: Mearaj Abdulaziz Bhagad, Director · [mearaj@gmail.com](mailto:mearaj@gmail.com)
- Address: C/O Mearaj AB, Gosiya Manzil, Darbargadh, Dhoraji, Rajkot, Gujarat 360410, India


## Changes

We may update this policy when the product changes. The “Last updated” date
above will change. Continued use after an update means you accept the revised
policy for that version of the app.
