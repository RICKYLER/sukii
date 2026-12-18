use crate::{
    ApiError, Result,
    observability::{ExternalOutcome, ExternalProvider, Telemetry, redact_sensitive},
};
use aws_sdk_s3::{
    Client,
    config::{BehaviorVersion, Credentials, Region},
    primitives::ByteStream,
};
use axum::http::StatusCode;
use std::{sync::Arc, time::Instant};

#[derive(Clone)]
pub struct R2 {
    client: Client,
    bucket: String,
    public_url: String,
    private_bucket: Option<String>,
    telemetry: Option<Arc<Telemetry>>,
}

impl R2 {
    pub fn from_env() -> std::result::Result<Option<Self>, Box<dyn std::error::Error>> {
        let values = [
            "R2_ACCOUNT_ID",
            "R2_ACCESS_KEY_ID",
            "R2_SECRET_ACCESS_KEY",
            "R2_BUCKET_NAME",
            "R2_PUBLIC_DOMAIN",
        ]
        .map(std::env::var);
        let private_requested = std::env::var_os("R2_PRIVATE_BUCKET_NAME").is_some();
        if values
            .iter()
            .all(|v| matches!(v, Err(std::env::VarError::NotPresent)))
        {
            if private_requested {
                return Err(
                    "R2_PRIVATE_BUCKET_NAME requires complete base R2 configuration".into(),
                );
            }
            return Ok(None);
        }
        let [account, access, secret, bucket, public] = values;
        let (account, access, secret, bucket, public) =
            (account?, access?, secret?, bucket?, public?);
        if account.is_empty()
            || !account.chars().all(|c| c.is_ascii_alphanumeric())
            || access.is_empty()
            || secret.is_empty()
            || bucket.is_empty()
            || !bucket
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        {
            return Err("Invalid R2 configuration".into());
        }
        let public = reqwest::Url::parse(&public)?;
        if public.scheme() != "https"
            || public.host_str().is_none()
            || !public.username().is_empty()
            || public.password().is_some()
            || public.query().is_some()
            || public.fragment().is_some()
            || public.path() != "/"
        {
            return Err("R2_PUBLIC_DOMAIN must be an HTTPS origin without a path".into());
        }
        let endpoint = std::env::var("R2_ENDPOINT_URL")
            .unwrap_or_else(|_| format!("https://{account}.r2.cloudflarestorage.com"));
        let endpoint_url = reqwest::Url::parse(&endpoint)?;
        if endpoint_url.host_str().is_none()
            || !endpoint_url.username().is_empty()
            || endpoint_url.password().is_some()
            || endpoint_url.query().is_some()
            || endpoint_url.fragment().is_some()
            || endpoint_url.path() != "/"
        {
            return Err("Invalid R2 endpoint".into());
        }
        if endpoint_url.scheme() != "https"
            && !(endpoint_url.scheme() == "http"
                && matches!(
                    endpoint_url.host_str(),
                    Some("127.0.0.1" | "localhost" | "[::1]")
                ))
        {
            return Err("R2 endpoint must use HTTPS except for loopback testing".into());
        }
        let private_bucket = match std::env::var("R2_PRIVATE_BUCKET_NAME") {
            Ok(name)
                if !name.is_empty()
                    && name.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.'
                    }) =>
            {
                Some(name)
            }
            Ok(_) => return Err("Invalid R2_PRIVATE_BUCKET_NAME".into()),
            Err(std::env::VarError::NotPresent) => None,
            Err(error) => return Err(error.into()),
        };
        if private_bucket.as_deref() == Some(bucket.as_str()) {
            return Err("R2_PRIVATE_BUCKET_NAME must be different from R2_BUCKET_NAME".into());
        }
        let mut storage = Self::new(&endpoint, &bucket, &public, &access, &secret)?;
        storage.private_bucket = private_bucket;
        Ok(Some(storage))
    }

    pub fn new(
        endpoint: &str,
        bucket: &str,
        public: &reqwest::Url,
        access: &str,
        secret: &str,
    ) -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let config = aws_sdk_s3::Config::builder()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new("auto"))
            .credentials_provider(Credentials::new(
                access.to_owned(),
                secret.to_owned(),
                None,
                None,
                "suki-r2",
            ))
            .endpoint_url(endpoint.to_owned())
            .force_path_style(true)
            .timeout_config(
                aws_sdk_s3::config::timeout::TimeoutConfig::builder()
                    .connect_timeout(std::time::Duration::from_secs(5))
                    .operation_timeout(std::time::Duration::from_secs(20))
                    .operation_attempt_timeout(std::time::Duration::from_secs(10))
                    .build(),
            )
            .build();
        Ok(Self {
            client: Client::from_conf(config),
            bucket: bucket.to_owned(),
            public_url: public.as_str().trim_end_matches('/').to_owned(),
            private_bucket: None,
            telemetry: None,
        })
    }

    pub fn set_telemetry(&mut self, telemetry: Arc<Telemetry>) {
        self.telemetry = Some(telemetry);
    }

    pub fn has_private_bucket(&self) -> bool {
        self.private_bucket.is_some()
    }

    pub async fn put_private(&self, key: &str, data: Vec<u8>) -> Result<()> {
        let bucket = self.private_bucket.as_deref().ok_or(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Private photo storage is not configured".into(),
        ))?;
        let start = Instant::now();
        let res = self
            .client
            .put_object()
            .bucket(bucket)
            .key(key)
            .content_type("image/jpeg")
            .cache_control("private, no-store")
            .body(ByteStream::from(data))
            .send()
            .await;
        if let Some(telemetry) = &self.telemetry {
            telemetry.record_external(
                ExternalProvider::R2Private,
                if res.is_ok() {
                    ExternalOutcome::Ok
                } else {
                    ExternalOutcome::HttpError
                },
                start.elapsed(),
            );
        }
        res.map_err(|error| {
            tracing::error!(error = %redact_sensitive(&error.to_string()), "Private R2 upload failed");
            ApiError(
                StatusCode::BAD_GATEWAY,
                "Private image storage unavailable".into(),
            )
        })?;
        Ok(())
    }

    pub async fn get_private(&self, key: &str) -> Result<Vec<u8>> {
        let bucket = self.private_bucket.as_deref().ok_or(ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Private photo storage is not configured".into(),
        ))?;
        self.get_from_bucket(bucket, key, ExternalProvider::R2Private)
            .await
    }

    pub async fn put(&self, key: &str, data: Vec<u8>) -> Result<String> {
        let start = Instant::now();
        let res = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type("image/jpeg")
            .cache_control("public, max-age=31536000, immutable")
            .body(ByteStream::from(data))
            .send()
            .await;
        if let Some(telemetry) = &self.telemetry {
            telemetry.record_external(
                ExternalProvider::R2Public,
                if res.is_ok() {
                    ExternalOutcome::Ok
                } else {
                    ExternalOutcome::HttpError
                },
                start.elapsed(),
            );
        }
        res.map_err(|error| {
            tracing::error!(error = %redact_sensitive(&error.to_string()), "R2 upload failed");
            ApiError(StatusCode::BAD_GATEWAY, "Image storage unavailable".into())
        })?;
        Ok(format!("{}/{key}", self.public_url))
    }

    pub async fn get(&self, key: &str) -> Result<Vec<u8>> {
        self.get_from_bucket(&self.bucket, key, ExternalProvider::R2Public)
            .await
    }

    async fn get_from_bucket(
        &self,
        bucket: &str,
        key: &str,
        provider: ExternalProvider,
    ) -> Result<Vec<u8>> {
        let start = Instant::now();
        let object = self
            .client
            .get_object()
            .bucket(bucket)
            .key(key)
            .send()
            .await
            .map_err(|error| {
                if let Some(telemetry) = &self.telemetry {
                    telemetry.record_external(
                        provider,
                        ExternalOutcome::HttpError,
                        start.elapsed(),
                    );
                }
                tracing::error!(error = %redact_sensitive(&error.to_string()), "R2 read failed");
                ApiError(StatusCode::BAD_GATEWAY, "Image storage unavailable".into())
            })?;
        let content_length = object.content_length();
        collect_bounded_body(
            object.body,
            content_length,
            self.telemetry.as_deref(),
            provider,
            start,
        )
        .await
    }
}

