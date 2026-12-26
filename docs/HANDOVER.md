# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-26 morning, by Cursor. This session is Cursor, in
the Khaynjo project.

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at 5006e6a (PR 85, merged 2026-12-25). PRs 73–77, 79
  and 81–85 are in. Agent mailbox is draft PR 78. Never merge it.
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
- 2026-12-26 audit on this tree: cloud unit 86 passed; cloud Postgres
  154 passed on a fresh throwaway database; site rebuilt; real-API
  smoke 121 passed after the delete-card wait in this branch. The first
  smoke run read the delete page before the shop list was painted.
- Next is the owner's final test. PR 86 is an older handover note.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Cursor | `cursor/site-smoke-wait-delete-card` (PR 87) | Site smoke waits for the delete card before reading shops | PR open, smoke 121 passed |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner merges PR 87 (site smoke wait). PR 86 is an older handover
   note; this branch already records PR 85.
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
