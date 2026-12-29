//! The wire contract, asked over HTTP: the whole router on a loopback port,
//! a real Postgres behind it, mock billing, no provider and no mail.
//!
//! Not part of a plain `cargo test` (they need an empty local database):
//!
//! ```text
//! KHAYNJO_TEST_DATABASE_URL=postgres://… cargo test -- --ignored pg_ --test-threads=1
//! ```

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};

use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::PgPool;
use uuid::Uuid;

use crate::billing::BillingConfig;
use crate::mail::MailConfig;
use crate::{db, AppState};

const MOCK_BILLING: &[(&str, &str)] = &[
    ("BILLING_ENABLED", "1"),
    ("BILLING_MODE", "sandbox"),
    ("BILLING_ALLOW_MOCK", "1"),
];

/// The house account of these tests (`crate::house`): the dev token of
/// `who = "house-staff"` signs in with this email, verified.
const TEST_HOUSE_EMAIL: &str = "house-staff@example.test";
const HOUSE_WHO: &str = "house-staff";

struct Api {
    base: String,
    pool: PgPool,
    http: reqwest::Client,
    /// The service's own state, for running its background passes by hand.
    state: Arc<AppState>,
}

/// What came back: the status and the body as sent.
type Got = (u16, String);

impl Api {
    /// Serve the router on a free loopback port. `billing` is the service's
    /// billing configuration, given as pairs so nothing is read from (or
    /// written to) the environment. Ops routes use `test-ops-token`.
    async fn start(billing: &[(&str, &str)]) -> Api {
        Self::start_ops(billing, Some("test-ops-token")).await
    }

    async fn start_ops(billing: &[(&str, &str)], ops_token: Option<&str>) -> Api {
        Self::start_full(billing, ops_token, None).await
    }

    /// With WhatsApp on, through the Connect at `connect` (a stand-in).
    async fn start_connect(billing: &[(&str, &str)], connect: &str) -> Api {
        Self::start_full(billing, Some("test-ops-token"), Some((connect, STAND_IN_CONNECT_KEY))).await
    }

