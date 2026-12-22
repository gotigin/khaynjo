//! WhatsApp through Khaynjo Cloud (child of `store`): which customers agreed
//! to WhatsApp, what the shop last heard about its connected number, and the
//! outbox row of each bill sent. Nothing here talks to the network: the
//! cloud calls run on `wa_connect`'s worker.

use super::Store;
use crate::domain::{new_id, StaffMember};
use crate::notify::NotifyOutboxRow;
use crate::wa_connect::{self, BillReady, WaCache};
use chrono::Local;
use rusqlite::{params, OptionalExtension};

/// The shop's [`WaCache`] in its books' meta.
const META_CACHE: &str = "whatsapp_connect";
/// Meta key prefix of a bill waiting to go on WhatsApp (value: when queued).
const WA_BILL_DUE: &str = "wa_bill_due:";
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

    /// Bills can go on WhatsApp from this shop: its number is connected
    /// (shop device), or the shop device says so (a counter device).
    pub fn whatsapp_bills_on(&self) -> bool {
        if self.is_client_device().unwrap_or(false) {
            matches!(self.meta_get("whatsapp_bills").ok().flatten().as_deref(), Some("1"))
        } else {
            self.whatsapp_cache().connected
        }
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

    /// The party's answer on record: yes, no, or never asked. A counter
    /// device knows only the noes (the shop device keeps the answers).
    pub fn party_whatsapp_choice(&self, party_id: &str) -> Result<Option<bool>, String> {
        let id = party_id.trim();
        if self.is_client_device()? {
            let noes = self.meta_get("whatsapp_no_parties")?.unwrap_or_default();
            return Ok(noes.split(',').any(|p| p == id).then_some(false));
        }
        Ok(self.meta_get(&format!("whatsapp_ok:{id}"))?.map(|v| v == "1"))
    }

    /// Parties who said no to WhatsApp messages (shop device's records).
    pub fn whatsapp_no_parties(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT key FROM meta WHERE key LIKE 'whatsapp_ok:%' AND value = '0' ORDER BY key")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for key in rows {
            let key = key.map_err(|e| e.to_string())?;
            if let Some(id) = key.strip_prefix("whatsapp_ok:") {
                out.push(id.to_string());
            }
        }
        Ok(out)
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

    /// The till chose to send this bill on WhatsApp: the shop device sends
    /// it as soon as WhatsApp is free (one bill at a time), whichever
    /// counter device took the payment. Shop device only.
    pub fn queue_whatsapp_bill(&self, sale_id: &str) -> Result<(), String> {
        self.assert_server_writer("WhatsApp bill send")?;
        let id = sale_id.trim();
        if id.is_empty() {
            return Err("Sale not found".into());
        }
        self.meta_set(&format!("{WA_BILL_DUE}{id}"), &Local::now().to_rfc3339())
    }

    /// The oldest bill waiting to go on WhatsApp, taken off the list.
    pub fn take_due_whatsapp_bill(&self) -> Result<Option<String>, String> {
        let key: Option<String> = self
            .conn
            .query_row(
                "SELECT key FROM meta WHERE key LIKE ?1 ORDER BY value, key LIMIT 1",
                params![format!("{WA_BILL_DUE}%")],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(key) = key else {
            return Ok(None);
        };
        self.conn
            .execute("DELETE FROM meta WHERE key = ?1", params![key])
            .map_err(|e| e.to_string())?;
        Ok(key.strip_prefix(WA_BILL_DUE).map(str::to_string))
    }

    /// After a sale with a customer the till chose to send the bill to:
    /// giving the number for this bill is a yes when nothing is on record;
    /// a customer's earlier "no" stays and nothing is sent. Returns whether
    /// the bill was queued.
    pub fn whatsapp_bill_after_sale(&self, sale_id: &str, party_id: &str) -> Result<bool, String> {
        let party = party_id.trim();
        if party.is_empty() || !self.whatsapp_cache().connected {
            return Ok(false);
        }
        let has_phone = self
            .list_customers()?
            .iter()
            .any(|c| c.id == party && !c.phone.trim().is_empty());
        if !has_phone {
            return Ok(false);
        }
        match self.party_whatsapp_choice(party)? {
            Some(false) => return Ok(false),
            Some(true) => {}
            None => self.meta_set(&format!("whatsapp_ok:{party}"), "1")?,
        }
        self.queue_whatsapp_bill(sale_id)?;
        Ok(true)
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

    /// Everything a bill send needs before it leaves this device: the right
    /// person, a customer who agreed, no earlier send of it, the bill as a
    /// PDF, and its outbox row (`Sending`). Shop device only.
    pub fn prepare_whatsapp_bill(
        &self,
        sale_id: &str,
        actor: &StaffMember,
    ) -> Result<BillReady, String> {
        self.assert_server_writer("WhatsApp bill send")?;
        if !actor.is_owner()
            && !actor.can_access_sales()
            && !actor.can_access_sell()
            && !actor.can_access_settings()
        {
            return Err("Not allowed to send WhatsApp bills".into());
        }
        self.prepare_due_whatsapp_bill(sale_id)
    }

    /// [`Self::prepare_whatsapp_bill`] for a bill the till queued when it
    /// took the payment (the person's rights were checked then).
    pub fn prepare_due_whatsapp_bill(&self, sale_id: &str) -> Result<BillReady, String> {
        self.assert_server_writer("WhatsApp bill send")?;
        if !self.whatsapp_cache().connected {
            return Err("Connect WhatsApp in Settings first".into());
        }
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        let party_id = sale
            .customer_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "This bill has no customer — pick a party with phone and consent".to_string())?;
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
        if self.whatsapp_bill_already(sale_id, &to)? {
            return Err("This bill was already sent on WhatsApp".into());
        }

        // The shop's own bill (Settings → Bill format, or the default one),
        // drawn as its preview and Bill printer draw it, on A4 pages.
        let fmt = crate::print_share::bill_pdf_format(&self.bill_slip_format().unwrap_or_default());
        let receipt = self.format_receipt_text_as(sale_id, &fmt)?;
        let base = crate::print_share::printers().format_for(crate::print_share::RouteKey::Bill);
        let pdf = crate::print_share::bill_pdf(&receipt, &fmt, &base);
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
