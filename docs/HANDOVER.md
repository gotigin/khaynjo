# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2026-12-26 15:30 IST, by Claude. Claude has taken over from
Cursor; Cursor has stopped.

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
- 2026-12-26 Claude's review of everything merged since PR 70 (PR 71
  onsite quote maximum + migration 0026, PRs 73–88): no bug found. Only
  notes and two test scripts changed after d72b96a (checked with
  `git diff d72b96a f17433d`), so the store packages still match the code.
  Claude re-ran on f17433d: cloud unit 86, cloud Postgres 154 (fresh
  database), `product-cert.sh khaynjo --tier=fast` PASS, site ↔ real API
  smoke 121. Site words for the quote maximum are in all 110 packs, none
  left in English, `{max}` kept in every one.
- Agent work that must finish before the owner's test is done. The app
  is not production ready and is not live. Next is the owner's final
  test on real devices.

## Who is on what

| Agent | Branch | Work | State |
|---|---|---|---|
| Claude | `claude/project-thread-ubqd3b` | Order actions box (Print bill, Cancel, NC, Split, Split evenly, Fire course, Hold, Move/merge) on Counter, Takeaway and Delivery, not only Table; Drafts empty text; kitchen ticket line in the text inventory | PR open into `pre-production` |
| Claude | `claude/project-thread-r4lb0r` | Took over; reviewed Cursor's work; this note | Waiting for the owner's final test |
| Claude | `claude/project-thread-8w835r` | Owner's final Windows test (test-signed MSIX in `Z:\khaynjo-wack\final-test-1.0.11`); PR 91: Store build shows the real backup folder (`…\Packages\MearajBhagad.Khaynjo_661bt7pvxaxg0\LocalCache\…`) and says uninstall removes the shop | Windows test going on; store packages to be rebuilt after PR 91 and the Counter-tab order fix |

| Claude | `claude/project-thread-swkfs5` | Android part of the 1.0.11 final test on the owner's vivo (Android 15). PR 95: Cancel/NC/Move box scrolls into view on a phone; release builds in a git worktree keep Google sign-in. Passed: install, Counter/Takeaway/Delivery orders and order actions, cash payment, Back gesture, setup file save/load on Android, Google lock-screen sign-in (build from PR 95), cloud shop list. Not done: install over the Play copy (Play live is 1.0.8, Google-signed: needs a Play testing track); PINs-back restore (the only cloud shop has no plan); SMS bill (the phone's SMS Gateway, 2026-12-20 build, freezes in the background so pairing fails). Android sign-in page hang (app frozen while the browser is open) fixed in PR 96 (branch `claude/android-signin-awake`, JobScheduler hold, no Play declaration). SMS bill passed after updating SMS Gateway on the phone to a build from Wadhu main 2ae192d | PRs 95 and 96 open |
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
5. After the order-actions PR merges, the 1.0.11 Play bundle, MSIX and
   MSI must be REBUILT (app code changed after d72b96a) and WACK and the
   store cert run again before the owner's final test continues.
6. After this release: AUR package.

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