    async fn start_full(billing: &[(&str, &str)], ops_token: Option<&str>, connect: Option<(&str, &str)>) -> Api {
        // Sign-in for these tests is the debug-build dev token
        // (`Bearer dev:<uid>:<email>`); no Firebase, no network.
        static DEV_TOKENS: Once = Once::new();
        DEV_TOKENS.call_once(|| std::env::set_var("DEV_AUTH_BYPASS", "1"));

        let url = std::env::var("KHAYNJO_TEST_DATABASE_URL")
            .expect("set KHAYNJO_TEST_DATABASE_URL to an empty local Postgres database");
        let pool = db::connect_and_migrate(&url).await.expect("connect + migrate");
        let state = Arc::new(AppState {
            pool: pool.clone(),
            product_code: "khaynjo",
            firebase_project_id: "test-project".into(),
            verifier: crate::auth::FirebaseVerifier::new("test-project".into()),
            billing: Some(BillingConfig::from_env_map(billing.iter().copied())),
            mail: MailConfig {
                enabled: false,
                from: "noreply@example.test".into(),
                company_name: "Company".into(),
                brand_name: "Brand".into(),
                product_name: "Product".into(),
                account_url: "http://127.0.0.1/account".into(),
                shop_url: "http://127.0.0.1/shop".into(),
                smtp_url: None,
                support_to: "support@example.com".into(),
            },
            ops_token: ops_token.map(str::to_string).filter(|s| !s.is_empty()),
            connect: connect.map(|(base, key)| crate::whatsapp::Connect::new(base, key)),
            house: crate::house::HouseAccounts::parse(Some(TEST_HOUSE_EMAIL)),
            photos: crate::photos::PhotoStore::Dir(
                std::env::temp_dir().join(format!("khaynjo-cloud-photos-{}", Uuid::new_v4())),
            ),
            onsite: crate::onsite::Settings::default(),
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let kept = state.clone();
        tokio::spawn(async move {
            // As `main` serves it: the connection's own address is known.
            let app = crate::app(state).into_make_service_with_connect_info::<std::net::SocketAddr>();
            axum::serve(listener, app).await.unwrap();
        });
        Api {
            base,
            pool,
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            state: kept,
        }
    }

    async fn send(&self, method: &str, path: &str, who: Option<&str>, body: Option<Value>) -> Got {
        let mut req = self
            .http
            .request(method.parse().unwrap(), format!("{}{path}", self.base));
        if let Some(who) = who {
            req = req.header("Authorization", format!("Bearer dev:{who}:{who}@example.test"));
        }
        if let Some(body) = body {
            req = req.json(&body);
        }
        let res = req.send().await.unwrap();
        (res.status().as_u16(), res.text().await.unwrap())
    }

    /// With a dev token as given (`uid:email[:unverified][:stale]`).
    async fn send_as(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> Got {
        let mut req = self
            .http
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .header("Authorization", format!("Bearer dev:{token}"));
        if let Some(body) = body {
            req = req.json(&body);
        }
        let res = req.send().await.unwrap();
        (res.status().as_u16(), res.text().await.unwrap())
    }

    async fn ok_as(&self, method: &str, path: &str, token: &str, body: Option<Value>) -> Value {
        let (status, text) = self.send_as(method, path, token, body).await;
        assert!((200..300).contains(&status), "{method} {path} as {token}: {status} {text}");
        serde_json::from_str(&text).unwrap()
    }

    /// Ops routes: `X-Ops-Token: test-ops-token` (or whatever `start_ops` set).
    async fn ops(&self, method: &str, path: &str, body: Option<Value>) -> Got {
        let mut req = self
            .http
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .header("X-Ops-Token", "test-ops-token");
        if let Some(body) = body {
            req = req.json(&body);
        }
        let res = req.send().await.unwrap();
        (res.status().as_u16(), res.text().await.unwrap())
    }

    async fn ops_ok(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let (status, text) = self.ops(method, path, body).await;
        assert!((200..300).contains(&status), "ops {method} {path}: {status} {text}");
        serde_json::from_str(&text).unwrap_or_else(|_| panic!("ops {method} {path}: not JSON: {text}"))
    }

    /// A request whose headers and body are given as they go on the wire.
    async fn send_raw(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Got {
        let mut req = self
            .http
            .request(method.parse().unwrap(), format!("{}{path}", self.base))
            .body(body.to_string());
        for (name, value) in headers {
            req = req.header(*name, *value);
        }
        let res = req.send().await.unwrap();
        (res.status().as_u16(), res.text().await.unwrap())
    }

    /// A 2xx answer, as JSON.
    async fn ok(&self, method: &str, path: &str, who: &str, body: Option<Value>) -> Value {
        let (status, text) = self.send(method, path, Some(who), body).await;
        assert!((200..300).contains(&status), "{method} {path}: {status} {text}");
        serde_json::from_str(&text).unwrap_or_else(|_| panic!("{method} {path}: not JSON: {text}"))
    }

    async fn account_id_as(&self, token: &str) -> Uuid {
        let me = self.ok_as("GET", "/v1/me", token, None).await;
        Uuid::parse_str(me["account_id"].as_str().unwrap()).unwrap()
    }

    async fn account_id(&self, who: &str) -> Uuid {
        let me = self.ok("GET", "/v1/me", who, None).await;
        Uuid::parse_str(me["account_id"].as_str().unwrap()).unwrap()
    }

    /// `POST /v1/sync/books` for `shop`, with a name or `null`.
    async fn ensure(&self, who: &str, shop: Uuid, name: Value) -> Got {
        let body = json!({ "books_id": shop, "display_name": name });
        self.send("POST", "/v1/sync/books", Some(who), Some(body)).await
    }

    /// Register a new shop for `who`.
    async fn shop(&self, who: &str, name: Option<&str>) -> Uuid {
        let id = Uuid::new_v4();
        let (status, text) = self.ensure(who, id, json!(name)).await;
        assert_eq!(status, 201, "{text}");
        id
    }

    /// A shop's stored name and when its row last changed.
    async fn shop_row(&self, shop: Uuid) -> (Option<String>, DateTime<Utc>) {
        sqlx::query_as("SELECT display_name, updated_at FROM books WHERE books_id = $1")
            .bind(shop)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn device(&self, who: &str, shop: Uuid) -> Uuid {
        let id = Uuid::new_v4();
        self.ok("POST", &format!("/v1/sync/books/{shop}/devices"), who, Some(json!({ "device_id": id })))
            .await;
        id
    }

    /// Give `shop` an entitlement row that ends at `ends_at`.
    async fn entitle(&self, who: &str, shop: Uuid, plan: &str, ends_at: DateTime<Utc>) {
        let account = self.account_id(who).await;
        let mut conn = self.pool.acquire().await.unwrap();
        db::upsert_shop_entitlement(
            &mut conn,
            shop,
            account,
            plan,
            "mock",
            None,
            None,
            Utc::now() - Duration::days(400),
            ends_at,
            (plan == "live_cloud").then_some(10),
            (plan == "live_cloud").then_some(2.5),
            true,
            None,
        )
        .await
        .unwrap();
    }

    /// Buy through the API itself: mock checkout, then sandbox complete.
    async fn buy(&self, who: &str, body: Value) -> Value {
        let checkout = self.ok("POST", "/v1/billing/checkout", who, Some(body)).await;
        self.ok(
            "POST",
            "/v1/billing/sandbox/complete",
            who,
            Some(json!({ "checkout_id": checkout["checkout_id"] })),
        )
        .await
    }

    /// A Paddle webhook call, signed with `secret`.
    async fn webhook(&self, secret: &str, body: &str) -> Got {
        let ts = Utc::now().timestamp();
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(format!("{ts}:{body}").as_bytes());
        let signature = format!("ts={ts};h1={}", hex::encode(mac.finalize().into_bytes()));
        self.send_raw("POST", "/v1/billing/webhooks/paddle", &[("Paddle-Signature", signature.as_str())], body)
            .await
    }

    async fn sql(&self, statement: &str) {
        sqlx::query(statement).execute(&self.pool).await.unwrap();
    }

    /// A Paddle checkout for 10 GB / 2.5 Mbps (₹9,000) as `start_checkout`
    /// leaves it once Paddle answered with transaction `txn` — written
    /// through the service's own functions; Paddle is never asked.
    async fn paddle_checkout(&self, account: Uuid, shop: Uuid, txn: &str) -> Uuid {
        let id = Uuid::new_v4();
        let got = db::reserve_checkout(&self.pool, id, account, "live_cloud", "paddle", Some(10), Some(2.5), 1_000_005, Some(shop))
            .await
            .unwrap();
        assert_eq!(got, (1_000_005, 0), "a checkout with no support year to credit");
        db::finish_checkout_start(&self.pool, id, txn, "https://sandbox-checkout.example/none")
            .await
            .unwrap();
        id
    }

    /// A shop's entitlement as its owner reads it (`null`: none).
    async fn entitlement(&self, who: &str, shop: Uuid) -> Value {
        self.ok("GET", &format!("/v1/sync/books/{shop}/status"), who, None).await["entitlement"].clone()
    }

    async fn checkout_status(&self, checkout: Uuid) -> String {
        sqlx::query_scalar("SELECT status FROM billing_checkouts WHERE checkout_id = $1")
            .bind(checkout)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    /// How many payment events with this id are on record.
    async fn events_recorded(&self, event_id: &str) -> (i64, Option<bool>) {
        sqlx::query_as("SELECT count(*), bool_and(processed) FROM billing_events WHERE event_id = $1")
            .bind(event_id)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

/// Billing with the Paddle webhook's signing secret only: no API key, so
/// nothing here can ask Paddle anything.
fn paddle_webhook_only(secret: &str) -> Vec<(&str, &str)> {
    vec![("BILLING_ENABLED", "1"), ("BILLING_MODE", "sandbox"), ("PADDLE_WEBHOOK_SECRET", secret)]
}

/// Paddle set up with dummy keys, its API answered by `paddle` (a loopback
/// stand-in): whatever the service asks Paddle reaches that, never the
/// network.
fn paddle_with_dummy_keys(paddle: &str) -> Vec<(&str, &str)> {
    vec![
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "sandbox"),
        ("PADDLE_API_KEY", "pdl_sdbx_apikey_dummy"),
        ("PADDLE_WEBHOOK_SECRET", "pdl_ntfsec_dummy"),
        ("PADDLE_CLIENT_TOKEN", "test_dummy"),
        ("PADDLE_API_BASE", paddle),
    ]
}

/// A stand-in for Paddle's API on a loopback port. Every request is counted;
/// each is answered with `transaction` (its `id` set to the last part of the
/// path asked for), as `GET /transactions/{id}` would be.
async fn fake_paddle(transaction: Value) -> (String, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let counter = counter.clone();
        let mut data = transaction.clone();
        async move {
            counter.fetch_add(1, Ordering::SeqCst);
            data["id"] = json!(uri.path().rsplit('/').next().unwrap_or(""));
            axum::Json(json!({ "data": data }))
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (base, asked)
}

/// What the service logs at warning level and above, from every thread of
/// this test binary: one global subscriber, set by the first test that asks.
/// A test finds its own lines by an id no other test uses. (A subscriber for
/// the test's own thread missed lines when tests ran side by side: with it
/// the only subscriber, tracing settles whether a log line is on by asking
/// the thread that reaches the line first — another test's thread, which has
/// none, so the line stayed off for good.)
struct Logs(Arc<Mutex<Vec<u8>>>);

struct LogsWriter(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for LogsWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Logs {
    fn capture() -> Logs {
        static KEPT: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
        let kept = KEPT.get_or_init(|| {
            let kept = Arc::new(Mutex::new(Vec::new()));
            let writer = kept.clone();
            let subscriber = tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::WARN)
                .with_writer(move || LogsWriter(writer.clone()))
                .finish();
            tracing::subscriber::set_global_default(subscriber).expect("no other global subscriber in these tests");
            kept
        });
        Logs(kept.clone())
    }

    /// The line that mentions `needle`.
    fn line_with(&self, needle: &str) -> Option<String> {
        let text = String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned();
        text.lines().find(|line| line.contains(needle)).map(str::to_string)
    }
}

/// A Paddle event as its webhook sends it.
fn paddle_event(event_id: &str, event_type: &str, data: Value) -> String {
    json!({ "event_id": event_id, "event_type": event_type, "data": data }).to_string()
}

fn new_event_id() -> String {
    format!("evt_{}", Uuid::new_v4().simple())
}

fn new_transaction_id() -> String {
    format!("txn_01{}", Uuid::new_v4().simple())
}

/// Mail that is never sent (`MAIL_ENABLED` off).
fn quiet_mail() -> MailConfig {
    MailConfig {
        enabled: false,
        from: "noreply@example.test".into(),
        company_name: "Company".into(),
        brand_name: "Brand".into(),
        product_name: "Product".into(),
        account_url: "http://127.0.0.1/account".into(),
                shop_url: "http://127.0.0.1/shop".into(),
        smtp_url: None,
        support_to: "support@example.com".into(),
    }
}

fn someone(role: &str) -> String {
    format!("{role}-{}", Uuid::new_v4().simple())
}

fn days_ago(days: i64) -> DateTime<Utc> {
    Utc::now() - Duration::days(days)
}

/// The contract for every refusal: a JSON object of exactly `error` (a
/// sentence) and `code` (stable, snake_case). Gives back the code.
fn refusal_code(what: &str, got: &Got) -> String {
    let (status, text) = got;
    assert!(!(200..300).contains(status), "{what}: was not refused ({status} {text})");
    let body: Value = serde_json::from_str(text)
        .unwrap_or_else(|_| panic!("{what}: {status} with a body that is not JSON: {text:?}"));
    let object = body
        .as_object()
        .unwrap_or_else(|| panic!("{what}: {status} body is not an object: {text}"));
    let error = object.get("error").and_then(Value::as_str).unwrap_or("");
    let code = object.get("code").and_then(Value::as_str).unwrap_or("");
    assert!(!error.trim().is_empty(), "{what}: {status} without an \"error\" sentence: {text}");
    assert!(!code.is_empty(), "{what}: {status} without a \"code\": {text}");
    assert!(
        code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
        "{what}: code {code:?} is not snake_case"
    );
    assert_eq!(object.len(), 2, "{what}: the refusal carries more than error + code: {text}");
    code.to_string()
}

#[track_caller]
fn refused(what: &str, got: Got, status: u16, code: &str) {
    let got_code = refusal_code(what, &got);
    assert_eq!((got.0, got_code.as_str()), (status, code), "{what}: {}", got.1);
}

/// Every refusal of every route is `{"error", "code"}`. The sync routes used
/// to answer plain text (the app could only show "Cloud HTTP 402"), billing
/// answered without a code, and a database failure sent the database's own
/// words to the client.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_every_refusal_is_json_with_a_code() {
    let api = &Api::start(MOCK_BILLING).await;
    let (owner, stranger) = (someone("owner"), someone("stranger"));
    let (owner, stranger) = (owner.as_str(), stranger.as_str());
    let unpaid = api.shop(owner, Some("Unpaid")).await;
    let theirs = api.shop(stranger, Some("Theirs")).await;
    let nowhere = Uuid::new_v4();
    let any_device = json!({ "device_id": Uuid::new_v4() });
    let push_nothing = json!({ "device_id": Uuid::new_v4(), "events": [] });

    // --- Not signed in: every route but /healthz.
    let b = format!("/v1/sync/books/{unpaid}");
    let routes: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", "/v1/me".into(), None),
        ("GET", "/v1/plans".into(), None),
        ("GET", "/v1/pricing".into(), None),
        ("GET", "/v1/me/subscription".into(), None),
        ("GET", "/v1/billing/config".into(), None),
        ("GET", "/v1/agents/ag_x".into(), None),
        ("GET", "/v1/sales-agent".into(), None),
        ("POST", "/v1/sales-agent".into(), Some(json!({ "books_id": Uuid::nil(), "agent_id": "x" }))),
        ("POST", "/v1/billing/checkout".into(), Some(json!({ "plan_id": "live_cloud" }))),
        ("POST", "/v1/billing/confirm".into(), Some(json!({ "transaction_id": "txn_x" }))),
        ("POST", "/v1/billing/sandbox/complete".into(), Some(json!({ "checkout_id": nowhere }))),
        ("GET", "/v1/sync/books".into(), None),
        ("POST", "/v1/sync/books".into(), Some(json!({}))),
        ("GET", format!("{b}/fingerprint"), None),
        ("POST", format!("{b}/devices"), Some(any_device.clone())),
        ("POST", format!("{b}/lease"), Some(any_device.clone())),
        ("POST", format!("{b}/push"), Some(push_nothing.clone())),
        ("GET", format!("{b}/pull"), None),
        ("GET", format!("{b}/status"), None),
        ("DELETE", b.clone(), None),
    ];
    let as_json = ("Content-Type", "application/json");
    for (method, path, body) in &routes {
        let what = format!("{method} {path} without a token");
        refused(&what, api.send(method, path, None, body.clone()).await, 401, "unauthorized");
        let raw = body.clone().unwrap_or(Value::Null).to_string();
        let got = api
            .send_raw(method, path, &[("Authorization", "Bearer nonsense"), as_json], &raw)
            .await;
        assert!(
            !got.1.contains("header"),
            "{method} {path}: the token library's words reached the client: {}",
            got.1
        );
        refused(&format!("{method} {path} with a bad token"), got, 401, "unauthorized");
    }
    let health = api.send("GET", "/healthz", None, None).await;
    assert_eq!(health.0, 200);
    let health: Value = serde_json::from_str(&health.1).unwrap();
    assert_eq!(health["billing_year"], "prepaid", "the flip script looks for this: {health}");

    // --- No such route, wrong method.
    refused("unknown route", api.send("GET", "/v1/nothing", Some(owner), None).await, 404, "not_found");
    refused("wrong method", api.send("DELETE", "/v1/me", Some(owner), None).await, 405, "method_not_allowed");

    // --- A body or query the route cannot read (statuses as axum gives them).
    let devices = format!("{b}/devices");
    let token = format!("Bearer dev:{owner}:{owner}@example.test");
    let auth = ("Authorization", token.as_str());
    refused("broken JSON", api.send_raw("POST", &devices, &[auth, as_json], "{not json").await, 400, "bad_request");
    refused("a field missing", api.send_raw("POST", &devices, &[auth, as_json], "{}").await, 422, "bad_request");
    refused("no content type", api.send_raw("POST", &devices, &[auth], "{}").await, 415, "bad_request");
    refused(
        "a query that is not a number",
        api.send("GET", &format!("{b}/pull?after_seq=abc"), Some(owner), None).await,
        400,
        "bad_request",
    );

    refused(
        "a path that is not text",
        api.send("GET", "/v1/sync/books/%FF/status", Some(owner), None).await,
        400,
        "bad_request",
    );

    // --- Sync: ids, ownership.
    for (method, tail, body) in [
        ("GET", "/fingerprint", None),
        ("POST", "/devices", Some(any_device.clone())),
        ("POST", "/lease", Some(any_device.clone())),
        ("POST", "/push", Some(push_nothing.clone())),
        ("GET", "/pull", None),
        ("GET", "/status", None),
        ("DELETE", "", None),
    ] {
        for (shop, status, code) in [
            ("not-an-id".to_string(), 400, "bad_request"),
            (nowhere.to_string(), 404, "books_not_found"),
            // another account's shop is "not found", never "exists, not yours"
            (theirs.to_string(), 404, "books_not_found"),
        ] {
            let got = api
                .send(method, &format!("/v1/sync/books/{shop}{tail}"), Some(owner), body.clone())
                .await;
            refused(&format!("{method} …{tail} for {shop}"), got, status, code);
        }
    }
    let ensure = |body: Value| api.send("POST", "/v1/sync/books", Some(owner), Some(body));
    refused("ensure: not an id", ensure(json!({ "books_id": "not-an-id" })).await, 400, "bad_request");
    refused("ensure: another account's shop", ensure(json!({ "books_id": theirs })).await, 409, "books_other_account");
    let post = |path: String, body: Value| async move { api.send("POST", &path, Some(owner), Some(body)).await };
    refused(
        "register: not a device id",
        post(devices.clone(), json!({ "device_id": "till-1" })).await,
        400,
        "bad_request",
    );

    // --- Sync: the entitlement gate.
    refused("unpaid lease", post(format!("{b}/lease"), any_device.clone()).await, 402, "no_entitlement");
    refused("unpaid push", post(format!("{b}/push"), push_nothing.clone()).await, 402, "no_entitlement");
    refused("unpaid pull", api.send("GET", &format!("{b}/pull"), Some(owner), None).await, 402, "no_entitlement");
    let support = api.shop(owner, Some("Support only")).await;
    api.entitle(owner, support, "support_only", Utc::now() + Duration::days(200)).await;
    refused(
        "support-only pull",
        api.send("GET", &format!("/v1/sync/books/{support}/pull"), Some(owner), None).await,
        403,
        "no_live_sync",
    );
    let lapsing = api.shop(owner, Some("Lapsing")).await;
    let l = format!("/v1/sync/books/{lapsing}");
    api.entitle(owner, lapsing, "live_cloud", days_ago(45)).await;
    refused("retrieve-only push", post(format!("{l}/push"), push_nothing.clone()).await, 402, "retrieve_only");
    refused("retrieve-only lease", post(format!("{l}/lease"), any_device.clone()).await, 402, "retrieve_only");
    assert_eq!(
        api.send("GET", &format!("{l}/pull"), Some(owner), None).await.0,
        200,
        "retrieve-only: pull stays open"
    );
    api.entitle(owner, lapsing, "live_cloud", days_ago(70)).await;
    refused("ended pull", api.send("GET", &format!("{l}/pull"), Some(owner), None).await, 402, "ended");
    refused("ended push", post(format!("{l}/push"), push_nothing.clone()).await, 402, "ended");

    // --- Sync: devices, lease, batch — on a paid shop.
    let live = api.shop(owner, Some("Live")).await;
    let v = format!("/v1/sync/books/{live}");
    api.entitle(owner, live, "live_cloud", Utc::now() + Duration::days(300)).await;
    refused(
        "lease for a device never registered",
        post(format!("{v}/lease"), any_device.clone()).await,
        400,
        "device_not_registered",
    );
    refused("lease: not a device id", post(format!("{v}/lease"), json!({ "device_id": "till-1" })).await, 400, "bad_request");
    refused(
        "push: not a device id",
        post(format!("{v}/push"), json!({ "device_id": "till-1", "events": [] })).await,
        400,
        "bad_request",
    );
    let till = api.device(owner, live).await;
    let other = api.device(owner, live).await;
    let gone = api.device(owner, live).await;
    let held = api.ok("POST", &format!("{v}/lease"), owner, Some(json!({ "device_id": till }))).await;
    assert_eq!(held["ok"], json!(true));
    refused(
        "push while another device holds the lease",
        post(format!("{v}/push"), json!({ "device_id": other, "events": [] })).await,
        409,
        "lease_held",
    );
    let too_many: Vec<Value> = (0..201)
        .map(|n| json!({ "event_id": Uuid::new_v4(), "event_type": "sale.finalize", "payload": { "n": n } }))
        .collect();
    refused(
        "201 events in one push",
        post(format!("{v}/push"), json!({ "device_id": till, "events": too_many })).await,
        400,
        "batch_too_large",
    );
    api.sql(&format!("UPDATE devices SET revoked_at = now() WHERE books_id = '{live}' AND device_id = '{gone}'"))
        .await;
    refused("register a revoked device", post(format!("{v}/devices"), json!({ "device_id": gone })).await, 403, "device_revoked");
    refused(
        "push from a revoked device",
        post(format!("{v}/push"), json!({ "device_id": gone, "events": [] })).await,
        403,
        "device_revoked",
    );
    refused(
        "the lease for a revoked device, even stealing",
        post(format!("{v}/lease"), json!({ "device_id": gone, "steal": true })).await,
        403,
        "device_revoked",
    );

    // --- A database failure: logged, never sent.
    let tag = live.simple().to_string();
    api.sql(&format!(
        "CREATE FUNCTION fail_{tag}() RETURNS trigger AS $$ BEGIN RAISE EXCEPTION 'disk full'; END $$ LANGUAGE plpgsql"
    ))
    .await;
    api.sql(&format!(
        "CREATE TRIGGER fail_{tag} BEFORE INSERT ON devices FOR EACH ROW WHEN (NEW.books_id = '{live}') EXECUTE FUNCTION fail_{tag}()"
    ))
    .await;
    let got = post(format!("{v}/devices"), any_device.clone()).await;
    api.sql(&format!("DROP TRIGGER fail_{tag} ON devices")).await;
    assert!(!got.1.contains("disk full"), "the database's words reached the client: {}", got.1);
    refused("a database failure in a sync route", got, 500, "internal");

    // --- Billing: checkout.
    let checkout = |body: Value| api.send("POST", "/v1/billing/checkout", Some(owner), Some(body));
    refused("an offer that is not sold", checkout(json!({ "plan_id": "steady" })).await, 400, "unknown_offer");
    refused("free through checkout", checkout(json!({ "plan_id": "free" })).await, 400, "unknown_offer");
    refused(
        "a provider that does not exist",
        checkout(json!({ "plan_id": "live_cloud", "books_id": unpaid, "provider": "stripe" })).await,
        400,
        "bad_request",
    );
    refused(
        "a provider that is not set up",
        checkout(json!({ "plan_id": "live_cloud", "books_id": unpaid, "provider": "paddle" })).await,
        400,
        "provider_unavailable",
    );
    refused("live cloud without a shop", checkout(json!({ "plan_id": "live_cloud" })).await, 400, "books_id_required");
    refused(
        "a shop id that is not an id",
        checkout(json!({ "plan_id": "live_cloud", "books_id": "my shop" })).await,
        400,
        "invalid_books_id",
    );
    refused(
        "a shop the cloud has never seen",
        checkout(json!({ "plan_id": "live_cloud", "books_id": nowhere })).await,
        400,
        "books_not_registered",
    );
    refused(
        "another account's shop",
        checkout(json!({ "plan_id": "live_cloud", "books_id": theirs })).await,
        400,
        "books_other_account",
    );
    refused(
        "an absurd quota",
        checkout(json!({ "plan_id": "live_cloud", "books_id": unpaid, "quota_gb": 2_000_000 })).await,
        400,
        "price_out_of_range",
    );
    refused(
        "a quota under the minimum",
        checkout(json!({ "plan_id": "live_cloud", "books_id": unpaid, "quota_gb": 1 })).await,
        400,
        "price_out_of_range",
    );
    refused(
        "support_only is not sold on self-serve",
        checkout(json!({ "plan_id": "support_only", "books_id": live })).await,
        400,
        "unknown_offer",
    );
    refused(
        "support_only still refused when a shop already has support",
        checkout(json!({ "plan_id": "support_only", "books_id": support })).await,
        400,
        "unknown_offer",
    );

    // --- Billing: sandbox complete, confirm, webhook.
    let complete = |who: &'static str, id: Value| {
        let who = if who == "owner" { owner } else { stranger };
        api.send("POST", "/v1/billing/sandbox/complete", Some(who), Some(json!({ "checkout_id": id })))
    };
    refused("complete: not an id", complete("owner", json!("c1")).await, 400, "bad_request");
    refused("complete: unknown checkout", complete("owner", json!(nowhere)).await, 400, "checkout_not_found");
    let pending = api
        .ok("POST", "/v1/billing/checkout", owner, Some(json!({ "plan_id": "live_cloud", "books_id": unpaid })))
        .await["checkout_id"]
        .clone();
    refused(
        "complete: another account's checkout",
        complete("stranger", pending.clone()).await,
        400,
        "checkout_other_account",
    );
    refused(
        "confirm without Paddle",
        post("/v1/billing/confirm".into(), json!({ "transaction_id": "txn_01hv8gq3318ktkfengj2r75gfx" })).await,
        503,
        "provider_unavailable",
    );
    refused(
        "the Paddle webhook without Paddle",
        api.send("POST", "/v1/billing/webhooks/paddle", None, Some(json!({}))).await,
        503,
        "provider_unavailable",
    );

    // --- A database failure while a payment is activated (502 as before).
    api.sql(&format!(
        "CREATE TRIGGER fail_{tag} BEFORE INSERT ON shop_entitlements FOR EACH ROW WHEN (NEW.books_id = '{unpaid}') EXECUTE FUNCTION fail_{tag}()"
    ))
    .await;
    let got = complete("owner", pending.clone()).await;
    api.sql(&format!("DROP TRIGGER fail_{tag} ON shop_entitlements")).await;
    api.sql(&format!("DROP FUNCTION fail_{tag}()")).await;
    assert!(!got.1.contains("disk full"), "the database's words reached the client: {}", got.1);
    refused("a database failure while activating", got, 502, "gateway");
    // Nothing was left behind: the same call now activates.
    let done = complete("owner", pending.clone()).await;
    assert_eq!(done.0, 200, "{}", done.1);
    assert_eq!(serde_json::from_str::<Value>(&done.1).unwrap()["plan_id"], json!("live_cloud"));

    // --- Billing switched off.
    let off = Api::start(&[("BILLING_ENABLED", "0")]).await;
    let off_post = |path: &'static str, who: Option<&'static str>, body: Value| {
        let who = who.map(|_| owner);
        off.send("POST", path, who, Some(body))
    };
    refused(
        "checkout, billing off",
        off_post("/v1/billing/checkout", Some("owner"), json!({ "plan_id": "live_cloud", "books_id": unpaid })).await,
        503,
        "billing_disabled",
    );
    refused(
        "confirm, billing off",
        off_post("/v1/billing/confirm", Some("owner"), json!({ "transaction_id": "txn_x" })).await,
        503,
        "billing_disabled",
    );
    refused(
        "complete, billing off",
        off_post("/v1/billing/sandbox/complete", Some("owner"), json!({ "checkout_id": nowhere })).await,
        503,
        "billing_disabled",
    );
    refused("webhook, billing off", off_post("/v1/billing/webhooks/paddle", None, json!({})).await, 503, "billing_disabled");

    // --- The Paddle webhook, with a signing secret only (no API key: nothing
    // here can reach Paddle).
    let secret = "pdl_ntfsec_test";
    let hooked = Api::start(&[
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "sandbox"),
        ("PADDLE_WEBHOOK_SECRET", secret),
    ])
    .await;
    let hook = "/v1/billing/webhooks/paddle";
    refused("webhook without a signature", hooked.send_raw("POST", hook, &[], "{}").await, 400, "bad_request");
    let got = hooked
        .send_raw("POST", hook, &[("Paddle-Signature", "ts=1700000000;h1=00")], "{}")
        .await;
    assert!(!got.1.contains("tolerance"), "why a signature failed is for the log: {}", got.1);
    refused("webhook with a stale signature", got, 400, "bad_request");
    refused("a signed body that is not JSON", hooked.webhook(secret, "not json").await, 400, "bad_request");
    let no_id = json!({ "event_type": "transaction.completed", "data": { "id": new_transaction_id() } }).to_string();
    refused("a signed payment event without an id", hooked.webhook(secret, &no_id).await, 400, "bad_request");
    // A signed payment event is not refused for what its custom_data names
    // (an offer that is not sold, a shop never seen): custom_data is not
    // read. Without a checkout of this service it is answered 200 and
    // changes nothing (pg_a_payment_no_checkout_carries_activates_nothing);
    // confirm's refusals are in pg_confirm_asks_paddle_only_about_its_own_checkouts.
    for (plan, shop) in [("custom", unpaid), ("live_cloud", nowhere)] {
        let body = paddle_event(
            &new_event_id(),
            "transaction.completed",
            json!({ "id": new_transaction_id(), "custom_data": { "account_id": Uuid::new_v4(), "plan_id": plan, "books_id": shop } }),
        );
        let got = hooked.webhook(secret, &body).await;
        assert_eq!(got.0, 200, "a payment no checkout carries ({plan}): {}", got.1);
    }
}

/// A shop's entitlement is readable — by its owner, whatever its state, and
/// by no one else. Nothing returned it before: `/v1/me/subscription` is the
/// account's last checkout, not a shop.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_shop_reads_its_own_entitlement() {
    let api = &Api::start(MOCK_BILLING).await;
    let (owner, stranger) = (someone("owner"), someone("stranger"));
    let (owner, stranger) = (owner.as_str(), stranger.as_str());
    let paid = api.shop(owner, Some("Paid")).await;
    let unpaid = api.shop(owner, Some("Unpaid")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": paid, "quota_gb": 20, "speed_mbps": 3.0 }))
        .await;

    let find = |list: &Value, shop: Uuid| -> Value {
        list["books"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["books_id"] == json!(shop))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let list = api.ok("GET", "/v1/sync/books", owner, None).await;
    assert_eq!(list["books"].as_array().unwrap().len(), 2);
    let book = find(&list, paid);
    assert_eq!(book["display_name"], json!("Paid"));
    let ent = &book["entitlement"];
    assert_eq!(ent["plan_id"], json!("live_cloud"), "the list does not carry the shop's entitlement: {book}");
    assert_eq!(ent["includes_live_cloud"], json!(true));
    assert_eq!(ent["includes_support"], json!(true));
    assert_eq!(ent["state"], json!("live"));
    assert_eq!(ent["quota_gb"], json!(20));
    // Speed is not sold since 2026-12-21: what was sent is stored as 2.5.
    assert_eq!(ent["speed_mbps"], json!(2.5));
    let ends = DateTime::parse_from_rfc3339(ent["ends_at"].as_str().expect("ends_at")).unwrap();
    assert!(ends.with_timezone(&Utc) > Utc::now() + Duration::days(360));
    assert_eq!(ent.as_object().unwrap().len(), 7, "{ent}");
    assert_eq!(book["messaging_allowed"], json!(true));
    // The shop nothing was bought for: null, and it says so.
    let book = find(&list, unpaid);
    assert!(book.as_object().unwrap().contains_key("entitlement"), "{book}");
    assert_eq!(book["entitlement"], Value::Null);
    assert_eq!(book["messaging_allowed"], json!(false));

    // Status carries the same, and the shop's name.
    let status = api.ok("GET", &format!("/v1/sync/books/{paid}/status"), owner, None).await;
    assert_eq!(status["entitlement"], find(&list, paid)["entitlement"]);
    assert_eq!(status["messaging_allowed"], json!(true));
    assert_eq!(status["display_name"], json!("Paid"));
    assert_eq!(status["books_id"], json!(paid));
    for kept in ["event_count", "head_seq", "has_data", "quarantine_count", "lease"] {
        assert!(status.as_object().unwrap().contains_key(kept), "status lost {kept}: {status}");
    }
    let status = api.ok("GET", &format!("/v1/sync/books/{unpaid}/status"), owner, None).await;
    assert_eq!(status["entitlement"], Value::Null);
    assert_eq!(status["messaging_allowed"], json!(false));
    assert_eq!(status["display_name"], json!("Unpaid"));

    // Another account sees neither shop, and cannot ask about one.
    let theirs = api.ok("GET", "/v1/sync/books", stranger, None).await;
    assert_eq!(theirs["books"], json!([]));
    for shop in [paid, unpaid] {
        refused(
            "status of another account's shop",
            api.send("GET", &format!("/v1/sync/books/{shop}/status"), Some(stranger), None).await,
            404,
            "books_not_found",
        );
    }

    // After the term: each window is named, and reading stays open.
    for (ended_days_ago, state, messaging) in [(20, "grace", true), (45, "retrieve_only", false), (70, "ended", false)] {
        api.entitle(owner, paid, "live_cloud", days_ago(ended_days_ago)).await;
        let book = find(&api.ok("GET", "/v1/sync/books", owner, None).await, paid);
        assert_eq!(book["entitlement"]["state"], json!(state), "{ended_days_ago} days after the end");
        assert_eq!(book["messaging_allowed"], json!(messaging), "{state}");
        let status = api.ok("GET", &format!("/v1/sync/books/{paid}/status"), owner, None).await;
        assert_eq!(status["entitlement"]["state"], json!(state));
        assert_eq!(status["messaging_allowed"], json!(messaging));
    }

    // Legacy support_only entitlement (no longer sold): live term, no sync, no messaging.
    api.entitle(owner, unpaid, "support_only", Utc::now() + Duration::days(200)).await;
    let book = find(&api.ok("GET", "/v1/sync/books", owner, None).await, unpaid);
    let ent = &book["entitlement"];
    assert_eq!(
        (&ent["plan_id"], &ent["includes_live_cloud"], &ent["includes_support"], &ent["state"]),
        (&json!("support_only"), &json!(false), &json!(true), &json!("live"))
    );
    assert_eq!((&ent["quota_gb"], &ent["speed_mbps"]), (&Value::Null, &Value::Null));
    assert_eq!(book["messaging_allowed"], json!(false));
}

/// `POST /v1/sync/books` keeps the shop's name: stored when given, real and
/// different; never blanked, never longer than 120 characters, never by
/// another account.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_ensure_stores_a_changed_shop_name() {
    let api = &Api::start(MOCK_BILLING).await;
    let (owner, stranger) = (someone("owner"), someone("stranger"));
    let (owner, stranger) = (owner.as_str(), stranger.as_str());

    // A new shop: the name as a person would read it.
    let shop = api.shop(owner, Some("  Tea Stall  ")).await;
    assert_eq!(api.shop_row(shop).await.0.as_deref(), Some("Tea Stall"));
    // A new shop with no real name has none.
    let blank = api.shop(owner, Some("   ")).await;
    assert_eq!(api.shop_row(blank).await.0, None);

    // No name, an empty one, spaces, the same one: nothing changes.
    let before = api.shop_row(shop).await;
    for name in [Value::Null, json!(""), json!("   "), json!("Tea Stall"), json!(" Tea Stall ")] {
        let got = api.ensure(owner, shop, name.clone()).await;
        assert_eq!(got.0, 200, "{}", got.1);
        assert_eq!(serde_json::from_str::<Value>(&got.1).unwrap()["created"], json!(false));
        assert_eq!(api.shop_row(shop).await, before, "ensure with name {name} changed the shop's row");
    }

    // A different name is stored.
    assert_eq!(api.ensure(owner, shop, json!("Tea Stall & Snacks")).await.0, 200);
    let after = api.shop_row(shop).await;
    assert_eq!(after.0.as_deref(), Some("Tea Stall & Snacks"));
    assert!(after.1 > before.1);
    let list = api.ok("GET", "/v1/sync/books", owner, None).await;
    let names: Vec<&Value> = list["books"].as_array().unwrap().iter().map(|b| &b["display_name"]).collect();
    assert!(names.contains(&&json!("Tea Stall & Snacks")), "{names:?}");

    // 120 characters at most — characters, not bytes.
    assert_eq!(api.ensure(owner, shop, json!("x".repeat(200))).await.0, 200);
    assert_eq!(api.shop_row(shop).await.0.unwrap(), "x".repeat(120));
    assert_eq!(api.ensure(owner, shop, json!("ચ".repeat(130))).await.0, 200);
    assert_eq!(api.shop_row(shop).await.0.unwrap(), "ચ".repeat(120));

    // Another account changes nothing.
    refused(
        "ensure by another account",
        api.ensure(stranger, shop, json!("Mine now")).await,
        409,
        "books_other_account",
    );
    assert_eq!(api.shop_row(shop).await.0.unwrap(), "ચ".repeat(120));
}

/// Orientation is gated on the shop's entitlement: `fingerprint` like pull.
/// Registering (ensure, device) and reading the state (list, status) stay
/// open — a shop registers before it can buy, and has to learn it is unpaid.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_fingerprint_is_gated_like_pull() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let shop = api.shop(owner, Some("Shop")).await;
    let b = format!("/v1/sync/books/{shop}");
    let path = format!("{b}/fingerprint");
    let fingerprint = || api.send("GET", &path, Some(owner), None);

    // Unpaid: registering and reading are open, orientation is not.
    api.device(owner, shop).await;
    api.ok("GET", "/v1/sync/books", owner, None).await;
    api.ok("GET", &format!("{b}/status"), owner, None).await;
    refused("fingerprint of an unpaid shop", fingerprint().await, 402, "no_entitlement");

    api.entitle(owner, shop, "support_only", Utc::now() + Duration::days(100)).await;
    refused("fingerprint of a support-only shop", fingerprint().await, 403, "no_live_sync");

    api.entitle(owner, shop, "live_cloud", Utc::now() + Duration::days(100)).await;
    let got = fingerprint().await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(serde_json::from_str::<Value>(&got.1).unwrap()["has_data"], json!(false));
    api.entitle(owner, shop, "live_cloud", days_ago(20)).await;
    assert_eq!(fingerprint().await.0, 200, "grace");
    // Retrieve-only: the shop may still orient (and pull).
    api.entitle(owner, shop, "live_cloud", days_ago(45)).await;
    assert_eq!(fingerprint().await.0, 200, "retrieve-only");
    api.entitle(owner, shop, "live_cloud", days_ago(70)).await;
    refused("fingerprint after the end", fingerprint().await, 402, "ended");
    // Still open after the end.
    api.ok("GET", &format!("{b}/status"), owner, None).await;
    api.device(owner, shop).await;
}

/// A push is the device's work, so the device must be registered for **this**
/// shop (the lease already asks that). A push from a device id the shop has
/// never seen used to be stored, and its lease renewal then failed silently
/// on the (shop, device) key.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_push_from_an_unregistered_device_is_refused() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let shop = api.shop(owner, Some("Shop")).await;
    let other_shop = api.shop(owner, Some("Other shop")).await;
    api.entitle(owner, shop, "live_cloud", Utc::now() + Duration::days(300)).await;
    api.entitle(owner, other_shop, "live_cloud", Utc::now() + Duration::days(300)).await;
    let push = format!("/v1/sync/books/{shop}/push");
    let one_event = |device: Uuid| {
        json!({ "device_id": device, "events": [
            { "event_id": Uuid::new_v4(), "event_type": "sale.finalize", "payload": { "n": 1 } }
        ] })
    };
    let events_held = || async {
        let fp = api.ok("GET", &format!("/v1/sync/books/{shop}/fingerprint"), owner, None).await;
        fp["event_count"].as_i64().unwrap()
    };

    // Never registered anywhere.
    let stranger = Uuid::new_v4();
    refused(
        "push from a device never registered",
        api.send("POST", &push, Some(owner), Some(one_event(stranger))).await,
        400,
        "device_not_registered",
    );
    // Registered for another shop of the same account only.
    let elsewhere = api.device(owner, other_shop).await;
    refused(
        "push from a device registered for another shop",
        api.send("POST", &push, Some(owner), Some(one_event(elsewhere))).await,
        400,
        "device_not_registered",
    );
    assert_eq!(events_held().await, 0, "a refused push stored nothing");

    // Registered here: stored, and the push renews this device's lease.
    let till = api.device(owner, shop).await;
    let pushed = api.ok("POST", &push, owner, Some(one_event(till))).await;
    assert_eq!(pushed["accepted"], json!(1));
    assert_eq!(events_held().await, 1);
    let holder: Uuid = sqlx::query_scalar("SELECT device_id FROM writer_leases WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(holder, till, "the push renewed the lease for the device that pushed");
}

/// A shop live for 300 days, its path, and `n` devices registered for it.
async fn live_shop(api: &Api, owner: &str, devices: usize) -> (Uuid, String, Vec<Uuid>) {
    let shop = api.shop(owner, Some("Shop")).await;
    api.entitle(owner, shop, "live_cloud", Utc::now() + Duration::days(300)).await;
    let mut ids = Vec::new();
    for _ in 0..devices {
        ids.push(api.device(owner, shop).await);
    }
    (shop, format!("/v1/sync/books/{shop}"), ids)
}

/// A new event as a till pushes it.
fn sale(n: i64) -> Value {
    json!({ "event_id": Uuid::new_v4(), "event_type": "sale.finalize", "payload": { "n": n } })
}

/// The event ids a push's answer names as quarantined.
fn held(answer: &Value) -> Vec<String> {
    answer["quarantined_ids"]
        .as_array()
        .unwrap_or_else(|| panic!("no quarantined_ids in {answer}"))
        .iter()
        .map(|id| id.as_str().unwrap().to_string())
        .collect()
}

/// An event's id as the till sent it.
fn id_of(event: &Value) -> String {
    event["event_id"].as_str().unwrap().to_string()
}

/// A push's answer: accepted, duplicates, quarantined.
fn counts(answer: &Value) -> (i64, i64, i64) {
    let n = |key: &str| answer[key].as_i64().unwrap_or_else(|| panic!("no {key} in {answer}"));
    (n("accepted"), n("duplicates"), n("quarantined"))
}

/// The shop's diary: how many events, and its highest seq.
async fn diary(api: &Api, shop: Uuid) -> (i64, i64) {
    sqlx::query_as("SELECT count(*), COALESCE(max(seq), 0) FROM book_events WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap()
}

/// Another writer of a shop's diary — a long push, or a destroy — holding
/// the shop's diary lock, on a connection of its own (not one of the API's,
/// as a psql session would).
struct DiaryHolder {
    tx: sqlx::Transaction<'static, sqlx::Postgres>,
    /// Its session, for `pg_blocking_pids`.
    pid: i32,
}

impl DiaryHolder {
    async fn take(shop: Uuid) -> DiaryHolder {
        let url = std::env::var("KHAYNJO_TEST_DATABASE_URL").unwrap();
        let own = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .unwrap();
        let mut tx = own.begin().await.unwrap();
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(db::shop_diary_lock_key(shop))
            .execute(&mut *tx)
            .await
            .unwrap();
        let pid = sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *tx).await.unwrap();
        DiaryHolder { tx, pid }
    }

    /// How many sessions wait inside the database for a lock this holder
    /// holds (another test's waits are not counted).
    async fn waiting_on_it(&self, pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid))")
            .bind(self.pid)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn release(self) {
        self.tx.rollback().await.unwrap();
    }
}

/// A revoked device's lease stops no one. Revocation is done by hand; the
/// revoked device used to keep the lease (asking again with `steal`), and
/// every other device's push was refused 409 `lease_held`.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_revoked_devices_lease_stops_no_one() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 2).await;
    let (gone, till) = (ids[0], ids[1]);
    let lease = |device: Uuid| json!({ "device_id": device });
    assert_eq!(api.ok("POST", &format!("{b}/lease"), owner, Some(lease(gone))).await["ok"], json!(true));
    api.sql(&format!("UPDATE devices SET revoked_at = now() WHERE books_id = '{shop}' AND device_id = '{gone}'"))
        .await;

    let got = api
        .send("POST", &format!("{b}/push"), Some(owner), Some(json!({ "device_id": till, "events": [sale(1)] })))
        .await;
    assert_eq!(got.0, 200, "a revoked device's lease refused another device's push: {}", got.1);
    let holder: Uuid = sqlx::query_scalar("SELECT device_id FROM writer_leases WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(holder, till, "the push took the revoked device's lease");

    // Asking for it is not a steal either.
    api.sql(&format!(
        "UPDATE writer_leases SET device_id = '{gone}', expires_at = now() + interval '60 seconds' WHERE books_id = '{shop}'"
    ))
    .await;
    let taken = api.ok("POST", &format!("{b}/lease"), owner, Some(lease(till))).await;
    assert_eq!((&taken["ok"], &taken["stolen"]), (&json!(true), &json!(false)), "{taken}");
}

/// A shop's usage row: stored, sent new, sent copy, storage alert, copy alert.
async fn usage_row(api: &Api, shop: Uuid) -> (i64, i64, i64, i16, i16) {
    sqlx::query_as(
        "SELECT stored_bytes, sent_new_bytes, sent_copy_bytes, storage_alert_level, copy_alert_level \
         FROM shop_usage WHERE books_id = $1",
    )
    .bind(shop)
    .fetch_one(&api.pool)
    .await
    .unwrap()
}

/// Wait (up to 3 s) for the alert check that runs after an answer.
async fn alert_levels(api: &Api, shop: Uuid, want: (i16, i16)) -> (i16, i16) {
    let mut got = (0, 0);
    for _ in 0..30 {
        let row = usage_row(api, shop).await;
        got = (row.3, row.4);
        if got == want {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    got
}

/// Metering (owner plan 2026-12-21): pushes count stored bytes, pulls count
/// what was sent (new changes apart from copies of older history), the
/// status shows both, limits alert and never refuse, a renewal starts a new
/// allowance year, and destroying the copy empties storage only.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_usage_is_metered_and_never_refuses() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let events = [sale(1), sale(2), sale(3)];
    let push = json!({ "device_id": ids[0], "events": events });
    // `{"n": 1}` is 8 bytes as stored, plus 200 for the row.
    let one = 8 + crate::usage::EVENT_OVERHEAD_BYTES;
    assert_eq!(counts(&api.ok("POST", &format!("{b}/push"), owner, Some(push.clone())).await), (3, 0, 0));
    assert_eq!(usage_row(api, shop).await.0, 3 * one);
    // A duplicate stores nothing more.
    assert_eq!(counts(&api.ok("POST", &format!("{b}/push"), owner, Some(push.clone())).await), (0, 3, 0));
    let status = api.ok("GET", &format!("{b}/status"), owner, None).await;
    let usage = &status["usage"];
    assert_eq!(usage["stored_bytes"], json!(3 * one), "{status}");
    assert_eq!(usage["quota_bytes"], json!(10 * crate::usage::GB));
    assert_eq!(usage["copy_allowance_bytes"], json!(40 * crate::usage::GB));
    assert_eq!((&usage["storage_level"], &usage["copies_slowed"]), (&json!(0), &json!(false)));

    // Fresh changes are normal sync.
    let pulled = api.ok("GET", &format!("{b}/pull?after_seq=0"), owner, None).await;
    assert_eq!(pulled["events"].as_array().unwrap().len(), 3);
    assert_eq!(usage_row(api, shop).await, (3 * one, 3 * one, 0, 0, 0));
    // Older history sent again is a copy.
    api.sql(&format!("UPDATE book_events SET received_at = now() - interval '40 days' WHERE books_id = '{shop}'"))
        .await;
    api.ok("GET", &format!("{b}/pull?after_seq=0"), owner, None).await;
    assert_eq!(usage_row(api, shop).await.2, 3 * one);

    // Past the allowance: still sent (slowed), and alerted.
    let allowance = 40 * crate::usage::GB;
    api.sql(&format!("UPDATE shop_usage SET sent_copy_bytes = {} WHERE books_id = '{shop}'", allowance - 1))
        .await;
    let got = api.send("GET", &format!("{b}/pull?after_seq=0"), Some(owner), None).await;
    assert_eq!(got.0, 200, "a copy past the allowance was refused: {}", got.1);
    assert_eq!(serde_json::from_str::<Value>(&got.1).unwrap()["events"].as_array().unwrap().len(), 3);
    assert_eq!(alert_levels(api, shop, (0, 100)).await, (0, 100));
    let status = api.ok("GET", &format!("{b}/status"), owner, None).await;
    assert_eq!((&status["usage"]["copy_level"], &status["usage"]["copies_slowed"]), (&json!(100), &json!(true)));

    // Over the storage quota: the push is stored all the same, and alerted.
    api.sql(&format!("UPDATE shop_usage SET stored_bytes = {} WHERE books_id = '{shop}'", 10 * crate::usage::GB))
        .await;
    let more = json!({ "device_id": ids[0], "events": [sale(4)] });
    assert_eq!(counts(&api.ok("POST", &format!("{b}/push"), owner, Some(more)).await), (1, 0, 0));
    assert_eq!(alert_levels(api, shop, (100, 100)).await, (100, 100));

    // A renewal starts a new allowance year.
    api.sql(&format!("UPDATE shop_entitlements SET ends_at = ends_at + interval '365 days' WHERE books_id = '{shop}'"))
        .await;
    api.ok("GET", &format!("{b}/pull?after_seq=0"), owner, None).await;
    let row = usage_row(api, shop).await;
    assert_eq!((row.2, row.4), (3 * one, 0), "the new year's copies start from this pull: {row:?}");

    // Destroying the cloud copy empties storage; what was sent still counts.
    api.ok("DELETE", &b, owner, None).await;
    let row = usage_row(api, shop).await;
    assert_eq!((row.0, row.2), (0, 3 * one));
    // The storage alert falls back with it at the next check.
    let till = api.device(owner, shop).await;
    let again = json!({ "device_id": till, "events": [sale(5)] });
    assert_eq!(counts(&api.ok("POST", &format!("{b}/push"), owner, Some(again)).await), (1, 0, 0));
    assert_eq!(alert_levels(api, shop, (0, 0)).await, (0, 0));
}

/// One shop's pushes take turns: a push waits for the shop's diary lock and
/// stores its batch in one transaction, so a pull never skips an event. Each
/// event used to be an insert of its own: two pushes for one shop at once
/// could commit seq 101 before seq 100, and a device that pulled in between
/// moved its cursor past 100 for good.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_one_shops_pushes_take_turns() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let body = json!({ "device_id": ids[0], "events": [sale(1), sale(2), sale(3)] });

    // Another writer holds the shop's diary lock, as a push of the shop would.
    let other_push = DiaryHolder::take(shop).await;

    let path = format!("{b}/push");
    let mut push = std::pin::pin!(api.send("POST", &path, Some(owner), Some(body)));
    let early = tokio::time::timeout(std::time::Duration::from_millis(300), &mut push).await;
    assert!(early.is_err(), "the push did not wait for the shop's diary lock: {early:?}");
    assert_eq!(diary(api, shop).await.0, 0, "the waiting push stored something");

    other_push.release().await;
    let (status, text) = tokio::time::timeout(std::time::Duration::from_secs(10), push)
        .await
        .expect("the push did not finish once the lock was free");
    assert_eq!(status, 200, "{text}");
    let answer: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(counts(&answer), (3, 0, 0), "{answer}");
    let (events, head) = diary(api, shop).await;
    assert_eq!(events, 3, "the push's events are not in the diary");
    assert_eq!(answer["head_seq"], json!(head));
}

/// A push the shop would refuse is refused at once, not in its turn: a
/// device never registered, a revoked one, one without the lease while
/// another device holds it. Those refusals came only once the push held the
/// shop's diary lock — a push to be refused queued with the others, holding
/// a connection while it waited.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_push_to_be_refused_does_not_wait_for_the_shops_turn() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 3).await;
    let (till, other, gone) = (ids[0], ids[1], ids[2]);
    let leased = api.ok("POST", &format!("{b}/lease"), owner, Some(json!({ "device_id": till }))).await;
    assert_eq!(leased["ok"], json!(true), "{leased}");
    api.sql(&format!("UPDATE devices SET revoked_at = now() WHERE books_id = '{shop}' AND device_id = '{gone}'"))
        .await;

    let holder = DiaryHolder::take(shop).await;
    let path = format!("{b}/push");
    for (what, device, status, code) in [
        ("a device never registered", Uuid::new_v4(), 400, "device_not_registered"),
        ("a revoked device", gone, 403, "device_revoked"),
        ("a device without the lease", other, 409, "lease_held"),
    ] {
        let body = json!({ "device_id": device, "events": [sale(1)] });
        let got = tokio::time::timeout(std::time::Duration::from_secs(2), api.send("POST", &path, Some(owner), Some(body)))
            .await
            .unwrap_or_else(|_| panic!("{what}: the push waited for the shop's turn only to be refused"));
        refused(what, got, status, code);
    }
    holder.release().await;
    assert_eq!(diary(api, shop).await.0, 0);
}

/// Pushes waiting for their shop's turn hold none of the pool's
/// connections, so the rest of the service goes on. Each waiting push used
/// to hold one for as long as the wait took: ten pushes of one shop held
/// all ten, and every other request of every account failed after 30 s
/// (500 `internal`, the pool timed out).
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_pushes_waiting_for_their_turn_leave_the_service_free() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let holder = DiaryHolder::take(shop).await;

