//! Product confirmation email (Khaynjo only — not a shared Kumkaj mailer).
//! Hierarchy on the mail: Company → Brand (Kumkaj) → Product → Plan.
//! Best-effort: failures are logged; billing activation must not roll back on mail errors.
//!
//! Transport:
//!   MAIL_SMTP_URL set (local/LAN) → SMTP (Mailpit)
//!   otherwise, release build (production image) → Amazon SES (AWS)
//!   otherwise, development build → nothing is sent (dev never reaches production mail)

use aws_config::BehaviorVersion;
use aws_sdk_sesv2::types::{Body, Content, Destination, EmailContent, Message as SesMessage};
use aws_sdk_sesv2::Client as SesClient;
use lettre::message::Mailbox;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Debug, Clone)]
pub struct MailConfig {
    pub enabled: bool,
    pub from: String,
    pub company_name: String,
    pub brand_name: String,
    pub product_name: String,
    pub account_url: String,
    /// The website's shop page (`MAIL_SHOP_URL`); a shop's pay link is this
    /// page with `?books=<id>`, which opens with that shop picked.
    pub shop_url: String,
    /// When set (e.g. `smtp://127.0.0.1:1025`), send via SMTP instead of SES.
    pub smtp_url: Option<String>,
    /// Where a payment that needs a person is reported (`MAIL_SUPPORT_TO`).
    pub support_to: String,
}

impl MailConfig {
    pub fn from_env() -> Self {
        let enabled = matches!(
            std::env::var("MAIL_ENABLED")
                .unwrap_or_else(|_| "0".into())
                .as_str(),
            "1" | "true" | "yes" | "on"
        );
        Self {
            enabled,
            from: std::env::var("MAIL_FROM").unwrap_or_else(|_| "noreply@khaynjo.com".into()),
            company_name: std::env::var("MAIL_COMPANY_NAME")
                .unwrap_or_else(|_| "GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED".into()),
            brand_name: std::env::var("MAIL_BRAND_NAME").unwrap_or_else(|_| "Kumkaj".into()),
            product_name: std::env::var("MAIL_PRODUCT_NAME").unwrap_or_else(|_| "Khaynjo".into()),
            account_url: std::env::var("MAIL_ACCOUNT_URL")
                .unwrap_or_else(|_| "https://khaynjo.com/account".into()),
            shop_url: std::env::var("MAIL_SHOP_URL")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "https://khaynjo.com/shop".into()),
            smtp_url: std::env::var("MAIL_SMTP_URL")
                .ok()
                .filter(|s| !s.is_empty()),
            support_to: std::env::var("MAIL_SUPPORT_TO")
                .ok()
                .filter(|s| s.contains('@'))
                .unwrap_or_else(|| "support@gotigin.com".into()),
        }
    }
}

fn plan_body(cfg: &MailConfig, plan_title: &str, ends_at_iso: &str) -> (String, String) {
    let subject = format!(
        "{} · {} — {} is active",
        cfg.brand_name, cfg.product_name, plan_title
    );
    let text = format!(
        "{company}\n\
{brand}\n\
{product}\n\
{plan}\n\n\
Your plan is active until {ends}.\n\n\
Manage your account: {url}\n",
        company = cfg.company_name,
        brand = cfg.brand_name,
        product = cfg.product_name,
        plan = plan_title,
        ends = human_date(ends_at_iso),
        url = cfg.account_url,
    );
    (subject, text)
}

/// "2027-12-21T05:30:00+00:00" as "21 December 2027" (UTC); anything that is
/// not such a time is shown as it came.
pub fn human_date(iso: &str) -> String {
    match chrono::DateTime::parse_from_rfc3339(iso.trim()) {
        Ok(t) => t.with_timezone(&chrono::Utc).format("%-d %B %Y").to_string(),
        Err(_) => iso.to_string(),
    }
}

