# Khaynjo Cloud: switching billing to live money

The owner's runbook for tracker items C1 and C2
([`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md) § 3.3). Everything the
agent could do without the owner is done; what is left needs the owner's
Paddle and AWS sign-ins. Most of it is one script,
[`services/khaynjo-cloud/scripts/live-billing-flip.sh`](../services/khaynjo-cloud/scripts/live-billing-flip.sh),
run on the owner's machine. It asks before every change and never prints a
secret.

**The repo is public.** Live keys go only into the hidden prompts of that
script, which puts them straight into SSM SecureString parameters. Never into
a file in this repo, an `.env` here, a chat, or a commit.

## How live billing behaves (decided)

- **A year is prepaid once** (owner, 2026-12-20). Paddle never charges a card
  again by itself. Buying again while a shop's year still runs keeps the
  unused days: the new year starts where the current one ends, and a new size
  applies at once. After the year has ended, a new year starts on the day of
  payment.
- Prices are tax exclusive INR; Paddle adds GST on top at checkout.
- A payment activates only the checkout this service created, and only when
  Paddle says it was paid in INR and at least the checkout's price before
  tax. Anything else is logged as a warning and changes nothing (refund it).
- Webhooks are taken only from Paddle's own addresses, which the API reads
  from `https://api.paddle.com/ips` and refreshes hourly (never written into
  the code). Behind the load balancer it uses the address the balancer
  appended to `X-Forwarded-For`, so a caller cannot fake it. If the list
  cannot be fetched, the signature alone decides and a warning is logged,
  so no payment is lost to it. A correctly signed webhook refused by this
  check is logged as an error (look at the load balancer and Paddle's list);
  `PADDLE_WEBHOOK_IP_CHECK=0` on the task definition turns the check off.
  The signature is always checked.
- The API will not start in live mode with a sandbox key, a sandbox client
  token, no webhook secret, no product id, the mock switched on, or a plain
  `http://` success, cancel or API address.

## Before you start (once)

- Paddle live account: the seller account (Gotigin Software & Hardware
  Private Limited) is verified for live payouts, and in **Paddle → Checkout →
  Website approval**, `khaynjo.com` is approved.
- **Paddle → Checkout → Checkout settings → Default payment link** is
  `https://khaynjo.com/account` in the live account (Paddle builds every
  checkout link from it; the sandbox one is already set).
- AWS CLI signed in on your machine with the default profile: `aws login`
  (the session there had expired on 2026-12-20). `jq` and `curl` installed.

## Steps

### 1. Deploy the current build, still in sandbox

The API running on `api.khaynjo.com` on 2026-12-20 is an older build (its
`/healthz` has no `database` field, so it predates PR #9). It sells a
recurring yearly price that Paddle would renew without extending the shop.
Build and push the image from `services/khaynjo-cloud` the way you deploy it
today, keeping `BILLING_MODE=sandbox`. Then:

```bash
curl -s https://api.khaynjo.com/healthz
# must show "billing_year":"prepaid" and "billing_mode":"sandbox"
```

The flip script refuses to go further until it does.

### 2. Paddle live: API key and client-side token (dashboard, 2 minutes)

In the **live** Paddle dashboard (not sandbox), **Developer tools →
Authentication**:

1. **New API key**, name `khaynjo-cloud live`, with these permissions only:
   `product.write`, `notification_setting.write`, `transaction.read`,
   `transaction.write`. It starts with `pdl_live_apikey_`. Keep the tab open
   until step 3 has stored it; Paddle shows it once.
2. **Client-side tokens → New client-side token**, name `khaynjo.com`. It
   starts with `live_`.

### 3. Product, webhook and secrets (one command)

```bash
cd services/khaynjo-cloud/scripts
./live-billing-flip.sh check     # read-only: AWS sign-in, SES, the API
./live-billing-flip.sh paddle    # paste the key and token at the hidden prompts
```

`paddle` creates the live product **Kumkaj · Khaynjo** (tax category `saas`;
set `TAX_CATEGORY=` to the sandbox product's category if that differs), the
live webhook destination `https://api.khaynjo.com/v1/billing/webhooks/paddle`
for `transaction.completed`, and stores the API key, client token, webhook
secret and product id under `/khaynjo-cloud/live/` in SSM (ap-south-1),
plus a new random `KHAYNJO_OPS_TOKEN` for support (below) if there is none. If
you already made the product by hand, run it as
`PADDLE_PRODUCT_ID=pro_… ./live-billing-flip.sh paddle`.

### 4. Switch the API to live (one command)

```bash
aws ecs list-clusters
aws ecs list-services --cluster <cluster>
./live-billing-flip.sh ecs --cluster <cluster> --service <khaynjo service>
```

It shows the changes to the task definition (environment and secret names
only), asks, registers a new revision and deploys it: `BILLING_MODE=live`,
`BILLING_ENABLED=1`, `BILLING_DEFAULT_PROVIDER=paddle`,
`BILLING_ALLOW_MOCK=0`, success and cancel pages on `https://khaynjo.com`,
`PUBLIC_API_BASE=https://api.khaynjo.com`, and the four Paddle values read
from SSM, and `KHAYNJO_OPS_TOKEN` from SSM. It prints the command to go back to the previous revision.

If the new task does not start and the ECS events say `AccessDenied` on
`ssm:GetParameters`, the task execution role may read only the old parameter
path: add `arn:aws:ssm:ap-south-1:<account>:parameter/khaynjo-cloud/live/*`
to its policy and run the same command again. The API's own log says which
setting it refused if it stops at start (`billing setup refused: …`).

Afterwards `curl -s https://api.khaynjo.com/healthz` shows
`"billing_mode":"live"`.

### 4b. Staff PIN backup key (one command, once)

```bash
./live-billing-flip.sh pins --cluster <cluster> --service <khaynjo service>
```

Makes `PIN_SEAL_KEY` in SSM (only if there is none; it is never replaced,
since a new key would leave every PIN sealed so far unreadable), adds it to
the task definition as a secret and deploys. Until it is set the API keeps
no staff PINs (its log says so at start), and a restored shop's team sets
PINs again. Later `ecs` runs keep it. Turned on 2026-12-27; see [`LIVE_STATE.md`](LIVE_STATE.md).

### 5. Sandbox clean-up (dashboard, 1 minute)

In the **sandbox** Paddle dashboard, **Developer tools → Notifications**,
deactivate the destination that points at `https://api.khaynjo.com/…`. Its
events are now signed with the sandbox secret, which the live API refuses, so
Paddle would retry them for days. Local development (`./khaynjo-dev`)
confirms payments without a webhook and is not affected.

### 6. Plan mails through SES

`./live-billing-flip.sh check` shows whether SES has production access in
ap-south-1 and whether `khaynjo.com` is verified with DKIM. Without
production access, SES only mails verified addresses, so customers get
Paddle's receipt but not the Khaynjo plan mail (activation still works). To
ask for it: **AWS console → Amazon SES (ap-south-1) → Account dashboard →
Request production access**; mail type *Transactional*, website
`https://khaynjo.com`, use case: "One confirmation email per purchase to the
customer who bought Khaynjo Cloud on khaynjo.com, from noreply@khaynjo.com.
No marketing mail; bounces and complaints are monitored through SES."

## For the final test stage (after everything else is done)

1. On `https://khaynjo.com/account`, signed in with a real account, buy the
   smallest live cloud (10 GB, ₹5,000 + GST) for one test shop
   with a real card. Paddle's overlay shows INR with GST added.
2. The account page shows that shop's plan with an end date a year away, the
   app's sync line for that shop says it is backing up, and the Khaynjo plan
   mail arrives (if SES has production access).
3. Buy the same shop again (any size): its end date moves one more year past
   the first end date, not a year from today.
4. In the live Paddle dashboard, refund both test payments, then remove
   the test shop's year with the support command below.

## Support: moving or removing a paid year

A paid year stays with its shop id (owner's decision, 2026-12-20). Deleting
a shop's cloud copy keeps it. When an owner starts a shop afresh under a new
shop id and asks, support moves the year; after a refund, support removes
it. Both shops must belong to the same account, and the shop it moves to
must have no year of its own.

```bash
OPS=$(aws ssm get-parameter --name /khaynjo-cloud/live/KHAYNJO_OPS_TOKEN --with-decryption --query Parameter.Value --output text)
curl -s -X POST https://api.khaynjo.com/v1/ops/entitlements/move \
  -H "X-Ops-Token: $OPS" -H 'Content-Type: application/json' \
  -d '{"from_books_id":"<old shop id>","to_books_id":"<new shop id>"}'
curl -s -X POST https://api.khaynjo.com/v1/ops/entitlements/remove \
  -H "X-Ops-Token: $OPS" -H 'Content-Type: application/json' \
  -d '{"books_id":"<shop id>"}'
```

The shop id is on the account page's "Your shops" card (`/shop?books=<id>`).

Removing a refunded year also cancels the sales agent's unpaid share for
that year; the answer lists it under `agent_share_cancelled`. A share
already recorded as paid is left and listed under `agent_share_already_paid`.
Add `"keep_agent_share": true` when the year taken away is not the agent's
one. Agents' shares: `services/khaynjo-cloud/scripts/agent-shares.sh`
(docs/CLOUD_PLANS.md §2.4).

## House accounts (buy free, otherwise like anyone)

The company's own accounts never pay (owner's decision, 2026-12-21), and
apart from the price they are customers like any other (owner's decision,
the same day): a shop has no cloud until it is bought, a year bought shows
its end date, ends and renews the same way. The list is `HOUSE_ACCOUNTS` on
the cloud service: emails separated by commas. Unset, it is
`support@gotigin.com`; `none` turns house accounts off.

- An account is a house account only when its sign-in says the email is
  **verified** and the email is on the list. An unverified sign-in with the
  same address pays like anyone. Only shops it **owns** (registered under it)
  can be bought for free.
- Its checkout is the ordinary checkout (same offers, sizes and checks),
  priced ₹0 and completed at once through no gateway: a checkout row with
  provider `house` and price 0, activated by the same code as a payment. The
  shop gets a year (from now, or from the end of the year in force) with the
  size chosen, and the same confirmation mail. No revenue, no agent
  commission.
- Taking an email off the list changes nothing already bought; its next year
  is paid for.
- Rows written before this change (no end date) were given a year from when
  they started, at 10 GB / 2.5 Mbps (migration `0016`).

## Known limits at launch

- **Refunds and chargebacks** are made in the Paddle dashboard by a person,
  who then removes the shop's year with the command above, which also
  cancels the year's unpaid sales agent share (a refund does
  not take it away by itself).
- A payment that changed nothing (`superseded`: the shop's plan changed after
  the checkout started, or the amount paid was not the checkout's price) is
  mailed once to the payer ("we received your payment … we will write to you
  within 2 working days to apply or refund it", with the Paddle reference) and
  to support (`MAIL_SUPPORT_TO`, default support@gotigin.com) with the
  account, shop and checkout ids; the account page says the same. Settle it
  within 2 working days: refund in Paddle, or apply it with the support
  commands above. It is also a warning line in the API log (`credit or refund
  it by hand`). A renewal from a checkout made before 2026-12-20 is only a log
  line: search for `renewal charged and NOT applied`.
- The mails go out only with `MAIL_ENABLED=1` on the service and, for
  customers, SES production access (step 6); `./live-billing-flip.sh check`
  shows the service's mail settings. Paddle's own receipt reaches the payer
  either way.
- Shops bought with sandbox money in the production database (from testing)
  keep their sandbox years.
