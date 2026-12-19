# SMS messaging — delivery approaches (planned)

Kumkaj apps (Khaynjo, Moklanjo, future products) already **queue** SMS
intents locally (`notify_outbox` / CRM campaigns / bill share). Delivery
is planned across several complementary approaches below. None of them
gates the counter or books: the shop keeps working with messages waiting
in the outbox.

**Status (2026-12-06):** queue + CRM segments + one-tap WhatsApp
(`wa.me`) / Copy SMS are **Have**. **Local SMS** on the shop Wi-Fi is
**Have in all four apps** (Khaynjo, Moklanjo, Kirano, Tabiyat — each its
own copy: `sms_gateway.rs`, `store_sms.rs`): Settings → Local SMS finds
the phone, pairs with the 6-digit Allow code, and a background worker
drains `notify_outbox` (`sms` and `whatsapp_or_sms`) through
`wadhu-sms-client`. No phone paired, or the phone does not answer: rows
stay `queued` and the counter does not wait. The pairing is kept beside
that shop's books (`sms_gateway.json`), so each shop on an install pairs
its own phone. When several gateways answer on the Wi-Fi, the Allow code
picks the phone — only the one showing it accepts.

What the drain picks up today includes: Khaynjo, Kirano and Tabiyat — the bill
text of a sale with a customer phone (sent as plain text, from the shop
device only, and not a second time while the first still waits), and CRM
messages; Moklanjo — the
booking alert of a consignment booked with a notify phone. Moklanjo's
alert text still ends with the LAN-only path `Track: /track/<awb>`, which
a customer cannot open — the wording / a public tracking address is an
open owner decision before a desk pairs a phone for real.

**How a message is followed.** The worker hands a queued SMS to the phone
with the outbox row id as the key (the phone answers a repeat of the same
key with the same message — nothing goes out twice), then asks the phone
about it until it is through the radio (`submitted`) or refused (`failed`).
The gateway does not report `delivered` yet, so a `submitted` message is
asked about for two minutes and then left as it is; a message the paired
phone does not know (another phone was paired since) is settled as
`indeterminate` and never sent again. Messages to hand over, messages still
on the phone and sent messages are taken as three separate lots, so sent
ones can never hold up new ones (they did, after twenty, until 2026-12-06).
A pass ends at the first call the phone does not answer.

**When the phone stops answering (Khaynjo, 2026-12-19).** A pass also ends
when the phone answers 401 or 403: it no longer takes this till (SMS Gateway
was reinstalled, or this till was removed there). The message still waits;
only a 400 fails one. Settings → Local SMS then says, under "Paired", that
the phone no longer accepts this till, or that it has not answered since a
given time, with what to do; a toast says a refusal once at once, and
silence once after 15 minutes with SMS waiting. An answer, pairing again
or Forget phone clears it (`sms_gateway::note_phone`, readiness W21).

Checked 2026-12-06 in each of the four apps against the SMS Gateway
service itself running on a desktop (no SIM): pair with a wrong and a
right code, accept with the outbox row id as the idempotency key, status
written back to the outbox, a row with no text failed locally, an email
row left alone, Forget phone (new SMS stays queued); and 26 queued messages,
all 26 handed over in order (the desktop gateway has no radio, so each
ended `failed` with its own reason — the real-phone case, sent messages
that stay `submitted`, is covered by a unit test). **Not yet checked:**
a message leaving a real phone with a SIM (the delivered status has unit
tests only); the Android builds. USB modem,
Bluetooth send, and hosted Cloud SMS are still **Planned** everywhere.

Group by whether the shop needs the **public internet / a hosted SMS
API** to actually place the message on the mobile network.

------------------------------------------------------------------------

## Offline / local (shop SIM or attached radio — no internet to send)

These paths use a **physical SIM (or multi-SIM radio)** the business
controls. The shop pays its **mobile operator**. The Kumkaj Server (or
paired desktop) can hand the outbox over **LAN / USB / Bluetooth** —
internet to Kumkaj Cloud is **not** required to drain SMS.

