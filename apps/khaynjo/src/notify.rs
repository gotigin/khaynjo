//! Outbound notify hook (WhatsApp / SMS / webhook) — local-first.
//!
//! Records intent + payload on `notify_outbox` (order-ready, bill, CRM
//! campaigns). WhatsApp share opens `wa.me` on the device (Net optional).
//! SMS to a paired shop phone goes through `sms_gateway` (LAN Allow code,
//! off the UI thread). No phone paired, or the phone is unreachable: the
//! row stays `queued`. Optional paid Cloud SMS is still planned — see
//! `docs/SMS_MESSAGING.md`. Never gates the counter.

use crate::domain::new_id;
use chrono::Local;

/// One queued notification.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct NotifyOutboxRow {
    pub id: String,
    pub created_at: String,
    pub channel: String,
    pub to_addr: String,
    pub template_key: String,
    pub payload_json: String,
    pub status: String,
    pub last_error: String,
}

/// Queue an order alert (no network send yet).
pub fn draft_order_alert(to_phone: &str, bill_no: &str, message: &str) -> NotifyOutboxRow {
    let payload = serde_json::json!({
        "bill_no": bill_no,
        "message": message,
    });
    NotifyOutboxRow {
        id: new_id(),
        created_at: Local::now().to_rfc3339(),
        channel: "whatsapp_or_sms".into(),
        to_addr: to_phone.trim().into(),
        template_key: "order_alert".into(),
        payload_json: payload.to_string(),
        status: "queued".into(),
        last_error: String::new(),
    }
}

/// One-tap WhatsApp share: URL for the device browser / app (Net optional).
pub fn whatsapp_share_url(bill_text: &str) -> String {
    let mut enc = String::new();
    for b in bill_text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => enc.push(b as char),
            b' ' => enc.push_str("%20"),
            _ => enc.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://wa.me/?text={enc}")
}

/// How many SMS a text goes as. A text all in the GSM alphabet (plain Latin
/// letters, digits, common signs) fits 160 in one SMS, 153 in each part of
/// a longer one; anything else (Hindi, Gujarati, ₹, emoji…) sends the whole
/// text as UCS-2: 70 in one, 67 in each part. `^{}[]~|€\` take two places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmsCount {
    /// SMS one bill uses (a long one is sent, and may be charged, as several).
    pub parts: usize,
    /// Places the text takes (UTF-16 units for UCS-2).
    pub used: usize,
    /// Places one SMS holds for this text (160 or 70).
    pub per_sms: usize,
}

const GSM_BASIC: &str = "@£$¥èéùìòÇ\nØø\rÅåΔ_ΦΓΛΩΠΨΣΘΞÆæßÉ !\"#¤%&'()*+,-./0123456789:;<=>?¡ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÑÜ§¿abcdefghijklmnopqrstuvwxyzäöñüà";
const GSM_EXTENDED: &str = "^{}\\[~]|€\x0C";

pub fn sms_count(text: &str) -> SmsCount {
    let gsm: Option<usize> = text.chars().try_fold(0usize, |n, c| {
        if GSM_BASIC.contains(c) {
            Some(n + 1)
        } else if GSM_EXTENDED.contains(c) {
            Some(n + 2)
        } else {
            None
        }
    });
    let (used, one, part) = match gsm {
        Some(n) => (n, 160, 153),
        None => (text.encode_utf16().count(), 70, 67),
    };
    let parts = if used == 0 {
        0
    } else if used <= one {
        1
    } else {
        used.div_ceil(part)
    };
    SmsCount { parts, used, per_sms: one }
}

/// Queue SMS bill text for a later Android SIM drain (never requires Net now).
pub fn queue_sms_bill(to_phone: &str, bill_text: &str) -> NotifyOutboxRow {
    queue_sms_message(to_phone, bill_text, "e_bill")
}

/// Queue a free-text SMS (CRM campaign / birthday wish).
pub fn queue_sms_message(to_phone: &str, message: &str, template_key: &str) -> NotifyOutboxRow {
    let payload = serde_json::json!({
        "message": message,
        "intent": "sms_send",
    });
    NotifyOutboxRow {
        id: new_id(),
        created_at: Local::now().to_rfc3339(),
        channel: "sms".into(),
        to_addr: to_phone.trim().into(),
        template_key: template_key.into(),
        payload_json: payload.to_string(),
        status: "queued".into(),
        last_error: String::new(),
    }
}

/// Queue a WhatsApp intent (device can open `wa.me` when Net is up).
pub fn queue_whatsapp_message(to_phone: &str, message: &str, template_key: &str) -> NotifyOutboxRow {
    let payload = serde_json::json!({
        "message": message,
        "intent": "whatsapp_send",
        "whatsapp_url": whatsapp_share_url(message),
    });
    NotifyOutboxRow {
        id: new_id(),
        created_at: Local::now().to_rfc3339(),
        channel: "whatsapp".into(),
        to_addr: to_phone.trim().into(),
        template_key: template_key.into(),
        payload_json: payload.to_string(),
        status: "queued".into(),
        last_error: String::new(),
    }
}

/// Stub drain: marks queued rows as written to a local intent file path note
/// without calling the network. Safe offline.
pub fn drain_stub_mark_intent(row: &NotifyOutboxRow) -> NotifyOutboxRow {
    let mut out = row.clone();
    out.status = "intent_written".into();
    out.last_error = String::new();
    out.payload_json = serde_json::json!({
        "original": serde_json::from_str::<serde_json::Value>(&row.payload_json).unwrap_or_default(),
        "drain": "local_stub",
        "whatsapp_url": serde_json::from_str::<serde_json::Value>(&row.payload_json)
            .ok()
            .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(whatsapp_share_url))
            .unwrap_or_default(),
    })
    .to_string();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_alert_queues_payload() {
        let row = draft_order_alert(" 9999999999 ", "INV-MAIN-000001", "Your order is ready");
        assert_eq!(row.status, "queued");
        assert_eq!(row.to_addr, "9999999999");
        assert!(row.payload_json.contains("INV-MAIN-000001"));
    }

    #[test]
    fn sms_and_whatsapp_share_helpers() {
        let sms = queue_sms_bill("98", "Bill 1");
        assert_eq!(sms.channel, "sms");
        let url = whatsapp_share_url("Hello");
        assert!(url.starts_with("https://wa.me/?text="));
        let drained = drain_stub_mark_intent(&sms);
        assert_eq!(drained.status, "intent_written");
    }

    /// One SMS holds 160 plain letters but only 70 in Hindi, or once a ₹
    /// is in the text; a longer text goes as several.
    #[test]
    fn sms_count_knows_the_two_alphabets() {
        assert_eq!(sms_count(""), SmsCount { parts: 0, used: 0, per_sms: 160 });
        assert_eq!(sms_count(&"a".repeat(160)).parts, 1);
        assert_eq!(sms_count(&"a".repeat(161)).parts, 2);
        assert_eq!(sms_count(&"a".repeat(306)).parts, 2);
        assert_eq!(sms_count(&"a".repeat(307)).parts, 3);
        assert_eq!(sms_count("Total Rs 540 [ok]").used, 19, "[ and ] take two places");
        let rupee = sms_count("Total ₹540");
        assert_eq!((rupee.parts, rupee.used, rupee.per_sms), (1, 10, 70));
        assert_eq!(sms_count(&"क".repeat(70)).parts, 1);
        assert_eq!(sms_count(&"क".repeat(71)).parts, 2);
        assert_eq!(sms_count(&"ગ".repeat(135)).parts, 3);
    }
}
