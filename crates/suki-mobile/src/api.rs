use futures_util::{Stream, StreamExt};
use reqwest::{Client, Method, Url};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fmt,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
#[cfg(not(target_arch = "wasm32"))]
use suki_shared::auth::REFRESH_COOKIE;
use suki_shared::{
    Acknowledged, ErrorResponse,
    auth::{Login, SessionAccount},
    realtime::{AppEvent, OrderEvent},
};

// Keep password-bearing request serialization local to the mobile client.
#[derive(Serialize)]
struct LoginRequest<'a> {
    email: &'a str,
    password: &'a str,
}

#[cfg(not(target_arch = "wasm32"))]
pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
pub const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
pub const UPLOAD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(45);
pub const WS_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
pub const MAX_SAFE_RETRIES: usize = 2;
const SAFE_RETRY_BACKOFF_MS: [u32; MAX_SAFE_RETRIES] = [300, 900];

#[derive(Clone)]
pub struct Api {
    client: Client,
    origin: Url,
    request_timeout: std::time::Duration,
    retry_backoff_ms: [u32; MAX_SAFE_RETRIES],
    auth_lock: Arc<futures_util::lock::Mutex<()>>,
    generation: Arc<AtomicU64>,
    identity: Arc<AtomicU64>,
    #[cfg(not(target_arch = "wasm32"))]
    refresh_token: Arc<std::sync::Mutex<Option<String>>>,
    #[cfg(not(target_arch = "wasm32"))]
    cookies: std::sync::Arc<reqwest::cookie::Jar>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct RememberedCredential {
    origin: String,
    token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    OfflineOrConnect,
    Timeout,
    #[cfg(not(target_arch = "wasm32"))]
    Cancelled,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    RateLimited,
    Validation,
    Server,
    Decode,
    Storage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub status: Option<u16>,
    pub kind: FailureKind,
    pub message: String,
}

impl Failure {
    pub fn from_status(status: u16, message: String) -> Self {
        let kind = match status {
            401 => FailureKind::Unauthorized,
            403 => FailureKind::Forbidden,
            404 => FailureKind::NotFound,
            409 => FailureKind::Conflict,
            429 => FailureKind::RateLimited,
            500..=599 => FailureKind::Server,
            _ => FailureKind::Validation,
        };
        Self {
            status: Some(status),
            kind,
            message,
        }
    }

    pub fn is_safe_retryable(&self) -> bool {
        matches!(
            self.kind,
            FailureKind::OfflineOrConnect | FailureKind::Timeout | FailureKind::Server
        )
    }

    pub fn is_terminal_access(&self) -> bool {
        matches!(
            self.kind,
            FailureKind::Unauthorized | FailureKind::Forbidden | FailureKind::NotFound
        )
    }

    pub fn is_ambiguous_submission(&self) -> bool {
        matches!(
            self.kind,
            FailureKind::OfflineOrConnect | FailureKind::Timeout | FailureKind::Conflict
        )
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Debug)]
pub enum Live {
    Connected,
    Event(OrderEvent),
}

#[derive(Debug)]
pub enum LiveApp {
    Connected,
    Event(AppEvent),
}

type EventStream = Pin<Box<dyn Stream<Item = Live>>>;
type AppEventStream = Pin<Box<dyn Stream<Item = LiveApp>>>;

#[cfg(any(test, all(not(target_arch = "wasm32"), not(debug_assertions))))]
const fn valid_release_api_origin(value: &str) -> bool {
    let bytes = value.as_bytes();
    let prefix = b"https://";
    if bytes.len() <= prefix.len() {
        return false;
    }
    let mut index = 0;
    while index < prefix.len() {
        if bytes[index] != prefix[index] {
            return false;
        }
        index += 1;
    }

    let start = index;
    while index < bytes.len() && bytes[index] != b'/' {
        let byte = bytes[index];
        if !(byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b':')) {
            return false;
        }
        index += 1;
    }
    if index < bytes.len() && (index + 1 != bytes.len() || bytes[index] != b'/') {
        return false;
    }

    let authority_len = index - start;
    if authority_len == 0 || bytes[start] == b'.' || bytes[start] == b'-' {
        return false;
    }
    let mut host_end = authority_len;
    let mut port_start = authority_len;
    let mut cursor = 0;
    while cursor < authority_len {
        if bytes[start + cursor] == b':' {
            if port_start != authority_len {
                return false;
            }
            host_end = cursor;
            port_start = cursor + 1;
        }
        cursor += 1;
    }
    if host_end == 0 || bytes[start + host_end - 1] == b'.' || bytes[start + host_end - 1] == b'-' {
        return false;
    }
    if host_end < authority_len && port_start == authority_len {
        return false;
    }
    if port_start < authority_len {
        let mut port = 0_u32;
        let mut digit = port_start;
        if digit == authority_len {
            return false;
        }
        while digit < authority_len {
            let byte = bytes[start + digit];
            if !byte.is_ascii_digit() {
                return false;
            }
            port = port * 10 + (byte - b'0') as u32;
            if port > 65535 {
                return false;
            }
            digit += 1;
        }
        if port == 0 {
            return false;
        }
    }
    let mut previous_dot = false;
    let mut host_index = 0;
    while host_index < host_end {
        let byte = bytes[start + host_index];
        if byte == b'.' && previous_dot {
            return false;
        }
        previous_dot = byte == b'.';
        host_index += 1;
    }
    true
}

#[cfg(all(not(target_arch = "wasm32"), not(debug_assertions)))]
const RELEASE_API_URL: &str = match option_env!("SUKI_API_URL") {
    Some(url) if valid_release_api_origin(url) => url,
    _ => panic!("release builds require SUKI_API_URL as a valid HTTPS API origin"),
};