/// To the payer: the money arrived, it changed nothing yet, a person will
/// apply or refund it.
fn payment_held_body(cfg: &MailConfig, plan_title: &str, reference: &str) -> (String, String) {
    let subject = format!(
        "{} · {} — we received your payment",
        cfg.brand_name, cfg.product_name
    );
    let text = format!(
        "{company}\n\
{brand}\n\
{product}\n\
{plan}\n\n\
We received your payment, but it could not be applied to your shop automatically \
(the shop's plan changed after this checkout started, or the amount paid was not the \
checkout's price).\n\n\
Nothing more is needed from you. Within 2 working days we will write to you to apply \
it or refund it in full.\n\n\
Reference: {reference}\n\
Questions: {support}\n\
Your account: {url}\n",
        company = cfg.company_name,
        brand = cfg.brand_name,
        product = cfg.product_name,
        plan = plan_title,
        support = cfg.support_to,
        url = cfg.account_url,
    );
    (subject, text)
}

/// Where a shop's cloud year is bought or renewed: the website's shop page
/// with that shop picked. Mail is outside the app, so the link may go here
/// (Google Play's payments policy lets developers tell users about other
/// ways to pay outside the app; the Play build itself only names the site).
pub fn shop_pay_link(cfg: &MailConfig, books_id: &str) -> String {
    format!("{}?books={}", cfg.shop_url.trim_end_matches('/'), books_id)
}

/// The shop's name as the owner typed it (never translated), or its id.
fn shop_label(shop: Option<&str>, books_id: &str) -> String {
    match shop.map(str::trim).filter(|s| !s.is_empty()) {
        Some(name) => format!("{name} (shop id {books_id})"),
        None => format!("shop id {books_id}"),
    }
}

/// To the owner, once, when a shop made on their device is first linked to
/// their account: what the cloud year gives and where to buy it.
fn shop_linked_body(cfg: &MailConfig, books_id: &str, shop: Option<&str>) -> (String, String) {
    let name = shop.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Your shop");
    let subject = format!("{}: {name} is linked to your account", cfg.product_name);
    let text = format!(
        "{company}\n\
{brand}\n\
{product}\n\n\
Your shop {label} was created on your device and is now linked to your account.\n\n\
Your bills and menu are kept on your device. With a Khaynjo Cloud year the shop is \
also backed up, can be restored after a reinstall, keeps your other tills in step, and \
can send bills on WhatsApp.\n\n\
Buy the cloud year for this shop here (sign in with this email):\n\
{link}\n\n\
Nothing is charged unless you buy. Your account: {url}\n\
Questions: {support}\n",
        company = cfg.company_name,
        brand = cfg.brand_name,
        product = cfg.product_name,
        label = shop_label(shop, books_id),
        link = shop_pay_link(cfg, books_id),
        url = cfg.account_url,
        support = cfg.support_to,
    );
    (subject, text)
}

/// To the owner, before the shop's paid year ends (`days_before` is 30, 7
/// or 1): when it ends, what stops, and the link to renew. Buying early
/// loses nothing: the new year starts when this one ends.
fn renewal_body(
    cfg: &MailConfig,
    books_id: &str,
    shop: Option<&str>,
    ends_at_iso: &str,
    days_before: i32,
) -> (String, String) {
    let name = shop.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Your shop");
    let when = if days_before <= 1 { "tomorrow".to_string() } else { format!("in {days_before} days") };
    let subject = format!("{}: {name}'s cloud year ends {when}", cfg.product_name);
    let text = format!(
        "{company}\n\
{brand}\n\
{product}\n\n\
The Khaynjo Cloud year for {label} ends on {ends}.\n\n\
The shop keeps working on your device whatever happens. After that date the cloud \
keeps working for one more month. In the month after that you can only restore what is \
already in the cloud: no new backups, other tills stop syncing through it, and WhatsApp \
bills stop. Then the cloud closes for this shop.\n\n\
Renew here (sign in with this email):\n\
{link}\n\n\
Renewing early loses nothing: the new year starts when this one ends.\n\
Your account: {url}\n\
Questions: {support}\n",
        company = cfg.company_name,
        brand = cfg.brand_name,
        product = cfg.product_name,
        label = shop_label(shop, books_id),
        ends = human_date(ends_at_iso),
        link = shop_pay_link(cfg, books_id),
        url = cfg.account_url,
        support = cfg.support_to,
    );
    (subject, text)
}

