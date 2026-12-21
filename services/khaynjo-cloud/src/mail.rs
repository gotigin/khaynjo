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

async fn send(cfg: &MailConfig, to: &str, subject: &str, text: &str) -> Result<(), String> {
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
    fn parse_smtp_url_host_port() {
        assert_eq!(
            parse_smtp_url("smtp://127.0.0.1:1025").unwrap(),
            ("127.0.0.1".into(), 1025)
        );
    }
}
