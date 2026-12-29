# Kumkaj Cloud plans (yearly)

**Status:** product commercial decision (price updated **2026-12-21**). **Same
commercial model for all four Kumkaj products** — Khaynjo, Moklanjo, Kirano,
and Tabiyat. Each product has its own Auth, API, DB, shop/account, and
billing sandbox; **list prices and formulas are identical**. Implementation
and live checkout land on **Khaynjo first**; the other three keep this
sheet as the target catalog (docs + eventual DB/API/shop) so they do not
drift to a different price story.

Per-product pointers: [`apps/khaynjo/docs/CLOUD.md`](../apps/khaynjo/docs/CLOUD.md),
[`apps/moklanjo/docs/CLOUD.md`](../apps/moklanjo/docs/CLOUD.md),
[`apps/kirano/docs/CLOUD.md`](../apps/kirano/docs/CLOUD.md),
[`apps/tabiyat/docs/CLOUD.md`](../apps/tabiyat/docs/CLOUD.md).

Doctrine that still wins on conflict: free local forever; cloud optional;
billing must never hostage the till —
[`KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md`](KUMKAJ_PRODUCT_VISION_AND_REQUIREMENTS.md)
§20–22. Sync/Auth engineering notes:
[`CLOUD_AND_SYNC_DISCUSSION.md`](CLOUD_AND_SYNC_DISCUSSION.md).

**Supersedes** the fixed Steady / Swift / Priority list (₹6k / ₹14k / ₹28k
with locked GB+Mbps ladders) and the later **floor + support-only SKU**
shape, and the **GB + Mbps** formula of 2026-12-15 (₹666.67/GB +
₹1,333.34/Mbps, min ₹10,000). Since **2026-12-21** self-serve cloud is
priced on **storage quota only**: **₹5,000**/yr ex-tax for 10 GB, then
**₹300** per extra GB. Speed is not sold. How Gotigin pays
**remote agents** (internal commission, never a shop line) is §2.4.

---

## 1. What the customer can buy

Every product is **free for offline use**: everything it does on the
shop's own devices (and extra tills on the shop's own network) costs
nothing, with no time limit and no locked feature. This is a statement on
the shop page, not a plan to pick (owner decision 2026-12-21).

The shop page sells **one** thing:

| Offer | What they get |
| --- | --- |
| **Live cloud** | Live sync, backup and restore for one shop, with the **quota (GB)** chosen on a slider. **₹5,000**/yr ex-tax for 10 GB, **₹300** per extra GB. |

Services that run on our servers and cost us money need a live cloud year
(the smallest one is enough): WhatsApp bills through Wadhu Connect, SMS
through our cloud (coming soon), and later cloud services.

The **Custom** quote card is gone from the shop page (2026-12-21); a shop
that needs something unusual still writes to support.

~~Dedicated support only (₹3,000/yr, no live sync)~~ — **removed** from
self-serve (2026-12-15).

### What live cloud configures

- **Quota (storage):** how much the shop may keep in the cloud (GB). It
  holds the shop's history, settings and photos.
- **Speed is not sold** (owner decision 2026-12-21). Speed costs Gotigin
  nothing on its own: only data sent costs, and the quota bounds it, so a
  speed price only overlapped the quota price.
- **Re-downloads:** a full copy of the shop (restore, a new Server) is never
  refused. Past a yearly allowance it is slowed and the owner and support
  are told; normal sync and on-demand viewing are never slowed.

### Metering, quota and the re-download allowance (built 2026-12-21)

The cloud keeps one row per shop (`shop_usage`, `src/usage.rs`):

| What | How it is counted | Limit | Past the limit |
| --- | --- | --- | --- |
| Storage | each stored event: its payload text + 200 bytes; a "delete cloud copy" sets it to 0 | the quota (1 GB = 2^30 bytes) | nothing refused, the shop keeps backing up; alerts |
| Normal sync | events sent that the cloud received in the last 30 days | none | never counted against anything |
| Full copies | events sent again that are older than 30 days (restore, new Server, a device away for over a month) | 4 × quota per paid year (10 GB → 40 GB; each extra GB adds 4 GB) | still sent, slowed to about 2 Mbps (at most 30 s per page); alerts |

