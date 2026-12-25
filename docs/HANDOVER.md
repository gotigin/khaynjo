# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-25, by Claude (thread "Keep Claude and Cursor in sync").

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at 32873ff (PR 71, merged 2026-12-25): onsite agent jobs
  (PR 70) and the ₹10,000-before-tax onsite quote maximum, column in cloud
  migration 0026 (0025 left as merged). PR 71 was finished in Cursor.
- `main` is still the live tree (PR 53). Live cloud is ECS rev 17
  (rollback rev 16).
- Store builds were made from 9cae84f and passed: Microsoft WACK 23/24 (only
  the optional Blocked executables note), Play bundle and store cert tier
  PASS. Since then only docs, cloud and website changed, no app code, so
  those builds still stand.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Claude | `claude/agent-handover-179820402430730` | This handover note, AGENTS.md, CLAUDE.md | PR open into `pre-production` |
| Cursor | (fill in) | Said on 2026-12-25 that something failed after PR 71 and it is fixing it; write here what and on which branch | In progress |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner's single final test of the production app (store builds on real
   devices): Play install over 1.0.10 on a real phone, Google sign-in, Back
   on real phones, setup file save/load in the installed MSIX, "Start with
   this computer", WhatsApp and SMS bills, cloud restore with PINs, first-tap
   speed.
2. When the owner says so: merge `pre-production` into `main`
   ([`BRANCHES.md`](BRANCHES.md)), then from `main`: new cloud image,
   `live-billing-flip.sh pins` once (never replace `PIN_SEAL_KEY`), site
   deploy, then the store uploads. Each live step needs the owner's yes.
3. Before release, the owner still has to: give the live Paddle API key
   customer read + write permission (email prefill), and turn on MFA for
   their AWS IAM user.
4. After this release: AUR package.
