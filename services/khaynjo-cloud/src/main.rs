//! Khaynjo Cloud API — Auth account + plans + sandbox billing (Paddle/mock).
//! Own Postgres; clients never talk to the DB. Firebase Auth: `khaynjo-2b2a2`.
//! Paddle ops: Chrome profile **MEARAJ (Gotigin)**.

mod account_delete;
mod agents;
mod api;
mod auth;
mod billing;
mod clear;
mod view;
mod db;
mod entitlement;
mod house;
mod late_agent;
mod mail;
mod photos;
mod pin_seal;
mod pricing;
mod onsite;
mod renewal;
mod routes;
mod sync;
mod usage;
mod whatsapp;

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
    /// Wadhu Connect (`WADHU_CONNECT_KEY`, `WADHU_CONNECT_URL`); `None`: WhatsApp off.
    pub connect: Option<whatsapp::Connect>,
    /// House accounts (`HOUSE_ACCOUNTS`): live cloud and checkouts free.
    pub house: house::HouseAccounts,
    /// Where shops' photos are kept (`PHOTO_BUCKET` or `PHOTO_DIR`).
    pub photos: photos::PhotoStore,
    /// Onsite agent jobs: Gotigin's share, the agent's parts, support days.
    pub onsite: onsite::Settings,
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
    let billing_problems = billing_cfg.startup_problems();
    if !billing_problems.is_empty() {
        for problem in &billing_problems {
            tracing::error!(%problem, "billing setup refused");
        }
        return Err(format!("billing setup refused: {}", billing_problems.join("; ")).into());
    }
    if billing_cfg.enabled {
        tracing::info!(
            mode = billing_cfg.mode.as_str(),
            default_provider = billing_cfg.default_provider.as_str(),
            providers = ?billing_cfg.enabled_providers(),
            "billing enabled"
        );
        match &billing_cfg.paddle_ips {
            Some(ips) => tracing::info!(list = ips.url(), "Paddle webhooks taken only from Paddle's listed addresses"),
            None => tracing::warn!("Paddle webhook sender check off (PADDLE_WEBHOOK_IP_CHECK=0): the signature alone decides"),
        }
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

    // Reminders are claimed as they go out, so the loop runs only when mail
    // really goes: with mail off, a reminder would be marked sent unsent.
    if mail.enabled {
        tokio::spawn(renewal::run(pool.clone(), mail.clone()));
        tracing::info!("renewal reminders on (30, 7 and 1 days before a paid year ends)");
    }

    let ops_token = std::env::var("KHAYNJO_OPS_TOKEN")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if ops_token.is_some() {
        tracing::info!("ops routes enabled (KHAYNJO_OPS_TOKEN set)");
    }

    if pin_seal::enabled() {
        tracing::info!("staff PIN backup on (PIN_SEAL_KEY set)");
    } else {
        tracing::warn!("PIN_SEAL_KEY not set: staff PINs are not kept; a restored shop sets them again");
    }

    let connect = whatsapp::Connect::from_env();
    match &connect {
        Some(c) => {
            tracing::info!(connect = c.base(), "WhatsApp through Wadhu Connect on");
            tokio::spawn(whatsapp::run_poller(pool.clone(), c.clone(), mail.clone()));
        }
        None => tracing::info!("WhatsApp off (set WADHU_CONNECT_KEY to turn it on)"),
    }

    let house = house::HouseAccounts::from_env();
    tracing::info!(count = house.emails().len(), "house accounts (HOUSE_ACCOUNTS)");

    let photos = photos::PhotoStore::from_env().await;
    tracing::info!(store = %photos.describe(), "photo storage (PHOTO_BUCKET or PHOTO_DIR)");

    let cors = cors_layer(std::env::var("CORS_ALLOWED_ORIGINS").ok().as_deref())?;

    let state = Arc::new(AppState {
        pool,
        product_code: "khaynjo",
        firebase_project_id,
        verifier,
        billing: Some(billing_cfg),
        mail,
        ops_token,
        connect,
        house,
        photos,
        onsite: onsite::Settings::from_env(),
    });

    // Deleted accounts: kept data is purged on its day, and what is left
    // for a paid year goes when the year ends.
    tokio::spawn(account_delete::run(state.clone()));
    // Onsite jobs: "running" after a silent customer, due parts to support.
    tokio::spawn(onsite::run(state.clone()));

    let app = app(state).layer(cors);

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    tracing::info!(%addr, product = "khaynjo", "khaynjo-cloud listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    // The connection's own address, for the Paddle webhook's sender check.
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// The whole API. `main` serves it; the HTTP tests serve the same router on a
/// loopback port.
fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .merge(routes::router())
        .merge(account_delete::router())
        .merge(sync::router())
        .merge(photos::router())
        .merge(clear::router())
        .merge(view::router())
        .merge(whatsapp::router())
        .merge(onsite::router())
        // Even "no such route" answers in the contract's refusal body.
        .fallback(api::no_such_route)
        .method_not_allowed_fallback(api::method_not_allowed)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Browsers may call the API only from the product's own website. The app
/// is native and sends no `Origin`, so this does not touch it.
///
/// Release builds allow `CORS_ALLOWED_ORIGINS` (comma-separated, e.g.
/// `https://khaynjo.com,https://www.khaynjo.com`), or those two when it is
/// unset. Debug builds (the local stack: the site preview on a LAN address,
/// the Auth Emulator) stay open to any origin unless the variable is set.
fn cors_layer(configured: Option<&str>) -> Result<CorsLayer, String> {
    let configured = configured.map(str::trim).filter(|s| !s.is_empty());
    let list = match configured {
        Some(list) => list,
        None if cfg!(debug_assertions) => return Ok(CorsLayer::permissive()),
        None => DEFAULT_ALLOWED_ORIGINS,
    };
    let origins = allowed_origins(list)?;
    tracing::info!(origins = ?origins, "CORS allowed origins");
    Ok(CorsLayer::new()
        .allow_origin(origins)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any)
        .max_age(std::time::Duration::from_secs(3600)))
}

const DEFAULT_ALLOWED_ORIGINS: &str = "https://khaynjo.com,https://www.khaynjo.com";

fn allowed_origins(list: &str) -> Result<Vec<axum::http::HeaderValue>, String> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|o| {
            let o = o.trim_end_matches('/');
            if o == "*" || !(o.starts_with("https://") || o.starts_with("http://")) {
                return Err(format!("CORS_ALLOWED_ORIGINS: {o:?} is not an origin like https://khaynjo.com"));
            }
            axum::http::HeaderValue::from_str(o).map_err(|e| format!("CORS_ALLOWED_ORIGINS: {o:?}: {e}"))
        })
        .collect()
}