    // Twelve pushes of the shop arrive while another writer holds its diary
    // — more than the pool's ten connections.
    let mut pushes = tokio::task::JoinSet::new();
    for n in 0..12i64 {
        let request = api
            .http
            .post(format!("{}{b}/push", api.base))
            .header("Authorization", format!("Bearer dev:{owner}:{owner}@example.test"))
            .json(&json!({ "device_id": ids[0], "events": [sale(n)] }));
        pushes.spawn(async move {
            let res = request.send().await.unwrap();
            (res.status().as_u16(), res.text().await.unwrap())
        });
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Another account is served meanwhile, and no push waits inside the database.
    let stranger = someone("stranger");
    let me = tokio::time::timeout(std::time::Duration::from_secs(3), api.send("GET", "/v1/me", Some(&stranger), None))
        .await
        .expect("another account's request waited 3 s while one shop's pushes waited for their turn");
    assert_eq!(me.0, 200, "{}", me.1);
    assert_eq!(
        holder.waiting_on_it(&api.pool).await,
        0,
        "a push waits for the shop's turn inside the database, holding a connection"
    );

    // Once the diary is free, each push has its turn.
    holder.release().await;
    while let Some(done) = pushes.join_next().await {
        let (status, text) = done.unwrap();
        assert_eq!(status, 200, "{text}");
        assert_eq!(counts(&serde_json::from_str(&text).unwrap()), (1, 0, 0), "{text}");
    }
    assert_eq!(diary(api, shop).await.0, 12);
}

/// A push or a destroy that does not get its shop's turn within the wait
/// (5 s) is told the shop is busy — 503 `shop_busy`, with Retry-After — and
/// changes nothing; it tries again later. Both used to wait for as long as
/// the other writer took.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_writer_that_does_not_get_its_turn_is_told_the_shop_is_busy() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let push = |n: i64| {
        api.http
            .post(format!("{}{b}/push", api.base))
            .header("Authorization", format!("Bearer dev:{owner}:{owner}@example.test"))
            .json(&json!({ "device_id": ids[0], "events": [sale(n)] }))
            .send()
    };
    assert_eq!(push(1).await.unwrap().status().as_u16(), 200);

    let holder = DiaryHolder::take(shop).await;
    let started = std::time::Instant::now();
    let (pushed, destroyed) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(push(2), api.send("DELETE", &b, Some(owner), None))
    })
    .await
    .expect("a writer kept waiting for the shop's turn");
    let pushed = pushed.unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_secs(4), "gave up after {:?}", started.elapsed());
    let retry_after = pushed.headers().get("retry-after").map(|v| v.to_str().unwrap().to_string());
    let pushed = (pushed.status().as_u16(), pushed.text().await.unwrap());
    refused("a push that did not get its turn", pushed, 503, "shop_busy");
    assert!(retry_after.as_deref().is_some_and(|s| s.parse::<u32>().is_ok()), "no Retry-After: {retry_after:?}");
    refused("a destroy that did not get its turn", destroyed, 503, "shop_busy");
    holder.release().await;
    assert_eq!(diary(api, shop).await.0, 1, "a writer that was told the shop is busy changed the diary");

    // The shop is free again: both go through.
    assert_eq!(push(3).await.unwrap().status().as_u16(), 200);
    assert_eq!(api.ok("DELETE", &b, owner, None).await["destroyed"], json!(true));
    assert_eq!(diary(api, shop).await.0, 0);
}

/// A push stores its batch in one transaction, and an event the database
/// will not take is quarantined in a savepoint: the rest of the batch is
/// stored all the same. A text with a NUL is one (Postgres keeps no NUL in
/// text, nor `\u0000` in jsonb); a payload that jsonb refuses cannot even be
/// kept in quarantine, and the push goes on.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_an_event_that_cannot_be_stored_is_quarantined_and_the_batch_goes_on() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let (path, till) = (format!("{b}/push"), ids[0]);
    let path = path.as_str();
    let push = |events: Vec<Value>| async move {
        api.ok("POST", path, owner, Some(json!({ "device_id": till, "events": events }))).await
    };
    let nul_text = json!({ "event_id": Uuid::new_v4(), "event_type": "sale.finalize", "hlc": "12\u{0}34", "payload": { "n": 2 } });
    let nul_payload = json!({ "event_id": Uuid::new_v4(), "event_type": "sale.finalize", "payload": { "note": "a\u{0}b" } });
    let first = sale(1);
    let batch = vec![first.clone(), nul_text, sale(3), nul_payload, sale(5)];

    let answer = push(batch.clone()).await;
    assert_eq!(counts(&answer), (3, 0, 2), "{answer}");
    // Which two, so the till can set them aside and mark the rest sent.
    assert_eq!(held(&answer), vec![id_of(&batch[1]), id_of(&batch[3])]);
    let (events, head) = diary(api, shop).await;
    assert_eq!(events, 3, "the events around the ones that failed were not stored");
    assert_eq!(answer["head_seq"], json!(head));
    let reasons = || async {
        sqlx::query_scalar::<_, String>("SELECT reason FROM event_quarantine WHERE books_id = $1 ORDER BY created_at, reason")
            .bind(shop)
            .fetch_all(&api.pool)
            .await
            .unwrap()
    };
    assert_eq!(reasons().await, vec!["insert_failed".to_string()], "the copy that can be kept is in quarantine");

    // The same batch again: three duplicates, the same two quarantined.
    let again = push(batch.clone()).await;
    assert_eq!(counts(&again), (0, 3, 2));
    assert_eq!(held(&again), vec![id_of(&batch[1]), id_of(&batch[3])]);
    // An event id the diary holds, with another payload: quarantined, the first write kept.
    let mut changed = first.clone();
    changed["payload"] = json!({ "n": 99 });
    let mismatch = push(vec![changed, sale(6)]).await;
    assert_eq!(counts(&mismatch), (1, 0, 1));
    assert_eq!(held(&mismatch), vec![id_of(&first)]);
    // An id that is not a uuid, or no event type: named as the till sent them.
    let odd = json!({ "event_id": " not-a-uuid ", "event_type": "sale.finalize", "payload": { "n": 7 } });
    let untyped = json!({ "event_id": Uuid::new_v4(), "event_type": " ", "payload": { "n": 8 } });
    let answer = push(vec![odd, untyped.clone(), sale(9)]).await;
    assert_eq!(counts(&answer), (1, 0, 2));
    assert_eq!(held(&answer), vec![" not-a-uuid ".to_string(), id_of(&untyped)]);
    // Nothing held: the list is there, empty.
    assert!(held(&push(vec![sale(10)]).await).is_empty());
    let kept: Value = sqlx::query_scalar("SELECT payload_json FROM book_events WHERE books_id = $1 AND event_id = $2")
        .bind(shop)
        .bind(Uuid::parse_str(first["event_id"].as_str().unwrap()).unwrap())
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(kept, json!({ "n": 1 }));
    assert!(reasons().await.contains(&"payload_mismatch".to_string()));
    assert_eq!(diary(api, shop).await.0, 6);
}

/// Paddle's word that a payment completed activates nothing by itself: only
/// the payment of a checkout this service made does. A payment's
/// custom_data used to be enough — any completed payment of the seller
/// account (a buyer writes custom_data in Paddle.js) bought live cloud, of
/// any size, for the shop it named.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_payment_no_checkout_carries_activates_nothing() {
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let account = api.account_id(owner).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let named = json!({
        "account_id": account, "plan_id": "live_cloud", "books_id": shop,
        "quota_gb": 1_000_000, "speed_mbps": 100_000.0, "price_inr_paise": 600_000, "product": "khaynjo"
    });
    let event_id = new_event_id();
    let body = paddle_event(
        &event_id,
        "transaction.completed",
        json!({ "id": new_transaction_id(), "status": "completed", "subscription_id": "sub_01nocheckout", "custom_data": named }),
    );
    for attempt in ["first", "replay"] {
        let got = api.webhook(secret, &body).await;
        assert_eq!(got.0, 200, "{attempt}: {}", got.1);
        let ent = api.entitlement(owner, shop).await;
        assert_eq!(ent, Value::Null, "{attempt}: a payment no checkout carries entitled the shop it named: {ent}");
    }
    // Kept once, as handled: a replay is a no-op.
    assert_eq!(api.events_recorded(&event_id).await, (1, Some(true)));
}

/// `subscription.*` events change nothing; `transaction.completed` is the
/// one payment event. `subscription.created` used to activate by its
/// custom_data as well — a second time for one payment, or on its own.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_subscription_events_activate_nothing() {
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let account = api.account_id(owner).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let named = json!({ "account_id": account, "plan_id": "live_cloud", "books_id": shop, "product": "khaynjo" });
    for kind in ["subscription.created", "subscription.activated", "subscription.updated"] {
        let body = paddle_event(
            &new_event_id(),
            kind,
            json!({ "id": "sub_01someone", "status": "active", "transaction_id": new_transaction_id(), "custom_data": named }),
        );
        let got = api.webhook(secret, &body).await;
        assert_eq!(got.0, 200, "{kind}: {}", got.1);
        assert_eq!(api.entitlement(owner, shop).await, Value::Null, "{kind} entitled the shop");
    }
}

/// The payment of a checkout this service made activates that checkout as it
/// was made — its shop, plan, size and price — whatever custom_data says.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_paddle_payment_activates_its_checkout_as_made() {
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let account = api.account_id(owner).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let other = api.shop(owner, Some("Other")).await;
    let txn = new_transaction_id();
    let made = api.paddle_checkout(account, shop, &txn).await;
    let says_otherwise = json!({
        "account_id": account, "plan_id": "support_only", "checkout_id": Uuid::new_v4(), "books_id": other,
        "quota_gb": 1_000_000, "speed_mbps": 100_000.0, "price_inr_paise": 100, "product": "khaynjo"
    });
    let paid = |event_id: &str| {
        paddle_event(
            event_id,
            "transaction.completed",
            json!({ "id": txn, "status": "completed", "subscription_id": "sub_01made", "custom_data": says_otherwise, "currency_code": "INR", "details": { "totals": { "subtotal": "1000005", "discount": "0", "tax": "180001" } } }),
        )
    };
    let got = api.webhook(secret, &paid(&new_event_id())).await;
    assert_eq!(got.0, 200, "{}", got.1);
    let ent = api.entitlement(owner, shop).await;
    assert_eq!(
        (&ent["plan_id"], &ent["quota_gb"], &ent["speed_mbps"], &ent["state"]),
        (&json!("live_cloud"), &json!(10), &json!(2.5), &json!("live")),
        "not what the checkout ordered: {ent}"
    );
    let price: Option<i64> = sqlx::query_scalar("SELECT configured_price_inr_paise FROM shop_entitlements WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(price, Some(1_000_005));
    assert_eq!(api.entitlement(owner, other).await, Value::Null, "custom_data chose the shop");
    assert_eq!(api.checkout_status(made).await, "completed");

    // Another event for the same payment changes nothing.
    let got = api.webhook(secret, &paid(&new_event_id())).await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(api.entitlement(owner, shop).await["ends_at"], ent["ends_at"]);
}

/// Confirm looks up this service's own checkout for the transaction first;
/// Paddle is asked only about a checkout of the caller's. It used to ask
/// Paddle about any id and then trust what the transaction's custom_data
/// said.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_confirm_asks_paddle_only_about_its_own_checkouts() {
    let (owner, stranger) = (someone("owner"), someone("stranger"));
    let (owner, stranger) = (owner.as_str(), stranger.as_str());
    let (paddle, asked) = fake_paddle(json!({
        "status": "completed",
        "subscription_id": "sub_01confirmed",
        "custom_data": { "plan_id": "support_only", "quota_gb": 1_000_000, "product": "khaynjo" },
        "currency_code": "INR", "details": { "totals": { "subtotal": "1000005", "discount": "0", "tax": "180001" } }
    }))
    .await;
    let api = &Api::start(&paddle_with_dummy_keys(&paddle)).await;
    let account = api.account_id(owner).await;
    api.account_id(stranger).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let confirm = |who: &str, txn: &str| {
        let (who, body) = (who.to_string(), json!({ "transaction_id": txn }));
        async move { api.send("POST", "/v1/billing/confirm", Some(&who), Some(body)).await }
    };
    let paddle_asked = || asked.load(Ordering::SeqCst);

    refused("confirm: not a transaction id", confirm(owner, "txn_x/../y").await, 400, "invalid_transaction_id");
    refused(
        "confirm: a transaction this service never started",
        confirm(owner, "txn_01neverstartedhere").await,
        404,
        "checkout_not_found",
    );
    assert_eq!(paddle_asked(), 0, "Paddle was asked about a transaction this service never started");

    let txn = new_transaction_id();
    let made = api.paddle_checkout(account, shop, &txn).await;
    refused("confirm: another account's transaction", confirm(stranger, &txn).await, 403, "transaction_other_account");
    assert_eq!(paddle_asked(), 0, "Paddle was asked about another account's transaction");

    // Its own: Paddle is asked once, the shop gets what was ordered.
    let done = api.ok("POST", "/v1/billing/confirm", owner, Some(json!({ "transaction_id": txn }))).await;
    assert_eq!(paddle_asked(), 1);
    assert_eq!(
        (&done["ok"], &done["plan_id"], &done["outcome"]),
        (&json!(true), &json!("live_cloud"), &json!("activated")),
        "{done}"
    );
    let ent = api.entitlement(owner, shop).await;
    assert_eq!((&ent["plan_id"], &ent["quota_gb"]), (&json!("live_cloud"), &json!(10)), "{ent}");
    assert_eq!(done["ends_at"], ent["ends_at"]);
    assert_eq!(api.checkout_status(made).await, "completed");

    // Asked again (the webhook may have been first): already active.
    let again = api.ok("POST", "/v1/billing/confirm", owner, Some(json!({ "transaction_id": txn }))).await;
    assert_eq!((&again["outcome"], &again["ends_at"]), (&json!("already_active"), &ent["ends_at"]), "{again}");
}

/// The seller account sells all four apps, and a webhook destination gets
/// every product's payments. Another app's payment was refused here (400
/// `unknown_offer`, which Paddle retries for days) — or, once a sibling
/// sells support only, failed with a 500.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_another_apps_payment_is_not_ours() {
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    for (kind, plan) in [
        ("transaction.completed", "steady"),
        ("transaction.completed", "support_only"),
        ("subscription.created", "live_cloud"),
    ] {
        let event_id = new_event_id();
        let custom = json!({ "product": "kirano", "plan_id": plan, "account_id": Uuid::new_v4() });
        let body = paddle_event(&event_id, kind, json!({ "id": new_transaction_id(), "custom_data": custom }));
        let got = api.webhook(secret, &body).await;
        assert_eq!(got.0, 200, "{kind} {plan} of another app: {}", got.1);
        assert_eq!(api.events_recorded(&event_id).await, (0, None), "{kind} {plan}: another app's event was kept");
    }
}

/// A year is prepaid once (owner's decision 7, 2026-12-20): checkouts carry
/// no recurring price, so Paddle has nothing to renew. A checkout made
/// before then did, and Paddle may still renew it: that renewal is charged
/// and NOT applied, and the log says so, for a person to refund. It used to
/// pass in silence as "already active".
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_renewal_is_logged_and_not_applied() {
    let logs = Logs::capture();
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let account = api.account_id(owner).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let first = new_transaction_id();
    let made = api.paddle_checkout(account, shop, &first).await;
    // Paddle copies the subscription's custom_data onto its renewals.
    let custom = json!({ "account_id": account, "plan_id": "live_cloud", "checkout_id": made, "books_id": shop, "product": "khaynjo" });
    let paid = |txn: &str, subscription: &str| {
        paddle_event(
            &new_event_id(),
            "transaction.completed",
            json!({ "id": txn, "status": "completed", "subscription_id": subscription, "custom_data": custom, "currency_code": "INR", "details": { "totals": { "subtotal": "1000005", "discount": "0", "tax": "180001" } } }),
        )
    };
    assert_eq!(api.webhook(secret, &paid(&first, "sub_01yearly")).await.0, 200);
    let ends = api.entitlement(owner, shop).await["ends_at"].clone();
    assert!(ends.is_string(), "the first payment did not activate the shop");

    let renewal = new_transaction_id();
    let got = api.webhook(secret, &paid(&renewal, "sub_01yearly")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(api.entitlement(owner, shop).await["ends_at"], ends, "a renewal moved the shop's end");
    let line = logs
        .line_with(&renewal)
        .unwrap_or_else(|| panic!("the renewal {renewal} was not logged"));
    for needed in ["WARN", "renewal", "NOT applied", "sub_01yearly"] {
        assert!(line.contains(needed), "the renewal's line lacks {needed:?}: {line}");
    }

    // A payment of another subscription that no checkout carries: the other warning.
    let stray = new_transaction_id();
    let got = api.webhook(secret, &paid(&stray, "sub_01elsewhere")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    let line = logs.line_with(&stray).unwrap_or_else(|| panic!("the payment {stray} was not logged"));
    assert!(line.contains("WARN") && line.contains("no checkout") && !line.contains("NOT applied"), "{line}");
}

/// Paying says what the payment did (`outcome`). A superseded payment used
/// to answer like an applied one — `ok` and the unchanged end date — and the
/// site took the line out of the cart as paid.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_the_answer_says_what_a_payment_did() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let shop = api.shop(owner, Some("Shop")).await;
    let checkout = |body: Value| async move { api.ok("POST", "/v1/billing/checkout", owner, Some(body)).await["checkout_id"].clone() };
    let complete = |id: Value| api.ok("POST", "/v1/billing/sandbox/complete", owner, Some(json!({ "checkout_id": id })));
    // Made first, paid last: a support-only checkout an older build wrote.
    // Support only is not sold since 2026-12-15 (checkout refuses it), but
    // one made before then can still be paid.
    let older_id = Uuid::new_v4();
    db::insert_checkout(
        &api.pool,
        older_id,
        api.account_id(owner).await,
        "support_only",
        "mock",
        &format!("mock_cs_{older_id}"),
        "",
        &db::CheckoutConfig { quota_gb: None, speed_mbps: None, price_inr_paise: 300_000, support_credit_paise: 0 },
        Some(shop),
    )
    .await
    .unwrap();
    let older = json!(older_id.to_string());
    let live = checkout(json!({ "plan_id": "live_cloud", "books_id": shop })).await;

    let paid = complete(live.clone()).await;
    assert_eq!(paid["outcome"], json!("activated"), "{paid}");
    for kept in ["ok", "plan_id", "status", "ends_at"] {
        assert!(paid.as_object().unwrap().contains_key(kept), "the answer lost {kept}: {paid}");
    }
    let again = complete(live.clone()).await;
    assert_eq!(again["outcome"], json!("already_active"), "{again}");
    for attempt in ["first", "again"] {
        let late = complete(older.clone()).await;
        assert_eq!((&late["ok"], &late["outcome"]), (&json!(true), &json!("superseded")), "{attempt}: {late}");
    }
    let older = Uuid::parse_str(older.as_str().unwrap()).unwrap();
    assert_eq!(api.checkout_status(older).await, "superseded");
    assert_eq!(api.entitlement(owner, shop).await["plan_id"], json!("live_cloud"));
}

/// Agent attribution: lookup roles, checkout validation, commission on pay.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_agent_attribution_and_commission() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let shop = api.shop(owner, Some("Agent shop")).await;

    refused(
        "ops without token",
        api.send(
            "POST",
            "/v1/ops/agents",
            Some(owner),
            Some(json!({
                "agent_id": "ag_nope",
                "login_email": "nope@khaynjo.com",
                "agent_type": "sales",
            })),
        )
        .await,
        401,
        "unauthorized",
    );

    let created = api
        .ops_ok(
            "POST",
            "/v1/ops/agents",
            Some(json!({
                "agent_id": "ag_Demo",
                "login_email": "demo@khaynjo.com",
                "display_name": "Demo Agent",
                "agent_type": "sales_and_support",
            })),
        )
        .await;
    assert_eq!(created["agent_id"], json!("ag_Demo"));
    assert_eq!(created["agent_type"], json!("sales_and_support"));

    let look = api
        .ok(
            "GET",
            &format!("/v1/agents/ag_demo?books_id={shop}"),
            owner,
            None,
        )
        .await;
    assert_eq!(look["already_purchased"], json!(false));
    // Only Sales is offered (support is quoted per job since 2026-12-24).
    assert_eq!(look["allowed_roles"], json!(["sales"]));
    for old_role in ["support", "sales_and_support"] {
        refused(
            "an old page still sending a support role",
            api.send(
                "POST",
                "/v1/billing/checkout",
                Some(owner),
                Some(json!({
                    "plan_id": "live_cloud",
                    "books_id": shop,
                    "agent_id": "ag_demo",
                    "purchase_role": old_role,
                })),
            )
            .await,
            400,
            "agent_role_not_allowed",
        );
    }

    refused(
        "unknown agent at checkout",
        api.send(
            "POST",
            "/v1/billing/checkout",
            Some(owner),
            Some(json!({
                "plan_id": "live_cloud",
                "books_id": shop,
                "agent_id": "ag_missing",
                "purchase_role": "sales",
            })),
        )
        .await,
        400,
        "agent_not_found",
    );
    refused(
        "role not offered",
        api.send(
            "POST",
            "/v1/billing/checkout",
            Some(owner),
            Some(json!({
                "plan_id": "live_cloud",
                "books_id": shop,
                "agent_id": "ag_demo",
                "purchase_role": "not_a_role",
            })),
        )
        .await,
        400,
        "agent_role_not_allowed",
    );

    let paid = api
        .buy(
            owner,
            json!({
                "plan_id": "live_cloud",
                "books_id": shop,
                "agent_id": "ag_demo",
                "purchase_role": "sales",
            }),
        )
        .await;
    assert_eq!(paid["outcome"], json!("activated"), "{paid}");

    let owed: i64 = sqlx::query_scalar(
        r#"
        SELECT owed_paise FROM agent_commission_entries
        WHERE checkout_id = (
            SELECT checkout_id FROM billing_checkouts
            WHERE books_id = $1 AND status = 'completed'
            ORDER BY created_at DESC LIMIT 1
        )
        "#,
    )
    .bind(shop)
    .fetch_one(&api.pool)
    .await
    .unwrap();
    // Min live ₹5,000 → 10% sales = 50_000 paise.
    assert_eq!(owed, 50_000, "10% of min live list");

    let list = api.ops_ok("GET", "/v1/ops/commissions?limit=10", None).await;
    let entries = list["entries"].as_array().unwrap();
    assert!(!entries.is_empty(), "{list}");
    assert_eq!(entries[0]["agent_id"], json!("ag_Demo"));
    assert_eq!(entries[0]["purchase_role"], json!("sales"));
    assert_eq!(entries[0]["owed_paise"], json!(50_000));

    // Already purchased → no role at all (Support is no longer offered).
    let look2 = api
        .ok(
            "GET",
            &format!("/v1/agents/ag_demo?books_id={shop}"),
            owner,
            None,
        )
        .await;
    assert_eq!(look2["already_purchased"], json!(true));
    assert_eq!(look2["allowed_roles"], json!([]));
    refused(
        "sales hidden after purchase",
        api.send(
            "POST",
            "/v1/billing/checkout",
            Some(owner),
            Some(json!({
                "plan_id": "live_cloud",
                "books_id": shop,
                "agent_id": "ag_demo",
                "purchase_role": "sales",
            })),
        )
        .await,
        400,
        "agent_role_not_allowed",
    );

    // An agent's own sales part (owner, 2026-12-28: it may differ from
    // agent to agent). It counts for purchases started from now on; the
    // one already paid keeps its 10%.
    api.ops_ok("POST", "/v1/ops/agents/ag_demo/terms", Some(json!({ "sales_percent": 15 }))).await;
    let second = api.shop(owner, Some("Second agent shop")).await;
    let started = api
        .ok(
            "POST",
            "/v1/billing/checkout",
            owner,
            Some(json!({ "plan_id": "live_cloud", "books_id": second, "quota_gb": 12, "agent_id": "ag_demo", "purchase_role": "sales" })),
        )
        .await;
    // A change after the checkout started does not touch it.
    api.ops_ok("POST", "/v1/ops/agents/ag_demo/terms", Some(json!({ "sales_percent": 5 }))).await;
    api.ok("POST", "/v1/billing/sandbox/complete", owner, Some(json!({ "checkout_id": started["checkout_id"] }))).await;
    let owed: Vec<i64> = sqlx::query_scalar(
        "SELECT owed_paise FROM agent_commission_entries WHERE books_id = ANY($1) ORDER BY owed_paise",
    )
    .bind(vec![shop, second])
    .fetch_all(&api.pool)
    .await
    .unwrap();
    assert_eq!(owed, vec![50_000, 84_000], "10% of ₹5,000 kept; 15% of ₹5,600 for the second");
}

