//! The bill's customer on the Order till (child of `store`). Optional on
//! every bill: the counter types a phone, a name, or both, and gets the
//! saved customer it means or a new one, without going to Parties.

use super::Store;
use crate::domain::Customer;

/// The digits of a phone as typed ("+91 98765-43210" → "919876543210").
pub fn phone_digits(phone: &str) -> String {
    phone.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Whether two phones are the same number: the same last 10 digits (or all
/// of them, when shorter), so "+91 98765 43210" and "098765 43210" match.
fn same_phone(a: &str, b: &str) -> bool {
    let (a, b) = (phone_digits(a), phone_digits(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let tail = |s: &str| s[s.len().saturating_sub(10)..].to_string();
    tail(&a) == tail(&b)
}

impl Store {
    /// A saved party by this name that can be a bill's customer (customer,
    /// both, or never given a role), never a supplier-only one.
    pub fn find_bill_customer_by_name(&self, name: &str) -> Result<Option<Customer>, String> {
        let name = name.trim();
        if name.is_empty() {
            return Ok(None);
        }
        Ok(self
            .list_customers()?
            .into_iter()
            .find(|c| c.active && c.can_be_customer() && c.name.trim().eq_ignore_ascii_case(name)))
    }

    /// The bill's credit customer by name: that customer, or a new one.
    pub fn find_or_create_bill_customer(&self, name: &str) -> Result<Customer, String> {
        if let Some(c) = self.find_bill_customer_by_name(name)? {
            return Ok(c);
        }
        let name = name.trim();
        if name.is_empty() {
            return Err("Customer name required".into());
        }
        self.add_customer(name, "")
    }

    /// A saved customer whose phone is this number.
    pub fn find_customer_by_phone(&self, phone: &str) -> Result<Option<Customer>, String> {
        if phone_digits(phone).is_empty() {
            return Ok(None);
        }
        Ok(self
            .list_customers()?
            .into_iter()
            .find(|c| same_phone(&c.phone, phone)))
    }

    /// The customer for this bill from what the till typed:
    /// - a phone a saved customer has: that customer;
    /// - else a name a saved customer has: that customer, given the phone
    ///   when it had none (a different phone is a different person);
    /// - else a new customer with the name (or the phone, as its name).
    pub fn till_customer(&self, name: &str, phone: &str) -> Result<Customer, String> {
        let (name, phone) = (name.trim(), phone.trim());
        let digits = phone_digits(phone);
        if name.is_empty() && digits.is_empty() {
            return Err("Customer name required".into());
        }
        if let Some(c) = self.find_customer_by_phone(phone)? {
            return Ok(c);
        }
        // By name only someone who can be a bill's customer: a supplier with
        // this name is someone else (a walk-in gets their own record).
        if let Some(c) = self.find_bill_customer_by_name(name)? {
            if digits.is_empty() {
                return Ok(c);
            }
            if c.phone.trim().is_empty() {
                self.update_customer(&c.id, &c.name, phone)?;
                return Ok(Customer {
                    phone: phone.to_string(),
                    ..c
                });
            }
        }
        let shown = if name.is_empty() { phone } else { name };
        self.add_customer(shown, phone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop() -> Store {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = crate::test_dirs::run_root().join(format!("khaynjo-till-cust-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        Store::open_path(&dir.join("books.sqlite3")).unwrap()
    }

    /// A walk-in with a supplier's name is someone else; the supplier is
    /// only found by their own number (and the till then refuses them).
    #[test]
    fn a_supplier_is_never_taken_for_a_walk_in_of_the_same_name() {
        let store = shop();
        let s = store.add_customer_kind("Mehta Traders", "+91 99999 00000", "Supplier").unwrap();
        let walk_in = store.till_customer("Mehta Traders", "").unwrap();
        assert_ne!(walk_in.id, s.id);
        assert!(walk_in.can_be_customer());
        // The supplier's phone untouched by a walk-in's number.
        let other = store.till_customer("mehta traders", "98888 77777").unwrap();
        assert_ne!(other.id, s.id);
        assert_eq!(store.get_customer(&s.id).unwrap().unwrap().phone, "+91 99999 00000");
        // Their own number finds the supplier (the till says to mark them Both).
        assert_eq!(store.till_customer("", "9999900000").unwrap().id, s.id);
        assert_ne!(store.find_or_create_bill_customer("Mehta Traders").unwrap().id, s.id);
    }

    #[test]
    fn phones_match_on_their_last_ten_digits() {
        assert!(same_phone("+91 98765 43210", "098765-43210"));
        assert!(same_phone("9876543210", "+91 9876543210"));
        assert!(!same_phone("9876543210", "9876543211"));
        assert!(!same_phone("", "9876543210"));
    }

    #[test]
    fn the_till_finds_or_adds_the_customer_it_means() {
        let store = shop();
        // Neither: refused.
        assert!(store.till_customer(" ", " ").is_err());

        // A phone alone: a new customer named by the phone.
        let a = store.till_customer("", "+91 98765 43210").unwrap();
        assert_eq!((a.name.as_str(), a.phone.as_str()), ("+91 98765 43210", "+91 98765 43210"));
        // The same number typed another way: the same customer.
        let again = store.till_customer("Someone", "98765-43210").unwrap();
        assert_eq!(again.id, a.id);

        // A name alone: new, then found again by name.
        let r = store.till_customer("Ravi", "").unwrap();
        assert!(r.phone.is_empty());
        assert_eq!(store.till_customer("ravi", "").unwrap().id, r.id);
        // Its phone, given later, is kept on it.
        let r2 = store.till_customer("Ravi", "91234 56789").unwrap();
        assert_eq!((r2.id.as_str(), r2.phone.as_str()), (r.id.as_str(), "91234 56789"));
        assert_eq!(store.get_customer(&r.id).unwrap().unwrap().phone, "91234 56789");
        // The same name with another phone is another person.
        let other = store.till_customer("Ravi", "90000 11111").unwrap();
        assert_ne!(other.id, r.id);
        assert_eq!(store.find_customer_by_phone("9000011111").unwrap().unwrap().id, other.id);
    }
}
