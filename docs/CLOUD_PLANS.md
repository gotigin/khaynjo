# Kumkaj Cloud plans (yearly)

**Status:** product commercial decision (updated **2026-12-03**). **Same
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
shape. Self-serve cloud is now **quota slider + speed slider** only, with
**₹10,000**/yr ex-tax minimum at 10 GB + 2.5 Mbps. How Gotigin pays
**remote agents** (internal commission, never a shop line) is §2.4.

---

## 1. What the customer can buy

| # | Offer | What they get |
| --- | --- | --- |
| 1 | **Free forever** | Full local product + LAN Server/Client. No cloud fee. |
| 2 | **Live cloud (configure)** | Free forever **+** live sync. Customer picks **quota (GB)** and **speed (Mbps)** independently at purchase. Min **₹10,000**/yr ex-tax. |
| 3 | **Custom** | Free forever **+** cloud/support terms agreed with that client (sales quote). |

~~Dedicated support only (₹3,000/yr, no live sync)~~ — **removed** from
self-serve (2026-12-15).

### What live cloud configures (separately)

- **Quota (data amount):** how much cloud data they may use (GB/year entitlement).
- **Speed (sync bandwidth cap):** throttle while transferring — **not** more yearly data. Same GB costs roughly the same egress whether slow or fast; speed only changes how quickly that GB moves.

### Customer copy vs internal numbers

- Shop / account: lead with **quota (GB)** and a soft speed line (“faster sync”); show the **running yearly total** (ex-tax).
- Exact **Mbps** figures are fine in the configure UI if labeled clearly; do **not** imply that higher Mbps alone increases yearly data beyond the GB slider.
- Enforcement, metering, and COGS tracking use the numeric GB + Mbps the subscription stores.

### What does **not** vary by configuration

- **Live** when connected — no “nightly only” tier; Mbps is throttle, not poll interval.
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

### 2.1 Live cloud formula (2026-12-15)

Anchor: at **10 GB + 2.5 Mbps**, keep the previous **speed∶data** money
ratio **₹1,500∶₹3,000 = 1∶2**, and set that package to **₹10,000**/yr
ex-tax. Floor and support lines are **folded into** these rates (not sold
alone).

| Component | Customer list | Rule |
| --- | --- | --- |
| **Quota** | **₹666.67 / GB-yr** | Minimum **10 GB** → **₹6,666.70** at the floor. `GB ≥ 10`, step 1 GB. |
| **Speed** | **₹1,333.34 / Mbps-yr** | Minimum **2.5 Mbps** → **₹3,333.35** at the floor. Step **0.5 Mbps**. |

Same ratio another way: **1 GB** and **0.5 Mbps** each cost one **unit**
(₹666.67). So 2.5 Mbps = 5 units, 10 GB = 10 units → 15 units → **₹10,000.05**
(paise rounding; treat as **₹10,000**).

**Yearly raw total (ex-tax):**

```text
total ≈ (GB + Mbps / 0.5) × ₹666.67
      = GB × 666.67 + Mbps × 1,333.34
```

with **GB ≥ 10**, **Mbps ≥ 2.5**.

**Minimum live cloud cart:** 10 GB + 2.5 Mbps → **₹10,000**/yr ex-tax.

### 2.2 Worked examples (ex-tax, rounded to nearest rupee)

| Configuration | Quota | Speed | **Customer total** |
| --- | --- | --- | --- |
| 10 GB · 2.5 Mbps | 6,667 | 3,333 | **₹10,000** |
| 20 GB · 2.5 Mbps | 13,333 | 3,333 | **₹16,667** |
| 20 GB · 5 Mbps | 13,333 | 6,667 | **₹20,000** |
| 25 GB · 5 Mbps | 16,667 | 6,667 | **₹23,333** |
| 40 GB · 5 Mbps | 26,667 | 6,667 | **₹33,333** |
| 50 GB · 5 Mbps | 33,333 | 6,667 | **₹40,000** |
| 40 GB · 10 Mbps | 26,667 | 13,333 | **₹40,000** |

**India GST 18% example (not a second price list):** min live ₹10,000 raw →
₹11,800 if GST applies.

### 2.3 Custom

Sales-led yearly amount, quota, speed, and support terms. May sit below the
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
| **Sales** | **10%** |
| **Support** | **10%** |
| **Sales & Support** | **20%** (10% + 10%) |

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
| Sales | **Sales** only | *(no agent role — sales not offered)* |
| Support | **Support** only | **Support** only |
| Sales & Support | **Sales** · **Support** · **Sales & Support** | **Support** only |