/// Sales agent shares after the purchase (owner, 2026-12-29): a forgotten
/// agent id added within the window (else only by Gotigin), a share marked
/// paid once, and a refunded year cancelling the unpaid share but never a
/// paid one.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_agent_share_late_paid_and_refunded() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let tag = Uuid::new_v4().simple().to_string()[..8].to_string();
    let seller = format!("ag_late_{tag}");
    let helper = format!("ag_help_{tag}");
    for (id, typ) in [(&seller, "sales_and_support"), (&helper, "support")] {
        api.ops_ok(
            "POST",
            "/v1/ops/agents",
            Some(json!({ "agent_id": id, "login_email": format!("{id}@khaynjo.com"), "display_name": "Late Agent", "agent_type": typ })),
        )
        .await;
    }
    let state_of = |shop: Uuid| async move {
        let all = api.ok("GET", "/v1/sales-agent", owner, None).await;
        all["shops"].as_array().unwrap().iter().find(|s| s["books_id"] == json!(shop)).cloned().unwrap()
    };
    let add = |shop: Uuid, agent: &str| {
        api.send("POST", "/v1/sales-agent", Some(owner), Some(json!({ "books_id": shop, "agent_id": agent })))
    };

    // ---- 1. A forgotten agent id, added by the owner within 30 days.
    let shop = api.shop(owner, Some("Late shop")).await;
    assert_eq!(state_of(shop).await["state"], json!("none"), "nothing bought yet");
    refused("nothing bought yet", add(shop, &seller).await, 409, "sales_agent_not_open");
    let paid = api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": shop })).await;
    assert_eq!(paid["outcome"], json!("activated"), "{paid}");
    let st = state_of(shop).await;
    assert_eq!(st["state"], json!("can_add"), "{st}");
    assert!(st["until"].as_str().is_some(), "{st}");
    refused("an onsite-only agent", add(shop, &helper).await, 400, "agent_role_not_allowed");
    refused("unknown agent", add(shop, "ag_nobody_here").await, 404, "agent_not_found");
    refused(
        "someone else's shop",
        api.send("POST", "/v1/sales-agent", Some(&someone("stranger")), Some(json!({ "books_id": shop, "agent_id": seller }))).await,
        404,
        "books_not_found",
    );
    let got = add(shop, &seller.to_uppercase()).await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(state_of(shop).await["state"], json!("recorded"));
    assert_eq!(state_of(shop).await["agent_id"], json!(seller));
    refused("only once", add(shop, &seller).await, 409, "sales_agent_recorded");
    refused("only once, by Gotigin too", api.ops("POST", "/v1/ops/commissions/late", Some(json!({ "books_id": shop, "agent_id": seller }))).await, 409, "sales_agent_recorded");
    let share: (i64, i32, String, Option<String>) = sqlx::query_as(
        "SELECT owed_paise, rate_bps, status, added_late_by FROM agent_commission_entries WHERE books_id = $1",
    )
    .bind(shop)
    .fetch_one(&api.pool)
    .await
    .unwrap();
    assert_eq!(share, (50_000, 1_000, "pending".to_string(), Some("customer".to_string())), "10% of ₹5,000, as at checkout");

    // After 30 days: not on the account page, only Gotigin.
    let late = api.shop(owner, Some("Too late shop")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": late })).await;
    api.sql(&format!("UPDATE billing_checkouts SET completed_at = now() - interval '31 days' WHERE books_id = '{late}'")).await;
    assert_eq!(state_of(late).await["state"], json!("ask_support"));
    refused("after 30 days", add(late, &seller).await, 409, "sales_agent_too_late");
    let st = api.ops_ok("GET", &format!("/v1/ops/commissions/late?books_id={late}"), None).await;
    assert_eq!(st["shop"]["state"], json!("ask_support"), "{st}");
    let by_gotigin = api
        .ops_ok("POST", "/v1/ops/commissions/late", Some(json!({ "books_id": late, "agent_id": seller, "note": "owner agreed" })))
        .await;
    assert_eq!(by_gotigin["entry"]["owed_paise"], json!(50_000), "{by_gotigin}");
    assert_eq!(state_of(late).await["state"], json!("recorded"));
    refused("ops without token", api.send("POST", "/v1/ops/commissions/late", Some(owner), Some(json!({ "books_id": late, "agent_id": seller }))).await, 401, "unauthorized");

    // A house (free) year never earns a share.
    let house = api.shop(owner, Some("House shop")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": house })).await;
    api.sql(&format!("UPDATE billing_checkouts SET provider = 'house' WHERE books_id = '{house}'")).await;
    assert_eq!(state_of(house).await["state"], json!("none"));

    // ---- 2. Marking a share paid: once, with day, how and reference.
    let entry = by_gotigin["entry"]["entry_id"].as_str().unwrap().to_string();
    let mark = |entry: String, body: Value| async move {
        api.ops("POST", &format!("/v1/ops/commissions/{entry}/paid"), Some(body)).await
    };
    let good = json!({ "paid_on": "2026-12-29", "method": "upi", "reference": "UPI-123456", "note": "first share" });
    refused("not a method", mark(entry.clone(), json!({ "paid_on": "2026-12-29", "method": "cash", "reference": "x" })).await, 400, "bad_request");
    refused("no reference", mark(entry.clone(), json!({ "paid_on": "2026-12-29", "method": "bank", "reference": " " })).await, 400, "bad_request");
    refused("not a day", mark(entry.clone(), json!({ "paid_on": "29/12/2026", "method": "bank", "reference": "x" })).await, 400, "bad_request");
    refused("a future day", mark(entry.clone(), json!({ "paid_on": "2099-01-01", "method": "bank", "reference": "x" })).await, 400, "bad_request");
    refused("unknown entry", mark(Uuid::new_v4().to_string(), good.clone()).await, 404, "agent_share_not_found");
    refused("not an id", mark("nope".into(), good.clone()).await, 404, "agent_share_not_found");
    refused("without the ops token", api.send("POST", &format!("/v1/ops/commissions/{entry}/paid"), Some(owner), Some(good.clone())).await, 401, "unauthorized");
    let marked = mark(entry.clone(), good.clone()).await;
    assert_eq!(marked.0, 200, "{}", marked.1);
    let marked: Value = serde_json::from_str(&marked.1).unwrap();
    assert_eq!(marked["entry"]["status"], json!("paid"));
    assert_eq!(marked["entry"]["paid_on"], json!("2026-12-29"));
    assert_eq!(marked["entry"]["paid_method"], json!("upi"));
    refused("never paid twice", mark(entry.clone(), json!({ "paid_on": "2026-12-29", "method": "bank", "reference": "again" })).await, 409, "agent_share_already_paid");
    let unpaid = api.ops_ok("GET", "/v1/ops/commissions?limit=500", None).await;
    assert!(!unpaid["entries"].as_array().unwrap().iter().any(|e| e["entry_id"] == json!(entry)), "a paid share is no longer owed");
    let paid_list = api.ops_ok("GET", "/v1/ops/commissions?status=paid&limit=500", None).await;
    assert!(paid_list["entries"].as_array().unwrap().iter().any(|e| e["entry_id"] == json!(entry) && e["paid_reference"] == json!("UPI-123456")));
    refused("unknown status", api.ops("GET", "/v1/ops/commissions?status=maybe", None).await, 400, "bad_request");

    // ---- 3. Refunds. The paid share stays paid and is reported.
    let gone = api.ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": late }))).await;
    assert_eq!(gone["agent_share_cancelled"], json!([]), "{gone}");
    assert_eq!(gone["agent_share_already_paid"][0]["entry_id"], json!(entry), "{gone}");
    assert_eq!(gone["agent_share_already_paid"][0]["paid_reference"], json!("UPI-123456"));

    // The unpaid share of a refunded year is cancelled, kept as a record.
    let gone = api.ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": shop }))).await;
    let cancelled = gone["agent_share_cancelled"].as_array().unwrap();
    assert_eq!(cancelled.len(), 1, "{gone}");
    assert_eq!((&cancelled[0]["agent_id"], &cancelled[0]["owed_paise"], &cancelled[0]["status"]), (&json!(seller), &json!(50_000), &json!("void")));
    assert_eq!(gone["agent_share_already_paid"], json!([]));
    let void_id = cancelled[0]["entry_id"].as_str().unwrap().to_string();
    refused("a cancelled share is not paid", mark(void_id.clone(), good.clone()).await, 409, "agent_share_cancelled");
    let voids = api.ops_ok("GET", "/v1/ops/commissions?status=void&limit=500", None).await;
    assert!(voids["entries"].as_array().unwrap().iter().any(|e| e["entry_id"] == json!(void_id) && e["void_reason"] == json!("year refunded")));
    assert_eq!(state_of(shop).await["state"], json!("none"), "a refunded year earns nothing");

    // A share at checkout, refunded: cancelled too.
    let third = api.shop(owner, Some("Refund shop")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": third, "agent_id": seller, "purchase_role": "sales" })).await;
    let gone = api.ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": third }))).await;
    assert_eq!(gone["agent_share_cancelled"].as_array().unwrap().len(), 1, "{gone}");

    // A year that is not the agent's one (theirs ended long ago): kept, by
    // itself or by asking.
    let fourth = api.shop(owner, Some("Old shop")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": fourth, "agent_id": seller, "purchase_role": "sales" })).await;
    api.sql(&format!("UPDATE billing_checkouts SET completed_at = now() - interval '400 days' WHERE books_id = '{fourth}'")).await;
    let gone = api.ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": fourth }))).await;
    assert_eq!(gone["agent_share_cancelled"], json!([]), "{gone}");
    let fifth = api.shop(owner, Some("Keep shop")).await;
    api.buy(owner, json!({ "plan_id": "live_cloud", "books_id": fifth, "agent_id": seller, "purchase_role": "sales" })).await;
    let gone = api
        .ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": fifth, "keep_agent_share": true })))
        .await;
    assert_eq!(gone["agent_share_cancelled"], json!([]), "{gone}");
    let left: Vec<String> = sqlx::query_scalar("SELECT status FROM agent_commission_entries WHERE books_id = ANY($1) ORDER BY status")
        .bind(vec![fourth, fifth])
        .fetch_all(&api.pool)
        .await
        .unwrap();
    assert_eq!(left, vec!["pending", "pending"]);
}

/// The agent role matrix of CLOUD_PLANS.md §2.5 end to end: which roles the
/// lookup offers and which checkouts are refused, by agent type × whether the
/// shop already has live cloud — and a suspended agent, a role without an
/// agent, an agent without a role. (The Sales & Support agent is
/// `pg_agent_attribution_and_commission`.)
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_agent_role_matrix_by_agent_type_and_shop_state() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let shop = api.shop(owner, Some("Matrix shop")).await;
    // Fresh ids each run: agent ids are unique across the database.
    let tag = Uuid::new_v4().simple().to_string()[..8].to_string();
    let sales = format!("ag_sales_{tag}");
    let support = format!("ag_support_{tag}");
    let gone = format!("ag_gone_{tag}");
    for (id, typ) in [(&sales, "sales"), (&support, "support"), (&gone, "sales")] {
        api.ops_ok(
            "POST",
            "/v1/ops/agents",
            Some(json!({
                "agent_id": id,
                "login_email": format!("{id}@khaynjo.com"),
                "agent_type": typ,
            })),
        )
        .await;
    }
    api.sql(&format!(
        "UPDATE internal_people SET status = 'suspended' WHERE agent_id = '{gone}'"
    ))
    .await;
    let roles = |agent: String| async move {
        let look = api
            .ok("GET", &format!("/v1/agents/{agent}?books_id={shop}"), owner, None)
            .await;
        (look["already_purchased"].clone(), look["allowed_roles"].clone())
    };
    let checkout = |agent: Option<&str>, role: Option<&str>| {
        let mut body = json!({ "plan_id": "live_cloud", "books_id": shop });
        if let Some(agent) = agent {
            body["agent_id"] = json!(agent);
        }
        if let Some(role) = role {
            body["purchase_role"] = json!(role);
        }
        api.send("POST", "/v1/billing/checkout", Some(owner), Some(body))
    };

    // First live cloud for this shop.
    assert_eq!(roles(sales.clone()).await, (json!(false), json!(["sales"])));
    assert_eq!(roles(support.clone()).await, (json!(false), json!([])));
    refused("support agent, support role", checkout(Some(&support), Some("support")).await, 400, "agent_role_not_allowed");
    refused(
        "a suspended agent is not looked up",
        api.send("GET", &format!("/v1/agents/{gone}?books_id={shop}"), Some(owner), None).await,
        404,
        "agent_not_found",
    );
    refused("sales agent, support role", checkout(Some(&sales), Some("support")).await, 400, "agent_role_not_allowed");
    refused(
        "sales agent, sales & support role",
        checkout(Some(&sales), Some("sales_and_support")).await,
        400,
        "agent_role_not_allowed",
    );
    refused("support agent, sales role", checkout(Some(&support), Some("sales")).await, 400, "agent_role_not_allowed");
    refused("suspended agent", checkout(Some(&gone), Some("sales")).await, 400, "agent_not_found");
    refused("a role with no agent", checkout(None, Some("sales")).await, 400, "agent_not_found");
    refused("an agent with no role", checkout(Some(&sales), None).await, 400, "agent_role_not_allowed");

    let paid = api
        .buy(owner, json!({
            "plan_id": "live_cloud",
            "books_id": shop,
            "agent_id": sales.to_uppercase(),
            "purchase_role": "sales",
        }))
        .await;
    assert_eq!(paid["outcome"], json!("activated"), "{paid}");

    // The shop has live cloud now: neither agent has anything to offer
    // (onsite support is quoted per job, never a purchase role).
    assert_eq!(roles(sales.clone()).await, (json!(true), json!([])));
    assert_eq!(roles(support.clone()).await, (json!(true), json!([])));
    refused("support after the first buy", checkout(Some(&support), Some("support")).await, 400, "agent_role_not_allowed");
    refused("sales after the first buy", checkout(Some(&sales), Some("sales")).await, 400, "agent_role_not_allowed");

    let owed: Vec<(String, String, i64)> = sqlx::query_as(
        r#"
        SELECT p.agent_id, e.purchase_role, e.owed_paise
        FROM agent_commission_entries e JOIN internal_people p USING (person_id)
        WHERE e.books_id = $1
        "#,
    )
    .bind(shop)
    .fetch_all(&api.pool)
    .await
    .unwrap();
    // One entry: the refused checkouts wrote nothing. 10% of the minimum
    // live list (₹5,000).
    assert_eq!(owed, vec![(sales.clone(), "sales".to_string(), 50_000)]);
}

#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_ops_disabled_without_token() {
    let api = &Api::start_ops(MOCK_BILLING, None).await;
    refused(
        "ops create when unset",
        api.send(
            "POST",
            "/v1/ops/agents",
            None,
            Some(json!({
                "agent_id": "ag_x",
                "login_email": "x@khaynjo.com",
                "agent_type": "sales",
            })),
        )
        .await,
        503,
        "ops_disabled",
    );
    refused(
        "ops list when unset",
        api.send("GET", "/v1/ops/commissions", None, None).await,
        503,
        "ops_disabled",
    );
}

/// A task whose database does not answer is not healthy: `/healthz` says so
/// with a 503, so the load balancer stops sending it sign-in and sync.
/// Needs no Postgres: the pool points at a port nothing listens on.
#[tokio::test]
async fn healthz_is_503_when_the_database_does_not_answer() {
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = dead.local_addr().unwrap().port();
    drop(dead);
    let pool = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_lazy(&format!("postgres://nobody@127.0.0.1:{port}/none"))
        .unwrap();
    let state = Arc::new(AppState {
        pool,
        product_code: "khaynjo",
        firebase_project_id: "test-project".into(),
        verifier: crate::auth::FirebaseVerifier::new("test-project".into()),
        billing: None,
        mail: MailConfig {
            enabled: false,
            from: "noreply@example.test".into(),
            company_name: "Company".into(),
            brand_name: "Brand".into(),
            product_name: "Product".into(),
            account_url: "http://127.0.0.1/account".into(),
                shop_url: "http://127.0.0.1/shop".into(),
            smtp_url: None,
            support_to: "support@example.com".into(),
        },
        ops_token: None,
        connect: None,
        house: Default::default(),
        photos: crate::photos::PhotoStore::Off,
        onsite: crate::onsite::Settings::default(),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, crate::app(state)).await.unwrap() });
    let res = reqwest::Client::builder()
        .no_proxy()
        .build()
        .unwrap()
        .get(format!("{base}/healthz"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 503);
    let body: Value = res.json().await.unwrap();
    assert_eq!(body["ok"], false);
    assert_eq!(body["database"], "unreachable");
}

/// A paid year stays with its shop id (owner's decision 8, 2026-12-20);
/// support moves it to a new shop of the same account by hand, or removes
/// it after a refund. Before, either meant editing the production database.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_support_moves_or_removes_a_paid_year() {
    let secret = "pdl_ntfsec_test";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let (owner, stranger) = (someone("owner"), someone("stranger"));
    let (owner, stranger) = (owner.as_str(), stranger.as_str());
    let account = api.account_id(owner).await;
    api.account_id(stranger).await;
    let old = api.shop(owner, Some("Old")).await;
    let fresh = api.shop(owner, Some("Fresh")).await;
    let theirs = api.shop(stranger, Some("Theirs")).await;
    let txn = new_transaction_id();
    api.paddle_checkout(account, old, &txn).await;
    let paid = paddle_event(
        &new_event_id(),
        "transaction.completed",
        json!({ "id": txn, "status": "completed", "currency_code": "INR",
                "details": { "totals": { "subtotal": "1000005", "discount": "0" } } }),
    );
    assert_eq!(api.webhook(secret, &paid).await.0, 200);
    let year = api.entitlement(owner, old).await;
    assert!(year["ends_at"].is_string(), "{year}");

    let mv = |from: Uuid, to: Uuid| json!({ "from_books_id": from, "to_books_id": to });
    // Not to another account's shop, not onto itself, not from a shop with nothing.
    refused("move to another account", api.ops("POST", "/v1/ops/entitlements/move", Some(mv(old, theirs))).await, 400, "books_other_account");
    refused("move onto itself", api.ops("POST", "/v1/ops/entitlements/move", Some(mv(old, old))).await, 400, "bad_request");
    refused("move from nothing", api.ops("POST", "/v1/ops/entitlements/move", Some(mv(fresh, old))).await, 404, "no_entitlement");
    refused("move to an unknown shop", api.ops("POST", "/v1/ops/entitlements/move", Some(mv(old, Uuid::new_v4()))).await, 404, "books_not_registered");
    // Without the ops token: nothing.
    let anyone = api.send("POST", "/v1/ops/entitlements/move", Some(owner), Some(mv(old, fresh))).await;
    assert_eq!(anyone.0, 401, "{}", anyone.1);
    assert_eq!(api.entitlement(owner, fresh).await, Value::Null);

    // Moved whole: the same plan, size and end; the old shop has nothing.
    let got = api.ops_ok("POST", "/v1/ops/entitlements/move", Some(mv(old, fresh))).await;
    assert_eq!(got["moved"]["books_id"], json!(fresh), "{got}");
    let moved = api.entitlement(owner, fresh).await;
    assert_eq!((&moved["plan_id"], &moved["quota_gb"], &moved["ends_at"]), (&year["plan_id"], &year["quota_gb"], &year["ends_at"]), "{moved}");
    assert_eq!(api.entitlement(owner, old).await, Value::Null);
    // Onto a shop with a year already: refused.
    let back = api.ops_ok("POST", "/v1/ops/entitlements/move", Some(mv(fresh, old))).await;
    assert_eq!(back["moved"]["books_id"], json!(old));
    api.ops_ok("POST", "/v1/ops/entitlements/move", Some(mv(old, fresh))).await;
    let txn2 = new_transaction_id();
    api.paddle_checkout(account, old, &txn2).await;
    let paid2 = paid.replace(&txn, &txn2).replace("evt_", "evt_2");
    assert_eq!(api.webhook(secret, &paid2).await.0, 200);
    refused("move onto a year", api.ops("POST", "/v1/ops/entitlements/move", Some(mv(old, fresh))).await, 409, "entitlement_exists");

    // Removed after a refund: sync is refused as for a shop that never bought.
    let gone = api.ops_ok("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": fresh }))).await;
    assert_eq!(gone["removed"]["books_id"], json!(fresh), "{gone}");
    assert_eq!(api.entitlement(owner, fresh).await, Value::Null);
    refused("remove again", api.ops("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": fresh }))).await, 404, "no_entitlement");
    refused("remove a non-id", api.ops("POST", "/v1/ops/entitlements/remove", Some(json!({ "books_id": "x" }))).await, 400, "invalid_books_id");
}

// ---------------------------------------------------------------------------
// WhatsApp through Wadhu Connect, against a stand-in Connect on loopback.

const STAND_IN_CONNECT_KEY: &str = "stand-in-connect-key";

/// What the stand-in Connect knows and was asked.
#[derive(Default)]
struct ConnectSeen {
    connected: std::collections::HashSet<String>,
    /// Bill template status per shop (absent: none on the account).
    template: std::collections::HashMap<String, String>,
    /// The customer wrote in the last 24 hours (free-form messages pass).
    window_open: bool,
    sent: Vec<Value>,
    events: Vec<Value>,
}

