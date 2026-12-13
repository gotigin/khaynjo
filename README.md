# Khaynjo

Khaynjo (khaynjo.com) — local-first restaurant operating system (tables, KOT, billing, books).

This repository is a **standalone Cargo workspace** for one product: the
desktop/Android app (`apps/khaynjo`), the product website
(`sites/khaynjo`), and the optional cloud API
(`services/khaynjo-cloud`).

Makepad 2 is vendored via `./scripts/setup-makepad.sh` (not committed).

## Quick start

```bash
./scripts/setup-makepad.sh
./khaynjo-dev
```

Website preview: `./sites/khaynjo/scripts/run-web.sh`

## Doctrine

One concrete product. No shared product crate with other Gotigin apps.
Copy-then-diverge if you need code from a sibling product.

App (desktop live-dev): `cargo khaynjo-dev`
