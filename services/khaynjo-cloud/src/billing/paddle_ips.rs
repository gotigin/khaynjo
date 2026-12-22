//! Paddle's webhook senders: only the addresses Paddle lists at `GET /ips`
//! (live `https://api.paddle.com/ips`, sandbox its own) may deliver a
//! webhook. The list is fetched from Paddle and refreshed, never written into
//! the code, because Paddle can change it.
//!
//! The signature check (`paddle::verify_signature`) stays in every case; this
//! is one more gate in front of it. It must never cost a real payment, so
//! when the list cannot be had (Paddle did not answer, the answer made no
//! sense) the webhook goes on to the signature check alone, and that is
//! logged. A sender that is not on a list Paddle did give is refused with 403;
//! before that the list is fetched once more, in case Paddle just added the
//! address.
//!
//! The sender's address: the API runs behind an AWS Application Load
//! Balancer, which connects from inside the VPC and appends the address it
//! saw to `X-Forwarded-For`. Only the LAST entry is the balancer's own; the
//! ones before it are whatever the caller wrote. So the last entry is used,
//! and only when the connection itself came from a private address (the
//! balancer). A caller that reaches the task directly from the internet is
//! judged by its own connection address, whatever headers it sends.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use ipnet::IpNet;
use serde_json::Value;
use tokio::sync::Mutex;

/// A good list is fetched again after this long.
const REFRESH_AFTER: Duration = Duration::from_secs(60 * 60);
/// Paddle is asked at most this often (a failed fetch, an unknown sender).
const MIN_RETRY: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

/// What the gate says about one webhook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// The sender is on Paddle's list.
    Listed(IpAddr),
    /// No list to judge by (or no sender address): the signature decides.
    /// The reason is logged.
    NoList(String),
    /// The sender is not on the list Paddle gave.
    NotListed(IpAddr),
}

#[derive(Default)]
struct Cache {
    nets: Option<Vec<IpNet>>,
    fetched: Option<Instant>,
    tried: Option<Instant>,
    last_error: Option<String>,
}

/// The list of Paddle's webhook addresses for one mode. Cheap to clone.
#[derive(Clone)]
pub struct PaddleIps {
    url: String,
    http: reqwest::Client,
    cache: Arc<Mutex<Cache>>,
    min_retry: Duration,
}

impl std::fmt::Debug for PaddleIps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaddleIps").field("url", &self.url).finish()
    }
}