/// Ctrl+C locally; SIGTERM from ECS on a deploy or scale-in. The server is
/// PID 1 in its container, where an unhandled SIGTERM is ignored: without
/// this, every stop waited out ECS's timeout and was then killed mid-request.
/// Now it stops taking connections and lets requests in flight finish.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => {
                tracing::warn!(%e, "cannot listen for SIGTERM");
                std::future::pending::<()>().await
            }
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => tracing::info!("shutdown (Ctrl+C)"),
        _ = term => tracing::info!("shutdown (SIGTERM): finishing requests in flight"),
    }
}

#[cfg(test)]
mod cors_tests {
    use super::*;

    #[test]
    fn origins_are_read_from_a_comma_list() {
        let got = allowed_origins(" https://khaynjo.com/ , https://www.khaynjo.com,").unwrap();
        assert_eq!(got, ["https://khaynjo.com", "https://www.khaynjo.com"]);
    }

    #[test]
    fn a_wildcard_or_a_bare_host_is_refused() {
        assert!(allowed_origins("*").is_err());
        assert!(allowed_origins("khaynjo.com").is_err());
    }

    #[test]
    fn the_default_list_is_valid() {
        assert_eq!(allowed_origins(DEFAULT_ALLOWED_ORIGINS).unwrap().len(), 2);
    }

    /// A browser preflight from the product site is allowed; one from any
    /// other site gets no `Access-Control-Allow-Origin`, so the browser
    /// refuses to hand the answer to that page.
    #[tokio::test]
    async fn only_the_listed_site_may_call_from_a_browser() {
        let cors = cors_layer(Some("https://khaynjo.com")).unwrap();
        let app = Router::new()
            .route("/v1/me", axum::routing::get(|| async { "ok" }))
            .layer(cors);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let preflight = |origin: &'static str| {
            http.request(reqwest::Method::OPTIONS, format!("{base}/v1/me"))
                .header("Origin", origin)
                .header("Access-Control-Request-Method", "GET")
                .header("Access-Control-Request-Headers", "authorization")
                .send()
        };
        let ok = preflight("https://khaynjo.com").await.unwrap();
        assert_eq!(
            ok.headers().get("access-control-allow-origin").map(|v| v.to_str().unwrap()),
            Some("https://khaynjo.com")
        );
        let other = preflight("https://evil.example").await.unwrap();
        assert!(other.headers().get("access-control-allow-origin").is_none());
    }
}
