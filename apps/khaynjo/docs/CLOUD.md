# Khaynjo Cloud commercial model

**Canonical (all Kumkaj products):** [`docs/CLOUD_PLANS.md`](../../../docs/CLOUD_PLANS.md).

Khaynjo uses the **same** yearly model as Moklanjo, Kirano, and Tabiyat
(2026-12-15 revise):

| Piece | List (ex-tax) — **what the shop pays** |
| --- | --- |
| Quota | ₹666.67/GB-yr (min 10 GB → ₹6,666.70) |
| Speed | ₹1,333.34/Mbps-yr (min 2.5 Mbps → ₹3,333.35) |
| **Minimum live cloud** (10 GB · 2.5 Mbps) | **₹10,000**/yr |
| Speed∶data money ratio at that minimum | **1∶2** (same as the old ₹1,500∶₹3,000 split) |
| Custom | Sales quote |

Standalone **dedicated support only** is **not** sold on self-serve anymore.

**Remote agents (internal only):** Gotigin pays Regional Sales Executive
**10%**, Regional Support Executive **10%**, or Regional Onsite Support
Executive **20%** of selling price — see `CLOUD_PLANS.md` §2.4. Never a
shop SKU or customer-facing line.

Gotigin planning COGS vs customer list: see **§3** of `CLOUD_PLANS.md`.

**Implementation:** `services/khaynjo-cloud/src/pricing.rs`; API `/v1/pricing`
+ checkout `quota_gb`/`speed_mbps`; shop dual sliders (1 GB / 0.5 Mbps).
Paddle configure amounts need `PADDLE_PRODUCT_ID`. See
`services/khaynjo-cloud/docs/BILLING_SANDBOX.md`.
