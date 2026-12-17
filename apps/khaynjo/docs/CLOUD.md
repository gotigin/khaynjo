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

**Agents (internal plane only):** customer enters **agent id** + **purchase
role** (Sales / Support / Sales & Support → 10% / 10% / 20%). Agent
**type** only limits which roles appear; already-purchased shops get
**Support** only. See `CLOUD_PLANS.md` §2.4–2.5. Never a shop SKU.
Customer Auth/DB stays separate from internal people.

Ops (interim, until Plane B Auth): `KHAYNJO_OPS_TOKEN` → `POST /v1/ops/agents`,
`GET /v1/ops/commissions`; local helper `services/khaynjo-cloud/scripts/create-agent.sh`.
Customer lookup: `GET /v1/agents/{agent_id}`. Account checkout gate collects
attribution before payment.

Gotigin planning COGS vs customer list: see **§3** of `CLOUD_PLANS.md`.

**Sign-in (app):** Lock screen and **Settings → Khaynjo account** — email /
password always; phone SMS and Google / Microsoft / GitHub in-app when the
build and `env/<env>.env` OAuth clients allow (`cloud_auth_inapp.rs`). No
“open the website for other methods” CTA. Website `/account` keeps the same
provider set for checkout.

**Sign out (app):** **Settings → Khaynjo account → Sign out** — the Owner, on
the shop device (`cloud_auth::may_sign_out`). On this device it removes the
session kept beside the shop's books (`cloud_auth.secret`) and the shop's link
to the account (`cloud_*` meta), stops the sync loop for that shop and
cancels a sign-in still on its way, so no new sync is sent or fetched. The
shop's copy in the cloud is kept; the Owner signing in again links it again.
Staff and Client tills do not see the button (`AppState::sign_out_cloud_on_this_device`).

**Android (app):** Makepad cannot open a browser there yet (`Cx::open_url` is
a stub), so **Cloud shop** copies the shop's link (`/shop?books=…`) and shows
it for the owner to paste into a browser, and Google / Microsoft / GitHub
sign-in is not offered (`cloud_auth::can_open_browser`). Email / password works.

**Implementation:** `services/khaynjo-cloud/src/pricing.rs`; API `/v1/pricing`
+ checkout `quota_gb`/`speed_mbps`; shop dual sliders (1 GB / 0.5 Mbps).
Paddle configure amounts need `PADDLE_PRODUCT_ID`. See
`services/khaynjo-cloud/docs/BILLING_SANDBOX.md`.
