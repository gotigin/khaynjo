//! The bill sent as an SMS from the counter (child of `store`), through the
//! shop's own gateway phone and SIM (`sms_gateway`). An SMS carries only
//! text, so its format is a short message the owner writes with ready-made
//! fields ({shop}, {bill_no}, {total}, {date}); no dish list (user,
//! 2026-12-24). The owner's own text is never translated; the ready-made
//! one is, into the shop's language.
//!
//! Each till ticks SMS for itself (off until ticked; the last choice
//! stays). A bill SMS waits in the outbox like any other: a gateway that is
//! off or away never holds up the payment.

use super::Store;
use crate::domain::Money;
use crate::notify::{self, NotifyOutboxRow};

/// The shop's own bill SMS text. Empty or missing: the ready-made text in
/// the shop's language.
pub const META_SMS_TEXT: &str = "sms_bill_text";
/// This device's till: send bills as SMS ("1") or not ("0"). Never leaves
/// the device. Missing: off — no till sent bill SMS before.
const META_TILL_SMS: &str = "till_sms_bill";
/// The longest bill SMS text the owner may keep (characters).
pub const SMS_TEXT_MAX: usize = 480;
/// The ready-made fields, as typed in the text.
pub const SMS_FIELDS: [&str; 4] = ["{shop}", "{bill_no}", "{total}", "{date}"];
/// Outbox template of a bill SMS.
pub const SMS_BILL_TEMPLATE: &str = "e_bill_sms";

/// What became of a bill SMS the till asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmsBillOutcome {
    /// Waiting for the gateway phone (it goes as soon as the phone answers).
    Queued,
    /// The bill has no customer number.
    NoNumber,
    /// No gateway phone is paired with this shop.
    NoGateway,
}

/// The values a bill SMS fills in.
pub struct SmsBillValues<'a> {
    pub shop: &'a str,
    pub bill_no: &'a str,
    pub total: &'a str,
    pub date: &'a str,
}

/// The total as the bill SMS shows it. The ready-made text writes the
/// rupee as "Rs.": the ₹ sign alone makes an SMS Unicode, and a bill then
/// takes two SMS instead of one (owner, 2026-12-24). An owner's own text
/// keeps the total as the shop writes money.
pub fn sms_total(total: &str, ready_made: bool) -> String {
    if ready_made {
        total.replace('₹', "Rs.")
    } else {
        total.to_string()
    }
}

