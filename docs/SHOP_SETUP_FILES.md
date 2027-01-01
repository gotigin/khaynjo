# Shop setup files

How Gotigin and its agents prepare a customer's shop without ever signing in
to it, and how the owner loads that work. Decided by the owner on
2026-12-24. Code: `apps/khaynjo/src/setup_file.rs` (the file format),
`store_setup.rs` (plan, apply, undo), `app/setup_file_ui.rs` (screens).

## The rule

Only **configuration** passes between an agent and a shop, never
**trading**. A setup file never holds bills, open orders, payments, dues,
stock quantities, PINs, passwords, usernames or the Owner. An agent never
gets into a customer's device or shop: no screen sharing, no staff login.

## What a file can carry

Menu (dishes with prices, photos, other names, recipes, stock tracking on or
off), categories, kitchen stations, tax rates, units and unit conversions,
areas and tables, offers, staff (name, role, rights; never a PIN) and the
shop's settings (bill format, the WhatsApp bill format and bill SMS text, kitchen tickets, payments, shop name and logo,
screens and sidebar), and each print layout from Settings → Printers (its look,
paper size and how it is sent; owner, 2027-01-01) without the printer itself.
An agent's setup file may also carry customers; a copy
sent out from a shop never does.

## Three kinds of file

All three end in `.khaynjo-setup` and are loaded the same way.

| Kind | Made by | Where |
|------|---------|-------|
| Setup | An agent, from a shop they built on their own device | Settings → Backup → Save shop setup as a file… |
| Copy | The shop owner, to get help with a running shop | Settings → Backup → Send a copy for setup help… |
| Changes | The helper, after editing a copy | Settings → Backup → Save my changes as a file… (only in a setup copy) |

## A new shop (not set up yet)

1. The agent builds the shop on their own device (Server → their own test
   shop), with the customer's menu, staff names, tables and settings.
2. Settings → Backup → **Save shop setup as a file…**, and send the file to
   the customer (WhatsApp, mail, USB).
3. The customer installs Khaynjo, taps **Server**, and on the lock screen,
   before choosing an Owner PIN, taps **Load a setup file…** and **Load it**.
   Everything in the file comes in.
4. The customer chooses the Owner PIN, then gives each staff member a PIN
   (Settings → Staff).

A shop that already has bills cannot load a file as a new shop; it uses the
review below instead.

## A running shop

1. The owner taps Settings → Backup → **Send a copy for setup help…** and
   sends the file to the helper.
2. The helper taps **Open a setup copy…** on the first screen (This device).
   The copy opens as its own shop on the helper's device. It takes no bills,
   can't have extra tills and never goes to the cloud.
3. The helper makes the changes, then Settings → Backup → **Save my changes
   as a file…** and sends it back.
4. The owner taps **Load a setup file…** and reviews every change, line by
   line, before **Apply the marked changes**.

An agent's Setup file can also be loaded into a running shop: it gets the
same review.

**Only print settings** on the review ticks just the bill, KOT, WhatsApp and
SMS formats, the bill logo and stamp, and the print layouts, and leaves the
rest unticked: a shop can keep its formats in a file and bring them back after
its printers change. Loading a layout replaces the one with the same id or
adds it; printers and kitchen routes here are never touched. Undo removes a
layout the file added unless a route now uses it.

## How the review decides

- **Matching.** A record is matched by its id (a copy sent from this shop),
  then by its name or one of its other names (a customer by phone),
  ignoring case and extra spaces. Names that are only similar, or that fit
  two records here, are never matched by the app: the line shows **?** and
  the owner taps it to choose "add as new" or "same as …".
- **Adding never replaces.** The shop has 2 waiters and the file adds 2
  more: the shop ends with 4.
- **Both changed the same field.** In a Changes file, a field only the helper
  changed is offered; one only the shop changed since the copy stays; one
  both changed differently keeps the shop's value unless the owner marks the
  helper's.
- **Nothing is taken away by omission.** A removal the helper made on purpose
  is offered unmarked, and only switches the record off.
- **Separate yes (⚠).** Staff rights, UPI and payment methods, ₹0 bills, a
  tax rate's percent, offers switched on or changed, and prices more than
  20% lower start unmarked and also need the owner's separate yes.
- **Open orders.** Tax rate changes wait until open orders are closed.
- **All or nothing.** Everything marked lands in one step, or nothing does.

## Undo

Settings → Backup → **Undo the last setup import** puts back every field the
import wrote, except fields changed again since then (those are kept and
counted). Bills made after the import are never touched.

## The cloud

What a setup file loads is written like any other change, so a shop with a
cloud year sends it to Khaynjo Cloud, and a restore after a wipe brings it
back, photos and reorder levels included. A file loaded before the shop
bought its cloud year goes up when the year starts. Staff PINs are backed up
to the cloud separately, sealed (`services/khaynjo-cloud/README.md`, "Staff
PINs"); setup files never carry them.

## What stays on the device by design

Printers and print routes (the layouts travel, see above), paired tills and LAN sessions, the device's role
(Server or Client), the app language, sign-in, screen layout per device,
unsent outboxes, the sync position, and table live state. Staff sign-in
passwords stay on the device too.
