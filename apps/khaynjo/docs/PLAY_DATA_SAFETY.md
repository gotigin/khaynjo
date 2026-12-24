# Khaynjo — Google Play Data safety answers (release 1.0.11)

Play Console → App content → Data safety. Written 2026-12-24 from the code
on pre-production plus PR 61 and the WhatsApp and SMS bill options. It must
agree with [`PRIVACY.md`](PRIVACY.md) (khaynjo.com/privacy); change both
together.

How Play counts: data is **collected** when it leaves the device for
Gotigin's servers (Khaynjo Cloud, Wadhu Connect). Data that stays on the
device, goes only over the shop's own Wi‑Fi (extra tills, Local SMS phone),
or goes where the user sends it (backup file, setup file, share sheet) is
not collected. Data passed to a service provider working for us, or sent
because the user asked for that exact send (a WhatsApp bill), is not
**shared** in Play's sense.

## Open gap: account deletion (blocks a clean answer)

The app lets people **create** a Khaynjo account (email and password,
`accounts:signUp`), so Play requires both a way to delete the account
**inside the app** and a **web link** where deletion can be asked for
(Play policy answer 13327111). Neither exists today: only "Delete cloud
shop" (Settings → Backup → Cloud copy). Decided (owner, 2026-12-24):
deleting starts a 30-day period in which the account can be restored, then
it is deleted for good; only payment and paid-year records are kept (tax
and restoring a paid year). Being built in the app, on khaynjo.com/account
and in the cloud; update this page from what it ships. Until then the answer to "Can users request that their
data is deleted?" cannot honestly be Yes, and the deletion URL field has
nothing to point at.

## Overview questions

| Question | Answer |
|---|---|
| Does your app collect or share any of the required user data types? | **Yes** |
| Is all of the user data collected by your app encrypted in transit? | **Yes** (HTTPS / TLS to Khaynjo Cloud, Firebase Auth, Wadhu Connect) |
| Which of the following methods of account creation does your app support? | **Username and password**, **OAuth** (Google, Microsoft, GitHub) |
| Delete account URL | **Gap**: to be `https://khaynjo.com/account` once deletion is built |
| Can users request that some or all of their data is deleted? | **Gap** until deletion is built; then **Yes** |

## Data types

All rows: **collected, not shared**, **optional** ("users can choose": only
with Khaynjo Cloud sign-in, a paid cloud year or WhatsApp bills), purpose
**App functionality**, plus **Account management** where marked.
Not processed ephemerally unless the row says so.

| Category → type | Why it leaves the device |
|---|---|
| Personal info → **Email address** | Khaynjo account sign-in (Firebase Auth); cloud emails about the shop's cloud year. Purpose also Account management |
| Personal info → **Name** | Account display name from Google/Microsoft/GitHub; staff and customer names in the synced shop books |
| Personal info → **Phone number** | Customers' numbers in the synced books; the number a WhatsApp bill goes to (kept with its delivery state) |
| Personal info → **User IDs** | Firebase account id; the shop id the cloud stores books under. Purpose also Account management |
| Financial info → **Purchase history** | The shop's cloud-year purchases (checkout records; the payment itself is Paddle's, as merchant of record) |
| Financial info → **Other financial info** | The shop's sales, payments, credit and expenses in the synced books |
| Photos and videos → **Photos** | Menu photos the owner adds, backed up with the shop |
| Messages → **Other in-app messages** | WhatsApp bill PDF passes through Khaynjo Cloud and Wadhu Connect to Meta. **Processed ephemerally: Yes** (the PDF is not kept) |
| Device or other IDs → **Device or other IDs** | An app-made id per install, so the cloud knows which device writes a shop's books (no hardware or advertising id) |

Not collected: location, contacts, calendar, files and docs (backups and
setup files go only where the user sends them), audio, health, web history,
app activity, app performance (no analytics or crash reporting SDK), SMS
(bill SMS go from the shop's own paired phone and SIM, not through us).

## Other declarations to check in the same visit

- **Financial features**: none (Khaynjo is a till; it does not lend, pay or
  hold money).
- **Ads**: the app has no ads.
- **Target audience**: 18 and over; not for children.
- **Payments**: no Google Play billing and no in-app purchase; the app names
  khaynjo.com only as text (owner decision 2026-12-23).