pub async fn send_shop_linked(cfg: &MailConfig, to: &str, books_id: &str, shop: Option<&str>) -> Result<(), String> {
    let (subject, text) = shop_linked_body(cfg, books_id, shop);
    send(cfg, to, &subject, &text).await
}

pub async fn send_renewal_reminder(
    cfg: &MailConfig,
    to: &str,
    books_id: &str,
    shop: Option<&str>,
    ends_at_iso: &str,
    days_before: i32,
) -> Result<(), String> {
    let (subject, text) = renewal_body(cfg, books_id, shop, ends_at_iso, days_before);
    send(cfg, to, &subject, &text).await
}

fn parse_smtp_url(raw: &str) -> Result<(String, u16), String> {
    let rest = raw
        .strip_prefix("smtp://")
        .or_else(|| raw.strip_prefix("SMTP://"))
        .ok_or_else(|| format!("MAIL_SMTP_URL must start with smtp:// (got {raw})"))?;
    let (host, port_s) = match rest.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => (h, p),
        _ => (rest, "25"),
    };
    let port: u16 = port_s
        .parse()
        .map_err(|_| format!("invalid SMTP port in MAIL_SMTP_URL: {port_s}"))?;
    Ok((host.to_string(), port))
}

async fn send_smtp(
    cfg: &MailConfig,
    smtp_url: &str,
    to: &str,
    subject: &str,
    text: &str,
) -> Result<(), String> {
    let (host, port) = parse_smtp_url(smtp_url)?;
    let from: Mailbox = cfg
        .from
        .parse()
        .map_err(|e| format!("invalid MAIL_FROM: {e}"))?;
    let to_mb: Mailbox = to.parse().map_err(|e| format!("invalid recipient: {e}"))?;
    let email = Message::builder()
        .from(from)
        .to(to_mb)
        .subject(subject)
        .body(text.to_string())
        .map_err(|e| format!("build mail: {e}"))?;
    // Mailpit / local SMTP — builder_dangerous = no TLS.
    let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
        .port(port)
        .build();
    mailer
        .send(email)
        .await
        .map_err(|e| format!("SMTP send failed: {e:?}"))?;
    tracing::info!(%to, from = %cfg.from, %host, port, %subject, "sent email (SMTP)");
    Ok(())
}

async fn send_ses(cfg: &MailConfig, to: &str, subject: &str, text: &str) -> Result<(), String> {
    let region = std::env::var("AWS_REGION")
        .or_else(|_| std::env::var("AWS_DEFAULT_REGION"))
        .unwrap_or_else(|_| "ap-south-1".into());
    let aws_cfg = aws_config::defaults(BehaviorVersion::latest())
        .region(aws_config::Region::new(region))
        .load()
        .await;
    let client = SesClient::new(&aws_cfg);
    client
        .send_email()
        .from_email_address(&cfg.from)
        .destination(Destination::builder().to_addresses(to).build())
        .content(
            EmailContent::builder()
                .simple(
                    SesMessage::builder()
                        .subject(
                            Content::builder()
                                .data(subject)
                                .charset("UTF-8")
                                .build()
                                .map_err(|e| e.to_string())?,
                        )
                        .body(
                            Body::builder()
                                .text(
                                    Content::builder()
                                        .data(text)
                                        .charset("UTF-8")
                                        .build()
                                        .map_err(|e| e.to_string())?,
                                )
                                .build(),
                        )
                        .build(),
                )
                .build(),
        )
        .send()
        .await
        .map_err(|e| format!("SES send failed: {e:?}"))?;
    tracing::info!(%to, from = %cfg.from, %subject, "sent email (SES)");
    Ok(())
}

