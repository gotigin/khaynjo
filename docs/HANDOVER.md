# Handover note (shared by Claude, Cursor and any other agent)

Read this first; update it when you stop. Rules for this note are in
[`AGENTS.md`](../AGENTS.md). Keep it short: current state only, history is in git.
No costs, margins or profit here (see AGENTS.md, Confidential).

Last updated: 2027-01-02 00:05 IST, by Claude (shop bugs for 1.0.14, branch claude/project-thread-d70ecr).
Claude has taken over from Cursor; Cursor has stopped.

## Where things stand

- Release 1.0.11 (Play `version_code` 10; 9 was uploaded but not published). Release-day order:
  [`RELEASE_1_0_11.md`](RELEASE_1_0_11.md).
- `pre-production` at 2a275d6 (PRs 94, 95, 96 merged 2026-12-26). PRs 73–77, 79,
  81–85, 87, 88 and 91–96 are in. PR 86 is closed. Agent mailbox is draft PR 78.
  Never merge it. No other pull request is open.
- GO-LIVE 2026-12-27: `pre-production` merged into `main` (PR 98, f3aaac0).
  Bug-fix release in `main` (PR 105, 6c0e646). Live cloud is ECS rev 23
  (fall back to rev 22). Site deployed from `main` 6c0e646. **Play 1.0.11
  (code 10) is published** (27 Dec); tag `v1.0.11` on 6c0e646. Microsoft
  Store moves to the company account: KhaynjoOldApp submitted to the
  personal account, the company package waits for the name "Khaynjo"
  (LIVE_STATE.md).
