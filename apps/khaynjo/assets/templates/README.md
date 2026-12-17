# Menu templates (`assets/templates/`)

> **Why templates exist:** they **configure** a shop’s face (menu,
> `shop_defaults`, which chrome is on/off) for the **same** Khaynjo app —
> not a fork per client. Agents: read
> [`docs/CLIENT_TEMPLATES_AND_SETUP.md`](../../../docs/CLIENT_TEMPLATES_AND_SETUP.md)
> before changing template import, onboarding, or “this client needs…” UI.

Optional **demo** menu JSON folders for local experiments. They are
**not** DeviceSetup chips and **not** offered on Menu (the Café / Khaynjo
starter chips were removed 2026-11-13). Menu → Item templates offers the
**public** catalogue: the **Khaynjo Items Template** (photo shelf) only.

| | |
|---|---|
| **Khaynjo Full Template** | CDN `khaynjo-items` shelf (`public/items/`) |
| **Client packs (e.g. Rajdhani)** | `catalogue/private-src/<folder>/` — **Import from this device** only; never on the public index |

Those client packs are **not** under this folder and are **not** discovered by
`menu_templates::all()`. Publish the public shelf only:

```bash
./apps/khaynjo/scripts/publish-catalogue.sh
```

See [`docs/CATALOGUE_URLS.md`](../docs/CATALOGUE_URLS.md).

## Layout (demo folders only)

```text
assets/templates/<id>/
  template.json
  images/*.webp   # optional
```

## Authoring (Rajdhani — private)

```text
catalogue/private-src/rajdhani/
  template.json
  shop_defaults.json   # staff, tax chrome, pay methods, KOT — not hardcoded in the app
```

`shop_defaults.json` is required for a full shop apply. Hand the folder to the
shop via Import from this device. The install does not ship Zahir/Asif/Nawaz or
the Rajdhani menu, and must not list Rajdhani on `https://khaynjo.com/v1/catalogue`.
