# Khaynjo Cloud billing — Paddle + local mock

**Chrome profile for Paddle:** **MEARAJ (Gotigin)**  
**Doctrine:** free local forever; unpaid cloud never hostages the till
([`docs/CLOUD_PLANS.md`](../../../docs/CLOUD_PLANS.md)).

**Stripe is not used.** India is not a supported Stripe Tax *business location*
(`stripe_tax_inactive`). Tax-at-checkout is via **Paddle**.

### Status

| Piece | State |
| --- | --- |
| Mock local smoke (`./scripts/local-smoke.sh`) | Green (mock-only) |
| Local/LAN full stack (`./khaynjo-dev`) | **Default** — Auth Emulator + Docker DB + Mailpit + **Paddle sandbox** checkout |
| `/shop` configure UI | Done — quota (1 GB steps; speed not sold since 2026-12-21); Custom quote (no self-serve support-only) |
| `/account` checkout | Done — shop deep-link `?checkout=live_cloud&gb=&mbps=`; Paddle overlay / mock |
| Paddle sandbox | Live cloud is **always** an ad-hoc one-off INR amount for a prepaid year for its configuration against `PADDLE_PRODUCT_ID` (a `paddle_price_id` on the `live_cloud` row is ignored); min ₹5,000/yr ex-tax (10 GB) |
| Live mode | Only after owner approval — steps in [`docs/LIVE_BILLING.md`](../../../docs/LIVE_BILLING.md) |
| Day-to-day AWS | **Left running.** Local dev does not start, stop, or pause the live API. |

## Modes — do not mix

| Mode | Auth | Cloud API | Paddle | How plan activates |
| --- | --- | --- | --- | --- |
| **Local/LAN (default `./khaynjo-dev`)** | Auth Emulator `0.0.0.0:9112` | local `0.0.0.0` + sandbox `PADDLE_*` | **sandbox overlay** | `POST /v1/billing/confirm` after pay (no ngrok) |
| **Local mock** (`./khaynjo-dev mock`) | `DEV_AUTH_BYPASS` / emulator | local + `BILLING_ALLOW_MOCK=1` | none | `sandbox/complete` unpaid |
| **Deployed sandbox** | Real Firebase | AWS `api.khaynjo.com` | sandbox | webhook → `api.khaynjo.com/...` |
| **Live** | Real Firebase | AWS + live keys | live | live webhooks |

Never open the production account site against the Auth Emulator, and never point local UI at production Auth for isolated E2E.

| `BILLING_MODE` | Meaning |
| --- | --- |
| `sandbox` (default) | Test money. Local uses **Paddle sandbox**. Mock only via `./khaynjo-dev mock`. |
| `live` | Real money. Mock disabled. Paddle live keys + live Price ids. |

| `BILLING_ENABLED` | Meaning |
| --- | --- |
| `0` / unset | Checkout refuses; Auth + plans still work. |
| `1` | Checkout + Paddle webhook on. |

## Prove before production (local/LAN first)

```bash
# From the repo root
./khaynjo-dev              # Paddle sandbox checkout — pay / cancel / decline
./khaynjo-dev stop
```

On private LAN / loopback, the site automatically uses Auth Emulator +
`http://<same-host>:18080` — phones must open the **host LAN IP**, not `127.0.0.1`
(that would be the phone itself).

Firewall: allow LAN inbound on `8012` (site), `18080` (API), `9112` (Auth Emulator), `8025` (Mailpit UI).

`dev-up.sh` **refuses** `BILLING_MODE=live` and live-looking Paddle keys.

## API

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| GET | `/v1/billing/config` | Bearer | mode, providers, Paddle client token |
| POST | `/v1/billing/checkout` | Bearer | start a checkout — body below |
| POST | `/v1/billing/confirm` | Bearer | `{ "transaction_id" }` of a checkout this account started here — then verified with Paddle's API and activated; answer carries `outcome` |
| POST | `/v1/billing/sandbox/complete` | Bearer | `{ "checkout_id" }` — mock only + `BILLING_ALLOW_MOCK=1`; answer carries `outcome` |
| POST | `/v1/billing/webhooks/paddle` | Paddle-Signature | hosted activation: `transaction.completed` of a checkout this service made; everything else 200, no change |
| GET | `/v1/me/subscription` | Bearer | the account's latest checkout (a shop's entitlement is in `GET /v1/sync/books`) |

