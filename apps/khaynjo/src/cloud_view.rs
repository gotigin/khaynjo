//! View a shop on demand from another device (owner plan 2026-12-21,
//! step 10). The owner signs in on any device and looks at a shop without
//! making it a Server here and without pulling its whole copy: the cloud
//! works out what one screen shows (`services/khaynjo-cloud/src/view.rs`)
//! and sends only that.
//!
//! This module reads those answers and puts them into lines in the person's
//! language. Names, notes and reasons the shop typed are shown as typed.
//! Nothing here writes: not to the cloud, not to this device.

use chrono::{DateTime, Local, NaiveDate, TimeZone};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

use crate::cloud_api;
use crate::cloud_auth::AuthSession;
use crate::domain::format_qty_display;
use crate::locale::format_money_ex;

/// While a screen is on its way (the busy line of the view).
pub const MSG_READING: &str = "Reading from the cloud…";
/// Its key, for the words in the person's language.
pub const MSG_READING_KEY: &str = "msg_view_reading";
/// A typed day that does not read as one.
pub const MSG_BAD_DAY: &str = "Enter the date as YYYY-MM-DD.";

/// Bills the cloud lists for one day (newest first).
pub const MAX_BILLS: usize = 200;

/// The shop's settings a screen needs.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViewShop {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub settings: HashMap<String, String>,
}

impl ViewShop {
    fn setting(&self, key: &str) -> &str {
        self.settings.get(key).map(String::as_str).unwrap_or("")
    }

    /// Money as the shop shows it (its currency and separators).
    pub fn money(&self, minor: i64) -> String {
        let currency = match self.setting("currency") {
            "" => "INR",
            c => c,
        };
        let decimal = match self.setting("decimal_sep") {
            "" => ".",
            d => d,
        };
        let thousands = match self.settings.get("thousands_sep") {
            Some(t) => t.as_str(),
            None => ",",
        };
        format_money_ex(minor, currency, decimal, thousands)
    }