async fn collect_bounded_body(
    mut stream: ByteStream,
    content_length: Option<i64>,
    telemetry: Option<&Telemetry>,
    provider: ExternalProvider,
    start: Instant,
) -> Result<Vec<u8>> {
    // Re-encoded uploads are limited to 5 MiB; never buffer unbounded remote objects.
    if content_length.is_none_or(|length| !(0..=5 * 1024 * 1024).contains(&length)) {
        if let Some(t) = telemetry {
            t.record_external(provider, ExternalOutcome::DecodeError, start.elapsed());
        }
        return Err(ApiError(
            StatusCode::BAD_GATEWAY,
            "Invalid stored image".into(),
        ));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.try_next().await.map_err(|error| {
        if let Some(t) = telemetry {
            t.record_external(provider, ExternalOutcome::NetworkError, start.elapsed());
        }
        tracing::error!(error = %redact_sensitive(&error.to_string()), "R2 stream read failed");
        ApiError(StatusCode::BAD_GATEWAY, "Image storage unavailable".into())
    })? {
        if bytes.len().saturating_add(chunk.len()) > 5 * 1024 * 1024 {
            if let Some(t) = telemetry {
                t.record_external(provider, ExternalOutcome::DecodeError, start.elapsed());
            }
            return Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "Invalid stored image".into(),
            ));
        }
        bytes.extend_from_slice(&chunk);
    }
    if let Some(t) = telemetry {
        t.record_external(provider, ExternalOutcome::Ok, start.elapsed());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn body_stream_records_ok_after_eof_and_network_error_on_mid_stream_failure() {
        let ok_telemetry = Telemetry::new();
        let body = ByteStream::from_static(b"hello-r2");
        let got = collect_bounded_body(
            body,
            Some(8),
            Some(&ok_telemetry),
            ExternalProvider::R2Public,
            Instant::now(),
        )
        .await
        .expect("complete stream succeeds");
        assert_eq!(got, b"hello-r2");
        let prom_ok = ok_telemetry.render_prometheus(None);
        assert!(
            prom_ok.contains("suki_external_calls_total{provider=\"r2_public\",outcome=\"ok\"} 1")
        );

        let err_telemetry = Telemetry::new();
        let failing_stream = futures_util::stream::iter([Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "truncated R2 stream",
        ))]);
        let failing_body = ByteStream::new(aws_sdk_s3::primitives::SdkBody::from_body_1_x(
            http_body_util::StreamBody::new(failing_stream),
        ));
        let err = collect_bounded_body(
            failing_body,
            Some(1024),
            Some(&err_telemetry),
            ExternalProvider::R2Public,
            Instant::now(),
        )
        .await
        .expect_err("broken stream must fail");
        assert_eq!(err.0, StatusCode::BAD_GATEWAY);
        let prom_err = err_telemetry.render_prometheus(None);
        assert!(
            prom_err.contains(
                "suki_external_calls_total{provider=\"r2_public\",outcome=\"network_error\"} 1"
            ),
            "expected network_error in {prom_err}"
        );
        assert!(
            !prom_err.contains("outcome=\"ok\""),
            "broken stream must never record ok: {prom_err}"
        );
    }
}