async fn stand_in_connect() -> (String, Arc<Mutex<ConnectSeen>>) {
    use axum::extract::{Path, Query};
    use axum::http::{HeaderMap, Method, StatusCode};
    let seen = Arc::new(Mutex::new(ConnectSeen::default()));
    let st = seen.clone();
    let handler = move |method: Method,
                        Path(rest): Path<String>,
                        Query(q): Query<std::collections::HashMap<String, String>>,
                        headers: HeaderMap,
                        body: axum::body::Bytes| {
        let st = st.clone();
        async move {
            let reply = |code: u16, v: Value| (StatusCode::from_u16(code).unwrap(), axum::Json(v));
            let key = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("");
            if key != format!("Bearer {STAND_IN_CONNECT_KEY}") {
                return reply(401, json!({ "ok": false, "error": "unauthorized" }));
            }
            let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let mut s = st.lock().unwrap();
            if rest == "events" {
                let after: i64 = q.get("after").and_then(|a| a.parse().ok()).unwrap_or(0);
                let events: Vec<Value> = s.events.iter().filter(|e| e["seq"].as_i64().unwrap() > after).cloned().collect();
                return reply(200, json!({ "ok": true, "events": events, "last_seq": s.events.len() }));
            }
            let rest = rest.trim_start_matches("clients/");
            let (shop, action) = rest.split_once('/').unwrap_or((rest, ""));
            let shop = shop.to_string();
            let connected = s.connected.contains(&shop);
            match (method.as_str(), action) {
                ("POST", "signup-link") => reply(200, json!({ "ok": true,
                    "url": format!("http://connect.test/signup?t={}", "a".repeat(64)), "expires_at": 1, "label_seen": body["label"] })),
                ("GET", "") => reply(200, json!({ "ok": true, "connected": connected,
                    "display_phone_number": connected.then_some("+91 98000 11111"), "verified_name": connected.then_some("Rani Stores") })),
                ("DELETE", "") => reply(200, json!({ "ok": true, "removed": s.connected.remove(&shop) })),
                _ if !connected => reply(409, json!({ "ok": false, "error": "not_connected" })),
                ("POST", "media") => reply(200, json!({ "ok": true, "media_id": "media-1" })),
                ("POST", "template-example") => reply(200, json!({ "ok": true, "header_handle": "h-1" })),
                ("GET", "templates") => {
                    let rows: Vec<Value> = s.template.get(&shop).map(|st| json!({ "name": "khaynjo_bill", "language": "en", "status": st })).into_iter().collect();
                    reply(200, json!({ "ok": true, "templates": rows }))
                }
                ("POST", "templates") => {
                    assert_eq!(body["components"][0]["example"]["header_handle"][0], "h-1", "{body}");
                    s.template.insert(shop, "PENDING".into());
                    reply(200, json!({ "ok": true, "template_id": "t-1" }))
                }
                ("POST", "messages") => {
                    s.sent.push(body.clone());
                    let n = s.sent.len();
                    if body["to"] == "919999999999" {
                        return reply(502, json!({ "ok": false, "error_code": 131026 }));
                    }
                    let ok = match body["type"].as_str() {
                        Some("template") => s.template.get(&shop).map(String::as_str) == Some("APPROVED"),
                        Some("document") => s.window_open,
                        _ => false,
                    };
                    if ok {
                        reply(200, json!({ "ok": true, "message_id": format!("wamid.T{n}") }))
                    } else if body["type"] == "template" {
                        reply(502, json!({ "ok": false, "error_code": 132001 }))
                    } else {
                        reply(502, json!({ "ok": false, "error_code": 131047 }))
                    }
                }
                _ => reply(404, json!({ "ok": false })),
            }
        }
    };
    let app = axum::Router::new().route("/v1/{*rest}", axum::routing::any(handler));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (base, seen)
}

#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_whatsapp_bills_go_through_connect_for_live_shops_only() {
    let (connect, seen) = stand_in_connect().await;
    let api = Api::start_connect(MOCK_BILLING, &connect).await;
    let owner = someone("wa-owner");
    let stranger = someone("wa-stranger");
    let shop = api.shop(&owner, Some("Rani Stores")).await;
    let base = format!("/v1/shops/{shop}/whatsapp");
    let bill = |request: &str, to: &str| json!({ "request_id": request, "to": to, "bill_no": "B-7\n", "shop_name": "", "pdf_base64": "JVBERi0xLjQK" });

    // Not paid: readable, but no link and no bill.
    let st = api.ok("GET", &base, &owner, None).await;
    assert_eq!((st["available"].clone(), st["messaging_allowed"].clone(), st["connected"].clone()), (json!(true), json!(false), json!(false)), "{st}");
    refused("link unpaid", api.send("POST", &format!("{base}/link"), Some(&owner), None).await, 403, "messaging_not_allowed");
    refused("bill unpaid", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r0", "919800000001"))).await, 403, "messaging_not_allowed");
    // Another account's shop does not exist for it.
    refused("stranger", api.send("GET", &base, Some(&stranger), None).await, 404, "books_not_found");
    refused("stranger link", api.send("POST", &format!("{base}/link"), Some(&stranger), None).await, 404, "books_not_found");
    refused("not signed in", api.send("GET", &base, None, None).await, 401, "unauthorized");

    api.entitle(&owner, shop, "live_cloud", Utc::now() + Duration::days(300)).await;
    let link = api.ok("POST", &format!("{base}/link"), &owner, None).await;
    assert!(link["url"].as_str().unwrap().starts_with("http://connect.test/signup?t="), "{link}");
    refused("bill before connecting", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r1", "919800000001"))).await, 409, "whatsapp_not_connected");
    refused("bad number", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r1b", "12345"))).await, 400, "bad_request");

    // The shop finishes Meta's sign-up on Connect: its status creates the bill template.
    seen.lock().unwrap().connected.insert(shop.to_string());
    let st = api.ok("GET", &base, &owner, None).await;
    assert_eq!(st["connected"], true, "{st}");
    assert_eq!(st["verified_name"], "Rani Stores");
    assert_eq!(st["bill_template"], "PENDING", "{st}");
    assert_eq!(st["bill_template_late"], false, "{st}");
    let kept: String = sqlx::query_scalar("SELECT status FROM whatsapp_bill_templates WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(kept, "PENDING", "the cloud keeps it to check by itself");

    // Template pending and no open window: refused, said so.
    refused("pending", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r2", "919800000001"))).await, 409, "whatsapp_template_pending");
    // The customer wrote today: a plain document goes.
    seen.lock().unwrap().window_open = true;
    let sent = api.ok("POST", &format!("{base}/bill"), &owner, Some(bill("r3", "+91 98000 00001"))).await;
    assert_eq!(sent["status"], "accepted", "{sent}");
    let doc = seen.lock().unwrap().sent.last().cloned().unwrap();
    assert_eq!(doc["type"], "document", "{doc}");
    assert_eq!(doc["to"], "919800000001");
    assert_eq!(doc["document"]["caption"], "Bill B-7 from Rani Stores", "{doc}");

    // Approved: the template carries the PDF and the two words.
    {
        let mut s = seen.lock().unwrap();
        s.window_open = false;
        s.template.insert(shop.to_string(), "APPROVED".into());
    }
    let sent = api.ok("POST", &format!("{base}/bill"), &owner, Some(bill("r4", "919800000001"))).await;
    assert_eq!((sent["status"].clone(), sent["repeat"].clone()), (json!("accepted"), json!(false)), "{sent}");
    let mid = sent["message_id"].as_str().unwrap().to_string();
    let tpl = seen.lock().unwrap().sent.last().cloned().unwrap();
    assert_eq!(tpl["template"]["name"], "khaynjo_bill", "{tpl}");
    assert_eq!(tpl["template"]["components"][0]["parameters"][0]["document"]["id"], "media-1");
    let words: Vec<&str> = tpl["template"]["components"][1]["parameters"].as_array().unwrap().iter().map(|p| p["text"].as_str().unwrap()).collect();
    assert_eq!(words, vec!["B-7", "Rani Stores"], "one-line words; the cloud's shop name");

    // The same request again: not resent.
    let before = seen.lock().unwrap().sent.len();
    let again = api.ok("POST", &format!("{base}/bill"), &owner, Some(bill("r4", "919800000001"))).await;
    assert_eq!((again["repeat"].clone(), again["message_id"].clone()), (json!(true), json!(mid.clone())), "{again}");
    assert_eq!(seen.lock().unwrap().sent.len(), before);

    // A number WhatsApp will not take.
    refused("refused", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r5", "919999999999"))).await, 422, "whatsapp_refused");

    // Delivery news from Connect's events; a late "sent" never moves it back.
    {
        let mut s = seen.lock().unwrap();
        s.events.push(json!({ "seq": 1, "kind": "status", "client_ref": shop.to_string(), "message_id": mid, "status": "delivered" }));
        s.events.push(json!({ "seq": 2, "kind": "status", "client_ref": shop.to_string(), "message_id": mid, "status": "sent" }));
    }
    let client = crate::whatsapp::Connect::new(&connect, STAND_IN_CONNECT_KEY);
    assert_eq!(crate::whatsapp::poll_events(&api.pool, &client, &quiet_mail()).await.unwrap(), 2);
    assert_eq!(crate::whatsapp::poll_events(&api.pool, &client, &quiet_mail()).await.unwrap(), 0, "the cursor moved on");
    let sends = api.ok("GET", &format!("{base}/sends?ids=r4,r5,r2,nope"), &owner, None).await;
    let by: std::collections::HashMap<String, String> = sends["sends"].as_array().unwrap().iter()
        .map(|s| (s["request_id"].as_str().unwrap().to_string(), s["status"].as_str().unwrap().to_string())).collect();
    assert_eq!(by.get("r4").map(String::as_str), Some("delivered"), "{sends}");
    assert_eq!(by.get("r5").map(String::as_str), Some("failed"));
    assert_eq!(by.get("r2").map(String::as_str), Some("failed"));
    assert!(!by.contains_key("nope"));
    refused("stranger sends", api.send("GET", &format!("{base}/sends?ids=r4"), Some(&stranger), None).await, 404, "books_not_found");

    // The year ends: no more bills, but the number can still be taken back.
    api.entitle(&owner, shop, "live_cloud", Utc::now() - Duration::days(70)).await;
    refused("lapsed", api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill("r6", "919800000001"))).await, 403, "messaging_not_allowed");
    let gone = api.ok("DELETE", &base, &owner, None).await;
    assert_eq!(gone["removed"], true, "{gone}");

    // An API without a Connect key: WhatsApp is off, and says so.
    let off = Api::start(MOCK_BILLING).await;
    let st = off.ok("GET", &base, &owner, None).await;
    assert_eq!(st["available"], false, "{st}");
    refused("off link", off.send("POST", &format!("{base}/link"), Some(&owner), None).await, 503, "whatsapp_unavailable");
}

/// The whole path against a real Wadhu Connect and its fake Meta Graph (no
/// Meta, no browser): link, sign-up finished on Connect's own page API, the
/// shop's state and bill template, a bill, Meta's signed delivery webhook
/// relayed back as an event, and disconnect. Runs only when
/// `KHAYNJO_E2E_CONNECT_URL` names a dev Connect (`KHAYNJO_E2E_CONNECT_KEY`:
/// its Khaynjo product key; `KHAYNJO_E2E_META_SECRET`: its fake app secret).
#[tokio::test]
#[ignore = "needs Postgres and a dev Wadhu Connect: KHAYNJO_E2E_CONNECT_URL"]
async fn pg_whatsapp_end_to_end_with_a_dev_wadhu_connect() {
    use hmac::Mac;
    let Ok(connect) = std::env::var("KHAYNJO_E2E_CONNECT_URL") else {
        eprintln!("KHAYNJO_E2E_CONNECT_URL not set: skipped");
        return;
    };
    let key = std::env::var("KHAYNJO_E2E_CONNECT_KEY").unwrap_or_else(|_| "wadhu-dev-fake-product-key-khaynjo".into());
    let secret = std::env::var("KHAYNJO_E2E_META_SECRET").unwrap_or_else(|_| "wadhu-dev-fake-app-secret".into());
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let api = Api::start_full(MOCK_BILLING, None, Some((&connect, &key))).await;
    let owner = someone("e2e-owner");
    let shop = api.shop(&owner, Some("Rani Stores")).await;
    let base = format!("/v1/shops/{shop}/whatsapp");
    api.entitle(&owner, shop, "live_cloud", Utc::now() + Duration::days(300)).await;

    let st = api.ok("GET", &base, &owner, None).await;
    assert_eq!((st["available"].clone(), st["connected"].clone()), (json!(true), json!(false)), "{st}");
    let link = api.ok("POST", &format!("{base}/link"), &owner, None).await;
    let url = link["url"].as_str().unwrap();
    assert!(url.starts_with(&format!("{}/signup?t=", connect.trim_end_matches('/'))), "{link}");
    let token = url.rsplit("t=").next().unwrap();
    let info: Value = http.get(format!("{connect}/api/signup/{token}")).send().await.unwrap().json().await.unwrap();
    assert_eq!(info["label"], "Rani Stores", "{info}");
    let phone = format!("dev-phone-e2e-{}", &shop.simple().to_string()[..8]);
    let done = http
        .post(format!("{connect}/api/signup/{token}/complete"))
        .json(&json!({ "code": "dev-fake-code-e2e", "phoneNumberId": phone, "wabaId": "dev-waba-100", "businessId": "dev-business-300" }))
        .send()
        .await
        .unwrap();
    assert_eq!(done.status(), 200, "{}", done.text().await.unwrap());

    let st = api.ok("GET", &base, &owner, None).await;
    assert_eq!(st["connected"], true, "{st}");
    assert!(st["display_phone_number"].is_string(), "{st}");
    assert!(st["bill_template"].is_string(), "the bill template was asked for: {st}");

    let pdf = crate::whatsapp::base64_std(crate::whatsapp::SAMPLE_BILL_PDF);
    let bill = json!({ "request_id": "e2e-1", "to": "+91 98000 00001", "bill_no": "B-1", "shop_name": "Rani Stores", "pdf_base64": pdf });
    let sent = api.send("POST", &format!("{base}/bill"), Some(&owner), Some(bill.clone())).await;
    let (status, sent): (u16, Value) = (sent.0, serde_json::from_str(&sent.1).unwrap());
    if status == 409 {
        // Fake Meta has the template pending and no open window: said so.
        assert_eq!(sent["code"], "whatsapp_template_pending", "{sent}");
        return;
    }
    assert_eq!((status, sent["status"].clone()), (200, json!("accepted")), "{sent}");
    let mid = sent["message_id"].as_str().unwrap().to_string();
    let again = api.ok("POST", &format!("{base}/bill"), &owner, Some(bill)).await;
    assert_eq!(again["repeat"], true, "{again}");

    // Meta's signed webhook: the bill was delivered.
    let hook = json!({ "object": "whatsapp_business_account", "entry": [{ "id": "dev-waba-100", "changes": [{ "field": "messages", "value": {
        "messaging_product": "whatsapp",
        "metadata": { "display_phone_number": "15555550100", "phone_number_id": phone },
        "statuses": [{ "id": mid, "status": "delivered", "timestamp": "1765360900", "recipient_id": "919800000001" }]
    } }] }] }).to_string();
    let mut mac = hmac::Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(hook.as_bytes());
    let sig = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
    let r = http
        .post(format!("{connect}/webhook"))
        .header("Content-Type", "application/json")
        .header("X-Hub-Signature-256", sig)
        .body(hook)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let client = crate::whatsapp::Connect::new(&connect, &key);
    assert!(crate::whatsapp::poll_events(&api.pool, &client, &quiet_mail()).await.unwrap() >= 1);
    let sends = api.ok("GET", &format!("{base}/sends?ids=e2e-1"), &owner, None).await;
    assert_eq!(sends["sends"][0]["status"], "delivered", "{sends}");

    let gone = api.ok("DELETE", &base, &owner, None).await;
    assert_eq!(gone["removed"], true, "{gone}");
    let st = api.ok("GET", &base, &owner, None).await;
    assert_eq!(st["connected"], false, "{st}");
}

/// House accounts are customers like any other: a shop has no cloud until
/// it is bought, a year bought ends and renews like a paid one. Only the
/// price differs: the checkout completes at once for 0, with no gateway,
/// revenue or commission. Nobody else gets that price.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_house_account_buys_like_anyone_for_free() {
    let api = &Api::start(MOCK_BILLING).await;
    let house = HOUSE_WHO;
    let stranger = someone("owner");
    let stranger = stranger.as_str();

    // A new shop has no cloud until it is bought, as anyone's.
    let shop = api.shop(house, Some("Staff test shop")).await;
    assert_eq!(api.entitlement(house, shop).await, Value::Null);
    let status = api.ok("GET", &format!("/v1/sync/books/{shop}/status"), house, None).await;
    assert_eq!(status["messaging_allowed"], json!(false), "{status}");

    // The checkout is free and done at once, whichever provider is asked.
    let checkout = |provider: &'static str, quota: i32| {
        json!({ "plan_id": "live_cloud", "books_id": shop, "quota_gb": quota, "speed_mbps": 10.0, "provider": provider })
    };
    let got = api.ok("POST", "/v1/billing/checkout", house, Some(checkout("paddle", 50))).await;
    assert_eq!((&got["provider"], &got["price_inr_paise"], &got["url"]), (&json!("house"), &json!(0), &json!("")), "{got}");
    // Speed is no longer sold (quota-only price, 2026-12-21): a speed asked
    // for is ignored and the year carries the one fixed speed.
    assert_eq!((&got["quota_gb"], &got["speed_mbps"]), (&json!(50), &json!(2.5)), "{got}");
    let first: Uuid = got["checkout_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(api.checkout_status(first).await, "completed");
    let price: Option<i64> = sqlx::query_scalar("SELECT price_inr_paise FROM billing_checkouts WHERE checkout_id = $1")
        .bind(first)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(price, Some(0), "no revenue");

    // A year, like a paid one: it ends, and sync and WhatsApp are open.
    let ent = api.entitlement(house, shop).await;
    assert_eq!((&ent["plan_id"], &ent["state"]), (&json!("live_cloud"), &json!("live")), "{ent}");
    let ends: DateTime<Utc> = ent["ends_at"].as_str().expect("an end date").parse().unwrap();
    let year = ends - Utc::now();
    assert!(year > chrono::Duration::days(364) && year <= chrono::Duration::days(365), "{ent}");
    assert_eq!(got["ends_at"].as_str().map(|t| t.parse::<DateTime<Utc>>().unwrap()), Some(ends), "the checkout says until when: {got}");
    let status = api.ok("GET", &format!("/v1/sync/books/{shop}/status"), house, None).await;
    assert_eq!(status["messaging_allowed"], json!(true));
    let device = api.device(house, shop).await;
    let pushed = api
        .ok(
            "POST",
            &format!("/v1/sync/books/{shop}/push"),
            house,
            Some(json!({ "device_id": device, "events": [sale(1)] })),
        )
        .await;
    assert_eq!(counts(&pushed).0, 1, "{pushed}");

    // Buying again adds a year after the current end, as for anyone.
    let again = api.ok("POST", "/v1/billing/checkout", house, Some(checkout("mock", 20))).await;
    assert_eq!(again["provider"], json!("house"));
    let ent = api.entitlement(house, shop).await;
    let renewed: DateTime<Utc> = ent["ends_at"].as_str().unwrap().parse().unwrap();
    assert_eq!(renewed, ends + chrono::Duration::days(365), "{ent}");

    // No commission, even with an agent named.
    let owed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM agent_commission_entries e JOIN billing_checkouts c USING (checkout_id) WHERE c.provider = 'house'",
    )
    .fetch_one(&api.pool)
    .await
    .unwrap();
    assert_eq!(owed, 0);

    // Still only for its own shops.
    let theirs = api.shop(stranger, Some("Not staff")).await;
    refused(
        "house checkout for another account's shop",
        api.send(
            "POST",
            "/v1/billing/checkout",
            Some(house),
            Some(json!({ "plan_id": "live_cloud", "books_id": theirs, "provider": "mock" })),
        )
        .await,
        400,
        "books_other_account",
    );

    // Anyone else pays as before, and has no live cloud until they do.
    assert_eq!(api.entitlement(stranger, theirs).await, Value::Null);
    let got = api
        .ok(
            "POST",
            "/v1/billing/checkout",
            stranger,
            Some(json!({ "plan_id": "live_cloud", "books_id": theirs, "quota_gb": 10, "speed_mbps": 2.5, "provider": "mock" })),
        )
        .await;
    assert_eq!(got["provider"], json!("mock"));
    assert!(got["price_inr_paise"].as_i64().unwrap() > 0, "{got}");
    assert_eq!(api.entitlement(stranger, theirs).await, Value::Null, "not paid yet");

    // A year that ran out is not reopened by signing in: it is bought again.
    api.entitle(house, shop, "live_cloud", days_ago(70)).await;
    let ent = api.entitlement(house, shop).await;
    assert_ne!(ent["state"], json!("live"), "{ent}");
}

/// The cloud keeps what Meta said about each shop's bill message: support is
/// told once when it is refused or still not approved after a day, and the
/// shop reads it as late; approval clears it, and a refusal after approval
/// starts the wait again.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_late_or_refused_bill_message_is_reported_once() {
    use crate::whatsapp::track_template;
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let shop = api.shop(&owner, Some("Template shop")).await;
    let mail = quiet_mail();
    let row = |shop: Uuid| async move {
        sqlx::query_as::<_, (String, Option<DateTime<Utc>>)>(
            "SELECT status, alerted_at FROM whatsapp_bill_templates WHERE books_id = $1",
        )
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap()
    };

    assert!(!track_template(&api.pool, &mail, shop, "PENDING").await.unwrap(), "just submitted");
    assert_eq!(row(shop).await, ("PENDING".to_string(), None));

    // A day later, still pending: late, support told once.
    api.sql(&format!(
        "UPDATE whatsapp_bill_templates SET waiting_since = now() - interval '25 hours' WHERE books_id = '{shop}'"
    ))
    .await;
    assert!(track_template(&api.pool, &mail, shop, "PENDING").await.unwrap());
    let told = row(shop).await.1.expect("support told");
    assert!(track_template(&api.pool, &mail, shop, "PENDING").await.unwrap());
    assert_eq!(row(shop).await.1, Some(told), "told once, not on every check");

    // Approved: not late, and a later problem is told again.
    assert!(!track_template(&api.pool, &mail, shop, "APPROVED").await.unwrap());
    assert_eq!(row(shop).await, ("APPROVED".to_string(), None));

    // Refused after approval: late at once, and support told.
    assert!(track_template(&api.pool, &mail, shop, "REJECTED").await.unwrap());
    assert!(row(shop).await.1.is_some());
    let waited: f64 = sqlx::query_scalar(
        "SELECT EXTRACT(EPOCH FROM (now() - waiting_since))::float8 FROM whatsapp_bill_templates WHERE books_id = $1",
    )
    .bind(shop)
    .fetch_one(&api.pool)
    .await
    .unwrap();
    assert!(waited < 60.0, "the wait starts again when it stops being approved: {waited}");
}

/// A request with raw bytes, as the till sends a photo.
async fn send_bytes(api: &Api, method: &str, path: &str, who: &str, body: Vec<u8>) -> (u16, Vec<u8>, Option<String>) {
    let res = api
        .http
        .request(method.parse().unwrap(), format!("{}{path}", api.base))
        .header("Authorization", format!("Bearer dev:{who}:{who}@example.test"))
        .body(body)
        .send()
        .await
        .unwrap();
    let sha = res
        .headers()
        .get("x-photo-sha256")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (res.status().as_u16(), res.bytes().await.unwrap().to_vec(), sha)
}

fn webp(len: usize) -> Vec<u8> {
    let mut b = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
    b.resize(len, 7);
    b
}

/// Photo sync (owner plan step 8): WebP or AVIF up to 500 KB is kept and
/// sent back as it was, counted against the quota; anything else is
/// refused; only a device that may push writes; deleting the photo or the
/// whole cloud copy takes it off storage.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_photos_are_kept_counted_and_deleted() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let dev = ids[0];
    let put = |name: &str| format!("{b}/photos/item/{name}?device_id={dev}");

    let photo = webp(40_000);
    let (status, body, _) = send_bytes(api, "PUT", &put("p1.webp"), owner, photo.clone()).await;
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
    let stored = usage_row(api, shop).await.0;
    assert_eq!(stored, 40_000);
    // The same bytes again store nothing more.
    let (_, body, _) = send_bytes(api, "PUT", &put("p1.webp"), owner, photo.clone()).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["stored"], json!(false));
    assert_eq!(usage_row(api, shop).await.0, 40_000);
    // A changed photo counts its new size only.
    send_bytes(api, "PUT", &put("p1.webp"), owner, webp(30_000)).await;
    assert_eq!(usage_row(api, shop).await.0, 30_000);

    // Refused: a PNG, a WebP named .png, too big, a bad name, a device not registered.
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    for (path, bytes) in [
        (put("p2.webp"), png),
        (put("p2.png"), webp(100)),
        (put("p2.avif"), webp(100)),
        (put("p2.webp"), webp(500 * 1024 + 1)),
        (put("..p2.webp"), webp(100)),
    ] {
        let (status, body, _) = send_bytes(api, "PUT", &path, owner, bytes).await;
        assert_eq!(status, 400, "{path}: {}", String::from_utf8_lossy(&body));
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["code"], json!("photo_invalid"));
    }
    let stranger = Uuid::new_v4();
    let (status, _, _) =
        send_bytes(api, "PUT", &format!("{b}/photos/item/p3.webp?device_id={stranger}"), owner, webp(100)).await;
    assert_eq!(status, 400, "a device the shop never saw wrote a photo");
    // Another account cannot read it.
    let (status, _, _) = send_bytes(api, "GET", &format!("{b}/photos/item/p1.webp"), "someone-else", vec![]).await;
    assert_eq!(status, 404);

    // Listed and sent back as it was.
    send_bytes(api, "PUT", &format!("{b}/photos/brand/bill_logo.webp?device_id={dev}"), owner, webp(5_000)).await;
    let list = api.ok("GET", &format!("{b}/photos"), owner, None).await;
    let names: Vec<String> = list["photos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| format!("{}/{}", p["kind"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    assert_eq!(names, ["brand/bill_logo.webp", "item/p1.webp"]);
    let (status, got, sha) = send_bytes(api, "GET", &format!("{b}/photos/item/p1.webp"), owner, vec![]).await;
    assert_eq!((status, got.len()), (200, 30_000));
    assert_eq!(sha.as_deref(), list["photos"][1]["sha256"].as_str());
    assert_eq!(usage_row(api, shop).await.1, 30_000, "a fresh photo is normal sync");

    // Deleting one takes it off storage; destroying the copy takes the rest.
    let (status, _, _) = send_bytes(api, "DELETE", &put("p1.webp"), owner, vec![]).await;
    assert_eq!(status, 200);
    assert_eq!(usage_row(api, shop).await.0, 5_000);
    let (status, _, _) = send_bytes(api, "GET", &format!("{b}/photos/item/p1.webp"), owner, vec![]).await;
    assert_eq!(status, 404);
    let destroyed = api.ok("DELETE", &b, owner, None).await;
    assert_eq!(destroyed["photos_deleted"], json!(1), "{destroyed}");
    let list = api.ok("GET", &format!("{b}/photos"), owner, None).await;
    assert_eq!(list["photos"], json!([]));
    assert_eq!(usage_row(api, shop).await.0, 0);
}

