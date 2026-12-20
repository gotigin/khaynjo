# Social sign-in in the Khaynjo app: owner steps

The app's Google, Microsoft and GitHub buttons (Lock screen and Settings →
Khaynjo account) open the provider's page in the system browser and get the
answer back on this device (`apps/khaynjo/src/cloud_auth_inapp.rs`). Each
button shows only in a release build whose env file switches it on. The
website's sign-in (`khaynjo.com/account`) is not touched by any step here.

Firebase project: `khaynjo-2b2a2`. Work in this order (least effort first).

## Where the values go

- Client ids and switches: `apps/khaynjo/env/production.env` (in git).
- Google: the downloaded client JSON at `local/khaynjo-desktop-client-secret.json`
  (repo root), on the machine that builds the release packages.
- Other client secrets: `apps/khaynjo/env/production.local.env` on that machine. Git ignores it. The repo is public, and Google
  and GitHub revoke secrets they find in public code. The build reads this
  file after `production.env`.

An installed app's "secret" is still inside the shipped binary (RFC 8252
says so); keeping it off GitHub only stops the automatic revocation.

## 1. Microsoft: one redirect address, nothing to copy

Firebase's own Microsoft app does the sign-in, because Firebase does not take a
Microsoft token that the app got with a different client (it cannot check
whom the token was issued to). That app's client id is
`8ce08714-637d-4a0c-9790-69ec641fa3be`.

1. Open <https://entra.microsoft.com> with the Microsoft account that set up
   Microsoft sign-in for the website.
2. App registrations → All applications → open the app whose Application
   (client) ID is `8ce08714-637d-4a0c-9790-69ec641fa3be`.
3. Authentication → under **Web** (it already lists
   `https://khaynjo-2b2a2.firebaseapp.com/__/auth/handler`) → Add URI →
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

## 3. GitHub: a second OAuth app (id and secret)

A GitHub OAuth app has a single callback address. The app Firebase uses for the
website (`Ov23liixcTnO0YtDLgT1`) needs Firebase's address there, so the
Khaynjo app needs an OAuth app of its own.

1. Open <https://github.com/settings/applications/new>. If the website's app
   belongs to an organization, use its Settings → Developer settings → OAuth
   Apps → New OAuth App instead.
2. Application name `Khaynjo app`; Homepage URL `https://khaynjo.com`;
   Authorization callback URL `http://127.0.0.1/`; leave Enable Device Flow
   off → Register application.
3. Copy the **Client ID**. Generate a new client secret and copy it.
4. `production.env`: `KHAYNJO_OAUTH_GITHUB_CLIENT_ID=<client id>`.
   `production.local.env`: `KHAYNJO_OAUTH_GITHUB_CLIENT_SECRET=<secret>`.

GitHub accepts any port on the `127.0.0.1` callback. Firebase is given the
GitHub access token. Its docs do not say whether it requires the token to come
from its own GitHub app, so the first real sign-in is the test.

## Check each one

Build a release package, open Settings → Khaynjo account, press the provider's
button, finish in the browser, and come back. What you may see:

| Message | Meaning |
|---|---|
| Browser says the redirect address is not registered (Microsoft `AADSTS50011`, GitHub "redirect_uri is not associated", Google `redirect_uri_mismatch`) | Step 3 of that provider was not saved |
| "The provider's answer was not accepted" | Firebase refused the token. For GitHub this means Firebase wants its own app, so report it |
| "That email already has a Khaynjo account with another sign-in method" | Expected: link the provider on khaynjo.com/account first |

Test with no network (none needed): `cargo test -p kumkaj-khaynjo --lib -- cloud_auth_inapp`.
With the network, Microsoft through Firebase up to Microsoft's token endpoint:
`KUMKAJ_ENV=production cargo test -p kumkaj-khaynjo --lib -- --ignored firebase_microsoft`.
