# Release notes — Khaynjo 1.0.13 (`version_code` 12)

**Bundle:** `dist/khaynjo-android/khaynjo.aab`  
**Also upload:** `native-debug-symbols.zip`, `mapping.txt` (same folder)  
**Windows Store (company account):** `dist/KhaynjoPinjo-1.0.13.msix` · **Direct installer:** `dist/Khaynjo-1.0.13.msi`

Follows **`11 (1.0.12)`**, which was submitted to both stores on 2026-12-29.
Written 2026-12-29 for what pre-production holds after:
- PR 124: saves, amends, voids and refunds say they went through, plus
  setup file and money message fixes.
- PR 125: Menu cards and Drafts cards are whole, with long two-line names.
- In this PR: one-item wording for every count, in every language; messages that
  stayed on the next screen; "Opening…" at once; amending a credit sale; the Sales
  header; the Parties count; the customer-name message going once a name is typed.
- Also: a bill's customer is only who the till picked (Parties editing, suppliers,
  Park draft and tables no longer leave someone on the next bill); Buy on account
  never books a customer-only party.
- Bug hunt before release (PR 129, 954b20a4): Lock gives the next person an
  empty desk; switching payment type drops cash paid and tip; Amend fixes how a
  bill was paid and its credit; points, wallet and voucher stay with their bill
  and void, refund, undo and amend put them back; a table discount survives
  reloads; a typed name or phone never goes on the next bill; a counter order
  seated on a table keeps its customer.

Final build: commit 954b20a4, built 2026-12-29 (MSI sha256 e2dc2484…, MSIX
4b86df65…, WACK PASS). The same MSI went to the first customer on 2026-12-29,
so any later change is 1.0.14.

Books schema: one new table, `sale_loyalty`, created when a shop opens (added
to existing shops on update; checked with a 1.0.12 shop on Windows). Updating keeps the books; never
uninstall to update. 1.0.13 is the first version that copies of 1.0.12
installed from the Khaynjo installer (MSI) learn about by themselves, through
the signed update file on khaynjo.com (see [`APP_UPDATES.md`](APP_UPDATES.md)).

Nothing new is collected or sent, so the Play **Data safety** form and the
privacy page stay as they are for 1.0.12.

Play's Payments policy: these notes name no price, no buy call and no link.

## en-US (Play release notes — paste this; ≤500 chars)

```text
• A bill goes only to the customer you pick; after Lock the next person starts with an empty desk.
• Switching from Cash to UPI or card drops the cash paid and tip typed.
• Amend fixes how a bill was paid and its credit.
• Points, wallet and vouchers stay with their own bill; void, refund and amend put them back.
• A table discount stays after sending to the kitchen.
• Long dish names fit; saves, amends, voids and refunds say when they went through.
```

## Microsoft Store — What's new in this version (≤1500 chars)

```text
• A bill goes only to the customer you pick: not to a supplier, not to someone just edited in Parties, and not to the last customer after Park draft, a table, Lock or Next order.
• After Lock, the next person starts with an empty desk; the first person gets their order back.
• Switching a bill from Cash to UPI or card drops the cash paid and tip typed for it.
• Amend fixes how a bill was paid, and the credit it owes.
• Points, wallet and vouchers stay with their own bill; void, refund and amend put them back.
• A table's discount stays after sending to the kitchen.
• Menu and Drafts cards show long names in full; saves, amends, voids and refunds say when they went through.
• Setup files load faster, and messages no longer follow you to the next screen.
```

## Pre-upload gate

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

See [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md) and
[`PUBLISH_WINDOWS_STORE.md`](PUBLISH_WINDOWS_STORE.md).
