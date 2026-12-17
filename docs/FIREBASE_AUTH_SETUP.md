# Firebase Auth setup (product websites)

Each Kumkaj **product** site has its own Firebase project and Auth.
Kumkaj products each own a domain (`khaynjo.com`, `moklanjo.com`,
`kirano.shop`, `tabiyat.shop`), so Auth is enabled **per product site** —
not one shared brand login. (Wadhu’s products do not each have their own
domain; Auth there lives on the Wadhu site instead.)

This is site Auth for register / sign-in — not Wadhu Connect.

Cloud sync / one logical shop DB / offline guarantees: working discussion
in [`CLOUD_AND_SYNC_DISCUSSION.md`](CLOUD_AND_SYNC_DISCUSSION.md).

| Product | Domain | Firebase project |
| --- | --- | --- |
| Khaynjo | khaynjo.com | `khaynjo-2b2a2` |
| Moklanjo | moklanjo.com | `moklanjo-com` |
| Kirano | kirano.shop | `kirano-shop` |
| Tabiyat | tabiyat.shop | `tabiyat-shop` |

## Enabled now (same provider set as Wadhu site Auth)

| Method | Status |
| --- | --- |
| Email / password | On |
| Google | On |
| Phone | On (SMS needs Blaze billing on the project) |
| GitHub | On (Gotigin org OAuth app; secrets in `local/product-auth/`) |
| Microsoft | On (Entra app; secrets in `local/product-auth/`) |
| Apple | Postponed (same reason as Wadhu — Apple Developer membership) |

## Site UI (`/account`)

Per site under `sites/<product>/`:

- Page: `static/account/index.html`
- Client: `client/account-app.js` + `client/firebase-init.js`
- Build: `npm run build` → `static/js/account.js` + `firebase-init.js`
- Deploy: `./sites/<product>/scripts/deploy-firebase.sh`

`authDomain` is the **product domain** (not `*.firebaseapp.com` or `*.web.app`
from the Console snippet) so popups return to `https://<domain>/__/auth/handler`.
Google’s authorized redirect URI for each site is that product-domain handler
only. Do not add the Firebase-provided `firebaseapp.com` / `web.app` callback.

### Auth UX covered (Firebase; Apple still postponed)

| Flow | How |
| --- | --- |
| Register / sign-in (email) | One Continue form (`create` then fall back to `signIn`) |
| Federated | Google, Microsoft, GitHub popups |
| Phone | SMS + invisible reCAPTCHA |
| Email verification | Sent on signup; resend when signed in |
| Forgot password | `sendPasswordResetEmail` (soft copy; no account enumeration) |
| Change password | Re-auth (password or linked OAuth) then `updatePassword` |
| Add password | `linkWithCredential` when account has only OAuth/phone |
| Link more methods | `linkWithPopup` / `linkWithPhoneNumber` while signed in |
| Existing email, other method | Friendly `account-exists-with-different-credential` + `fetchSignInMethodsForEmail` |
| Sign out | `signOut` |

### Native apps (Lock screen)

Each Makepad app owns a copy of Identity Toolkit REST + cloud API client
(`apps/<product>/src/cloud_auth.rs`, `cloud_api.rs`) — same Firebase project
as that product’s site. Lock screen:

- **Continue** — email register-then-sign-in (same as site), then
  `GET /v1/me` (ensure account) + subscription/plans.
  Signing in proves who the person is, **not that the shop is theirs** (an
  account can be registered by anyone in a moment). So, since 2026-12-06
  (`cloud_auth::lock_sign_in`, each app its own copy):
  - the account a shop is **already linked to** opens that shop as Owner —
    the way back in when the PIN is forgotten;
  - **any other** sign-in opens nothing and saves nothing: the status line
    reads "Signed in as …" followed by "ENTER OWNER PIN", and the Owner's
    PIN then links the shop to that account (replacing an older link).
    Any unlock but the Owner's own PIN (a staff PIN, a login, an emergency
    PIN or login, the shop's own account), a lock, a shop switch or ten
    minutes drops it. An answer that arrives after anyone was let in, the
    till locked, another shop was opened, a newer sign-in started or Cancel
    was tapped is dropped unseen. The typed password is emptied when a
    sign-in ends and at every unlock and lock;
  - on a **Client** till the account is checked and nothing is linked (a
    shop is linked on the shop device).
- **Forgot password?** — `sendOobCode` PASSWORD_RESET (soft success).
- **Phone (SMS)** and **Google / Microsoft / GitHub** — in-app on Lock and
  Settings → Khaynjo account (`cloud_auth_inapp.rs`: SMS via Auth Emulator in
  development; providers via PKCE + loopback once native OAuth clients are
  set in `env/<env>.env`). There is no “open the website for other methods”
  button in the app.
- Tokens in sidecar `cloud_auth.secret` next to the books DB (wiped with
  uninstall); non-secret `cloud_*` meta in SQLite. The file records the Auth
  the session came from (`origin`: `<env>|<identity base>`); a session from
  another origin counts as signed out (never sent, refreshed or synced). One
  without an origin (saved before 2026-12-10) counts as production's.
- Override API host: `<PRODUCT>_CLOUD_API_BASE` (Fargate task IPs change) —
  a release build follows it only for an `https` address on a public host
  (never localhost, 127/8, 10/8, 172.16/12, 192.168/16, link-local or a
  `.local`/`.lan`/`.internal` name); a development build only for an http(s)
  address on this machine or the LAN. Anything else is ignored with one log
  line (stderr and the local diagnostics). Khaynjo's `KHAYNJO_CATALOGUE_BASE`
  follows the same rule.
- **Development builds** (`cargo <app>-dev`, `android-dev.sh`, `windows-dev.sh`
  dev) never reach this project: every address above is the local stack
  instead — the product's Auth Emulator, its local cloud API and the site
  preview (`apps/<app>/src/endpoints.rs`; [`DEV.md`](DEV.md) § Local services).
  Release builds never reach a local one.
- Local PIN + shop staff username unlock stay offline forever.

Do not invent a second auth system.

## Owner steps

1. **OAuth callbacks** — on the Gotigin GitHub and Microsoft OAuth apps, add
   each product’s `https://<domain>/__/auth/handler` only. Do not register
   `*.firebaseapp.com` or `*.web.app` as the callback.
2. **Kirano / Tabiyat Hosting** — attach `kirano.shop` / `tabiyat.shop` in
   Firebase Console → Hosting, then deploy.
3. **Blaze** — Phone SMS requires Blaze on that Firebase project (same as Wadhu).

## Deploy Auth providers

```bash
cd sites/khaynjo && firebase deploy --only auth
# …repeat per site, or use Identity Toolkit admin for phone / IdPs
```

Federated IdP secrets: gitignored [`local/product-auth/`](../local/product-auth/).