| Approach | Idea | Notes |
|----------|------|-------|
| **Android phone with a SIM** | A **sibling Android app** turns the business’s own handset into a small Local SMS Gateway for the shop (and later other Kumkaj products / willing third-party tools). | Connect over **LAN or Bluetooth**. Subject to Android SMS permissions, background limits, and rate / consent rules. Reuses hardware many shops already keep on the counter. |
| **USB GSM/LTE modem with a SIM** | A USB stick / dongle modem on the shop PC or Server, with one SIM, drains the same outbox. | Useful when no dedicated Android phone should stay plugged in. Needs a supported modem, drivers, and OS permission to send SMS. Still operator-billed on that SIM. |
| **Supported multi-SIM modem or SMS device** | A dedicated multi-SIM GSM/LTE modem, SMS appliance, or similar supported device attached locally. | Higher volume / failover across SIMs without a handset UI. Same local-first rule: outbox stays on the shop; the device only forwards what was already queued. Only **supported** models — not every USB gadget. |

### Why local paths first

- Matches local-first doctrine (vision §20–21): messaging must not force
  Cloud.
- Keeps data and send decisions on the owner’s devices.
- Works in shops that already pay for prepaid/postpaid SIMs and may have
  weak or no broadband at send time.

### Non-goals for local paths

- Not a hosted blast / marketing SaaS.
- Not a substitute for WhatsApp Business API automation.
- Do not require internet to Kumkaj Cloud; LAN / USB / Bluetooth to the
  shop Server (or paired desktop) is enough for drain.

------------------------------------------------------------------------

## Online / internet (hosted gateway)

These paths need **network reach to a provider API** (and usually
Kumkaj Cloud for billing / routing). No shop SIM needs to stay connected
for send.

| Approach | Idea | Notes |
|----------|------|-------|
| **Third-party SMS gateway provider** | Optional **Kumkaj Cloud SMS Service**: send through Kumkaj Cloud and a contracted SMS provider (or a shop-chosen supported gateway where that product shape exists). | **No Android phone / modem** needs to stay connected. Desktop and other clients that can reach Cloud can send. Commercial shape: **per SMS**, **prepaid credits**, or **plan bundle** — requires **live cloud** (any configuration) or **Custom** — the fixed Steady / Swift / Priority plans are gone ([`CLOUD_PLANS.md`](CLOUD_PLANS.md) § Gate for other paid services, vision §21). Requires internet and compliance with messaging regulations (opt-in, TRAI/DND where relevant, content rules). |

Cloud SMS enhances delivery; it must never hold local books or the
outbox hostage if Cloud billing stops (vision §22). Unsent intents can
still sit locally or switch to a local SIM / modem path when one is
paired.

------------------------------------------------------------------------

## How apps use this today

| Layer | Today | Later |
|---|---|---|
| Compose / queue | **Have** — bill SMS, CRM segment campaigns, order alerts → `notify_outbox` | Same |
| One-tap WhatsApp | **Have** — `wa.me` on the device (Net optional on that phone) | Same |
| Local SIM / modem drain | **Have in all four apps** for an Android phone on the shop Wi-Fi (Allow code + outbox drain). USB modem / Bluetooth send still open | USB GSM/LTE modem or supported multi-SIM device, same outbox |
| Hosted send | Not built | **Planned** — third-party SMS gateway via Cloud SMS Service |

How the Local SMS drain behaves (all four apps, 2026-12-06/07): the worker takes its work in three lots — to hand over (oldest first), still on the phone, and sent and waiting for a report (the latest handed over, followed for two minutes from the handoff) — so sent messages never hold up new ones. Forget phone, another phone paired, or a wipe stops a pass under way before its next handoff. The gateway reports *submitted* but not yet *delivered*, so a sent message stays *submitted*. The pairing and the outbox are per shop (`servers/{id}/sms_gateway.json`).

App-specific UI:

- Khaynjo: Parties → Guests & messages; Sales share — see [`KHAYNJO.md`](../apps/khaynjo/docs/KHAYNJO.md).
- Moklanjo: notify outbox drain — see [`MOKLANJO.md`](../apps/moklanjo/docs/MOKLANJO.md), [`COURIER_RESEARCH.md`](../apps/moklanjo/docs/COURIER_RESEARCH.md).

------------------------------------------------------------------------

## Product principle

Prefer a **local SIM / modem** path for cloudless shops. Offer **Cloud /
third-party gateway SMS** as a paid convenience. Always keep queue-first
behaviour so a missing gateway, a denied permission, an unsupported
modem, or an unpaid Cloud account never stops selling, cooking, or
booking.