/// `text` with its fields filled in, spaces tidied.
pub fn fill_sms_text(text: &str, v: &SmsBillValues) -> String {
    let filled = text
        .replace("{shop}", v.shop)
        .replace("{bill_no}", v.bill_no)
        .replace("{total}", v.total)
        .replace("{date}", v.date);
    filled.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Store {
    /// The shop's own bill SMS text ("" when it uses the ready-made one).
    pub fn sms_bill_text_own(&self) -> String {
        self.meta_get(META_SMS_TEXT).ok().flatten().unwrap_or_default().trim().to_string()
    }

    /// The text a bill SMS is made from: the shop's own, or the ready-made
    /// one in the shop's language.
    pub fn sms_bill_text(&self) -> String {
        let own = self.sms_bill_text_own();
        if !own.is_empty() {
            return own;
        }
        self.sms_bill_ready_made()
    }

    /// The ready-made bill SMS text, in the shop's language.
    pub fn sms_bill_ready_made(&self) -> String {
        let lang = self.locale_settings().map(|l| l.language).unwrap_or_else(|_| "en".into());
        crate::locale::t(&lang, "sms_bill_default")
    }

    /// Save the shop's bill SMS text ("" goes back to the ready-made one).
    /// Shop device only.
    pub fn set_sms_bill_text(&self, text: &str) -> Result<(), String> {
        self.assert_server_writer("Change the bill format")?;
        // A text longer than a few SMS is kept to its first characters.
        let text: String = text.trim().chars().take(SMS_TEXT_MAX).collect();
        // Empty, not deleted: the cloud and counter devices carry a value.
        self.meta_set(META_SMS_TEXT, &text)
    }

    /// This till sends bills as SMS (its last choice; off until ticked).
    pub fn till_sms_bill(&self) -> bool {
        matches!(self.meta_get(META_TILL_SMS).ok().flatten().as_deref(), Some("1"))
    }

    /// Keep this till's SMS choice for the next bills. Any device.
    pub fn set_till_sms_bill(&self, on: bool) -> Result<(), String> {
        self.meta_set(META_TILL_SMS, if on { "1" } else { "0" })
    }

    /// Bills can go as SMS from this shop: a gateway phone is paired with
    /// the shop device (a counter device hears it from there).
    pub fn sms_bills_on(&self) -> bool {
        if self.is_client_device().unwrap_or(false) {
            matches!(self.meta_get("sms_bills").ok().flatten().as_deref(), Some("1"))
        } else {
            crate::sms_gateway::load_pair(&self.path).is_some()
        }
    }

    /// This sale's bill SMS, filled in.
    pub fn sms_bill_message(&self, sale_id: &str) -> Result<String, String> {
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        let fiscal = self.fiscal_settings()?;
        let currency = self.locale_settings()?.currency;
        let total = Money(sale.total_paise).format_localized(&currency, &fiscal);
        let bill_no = if sale.invoice_no.trim().is_empty() {
            sale.id.chars().take(8).collect()
        } else {
            sale.invoice_no.trim().to_string()
        };
        let total = sms_total(&total, self.sms_bill_text_own().is_empty());
        let shop = self.venue_title()?;
        let date = fiscal.format_date(&sale.created_at);
        Ok(fill_sms_text(
            &self.sms_bill_text(),
            &SmsBillValues { shop: &shop, bill_no: &bill_no, total: &total, date: &date },
        ))
    }

    /// After a sale the till ticked SMS for: the bill text waits for the
    /// gateway phone, to the customer's number. Never fails the sale: a
    /// phone that is off or away sends it when it answers. Shop device only.
    pub fn sms_bill_after_sale(&self, sale_id: &str) -> Result<SmsBillOutcome, String> {
        // A counter device's own books are never drained: its bills' SMS
        // are queued by the shop device (`net`).
        if self.is_client_device()? || crate::sms_gateway::load_pair(&self.path).is_none() {
            return Ok(SmsBillOutcome::NoGateway);
        }
        let sale = self
            .get_sale(sale_id)?
            .ok_or_else(|| "Sale not found".to_string())?;
        let phone = sale
            .customer_id
            .as_deref()
            .and_then(|id| self.list_customers().ok()?.into_iter().find(|c| c.id == id))
            .map(|c| c.phone.trim().to_string())
            .unwrap_or_default();
        if phone.is_empty() {
            return Ok(SmsBillOutcome::NoNumber);
        }
        let row: NotifyOutboxRow =
            notify::queue_sms_message(&phone, &self.sms_bill_message(sale_id)?, SMS_BILL_TEMPLATE);
        if !self.sms_already_waiting(&row.to_addr, &row.payload_json) {
            self.queue_notify(&row)?;
        }
        crate::sms_gateway::poke(&self.path);
        Ok(SmsBillOutcome::Queued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Cart, PayMethod, Product, StaffMember};
    use crate::domain::new_id;

    fn shop() -> (Store, std::path::PathBuf) {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = crate::test_dirs::run_root().join(format!("khaynjo-smsbill-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open_path(&dir.join("books.sqlite3")).unwrap();
        store.apply_entity_template("khaynjo_restaurant").unwrap();
        (store, dir)
    }

    fn owner(store: &Store) -> StaffMember {
        store.list_staff().unwrap().into_iter().next().unwrap()
    }

    fn sale(store: &Store, customer: Option<&str>) -> String {
        let dish = Product::new_basic(new_id(), "Thali", Money::from_rupees(540));
        store.upsert_product(&dish).unwrap();
        let mut cart = Cart::default();
        cart.add_or_bump(&dish);
        let draft = cart.to_sale_draft().unwrap();
        store
            .finalize_sale(&draft, PayMethod::Cash, None, customer, &owner(store))
            .unwrap()
            .id
    }

    fn waiting_sms(store: &Store) -> Vec<NotifyOutboxRow> {
        store.list_sms_work(crate::sms_gateway::unix_now()).unwrap()
    }

    /// The ready-made text fills the shop, bill number, total and date;
    /// the owner's own text replaces it word for word.
    #[test]
    fn the_bill_sms_is_the_shops_text_with_its_fields_filled() {
        let (store, _dir) = shop();
        store.set_venue_title("Rajdhani").unwrap();
        let id = sale(&store, None);
        let sms = store.sms_bill_message(&id).unwrap();
        assert!(sms.contains("Rajdhani"), "{sms}");
        assert!(sms.contains("540"), "{sms}");
        assert!(!sms.contains('{'), "{sms}");
        store.set_sms_bill_text("धन्यवाद {shop} — बिल {bill_no}, कुल {total}").unwrap();
        let sms = store.sms_bill_message(&id).unwrap();
        assert!(sms.starts_with("धन्यवाद Rajdhani — बिल "), "{sms}");
        assert!(sms.ends_with("540.00"), "{sms}");
        store.set_sms_bill_text("").unwrap();
        assert_eq!(store.sms_bill_text_own(), "");
        store.set_sms_bill_text(&"x".repeat(SMS_TEXT_MAX + 9)).unwrap();
        assert_eq!(store.sms_bill_text_own().chars().count(), SMS_TEXT_MAX);
    }

    /// The ready-made text writes rupees as "Rs.", so an English bill with a
    /// long shop name and a big total is still one SMS; an owner's own text
    /// keeps "₹", and a text in its own script honestly counts more.
    #[test]
    fn the_ready_made_bill_sms_fits_one_sms_in_rupees() {
        let (store, _dir) = shop();
        store
            .set_locale_settings(&crate::locale::LocaleSettings { language: "en".into(), currency: "INR".into() })
            .unwrap();
        store.set_venue_title("Shree Krishna Pure Veg Restaurant & Sweets").unwrap();
        let id = sale(&store, None);
        let sms = store.sms_bill_message(&id).unwrap();
        assert!(sms.contains("Rs.") && !sms.contains('₹'), "{sms}");
        assert_eq!(crate::notify::sms_count(&sms).parts, 1, "{sms}");
        store.set_sms_bill_text("Bill {bill_no}: {total}").unwrap();
        assert!(store.sms_bill_message(&id).unwrap().contains('₹'), "the owner's text is left alone");
        assert_eq!(sms_total("₹1,23,456.00", true), "Rs.1,23,456.00");
        store.set_sms_bill_text("").unwrap();
        store
            .set_locale_settings(&crate::locale::LocaleSettings { language: "hi".into(), currency: "INR".into() })
            .unwrap();
        let hindi = store.sms_bill_message(&id).unwrap();
        assert!(crate::notify::sms_count(&hindi).per_sms == 70, "Hindi stays Unicode: {hindi}");
    }

    /// Ticked at a till: the SMS waits for the gateway phone, to the
    /// customer's number; with no number or no phone paired, nothing waits
    /// and the sale stands.
    #[test]
    fn a_ticked_bill_waits_for_the_gateway_phone() {
        let (store, dir) = shop();
        let party = store.add_customer_kind("Ravi", "98765 43210", "Customer").unwrap();
        let id = sale(&store, Some(&party.id));
        assert_eq!(store.sms_bill_after_sale(&id).unwrap(), SmsBillOutcome::NoGateway);
        assert!(waiting_sms(&store).is_empty());
        crate::sms_gateway::save_pair(
            &dir.join("books.sqlite3"),
            &crate::sms_gateway::GatewayPair { base_url: "http://192.168.1.9:8080".into(), token: "t".into() },
        )
        .unwrap();
        assert!(store.sms_bills_on());
        assert_eq!(store.sms_bill_after_sale(&id).unwrap(), SmsBillOutcome::Queued);
        assert_eq!(store.sms_bill_after_sale(&id).unwrap(), SmsBillOutcome::Queued);
        let rows = waiting_sms(&store);
        assert_eq!(rows.len(), 1, "a second ask adds nothing");
        assert_eq!(rows[0].to_addr, "98765 43210");
        assert_eq!(rows[0].template_key, SMS_BILL_TEMPLATE);
        let walk_in = sale(&store, None);
        assert_eq!(store.sms_bill_after_sale(&walk_in).unwrap(), SmsBillOutcome::NoNumber);
    }

    #[test]
    fn the_till_sms_tick_is_off_until_ticked_and_kept() {
        let (store, dir) = shop();
        assert!(!store.till_sms_bill());
        store.set_till_sms_bill(true).unwrap();
        drop(store);
        let store = Store::open_path(&dir.join("books.sqlite3")).unwrap();
        assert!(store.till_sms_bill());
    }
}
