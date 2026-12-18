use crate::*;
use axum::{
    extract::{Query, State},
    http::{
        HeaderMap, HeaderValue, StatusCode,
        header::{LOCATION, SET_COOKIE},
    },
    response::IntoResponse,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as ENCODING};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use suki_shared::auth::{AccountStatus, Role};

const OAUTH_STATE_COOKIE: &str = "suki_oauth_state";
const OAUTH_STATE_TTL_SECS: i64 = 600;
const OAUTH_AAD_ID: &str = "google_v1";

#[derive(Clone)]
pub struct GoogleOAuthConfig {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub web_redirect_base: String,
}

impl GoogleOAuthConfig {
    pub fn from_env() -> Option<Self> {
        let client_id = std::env::var("GOOGLE_OAUTH_CLIENT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;
        let client_secret = std::env::var("GOOGLE_OAUTH_CLIENT_SECRET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;
        let redirect_uri = std::env::var("GOOGLE_OAUTH_REDIRECT_URI")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())?;
        let web_redirect_base = std::env::var("WEB_APP_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())?;

        Some(Self {
            client_id,
            client_secret,
            redirect_uri,
            web_redirect_base,
        })
    }
}

#[derive(Serialize, Deserialize)]
struct OAuthCookieState {
    state: String,
    verifier: String,
    expires_at: i64,
}

#[derive(Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleUserInfo {
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: bool,
    name: Option<String>,
}

fn random_b64(bytes_len: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes_len];
    SystemRandom::new().fill(&mut buf).map_err(|_| {
        ApiError(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Entropy source unavailable".into(),
        )
    })?;
    Ok(ENCODING.encode(buf))
}

fn pkce_challenge(verifier: &str) -> String {
    use sha2::Digest;
    ENCODING.encode(sha2::Sha256::digest(verifier.as_bytes()))
}

fn url_encode(input: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => {
                let _ = write!(out, "%{:02X}", b);
            }
        }
    }
    out
}

fn redirect_with_error(base: &str, msg: &str) -> Response {
    let dest = format!("{base}/login?oauth_error={}", url_encode(msg));
    (StatusCode::SEE_OTHER, [(LOCATION, dest)]).into_response()
}

pub async fn google_start(State(s): State<App>) -> Result<Response> {
    let Some(cfg) = GoogleOAuthConfig::from_env() else {
        return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
    };

    let csrf_state = random_b64(24)?;
    let verifier = random_b64(32)?;
    let challenge = pkce_challenge(&verifier);
    let sealed = s.field_cipher.encode(
        "oauth_state",
        OAUTH_AAD_ID,
        &OAuthCookieState {
            state: csrf_state.clone(),
            verifier,
            expires_at: now() + OAUTH_STATE_TTL_SECS,
        },
    )?;

    let secure = if s.secure_cookies { "; Secure" } else { "" };
    let cookie_val = format!(
        "{OAUTH_STATE_COOKIE}={}; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age={OAUTH_STATE_TTL_SECS}{secure}",
        ENCODING.encode(sealed)
    );

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        url_encode(&cfg.client_id),
        url_encode(&cfg.redirect_uri),
        url_encode(&csrf_state),
        url_encode(&challenge),
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie_val)
            .map_err(|_| ApiError::bad("Invalid OAuth cookie header"))?,
    );
    headers.insert(
        LOCATION,
        HeaderValue::from_str(&auth_url).map_err(|_| ApiError::bad("Invalid Google OAuth URL"))?,
    );
    Ok((StatusCode::FOUND, headers).into_response())
}

