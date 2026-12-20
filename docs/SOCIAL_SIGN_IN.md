# Social sign-in in the Khaynjo app: owner steps

The app's Google, Microsoft and GitHub buttons (Lock screen and Settings →
Khaynjo account) open the provider's page in the system browser and get the
answer back on this device (`apps/khaynjo/src/cloud_auth_inapp.rs`). Each
button shows only in a release build whose env file switches it on. The
website's sign-in (`khaynjo.com/account`) is not touched by any step here.

Firebase project: `khaynjo-2b2a2`. Work in this order (least effort first).

## Where the values go

- Switches: `apps/khaynjo/env/production.env` (in git).
- Google: the downloaded client JSON at `local/khaynjo-desktop-client-secret.json`
  (repo root, git-ignored) on the machine that builds the release packages. The
  repo is public, and Google revokes client secrets it finds in public code.
  `env/production.local.env` (git-ignored too) can override any value.
- Microsoft and GitHub need no values: Firebase's own apps do the exchange.

## 1. Microsoft: one redirect address, nothing to copy

Firebase's own Microsoft app does the sign-in, because Firebase does not take a
Microsoft token that the app got with a different client (it cannot check
whom the token was issued to). That app's client id is
`8ce08714-637d-4a0c-9790-69ec641fa3be`.

1. Open <https://entra.microsoft.com> with the Microsoft account that set up
   Microsoft sign-in for the website.
2. App registrations → All applications → open the app whose Application
   (client) ID is `8ce08714-637d-4a0c-9790-69ec641fa3be`.
3. Authentication → under **Web** (it already lists the website's
   `/__/auth/handler` address) → Add URI →
   `http://localhost` → Save. Do not add it under "Mobile and desktop
   applications": Firebase swaps the code with the app's secret, which only
   a Web address allows.
4. In `apps/khaynjo/env/production.env` set `KHAYNJO_OAUTH_MICROSOFT_ENABLED=1`.

## 2. Google: a Desktop client (id and secret)

1. Open <https://console.cloud.google.com/auth/clients?project=khaynjo-2b2a2>.
2. Create client → Application type **Desktop app** → Name `Khaynjo app` →
   Create.
3. Download the client's JSON right away, because Google may show the secret
   only once. Save it as `local/khaynjo-desktop-client-secret.json` at the
   repo root. Git ignores `local/`, and release builds read the client ID and
   secret from that file. Nothing goes in `production.env`.
4. You don't need to fill in any redirect addresses: a Desktop client accepts
   `http://127.0.0.1` on any port.

Firebase takes ID tokens from any client in its own project, so there is no
Firebase step. The consent screen is the one the website already uses. Its
Audience must say **In production**, or only test users can sign in.

## 3. GitHub: Khaynjo's own OAuth app, used by Firebase

Firebase's own GitHub OAuth app does the sign-in, as for Microsoft. Until
2026-12-20 Firebase used the **Wadhu** OAuth app (`Ov23liixcTnO0YtDLgT1`), so
GitHub asked khaynjo.com users to authorize "Wadhu". Khaynjo gets its own app,
used by both the website and the app:

1. github.com/organizations/gotigin/settings/applications → New OAuth app.
   Name `Khaynjo`, homepage `https://khaynjo.com`.
2. Add both redirect URIs: `https://khaynjo.com/__/auth/handler` (the website;
   its Firebase `authDomain` is khaynjo.com) and `http://127.0.0.1/` (the app,
   any port). Leave wildcard
   matching off. Untick "Expire user access tokens". Register, then generate a
   client secret.
3. Firebase console → Authentication → Sign-in method → GitHub: paste the new
   Client ID and secret, then Save. The secret is kept only in Firebase.
4. In `production.env` set `KHAYNJO_OAUTH_GITHUB_ENABLED=1`.

Existing GitHub accounts stay as they are, because Firebase keys them by the
GitHub user, not by the app. Leave the Wadhu app alone.

## Check each one

Build a release package, open Settings → Khaynjo account, press the provider's
button, finish in the browser, and come back. What you may see:

| Message | Meaning |
|---|---|
| Browser says the redirect address is not registered (Microsoft `AADSTS50011`, GitHub "redirect_uri is not associated", Google `redirect_uri_mismatch`) | The redirect address of that provider was not saved |
| "The provider's answer was not accepted" | Firebase or the provider refused the answer; report it with the time |
| "That email already has a Khaynjo account with another sign-in method" | Expected: link the provider on khaynjo.com/account first |

Test with no network (none needed): `cargo test -p kumkaj-khaynjo --lib -- cloud_auth_inapp`.
With the network, Microsoft through Firebase up to Microsoft's token endpoint:
`KUMKAJ_ENV=production cargo test -p kumkaj-khaynjo --lib -- --ignored firebase_microsoft`.
