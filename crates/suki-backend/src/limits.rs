use crate::{ApiError, App, Result, auth};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_KEYS: usize = 10_000;

#[derive(Default)]
pub struct RateLimits {
    windows: Mutex<HashMap<String, VecDeque<Instant>>>,
    trusted_proxies: HashSet<IpAddr>,
}

impl RateLimits {
    pub fn from_env() -> std::result::Result<Self, &'static str> {
        let value = std::env::var("TRUSTED_PROXY_IPS").unwrap_or_default();
        Self::with_trusted_proxies(&value)
    }

    fn with_trusted_proxies(value: &str) -> std::result::Result<Self, &'static str> {
        let trusted_proxies = value
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::parse::<IpAddr>)
            .collect::<std::result::Result<HashSet<_>, _>>()
            .map_err(|_| "TRUSTED_PROXY_IPS must contain comma-separated IP addresses")?;
        Ok(Self {
            windows: Mutex::new(HashMap::new()),
            trusted_proxies,
        })
    }

    fn client_ip(&self, peer: SocketAddr, headers: &axum::http::HeaderMap) -> Result<IpAddr> {
        let peer_ip = peer.ip();
        if !self.trusted_proxies.contains(&peer_ip) {
            return Ok(peer_ip);
        }

        let mut values = headers.get_all("x-real-ip").iter();
        let value = values
            .next()
            .and_then(|header| header.to_str().ok())
            .and_then(|value| value.parse::<IpAddr>().ok())
            .ok_or(ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Trusted proxy client address unavailable".into(),
            ))?;
        if values.next().is_some() {
            return Err(ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Ambiguous trusted proxy client address".into(),
            ));
        }
        Ok(value)
    }
    pub fn api(&self, ip: IpAddr) -> Result<()> {
        self.check(format!("api:{ip}"), 300)
    }

    pub fn upload(&self, user_id: &str) -> Result<()> {
        self.check(format!("upload:{user_id}"), 10)
    }

    pub fn rider(&self, session: &str) -> Result<()> {
        self.check(format!("rider:{session}"), 120)
    }

    pub fn admin(&self, user_id: &str) -> Result<()> {
        self.check(format!("admin:{user_id}"), 10)
    }

    pub fn admin_action(&self, user_id: &str) -> Result<()> {
        self.check(format!("admin_action:{user_id}"), 30)
    }

    pub fn eta(&self, user_id: &str) -> Result<()> {
        self.check(format!("eta:{user_id}"), 2)
    }

    fn check(&self, key: String, limit: usize) -> Result<()> {
        let mut windows = self.windows.lock().map_err(|_| {
            ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Rate limiter unavailable".into(),
            )
        })?;
        let now = Instant::now();
        windows.retain(|_, entries| {
            while entries
                .front()
                .is_some_and(|t| now.duration_since(*t) >= WINDOW)
            {
                entries.pop_front();
            }
            !entries.is_empty()
        });
        if !windows.contains_key(&key) && windows.len() >= MAX_KEYS {
            return Err(ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Rate limiter at capacity".into(),
            ));
        }
        let entries = windows.entry(key).or_default();
        if entries.len() >= limit {
            return Err(ApiError(
                StatusCode::TOO_MANY_REQUESTS,
                "Too many requests; retry later".into(),
            ));
        }
        entries.push_back(now);
        Ok(())
    }
}

