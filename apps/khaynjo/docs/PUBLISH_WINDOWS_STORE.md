# Publish Khaynjo on the Microsoft Store

Store package: **MSIX**  
Identity Name (stable — never rename after publish): **`MearajBhagad.Khaynjo`**  
(Partner Center **Package/Identity/Name** — publisher prefix + product; same pattern for Moklanjo / Kirano / Tabiyat.)  
Publisher: **`CN=373E2948-B702-453F-A991-0E7B4F78F562`** · Display: **`Mearaj Bhagad`**  
Product version: Cargo `version` in [`../Cargo.toml`](../Cargo.toml) → MSIX `a.b.c.0` (e.g. `1.0.0` → `1.0.0.0`).  
Books data: `%APPDATA%\com.khaynjo\` (packaged classic / mediumIL — same idea as MSI).  
Compat: [`DATA_COMPAT.md`](DATA_COMPAT.md). Release index: [`RELEASE_1_0_0.md`](RELEASE_1_0_0.md).

## Shop copy — updates

Tell shops to update from the **Microsoft Store** (or run the newer MSI/MSIX,
which replaces the previous install). Do **not** uninstall then reinstall just
to get a new version unless the owner means to wipe — MSI uninstall’s wipe
dialog is optional and easy to tick by mistake. Same rule as Android: see
[`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md) § Shop copy.

## Prerequisites

- **Product cert green** before upload (launch / sidebar / package asserts):

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

- Partner Center account; app reserved; Identity Name + **Publisher CN** copied from **Product Identity** (must match the MSIX and the signing cert)
- Store association / signing `.pfx` from Partner Center
- Workspace able to cross-build Windows (see root [`docs/DEV.md`](../../../docs/DEV.md) § Windows) — MSIX pack runs from Linux; **signing** is usually on Windows with `signtool`
- ImageMagick (`magick`) on the pack host (Store logos from `resources/icon_512.png`)

## Build the MSIX

From the workspace root (Publisher defaults in `scripts/build-msix.sh` already match this account; override only if Partner Center changes):

```bash
# Optional — already the packer defaults:
# export KUMKAJ_MSIX_PUBLISHER='CN=373E2948-B702-453F-A991-0E7B4F78F562'
# export KUMKAJ_MSIX_PUBLISHER_DISPLAY='Mearaj Bhagad'

./apps/khaynjo/scripts/msix.sh
# optional: ./apps/khaynjo/scripts/msix.sh dev   → same Identity, file KhaynjoDev-*.msix
```

| Partner Center | Build |
|----------------|--------|
| Package/Identity/Name | `KUMKAJ_MSIX_IDENTITY` in `apps/<app>/scripts/msix.sh` |
| Package/Identity/Publisher | `KUMKAJ_MSIX_PUBLISHER` |
| PublisherDisplayName | `KUMKAJ_MSIX_PUBLISHER_DISPLAY` |

Outputs:

| Artifact | Path |
|----------|------|
| MSIX | `dist/Khaynjo-<ver>.msix` |
| Layout (MakeAppx fallback) | `dist/Khaynjo-<ver>-msix-layout/` |

Packing uses **Microsoft `makemsix` on Linux** (`scripts/msix/pack_msix.sh` → valid `AppxBlockMap`). First run builds the tool via `scripts/msix/ensure-makemsix.sh` (needs cmake, g++, ImageMagick).

The `.msix` may be **unsigned** for Partner Center — the Store re-signs after certification. Optional local sideload signing (Windows `signtool` + your own `.pfx`) is separate:

```bash
export KUMKAJ_MSIX_PFX=/path/to/sideload.pfx
export KUMKAJ_MSIX_PFX_PASSWORD='…'          # if required
```

Publisher in the manifest must match Partner Center **Package/Identity/Publisher**.

## Upload

1. Partner Center → Khaynjo → Packages
2. Upload the signed `.msix`
3. Complete Store listing, age rating, privacy policy **https://khaynjo.com/privacy** (same page as Play; source `docs/PRIVACY.md`), capabilities review (`runFullTrust`, network)
4. Submit for certification

