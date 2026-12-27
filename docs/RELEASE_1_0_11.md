# Khaynjo 1.0.11 — release-day order

Written 2026-12-24 (thread "Find what's left before store builds"). One list,
in the order things must happen, from "all agent work merged" to "published".
**Owner** = only Mearaj can do it (keys, accounts, his PC, store consoles).
**Agent** = Claude does it; anything on the owner's PC runs through Remote
Control, which the owner approves.

Version: Cargo `1.0.11`, Play `version_code` 10 (9 was uploaded on 2026-12-27 but never published; rebuilt after the pre-release bug fixes. 1.0.10 / 8 is live). Books
schema 2 (`migrate_1_to_2`, snapshot first). Branch rules:
[`BRANCHES.md`](BRANCHES.md). Release texts:
[`PLAY_STORE_LISTING.md`](../apps/khaynjo/docs/PLAY_STORE_LISTING.md),
[`MICROSOFT_STORE_LISTING.md`](../apps/khaynjo/docs/MICROSOFT_STORE_LISTING.md),
[`PLAY_RELEASE_NOTES_1_0_11.md`](../apps/khaynjo/docs/PLAY_RELEASE_NOTES_1_0_11.md),
[`PLAY_DATA_SAFETY.md`](../apps/khaynjo/docs/PLAY_DATA_SAFETY.md).

## A. Before the store builds (all into `pre-production`)

1. Done 2026-12-24: PRs 61 (setup files, PIN backup), 62 (release texts,
   32-bit Play bundle), 63 (WhatsApp and SMS bills, restore never re-sends)
   and 64 (account deletion and recovery, cloud migration 0023) are merged
   into `pre-production` (a54d72c).
2. Done 2026-12-24: release texts re-read against a54d72c (listing,
   notes, Data safety, privacy page, terms); one listing line fixed (only a
   WhatsApp "no" is stored; SMS is the counter's tick per bill).
3. **Agent**, on the merged `pre-production`:
   - `./scripts/product-cert.sh --tier=fast`, then `--tier=store khaynjo`
     (the whole store tier, not only `wack-precheck.sh`);
   - cloud Postgres suite (`cargo test -- --include-ignored --test-threads=1`
     on a fresh database) and the site's real-API smoke;
   - the everyday screens by hand in the running app (Xvfb), including the
     counter's WhatsApp and SMS ticks and a setup file load.

## B. Store builds and checks

4. **Agent via Remote Control** on the owner's PC, from the merged tree:
   Play bundle signed with the real upload key, MSIX, MSI. The bundle holds
   every ABI, 32-bit phones included (owner's yes, 2026-12-24;
   `package-android.sh` defaults to `KUMKAJ_ANDROID_ABI=all`, and the store
   tier refuses a Khaynjo bundle without `arm64-v8a` and `armeabi-v7a`).
5. **Agent via Remote Control**: Android launch check on an emulator on the
   owner's PC (it has KVM). The cloud container has none.
6. **Owner** runs `scripts/windows/wack-in-vm.ps1` in the Windows VM on the
   new MSIX (files dropped in `Z:\khaynjo-wack`). Never restart or revert
   that VM.

## C. The one final test (owner, once, on real devices)

7. Everything that needs a real device, in one sitting:
   - Android phone: install the Play build **over 1.0.10** (books kept, old
     sales there); lock screen sign-in with Google; back gesture.
   - Save and load a **setup file** on Android and on the Store MSIX (file
     pickers differ per platform; untried on both).
   - Windows Store MSIX: **"Start with this computer"** on, sign out of
     Windows and back in, Khaynjo starts.
   - Linux build from `install-linux.sh`.
   - Counter: one **WhatsApp bill** (needs Meta's approval of
     `khaynjo_bill`) and one **SMS bill** through the paired phone.
   - Restore from Khaynjo Cloud on a second device: PINs come back.

## D. Go live (from `main` only)

8. **Owner** says pre-production is ready; it merges into `main`.
9. **Agent** runs `services/khaynjo-cloud/scripts/check-cloud-safety.sh`
   with the owner's approval (read-only: database backups, deletion
   protection, alarms). Fix what it flags first; the owner chooses.
