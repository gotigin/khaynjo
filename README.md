# Khaynjo

Khaynjo (khaynjo.com) — local-first restaurant operating system (tables, KOT, billing, books).

This repository is a **standalone Cargo workspace** for one product: the
desktop/Android app (`apps/khaynjo`), the product website
(`sites/khaynjo`), and the optional cloud API
(`services/khaynjo-cloud`).

Makepad 2 is vendored via `./scripts/setup-makepad.sh` (not committed).

## Quick start

```bash
./scripts/setup-makepad.sh    # Makepad 2 at the pinned commit + patches/makepad → vendor/makepad
cargo khaynjo-dev             # desktop app, live-dev
./khaynjo-dev                 # website with its whole local stack (mock billing)
```

Faster debug build of the website: `./sites/khaynjo/scripts/run-web.sh`.

Checks before a push: `./scripts/product-cert.sh --tier=fast`.

## What a fresh checkout also needs

None of these is committed, and `setup-makepad.sh` creates none of them:

- **`Wadhu/wadhu-workspace`, two folders up.** The app takes `wadhu-sms-client` by
  path (`apps/khaynjo/Cargo.toml`: `../../../../Wadhu/…`), so this repository must
  sit at `<base>/<folder>/khaynjo` with `<base>/Wadhu/wadhu-workspace` present.
- **`vendor/makepad-full`** — a full Makepad checkout for `cargo-makepad`. The
  website scripts (run / preview / deploy) and the Android scripts build with it.
  `scripts/android-env.sh` clones one when it finds none; the website scripts
  expect it to be there.
- **`services/khaynjo-cloud/.env.development`** for the local stack — copy
  `.env.example` (see `services/khaynjo-cloud/README.md`). Never commit it.

## Doctrine

One concrete product. No shared product crate with other Gotigin apps.
Copy-then-diverge if you need code from a sibling product.

History before 2026-12-13 is in the old shared workspace,
[gotigin/kumkaj-monorepo](https://github.com/gotigin/kumkaj-monorepo).
