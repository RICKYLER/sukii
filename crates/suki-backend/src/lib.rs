pub mod addresses;
pub mod admin;
pub mod auth;
pub mod catalog;
pub mod customer_media;
pub mod delivery;
pub mod integrity;
pub mod limits;
pub mod media;
pub mod oauth;
pub mod orders;
pub mod payments;
pub mod product_photos;
pub mod protected;
pub mod realtime;
pub mod reviews;
pub mod sessions;
pub mod snapshots;
pub mod storage;
pub mod vendors;

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{
        HeaderMap, Method, StatusCode,
        header::{HeaderValue, VARY},
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::MySqlPool;
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use suki_shared::{
    Acknowledged, Created, ErrorResponse, StatusResult,
    realtime::{AppEvent, OrderEvent},
};
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct AppState {
    pub db: MySqlPool,
    pub session_key: Arc<sessions::SessionKey>,
    pub rate_limits: Arc<limits::RateLimits>,
    pub admin_emails: auth::AdminEmails,
    pub field_cipher: Arc<protected::FieldCipher>,
    pub integrity_key: suki_shared::crypto::IntegrityKey,
    pub client: reqwest::Client,
    pub secure_cookies: bool,
    pub origin: String,
    pub maps_key: String,
    pub maps_url: String,
    pub legacy_quotes: bool,
    pub media_dir: std::path::PathBuf,
    pub r2: Option<storage::R2>,
    pub events: broadcast::Sender<(String, OrderEvent)>,
    pub app_events: broadcast::Sender<realtime::AppNotification>,
}

impl AppState {
    pub fn notify(&self, target: realtime::AppTarget, event: AppEvent) {
        let _ = self
            .app_events
            .send(realtime::AppNotification { target, event });
    }

    pub fn notify_order(
        &self,
        customer_id: &str,
        courier_id: Option<&str>,
        vendor_id: Option<&str>,
        event: AppEvent,
    ) {
        let mut users = vec![customer_id.to_owned()];
        if let Some(cid) = courier_id {
            users.push(cid.to_owned());
        }
        if let Some(vid) = vendor_id {
            users.push(vid.to_owned());
        }
        self.notify(realtime::AppTarget::Users(users), event);
    }

    pub fn broadcast_order_change(
        &self,
        order_id: &str,
        customer_id: &str,
        courier_id: Option<&str>,
        vendor_id: Option<&str>,
        order_event: OrderEvent,
    ) {
        let _ = self.events.send((order_id.to_owned(), order_event));
        self.notify_order(
            customer_id,
            courier_id,
            vendor_id,
            AppEvent::OrderUpdated {
                order_id: order_id.to_owned(),
            },
        );
        if let Some(vid) = vendor_id {
            self.notify(
                realtime::AppTarget::Users(vec![vid.to_owned()]),
                AppEvent::VendorQueueUpdated,
            );
        }
    }
}
pub type App = Arc<AppState>;
pub type Result<T> = std::result::Result<T, ApiError>;
#[derive(Debug)]
pub struct ApiError(pub StatusCode, pub String);
impl ApiError {
    pub fn bad(s: &str) -> Self {
        Self(StatusCode::BAD_REQUEST, s.into())
    }
    pub fn forbidden() -> Self {
        Self(StatusCode::FORBIDDEN, "Access denied".into())
    }
    pub fn conflict(s: &str) -> Self {
        Self(StatusCode::CONFLICT, s.into())
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(ErrorResponse { error: self.1 })).into_response()
    }
}
impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::Database(ref d) = e
            && d.is_unique_violation()
        {
            return Self::conflict("A record with these details already exists");
        }
        tracing::error!(error=%e,"database operation failed");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Database operation failed".into(),
        )
    }
}
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn hash(s: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(s.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            write!(out, "{b:02x}").expect("Writing to String cannot fail");
            out
        })
}
pub fn text(s: &str, min: usize, max: usize) -> Result<String> {
    let s = s.trim();
    if s.len() < min || s.len() > max || s.chars().any(|c| c == '\0') {
        return Err(ApiError::bad("Invalid text length or content"));
    }
    Ok(s.into())
}
pub fn cost(price: i64, quantity: i64) -> Result<i64> {
    suki_shared::pricing::cost(price, quantity)
        .ok_or_else(|| ApiError::bad("Invalid price or quantity"))
}
pub fn coordinates(lat: f64, lng: f64) -> Result<()> {
    if !lat.is_finite()
        || !lng.is_finite()
        || !(-90.0..=90.0).contains(&lat)
        || !(-180.0..=180.0).contains(&lng)
    {
        return Err(ApiError::bad("Invalid coordinates"));
    }
    Ok(())
}
pub async fn audit(
    tx: &mut sqlx::Transaction<'_, sqlx::MySql>,
    actor: &str,
    action: &str,
    entity: &str,
    details: Value,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO audit_logs(actor_id,action,entity_id,details,created_at) VALUES (?,?,?,?,?)",
    )
    .bind(actor)
    .bind(action)
    .bind(entity)
    .bind(details.to_string())
    .bind(now())
    .execute(&mut **tx)
    .await?;
    Ok(())
}
pub(crate) fn is_allowed_cors_origin(
    origin: &str,
    configured_origin: &str,
    allow_local_dev_origins: bool,
) -> bool {
    if origin == configured_origin {
        return true;
    }
    if !allow_local_dev_origins {
        return false;
    }
    let Ok(url) = reqwest::Url::parse(origin) else {
        return false;
    };
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != "/"
        || url.query().is_some()
        || url.fragment().is_some()
        || origin.ends_with('/')
    {
        return false;
    }
    matches!(
        (url.scheme(), url.host_str()),
        ("https", Some("localhost")) | ("http", Some("localhost" | "10.0.2.2"))
    )
}

