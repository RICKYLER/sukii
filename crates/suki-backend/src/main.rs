use std::sync::Arc;
use suki_api::{AppState, router};

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8080";

fn validate_bind_addr(
    value: Option<&str>,
    allow_non_loopback: Option<&str>,
) -> Result<std::net::SocketAddr, &'static str> {
    let allow_non_loopback = match allow_non_loopback.map(str::trim) {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => return Err("ALLOW_NON_LOOPBACK_BIND must be exactly true or false"),
    };
    let raw = match value {
        Some(value) if value.trim().is_empty() => {
            return Err("BIND_ADDR cannot be empty when set; omit it to default to 127.0.0.1:8080");
        }
        Some(value) => value.trim(),
        None => DEFAULT_BIND_ADDR,
    };
    let addr: std::net::SocketAddr = raw
        .parse()
        .map_err(|_| "BIND_ADDR must be a valid <ip>:<port> socket address")?;
    if !addr.ip().is_loopback() && !allow_non_loopback {
        return Err(
            "Non-loopback BIND_ADDR requires ALLOW_NON_LOOPBACK_BIND=true and an isolated ingress/firewall boundary",
        );
    }
    Ok(addr)
}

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

fn validate_no_migration_credentials_in_runtime(
    has_migration_url: bool,
    production: bool,
) -> Result<(), &'static str> {
    if production && has_migration_url {
        return Err(
            "MIGRATION_DATABASE_URL must not be set in the long-running suki-api runtime environment",
        );
    }
    Ok(())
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
    let production = !cfg!(debug_assertions);
    validate_no_migration_credentials_in_runtime(
        std::env::var_os("MIGRATION_DATABASE_URL").is_some(),
        production,
    )?;
    let db = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(15)
        .connect(&std::env::var("DATABASE_URL")?)
        .await?;
    suki_api::schema::verify_migrations_applied(&db).await?;
    suki_api::protected::backfill(&db, &field_cipher)
        .await
        .map_err(|_| "Protected data migration or key validation failed")?;
    suki_api::auth::bootstrap(&db, &admin_emails).await?;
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
    let bind_addr_env = match std::env::var("BIND_ADDR") {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let allow_non_loopback_env = match std::env::var("ALLOW_NON_LOOPBACK_BIND") {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let bind_addr =
        validate_bind_addr(bind_addr_env.as_deref(), allow_non_loopback_env.as_deref())?;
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
        app_events: tokio::sync::broadcast::channel(256).0,
    });

    let listener = tokio::net::TcpListener::bind(bind_addr).await?;

    tracing::info!(address=%listener.local_addr()?,"Suki API ready");
    let images = std::env::var_os("SUKI_IMAGE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/images"));
    let mut app = router(s).nest_service("/images", tower_http::services::ServeDir::new(images));
    if let Some(preview) = std::env::var_os("SUKI_PREVIEW_DIR") {
        let preview_dir = std::path::PathBuf::from(preview);
        let index_html = preview_dir.join("index.html");
        for spa_route in [
            "/market",
            "/favorites",
            "/basket",
            "/orders",
            "/orders/{id}",
            "/messages",
            "/messages/{id}",
            "/account",
            "/dashboard",
        ] {
            app = app.route_service(spa_route, tower_http::services::ServeFile::new(&index_html));
        }
        app = app.fallback_service(tower_http::services::ServeDir::new(preview_dir));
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
    use super::{
        validate_app_origin, validate_cookie_security, validate_no_migration_credentials_in_runtime,
    };
    use super::{validate_app_origin, validate_bind_addr, validate_cookie_security};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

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

    #[test]
    fn production_runtime_rejects_migration_database_url() {
        assert!(validate_no_migration_credentials_in_runtime(false, true).is_ok());
        assert!(validate_no_migration_credentials_in_runtime(true, true).is_err());
        assert!(validate_no_migration_credentials_in_runtime(true, false).is_ok());
    fn bind_addr_defaults_to_loopback_when_unset() {
        assert_eq!(
            validate_bind_addr(None, None),
            Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080))
        );
    }

    #[test]
    fn bind_addr_accepts_explicit_loopback_ipv4_and_ipv6() {
        assert_eq!(
            validate_bind_addr(Some("127.0.0.1:9090"), None),
            Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9090))
        );
        assert_eq!(
            validate_bind_addr(Some("[::1]:8080"), Some("false")),
            Ok(SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 8080))
        );
    }

    #[test]
    fn bind_addr_rejects_empty_and_malformed_values() {
        for invalid in ["", "   ", "localhost:8080", "0.0.0.0", "127.0.0.1:99999"] {
            assert!(
                validate_bind_addr(Some(invalid), Some("true")).is_err(),
                "expected {invalid:?} to be rejected"
            );
        }
        assert!(validate_bind_addr(None, Some("yes")).is_err());
    }

    #[test]
    fn bind_addr_rejects_wildcard_and_non_loopback_without_opt_in() {
        for non_loopback in ["0.0.0.0:8080", "[::]:8080", "10.0.1.10:8080"] {
            assert!(
                validate_bind_addr(Some(non_loopback), None).is_err(),
                "expected {non_loopback} without opt-in to fail"
            );
            assert!(
                validate_bind_addr(Some(non_loopback), Some("false")).is_err(),
                "expected {non_loopback} with opt-in=false to fail"
            );
        }
    }

    #[test]
    fn bind_addr_allows_wildcard_with_explicit_opt_in() {
        assert_eq!(
            validate_bind_addr(Some("0.0.0.0:8080"), Some("true")),
            Ok(SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8080))
        );
        assert_eq!(
            validate_bind_addr(Some("[::]:8080"), Some("true")),
            Ok(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 8080))
        );
    }
}
