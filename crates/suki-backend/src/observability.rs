use crate::{ApiError, App, Response, Result};
use axum::{
    Json,
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::IntoResponse,
};
use serde::Serialize;
use serde_json::{Map, Value, json};
use sqlx::{MySql, MySqlPool, Transaction};
use std::{
    collections::BTreeMap,
    fmt::{self, Write as _},
    sync::{
        Arc, OnceLock, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tracing::{Event, Instrument as _, Subscriber, field::Visit};
use tracing_subscriber::{
    EnvFilter,
    fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields, format::Writer},
    registry::LookupSpan,
};

pub static REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");
const MAX_TRACKED_ROUTES: usize = 128;
const LATENCY_BUCKETS_SECS: [f64; 11] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0,
];

#[derive(Clone, Debug)]
pub struct RequestId(pub String);

#[derive(Clone, Default)]
struct RouteSlot(Arc<OnceLock<String>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    Validation,
    Auth,
    Forbidden,
    NotFound,
    Conflict,
    RateLimited,
    DependencyUnavailable,
    Internal,
}

impl ErrorCategory {
    pub const ALL: [Self; 8] = [
        Self::Validation,
        Self::Auth,
        Self::Forbidden,
        Self::NotFound,
        Self::Conflict,
        Self::RateLimited,
        Self::DependencyUnavailable,
        Self::Internal,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Validation => "validation",
            Self::Auth => "auth",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::Conflict => "conflict",
            Self::RateLimited => "rate_limited",
            Self::DependencyUnavailable => "dependency_unavailable",
            Self::Internal => "internal",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Validation => 0,
            Self::Auth => 1,
            Self::Forbidden => 2,
            Self::NotFound => 3,
            Self::Conflict => 4,
            Self::RateLimited => 5,
            Self::DependencyUnavailable => 6,
            Self::Internal => 7,
        }
    }

    pub fn from_status(status: StatusCode) -> Option<Self> {
        let code = status.as_u16();
        if code < 400 {
            return None;
        }
        Some(match code {
            401 => Self::Auth,
            403 => Self::Forbidden,
            404 | 410 => Self::NotFound,
            409 => Self::Conflict,
            429 => Self::RateLimited,
            502..=504 => Self::DependencyUnavailable,
            500..=599 => Self::Internal,
            _ => Self::Validation,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderOp {
    Checkout,
    PaymentSubmit,
    PaymentVerify,
    Reconcile,
    Cancel,
    AdjustmentDecide,
    SubstitutionDecide,
    CashCollection,
    VendorSettlement,
    RefundProcess,
    IntegrityCheck,
}

impl OrderOp {
    const ALL: [Self; 11] = [
        Self::Checkout,
        Self::PaymentSubmit,
        Self::PaymentVerify,
        Self::Reconcile,
        Self::Cancel,
        Self::AdjustmentDecide,
        Self::SubstitutionDecide,
        Self::CashCollection,
        Self::VendorSettlement,
        Self::RefundProcess,
        Self::IntegrityCheck,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Checkout => "checkout",
            Self::PaymentSubmit => "payment_submit",
            Self::PaymentVerify => "payment_verify",
            Self::Reconcile => "reconcile",
            Self::Cancel => "cancel",
            Self::AdjustmentDecide => "adjustment_decide",
            Self::SubstitutionDecide => "substitution_decide",
            Self::CashCollection => "cash_collection",
            Self::VendorSettlement => "vendor_settlement",
            Self::RefundProcess => "refund_process",
            Self::IntegrityCheck => "integrity_check",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpOutcome {
    Ok,
    Conflict,
    Validation,
    DependencyError,
    Internal,
}

impl OpOutcome {
    const ALL: [Self; 5] = [
        Self::Ok,
        Self::Conflict,
        Self::Validation,
        Self::DependencyError,
        Self::Internal,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Conflict => "conflict",
            Self::Validation => "validation",
            Self::DependencyError => "dependency_error",
            Self::Internal => "internal",
        }
    }

    pub fn from_api_error(err: &ApiError) -> Self {
        match err.0.as_u16() {
            409 => Self::Conflict,
            502..=504 => Self::DependencyError,
            500..=599 => Self::Internal,
            _ => Self::Validation,
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalProvider {
    GoogleRoutes,
    R2Public,
    R2Private,
    ResendEmail,
    GoogleOauth,
}

impl ExternalProvider {
    const ALL: [Self; 5] = [
        Self::GoogleRoutes,
        Self::R2Public,
        Self::R2Private,
        Self::ResendEmail,
        Self::GoogleOauth,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GoogleRoutes => "google_routes",
            Self::R2Public => "r2_public",
            Self::R2Private => "r2_private",
            Self::ResendEmail => "resend_email",
            Self::GoogleOauth => "google_oauth",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalOutcome {
    Ok,
    HttpError,
    Timeout,
    NetworkError,
    DecodeError,
}

impl ExternalOutcome {
    const ALL: [Self; 5] = [
        Self::Ok,
        Self::HttpError,
        Self::Timeout,
        Self::NetworkError,
        Self::DecodeError,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::HttpError => "http_error",
            Self::Timeout => "timeout",
            Self::NetworkError => "network_error",
            Self::DecodeError => "decode_error",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerJob {
    Argon2Hash,
    Argon2Verify,
    ImageSanitize,
    WsHeartbeat,
    WsBroadcastLag,
}

impl WorkerJob {
    const ALL: [Self; 5] = [
        Self::Argon2Hash,
        Self::Argon2Verify,
        Self::ImageSanitize,
        Self::WsHeartbeat,
        Self::WsBroadcastLag,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Argon2Hash => "argon2_hash",
            Self::Argon2Verify => "argon2_verify",
            Self::ImageSanitize => "image_sanitize",
            Self::WsHeartbeat => "ws_heartbeat",
            Self::WsBroadcastLag => "ws_broadcast_lag",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerOutcome {
    Ok,
    Rejected,
    Failed,
}

impl WorkerOutcome {
    const ALL: [Self; 3] = [Self::Ok, Self::Rejected, Self::Failed];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Rejected => "rejected",
            Self::Failed => "failed",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WsChannel {
    OrderChat,
    Tracking,
    AppEvents,
}

impl WsChannel {
    const ALL: [Self; 3] = [Self::OrderChat, Self::Tracking, Self::AppEvents];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OrderChat => "order_chat",
            Self::Tracking => "tracking",
            Self::AppEvents => "app_events",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbOp {
    BeginTx,
    Query,
    UniqueViolation,
    Acquire,
    HealthCheck,
}

impl DbOp {
    const ALL: [Self; 5] = [
        Self::BeginTx,
        Self::Query,
        Self::UniqueViolation,
        Self::Acquire,
        Self::HealthCheck,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BeginTx => "begin_tx",
            Self::Query => "query",
            Self::UniqueViolation => "unique_violation",
            Self::Acquire => "acquire",
            Self::HealthCheck => "health_check",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Default)]
struct Histogram {
    buckets: [AtomicU64; 12],
    sum_micros: AtomicU64,
    count: AtomicU64,
}

impl Histogram {
    fn observe(&self, duration: Duration) {
        let secs = duration.as_secs_f64();
        let idx = LATENCY_BUCKETS_SECS
            .iter()
            .position(|&le| secs <= le)
            .unwrap_or(LATENCY_BUCKETS_SECS.len());
        self.buckets[idx].fetch_add(1, Ordering::Relaxed);
        let micros = duration.as_micros().min(u64::MAX as u128) as u64;
        self.sum_micros.fetch_add(micros, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    fn render(&self, out: &mut String, metric: &str, labels: &str) {
        let mut cumulative = 0_u64;
        let prefix = if labels.is_empty() {
            String::new()
        } else {
            format!("{labels},")
        };
        for (idx, le) in LATENCY_BUCKETS_SECS.iter().enumerate() {
            cumulative += self.buckets[idx].load(Ordering::Relaxed);
            let _ = writeln!(out, "{metric}_bucket{{{prefix}le=\"{le}\"}} {cumulative}");
        }
        cumulative += self.buckets[LATENCY_BUCKETS_SECS.len()].load(Ordering::Relaxed);
        let _ = writeln!(out, "{metric}_bucket{{{prefix}le=\"+Inf\"}} {cumulative}");
        let sum = self.sum_micros.load(Ordering::Relaxed) as f64 / 1_000_000.0;
        let count = self.count.load(Ordering::Relaxed);
        if labels.is_empty() {
            let _ = writeln!(out, "{metric}_sum {sum:.6}");
            let _ = writeln!(out, "{metric}_count {count}");
        } else {
            let _ = writeln!(out, "{metric}_sum{{{labels}}} {sum:.6}");
            let _ = writeln!(out, "{metric}_count{{{labels}}} {count}");
        }
    }
}

#[derive(Default)]
struct RouteStats {
    status_classes: [AtomicU64; 5], // 1xx, 2xx, 3xx, 4xx, 5xx
    errors: [AtomicU64; 8],
    duration: Histogram,
}

#[derive(Default)]
pub struct Telemetry {
    routes: RwLock<BTreeMap<(String, String), Arc<RouteStats>>>,
    db_acquire: Histogram,
    db_acquire_errors: AtomicU64,
    db_health: Histogram,
    db_errors: [AtomicU64; 5],
    order_ops: [[AtomicU64; 5]; 11],
    external_calls: [[AtomicU64; 5]; 5],
    external_durations: [Histogram; 5],
    worker_runs: [[AtomicU64; 3]; 5],
    worker_durations: [Histogram; 5],
    ws_active: [AtomicU64; 3],
}

impl Telemetry {
    pub fn new() -> Self {
        Self::default()
    }

    fn route_stats(&self, method: &str, route: &str) -> Arc<RouteStats> {
        let key = (method.to_owned(), route.to_owned());
        if let Ok(guard) = self.routes.read()
            && let Some(stats) = guard.get(&key)
        {
            return stats.clone();
        }
        if let Ok(mut guard) = self.routes.write() {
            if let Some(stats) = guard.get(&key) {
                return stats.clone();
            }
            if guard.len() >= MAX_TRACKED_ROUTES {
                let overflow_key = (method.to_owned(), "other".to_owned());
                return guard
                    .entry(overflow_key)
                    .or_insert_with(|| Arc::new(RouteStats::default()))
                    .clone();
            }
            return guard
                .entry(key)
                .or_insert_with(|| Arc::new(RouteStats::default()))
                .clone();
        }
        Arc::new(RouteStats::default())
    }

    pub fn record_http(
        &self,
        method: &str,
        route: &str,
        status: StatusCode,
        duration: Duration,
        category: Option<ErrorCategory>,
    ) {
        let stats = self.route_stats(method, route);
        let class_idx = match status.as_u16() {
            100..=199 => 0,
            200..=299 => 1,
            300..=399 => 2,
            400..=499 => 3,
            _ => 4,
        };
        stats.status_classes[class_idx].fetch_add(1, Ordering::Relaxed);
        stats.duration.observe(duration);
        if let Some(cat) = category.or_else(|| ErrorCategory::from_status(status)) {
            stats.errors[cat.index()].fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn record_db_acquire(&self, duration: Duration, ok: bool) {
        self.db_acquire.observe(duration);
        if !ok {
            self.db_acquire_errors.fetch_add(1, Ordering::Relaxed);
            self.record_db_error(DbOp::Acquire);
        }
    }

    pub fn record_db_health(&self, duration: Duration, ok: bool) {
        self.db_health.observe(duration);
        if !ok {
            self.record_db_error(DbOp::HealthCheck);
        }
    }

    pub fn record_db_error(&self, op: DbOp) {
        self.db_errors[op.index()].fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_order_op(&self, op: OrderOp, outcome: OpOutcome) {
        self.order_ops[op.index()][outcome.index()].fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_external(
        &self,
        provider: ExternalProvider,
        outcome: ExternalOutcome,
        duration: Duration,
    ) {
        self.external_calls[provider.index()][outcome.index()].fetch_add(1, Ordering::Relaxed);
        self.external_durations[provider.index()].observe(duration);
    }

    pub fn record_worker(&self, job: WorkerJob, outcome: WorkerOutcome, duration: Duration) {
        self.worker_runs[job.index()][outcome.index()].fetch_add(1, Ordering::Relaxed);
        self.worker_durations[job.index()].observe(duration);
    }

    pub fn ws_opened(&self, channel: WsChannel) -> WsConnectionGuard<'_> {
        self.ws_active[channel.index()].fetch_add(1, Ordering::Relaxed);
        WsConnectionGuard {
            telemetry: self,
            channel,
        }
    }

    pub fn render_prometheus(&self, db: Option<&MySqlPool>) -> String {
        let mut out = String::with_capacity(4096);

        let _ = writeln!(
            out,
            "# HELP suki_http_requests_total Total HTTP requests by method, route, and status class."
        );
        let _ = writeln!(out, "# TYPE suki_http_requests_total counter");
        let routes_snapshot: Vec<((String, String), Arc<RouteStats>)> = self
            .routes
            .read()
            .map(|guard| guard.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();

        for ((method, route), stats) in &routes_snapshot {
            for (idx, class) in ["1xx", "2xx", "3xx", "4xx", "5xx"].iter().enumerate() {
                let val = stats.status_classes[idx].load(Ordering::Relaxed);
                if val > 0 {
                    let _ = writeln!(
                        out,
                        "suki_http_requests_total{{method=\"{method}\",route=\"{route}\",status_class=\"{class}\"}} {val}"
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP suki_http_errors_total Total HTTP errors by route and bounded error category."
        );
        let _ = writeln!(out, "# TYPE suki_http_errors_total counter");
        for ((_, route), stats) in &routes_snapshot {
            for cat in ErrorCategory::ALL {
                let val = stats.errors[cat.index()].load(Ordering::Relaxed);
                if val > 0 {
                    let _ = writeln!(
                        out,
                        "suki_http_errors_total{{route=\"{route}\",category=\"{}\"}} {val}",
                        cat.as_str()
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP suki_http_request_duration_seconds HTTP request latency histogram in seconds."
        );
        let _ = writeln!(out, "# TYPE suki_http_request_duration_seconds histogram");
        for ((method, route), stats) in &routes_snapshot {
            let labels = format!("method=\"{method}\",route=\"{route}\"");
            stats
                .duration
                .render(&mut out, "suki_http_request_duration_seconds", &labels);
        }

        if let Some(pool) = db {
            let size = pool.size() as u64;
            let idle = pool.num_idle() as u64;
            let active = size.saturating_sub(idle);
            let max = pool.options().get_max_connections() as u64;
            let _ = writeln!(
                out,
                "# HELP suki_db_pool_connections MariaDB connection pool gauge."
            );
            let _ = writeln!(out, "# TYPE suki_db_pool_connections gauge");
            let _ = writeln!(out, "suki_db_pool_connections{{state=\"active\"}} {active}");
            let _ = writeln!(out, "suki_db_pool_connections{{state=\"idle\"}} {idle}");
            let _ = writeln!(out, "suki_db_pool_connections{{state=\"max\"}} {max}");
        }

        let _ = writeln!(
            out,
            "# HELP suki_db_acquire_duration_seconds Database transaction/connection acquire wait time."
        );
        let _ = writeln!(out, "# TYPE suki_db_acquire_duration_seconds histogram");
        self.db_acquire
            .render(&mut out, "suki_db_acquire_duration_seconds", "");

        let _ = writeln!(
            out,
            "# HELP suki_db_acquire_errors_total Total failed database pool acquires."
        );
        let _ = writeln!(out, "# TYPE suki_db_acquire_errors_total counter");
        let _ = writeln!(
            out,
            "suki_db_acquire_errors_total {}",
            self.db_acquire_errors.load(Ordering::Relaxed)
        );

        let _ = writeln!(
            out,
            "# HELP suki_db_health_check_duration_seconds Readiness database probe latency."
        );
        let _ = writeln!(
            out,
            "# TYPE suki_db_health_check_duration_seconds histogram"
        );
        self.db_health
            .render(&mut out, "suki_db_health_check_duration_seconds", "");

        let _ = writeln!(
            out,
            "# HELP suki_db_errors_total Total database errors by operation."
        );
        let _ = writeln!(out, "# TYPE suki_db_errors_total counter");
        for op in DbOp::ALL {
            let val = self.db_errors[op.index()].load(Ordering::Relaxed);
            let _ = writeln!(out, "suki_db_errors_total{{op=\"{}\"}} {val}", op.as_str());
        }

        let _ = writeln!(
            out,
            "# HELP suki_order_operations_total Order, payment, and integrity operation outcomes."
        );
        let _ = writeln!(out, "# TYPE suki_order_operations_total counter");
        for op in OrderOp::ALL {
            for outcome in OpOutcome::ALL {
                let val = self.order_ops[op.index()][outcome.index()].load(Ordering::Relaxed);
                if val > 0 {
                    let _ = writeln!(
                        out,
                        "suki_order_operations_total{{operation=\"{}\",outcome=\"{}\"}} {val}",
                        op.as_str(),
                        outcome.as_str()
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP suki_external_calls_total External provider call outcomes."
        );
        let _ = writeln!(out, "# TYPE suki_external_calls_total counter");
        for provider in ExternalProvider::ALL {
            for outcome in ExternalOutcome::ALL {
                let val =
                    self.external_calls[provider.index()][outcome.index()].load(Ordering::Relaxed);
                if val > 0 {
                    let _ = writeln!(
                        out,
                        "suki_external_calls_total{{provider=\"{}\",outcome=\"{}\"}} {val}",
                        provider.as_str(),
                        outcome.as_str()
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP suki_external_call_duration_seconds External provider call latency."
        );
        let _ = writeln!(out, "# TYPE suki_external_call_duration_seconds histogram");
        for provider in ExternalProvider::ALL {
            let label = format!("provider=\"{}\"", provider.as_str());
            self.external_durations[provider.index()].render(
                &mut out,
                "suki_external_call_duration_seconds",
                &label,
            );
        }

        let _ = writeln!(
            out,
            "# HELP suki_worker_runs_total Background/blocking worker executions and WebSocket lag events."
        );
        let _ = writeln!(out, "# TYPE suki_worker_runs_total counter");
        for job in WorkerJob::ALL {
            for outcome in WorkerOutcome::ALL {
                let val = self.worker_runs[job.index()][outcome.index()].load(Ordering::Relaxed);
                if val > 0 {
                    let _ = writeln!(
                        out,
                        "suki_worker_runs_total{{job=\"{}\",outcome=\"{}\"}} {val}",
                        job.as_str(),
                        outcome.as_str()
                    );
                }
            }
        }

        let _ = writeln!(
            out,
            "# HELP suki_worker_duration_seconds Background/blocking worker execution duration."
        );
        let _ = writeln!(out, "# TYPE suki_worker_duration_seconds histogram");
        for job in WorkerJob::ALL {
            let label = format!("job=\"{}\"", job.as_str());
            self.worker_durations[job.index()].render(
                &mut out,
                "suki_worker_duration_seconds",
                &label,
            );
        }

        let _ = writeln!(
            out,
            "# HELP suki_ws_active_connections Current active WebSocket connections by channel."
        );
        let _ = writeln!(out, "# TYPE suki_ws_active_connections gauge");
        for channel in WsChannel::ALL {
            let val = self.ws_active[channel.index()].load(Ordering::Relaxed);
            let _ = writeln!(
                out,
                "suki_ws_active_connections{{channel=\"{}\"}} {val}",
                channel.as_str()
            );
        }

        out
    }

    pub fn summary_json(&self, db: Option<&MySqlPool>) -> Value {
        let mut total_requests = 0_u64;
        let mut total_5xx = 0_u64;
        let mut total_4xx = 0_u64;
        if let Ok(guard) = self.routes.read() {
            for stats in guard.values() {
                total_requests += (0..5)
                    .map(|idx| stats.status_classes[idx].load(Ordering::Relaxed))
                    .sum::<u64>();
                total_4xx += stats.status_classes[3].load(Ordering::Relaxed);
                total_5xx += stats.status_classes[4].load(Ordering::Relaxed);
            }
        }
        let pool = db.map(|pool| {
            let size = pool.size() as u64;
            let idle = pool.num_idle() as u64;
            json!({
                "active": size.saturating_sub(idle),
                "idle": idle,
                "max": pool.options().get_max_connections(),
            })
        });
        let db_errors: BTreeMap<&'static str, u64> = DbOp::ALL
            .iter()
            .filter_map(|op| {
                let count = self.db_errors[op.index()].load(Ordering::Relaxed);
                (count > 0).then_some((op.as_str(), count))
            })
            .collect();
        let order_ops: BTreeMap<&'static str, BTreeMap<&'static str, u64>> = OrderOp::ALL
            .iter()
            .filter_map(|op| {
                let outcomes: BTreeMap<&'static str, u64> = OpOutcome::ALL
                    .iter()
                    .filter_map(|outcome| {
                        let count =
                            self.order_ops[op.index()][outcome.index()].load(Ordering::Relaxed);
                        (count > 0).then_some((outcome.as_str(), count))
                    })
                    .collect();
                (!outcomes.is_empty()).then_some((op.as_str(), outcomes))
            })
            .collect();
        let external_calls: BTreeMap<&'static str, BTreeMap<&'static str, u64>> =
            ExternalProvider::ALL
                .iter()
                .filter_map(|provider| {
                    let outcomes: BTreeMap<&'static str, u64> = ExternalOutcome::ALL
                        .iter()
                        .filter_map(|outcome| {
                            let count = self.external_calls[provider.index()][outcome.index()]
                                .load(Ordering::Relaxed);
                            (count > 0).then_some((outcome.as_str(), count))
                        })
                        .collect();
                    (!outcomes.is_empty()).then_some((provider.as_str(), outcomes))
                })
                .collect();
        let worker_runs: BTreeMap<&'static str, BTreeMap<&'static str, u64>> = WorkerJob::ALL
            .iter()
            .filter_map(|job| {
                let outcomes: BTreeMap<&'static str, u64> = WorkerOutcome::ALL
                    .iter()
                    .filter_map(|outcome| {
                        let count =
                            self.worker_runs[job.index()][outcome.index()].load(Ordering::Relaxed);
                        (count > 0).then_some((outcome.as_str(), count))
                    })
                    .collect();
                (!outcomes.is_empty()).then_some((job.as_str(), outcomes))
            })
            .collect();
        json!({
            "http": {
                "requests_total": total_requests,
                "errors_4xx": total_4xx,
                "errors_5xx": total_5xx,
            },
            "db_pool": pool,
            "db_acquire_errors": self.db_acquire_errors.load(Ordering::Relaxed),
            "db_errors": db_errors,
            "order_ops": order_ops,
            "external_calls": external_calls,
            "worker_runs": worker_runs,
            "ws_active": {
                "order_chat": self.ws_active[WsChannel::OrderChat.index()].load(Ordering::Relaxed),
                "tracking": self.ws_active[WsChannel::Tracking.index()].load(Ordering::Relaxed),
                "app_events": self.ws_active[WsChannel::AppEvents.index()].load(Ordering::Relaxed),
            }
        })
    }
}

pub struct WsConnectionGuard<'a> {
    telemetry: &'a Telemetry,
    channel: WsChannel,
}

impl Drop for WsConnectionGuard<'_> {
    fn drop(&mut self) {
        self.telemetry.ws_active[self.channel.index()].fetch_sub(1, Ordering::Relaxed);
    }
}

pub async fn begin_tx<'a>(
    pool: &'a MySqlPool,
    telemetry: &Telemetry,
) -> std::result::Result<Transaction<'a, MySql>, sqlx::Error> {
    let start = Instant::now();
    let res = pool.begin().await;
    telemetry.record_db_acquire(start.elapsed(), res.is_ok());
    res
}

pub fn record_order_result<T>(telemetry: &Telemetry, op: OrderOp, res: Result<T>) -> Result<T> {
    match &res {
        Ok(_) => telemetry.record_order_op(op, OpOutcome::Ok),
        Err(err) => telemetry.record_order_op(op, OpOutcome::from_api_error(err)),
    }
    res
}

pub fn safe_reqwest_error(err: &reqwest::Error) -> ExternalOutcome {
    if err.is_timeout() {
        ExternalOutcome::Timeout
    } else if err.is_decode() {
        ExternalOutcome::DecodeError
    } else {
        ExternalOutcome::NetworkError
    }
}

pub fn is_valid_request_id(value: &str) -> bool {
    (8..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn sanitize_route_label(matched: Option<&str>) -> String {
    match matched {
        Some(path) if !path.is_empty() && path.len() <= 128 => path.to_owned(),
        _ => "unmatched".to_owned(),
    }
}

pub fn normalize_method(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::PATCH => "PATCH",
        Method::DELETE => "DELETE",
        Method::HEAD => "HEAD",
        Method::OPTIONS => "OPTIONS",
        _ => "OTHER",
    }
}

/// Outer middleware: assigns/propagates bounded `X-Request-Id`, records HTTP SLI metrics, and logs structured summary.
pub async fn http_telemetry(State(s): State<App>, mut req: Request, next: Next) -> Response {
    let start = Instant::now();
    let request_id = req
        .headers()
        .get(&REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .filter(|v| is_valid_request_id(v))
        .map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_owned);
    let method = normalize_method(req.method());
    let slot = RouteSlot::default();
    req.extensions_mut().insert(RequestId(request_id.clone()));
    req.extensions_mut().insert(slot.clone());

    let span = tracing::info_span!(
        "http_request",
        request_id = %request_id,
        method = %method
    );
    let mut response = next.run(req).instrument(span).await;

    let route = sanitize_route_label(slot.0.get().map(String::as_str));
    let status = response.status();
    let elapsed = start.elapsed();
    let category = response
        .extensions()
        .get::<ErrorCategory>()
        .copied()
        .or_else(|| ErrorCategory::from_status(status));

    if let Some(db_op) = response.extensions().get::<DbOp>().copied() {
        s.telemetry.record_db_error(db_op);
    }

    s.telemetry
        .record_http(method, &route, status, elapsed, category);

    if let Ok(header_val) = HeaderValue::from_str(&request_id) {
        response
            .headers_mut()
            .insert(REQUEST_ID_HEADER.clone(), header_val);
    }

    let latency_ms = elapsed.as_millis() as u64;
    if status.is_server_error() {
        tracing::error!(
            request_id = %request_id,
            method = %method,
            route = %route,
            status = status.as_u16(),
            latency_ms,
            error_category = category.map_or("internal", ErrorCategory::as_str),
            "HTTP request failed"
        );
    } else if status.is_client_error() {
        tracing::warn!(
            request_id = %request_id,
            method = %method,
            route = %route,
            status = status.as_u16(),
            latency_ms,
            error_category = category.map_or("validation", ErrorCategory::as_str),
            "HTTP request rejected"
        );
    } else {
        tracing::info!(
            request_id = %request_id,
            method = %method,
            route = %route,
            status = status.as_u16(),
            latency_ms,
            "HTTP request completed"
        );
    }

    response
}

/// Inner route layer: captures Axum's bounded `MatchedPath` template into `RouteSlot`.
pub async fn capture_matched_route(req: Request, next: Next) -> Response {
    if let (Some(slot), Some(matched)) = (
        req.extensions().get::<RouteSlot>(),
        req.extensions().get::<MatchedPath>(),
    ) {
        let _ = slot.0.set(matched.as_str().to_owned());
    }
    next.run(req).await
}

#[derive(Serialize)]
pub struct HealthReport {
    pub status: &'static str,
    pub checks: HealthChecks,
}

#[derive(Serialize)]
pub struct HealthChecks {
    pub database: &'static str,
    pub rate_limiter: &'static str,
    pub media_storage: &'static str,
}

/// Process liveness probe: confirms the HTTP server event loop is responsive without touching DB/external dependencies.
pub async fn liveness() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

/// Verifies media storage availability: writable local dir when local-only, or readable/absent legacy dir when R2 is configured.
async fn check_media_health(media_dir: &std::path::Path, has_r2: bool) -> bool {
    if has_r2 {
        match tokio::fs::read_dir(media_dir).await {
            Ok(_) => true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
        }
    } else {
        tokio::fs::create_dir_all(media_dir).await.is_ok()
    }
}

/// Service readiness probe: fails closed (`503`) if MariaDB, the rate limiter, or required local media storage cannot serve traffic.
pub async fn readiness(State(s): State<App>) -> impl IntoResponse {
    let db_start = Instant::now();
    let db_ok = tokio::time::timeout(
        Duration::from_secs(2),
        sqlx::query("SELECT 1").execute(&s.db),
    )
    .await
    .is_ok_and(|res| res.is_ok());
    s.telemetry.record_db_health(db_start.elapsed(), db_ok);

    let limiter_ok = s.rate_limits.is_healthy();
    let media_ok = check_media_health(&s.media_dir, s.r2.is_some()).await;

    let ready = db_ok && limiter_ok && media_ok;
    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let report = HealthReport {
        status: if ready { "ok" } else { "unavailable" },
        checks: HealthChecks {
            database: if db_ok { "ok" } else { "error" },
            rate_limiter: if limiter_ok { "ok" } else { "error" },
            media_storage: if media_ok { "ok" } else { "error" },
        },
    };
    (status, Json(report))
}

/// Admin-only metrics endpoint returning Prometheus exposition text or JSON summary.
pub async fn admin_metrics(State(s): State<App>, headers: HeaderMap) -> Response {
    let wants_json = headers
        .get(axum::http::header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|accept| accept.contains("application/json"));
    if wants_json {
        return (StatusCode::OK, Json(s.telemetry.summary_json(Some(&s.db)))).into_response();
    }
    let body = s.telemetry.render_prometheus(Some(&s.db));
    (
        StatusCode::OK,
        [(
            axum::http::header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        body,
    )
        .into_response()
}

pub fn validate_metrics_bind_addr(
    value: Option<&str>,
    allow_non_loopback: bool,
) -> std::result::Result<Option<std::net::SocketAddr>, &'static str> {
    let Some(raw) = value.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let addr: std::net::SocketAddr = raw
        .parse()
        .map_err(|_| "METRICS_BIND_ADDR must be a valid IP:port socket address")?;
    if !addr.ip().is_loopback() && !allow_non_loopback {
        return Err(
            "METRICS_BIND_ADDR must be loopback unless SUKI_METRICS_ALLOW_NON_LOOPBACK=true",
        );
    }
    Ok(Some(addr))
}

pub fn metrics_router(s: App) -> axum::Router {
    axum::Router::new()
        .route(
            "/metrics",
            axum::routing::get(|State(state): State<App>| async move {
                let body = state.telemetry.render_prometheus(Some(&state.db));
                (
                    StatusCode::OK,
                    [(
                        axum::http::header::CONTENT_TYPE,
                        "text/plain; version=0.0.4; charset=utf-8",
                    )],
                    body,
                )
            }),
        )
        .with_state(s)
}

/// Redacts credentials, tokens, cookies, contact info, coordinates, and private object keys from arbitrary log text.
pub fn redact_sensitive(input: &str) -> String {
    let mut out = input.to_owned();
    for key in [
        "suki_session=",
        "suki_refresh=",
        "token=",
        "code=",
        "state=",
        "secret=",
        "password=",
        "api_key=",
        "private/",
    ] {
        out = redact_after_prefix(&out, key);
    }
    out = redact_bearer(&out);
    out = redact_emails_and_phones(&out);
    redact_coordinates(&out)
}

fn redact_after_prefix(input: &str, prefix: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let needle = prefix.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find(&needle) {
        let start = cursor + rel;
        let val_start = start + prefix.len();
        out.push_str(&input[cursor..val_start]);
        out.push_str("[REDACTED]");
        let rest = &input[val_start..];
        let end_rel = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '&' | ';' | '"' | '\'' | ',' | ')'))
            .unwrap_or(rest.len());
        cursor = val_start + end_rel;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_bearer(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(rel) = lower[cursor..].find("bearer ") {
        let start = cursor + rel;
        let val_start = start + "bearer ".len();
        out.push_str(&input[cursor..val_start]);
        out.push_str("[REDACTED]");
        let rest = &input[val_start..];
        let end_rel = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';'))
            .unwrap_or(rest.len());
        cursor = val_start + end_rel;
    }
    out.push_str(&input[cursor..]);
    out
}

fn redact_emails_and_phones(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, word) in input.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let trimmed = word.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '(' | ')'));
        if looks_like_email(trimmed) {
            out.push_str(&word.replace(trimmed, "[REDACTED_EMAIL]"));
        } else if looks_like_ph_phone(trimmed) {
            out.push_str(&word.replace(trimmed, "[REDACTED_PHONE]"));
        } else {
            out.push_str(word);
        }
    }
    out
}

fn looks_like_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !s.chars().any(char::is_whitespace)
}

fn looks_like_ph_phone(s: &str) -> bool {
    let digits: String = s.chars().filter(char::is_ascii_digit).collect();
    (s.starts_with("+639") && digits.len() == 12) || (s.starts_with("09") && digits.len() == 11)
}

fn redact_coordinates(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, word) in input.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let trimmed = word.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '(' | ')'));
        if looks_like_coordinate(trimmed) {
            out.push_str(&word.replace(trimmed, "[REDACTED_COORD]"));
        } else {
            out.push_str(word);
        }
    }
    out
}

fn looks_like_coordinate(s: &str) -> bool {
    let unsigned = s.strip_prefix('-').unwrap_or(s);
    let Some((whole, frac)) = unsigned.split_once('.') else {
        return false;
    };
    !whole.is_empty()
        && whole.len() <= 3
        && whole.bytes().all(|b| b.is_ascii_digit())
        && frac.len() >= 4
        && frac.bytes().all(|b| b.is_ascii_digit())
}

struct JsonFieldVisitor {
    fields: Map<String, Value>,
}

impl JsonFieldVisitor {
    fn new() -> Self {
        Self { fields: Map::new() }
    }
}

impl Visit for JsonFieldVisitor {
    fn record_i64(&mut self, field: &tracing::field::Field, value: i64) {
        self.fields
            .insert(field.name().to_owned(), Value::from(value));
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        self.fields
            .insert(field.name().to_owned(), Value::from(value));
    }

    fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
        self.fields
            .insert(field.name().to_owned(), Value::from(value));
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.fields.insert(
            field.name().to_owned(),
            Value::String(redact_sensitive(value)),
        );
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        let rendered = format!("{value:?}");
        self.fields.insert(
            field.name().to_owned(),
            Value::String(redact_sensitive(&rendered)),
        );
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for code in chars.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn parse_formatted_fields(raw: &str, out: &mut Map<String, Value>) {
    let clean = strip_ansi(raw);
    let mut rest = clean.trim();
    while !rest.is_empty() {
        let Some(eq_idx) = rest.find('=') else {
            break;
        };
        let key = rest[..eq_idx].trim();
        let after_eq = rest[eq_idx + 1..].trim_start();
        let (val_raw, next_rest) = if let Some(stripped) = after_eq.strip_prefix('"') {
            let mut end = stripped.len();
            let mut escaped = false;
            for (idx, ch) in stripped.char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
                if ch == '"' {
                    end = idx;
                    break;
                }
            }
            let next = if end < stripped.len() {
                &stripped[end + 1..]
            } else {
                ""
            };
            (&stripped[..end], next.trim_start())
        } else {
            let end = after_eq.find(char::is_whitespace).unwrap_or(after_eq.len());
            (&after_eq[..end], after_eq[end..].trim_start())
        };
        if !key.is_empty() {
            out.entry(key.to_owned())
                .or_insert_with(|| Value::String(redact_sensitive(val_raw)));
        }
        rest = next_rest;
    }
}

pub struct JsonLogFormat;

impl<S, N> FormatEvent<S, N> for JsonLogFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut visitor = JsonFieldVisitor::new();
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                let ext = span.extensions();
                if let Some(formatted) = ext.get::<FormattedFields<N>>() {
                    parse_formatted_fields(&formatted.fields, &mut visitor.fields);
                }
            }
        }
        event.record(&mut visitor);

        let message = visitor
            .fields
            .remove("message")
            .unwrap_or_else(|| Value::String(String::new()));
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let meta = event.metadata();
        let line = json!({
            "timestamp": timestamp,
            "level": meta.level().as_str(),
            "target": meta.target(),
            "message": message,
            "fields": visitor.fields,
        });
        let encoded = serde_json::to_string(&line).map_err(|_| fmt::Error)?;
        writeln!(writer, "{encoded}")
    }
}

pub fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "suki_api=info".into());
    let use_json = std::env::var("SUKI_LOG_FORMAT")
        .is_ok_and(|value| value.trim().eq_ignore_ascii_case("json"));
    if use_json {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .event_format(JsonLogFormat)
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppState, limits::RateLimits};
    use axum::body::Body;
    use http_body_util::BodyExt;
    use sqlx::mysql::MySqlPoolOptions;
    use tower::ServiceExt;

    fn unreachable_app() -> App {
        let db = MySqlPoolOptions::new()
            .acquire_timeout(Duration::from_millis(100))
            .connect_lazy("mysql://user:supersecret@127.0.0.1:1/suki_missing")
            .expect("lazy pool parses");
        Arc::new(AppState {
            db,
            session_key: Arc::new(crate::sessions::SessionKey::from_hex(&"11".repeat(32)).unwrap()),
            rate_limits: Arc::new(RateLimits::default()),
            admin_emails: crate::auth::AdminEmails::default(),
            field_cipher: Arc::new(
                crate::protected::FieldCipher::from_hex(&"22".repeat(32)).unwrap(),
            ),
            integrity_key: suki_shared::crypto::IntegrityKey::from_hex(&"33".repeat(32)).unwrap(),
            client: reqwest::Client::new(),
            secure_cookies: false,
            origin: "http://localhost:3000".into(),
            maps_key: String::new(),
            maps_url: "http://127.0.0.1:1".into(),
            legacy_quotes: false,
            media_dir: std::env::temp_dir().join(format!("suki-obs-{}", crate::id())),
            r2: None,
            events: tokio::sync::broadcast::channel(4).0,
            telemetry: Arc::new(Telemetry::new()),
        })
    }

    #[tokio::test]
    async fn liveness_succeeds_even_when_database_is_unreachable() {
        let app = crate::router(unreachable_app());
        let resp = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let req_id = resp
            .headers()
            .get(&REQUEST_ID_HEADER)
            .and_then(|v| v.to_str().ok())
            .unwrap();
        assert!(is_valid_request_id(req_id));
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["status"], "ok");
    }

    #[tokio::test]
    async fn readiness_fails_closed_without_leaking_db_credentials() {
        let app = crate::router(unreachable_app());
        for path in ["/api/health", "/api/health/ready"] {
            let resp = app
                .clone()
                .oneshot(
                    axum::http::Request::builder()
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
            let bytes = resp.into_body().collect().await.unwrap().to_bytes();
            let text = String::from_utf8_lossy(&bytes);
            assert!(!text.contains("supersecret"), "leaked password in {text}");
            assert!(!text.contains("mysql://"), "leaked DSN in {text}");
            let value: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value["status"], "unavailable");
            assert_eq!(value["checks"]["database"], "error");
        }
    }

    #[tokio::test]
    async fn request_id_validates_and_replaces_unsafe_headers() {
        let app = crate::router(unreachable_app());
        let good = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/health/live")
                    .header("x-request-id", "req-correlation-42")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            good.headers().get(&REQUEST_ID_HEADER).unwrap(),
            "req-correlation-42"
        );

        let bad = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/health/live")
                    .header("x-request-id", "bad space!injected")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let echoed = bad
            .headers()
            .get(&REQUEST_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap();
        assert_ne!(echoed, "bad space!injected");
        assert!(is_valid_request_id(echoed));
    }

    #[test]
    fn sensitive_redaction_strips_tokens_contacts_coords_and_private_keys() {
        let sample = "failed for alice@example.com phone 09171234567 +639181234567 \
            cookie suki_session=abc.def.ghi; suki_refresh=xyz123 \
            Authorization: Bearer secret-jwt-value \
            url=https://suki.test/reset?token=rawtoken123&code=oauthcode \
            coord 7.06441 125.60278 key private/orders/ord-1/ev-1.jpg";
        let sanitized = redact_sensitive(sample);
        for secret in [
            "alice@example.com",
            "09171234567",
            "+639181234567",
            "abc.def.ghi",
            "xyz123",
            "secret-jwt-value",
            "rawtoken123",
            "oauthcode",
            "7.06441",
            "125.60278",
            "orders/ord-1/ev-1.jpg",
        ] {
            assert!(
                !sanitized.contains(secret),
                "redacted log still contained {secret}: {sanitized}"
            );
        }
    }

    #[test]
    fn telemetry_renders_bounded_prometheus_metrics() {
        let telemetry = Telemetry::new();
        telemetry.record_http(
            "POST",
            "/api/orders/checkout",
            StatusCode::OK,
            Duration::from_millis(42),
            None,
        );
        telemetry.record_http(
            "GET",
            "unmatched",
            StatusCode::NOT_FOUND,
            Duration::from_millis(3),
            Some(ErrorCategory::NotFound),
        );
        telemetry.record_order_op(OrderOp::Checkout, OpOutcome::Ok);
        telemetry.record_order_op(OrderOp::IntegrityCheck, OpOutcome::Conflict);
        telemetry.record_external(
            ExternalProvider::GoogleRoutes,
            ExternalOutcome::Timeout,
            Duration::from_millis(1200),
        );
        telemetry.record_worker(
            WorkerJob::Argon2Verify,
            WorkerOutcome::Ok,
            Duration::from_millis(30),
        );
        let prom = telemetry.render_prometheus(None);
        assert!(prom.contains("suki_http_requests_total{method=\"POST\",route=\"/api/orders/checkout\",status_class=\"2xx\"} 1"));
        assert!(
            prom.contains("suki_http_errors_total{route=\"unmatched\",category=\"not_found\"} 1")
        );
        assert!(prom.contains(
            "suki_order_operations_total{operation=\"integrity_check\",outcome=\"conflict\"} 1"
        ));
        assert!(prom.contains(
            "suki_external_calls_total{provider=\"google_routes\",outcome=\"timeout\"} 1"
        ));
        assert!(prom.contains("suki_worker_runs_total{job=\"argon2_verify\",outcome=\"ok\"} 1"));
    }

    #[tokio::test]
    async fn codex_review_regression_checks() {
        // 1. 101 Switching Protocols must count in 1xx and never inflate 5xx or errors.
        let t = Telemetry::new();
        t.record_http(
            "GET",
            "/api/orders/{id}/events",
            StatusCode::SWITCHING_PROTOCOLS,
            Duration::from_millis(2),
            None,
        );
        let prom = t.render_prometheus(None);
        assert!(prom.contains("suki_http_requests_total{method=\"GET\",route=\"/api/orders/{id}/events\",status_class=\"1xx\"} 1"));
        assert!(!prom.contains("status_class=\"5xx\""));
        let summary = t.summary_json(None);
        assert_eq!(summary["http"]["requests_total"], 1);
        assert_eq!(summary["http"]["errors_5xx"], 0);

        // 2. summary_json includes documented order_ops, external_calls, worker_runs, db_errors, ws_active.
        t.record_order_op(OrderOp::Checkout, OpOutcome::Ok);
        t.record_external(
            ExternalProvider::R2Public,
            ExternalOutcome::NetworkError,
            Duration::from_millis(12),
        );
        t.record_worker(
            WorkerJob::ImageSanitize,
            WorkerOutcome::Failed,
            Duration::from_millis(8),
        );
        t.record_db_error(DbOp::Query);
        let full_summary = t.summary_json(None);
        assert_eq!(full_summary["order_ops"]["checkout"]["ok"], 1);
        assert_eq!(
            full_summary["external_calls"]["r2_public"]["network_error"],
            1
        );
        assert_eq!(full_summary["worker_runs"]["image_sanitize"]["failed"], 1);
        assert_eq!(full_summary["db_errors"]["query"], 1);
        assert!(full_summary.get("ws_active").is_some());

        // 3. SQL query / unique-violation ApiErrors record DbOp metrics via http_telemetry,
        //    and CORS cross-origin responses expose X-Request-Id.
        let state = unreachable_app();
        let app = axum::Router::new()
            .route(
                "/test/db-err",
                axum::routing::get(|| async {
                    Err::<(), ApiError>(ApiError::from(sqlx::Error::PoolClosed))
                }),
            )
            .route(
                "/test/unique-err",
                axum::routing::get(|| async {
                    Err::<(), ApiError>(ApiError::conflict(
                        "A record with these details already exists",
                    ))
                }),
            )
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                http_telemetry,
            ))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                crate::safety,
            ))
            .with_state(state.clone());

        let resp1 = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/test/db-err")
                    .header("origin", "http://localhost:3000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp1.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            resp1
                .headers()
                .get("access-control-expose-headers")
                .and_then(|v| v.to_str().ok()),
            Some("X-Request-Id")
        );
        let resp2 = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/test/unique-err")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp2.status(), StatusCode::CONFLICT);
        let db_prom = state.telemetry.render_prometheus(None);
        assert!(db_prom.contains("suki_db_errors_total{op=\"query\"} 1"));
        assert!(db_prom.contains("suki_db_errors_total{op=\"unique_violation\"} 1"));

        // 4. R2-configured readiness still fails if legacy SUKI_MEDIA_DIR is unreadable/invalid.
        let file_not_dir = std::env::temp_dir().join(format!("suki-not-dir-{}", crate::id()));
        std::fs::write(&file_not_dir, b"not a directory").unwrap();
        assert!(!check_media_health(&file_not_dir, true).await);
        assert!(check_media_health(&std::env::temp_dir().join("suki-missing-dir-ok"), true).await);
        let _ = std::fs::remove_file(&file_not_dir);
    }

    #[test]
    fn metrics_bind_addr_enforces_loopback_by_default() {
        assert_eq!(validate_metrics_bind_addr(None, false), Ok(None));
        assert!(
            validate_metrics_bind_addr(Some("127.0.0.1:9090"), false)
                .unwrap()
                .is_some()
        );
        assert!(validate_metrics_bind_addr(Some("0.0.0.0:9090"), false).is_err());
        assert!(
            validate_metrics_bind_addr(Some("0.0.0.0:9090"), true)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn poisoned_rate_limiter_fails_health_check() {
        let limits = RateLimits::default();
        assert!(limits.is_healthy());
        limits.poison_for_test();
        assert!(!limits.is_healthy());
    }

    #[tokio::test]
    async fn http_middleware_records_bounded_routes_and_error_categories() {
        let state = unreachable_app();
        let app = crate::router(state.clone());

        let _ = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let _ = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/unknown/99999-scan")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let _ = app
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/orders")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        let prom = state.telemetry.render_prometheus(None);
        assert!(prom.contains("route=\"/api/health/live\""));
        assert!(prom.contains("route=\"unmatched\""));
        assert!(
            !prom.contains("99999-scan"),
            "raw unmatched path leaked into metrics"
        );
        assert!(prom.contains("category=\"forbidden\""));
    }

    #[test]
    fn json_log_formatter_emits_structured_json_and_redacts_secrets() {
        use std::sync::Mutex;
        use tracing_subscriber::fmt::MakeWriter;

        #[derive(Clone, Default)]
        struct BufWriter(Arc<Mutex<Vec<u8>>>);
        struct Guard(Arc<Mutex<Vec<u8>>>);
        impl std::io::Write for Guard {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        impl<'a> MakeWriter<'a> for BufWriter {
            type Writer = Guard;
            fn make_writer(&'a self) -> Self::Writer {
                Guard(self.0.clone())
            }
        }

        let buf = BufWriter::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(buf.clone())
            .event_format(JsonLogFormat)
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!(
                "http_request",
                request_id = "req-json-test-1",
                route = "/api/orders"
            );
            let _entered = span.enter();
            tracing::warn!(
                detail = "failed for bob@example.com suki_session=tok123 7.06441 125.60278 private/k/1.jpg",
                "simulated warning"
            );
        });

        let raw = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        let parsed: Value = serde_json::from_str(raw.trim()).expect("valid json log line");
        assert_eq!(parsed["level"], "WARN");
        assert_eq!(parsed["message"], "simulated warning");
        assert_eq!(parsed["fields"]["request_id"], "req-json-test-1");
        assert_eq!(parsed["fields"]["route"], "/api/orders");
        let detail = parsed["fields"]["detail"].as_str().unwrap();
        assert!(!detail.contains("bob@example.com"));
        assert!(!detail.contains("tok123"));
        assert!(!detail.contains("7.06441"));
        assert!(!detail.contains("k/1.jpg"));
    }
}