pub async fn google_callback(
    State(s): State<App>,
    headers: HeaderMap,
    Query(q): Query<GoogleCallbackQuery>,
) -> Result<Response> {
    let Some(cfg) = GoogleOAuthConfig::from_env() else {
        return Ok(StatusCode::SERVICE_UNAVAILABLE.into_response());
    };

    if q.error.is_some() {
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Google sign-in was cancelled.",
        ));
    }

    let Some(code) = q.code.as_deref() else {
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Missing authorization code from Google.",
        ));
    };
    let Some(returned_state) = q.state.as_deref() else {
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Missing OAuth state parameter.",
        ));
    };

    let raw_cookie = crate::sessions::cookie(&headers, OAUTH_STATE_COOKIE).ok_or_else(|| {
        ApiError::bad("Missing or expired Google sign-in session cookie; please retry.")
    })?;
    let sealed_bytes = ENCODING
        .decode(raw_cookie)
        .map_err(|_| ApiError::bad("Invalid OAuth state encoding"))?;
    let stored: OAuthCookieState =
        s.field_cipher
            .decode("oauth_state", OAUTH_AAD_ID, &sealed_bytes)?;

    if stored.expires_at <= now() || stored.state != returned_state {
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Google sign-in session expired. Please try again.",
        ));
    }

    let form_body = [
        ("code", code),
        ("client_id", cfg.client_id.as_str()),
        ("client_secret", cfg.client_secret.as_str()),
        ("redirect_uri", cfg.redirect_uri.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", stored.verifier.as_str()),
    ]
    .iter()
    .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
    .collect::<Vec<_>>()
    .join("&");

    let token_start = std::time::Instant::now();
    let token_resp = s
        .client
        .post("https://oauth2.googleapis.com/token")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|err| {
            let outcome = observability::safe_reqwest_error(&err);
            s.telemetry.record_external(
                observability::ExternalProvider::GoogleOauth,
                outcome,
                token_start.elapsed(),
            );
            tracing::warn!(
                outcome = outcome.as_str(),
                "Google OAuth token exchange failed"
            );
            ApiError(
                StatusCode::BAD_GATEWAY,
                "Unable to reach Google OAuth".into(),
            )
        })?;

    if !token_resp.status().is_success() {
        s.telemetry.record_external(
            observability::ExternalProvider::GoogleOauth,
            observability::ExternalOutcome::HttpError,
            token_start.elapsed(),
        );
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Google authorization exchange failed.",
        ));
    }

    let tokens: GoogleTokenResponse = token_resp.json().await.map_err(|_| {
        s.telemetry.record_external(
            observability::ExternalProvider::GoogleOauth,
            observability::ExternalOutcome::DecodeError,
            token_start.elapsed(),
        );
        ApiError(
            StatusCode::BAD_GATEWAY,
            "Invalid Google token payload".into(),
        )
    })?;
    s.telemetry.record_external(
        observability::ExternalProvider::GoogleOauth,
        observability::ExternalOutcome::Ok,
        token_start.elapsed(),
    );

    let info_start = std::time::Instant::now();
    let userinfo_resp = s
        .client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&tokens.access_token)
        .send()
        .await
        .map_err(|err| {
            let outcome = observability::safe_reqwest_error(&err);
            s.telemetry.record_external(
                observability::ExternalProvider::GoogleOauth,
                outcome,
                info_start.elapsed(),
            );
            tracing::warn!(outcome = outcome.as_str(), "Google OAuth userinfo failed");
            ApiError(
                StatusCode::BAD_GATEWAY,
                "Unable to verify Google profile".into(),
            )
        })?;

    if !userinfo_resp.status().is_success() {
        s.telemetry.record_external(
            observability::ExternalProvider::GoogleOauth,
            observability::ExternalOutcome::HttpError,
            info_start.elapsed(),
        );
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Unable to read verified Google profile.",
        ));
    }

    let info: GoogleUserInfo = userinfo_resp.json().await.map_err(|_| {
        s.telemetry.record_external(
            observability::ExternalProvider::GoogleOauth,
            observability::ExternalOutcome::DecodeError,
            info_start.elapsed(),
        );
        ApiError(
            StatusCode::BAD_GATEWAY,
            "Invalid Google userinfo JSON".into(),
        )
    })?;
    s.telemetry.record_external(
        observability::ExternalProvider::GoogleOauth,
        observability::ExternalOutcome::Ok,
        info_start.elapsed(),
    );

    if !info.email_verified {
        return Ok(redirect_with_error(
            &cfg.web_redirect_base,
            "Your Google account email must be verified before signing in.",
        ));
    }

    let normalized_email = crate::auth::normalize_email(&info.email)?;
    let display_name = info
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| n.len() >= 2 && n.len() <= 100)
        .unwrap_or("Suki Customer");

    let mut tx = s.db.begin().await?;
    let by_sub: Option<(String, String, String, String)> =
        sqlx::query_as("SELECT id,status,role,email FROM users WHERE google_sub=? FOR UPDATE")
            .bind(&info.sub)
            .fetch_optional(&mut *tx)
            .await?;

    let uid = if let Some((id, status, role, stored_email)) = by_sub {
        crate::auth::check_account_status(&status)?;
        s.admin_emails.check(&role, &stored_email)?;
        id
    } else {
        let by_email: Option<(String, String, String, String, bool)> = sqlx::query_as(
            "SELECT id,status,role,email,email_verified FROM users WHERE email=? FOR UPDATE",
        )
        .bind(&normalized_email)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some((id, status, role, stored_email, email_verified)) = by_email {
            crate::auth::check_account_status(&status)?;
            s.admin_emails.check(&role, &stored_email)?;
            if !email_verified {
                return Ok(redirect_with_error(
                    &cfg.web_redirect_base,
                    "Sign in with your password before linking Google to this existing account.",
                ));
            }
            sqlx::query("UPDATE users SET google_sub=?, email_verified=TRUE WHERE id=?")
                .bind(&info.sub)
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            id
        } else {
            let new_id = id();
            let unusable_secret = random_b64(32)?;
            let unusable_hash = crate::auth::password_hash(unusable_secret).await?;
            sqlx::query(
                "INSERT INTO users(id,name,email,phone,password_hash,google_sub,email_verified,role,status,created_at) VALUES(?,?,?,'',?,?,TRUE,?,?,?)",
            )
            .bind(&new_id)
            .bind(display_name)
            .bind(&normalized_email)
            .bind(unusable_hash)
            .bind(&info.sub)
            .bind(Role::Customer.as_str())
            .bind(AccountStatus::Active.as_str())
            .bind(now())
            .execute(&mut *tx)
            .await?;
            new_id
        }
    };
    tx.commit().await?;

    let attempt_key = hash(&normalized_email);
    let session_resp = crate::sessions::issue(&s, &uid, &headers, &attempt_key).await?;
    let mut out_headers = HeaderMap::new();
    for val in session_resp.headers().get_all(SET_COOKIE) {
        if let Ok(raw) = val.to_str() {
            let rewritten = raw.replacen("; Path=/api/auth;", "; Path=/;", 1);
            if let Ok(hv) = HeaderValue::from_str(&rewritten) {
                out_headers.append(SET_COOKIE, hv);
                continue;
            }
        }
        out_headers.append(SET_COOKIE, val.clone());
    }
    let secure = if s.secure_cookies { "; Secure" } else { "" };
    if let Ok(clear_cookie) = HeaderValue::from_str(&format!(
        "{OAUTH_STATE_COOKIE}=; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    )) {
        out_headers.append(SET_COOKIE, clear_cookie);
    }
    let account_url = format!("{}/account", cfg.web_redirect_base);
    out_headers.insert(
        LOCATION,
        HeaderValue::from_str(&account_url)
            .map_err(|_| ApiError::bad("Invalid redirect destination"))?,
    );
    Ok((StatusCode::SEE_OTHER, out_headers).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_sha256_url_safe_base64() {
        let challenge = pkce_challenge("test-verifier-123");
        assert!(!challenge.contains('='));
        assert!(!challenge.contains('+'));
        assert!(!challenge.contains('/'));
        assert_eq!(challenge.len(), 43);
    }
}