async fn safety(
    State(s): State<App>,
    headers: HeaderMap,
    req: axum::extract::Request,
    next: Next,
) -> Response {
    let origin_str = headers.get("origin").and_then(|v| v.to_str().ok());
    let is_allowed_origin =
        origin_str.is_none_or(|o| is_allowed_cors_origin(o, &s.origin, !s.secure_cookies));

    if req.method() == Method::OPTIONS {
        if !is_allowed_origin {
            return ApiError::forbidden().into_response();
        }
        let mut res = Response::builder()
            .status(StatusCode::NO_CONTENT)
            .body(axum::body::Body::empty())
            .unwrap();
        res.headers_mut()
            .append(VARY, HeaderValue::from_static("Origin"));
        if let Some(o) = origin_str
            && let Ok(val) = o.parse()
        {
            res.headers_mut().insert("access-control-allow-origin", val);
            res.headers_mut()
                .insert("access-control-allow-credentials", "true".parse().unwrap());
            res.headers_mut().insert(
                "access-control-allow-methods",
                "GET, POST, PUT, PATCH, DELETE, OPTIONS".parse().unwrap(),
            );
            res.headers_mut().insert(
                "access-control-allow-headers",
                "Content-Type, X-Suki-Request, Authorization"
                    .parse()
                    .unwrap(),
            );
        }
        return res;
    }

    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        if headers.get("x-suki-request").and_then(|v| v.to_str().ok()) != Some("1") {
            return ApiError::forbidden().into_response();
        }
        if !is_allowed_origin {
            return ApiError::forbidden().into_response();
        }
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    response
        .headers_mut()
        .insert("x-content-type-options", "nosniff".parse().unwrap());
    response
        .headers_mut()
        .append(VARY, HeaderValue::from_static("Origin"));
    if let Some(o) = origin_str
        && is_allowed_origin
        && let Ok(val) = o.parse()
    {
        response
            .headers_mut()
            .insert("access-control-allow-origin", val);
        response
            .headers_mut()
            .insert("access-control-allow-credentials", "true".parse().unwrap());
    }
    response
}
pub fn router(s: App) -> Router {
    Router::new()
        .route(
            "/api/addresses",
            get(addresses::list).post(addresses::create),
        )
        .route(
            "/api/categories",
            get(vendors::categories).post(vendors::add_category),
        )
        .route("/api/vendor/items", get(vendors::items))
        .route("/api/vendor/items/{id}", put(vendors::confirm))
        .route("/api/health", get(health))
        .route("/api/vendor/goods/{id}/price", patch(media::change_price))
        .route(
            "/api/vendor/goods/{id}/availability",
            patch(catalog::availability),
        )
        .route(
            "/api/vendor/payment-profile",
            get(vendors::payment_profile).put(vendors::update_payment_profile),
        )
        .route("/api/quotes/delivery", post(delivery::weighted_quote))
        .route("/api/orders/{id}/chat/ws", get(realtime::websocket))
        .route(
            "/api/orders/{id}/cash-collection",
            post(payments::collect_cash),
        )
        .route(
            "/api/orders/{id}/vendor-settlement",
            post(payments::settle_vendor),
        )
        .route("/api/auth/register", post(auth::register))
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/forgot-password", post(auth::forgot_password))
        .route("/api/auth/reset-password", post(auth::reset_password))
        .route("/api/auth/google", get(oauth::google_start))
        .route("/api/auth/google/callback", get(oauth::google_callback))
        .route("/api/auth/logout", post(sessions::logout))
        .route("/api/auth/me", get(auth::me))
        .route("/api/auth/refresh", post(sessions::refresh))
        .route("/api/auth/sessions", get(sessions::list))
        .route(
            "/api/auth/sessions/{id}",
            axum::routing::delete(sessions::revoke),
        )
        .route("/api/products", get(catalog::list).post(catalog::create))
        .route("/api/products/{id}", put(catalog::update))
        .route("/api/products/{id}/photos", get(product_photos::list))
        .route(
            "/api/vendor/goods/{id}/photos/{photo_id}/cover",
            put(product_photos::set_cover),
        )
        .route(
            "/api/vendor/goods/{id}/photos/{photo_id}",
            axum::routing::delete(product_photos::remove),
        )
        .route(
            "/api/products/{id}/availability",
            patch(catalog::availability),
        )
        .route(
            "/api/settings",
            get(admin::settings).put(admin::update_settings),
        )
        .route("/api/delivery/quote", post(delivery::quote))
        .route("/api/orders", get(orders::list).post(orders::create))
        .route("/api/orders/checkout", post(orders::create))
        .route("/api/orders/{id}/receipt", get(snapshots::get))
        .route(
            "/api/customer/product-requests",
            get(customer_media::list_product_requests),
        )
        .route(
            "/api/customer/product-requests/{request_id}/photos/{photo_id}",
            get(customer_media::product_request_photo),
        )
        .route(
            "/api/orders/{id}/evidence",
            get(customer_media::list_order_evidence),
        )
        .route(
            "/api/orders/{id}/evidence/{evidence_id}",
            get(customer_media::order_evidence_photo),
        )
        .route("/api/orders/{id}", get(orders::detail))
        .route("/api/orders/{id}/status", patch(orders::transition))
        .route("/api/orders/{id}/assign", put(orders::assign))
        .route(
            "/api/orders/{id}/items/{item}/purchase",
            put(orders::purchase),
        )
        .route("/api/orders/{id}/reconcile", post(orders::reconcile))
        .route(
            "/api/orders/{id}/adjustments",
            post(orders::propose_adjustment),
        )
        .route(
            "/api/orders/{id}/adjustments/{adjustment}",
            post(orders::decide_adjustment),
        )
        .route(
            "/api/orders/{id}/substitutions",
            post(orders::propose_substitution),
        )
        .route(
            "/api/orders/{id}/substitutions/{substitution}",
            post(orders::decide_substitution),
        )
        .route(
            "/api/orders/{id}/payments",
            get(payments::for_order).post(payments::submit),
        )
        .route("/api/payments/{id}/verify", post(payments::verify))
        .route("/api/refunds/{id}/process", post(payments::refund))
        .route(
            "/api/orders/{id}/messages",
            get(realtime::messages).post(realtime::send_message),
        )
        .route(
            "/api/orders/{id}/location",
            get(realtime::location).put(realtime::update_location),
        )
        .route("/api/orders/{id}/events", get(realtime::websocket))
        .route("/api/events/ws", get(realtime::app_websocket))
        .route(
            "/api/rider/location/stream",
            get(realtime::tracking_websocket),
        )
        .route("/api/orders/{id}/eta", get(realtime::eta))
        .route("/api/orders/{id}/reviews", get(reviews::list))
        .route("/api/orders/{id}/reviews/{kind}", post(reviews::submit))
        .route("/api/reputation/{kind}/{id}", get(reviews::reputation))
        // The app restores the authorized admin directly to their dashboard at /.
        .merge({
            let entry = get(|| async { axum::response::Redirect::to("/") });
            Router::new()
                .route("/admin", entry.clone())
                .route("/admin/", entry.clone())
                .route("/admin/{*path}", entry)
                .layer(middleware::from_fn_with_state(
                    s.clone(),
                    auth::require_admin_auth,
                ))
        })
        .nest(
            "/api/admin",
            Router::new()
                .route("/pending-approvals", get(admin::pending_approvals))
                .route("/users", get(admin::users))
                .route("/users/{id}", patch(admin::update_user))
                .route("/users/{id}/approve", post(admin::approve))
                .route("/users/{id}/reject", post(admin::reject))
                .route("/reports", get(admin::reports))
                .route("/audit", get(admin::logs))
                .route("/orders/{id}/integrity", get(integrity::inspect))
                .route("/payments/pending", get(payments::pending))
                .layer(middleware::from_fn_with_state(
                    s.clone(),
                    auth::require_admin_auth,
                )),
        )
        .route("/api/orders/{id}/expenses", post(admin::expense))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(middleware::from_fn_with_state(s.clone(), limits::enforce))
        .layer(middleware::from_fn_with_state(s.clone(), safety))
        .merge(
            Router::new()
                .route(
                    "/api/upload/avatar",
                    get(media::get_avatar).post(media::avatar),
                )
                .route("/api/upload/products/{id}", post(media::upload_product))
                .route("/api/vendor/goods", post(media::create))
                .route("/api/vendor/goods/{id}", put(media::edit))
                .route("/api/vendor/goods/{id}/photos", post(product_photos::add))
                .route(
                    "/api/customer/product-requests",
                    post(customer_media::create_product_request),
                )
                .route(
                    "/api/orders/{id}/evidence",
                    post(customer_media::upload_order_evidence),
                )
                .layer(DefaultBodyLimit::max(
                    (suki_shared::catalog::MAX_PHOTO_BYTES * 3) + 32 * 1024,
                ))
                .layer(middleware::from_fn_with_state(s.clone(), limits::enforce))
                .layer(middleware::from_fn_with_state(s.clone(), safety)),
        )
        .route("/images/vendor/{name}", get(media::photo))
        .with_state(s)
}

