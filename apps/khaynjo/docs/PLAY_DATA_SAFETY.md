# Khaynjo — Google Play Data safety answers (release 1.0.12)

Play Console → App content → Data safety. Written 2026-12-24 from the code
on pre-production plus PR 61 and the WhatsApp and SMS bill options. Updated
2026-12-28 for 1.0.12: Khaynjo Cloud now also keeps the notes and files
attached to bills and expenses (PR 109), so **Files and docs** and **Other
user-generated content** are new answers. It must
agree with [`PRIVACY.md`](PRIVACY.md) (khaynjo.com/privacy); change both
together.

How Play counts: data is **collected** when it leaves the device for
Gotigin's servers (Khaynjo Cloud, Wadhu Connect). Data that stays on the
device, goes only over the shop's own Wi‑Fi (extra tills, Local SMS phone),
or goes where the user sends it (backup file, setup file, share sheet) is
not collected. Data passed to a service provider working for us, or sent
because the user asked for that exact send (a WhatsApp bill), is not
**shared** in Play's sense.

## Account deletion

The app lets people **create** a Khaynjo account (email and password,
`accounts:signUp`), so Play requires deletion **inside the app** and a
**web link** (Play policy answer 13327111). Both exist since 1.0.11:

- In the app: Settings → Khaynjo account → **Delete or restore account**
  opens khaynjo.com/account/delete (Play allows an in-app link to the web
  path). The page shows no price or purchase.
- On the web, without the app: <https://khaynjo.com/account/delete>.

The account and its sign-in are deleted at once. The person chooses to
delete the shop's cloud data now or keep it locked until a day they pick
(at most the end of the latest paid year, 30 days without one). Kept after
deletion, and disclosed in PRIVACY.md: payment records (law), and while a
paid year runs the shop id, its end date, the confirmed email and a hash of
the recovery code. Database backups hold deleted rows up to 7 days.

## Overview questions

| Question | Answer |
|---|---|
| Does your app collect or share any of the required user data types? | **Yes** |
| Is all of the user data collected by your app encrypted in transit? | **Yes** (HTTPS / TLS to Khaynjo Cloud, Firebase Auth, Wadhu Connect) |
| Which of the following methods of account creation does your app support? | **Username and password**, **Username and other authentication**, **OAuth** (Google, Microsoft, GitHub) |
| Delete account URL | `https://khaynjo.com/account/delete` |
| Do you provide a way for users to request that some or all of their data be deleted, **without requiring them to delete their account**? (Optional) | **Leave unanswered** ("Remove answers"). Our only path deletes the account; the shop's cloud data goes with it, at once or on the day the person picks |

Why **Username and other authentication**: Google counts accounts made on
a web page the app sends people to. The app opens khaynjo.com/account/delete,
and that page (like khaynjo.com/account) also signs people in by mobile
number with an SMS code, which creates the account if the number is new
(`signInWithPhoneNumber` in `sites/khaynjo/client/account-app.js`). The app's
own phone sign-in is only in development builds
(`cloud_auth_inapp::phone_available`), so store builds don't show it.

When importing the Play CSV: leave `PSL_HAS_OUTSIDE_APP_ACCOUNTS` empty
(Google refuses an answer when the app creates accounts itself), and leave
`PSL_SUPPORT_DATA_DELETION_BY_USER` and `PSL_DATA_DELETION_URL` empty too.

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
| Photos and videos → **Photos** | Menu photos the owner adds, and bill photos attached to bills and expenses, backed up with the shop |
| Files and docs → **Files and docs** | PDFs and text files attached to bills and expenses (at most 5 MB each), kept with the shop in Khaynjo Cloud (new in 1.0.12) |
| App activity → **Other user-generated content** | Notes typed on bills and expenses, kept with the synced books (new in 1.0.12) |
| Messages → **Other in-app messages** | WhatsApp bill PDF passes through Khaynjo Cloud and Wadhu Connect to Meta. **Processed ephemerally: Yes** (the PDF is not kept) |
| Device or other IDs → **Device or other IDs** | An app-made id per install, so the cloud knows which device writes a shop's books (no hardware or advertising id) |

Not collected: location, contacts, calendar, audio, health, web history,
other app activity (no app interactions, search history or installed apps),
app performance (no analytics or crash reporting SDK), SMS
(bill SMS go from the shop's own paired phone and SIM, not through us).
Backup files and setup files still go only where the user sends them.

## Other declarations to check in the same visit

- **Financial features**: none (Khaynjo is a till; it does not lend, pay or
  hold money).
- **Ads**: the app has no ads.
- **Target audience**: 18 and over; not for children.
- **Payments**: no Google Play billing and no in-app purchase; the app names
  khaynjo.com only as text (owner decision 2026-12-23).