/// To the person who deleted their account: what went, what is kept and
/// until when, and how to come back.
fn account_deleted_body(
    cfg: &MailConfig,
    kept_until: Option<&str>,
    paid_until: Option<&str>,
    recovery_code: Option<&str>,
) -> (String, String) {
    let subject = format!("{}: your account is deleted", cfg.product_name);
    let mut text = format!(
        "Your {product} account is deleted. You can no longer sign in with it, and nothing of your shops \
syncs to the cloud any more. The shop on your own devices is not touched.\n\n",
        product = cfg.product_name
    );
    match kept_until {
        Some(t) => text.push_str(&format!(
            "As you chose, your shops' cloud data (sales, menu, photos, staff, customers) is kept, locked, \
until {}. On that day it is deleted for good.\n\n",
            human_date(t)
        )),
        None => text.push_str("As you chose, your shops' cloud data (sales, menu, photos, staff, customers) is deleted now.\n\n"),
    }
    if let Some(t) = paid_until {
        text.push_str(&format!(
            "Your paid cloud time runs until {}. Until then you can take it back for the same shop.\n\n",
            human_date(t)
        ));
    }
    if kept_until.is_some() || paid_until.is_some() {
        text.push_str(&format!(
            "To come back, create a {product} account again with this email, confirm the email, and open {url}. \
You will be asked whether to restore the shop or delete it now.\n",
            product = cfg.product_name,
            url = cfg.account_url,
        ));
        if let Some(code) = recovery_code {
            text.push_str(&format!("If you no longer have this email, use this recovery code instead: {code}\n"));
        }
        text.push('\n');
    }
    text.push_str(&format!(
        "We keep the records of your payments, as the law requires for tax.\n\nDid not ask for this? Write to {support}.\n\n{company}\n",
        support = cfg.support_to,
        company = cfg.company_name,
    ));
    (subject, text)
}

pub async fn send_account_deleted(
    cfg: &MailConfig,
    to: &str,
    kept_until: Option<&str>,
    paid_until: Option<&str>,
    recovery_code: Option<&str>,
) -> Result<(), String> {
    let (subject, text) = account_deleted_body(cfg, kept_until, paid_until, recovery_code);
    send(cfg, to, &subject, &text).await
}

pub async fn send_plan_activated(
    cfg: &MailConfig,
    to: &str,
    plan_title: &str,
    ends_at_iso: &str,
) -> Result<(), String> {
    let (subject, text) = plan_body(cfg, plan_title, ends_at_iso);
    send(cfg, to, &subject, &text).await
}

