use std::sync::Arc;
use suki_api::{AppState, router};

fn validate_app_origin(
    value: Option<String>,
    production: bool,
) -> Result<(String, bool), &'static str> {
    let origin = match value {
        Some(value) => value,
        None if !production => "http://localhost:3000".into(),
        None => return Err("APP_ORIGIN must be explicitly configured in production"),
    };
    let parsed = reqwest::Url::parse(&origin).map_err(|_| "APP_ORIGIN must be a valid URL")?;
    let host = parsed.host_str().ok_or("APP_ORIGIN must include a host")?;
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.path() != "/"
    {
        return Err("APP_ORIGIN must contain only the scheme, host, and optional port");
    }
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && local && !production) {
        return Err("APP_ORIGIN must use HTTPS outside localhost development");
    }
    Ok((origin.trim_end_matches('/').to_owned(), local))
}

fn validate_cookie_security(
    value: Option<&str>,
    production: bool,
    local_origin: bool,
) -> Result<bool, &'static str> {
    match value {
        Some("true") => Ok(true),
        Some("false") if !production && local_origin => Ok(false),
        Some("false") => Err("COOKIE_SECURE=false is allowed only for localhost development"),
        Some(_) => Err("COOKIE_SECURE must be exactly true or false"),
        None if production => Err("COOKIE_SECURE=true must be explicitly configured in production"),
        None => Ok(true),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    suki_api::observability::init_logging();
    let integrity_key = suki_shared::crypto::IntegrityKey::from_hex(
        &std::env::var("SUKI_INTEGRITY_KEY")
            .map_err(|_| "Set SUKI_INTEGRITY_KEY before starting the API")?,
    )
    .map_err(|_| "SUKI_INTEGRITY_KEY must be 32 bytes encoded as 64 hex characters")?;
    let field_cipher = Arc::new(suki_api::protected::FieldCipher::from_hex(
        &std::env::var("DATA_ENCRYPTION_KEY")
            .map_err(|_| "Set DATA_ENCRYPTION_KEY before starting the API")?,
    )?);
    let session_key = Arc::new(suki_api::sessions::SessionKey::from_hex(
        &std::env::var("SESSION_SIGNING_KEY")
            .map_err(|_| "Set SESSION_SIGNING_KEY before starting the API")?,
    )?);
    let admin_emails = match std::env::var("ADMIN_EMAILS") {
        Ok(value) => suki_api::auth::AdminEmails::parse(&value)?,
        Err(std::env::VarError::NotPresent) => suki_api::auth::AdminEmails::default(),
        Err(error) => return Err(error.into()),
    };
    let db = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(15)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    suki_api::protected::backfill(&db, &field_cipher)
        .await
        .map_err(|_| "Protected data migration or key validation failed")?;
    suki_api::auth::bootstrap(&db, &admin_emails).await?;
    let production = !cfg!(debug_assertions);
    let (origin, local_origin) = validate_app_origin(std::env::var("APP_ORIGIN").ok(), production)?;
    let web_app_origin = match std::env::var("WEB_APP_URL") {
        Ok(value) => validate_app_origin(Some(value), production)?.0,
        Err(std::env::VarError::NotPresent) if !production => origin.clone(),
        Err(std::env::VarError::NotPresent) => {
            return Err("WEB_APP_URL is required for production API deployments".into());
        }
        Err(error) => return Err(error.into()),
    };
    if web_app_origin != origin {
        return Err("WEB_APP_URL and APP_ORIGIN must be the same origin".into());
    }
    let secure_cookies = validate_cookie_security(
        std::env::var("COOKIE_SECURE").ok().as_deref(),
        production,
        local_origin,
    )?;
    if !cfg!(debug_assertions) && std::env::var_os("TRUSTED_PROXY_IPS").is_none() {
        return Err(
            "TRUSTED_PROXY_IPS must be explicitly set in production; use an empty value for direct connections"
                .into(),
        );
    }
    let allow_non_loopback_metrics =
        std::env::var("SUKI_METRICS_ALLOW_NON_LOOPBACK").as_deref() == Ok("true");
    let metrics_addr = suki_api::observability::validate_metrics_bind_addr(
        std::env::var("METRICS_BIND_ADDR").ok().as_deref(),
        allow_non_loopback_metrics,
    )?;
    let telemetry = Arc::new(suki_api::observability::Telemetry::new());
    let mut r2 = suki_api::storage::R2::from_env()?;
    if let Some(storage) = r2.as_mut() {
        storage.set_telemetry(telemetry.clone());
    }
    let s = Arc::new(AppState {
        db,
        rate_limits: Arc::new(suki_api::limits::RateLimits::from_env().map_err(
            |_| "TRUSTED_PROXY_IPS must be a comma-separated list of proxy IP addresses",
        )?),
        session_key,
        admin_emails,
        integrity_key,
        field_cipher,
        client: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()?,
        secure_cookies,
        origin,
        maps_key: std::env::var("GOOGLE_MAPS_API_KEY").unwrap_or_default(),
        maps_url: std::env::var("GOOGLE_ROUTES_URL")
            .unwrap_or_else(|_| "https://routes.googleapis.com/directions/v2:computeRoutes".into()),
        r2,
        legacy_quotes: std::env::var("SUKI_ALLOW_LEGACY_QUOTES").as_deref() == Ok("true"),
        media_dir: std::env::var_os("SUKI_MEDIA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "target/suki-media".into()),
        events: tokio::sync::broadcast::channel(256).0,
        telemetry,
    });

    let metrics_listener = match metrics_addr {
        Some(addr) => {
            let listener = tokio::net::TcpListener::bind(addr).await?;
            tracing::info!(address = %listener.local_addr()?, "Suki metrics endpoint ready");
            Some(listener)
        }
        None => {
            tracing::info!("METRICS_BIND_ADDR not set; metrics available via /api/admin/metrics");
            None
        }
    };
    let metrics_state = s.clone();

    let listener = tokio::net::TcpListener::bind(
        std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
    )
    .await?;

    tracing::info!(address=%listener.local_addr()?,"Suki API ready");
    let images = std::env::var_os("SUKI_IMAGE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/images"));
    let mut app = router(s).nest_service("/images", tower_http::services::ServeDir::new(images));
    if let Some(preview) = std::env::var_os("SUKI_PREVIEW_DIR") {
        app = app.fallback_service(tower_http::services::ServeDir::new(preview));
    }
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        let _ = shutdown_tx.send(true);
    });
    if let Some(m_listener) = metrics_listener {
        let mut m_rx = shutdown_rx.clone();
        let m_app = suki_api::observability::metrics_router(metrics_state);
        tokio::spawn(async move {
            let _ = axum::serve(m_listener, m_app)
                .with_graceful_shutdown(async move {
                    let _ = m_rx.changed().await;
                })
                .await;
        });
    }
    let mut api_rx = shutdown_rx;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = api_rx.changed().await;
    })
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{validate_app_origin, validate_cookie_security};

    #[test]
    fn production_requires_explicit_https_origin() {
        assert!(validate_app_origin(None, true).is_err());
        assert!(validate_app_origin(Some("http://example.com".into()), true).is_err());
        assert!(validate_app_origin(Some("https://example.com".into()), true).is_ok());
    }

    #[test]
    fn origins_reject_paths_credentials_and_query_strings() {
        for origin in [
            "https://example.com/api",
            "https://user@example.com",
            "https://example.com?debug=true",
        ] {
            assert!(validate_app_origin(Some(origin.into()), true).is_err());
        }
    }

    #[test]
    fn insecure_cookies_are_local_development_only() {
        assert!(validate_cookie_security(Some("false"), false, true).is_ok());
        assert!(validate_cookie_security(Some("false"), false, false).is_err());
        assert!(validate_cookie_security(Some("false"), true, true).is_err());
        assert!(validate_cookie_security(Some("yes"), false, true).is_err());
        assert!(validate_cookie_security(None, true, false).is_err());
    }
}