Checkout body:

```json
{
  "plan_id": "live_cloud",
  "books_id": "8c1f0b9e-2f0a-4c57-9d0e-3b1a6d2e7f40",
  "quota_gb": 10,
  "speed_mbps": 2.5,
  "provider": "mock"
}
```

- `plan_id`: `live_cloud` only on self-serve (`support_only` is refused).
- `books_id`: the shop the purchase is for — **required for `live_cloud`**
  (a payment entitles that one shop). The shop must be registered first
  (`POST /v1/sync/books`) and belong to the caller.
- `quota_gb` (whole GB, 10 or more): `live_cloud` only; left out, the
  minimum is taken. `speed_mbps` is accepted from older clients and ignored
  (speed is not sold since 2026-12-21; new rows store 2.5).
- `provider`: `mock` or `paddle`; left out, the API's default.

A refusal is `{ "error", "code" }` — codes in the service
[README](../README.md) § Error codes.

Prices are **tax exclusive** INR; Paddle adds tax at checkout.

### What a payment activates

The checkout row this service wrote — its account, plan, shop, size and
price — and nothing a Paddle transaction's `custom_data` says (a buyer can
write that in Paddle.js). Details: service [README](../README.md) § What a
payment activates.

- **Confirm**: the checkout for that `transaction_id` is looked up first —
  none is 404 `checkout_not_found`, another account's is 403
  `transaction_other_account`, and Paddle is not asked; then Paddle's API
  must say `completed` or `paid`.
- **Webhook**: only `transaction.completed` whose `data.id` a checkout of
  this service carries. `subscription.*`, another app's event
  (`custom_data.product` not `khaynjo`) and a payment no checkout carries
  are answered 200 and change nothing; the last is logged as a warning —
  for a renewal Paddle charged by itself (only a checkout made while the
  price was still recurring): **"renewal charged and NOT applied"** —
  cancel that subscription and refund it.
- **`outcome`** in the answer of confirm and sandbox complete:
  - `activated`: the entitlement was written (and the plan mail sent);
  - `already_active`: activated before, nothing changed;
  - `superseded`: paid and nothing changed — an older checkout than the
    shop's current entitlement, support only while the shop's live cloud is
    in its term or grace, or account-wide support older than the account's
    latest checkout or paid while the account's plan has support in force
    (what checkout would refuse now). The checkout row says `superseded` and
    a warning is logged: credit or refund it by hand. No mail.
- The amount Paddle charged is compared: INR, and the subtotal less any
  discount at least the checkout's price; otherwise `superseded`.
- A year is prepaid once (no recurring Paddle price). Buying again while the
  year runs adds the new year onto its end.

## Local mock (API only)

```bash
cp .env.example .env.development
./scripts/local-smoke.sh
```

## Local/LAN isolated E2E (site + Auth Emulator + Paddle sandbox)

```bash
./khaynjo-dev
# or: ./scripts/dev-up.sh
```

Open `http://127.0.0.1:8012/account` or `http://<LAN_IP>:8012/account`, use
**email/password** against the emulator, buy with sandbox test cards below.

## Sandbox test cards

