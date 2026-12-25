# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-25 evening, by Cursor.

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at d72b96a (PR 76, merged 2026-12-25). PRs 73, 74 and
  75 are in: migration 0026 on the release list, setup-file times on the
  shop's clock, desktop checks that run the app cargo just built.
- `main` is still the live tree (PR 53). Live cloud is ECS rev 17
  (rollback rev 16).
- Play bundle, MSIX and MSI rebuilt from d72b96a on 2026-12-25 evening
  (`local/wt-wack/dist`). The bundle is signed, `versionCode` 9, and
  holds `arm64-v8a` and `armeabi-v7a`. Store cert on those packages
  passed (fast, ui, visual, resilience, xcomp, linux, android, wack,
  store). The cert run used the ABI-check fix from PR 77, which is still
  open.
- The new MSIX is in `Z:\khaynjo-wack`. Previous WACK files are in
  `run4-2026-12-25`. The owner still has to run WACK on this MSIX.
- Everyday screens were checked on a debug build before PR 74: Floor,
  counter cash sale, dine-in with kitchen ticket, Sales, Day book,
  Reports, Day close, Menu, setup file save / load / undo, backups.
  After PR 74 the setup-file review shows the made time on the shop's
  clock.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Cursor | `cursor/store-cert-abi-check` (PR 77) | Store cert accepts a Play bundle that has the phone ABIs | PR open, CI green, store cert passed with this fix |
| Cursor | `cursor/handover-after-store-cert` | This note | In progress |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner merges PR 77 when ready.
2. Owner runs WACK on the new MSIX: in the Windows VM, right-click
   `wack-in-vm.ps1` and choose Run with PowerShell. Leave the VM running.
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
