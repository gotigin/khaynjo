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
        ends = ends_at_iso,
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
    tracing::info!(%to, from = %cfg.from, %host, port, "sent plan confirmation email (SMTP)");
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
    tracing::info!(%to, from = %cfg.from, "sent plan confirmation email (SES)");
    Ok(())
}

pub async fn send_plan_activated(
    cfg: &MailConfig,
    to: &str,
    plan_title: &str,
    ends_at_iso: &str,
) -> Result<(), String> {
    if !cfg.enabled {
        tracing::info!(%to, "MAIL_ENABLED off — skip plan confirmation");
        return Ok(());
    }
    if to.trim().is_empty() || !to.contains('@') {
        return Err("missing recipient email".into());
    }
    let (subject, text) = plan_body(cfg, plan_title, ends_at_iso);
    if let Some(smtp) = cfg.smtp_url.as_deref() {
        return send_smtp(cfg, smtp, to, &subject, &text).await;
    }
    // Dev = complete local: a development (debug) build never sends real mail through SES.
    // Production images are release builds (Dockerfile: cargo build --release).
    if cfg!(debug_assertions) {
        tracing::warn!(%to, "development build without MAIL_SMTP_URL — not sending through SES (the dev stack starts Mailpit)");
        return Ok(());
    }
    send_ses(cfg, to, &subject, &text).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_smtp_url_host_port() {
        assert_eq!(
            parse_smtp_url("smtp://127.0.0.1:1025").unwrap(),
            ("127.0.0.1".into(), 1025)
        );
    }
}
