# Khaynjo Cloud commercial model

**Canonical (all Kumkaj products):** [`docs/CLOUD_PLANS.md`](../../../docs/CLOUD_PLANS.md).

Khaynjo uses the **same** yearly model as Moklanjo, Kirano, and Tabiyat:

| Piece | List (ex-tax) |
| --- | --- |
| Floor (live cloud seat) | ₹1,500/yr |
| Quota | ₹300/GB-yr (min 10 GB → ₹3,000) |
| Speed | ₹600/Mbps-yr (min 2.5 Mbps → ₹1,500) |
| Dedicated support | ₹3,000/yr (**obligatory** on live cloud) |
| **Minimum live cloud** | **₹9,000**/yr |
| Support only (no sync) | ₹3,000/yr |
| Support → cloud credit | `3000 × (days_left / 365)` |
| Custom | Sales quote |

Gotigin planning COGS vs customer list: see **§3** of `CLOUD_PLANS.md`.

**Implementation (2026-12-03):** migration `services/khaynjo-cloud/migrations/0008_configure_pricing.sql`;
API `/v1/pricing` + checkout `quota_gb`/`speed_mbps`; shop dual sliders
(1 GB / 0.5 Mbps); account deep-link; app `cloud_api` aligned. Paddle
configure amounts need `PADDLE_PRODUCT_ID`. See
`services/khaynjo-cloud/docs/BILLING_SANDBOX.md`.