/// A payment that changed nothing (its checkout superseded): the payer is
/// told it arrived and will be settled by a person, and support is told
/// what to settle. Each mail is best-effort on its own.
pub async fn send_payment_held(
    cfg: &MailConfig,
    payer: Option<&str>,
    plan_title: &str,
    reference: &str,
    details: &str,
) -> Result<(), String> {
    let mut problems = Vec::new();
    if let Some(to) = payer.filter(|to| to.contains('@')) {
        let (subject, text) = payment_held_body(cfg, plan_title, reference);
        if let Err(e) = send(cfg, to, &subject, &text).await {
            problems.push(format!("payer: {e}"));
        }
    }
    let subject = format!("[action] {} payment to apply or refund: {reference}", cfg.product_name);
    let text = format!(
        "A payment changed nothing and was marked superseded. Apply it or refund it, \
and write to the payer within 2 working days (they were told so).\n\n\
Reference: {reference}\nPayer: {payer}\nPlan: {plan_title}\n{details}\n",
        payer = payer.unwrap_or("(no email on the account)"),
    );
    if let Err(e) = send(cfg, &cfg.support_to, &subject, &text).await {
        problems.push(format!("support: {e}"));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// A shop's WhatsApp bill message was refused by Meta, or is still not
/// approved after a day: support is told what to look at.
pub async fn send_whatsapp_template_alert(
    cfg: &MailConfig,
    books_id: &str,
    shop: Option<&str>,
    status: &str,
    waited_hours: i64,
) -> Result<(), String> {
    let subject = format!("[action] {} WhatsApp bill message {status}: shop {books_id}", cfg.product_name);
    let text = format!(
        "Meta has not approved this shop's WhatsApp bill message (template khaynjo_bill).\n\
Until it is approved, bills reach only customers who wrote to the shop in the last 24 hours.\n\n\
Shop: {shop}\nShop id: {books_id}\nMeta status: {status}\nWaiting: {waited_hours} h\n\n\
Check the template in WhatsApp Manager (Message templates) for the shop's business account, \
and the reason Meta gives.\n",
        shop = shop.unwrap_or("(no name)"),
    );
    send(cfg, &cfg.support_to, &subject, &text).await
}

/// A shop reached 80% or 100% of its storage quota or of its yearly copy
/// allowance. Support always gets it; the owner too when `owner` is given
/// (a level rose, not the daily reminder).
#[allow(clippy::too_many_arguments)]
pub async fn send_usage_alert(
    cfg: &MailConfig,
    owner: Option<&str>,
    books_id: &str,
    shop: Option<&str>,
    kind: crate::usage::Kind,
    level: i16,
    used: i64,
    limit: i64,
) -> Result<(), String> {
    let (support_subject, support_text, owner_subject, owner_text) = usage_alert_bodies(cfg, books_id, shop, kind, level, used, limit);
    let mut problems = Vec::new();
    if let Err(e) = send(cfg, &cfg.support_to, &support_subject, &support_text).await {
        problems.push(format!("support: {e}"));
    }
    if let Some(to) = owner.filter(|t| t.contains('@')) {
        if let Err(e) = send(cfg, to, &owner_subject, &owner_text).await {
            problems.push(format!("owner: {e}"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

fn gb_text(bytes: i64) -> String {
    format!("{:.2} GB", bytes as f64 / crate::usage::GB as f64)
}

fn usage_alert_bodies(
    cfg: &MailConfig,
    books_id: &str,
    shop: Option<&str>,
    kind: crate::usage::Kind,
    level: i16,
    used: i64,
    limit: i64,
) -> (String, String, String, String) {
    use crate::usage::Kind;
    let shop_name = shop.unwrap_or("(no name)");
    let (what, effect, advice) = match (kind, level >= 100) {
        (Kind::Storage, false) => (
            "storage",
            "Nothing changes yet.",
            "To make room, buy more GB on the shop page, or clear old history from the shop's Server (Settings, Cloud).",
        ),
        (Kind::Storage, true) => (
            "storage",
            "The shop keeps working and backing up; nothing is refused.",
            "Please buy more GB on the shop page, or clear old history from the shop's Server (Settings, Cloud).",
        ),
        (Kind::Copies, false) => (
            "full copies this year",
            "Nothing changes yet. Normal syncing of new changes is never counted.",
            "Full copies are restores and new Servers that download the shop's older history again.",
        ),
        (Kind::Copies, true) => (
            "full copies this year",
            "Further full copies still work, but download slower (about 2 Mbps) until the paid year renews. Normal syncing of new changes is not affected.",
            "Full copies are restores and new Servers that download the shop's older history again. Buying more GB also raises this allowance.",
        ),
    };
    let support_subject = format!("[usage] {} shop {books_id}: {what} at {level}%", cfg.product_name);
    let support_text = format!(
        "A shop reached {level}% of its {what} limit.\n\nShop: {shop_name}\nShop id: {books_id}\nUsed: {used}\nLimit: {limit}\n\n{effect}\n",
        used = gb_text(used),
        limit = gb_text(limit),
    );
    let owner_subject = format!("{}: {shop_name} has used {level}% of its cloud {what}", cfg.product_name);
    let owner_text = format!(
        "Your shop {shop_name} has used {used} of {limit} of its cloud {what} ({level}%).\n\n{effect}\n{advice}\n\nYour account: {url}\n\n{company}\n",
        used = gb_text(used),
        limit = gb_text(limit),
        url = cfg.account_url,
        company = cfg.company_name,
    );
    (support_subject, support_text, owner_subject, owner_text)
}

pub(crate) async fn send(cfg: &MailConfig, to: &str, subject: &str, text: &str) -> Result<(), String> {
    if !cfg.enabled {
        tracing::info!(%to, %subject, "MAIL_ENABLED off — mail not sent");
        return Ok(());
    }
    if to.trim().is_empty() || !to.contains('@') {
        return Err("missing recipient email".into());
    }
    if let Some(smtp) = cfg.smtp_url.as_deref() {
        return send_smtp(cfg, smtp, to, subject, text).await;
    }
    // Dev = complete local: a development (debug) build never sends real mail through SES.
    // Production images are release builds (Dockerfile: cargo build --release).
    if cfg!(debug_assertions) {
        tracing::warn!(%to, "development build without MAIL_SMTP_URL — not sending through SES (the dev stack starts Mailpit)");
        return Ok(());
    }
    send_ses(cfg, to, subject, text).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_dates_are_written_for_people() {
        assert_eq!(human_date("2027-12-21T05:30:00+00:00"), "21 December 2027");
        assert_eq!(human_date("2027-01-02T23:30:00+05:30"), "2 January 2027");
        assert_eq!(human_date("soon"), "soon");
        let cfg = MailConfig::from_env();
        let (_, text) = plan_body(&cfg, "Live cloud", "2027-12-21T05:30:00.123+00:00");
        assert!(text.contains("until 21 December 2027."), "{text}");
        let (subject, text) = payment_held_body(&cfg, "Live cloud", "txn_01abc");
        assert!(subject.contains("we received your payment"));
        assert!(text.contains("txn_01abc") && text.contains("refund"), "{text}");
    }

    #[test]
    fn usage_alerts_say_what_happens() {
        let cfg = MailConfig::from_env();
        let gb = crate::usage::GB;
        let (s, t, os, ot) = usage_alert_bodies(&cfg, "b1", Some("Tea Stall"), crate::usage::Kind::Storage, 100, 11 * gb, 10 * gb);
        assert!(s.contains("storage at 100%"), "{s}");
        assert!(t.contains("11.00 GB") && t.contains("10.00 GB") && t.contains("nothing is refused"), "{t}");
        assert!(os.contains("Tea Stall") && ot.contains("buy more GB"), "{os} {ot}");
        let (_, t, _, ot) = usage_alert_bodies(&cfg, "b1", None, crate::usage::Kind::Copies, 100, 41 * gb, 40 * gb);
        assert!(t.contains("2 Mbps") && ot.contains("not affected"), "{t} {ot}");
    }

    #[test]
    fn pay_links_open_the_shop_on_the_website() {
        let mut cfg = MailConfig::from_env();
        cfg.shop_url = "https://khaynjo.com/shop/".into();
        assert_eq!(shop_pay_link(&cfg, "b1"), "https://khaynjo.com/shop?books=b1");
        let (s, t) = shop_linked_body(&cfg, "b1", Some("चाय की दुकान"));
        assert!(s.contains("चाय की दुकान"), "{s}");
        assert!(t.contains("https://khaynjo.com/shop?books=b1") && t.contains("created on your device"), "{t}");
        let (s, t) = shop_linked_body(&cfg, "b1", Some("  "));
        assert!(s.contains("Your shop") && t.contains("shop id b1"), "{s} {t}");
        let (s, t) = renewal_body(&cfg, "b1", Some("Tea Stall"), "2027-12-21T05:30:00+00:00", 7);
        assert!(s.contains("Tea Stall") && s.contains("in 7 days"), "{s}");
        assert!(t.contains("21 December 2027") && t.contains("shop?books=b1") && t.contains("loses nothing"), "{t}");
        let (s, _) = renewal_body(&cfg, "b1", None, "2027-12-21T05:30:00+00:00", 1);
        assert!(s.contains("tomorrow"), "{s}");
    }

    #[test]
    fn a_deleted_account_is_told_what_is_kept() {
        let cfg = MailConfig::from_env();
        let (s, t) = account_deleted_body(&cfg, Some("2027-01-23T10:00:00+00:00"), None, Some("ABCD-EFGH-JKMN-PQRS"));
        assert!(s.contains("deleted"), "{s}");
        assert!(t.contains("until 23 January 2027") && t.contains("ABCD-EFGH-JKMN-PQRS") && t.contains("payments"), "{t}");
        let (_, t) = account_deleted_body(&cfg, None, None, None);
        assert!(t.contains("deleted now") && !t.contains("To come back"), "{t}");
        let (_, t) = account_deleted_body(&cfg, None, Some("2027-06-01T00:00:00+00:00"), Some("X"));
        assert!(t.contains("1 June 2027") && t.contains("To come back"), "{t}");
    }

    #[test]
    fn parse_smtp_url_host_port() {
        assert_eq!(
            parse_smtp_url("smtp://127.0.0.1:1025").unwrap(),
            ("127.0.0.1".into(), 1025)
        );
    }
}
