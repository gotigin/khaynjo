# Khaynjo privacy policy

_Last updated: 28 December 2026_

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
- Notes and files you attach to bills, expenses and other records (photos, PDFs, text files)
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
- **Bills on WhatsApp** (only with a paid Khaynjo Cloud year, after you connect
  your shop's own WhatsApp Business number in Settings → WhatsApp): when the
  counter ticks WhatsApp for a customer with a phone number, the bill is made
  into a PDF on the shop device and sent with that number and the shop's name
  through Khaynjo Cloud and Gotigin's Wadhu Connect service to Meta (WhatsApp),
  which delivers it. Khaynjo Cloud keeps the number, the time and the delivery
  state of each send so a bill is never sent twice; it does not keep the PDF.
  Meta handles the message under WhatsApp's own terms and privacy policy. A
  customer who says no is never sent a bill.
- **Bills by SMS** (Local SMS): when the counter ticks SMS, a short text the
  shop writes (shop name, bill number, amount and similar fields) goes over your
  shop Wi‑Fi to the Android phone you paired in Settings → Local SMS, and that
  phone sends it with its own SIM through your mobile operator. It does not go
  through Khaynjo Cloud or Gotigin.
- Pair **extra tills on your shop LAN** (Server ↔ Client on your Wi‑Fi) — traffic
  stays on your network, not Khaynjo Cloud by default
- **Khaynjo Cloud** (opt-in): if you sign in (Settings → Khaynjo account or the
  Lock screen) and link this shop, encrypted sync traffic goes to Khaynjo’s
  cloud API for the books you chose to sync, under the plan you bought. This
  includes staff PIN **hashes** (never the PINs themselves), so a shop restored
  from the cloud opens with the PINs its team already knows; the cloud keeps
  them encrypted with a key held outside its database and gives them back
  only to the shop's own account. Sign-in passwords' hashes stay on the
  device. The synced books include your customers' names and phone numbers,
  the menu photos you add, and the notes and files you attach to bills,
  expenses and other records (each file at most 5 MB). Sign out and unlink stop new sync; deleting the
  account (below) removes it. Account
  email / phone / OAuth identity for that login are processed by Firebase
  Auth for Khaynjo (project for khaynjo.com). The cloud emails the account
  about its shop's cloud year (payment received, renewal reminders with a
  link to pay, storage alerts); no marketing mail.
- Checkout on [khaynjo.com/account](https://khaynjo.com/account) (plan purchase)
  goes through Paddle, which sells the cloud year as merchant of record and
  handles your payment details; Gotigin does not see or store full card
  numbers.
- **Onsite help from an agent** (khaynjo.com/account): when you ask an agent
  for help, the contact name, phone number, shop address and the words you
  write about what you need go to Khaynjo Cloud and to **that agent** (by
  email and on a private page only they have the link to), and to Gotigin's
  support. The agent sees the details until the job is cancelled or
  declined. Payment for the job goes through Paddle as above. When you
  delete your account, the job's contact details are wiped with it; the
  payment record stays.

We do not sell shop data or use it for advertising.

## Deleting your Khaynjo account

You can delete your Khaynjo account at any time, from the app
(Settings → Khaynjo account → **Delete or restore account**) or on the web at
[khaynjo.com/account/delete](https://khaynjo.com/account/delete), which works
without the app. You sign in again just before deleting, to show it is you,
and type DELETE to confirm.

**What happens at once:** the account is deleted and you can no longer sign in
with it. Its sign-in (email, phone, Google, Microsoft or GitHub identity at
Firebase Auth) is removed, the account's email, phone number, name and
username are taken off our records, and nothing of your shops syncs to the
cloud any more. Linked tills and devices stop syncing through it, renewal
emails stop, and the shop's WhatsApp connection stops sending. The shop on
your own devices is **not** touched: it keeps all its books and works offline
without an account. We email you a confirmation, if the account had an email.

**Your choice for your shops' cloud data** (sales, menu, photos, attached files and notes, staff and
their PIN hashes, customers and their phone numbers, settings): delete it now,
or keep it, locked and unused, for a number of days you choose — at most until
your latest paid cloud year ends, or 30 days if none is running. While kept,
nobody can read or change it. On the day you chose (or at once, if you chose
"delete now", or when you come back and choose **Delete it now**) we delete
it for good: the synced books, every photo and attached file, the devices and leases, the
WhatsApp sends and the shop's connection at Wadhu Connect, and the shops'
names.

**Coming back:** signing in again never restores anything by itself. While
something is kept, create a Khaynjo account with the **same email and confirm
it**, or use the **recovery code** shown once when you deleted (it is also in
the confirmation email). You are then asked whether to restore the shop or
delete it now. A phone number alone is never enough, because numbers are given
to new people.

**What we keep after deletion, and why:**

- **Payment records** of cloud years you bought (amounts, dates, the shop id
  paid for, Paddle's transaction and customer ids): kept as long as Indian tax
  and accounting law requires (at least 8 years). Paddle, the merchant of
  record, keeps its own invoices and payment details under its own policy.
- **A paid cloud year still running:** the shop id, the year's end date, your
  confirmed email (lower case) and a one-way hash of your recovery code, so
  that you, and nobody else, can take the remaining time back. These go when
  the paid year ends.
- A closed account record with no name, email or phone, to which the payment
  records belong.

**Backups:** the cloud database keeps automatic backups for 7 days, so deleted
data can remain in a backup for up to 7 days after it is deleted, and is then
gone. Backups are used only to recover from a failure. Deleted photo and attached
files are removed at once; no older copies are kept.

Questions, or you can no longer sign in to delete: write to
[support@gotigin.com](mailto:support@gotigin.com) from the account's email.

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