- **Allowance year:** starts again when the paid term changes (a renewal or a
  re-buy) or 365 days after it began. Deleting the cloud copy does not reset
  what was sent.
- **Alerts:** at 80% and at 100% of either limit, mail to support
  (`MAIL_SUPPORT_TO`) and to the shop owner's account email; while over 100%,
  support again once a day. A level that falls back (history cleared, new
  year) re-arms the alert.
- **Owner notice in the app:** Settings → Khaynjo account shows "storage
  almost full" (80%), "storage full" (100%) and "full downloads slowed"
  lines, read from `GET /v1/sync/books/{id}/status` → `usage`.

### Customer copy

- Shop / account: show the **quota (GB)** and the **yearly total** (ex-tax).
  No Mbps anywhere.
- Enforcement and metering use the GB the subscription stores. Older rows
  also store a speed (2.5 Mbps and up); it is kept as bought and never used.

### What does **not** vary by configuration

- **Live** when connected — no “nightly only” tier.
- **Device / till count** — never a ceiling. Extra LAN tills stay free.
- **Local app features** — never gated by cloud spend.
- Unpaid / expired / capped cloud never locks the till (vision §22).

Anyone may **register / log in** (product Auth). Sync entitlements follow the
shop’s **subscribed** cloud configuration only.

---

## 2. Customer list price (INR, **tax exclusive**)

All amounts below are **raw** list (what Kumkaj charges). GST/VAT/etc. are
added by the **billing gateway** (Paddle) for the buyer’s country — never
hard-coded into the product. See [TESTING.md](TESTING.md).

### 2.1 Live cloud formula (2026-12-21)

| Component | Customer list | Rule |
| --- | --- | --- |
| **Base** | **₹5,000 / yr** | Includes the first **10 GB** (the minimum). |
| **Extra quota** | **₹300 / GB-yr** | Each GB above 10, step 1 GB. |

**Yearly raw total (ex-tax):**

```text
total = ₹5,000 + (GB − 10) × ₹300      with GB ≥ 10
```

**Minimum live cloud cart:** 10 GB → **₹5,000**/yr ex-tax.

Code: `services/khaynjo-cloud/src/pricing.rs` (`BASE_PAISE`,
`QUOTA_PAISE_PER_GB`), `sites/_shared/shop/catalog.js` and
`sites/khaynjo/client/shop-catalog.js`. `GET /v1/pricing` returns the same
numbers. Older clients may still send a `speed_mbps`; it is accepted and
never priced.

### 2.2 Worked examples (ex-tax)

| Quota | **Customer total** |
| --- | --- |
| 10 GB | **₹5,000** |
| 15 GB | **₹6,500** |
| 20 GB | **₹8,000** |
| 25 GB | **₹9,500** |
| 50 GB | **₹17,000** |
| 100 GB | **₹32,000** |

**India GST 18% example (not a second price list):** min live ₹5,000 raw →
₹5,900 if GST applies.

A shop that paid at an older price keeps its year as bought; its next
purchase is at the price of the day.

### 2.3 Custom

Sales-led yearly amount, quota and support terms. May sit below the
self-serve minimum or above any slider point. Still tax-exclusive raw + tax at
the gateway. Never a self-serve fixed SKU.

### 2.4 Agent commission (Gotigin → agent — **not** customer-facing)

Decided **2026-12-15**; naming and purchase-role model locked **2026-12-16**.
Shops never buy commission and never see these labels on marketing copy.

**Agent** = an internal person (capability type on their profile — rarely
changes). **Purchase role** = what the **customer selects** on that payment
(drives the %). One agent can serve many shops with different mixes without
changing their type.