/// Attached files (2026-12-27): bill photos, PDFs and text files of entries
/// are kept like photos, up to 5 MB, counted against the quota, left by
/// "Delete photos" and taken when the shop's copy is deleted.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_attached_files_are_kept_up_to_5_mb() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let dev = ids[0];
    let put = |kind: &str, name: &str| format!("{b}/photos/{kind}/{name}?device_id={dev}");

    // A PDF just under 5 MB, a bill photo and a note go up.
    let mut pdf = b"%PDF-1.7\n".to_vec();
    pdf.resize(5 * 1024 * 1024, b'x');
    for (name, bytes) in [
        ("sale.s-1.a1.pdf", pdf.clone()),
        ("expense.e-1.a2.webp", webp(20_000)),
        ("party.p-1.a3.txt", "paid by UPI ✓".as_bytes().to_vec()),
    ] {
        let (status, body, _) = send_bytes(api, "PUT", &put("attachment", name), owner, bytes).await;
        assert_eq!(status, 200, "{name}: {}", String::from_utf8_lossy(&body));
    }
    let text_len = "paid by UPI ✓".len() as i64;
    let stored = 5 * 1024 * 1024 + 20_000 + text_len;
    assert_eq!(usage_row(api, shop).await.0, stored);

    // Refused: over 5 MB, not what the name says, not an entry's file.
    let mut big = pdf.clone();
    big.push(b'x');
    for (name, bytes) in [
        ("sale.s-1.big.pdf", big),
        ("sale.s-1.fake.pdf", webp(100)),
        ("sale.s-1.bin.txt", vec![0u8, 1, 2]),
        ("staff.x.a.pdf", b"%PDF-1.7".to_vec()),
        ("sale.s-1.a.exe", b"MZ".to_vec()),
    ] {
        let (status, body, _) = send_bytes(api, "PUT", &put("attachment", name), owner, bytes).await;
        assert_eq!(status, 400, "{name}: {}", String::from_utf8_lossy(&body));
        assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["code"], json!("photo_invalid"));
    }
    // A photo is still at most 500 KB, even on the new routes.
    let (status, _, _) = send_bytes(api, "PUT", &put("item", "big.webp"), owner, webp(500 * 1024 + 1)).await;
    assert_eq!(status, 400);

    // Listed with the photos and sent back whole.
    send_bytes(api, "PUT", &put("item", "dish.webp"), owner, webp(3_000)).await;
    let list = api.ok("GET", &format!("{b}/photos"), owner, None).await;
    let names: Vec<String> = list["photos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| format!("{}/{}", p["kind"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        names,
        ["attachment/expense.e-1.a2.webp", "attachment/party.p-1.a3.txt", "attachment/sale.s-1.a1.pdf", "item/dish.webp"]
    );
    let (status, got, _) = send_bytes(api, "GET", &format!("{b}/photos/attachment/sale.s-1.a1.pdf"), owner, vec![]).await;
    assert_eq!((status, got.len()), (200, pdf.len()));
    assert_eq!(got, pdf);

    // "Delete photos" leaves the attached files.
    let gone = api.ok("DELETE", &format!("{b}/photos?device_id={dev}"), owner, None).await;
    assert_eq!(gone["deleted"], json!(1), "{gone}");
    assert_eq!(usage_row(api, shop).await.0, stored);
    let (status, _, _) = send_bytes(api, "GET", &format!("{b}/photos/attachment/party.p-1.a3.txt"), owner, vec![]).await;
    assert_eq!(status, 200);

    // One deleted; then deleting the shop's copy takes the rest.
    let (status, _, _) = send_bytes(api, "DELETE", &put("attachment", "party.p-1.a3.txt"), owner, vec![]).await;
    assert_eq!(status, 200);
    assert_eq!(usage_row(api, shop).await.0, stored - text_len);
    let destroyed = api.ok("DELETE", &b, owner, None).await;
    assert_eq!(destroyed["photos_deleted"], json!(2), "{destroyed}");
    assert_eq!(usage_row(api, shop).await.0, 0);
}

/// Staff PINs (2026-12-24): the hash is kept sealed, only the newest of a
/// person stays, a removed person's goes, and the shop's own pull opens it.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_staff_pin_hashes_are_kept_sealed_and_only_the_newest() {
    std::env::set_var("PIN_SEAL_KEY", "22".repeat(32));
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let dev = ids[0];
    let ev = |ty: &str, payload: Value| json!({
        "event_id": Uuid::new_v4(), "branch_id": "", "event_type": ty, "schema_ver": 1, "hlc": "", "payload": payload
    });
    let staff = |id: &str, pin: &str| json!({ "t": "staff", "row": { "id": id, "name": id, "pin_hash": pin, "password_hash": "pw" } });
    let first = ev("row.put", staff("s1", "sha256:aa:old"));
    let events = vec![
        first.clone(),
        ev("row.put", staff("s1", "sha256:aa:new")),
        ev("row.put", staff("s2", "sha256:bb:gone")),
        ev("row.del", json!({ "t": "staff", "key": { "id": "s2" } })),
    ];
    let pushed = api.ok("POST", &format!("{b}/push"), owner, Some(json!({ "device_id": dev, "events": events }))).await;
    assert_eq!(pushed["accepted"], json!(4), "{pushed}");
    // The same event again is a duplicate, not a mismatch.
    let again = api.ok("POST", &format!("{b}/push"), owner, Some(json!({ "device_id": dev, "events": [first] }))).await;
    assert_eq!(again["duplicates"], json!(1), "{again}");

    let kept: Vec<Value> = sqlx::query_scalar("SELECT payload_json FROM book_events WHERE books_id = $1 ORDER BY seq")
        .bind(shop)
        .fetch_all(&api.pool)
        .await
        .unwrap();
    let text = serde_json::to_string(&kept).unwrap();
    assert!(!text.contains("sha256") && !text.contains("password_hash"), "kept as it came: {text}");
    let with_pin = kept.iter().filter(|p| p["row"].get("pin_hash").is_some()).count();
    assert_eq!(with_pin, 1, "only s1's newest keeps one: {text}");
    let quarantined: i64 = sqlx::query_scalar("SELECT count(*) FROM event_quarantine WHERE books_id = $1")
        .bind(shop)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(quarantined, 0);

    let pulled = api.ok("GET", &format!("{b}/pull?after_seq=0"), owner, None).await;
    let pins: Vec<(String, Option<String>)> = pulled["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["event_type"] == "row.put")
        .map(|e| (e["payload"]["row"]["id"].as_str().unwrap().to_string(), e["payload"]["row"]["pin_hash"].as_str().map(str::to_string)))
        .collect();
    assert_eq!(
        pins,
        vec![("s1".into(), None), ("s1".into(), Some("sha256:aa:new".into())), ("s2".into(), None)],
        "{pulled}"
    );
}

/// Clearing history (owner plan step 9): the events the Server names go,
/// with the sale's later corrections and its rows; the rest stays; the
/// bytes come off storage. Deleting every photo empties the photo store.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_clearing_history_deletes_only_what_is_named() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let dev = ids[0];
    let ev = |ty: &str, payload: Value| json!({
        "event_id": Uuid::new_v4(), "branch_id": "", "event_type": ty, "schema_ver": 1, "hlc": "", "payload": payload
    });
    let events = vec![
        ev("sale.finalize", json!({ "id": "s-old" })),
        ev("sale.void", json!({ "sale_id": "s-old" })),
        ev("sale.amend", json!({ "sale": { "id": "s-old" } })),
        ev("stock.move", json!({ "id": "m-old", "delta_qty": -2 })),
        ev("row.put", json!({ "t": "credit_ledger", "row": { "id": "c-old", "amount_paise": 500 } })),
        ev("row.put", json!({ "t": "sale_payments", "row": { "id": "p-1", "sale_id": "s-old" } })),
        // Kept: a newer sale, a newer move, a newer row, the menu.
        ev("sale.finalize", json!({ "id": "s-new" })),
        ev("stock.move", json!({ "id": "m-new", "delta_qty": 1 })),
        ev("row.put", json!({ "t": "credit_ledger", "row": { "id": "c-new", "amount_paise": 100 } })),
        ev("product.upsert", json!({ "id": "tea" })),
    ];
    let pushed = api.ok("POST", &format!("{b}/push"), owner, Some(json!({ "device_id": dev, "events": events }))).await;
    assert_eq!(pushed["accepted"], json!(10), "{pushed}");
    let before = usage_row(api, shop).await.0;

    // Only a device that may push clears.
    let stranger = json!({ "device_id": Uuid::new_v4(), "sale_ids": ["s-old"] });
    assert_eq!(api.send("POST", &format!("{b}/clear"), Some(owner), Some(stranger)).await.0, 400);
    let bad = json!({ "device_id": dev, "rows": [{ "t": "credit_ledger; drop", "key": "id", "ids": ["x"] }] });
    assert_eq!(api.send("POST", &format!("{b}/clear"), Some(owner), Some(bad)).await.0, 400);

    let cleared = api
        .ok(
            "POST",
            &format!("{b}/clear"),
            owner,
            Some(json!({
                "device_id": dev,
                "sale_ids": ["s-old"],
                "move_ids": ["m-old"],
                "rows": [
                    { "t": "credit_ledger", "key": "id", "ids": ["c-old"] },
                    { "t": "sale_payments", "key": "sale_id", "ids": ["s-old"] }
                ]
            })),
        )
        .await;
    assert_eq!(cleared["deleted"], json!(6), "{cleared}");
    let freed = cleared["freed_bytes"].as_i64().unwrap();
    assert!(freed > 6 * crate::usage::EVENT_OVERHEAD_BYTES, "{cleared}");
    assert_eq!(usage_row(api, shop).await.0, before - freed);

    let pulled = api.ok("GET", &format!("{b}/pull?after_seq=0"), owner, None).await;
    let mut left: Vec<String> = pulled["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let p = &e["payload"];
            p["id"].as_str().or(p["row"]["id"].as_str()).unwrap_or("").to_string()
        })
        .collect();
    left.sort();
    assert_eq!(left, ["c-new", "m-new", "s-new", "tea"]);

    // Every photo goes at once.
    for name in ["a.webp", "b.webp"] {
        send_bytes(api, "PUT", &format!("{b}/photos/item/{name}?device_id={dev}"), owner, webp(1_000)).await;
    }
    let (status, body, _) = send_bytes(api, "DELETE", &format!("{b}/photos?device_id={dev}"), owner, vec![]).await;
    assert_eq!(status, 200);
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["deleted"], json!(2));
    assert_eq!(api.ok("GET", &format!("{b}/photos"), owner, None).await["photos"], json!([]));
}

/// View on demand (owner plan step 10): another device of the owner reads a
/// day's takings, one bill and the items with stock, worked out by the
/// cloud; voids and amends count as they stand now; nothing is metered and
/// another account sees nothing.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_viewing_a_shop_reads_what_one_screen_shows() {
    let api = &Api::start(MOCK_BILLING).await;
    let owner = someone("owner");
    let owner = owner.as_str();
    let (shop, b, ids) = live_shop(api, owner, 1).await;
    let dev = ids[0];
    let ev = |ty: &str, payload: Value| json!({
        "event_id": Uuid::new_v4(), "branch_id": "", "event_type": ty, "schema_ver": 1, "hlc": "", "payload": payload
    });
    let bill = |id: &str, at: &str, total: i64, method: &str, lines: Value| json!({
        "id": id, "created_at": at, "user_at": at, "total_paise": total, "tax_paise": total / 21,
        "net_paise": total - total / 21, "pay_method": method, "status": "completed",
        "invoice_no": format!("INV-{id}"), "created_by_name": "Asha", "lines": lines
    });
    let tea = |qty: i64| json!({ "name": "Tea", "qty": qty, "line_total_paise": qty * 2000, "unit_label": "" });
    let rice = json!({ "name": "Rice", "qty": 0, "qty_milli": 1500, "line_total_paise": 9000, "unit_label": "kg" });
    let events = vec![
        ev("row.put", json!({ "t": "meta", "row": { "key": "currency", "value": "INR" } })),
        ev("row.put", json!({ "t": "meta", "row": { "key": "language", "value": "hi" } })),
        ev("row.put", json!({ "t": "categories", "row": { "id": "cat-1", "name": "Drinks" } })),
        ev("product.upsert", json!({ "id": "tea", "name": "Tea", "price": 2000, "category_id": "cat-1", "stock_qty": 4, "archived": false })),
        ev("product.upsert", json!({ "id": "rice", "name": "Rice", "price": 6000, "stock_qty": -1, "unit_label": "kg" })),
        ev("product.upsert", json!({ "id": "gone", "name": "Old dish", "price": 1, "archived": true })),
        ev("stock.move", json!({ "id": "m1", "product_id": "tea", "delta_qty": 6 })),
        ev("stock.move", json!({ "id": "m2", "product_id": "tea", "delta_qty": -3 })),
        // A rename later carries today's count; it does not count again.
        ev("product.upsert", json!({ "id": "tea", "name": "Tea", "price": 2000, "category_id": "cat-1", "stock_qty": 7 })),
        // The day (IST): two bills, one voided, one amended. One the day before.
        ev("sale.finalize", {
            let mut a = bill("a", "2026-12-21T09:00:00+05:30", 6000, "cash", json!([tea(3)]));
            a["stock_moves"] = json!([{ "id": "m3", "product_id": "tea", "delta_qty": -3 }]);
            a
        }),
        ev("sale.finalize", bill("b", "2026-12-21T13:00:00+05:30", 9000, "upi", json!([rice]))),
        ev("sale.finalize", bill("c", "2026-12-21T20:00:00+05:30", 2000, "cash", json!([tea(1)]))),
        ev("sale.void", json!({ "sale_id": "c", "status": "voided", "reason": "wrong table", "actor_name": "Asha", "at": "2026-12-21T20:05:00+05:30" })),
        ev("sale.amend", json!({ "sale": bill("a", "2026-12-21T09:00:00+05:30", 4000, "card", json!([tea(2)])), "reason": "one tea less", "actor_name": "Owner", "at": "2026-12-21T09:10:00+05:30" })),
        ev("sale.finalize", bill("y", "2026-12-20T23:00:00+05:30", 99900, "cash", json!([tea(1)]))),
    ];
    let pushed = api.ok("POST", &format!("{b}/push"), owner, Some(json!({ "device_id": dev, "events": events }))).await;
    assert_eq!(pushed["accepted"], json!(15), "{pushed}");
    let sent_before = usage_row(api, shop).await;

    let v = format!("/v1/view/books/{shop}");
    let about = api.ok("GET", &format!("{v}/shop"), owner, None).await;
    assert_eq!(about["settings"], json!({ "currency": "INR" }), "{about}");

    let day = "from=2026-12-21T00:00:00%2B05:30&to=2026-12-22T00:00:00%2B05:30";
    let sales = api.ok("GET", &format!("{v}/sales?{day}"), owner, None).await;
    assert_eq!(sales["bills"], json!(2), "{sales}");
    assert_eq!(sales["total_paise"], json!(13000), "{sales}");
    assert_eq!(sales["voided"], json!({ "bills": 1, "total_paise": 2000 }));
    assert_eq!(
        sales["by_method"],
        json!([
            { "method": "upi", "bills": 1, "total_paise": 9000 },
            { "method": "card", "bills": 1, "total_paise": 4000 }
        ])
    );
    assert_eq!(
        sales["top_items"],
        json!([
            { "name": "Rice", "unit": "kg", "qty_milli": 1500, "total_paise": 9000 },
            { "name": "Tea", "unit": "", "qty_milli": 2000, "total_paise": 4000 }
        ])
    );
    let listed: Vec<&str> = sales["list"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(listed, ["c", "b", "a"]);
    assert_eq!(sales["list"][0]["status"], json!("voided"));
    assert_eq!(sales["more"], json!(false));
    // A month at most.
    let long = "from=2026-11-01T00:00:00Z&to=2026-12-22T00:00:00Z";
    assert_eq!(api.send("GET", &format!("{v}/sales?{long}"), Some(owner), None).await.0, 400);

    let one = api.ok("GET", &format!("{v}/bills/a"), owner, None).await;
    assert_eq!(one["sale"]["total_paise"], json!(4000), "{one}");
    assert_eq!(one["changes"][0]["kind"], json!("amend"));
    assert_eq!(one["changes"][0]["reason"], json!("one tea less"));
    let voided = api.ok("GET", &format!("{v}/bills/c"), owner, None).await;
    assert_eq!(voided["status"], json!("voided"));
    assert_eq!(api.send("GET", &format!("{v}/bills/nope"), Some(owner), None).await.0, 404);

    let items = api.ok("GET", &format!("{v}/items"), owner, None).await;
    assert_eq!(
        items["items"],
        json!([
            { "id": "tea", "name": "Tea", "price_paise": 2000, "available": true, "category": "Drinks",
              "kind": "", "unit": "", "on_hand": 4 },
            { "id": "rice", "name": "Rice", "price_paise": 6000, "available": true, "category": "",
              "kind": "", "unit": "kg", "on_hand": null }
        ]),
        "{items}"
    );

    // Viewing is not a copy: nothing counted.
    assert_eq!(usage_row(api, shop).await, sent_before);
    // Another account sees nothing.
    let stranger = someone("stranger");
    assert_ne!(api.send("GET", &format!("{v}/items"), Some(stranger.as_str()), None).await.0, 200);
}

/// 2026-12-22: the owner signed in to the app as a second account and saw
/// the first account's shop. That came from the device, not the cloud — and
/// this keeps it so: a live, paid shop with a sale, a photo and WhatsApp on
/// it answers a second account on every route that names a shop as if it
/// did not exist, and the shop, its paid year and its data are untouched
/// afterwards. A route added later that names a shop must join this list.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_a_second_account_reaches_nothing_of_the_first_accounts_shop() {
    let (connect, _seen) = stand_in_connect().await;
    let api = &Api::start_connect(MOCK_BILLING, &connect).await;
    let (first, second) = (someone("first"), someone("second"));
    let (first, second) = (first.as_str(), second.as_str());
    let (shop, b, ids) = live_shop(api, first, 1).await;
    let dev = ids[0];
    api.ok("POST", &format!("{b}/lease"), first, Some(json!({ "device_id": dev }))).await;
    api.ok("POST", &format!("{b}/push"), first, Some(json!({ "device_id": dev, "events": [sale(1)] }))).await;
    let (status, _, _) =
        send_bytes(api, "PUT", &format!("{b}/photos/item/p1.webp?device_id={dev}"), first, webp(100)).await;
    assert_eq!(status, 200, "the first account's photo");
    let before = api.ok("GET", &format!("{b}/status"), first, None).await;
    let paid = api.entitlement(first, shop).await;
    assert!(!paid.is_null(), "the shop is paid");

    // The second account signs in (its own account row) and has a shop of its own.
    let own = api.shop(second, Some("Second's shop")).await;
    let list = api.ok("GET", "/v1/sync/books", second, None).await;
    let listed: Vec<String> = list["books"]
        .as_array()
        .or_else(|| list.as_array())
        .unwrap_or_else(|| panic!("no list: {list}"))
        .iter()
        .map(|s| s["books_id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(listed, vec![own.to_string()], "the second account's list names another's shop");

    let v = format!("/v1/view/books/{shop}");
    let w = format!("/v1/shops/{shop}/whatsapp");
    let device = json!({ "device_id": Uuid::new_v4() });
    let routes: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", format!("{b}/fingerprint"), None),
        ("POST", format!("{b}/devices"), Some(device.clone())),
        ("POST", format!("{b}/lease"), Some(device.clone())),
        ("POST", format!("{b}/push"), Some(json!({ "device_id": dev, "events": [sale(2)] }))),
        ("GET", format!("{b}/pull"), None),
        ("GET", format!("{b}/status"), None),
        ("POST", format!("{b}/clear"), Some(json!({ "device_id": dev, "sale_ids": ["s1"] }))),
        ("GET", format!("{b}/photos"), None),
        ("GET", format!("{b}/photos/item/p1.webp"), None),
        ("DELETE", format!("{b}/photos/item/p1.webp?device_id={dev}"), None),
        ("DELETE", format!("{b}/photos?device_id={dev}"), None),
        ("GET", format!("{v}/shop"), None),
        ("GET", format!("{v}/sales"), None),
        ("GET", format!("{v}/bills/s1"), None),
        ("GET", format!("{v}/items"), None),
        ("GET", w.clone(), None),
        ("POST", format!("{w}/link"), None),
        ("DELETE", w.clone(), None),
        (
            "POST",
            format!("{w}/bill"),
            Some(json!({ "request_id": "r1", "to": "919800000001", "bill_no": "B-1", "shop_name": "", "pdf_base64": "JVBERi0xLjQK" })),
        ),
        ("GET", format!("{w}/sends"), None),
        ("DELETE", b.clone(), None),
    ];
    for (method, path, body) in &routes {
        refused(
            &format!("second account: {method} {path}"),
            api.send(method, path, Some(second), body.clone()).await,
            404,
            "books_not_found",
        );
    }
    let (status, _, _) = send_bytes(api, "PUT", &format!("{b}/photos/item/p2.webp?device_id={dev}"), second, webp(100)).await;
    assert_eq!(status, 404, "the second account wrote a photo");
    refused(
        "second account registers the shop",
        api.ensure(second, shop, json!("Mine now")).await,
        409,
        "books_other_account",
    );
    refused(
        "second account buys for the shop",
        api.send("POST", "/v1/billing/checkout", Some(second), Some(json!({ "plan_id": "live_cloud", "books_id": shop }))).await,
        400,
        "books_other_account",
    );

    // The first account's shop is as it was: owner, name, paid year, data, photo.
    assert_eq!(db::book_owner(&api.pool, shop).await.unwrap(), Some(api.account_id(first).await));
    let after = api.ok("GET", &format!("{b}/status"), first, None).await;
    assert_eq!(after["event_count"], before["event_count"], "{before} → {after}");
    assert_eq!(after["display_name"], before["display_name"]);
    assert_eq!(api.entitlement(first, shop).await, paid, "the paid year moved");
    let (status, body, _) = send_bytes(api, "GET", &format!("{b}/photos/item/p1.webp"), first, vec![]).await;
    assert_eq!((status, body.len()), (200, 100), "the first account's photo is gone");
    assert_eq!(api.shop_row(shop).await.0.as_deref(), Some("Shop"));
}

