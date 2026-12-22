//! WhatsApp through Khaynjo Cloud (child of `store`): which customers agreed
//! to WhatsApp, what the shop last heard about its connected number, and the
//! outbox row of each bill sent. Nothing here talks to the network: the
//! cloud calls run on `wa_connect`'s worker.

use super::Store;
use crate::domain::{new_id, StaffMember};
use crate::notify::NotifyOutboxRow;
use crate::wa_connect::{self, BillReady, WaCache};
use chrono::Local;
use rusqlite::params;

/// The shop's [`WaCache`] in its books' meta.
const META_CACHE: &str = "whatsapp_connect";
/// Outbox channel of a bill sent on WhatsApp (the same as before Connect,
/// so a bill sent then still blocks a second send).
pub const CHANNEL: &str = "whatsapp_cloud";
pub const STATUS_SENDING: &str = "Sending";
pub const STATUS_ACCEPTED: &str = "Accepted";
pub const STATUS_FAILED: &str = "Failed";
pub const STATUS_UNKNOWN: &str = "Unknown";

impl Store {
    /// What the shop last heard about its WhatsApp (default: not connected).
    pub fn whatsapp_cache(&self) -> WaCache {
        self.meta_get(META_CACHE)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn set_whatsapp_cache(&self, cache: &WaCache) -> Result<(), String> {
        self.meta_set(
            META_CACHE,
            &serde_json::to_string(cache).map_err(|e| e.to_string())?,
        )
    }

    /// Before Connect, a shop could keep its own Meta token on this device
    /// (sealed beside the books). Connect replaced that: the token and its
    /// settings go, so no Meta token stays on a shop device.
    pub fn drop_old_whatsapp_token(&self) {
        if let Some(dir) = self.path.parent() {
            for file in ["whatsapp_cloud.secret", "whatsapp_cloud.key"] {
                let path = dir.join(file);
                if path.is_file() {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        let _ = self
            .conn
            .execute("DELETE FROM meta WHERE key = 'whatsapp_cloud_public'", []);
    }

    pub fn party_whatsapp_ok(&self, party_id: &str) -> Result<bool, String> {
        let key = format!("whatsapp_ok:{}", party_id.trim());
        Ok(matches!(self.meta_get(&key)?.as_deref(), Some("1")))
    }

    pub fn set_party_whatsapp_ok(
        &self,
        party_id: &str,
        ok: bool,
        actor: &StaffMember,
    ) -> Result<String, String> {
        self.assert_server_writer("WhatsApp consent")?;
        if !actor.is_owner() && !actor.can_access_credit() && !actor.can_access_sell() {
            return Err("Not allowed to change WhatsApp consent".into());
        }
        let id = party_id.trim();
        if id.is_empty() {
            return Err("Pick a party first".into());
        }
        let key = format!("whatsapp_ok:{id}");
        self.meta_set(&key, if ok { "1" } else { "0" })?;
        Ok(if ok {
            "WhatsApp consent recorded".into()
        } else {
            "WhatsApp consent cleared".into()
        })
    }

    /// A bill of this sale to this number that went, may have gone, or is
    /// going now: a second send waits until someone looks.
    fn whatsapp_bill_already(&self, sale_id: &str, to: &str) -> Result<bool, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT status, payload_json FROM notify_outbox
                 WHERE channel = ?1 AND to_addr = ?2
                 ORDER BY created_at DESC LIMIT 40",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![CHANNEL, to], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (status, payload) = row.map_err(|e| e.to_string())?;
            let same_sale = serde_json::from_str::<serde_json::Value>(&payload)
                .ok()
                .and_then(|v| v.get("sale_id").and_then(|s| s.as_str()).map(str::to_string))
                .is_some_and(|s| s == sale_id);
            // `Pending`/`Uploading` were the steps of the old direct send.
            if same_sale
                && matches!(
                    status.as_str(),
                    "Pending" | "Uploading" | STATUS_SENDING | STATUS_ACCEPTED | STATUS_UNKNOWN
                )
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The customer whose WhatsApp number was typed for a bill (at the till
    /// or on the receipt): the party with that number, or a new one. Giving
    /// the number for the bill is the customer's yes to bills on WhatsApp,
    /// recorded when the party has no choice on record; a party that said no
    /// stays no (this bill still goes: they asked for it). Returns the
    /// party's id and the number as WhatsApp takes it. Shop device only.
    pub fn whatsapp_bill_customer(
        &self,
        phone: &str,
        name: &str,
        actor: &StaffMember,
    ) -> Result<(String, String), String> {
        self.assert_server_writer("WhatsApp bill send")?;
        if !may_send_bills(actor) {
            return Err("Not allowed to send WhatsApp bills".into());
        }
        let country = self.meta_get("country_code")?.unwrap_or_default();
        let to = wa_connect::customer_number(phone, &country)
            .ok_or_else(|| "Check the customer's WhatsApp number".to_string())?;
        let known = self
            .list_customers()?
            .into_iter()
            .filter(|c| c.active)
            .find(|c| wa_connect::customer_number(&c.phone, &country).as_deref() == Some(to.as_str()));
        let id = match known {
            Some(c) => c.id,
            None => {
                let name = name.trim();
                let name = if name.is_empty() { phone.trim() } else { name };
                self.add_customer_kind(name, phone.trim(), "")?.id
            }
        };
        let key = format!("whatsapp_ok:{id}");
        if self.meta_get(&key)?.is_none() {
            self.meta_set(&key, "1")?;
        }
        Ok((id, to))
    }

    /// Everything a bill send needs before it leaves this device: the right
    /// person, a customer who agreed, no earlier send of it, the bill as a
    /// PDF, and its outbox row (`Sending`). Shop device only.
    ///
    /// `asked_to`: the number the customer gave for this bill (as
    /// [`Self::whatsapp_bill_customer`] returns it); the bill goes there
    /// whatever the sale's party. Without it, the sale's party must have a
    /// number and have agreed.
    pub fn prepare_whatsapp_bill(
        &self,
        sale_id: &str,
        actor: &StaffMember,
        asked_to: Option<&str>,
    ) -> Result<BillReady, String> {
        self.assert_server_writer("WhatsApp bill send")?;
        if !may_send_bills(actor) {
            return Err("Not allowed to send WhatsApp bills".into());
        }
        if !self.whatsapp_cache().connected {
            return Err("Connect WhatsApp in Settings first".into());
        }
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        let to = match asked_to {
            Some(to) => to.to_string(),
            None => self.sale_party_number(&sale)?,
        };
        if self.whatsapp_bill_already(sale_id, &to)? {
            return Err("This bill was already sent on WhatsApp".into());
        }

        // The words of the bill, as the receipt file has them: no line
        // marks, column directive or picture data (those are for printers).
        let receipt = crate::print_share::strip_kot_style_marks(&self.format_receipt_text(sale_id)?);
        let pdf = crate::receipt_raster::bill_pdf(&receipt);
        let inv = sale.invoice_no.trim();
        let bill_no = if inv.is_empty() {
            sale_id.chars().take(8).collect()
        } else {
            inv.to_string()
        };
        let row = NotifyOutboxRow {
            id: new_id(),
            created_at: Local::now().to_rfc3339(),
            channel: CHANNEL.into(),
            to_addr: to.clone(),
            template_key: "e_bill_pdf".into(),
            payload_json: serde_json::json!({ "sale_id": sale_id, "bill_no": bill_no }).to_string(),
            status: STATUS_SENDING.into(),
            last_error: String::new(),
        };
        self.queue_notify(&row)?;
        Ok(BillReady {
            row_id: row.id,
            to,
            bill_no,
            shop_name: self.venue_title()?,
            pdf_base64: super::ops::base64_encode(&pdf),
        })
    }

    /// The WhatsApp number of the sale's party, when it has one and agreed.
    fn sale_party_number(&self, sale: &crate::domain::Sale) -> Result<String, String> {
        let party_id = sale
            .customer_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "This bill has no customer — type their WhatsApp number".to_string())?;
        let customers = self.list_customers()?;
        let party = customers
            .iter()
            .find(|c| c.id == party_id)
            .ok_or_else(|| "Customer not found".to_string())?;
        if party.phone.trim().is_empty() {
            return Err("Customer has no phone number".into());
        }
        if !self.party_whatsapp_ok(&party_id)? {
            return Err("Customer has not consented to WhatsApp messages".into());
        }
        let country = self.meta_get("country_code")?.unwrap_or_default();
        let to = wa_connect::customer_number(&party.phone, &country)
            .ok_or_else(|| "WhatsApp did not take this bill. Check the customer's number.".to_string())?;
        Ok(to)
    }

    /// The outcome of a bill send on its outbox row (and the audit trail
    /// when WhatsApp took it).
    pub fn finish_whatsapp_bill(
        &self,
        row_id: &str,
        outcome: &wa_connect::BillOutcome,
    ) -> Result<(), String> {
        let (status, error, message_id) = match outcome {
            wa_connect::BillOutcome::Accepted { message_id, .. } => (STATUS_ACCEPTED, String::new(), message_id.as_str()),
            wa_connect::BillOutcome::Unknown => (STATUS_UNKNOWN, String::new(), ""),
            wa_connect::BillOutcome::Failed(f) => (STATUS_FAILED, f.message(), ""),
        };
        let payload: String = self
            .conn
            .query_row(
                "SELECT payload_json FROM notify_outbox WHERE id = ?1",
                params![row_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let mut payload = serde_json::from_str::<serde_json::Value>(&payload).unwrap_or_default();
        if !message_id.is_empty() {
            payload["message_id"] = serde_json::Value::String(message_id.to_string());
        }
        self.conn
            .execute(
                "UPDATE notify_outbox SET status = ?1, last_error = ?2, payload_json = ?3 WHERE id = ?4",
                params![status, error, payload.to_string(), row_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wa_connect::{BillOutcome, Fail};
    use std::path::PathBuf;

    /// A shop in its own folder (the old token files sit beside the books).
    fn shop() -> (Store, PathBuf) {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = crate::test_dirs::run_root().join(format!("khaynjo-wa-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        (Store::open_path(&dir.join("books.sqlite3")).unwrap(), dir)
    }

    #[test]
    fn the_cache_round_trips_and_defaults_to_not_connected() {
        let (store, _dir) = shop();
        assert_eq!(store.whatsapp_cache(), WaCache::default());
        let cache = WaCache {
            connected: true,
            name: "Rani Stores".into(),
            number: "+91 98765 43210".into(),
            template: "PENDING".into(),
            late: false,
        };
        store.set_whatsapp_cache(&cache).unwrap();
        assert_eq!(store.whatsapp_cache(), cache);
        assert!(!cache.template_approved());
    }

    #[test]
    fn the_old_token_files_go() {
        let (store, dir) = shop();
        let secret = dir.join("whatsapp_cloud.secret");
        std::fs::write(&secret, "sealed").unwrap();
        store.meta_set("whatsapp_cloud_public", "{}").unwrap();
        store.drop_old_whatsapp_token();
        assert!(!secret.exists());
        assert_eq!(store.meta_get("whatsapp_cloud_public").unwrap(), None);
    }

    #[test]
    fn a_bill_row_records_how_the_send_ended() {
        let (store, _dir) = shop();
        let row = NotifyOutboxRow {
            id: "row-1".into(),
            created_at: Local::now().to_rfc3339(),
            channel: CHANNEL.into(),
            to_addr: "919876543210".into(),
            template_key: "e_bill_pdf".into(),
            payload_json: r#"{"sale_id":"s1","bill_no":"B-1"}"#.into(),
            status: STATUS_SENDING.into(),
            last_error: String::new(),
        };
        store.queue_notify(&row).unwrap();
        // While it is going, and once it went, the same bill is not sent again.
        assert!(store.whatsapp_bill_already("s1", "919876543210").unwrap());
        assert!(!store.whatsapp_bill_already("s2", "919876543210").unwrap());
        store
            .finish_whatsapp_bill(
                "row-1",
                &BillOutcome::Accepted {
                    message_id: "wamid.1".into(),
                    repeat: false,
                },
            )
            .unwrap();
        assert!(store.whatsapp_bill_already("s1", "919876543210").unwrap());
        // A refusal frees it for another try.
        store
            .finish_whatsapp_bill("row-1", &BillOutcome::Failed(Fail::Refused))
            .unwrap();
        assert!(!store.whatsapp_bill_already("s1", "919876543210").unwrap());
        let (status, err, payload): (String, String, String) = store
            .conn
            .query_row(
                "SELECT status, last_error, payload_json FROM notify_outbox WHERE id = 'row-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(status, STATUS_FAILED);
        assert!(err.contains("customer's number"));
        assert!(payload.contains("wamid.1") && payload.contains("\"sale_id\":\"s1\""));
    }
}

/// Who may send bills on WhatsApp: whoever can sell, see sales or settings.
fn may_send_bills(actor: &StaffMember) -> bool {
    actor.is_owner() || actor.can_access_sales() || actor.can_access_sell() || actor.can_access_settings()
}
