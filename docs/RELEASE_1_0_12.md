# Khaynjo 1.0.12: what to do once each store approves

Written 2026-12-29. Play bundle submitted for review on 2026-12-29 (production).
KhaynjoPinjo submitted to Microsoft for certification the same day (company
Partner Center account). Every live step below needs the owner's yes, given by
name: the tag, each site deploy, and each publish button. Nothing here is live
yet.

**Owner** = only Mearaj can do it (store consoles, his yes).
**Agent** = Claude does it on the owner's PC, after that yes.

## What was shipped

- Version 1.0.12, Play `version_code` 11. Built from tree `b261fb5f`, which is
  `main` at 2c9559e6 (PR 112). `main` is at dc0b2bb8 now. Since 2c9559e6 it has
  changed only the cloud, the site's agent pages and docs, never `apps/khaynjo`.
- Packages and checksums: `local/release-1.0.12-code11-b261fb5f-2026-12-28/`
  (git-ignored), with `SHA256SUMS`, which lists all 6 files and checks OK. The
  Play bundle, `mapping.txt` and `native-debug-symbols.zip` sit at the top
  level and in `android/`.
- Signed update files: `.../update-offer/<kinds>/`. Each was made by
  `make-update-manifest.sh` with the real key, and each signature verifies
  against `UPDATE_PUBLIC_KEY` in 2c9559e6. The kinds:
  - `msi`
  - `android-msi`
  - `msstore-msi`
  - `android-msstore-msi`

  In each one, the MSI entry is the final `Khaynjo-1.0.12.msi`
  (sha256 7b75a3a7…, 106980352 bytes).
- The site's Microsoft Store buttons: draft PR 123 (into `pre-production`), which also adds this file.

**Who the 1.0.12 update file reaches.** Nobody gets an offer from it. 1.0.11
has no update check, and copies on 1.0.12 are the same version. Publishing it
keeps `/updates/latest.json` honest and puts the MSI where 1.0.13's file will
also put its MSI. The first real offer is 1.0.13.
`/updates/latest.json` already announces nothing (`latest: {}`, site deploy of
2026-12-29 06:27 UTC). 1.0.12 copies therefore already say "up to date" and
not "Update information isn't available".

**Never announce a store before its copy is live there.** Choose the update
file from what is live at the time of the deploy.

## When Google Play approves

1. **Owner**: Play Console → Publishing overview. If the release waits under
   "Changes ready to publish", press Publish. Wait until the dashboard says
   "Last published …" for 1.0.12 (11).
2. **Agent**, after the owner's yes: tag the shipped commit. Do this only once,
   when the first store is live, because both stores ship the same commit.
   ```sh
   git tag -a v1.0.12 2c9559e6 -m "Khaynjo 1.0.12 (Play code 11)"
   git push origin v1.0.12
   ```
3. **Agent**, optional, after the owner's yes: deploy the site with the update
   file `android-msi`. If Microsoft is already live too, use
   `android-msstore-msi` and do it in the step under Microsoft instead.
   Deploy from the `main` worktree `local/wt-main-1012`: fast-forward it to
   `origin/main` first, because the script refuses a detached checkout. Check
   that `main` does not yet hold PR 123's change. If it does and Microsoft
   isn't live, don't deploy, because the buttons would open a dead page.
   ```sh
   KHAYNJO_UPDATES_DIR=/home/four/Gotigin/Kumkaj/khaynjo/local/release-1.0.12-code11-b261fb5f-2026-12-28/update-offer/android-msi \
     sites/khaynjo/scripts/deploy-firebase.sh
   ```
   Check after the deploy:
   - `curl https://khaynjo.com/updates/latest.json` shows
     `android 1.0.12, msi 1.0.12`.
   - `latest.json.sig` verifies (same `openssl pkeyutl -verify` as before).
   - `https://khaynjo.com/updates/1.0.12/Khaynjo-1.0.12.msi` answers 200 with
     106980352 bytes.
   - `/`, `/shop` and `/account` answer 200.
4. **Owner**, on his phone, when Play offers it: update 1.0.11 → 1.0.12 from
   Play. The shop and its sales are still there. Settings → Devices & data →
   App updates says "from Google Play" and "Khaynjo is up to date."
5. **Agent**: add an entry to `docs/LIVE_STATE.md` (newest first) with the
   publish time, the tag, the update file kinds and the deploy's cache-bust
   value. Also update `docs/HANDOVER.md`.

## When Microsoft certifies KhaynjoPinjo

1. **Owner**: Partner Center → KhaynjoPinjo. If the submission waits for a
   manual publish, publish it. Wait until
   `https://apps.microsoft.com/detail/9P797D4TZJ9R` opens and shows the app.
   On 2026-12-29 at 12:51 IST it still said ProductNotFound.
2. **Owner**, optional: install from that page on a Windows PC. The Start menu
   says "Khaynjo". The app opens, and Settings → App updates says "from the
   Microsoft Store". Do not use win11-2 without first backing up its shop
   data.
3. **Agent**: if the tag isn't there yet, do step 2 of the Play list (with the
   owner's yes).
4. **Agent**: take PR 123 out of draft. **Owner** merges it into
   `pre-production`. Then **Agent** opens `pre-production` → `main`, checks it,
   and **Owner** merges.
5. **Agent**, after the owner's yes: deploy the site from `main` with the
   update file `android-msstore-msi`, or `msstore-msi` if Play isn't live yet.
   Use the same command as above with that folder. Check after the deploy:
   - The three "Get it on Microsoft Store" buttons (top, closing block,
     footer) open `apps.microsoft.com/detail/9P797D4TZJ9R`.
   - `latest.json` lists the kinds that are live.
   - The checks from the Play deploy pass.
6. **Agent**: `docs/LIVE_STATE.md` gets the publish time, the Store id, the
   site deploy and the update file kinds.
   `apps/khaynjo/docs/MICROSOFT_STORE_LISTING.md` says the company app is
   live. Also update `docs/HANDOVER.md`.

## If something is wrong after going live

- Site: Firebase console → Hosting → Release history → roll back to the
  previous release. That release is the 2026-12-29 06:27 UTC deploy, whose
  update file announces nothing.
- Play: halt the rollout in Play Console, then fix and ship code 12. Never
  reuse code 11.
- Microsoft Store: submit an update. Store packages can't be pulled back from
  the PCs that already have them.