/// The account page gets Paddle's customer id of the account's last paid
/// Paddle checkout (`pwCustomer` for Paddle Retain): none before a payment,
/// Paddle's `ctm_…` after one, never for another account, and nothing that
/// is not a Paddle customer id.
#[tokio::test]
#[ignore = "needs KHAYNJO_TEST_DATABASE_URL"]
async fn pg_billing_config_gives_the_paddle_customer_of_the_last_payment() {
    let (paddle, _) = fake_paddle(json!({})).await;
    let api = &Api::start(&paddle_with_dummy_keys(&paddle)).await;
    let secret = "pdl_ntfsec_dummy";
    let owner = someone("owner");
    let owner = owner.as_str();
    let stranger = someone("stranger");
    let account = api.account_id(owner).await;
    let shop = api.shop(owner, Some("Shop")).await;
    let config = |who: String| async move { api.ok("GET", "/v1/billing/config", &who, None).await };
    assert_eq!(config(owner.to_string()).await["paddle_customer_id"], Value::Null, "no payment yet");

    let paid = |txn: &str, customer: &str| {
        paddle_event(
            &new_event_id(),
            "transaction.completed",
            json!({ "id": txn, "status": "completed", "customer_id": customer, "currency_code": "INR", "details": { "totals": { "subtotal": "1000005", "discount": "0", "tax": "180001" } } }),
        )
    };
    let txn = new_transaction_id();
    api.paddle_checkout(account, shop, &txn).await;
    let got = api.webhook(secret, &paid(&txn, "ctm_01paidbyowner")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(config(owner.to_string()).await["paddle_customer_id"], json!("ctm_01paidbyowner"));
    assert_eq!(config(stranger.clone()).await["paddle_customer_id"], Value::Null, "another account's customer");

    // A later payment whose customer id is not one is not taken.
    let shop2 = api.shop(owner, Some("Second")).await;
    let txn2 = new_transaction_id();
    api.paddle_checkout(account, shop2, &txn2).await;
    let got = api.webhook(secret, &paid(&txn2, "<script>")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    assert_eq!(config(owner.to_string()).await["paddle_customer_id"], json!("ctm_01paidbyowner"));
}

/// A stand-in for Paddle's `GET /ips`: answers `list` (or 500 when `None`),
/// and counts the requests.
async fn fake_paddle_ips(list: Option<Vec<&'static str>>) -> (String, Arc<AtomicUsize>) {
    use axum::response::IntoResponse;
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    let app = axum::Router::new().route(
        "/ips",
        axum::routing::get(move || {
            let counter = counter.clone();
            let list = list.clone();
            async move {
                counter.fetch_add(1, Ordering::SeqCst);
                match list {
                    Some(list) => axum::Json(json!({ "data": { "ipv4_cidrs": list } })).into_response(),
                    None => axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, asked)
}

/// A signed Paddle webhook that arrives through the load balancer:
/// `forwarded` is the `X-Forwarded-For` the balancer passes on.
async fn webhook_from(api: &Api, secret: &str, forwarded: &str, body: &str) -> Got {
    let ts = Utc::now().timestamp();
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(format!("{ts}:{body}").as_bytes());
    let signature = format!("ts={ts};h1={}", hex::encode(mac.finalize().into_bytes()));
    api.send_raw(
        "POST",
        "/v1/billing/webhooks/paddle",
        &[("Paddle-Signature", signature.as_str()), ("X-Forwarded-For", forwarded)],
        body,
    )
    .await
}

/// Only Paddle's own addresses, as its `/ips` lists them, may deliver a
/// webhook; the signature is still checked; a sender that wrote a Paddle
/// address into `X-Forwarded-For` itself is judged by the address the load
/// balancer appended; and when the list cannot be had the signature alone
/// decides, so no real payment is lost to it.
#[tokio::test]
#[ignore = "needs KHAYNJO_TEST_DATABASE_URL"]
async fn pg_paddle_webhook_only_from_paddle_ips() {
    let secret = "pdl_ntfsec_ipgate";
    let event = || json!({ "event_id": format!("evt_{}", Uuid::new_v4().simple()), "event_type": "subscription.created", "data": {} }).to_string();
    let (paddle, asked) = fake_paddle_ips(Some(vec!["34.232.58.13/32", "52.11.166.252/32"])).await;
    let api = Api::start(&[
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "sandbox"),
        ("PADDLE_WEBHOOK_SECRET", secret),
        ("PADDLE_API_BASE", paddle.as_str()),
        ("PADDLE_WEBHOOK_IP_CHECK", "1"),
    ])
    .await;

    let got = webhook_from(&api, secret, "34.232.58.13", &event()).await;
    assert_eq!(got.0, 200, "a listed sender: {}", got.1);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the list was fetched once");
    let got = webhook_from(&api, secret, "52.11.166.252", &event()).await;
    assert_eq!(got.0, 200, "a listed sender: {}", got.1);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "and kept, not fetched for every webhook");

    // Signed, but not from Paddle: refused. (The list was fetched under a
    // minute ago, so it is not asked for again; `paddle_ips` tests the
    // fetch-again for an unknown sender.)
    refused("a signed webhook from an unlisted sender", webhook_from(&api, secret, "203.0.113.9", &event()).await, 403, "not_paddle_sender");
    // A Paddle address written by the caller comes before the one the balancer appended.
    refused("a forged X-Forwarded-For", webhook_from(&api, secret, "34.232.58.13, 203.0.113.9", &event()).await, 403, "not_paddle_sender");
    assert_eq!(asked.load(Ordering::SeqCst), 1, "Paddle is not asked again within a minute");
    // A listed sender still needs the signature.
    refused("a listed sender with a wrong signature", webhook_from(&api, "pdl_ntfsec_other", "34.232.58.13", &event()).await, 400, "bad_request");

    // Paddle's list cannot be had: the signature decides, as before.
    let (down, down_asked) = fake_paddle_ips(None).await;
    let api = Api::start(&[
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "sandbox"),
        ("PADDLE_WEBHOOK_SECRET", secret),
        ("PADDLE_API_BASE", down.as_str()),
        ("PADDLE_WEBHOOK_IP_CHECK", "1"),
    ])
    .await;
    let got = webhook_from(&api, secret, "203.0.113.9", &event()).await;
    assert_eq!(got.0, 200, "no list: a signed webhook is taken: {}", got.1);
    assert_eq!(down_asked.load(Ordering::SeqCst), 1);
    refused("no list: an unsigned webhook", webhook_from(&api, "pdl_ntfsec_other", "203.0.113.9", &event()).await, 400, "bad_request");

    // Switched off: no list is asked for.
    let (off, off_asked) = fake_paddle_ips(Some(vec!["34.232.58.13/32"])).await;
    let api = Api::start(&[
        ("BILLING_ENABLED", "1"),
        ("BILLING_MODE", "sandbox"),
        ("PADDLE_WEBHOOK_SECRET", secret),
        ("PADDLE_API_BASE", off.as_str()),
        ("PADDLE_WEBHOOK_IP_CHECK", "0"),
    ])
    .await;
    let got = webhook_from(&api, secret, "203.0.113.9", &event()).await;
    assert_eq!(got.0, 200, "gate off: {}", got.1);
    assert_eq!(off_asked.load(Ordering::SeqCst), 0);
}


/// How many rows of a shop each kept table holds: events, devices, photos,
/// WhatsApp sends, usage.
async fn shop_rows(api: &Api, shop: Uuid) -> (i64, i64, i64, i64, i64) {
    let n = |sql: &'static str| async move {
        sqlx::query_scalar::<_, i64>(sql).bind(shop).fetch_one(&api.pool).await.unwrap()
    };
    (
        n("SELECT count(*) FROM book_events WHERE books_id = $1").await,
        n("SELECT count(*) FROM devices WHERE books_id = $1").await,
        n("SELECT count(*) FROM shop_photos WHERE books_id = $1").await,
        n("SELECT count(*) FROM whatsapp_sends WHERE books_id = $1").await,
        n("SELECT count(*) FROM shop_usage WHERE books_id = $1").await,
    )
}

async fn books_row(api: &Api, shop: Uuid) -> Option<(Uuid, Option<String>)> {
    sqlx::query_as("SELECT account_id, display_name FROM books WHERE books_id = $1")
        .bind(shop)
        .fetch_optional(&api.pool)
        .await
        .unwrap()
}

/// A shop with a paid year, a device, sales, a photo, a WhatsApp send and
/// a linked number, and a second shop with nothing paid.
async fn full_shops(api: &Api, token: &str, connect: &Arc<Mutex<ConnectSeen>>) -> (Uuid, Uuid, Uuid) {
    let paid = Uuid::new_v4();
    let got = api.send_as("POST", "/v1/sync/books", token, Some(json!({ "books_id": paid, "display_name": "Rani Stores" }))).await;
    assert_eq!(got.0, 201, "{}", got.1);
    let account: Uuid = Uuid::parse_str(api.ok_as("GET", "/v1/me", token, None).await["account_id"].as_str().unwrap()).unwrap();
    let mut conn = api.pool.acquire().await.unwrap();
    db::upsert_shop_entitlement(
        &mut conn,
        paid,
        account,
        "live_cloud",
        "mock",
        None,
        None,
        Utc::now() - Duration::days(165),
        Utc::now() + Duration::days(200),
        Some(10),
        Some(2.5),
        true,
        Some(500000),
    )
    .await
    .unwrap();
    drop(conn);
    let b = format!("/v1/sync/books/{paid}");
    let dev = Uuid::new_v4();
    api.ok_as("POST", &format!("{b}/devices"), token, Some(json!({ "device_id": dev }))).await;
    api.ok_as("POST", &format!("{b}/push"), token, Some(json!({ "device_id": dev, "events": [sale(1), sale(2)] }))).await;
    let res = api
        .http
        .put(format!("{}{b}/photos/item/p1.webp?device_id={dev}", api.base))
        .header("Authorization", format!("Bearer dev:{token}"))
        .body(webp(1_000))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 200);
    sqlx::query("INSERT INTO whatsapp_sends (send_id, books_id, request_id, kind, to_addr, status) VALUES ($1, $2, 'r1', 'bill', '919800011111', 'sent')")
        .bind(Uuid::new_v4())
        .bind(paid)
        .execute(&api.pool)
        .await
        .unwrap();
    connect.lock().unwrap().connected.insert(paid.to_string());
    let unpaid = Uuid::new_v4();
    let got = api.send_as("POST", "/v1/sync/books", token, Some(json!({ "books_id": unpaid, "display_name": "Chai Corner" }))).await;
    assert_eq!(got.0, 201, "{}", got.1);
    (paid, unpaid, dev)
}

/// Account deletion end to end (owner decisions 2026-12-24): the account is
/// closed at once, the data is kept only for the days chosen, the same
/// person (verified email or recovery code) can take it back, nobody else
/// can, and the purge removes everything but payment records and a paid
/// year still running.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_account_deletion_keeps_only_what_was_chosen_and_returns_to_the_same_person() {
    let (connect, seen) = stand_in_connect().await;
    let api = &Api::start_connect(MOCK_BILLING, &connect).await;
    let me = someone("deleter");
    let email = format!("{me}@example.test");
    let first = format!("{me}:{email}");
    let (paid, unpaid, dev) = full_shops(api, &first, &seen).await;
    let old_account = api.account_id_as(&first).await;

    // What the page shows: both shops, kept at most until the paid year ends.
    let view = api.ok_as("GET", "/v1/me/deletion", &first, None).await;
    assert_eq!(view["shops"].as_array().unwrap().len(), 2, "{view}");
    let max = view["max_keep_days"].as_i64().unwrap();
    assert!((199..=200).contains(&max), "{view}");
    assert_eq!(view["unfinished"], json!(false));

    // Refused: an old sign-in, no typed DELETE, more days than allowed.
    let del = |keep: i64| json!({ "confirm": "DELETE", "keep_days": keep });
    refused("stale", api.send_as("POST", "/v1/me/delete", &format!("{first}:stale"), Some(del(5))).await, 403, "sign_in_again");
    refused("no confirm", api.send_as("POST", "/v1/me/delete", &first, Some(json!({ "confirm": "yes", "keep_days": 5 }))).await, 400, "bad_request");
    refused("too long", api.send_as("POST", "/v1/me/delete", &first, Some(del(max + 1))).await, 400, "keep_too_long");
    assert_eq!(shop_rows(api, paid).await.0, 2, "a refused delete changed something");

    // Deleted, data kept 60 days.
    let done = api.ok_as("POST", "/v1/me/delete", &first, Some(del(60))).await;
    let code = done["recovery_code"].as_str().unwrap().to_string();
    assert!(done["data_kept_until"].is_string() && done["recover_by_email"] == json!(true), "{done}");
    let row: (Option<String>, Option<String>, String, Option<String>) = sqlx::query_as(
        "SELECT email, phone, firebase_uid, recover_email FROM accounts WHERE account_id = $1",
    )
    .bind(old_account)
    .fetch_one(&api.pool)
    .await
    .unwrap();
    assert_eq!((row.0, row.1), (None, None), "contact details stayed on the closed account");
    assert!(row.2.starts_with("deleted:"), "{}", row.2);
    assert_eq!(row.3.as_deref(), Some(email.as_str()));
    // Deleting twice does nothing more.
    let again = api.account_id_as(&first).await;
    assert_ne!(again, old_account, "the old sign-in reached the closed account");

    // The old sign-in (its Firebase user was not deleted here) is a new,
    // empty account, told to finish; it reaches none of the shops.
    let view = api.ok_as("GET", "/v1/me/deletion", &first, None).await;
    assert_eq!(view["unfinished"], json!(true), "{view}");
    assert_eq!(view["shops"].as_array().unwrap().len(), 0);
    let books = api.ok_as("GET", "/v1/sync/books", &first, None).await;
    assert!(books["books"].as_array().map_or(true, |b| b.is_empty()), "{books}");
    let push = api
        .send_as("POST", &format!("/v1/sync/books/{paid}/push"), &first, Some(json!({ "device_id": dev, "events": [sale(3)] })))
        .await;
    assert_eq!(push.0, 404, "a deleted account's shop took a push: {}", push.1);
    refused("re-register", api.send_as("POST", "/v1/sync/books", &first, Some(json!({ "books_id": paid }))).await, 409, "books_other_account");

    // The shop on the old device asks who may take it.
    let claim = |token: String| async move {
        api.ok_as("GET", &format!("/v1/sync/books/{paid}/claim"), &token, None).await["state"].clone()
    };
    assert_eq!(claim(format!("{}:{email}", someone("same"))).await, json!("kept_for_you"));
    assert_eq!(claim(format!("{}:{email}:unverified", someone("same"))).await, json!("taken"));
    assert_eq!(claim(format!("{}:x@example.test", someone("other"))).await, json!("taken"));
    assert_eq!(api.ok_as("GET", &format!("/v1/sync/books/{}/claim", Uuid::new_v4()), &first, None).await["state"], json!("free"));

    // A stranger finds nothing, by email, id or a wrong code.
    let stranger = format!("{}:stranger@example.test", someone("stranger"));
    assert_eq!(api.ok_as("GET", "/v1/me/deletion", &stranger, None).await["kept"], json!([]));
    let id = old_account.to_string();
    refused("stranger restore", api.send_as("POST", "/v1/me/deleted/restore", &stranger, Some(json!({ "deleted_account_id": id }))).await, 404, "deleted_account_not_found");
    refused("wrong code", api.send_as("POST", "/v1/me/deleted/restore", &stranger,
        Some(json!({ "deleted_account_id": id, "recovery_code": "AAAA-BBBB-CCCC-DDDD" }))).await, 404, "deleted_account_not_found");
    refused("purge by stranger", api.send_as("POST", "/v1/me/deleted/purge", &stranger, Some(json!({ "deleted_account_id": id }))).await, 404, "deleted_account_not_found");
    // The same email, not yet confirmed, is not enough.
    let unconfirmed = format!("{}:{email}:unverified", someone("back"));
    assert_eq!(api.ok_as("GET", "/v1/me/deletion", &unconfirmed, None).await["kept"], json!([]));
    refused("unverified restore", api.send_as("POST", "/v1/me/deleted/restore", &unconfirmed, Some(json!({ "deleted_account_id": id }))).await, 404, "deleted_account_not_found");

    // Day 59: nothing is purged yet.
    sqlx::query("UPDATE accounts SET data_kept_until = now() + interval '1 day' WHERE account_id = $1")
        .bind(old_account)
        .execute(&api.pool)
        .await
        .unwrap();
    crate::account_delete::check_once(&api.state, Utc::now()).await.unwrap();
    assert_eq!(shop_rows(api, paid).await, (2, 1, 1, 1, 1), "kept data was touched before its day");

    // The same person, confirmed email, new sign-in: offered, then restored.
    let second = format!("{}:{email}", someone("back"));
    let view = api.ok_as("GET", "/v1/me/deletion", &second, None).await;
    let kept = &view["kept"][0];
    assert_eq!(kept["deleted_account_id"], json!(id), "{view}");
    assert_eq!(kept["data_kept"], json!(true));
    assert_eq!(kept["shops"].as_array().unwrap().len(), 2);
    assert_eq!(api.ok_as("GET", "/v1/sync/books", &second, None).await["books"], json!([]), "restored without asking");
    let back = api.ok_as("POST", "/v1/me/deleted/restore", &second, Some(json!({ "deleted_account_id": id }))).await;
    assert_eq!(back["data_restored"], json!(true), "{back}");
    let new_account = api.account_id_as(&second).await;
    assert_eq!(books_row(api, paid).await.unwrap().0, new_account);
    assert_eq!(books_row(api, unpaid).await.unwrap().0, new_account);
    // The shop's device syncs again under the new account.
    api.ok_as("POST", &format!("/v1/sync/books/{paid}/push"), &second, Some(json!({ "device_id": dev, "events": [sale(4)] }))).await;
    assert_eq!(shop_rows(api, paid).await.0, 3);
    // Restored once only.
    refused("restore twice", api.send_as("POST", "/v1/me/deleted/restore", &second, Some(json!({ "deleted_account_id": id }))).await, 404, "deleted_account_not_found");

    // Deleted again, everything now. A paid year is left, so a code comes back.
    let done = api.ok_as("POST", "/v1/me/delete", &second, Some(del(0))).await;
    assert!(done["data_kept_until"].is_null(), "{done}");
    let code2 = done["recovery_code"].as_str().expect("a paid year left gives a code").to_string();
    assert_ne!(code2, code);
    assert_eq!(shop_rows(api, paid).await, (0, 0, 0, 0, 0), "the purge left rows");
    assert!(!seen.lock().unwrap().connected.contains(&paid.to_string()), "WhatsApp link stayed at Connect");
    let photo_dir = match &api.state.photos {
        crate::photos::PhotoStore::Dir(d) => d.join(format!("shops/{paid}")),
        _ => unreachable!(),
    };
    assert!(!photo_dir.exists(), "photo files stayed: {}", photo_dir.display());
    assert_eq!(books_row(api, paid).await.map(|r| r.1), Some(None), "the paid shop's row went, or kept its name");
    assert!(books_row(api, unpaid).await.is_none(), "an unpaid shop's row stayed");
    // Its id is free: the device may register it under any account again.
    assert_eq!(api.ok_as("GET", &format!("/v1/sync/books/{unpaid}/claim"), &first, None).await["state"], json!("free"));
    // Payment records stay: the entitlement and the checkout rows.
    let ends: Option<DateTime<Utc>> = sqlx::query_scalar("SELECT ends_at FROM shop_entitlements WHERE books_id = $1")
        .bind(paid)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert!(ends.unwrap() > Utc::now());
    // Running the purge again changes nothing and fails nothing.
    crate::account_delete::check_once(&api.state, Utc::now()).await.unwrap();

    // Phone-only or a lost mailbox: the recovery code alone brings the paid year back.
    let third = format!("{}:other-mail@example.test", someone("code"));
    assert_eq!(api.ok_as("GET", "/v1/me/deletion", &third, None).await["kept"], json!([]));
    let found = api.ok_as("POST", "/v1/me/deleted/find", &third, Some(json!({ "recovery_code": code2.to_lowercase() }))).await;
    assert_eq!(found["data_kept"], json!(false), "{found}");
    assert_eq!(found["shops"].as_array().unwrap().len(), 1, "{found}");
    let id2 = found["deleted_account_id"].as_str().unwrap().to_string();
    let back = api.ok_as("POST", "/v1/me/deleted/restore", &third, Some(json!({ "deleted_account_id": id2, "recovery_code": code2 }))).await;
    assert_eq!(back["data_restored"], json!(false));
    let third_account = api.account_id_as(&third).await;
    assert_eq!(books_row(api, paid).await.unwrap().0, third_account);
    let ent = api.ok_as("GET", &format!("/v1/sync/books/{paid}/status"), &third, None).await;
    assert!(ent["entitlement"]["ends_at"].is_string(), "{ent}");
    // The device's local shop registers again and fills the cloud.
    let got = api.send_as("POST", "/v1/sync/books", &third, Some(json!({ "books_id": paid, "display_name": "Rani Stores" }))).await;
    assert_eq!(got.0, 200, "{}", got.1);

    // When the paid year is over, a deleted account keeps no email or shop.
    sqlx::query("UPDATE shop_entitlements SET ends_at = now() - interval '1 day' WHERE books_id = $1")
        .bind(paid)
        .execute(&api.pool)
        .await
        .unwrap();
    let done = api.ok_as("POST", "/v1/me/delete", &third, Some(del(0))).await;
    assert!(done["recovery_code"].is_null(), "nothing to come back for, yet a code: {done}");
    let third_old = third_account;
    let left: (Option<String>, Option<String>, Option<String>, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT recover_email, recovery_code_sha256, old_firebase_uid, contact_scrubbed_at FROM accounts WHERE account_id = $1",
    )
    .bind(third_old)
    .fetch_one(&api.pool)
    .await
    .unwrap();
    assert_eq!((left.0, left.1, left.2), (None, None, None), "contact kept with nothing to give back");
    assert!(left.3.is_some());
    assert!(books_row(api, paid).await.is_none(), "a shop with its year over stayed");
}

/// Kept data reaches its day: the hourly pass purges it, the same person
/// then finds nothing, and "Delete it now" purges before the day.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_kept_data_goes_on_its_day_or_when_asked() {
    let (connect, seen) = stand_in_connect().await;
    let api = &Api::start_connect(MOCK_BILLING, &connect).await;

    // Unpaid shop kept 30 days; on day 31 it goes, and nothing is left to claim.
    let me = someone("unpaid");
    let email = format!("{me}@example.test");
    let token = format!("{me}:{email}");
    let shop = api.shop(&me, Some("Chai")).await;
    let _ = shop;
    let shop = Uuid::new_v4();
    api.send_as("POST", "/v1/sync/books", &token, Some(json!({ "books_id": shop, "display_name": "Chai" }))).await;
    let account = api.account_id_as(&token).await;
    refused("unpaid over 30", api.send_as("POST", "/v1/me/delete", &token, Some(json!({ "confirm": "DELETE", "keep_days": 31 }))).await, 400, "keep_too_long");
    let done = api.ok_as("POST", "/v1/me/delete", &token, Some(json!({ "confirm": "DELETE", "keep_days": 30 }))).await;
    assert!(done["recovery_code"].is_string());
    let back = format!("{}:{email}", someone("back"));
    assert_eq!(api.ok_as("GET", "/v1/me/deletion", &back, None).await["kept"].as_array().unwrap().len(), 1);
    crate::account_delete::check_once(&api.state, Utc::now() + Duration::days(31)).await.unwrap();
    assert!(books_row(api, shop).await.is_none());
    assert_eq!(api.ok_as("GET", "/v1/me/deletion", &back, None).await["kept"], json!([]), "purged data still offered");
    let gone: Option<String> = sqlx::query_scalar("SELECT recover_email FROM accounts WHERE account_id = $1")
        .bind(account)
        .fetch_one(&api.pool)
        .await
        .unwrap();
    assert_eq!(gone, None);

    // Paid shop kept; the person comes back and chooses Delete it now.
    let me = someone("paid");
    let email = format!("{me}@example.test");
    let token = format!("{me}:{email}");
    let (paid, _, _) = full_shops(api, &token, &seen).await;
    let account = api.account_id_as(&token).await;
    api.ok_as("POST", "/v1/me/delete", &token, Some(json!({ "confirm": "DELETE", "keep_days": 100 }))).await;
    let back = format!("{}:{email}", someone("back"));
    let id = account.to_string();
    api.ok_as("POST", "/v1/me/deleted/purge", &back, Some(json!({ "deleted_account_id": id }))).await;
    assert_eq!(shop_rows(api, paid).await, (0, 0, 0, 0, 0));
    // The paid year is still theirs to take.
    let view = api.ok_as("GET", "/v1/me/deletion", &back, None).await;
    assert_eq!(view["kept"][0]["data_kept"], json!(false), "{view}");
    assert!(view["kept"][0]["shops"][0]["paid_until"].is_string(), "{view}");
}

// ---------------------------------------------------------------------------
// Onsite agent jobs (`crate::onsite`)
// ---------------------------------------------------------------------------

/// A support agent made through the ops route; gives back its public id.
async fn onsite_agent(api: &Api, agent_type: &str) -> String {
    let id = format!("ag_{}", &Uuid::new_v4().simple().to_string()[..10]);
    api.ops_ok(
        "POST",
        "/v1/ops/agents",
        Some(json!({
            "agent_id": id,
            "login_email": format!("{id}@khaynjo.com"),
            "display_name": "Ravi Onsite",
            "agent_type": agent_type,
        })),
    )
    .await;
    id
}

fn onsite_request(agent: &str) -> Value {
    json!({
        "agent_id": agent,
        "contact_name": "Asha",
        "contact_phone": "+91 98000 00000",
        "place": "MG Road, Pune",
        "needs": "Set up the menu and the two printers",
    })
}

/// A new job for `who`: its id, reference and the agent's private token.
async fn onsite_job(api: &Api, who: &str, agent: &str) -> (String, String, String) {
    let made = api.ok("POST", "/v1/onsite/jobs", who, Some(onsite_request(agent))).await;
    let job = &made["job"];
    let (id, job_ref) = (job["job_id"].as_str().unwrap().to_string(), job["job_ref"].as_str().unwrap().to_string());
    // The first link went by mail; ops can make a new one (and the old stops).
    let link = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/agent-link"), None).await;
    let token = link["agent_link"].as_str().unwrap().split("#t=").nth(1).unwrap().to_string();
    // The tests quote ₹12,000: above the usual ₹10,000, so Gotigin allows it.
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/max"), Some(json!({ "max_inr": 12_000, "note": "two visits" }))).await;
    (id, job_ref, token)
}

/// Quote ₹9,000 work + ₹2,000 travel + ₹1,000 other = ₹12,000, 30 support days.
async fn onsite_quote(api: &Api, token: &str) -> Value {
    let (status, text) = api
        .send(
            "POST",
            "/v1/onsite/agent/quote",
            None,
            Some(json!({ "token": token, "work_paise": 900_000, "travel_paise": 200_000, "other_paise": 100_000, "support_days": 30, "note": "two visits" })),
        )
        .await;
    assert_eq!(status, 200, "{text}");
    serde_json::from_str(&text).unwrap()
}

async fn onsite_paid_job(api: &Api, who: &str, agent: &str) -> (String, String, String) {
    let (id, job_ref, token) = onsite_job(api, who, agent).await;
    onsite_quote(api, &token).await;
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/approve"), Some(json!({}))).await;
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/checkout"), who, Some(json!({}))).await;
    let paid = api.ok("POST", &format!("/v1/onsite/jobs/{id}/sandbox/complete"), who, None).await;
    assert_eq!(paid["job"]["status"], "paid", "{paid}");
    (id, job_ref, token)
}