10. **Agent via Remote Control**: cloud image from `main` (docker build, ECR
    push, new task definition, as for rev 17). New migrations since the live
    image: 0021 (Paddle customer), 0022 (renewal reminders), 0023 (account deletion), 0024 + 0025 (onsite agent jobs, payment plans), 0026 (onsite quote maximum). Paddle webhook
    IP check is on by default. Write down the rollback revision.
11. **Owner** (or agent via RC, owner approves): once, after that image is
    live: `services/khaynjo-cloud/scripts/live-billing-flip.sh pins --cluster
    khaynjo-cloud --service khaynjo-cloud`. It creates `PIN_SEAL_KEY` in SSM.
    **Never replace that key.** Then `live-billing-flip.sh check`.
12. **Owner** approves the site deploy (`sites/khaynjo/scripts/deploy-firebase.sh`
    from `main`): new privacy page, shop and account pages. Then rerun the
    site's link check against khaynjo.com.
13. **Owner**: add `customer.read` and `customer.write` to the live Paddle API
    key (Developer tools → Authentication). Without it the buyer's email is
    not filled in at checkout; nothing else breaks.

14. **Owner** (or agent via RC, owner approves), for onsite agent jobs
    (docs/CLOUD_PLANS.md §2.6): `services/khaynjo-cloud/scripts/live-billing-flip.sh
    onsite --cluster khaynjo-cloud --service khaynjo-cloud`. It asks for the
    live API key, creates the Paddle product "Kumkaj · Khaynjo onsite help"
    (tax category implementation-services; if Paddle refuses it, run again
    with `ONSITE_TAX_CATEGORY=standard`) and sets `PADDLE_ONSITE_PRODUCT_ID`
    on the service. Until then the account page says onsite payments are not
    open yet; requests and quotes still work.
15. **Owner**: for refunds of onsite jobs from support's tool, add
    `adjustment.write` (and `adjustment.read`) to the live Paddle API key.
    Without it, refund in Paddle's dashboard and record it with
    `scripts/onsite-jobs.sh refund <ref> <note> --adjustment adj_…`.
16. **Support**: agents who take onsite jobs must have agent type `support`
    or `sales_and_support` (`scripts/create-agent.sh`). Jobs, quotes to
    approve and parts due arrive by mail at support@gotigin.com; handle them
    with `services/khaynjo-cloud/scripts/onsite-jobs.sh`
    (`KHAYNJO_OPS_TOKEN` from SSM `/khaynjo-cloud/live/KHAYNJO_OPS_TOKEN`).
    The default payment plan is 50% 20 days and 50% 45 days after the shop
    is running; for an agent with another understanding, set theirs once
    with `onsite-jobs.sh plan <agent_id> <plan>` before approving their quote.

## E. Store uploads and publish

14. **Owner**, Play Console: upload the bundle + `native-debug-symbols.zip` +
    `mapping.txt`, release notes, **Managed publishing on** (held). Same
    visit: Data safety (answers in `PLAY_DATA_SAFETY.md`, including the
    account deletion URL `https://khaynjo.com/account/delete`; Play Console →
    App content → Data deletion asks for the same URL), full description.
15. **Owner**, Partner Center: upload the MSIX, What's new, description,
    **manual publish** (held until certification passes).
16. **Owner**: when both stores have passed review, publish both.
17. **Agent**: tag `v1.0.11` on `main` (done 2026-12-27, on 6c0e646, after Play published code 10; Microsoft Store still to come); update
    [`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md) and project memory
    with the live revisions.

## Not in this release (decided or can wait)

AUR package (still `pkgver=1.0.6`, no `v*` tags yet; later), Google Play
billing (no), a second payment provider (no), screen sharing with customers
(no), setup-fee checkout (no), native-speaker reads (L1), the website's
WhatsApp number and LAN claim, the three sibling apps.

## Owner security item (before customers' data grows)

MFA on the AWS IAM user `mearaj`.