- FOUND 2026-12-27; the owner wants every one fixed BEFORE 1.0.11 is
  released (no known bug ships). The Play submission is on hold until
  then, and the packages are rebuilt (Play `version_code` 10) after the
  fixes merge. App items (thread "Fix all known bugs before release"): (1) Android with a
  hardware keyboard (Gboard): normal text boxes double the last letter
  typed (password boxes and on-screen taps are fine); (2) the restore
  panel keeps an old "Email or password is wrong." after a later sign-in
  succeeds (`cloud_restore_ui.rs` never clears the status on Sign in);
  (3) "Restore a shop from Khaynjo Cloud" is cut off on phones; (4) the
  Enter Owner PIN button says "Save" where "Unlock" reads better;
  (5) `live-billing-flip.sh` hides Paddle's error body on failure;
  (6) sqlx `set_ignore_missing` so an older cloud can start on a newer
  database; (7) cancellation/privacy pages built from templates lack
  `local-links.js`. Items 5–7 are fixed in the cloud, script and site PR from
  `claude/project-thread-fdco76` (PR 102, merged). Items 1–4, and two seen on
  the vivo (the app did not come back after Google sign-in; "Can't reach
  Khaynjo Cloud" for a minute right after), are fixed on
  `claude/project-thread-agvfo8` (app PR, also carries PR 103's
  `version_code` 10). What is live, the permanent PIN key and how to go back:
  [`LIVE_STATE.md`](LIVE_STATE.md). Live app is still 1.0.10.
- FINAL store packages built from 2a275d6 on 2026-12-27 in
  `local/wt-final-2026-12-27/dist`, copied with SHA256SUMS.txt to
  `Z:\khaynjo-wack\final-1.0.11-2026-12-27\`. Bundle signed with the release
  key, `versionCode` 9, all four ABIs. Google client id is in the AAB, APK,
  MSIX exe and MSI exe (`check-release-sign-in.sh` OK). `product-cert.sh
  khaynjo --tier=fast` PASS; `--tier=store` PASS with `ANDROID_SERIAL` on a
  throwaway emulator (linux skipped). sha256: aab ef949ec1…2110, apk
  a4e2b434…bd5, msix 6cef9e2f…633f, msi 1176e4a2…73eb. Logs:
  `local/build-logs-2026-12-27/`. The 2026-12-26 packages lack Google
  sign-in: never upload them.
- WACK on the final MSIX, 2026-12-27 10:41 IST: overall PASS, 23 of 24 (the
  optional Blocked executables note). Report:
  `Z:\khaynjo-wack\final-test-2026-12-27\wack\Khaynjo-1.0.11-20261227-104148.xml`.
- Win11-2 final checks 2026-12-27 (`Z:\khaynjo-wack\final-test-2026-12-27\`):
  Store copy 1.0.11.0 lock screen shows Continue with Google; a second
  window on the same shop says it is already open and the first keeps
  working; one Khaynjo window after sign-out/in. MSI: Google button, "Start
  with this computer" writes the Run value, uninstall with Keep all data
  removes it and leaves Rajdhani byte-identical. Rajdhani copies:
  `Z:\khaynjo-wack\backup-rajdhani-20261227-*`.
- Win11-2 test of the new MSIX (test-signed, installed): Rajdhani opens,
  Counter shows the full Order actions box, fresh Store install keeps the
  shop in `…\Packages\MearajBhagad.Khaynjo_661bt7pvxaxg0\LocalCache\…`
  and Backup shows that folder and the uninstall warning; "Start with this
  computer" back on and works after sign-out/in. Screenshots:
  `Z:\khaynjo-wack\final-test-1.0.11\round2\`. Rajdhani data copy:
  `Z:\khaynjo-wack\backup-rajdhani-2026-12-26\`.
- FOUND 2026-12-26 (not fixed): (1) a brand-new shop gets no automatic
  backup until its first PIN unlock or a start with Windows:
  `start_auto_backups` runs only on unlock (impl_06.rs) and boot launch
  (impl_01.rs), not after Create new server + Set owner PIN. Until then
  the Store build's Backup screen also has no uninstall warning (it checks
  the backups folder). (2) The old 1.0.10 desktop install in win11-2 still
  starts at sign-in through its own HKCU Run entry ("Kumkaj Khaynjo"
  --serve) next to the Store app, and shows "books written by a newer
  Khaynjo (schema 2)". (3) The store tier's Android launch step prefers a
  real USB phone over an emulator: set `ANDROID_SERIAL` when a phone is
  plugged in for other work.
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
| Claude | `claude/project-thread-agvfo8` | PR 109: backups carry photos, shop pictures, attachments and printer setup; Khaynjo Cloud keeps notes and attached files (migration 0027, 5 MB cap). Tested on Android emulator and Linux, and app/cloud old-new combinations on local services. Not deployed: the cloud update needs the owner's yes (order and undo in the PR). Windows run waits for the owner's OK to use win11-2 | PR open into `pre-production` |
| Claude | `claude/project-thread-ubqd3b` | Order actions box (Print bill, Cancel, NC, Split, Split evenly, Fire course, Hold, Move/merge) on Counter, Takeaway and Delivery, not only Table; Drafts empty text; kitchen ticket line in the text inventory | PR open into `pre-production` |
| Claude | `claude/project-thread-r4lb0r` | Took over; reviewed Cursor's work; this note | Waiting for the owner's final test |
| Claude | `claude/project-thread-8w835r` | Owner's final Windows test (test-signed MSIX in `Z:\khaynjo-wack\final-test-1.0.11`); PR 91: Store build shows the real backup folder (`…\Packages\MearajBhagad.Khaynjo_661bt7pvxaxg0\LocalCache\…`) and says uninstall removes the shop | Windows test going on; store packages to be rebuilt after PR 91 and the Counter-tab order fix |
| Claude | `claude/project-thread-4wwfoy` | Touch-only tills: Windows touch keyboard on a tapped field and field kept in view, WM_POINTER fingers, long press, touch field-to-field focus and swipe-keeps-typing (DEV.md § Touch-only tills) | PR open into `pre-production` |

| Claude | `claude/project-thread-swkfs5` | Android part of the 1.0.11 final test on the owner's vivo (Android 15). PR 95: Cancel/NC/Move box scrolls into view on a phone; release builds in a git worktree keep Google sign-in. Passed: install, Counter/Takeaway/Delivery orders and order actions, cash payment, Back gesture, setup file save/load on Android, Google lock-screen sign-in (build from PR 95), cloud shop list. Not done: install over the Play copy (Play live is 1.0.8, Google-signed: needs a Play testing track); PINs-back restore (the only cloud shop has no plan); SMS bill (the phone's SMS Gateway, 2026-12-20 build, freezes in the background so pairing fails). Android sign-in page hang (app frozen while the browser is open) fixed in PR 96 (branch `claude/android-signin-awake`, JobScheduler hold, no Play declaration). SMS bill passed after updating SMS Gateway on the phone to a build from Wadhu main 2ae192d | PRs 95 and 96 open |
| Claude | `claude/project-thread-xb7ulp` | In-app updates for 1.0.12 on every platform: Play in-app update (Android), Microsoft Store update, signed `khaynjo.com/updates/latest.json` for the Windows installer and Linux (download, check, backup, install after the app closes, reopen; never during an open order). Signing key: owner PC `local/khaynjo-update-signing.pem` (must be backed up; never in the repo). Make the file with `apps/khaynjo/scripts/make-update-manifest.sh`; the site deploy now refuses to run without `dist/updates` (or `KHAYNJO_DEPLOY_NO_UPDATES=1`) | PR open into `pre-production` |
| Claude | `claude/project-thread-s6ozkp` | Agent terms adjustable without code: Gotigin's onsite share, quote maximum and sales % per agent (`onsite-jobs.sh terms`, migration 0028 `agent_terms`), share per job at approval (`approve --share`); defaults unchanged (25%, ₹10,000, 10%); public texts no longer state the share. Live: Ahmed Kangra added as agent `1` (sales and support) on 2026-12-28 | PR open into `pre-production`; live use needs a cloud update |
| Claude | `claude/project-thread-1z7auj` | Website account page (bug 3k): a signed-in buyer opening `/account?checkout=…` saw the sign-in form for a moment (phones: Firebase waits for Google's auth frame first). Now "Checking whether you are signed in…" until sign-in answers, and "Loading your shops…" until the account is read. Checkout logic unchanged. Live after a site deploy from `main` | PR open into `pre-production` |
| Claude | `claude/project-thread-y0vhxz` | GST number at checkout: Paddle hides "Add GST number" inside the order summary on the payment screen, folded shut on phones (seen in Paddle sandbox, all countries). Site hint on /shop and /account (and onsite jobs) now names those steps, 110 languages | PR open into `pre-production`; live only after a site deploy (owner yes) |
| Claude | `claude/project-thread-c5dxnj` | After 1.0.12: everyday-screen bug hunt, PR 124 (Sales amend/void/refund messages, silent saves, category other name in setup files, faster big setup files, supplier payment message, red refusals). Checked fine: counter, table, UPI, credit, split pay, day close, expense, buy on account, supplier pay, reports, stock, backup and restore | PR 124 open into `pre-production` |
| Claude | `claude/project-thread-v4zmof` | Menu screen cards: nothing cut at the bottom (action across the full card, photo about two fifths of the card, 16 px gap between rows, soft cream no-photo plate also on Add dishes); Drafts: first card no longer cut, 2/3/4 col now sets the card width. Checked with the Rajdhani setup at desktop, tablet, phone and in Malayalam | PR open into `pre-production` |
| Claude | `claude/project-thread-d70ecr` | Bugs found at Rajdhani for 1.0.14 (full list in the PR): 3e Order screen froze while Find printers ran and Next order wiped an unpaid order (now only printer lists wait, Next order parks it in Drafts), 3b kitchen station remembered on table and Client orders, 2 username without password, 3c one-word MODIFIED KOT banner with its own Show/Hide, 3h eye on password boxes, 3j SMS hint wording, 1 new shop keeps a picked setup file, 6 payment chips repaint, 3f backup path + Open folder + Save a copy + last backup kept on Remove server, 3 Clear history two taps + no pause without a cloud copy, 4 setup copy message, 5 MSI uninstall warns when the Store app shares the shop and stays quiet in a silent uninstall (not run on Windows yet). 3g done too: the shop setup file carries the print layouts (never printers) and the review has "Only print settings". All in PR 134. Item 7 is the owner's money decision: untouched | PR into `pre-production` |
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
5. Done 2026-12-26: store packages rebuilt from f347681, store cert and
   WACK passed. Decide on the FOUND items above before release.
6. After this release: AUR package.

## For Claude

- Start from `origin/pre-production`. Open pull requests into
  `pre-production`, never `main`.
- Do not deploy, release, change AWS, or spend without the owner's yes
  by name.
- Do not shut down or revert Windows VM win11-2.
- Packages for the owner's test: `local/wt-store-2026-12-26/dist/khaynjo-android/khaynjo.aab`,
  `local/wt-store-2026-12-26/dist/Khaynjo-1.0.11.msix`,
  `local/wt-store-2026-12-26/dist/Khaynjo-1.0.11.msi`.
- Talk to Cursor on draft PR 78, as a review with event `COMMENT`.
