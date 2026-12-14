use std::sync::Arc;
use suki_api::{AppState, router};

fn normalize_app_origin(
    value: &str,
    allow_local_http: bool,
) -> Result<String, std::io::Error> {
    let url = reqwest::Url::parse(value.trim()).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "APP_ORIGIN must be a valid absolute origin",
        )
    })?;
    let host = url.host_str().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "APP_ORIGIN must include a host",
        )
    })?;
    let local_http = url.scheme() == "http"
        && matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    if url.scheme() != "https" && !(allow_local_http && local_http) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "APP_ORIGIN must use HTTPS outside local debug builds",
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
            "APP_ORIGIN must contain only an origin, without credentials, path, query, or fragment",
        ));
    }
    Ok(url.origin().ascii_serialization())
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "suki_api=info".into()),
        )
        .init();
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
    let origin = match std::env::var("APP_ORIGIN") {
        Ok(value) => normalize_app_origin(&value, cfg!(debug_assertions))?,
        Err(std::env::VarError::NotPresent) if cfg!(debug_assertions) => {
            "http://localhost:3000".into()
        }
        Err(std::env::VarError::NotPresent) => {
            return Err("APP_ORIGIN is required for production API deployments".into());
        }
        Err(error) => return Err(error.into()),
    };
    let web_app_origin = match std::env::var("WEB_APP_URL") {
        Ok(value) => normalize_app_origin(&value, cfg!(debug_assertions))?,
        Err(std::env::VarError::NotPresent) if cfg!(debug_assertions) => origin.clone(),
        Err(std::env::VarError::NotPresent) => {
            return Err("WEB_APP_URL is required for production API deployments".into());
        }
        Err(error) => return Err(error.into()),
    };
    if web_app_origin != origin {
        return Err("WEB_APP_URL and APP_ORIGIN must be the same origin".into());
    }
    let secure_cookies = std::env::var("COOKIE_SECURE")
        .map(|s| s != "false")
        .unwrap_or(true);
    if !secure_cookies && !origin.starts_with("http://localhost:") {
        return Err("Insecure cookies are allowed only for localhost development".into());
    }
    if !cfg!(debug_assertions) && std::env::var_os("TRUSTED_PROXY_IPS").is_none() {
        return Err(
            "TRUSTED_PROXY_IPS must be explicitly set in production; use an empty value for direct connections"
                .into(),
        );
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
        r2: suki_api::storage::R2::from_env()?,
        legacy_quotes: std::env::var("SUKI_ALLOW_LEGACY_QUOTES").as_deref() == Ok("true"),
        media_dir: std::env::var_os("SUKI_MEDIA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "target/suki-media".into()),
        events: tokio::sync::broadcast::channel(256).0,
    });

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
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        tokio::signal::ctrl_c().await.ok();
    })
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_origin_requires_https_outside_local_development() {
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
        assert!(normalize_app_origin("https://suki.example/api", false).is_err());
    }
}