Paddle sandbox **rejects real cards**. Use only these
([Paddle sandbox docs](https://developer.paddle.com/sdks/sandbox#test-cards)).
Any cardholder name; expiry any **future** date; CVC any 3 digits.

| Card number | Result |
| --- | --- |
| `4242 4242 4242 4242` | Success (no 3DS) — default happy path |
| `4000 0038 0000 0446` | Success with 3DS challenge |
| `4000 0566 5566 5556` | Valid Visa debit |
| `4000 0000 0000 0002` | Declined |
| `4000 0027 6000 3184` | First payment succeeds; later renewals decline |

## Sandbox receipt / confirmation email

In **sandbox**, Paddle does **not** reliably deliver customer receipts to an
arbitrary personal address entered at checkout. Mail for non-account domains is
**forwarded to the Paddle account owner’s main email** (you). Live mode sends to
the customer email normally.

So seeing the receipt on the **owner** inbox while the buyer’s personal email
stays empty is expected sandbox behavior — not a broken webhook.

## Product confirmation email

Each product API sends **its own** plan-activation mail. This is **not** a shared Kumkaj mailer.

| Env | Purpose |
| --- | --- |
| `MAIL_ENABLED=1` | Turn send on |
| `MAIL_SMTP_URL` | Local/LAN → Mailpit (`smtp://127.0.0.1:1025`). **Unset on AWS.** |
| `MAIL_FROM` | Product From (e.g. `noreply@khaynjo.com`) |
| `MAIL_PRODUCT_NAME` | Brand in subject/body |
| `MAIL_ACCOUNT_URL` | Link to `/account` |
| `MAIL_SHOP_URL` | Shop page for pay links in mail (default `https://khaynjo.com/shop`; the link adds `?books=<id>`). Shop-linked mail and renewal reminders (30, 7, 1 days before the year ends) go only when mail is on |

When `MAIL_SMTP_URL` is unset, AWS SES is used (`ap-south-1`). Mail is **best-effort**: activation still succeeds if send fails (logged).

Local check: `./scripts/local-mail-smoke.sh` → Mailpit UI `http://127.0.0.1:8025` (or LAN IP).

SES (AWS only): DKIM on GoDaddy + `VerifiedForSendingStatus=true` + production access for arbitrary recipients.

## Deployed sandbox AWS wiring

ECS task defs inject sandbox `PADDLE_API_KEY`, `PADDLE_CLIENT_TOKEN`, and the
**deployed** notification secret (`PADDLE_WEBHOOK_SECRET` for `api.*`) from SSM
SecureString params under `/{product}-cloud/…`. Task role
`kumkaj-cloud-ecs-task` may `ses:SendEmail`. `BILLING_ALLOW_MOCK=0` on AWS.
**No** `MAIL_SMTP_URL` on AWS.

Sandbox Price ids ship in migration. Live Price ids only after owner approval for live mode.

The live API stays running. Local proof does not scale it to 0.

## Failure / cancel checks (overlay)

Paddle overlay events (local shows card numbers on the plans card):

| Event | UI / activation |
| --- | --- |
| `checkout.completed` | `POST /v1/billing/confirm` → `outcome: activated` → plan active + Mailpit mail (`superseded`: paid, nothing changed, no mail) |
| `checkout.error` / payment failed | Error; **plan unchanged** |
| `checkout.closed` without completed | “Checkout closed — no payment…”; **plan unchanged** |

Cards: `4242…4242` success · `4000…0002` decline · close overlay = cancel.

## Receipt / catalog naming (Company → Brand → Product → Plan)

Paddle customer receipts show the **seller company** (Gotigin Software & Hardware
Private Limited) plus the catalog **product name** and **price name**.

Sandbox catalog (active):

| Field | Value |
| --- | --- |
| Company | Gotigin Software & Hardware Private Limited (Paddle seller) |
| Brand | Kumkaj (first half of product name) |
| Product | Khaynjo / Moklanjo / Kirano / Tabiyat |
| Catalog | Configure live cloud (quota: ₹5,000/yr for 10 GB + ₹300/GB) / Custom — [`CLOUD_PLANS.md`](../../../docs/CLOUD_PLANS.md) |

Product entity name format: `Kumkaj · {Product}`. Line names follow configure components or a configured total — not legacy Steady/Swift/Priority.
Do **not** use `Kumkaj Cloud — Steady` (brand-as-product naming).

Each cloud API uses **its own** Price ids (migration `0005_paddle_product_prices.sql`).
