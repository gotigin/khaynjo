# App updates (from 1.0.12)

Khaynjo tells the shop when a newer version is out and updates itself the
way each platform expects. Code: `src/app_update.rs` (checks, download,
install) and `src/app/updates_ui.rs` (bar and Settings → App updates).

## What the shop sees

- A dark bar at the bottom: "Khaynjo 1.0.13 is available. [Update] [×]".
  Only people who may open Settings see it. × hides it for a day.
- Settings → Devices & data → App updates: this copy's version and where it
  came from, the state, "Check for updates".
- Nothing installs without a tap. "Restart now" is refused while an order
  is open on this device, and a copy of the books is saved first
  (`backups/before-update-<version>-<time>.sqlite3`, last 3 kept).
- The app looks 30 seconds after start, then every 12 hours.

## Per platform

| Installed from | How it updates |
|---|---|
| Google Play | Play's own in-app update (flexible): downloads while the shop works, then "Restart now". Needs a copy installed by Play. |
| APK by hand | Opens the Play listing. |
| Microsoft Store (KhaynjoPinjo) | The Store's update API downloads quietly; "Restart now" installs and the app comes back (RegisterApplicationRestart). If the Store refuses, the Store page opens. |
| Windows installer (MSI) | Downloads the MSI named in `latest.json`, checks size and SHA-256, then after the app closes runs `msiexec /passive` and opens the app again. |
| Linux package | Downloads the tarball, checks it, then after the app closes runs the package's `install.sh` and opens the app again. A failed install puts the previous copy back. |

The helper that installs waits at most 3 minutes for the app to close, and
leaves `updates/install-result.txt`; when the install failed, the app
opens in the old version and says "The update could not start" (bar and
Settings). On Windows the helper runs with a hidden console
(`CREATE_NO_WINDOW` only): with `DETACHED_PROCESS` its wait never ended.

Development builds never update (they say so in Settings).

## The update file

`https://khaynjo.com/updates/latest.json` with `latest.json.sig` next to it:

```json
{ "app": "com.khaynjo", "published": "…",
  "latest": {
    "android": { "version": "1.0.13" },
    "msstore": { "version": "1.0.13" },
    "msi":     { "version": "1.0.13", "url": "https://khaynjo.com/updates/1.0.13/Khaynjo-1.0.13.msi", "sha256": "…", "size": 123 },
    "linux":   { "version": "1.0.13", "url": "https://khaynjo.com/updates/1.0.13/khaynjo-linux-1.0.13-x86_64.tar.gz", "sha256": "…", "size": 123 } } }
```

The `.sig` is an Ed25519 signature of the exact bytes. The app trusts only
the public key built into it (`UPDATE_PUBLIC_KEY`), so a break-in on the
website alone cannot push a package. Store kinds only say "there is news";
the store delivers the package.

**The private key** is `local/khaynjo-update-signing.pem` on the owner's PC
(git-ignored). Keep a backup outside the PC. If it is lost, the apps out
there can never be told about an update again except through the stores.

## Releasing a version

1. Build the MSI and the Linux package of the release commit.
2. Once a store has approved and published the version, include it:
   `KHAYNJO_UPDATE_KINDS="android msstore msi linux" apps/khaynjo/scripts/make-update-manifest.sh`
   (leave a store out until its copy is live there; `""` announces nothing).
3. Deploy the site (`sites/khaynjo/scripts/deploy-firebase.sh`, from `main`,
   with the owner's yes). It copies `dist/updates/` to `/updates/` and
   refuses to deploy without it unless `KHAYNJO_DEPLOY_NO_UPDATES=1`.

## Trying it on a development build

```sh
# a throwaway key and a manifest pointing at a local package
openssl genpkey -algorithm ed25519 -out /tmp/test.pem
KHAYNJO_UPDATE_KEY_IS_TEST=1 KHAYNJO_UPDATE_KEY=/tmp/test.pem \
KHAYNJO_UPDATE_APP=com.khaynjo.debug KHAYNJO_UPDATE_VERSION=1.0.99 \
KHAYNJO_UPDATE_KINDS=linux KHAYNJO_UPDATE_LINUX_DIR=dist/khaynjo-linux-dev \
KHAYNJO_UPDATE_OUT=/tmp/site/updates KHAYNJO_UPDATE_BASE=http://127.0.0.1:8012/updates \
  apps/khaynjo/scripts/make-update-manifest.sh
target/release/serve-dir /tmp/site --port 8012     # tools/serve-dir
# run the installed dev copy with
KHAYNJO_UPDATE_TEST_CHANNEL=linux \
KHAYNJO_UPDATE_TEST_KEY="$(openssl pkey -in /tmp/test.pem -pubout -outform DER | tail -c 32 | base64 -w0)"
```

`KHAYNJO_UPDATE_TEST_CHANNEL` takes `play`, `apk`, `msstore`, `msi` or
`linux`; both variables work only in development builds, and only there may
a package come over plain http from the dev site's address.

The Play and Store paths can only be tried on a copy installed by that
store (Play internal testing or internal app sharing; a Store-installed
KhaynjoPinjo).
