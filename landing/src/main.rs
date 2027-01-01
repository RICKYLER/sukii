mod admin_ui;
mod auth_ui;
mod customer_ui;
mod data;
mod map_ui;
mod rider_ui;
mod style;
mod templates;
mod vendor_ui;

use axum::{
    Json, Router,
    extract::{
        ConnectInfo, DefaultBodyLimit, Form, Multipart, OriginalUri, Path, Query, Request, State,
    },
    http::{
        HeaderMap, HeaderValue, Method, StatusCode,
        header::{COOKIE, LOCATION, ORIGIN, SET_COOKIE},
    },
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use suki_shared::{
    ErrorResponse,
    addresses::{Address, AddressInput},
    admin::{AuditEntry, PendingApplicant, Reports, Settings, UserUpdate},
    auth::{
        Account, ForgotPasswordRequest, PASSWORD_MAX_BYTES, PASSWORD_MIN_BYTES, REFRESH_COOKIE,
        Role, SESSION_COOKIE, SessionAccount,
    },
    catalog::{
        CreateProductDto, MAX_PHOTO_BYTES, Product, ProductAvailability, ProductPhoto,
        UpdatePriceDto, VendorPaymentProfile,
    },
    crypto::IntegrityReport,
    delivery::{DeliveryQuote, WeightedDestination, grams_rounded_up, line_weight_milligrams},
    orders::{
        Assignment, Checkout, CheckoutItem, CheckoutResult, Order, OrderDetail, Purchase, Status,
    },
    payments::{CashCollection, Evidence, Payment, PaymentMethod, RefundReference, Verification},
    realtime::{ChatMessage, LocationSnapshot, MessageInput, Position},
    reviews::Reputation,
    vendors::{Availability, Category, VendorItem},
};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::admin_ui::{AdminPortalView, render_admin_portal};
use crate::auth_ui::{
    AuthFormState, render_account_page, render_forgot_password_page, render_login_page,
    render_register_page, render_reset_password_page,
};
use crate::customer_ui::{
    CustomerPortalView, ProductPageView, davao_barangay_presets, now_secs, render_customer_portal,
    render_customer_product_page,
};
use crate::rider_ui::{RiderPortalView, render_rider_portal};
use crate::vendor_ui::{VendorPortalView, render_vendor_portal};

const BASKET_COOKIE: &str = "suki_web_basket";
const SESSION_CACHE_TTL_SECS: u64 = 60;
const SESSION_CACHE_MAX_ENTRIES: usize = 2048;
static IDEMPOTENCY_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct CachedSession {
    pub session: SessionAccount,
    pub cached_at: Instant,
}

tokio::task_local! {
    static VISITOR_IP: IpAddr;
}

#[derive(Clone)]
pub struct LandingClient {
    inner: reqwest::Client,
}

impl LandingClient {
    fn new(inner: reqwest::Client) -> Self {
        Self { inner }
    }

    fn with_visitor_ip(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match VISITOR_IP.try_with(|ip| ip.to_string()) {
            Ok(ip) => request.header("x-real-ip", ip),
            Err(_) => request,
        }
    }

    pub fn get(&self, url: String) -> reqwest::RequestBuilder {
        self.with_visitor_ip(self.inner.get(url))
    }

    pub fn post(&self, url: String) -> reqwest::RequestBuilder {
        self.with_visitor_ip(self.inner.post(url))
    }

    pub fn request(&self, method: reqwest::Method, url: String) -> reqwest::RequestBuilder {
        self.with_visitor_ip(self.inner.request(method, url))
    }
}

#[derive(Clone)]
pub struct LandingState {
    pub api_base: String,
    pub app_origin: String,
    pub client: LandingClient,
    pub session_cache: Arc<tokio::sync::RwLock<HashMap<String, CachedSession>>>,
    trusted_proxies: HashSet<IpAddr>,
}

impl LandingState {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let api_base = std::env::var("SUKI_API_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "http://127.0.0.1:8080".into());
        let app_origin = match std::env::var("WEB_APP_URL") {
            Ok(value) => normalize_app_origin(&value, cfg!(debug_assertions))?,
            Err(std::env::VarError::NotPresent) if cfg!(debug_assertions) => {
                "http://localhost:3000".into()
            }
            Err(std::env::VarError::NotPresent) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "WEB_APP_URL is required for production landing deployments",
                )
                .into());
            }
            Err(error) => return Err(error.into()),
        };
        let proxy_value = match std::env::var("LANDING_TRUSTED_PROXY_IPS") {
            Ok(value) => value,
            Err(std::env::VarError::NotPresent) if cfg!(debug_assertions) => String::new(),
            Err(std::env::VarError::NotPresent) => {
                return Err(
                    "LANDING_TRUSTED_PROXY_IPS must be explicitly set in production; use an empty value for direct connections"
                        .into(),
                );
            }
            Err(error) => return Err(error.into()),
        };
        let trusted_proxies = parse_trusted_proxy_ips(&proxy_value)?;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(10))
            .build()?;
        Ok(Self {
            api_base,
            app_origin,
            client: LandingClient::new(client),
            session_cache: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
            trusted_proxies,
        })
    }

    fn client_ip(&self, peer: SocketAddr, headers: &HeaderMap) -> Result<IpAddr, StatusCode> {
        let peer_ip = peer.ip();
        if !self.trusted_proxies.contains(&peer_ip) {
            return Ok(peer_ip);
        }

        let mut values = headers.get_all("x-real-ip").iter();
        let value = values
            .next()
            .and_then(|header| header.to_str().ok())
            .and_then(|value| value.parse::<IpAddr>().ok())
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        if values.next().is_some() {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        Ok(value)
    }
}

fn request_visitor_ip(
    state: &LandingState,
    peer: Option<SocketAddr>,
    headers: &HeaderMap,
) -> Result<Option<IpAddr>, StatusCode> {
    peer.map(|peer| state.client_ip(peer, headers)).transpose()
}

fn normalize_app_origin(value: &str, allow_local_http: bool) -> Result<String, std::io::Error> {
    let url = reqwest::Url::parse(value.trim()).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "WEB_APP_URL must be a valid absolute origin",
        )
    })?;
    let host = url.host_str().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "WEB_APP_URL must include a host",
        )
    })?;
    let local_http = url.scheme() == "http" && matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    if url.scheme() != "https" && !(allow_local_http && local_http) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "WEB_APP_URL must use HTTPS outside local debug builds",
        ));
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "WEB_APP_URL must contain only an origin, without credentials, path, query, or fragment",
        ));
    }
    Ok(url.origin().ascii_serialization())
}

fn parse_trusted_proxy_ips(value: &str) -> Result<HashSet<IpAddr>, std::io::Error> {
    value
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            entry.parse::<IpAddr>().map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "LANDING_TRUSTED_PROXY_IPS must contain comma-separated IP addresses",
                )
            })
        })
        .collect()
}

#[derive(Debug, Deserialize, Default)]
pub struct PageQuery {
    pub district: Option<String>,
    pub preset: Option<String>,
    pub basket: Option<String>,
    pub action: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct LoginQuery {
    pub oauth_error: Option<String>,
    pub registered: Option<String>,
    pub reset: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ResetQuery {
    pub token: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct AccountQuery {
    pub view: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct RiderQuery {
    pub filter: Option<String>,
    pub order: Option<String>,
    pub msg: Option<String>,
    pub err: Option<String>,
    pub map_lat: Option<f64>,
    pub map_lng: Option<f64>,
    pub map_z: Option<i32>,
}

#[derive(Deserialize)]
pub struct RiderStatusForm {
    pub status: String,
    pub filter: Option<String>,
}

#[derive(Deserialize)]
pub struct RiderPurchaseForm {
    pub actual_quantity: Option<String>,
    pub actual_quantity_milli: Option<i64>,
    pub actual_unit_price_pesos: Option<String>,
    pub actual_unit_price_centavos: Option<i64>,
    pub unavailable: Option<String>,
    pub filter: Option<String>,
}

#[derive(Deserialize)]
pub struct RiderFilterForm {
    pub filter: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct VendorQuery {
    pub q: Option<String>,
    pub cat: Option<String>,
    pub order_filter: Option<String>,
    pub preset: Option<String>,
    pub edit: Option<i64>,
    pub chat: Option<String>,
    pub msg: Option<String>,
    pub err: Option<String>,
}

#[derive(Deserialize)]
pub struct VendorPaymentForm {
    pub gcash_number: String,
}

#[derive(Deserialize)]
pub struct VendorPriceForm {
    pub price_pesos: Option<String>,
    pub price_centavos: Option<i64>,
}

#[derive(Deserialize)]
pub struct VendorAvailabilityForm {
    pub available: bool,
}

#[derive(Deserialize)]
pub struct VendorConfirmItemForm {
    pub available_qty: Option<String>,
    pub available_quantity_milli: Option<i64>,
}

#[derive(Deserialize)]
pub struct VendorMessageForm {
    pub body: String,
}

#[derive(Deserialize)]
pub struct RiderCashForm {
    pub amount_pesos: Option<String>,
    pub amount_centavos: Option<i64>,
    pub filter: Option<String>,
}

#[derive(Deserialize)]
pub struct RiderSettlementForm {
    pub reference: String,
    pub filter: Option<String>,
}

#[derive(Deserialize)]
pub struct RiderLocationForm {
    pub lat: f64,
    pub lng: f64,
    pub filter: Option<String>,
}

#[derive(Deserialize)]
pub struct RiderMessageForm {
    pub body: String,
    pub filter: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct CustomerQuery {
    pub q: Option<String>,
    pub cat: Option<String>,
    pub order: Option<String>,
    pub area: Option<String>,
    pub msg: Option<String>,
    pub err: Option<String>,
    pub map_lat: Option<f64>,
    pub map_lng: Option<f64>,
    pub map_z: Option<i32>,
}

#[derive(Deserialize)]
pub struct BasketForm {
    pub op: String,
    pub key: Option<String>,
    pub q: Option<String>,
    pub cat: Option<String>,
    pub area: Option<String>,
}

#[derive(Deserialize)]
pub struct CustomerAddressForm {
    pub label: String,
    pub area: String,
    pub address: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
}

#[derive(Deserialize)]
pub struct CustomerCheckoutForm {
    pub address_id: String,
    pub payment_method: Option<String>,
}

#[derive(Deserialize)]
pub struct CustomerPaymentForm {
    pub reference: String,
    pub amount_centavos: i64,
}

#[derive(Deserialize)]
pub struct LoginForm {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RegisterForm {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role: String,
    pub shop_name: Option<String>,
    pub password: String,
}

#[derive(Deserialize)]
pub struct ForgotForm {
    pub email: String,
}

#[derive(Deserialize)]
pub struct ResetForm {
    pub token: String,
    pub password: String,
    pub confirm_password: String,
}

#[derive(Serialize)]
struct LoginApiPayload<'a> {
    email: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct RegisterApiPayload<'a> {
    name: &'a str,
    email: &'a str,
    phone: &'a str,
    password: &'a str,
    role: &'a str,
    shop_name: Option<&'a str>,
}

#[derive(Serialize)]
struct ResetApiPayload<'a> {
    token: &'a str,
    password: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct QuoteRequest {
    pub district: String,
    pub items: Vec<QuoteItem>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct QuoteItem {
    pub name: String,
    pub qty: f64,
}

#[derive(Debug, Serialize)]
pub struct QuoteResponse {
    pub district: String,
    pub distance_km: f64,
    pub est_minutes: u32,
    pub items_subtotal_cents: u64,
    pub delivery_fee_cents: u64,
    pub total_cents: u64,
    pub items_subtotal_peso: f64,
    pub delivery_fee_peso: f64,
    pub total_peso: f64,
    pub calculated_in_microseconds: u64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,suki_landing=debug".into()),
        )
        .init();

    let assets_dir = if PathBuf::from("assets").exists() {
        PathBuf::from("assets")
    } else if PathBuf::from("../assets").exists() {
        PathBuf::from("../assets")
    } else {
        PathBuf::from("assets")
    };

    info!("Serving static assets from: {:?}", assets_dir);

    let app = app_router(assets_dir, LandingState::from_env()?);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!(
        "Suki Davao Pure Rust Landing Page starting on http://{}",
        addr
    );

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

pub fn app_router(assets_dir: PathBuf, state: LandingState) -> Router {
    let origin_state = state.clone();
    Router::new()
        .route("/", get(handle_index))
        .route("/login", get(handle_login_page).post(handle_login_submit))
        .route(
            "/register",
            get(handle_register_page).post(handle_register_submit),
        )
        .route(
            "/forgot-password",
            get(handle_forgot_page).post(handle_forgot_submit),
        )
        .route(
            "/reset-password",
            get(handle_reset_page).post(handle_reset_submit),
        )
        .route("/auth/google", get(handle_google_redirect))
        .route("/api/auth/google/callback", get(handle_google_callback))
        .route("/customer", get(handle_customer_page))
        .route("/customer/product/{id}", get(handle_customer_product))
        .route("/customer/basket", post(handle_customer_basket))
        .route("/customer/addresses", post(handle_customer_add_address))
        .route("/customer/checkout", post(handle_customer_checkout))
        .route(
            "/customer/orders/{id}/payment",
            post(handle_customer_submit_payment),
        )
        .route(
            "/customer/orders/{id}/messages",
            post(handle_customer_message),
        )
        .route("/rider", get(handle_rider_page))
        .route("/rider/orders/{id}/status", post(handle_rider_status))
        .route(
            "/rider/orders/{id}/items/{item_id}/purchase",
            post(handle_rider_purchase),
        )
        .route("/rider/orders/{id}/reconcile", post(handle_rider_reconcile))
        .route(
            "/rider/orders/{id}/collect-cash",
            post(handle_rider_collect_cash),
        )
        .route(
            "/rider/orders/{id}/settle-vendor",
            post(handle_rider_settle_vendor),
        )
        .route(
            "/rider/orders/{id}/location",
            get(handle_rider_location_json).post(handle_rider_location),
        )
        .route("/rider/orders/{id}/messages", post(handle_rider_message))
        .route("/vendor", get(handle_vendor_page))
        .route(
            "/vendor/payment-profile",
            post(handle_vendor_payment_profile),
        )
        .route(
            "/vendor/goods",
            post(handle_vendor_create_product)
                .layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES + 256 * 1024)),
        )
        .route(
            "/vendor/goods/{id}",
            post(handle_vendor_edit_product)
                .layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES + 256 * 1024)),
        )
        .route(
            "/vendor/goods/{id}/photos",
            post(handle_vendor_photo_add)
                .layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES + 256 * 1024)),
        )
        .route(
            "/vendor/goods/{id}/photos/{photo_id}/cover",
            post(handle_vendor_photo_cover),
        )
        .route(
            "/vendor/goods/{id}/photos/{photo_id}/delete",
            post(handle_vendor_photo_delete),
        )
        .route("/vendor/goods/{id}/price", post(handle_vendor_price))
        .route(
            "/vendor/goods/{id}/availability",
            post(handle_vendor_availability),
        )
        .route(
            "/vendor/items/{id}/confirm",
            post(handle_vendor_confirm_item),
        )
        .route("/vendor/orders/{id}/messages", post(handle_vendor_message))
        .route("/admin", get(handle_admin_page))
        .route("/admin/users/{id}/approve", post(handle_admin_approve))
        .route("/admin/users/{id}/reject", post(handle_admin_reject))
        .route("/admin/users/{id}/update", post(handle_admin_user_update))
        .route(
            "/admin/payments/{id}/verify",
            post(handle_admin_verify_payment),
        )
        .route("/admin/orders/{id}/assign", post(handle_admin_assign_order))
        .route(
            "/admin/refunds/{id}/process",
            post(handle_admin_process_refund),
        )
        .route("/admin/categories", post(handle_admin_create_category))
        .route("/admin/settings", post(handle_admin_update_settings))
        .route("/images/vendor/{name}", get(handle_vendor_image))
        .route("/account", get(handle_account_page))
        .route("/logout", post(handle_logout_submit))
        .route("/health", get(handle_health))
        .route("/api/health", get(handle_health))
        .route("/api/hubs", get(handle_get_hubs))
        .route("/api/prices", get(handle_get_prices))
        .route("/api/districts", get(handle_get_districts))
        .route("/api/quote", post(handle_calculate_quote))
        .nest_service(
            "/assets",
            axum::Router::new()
                .fallback_service(ServeDir::new(assets_dir))
                .layer(SetResponseHeaderLayer::overriding(
                    axum::http::header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=86400"),
                )),
        )
        .with_state(state)
        .layer(middleware::from_fn_with_state(
            origin_state,
            enforce_same_origin,
        ))
        .layer(middleware::from_fn(security_headers))
        .layer(TraceLayer::new_for_http())
}

fn is_no_store_path(path: &str) -> bool {
    matches!(
        path,
        "/customer"
            | "/vendor"
            | "/rider"
            | "/admin"
            | "/account"
            | "/login"
            | "/register"
            | "/forgot-password"
            | "/reset-password"
    ) || path.starts_with("/customer/")
        || path.starts_with("/vendor/")
        || path.starts_with("/rider/")
        || path.starts_with("/admin/")
}

async fn security_headers(request: Request, next: Next) -> Response {
    let no_store = is_no_store_path(request.uri().path());
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        axum::http::header::X_FRAME_OPTIONS,
        HeaderValue::from_static("DENY"),
    );
    headers.insert(
        axum::http::header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if no_store {
        headers.insert(
            axum::http::header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        );
    }
    response
}

async fn enforce_same_origin(
    State(state): State<LandingState>,
    request: Request,
    next: Next,
) -> Response {
    if matches!(
        *request.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    ) {
        let origin = request
            .headers()
            .get(ORIGIN)
            .and_then(|value| value.to_str().ok());
        if origin != Some(state.app_origin.as_str()) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }

    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|peer| peer.0);
    let visitor_ip = match request_visitor_ip(&state, peer, request.headers()) {
        Ok(ip) => ip,
        Err(status) => return status.into_response(),
    };

