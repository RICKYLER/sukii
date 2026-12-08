mod auth_ui;
mod data;
mod style;
mod templates;

use axum::{
    extract::{Form, Query, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{COOKIE, LOCATION, SET_COOKIE},
    },
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use suki_shared::{
    ErrorResponse,
    auth::{ForgotPasswordRequest, PASSWORD_MAX_BYTES, PASSWORD_MIN_BYTES, SessionAccount},
};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::info;

use crate::auth_ui::{
    AuthFormState, render_account_page, render_forgot_password_page, render_login_page,
    render_register_page, render_reset_password_page,
};

#[derive(Clone)]
pub struct LandingState {
    pub api_base: String,
    pub app_origin: String,
    pub client: reqwest::Client,
}

impl LandingState {
    pub fn from_env() -> Self {
        let api_base = std::env::var("SUKI_API_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "http://127.0.0.1:8080".into());
        let app_origin = std::env::var("WEB_APP_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "http://localhost:3000".into());
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("HTTP client initialization must succeed");
        Self {
            api_base,
            app_origin,
            client,
        }
    }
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
async fn main() {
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

    let app = app_router(assets_dir, LandingState::from_env());

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    info!("Suki Davao Pure Rust Landing Page starting on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("Failed to bind to {}: {}", addr, e));

    axum::serve(listener, app).await.unwrap();
}

pub fn app_router(assets_dir: PathBuf, state: LandingState) -> Router {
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
        .route("/account", get(handle_account_page))
        .route("/logout", post(handle_logout_submit))
        .route("/health", get(handle_health))
        .route("/api/health", get(handle_health))
        .route("/api/hubs", get(handle_get_hubs))
        .route("/api/prices", get(handle_get_prices))
        .route("/api/districts", get(handle_get_districts))
        .route("/api/quote", post(handle_calculate_quote))
        .nest_service("/assets", ServeDir::new(assets_dir))
        .with_state(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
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
            for val in api_res.headers().get_all(SET_COOKIE) {
                if let Ok(raw) = val.to_str()
                    && let Ok(hv) = HeaderValue::from_str(raw)
                {
                    out.append(SET_COOKIE, hv);
                }
            }
            out.insert(LOCATION, HeaderValue::from_static("/account"));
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
            (StatusCode::SERVICE_UNAVAILABLE, Html(render_login_page(&state))).into_response()
        }
    }
}

async fn handle_register_page() -> impl IntoResponse {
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
        errors.insert("name", "Enter your full name (at least 2 characters).".into());
    }
    if !email.contains('@') || email.len() < 5 {
        errors.insert("email", "Enter a valid email address with an @.".into());
    }
    if phone.len() < 7 {
        errors.insert("phone", "Enter a valid mobile number (at least 7 digits).".into());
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
            if parsed
                .as_ref()
                .is_some_and(|r| r.status == suki_shared::auth::AccountStatus::PendingApproval.as_str())
            {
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
                for val in login_res.headers().get_all(SET_COOKIE) {
                    if let Ok(raw) = val.to_str()
                        && let Ok(hv) = HeaderValue::from_str(raw)
                    {
                        out.append(SET_COOKIE, hv);
                    }
                }
                out.insert(LOCATION, HeaderValue::from_static("/account"));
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
            (StatusCode::SERVICE_UNAVAILABLE, Html(render_register_page(&state))).into_response()
        }
    }
}

async fn handle_forgot_page() -> impl IntoResponse {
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
    Redirect::temporary(&format!("{}/api/auth/google", s.api_base)).into_response()
}

async fn handle_account_page(State(s): State<LandingState>, headers: HeaderMap) -> Response {
    let cookie_hdr = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if cookie_hdr.is_empty() {
        return Redirect::to("/login").into_response();
    }

    let api_res = s
        .client
        .get(format!("{}/api/auth/me", s.api_base))
        .header("cookie", cookie_hdr)
        .send()
        .await;

    match api_res {
        Ok(res) if res.status().is_success() => match res.json::<SessionAccount>().await {
            Ok(session) => Html(render_account_page(&session)).into_response(),
            Err(_) => Redirect::to("/login").into_response(),
        },
        _ => Redirect::to("/login").into_response(),
    }
}

async fn handle_logout_submit(State(s): State<LandingState>, headers: HeaderMap) -> Response {
    let cookie_hdr = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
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
        for val in res.headers().get_all(SET_COOKIE) {
            if let Ok(raw) = val.to_str()
                && let Ok(hv) = HeaderValue::from_str(raw)
            {
                out.append(SET_COOKIE, hv);
            }
        }
    }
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
        if let Some(catalog_item) = catalog
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(&item.name) || p.slug.eq_ignore_ascii_case(&item.name))
        {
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
            client: reqwest::Client::new(),
        }
    }

    #[tokio::test]
    async fn rendered_landing_page_contains_zero_javascript_and_zero_external_css() {
        let html = response_html(handle_index(Query(PageQuery::default())).await).await;
        assert!(!html.contains("<script"), "HTML must contain zero <script> tags");
        assert!(!html.contains(".js"), "HTML must contain zero .js references");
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
}
