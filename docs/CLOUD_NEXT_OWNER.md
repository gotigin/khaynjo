# Cloud next session (owner)

## Done

- HTTPS APIs: `https://api.khaynjo.com` / `api.moklanjo.com` / `api.kirano.shop` / `api.tabiyat.shop`.
- Sites + apps use those HTTPS bases; Firebase Hosting redeployed.
- **Stripe discarded** for Gotigin cloud billing: India is not a supported *business location* for Stripe Tax (`stripe_tax_inactive`). Code/routes/env no longer offer Stripe.
- Billing: **Paddle sandbox** for local/LAN; unpaid **mock** only for API smoke (`./khaynjo-dev mock`).
- **Khaynjo local/LAN first:** `./khaynjo-dev` boots the site + Auth Emulator + local API + your dev database (Docker compose) + Mailpit + **Paddle sandbox checkout** (pay / cancel / decline); Ctrl+C stops it all. Starting dev never touches AWS and must not pause the live API. Moklanjo, Kirano, Tabiyat: `./sites/<product>/scripts/preview-web.sh` (same stack).
- Testing rules: [TESTING.md](TESTING.md). Sandbox guide: [services/khaynjo-cloud/docs/BILLING_SANDBOX.md](../services/khaynjo-cloud/docs/BILLING_SANDBOX.md).

## Prove on local/LAN (default)

```bash
# From kumkaj-workspace root — one command; never touches AWS
./khaynjo-dev              # Paddle sandbox checkout (./khaynjo-dev fast = no wasm build)
# Phone / other till: http://<LAN_IP>:8012
./khaynjo-dev stop
# The live API stays running. Local dev does not start or stop it.
```

## Next — live flip (only after local/LAN green)

**Runbook: [`LIVE_BILLING.md`](LIVE_BILLING.md)** (2026-12-20) — exact steps and the script that does them. The list below is the summary.

1. Owner explicitly approves `BILLING_MODE=live`.
2. Live catalog: quota/speed configure — min ₹10k/yr ex-tax (speed∶data 1∶2 at that floor); see [`CLOUD_PLANS.md`](CLOUD_PLANS.md).
3. Live API key + client token + live notification URL → `/v1/billing/webhooks/paddle`.
4. Live `paddle_price_id`s on plans; SSM secrets; keep `BILLING_ALLOW_MOCK=0`.
5. One real card E2E on `khaynjo.com` / `api.khaynjo.com` (the live API stays running).
6. SES production sending for `noreply@khaynjo.com` (no `MAIL_SMTP_URL` on AWS).

## Blocked

- `BILLING_MODE=live` until you explicitly approve.
