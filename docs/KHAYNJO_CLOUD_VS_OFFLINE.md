# Khaynjo — Cloud vs offline (Owner-facing behaviour)

Offline **Server / Client LAN** stays forever. Cloud is optional backup and
multi-device catch-up. This note is so we do not confuse **Backup wipe
policy** with **duress**.

Canonical sync rules: [`KHAYNJO_SYNC_SPEC.md`](KHAYNJO_SYNC_SPEC.md).  
Discussion notes: [`CLOUD_AND_SYNC_DISCUSSION.md`](CLOUD_AND_SYNC_DISCUSSION.md).  
Duress product text: vision §17 · [`BUSINESS_BOOKS.md`](BUSINESS_BOOKS.md) ·
[`DESIGN.md`](DESIGN.md).

## Two different “wipes”

| | Intentional Backup wipe | Duress (secret credential) |
| --- | --- | --- |
| Who | Owner in Settings → Backup | Coercer forced unlock / login |
| UI | Visible; may ask confirm | **No prompt**, looks like success |
| Settings 1/2/3 | **Yes** — Owner picks | **Never** |
| Local books | Cleared (trading) | Cleared (trading) |
| Cloud diary | Per policy below | Untouched; **pull paused** so it cannot refill the till |
| Tip-off | Allowed (Owner knows) | Forbidden |

“Trading” = sales / ledgers / history / open floor work. Catalogue, staff,
settings, schema stay so the shop still looks like a normal open till.

## Settings 1 / 2 / 3 (Backup only)

Owner chooses what **intentional** local wipe does with cloud:

| Policy | Device | Cloud diary |
| --- | --- | --- |
| **1 — Pause** (default) | Wipe local; pause sync | Kept. Later: Restore or Start fresh |
| **2 — Auto-restore** | Wipe local | Kept. Next catch-up pulls history back |
| **3 — Delete cloud too** | Wipe local after typed confirm; sync stays off until the cloud has deleted the diary (retried every round; the till says it waits) | This `books_id` diary deleted (typed confirm every time) |

Start fresh shop (new `books_id`) is separate: old cloud lineage stays under
the old id.

## Duress — PIN and server username/password

Same meaning on every path a coercer might force:

1. **Local / LAN unlock** — emergency PIN (existing).
2. **Server connection login** — secret username/password (same silent wipe).

On match:

- Wipe local trading (no dialog).
- Open / continue as Owner looking normal.
- Silently pause cloud pull/apply (and clear local sync queues) so cloud
  cannot refill books in front of the coercer.
- Do **not** delete cloud from this path (no network drama / tip-off).
- Do **not** toast about wipe, pause, or backup.

When the real Owner is safe again, they use Backup / Cloud UI to Restore,
Start fresh, or delete cloud under Settings policy.

## Other behaviours

| Action | Local | Cloud |
| --- | --- | --- |
| Uninstall wipe trading | Local only | Unchanged (unless Owner later uses policy 3) |
| Uninstall wipe UI / cloud session | Clears local session secrets | Unchanged |
| Restore `.sqlite3` backup | Replaces local books | Does not auto-push; next sync orients carefully |
| Clone as new shop | New `books_id` | Old lineage kept |
| Lease held by another device | Pull-only until steal warned | No silent steal |
| Expired / unpaid cloud | Till keeps working | Sync pauses; never deletes local SQLite |
| Continuous sync | Background loop ~20s while signed in | Push/pull + writer lease heartbeat (not UI-only) |

## Not in this pass

- Silent remote cloud wipe under duress (separate hard problem).
- Deep blob / image sync.
- Full fork pick-live UI (this pass: refuse auto-pick + honest status).