impl Api {
    pub fn new() -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        let base = web_sys::window()
            .ok_or("Missing browser window")?
            .location()
            .origin()
            .map_err(|_| "Missing preview origin")?;
        #[cfg(all(not(target_arch = "wasm32"), debug_assertions))]
        let base = option_env!("SUKI_API_URL").unwrap_or("http://localhost:8080");
        #[cfg(all(not(target_arch = "wasm32"), not(debug_assertions)))]
        let base = RELEASE_API_URL;
        #[cfg(target_arch = "wasm32")]
        let base = base.as_str();
        Self::build_with_origin(base, REQUEST_TIMEOUT, SAFE_RETRY_BACKOFF_MS)
    }

    #[cfg(test)]
    pub(crate) fn for_test(
        base: &str,
        request_timeout: std::time::Duration,
        retry_backoff_ms: [u32; MAX_SAFE_RETRIES],
    ) -> Result<Self, String> {
        Self::build_with_origin(base, request_timeout, retry_backoff_ms)
    }

    fn build_with_origin(
        base: &str,
        request_timeout: std::time::Duration,
        retry_backoff_ms: [u32; MAX_SAFE_RETRIES],
    ) -> Result<Self, String> {
        let origin = Url::parse(base).map_err(|_| "Invalid Suki API URL")?;
        if !matches!(origin.scheme(), "http" | "https")
            || origin.host_str().is_none()
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.path() != "/"
            || origin.query().is_some()
            || origin.fragment().is_some()
        {
            return Err("Suki API needs a web origin without a path".into());
        }
        if origin.scheme() != "https"
            && !matches!(origin.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
        {
            return Err("Use HTTPS for the marketplace API".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let cookies = std::sync::Arc::new(reqwest::cookie::Jar::default());
            // Use the same public roots as the native WebSocket transport.
            // Reqwest's Android system verifier would need a separate Java runtime bridge.
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            let tls = rustls::ClientConfig::builder_with_provider(
                rustls::crypto::aws_lc_rs::default_provider().into(),
            )
            .with_safe_default_protocol_versions()
            .map_err(|_| "Could not initialize TLS versions")?
            .with_root_certificates(roots)
            .with_no_client_auth();
            let client = Client::builder()
                .tls_backend_preconfigured(tls)
                .cookie_provider(cookies.clone())
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(CONNECT_TIMEOUT.min(request_timeout))
                .timeout(request_timeout)
                .build()
                .map_err(|_| "Could not initialize the Suki API client")?;
            Ok(Self {
                client,
                origin,
                request_timeout,
                retry_backoff_ms,
                cookies,
                auth_lock: Default::default(),
                generation: Default::default(),
                identity: Default::default(),
                refresh_token: Default::default(),
            })
        }
        #[cfg(target_arch = "wasm32")]
        Ok(Self {
            client: Client::new(),
            origin,
            request_timeout,
            retry_backoff_ms,
            auth_lock: Default::default(),
            generation: Default::default(),
            identity: Default::default(),
        })
    }

    /// R2 URLs are supplied by the server, never by product form inputs.
    pub fn product_image(&self, product: &suki_shared::catalog::Product) -> Option<String> {
        product
            .image_url
            .as_deref()
            .and_then(|url| {
                let parsed = Url::parse(url).ok()?;
                (parsed.scheme() == "https"
                    && parsed.host_str().is_some()
                    && parsed.username().is_empty()
                    && parsed.password().is_none()
                    && parsed.fragment().is_none())
                .then(|| parsed.to_string())
            })
            .or_else(|| {
                product
                    .image
                    .starts_with("/images/vendor/")
                    .then(|| self.image(&product.image))
                    .flatten()
            })
    }

    pub fn image(&self, path: &str) -> Option<String> {
        if !path.starts_with("/images/") || path.contains("..") || path.contains('\\') {
            return None;
        }
        let url = self.origin.join(path).ok()?;
        (url.origin() == self.origin.origin() && url.path().starts_with("/images/"))
            .then(|| url.to_string())
    }

    pub async fn get<T: DeserializeOwned + Send + 'static>(
        &self,
        path: &str,
    ) -> Result<T, Failure> {
        self.request::<T, ()>(Method::GET, path, None).await
    }

    pub async fn send<T, B>(&self, method: Method, path: &str, body: &B) -> Result<T, Failure>
    where
        T: DeserializeOwned + Send + 'static,
        B: Serialize,
    {
        self.request(method, path, Some(body)).await
    }

    fn builder(&self, method: Method, path: &str) -> reqwest::RequestBuilder {
        let url = self
            .origin
            .join(&format!("/api{path}"))
            .expect("internal API path");
        let builder = self
            .client
            .request(method, url)
            .header("X-Suki-Request", "1");
        #[cfg(not(target_arch = "wasm32"))]
        let builder = builder.timeout(self.request_timeout);
        builder
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn refresh_url(&self) -> Url {
        self.origin
            .join("/api/auth/refresh")
            .expect("internal refresh URL")
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn put_refresh_cookie(&self) {
        if let Some(token) = self
            .refresh_token
            .lock()
            .expect("session vault mutex")
            .as_ref()
        {
            self.cookies.add_cookie_str(
                &format!("{REFRESH_COOKIE}={token}; Path=/api/auth"),
                &self.refresh_url(),
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn remember_refresh(&self, password_fallback: bool) -> Result<Option<String>, Failure> {
        use reqwest::cookie::CookieStore;
        let url = self.refresh_url();
        let cookie = self
            .cookies
            .cookies(&url)
            .and_then(|value| {
                value.to_str().ok().and_then(|s| {
                    s.split(';').find_map(|pair| {
                        pair.trim()
                            .strip_prefix(&format!("{REFRESH_COOKIE}="))
                            .map(str::to_owned)
                    })
                })
            })
            .ok_or_else(|| Failure {
                status: None,
                kind: FailureKind::Unauthorized,
                message: "The server did not return a device credential.".into(),
            })?;
        *self.refresh_token.lock().expect("session vault mutex") = Some(cookie.clone());
        if crate::vault::NATIVE {
            let was_locked = password_fallback
                && crate::vault::operate("enabled", None)
                    .await
                    .map_err(storage_failure)?
                    == "1";
            let record = serde_json::to_string(&RememberedCredential {
                origin: self.origin.origin().ascii_serialization(),
                token: cookie,
            })
            .expect("credential serialization");
            let state = crate::vault::operate(
                if password_fallback {
                    "password_save"
                } else {
                    "save"
                },
                Some(record),
            )
            .await
            .map_err(storage_failure)?;
            if was_locked && state == "0" {
                return Ok(Some(
                    "Signed in with your password. You can re-enable biometric login in Account."
                        .into(),
                ));
            }
        }
        Ok(None)
    }

    pub async fn restore(&self) -> Result<SessionAccount, Failure> {
        if crate::vault::NATIVE {
            let token = crate::vault::operate("load", None)
                .await
                .map_err(storage_failure)?;
            if token.is_empty() {
                return Err(Failure {
                    status: Some(401),
                    kind: FailureKind::Unauthorized,
                    message: "Please sign in.".into(),
                });
            }
            let credential: RememberedCredential = serde_json::from_str(&token).map_err(|_| {
                storage_failure("Could not read the saved session. Please sign in.".into())
            })?;
            if credential.origin != self.origin.origin().ascii_serialization()
                || credential.token.len() != 43
                || !credential
                    .token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(Failure {
                    status: Some(401),
                    kind: FailureKind::Unauthorized,
                    message: "Please sign in to this Suki service.".into(),
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                *self.refresh_token.lock().expect("session vault mutex") = Some(credential.token);
            }
        }
        self.get("/auth/me").await
    }

    pub async fn login(&self, login: &Login) -> Result<(SessionAccount, Option<String>), Failure> {
        let _guard = self.auth_lock.lock().await;
        #[cfg(not(target_arch = "wasm32"))]
        self.put_refresh_cookie();
        let body = LoginRequest {
            email: &login.email,
            password: &login.password,
        };
        let request = self.builder(Method::POST, "/auth/login").json(&body);
        #[cfg(not(target_arch = "wasm32"))]
        let request = request.header(
            "X-Suki-Device",
            if cfg!(target_os = "android") {
                "Android"
            } else if cfg!(target_os = "ios") {
                "iPhone or iPad"
            } else {
                "Suki desktop"
            },
        );
        Self::execute::<Acknowledged>(request, self.request_timeout).await?;
        self.generation.fetch_add(1, Ordering::Release);
        self.identity.fetch_add(1, Ordering::Release);
        #[cfg(not(target_arch = "wasm32"))]
        let warning = self
            .remember_refresh(true)
            .await
            .unwrap_or_else(|e| Some(e.message));
        #[cfg(target_arch = "wasm32")]
        let warning = None;
        let account =
            Self::execute(self.builder(Method::GET, "/auth/me"), self.request_timeout).await?;
        Ok((account, warning))
    }

    pub async fn logout(&self) -> Result<Option<String>, Failure> {
        let _guard = self.auth_lock.lock().await;
        #[cfg(not(target_arch = "wasm32"))]
        self.put_refresh_cookie();
        Self::execute::<Acknowledged>(
            self.builder(Method::POST, "/auth/logout").json(&()),
            self.request_timeout,
        )
        .await?;
        self.generation.fetch_add(1, Ordering::Release);
        self.identity.fetch_add(1, Ordering::Release);
        #[cfg(not(target_arch = "wasm32"))]
        {
            *self.refresh_token.lock().expect("session vault mutex") = None;
        }
        if crate::vault::NATIVE {
            return Ok(crate::vault::operate("clear", None).await.err());
        }
        Ok(None)
    }

    pub async fn biometric_enabled(&self) -> Result<bool, Failure> {
        let _guard = self.auth_lock.lock().await;
        crate::vault::operate("enabled", None)
            .await
            .map(|v| v == "1")
            .map_err(storage_failure)
    }

    pub async fn set_biometrics(&self, enabled: bool) -> Result<(), Failure> {
        let _guard = self.auth_lock.lock().await;
        crate::vault::operate(if enabled { "enable" } else { "disable" }, None)
            .await
            .map(|_| ())
            .map_err(storage_failure)
    }

    pub async fn confirm_sensitive_action(&self) -> Result<(), Failure> {
        if crate::vault::NATIVE {
            let _guard = self.auth_lock.lock().await;
            if crate::vault::operate("enabled", None)
                .await
                .map_err(storage_failure)?
                == "1"
            {
                crate::vault::operate("confirm", None)
                    .await
                    .map_err(storage_failure)?;
            }
        }
        Ok(())
    }

    async fn refresh(&self, previous: u64, identity: u64) -> Result<(), Failure> {
        let _guard = self.auth_lock.lock().await;
        if self.identity.load(Ordering::Acquire) != identity {
            return Err(Failure {
                status: Some(401),
                kind: FailureKind::Unauthorized,
                message: "Account changed; retry in the new session.".into(),
            });
        }
        if self.generation.load(Ordering::Acquire) != previous {
            return Ok(());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self
                .refresh_token
                .lock()
                .expect("session vault mutex")
                .is_none()
            {
                return Err(Failure {
                    status: Some(401),
                    kind: FailureKind::Unauthorized,
                    message: "Please sign in.".into(),
                });
            }
            self.put_refresh_cookie();
        }
        let request = || self.builder(Method::POST, "/auth/refresh").json(&());
        let first = Self::execute::<Acknowledged>(request(), self.request_timeout).await;
        #[cfg(target_arch = "wasm32")]
        if matches!(&first, Err(e) if e.status == Some(409)) {
            // Another tab may have updated the browser's HttpOnly cookie.
            delay(250).await;
            Self::execute::<Acknowledged>(request(), self.request_timeout).await?;
        } else {
            first?;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            first?;
            self.remember_refresh(false).await?;
        }
        self.generation.fetch_add(1, Ordering::Release);
        Ok(())
    }

    async fn execute_with_auth_refresh<T: DeserializeOwned + Send + 'static>(
        &self,
        request: reqwest::RequestBuilder,
        allow_refresh: bool,
        timeout: std::time::Duration,
    ) -> Result<T, Failure> {
        let generation = self.generation.load(Ordering::Acquire);
        let identity = self.identity.load(Ordering::Acquire);
        let retry = allow_refresh.then(|| request.try_clone()).flatten();
        match Self::execute(request, timeout).await {
            Err(e) if e.status == Some(401) && retry.is_some() => {
                self.refresh(generation, identity).await?;
                Self::execute(retry.expect("clone available"), timeout).await
            }
            response => response,
        }
    }

    async fn session_request<T: DeserializeOwned + Send + 'static>(
        &self,
        request: reqwest::RequestBuilder,
        allow_refresh: bool,
        allow_safe_retry: bool,
    ) -> Result<T, Failure> {
        // Never automatically retry non-idempotent state-changing HTTP methods.
        let max_attempts = if allow_safe_retry {
            1 + MAX_SAFE_RETRIES
        } else {
            1
        };
        let mut current = request;
        for attempt in 0..max_attempts {
            let next_retry = (attempt + 1 < max_attempts)
                .then(|| current.try_clone())
                .flatten();
            let result = self
                .execute_with_auth_refresh(current, allow_refresh, self.request_timeout)
                .await;
            match result {
                Ok(value) => return Ok(value),
                Err(failure)
                    if allow_safe_retry && failure.is_safe_retryable() && next_retry.is_some() =>
                {
                    delay(self.retry_backoff_ms[attempt]).await;
                    current = next_retry.expect("clone available");
                }
                Err(failure) => return Err(failure),
            }
        }
        unreachable!("loop returns on final attempt")
    }

    async fn request<T, B>(
        &self,
        method: Method,
        path: &str,
        body: Option<&B>,
    ) -> Result<T, Failure>
    where
        T: DeserializeOwned + Send + 'static,
        B: Serialize,
    {
        let allow_safe_retry = matches!(method, Method::GET | Method::HEAD);
        let mut request = self.builder(method, path);
        if let Some(body) = body {
            request = request.json(body);
        }
        self.session_request(
            request,
            !matches!(
                path,
                "/auth/login" | "/auth/register" | "/auth/logout" | "/auth/refresh"
            ),
            allow_safe_retry,
        )
        .await
    }

    pub async fn upload<T: DeserializeOwned + Send + 'static>(
        &self,
        method: Method,
        path: &str,
        product: &suki_shared::catalog::CreateProductDto,
        photo: Option<Vec<u8>>,
    ) -> Result<T, Failure> {
        let url = self
            .origin
            .join(&format!("/api{path}"))
            .expect("internal API path");
        self.get::<SessionAccount>("/auth/me").await?;
        let mut form = reqwest::multipart::Form::new().text(
            "product",
            serde_json::to_string(product).expect("serializable product"),
        );
        if let Some(photo) = photo {
            form = form.part(
                "photo",
                reqwest::multipart::Part::bytes(photo).file_name("product-photo"),
            );
        }
        let req = self
            .client
            .request(method, url)
            .header("X-Suki-Request", "1");
        #[cfg(not(target_arch = "wasm32"))]
        let req = req.timeout(UPLOAD_TIMEOUT);
        Self::execute(req.multipart(form), UPLOAD_TIMEOUT).await
    }

    pub async fn upload_customer_product_request(
        &self,
        description: String,
        photos: Vec<Vec<u8>>,
    ) -> Result<serde_json::Value, Failure> {
        let url = self
            .origin
            .join("/api/customer/product-requests")
            .map_err(|_| unavailable())?;
        self.get::<SessionAccount>("/auth/me").await?;
        let mut form = reqwest::multipart::Form::new().text("description", description);
        for (index, photo) in photos.into_iter().enumerate() {
            form = form.part(
                "photo",
                reqwest::multipart::Part::bytes(photo).file_name(format!("reference-{index}.jpg")),
            );
        }
        let req = self.client.post(url).header("X-Suki-Request", "1");
        #[cfg(not(target_arch = "wasm32"))]
        let req = req.timeout(UPLOAD_TIMEOUT);
        Self::execute(req.multipart(form), UPLOAD_TIMEOUT).await
    }

    pub async fn upload_order_evidence(
        &self,
        order_id: &str,
        caption: String,
        photo: Vec<u8>,
    ) -> Result<serde_json::Value, Failure> {
        let order_id = uuid::Uuid::parse_str(order_id).map_err(|_| Failure {
            status: Some(400),
            kind: FailureKind::Validation,
            message: "Invalid order ID".into(),
        })?;
        let url = self
            .origin
            .join(&format!("/api/orders/{order_id}/evidence"))
            .map_err(|_| unavailable())?;
        self.get::<SessionAccount>("/auth/me").await?;
        let form = reqwest::multipart::Form::new()
            .text("caption", caption)
            .part(
                "photo",
                reqwest::multipart::Part::bytes(photo).file_name("order-evidence.jpg"),
            );
        let req = self.client.post(url).header("X-Suki-Request", "1");
        #[cfg(not(target_arch = "wasm32"))]
        let req = req.timeout(UPLOAD_TIMEOUT);
        Self::execute(req.multipart(form), UPLOAD_TIMEOUT).await
    }

    pub async fn upload_avatar(
        &self,
        photo: Vec<u8>,
    ) -> Result<suki_shared::catalog::AvatarImage, Failure> {
        let url = self
            .origin
            .join("/api/upload/avatar")
            .expect("internal API path");
        self.get::<SessionAccount>("/auth/me").await?;
        let form = reqwest::multipart::Form::new().part(
            "photo",
            reqwest::multipart::Part::bytes(photo).file_name("avatar"),
        );
        let req = self.client.post(url).header("X-Suki-Request", "1");
        #[cfg(not(target_arch = "wasm32"))]
        let req = req.timeout(UPLOAD_TIMEOUT);
        Self::execute(req.multipart(form), UPLOAD_TIMEOUT).await
    }

    async fn execute<T: DeserializeOwned + Send + 'static>(
        request: reqwest::RequestBuilder,
        timeout: std::time::Duration,
    ) -> Result<T, Failure> {
        let call = async move {
            let response = request
                .send()
                .await
                .map_err(|err| map_reqwest_error(&err))?;
            let status = response.status();
            if !status.is_success() {
                let code = status.as_u16();
                let message = response
                    .json::<ErrorResponse>()
                    .await
                    .map(|error| error.error)
                    .unwrap_or_else(|_| default_status_message(code));
                return Err(Failure::from_status(code, message));
            }
            response.json().await.map_err(|_| Failure {
                status: Some(status.as_u16()),
                kind: FailureKind::Decode,
                message: "The API returned an unreadable response.".into(),
            })
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = timeout;
            let handle = runtime().spawn(call);
            let _abort = AbortOnDrop(handle.abort_handle());
            handle.await.map_err(|err| {
                if err.is_cancelled() {
                    Failure {
                        status: None,
                        kind: FailureKind::Cancelled,
                        message: "Request was cancelled.".into(),
                    }
                } else {
                    unavailable()
                }
            })?
        }
        #[cfg(target_arch = "wasm32")]
        {
            use futures_util::FutureExt;
            let timeout_ms = timeout.as_millis().clamp(1, u32::MAX as u128) as u32;
            let mut call_fut = Box::pin(call.fuse());
            let mut timer = Box::pin(delay(timeout_ms).fuse());
            futures_util::select! {
                res = call_fut => res,
                () = timer => Err(Failure {
                    status: None,
                    kind: FailureKind::Timeout,
                    message: "Request timed out. Your connection may be slow—please retry.".into(),
                }),
            }
        }
    }

    pub async fn ensure_fresh_session(&self) -> bool {
        self.get::<SessionAccount>("/auth/me").await.is_ok()
    }

    pub fn events(&self, order_id: &str) -> EventStream {
        self.ws_stream(
            &format!("/api/orders/{order_id}/chat/ws"),
            Live::Connected,
            decode,
        )
    }

    pub fn tracking_events(&self, order_id: &str) -> EventStream {
        self.ws_stream(
            &format!("/api/rider/location/stream?order_id={order_id}"),
            Live::Connected,
            decode,
        )
    }

    pub fn app_events(&self) -> AppEventStream {
        self.ws_stream("/api/events/ws", LiveApp::Connected, decode_app)
    }

    fn ws_stream<E: Send + 'static, F>(
        &self,
        path: &str,
        connected: E,
        decode_frame: F,
    ) -> Pin<Box<dyn Stream<Item = E>>>
    where
        F: Fn(&str) -> Option<E> + Clone + Send + 'static,
    {
        let mut url = self.origin.join(path).expect("internal event path");
        url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
            .expect("WebSocket scheme");

        #[cfg(target_arch = "wasm32")]
        {
            use gloo_net::websocket::{Message, State, futures::WebSocket};
            let Ok(socket) = WebSocket::open(url.as_str()) else {
                return Box::pin(futures_util::stream::empty());
            };
            let mut connected = Some(connected);
            Box::pin(futures_util::stream::unfold(
                (socket, false),
                move |(mut socket, opened)| {
                    let connected_event = connected.take();
                    let decode_frame = decode_frame.clone();
                    async move {
                        if !opened {
                            let polls = (WS_CONNECT_TIMEOUT.as_millis() / 100) as usize;
                            for _ in 0..polls {
                                match socket.state() {
                                    State::Open => {
                                        return connected_event
                                            .map(|event| (event, (socket, true)));
                                    }
                                    State::Connecting => delay(100).await,
                                    _ => return None,
                                }
                            }
                            return None;
                        }
                        while let Some(Ok(frame)) = socket.next().await {
                            if let Message::Text(text) = frame
                                && let Some(event) = decode_frame(&text)
                            {
                                return Some((event, (socket, true)));
                            }
                        }
                        None
                    }
                },
            ))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            use reqwest::cookie::CookieStore;
            use tokio_tungstenite::{
                connect_async,
                tungstenite::{Message, client::IntoClientRequest},
            };
            let (tx, rx) = tokio::sync::mpsc::channel(64);
            let mut request = url
                .as_str()
                .into_client_request()
                .expect("valid WebSocket URL");
            let origin = self.origin.origin().ascii_serialization();
            let origin = option_env!("SUKI_APP_ORIGIN").unwrap_or(&origin);
            let Ok(origin) = origin.parse() else {
                return Box::pin(futures_util::stream::empty());
            };
            request.headers_mut().insert("origin", origin);
            if let Some(cookie) = self.cookies.cookies(&self.origin) {
                request.headers_mut().insert("cookie", cookie);
            }
            runtime().spawn(async move {
                let connect = tokio::time::timeout(WS_CONNECT_TIMEOUT, connect_async(request));
                let connection = tokio::select! {
                    _ = tx.closed() => return,
                    connected = connect => connected,
                };
                let Ok(Ok((mut socket, _))) = connection else {
                    return;
                };
                if tx.send(connected).await.is_err() {
                    return;
                }
                loop {
                    tokio::select! {
                        _ = tx.closed() => return,
                        next = socket.next() => match next {
                            Some(Ok(Message::Text(text))) => {
                                if let Some(event) = decode_frame(&text)
                                    && tx.send(event).await.is_err()
                                {
                                    return;
                                }
                            }
                            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                            _ => {}
                        }
                    }
                }
            });
            Box::pin(futures_util::stream::unfold(rx, |mut rx| async move {
                rx.recv().await.map(|event| (event, rx))
            }))
        }
    }
    pub fn location_sender(
        &self,
        order_id: &str,
    ) -> futures_channel::mpsc::UnboundedSender<String> {
        let mut url = self
            .origin
            .join(&format!("/api/rider/location/stream?order_id={order_id}"))
            .expect("internal tracking path");
        url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
            .expect("WebSocket scheme");
        let (tx, mut rx) = futures_channel::mpsc::unbounded::<String>();
        #[cfg(target_arch = "wasm32")]
        {
            use futures_util::SinkExt;
            use gloo_net::websocket::{Message, State, futures::WebSocket};
            let Ok(socket) = WebSocket::open(url.as_str()) else {
                return tx;
            };
            dioxus::prelude::spawn(async move {
                let polls = (WS_CONNECT_TIMEOUT.as_millis() / 100) as usize;
                for _ in 0..polls {
                    match socket.state() {
                        State::Open => break,
                        State::Connecting => delay(100).await,
                        _ => return,
                    }
                }
                if !matches!(socket.state(), State::Open) {
                    return;
                }
                let (mut output, input) = socket.split();
                let mut input = input.fuse();
                loop {
                    futures_util::select! {
                        payload = rx.next() => match payload { Some(body) => if output.send(Message::Text(body)).await.is_err() { break; }, None => break },
                        frame = input.next() => match frame { Some(Ok(Message::Text(text))) if text.contains("\"error\"") => break, Some(Ok(_)) => {}, _ => break },
                    }
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            use futures_util::SinkExt;
            use reqwest::cookie::CookieStore;
            use tokio_tungstenite::{
                connect_async,
                tungstenite::{Message, client::IntoClientRequest},
            };
            let mut request = url
                .as_str()
                .into_client_request()
                .expect("valid WebSocket URL");
            let origin = self.origin.origin().ascii_serialization();
            let origin = option_env!("SUKI_APP_ORIGIN").unwrap_or(&origin);
            let Ok(origin) = origin.parse() else {
                return tx;
            };
            request.headers_mut().insert("origin", origin);
            if let Some(cookie) = self.cookies.cookies(&self.origin) {
                request.headers_mut().insert("cookie", cookie);
            }
            runtime().spawn(async move {
                let Ok(Ok((socket, _))) = tokio::time::timeout(WS_CONNECT_TIMEOUT, connect_async(request)).await else { return; };
                let (mut output, mut input) = socket.split();
                loop {
                    tokio::select! {
                        payload = rx.next() => match payload { Some(body) => if output.send(Message::Text(body.into())).await.is_err() { break; }, None => break },
                        frame = input.next() => match frame { Some(Ok(Message::Text(text))) if text.contains("\"error\"") => break, Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break, _ => {} },
                    }
                }
            });
        }
        tx
    }
}

fn decode(text: &str) -> Option<Live> {
    serde_json::from_str(text).ok().map(Live::Event)
}

fn decode_app(text: &str) -> Option<LiveApp> {
    serde_json::from_str(text).ok().map(LiveApp::Event)
}

#[cfg(not(target_arch = "wasm32"))]
struct AbortOnDrop(tokio::task::AbortHandle);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn storage_failure(message: String) -> Failure {
    Failure {
        status: None,
        kind: FailureKind::Storage,
        message,
    }
}

fn unavailable() -> Failure {
    Failure {
        status: None,
        kind: FailureKind::OfflineOrConnect,
        message: "Cannot reach Suki. Check your connection and retry.".into(),
    }
}

fn map_reqwest_error(err: &reqwest::Error) -> Failure {
    if err.is_timeout() {
        return Failure {
            status: None,
            kind: FailureKind::Timeout,
            message: "Request timed out. Your connection may be slow—please retry.".into(),
        };
    }
    if err.is_decode() {
        return Failure {
            status: None,
            kind: FailureKind::Decode,
            message: "The API returned an unreadable response.".into(),
        };
    }
    unavailable()
}

fn default_status_message(status: u16) -> String {
    match status {
        401 => "Your session expired. Please sign in again.".into(),
        403 => "You do not have permission for this action.".into(),
        404 => "That record was not found.".into(),
        409 => "This item changed on the server. Refresh and check its latest state.".into(),
        429 => "Too many requests right now. Wait a moment and retry.".into(),
        500..=599 => "Suki is temporarily unavailable. Please retry shortly.".into(),
        _ => format!("Request failed ({status})."),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Suki network runtime")
    })
}

pub async fn delay(milliseconds: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(milliseconds).await;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = runtime()
            .spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(milliseconds.into())).await;
            })
            .await;
    }
}

