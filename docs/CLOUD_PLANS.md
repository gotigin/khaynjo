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
with locked GB+Mbps ladders). Self-serve cloud is now **floor + quota slider
+ speed slider + obligatory dedicated support**.

---

## 1. What the customer can buy

| # | Offer | What they get |
| --- | --- | --- |
| 1 | **Free forever** | Full local product + LAN Server/Client. No cloud fee. |
| 2 | **Live cloud (configure)** | Free forever **+** live sync. Customer picks **quota (GB)** and **speed (Mbps)** independently at purchase. **Dedicated online support is included** (obligatory). |
| 3 | **Dedicated support only** | Online support **without** live sync. For Free forever shops that want a human. |
| 4 | **Custom** | Free forever **+** cloud/support terms agreed with that client (sales quote). |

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

### 2.1 Live cloud formula

| Component | Customer list | Rule |
| --- | --- | --- |
| **Floor** (live cloud seat) | **₹1,500**/yr | Required for any live cloud. Not sold alone. |
| **Quota** | **₹300 / GB-yr** | Minimum **10 GB** → **₹3,000** at the floor. Slider may go above 10 GB; price = `GB × 300` with `GB ≥ 10`. |
| **Speed** | **₹600 / Mbps-yr** | Minimum **2.5 Mbps** → **₹1,500** at the floor. Slider may go above 2.5; price = `Mbps × 600` with `Mbps ≥ 2.5`. |
| **Dedicated support** | **₹3,000**/yr | **Obligatory** on every live cloud subscription (bundled; not optional at cloud checkout). |

**Yearly raw total (ex-tax):**

```text
total = 1500 + (GB × 300) + (Mbps × 600) + 3000
      = 4500 + 300·GB + 600·Mbps
```

with **GB ≥ 10**, **Mbps ≥ 2.5**.

**Minimum live cloud cart:** 10 GB + 2.5 Mbps →

`₹1,500 + ₹3,000 + ₹1,500 + ₹3,000 =` **₹9,000**/yr ex-tax.

### 2.2 Support only

| Offer | Customer list |
| --- | --- |
| Dedicated online support (no live sync) | **₹3,000**/yr |

### 2.3 Support-only → live cloud (credit)

If the shop already paid for support-only and then buys live cloud (which
includes support), credit the **unused** portion of the support year so they
are not charged twice:

```text
credit = 3000 × (days_left / 365)
```

Clamp **0 ≤ credit ≤ 3,000**. Apply as a checkout discount/credit against the
live cloud total. Prefer **days left until support term end** as the source of
truth. After upgrade, run **one** support entitlement inside cloud — do not
keep a second support-only sub.

Equivalent form: `3000 − (3000 / 365) × days_consumed` when `days_consumed`
is measured on the same term.

### 2.4 Custom

Sales-led yearly amount, quota, speed, and support terms. May sit below the
self-serve minimum or above any slider point. Still tax-exclusive raw + tax at
the gateway. Never a self-serve fixed SKU.

### 2.5 Worked customer examples (ex-tax)

| Configuration | Floor | Quota | Speed | Support | **Customer total** |
| --- | --- | --- | --- | --- | --- |
| Min live | 1,500 | 10 GB → 3,000 | 2.5 → 1,500 | 3,000 | **₹9,000** |
| Speed-heavy | 1,500 | 10 GB → 3,000 | 12.5 → 7,500 | 3,000 | **₹15,000** |
| Quota-heavy | 1,500 | 50 GB → 15,000 | 2.5 → 1,500 | 3,000 | **₹21,000** |
| High both | 1,500 | 50 GB → 15,000 | 12.5 → 7,500 | 3,000 | **₹27,000** |

**India GST 18% example (not a second price list):** min live ₹9,000 raw →
₹10,620 if GST applies.

---

## 3. Gotigin cost (planning COGS) — where we stand

Planning figures for **ap-south-1**-class infra (AWS egress ~$0.1093/GB,
managed storage ~$0.127/GB-mo, ~₹83/$). **Revisit from real bills after
metering ships.** Support COGS is **human time**, not egress — track
separately; list ₹3,000 is the commercial cover, not an infra line.

### 3.1 Cost pieces (Gotigin)

| Piece | What it is | Planning COGS |
| --- | --- | --- |
| **Platform / floor** | Attributed API + Postgres + ops share per live shop | **~₹2,900**/yr |
| **Quota (variable)** | Egress (if burned) + storage year-round + DB I/O/backup adder | **~₹220 / GB-yr** → **~₹2,200 / 10 GB** |
| **Speed (capacity)** | Fairness / peak headroom — **not** a clean AWS “per Mbps” invoice; same yearly GB ≈ same egress ₹ | **~₹500 / Mbps-yr** → **~₹1,250 / 2.5 Mbps** |
| **Support** | Dedicated online support labour | **Human** (not in infra table); covered by **₹3,000** list |

Notes:

- Floor list **₹1,500** is **below** platform COGS ~₹2,900 on purpose — margin is taken on the **bundle** (quota + speed + support), not on the seat alone. **Do not sell floor alone.**
- Higher Mbps with the **same** GB does **not** multiply egress; it empties quota faster. Quota is the main volume cost driver.

### 3.2 Side-by-side: customer pays vs we spend (infra only)

Infra COGS below = platform + quota variable + speed capacity tax. **Support
labour is extra** on both sides of the business (customer pays ₹3,000; we
spend agent time).

| Configuration | **Customer list** | **Gotigin infra COGS** | **Infra margin** (before support labour) |
| --- | --- | --- | --- |
| Min: 10 GB + 2.5 Mbps | **₹9,000** (incl. ₹3k support) | ~₹2,900 + ₹2,200 + ₹1,250 = **~₹6,350** | **~₹2,650** toward support labour + profit |
| 10 GB + 12.5 Mbps | **₹15,000** | ~₹2,900 + ₹2,200 + ₹6,250 = **~₹11,350** | **~₹3,650** |
| 50 GB + 2.5 Mbps | **₹21,000** | ~₹2,900 + ₹11,000 + ₹1,250 = **~₹15,150** | **~₹5,850** |
| 50 GB + 12.5 Mbps | **₹27,000** | ~₹2,900 + ₹11,000 + ₹6,250 = **~₹20,150** | **~₹6,850** |

Rough stand at **minimum**: customer **₹9,000** vs infra **~₹6,350** → about
**₹2,650/yr** left before counting how much of the included support is
actually used. If support delivery is light, that residual is profit; if
support is heavy, it can consume most of that gap.

### 3.3 Unit rates (quick reference)

| | Customer list | Gotigin planning COGS |
| --- | --- | --- |
| Floor / seat | ₹1,500/yr | ~₹2,900/yr |
| Per GB-yr | ₹300 | ~₹220 |
| Per Mbps-yr | ₹600 | ~₹500 |
| Support | ₹3,000/yr | human |

---

## 4. Cancellation and refund (commercial)

Prepaid cloud/support terms are not unwound mid-term as a normal path; next
renewal is always the customer’s choice; exceptions go to
[support@gotigin.com](mailto:support@gotigin.com). Full policy stack:

- Company: https://gotigin.com/cancellation  
- Brand: https://kumkaj.com/cancellation  
- Product: `/cancellation` on each product site (e.g. https://khaynjo.com/cancellation)

## 5. Subscription life, grace, deletion

Clock starts from **subscription end** (renewal moves the end date).

| Phase | Timing | Behaviour |
| --- | --- | --- |
| Paid year | **12 months** | Live cloud within configured quota + bandwidth; support included |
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
separate platform cost.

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