async fn persistent_auth_limit(s: &App, address: std::net::IpAddr) -> Result<()> {
    const LIMIT: i64 = 5;
    const WINDOW_SECONDS: i64 = 60;

    let timestamp = crate::now();
    let reset_at = timestamp + WINDOW_SECONDS;
    let key = crate::hash(&format!("auth-ingress:{address}"));
    let mut tx = s.db.begin().await?;

    // Bound table growth when client addresses churn; the indexed predicate
    // removes only windows that have been expired for at least one day.
    sqlx::query("DELETE FROM ingress_attempts WHERE reset_at<? LIMIT 1000")
        .bind(timestamp - 86_400)
        .execute(&mut *tx)
        .await?;

    sqlx::query(
        "INSERT INTO ingress_attempts(ip_hash,attempts,reset_at) VALUES (?,1,?) \
         ON DUPLICATE KEY UPDATE \
         attempts=IF(reset_at<=?,1,attempts+1), \
         reset_at=IF(reset_at<=?, ?, reset_at)",
    )
    .bind(&key)
    .bind(reset_at)
    .bind(timestamp)
    .bind(timestamp)
    .bind(reset_at)
    .execute(&mut *tx)
    .await?;

    let attempts: i64 =
        sqlx::query_scalar("SELECT attempts FROM ingress_attempts WHERE ip_hash=? FOR UPDATE")
            .bind(&key)
            .fetch_one(&mut *tx)
            .await?;

    // Commit even rejected attempts: otherwise a transaction rollback would
    // let an attacker bypass the limit by repeatedly exceeding it.
    tx.commit().await?;

    if attempts > LIMIT {
        return Err(ApiError(
            StatusCode::TOO_MANY_REQUESTS,
            "Too many authentication requests; retry later".into(),
        ));
    }
    Ok(())
}

pub(crate) fn is_upload_route(path: &str, method: &Method) -> bool {
    (path.starts_with("/api/upload/")
        && matches!(*method, Method::POST | Method::PUT | Method::PATCH))
        || (path == "/api/vendor/goods" && *method == Method::POST)
        || (path.starts_with("/api/vendor/goods/")
            && (*method == Method::PUT || (path.ends_with("/photos") && *method == Method::POST)))
        || (path == "/api/customer/product-requests" && *method == Method::POST)
        || (path.starts_with("/api/orders/")
            && path.ends_with("/evidence")
            && *method == Method::POST)
}

