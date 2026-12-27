# Release notes — Khaynjo 1.0.11 (`version_code` 10)

**Bundle:** `dist/khaynjo-android/khaynjo.aab`  
**Also upload:** `native-debug-symbols.zip`, `mapping.txt` (same folder)  
**Windows Store:** `dist/Khaynjo-1.0.11.msix` · **Sideload:** `dist/Khaynjo-1.0.11.msi`

Follows **`8 (1.0.10)`**. Written 2026-12-24 for what pre-production ships once
PR 61 (setup files, PIN backup) and the WhatsApp and SMS bill options are
merged. Re-read it against the merged tree before upload.

Books schema went 1 → 2 since 1.0.10 (`migrate_1_to_2`, with a snapshot
first; `tests/books_from_1_0_10.rs`). Updating keeps the books; never
uninstall to update.

Play's Payments policy: these notes name Khaynjo Cloud but no price, no buy
call and no link (owner decision 2026-12-23).

## en-US (Play release notes — paste this; ≤500 chars, 461 now)

```text
• Bills on WhatsApp and by SMS, ticked at the counter.
• Add the customer's name or number at payment.
• Khaynjo Cloud: back up, restore after a reinstall, view sales.
• Sign in with Google, Microsoft or GitHub.
• 1,459 built-in food photos for your menu.
• Setup files: get help setting up, no password shared.
• Bills print in your shop's language.
• Works with Android 16's back gesture.
• Now also on 32-bit phones.
• Delete or restore your Khaynjo account.
```

## hi-IN (optional; no native-speaker read yet)

```text
• काउंटर पर टिक करके बिल WhatsApp और SMS से भेजें।
• भुगतान पर ग्राहक का नाम या नंबर जोड़ें।
• Khaynjo Cloud: बैकअप, दोबारा इंस्टॉल के बाद वापस लाएँ, बिक्री देखें।
• Google, Microsoft या GitHub से साइन इन करें।
• मेनू के लिए 1,459 खाने की फ़ोटो ऐप में ही।
• सेटअप फ़ाइल: पासवर्ड दिए बिना सेटअप में मदद लें।
• बिल आपकी दुकान की भाषा में छपता है।
• Android 16 के बैक जेस्चर के साथ चलता है।
• अब 32-बिट फ़ोन पर भी।
• अपना Khaynjo खाता हटाएँ या वापस पाएँ।
```

## Microsoft Store — What's new in this version (≤1500 chars, 449 now)

```text
• Bills on WhatsApp and by SMS, ticked at the counter.
• Add the customer's name or number at payment.
• Khaynjo Cloud: back up, restore after a reinstall, view sales.
• Sign in with Google, Microsoft or GitHub.
• 1,459 built-in food photos for your menu.
• Setup files: get help setting up, no password shared.
• Bills print in your shop's language.
• "Start with this computer" now works in the Store app.
• Delete or restore your Khaynjo account.
```

## Pre-upload gate

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

See [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md),
[`PUBLISH_WINDOWS_STORE.md`](PUBLISH_WINDOWS_STORE.md) and the release-day
order in [`../../../docs/RELEASE_1_0_11.md`](../../../docs/RELEASE_1_0_11.md).
