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

Books schema is unchanged since 1.0.11. Updating keeps the books; never
uninstall to update. 1.0.13 is the first version that copies of 1.0.12
installed from the Khaynjo installer (MSI) learn about by themselves, through
the signed update file on khaynjo.com (see [`APP_UPDATES.md`](APP_UPDATES.md)).

Nothing new is collected or sent, so the Play **Data safety** form and the
privacy page stay as they are for 1.0.12.

Play's Payments policy: these notes name no price, no buy call and no link.

## en-US (Play release notes — paste this; ≤500 chars)

```text
• Menu: long dish names fit, and nothing on a card is cut off.
• Drafts open whole, and the 2 / 3 / 4 column choice works.
• Sales: amend, void and refund say when they went through, and a closed sale's panel closes.
• Saving an expense, staff or settings now says it was saved.
• Setup files load much faster and no longer make duplicate categories.
• Amending a credit sale keeps it on credit; a message no longer follows you to the next screen.
```

## hi-IN (optional; no native-speaker read yet)

```text
• मेन्यू: लंबे डिश नाम पूरे दिखते हैं, कार्ड पर कुछ भी कटता नहीं।
• ड्राफ़्ट पूरे खुलते हैं, और 2 / 3 / 4 कॉलम का चुनाव काम करता है।
• सेल्स: बदलाव, रद्द और रिफ़ंड होने पर बताता है, और बंद हुई सेल का पैनल बंद हो जाता है।
• खर्च, स्टाफ़ या सेटिंग सेव करने पर अब बताता है कि सेव हो गया।
• सेटअप फ़ाइल बहुत जल्दी लोड होती है और अब दोहरी कैटेगरी नहीं बनती।
• उधार की सेल बदलने पर वह उधार पर ही रहती है; कोई संदेश अब अगली स्क्रीन पर साथ नहीं जाता।
```

## Microsoft Store — What's new in this version (≤1500 chars)

```text
• Menu: long dish names fit, and nothing on a card is cut off. Dishes without a photo show a soft plate with their initials.
• Drafts open whole, and the 2 / 3 / 4 column choice works.
• Sales: amend, void and refund say when they went through, and a voided or refunded sale's panel closes.
• Saving an expense, staff, tax or other settings now says it was saved.
• Paying a supplier shows the amount really recorded.
• Setup files load much faster and no longer make duplicate categories.
• Amending a credit sale keeps it on credit, and the Sales header shows the bill as saved until you press Amend.
• Parties counts customers only, and every count reads right for one ("1 line", "1 open draft").
• A message no longer follows you to the next screen, and "Opening…" shows at once when the shop opens.
• A bill's customer is only the one you pick: not a supplier, not someone just edited in Parties, and not the last customer after Park draft or a table.
```

## Pre-upload gate

```bash
./scripts/product-cert.sh --tier=store khaynjo
```

See [`PUBLISH_PLAY_STORE.md`](PUBLISH_PLAY_STORE.md) and
[`PUBLISH_WINDOWS_STORE.md`](PUBLISH_WINDOWS_STORE.md).