#[cfg(test)]
mod api_url_tests {
    use super::valid_release_api_origin;

    #[test]
    fn accepts_https_origins_with_optional_port_or_trailing_slash() {
        assert!(valid_release_api_origin("https://api.suki.example"));
        assert!(valid_release_api_origin("https://api.suki.example:8443/"));
    }

    #[test]
    fn rejects_missing_insecure_or_malformed_origins() {
        for value in [
            "",
            "http://api.suki.example",
            "https://",
            "https://api.suki.example/path",
            "https://user@api.suki.example",
            "https://api..suki.example",
            "https://api.suki.example:0",
            "https://api.suki.example:70000",
            "https://api.suki.example:",
            "https://api.suki.example?debug=1",
        ] {
            assert!(!valid_release_api_origin(value), "accepted {value}");
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod resilience_network_tests {
    use super::{Api, FailureKind, MAX_SAFE_RETRIES};
    use reqwest::Method;
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };
    use suki_shared::Acknowledged;
    use tokio::{
        net::{TcpListener, TcpStream},
        sync::oneshot,
    };

    #[derive(Clone)]
    enum MockAction {
        Json(u16, &'static str),
        Raw(u16, &'static str),
        DropConnection,
        SleepThenJson(Duration, u16, &'static str),
    }

    async fn read_http_request(stream: &TcpStream) -> bool {
        let mut buf = Vec::new();
        let mut chunk = [0_u8; 2048];
        loop {
            if stream.readable().await.is_err() {
                return false;
            }
            match stream.try_read(&mut chunk) {
                Ok(0) => return !buf.is_empty(),
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        let content_len = headers
                            .lines()
                            .find_map(|line| {
                                let (name, val) = line.split_once(':')?;
                                name.trim()
                                    .eq_ignore_ascii_case("content-length")
                                    .then(|| val.trim().parse::<usize>().ok())
                                    .flatten()
                            })
                            .unwrap_or(0);
                        if buf.len() >= pos + 4 + content_len {
                            return true;
                        }
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(_) => return false,
            }
        }
    }

    async fn write_all(stream: &TcpStream, bytes: &[u8]) {
        let mut written = 0;
        while written < bytes.len() {
            if stream.writable().await.is_err() {
                return;
            }
            match stream.try_write(&bytes[written..]) {
                Ok(n) => written += n,
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                Err(_) => return,
            }
        }
    }

    async fn spawn_mock_server(
        actions: Vec<MockAction>,
    ) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock listener");
        let addr = listener.local_addr().expect("mock addr");
        let count = Arc::new(AtomicUsize::new(0));
        let count_clone = count.clone();
        let actions = Arc::new(actions);
        let handle = super::runtime().spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let idx = count_clone.fetch_add(1, Ordering::SeqCst);
                let action = actions
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| actions.last().cloned().expect("non-empty mock actions"));
                tokio::spawn(async move {
                    if !read_http_request(&stream).await {
                        return;
                    }
                    match action {
                        MockAction::DropConnection => {
                            drop(stream);
                        }
                        MockAction::Json(status, body) => {
                            let resp = format!(
                                "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            write_all(&stream, resp.as_bytes()).await;
                        }
                        MockAction::Raw(status, body) => {
                            let resp = format!(
                                "HTTP/1.1 {status} Mock\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            write_all(&stream, resp.as_bytes()).await;
                        }
                        MockAction::SleepThenJson(delay_dur, status, body) => {
                            tokio::time::sleep(delay_dur).await;
                            let resp = format!(
                                "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                body.len()
                            );
                            write_all(&stream, resp.as_bytes()).await;
                        }
                    }
                });
            }
        });
        (format!("http://{addr}"), count, handle)
    }

    #[tokio::test]
    async fn safe_get_retries_transient_503_up_to_limit_and_recovers() {
        let (base, count, server) = spawn_mock_server(vec![
            MockAction::Json(503, r#"{"error":"Upstream busy"}"#),
            MockAction::Json(503, r#"{"error":"Upstream busy"}"#),
            MockAction::Json(200, r#"{"ok":true}"#),
        ])
        .await;
        let api = Api::for_test(&base, Duration::from_millis(500), [10, 20]).expect("test api");

        let res = api.get::<Acknowledged>("/health").await;
        assert!(res.is_ok(), "expected recovery on 3rd attempt: {res:?}");
        assert_eq!(count.load(Ordering::SeqCst), 1 + MAX_SAFE_RETRIES);
        server.abort();
    }

    #[tokio::test]
    async fn safe_get_stops_after_exhausting_retry_budget() {
        let (base, count, server) =
            spawn_mock_server(vec![MockAction::Json(503, r#"{"error":"Still down"}"#)]).await;
        let api = Api::for_test(&base, Duration::from_millis(500), [10, 20]).expect("test api");

        let err = api.get::<Acknowledged>("/health").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::Server);
        assert_eq!(err.status, Some(503));
        assert_eq!(count.load(Ordering::SeqCst), 1 + MAX_SAFE_RETRIES);
        server.abort();
    }

    #[tokio::test]
    async fn timeout_maps_to_timeout_kind_and_respects_retry_bounds() {
        let (base, count, server) = spawn_mock_server(vec![MockAction::SleepThenJson(
            Duration::from_millis(300),
            200,
            r#"{"ok":true}"#,
        )])
        .await;
        let api = Api::for_test(&base, Duration::from_millis(60), [10, 10]).expect("test api");

        let err = api.get::<Acknowledged>("/orders").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::Timeout);
        assert_eq!(err.status, None);
        assert_eq!(count.load(Ordering::SeqCst), 1 + MAX_SAFE_RETRIES);
        server.abort();
    }

    #[tokio::test]
    async fn connection_loss_maps_to_offline_or_connect() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral bind");
        let port = listener.local_addr().expect("addr").port();
        drop(listener);

        let api = Api::for_test(
            &format!("http://127.0.0.1:{port}"),
            Duration::from_millis(300),
            [5, 5],
        )
        .expect("test api");
        let err = api.get::<Acknowledged>("/orders").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::OfflineOrConnect);
        assert_eq!(err.status, None);

        let (base, count, server) = spawn_mock_server(vec![MockAction::DropConnection]).await;
        let api = Api::for_test(&base, Duration::from_millis(300), [5, 5]).expect("test api");
        let err = api.get::<Acknowledged>("/orders").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::OfflineOrConnect);
        assert_eq!(count.load(Ordering::SeqCst), 1 + MAX_SAFE_RETRIES);
        server.abort();
    }

    #[tokio::test]
    async fn get_does_not_retry_client_errors_or_rate_limits() {
        for (status, expected_kind) in [
            (400, FailureKind::Validation),
            (403, FailureKind::Forbidden),
            (404, FailureKind::NotFound),
            (409, FailureKind::Conflict),
            (429, FailureKind::RateLimited),
        ] {
            let (base, count, server) =
                spawn_mock_server(vec![MockAction::Json(status, r#"{"error":"nope"}"#)]).await;
            let api = Api::for_test(&base, Duration::from_millis(300), [10, 20]).expect("test api");

            let err = api.get::<Acknowledged>("/orders").await.unwrap_err();
            assert_eq!(err.kind, expected_kind);
            assert_eq!(err.status, Some(status));
            assert_eq!(count.load(Ordering::SeqCst), 1);
            server.abort();
        }
    }

    #[tokio::test]
    async fn state_changing_methods_never_auto_retry_on_503_timeout_or_drop() {
        for (method, path) in [
            (Method::POST, "/orders/checkout"),
            (Method::POST, "/orders/ord-1/payments"),
            (Method::POST, "/orders/ord-1/messages"),
            (Method::PATCH, "/orders/ord-1/status"),
            (Method::PUT, "/vendor/items/item-1"),
        ] {
            for action in [
                MockAction::Json(503, r#"{"error":"busy"}"#),
                MockAction::DropConnection,
                MockAction::SleepThenJson(Duration::from_millis(200), 200, r#"{"ok":true}"#),
            ] {
                let (base, count, server) = spawn_mock_server(vec![action]).await;
                let api =
                    Api::for_test(&base, Duration::from_millis(60), [10, 20]).expect("test api");

                let res = api
                    .send::<Acknowledged, _>(method.clone(), path, &serde_json::json!({}))
                    .await;
                assert!(res.is_err());
                assert_eq!(
                    count.load(Ordering::SeqCst),
                    1,
                    "{method} {path} auto-retried unexpectedly"
                );
                server.abort();
            }
        }
    }

    #[tokio::test]
    async fn error_mapping_handles_malformed_json_and_401() {
        let (base, _, server) = spawn_mock_server(vec![MockAction::Raw(200, "not-json")]).await;
        let api = Api::for_test(&base, Duration::from_millis(300), [10, 20]).expect("test api");
        let err = api.get::<Acknowledged>("/products").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::Decode);
        server.abort();

        let (base, _, server) =
            spawn_mock_server(vec![MockAction::Json(401, r#"{"error":"Expired"}"#)]).await;
        let api = Api::for_test(&base, Duration::from_millis(300), [10, 20]).expect("test api");
        let err = api.get::<Acknowledged>("/auth/me").await.unwrap_err();
        assert_eq!(err.kind, FailureKind::Unauthorized);
        server.abort();
    }

    #[tokio::test]
    async fn dropping_in_flight_future_cancels_request_promptly() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (received_tx, received_rx) = oneshot::channel::<()>();
        let (closed_tx, closed_rx) = oneshot::channel::<()>();

        let server = super::runtime().spawn(async move {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let _ = read_http_request(&stream).await;
            let _ = received_tx.send(());
            let mut buf = [0_u8; 64];
            loop {
                if stream.readable().await.is_err() {
                    break;
                }
                match stream.try_read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            let _ = closed_tx.send(());
        });

        let api = Api::for_test(&format!("http://{addr}"), Duration::from_secs(10), [10, 20])
            .expect("test api");
        let payload = serde_json::json!({"idempotency_key":"k-12345678"});
        let mut fut =
            Box::pin(api.send::<Acknowledged, _>(Method::POST, "/orders/checkout", &payload));

        tokio::select! {
            _ = &mut fut => panic!("slow server should not have responded"),
            res = received_rx => res.expect("server should receive request"),
        }
        drop(fut);

        let closed = tokio::time::timeout(Duration::from_millis(500), closed_rx).await;
        assert!(closed.is_ok(), "dropping future did not cancel socket");
        server.abort();
    }
}
