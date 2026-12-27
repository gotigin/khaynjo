# Testing principles (Gotigin / Kumkaj)

**Canonical rule for humans and agents.** Tests exist to protect product intent.
They do **not** exist so we can declare victory by making a check go green.

Incident that triggered this doc (2026-11-23): an agent **removed Stripe
`automatic_tax`** so a smoke would pass. That violated tax-at-gateway intent.
Research later showed Stripe Tax cannot serve an India-based merchant at all;
**Stripe was removed** from Kumkaj billing in favor of Paddle. This document
still forbids gutting requirements to green a check.

---

## 1. What tests are for

| Aim | Meaning |
| --- | --- |
| **Prove real behavior** | The app, site, or API still does what product docs and owners require. |
| **Fail loudly when intent breaks** | A red check means “fix the product or the environment,” not “mute the assertion.” |
| **Gate ship** | Certs / smokes / CI block release when requirements are unmet. |
| **Document contracts** | A test name and assertion should read like a requirement. |

Tests serve the product. **The product must never be rewritten to serve the test.**

---

## 2. Absolute prohibitions

Do **not**, for the sake of a green result:

1. **Disable, stub, or omit a product requirement** (tax, auth, payment, webhooks, quotas, privacy, offline rules, etc.).
2. **Comment out or weaken assertions** so a known broken path “passes.”
3. **Ship feature flags / env defaults that fake success in production or public sandbox** (e.g. unpaid “mock activate” on public APIs without an explicit local-only gate).
4. **Rewrite docs** to say a bypass is acceptable when product docs still require the real behavior.
5. **Treat harness-only success as product-ready** (e.g. `SMOKE PASSED (mock-only)` ≠ Stripe/Paddle/tax ready).
6. **Add `#[ignore]`, skip, or soft-assert** on a requirement test just to clear CI — unless the test is explicitly a manual/device soak and the skip reason is honest and temporary with an owner ticket.

If the only way to green a check is to gut the product, **leave the check red** and fix the real blocker (config, gateway, code, or docs that were wrong).

---

## 3. Allowed harnesses (honest, local, labeled)

These are OK **only** when clearly scoped and never mistaken for full product proof:

| Harness | Allowed when | Must |
| --- | --- | --- |
| Mock billing / `BILLING_ALLOW_MOCK=1` | Local Docker smoke | Stay off AWS / public Hosting; output must say **mock-only** |
| `DEV_AUTH_BYPASS` | Debug builds + API-only local smoke | Never on AWS / release; **not** for account-UI product paths |
| Firebase **Auth Emulator** | Every local page and local cloud API (dev = complete local) | Started by the site's `preview-web.sh` (`scripts/dev-stack.sh <site> up`; one per product: kumkaj 9110, moklanjo 9111, khaynjo 9112, kirano 9113, tabiyat 9114). A page served from this machine or the LAN picks it by its own address (`sites/_shared/client/dev-mode.js`) — no injection; the real domain never uses it. `scripts/check-dev-prod-split.sh` guards this |
| App **development builds** (`cfg(kumkaj_dev)`) | Every local app run and test: `dev.sh` / `cargo <app>-dev`, `android-dev.sh`, `windows-dev.sh` (dev), `cargo test` | Talk only to the local stack (`apps/<app>/src/endpoints.rs`): the product's Auth Emulator, local cloud API and site preview on `KUMKAJ_DEV_HOST` (loopback or LAN only); Khaynjo's WhatsApp dead-ends locally; a saved production session counts as signed out. Release packages never point at a local address. Start the stack first (`./sites/<app>/scripts/preview-web.sh`). `scripts/check-dev-prod-split.sh` guards it; the endpoint and session-origin tests run in both builds: `cargo test -p kumkaj-<app> --lib -- endpoints session_origin`, again with `KUMKAJ_ENV=production` |
| Paddle **sandbox** overlay | Local/LAN pay/cancel/decline (`./khaynjo-dev`) | Activation via `/v1/billing/confirm` (no ngrok); leave `api.*` webhooks alone; do not keep ECS warm for this |
| Mailpit (`MAIL_SMTP_URL`) | Local plan-confirmation mail | Not SES (a debug build never sends through SES); UI khaynjo `:8025`, moklanjo `:8026`, kirano `:8027`, tabiyat `:8028` |
| UI smoke on Xvfb | Automated desk flows | Fail on real stalls / wrong UI; no “pid alive = pass” |
| Product cert tiers | Ship gates | See `product-cert.sh` / DEV.md — do not skip store tiers casually |