    match visitor_ip {
        Some(ip) => VISITOR_IP.scope(ip, next.run(request)).await,
        None => next.run(request).await,
    }
}

async fn handle_index(Query(q): Query<PageQuery>) -> impl IntoResponse {
    let mut active_preset = q.preset.as_deref().unwrap_or("seafood");
    let mut lines = data::parse_basket(q.basket.as_deref(), q.preset.as_deref());

    if let Some(action) = q.action.as_deref()
        && let Some(next_preset) = data::apply_basket_action(&mut lines, action)
    {
        active_preset = next_preset;
    }

    let quote = data::compute_quote(q.district.as_deref(), active_preset, &lines);
    Html(templates::render_landing_page(&quote))
}

async fn handle_login_page(Query(q): Query<LoginQuery>) -> impl IntoResponse {
    let mut state = AuthFormState::default();
    if let Some(err) = q.oauth_error
        && !err.trim().is_empty()
    {
        state.status_message = Some(err);
        state.status_is_error = true;
    } else if q.registered.as_deref() == Some("pending") {
        state.status_message = Some(
            "Your vendor/rider application was received and is awaiting admin approval.".into(),
        );
    } else if q.registered.as_deref() == Some("active") {
        state.status_message = Some("Account created. Sign in below to continue.".into());
    } else if q.reset.as_deref() == Some("done") {
        state.status_message = Some("Password updated. Sign in with your new password.".into());
    }
    Html(render_login_page(&state))
}

async fn handle_login_submit(
    State(s): State<LandingState>,
    Form(form): Form<LoginForm>,
) -> Response {
    let email = form.email.trim().to_string();
    let mut errors = BTreeMap::new();
    if !email.contains('@') || email.len() < 5 {
        errors.insert("email", "Enter a valid email address with an @.".into());
    }
    if form.password.is_empty() {
        errors.insert("password", "Enter your password.".into());
    }

    if !errors.is_empty() {
        let count = errors.len();
        let state = AuthFormState {
            email,
            status_message: Some(format!("Please fix {count} highlighted field(s).")),
            status_is_error: true,
            field_errors: errors,
            ..Default::default()
        };
        return (StatusCode::BAD_REQUEST, Html(render_login_page(&state))).into_response();
    }

    let resp = s
        .client
        .post(format!("{}/api/auth/login", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&LoginApiPayload {
            email: &email,
            password: &form.password,
        })
        .send()
        .await;

    match resp {
        Ok(api_res) if api_res.status().is_success() => {
            let mut out = HeaderMap::new();
            forward_auth_cookies(api_res.headers(), &mut out);
            let cookie_hdr = cookie_header_from_set_cookies(&out);
            let destination = match fetch_session(&s, &cookie_hdr).await {
                Ok(Some(session)) if session.admin_access => "/admin",
                Ok(Some(session)) if session.account.role == Role::Customer.as_str() => "/customer",
                Ok(Some(session))
                    if session.account.role == Role::Vendor.as_str()
                        && session.account.status == "active" =>
                {
                    "/vendor"
                }
                Ok(Some(session))
                    if session.account.role == Role::Rider.as_str()
                        && session.account.status == "active" =>
                {
                    "/rider"
                }
                _ => "/account",
            };
            out.insert(LOCATION, HeaderValue::from_static(destination));
            (StatusCode::SEE_OTHER, out).into_response()
        }
        Ok(api_res) => {
            let status = api_res.status();
            let err_msg = extract_api_error(api_res)
                .await
                .unwrap_or_else(|| "Invalid email or password.".into());
            let state = AuthFormState {
                email,
                status_message: Some(err_msg),
                status_is_error: true,
                ..Default::default()
            };
            (status, Html(render_login_page(&state))).into_response()
        }
        Err(_) => {
            let state = AuthFormState {
                email,
                status_message: Some(
                    "Authentication API is currently offline. Start suki-backend on port 8080 and try again.".into(),
                ),
                status_is_error: true,
                ..Default::default()
            };
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Html(render_login_page(&state)),
            )
                .into_response()
        }
    }
}

async fn handle_register_page() -> Html<String> {
    Html(render_register_page(&AuthFormState::default()))
}

async fn handle_register_submit(
    State(s): State<LandingState>,
    Form(form): Form<RegisterForm>,
) -> Response {
    let name = form.name.trim().to_string();
    let email = form.email.trim().to_string();
    let phone = form.phone.trim().to_string();
    let role = form.role.trim().to_string();
    let shop_name = form.shop_name.unwrap_or_default().trim().to_string();

    let mut errors = BTreeMap::new();
    if name.len() < 2 {
        errors.insert(
            "name",
            "Enter your full name (at least 2 characters).".into(),
        );
    }
    if !email.contains('@') || email.len() < 5 {
        errors.insert("email", "Enter a valid email address with an @.".into());
    }
    if phone.len() < 7 {
        errors.insert(
            "phone",
            "Enter a valid mobile number (at least 7 digits).".into(),
        );
    }
    if !matches!(role.as_str(), "customer" | "vendor" | "courier") {
        errors.insert("role", "Select Customer, Vendor, or Delivery Rider.".into());
    }
    if role == "vendor" && shop_name.len() < 2 {
        errors.insert(
            "shop_name",
            "Enter your Bankerohan stall or shop name.".into(),
        );
    }
    if !(PASSWORD_MIN_BYTES..=PASSWORD_MAX_BYTES).contains(&form.password.len()) {
        errors.insert(
            "password",
            "Password must be between 12 and 128 characters.".into(),
        );
    }

    if !errors.is_empty() {
        let count = errors.len();
        let state = AuthFormState {
            name,
            email,
            phone,
            role,
            shop_name,
            status_message: Some(format!("Please fix {count} highlighted field(s).")),
            status_is_error: true,
            field_errors: errors,
            ..Default::default()
        };
        return (StatusCode::BAD_REQUEST, Html(render_register_page(&state))).into_response();
    }

    let reg_res = s
        .client
        .post(format!("{}/api/auth/register", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&RegisterApiPayload {
            name: &name,
            email: &email,
            phone: &phone,
            password: &form.password,
            role: &role,
            shop_name: (!shop_name.is_empty()).then_some(shop_name.as_str()),
        })
        .send()
        .await;

    match reg_res {
        Ok(api_res) if api_res.status().is_success() => {
            let parsed = api_res
                .json::<suki_shared::auth::RegistrationResult>()
                .await
                .ok();
            if parsed.as_ref().is_some_and(|r| {
                r.status == suki_shared::auth::AccountStatus::PendingApproval.as_str()
            }) {
                return Redirect::to("/login?registered=pending").into_response();
            }
            if let Ok(login_res) = s
                .client
                .post(format!("{}/api/auth/login", s.api_base))
                .header("x-suki-request", "1")
                .header("origin", &s.app_origin)
                .json(&LoginApiPayload {
                    email: &email,
                    password: &form.password,
                })
                .send()
                .await
                && login_res.status().is_success()
            {
                let mut out = HeaderMap::new();
                forward_auth_cookies(login_res.headers(), &mut out);
                let destination = if role == Role::Customer.as_str() {
                    "/customer"
                } else {
                    "/account"
                };
                out.insert(LOCATION, HeaderValue::from_static(destination));
                return (StatusCode::SEE_OTHER, out).into_response();
            }
            Redirect::to("/login?registered=active").into_response()
        }
        Ok(api_res) => {
            let status = api_res.status();
            let err_msg = extract_api_error(api_res)
                .await
                .unwrap_or_else(|| "Unable to create account with these details.".into());
            let state = AuthFormState {
                name,
                email,
                phone,
                role,
                shop_name,
                status_message: Some(err_msg),
                status_is_error: true,
                ..Default::default()
            };
            (status, Html(render_register_page(&state))).into_response()
        }
        Err(_) => {
            let state = AuthFormState {
                name,
                email,
                phone,
                role,
                shop_name,
                status_message: Some(
                    "Registration API is currently offline. Start suki-backend on port 8080 and try again.".into(),
                ),
                status_is_error: true,
                ..Default::default()
            };
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Html(render_register_page(&state)),
            )
                .into_response()
        }
    }
}

async fn handle_forgot_page() -> Html<String> {
    Html(render_forgot_password_page(&AuthFormState::default()))
}

async fn handle_forgot_submit(
    State(s): State<LandingState>,
    Form(form): Form<ForgotForm>,
) -> Response {
    let email = form.email.trim().to_string();
    let mut errors = BTreeMap::new();
    if !email.contains('@') || email.len() < 5 {
        errors.insert("email", "Enter a valid email address with an @.".into());
    }
    if !errors.is_empty() {
        let state = AuthFormState {
            email,
            status_message: Some("Enter a valid email address.".into()),
            status_is_error: true,
            field_errors: errors,
            ..Default::default()
        };
        return (
            StatusCode::BAD_REQUEST,
            Html(render_forgot_password_page(&state)),
        )
            .into_response();
    }

    let api_res = s
        .client
        .post(format!("{}/api/auth/forgot-password", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&ForgotPasswordRequest {
            email: email.clone(),
        })
        .send()
        .await;

    match api_res {
        Ok(res) if res.status().is_success() => {
            let state = AuthFormState {
                email,
                status_message: Some(
                    "If that email matches an active Suki account, a 30-minute reset link has been sent.".into(),
                ),
                status_is_error: false,
                ..Default::default()
            };
            Html(render_forgot_password_page(&state)).into_response()
        }
        Ok(res) => {
            let status = res.status();
            let err_msg = extract_api_error(res)
                .await
                .unwrap_or_else(|| "Unable to request password reset right now.".into());
            let state = AuthFormState {
                email,
                status_message: Some(err_msg),
                status_is_error: true,
                ..Default::default()
            };
            (status, Html(render_forgot_password_page(&state))).into_response()
        }
        Err(_) => {
            let state = AuthFormState {
                email,
                status_message: Some(
                    "Recovery service is currently offline. Start suki-backend on port 8080 and try again.".into(),
                ),
                status_is_error: true,
                ..Default::default()
            };
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Html(render_forgot_password_page(&state)),
            )
                .into_response()
        }
    }
}

async fn handle_reset_page(Query(q): Query<ResetQuery>) -> impl IntoResponse {
    let token = q.token.unwrap_or_default();
    let mut state = AuthFormState {
        token: token.clone(),
        ..Default::default()
    };
    if token.trim().is_empty() {
        state.status_message = Some(
            "Missing reset token. Open the link from your reset email or request a new one.".into(),
        );
        state.status_is_error = true;
    }
    Html(render_reset_password_page(&state))
}