“Already purchased” = the shop already has live cloud in term or grace.
Sales and Sales & Support are hidden then — only Support remains (when the
agent type allows it).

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

---

## 3. Gotigin cost (planning COGS) — where we stand

Planning figures for **ap-south-1**-class infra (AWS egress ~$0.1093/GB,
managed storage ~$0.127/GB-mo, ~₹83/$). **Revisit from real bills after
metering ships.** Support COGS is **human time**, not egress — track
separately; agent support is §2.4 commission, not an infra line.

### 3.1 Cost pieces (Gotigin)

| Piece | What it is | Planning COGS |
| --- | --- | --- |
| **Platform / floor** | Attributed API + Postgres + ops share per live shop | **~₹2,900**/yr |
| **Quota (variable)** | Egress (if burned) + storage year-round + DB I/O/backup adder | **~₹220 / GB-yr** → **~₹2,200 / 10 GB** |
| **Speed (capacity)** | Fairness / peak headroom — **not** a clean AWS “per Mbps” invoice; same yearly GB ≈ same egress ₹ | **~₹500 / Mbps-yr** → **~₹1,250 / 2.5 Mbps** |
| **Support / sales labour** | Remote-agent commission (§2.4) | **Human** — % of selling price; not a shop SKU |

Notes:

- Platform COGS ~₹2,900 sits inside the **₹10,000** min bundle (quota + speed unit rates). There is no separate floor or support line for the shop.
- Higher Mbps with the **same** GB does **not** multiply egress; it empties quota faster. Quota is the main volume cost driver.

### 3.2 Side-by-side: customer pays vs we spend (infra only)

Infra COGS below = platform + quota variable + speed capacity tax. Remote-agent
pay (§2.4) is extra for Gotigin, never a customer line.

| Configuration | **Customer list** | **Gotigin infra COGS** | After infra, before agent commission |
| --- | --- | --- | --- |
| Min: 10 GB + 2.5 Mbps | **₹10,000** | ~₹2,900 + ₹2,200 + ₹1,250 = **~₹6,350** | **~₹3,650** |
| 20 GB + 5 Mbps | **₹20,000** | scale with GB + Mbps capacity | — |
| 50 GB + 5 Mbps | **₹40,000** | scale with GB + Mbps capacity | — |

Rough stand at **minimum**: customer **₹10,000** vs infra **~₹6,350** → about
**₹3,650/yr** before remote-agent commission (§2.4: **10%** / **10%** /
**20%** of selling price). Revisit §3 from real AWS bills after metering.

### 3.3 Unit rates (quick reference)

| | Customer list | Gotigin planning COGS |
| --- | --- | --- |
| Per GB-yr | ₹666.67 | ~₹220 (egress + storage + I/O adder) |
| Per Mbps-yr | ₹1,333.34 | ~₹500 (capacity / peak headroom share) |
| Min package | ₹10,000 | ~₹6,350 |
| Remote-agent pay (§2.4) | — (not a customer charge) | Gotigin pays agent 10% / 10% / 20% of list |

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
(any configured quota/speed) or **Custom**. Free forever alone does not
unlock that catalog. **Support-only** does not unlock sync add-ons.

WhatsApp: if the shop uses **their own** WABA via Wadhu Connect, **Meta’s
message bill is theirs**, not Kumkaj Cloud COGS. Connect relay hosting is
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
   obligatory support; COGS vs list table).
2. **Khaynjo (2026-12-03):** migration `0008_configure_pricing`, `/v1/pricing`,
   checkout with `quota_gb` + `speed_mbps`, shop dual sliders (1 GB / 0.5 Mbps),
   account + app client aligned. Paddle ad-hoc amounts need `PADDLE_PRODUCT_ID`.
   Metering enforcement of GB/Mbps caps still follows sync work.
3. Copy shape to other Kumkaj apps when their cloud ships.
4. Revisit §3 COGS from real AWS/GCP + support workload after metering.

**Billing (Khaynjo):** sandbox Paddle + local mock —
[`services/khaynjo-cloud/docs/BILLING_SANDBOX.md`](../services/khaynjo-cloud/docs/BILLING_SANDBOX.md).
Do not advertise the new configure UI as live until Auth → connect → sync →
**live** billing can enforce quota, Mbps, and support.