A harness proves **that harness’s contract**. It does not prove tax, live payment, or store readiness unless it explicitly exercises those.

---

## 4. When a test fails for a good reason

1. **Read the failure** — is the product wrong, the env incomplete, or the test wrong?
2. If **product is wrong** → fix product to match docs / owner intent.
3. If **env is incomplete** (e.g. Stripe Tax not registered) → **keep the failure**; complete setup; or use a gateway that can fulfill the same requirement. Do not delete the requirement.
4. If **test is wrong** (asserts something docs never required) → fix or **delete** the bogus test. Do not change the product to match a bad test.
5. If **test only exists to look green** → **remove it**. Fooling ourselves is worse than no test.

---

## 5. Bogus tests — remove them

Delete or rewrite a test that:

- Passes while the user-visible / API behavior still violates docs.
- Passes by asserting implementation trivia unrelated to intent.
- Was added only after softening production code.
- Soft-fails (`warn` / `continue`) on critical paths without failing the job.

Prefer one strict failing test over ten green lies.

---

## 6. Naming and reporting

- Prefer names that state intent: `checkout_applies_gateway_tax`, not `checkout_ok`.
- Smoke / cert output must distinguish levels, e.g.:
  - `PASSED (mock-only local harness)`
  - `PASSED (Stripe Tax + signed webhook)`
  - `FAILED — stripe_tax_inactive (requirement unmet)`
- Never rename a mock pass to imply gateway or store readiness.

---

## 7. Agents and reviewers

- Before changing product code to clear a red check, ask: **“Would a paying customer still get the required behavior?”** If no, do not change the product that way.
- Cursor rule: [`.cursor/rules/tests-serve-product.mdc`](../.cursor/rules/tests-serve-product.mdc) (`alwaysApply`).
- Billing/tax requirements: [`CLOUD_PLANS.md`](CLOUD_PLANS.md), per-cloud `docs/BILLING_SANDBOX.md`.
- Ship gates: Product Certification Kit in [`DEV.md`](DEV.md).

---

## 8. Khaynjo: every suite and how to run it

What each check proves, as run on **2026-12-17** (results in the PR that
added this section). Run them from the repository root unless a line says
otherwise. A green run of one line proves that line's contract only.

