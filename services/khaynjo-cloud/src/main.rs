//! Khaynjo Cloud API — Auth account + plans + sandbox billing (Paddle/mock).
//! Own Postgres; clients never talk to the DB. Firebase Auth: `khaynjo-2b2a2`.
//! Paddle ops: Chrome profile **MEARAJ (Gotigin)**.

mod agents;
mod api;
mod auth;
mod billing;
mod db;
mod entitlement;
mod mail;
mod pricing;
mod routes;
mod sync;

#[cfg(test)]
mod http_tests;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use billing::BillingConfig;
use mail::MailConfig;

pub struct AppState {
    pub pool: sqlx::PgPool,
    pub product_code: &'static str,
    pub firebase_project_id: String,
    pub verifier: auth::FirebaseVerifier,
    pub billing: Option<BillingConfig>,
    pub mail: MailConfig,
    /// Shared secret for interim ops routes (`KHAYNJO_OPS_TOKEN`). Plane B Auth later.
    pub ops_token: Option<String>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL is required (Postgres for Khaynjo cloud only)")?;
    let firebase_project_id =
        std::env::var("FIREBASE_PROJECT_ID").unwrap_or_else(|_| "khaynjo-2b2a2".to_string());
    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    let pool = db::connect_and_migrate(&database_url).await?;
    let verifier = auth::FirebaseVerifier::new(firebase_project_id.clone());
    let billing_cfg = BillingConfig::from_env();
    if billing_cfg.enabled {
        tracing::info!(
            mode = billing_cfg.mode.as_str(),
            default_provider = billing_cfg.default_provider.as_str(),
            providers = ?billing_cfg.enabled_providers(),
            "billing enabled"
        );
    } else {
        tracing::info!("billing disabled (set BILLING_ENABLED=1 for sandbox/live checkout)");
    }

    let mail = MailConfig::from_env();
    if mail.enabled {
        if mail.smtp_url.is_some() {
            tracing::info!(from = %mail.from, smtp = ?mail.smtp_url, "MAIL_ENABLED — SMTP plan confirmations on");
        } else if cfg!(debug_assertions) {
            tracing::info!(from = %mail.from, "MAIL_ENABLED — not sent (debug build without MAIL_SMTP_URL)");
        } else {
            tracing::info!(from = %mail.from, "MAIL_ENABLED — SES plan confirmations on");
        }
    }

    #[cfg(debug_assertions)]
    {
        let emu = std::env::var("FIREBASE_AUTH_EMULATOR_HOST").is_ok();
        let bypass = std::env::var("DEV_AUTH_BYPASS").ok().as_deref() == Some("1");
        if !emu && !bypass {
            return Err(
                "debug build refuses to start without FIREBASE_AUTH_EMULATOR_HOST or DEV_AUTH_BYPASS=1"
                    .into(),
            );
        }
    }

    let ops_token = std::env::var("KHAYNJO_OPS_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if ops_token.is_some() {
        tracing::info!("ops routes enabled (KHAYNJO_OPS_TOKEN set)");
    }

    let state = Arc::new(AppState {
        pool,
        product_code: "khaynjo",
        firebase_project_id,
        verifier,
        billing: Some(billing_cfg),
        mail,
        ops_token,
    });

    let app = app(state);

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    tracing::info!(%addr, product = "khaynjo", "khaynjo-cloud listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// The whole API. `main` serves it; the HTTP tests serve the same router on a
/// loopback port.
fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .merge(routes::router())
        .merge(sync::router())
        // Even "no such route" answers in the contract's refusal body.
        .fallback(api::no_such_route)
        .method_not_allowed_fallback(api::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown");
}
