# Khaynjo — Google Play store listing (en-IN)

Application id: `com.khaynjo`  
Website: https://khaynjo.com  
Privacy: https://khaynjo.com/privacy
(Source of truth: `apps/khaynjo/docs/PRIVACY.md` — formatted Markdown
presentation on the site and in Settings → Privacy; raw source also at
`/privacy.md` if needed.)

Paste the Short and Full blocks into Play Console. Do **not** publish default
PINs or demo staff passwords on the public listing.

---

## Short description (≤80 characters)

```
Restaurant Business Management System
```

(38 characters including spaces.)

---

## Full description (≤4000 characters)

```
Khaynjo is a restaurant operating system for dine-in restaurants, cafés, QSRs, counter shops, bakeries and cloud kitchens — built so lunch and dinner keep moving when the internet does not.

Your books live on the devices you install. No account is needed for day-to-day service, and the app is free forever on your own devices. Khaynjo Cloud is optional: it backs a shop up and brings it back, and is never needed to take an order or close a bill.

WHO IT IS FOR
Owners who want the till, floor and kitchen on their own phones, tablets and PCs. Captains who punch at the table. Kitchen leads who need tickets without prices. A counter shop that never opens the floor still gets a clean order desk.

ORDER DESK
• Dine-in, takeaway, delivery and counter on one desk
• Running order per table — hold, add, send only what’s new
• Variations and notes (size, toppings, less spicy) before Send KOT
• Settle with cash, UPI, card or mix; change, tip, part payment and Due (khata)
• Add the customer’s name or number at payment, on any payment type
• Split tenders, move or merge tables, split a bill when you need to
• Print the bill in your shop’s language and show a UPI QR for the amount

BILLS ON WHATSAPP AND SMS
• Tick WhatsApp or SMS at the counter; each till remembers your last choice
• WhatsApp bills go as a full-page PDF in their own format, from your shop’s own WhatsApp Business number (with Khaynjo Cloud)
• SMS bills: a short text you write, sent by an Android phone on your Wi‑Fi with its own SIM; see how many SMS each bill uses
• A customer who says no to WhatsApp bills is never sent one

FLOOR & TABLES
• Colour table tiles by area (AC, garden, parcel…) — time and running amount at a glance
• Visit flow: Free → Seated → In kitchen → Food ready → Served → Bill printed → Free when paid
• Waiters on paired tablets can order and send KOT; taking payment stays rights-gated

KITCHEN & KOT
• Send KOT prints to the station you set
• Tickets without prices: table, waiter, notes, station routing
• Kitchen screen: New → Preparing → Ready → Completed, plus recall
• Cancel with reason; reprint a missed slip

MENU, BOOKS & DAY END
• Menu, categories, GST / cash-memo lanes, veg–non-veg marking
• Pick dish photos from 1,459 built-in food photos — no internet needed — or use your own
• Day book and reports — tenders, credit, item sales
• Purchases, expenses, stock and recipes when you grow into them
• Parties: customers (khata) and suppliers

SETUP FILES
Someone helping you set up can prepare your menu, tables, staff roles and settings as a file. You review every change before it goes in — no passwords shared, never your bills.

TEAM & DEVICES
• Owner and staff unlock with PIN (optional login id + password)
• Rights for what each person may see and do
• Bill & KOT printers on the shop devices you choose
• 110 languages, including right-to-left

KHAYNJO CLOUD (OPTIONAL)
Sign in with email, Google, Microsoft or GitHub and link your shop. It backs up as you work, restores the whole shop after a reinstall or a new phone, and lets you view its sales from another device. Learn more at khaynjo.com.

BACKUP & UPDATES
To update, use Google Play’s Update — never uninstall and reinstall to get a new version. Uninstalling removes the on-device books. Save a backup from Settings before you change phones. A backup file is not encrypted — keep it only where the owner trusts.

START
Install → create your shop on the main till (or join an existing shop, or restore one from Khaynjo Cloud) → set the Owner PIN → add your menu and start service.

Gotigin is a trademark. GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED is authorized to use, operate under, and represent it. Kumkaj is its brand for business apps, and Khaynjo is the Kumkaj product for restaurants.
```

---

## Rules for this text (2026-12-24, release 1.0.11)

- Google Play's Payments policy: no price, no "buy" call and no link to a
  payment page for Khaynjo Cloud. Naming khaynjo.com as the place to learn
  more is the most it says (owner decision 2026-12-23).
- Pair it with the Data safety answers in
  [`PLAY_DATA_SAFETY.md`](PLAY_DATA_SAFETY.md); both must match
  [`PRIVACY.md`](PRIVACY.md).
- Extra tills on the shop Wi‑Fi are not advertised as ready until the real
  LAN pilot passes (the site's `LAN_PILOT_PASSED` gate).

## Console tips

- Category: **Business** (or Food & Drink if you prefer storefront fit; Business matches Moklanjo’s draft).
- Contact / support: WhatsApp or email you actually answer.
- Do not put emergency-unlock / duress PIN behaviour in marketing copy.
- Screenshots should show Order sticky types, Floor tiles, Kitchen, Day book — real app, not mock UI.