| Check | Command | Proves |
| --- | --- | --- |
| App suite | `cargo test -p kumkaj-khaynjo --no-fail-fast` | Library tests, the shell tests (`--bins`: nav slots and Settings panels exist in the UI, cloud client rules, lock-screen sign-in, the Owner's Settings sign-out, the window named after the app, first-run statuses from the packs) and `tests/user_journeys.rs`. The library tests include the text guards: every pack row in its pack's own script, nothing stored as mojibake in a pack or in the app's own `.rs` / `.md` files. And the message guards: a status or error message reads in the person's language with its toast colour from the English, every `msg_*` key holds words the code still writes, and the English-only messages left in code only go down (L6). Also: a hole that holds an amount only takes a number, so a sentence with similar words is not read as that message; and a refused extra-till request reads as its name, then the reason, each translated on its own; a list of like messages (two cart lines that still need an option) is read one part at a time |
| No-print suite | `env -u KUMKAJ_PRINT_SINK ./scripts/check-tests-never-print.sh khaynjo -- --no-fail-fast` | The same suite never reaches `lp` / `lpr` / `xdg-open` |
| User journeys | `./scripts/run-user-journeys.sh khaynjo` | Nine books-level journeys through the store (`tests/user_journeys.rs`): a dine-in cycle, a second KOT, a cancel after send, khata settle and refund, a parcel counter sale (stock down, cash in the Day book), split tender, a void, parallel tables, staff PINs and the books report. No printer or browser call. There is no window in it, so DeviceSetup and the template step are not covered here |
| UI smoke (desktop) | `./scripts/run-ui-smoke-isolated.sh` | The real window on Xvfb, on seeded books unlocked with a test PIN. It goes through the side rail and every screen, a table ticket, and a cash sale whose Day book cards must match the store's own totals. It also opens each Settings panel and checks that an empty-cart Pay is refused. It starts a private PulseAudio null sink, so a machine without sound does not log an audio error that the log scan would count. DeviceSetup and the template step are skipped (the books are seeded). It builds the app and runs the copy cargo just wrote, including when `CARGO_TARGET_DIR` is set; an older `target/debug` copy in the checkout is not used |
| First start (by hand) | Install a package into an empty `HOME` and drive the window | DeviceSetup → template → Lock → sale → Day book, the way a new shop meets it (offline, the template step offers Skip for now). No script drives these first screens yet: do it once per release on each platform you ship |
| Lock guard | `./scripts/check-lock-guards.sh` | No `set_status` / `paint_*` / `go` while holding `app_state()` |
| App words | `./scripts/check-ui-translations.sh --app khaynjo`; `./scripts/check-language-parity.sh` | Every UI text keyed and in all 110 packs |
| Site words | `./scripts/check-ui-translations.sh --site all`; `./scripts/check-app-site-glossary.sh` | No scaffold stand-ins; app and site use the same shop headwords |
| Site crate | `cargo test -p khaynjo-site` | Every pack has every key and placeholder; no English left in most packs (except the owner's `PENDING_L1` list); every row stored as typed (no display-order right-to-left text, no `u200d` spelled out, no UTF-8 read back as Latin-1); every character drawn by the site fonts; word marks in th/lo/km/my |
| Site pages | `cd sites/khaynjo && npm run build`; `./scripts/check-shop-static.sh` | The /shop and /account bundles rebuild; `catalog.test.mjs` (prices in whole rupees, cart and Books id rules) |
| Dev/prod split | `./scripts/check-dev-prod-split.sh` | Development builds and local pages talk only to the local stack |
| Cloud API | `cd services/khaynjo-cloud && cargo test --bins` | Unit tests (the crate is outside the workspace and has no lib target) |
| Cloud API + Postgres | `KHAYNJO_TEST_DATABASE_URL=postgres://…/khaynjo_test cargo test --bins -- --include-ignored --test-threads=1` (from `services/khaynjo-cloud`, on a fresh database) | Checkout, activation, per-shop entitlements, agent role matrix and commission against a real Postgres. Any local Postgres works; Docker is not needed |
| App ↔ local cloud | `KHAYNJO_CLOUD_API_BASE=http://127.0.0.1:<api> cargo test -p kumkaj-khaynjo --lib the_sync_round_against_a_local_cloud -- --ignored` | Unpaid → checkout → mock payment → sync → rename echo → another account refused (409) |
| Site ↔ real API | `sites/khaynjo/scripts/real-api-smoke.sh` (throwaway Postgres in Docker), or `node sites/khaynjo/scripts/real-api.mjs` against a running stack with `API`, `SITE`, `AUTH_EMU`, `CHROMIUM` and `OPS_TOKEN` set | Real pages in Chromium: `?books=` taken once, both sign-outs clear the Books id and cart across a reload, the agent step (unknown agent refused, role chips per agent type, renewal = Support only, commission) and a mock payment. Uses `sites/khaynjo/public/` when it is built and stops if that is older than the site sources; rebuild with `./sites/khaynjo/scripts/preview-web.sh --no-serve`. **mock-only**: no Paddle, no tax |
| Product cert | `./scripts/product-cert.sh khaynjo --tier=fast` | The fast ship gate; the store tiers need devices and signing |

Running these in a container as root: Chromium needs `--no-sandbox`, so
point `CHROMIUM` at a two-line wrapper
(`exec /path/to/chromium --no-sandbox "$@"`) rather than changing the
script. `./sites/khaynjo/scripts/preview-web.sh` always stages the menu
catalogue, so the local site shows the same shelf as production.

---

## 9. Short pledge

> We write tests so the product stays honest.  
> We do not rewrite the product so the tests look honest.
