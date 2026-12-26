# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-26 12:56 IST, by Cursor. The owner is handing this
work to Claude. Cursor is stopping.

## Where things stand

- Release 1.0.11 (Play `version_code` 9). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at f17433d (PR 88, merged 2026-12-26). PRs 73–77, 79,
  81–85, 87 and 88 are in. PR 86 is closed. Agent mailbox is draft PR 78.
  Never merge it. No other pull request is open.
- `main` is still the live tree (PR 53, 2d6043d). Live cloud is ECS
  rev 17 (rollback rev 16). Live app is still 1.0.10.
- Play bundle, MSIX and MSI rebuilt from d72b96a on 2026-12-25 evening
  (`local/wt-wack/dist`). The bundle is signed, `versionCode` 9, and
  holds `arm64-v8a`, `armeabi-v7a`, `x86` and `x86_64`. Store cert on
  those packages passed. After d72b96a only notes and two test scripts
  changed (`scripts/product-cert.sh`, `sites/khaynjo/scripts/real-api.mjs`).
  The app, cloud and site product code did not.
- WACK on that MSIX, 2026-12-25 21:01 IST: overall PASS, 23 of 24.
  The one FAIL is the optional Blocked executables note. Report:
  `Z:\khaynjo-wack\Khaynjo-1.0.11-20261225-210055.xml`.
- Everyday screens were checked on a debug build: Floor, counter cash
  sale, dine-in with kitchen ticket, Sales, Day book, Reports, Day close,
  Menu, setup file save / load / undo, backups. After PR 74 the setup-file
  review shows the made time on the shop's clock.
- 2026-12-26 audit: cloud unit 86 passed; cloud Postgres 154 passed on
  a fresh throwaway database; site rebuilt; real-API smoke 121 passed
  after PR 87.
- Agent work that must finish before the owner's test is done. The app
  is not production ready and is not live. Next is the owner's final
  test on real devices.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Cursor | `cursor/handover-to-claude` | This note, then stop | In progress |
| Claude | — | Take over from this note | Waiting for the owner |

Add a row before you start; remove it once the PR is merged.

## Next

1. Owner merges the handover PR for this note.
2. Owner's single final test of the store builds on real devices, in one
   sitting ([`RELEASE_1_0_11.md`](RELEASE_1_0_11.md) § C):
   - Android phone: install the Play build over 1.0.10 (books and old
     sales kept); Google lock-screen sign-in; Back gesture.
   - Save and load a `.khaynjo-setup` file on Android and on the Store
     MSIX.
   - Windows Store MSIX: "Start with this computer" on, sign out of
     Windows and back in, Khaynjo starts.
   - Linux: `install-linux.sh`.
   - Counter: one WhatsApp bill (needs Meta's approval of
     `khaynjo_bill`) and one SMS bill through the paired phone.
   - Restore from Khaynjo Cloud on a second device: PINs come back.
3. When the owner says the app is ready: merge `pre-production` into
   `main` ([`BRANCHES.md`](BRANCHES.md)), then from `main`: new cloud
   image, `live-billing-flip.sh pins` once (never replace `PIN_SEAL_KEY`),
   site deploy, then the store uploads. Each live step needs the owner's
   yes by name. No live deploy until then.
4. Before release, the owner still has to: give the live Paddle API key
   customer read + write permission (email prefill), refund read + write
   for onsite jobs, and turn on MFA for their AWS IAM user.
5. After this release: AUR package. Known leftover, not blocking: empty
   Drafts still says how to park a draft, and the text inventory flags
   that line and the kitchen ticket summary.

## For Claude

- Start from `origin/pre-production`. Open pull requests into
  `pre-production`, never `main`.
- Do not deploy, release, change AWS, or spend without the owner's yes
  by name.
- Do not shut down or revert Windows VM win11-2.
- Packages for the owner's test: `local/wt-wack/dist/khaynjo-android/khaynjo.aab`,
  `local/wt-wack/dist/Khaynjo-1.0.11.msix`,
  `local/wt-wack/dist/Khaynjo-1.0.11.msi`.
- Talk to Cursor on draft PR 78, as a review with event `COMMENT`.