## Sideload / USB (not Store)

Per-user MSI (no admin), still product version from Cargo:

```bash
./apps/khaynjo/scripts/msi.sh
# → dist/Khaynjo-<ver>.msi
```

Folder package + `Setup.bat`: `./apps/khaynjo/scripts/windows-prod.sh` → `dist/khaynjo-windows/`.  
Uninstall keeps books by default; wipe is an explicit checkbox dialog.

## After upload

- Install from Store (or sideload signed MSIX); create books; upgrade once and confirm `%APPDATA%\com.khaynjo\` survives
- Never change the Identity Name of a published Store app (`MearajBhagad.Khaynjo`); a
  new identity is a new app (see "Another Store app or account")

## Another Store app or account

The Store settings are build settings (`apps/khaynjo/scripts/msix.sh`). Copy
each value from Partner Center → the app → **Product Identity**:

```bash
KUMKAJ_MSIX_NAME='<name people see on Windows>' \
KUMKAJ_MSIX_STORE_NAME='<reserved Store name, if different>' \
KUMKAJ_MSIX_IDENTITY='<Package/Identity/Name>' \
KUMKAJ_MSIX_PUBLISHER='<Package/Identity/Publisher, CN=…>' \
KUMKAJ_MSIX_PUBLISHER_DISPLAY='<Package/Properties/PublisherDisplayName>' \
KUMKAJ_MSIX_VERSION=1.0.12 \
  ./apps/khaynjo/scripts/msix.sh
# → dist/<Store name>-<version>.msix
```

Unset, they build the published app (`MearajBhagad.Khaynjo`, publisher
`Mearaj Bhagad`, Cargo version). `KUMKAJ_MSIX_NAME` is the name people see
on Windows: Start menu, tile, splash screen and the "Start with this
computer" entry. `KUMKAJ_MSIX_STORE_NAME` (default: the same) goes only into
Properties/DisplayName, the name Partner Center matches against the app's
reserved names. The company app is reserved as KhaynjoPinjo, and the owner
wants that name in the Store only, so it is built with
`KUMKAJ_MSIX_NAME=Khaynjo KUMKAJ_MSIX_STORE_NAME=KhaynjoPinjo` (values in
`docs/LIVE_STATE.md`). The app code has no identity in it: it reads its own package name
at run time (`store_package.rs`, `startup.rs`).

**A new identity is a new app on Windows.** What that means for a shop:

- **Data:** a Store install keeps a new shop in its own package folder
  (`%LOCALAPPDATA%\Packages\<package family>\LocalCache\…`), which Windows
  deletes when that app is uninstalled. A shop that came from the installer
  (MSI) copy stays in `%APPDATA%\com.khaynjo`, which both apps can see.
  The new app does **not** see the old Store app's package folder.
- **Side by side:** both apps can be installed at once (different
  identities). Never run both on the same shop.
- **Moving a shop:** in the old app, Settings → Backup & restore → save a
  backup file somewhere outside the app (Documents or a USB drive), or let
  Khaynjo Cloud take a backup. In the new app: Restore backup with that
  file, or Restore from Khaynjo Cloud. Check that the sales, menu and staff
  PINs are there. Only then uninstall the old app: its package folder goes
  with it.
- **Google sign-in** works the same (the browser comes back to the app on
  this computer; nothing depends on the package identity). The shop owner
  signs in again in the new app.
- **Start with this computer** is per app: turn it on again in the new app,
  and off in the old one before uninstalling it.

## Related

- Scripts: [`../scripts/msix.sh`](../scripts/msix.sh), [`../scripts/msi.sh`](../scripts/msi.sh)
- Shared packer: [`../../../scripts/build-msix.sh`](../../../scripts/build-msix.sh), [`../../../scripts/msix/pack_msix.sh`](../../../scripts/msix/pack_msix.sh)
- Play Store: [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md)
- AUR: [`PUBLISH_AUR.md`](PUBLISH_AUR.md)