impl PaddleIps {
    /// `url`: Paddle's `/ips` for the mode (or a test's stand-in).
    pub fn new(url: String) -> Self {
        let http = reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self { url, http, cache: Arc::default(), min_retry: MIN_RETRY }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Fetch the list now. Keeps the last good list when this fails.
    pub async fn refresh(&self) -> Result<usize, String> {
        let mut cache = self.cache.lock().await;
        self.refresh_locked(&mut cache).await
    }

    async fn refresh_locked(&self, cache: &mut Cache) -> Result<usize, String> {
        cache.tried = Some(Instant::now());
        let got = async {
            let res = self.http.get(&self.url).send().await.map_err(|e| e.to_string())?;
            if !res.status().is_success() {
                return Err(format!("HTTP {}", res.status().as_u16()));
            }
            let body: Value = res.json().await.map_err(|e| format!("not JSON: {e}"))?;
            parse_ips(&body)
        }
        .await;
        match got {
            Ok(nets) => {
                let n = nets.len();
                cache.nets = Some(nets);
                cache.fetched = Some(Instant::now());
                cache.last_error = None;
                Ok(n)
            }
            Err(e) => {
                cache.last_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Judge a webhook's sender. `peer`: the connection's address.
    pub async fn check(&self, peer: Option<SocketAddr>, headers: &HeaderMap) -> Gate {
        let Some(ip) = client_ip(peer, headers) else {
            return Gate::NoList("the sender's address is not known".into());
        };
        let mut cache = self.cache.lock().await;
        let stale = cache.fetched.is_none_or(|t| t.elapsed() >= REFRESH_AFTER);
        if stale && may_try(&cache, self.min_retry) {
            if let Err(e) = self.refresh_locked(&mut cache).await {
                tracing::warn!(url = %self.url, error = %e, "paddle webhook IPs: could not fetch the list");
            }
        }
        if listed(&cache, ip) {
            return Gate::Listed(ip);
        }
        // Not on the list we hold: Paddle may just have added it.
        if cache.nets.is_some() && may_try(&cache, self.min_retry) {
            if let Err(e) = self.refresh_locked(&mut cache).await {
                tracing::warn!(url = %self.url, error = %e, "paddle webhook IPs: could not fetch the list");
                return Gate::NoList(format!("the list could not be fetched again: {e}"));
            }
            if listed(&cache, ip) {
                return Gate::Listed(ip);
            }
            return Gate::NotListed(ip);
        }
        match (&cache.nets, &cache.last_error) {
            (None, Some(e)) => Gate::NoList(format!("the list could not be fetched: {e}")),
            (None, None) => Gate::NoList("the list has not been fetched yet".into()),
            // Fetched again under a minute ago and still not on it; or that
            // fetch failed: refuse only on a list that was just confirmed.
            (Some(_), Some(e)) => Gate::NoList(format!("the list could not be fetched again: {e}")),
            (Some(_), None) => Gate::NotListed(ip),
        }
    }
}

fn may_try(cache: &Cache, min_retry: Duration) -> bool {
    cache.tried.is_none_or(|t| t.elapsed() >= min_retry)
}

fn listed(cache: &Cache, ip: IpAddr) -> bool {
    cache.nets.as_ref().is_some_and(|nets| nets.iter().any(|n| n.contains(&ip)))
}

/// `{"data": {"ipv4_cidrs": ["34.232.58.13/32", …]}}`. An empty or
/// unreadable list is an error: it must not lock every sender out.
pub fn parse_ips(body: &Value) -> Result<Vec<IpNet>, String> {
    let list = body
        .pointer("/data/ipv4_cidrs")
        .and_then(Value::as_array)
        .ok_or("no data.ipv4_cidrs in the answer")?;
    let mut nets = Vec::with_capacity(list.len());
    for item in list {
        let s = item.as_str().ok_or("a non-text entry in data.ipv4_cidrs")?;
        let net = s
            .parse::<IpNet>()
            .or_else(|_| s.parse::<IpAddr>().map(IpNet::from))
            .map_err(|_| format!("{s:?} is not an address range"))?;
        nets.push(net);
    }
    if nets.is_empty() {
        return Err("data.ipv4_cidrs is empty".into());
    }
    Ok(nets)
}

/// The address that sent the request (see the module notes).
pub fn client_ip(peer: Option<SocketAddr>, headers: &HeaderMap) -> Option<IpAddr> {
    let peer = peer.map(|p| p.ip().to_canonical());
    match peer {
        Some(ip) if !is_internal(ip) => Some(ip),
        _ => last_forwarded(headers).or(peer),
    }
}

/// The last address in the last `X-Forwarded-For` header.
fn last_forwarded(headers: &HeaderMap) -> Option<IpAddr> {
    let value = headers.get_all("x-forwarded-for").iter().last()?.to_str().ok()?;
    let last = value.rsplit(',').next()?.trim();
    last.parse::<IpAddr>().ok().map(|ip| ip.to_canonical())
}

/// A connection from inside the network: the load balancer (or a local test).
fn is_internal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // unique local
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // link local
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use serde_json::json;

    fn headers(xff: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in xff {
            h.append("x-forwarded-for", HeaderValue::from_str(v).unwrap());
        }
        h
    }

    fn sock(s: &str) -> Option<SocketAddr> {
        Some(s.parse().unwrap())
    }

    /// A stand-in `/ips` whose answer the test changes.
    async fn stand_in(list: Arc<std::sync::Mutex<Value>>) -> String {
        let app = axum::Router::new().route(
            "/ips",
            axum::routing::get(move || {
                let list = list.clone();
                async move { axum::Json(list.lock().unwrap().clone()) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/ips", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    #[tokio::test]
    async fn an_unknown_sender_makes_the_list_be_fetched_again() {
        let list = Arc::new(std::sync::Mutex::new(json!({"data": {"ipv4_cidrs": ["34.232.58.13/32"]}})));
        let mut ips = PaddleIps::new(stand_in(list.clone()).await);
        ips.min_retry = Duration::ZERO;
        let via_lb = |ip: &str| headers(&[ip]);
        let lb = sock("10.0.0.2:1");
        assert_eq!(ips.check(lb, &via_lb("34.232.58.13")).await, Gate::Listed("34.232.58.13".parse().unwrap()));
        assert_eq!(ips.check(lb, &via_lb("52.11.166.252")).await, Gate::NotListed("52.11.166.252".parse().unwrap()));
        // Paddle adds an address: the next webhook from it is taken.
        *list.lock().unwrap() = json!({"data": {"ipv4_cidrs": ["34.232.58.13/32", "52.11.166.252/32"]}});
        assert_eq!(ips.check(lb, &via_lb("52.11.166.252")).await, Gate::Listed("52.11.166.252".parse().unwrap()));
        // Paddle answers nonsense: the last good list is kept for known
        // senders, and an unknown one is left to the signature.
        *list.lock().unwrap() = json!({"oops": true});
        assert_eq!(ips.check(lb, &via_lb("34.232.58.13")).await, Gate::Listed("34.232.58.13".parse().unwrap()));
        assert!(matches!(ips.check(lb, &via_lb("203.0.113.9")).await, Gate::NoList(_)));
        // No address at all: the signature decides.
        assert!(matches!(ips.check(None, &HeaderMap::new()).await, Gate::NoList(_)));
    }

    #[test]
    fn behind_the_balancer_the_last_forwarded_entry_counts() {
        // The caller wrote a Paddle address first; the balancer appended the real one.
        let h = headers(&["34.232.58.13, 203.0.113.9"]);
        assert_eq!(client_ip(sock("10.0.1.5:43210"), &h), Some("203.0.113.9".parse().unwrap()));
        let h = headers(&["34.232.58.13", "203.0.113.9"]);
        assert_eq!(client_ip(sock("10.0.1.5:43210"), &h), Some("203.0.113.9".parse().unwrap()));
    }

    #[test]
    fn a_direct_caller_is_judged_by_its_connection() {
        let h = headers(&["34.232.58.13"]);
        assert_eq!(client_ip(sock("198.51.100.7:5000"), &h), Some("198.51.100.7".parse().unwrap()));
        // IPv4 mapped into IPv6 is the same address.
        assert_eq!(client_ip(sock("[::ffff:198.51.100.7]:5000"), &h), Some("198.51.100.7".parse().unwrap()));
    }

    #[test]
    fn an_internal_peer_without_a_usable_header_is_itself() {
        assert_eq!(client_ip(sock("10.0.1.5:1"), &headers(&[])), Some("10.0.1.5".parse().unwrap()));
        assert_eq!(client_ip(sock("10.0.1.5:1"), &headers(&["junk"])), Some("10.0.1.5".parse().unwrap()));
        assert_eq!(client_ip(None, &headers(&[])), None);
    }

    #[test]
    fn the_list_is_read_from_data_ipv4_cidrs() {
        let nets = parse_ips(&json!({"data": {"ipv4_cidrs": ["34.232.58.13/32", "10.9.0.0/16", "1.2.3.4"]}})).unwrap();
        assert_eq!(nets.len(), 3);
        assert!(nets[1].contains(&"10.9.200.1".parse::<IpAddr>().unwrap()));
        assert!(parse_ips(&json!({"data": {"ipv4_cidrs": []}})).is_err());
        assert!(parse_ips(&json!({"data": {}})).is_err());
        assert!(parse_ips(&json!({"data": {"ipv4_cidrs": ["nope"]}})).is_err());
    }
}