pub async fn enforce(State(s): State<App>, mut req: Request, next: Next) -> Response {
    let path = req.uri().path().to_owned();
    let method = req.method().clone();
    let auth_path = path.starts_with("/api/auth/");
    let upload_path = is_upload_route(&path, &method);
    let rider_path = path.starts_with("/api/rider/")
        || (path.starts_with("/api/orders/")
            && path.ends_with("/location")
            && method == Method::PUT);
    let result = async {
        // Apply a broad per-peer ceiling to every API route. The peer address
        // comes from the accepted socket, never from client-controlled proxy headers.
        let peer_ip = if path.starts_with("/api/") {
            req.extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|peer| s.rate_limits.client_ip(peer.0, req.headers()))
                .transpose()?
        } else {
            None
        };
        if path.starts_with("/api/")
            && let Some(ip) = peer_ip
        {
            s.rate_limits.api(ip)?;
        }
        if auth_path {
            // Persist the hashed transport peer IP in MariaDB so every API replica
            // enforces the stricter authentication ingress limit.
            // Authentication has a stricter per-IP ceiling in addition to the API ceiling.
            let ip = peer_ip.ok_or(ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Client address unavailable".into(),
            ))?;
            persistent_auth_limit(&s, ip).await?;
            s.rate_limits.check(format!("auth:{ip}"), 5)?;
        }
        if upload_path || rider_path {
            let user = auth::authenticate(&s, req.headers()).await?;
            if upload_path {
                if path.starts_with("/api/vendor/goods")
                    || path.starts_with("/api/upload/products/")
                {
                    user.require(&["vendor"])?;
                } else if path.starts_with("/api/customer/") || path.ends_with("/evidence") {
                    user.require(&["customer"])?;
                }
                s.rate_limits.upload(&user.id)?;
            }
            if rider_path && user.role == "courier" {
                let token = auth::session_token(req.headers()).ok_or_else(ApiError::forbidden)?;
                s.rate_limits.rider(&auth::rider_session_key(&s, &token))?;
            }
            req.extensions_mut().insert(user);
        }
        Ok::<(), ApiError>(())
    }
    .await;
    match result {
        Ok(()) => next.run(req).await,
        Err(error) => error.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upload_route_classification_covers_product_mutations() {
        assert!(is_upload_route("/api/vendor/goods", &Method::POST));
        assert!(is_upload_route("/api/vendor/goods/42", &Method::PUT));
        assert!(is_upload_route(
            "/api/vendor/goods/42/photos",
            &Method::POST
        ));
        assert!(!is_upload_route("/api/vendor/goods/42", &Method::GET));
    }

    #[test]
    fn applies_global_api_limit_per_peer() {
        let limiter = RateLimits::default();
        let first = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 10));
        let second = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 11));
        for _ in 0..300 {
            assert!(limiter.api(first).is_ok());
        }
        assert_eq!(
            limiter.api(first).unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert!(limiter.api(second).is_ok());
    }

    #[test]
    fn trusted_proxy_uses_real_ip_only_for_configured_peer() {
        use axum::http::{HeaderMap, HeaderValue};

        let proxy: SocketAddr = "192.0.2.1:8080".parse().unwrap();
        let client: IpAddr = "198.51.100.42".parse().unwrap();
        let limiter = RateLimits::with_trusted_proxies("192.0.2.1").unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.42"));
        assert_eq!(limiter.client_ip(proxy, &headers).unwrap(), client);

        let untrusted: SocketAddr = "203.0.113.7:8080".parse().unwrap();
        headers.insert("x-real-ip", HeaderValue::from_static("203.0.113.99"));
        assert_eq!(
            limiter.client_ip(untrusted, &headers).unwrap(),
            untrusted.ip()
        );
    }

    #[test]
    fn trusted_proxy_rejects_missing_malformed_or_duplicate_real_ip() {
        use axum::http::{HeaderMap, HeaderValue};

        let proxy: SocketAddr = "192.0.2.1:8080".parse().unwrap();
        let limiter = RateLimits::with_trusted_proxies("192.0.2.1").unwrap();
        let headers = HeaderMap::new();
        assert_eq!(
            limiter.client_ip(proxy, &headers).unwrap_err().0,
            StatusCode::SERVICE_UNAVAILABLE
        );

        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", HeaderValue::from_static("not-an-ip"));
        assert_eq!(
            limiter.client_ip(proxy, &headers).unwrap_err().0,
            StatusCode::SERVICE_UNAVAILABLE
        );

        headers.append("x-real-ip", HeaderValue::from_static("198.51.100.42"));
        assert_eq!(
            limiter.client_ip(proxy, &headers).unwrap_err().0,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[test]
    fn trusted_proxy_configuration_accepts_only_ip_addresses() {
        assert!(RateLimits::with_trusted_proxies("127.0.0.1,::1").is_ok());
        assert!(RateLimits::with_trusted_proxies("proxy.internal").is_err());
        assert!(RateLimits::with_trusted_proxies("192.0.2.0/24").is_err());
    }

    #[test]
    fn trusted_proxy_clients_have_independent_api_limits() {
        use axum::http::{HeaderMap, HeaderValue};

        let proxy: SocketAddr = "192.0.2.1:8080".parse().unwrap();
        let limiter = RateLimits::with_trusted_proxies("192.0.2.1").unwrap();
        let mut headers = HeaderMap::new();

        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.10"));
        let first = limiter.client_ip(proxy, &headers).unwrap();
        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.11"));
        let second = limiter.client_ip(proxy, &headers).unwrap();

        for _ in 0..300 {
            assert!(limiter.api(first).is_ok());
        }
        assert_eq!(
            limiter.api(first).unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert!(limiter.api(second).is_ok());
    }

    #[test]
    fn enforces_exact_limit_and_keeps_identities_separate() {
        let limiter = RateLimits::default();
        for _ in 0..5 {
            assert!(limiter.check("a".into(), 5).is_ok());
        }
        assert_eq!(
            limiter.check("a".into(), 5).unwrap_err().0,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert!(limiter.check("b".into(), 5).is_ok());
        let mut windows = limiter.windows.lock().unwrap();
        windows.get_mut("a").unwrap().clear();
        windows
            .get_mut("a")
            .unwrap()
            .push_back(Instant::now() - WINDOW);
        drop(windows);
        assert!(limiter.check("a".into(), 5).is_ok());
    }
}
