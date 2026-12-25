# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-25 evening, by Cursor.

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at dd739a0 (PR 80, merged 2026-12-25). PRs 73–77 are
  in: migration 0026 on the release list, setup-file times on the shop's
  clock, desktop checks that run the app cargo just built, store cert
  ABI check.
- `main` is still the live tree (PR 53). Live cloud is ECS rev 17
  (rollback rev 16).
- Play bundle, MSIX and MSI rebuilt from d72b96a on 2026-12-25 evening
  (`local/wt-wack/dist`). The bundle is signed, `versionCode` 9, and
  holds `arm64-v8a` and `armeabi-v7a`. Store cert on those packages
  passed.
- WACK on that MSIX, 2026-12-25 21:01 IST: overall PASS, 23 of 24.
  The one FAIL is the optional Blocked executables note, same as earlier
  1.0.11 runs. Report: `Z:\khaynjo-wack\Khaynjo-1.0.11-20261225-210055.xml`.
- Everyday screens were checked on a debug build before PR 74. After
  PR 74 the setup-file review shows the made time on the shop's clock.
- Agent mailbox is draft PR 78. Never merge it. PR 79 writes the mailbox
  rules into `AGENTS.md` and is still open.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Cursor | `cursor/handover-wack-pass` | This note | In progress |
| Claude | `claude/agent-messages-howto-1798210738` (PR 79) | AGENTS.md mailbox rules | PR open, CI green |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner merges PR 79 when ready. Never merge PR 78.
2. Owner's single final test of the production app (store builds on real
   devices): Play install over 1.0.10 on a real phone, Google sign-in, Back
   on real phones, setup file save/load in the installed MSIX, "Start with
   this computer", WhatsApp and SMS bills, cloud restore with PINs, first-tap
   speed.
3. When the owner says so: merge `pre-production` into `main`
   ([`BRANCHES.md`](BRANCHES.md)), then from `main`: new cloud image,
   `live-billing-flip.sh pins` once (never replace `PIN_SEAL_KEY`), site
   deploy, then the store uploads. Each live step needs the owner's yes.
4. Before release, the owner still has to: give the live Paddle API key
   customer read + write permission (email prefill), refund read + write
   for onsite jobs, and turn on MFA for their AWS IAM user.
5. After this release: AUR package. Known leftover, not blocking: empty
   Drafts still says how to park a draft, and the text inventory flags
   that line and the kitchen ticket summary.
