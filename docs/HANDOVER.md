# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-25 evening, by Cursor.

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at 2c93b9b (PR 72, merged 2026-12-25). PR 71 is in:
  onsite agent jobs and the ₹10,000-before-tax onsite quote maximum,
  column in cloud migration 0026 (0025 left as merged).
- `main` is still the live tree (PR 53). Live cloud is ECS rev 17
  (rollback rev 16).
- Play bundle, MSIX and MSI were rebuilt from 2c93b9b on 2026-12-25
  evening (`local/wt-wack/dist`). The bundle is signed, `versionCode` 9,
  and holds `arm64-v8a` and `armeabi-v7a`. If PR 74 merges, those three
  packages must be built again: it changes app code.
- Everyday screens on a private display, today's debug build: Floor,
  counter cash sale ₹260, dine-in D7 with kitchen ticket and cash ₹250,
  Sales, Day book, Reports, Day close, Menu price change, setup file
  save / load / undo, help copy, daily backup and a hand backup. WhatsApp
  and SMS ticks showed once those were switched on in the test shop.
- The main checkout's gitignored `vendor/makepad` was from 13 Dec and
  lacked later patches, including the Linux hover fix. Restored with
  `./scripts/setup-makepad.sh`. Store builds used `local/wt-wack`, whose
  vendor tree already had that patch.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Cursor | `cursor/release-doc-and-smoke-fixes` (PR 73) | Release list gets migration 0026; the site smoke stops on an old `public/` build | PR open, CI green, can be merged |
| Cursor | `cursor/setup-file-local-time` (PR 74) | Setup-file review shows the made time on the shop's clock | PR open, tested |
| Cursor | `cursor/tests-use-built-app` (PR 75) | Smoke, pointer-hover and text inventory run the app cargo just built | PR open, tested |
| Cursor | `cursor/handover-final-test-1-0-11` | This note, `CLAUDE.md` rule imports, store cert still to run | In progress |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner merges PR 73, 74 and 75 when ready. After 74: rebuild Play
   bundle, MSIX and MSI, then the owner runs WACK on the new MSIX
   (`scripts/windows/wack-in-vm.ps1`, files in `Z:\khaynjo-wack`).
2. Store cert (`./scripts/product-cert.sh --tier=store khaynjo`) on the
   tree the packages were built from, with `ANDROID_SERIAL` set to our
   own emulator, not the owner's phone.
3. Owner's single final test of the production app (store builds on real
   devices): Play install over 1.0.10 on a real phone, Google sign-in, Back
   on real phones, setup file save/load in the installed MSIX, "Start with
   this computer", WhatsApp and SMS bills, cloud restore with PINs, first-tap
   speed.
4. When the owner says so: merge `pre-production` into `main`
   ([`BRANCHES.md`](BRANCHES.md)), then from `main`: new cloud image,
   `live-billing-flip.sh pins` once (never replace `PIN_SEAL_KEY`), site
   deploy, then the store uploads. Each live step needs the owner's yes.
5. Before release, the owner still has to: give the live Paddle API key
   customer read + write permission (email prefill), refund read + write
   for onsite jobs, and turn on MFA for their AWS IAM user.
6. After this release: AUR package. Known leftover, not blocking: empty
   Drafts still says how to park a draft, and the text inventory flags
   that line and the kitchen ticket summary.
