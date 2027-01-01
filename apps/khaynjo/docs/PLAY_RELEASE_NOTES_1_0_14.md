# Release notes — Khaynjo 1.0.14 (`version_code` 13)

**Bundle:** `dist/khaynjo-android/khaynjo.aab`  
**Also upload:** `native-debug-symbols.zip`, `mapping.txt` (same folder)  
**Windows Store (company account):** `dist/KhaynjoPinjo-1.0.14.msix` · **Direct installer:** `dist/Khaynjo-1.0.14.msi`

Follows **`12 (1.0.13)`**: Google Play live 2026-12-30; Microsoft Store submitted.
Written 2027-01-02 for what pre-production holds after PR 134 and PR 135. These
are the fixes from the first customer's install (Rajdhani, 2027-01-01):

- A new shop keeps a picked setup file when the Owner PIN is saved first; before,
  the file was dropped and every screen showed in the sidebar.
- Table orders go to the kitchen station the till remembers, round after round
  (counter orders already did). A staff username saves without a password.
- Find printers no longer freezes the other screens, which made added dishes
  invisible and lost a sent order until a restart. Next order keeps an unpaid order.
- Printer lists (Kitchen → Stations, bill printers) show every printer.
- KOT: the Modified banner is one word, and each kind's banner has its own On / Off.
- Password boxes have a working eye. Payment method chips repaint after a tap.
- The account page says "Checking…" instead of flashing the sign-in form.
- Backups say where they are, open the folder, save a copy, and Remove server keeps one.
- Clear history asks for a second tap; automatic history clearing every 24 hours
  or at a custom time, on the device and the cloud copy.
- The shop setup file carries the bill, KOT, WhatsApp and SMS layouts (never the
  printers), and "Only print settings" loads just those.
- The setup-copy message says what to do; the Windows uninstall question knows
  about the Store app (KhaynjoPinjo) using the same shop.
- The SMS hint names the section it sends you to: Local SMS.

A shop handed over on 2027-01-02 may run the shop build
`Khaynjo-1.0.13-shop-7e9cde62.msi` (pre-production 7e9cde62, version 1.0.13).
1.0.14 installs over it and over the released 1.0.13.

Books schema: no change. Updating keeps the books; never uninstall to update.
A 1.0.13 Android till keeps working with a 1.0.14 shop device; its own table
orders get the remembered station only once it is updated too.

Nothing new is collected or sent, so the Play **Data safety** form and the
privacy page stay as they are for 1.0.13.

Play's Payments policy: these notes name no price, no buy call and no link.

## en-US (Play release notes — paste this; ≤500 chars)

```text
• Table orders go to the kitchen you picked, every round.
• A setup file loads even if the Owner PIN is saved first.
• Finding printers no longer freezes the order screen; every printer is listed.
• History can clear itself every 24 hours or at a time you choose.
• Setup files carry your bill, KOT, WhatsApp and SMS layouts.
• Password boxes have a working eye; backups show where they are.
```

## Microsoft Store — What's new in this version (≤1500 chars)

```text
• Table orders go to the kitchen you picked, round after round.
• A new shop keeps its setup file even when the Owner PIN is saved first.
• Finding printers no longer freezes the order screen, and every printer is listed for kitchen stations and bills.
• Next order keeps an unpaid order instead of clearing it.
• History can clear itself every 24 hours or at a time you choose, on this device and the cloud copy; Clear history asks for a second tap.
• The shop setup file carries your bill, KOT, WhatsApp and SMS layouts (never the printers); "Only print settings" loads just those.
• Backups say where they are, open their folder and save a copy; removing a server keeps one.
• Password boxes have a working eye; payment chips update at once; the account page no longer flashes the sign-in form.
• A staff username saves without a password.
```

## Pre-upload gate

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

See [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md).