async fn health(State(s): State<App>) -> Result<Json<StatusResult>> {
    sqlx::query("SELECT 1").execute(&s.db).await?;
    Ok(Json(StatusResult {
        status: "ok".into(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_currency() {
        assert_eq!(cost(350, 1234).unwrap(), 432);
        assert_eq!(cost(8_000, 3000).unwrap(), 24_000);
        assert!(cost(-1, 1000).is_err());
        assert!(cost(100, i64::MAX).is_err())
    }
    #[test]
    fn valid_coordinates() {
        assert!(coordinates(f64::NAN, 125.0).is_err());
        assert!(coordinates(7.1, 181.0).is_err());
        assert!(coordinates(7.1, 125.6).is_ok())
    }
    #[test]
    fn cors_origin_validation_blocks_prod_localhost_and_prefix_bypasses() {
        let prod = "https://app.suki.davao";
        assert!(is_allowed_cors_origin(prod, prod, false));
        assert!(!is_allowed_cors_origin("https://localhost", prod, false));
        assert!(!is_allowed_cors_origin(
            "http://localhost:3000",
            prod,
            false
        ));
        assert!(!is_allowed_cors_origin("http://10.0.2.2:3000", prod, false));

        let dev = "http://localhost:3000";
        assert!(is_allowed_cors_origin(dev, dev, true));
        assert!(is_allowed_cors_origin("https://localhost", dev, true));
        assert!(is_allowed_cors_origin("http://10.0.2.2:8080", dev, true));
        assert!(!is_allowed_cors_origin(
            "http://localhost:80.evil.example",
            dev,
            true
        ));
        assert!(!is_allowed_cors_origin(
            "http://localhost@evil.example",
            dev,
            true
        ));
        assert!(!is_allowed_cors_origin(
            "http://10.0.2.2:3000/callback",
            dev,
            true
        ));
    }
}