/// The whole flow as the owner decided it: the customer asks, the agent
/// quotes, Gotigin approves (25% of the whole total, travel included), the
/// customer pays Gotigin, the agent is paid 25 / 50 / 25 — and a complaint
/// holds what is unpaid, and a refund gives back only that.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_onsite_job_from_request_to_refund() {
    let api = &Api::start(MOCK_BILLING).await;
    let customer = someone("onsite-customer");
    let customer = customer.as_str();
    let other = someone("onsite-other");
    let agent = onsite_agent(api, "support").await;
    let sales_only = onsite_agent(api, "sales").await;

    // Asking: every field, a support agent; no shop or cloud year needed.
    refused("a sales-only agent", api.send("POST", "/v1/onsite/jobs", Some(customer), Some(onsite_request(&sales_only))).await, 400, "agent_not_onsite");
    refused("an unknown agent", api.send("POST", "/v1/onsite/jobs", Some(customer), Some(onsite_request("ag_nobody_here"))).await, 404, "agent_not_found");
    let mut missing = onsite_request(&agent);
    missing["contact_phone"] = json!(" ");
    refused("no phone", api.send("POST", "/v1/onsite/jobs", Some(customer), Some(missing)).await, 400, "bad_request");
    refused("not signed in", api.send("POST", "/v1/onsite/jobs", None, Some(onsite_request(&agent))).await, 401, "unauthorized");

    let (id, job_ref, token) = onsite_job(api, customer, &agent).await;
    refused("another account's job", api.send("POST", &format!("/v1/onsite/jobs/{id}/checkout"), Some(&other), Some(json!({}))).await, 404, "job_not_found");
    refused("an old link", api.send("POST", "/v1/onsite/agent/view", None, Some(json!({ "token": "0".repeat(64) }))).await, 404, "agent_link_invalid");

    // The agent sees whom to visit, quotes, and sees what they receive.
    let seen = api.ok_as("POST", "/v1/onsite/agent/view", "unused:x@example.test", Some(json!({ "token": token }))).await;
    assert_eq!(seen["job"]["contact_phone"], "+91 98000 00000");
    refused(
        "support past 45 days",
        api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 900_000, "support_days": 46 }))).await,
        400,
        "quote_invalid",
    );
    refused(
        "a negative line",
        api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 900_000, "travel_paise": -1, "support_days": 10 }))).await,
        400,
        "quote_invalid",
    );
    let quoted = onsite_quote(api, &token).await;
    assert_eq!(quoted["job"]["quote"]["total_paise"], 1_200_000);
    assert_eq!(quoted["job"]["agent_paise"], 900_000, "25% of the whole ₹12,000 is Gotigin's: {quoted}");
    let planned: Vec<i64> = quoted["job"]["parts"].as_array().unwrap().iter().map(|p| p["amount_paise"].as_i64().unwrap()).collect();
    assert_eq!(planned, vec![450_000, 450_000]);
    assert_eq!((quoted["job"]["parts"][1]["after"].as_str(), quoted["job"]["parts"][1]["days"].as_i64()), (Some("running"), Some(45)));

    // The customer sees no quote and cannot pay before Gotigin approves.
    let mine = api.ok("GET", "/v1/onsite/jobs", customer, None).await;
    assert_eq!(mine["jobs"][0]["quote"], Value::Null, "{mine}");
    assert!(mine["jobs"][0].get("agent_paise").is_none(), "the split is not the customer's to see");
    refused("pay before approval", api.send("POST", &format!("/v1/onsite/jobs/{id}/checkout"), Some(customer), Some(json!({}))).await, 409, "job_state");

    // Gotigin sends it back once, the agent quotes again, Gotigin approves.
    refused("send back without a note", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/send-back"), Some(json!({}))).await, 400, "bad_request");
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/send-back"), Some(json!({ "note": "say which printers" }))).await;
    onsite_quote(api, &token).await;
    let approved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/approve"), Some(json!({}))).await;
    assert_eq!(approved["job"]["gotigin_paise"], 300_000);
    refused("quote after approval", api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 1, "support_days": 1 }))).await, 409, "job_state");
    let mine = api.ok("GET", "/v1/onsite/jobs", customer, None).await;
    assert_eq!(mine["jobs"][0]["quote"]["total_paise"], 1_200_000);
    assert_eq!(mine["jobs"][0]["quote"]["support_days"], 30);
    assert_eq!(mine["jobs"][0]["can"]["pay"], true);

    // Paying Gotigin: nothing is due to the agent yet (owner's rule: the
    // agent is paid later, 50% on day 20 and 50% on day 45 after running).
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/checkout"), customer, Some(json!({}))).await;
    let paid = api.ok("POST", &format!("/v1/onsite/jobs/{id}/sandbox/complete"), customer, None).await;
    assert_eq!(paid["job"]["status"], "paid");
    let again = api.ok("POST", &format!("/v1/onsite/jobs/{id}/sandbox/complete"), customer, None).await;
    assert_eq!(again["job"]["status"], "paid", "a repeat changes nothing");
    let due = api.ops_ok("GET", "/v1/ops/onsite/jobs?status=due", None).await;
    assert!(!due["jobs"].as_array().unwrap().iter().any(|j| j["job_ref"] == json!(job_ref)), "nothing due at payment: {due}");
    refused("part 1 at payment", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/paid"), Some(json!({ "reference": "UPI-0" }))).await, 409, "payout_not_due");

    // The agent marks the work done; the customer says the shop runs:
    // part 1 due in 20 days, part 2 in 45, nothing due today.
    api.ok_as("POST", "/v1/onsite/agent/done", "unused:x@example.test", Some(json!({ "token": token, "note": "menu loaded" }))).await;
    let running = api.ok("POST", &format!("/v1/onsite/jobs/{id}/running"), customer, None).await;
    assert_eq!(running["job"]["status"], "running");
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    let parts = ops["job"]["payouts"].as_array().unwrap();
    let amounts: Vec<i64> = parts.iter().map(|p| p["amount_paise"].as_i64().unwrap()).collect();
    assert_eq!(amounts, vec![450_000, 450_000], "half of the agent's ₹9,000 each");
    for (p, want) in parts.iter().zip([20, 45]) {
        assert_eq!(p["status"], "waiting");
        let at = DateTime::parse_from_rfc3339(p["due_at"].as_str().unwrap()).unwrap().with_timezone(&Utc);
        let hours = (at - Utc::now()).num_hours();
        assert!(((want - 1) * 24..=want * 24).contains(&hours), "part due in {want} days, not {hours} hours");
    }
    refused("part 1 before day 20", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/paid"), Some(json!({ "reference": "UPI-1" }))).await, 409, "payout_not_due");
    assert_eq!(ops["job"]["unpaid_to_agent_paise"], 900_000);

    // Day 20 came: part 1 is paid.
    sqlx::query("UPDATE onsite_job_payouts SET due_at = now() - interval '1 minute' FROM onsite_jobs j WHERE j.job_id = onsite_job_payouts.job_id AND j.job_ref = $1 AND part_no = 1")
        .bind(&job_ref)
        .execute(&api.pool)
        .await
        .unwrap();
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/paid"), Some(json!({ "reference": "UPI-1" }))).await;
    refused("part 1 twice", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/paid"), Some(json!({ "reference": "UPI-1b" }))).await, 409, "payout_not_due");

    // Not satisfied: what is unpaid is held, and cannot be paid out.
    refused("an empty complaint", api.send("POST", &format!("/v1/onsite/jobs/{id}/complaint"), Some(customer), Some(json!({ "text": "" }))).await, 400, "bad_request");
    let c = api.ok("POST", &format!("/v1/onsite/jobs/{id}/complaint"), customer, Some(json!({ "text": "printer still not working" }))).await;
    assert_eq!(c["job"]["status"], "complaint");
    assert_eq!(c["job"]["refundable_now_paise"], 450_000, "only the agent's unpaid part comes back");
    sqlx::query("UPDATE onsite_job_payouts SET due_at = now() - interval '1 minute' FROM onsite_jobs j WHERE j.job_id = onsite_job_payouts.job_id AND j.job_ref = $1")
        .bind(&job_ref)
        .execute(&api.pool)
        .await
        .unwrap();
    refused("paying a held part", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/2/paid"), Some(json!({ "reference": "UPI-2" }))).await, 409, "payout_not_due");
    refused("a no-show after the shop ran", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/refund"), Some(json!({ "no_show": true }))).await, 409, "job_state");
    refused("another agent after the shop ran", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/reassign"), Some(json!({ "agent_id": agent }))).await, 409, "job_state");

    // Gotigin refunds: the held part only; Gotigin keeps its 25% and part 1 stays the agent's.
    let r = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/refund"), Some(json!({ "note": "agent could not fix it" }))).await;
    assert_eq!(r["job"]["status"], "refunded");
    assert_eq!(r["job"]["refund_paise"], 450_000);
    assert_eq!(r["job"]["refund_kind"], "unpaid_parts");
    let statuses: Vec<&str> = r["job"]["payouts"].as_array().unwrap().iter().map(|p| p["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, vec!["paid", "refunded"]);
    let mine = api.ok("GET", "/v1/onsite/jobs", customer, None).await;
    assert_eq!(mine["jobs"][0]["status"], "refunded");
    assert_eq!(mine["jobs"][0]["can"]["complain"], false);
}

/// The agent never came: everything goes back and what Gotigin paid the
/// agent is to be recovered. A complaint settled in the agent's favour
/// resumes the job; a silent customer counts as "running" after 7 days;
/// the last part closes the job.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_onsite_no_show_resume_and_silent_customer() {
    let api = &Api::start(MOCK_BILLING).await;
    let customer = someone("onsite-customer");
    let customer = customer.as_str();
    let agent = onsite_agent(api, "sales_and_support").await;

    let second = onsite_agent(api, "support").await;

    // Nobody came: nothing was paid to the agent, so nothing is at risk.
    // Gotigin sends another agent first; the first is paused.
    let (id, job_ref, first_token) = onsite_paid_job(api, customer, &agent).await;
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/complaint"), customer, Some(json!({ "text": "nobody came" }))).await;
    let moved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/reassign"), Some(json!({ "agent_id": second, "note": "sorry" }))).await;
    assert_eq!(moved["job"]["status"], "paid");
    assert_eq!(moved["job"]["agent"]["agent_id"], json!(second));
    let statuses: Vec<&str> = moved["job"]["payouts"].as_array().unwrap().iter().map(|p| p["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, vec!["waiting", "waiting"]);
    refused("the first agent's link", api.send("POST", "/v1/onsite/agent/view", None, Some(json!({ "token": first_token }))).await, 404, "agent_link_invalid");
    refused("a paused agent takes no new job", api.send("POST", "/v1/onsite/jobs", Some(customer), Some(onsite_request(&agent))).await, 400, "agent_not_onsite");
    api.ops_ok("POST", &format!("/v1/ops/onsite/agents/{agent}/unpause"), Some(json!({}))).await;

    // The second agent does not come either: refunded in full, Gotigin
    // paid nobody, and the second agent is paused.
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/complaint"), customer, Some(json!({ "text": "nobody came again" }))).await;
    let r = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/refund"), Some(json!({ "no_show": true, "note": "agent did not visit" }))).await;
    assert_eq!(r["job"]["refund_paise"], 1_200_000, "a no-show gives the whole total back");
    assert_eq!(r["job"]["refund_kind"], "no_show");
    let statuses: Vec<&str> = r["job"]["payouts"].as_array().unwrap().iter().map(|p| p["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, vec!["refunded", "refunded"]);
    refused("the paused second agent", api.send("POST", "/v1/onsite/jobs", Some(customer), Some(onsite_request(&second))).await, 400, "agent_not_onsite");
    let kinds: Vec<String> = r["job"]["events"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap().to_string()).collect();
    for k in ["requested", "quoted", "approved", "paid", "complaint", "reassigned", "refunded", "agent_paused"] {
        assert!(kinds.iter().any(|x| x == k), "the record keeps {k}: {kinds:?}");
    }

    // Complaint, then resume: parts go back to waiting.
    let (id, job_ref, token) = onsite_paid_job(api, customer, &agent).await;
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/complaint"), customer, Some(json!({ "text": "late" }))).await;
    refused("resume without a note", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/resume"), Some(json!({}))).await, 400, "bad_request");
    let resumed = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/resume"), Some(json!({ "note": "agent comes tomorrow" }))).await;
    assert_eq!(resumed["job"]["status"], "paid");
    assert_eq!(resumed["job"]["payouts"][0]["status"], "waiting");

    // The customer says nothing for 7 days after "work done": running.
    api.ok_as("POST", "/v1/onsite/agent/done", "unused:x@example.test", Some(json!({ "token": token }))).await;
    sqlx::query("UPDATE onsite_jobs SET work_done_at = now() - interval '8 days' WHERE job_ref = $1")
        .bind(&job_ref)
        .execute(&api.pool)
        .await
        .unwrap();
    crate::onsite::check_once(&api.state, Utc::now()).await.unwrap();
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "running");
    assert_eq!(ops["job"]["running_by"], "auto");

    // Every part paid: closed. (Support days ended: move part 3's day back.)
    sqlx::query("UPDATE onsite_job_payouts SET due_at = now() - interval '1 minute' FROM onsite_jobs j WHERE j.job_id = onsite_job_payouts.job_id AND j.job_ref = $1")
        .bind(&job_ref)
        .execute(&api.pool)
        .await
        .unwrap();
    for part in 1..=2 {
        api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/{part}/paid"), Some(json!({ "reference": format!("UPI-{part}") }))).await;
    }
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "closed");
    refused("a complaint after every part is paid", api.send("POST", &format!("/v1/onsite/jobs/{id}/complaint"), Some(customer), Some(json!({ "text": "x" }))).await, 409, "job_state");
}

/// The payment plan is an understanding with each agent (owner,
/// 2026-12-25): Gotigin sets one per agent, may change it for one job when
/// approving, and may move a part earlier or later.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_onsite_payment_plan_per_agent_and_job() {
    let api = &Api::start(MOCK_BILLING).await;
    let customer = someone("onsite-plan");
    let customer = customer.as_str();
    let agent = onsite_agent(api, "support").await;
    refused(
        "a plan that is not 100%",
        api.ops("POST", &format!("/v1/ops/onsite/agents/{agent}/plan"), Some(json!({ "plan": "50@running" }))).await,
        400,
        "bad_request",
    );
    refused("no such agent", api.ops("POST", "/v1/ops/onsite/agents/AG-NOPE/plan", Some(json!({ "plan": "100@running" }))).await, 404, "agent_not_found");
    let set = api.ops_ok("POST", &format!("/v1/ops/onsite/agents/{agent}/plan"), Some(json!({ "plan": "25@paid, 75@running+30" }))).await;
    assert_eq!(set["plan"], "25@paid,75@running+30");

    // The agent sees their plan before starting.
    let (id, job_ref, token) = onsite_job(api, customer, &agent).await;
    let quoted = onsite_quote(api, &token).await;
    let parts: Vec<(i64, String, i64)> = quoted["job"]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["amount_paise"].as_i64().unwrap(), p["after"].as_str().unwrap().to_string(), p["days"].as_i64().unwrap()))
        .collect();
    assert_eq!(parts, vec![(225_000, "paid".into(), 0), (675_000, "running".into(), 30)]);
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/approve"), Some(json!({}))).await;
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/checkout"), customer, Some(json!({}))).await;
    api.ok("POST", &format!("/v1/onsite/jobs/{id}/sandbox/complete"), customer, None).await;
    // Part 1 waits only for the payment: due now. Part 2 has no day yet.
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/paid"), Some(json!({ "reference": "UPI-A1" }))).await;
    refused("part 2 before running", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/2/paid"), Some(json!({ "reference": "UPI-A2" }))).await, 409, "payout_not_due");
    // Gotigin agrees with the agent to pay part 2 now.
    refused("a nonsense day", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/2/due"), Some(json!({ "due_at": "soon" }))).await, 400, "bad_request");
    let moved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/2/due"), Some(json!({ "due_at": "now", "note": "agreed by phone" }))).await;
    assert!(moved["job"]["payouts"][1]["due_at"].is_string(), "{moved}");
    refused("moving a paid part", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/1/due"), Some(json!({ "due_at": "now" }))).await, 409, "payout_not_due");
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/payouts/2/paid"), Some(json!({ "reference": "UPI-A2" }))).await;
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "closed", "{ops}");
    let kinds: Vec<&str> = ops["job"]["events"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"payout_moved"), "{kinds:?}");

    // A second job of the same agent, with its own plan this time; then the
    // agent goes back to the default for later jobs.
    let (_id2, job_ref2, token2) = onsite_job(api, customer, &agent).await;
    onsite_quote(api, &token2).await;
    refused(
        "a bad plan at approval",
        api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref2}/approve"), Some(json!({ "plan": "x" }))).await,
        400,
        "bad_request",
    );
    let approved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref2}/approve"), Some(json!({ "plan": "100@running+10" }))).await;
    let parts = approved["job"]["payouts"].as_array().unwrap();
    assert_eq!(parts.len(), 1, "{approved}");
    assert_eq!(approved["job"]["payout_plan"], "100@running+10");
    assert_eq!((parts[0]["amount_paise"].as_i64(), parts[0]["days"].as_i64()), (Some(900_000), Some(10)));
    let back = api.ops_ok("POST", &format!("/v1/ops/onsite/agents/{agent}/plan"), Some(json!({ "plan": "" }))).await;
    assert_eq!(back["plan"], "50@running+20,50@running+45");
    // The approved job keeps its own plan.
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref2}"), None).await;
    assert_eq!(ops["job"]["payouts"].as_array().unwrap().len(), 1);
    assert_eq!(ops["job"]["payout_plan"], "100@running+10");

    // The share and the quote maximum are defaults too (owner, 2026-12-28:
    // such values change and differ from agent to agent): 25% to Gotigin
    // unless agreed otherwise with one agent, or for one job at approval.
    // The agent sees their own before quoting; an approved job keeps what
    // it was approved with.
    let terms_path = format!("/v1/ops/agents/{agent}/terms");
    let terms = |body: Value| api.ops("POST", &terms_path, Some(body));
    refused("a share above 90%", terms(json!({ "gotigin_share_percent": 95 })).await, 400, "bad_request");
    refused("a sales part above 50%", terms(json!({ "sales_percent": 60 })).await, 400, "bad_request");
    refused("a reset of nothing known", terms(json!({ "reset": ["days"] })).await, 400, "bad_request");
    refused("terms for nobody", api.ops("POST", "/v1/ops/agents/AG-NOPE/terms", Some(json!({ "gotigin_share_percent": 30 }))).await, 404, "agent_not_found");
    refused("terms without the ops token", api.send("POST", &format!("/v1/ops/agents/{agent}/terms"), None, Some(json!({ "gotigin_share_percent": 0 }))).await, 401, "unauthorized");
    // A name spelt wrong is fixed; the agent id stays.
    refused("an empty name", terms(json!({ "display_name": "  " })).await, 400, "bad_request");
    let renamed = api.ops_ok("POST", &format!("/v1/ops/agents/{agent}/terms"), Some(json!({ "display_name": "Asha Kangda" }))).await;
    assert_eq!(renamed["terms"]["display_name"], "Asha Kangda", "{renamed}");
    let (_idn, _refn, tokenn) = onsite_job(api, customer, &agent).await;
    let seen = api.ok_as("POST", "/v1/onsite/agent/view", "unused:x@example.test", Some(json!({ "token": tokenn }))).await;
    assert_eq!(seen["job"]["agent"]["display_name"], "Asha Kangda", "{seen}");
    let now = api.ops_ok("GET", &format!("/v1/ops/agents/{agent}/terms"), None).await;
    assert_eq!((now["terms"]["gotigin_share_percent"].as_f64(), now["terms"]["share_own"].as_bool()), (Some(25.0), Some(false)), "{now}");
    assert_eq!(now["terms"]["sales_percent"].as_f64(), Some(10.0));
    let own = api.ops_ok("POST", &format!("/v1/ops/agents/{agent}/terms"), Some(json!({ "gotigin_share_percent": 30, "max_inr": 15_000 }))).await;
    assert_eq!((own["terms"]["gotigin_share_percent"].as_f64(), own["terms"]["agent_share_percent"].as_f64()), (Some(30.0), Some(70.0)), "{own}");
    assert_eq!(own["terms"]["max_total_paise"], 1_500_000);
    let (_id3, job_ref3, token3) = onsite_job(api, customer, &agent).await;
    // Without the job's own maximum, the agent's ₹15,000 lets ₹12,000 through.
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref3}/max"), Some(json!({ "max_inr": 0 }))).await;
    let quoted = onsite_quote(api, &token3).await;
    assert_eq!(quoted["job"]["agent_paise"], 840_000, "70% of ₹12,000 before approval: {quoted}");
    assert_eq!(quoted["job"]["rules"]["share_percent"].as_f64(), Some(30.0));
    assert_eq!(quoted["job"]["rules"]["max_total_paise"], 1_500_000, "the agent's own maximum");
    let approved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref3}/approve"), Some(json!({}))).await;
    assert_eq!((approved["job"]["gotigin_paise"].as_i64(), approved["job"]["agent_paise"].as_i64()), (Some(360_000), Some(840_000)));
    // One job with its own share, agreed for this job only.
    let (_id4, job_ref4, token4) = onsite_job(api, customer, &agent).await;
    onsite_quote(api, &token4).await;
    refused("a bad share at approval", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref4}/approve"), Some(json!({ "gotigin_share_percent": -1 }))).await, 400, "bad_request");
    let approved = api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref4}/approve"), Some(json!({ "gotigin_share_percent": 40 }))).await;
    assert_eq!((approved["job"]["gotigin_paise"].as_i64(), approved["job"]["agent_paise"].as_i64()), (Some(480_000), Some(720_000)));
    let seen = api.ok_as("POST", "/v1/onsite/agent/view", "unused:x@example.test", Some(json!({ "token": token4 }))).await;
    assert_eq!((seen["job"]["gotigin_share_percent"].as_f64(), seen["job"]["agent_paise"].as_i64()), (Some(40.0), Some(720_000)), "{seen}");
    assert_eq!(seen["job"]["rules"]["share_percent"].as_f64(), Some(40.0), "the agent page shows the job's own share");
    // Back to the defaults for later jobs; approved jobs keep theirs.
    let back = api.ops_ok("POST", &format!("/v1/ops/agents/{agent}/terms"), Some(json!({ "reset": ["share", "max"] }))).await;
    assert_eq!((back["terms"]["gotigin_share_percent"].as_f64(), back["terms"]["share_own"].as_bool()), (Some(25.0), Some(false)));
    assert_eq!(back["terms"]["max_total_paise"], 1_000_000);
    let ops3 = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref3}"), None).await;
    assert_eq!((ops3["job"]["gotigin_share_bps"].as_i64(), ops3["job"]["agent_paise"].as_i64()), (Some(3_000), Some(840_000)));
    let ops4 = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref4}"), None).await;
    assert_eq!(ops4["job"]["agent_paise"], 720_000);
    let (_id5, _job_ref5, token5) = onsite_job(api, customer, &agent).await;
    let quoted = onsite_quote(api, &token5).await;
    assert_eq!(quoted["job"]["agent_paise"], 900_000, "the default 75% again: {quoted}");
    // The customer never sees a share.
    let mine = api.ok("GET", "/v1/onsite/jobs", customer, None).await;
    for j in mine["jobs"].as_array().unwrap() {
        for k in ["gotigin_share_bps", "gotigin_paise", "agent_paise", "gotigin_share_percent"] {
            assert!(j.get(k).is_none(), "{k} shown to the customer: {j}");
        }
    }
}

/// Quotes: any total above 0, at most ₹10,000 before tax unless Gotigin
/// allows more for that job (owner, 2026-12-25). If Paddle will not
/// charge the amount, the customer is told so plainly (not "try again")
/// and support is told to act.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_onsite_any_amount_and_paddle_refusing_it() {
    use axum::response::IntoResponse;
    let app = axum::Router::new().route(
        "/transactions",
        axum::routing::post(|| async {
            (
                axum::http::StatusCode::BAD_REQUEST,
                axum::Json(json!({ "error": { "type": "request_error", "code": "bad_request", "detail": "Invalid request.", "errors": [{ "field": "items[0].price.unit_price.amount", "message": "amount too low" }] } })),
            )
                .into_response()
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let paddle = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut env = paddle_with_dummy_keys(&paddle);
    env.push(("PADDLE_ONSITE_PRODUCT_ID", "pro_01onsitetestproduct000000"));
    let api = &Api::start(&env).await;
    let customer = someone("onsite-amount");
    let customer = customer.as_str();
    let agent = onsite_agent(api, "support").await;

    // A total of 0 is not a quote; ₹1 is. The most is ₹10,000 before tax
    // (owner), unless Gotigin allows more for the job.
    let (_, job_ref0, token) = onsite_job(api, customer, &agent).await;
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref0}/max"), Some(json!({ "max_inr": 0 }))).await;
    let seen = api.ok_as("POST", "/v1/onsite/agent/view", "unused:x@example.test", Some(json!({ "token": token }))).await;
    assert_eq!(seen["job"]["rules"]["max_total_paise"], 1_000_000, "the agent sees the most: {seen}");
    refused(
        "a total of 0",
        api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 0, "support_days": 0 }))).await,
        400,
        "quote_invalid",
    );
    for paise in [100_i64, 1_000_000] {
        let (status, text) = api
            .send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": paise, "support_days": 0 })))
            .await;
        assert_eq!(status, 200, "{paise}: {text}");
    }
    refused(
        "₹1 above ₹10,000, travel included",
        api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 900_000, "travel_paise": 100_100, "support_days": 0 }))).await,
        400,
        "quote_over_max",
    );
    refused("a maximum from the agent's side", api.send("POST", &format!("/v1/ops/onsite/jobs/{job_ref0}/max"), None, Some(json!({ "max_inr": 50_000 }))).await, 401, "unauthorized");
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref0}/max"), Some(json!({ "max_inr": 15_000, "note": "far village" }))).await;
    let (status, text) = api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 1_500_000, "support_days": 0 }))).await;
    assert_eq!(status, 200, "Gotigin allowed ₹15,000 for this job: {text}");
    // Lowered again before approval: the quote above it cannot be approved.
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref0}/max"), Some(json!({ "max_inr": 0 }))).await;
    refused("approving above the maximum", api.ops("POST", &format!("/v1/ops/onsite/jobs/{job_ref0}/approve"), Some(json!({}))).await, 400, "quote_over_max");
    let (id, job_ref, token) = onsite_job(api, customer, &agent).await;
    let (status, text) = api.send("POST", "/v1/onsite/agent/quote", None, Some(json!({ "token": token, "work_paise": 100, "support_days": 0 }))).await;
    assert_eq!(status, 200, "{text}");
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/approve"), Some(json!({}))).await;
    refused(
        "Paddle will not charge the amount",
        api.send("POST", &format!("/v1/onsite/jobs/{id}/checkout"), Some(customer), Some(json!({}))).await,
        422,
        "amount_not_payable",
    );
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "approved", "still waiting for a payment: {ops}");
    let kinds: Vec<&str> = ops["job"]["events"].as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"amount_not_payable"), "{kinds:?}");
}

/// A Paddle payment of an onsite job arrives by webhook: it pays the job
/// once, a replay changes nothing, and a short payment is held.
#[tokio::test]
#[ignore = "needs Postgres: KHAYNJO_TEST_DATABASE_URL"]
async fn pg_onsite_job_paid_by_paddle_webhook() {
    let secret = "pdl_ntfsec_onsite";
    let api = &Api::start(&paddle_webhook_only(secret)).await;
    let customer = someone("onsite-customer");
    let customer = customer.as_str();
    let agent = onsite_agent(api, "support").await;
    let (id, job_ref, token) = onsite_job(api, customer, &agent).await;
    onsite_quote(api, &token).await;
    api.ops_ok("POST", &format!("/v1/ops/onsite/jobs/{job_ref}/approve"), Some(json!({}))).await;

    let event = |txn: &str, subtotal: &str| {
        json!({
            "event_id": format!("evt_{}", Uuid::new_v4().simple()),
            "event_type": "transaction.completed",
            "data": {
                "id": txn,
                "status": "completed",
                "currency_code": "INR",
                "custom_data": { "product": "khaynjo", "kind": "onsite_job", "job_id": id, "job_ref": job_ref },
                "details": { "totals": { "subtotal": subtotal, "discount": "0", "currency_code": "INR" } },
            }
        })
        .to_string()
    };
    let run = &Uuid::new_v4().simple().to_string()[..12];
    let (short, full, second) = (format!("txn_01short{run}"), format!("txn_01full{run}"), format!("txn_01second{run}"));
    // Short: held, the job still waits for payment.
    let got = api.webhook(secret, &event(&short, "100000")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "approved");
    // Paid in full.
    let got = api.webhook(secret, &event(&full, "1200000")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    let got = api.webhook(secret, &event(&full, "1200000")).await;
    assert_eq!(got.0, 200, "a replay: {}", got.1);
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["status"], "paid");
    assert_eq!(ops["job"]["payment_ref"], json!(full));
    assert_eq!(ops["job"]["payouts"].as_array().unwrap().len(), 2);
    // A second, different payment changes nothing (support is told to refund it).
    let got = api.webhook(secret, &event(&second, "1200000")).await;
    assert_eq!(got.0, 200, "{}", got.1);
    let ops = api.ops_ok("GET", &format!("/v1/ops/onsite/jobs/{job_ref}"), None).await;
    assert_eq!(ops["job"]["payment_ref"], json!(full));
    assert!(ops["job"]["events"].as_array().unwrap().iter().any(|e| e["kind"] == "payment_not_applied"));
}