async fn handle_reset_submit(
    State(s): State<LandingState>,
    Form(form): Form<ResetForm>,
) -> Response {
    let token = form.token.trim().to_string();
    let mut errors = BTreeMap::new();
    if !(PASSWORD_MIN_BYTES..=PASSWORD_MAX_BYTES).contains(&form.password.len()) {
        errors.insert(
            "password",
            "Password must be between 12 and 128 characters.".into(),
        );
    }
    if form.confirm_password != form.password {
        errors.insert("confirm_password", "Passwords do not match.".into());
    }

    if !errors.is_empty() {
        let count = errors.len();
        let state = AuthFormState {
            token,
            status_message: Some(format!("Please fix {count} highlighted field(s).")),
            status_is_error: true,
            field_errors: errors,
            ..Default::default()
        };
        return (
            StatusCode::BAD_REQUEST,
            Html(render_reset_password_page(&state)),
        )
            .into_response();
    }

    let api_res = s
        .client
        .post(format!("{}/api/auth/reset-password", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&ResetApiPayload {
            token: &token,
            password: &form.password,
        })
        .send()
        .await;

    match api_res {
        Ok(res) if res.status().is_success() => Redirect::to("/login?reset=done").into_response(),
        Ok(res) => {
            let status = res.status();
            let err_msg = extract_api_error(res)
                .await
                .unwrap_or_else(|| "Reset link is invalid or has expired.".into());
            let state = AuthFormState {
                token,
                status_message: Some(err_msg),
                status_is_error: true,
                ..Default::default()
            };
            (status, Html(render_reset_password_page(&state))).into_response()
        }
        Err(_) => {
            let state = AuthFormState {
                token,
                status_message: Some(
                    "Password reset service is currently offline. Start suki-backend on port 8080 and try again.".into(),
                ),
                status_is_error: true,
                ..Default::default()
            };
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Html(render_reset_password_page(&state)),
            )
                .into_response()
        }
    }
}