| Purchase role (on the payment) | Commission of selling price |
| --- | --- |
| **Sales** | **10%** (a shop's first live-cloud year only) |

The 10% is the **default** (cloud setting `SALES_COMMISSION_BPS`, 1000).
Gotigin can agree another part with one agent (owner, 2026-12-28:
`onsite-jobs.sh terms <agent> --sales 12`, 0 to 50%). A purchase keeps the
rate its checkout started with; a later change never rewrites it.

**After the payment (owner, 2026-12-29):**

- **Agent id forgotten at checkout.** The customer can add it on
  khaynjo.com/account under the shop for `SALES_AGENT_LATE_DAYS` (30) days
  after paying the shop's first cloud year; the page shows until when.
  After that the page asks them to write to support, and Gotigin adds it once
  the owner agrees (`agent-shares.sh add-late <shop> <agent> "<note>"`). The
  share is worked out as if the id had been entered at checkout (the year's
  price at the agent's rate today). Only once per shop, only an agent who
  sells (sales or sales & support), never for a free house year or a refunded
  one, never to replace an agent already recorded. Onsite jobs have no such
  window (§2.6).
- **Paid to the agent.** Gotigin pays the share by bank or UPI, outside
  Khaynjo, then records it: `agent-shares.sh paid <entry> bank|upi <ref>
  [--on YYYY-MM-DD]`. A paid share leaves the owed list (`agent-shares.sh
  list`) and can't be recorded twice.
- **Refunded year.** When support removes a refunded year
  (`/v1/ops/entitlements/remove`), the shop's unpaid share for that year is
  cancelled at once (kept as `void`, with when and why). A share already
  marked paid stays as it is and the answer lists it
  (`agent_share_already_paid`): getting it back is between Gotigin and the
  agent. A share paid but **not recorded** looks unpaid and is cancelled, so
  record each payment when it is made. If the year taken away is not the
  agent's (rare), `"keep_agent_share": true` leaves the share. A partial
  refund keeps the year, so it changes no share by itself.

**Changed 2026-12-24 (owner):** the old **Support 10%** and **Sales &
Support 20%** roles are gone. Support (onsite help, shop setup, templates)
depends on location, distance and effort, so it is a **per-job fee** that the
customer and agent agree, paid in full to Gotigin, never a share of the
cloud year (§2.6). The cloud no longer offers or accepts the
`support` / `sales_and_support` roles; ledger rows written before the change
stay as they are.

Keep **percent only** in plans. Pay comes from Gotigin’s margin after the
shop has paid list (+ tax at the gateway). Snapshot role + rate at pay
time — never rewrite old rows when an agent’s type later changes.

### 2.5 Two planes + checkout attribution (implement this)

**Hard rule:** anyone who signs in on the **public product website**
(`/account`, `/shop`) is a **customer** only. Internal people (location
staff, agents, salaried remote, franchise) live in a **separate** Auth and
account pool — never rows in customer `accounts`.

#### Plane A — Customers (exists)

Firebase Auth + `khaynjo-cloud` customer tables. At checkout the customer
may enter the agent’s public **agent id** and choose a **purchase role**.

#### Plane B — Internal people

Stable `person_id` (accounting key; not email). Login email assigned by
Gotigin (`username@khaynjo.com` for Khaynjo). Kind includes `agent` (also
`location_staff`, `salaried_remote`, `franchise`). Agents also have:

- **Agent type** (capability — what options they may offer):
  - `sales` — Sales only
  - `support` — Support only
  - `sales_and_support` — Sales, Support, or Sales & Support
- Public **agent id** (what the customer types — same identity the agent
  shares; not a second vanity “code”).

#### Options the customer may pick

Intersect **agent type** with **shop state**:

| Agent type | First live-cloud buy | Already purchased (active / renewing) |
| --- | --- | --- |
| Sales | **Sales** | *(no agent role)* |
| Support | *(no agent role — support is quoted per job)* | *(no agent role)* |
| Sales & Support | **Sales** | *(no agent role)* |

“Already purchased” = the shop already has live cloud in term or grace.
The agent type stays on the profile: `support` still says who may take
onsite jobs (§2.6); it just gives no purchase role.

- No agent id → no commission row.
- Unknown / suspended / non-agent id → refuse checkout.
- Role not allowed for that agent + shop state → refuse checkout.

On paid activation: append-only commission ledger row (`pending`/`owed`;
hold period before payable is fine). Idempotent per checkout. Reversals =
new rows, never edits.

#### Build order

1. ~~Internal people + agent fields + public agent id (ops-created).~~ **Done** — migration `0013`, `POST /v1/ops/agents` (`KHAYNJO_OPS_TOKEN` / `scripts/create-agent.sh`). Plane B Auth still later.
2. ~~Checkout: `agent_id` + `purchase_role`; validate; store on checkout.~~ **Done**
3. ~~On pay: ledger row with snapshotted role + rate.~~ **Done**
4. ~~Shop/account UI: agent id + role chips (filtered as above).~~ **Done** (khaynjo.com account gate)
5. ~~Internal owed list~~ **Done** (read-only `GET /v1/ops/commissions`). **Payouts later** (needs owner process).

Do not put agent types, ids, or owed amounts on public marketing pages.

### 2.6 Onsite support jobs (agreed fee — **built 2026-12-25**)

Owner's rules (2026-12-24/25). The same rules and price apply to offline and
paid-cloud customers. Code: `services/khaynjo-cloud/src/onsite.rs`
(migrations 0024–0026), the "Onsite help from an agent" card on
khaynjo.com/account, the agent's private page khaynjo.com/agent-job, and
support's tool `services/khaynjo-cloud/scripts/onsite-jobs.sh`.

- **Gotigin sells the job; the agent is Gotigin's subcontractor.** Paddle's
  rules forbid selling for other sellers, so the customer buys from Gotigin
  (Paddle, ad-hoc price on its own product, tax added at checkout) and
  Gotigin pays the agent by bank / UPI outside Paddle.
- **Flow:** the customer (signed in) names an agent of type `support` or
  `sales_and_support`, gives contact name, phone, place and what they need
  → the agent gets a private link by mail (no sign-in; only the link's
  SHA-256 is stored) → they agree the price → the agent sends the quote
  (work, travel, other costs, support days ≤ 45, note) and sees what they
  will receive before sending → Gotigin approves it (or sends it back) →
  the customer sees the quote and pays Gotigin in full → the agent does the
  work and marks it done → the customer confirms "My shop is running" (or,
  after 7 days of silence, the cloud takes it that it is).
- **Gotigin's share: 25% of the whole total by default, travel included**
  (an agent could otherwise inflate travel). ₹10,000 → ₹2,500 Gotigin,
  ₹7,500 agent. Owner, 2026-12-28: such values "can change … some might
  change frequently or might differ from agent to agent". So the share,
  the quote maximum and the payment days are each a **default** (cloud
  settings `ONSITE_GOTIGIN_SHARE_BPS`, `ONSITE_MAX_TOTAL_INR`,
  `ONSITE_PAYOUT_PLAN`) that Gotigin can change for **one agent**
  (`onsite-jobs.sh terms <agent> --share 30 --max 15000`, `plan <agent> …`;
  table `agent_terms`, migration 0028) and for **one job** when approving
  it (`approve <ref> [plan] --share 30`; `max <ref> <rupees>`). A job keeps
  the share and plan it was approved with; a later change never rewrites
  it. A misspelt agent name is fixed with `terms <agent> --name "…"`; the
  agent id customers type never changes. The agent sees their own share on their page before sending a quote;
  the customer is never told the share (public texts say only that Gotigin
  keeps a share agreed with the agent).
- **At most ₹10,000 per job before tax, travel included** (owner,
  2026-12-25: setup should not cost much more than the ₹5,000 product,
  and it keeps agents from overcharging). No minimum beyond ₹0. Only
  Gotigin can allow more, one job at a time, before approval
  (`onsite-jobs.sh max <ref> <rupees>`; migration 0026); the agent's page
  shows the most and says so plainly when a quote is above it
  (`quote_over_max`). If Paddle will not charge an amount, the customer
  is told so plainly and support is mailed to send the quote back
  (`amount_not_payable`).
- **Agent paid later, by a payment plan agreed with each agent** (owner,
  2026-12-25: pay later, "it could prevent exploit"; the days are "an
  understanding … different with different agents depending upon
  relation"). The **default** is nothing at the start, **50% 20 days and
  50% 45 days** after the customer confirms the shop is running. Gotigin
  can set an agent's own plan (`onsite-jobs.sh plan <agent> 25@paid,75@running+30`),
  give one job its own plan when approving (`approve <ref> <plan>`), and
  pay a part earlier or later by agreement (`due <ref> <part> now|<time>`).
  A plan is up to 6 parts that add up to 100%, each waiting for the
  payment (`paid`) or "running", plus some days. Every part waits while a
  complaint is open. A job keeps the plan it was approved with, the agent
  sees it on their page before starting and in the approval mail, and the
  customer is never told the agent's days or percentages. Support lasts at
  most 45 days from "running"; help after that is a new job. Support is
  mailed when each part is due and records the payment with its reference.
- **Complaint:** the customer's "I'm not satisfied" stops the agent's
  unpaid parts at once. **No refund is automatic:** support speaks to both
  sides and decides each one (resume, another agent, or refund). **A refund
  is only the part not yet paid to the agent**; Gotigin keeps its share and
  the parts already paid.
- **The agent never came (no-show):** possible only before the shop is
  confirmed running; after that it is a normal complaint. Support first
  sends **another agent** at the same price (`reassign`); the first agent
  is **paused** (takes no new jobs). Only if no one can go is everything
  refunded, and that agent is paused too. With the default plan nothing is
  paid before the shop runs, so Gotigin has paid the agent nothing at that
  point; the most a faked no-show (agent and customer together) can cost
  Gotigin is its share and Paddle's fee. A plan with a part at payment
  (`@paid`) is a trust Gotigin gives that agent: that part is to be got back
  from them on a no-show.
- **Never more out than in:** parts paid to the agent plus refunds never
  exceed what the customer paid (Paddle's fee aside); the cloud refuses a
  payout or refund that would.
- **Proof for a payment dispute:** every step is kept with its time (the
  request, quote lines, approval, payment and its Paddle reference, "work
  done", the customer's confirmations, complaints, decisions):
  `onsite-jobs.sh show <ref>`.
- The customer never sees Gotigin's share; the agent sees it on their page.

Settings (environment of the cloud task; defaults are the owner's rules):

| Variable | Default | Meaning |
| --- | --- | --- |
| `ONSITE_GOTIGIN_SHARE_BPS` | `2500` | Gotigin's share of the total, in basis points (an agent's own: `terms --share`; one job: `approve --share`) |
| `ONSITE_PAYOUT_PLAN` | `50@running+20,50@running+45` | The default payment plan for agents without their own |
| `ONSITE_MAX_TOTAL_INR` | `10000` | Most a quote may total before tax, in rupees (an agent's own: `terms --max`; one job: `max`) |
| `SALES_COMMISSION_BPS` | `1000` | A sales agent's part of a shop's first cloud year, 0 to 5000 (an agent's own: `terms --sales`) |
| `SALES_AGENT_LATE_DAYS` | `30` | Days after paying a shop's first cloud year in which the customer can add a forgotten sales agent id on the account page, 0 to 365 (0 = only Gotigin) |
| `ONSITE_MAX_SUPPORT_DAYS` | `45` | Most support days a quote may include |
| `ONSITE_AUTO_RUNNING_DAYS` | `7` | Days after "done" before silence counts as "running" |
| `ONSITE_REFUND_GOTIGIN_SHARE` | `0` | `1` = an ordinary refund also gives back Gotigin's share |
| `ONSITE_AGENT_URL` | `https://khaynjo.com/agent-job` | Page the agent's link opens |
| `PADDLE_ONSITE_PRODUCT_ID` | — | Paddle product the jobs are sold under; without it jobs cannot be paid |

A job keeps the share and parts it was approved with, so a changed setting
only affects quotes approved afterwards. Suggested by Claude, not decided by
the owner: at most 5 open requests per
customer, the 7-day silence rule, and the no-show rules above
(proposed in the project chat on 2026-12-25, not yet answered).

---

## 3. Gotigin cost

Our costs, margins and the cost-versus-price workings are confidential and
are **not** kept in this public repo (owner's rule, 2026-12-21). They live
in the git-ignored `local/` folder.

---

## 4. Cancellation and refund (commercial)

Prepaid cloud/support terms are not unwound mid-term as a normal path; next
renewal is always the customer’s choice (no card is charged automatically:
each year is paid once, and a year bought before the current one ends starts
where it ends, with a new size applying at once — owner's decision,
2026-12-20); exceptions go to
[support@gotigin.com](mailto:support@gotigin.com). Full policy stack:

- Company: https://gotigin.com/cancellation  
- Brand: https://kumkaj.com/cancellation  
- Product: `/cancellation` on each product site (e.g. https://khaynjo.com/cancellation)

## 5. Subscription life, grace, deletion

Clock starts from **subscription end** (renewal moves the end date).

| Phase | Timing | Behaviour |
| --- | --- | --- |
| Paid year | **12 months** | Live cloud within configured quota + bandwidth |
| Grace | **1 month after** subscription ends | Internally still treat as covered cloud (**13 months** total run for a 12‑month sale) |
| Retrieve window | Through **2 months after** subscription ends | Local app unchanged; cloud may **reject new uploads**; existing cloud data remains **retrievable** |
| Delete eligible | **2 months after** subscription ends | Cloud data may be deleted |

### Notifications

- In the **2 months after** subscription ends (before delete): **weekly**
  automatic notices that data will be removed unless they renew / export.
- Those notices are **cancellable** in-product if they annoy the user.
- Still send a clear final warning before delete even if weeklies were muted.

### Quota while subscribed

- Raise ceiling only by changing configuration (and paying the new rate).
- User **can** clear cloud history for a chosen period to free **usage**
  inside the quota (destructive for that slice — say so in UI).

### Expiry and offline (non‑negotiable)

- Local / LAN continue **as if nothing happened**.
- Unpaid / expired / capped cloud never locks the till, never deletes
  local SQLite, never forces a worse “edition.”
- See vision §22.

---

## 6. Gate for other paid services

Future paid add-ons that require a cloud relationship use **live cloud**
(any configured quota) or **Custom**. Free forever alone does not
unlock that catalog. **Support-only** does not unlock sync add-ons.

WhatsApp: if the shop uses **their own** WABA via Wadhu Connect, **Meta’s
message bill is theirs**, not a Kumkaj Cloud cost. Connect relay hosting is
separate platform cost. Decided 2026-12-20: WhatsApp through Connect is
**included** with a live cloud year at no extra price
(`docs/WHATSAPP_CONNECT.md`).

House accounts (the company's own, `support@gotigin.com` by default) buy
like any customer, for ₹0: each shop has the year it bought, with an end
date, and renews the same way (`docs/LIVE_BILLING.md`, "House accounts").

---

## 7. Tax / gateway

- Send the gateway the **raw** configured amount (+ location as required).
- **Paddle** for tax-at-checkout (Gotigin India; Stripe Tax unsuitable as
  business location). Never strip tax to pass a smoke.
- Same formulas worldwide; only the invoice tax line changes by place of
  supply.

---

## 8. Rollout

1. Documented here (**2026-12-03** commercial revise: floor + dual slider +
   obligatory support).
2. **Khaynjo (2026-12-03):** migration `0008_configure_pricing`, `/v1/pricing`,
   checkout with `quota_gb` + `speed_mbps`, shop dual sliders (1 GB / 0.5 Mbps),
   account + app client aligned. Paddle ad-hoc amounts need `PADDLE_PRODUCT_ID`.
   Metering enforcement of GB/Mbps caps still follows sync work.
2b. **Khaynjo (2026-12-21):** quota-only price (₹5,000 for 10 GB, ₹300 per
   extra GB); the shop page has one slider (GB); app and account show no
   Mbps. Metering, quota and the re-download allowance built the same day
   (migration 0018, see "Metering, quota and the re-download allowance").
3. Copy shape to other Kumkaj apps when their cloud ships.
4. Revisit our costs (kept in `local/`) from real AWS/GCP bills + support workload after metering.

**Billing (Khaynjo):** sandbox Paddle + local mock —
[`services/khaynjo-cloud/docs/BILLING_SANDBOX.md`](../services/khaynjo-cloud/docs/BILLING_SANDBOX.md).
Do not advertise the new configure UI as live until Auth → connect → sync →
**live** billing can enforce quota and support.
