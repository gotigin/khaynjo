# What is live, and what must never be forgotten

Keep this file current after every live change: cloud deploy, site deploy,
store release, or a live setting turned on. Newest first. Never write a key's
value here, only where it lives. No costs or margins (AGENTS.md, Confidential).

## Never forget

- **`PIN_SEAL_KEY` is permanent.** It lives in AWS SSM Parameter Store at
  `/khaynjo-cloud/live/PIN_SEAL_KEY` (ap-south-1). It seals every staff PIN
  the cloud keeps. Never replace, rotate or delete it: a new key leaves every
  PIN sealed so far unreadable, and every restored shop would have to set
  PINs again. `live-billing-flip.sh pins` keeps an existing key on purpose.
  Every later task definition must keep the `PIN_SEAL_KEY` secret (the flip
  script's `ecs` runs and a copy of the live revision both keep it).
- **Going back to an older cloud version.** Each cloud version runs the
  database changes (migrations) it knows at start. A version older than the
  database **refuses to start** when the database has migrations it does not
  know (`sqlx` reports a missing version). The 1.0.11 migrations
  0021 to 0026 only add tables and columns, so rev 17 works on that schema
  once it is allowed to start. To go back from 1.0.11 to rev 17:
  1. Set the bookkeeping rows of the newer migrations aside (from a task or
     host that can reach the RDS instance; shop data is not touched):
     `CREATE TABLE _sqlx_migrations_aside AS SELECT * FROM _sqlx_migrations WHERE version BETWEEN 21 AND 26;`
     then `DELETE FROM _sqlx_migrations WHERE version BETWEEN 21 AND 26;`
  2. `aws ecs update-service --cluster khaynjo-cloud --service khaynjo-cloud --task-definition khaynjo-cloud:17`
  3. To move forward again, put the rows back **before** deploying the newer
     version: `INSERT INTO _sqlx_migrations SELECT * FROM _sqlx_migrations_aside;`
     then `DROP TABLE _sqlx_migrations_aside;`. Do not let the newer version
     run 0021–0026 a second time: they are not written to run twice
     (`ADD COLUMN` without `IF NOT EXISTS`) and its start would fail.
  4. If anything goes wrong on the way, restore the snapshot below instead of
     editing a merged migration.

  From the cloud build after f3aaac0 on (`db::migrator()`, sqlx
  `set_ignore_missing`), an older version starts on a newer database, so
  this step is needed only when going back to a revision that runs image
  f3aaac0 or older (rev 22 and before) after a newer version added
  migrations; set aside only the versions that older image does not know.

  Going back from rev 19 to rev 18 needs none of this (same code, rev 19
  only adds `PIN_SEAL_KEY`); rev 18 just keeps no new PINs.
- **Database snapshot before 1.0.11:** manual RDS snapshot
  `khaynjo-cloud-before-1-0-11-20261227` (taken 2026-12-27, kept until
  deleted). Automated backups are kept 7 days.
- **Database snapshot before agent terms:** manual RDS snapshot
  `khaynjo-cloud-before-agent-terms-20261229` (taken 2026-12-29, before
  rev 25 and migration 0028; kept until deleted).

## Log

### 2026-12-30 — site: the 1.0.13 update for the Windows installer (Claude, owner approved "yes pelase" 04:12 UTC and allowed the deploy 04:18 UTC)

- Site: khaynjo.com deployed from `main` b16b535f (PR 130, release 1.0.13)
  at about 04:22 UTC (cache-bust `v=20261230042227-b16b535f`). The site's
  own code is the same as the 2026-12-29 17:21 UTC deploy (no change under
  `sites/` since 82e92ad8); only the update file changed.
- Update file: kind `msi` only (`update-offer/msi` of
  `local/release-1.0.13-code12-954b20a4-2026-12-29/`, published 18:12 UTC).
  `/updates/latest.json` offers 1.0.13 to copies installed from our Windows
  file; Play and Microsoft Store are left out until 1.0.13 is live in each.
  When a store goes live, deploy again with `android-msi`,
  `msstore-msi` or `android-msstore-msi` from the same folder.
- Checked after: `latest.json` is byte-identical to the signed file and its
  `.sig` verifies with the app's public key;
  `/updates/1.0.13/Khaynjo-1.0.13.msi` answers 200 with 107108352 bytes and
  SHA-256 e2dc2484…; `/`, `/shop`, `/account`, `/privacy`, `/terms`,
  `/agent-job` and `/cancellation` answer 200.
- Undo: Firebase console → Hosting → Release history → roll back to the
  2026-12-29 17:21 UTC release (update file with `latest: {}`).

### 2026-12-29 — site: Microsoft Store buttons open KhaynjoPinjo (Claude, owner approved "yes and yes" 17:07 UTC)

- KhaynjoPinjo 1.0.12 published on the Microsoft Store (company account,
  product 9P797D4TZJ9R; Partner Center mail 2026-12-29 ~17:00 UTC). The page
  answered 200 for India before the deploy. Google Play 1.0.12 (code 11) went
  live earlier the same day. Tag `v1.0.12` = `main` 2c9559e6 (tree b261fb5f).
- Site: khaynjo.com deployed from `main` 82e92ad8 (PR 123) at about 17:21 UTC.
  The three Microsoft Store buttons open
  `https://apps.microsoft.com/detail/9P797D4TZJ9R` instead of the old,
  unavailable 9n89hx706mqt. Checked after: /, /shop, /account, /privacy and
  /terms answer 200; the live wasm is byte-identical to the build and holds
  only the new Store id; the hero button opens apps.microsoft.com;
  /updates/latest.json unchanged (`latest: {}`, published 06:17 UTC).
- Undo: Firebase Hosting → Release history → roll back to the 2026-12-29
  06:27 UTC release.

### 2026-12-29 — agent terms live (Claude, owner approved "yes, update live" 05:58 UTC)

- Before: **rev 24**, image `khaynjo-cloud:2c9559e` (PR 112 merge; migrations
  up to 0027, includes 6c0e646), registered 2026-12-28 18:15 UTC.
- Manual RDS snapshot `khaynjo-cloud-before-agent-terms-20261229`
  (2026-12-29 05:59 UTC, available).
- Cloud: image `khaynjo-cloud:dc0b2bb` (`main` dc0b2bb8 = PRs 118, 120, 121),
  digest `sha256:0f69d12a…`. Task definition **rev 25** = rev 24 with only
  the image changed (same env and secrets, `PIN_SEAL_KEY` kept,
  `MAIL_ENABLED` on, onsite product id kept). Migration 0028 (agent terms)
  applied at start. Live since 2026-12-29 06:05 UTC: `/healthz` ok, billing
  live, staff PIN backup on, mail on, house accounts 1, no errors in the
  start log.
  **Current live: rev 25. Fall back to rev 24** (image 2c9559e): it starts
  on the newer database (`set_ignore_missing`), the 0028 tables stay unused.
- Agents on the live cloud (ops API): `1` Ahmed Kangda (created 2026-12-28 as
  "Ahmed Kangra", name corrected 2026-12-29 with `onsite-jobs.sh terms 1
  --name`), `2` Marjan Umarbhai Bhagad (created 2026-12-29). Both
  sales and support, both on the default terms (no own share, maximum,
  sales part or payment plan set).
- Website: deployed from `main` dc0b2bb8 on 2026-12-29 at 06:27 UTC
  (cache-bust `v=20261229062714-dc0b2bb8`), with an update file that
  announces nothing (`KHAYNJO_UPDATE_KINDS=""`). Checked: `/`, `/shop`,
  `/account`, `/agent-job`, `/terms` (no "25%"), `/cancellation` and
  `/privacy` answer 200; `/updates/latest.json` has `latest: {}`; all 45
  links and files on those pages answer 200 (curl; `check-site-links.js`
  was not run, as this machine has no Playwright browser). Previous site:
  the 2026-12-28 deploy (update file published 18:12 UTC). Undo: Firebase
  console → Hosting → Release history → roll back to that release.
- Deployed from the worktree `local/wt-main-1012` (on `main`, fast-forwarded
  to dc0b2bb8), because the deploy script refuses a detached checkout.

### 2026-12-27 — release 1.0.11 (Claude, owner approved each step)

- `pre-production` merged into `main` (PR 98, `main` at f3aaac0). App,
  cloud and site code identical to 2a275d6, the commit the store packages
  were built from.
- `check-cloud-safety.sh`: no FAIL. Backups 7 days, deletion protection on,
  storage encrypted, not public, one alarm (`khaynjo-cloud-api-down`) with an
  SNS action. Warning kept as is: the database is single-AZ.
- Cloud: image `khaynjo-cloud:f3aaac0`, task definition **rev 18**.
  Migrations 0021–0026 applied at start; `/healthz` ok, billing live.
  Previous live: rev 17 (image `2d6043d`).
- Staff PIN backup on: `PIN_SEAL_KEY` created once in SSM, task definition
  **rev 19** (rev 18 + that secret). Log at start: "staff PIN backup on".
- Onsite job payments on: Paddle live product "Kumkaj · Khaynjo onsite help",
  id `pro_01mav5njexabtdc3fhydb9xxa7`, tax category **standard** (Paddle
  refused `implementation-services` with a 400; that category needs Paddle's
  approval first). Made with a temporary live key holding only Products
  write, which the owner may delete; the cloud's own key "khaynjo-cloud live"
  was not replaced. `PADDLE_ONSITE_PRODUCT_ID` (plain value) set on task
  definition **rev 20** (= rev 19 + that value). Live since 2026-12-27 07:16
  UTC: `/healthz` ok, billing live, staff PIN backup on, onsite payments
  open (billing on, Paddle provider, product id set).
  Fall back to rev 19 (same code, onsite payments closed again), rev 18
  (also no PIN backup), or rev 17 (old code; see "Going back" above).
- Google Play review account (owner approved 2026-12-27, 15:00 IST):
  rev 21 = rev 20 + `HOUSE_ACCOUNTS=support@gotigin.com,mearajbhagad+khaynjoreview@gmail.com`;
  the review account took a ₹0 house year for its shop "Play Review Cafe"
  (books id 42090354-daf1-4c64-933d-0c4777091038; 10 GB, until
  2027-12-27; log "house checkout: free … outcome=activated"); then
  **rev 22** = rev 21 without `HOUSE_ACCOUNTS` (same settings as rev 20, so
  the list is the default `support@gotigin.com` again). The bought year
  stays. Made-up data only: 3 dishes, 3 bills (₹270). Restore on a fresh
  device tested: PIN came back. Reviewer path: Restore from Khaynjo Cloud →
  Sign in → Restore here → Play Review Cafe → Owner PIN → Save. The review
  account's password is the owner's, never in the repo; the Owner PIN is in
  Play Console's app-access answer. Never put `mearaj+khaynjoreview@…`
  (without "bhagad") on any list: that mailbox is not ours.
  Rev 22 was live until the bug-fix release below.
- Bug-fix release (owner: no known bug ships), merged into `main` as PR 105
  (6c0e646, tree 6349d98d). Cloud image `khaynjo-cloud:6c0e646`, task
  definition **rev 23** = rev 22 with the new image (no new migrations; an
  older version now starts on a newer database). Live since 2026-12-27
  11:58 UTC: `/healthz` ok, billing live, staff PIN backup on, house
  accounts 1 (support@ only), onsite product id kept.
  Rev 23 was live until 2026-12-28 (rev 24); see the newest entry above.
  **Then: rev 23. Fall back to rev 22** (image f3aaac0, same
  settings).
- Website: deployed from `main` bb10541 (PR 100) on 2026-12-27 about
  08:05 UTC; live link check: all 112 links and buttons answer.
- Owner, Paddle dashboard, 2026-12-27: added `customer.read` +
  `customer.write` (email prefill at checkout) and `adjustment.read` +
  `adjustment.write` (onsite refunds from support's tool) to the live key
  "khaynjo-cloud live", edited in place (not rotated).
- Website: deployed again from `main` 6c0e646 on 2026-12-27 about 12:05
  UTC (Cancellation and Privacy now load local-links.js); live link check:
  all 112 links and buttons answer.
- Google Play: version code 9 was uploaded but never published. **1.0.11
  (version code 10)**, built from 23ea645 (same tree as main 6c0e646), was
  submitted for review on 2026-12-27 at 17:26 IST, production, full
  rollout. **Published on Google Play 2026-12-27** (Play Console: "Last
  published on 27 December 2026", nothing waiting, by 19:05 IST); real
  Google sign-in check on the owner's phone with code 10 passed at 18:58
  IST. Packages: `khaynjo-wack/final-1.0.11-code10-2026-12-27` (the code 9
  folder is renamed `OLD-NOT-FOR-UPLOAD-…`). Git tag **`v1.0.11`** on
  `main` 6c0e646.
- Microsoft Store: moving to the company's Partner Center account. The old
  personal app (`MearajBhagad.Khaynjo`) reserved the name "KhaynjoOldApp"
  so "Khaynjo" can be freed; its update package (same identity, every
  display name "KhaynjoOldApp", version 1.0.11.0) is in
  `khaynjo-wack/OLDAPP-KhaynjoOldApp-1.0.11-personal-account-2026-12-27`.
  Submitted to the personal Partner Center account on 2026-12-27 at 18:11
  IST; Microsoft mailed about 18:50 that it was processed. At 18:51 the
  name "Khaynjo" still showed "Currently in use" there.
  At 20:57 IST it was still "in use"; the uploaded package has no display
  name "Khaynjo" left (only the fixed identity, the startup task's internal
  id and the program file's own details), so Microsoft's side holds it.
  The old app was made unavailable to new customers that night, so its
  Store page (9n89hx706mqt) now says KhaynjoOldApp, unavailable.
- **Company Store app: KhaynjoPinjo** (owner's choice, 2026-12-27 22:54 IST,
  instead of waiting for "Khaynjo"). Product Identity: name
  `Gotigin.KhaynjoPinjo`, publisher `CN=133AEBB7-60E1-4947-BB31-A7C8E52EAB8A`,
  publisher display `Gotigin`, family `Gotigin.KhaynjoPinjo_c2rthac0dwa0a`,
  Store id `9P797D4TZJ9R`. Owner's rule (2026-12-27, 23:41 IST): KhaynjoPinjo
  is the Microsoft Store name only; everywhere else it is Khaynjo, including
  the Start menu, tile and "Start with this computer". Build:
  `KUMKAJ_MSIX_NAME=Khaynjo KUMKAJ_MSIX_STORE_NAME=KhaynjoPinjo
  KUMKAJ_MSIX_IDENTITY=Gotigin.KhaynjoPinjo
  KUMKAJ_MSIX_PUBLISHER='CN=133AEBB7-60E1-4947-BB31-A7C8E52EAB8A'
  KUMKAJ_MSIX_PUBLISHER_DISPLAY=Gotigin ./apps/khaynjo/scripts/msix.sh`.
  Partner Center accepted this split (Store name KhaynjoPinjo, Khaynjo on
  the PC) on upload of trial 2 at 23:59 IST on 2026-12-27, with only the
  usual runFullTrust warning; that draft was not submitted.
  A trial build (no dish photo fix, not for upload) is in
  `khaynjo-wack/TRIAL-NOT-FOR-UPLOAD-KhaynjoPinjo-1.0.11-2026-12-27`. The
  upload package is built after the dish photo fix is merged. Listing text
  and certification notes: `apps/khaynjo/docs/MICROSOFT_STORE_LISTING.md`.
  When it is live, the website's Microsoft Store button
  (`sites/khaynjo/src/main.rs` MICROSOFT_STORE_URL) moves to
  https://apps.microsoft.com/detail/9P797D4TZJ9R (needs a site deploy).