    /// The shop's own name: its business name, else the name its cloud copy has.
    pub fn title(&self) -> String {
        let org = self.setting("org_name").trim();
        if !org.is_empty() {
            return org.to_string();
        }
        self.name.clone().unwrap_or_default()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Count {
    #[serde(default)]
    pub bills: i64,
    #[serde(default)]
    pub total_paise: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MethodTotal {
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub bills: i64,
    #[serde(default)]
    pub total_paise: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TopItem {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub qty_milli: i64,
    #[serde(default)]
    pub total_paise: i64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BillRow {
    pub id: String,
    #[serde(default)]
    pub local_at: String,
    #[serde(default)]
    pub invoice_no: String,
    #[serde(default)]
    pub total_paise: i64,
    #[serde(default)]
    pub pay_method: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub by: String,
}

/// One period's takings (`GET …/sales`).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViewSales {
    #[serde(default)]
    pub bills: i64,
    #[serde(default)]
    pub total_paise: i64,
    #[serde(default)]
    pub tax_paise: i64,
    #[serde(default)]
    pub voided: Count,
    #[serde(default)]
    pub refunded: Count,
    #[serde(default)]
    pub by_method: Vec<MethodTotal>,
    #[serde(default)]
    pub top_items: Vec<TopItem>,
    #[serde(default)]
    pub list: Vec<BillRow>,
    #[serde(default)]
    pub more: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BillChange {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: String,
}

/// One bill as it stands now (`GET …/bills/{id}`).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViewBill {
    #[serde(default)]
    pub sale: Value,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub changes: Vec<BillChange>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViewItem {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub price_paise: i64,
    #[serde(default = "yes")]
    pub available: bool,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub unit: String,
    /// `None`: the item does not count stock.
    #[serde(default)]
    pub on_hand: Option<i64>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ViewItems {
    #[serde(default)]
    pub items: Vec<ViewItem>,
}

fn read<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| e.to_string())
}

fn token(session: &AuthSession) -> Result<String, String> {
    Ok(crate::cloud_auth::ensure_fresh_id_token(session)?.id_token)
}

pub fn fetch_shop(session: &AuthSession, books_id: &str) -> Result<ViewShop, String> {
    read(cloud_api::view_get(&token(session)?, books_id, "shop")?)
}

/// One day's takings and bills: the day as a calendar day here.
pub fn fetch_day(session: &AuthSession, books_id: &str, day: NaiveDate) -> Result<ViewSales, String> {
    let (from, to) = day_range(day);
    read(cloud_api::view_get(&token(session)?, books_id, &format!("sales?from={from}&to={to}"))?)
}

pub fn fetch_bill(session: &AuthSession, books_id: &str, sale_id: &str) -> Result<ViewBill, String> {
    let id: String = sale_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    read(cloud_api::view_get(&token(session)?, books_id, &format!("bills/{id}"))?)
}

pub fn fetch_items(session: &AuthSession, books_id: &str) -> Result<ViewItems, String> {
    read(cloud_api::view_get(&token(session)?, books_id, "items")?)
}

/// A day from midnight to midnight here, as UTC times (no `+` to escape).
pub fn day_range(day: NaiveDate) -> (String, String) {
    let at = |d: NaiveDate| {
        let midnight = d.and_hms_opt(0, 0, 0).unwrap_or_default();
        Local
            .from_local_datetime(&midnight)
            .earliest()
            .map(|t| t.with_timezone(&chrono::Utc))
            .unwrap_or_else(|| midnight.and_utc())
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
    };
    (at(day), at(day.succ_opt().unwrap_or(day)))
}

/// A typed day (`YYYY-MM-DD`), or today when left empty.
pub fn parse_day(typed: &str) -> Option<NaiveDate> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Some(Local::now().date_naive());
    }
    NaiveDate::parse_from_str(typed, "%Y-%m-%d").ok()
}

/// The clock time a bill was made, as the shop's own clock showed it.
fn clock(at: &str) -> String {
    DateTime::parse_from_rfc3339(at.trim())
        .map(|t| t.format("%H:%M").to_string())
        .unwrap_or_default()
}

/// How a payment method reads in the person's language.
fn method_word(method: &str, t: &dyn Fn(&str) -> String) -> String {
    match method {
        "cash" | "upi" | "card" | "bank" | "split" => t(method),
        "credit" => t("pay_credit"),
        other => other.to_string(),
    }
}

fn status_word(status: &str, t: &dyn Fn(&str) -> String) -> Option<String> {
    match status {
        "voided" => Some(t("view_voided_word")),
        "refunded" => Some(t("view_refunded_word")),
        _ => None,
    }
}

/// The day's takings, by payment, and what sold most.
pub fn sales_text(shop: &ViewShop, sales: &ViewSales, t: &dyn Fn(&str) -> String) -> String {
    let mut out = Vec::new();
    out.push(
        t(if sales.bills == 1 { "view_takings_one" } else { "view_takings" })
            .replace("{amount}", &shop.money(sales.total_paise))
            .replace("{n}", &sales.bills.to_string()),
    );
    if sales.tax_paise != 0 {
        out.push(t("view_tax_in").replace("{amount}", &shop.money(sales.tax_paise)));
    }
    if sales.voided.bills > 0 {
        out.push(
            t(if sales.voided.bills == 1 { "view_voided_one" } else { "view_voided" })
                .replace("{n}", &sales.voided.bills.to_string())
                .replace("{amount}", &shop.money(sales.voided.total_paise)),
        );
    }
    if sales.refunded.bills > 0 {
        out.push(
            t(if sales.refunded.bills == 1 { "view_refunded_one" } else { "view_refunded" })
                .replace("{n}", &sales.refunded.bills.to_string())
                .replace("{amount}", &shop.money(sales.refunded.total_paise)),
        );
    }
    if !sales.by_method.is_empty() {
        out.push(String::new());
        out.push(t("view_by_payment"));
        for m in &sales.by_method {
            out.push(format!(
                "{} · {} · {}",
                method_word(&m.method, t),
                m.bills,
                shop.money(m.total_paise)
            ));
        }
    }
    if !sales.top_items.is_empty() {
        out.push(String::new());
        out.push(t("view_sold_most"));
        for item in &sales.top_items {
            out.push(format!(
                "{} {} · {}",
                item.name,
                format_qty_display(item.qty_milli, 0, &item.unit),
                shop.money(item.total_paise)
            ));
        }
    }
    out.push(String::new());
    if sales.list.is_empty() {
        out.push(t("view_no_bills"));
    } else {
        out.push(t("cloud_view_bills_hint"));
        if sales.more {
            out.push(t("view_more_bills").replace("{n}", &MAX_BILLS.to_string()));
        }
    }
    out.join("\n")
}

/// One line per bill for the list: number, time, total, payment, and its
/// state when it no longer counts.
pub fn bill_rows(shop: &ViewShop, sales: &ViewSales, t: &dyn Fn(&str) -> String) -> Vec<String> {
    sales
        .list
        .iter()
        .map(|b| {
            let no = if b.invoice_no.trim().is_empty() {
                b.id.chars().take(8).collect()
            } else {
                b.invoice_no.clone()
            };
            let mut line = format!(
                "{no} · {} · {} · {}",
                clock(&b.local_at),
                shop.money(b.total_paise),
                method_word(&b.pay_method, t)
            );
            if let Some(word) = status_word(&b.status, t) {
                line.push_str(" · ");
                line.push_str(&word);
            }
            line
        })
        .collect()
}

/// One bill: its lines, totals and what happened to it after.
pub fn bill_text(shop: &ViewShop, bill: &ViewBill, t: &dyn Fn(&str) -> String) -> String {
    let s = &bill.sale;
    let text = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let num = |k: &str| s.get(k).and_then(Value::as_i64).unwrap_or(0);
    let mut out = Vec::new();
    let no = text("invoice_no");
    let mut head = if no.trim().is_empty() { text("id").chars().take(8).collect() } else { no };
    let at = text("user_at");
    let at = if at.trim().is_empty() { text("created_at") } else { at };
    if let Ok(when) = DateTime::parse_from_rfc3339(at.trim()) {
        head = format!("{head} · {}", when.format("%Y-%m-%d %H:%M"));
    }
    if let Some(word) = status_word(&bill.status, t) {
        head = format!("{head} · {word}");
    }
    out.push(head);
    let by = text("created_by_name");
    if !by.trim().is_empty() {
        out.push(t("view_by").replace("{name}", &by));
    }
    out.push(String::new());
    for line in s.get("lines").and_then(Value::as_array).into_iter().flatten() {
        let ltext = |k: &str| line.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let lnum = |k: &str| line.get(k).and_then(Value::as_i64).unwrap_or(0);
        let mut row = format!(
            "{} {} · {}",
            ltext("name"),
            format_qty_display(lnum("qty_milli"), lnum("qty"), &ltext("unit_label")),
            shop.money(lnum("line_total_paise"))
        );
        let note = ltext("note");
        if !note.trim().is_empty() {
            row.push_str(&format!(" ({})", note.trim()));
        }
        out.push(row);
    }
    out.push(String::new());
    let tax = num("tax_paise");
    if tax != 0 {
        let label = text("tax_label");
        let label = if label.trim().is_empty() { t("view_tax_word") } else { label };
        out.push(format!("{label}: {}", shop.money(tax)));
    }
    out.push(format!("{}: {}", t("total"), shop.money(num("total_paise"))));
    out.push(method_word(&text("pay_method"), t));
    if !bill.changes.is_empty() {
        out.push(String::new());
        out.push(t("view_changes"));
        for c in &bill.changes {
            let what = match c.kind.as_str() {
                "amend" => t("view_change_amend"),
                "void" => t("view_voided_word"),
                "refund" => t("view_refunded_word"),
                "undo" => t("view_change_undo"),
                other => other.to_string(),
            };
            let mut row = format!("{} · {what}", clock(&c.at));
            if !c.by.trim().is_empty() {
                row.push_str(&format!(" · {}", c.by.trim()));
            }
            if !c.reason.trim().is_empty() {
                row.push_str(&format!(" · {}", c.reason.trim()));
            }
            out.push(row);
        }
    }
    out.join("\n")
}

/// The menu and items by category, each with its price and stock.
pub fn items_text(shop: &ViewShop, items: &ViewItems, t: &dyn Fn(&str) -> String) -> String {
    if items.items.is_empty() {
        return t("view_no_items");
    }
    let mut out = Vec::new();
    let mut category: Option<&str> = None;
    for item in &items.items {
        if category != Some(item.category.as_str()) {
            if category.is_some() {
                out.push(String::new());
            }
            category = Some(item.category.as_str());
            out.push(if item.category.trim().is_empty() {
                t("view_no_category")
            } else {
                item.category.clone()
            });
        }
        let stock = match item.on_hand {
            Some(qty) => {
                let unit = item.unit.trim();
                let qty = if unit.is_empty() { qty.to_string() } else { format!("{qty} {unit}") };
                format!("{qty} {}", t("in_stock"))
            }
            None => t("not_tracked"),
        };
        let mut row = format!("{} · {} · {stock}", item.name, shop.money(item.price_paise));
        if !item.available {
            row.push_str(&format!(" · {}", t("sold_out")));
        }
        out.push(row);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn words(key: &str) -> String {
        crate::locale::t("en", key)
    }

    fn shop() -> ViewShop {
        serde_json::from_value(json!({ "name": "Cloud name", "settings": { "currency": "INR" } })).unwrap()
    }

    #[test]
    fn a_day_runs_from_midnight_to_midnight_here() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let (from, to) = day_range(day);
        let from = DateTime::parse_from_rfc3339(&from).unwrap();
        let to = DateTime::parse_from_rfc3339(&to).unwrap();
        assert_eq!(from.with_timezone(&Local).date_naive(), day);
        assert_eq!((to - from).num_hours(), 24);
        assert!(!day_range(day).0.contains('+'));
        assert_eq!(parse_day(""), Some(Local::now().date_naive()));
        assert_eq!(parse_day("2026-12-21"), Some(day));
        assert_eq!(parse_day("21/12/2026"), None);
    }

    #[test]
    fn the_day_reads_as_takings_payments_and_best_sellers() {
        let sales: ViewSales = serde_json::from_value(json!({
            "bills": 2, "total_paise": 13000, "tax_paise": 0,
            "voided": { "bills": 1, "total_paise": 2000 },
            "refunded": { "bills": 0, "total_paise": 0 },
            "by_method": [{ "method": "upi", "bills": 1, "total_paise": 9000 },
                          { "method": "credit", "bills": 1, "total_paise": 4000 }],
            "top_items": [{ "name": "Rice", "unit": "kg", "qty_milli": 1500, "total_paise": 9000 }],
            "list": [
                { "id": "c0ffee00-1111", "local_at": "2026-12-21T20:00:00+05:30", "invoice_no": "",
                  "total_paise": 2000, "pay_method": "cash", "status": "voided" },
                { "id": "b", "local_at": "2026-12-21T13:00:00+05:30", "invoice_no": "INV-7",
                  "total_paise": 9000, "pay_method": "upi", "status": "completed" }
            ],
            "more": false
        }))
        .unwrap();
        let text = sales_text(&shop(), &sales, &words);
        assert!(text.contains("₹130.00"), "{text}");
        assert!(text.contains("Rice 1.5 kg · ₹90.00"), "{text}");
        assert!(text.contains("Credit · 1 · ₹40.00"), "{text}");
        let rows = bill_rows(&shop(), &sales, &words);
        assert_eq!(rows[0], "c0ffee00 · 20:00 · ₹20.00 · Cash · Voided");
        assert_eq!(rows[1], "INV-7 · 13:00 · ₹90.00 · UPI");
    }

    #[test]
    fn a_bill_shows_its_lines_and_what_happened_to_it() {
        let bill: ViewBill = serde_json::from_value(json!({
            "sale": { "id": "a", "invoice_no": "INV-1", "user_at": "2026-12-21T09:00:00+05:30",
                      "total_paise": 4000, "tax_paise": 190, "tax_label": "GST", "pay_method": "card",
                      "created_by_name": "Asha",
                      "lines": [{ "name": "Tea", "qty": 2, "line_total_paise": 4000, "note": "less sugar" }] },
            "status": "completed",
            "changes": [{ "kind": "amend", "reason": "one tea less", "by": "Owner", "at": "2026-12-21T09:10:00+05:30" }]
        }))
        .unwrap();
        let text = bill_text(&shop(), &bill, &words);
        assert!(text.starts_with("INV-1 · 2026-12-21 09:00"), "{text}");
        assert!(text.contains("Tea x2 · ₹40.00 (less sugar)"), "{text}");
        assert!(text.contains("GST: ₹1.90"), "{text}");
        assert!(text.contains("09:10 · Changed · Owner · one tea less"), "{text}");
    }

    #[test]
    fn items_go_by_category_with_their_stock() {
        let items: ViewItems = serde_json::from_value(json!({ "items": [
            { "name": "Tea", "price_paise": 2000, "available": true, "category": "Drinks", "unit": "", "on_hand": 7 },
            { "name": "Rice", "price_paise": 6000, "available": false, "category": "", "unit": "kg", "on_hand": null }
        ] }))
        .unwrap();
        let text = items_text(&shop(), &items, &words);
        assert_eq!(
            text,
            "Drinks\nTea · ₹20.00 · 7 in stock\n\nNo category\nRice · ₹60.00 · Not tracked · Unavailable"
        );
        assert_eq!(items_text(&shop(), &ViewItems::default(), &words), words("view_no_items"));
        assert_eq!(shop().title(), "Cloud name");
    }
}
