# Release notes — Khaynjo 1.0.12 (`version_code` 11)

**Bundle:** `dist/khaynjo-android/khaynjo.aab`  
**Also upload:** `native-debug-symbols.zip`, `mapping.txt` (same folder)  
**Windows Store (company account):** `dist/KhaynjoPinjo-1.0.12.msix` · **Direct installer:** `dist/Khaynjo-1.0.12.msi`

Follows **`10 (1.0.11)`**, published on Play on 2026-12-27. Written 2026-12-28
for what pre-production holds after PR 109 (backups and Khaynjo Cloud keep
photos, notes and attached files) and PR 110 (touch-only tills, and the
Expense payment fix for a new shop).

Books schema is unchanged since 1.0.11. Updating keeps the books; never
uninstall to update.

Before upload, the Play **Data safety** form needs the two new answers in
[`PLAY_DATA_SAFETY.md`](PLAY_DATA_SAFETY.md) (Files and docs, Other
user-generated content), and khaynjo.com/privacy must already show the
28 December text ([`PRIVACY.md`](PRIVACY.md)), so the site goes out with the
cloud update.

Play's Payments policy: these notes name Khaynjo Cloud but no price, no buy
call and no link (owner decision 2026-12-23).

## en-US (Play release notes — paste this; ≤500 chars)

```text
• Works fully by touch: finger-sized buttons, the keyboard stays up while you scroll.
• Backups now keep dish photos, shop pictures and attached files.
• Khaynjo Cloud brings back notes and attached bills after a restore.
• Fixed: a new shop could not save its first expense.
```

## hi-IN (optional; no native-speaker read yet)

```text
• पूरी तरह टच से चलता है: उंगली के लायक बटन, स्क्रॉल करते समय कीबोर्ड बना रहता है।
• बैकअप में अब डिश की फ़ोटो, दुकान की तस्वीरें और जोड़ी गई फ़ाइलें भी रहती हैं।
• Khaynjo Cloud से वापस लाने पर नोट और जोड़े गए बिल भी लौट आते हैं।
• ठीक किया: नई दुकान अपना पहला खर्च सेव नहीं कर पाती थी।
```

## Microsoft Store — What's new in this version (≤1500 chars)

KhaynjoPinjo is a new product in the company account, so this is its first
"What's new". It says what Windows users get beyond 1.0.11.

```text
• Works on touch-screen tills with no keyboard or mouse: the touch keyboard comes up when you tap a field.
• Finger-sized buttons, and the keyboard stays up while you scroll.
• Backups now keep dish photos, shop pictures and attached files.
• Khaynjo Cloud brings back notes and attached bills after a restore.
• Fixed: a new shop could not save its first expense.
```

## Pre-upload gate

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

See [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md) and
[`PUBLISH_WINDOWS_STORE.md`](PUBLISH_WINDOWS_STORE.md).