async fn handle_google_redirect(State(s): State<LandingState>) -> Response {
    match s
        .client
        .get(format!("{}/api/auth/google", s.api_base))
        .send()
        .await
    {
        Ok(response) => forward_oauth_redirect(response),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

async fn handle_google_callback(
    State(s): State<LandingState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let path_and_query = uri
        .path_and_query()
        .map(|value| value.as_str())
        .unwrap_or("/api/auth/google/callback");
    let mut request = s.client.get(format!("{}{}", s.api_base, path_and_query));
    if let Some(cookie) = headers.get(COOKIE) {
        request = request.header(COOKIE, cookie);
    }

    match request.send().await {
        Ok(response) => forward_oauth_redirect(response),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

fn forward_oauth_redirect(response: reqwest::Response) -> Response {
    let status = response.status();
    if !status.is_redirection() {
        return StatusCode::BAD_GATEWAY.into_response();
    }

    let mut headers = HeaderMap::new();
    let Some(location) = response.headers().get(LOCATION) else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    headers.insert(LOCATION, location.clone());
    for cookie in response.headers().get_all(SET_COOKIE) {
        if let Ok(raw) = cookie.to_str()
            && let Ok(value) = HeaderValue::from_str(&rewrite_auth_set_cookie(raw))
        {
            headers.append(SET_COOKIE, value);
        }
    }

    (status, headers).into_response()
}

fn request_cookies(headers: &HeaderMap) -> &str {
    headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

fn cookie_value<'a>(cookie_hdr: &'a str, name: &str) -> Option<&'a str> {
    cookie_hdr.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        (k.trim() == name).then_some(v.trim())
    })
}

fn rewrite_auth_set_cookie(raw: &str) -> String {
    // Allow ssr landing routes (/customer, /account) to receive suki_refresh for silent token refresh.
    if raw.starts_with(&format!("{REFRESH_COOKIE}=")) {
        raw.replacen("; Path=/api/auth;", "; Path=/;", 1)
    } else {
        raw.to_string()
    }
}

fn forward_auth_cookies(api_headers: &reqwest::header::HeaderMap, out: &mut HeaderMap) {
    for val in api_headers.get_all(SET_COOKIE) {
        if let Ok(raw) = val.to_str()
            && let Ok(hv) = HeaderValue::from_str(&rewrite_auth_set_cookie(raw))
        {
            out.append(SET_COOKIE, hv);
        }
    }
}

fn cookie_header_from_set_cookies(headers: &HeaderMap) -> String {
    headers
        .get_all(SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|raw| raw.split(';').next().map(str::trim))
        .filter(|pair| !pair.is_empty())
        .collect::<Vec<_>>()
        .join("; ")
}

fn merge_cookie_header(existing: &str, refreshed: &[HeaderValue]) -> String {
    let mut pairs: BTreeMap<String, String> = BTreeMap::new();
    for part in existing.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        if let Some((k, v)) = part.split_once('=') {
            pairs.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    for hv in refreshed {
        if let Ok(raw) = hv.to_str()
            && let Some(pair) = raw.split(';').next()
            && let Some((k, v)) = pair.trim().split_once('=')
        {
            pairs.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    pairs
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

async fn fetch_session(s: &LandingState, cookie_hdr: &str) -> Result<Option<SessionAccount>, ()> {
    let Some(token) = cookie_value(cookie_hdr, SESSION_COOKIE).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    {
        let cache = s.session_cache.read().await;
        if let Some(entry) = cache.get(token)
            && entry.cached_at.elapsed().as_secs() < SESSION_CACHE_TTL_SECS
        {
            return Ok(Some(entry.session.clone()));
        }
    }
    let res = s
        .client
        .get(format!("{}/api/auth/me", s.api_base))
        .header("cookie", cookie_hdr)
        .send()
        .await
        .map_err(|_| ())?;
    if res.status() == reqwest::StatusCode::UNAUTHORIZED {
        let mut cache = s.session_cache.write().await;
        cache.remove(token);
        return Err(());
    }
    if !res.status().is_success() {
        return Ok(None);
    }
    let Ok(session) = res.json::<SessionAccount>().await else {
        return Ok(None);
    };
    let mut cache = s.session_cache.write().await;
    if cache.len() >= SESSION_CACHE_MAX_ENTRIES {
        cache.clear();
    }
    cache.insert(
        token.to_string(),
        CachedSession {
            session: session.clone(),
            cached_at: Instant::now(),
        },
    );
    Ok(Some(session))
}

async fn evict_session(s: &LandingState, cookie_hdr: &str) {
    if let Some(token) = cookie_value(cookie_hdr, SESSION_COOKIE) {
        let mut cache = s.session_cache.write().await;
        cache.remove(token);
    }
}

async fn authenticate_or_refresh(
    s: &LandingState,
    headers: &HeaderMap,
) -> Option<(SessionAccount, String, Vec<HeaderValue>)> {
    let cookie_hdr = request_cookies(headers);
    if cookie_hdr.is_empty() {
        return None;
    }
    if let Ok(Some(session)) = fetch_session(s, cookie_hdr).await {
        return Some((session, cookie_hdr.to_string(), Vec::new()));
    }

    cookie_value(cookie_hdr, REFRESH_COOKIE).filter(|t| !t.is_empty())?;

    let refresh_res = s
        .client
        .post(format!("{}/api/auth/refresh", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .header("cookie", cookie_hdr)
        .send()
        .await
        .ok()?;
    if !refresh_res.status().is_success() {
        return None;
    }

    let mut refreshed_headers = HeaderMap::new();
    forward_auth_cookies(refresh_res.headers(), &mut refreshed_headers);
    let refreshed_vec: Vec<HeaderValue> = refreshed_headers
        .get_all(SET_COOKIE)
        .iter()
        .cloned()
        .collect();
    let effective_cookies = merge_cookie_header(cookie_hdr, &refreshed_vec);
    let session = fetch_session(s, &effective_cookies).await.ok().flatten()?;
    Some((session, effective_cookies, refreshed_vec))
}

fn append_set_cookies(headers: &mut HeaderMap, cookies: &[HeaderValue]) {
    for hv in cookies {
        headers.append(SET_COOKIE, hv.clone());
    }
}

fn is_valid_basket_key(key: &str) -> bool {
    if let Ok(pid) = key.parse::<i64>() {
        return pid > 0;
    }
    data::get_price_index().iter().any(|item| item.slug == key)
}

fn parse_basket_cookie(cookie_hdr: &str) -> Vec<(String, i64)> {
    let raw = cookie_hdr
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .find_map(|(k, v)| (k.trim() == BASKET_COOKIE).then_some(v.trim()))
        .unwrap_or("");
    let mut items: Vec<(String, i64)> = Vec::new();
    for entry in raw.split(',').filter(|s| !s.is_empty()).take(100) {
        if let Some((key_str, qty_str)) = entry.split_once(':') {
            let key = key_str.trim();
            if is_valid_basket_key(key)
                && let Ok(qty) = qty_str.trim().parse::<i64>()
                && (500..=100_000).contains(&qty)
                && !items.iter().any(|(existing, _)| existing == key)
            {
                items.push((key.to_string(), qty));
            }
        }
    }
    items
}

fn basket_cookie_header(items: &[(String, i64)], secure: bool) -> HeaderValue {
    let secure_attr = if secure { "; Secure" } else { "" };
    if items.is_empty() {
        return HeaderValue::from_str(&format!(
            "suki_web_basket=; Path=/customer; HttpOnly; SameSite=Lax; Max-Age=0{secure_attr}"
        ))
        .unwrap_or_else(|_| {
            HeaderValue::from_static(
                "suki_web_basket=; Path=/customer; HttpOnly; SameSite=Lax; Max-Age=0",
            )
        });
    }
    let encoded = items
        .iter()
        .map(|(key, qty)| format!("{key}:{qty}"))
        .collect::<Vec<_>>()
        .join(",");
    HeaderValue::from_str(&format!(
        "{BASKET_COOKIE}={encoded}; Path=/customer; HttpOnly; SameSite=Lax; Max-Age=86400{secure_attr}"
    ))
    .unwrap_or_else(|_| {
        HeaderValue::from_static(
            "suki_web_basket=; Path=/customer; HttpOnly; SameSite=Lax; Max-Age=0",
        )
    })
}

fn customer_redirect(location: &str) -> Response {
    let mut headers = HeaderMap::new();
    if let Ok(hv) = HeaderValue::from_str(location) {
        headers.insert(LOCATION, hv);
    } else {
        headers.insert(LOCATION, HeaderValue::from_static("/customer"));
    }
    (StatusCode::SEE_OTHER, headers).into_response()
}

fn encode_url_param(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                use std::fmt::Write;
                let _ = write!(out, "%{:02X}", b);
            }
        }
    }
    out
}

async fn handle_customer_page(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Query(q): Query<CustomerQuery>,
) -> Response {
    let Some((session, mut cookie_hdr, mut refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    if !can_access_dashboard(&session, Role::Customer.as_str()) {
        return Redirect::to("/account").into_response();
    }

    let products_fut = async {
        match s
            .client
            .get(format!("{}/api/products", s.api_base))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Product>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let addresses_res = s
        .client
        .get(format!("{}/api/addresses", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await;
    let addresses_unauthorized = addresses_res
        .as_ref()
        .is_ok_and(|r| r.status() == reqwest::StatusCode::UNAUTHORIZED);

    if addresses_unauthorized {
        evict_session(&s, &cookie_hdr).await;
        let mut retry_headers = headers.clone();
        if let Ok(hv) = HeaderValue::from_str(&cookie_hdr) {
            retry_headers.insert(COOKIE, hv);
        }
        let Some((_, next_cookies, next_set)) = authenticate_or_refresh(&s, &retry_headers).await
        else {
            return Redirect::to("/login").into_response();
        };
        cookie_hdr = next_cookies;
        refreshed_cookies.extend(next_set);
    }

    let addresses_fut = async {
        if !addresses_unauthorized
            && let Ok(r) = addresses_res
            && r.status().is_success()
        {
            return r.json::<Vec<Address>>().await.unwrap_or_default();
        }
        match s
            .client
            .get(format!("{}/api/addresses", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Address>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let orders_fut = async {
        match s
            .client
            .get(format!("{}/api/orders", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Order>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };

    let (products, addresses, orders) = tokio::join!(products_fut, addresses_fut, orders_fut);
    let selected_id = q
        .order
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .or_else(|| orders.first().map(|o| o.id.as_str()));
    let (selected_order, order_messages) = if let Some(oid) = selected_id {
        let detail_fut = async {
            match s
                .client
                .get(format!("{}/api/orders/{oid}", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r.json::<OrderDetail>().await.ok(),
                _ => None,
            }
        };
        let msgs_fut = async {
            match s
                .client
                .get(format!("{}/api/orders/{oid}/messages", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    r.json::<Vec<ChatMessage>>().await.unwrap_or_default()
                }
                _ => Vec::new(),
            }
        };
        tokio::join!(detail_fut, msgs_fut)
    } else {
        (None, Vec::new())
    };

    let basket = parse_basket_cookie(&cookie_hdr);
    let search = q.q.unwrap_or_default();
    let category = q.cat.unwrap_or_default();
    let selected_area = q.area.unwrap_or_default();
    let (notice, is_error) = match (q.err.as_deref(), q.msg.as_deref()) {
        (Some(err), _) if !err.is_empty() => (Some(err), true),
        (_, Some(msg)) if !msg.is_empty() => (Some(msg), false),
        _ => (None, false),
    };

    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    let map_pin = match (q.map_lat, q.map_lng) {
        (Some(lat), Some(lng)) if lat.is_finite() && lng.is_finite() => {
            Some((lat, lng, q.map_z.unwrap_or(14).clamp(11, 17)))
        }
        _ => None,
    };

    (
        out,
        Html(render_customer_portal(&CustomerPortalView {
            session: &session,
            products: &products,
            addresses: &addresses,
            orders: &orders,
            selected_order: selected_order.as_ref(),
            messages: &order_messages,
            basket: &basket,
            search: &search,
            category: &category,
            selected_area: &selected_area,
            map_pin,
            notice,
            is_error,
        })),
    )
        .into_response()
}

#[derive(Debug, Deserialize, Default)]
struct ProductPageQuery {
    photo: Option<usize>,
}

async fn handle_customer_product(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(pid): Path<i64>,
    Query(q): Query<ProductPageQuery>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    if session.account.role != Role::Customer.as_str() {
        return Redirect::to("/account").into_response();
    }
    let products: Vec<Product> = match s
        .client
        .get(format!("{}/api/products", s.api_base))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };
    let Some(product) = products.iter().find(|p| p.id == pid) else {
        return Redirect::to("/customer#market").into_response();
    };
    let photos: Vec<ProductPhoto> = match s
        .client
        .get(format!("{}/api/products/{pid}/photos", s.api_base))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };
    let order_count = match s
        .client
        .get(format!("{}/api/orders", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            r.json::<Vec<Order>>().await.map(|o| o.len()).unwrap_or(0)
        }
        _ => 0,
    };
    let basket = parse_basket_cookie(&cookie_hdr);
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    let html = render_customer_product_page(&ProductPageView {
        session: &session,
        product,
        photos: &photos,
        selected: q.photo.unwrap_or(0),
        basket_count: basket.len(),
        order_count,
        now: now_secs(),
    });
    (out, Html(html)).into_response()
}

async fn handle_customer_basket(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<BasketForm>,
) -> Response {
    let Some((_, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };

    let mut items = parse_basket_cookie(&cookie_hdr);
    let target_key = form
        .key
        .as_deref()
        .map(str::trim)
        .filter(|k| is_valid_basket_key(k));

    match form.op.as_str() {
        "clear" => items.clear(),
        "add" | "inc" => {
            if let Some(key) = target_key {
                if let Some((_, qty)) = items.iter_mut().find(|(existing, _)| existing == key) {
                    *qty = (*qty + 1000).min(100_000);
                } else if items.len() < 100 {
                    items.push((key.to_string(), 1000));
                }
            }
        }
        "dec" => {
            if let Some(key) = target_key
                && let Some(pos) = items.iter().position(|(existing, _)| existing == key)
            {
                let next = items[pos].1 - 1000;
                if next < 500 {
                    items.remove(pos);
                } else {
                    items[pos].1 = next;
                }
            }
        }
        "remove" => {
            if let Some(key) = target_key {
                items.retain(|(existing, _)| existing != key);
            }
        }
        _ => {}
    }

    let anchor = if form.op == "add" { "market" } else { "basket" };
    let mut loc = String::from("/customer");
    let mut sep = '?';
    if let Some(q) = form.q.as_deref().filter(|v| !v.is_empty()) {
        loc.push_str(&format!("{sep}q={}", encode_url_param(q)));
        sep = '&';
    }
    if let Some(cat) = form.cat.as_deref().filter(|v| !v.is_empty()) {
        loc.push_str(&format!("{sep}cat={}", encode_url_param(cat)));
        sep = '&';
    }
    if let Some(area) = form.area.as_deref().filter(|v| !v.is_empty()) {
        loc.push_str(&format!("{sep}area={}", encode_url_param(area)));
    }
    loc.push('#');
    loc.push_str(anchor);

    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    out.insert(
        SET_COOKIE,
        basket_cookie_header(&items, s.app_origin.starts_with("https://")),
    );
    if let Ok(hv) = HeaderValue::from_str(&loc) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/customer"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

async fn handle_customer_add_address(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<CustomerAddressForm>,
) -> Response {
    let Some((_, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };

    let (_, _, preset_lat, preset_lng) = davao_barangay_presets()
        .iter()
        .find(|&&(slug, _, _, _)| slug == form.area.trim())
        .copied()
        .unwrap_or(davao_barangay_presets()[0]);

    let (lat, lng) = match (form.lat, form.lng) {
        (Some(lat), Some(lng)) if lat.is_finite() && lng.is_finite() => (lat, lng),
        _ => (preset_lat, preset_lng),
    };

    let res = s
        .client
        .post(format!("{}/api/addresses", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&AddressInput {
            label: form.label.trim().to_string(),
            address: form.address.trim().to_string(),
            lat,
            lng,
        })
        .send()
        .await;

    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    let dest = match res {
        Ok(r) if r.status().is_success() => {
            "/customer?msg=Delivery+address+saved.#basket".to_string()
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Could not save delivery address.".into());
            format!("/customer?err={}#basket", encode_url_param(&err))
        }
        Err(_) => "/customer?err=Backend+API+offline.#basket".to_string(),
    };
    if let Ok(hv) = HeaderValue::from_str(&dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/customer#basket"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

async fn handle_customer_checkout(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<CustomerCheckoutForm>,
) -> Response {
    let Some((_, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };

    let basket = parse_basket_cookie(&cookie_hdr);
    if basket.is_empty() {
        return customer_redirect("/customer?err=Your+basket+is+empty.#basket");
    }

    let products = match s
        .client
        .get(format!("{}/api/products", s.api_base))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json::<Vec<Product>>().await.unwrap_or_default(),
        _ => Vec::new(),
    };
    let addresses = match s
        .client
        .get(format!("{}/api/addresses", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r.json::<Vec<Address>>().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let Some(address) = addresses.into_iter().find(|a| a.id == form.address_id) else {
        return customer_redirect("/customer?err=Select+a+saved+delivery+address.#basket");
    };

    let mut checkout_items = Vec::new();
    let mut total_mg: i64 = 0;
    for (key, qty_milli) in basket {
        if let Ok(pid) = key.parse::<i64>()
            && let Some(p) = products
                .iter()
                .find(|item| item.id == pid && item.available)
        {
            if let Some(mg) = line_weight_milligrams(p.weight_grams, qty_milli) {
                total_mg = total_mg.saturating_add(mg);
            }
            checkout_items.push(CheckoutItem {
                product_id: p.id,
                quantity_milli: qty_milli,
                expected_price_centavos: p.price_centavos,
            });
        }
    }
    if checkout_items.is_empty() {
        return customer_redirect("/customer?err=Selected+items+are+unavailable.#basket");
    }

    let weight_grams = grams_rounded_up(total_mg).unwrap_or(1).max(1);
    let quote_res = s
        .client
        .post(format!("{}/api/quotes/delivery", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&WeightedDestination {
            address: address.address.clone(),
            lat: address.lat,
            lng: address.lng,
            weight_grams,
        })
        .send()
        .await;

    let quote = match quote_res {
        Ok(r) if r.status().is_success() => match r.json::<DeliveryQuote>().await {
            Ok(q) => q,
            Err(_) => {
                return customer_redirect("/customer?err=Invalid+delivery+quote+response.#basket");
            }
        },
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Unable to calculate delivery quote.".into());
            return customer_redirect(&format!("/customer?err={}#basket", encode_url_param(&err)));
        }
        Err(_) => return customer_redirect("/customer?err=Backend+API+offline.#basket"),
    };

    let payment_method = match form.payment_method.as_deref() {
        Some("gcash") => PaymentMethod::Gcash,
        _ => PaymentMethod::CashOnDelivery,
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = IDEMPOTENCY_SEQ.fetch_add(1, Ordering::Relaxed);
    let idempotency_key = format!("web-{nanos}-{seq}");

    let order_res = s
        .client
        .post(format!("{}/api/orders/checkout", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&Checkout {
            quote_id: quote.id,
            idempotency_key,
            items: checkout_items,
            payment_method,
        })
        .send()
        .await;

    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    match order_res {
        Ok(r) if r.status().is_success() => {
            let order_id = r
                .json::<CheckoutResult>()
                .await
                .map(|c| c.id)
                .unwrap_or_default();
            out.insert(
                SET_COOKIE,
                basket_cookie_header(&[], s.app_origin.starts_with("https://")),
            );
            let loc = format!(
                "/customer?order={}&msg=Order+placed.#orders",
                encode_url_param(&order_id)
            );
            if let Ok(hv) = HeaderValue::from_str(&loc) {
                out.insert(LOCATION, hv);
            } else {
                out.insert(LOCATION, HeaderValue::from_static("/customer#orders"));
            }
            (StatusCode::SEE_OTHER, out).into_response()
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Checkout failed.".into());
            customer_redirect(&format!("/customer?err={}#basket", encode_url_param(&err)))
        }
        Err(_) => customer_redirect("/customer?err=Backend+API+offline.#basket"),
    }
}

async fn handle_customer_submit_payment(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<CustomerPaymentForm>,
) -> Response {
    let Some((_, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };

    let res = s
        .client
        .post(format!("{}/api/orders/{order_id}/payments", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(&Evidence {
            reference: form.reference.trim().to_string(),
            amount_centavos: form.amount_centavos,
        })
        .send()
        .await;

    let enc_id = encode_url_param(&order_id);
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    let dest = match res {
        Ok(r) if r.status().is_success() => {
            format!("/customer?order={enc_id}&msg=GCash+reference+submitted.#orders")
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Could not submit payment reference.".into());
            format!(
                "/customer?order={enc_id}&err={}#orders",
                encode_url_param(&err)
            )
        }
        Err(_) => format!("/customer?order={enc_id}&err=Backend+API+offline.#orders"),
    };
    if let Ok(hv) = HeaderValue::from_str(&dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/customer#orders"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

#[derive(Deserialize)]
pub struct CustomerMessageForm {
    pub body: String,
}

async fn handle_customer_message(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<CustomerMessageForm>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Customer.as_str() {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let enc_id = encode_url_param(&order_id);
    let body = form.body.trim().to_string();
    let dest = if body.is_empty() {
        format!("/customer?order={enc_id}&err=Enter+a+message+first.#order-chat")
    } else {
        let res = s
            .client
            .post(format!("{}/api/orders/{order_id}/messages", s.api_base))
            .header("cookie", &cookie_hdr)
            .header("x-suki-request", "1")
            .header("origin", &s.app_origin)
            .json(&MessageInput { content: body })
            .send()
            .await;
        match res {
            Ok(r) if r.status().is_success() => {
                format!("/customer?order={enc_id}&msg=Message+sent.#order-chat")
            }
            Ok(r) => {
                let err = extract_api_error(r)
                    .await
                    .unwrap_or_else(|| "Could not send message.".into());
                format!(
                    "/customer?order={enc_id}&err={}#order-chat",
                    encode_url_param(&err)
                )
            }
            Err(_) => format!("/customer?order={enc_id}&err=Backend+API+offline.#order-chat"),
        }
    };
    if let Ok(hv) = HeaderValue::from_str(&dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/customer#order-chat"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

fn rider_redirect_dest(filter: &str, order_id: &str, key: &str, msg: &str) -> String {
    format!(
        "/rider?filter={}&order={}&{key}={}#workspace",
        encode_url_param(filter),
        encode_url_param(order_id),
        encode_url_param(msg),
    )
}

async fn handle_rider_page(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Query(q): Query<RiderQuery>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if !can_access_dashboard(&session, Role::Rider.as_str()) {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let filter = q
        .filter
        .as_deref()
        .filter(|f| matches!(*f, "active" | "delivery" | "done" | "all"))
        .unwrap_or("active");

    let orders: Vec<Order> = match s
        .client
        .get(format!("{}/api/orders", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let reputation: Option<Reputation> = match s
        .client
        .get(format!(
            "{}/api/reviews/reputation/rider/{}",
            s.api_base, session.account.id
        ))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.ok(),
        _ => None,
    };

    let target_order_id = q
        .order
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .or_else(|| orders.first().map(|o| o.id.as_str()));

    let (selected_order, messages, rider_location) = if let Some(oid) = target_order_id {
        let detail = match s
            .client
            .get(format!("{}/api/orders/{oid}", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => res.json::<OrderDetail>().await.ok(),
            _ => None,
        };
        let msgs = match s
            .client
            .get(format!("{}/api/orders/{oid}/messages", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => {
                res.json::<Vec<ChatMessage>>().await.unwrap_or_default()
            }
            _ => Vec::new(),
        };
        let loc = if detail
            .as_ref()
            .is_some_and(|d| d.order.status == "out_for_delivery")
        {
            match s
                .client
                .get(format!("{}/api/orders/{oid}/location", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(res) if res.status().is_success() => res.json::<LocationSnapshot>().await.ok(),
                _ => None,
            }
        } else {
            None
        };
        (detail, msgs, loc)
    } else {
        (None, Vec::new(), None)
    };

    let (notice, is_error) = if let Some(err) = q.err.as_deref().filter(|m| !m.is_empty()) {
        (Some(err), true)
    } else if let Some(msg) = q.msg.as_deref().filter(|m| !m.is_empty()) {
        (Some(msg), false)
    } else {
        (None, false)
    };

    let html = render_rider_portal(&RiderPortalView {
        session: &session,
        orders: &orders,
        selected_order: selected_order.as_ref(),
        messages: &messages,
        rider_location: rider_location.as_ref(),
        reputation: reputation.as_ref(),
        filter,
        notice,
        is_error,
    });
    (out, Html(html)).into_response()
}

struct RiderProxyMessages<'a> {
    order_id: &'a str,
    filter: Option<&'a str>,
    ok_msg: &'a str,
    err_fallback: &'a str,
}

struct VendorProxyMessages<'a> {
    ok_msg: &'a str,
    err_fallback: &'a str,
    anchor: &'a str,
}

struct AdminProxyMessages<'a> {
    tab: &'a str,
    extra: &'a str,
    ok_msg: &'a str,
    err_fallback: &'a str,
}

async fn rider_api_proxy<T: Serialize>(
    s: &LandingState,
    headers: &HeaderMap,
    method: reqwest::Method,
    api_path: String,
    payload: &T,
    messages: &RiderProxyMessages<'_>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(s, headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Rider.as_str() {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let filter = messages.filter.unwrap_or("active");
    let res = s
        .client
        .request(method, format!("{}{api_path}", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(payload)
        .send()
        .await;

    let dest = match res {
        Ok(r) if r.status().is_success() => {
            rider_redirect_dest(filter, messages.order_id, "msg", messages.ok_msg)
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| messages.err_fallback.into());
            rider_redirect_dest(filter, messages.order_id, "err", &err)
        }
        Err(_) => rider_redirect_dest(filter, messages.order_id, "err", messages.err_fallback),
    };
    if let Ok(hv) = HeaderValue::from_str(&dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/rider"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

async fn handle_rider_status(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderStatusForm>,
) -> Response {
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::PATCH,
        format!("/api/orders/{order_id}/status"),
        &Status {
            status: form.status,
        },
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Delivery status updated.",
            err_fallback: "Could not update order status.",
        },
    )
    .await
}

async fn handle_rider_purchase(
    State(s): State<LandingState>,
    Path((order_id, item_id)): Path<(String, String)>,
    headers: HeaderMap,
    Form(form): Form<RiderPurchaseForm>,
) -> Response {
    let unavailable = form.unavailable.is_some();
    let payload = if unavailable {
        Purchase {
            actual_quantity_milli: 0,
            actual_unit_price_centavos: 0,
            unavailable: true,
        }
    } else {
        let qty = form
            .actual_quantity
            .as_deref()
            .and_then(parse_unit_to_milli)
            .or_else(|| form.actual_quantity_milli.filter(|q| *q >= 0));
        let price = form
            .actual_unit_price_pesos
            .as_deref()
            .and_then(parse_peso_to_centavos)
            .or_else(|| form.actual_unit_price_centavos.filter(|p| *p >= 0));
        let (Some(actual_quantity_milli), Some(actual_unit_price_centavos)) = (qty, price) else {
            let dest = rider_redirect_dest(
                form.filter.as_deref().unwrap_or("active"),
                &order_id,
                "err",
                "Enter a valid quantity (e.g. 1.5) and PHP unit price (e.g. 320.00).",
            );
            let mut out = HeaderMap::new();
            if let Ok(hv) = HeaderValue::from_str(&dest) {
                out.insert(LOCATION, hv);
            } else {
                out.insert(LOCATION, HeaderValue::from_static("/rider"));
            }
            return (StatusCode::SEE_OTHER, out).into_response();
        };
        Purchase {
            actual_quantity_milli,
            actual_unit_price_centavos,
            unavailable: false,
        }
    };
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        format!("/api/orders/{order_id}/items/{item_id}/purchase"),
        &payload,
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Item purchase recorded.",
            err_fallback: "Could not record item purchase.",
        },
    )
    .await
}

async fn handle_rider_reconcile(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderFilterForm>,
) -> Response {
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/orders/{order_id}/reconcile"),
        &serde_json::json!({}),
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Purchases reconciled.",
            err_fallback: "Could not reconcile purchases.",
        },
    )
    .await
}

async fn handle_rider_collect_cash(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderCashForm>,
) -> Response {
    let parsed_cash = form
        .amount_pesos
        .as_deref()
        .and_then(parse_peso_to_centavos)
        .or_else(|| form.amount_centavos.filter(|c| *c > 0));
    let Some(amount_centavos) = parsed_cash else {
        let dest = rider_redirect_dest(
            form.filter.as_deref().unwrap_or("active"),
            &order_id,
            "err",
            "Enter a valid PHP cash amount received (e.g. 405.00).",
        );
        let mut out = HeaderMap::new();
        if let Ok(hv) = HeaderValue::from_str(&dest) {
            out.insert(LOCATION, hv);
        } else {
            out.insert(LOCATION, HeaderValue::from_static("/rider"));
        }
        return (StatusCode::SEE_OTHER, out).into_response();
    };
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/orders/{order_id}/cash-collection"),
        &CashCollection { amount_centavos },
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "COD cash collection recorded.",
            err_fallback: "Could not record cash collection.",
        },
    )
    .await
}

async fn handle_rider_settle_vendor(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderSettlementForm>,
) -> Response {
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/orders/{order_id}/vendor-settlement"),
        &RefundReference {
            reference: form.reference.trim().to_string(),
        },
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Vendor settlement recorded.",
            err_fallback: "Could not record vendor settlement.",
        },
    )
    .await
}

async fn handle_rider_location_json(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Some((session, cookie_hdr, _)) = authenticate_or_refresh(&s, &headers).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if session.account.role != Role::Rider.as_str() {
        return StatusCode::FORBIDDEN.into_response();
    }
    match s
        .client
        .get(format!("{}/api/orders/{order_id}/location", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => match res.json::<LocationSnapshot>().await {
            Ok(LocationSnapshot::Report { position, .. }) => Json(position).into_response(),
            _ => StatusCode::NO_CONTENT.into_response(),
        },
        _ => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn handle_rider_location(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderLocationForm>,
) -> Response {
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        format!("/api/orders/{order_id}/location"),
        &Position {
            lat: form.lat,
            lng: form.lng,
            heading: None,
            speed: None,
            observed_at: None,
        },
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Rider location updated.",
            err_fallback: "Could not update rider location.",
        },
    )
    .await
}

async fn handle_rider_message(
    State(s): State<LandingState>,
    Path(order_id): Path<String>,
    headers: HeaderMap,
    Form(form): Form<RiderMessageForm>,
) -> Response {
    rider_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/orders/{order_id}/messages"),
        &MessageInput {
            content: form.body.trim().to_string(),
        },
        &RiderProxyMessages {
            order_id: &order_id,
            filter: form.filter.as_deref(),
            ok_msg: "Message sent.",
            err_fallback: "Could not send message.",
        },
    )
    .await
}

async fn handle_account_page(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Query(q): Query<AccountQuery>,
) -> Response {
    let Some((session, _, refreshed_cookies)) = authenticate_or_refresh(&s, &headers).await else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.admin_access && q.view.as_deref() != Some("profile") {
        out.insert(LOCATION, HeaderValue::from_static("/admin"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }
    if session.account.role == Role::Customer.as_str() && q.view.as_deref() != Some("profile") {
        out.insert(LOCATION, HeaderValue::from_static("/customer"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }
    if session.account.role == Role::Rider.as_str()
        && session.account.status == "active"
        && q.view.as_deref() != Some("profile")
    {
        out.insert(LOCATION, HeaderValue::from_static("/rider"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }
    if session.account.role == Role::Vendor.as_str()
        && session.account.status == "active"
        && q.view.as_deref() != Some("profile")
    {
        out.insert(LOCATION, HeaderValue::from_static("/vendor"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }
    (out, Html(render_account_page(&session))).into_response()
}

fn vendor_redirect_dest(key: &str, value: &str, anchor: &str) -> String {
    let encoded: String = value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    format!("/vendor?{key}={encoded}{anchor}")
}

fn vendor_redirect_response(mut out: HeaderMap, dest: &str) -> Response {
    if let Ok(hv) = HeaderValue::from_str(dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/vendor"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

fn valid_vendor_image_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".jpg") else {
        return false;
    };
    let bytes = stem.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    bytes.iter().enumerate().all(|(idx, b)| match idx {
        8 | 13 | 18 | 23 => *b == b'-',
        _ => matches!(b, b'0'..=b'9' | b'a'..=b'f'),
    })
}

async fn handle_vendor_image(State(s): State<LandingState>, Path(name): Path<String>) -> Response {
    if !valid_vendor_image_name(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(res) = s
        .client
        .get(format!("{}/images/vendor/{name}", s.api_base))
        .send()
        .await
    else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let status = StatusCode::from_u16(res.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    if !res.status().is_success() {
        return status.into_response();
    }
    let content_type = res
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("image/jpeg")
        .to_string();
    let Ok(bytes) = res.bytes().await else {
        return StatusCode::BAD_GATEWAY.into_response();
    };
    let mut headers = HeaderMap::new();
    if let Ok(hv) = HeaderValue::from_str(&content_type) {
        headers.insert(axum::http::header::CONTENT_TYPE, hv);
    }
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    (StatusCode::OK, headers, bytes).into_response()
}

async fn handle_vendor_page(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Query(q): Query<VendorQuery>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if !can_access_dashboard(&session, Role::Vendor.as_str()) {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let all_products: Vec<Product> = match s
        .client
        .get(format!("{}/api/products", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };
    let vendor_products: Vec<Product> = all_products
        .into_iter()
        .filter(|p| p.vendor_id == session.account.id)
        .collect();

    let mut categories: Vec<String> = match s
        .client
        .get(format!("{}/api/categories", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };
    if categories.is_empty() {
        categories = vec![
            "Vegetables".into(),
            "Fruits".into(),
            "Meat & Poultry".into(),
            "Fish & Seafood".into(),
            "Pantry & Others".into(),
        ];
    }

    let reputation: Option<Reputation> = match s
        .client
        .get(format!(
            "{}/api/reputation/vendor/{}",
            s.api_base, session.account.id
        ))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.ok(),
        _ => None,
    };

    let payment_profile: VendorPaymentProfile = match s
        .client
        .get(format!("{}/api/vendor/payment-profile", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res
            .json()
            .await
            .unwrap_or(VendorPaymentProfile { gcash_number: None }),
        _ => VendorPaymentProfile { gcash_number: None },
    };

    let incoming_items: Vec<VendorItem> = match s
        .client
        .get(format!("{}/api/vendor/items", s.api_base))
        .header("cookie", &cookie_hdr)
        .send()
        .await
    {
        Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
        _ => Vec::new(),
    };

    let editing_product = q
        .edit
        .and_then(|eid| vendor_products.iter().find(|p| p.id == eid));
    let editing_photos: Vec<ProductPhoto> = if let Some(p) = editing_product {
        match s
            .client
            .get(format!("{}/api/products/{}/photos", s.api_base, p.id))
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };

    let active_chat_order_id = q
        .chat
        .as_deref()
        .filter(|id| !id.trim().is_empty())
        .filter(|id| {
            incoming_items
                .iter()
                .any(|item| item.order_id == *id && item.chat_enabled)
        });

    let chat_messages: Vec<ChatMessage> = if let Some(oid) = active_chat_order_id {
        match s
            .client
            .get(format!("{}/api/orders/{oid}/messages", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => res.json().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    } else {
        Vec::new()
    };

    let (notice, is_error) = if let Some(err) = q.err.as_deref().filter(|m| !m.is_empty()) {
        (Some(err), true)
    } else if let Some(msg) = q.msg.as_deref().filter(|m| !m.is_empty()) {
        (Some(msg), false)
    } else {
        (None, false)
    };

    let order_filter = q
        .order_filter
        .as_deref()
        .filter(|f| matches!(*f, "active" | "confirm" | "settled" | "all"))
        .unwrap_or("active");

    let html = render_vendor_portal(&VendorPortalView {
        session: &session,
        products: &vendor_products,
        categories: &categories,
        payment_profile: &payment_profile,
        incoming_items: &incoming_items,
        reputation: reputation.as_ref(),
        editing_product,
        editing_photos: &editing_photos,
        preset: q.preset.as_deref(),
        active_chat_order_id,
        chat_messages: &chat_messages,
        search: q.q.as_deref().unwrap_or(""),
        selected_category: q.cat.as_deref().unwrap_or(""),
        order_filter,
        notice,
        is_error,
    });
    (out, Html(html)).into_response()
}

async fn vendor_api_proxy<T: Serialize>(
    s: &LandingState,
    headers: &HeaderMap,
    method: reqwest::Method,
    api_path: String,
    payload: &T,
    messages: &VendorProxyMessages<'_>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(s, headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Vendor.as_str() || session.account.status != "active" {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let res = s
        .client
        .request(method, format!("{}{api_path}", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(payload)
        .send()
        .await;

    let dest = match res {
        Ok(r) if r.status().is_success() => {
            vendor_redirect_dest("msg", messages.ok_msg, messages.anchor)
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| messages.err_fallback.into());
            vendor_redirect_dest("err", &err, messages.anchor)
        }
        Err(_) => vendor_redirect_dest("err", messages.err_fallback, messages.anchor),
    };
    vendor_redirect_response(out, &dest)
}

async fn handle_vendor_payment_profile(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<VendorPaymentForm>,
) -> Response {
    let raw = form.gcash_number.trim().to_string();
    let payload = VendorPaymentProfile {
        gcash_number: (!raw.is_empty()).then_some(raw),
    };
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        "/api/vendor/payment-profile".into(),
        &payload,
        &VendorProxyMessages {
            ok_msg: "Payment profile saved.",
            err_fallback: "Could not update payment profile.",
            anchor: "",
        },
    )
    .await
}

async fn handle_vendor_photo_add(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(pid): Path<i64>,
    mut multipart: Multipart,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Vendor.as_str() || session.account.status != "active" {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }
    let anchor = format!("&edit={pid}#photo-gallery");
    let mut photo: Option<(Vec<u8>, String)> = None;
    let mut caption = String::new();
    while let Ok(Some(field)) = multipart.next_field().await {
        match field.name().unwrap_or("") {
            "caption" => caption = field.text().await.unwrap_or_default(),
            "photo" => {
                let filename = field.file_name().unwrap_or("photo.jpg").to_string();
                let Ok(bytes) = field.bytes().await else {
                    let dest =
                        vendor_redirect_dest("err", "Could not read uploaded photo.", &anchor);
                    return vendor_redirect_response(out, &dest);
                };
                if bytes.len() > MAX_PHOTO_BYTES {
                    let dest =
                        vendor_redirect_dest("err", "Photo must be no larger than 5 MiB.", &anchor);
                    return vendor_redirect_response(out, &dest);
                }
                if !bytes.is_empty() {
                    photo = Some((bytes.to_vec(), filename));
                }
            }
            _ => {}
        }
    }
    let Some((bytes, filename)) = photo else {
        let dest = vendor_redirect_dest("err", "Select a JPEG, PNG, or WebP photo.", &anchor);
        return vendor_redirect_response(out, &dest);
    };
    let form = reqwest::multipart::Form::new()
        .part(
            "photo",
            reqwest::multipart::Part::bytes(bytes).file_name(filename),
        )
        .text("caption", caption.trim().to_string());
    let res = s
        .client
        .post(format!("{}/api/vendor/goods/{pid}/photos", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .multipart(form)
        .send()
        .await;
    let dest = match res {
        Ok(r) if r.status().is_success() => {
            vendor_redirect_dest("msg", "Photo added to gallery.", &anchor)
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Could not add photo.".into());
            vendor_redirect_dest("err", &err, &anchor)
        }
        Err(_) => vendor_redirect_dest("err", "Backend API offline.", &anchor),
    };
    vendor_redirect_response(out, &dest)
}

async fn handle_vendor_photo_cover(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path((pid, photo_id)): Path<(i64, String)>,
) -> Response {
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        format!(
            "/api/vendor/goods/{pid}/photos/{}/cover",
            encode_url_param(&photo_id)
        ),
        &serde_json::json!({}),
        &VendorProxyMessages {
            ok_msg: "Cover photo updated.",
            err_fallback: "Could not change the cover photo.",
            anchor: &format!("&edit={pid}#photo-gallery"),
        },
    )
    .await
}

async fn handle_vendor_photo_delete(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path((pid, photo_id)): Path<(i64, String)>,
) -> Response {
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::DELETE,
        format!(
            "/api/vendor/goods/{pid}/photos/{}",
            encode_url_param(&photo_id)
        ),
        &serde_json::json!({}),
        &VendorProxyMessages {
            ok_msg: "Photo removed.",
            err_fallback: "Could not remove the photo.",
            anchor: &format!("&edit={pid}#photo-gallery"),
        },
    )
    .await
}

fn parse_peso_to_centavos(raw: &str) -> Option<i64> {
    let cleaned = raw
        .trim()
        .trim_start_matches("₱")
        .trim_start_matches("PHP")
        .trim_start_matches("php")
        .trim()
        .replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    let (whole_str, frac_str) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if whole_str.is_empty() && frac_str.is_empty() {
        return None;
    }
    if !whole_str.bytes().all(|b| b.is_ascii_digit())
        || !frac_str.bytes().all(|b| b.is_ascii_digit())
        || frac_str.len() > 2
    {
        return None;
    }
    let whole: i64 = if whole_str.is_empty() {
        0
    } else {
        whole_str.parse().ok()?
    };
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().ok()?.checked_mul(10)?,
        2 => frac_str.parse().ok()?,
        _ => return None,
    };
    let total = whole.checked_mul(100)?.checked_add(frac)?;
    (total > 0).then_some(total)
}

fn parse_unit_to_milli(raw: &str) -> Option<i64> {
    let cleaned = raw.trim().replace(',', "");
    if cleaned.is_empty() {
        return None;
    }
    let (whole_str, frac_str) = match cleaned.split_once('.') {
        Some((w, f)) => (w, f),
        None => (cleaned.as_str(), ""),
    };
    if whole_str.is_empty() && frac_str.is_empty() {
        return None;
    }
    if !whole_str.bytes().all(|b| b.is_ascii_digit())
        || !frac_str.bytes().all(|b| b.is_ascii_digit())
        || frac_str.len() > 3
    {
        return None;
    }
    let whole: i64 = if whole_str.is_empty() {
        0
    } else {
        whole_str.parse().ok()?
    };
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().ok()?.checked_mul(100)?,
        2 => frac_str.parse::<i64>().ok()?.checked_mul(10)?,
        3 => frac_str.parse().ok()?,
        _ => return None,
    };
    whole.checked_mul(1000)?.checked_add(frac)
}

async fn handle_vendor_price(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<VendorPriceForm>,
) -> Response {
    let parsed = form
        .price_pesos
        .as_deref()
        .and_then(parse_peso_to_centavos)
        .or_else(|| form.price_centavos.filter(|c| *c > 0));
    let Some(price_centavos) = parsed else {
        let dest = vendor_redirect_dest(
            "err",
            "Enter a valid PHP price such as 320 or 320.50.",
            "#inventory",
        );
        return vendor_redirect_response(HeaderMap::new(), &dest);
    };
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::PATCH,
        format!("/api/vendor/goods/{id}/price"),
        &UpdatePriceDto { price_centavos },
        &VendorProxyMessages {
            ok_msg: "Product price updated.",
            err_fallback: "Could not update price.",
            anchor: "#inventory",
        },
    )
    .await
}

async fn handle_vendor_availability(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Form(form): Form<VendorAvailabilityForm>,
) -> Response {
    let msg = if form.available {
        "Product marked in stock."
    } else {
        "Product marked sold out."
    };
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::PATCH,
        format!("/api/vendor/goods/{id}/availability"),
        &ProductAvailability {
            available: form.available,
        },
        &VendorProxyMessages {
            ok_msg: msg,
            err_fallback: "Could not update availability.",
            anchor: "#inventory",
        },
    )
    .await
}

async fn handle_vendor_confirm_item(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<VendorConfirmItemForm>,
) -> Response {
    let parsed = form
        .available_qty
        .as_deref()
        .and_then(parse_unit_to_milli)
        .or_else(|| form.available_quantity_milli.filter(|q| *q >= 0));
    let Some(available_quantity_milli) = parsed else {
        let dest = vendor_redirect_dest(
            "err",
            "Enter a valid available quantity such as 2 or 1.5.",
            "#incoming",
        );
        return vendor_redirect_response(HeaderMap::new(), &dest);
    };
    vendor_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        format!("/api/vendor/items/{id}"),
        &Availability {
            available_quantity_milli,
        },
        &VendorProxyMessages {
            ok_msg: "Order item availability confirmed.",
            err_fallback: "Could not confirm item availability.",
            anchor: "#incoming",
        },
    )
    .await
}

async fn handle_vendor_message(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
    Form(form): Form<VendorMessageForm>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Vendor.as_str() || session.account.status != "active" {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let body = form.body.trim().to_string();
    let dest = if body.is_empty() {
        format!("/vendor?chat={order_id}&err=Enter+a+message+first.#vendor-chat")
    } else {
        let res = s
            .client
            .post(format!("{}/api/orders/{order_id}/messages", s.api_base))
            .header("cookie", &cookie_hdr)
            .header("x-suki-request", "1")
            .header("origin", &s.app_origin)
            .json(&MessageInput { content: body })
            .send()
            .await;
        match res {
            Ok(r) if r.status().is_success() => {
                format!("/vendor?chat={order_id}&msg=Message+sent.#vendor-chat")
            }
            Ok(r) => {
                let err = extract_api_error(r)
                    .await
                    .unwrap_or_else(|| "Could not send message.".into());
                format!(
                    "{}&chat={order_id}#vendor-chat",
                    vendor_redirect_dest("err", &err, "")
                )
            }
            Err(_) => format!("/vendor?chat={order_id}&err=Backend+API+offline.#vendor-chat"),
        }
    };
    vendor_redirect_response(out, &dest)
}

#[derive(Debug, Deserialize, Default)]
pub struct AdminQuery {
    pub tab: Option<String>,
    pub order: Option<String>,
    pub uq: Option<String>,
    pub msg: Option<String>,
    pub err: Option<String>,
}

#[derive(Deserialize)]
pub struct AdminUserUpdateForm {
    pub role: String,
    pub status: String,
}

#[derive(Deserialize)]
pub struct AdminVerifyPaymentForm {
    pub approved: bool,
    pub received_pesos: String,
}

#[derive(Deserialize)]
pub struct AdminAssignForm {
    pub courier_id: String,
}

#[derive(Deserialize)]
pub struct AdminRefundForm {
    pub order_id: String,
    pub reference: String,
}

#[derive(Deserialize)]
pub struct AdminCategoryForm {
    pub name: String,
}

#[derive(Deserialize)]
pub struct AdminSettingsForm {
    pub base_fee_centavos: i64,
    pub per_km_centavos: i64,
    pub minimum_centavos: i64,
    pub pickup_lat: f64,
    pub pickup_lng: f64,
    pub south: f64,
    pub north: f64,
    pub west: f64,
    pub east: f64,
    pub max_distance_meters: i64,
    pub gcash_qr_url: String,
    pub chat_retention_days: i32,
}

fn admin_redirect_dest(tab: &str, key: &str, value: &str, extra: &str) -> String {
    format!(
        "/admin?tab={}&{key}={}{extra}",
        encode_url_param(tab),
        encode_url_param(value),
    )
}

fn admin_redirect_response(mut out: HeaderMap, dest: &str) -> Response {
    if let Ok(hv) = HeaderValue::from_str(dest) {
        out.insert(LOCATION, hv);
    } else {
        out.insert(LOCATION, HeaderValue::from_static("/admin"));
    }
    (StatusCode::SEE_OTHER, out).into_response()
}

fn can_access_dashboard(session: &SessionAccount, expected_role: &str) -> bool {
    session.account.status == "active"
        && session.account.role == expected_role
        && (expected_role != Role::Admin.as_str() || session.admin_access)
}

fn is_active_admin(session: &SessionAccount) -> bool {
    can_access_dashboard(session, Role::Admin.as_str())
}

async fn handle_admin_page(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Query(q): Query<AdminQuery>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) =
        authenticate_or_refresh(&s, &headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if !is_active_admin(&session) {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let tab = q
        .tab
        .as_deref()
        .filter(|t| {
            matches!(
                *t,
                "approvals" | "payments" | "orders" | "users" | "reports" | "settings"
            )
        })
        .unwrap_or("approvals");

    let pending_approvals_fut = async {
        match s
            .client
            .get(format!("{}/api/admin/pending-approvals", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                r.json::<Vec<PendingApplicant>>().await.unwrap_or_default()
            }
            _ => Vec::new(),
        }
    };
    let pending_payments_fut = async {
        match s
            .client
            .get(format!("{}/api/admin/payments/pending", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Payment>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let orders_fut = async {
        match s
            .client
            .get(format!("{}/api/orders", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Order>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let users_fut = async {
        match s
            .client
            .get(format!("{}/api/admin/users", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<Account>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let categories_fut = async {
        match s
            .client
            .get(format!("{}/api/categories", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Vec<String>>().await.unwrap_or_default(),
            _ => Vec::new(),
        }
    };
    let reports_fut = async {
        match s
            .client
            .get(format!("{}/api/admin/reports", s.api_base))
            .header("cookie", &cookie_hdr)
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json::<Reports>().await.ok(),
            _ => None,
        }
    };
    let audit_fut = async {
        if tab == "reports" {
            match s
                .client
                .get(format!("{}/api/admin/audit", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    r.json::<Vec<AuditEntry>>().await.unwrap_or_default()
                }
                _ => Vec::new(),
            }
        } else {
            Vec::new()
        }
    };
    let settings_fut = async {
        if tab == "settings" {
            match s
                .client
                .get(format!("{}/api/settings", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r.json::<Settings>().await.ok(),
                _ => None,
            }
        } else {
            None
        }
    };

    let (
        pending_approvals,
        pending_payments,
        orders,
        users,
        categories,
        reports,
        audit_logs,
        settings,
    ) = tokio::join!(
        pending_approvals_fut,
        pending_payments_fut,
        orders_fut,
        users_fut,
        categories_fut,
        reports_fut,
        audit_fut,
        settings_fut,
    );

    let target_order_id = if tab == "orders" {
        q.order
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .or_else(|| orders.first().map(|o| o.id.as_str()))
    } else {
        None
    };

    let (selected_order, integrity_report) = if let Some(oid) = target_order_id {
        let detail_fut = async {
            match s
                .client
                .get(format!("{}/api/orders/{oid}", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r.json::<OrderDetail>().await.ok(),
                _ => None,
            }
        };
        let integrity_fut = async {
            match s
                .client
                .get(format!("{}/api/admin/orders/{oid}/integrity", s.api_base))
                .header("cookie", &cookie_hdr)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r.json::<IntegrityReport>().await.ok(),
                _ => None,
            }
        };
        tokio::join!(detail_fut, integrity_fut)
    } else {
        (None, None)
    };

    let (notice, is_error) = match (q.err.as_deref(), q.msg.as_deref()) {
        (Some(err), _) if !err.is_empty() => (Some(err), true),
        (_, Some(msg)) if !msg.is_empty() => (Some(msg), false),
        _ => (None, false),
    };

    let html = render_admin_portal(&AdminPortalView {
        session: &session,
        tab,
        pending_approvals: &pending_approvals,
        pending_payments: &pending_payments,
        orders: &orders,
        selected_order: selected_order.as_ref(),
        integrity_report: integrity_report.as_ref(),
        users: &users,
        categories: &categories,
        reports: reports.as_ref(),
        audit_logs: &audit_logs,
        settings: settings.as_ref(),
        user_query: q.uq.as_deref().unwrap_or(""),
        notice,
        is_error,
    });
    (out, Html(html)).into_response()
}

async fn admin_api_proxy<T: Serialize>(
    s: &LandingState,
    headers: &HeaderMap,
    method: reqwest::Method,
    api_path: String,
    payload: &T,
    messages: &AdminProxyMessages<'_>,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(s, headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if !is_active_admin(&session) {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let res = s
        .client
        .request(method, format!("{}{api_path}", s.api_base))
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .json(payload)
        .send()
        .await;

    let dest = match res {
        Ok(r) if r.status().is_success() => {
            admin_redirect_dest(messages.tab, "msg", messages.ok_msg, messages.extra)
        }
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| messages.err_fallback.into());
            admin_redirect_dest(messages.tab, "err", &err, messages.extra)
        }
        Err(_) => admin_redirect_dest(messages.tab, "err", messages.err_fallback, messages.extra),
    };
    admin_redirect_response(out, &dest)
}

async fn handle_admin_approve(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/admin/users/{id}/approve"),
        &serde_json::json!({}),
        &AdminProxyMessages {
            tab: "approvals",
            extra: "",
            ok_msg: "Applicant approved and activated.",
            err_fallback: "Could not approve account.",
        },
    )
    .await
}

async fn handle_admin_reject(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/admin/users/{id}/reject"),
        &serde_json::json!({}),
        &AdminProxyMessages {
            tab: "approvals",
            extra: "",
            ok_msg: "Applicant rejected.",
            err_fallback: "Could not reject account.",
        },
    )
    .await
}

async fn handle_admin_user_update(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<AdminUserUpdateForm>,
) -> Response {
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::PATCH,
        format!("/api/admin/users/{id}"),
        &UserUpdate {
            role: form.role,
            status: form.status,
        },
        &AdminProxyMessages {
            tab: "users",
            extra: "",
            ok_msg: "User account updated.",
            err_fallback: "Could not update user account.",
        },
    )
    .await
}

async fn handle_admin_verify_payment(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<AdminVerifyPaymentForm>,
) -> Response {
    let received_amount_centavos = if form.approved {
        let Some(cents) = parse_peso_to_centavos(&form.received_pesos) else {
            let dest = admin_redirect_dest(
                "payments",
                "err",
                "Enter the actual received PHP amount (e.g. 535.00).",
                "",
            );
            return admin_redirect_response(HeaderMap::new(), &dest);
        };
        cents
    } else {
        0
    };
    let msg = if form.approved {
        "Payment reference verified."
    } else {
        "Payment reference rejected."
    };
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/payments/{id}/verify"),
        &Verification {
            approved: form.approved,
            received_amount_centavos,
        },
        &AdminProxyMessages {
            tab: "payments",
            extra: "",
            ok_msg: msg,
            err_fallback: "Could not verify payment.",
        },
    )
    .await
}

async fn handle_admin_assign_order(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<AdminAssignForm>,
) -> Response {
    let extra = format!("&order={}#order-inspector", encode_url_param(&id));
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        format!("/api/orders/{id}/assign"),
        &Assignment {
            courier_id: form.courier_id,
        },
        &AdminProxyMessages {
            tab: "orders",
            extra: &extra,
            ok_msg: "Courier assigned to order.",
            err_fallback: "Could not assign courier.",
        },
    )
    .await
}

async fn handle_admin_process_refund(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Form(form): Form<AdminRefundForm>,
) -> Response {
    let extra = format!(
        "&order={}#order-inspector",
        encode_url_param(&form.order_id)
    );
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        format!("/api/refunds/{id}/process"),
        &RefundReference {
            reference: form.reference.trim().to_string(),
        },
        &AdminProxyMessages {
            tab: "orders",
            extra: &extra,
            ok_msg: "Refund reference recorded.",
            err_fallback: "Could not process refund.",
        },
    )
    .await
}

async fn handle_admin_create_category(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<AdminCategoryForm>,
) -> Response {
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::POST,
        "/api/categories".into(),
        &Category {
            name: form.name.trim().to_string(),
        },
        &AdminProxyMessages {
            tab: "users",
            extra: "",
            ok_msg: "Category created.",
            err_fallback: "Could not create category.",
        },
    )
    .await
}

async fn handle_admin_update_settings(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Form(form): Form<AdminSettingsForm>,
) -> Response {
    admin_api_proxy(
        &s,
        &headers,
        reqwest::Method::PUT,
        "/api/settings".into(),
        &Settings {
            base_fee_centavos: form.base_fee_centavos,
            per_km_centavos: form.per_km_centavos,
            minimum_centavos: form.minimum_centavos,
            pickup_lat: form.pickup_lat,
            pickup_lng: form.pickup_lng,
            south: form.south,
            north: form.north,
            west: form.west,
            east: form.east,
            max_distance_meters: form.max_distance_meters,
            gcash_qr_url: form.gcash_qr_url.trim().to_string(),
            chat_retention_days: form.chat_retention_days,
        },
        &AdminProxyMessages {
            tab: "settings",
            extra: "",
            ok_msg: "Platform settings updated.",
            err_fallback: "Could not update settings.",
        },
    )
    .await
}

async fn handle_vendor_create_product(
    State(s): State<LandingState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> Response {
    vendor_goods_upload(&s, &headers, None, multipart).await
}

async fn handle_vendor_edit_product(
    State(s): State<LandingState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    multipart: Multipart,
) -> Response {
    vendor_goods_upload(&s, &headers, Some(id), multipart).await
}

async fn vendor_goods_upload(
    s: &LandingState,
    headers: &HeaderMap,
    pid: Option<i64>,
    mut multipart: Multipart,
) -> Response {
    let Some((session, cookie_hdr, refreshed_cookies)) = authenticate_or_refresh(s, headers).await
    else {
        return Redirect::to("/login").into_response();
    };
    let mut out = HeaderMap::new();
    append_set_cookies(&mut out, &refreshed_cookies);
    if session.account.role != Role::Vendor.as_str() || session.account.status != "active" {
        out.insert(LOCATION, HeaderValue::from_static("/account"));
        return (StatusCode::SEE_OTHER, out).into_response();
    }

    let mut name = String::new();
    let mut description = String::new();
    let mut category = String::new();
    let mut unit = String::new();
    let mut weight_grams_raw = String::new();
    let mut price_pesos_raw = String::new();
    let mut price_centavos_raw = String::new();
    let mut photo_bytes: Option<(Vec<u8>, String)> = None;

    while let Ok(Some(field)) = multipart.next_field().await {
        let field_name = field.name().unwrap_or("").to_string();
        match field_name.as_str() {
            "name" => name = field.text().await.unwrap_or_default(),
            "description" => description = field.text().await.unwrap_or_default(),
            "category" => category = field.text().await.unwrap_or_default(),
            "unit" => unit = field.text().await.unwrap_or_default(),
            "weight_grams" => weight_grams_raw = field.text().await.unwrap_or_default(),
            "price_pesos" => price_pesos_raw = field.text().await.unwrap_or_default(),
            "price_centavos" => price_centavos_raw = field.text().await.unwrap_or_default(),
            "photo" => {
                let filename = field.file_name().unwrap_or("product.jpg").to_string();
                let Ok(bytes) = field.bytes().await else {
                    let dest = vendor_redirect_dest(
                        "err",
                        "Could not read uploaded photo.",
                        "#product-editor",
                    );
                    return vendor_redirect_response(out, &dest);
                };
                if !bytes.is_empty() {
                    if bytes.len() > MAX_PHOTO_BYTES {
                        let dest = vendor_redirect_dest(
                            "err",
                            "Photo must be no larger than 5 MiB.",
                            "#product-editor",
                        );
                        return vendor_redirect_response(out, &dest);
                    }
                    photo_bytes = Some((bytes.to_vec(), filename));
                }
            }
            _ => {}
        }
    }

    let parsed_price = (!price_pesos_raw.trim().is_empty())
        .then(|| parse_peso_to_centavos(&price_pesos_raw))
        .flatten()
        .or_else(|| {
            price_centavos_raw
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|c| *c > 0)
        });
    let (Ok(weight_grams), Some(price_centavos)) =
        (weight_grams_raw.trim().parse::<i64>(), parsed_price)
    else {
        let dest = vendor_redirect_dest(
            "err",
            "Enter weight in grams and a valid PHP price (e.g. 320.00).",
            "#product-editor",
        );
        return vendor_redirect_response(out, &dest);
    };

    if pid.is_none() && photo_bytes.is_none() {
        let dest = vendor_redirect_dest(
            "err",
            "Select a JPEG, PNG, or WebP photo for new products.",
            "#product-editor",
        );
        return vendor_redirect_response(out, &dest);
    }

    let dto = CreateProductDto {
        name: name.trim().to_string(),
        description: description.trim().to_string(),
        category: category.trim().to_string(),
        unit: unit.trim().to_string(),
        price_centavos,
        weight_grams,
    };
    let Ok(dto_bytes) = serde_json::to_vec(&dto) else {
        let dest = vendor_redirect_dest("err", "Invalid product fields.", "#product-editor");
        return vendor_redirect_response(out, &dest);
    };

    let mut form = reqwest::multipart::Form::new().part(
        "product",
        reqwest::multipart::Part::bytes(dto_bytes).file_name("product.json"),
    );
    if let Some((bytes, filename)) = photo_bytes {
        form = form.part(
            "photo",
            reqwest::multipart::Part::bytes(bytes).file_name(filename),
        );
    }

    let (method, url, ok_msg) = match pid {
        Some(id) => (
            reqwest::Method::PUT,
            format!("{}/api/vendor/goods/{id}", s.api_base),
            "Product updated.",
        ),
        None => (
            reqwest::Method::POST,
            format!("{}/api/vendor/goods", s.api_base),
            "Product added to stall.",
        ),
    };

    let res = s
        .client
        .request(method, url)
        .header("cookie", &cookie_hdr)
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .multipart(form)
        .send()
        .await;

    let dest = match res {
        Ok(r) if r.status().is_success() => vendor_redirect_dest("msg", ok_msg, "#inventory"),
        Ok(r) => {
            let err = extract_api_error(r)
                .await
                .unwrap_or_else(|| "Could not save product.".into());
            vendor_redirect_dest("err", &err, "#product-editor")
        }
        Err(_) => vendor_redirect_dest("err", "Backend API offline.", "#product-editor"),
    };
    vendor_redirect_response(out, &dest)
}

async fn handle_logout_submit(State(s): State<LandingState>, headers: HeaderMap) -> Response {
    let cookie_hdr = request_cookies(&headers);
    evict_session(&s, cookie_hdr).await;
    let mut out = HeaderMap::new();
    if let Ok(res) = s
        .client
        .post(format!("{}/api/auth/logout", s.api_base))
        .header("x-suki-request", "1")
        .header("origin", &s.app_origin)
        .header("cookie", cookie_hdr)
        .send()
        .await
    {
        forward_auth_cookies(res.headers(), &mut out);
    }
    out.append(
        SET_COOKIE,
        HeaderValue::from_static("suki_refresh=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"),
    );
    out.insert(LOCATION, HeaderValue::from_static("/login"));
    (StatusCode::SEE_OTHER, out).into_response()
}

async fn extract_api_error(res: reqwest::Response) -> Option<String> {
    res.json::<ErrorResponse>().await.ok().map(|e| e.error)
}

async fn handle_health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "healthy",
        "service": "suki-landing",
        "platform": "Bankerohan Direct · Davao City",
        "language": "100% Pure Rust (Zero JS Frontend)",
        "rust_edition": "2024",
        "framework": "Axum 0.8 + suki-shared"
    }))
}

async fn handle_get_hubs() -> impl IntoResponse {
    Json(data::get_market_hubs())
}

async fn handle_get_prices() -> impl IntoResponse {
    Json(data::get_price_index())
}

async fn handle_get_districts() -> impl IntoResponse {
    Json(data::get_davao_districts())
}

async fn handle_calculate_quote(
    Json(payload): Json<QuoteRequest>,
) -> Result<Json<QuoteResponse>, StatusCode> {
    let catalog = data::get_price_index();
    let mut lines = Vec::new();

    for item in &payload.items {
        if let Some(catalog_item) = catalog.iter().find(|p| {
            p.name.eq_ignore_ascii_case(&item.name) || p.slug.eq_ignore_ascii_case(&item.name)
        }) {
            let qty_milli = (item.qty * 1000.0).round() as i64;
            if qty_milli > 0 {
                lines.push(data::BasketLine {
                    slug: catalog_item.slug,
                    qty_milli,
                });
            }
        }
    }

    let quote = data::compute_quote(Some(&payload.district), "custom", &lines);
    if !quote.quote_available {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    Ok(Json(QuoteResponse {
        district: quote.district.name.to_string(),
        distance_km: quote.district.distance_km,
        est_minutes: quote.district.est_minutes,
        items_subtotal_cents: quote.subtotal_centavos as u64,
        delivery_fee_cents: quote.delivery_centavos as u64,
        total_cents: quote.total_centavos as u64,
        items_subtotal_peso: quote.subtotal_centavos as f64 / 100.0,
        delivery_fee_peso: quote.delivery_centavos as f64 / 100.0,
        total_peso: quote.total_centavos as f64 / 100.0,
        calculated_in_microseconds: quote.calculated_in_microseconds,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn response_html(resp: impl IntoResponse) -> String {
        let bytes = axum::body::to_bytes(resp.into_response().into_body(), usize::MAX)
            .await
            .expect("response body bytes");
        String::from_utf8(bytes.to_vec()).expect("utf8 html")
    }

    fn test_state() -> LandingState {
        LandingState {
            api_base: "http://127.0.0.1:1".into(),
            app_origin: "http://localhost:3000".into(),
            client: LandingClient::new(reqwest::Client::new()),
            session_cache: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
            trusted_proxies: HashSet::new(),
        }
    }

    #[test]
    fn dashboard_access_is_exclusive_to_the_matching_active_role() {
        let roles = [
            Role::Admin.as_str(),
            Role::Vendor.as_str(),
            Role::Customer.as_str(),
            Role::Rider.as_str(),
        ];
        for account_role in roles {
            let session = SessionAccount {
                account: suki_shared::auth::Account {
                    id: "role-matrix-user".into(),
                    name: "Role Matrix User".into(),
                    email: "role-matrix@example.com".into(),
                    phone: "09170000000".into(),
                    role: account_role.into(),
                    status: "active".into(),
                },
                admin_access: true,
                approved_at: None,
            };
            for dashboard_role in roles {
                assert_eq!(
                    can_access_dashboard(&session, dashboard_role),
                    account_role == dashboard_role,
                    "account role {account_role} must not access {dashboard_role} dashboard"
                );
            }
        }
    }

    #[test]
    fn admin_dashboard_requires_the_admin_allowlist_flag() {
        let session = SessionAccount {
            account: suki_shared::auth::Account {
                id: "admin-user".into(),
                name: "Admin User".into(),
                email: "admin@example.com".into(),
                phone: "09170000000".into(),
                role: Role::Admin.as_str().into(),
                status: "active".into(),
            },
            admin_access: false,
            approved_at: None,
        };
        assert!(!can_access_dashboard(&session, Role::Admin.as_str()));
        assert!(!is_active_admin(&session));
    }

    #[test]
    fn pending_and_inactive_accounts_cannot_access_any_dashboard() {
        for status in ["pending", "pending_approval", "inactive", "suspended"] {
            let session = SessionAccount {
                account: suki_shared::auth::Account {
                    id: "unapproved-user".into(),
                    name: "Unapproved User".into(),
                    email: "unapproved@example.com".into(),
                    phone: "09170000000".into(),
                    role: Role::Vendor.as_str().into(),
                    status: status.into(),
                },
                admin_access: false,
                approved_at: None,
            };
            for dashboard_role in [
                Role::Admin.as_str(),
                Role::Vendor.as_str(),
                Role::Customer.as_str(),
                Role::Rider.as_str(),
            ] {
                assert!(
                    !can_access_dashboard(&session, dashboard_role),
                    "status {status} must not access {dashboard_role} dashboard"
                );
            }
        }
    }

    #[test]
    fn app_origin_requires_https_outside_local_development() {
        assert_eq!(
            normalize_app_origin("https://suki.example/", false)
                .ok()
                .as_deref(),
            Some("https://suki.example")
        );
        assert_eq!(
            normalize_app_origin("http://localhost:3000", true)
                .ok()
                .as_deref(),
            Some("http://localhost:3000")
        );
        assert!(normalize_app_origin("http://suki.example", false).is_err());
        assert!(normalize_app_origin("http://localhost:3000", false).is_err());
        assert!(normalize_app_origin("https://suki.example/account", false).is_err());
    }

    #[test]
    fn client_ip_trusts_forwarded_addresses_only_from_configured_proxies() {
        let mut state = test_state();
        let proxy_ip = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 10));
        let visitor_ip = IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 7));
        let peer = SocketAddr::new(proxy_ip, 443);
        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.7"));

        assert_eq!(
            request_visitor_ip(&state, Some(peer), &headers),
            Ok(Some(proxy_ip))
        );

        state.trusted_proxies.insert(proxy_ip);
        assert_eq!(
            request_visitor_ip(&state, Some(peer), &headers),
            Ok(Some(visitor_ip))
        );
        assert_eq!(
            request_visitor_ip(&state, Some(peer), &HeaderMap::new()),
            Err(StatusCode::SERVICE_UNAVAILABLE)
        );

        headers.append("x-real-ip", HeaderValue::from_static("203.0.113.8"));
        assert_eq!(
            request_visitor_ip(&state, Some(peer), &headers),
            Err(StatusCode::SERVICE_UNAVAILABLE)
        );
    }

    #[tokio::test]
    async fn api_client_forwards_only_the_scoped_visitor_ip() {
        let client = LandingClient::new(reqwest::Client::new());
        let visitor_ip = IpAddr::V4(std::net::Ipv4Addr::new(198, 51, 100, 7));
        let request = VISITOR_IP
            .scope(visitor_ip, async {
                client.get("http://127.0.0.1:8080".into()).build()
            })
            .await;
        let forwarded = request
            .as_ref()
            .ok()
            .and_then(|request| request.headers().get("x-real-ip"))
            .and_then(|value| value.to_str().ok());
        assert_eq!(forwarded, Some("198.51.100.7"));

        let request = client.get("http://127.0.0.1:8080".into()).build();
        let forwarded = request
            .ok()
            .and_then(|request| request.headers().get("x-real-ip").cloned());
        assert!(forwarded.is_none());
    }

    #[tokio::test]
    async fn oversized_api_quote_returns_unprocessable_entity() {
        let response = handle_calculate_quote(Json(QuoteRequest {
            district: "Davao City".into(),
            items: vec![
                QuoteItem {
                    name: "Yellowfin Tuna Steak".into(),
                    qty: 40.0,
                },
                QuoteItem {
                    name: "Highland Fresh Cabbage".into(),
                    qty: 40.0,
                },
                QuoteItem {
                    name: "Davao Puyat Durian".into(),
                    qty: 40.0,
                },
            ],
        }))
        .await;

        assert_eq!(response.err(), Some(StatusCode::UNPROCESSABLE_ENTITY));
    }

    #[tokio::test]
    async fn rendered_landing_page_contains_zero_javascript_and_zero_external_css() {
        let html = response_html(handle_index(Query(PageQuery::default())).await).await;
        assert!(
            !html.contains("<script"),
            "HTML must contain zero <script> tags"
        );
        assert!(
            !html.contains(".js"),
            "HTML must contain zero .js references"
        );
        assert!(!html.contains("/assets/kit/"));
        assert!(html.contains("Bankerohan Public Market"));
        assert!(!html.contains("Agdao Public Market"));
        assert!(!html.contains("Toril Public Market"));
    }

    #[tokio::test]
    async fn ssr_presets_and_actions_update_rendered_quote() {
        let default_html = response_html(handle_index(Query(PageQuery::default())).await).await;
        let fruit_html = response_html(
            handle_index(Query(PageQuery {
                preset: Some("fruit".to_string()),
                ..Default::default()
            }))
            .await,
        )
        .await;
        assert_ne!(default_html, fruit_html);
        assert!(fruit_html.contains("Davao Fruit Crate"));

        let added_html = response_html(
            handle_index(Query(PageQuery {
                action: Some("add:mangoes".to_string()),
                ..Default::default()
            }))
            .await,
        )
        .await;
        assert!(added_html.contains("Sweet Davao Mangoes"));
    }

    #[tokio::test]
    async fn auth_pages_render_tasteskill_forms_with_zero_javascript() {
        for html in [
            response_html(handle_login_page(Query(LoginQuery::default())).await).await,
            response_html(handle_register_page().await).await,
            response_html(handle_forgot_page().await).await,
            response_html(
                handle_reset_page(Query(ResetQuery {
                    token: Some("sample-token-value-12345678901234567890".into()),
                }))
                .await,
            )
            .await,
        ] {
            assert!(!html.contains("<script"));
            assert!(!html.contains(".js"));
            assert!(html.contains(r#"<meta name="page-type" content="software">"#));
            assert!(html.contains(r#"<label class="auth-label" for="#));
        }

        let login = response_html(handle_login_page(Query(LoginQuery::default())).await).await;
        assert!(login.contains(r#"href="/auth/google""#));
        assert!(login.contains(r#"href="/forgot-password""#));
        assert!(login.contains(r#"href="/register""#));
    }

    #[tokio::test]
    async fn login_validation_preserves_email_and_renders_field_errors() {
        let resp = handle_login_submit(
            State(test_state()),
            Form(LoginForm {
                email: "not-an-email".into(),
                password: "".into(),
            }),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let html = response_html(resp).await;
        assert!(html.contains("field__error"));
        assert!(html.contains("not-an-email"));
    }

    #[tokio::test]
    async fn customer_portal_redirects_unauthenticated_requests_and_renders_pure_rust() {
        let unauth = handle_customer_page(
            State(test_state()),
            HeaderMap::new(),
            Query(CustomerQuery::default()),
        )
        .await;
        assert_eq!(unauth.status(), StatusCode::SEE_OTHER);
        assert_eq!(unauth.headers().get(LOCATION).unwrap(), "/login");

        let session = SessionAccount {
            account: suki_shared::auth::Account {
                id: "cust-1".into(),
                name: "Maria Santos".into(),
                email: "maria@example.com".into(),
                phone: "09171234567".into(),
                role: "customer".into(),
                status: "active".into(),
            },
            admin_access: false,
            approved_at: None,
        };
        let basket = parse_basket_cookie("suki_web_basket=mangoes:2000,bad_key:1000");
        assert_eq!(basket, vec![("mangoes".to_string(), 2000)]);

        let html = render_customer_portal(&CustomerPortalView {
            session: &session,
            products: &[],
            addresses: &[],
            orders: &[],
            selected_order: None,
            messages: &[],
            basket: &basket,
            search: "",
            category: "",
            selected_area: "",
            map_pin: None,
            notice: None,
            is_error: false,
        });
        assert!(!html.contains("<script"));
        assert!(!html.contains(".js"));
        assert!(!html.contains(">Sign in<"));
        assert!(!html.contains("cust-intro"));
        assert!(!html.contains("Live stall catalog syncing"));
        assert!(!html.contains("/?action=add:"));
        assert!(html.contains(r#"action="/customer/basket""#));
        assert!(html.contains("customer-page"));
        assert!(html.contains("cust-portal"));
        assert!(html.contains("Welcome, Maria Santos."));
        assert!(html.contains("Bankerohan Market"));
        assert!(html.contains("Your Basket (1)"));
        assert!(html.contains("Sweet Davao Mangoes"));
        assert!(html.contains("My Orders"));
        assert!(html.contains("Sign out"));
    }

    #[tokio::test]
    async fn session_cache_and_refresh_cookies_prevent_logout_on_basket_actions() {
        let rewritten = rewrite_auth_set_cookie(
            "suki_refresh=tok123; Path=/api/auth; HttpOnly; SameSite=Lax; Max-Age=2592000",
        );
        assert!(rewritten.contains("; Path=/;"));
        assert!(!rewritten.contains("/api/auth"));

        let merged = merge_cookie_header(
            "suki_session=old; suki_web_basket=mangoes:1000",
            &[
                HeaderValue::from_static("suki_session=new_jwt; Path=/; HttpOnly"),
                HeaderValue::from_static("suki_refresh=new_ref; Path=/; HttpOnly"),
            ],
        );
        assert!(merged.contains("suki_session=new_jwt"));
        assert!(merged.contains("suki_refresh=new_ref"));
        assert!(merged.contains("suki_web_basket=mangoes:1000"));

        let state = test_state();
        state.session_cache.write().await.insert(
            "cached-token".into(),
            CachedSession {
                session: SessionAccount {
                    account: suki_shared::auth::Account {
                        id: "cust-1".into(),
                        name: "Maria Santos".into(),
                        email: "maria@example.com".into(),
                        phone: "09171234567".into(),
                        role: "customer".into(),
                        status: "active".into(),
                    },
                    admin_access: false,
                    approved_at: None,
                },
                cached_at: Instant::now(),
            },
        );

        for (cookie_in, op, expected_qty) in [
            (
                "suki_session=cached-token; suki_web_basket=mangoes:1000",
                "inc",
                "mangoes:2000",
            ),
            (
                "suki_session=cached-token; suki_web_basket=mangoes:2000",
                "dec",
                "mangoes:1000",
            ),
            (
                "suki_session=cached-token; suki_web_basket=mangoes:1000",
                "dec",
                "Max-Age=0",
            ),
        ] {
            let mut hdrs = HeaderMap::new();
            hdrs.insert(COOKIE, HeaderValue::from_static(cookie_in));
            let resp = handle_customer_basket(
                State(state.clone()),
                hdrs,
                Form(BasketForm {
                    op: op.into(),
                    key: Some("mangoes".into()),
                    q: Some("".into()),
                    cat: Some("Fruits".into()),
                    area: Some("Toril Poblacion".into()),
                }),
            )
            .await;
            assert_eq!(resp.status(), StatusCode::SEE_OTHER);
            let loc = resp.headers().get(LOCATION).unwrap().to_str().unwrap();
            assert!(loc.starts_with("/customer?"));
            assert!(loc.contains("area=Toril+Poblacion"));
            let sc = resp
                .headers()
                .get_all(SET_COOKIE)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .collect::<Vec<_>>()
                .join(";");
            assert!(sc.contains(expected_qty), "missing {expected_qty} in {sc}");
        }
    }

    #[tokio::test]
    async fn vendor_portal_redirects_unauthenticated_and_non_vendor_requests() {
        let state = test_state();
        let unauth = handle_vendor_page(
            State(state.clone()),
            HeaderMap::new(),
            Query(VendorQuery::default()),
        )
        .await;
        assert_eq!(unauth.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            unauth.headers().get(LOCATION).unwrap().to_str().unwrap(),
            "/login"
        );

        let token = "customer-session-token";
        state.session_cache.write().await.insert(
            token.to_string(),
            CachedSession {
                session: SessionAccount {
                    account: suki_shared::auth::Account {
                        id: "cust-1".into(),
                        name: "Customer".into(),
                        email: "cust@suki.example".into(),
                        phone: "09170000000".into(),
                        role: "customer".into(),
                        status: "active".into(),
                    },
                    admin_access: false,
                    approved_at: None,
                },
                cached_at: Instant::now(),
            },
        );
        let mut hdrs = HeaderMap::new();
        hdrs.insert(
            COOKIE,
            HeaderValue::from_str(&format!("{SESSION_COOKIE}={token}")).unwrap(),
        );
        let non_vendor =
            handle_vendor_page(State(state), hdrs, Query(VendorQuery::default())).await;
        assert_eq!(non_vendor.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            non_vendor
                .headers()
                .get(LOCATION)
                .unwrap()
                .to_str()
                .unwrap(),
            "/account"
        );
    }

    #[test]
    fn peso_and_unit_decimal_parsers_are_exact() {
        assert_eq!(parse_peso_to_centavos("320"), Some(32_000));
        assert_eq!(parse_peso_to_centavos("320.5"), Some(32_050));
        assert_eq!(parse_peso_to_centavos("₱1,245.75"), Some(124_575));
        assert_eq!(parse_peso_to_centavos("0"), None);
        assert_eq!(parse_peso_to_centavos("12.345"), None);
        assert_eq!(parse_peso_to_centavos("-10"), None);

        assert_eq!(parse_unit_to_milli("2"), Some(2000));
        assert_eq!(parse_unit_to_milli("1.5"), Some(1500));
        assert_eq!(parse_unit_to_milli("0.25"), Some(250));
        assert_eq!(parse_unit_to_milli("0"), Some(0));
        assert_eq!(parse_unit_to_milli("1.2345"), None);
    }

    #[tokio::test]
    async fn customer_message_post_redirects_unauthenticated_requests() {
        let resp = handle_customer_message(
            State(test_state()),
            Path("ord-1".into()),
            HeaderMap::new(),
            Form(CustomerMessageForm {
                body: "Hello stall".into(),
            }),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            resp.headers().get(LOCATION).unwrap().to_str().unwrap(),
            "/login"
        );
    }

    #[tokio::test]
    async fn admin_portal_redirects_unauthenticated_and_non_admin_requests() {
        let state = test_state();
        let unauth = handle_admin_page(
            State(state.clone()),
            HeaderMap::new(),
            Query(AdminQuery::default()),
        )
        .await;
        assert_eq!(unauth.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            unauth.headers().get(LOCATION).unwrap().to_str().unwrap(),
            "/login"
        );

        let token = "vendor-session-token";
        state.session_cache.write().await.insert(
            token.to_string(),
            CachedSession {
                session: SessionAccount {
                    account: suki_shared::auth::Account {
                        id: "vend-1".into(),
                        name: "Vendor".into(),
                        email: "vendor@suki.davao".into(),
                        phone: "09170000000".into(),
                        role: "vendor".into(),
                        status: "active".into(),
                    },
                    admin_access: false,
                    approved_at: None,
                },
                cached_at: Instant::now(),
            },
        );
        let mut hdrs = HeaderMap::new();
        hdrs.insert(
            COOKIE,
            HeaderValue::from_str(&format!("{SESSION_COOKIE}={token}")).unwrap(),
        );
        let non_admin = handle_admin_page(State(state), hdrs, Query(AdminQuery::default())).await;
        assert_eq!(non_admin.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            non_admin.headers().get(LOCATION).unwrap().to_str().unwrap(),
            "/account"
        );
    }

    #[test]
    fn vendor_image_name_rejects_traversal_and_non_uuid_paths() {
        assert!(valid_vendor_image_name(
            "123e4567-e89b-12d3-a456-426614174000.jpg"
        ));
        assert!(!valid_vendor_image_name("../../api/health"));
        assert!(!valid_vendor_image_name("..%2F..%2Fapi%2Fhealth.jpg"));
        assert!(!valid_vendor_image_name(
            "123e4567-e89b-12d3-a456-426614174000.png"
        ));
        assert!(!valid_vendor_image_name(
            "123E4567-E89B-12D3-A456-426614174000.jpg"
        ));
    }

    #[test]
    fn basket_cookie_header_adds_secure_attribute_when_https() {
        let http_cookie = basket_cookie_header(&[("1".into(), 1000)], false);
        assert!(!http_cookie.to_str().unwrap().contains("; Secure"));

        let https_cookie = basket_cookie_header(&[("1".into(), 1000)], true);
        assert!(https_cookie.to_str().unwrap().contains("; Secure"));

        let cleared_https = basket_cookie_header(&[], true);
        assert!(cleared_https.to_str().unwrap().contains("; Secure"));
    }

    #[tokio::test]
    async fn app_router_omits_wildcard_cors_and_sets_security_headers() {
        let app = app_router(PathBuf::from("../assets"), test_state());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await;
        });

        let client = reqwest::Client::new();
        let res = client
            .get(format!("http://{addr}/login"))
            .header("origin", "https://evil.example")
            .send()
            .await
            .expect("request /login");
        assert_eq!(res.status(), reqwest::StatusCode::OK);
        assert!(res.headers().get("access-control-allow-origin").is_none());
        assert_eq!(
            res.headers()
                .get("x-content-type-options")
                .and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );
        assert_eq!(
            res.headers()
                .get("x-frame-options")
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );
        assert_eq!(
            res.headers()
                .get("cache-control")
                .and_then(|v| v.to_str().ok()),
            Some("no-store")
        );
        server.abort();
    }
}
