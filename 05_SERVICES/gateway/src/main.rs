//! kairon-gateway — public API gateway for the KAIRON Trust Pipeline.
//!
//! Routes:
//!   GET  /health
//!   POST /v1/trust/evaluate          — full trust pipeline
//!   GET  /v1/audit/{trace_id}        — audit log proxy → Chrono
//!   GET  /v1/audit/{trace_id}/verify — chain verify proxy → Chrono
//!   GET  /v1/audit/{trace_id}/export — signed export proxy → Chrono

mod clients;
mod config;
mod handlers;
mod kts;
mod models;
mod rate_limit;

use std::sync::Arc;

use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Router,
};
use reqwest::Client;

use crate::{config::Config, rate_limit::RateLimiter};
use kairon_policy::PolicyRegistry;

// ── Shared application state ──────────────────────────────────────────────────

pub struct AppState {
    pub config: Config,
    pub http: Client,
    pub rate_limiter: RateLimiter,
    pub policy_registry: PolicyRegistry,
    pub kts_signing_key: kts::KtsSigningKey,
}

#[tokio::main]
async fn main() {
    // ── Tracing ───────────────────────────────────────────────────────────────
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // ── Config ────────────────────────────────────────────────────────────────
    let config = Config::from_env();

    tracing::info!(
        port         = config.port,
        api_keys     = config.api_keys.len(),
        timeout_secs = config.service_timeout.as_secs(),
        kts_key_path = %config.kts_signing_key_path,
        "gateway starting"
    );

    // ── HTTP client (shared across all upstream calls) ────────────────────────
    let http = Client::builder()
        .timeout(config.service_timeout) // per-request timeout at client level
        .build()
        .expect("failed to build HTTP client");

    // ── Rate limiter — configurable via RATE_LIMIT_RPM env var ───────────────
    // Default: 100 req/min. Set to a large value (e.g. 1_000_000) for load
    // testing to measure real pipeline capacity without rate-limit interference.
    let rpm: f64 = std::env::var("RATE_LIMIT_RPM")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100.0);
    let rate_limiter = RateLimiter::new(rpm);

    let policy_registry = match &config.policy_config_path {
        Some(path) => match PolicyRegistry::from_path(path) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(path = %path, error = %e, "failed to load policy config, using defaults");
                PolicyRegistry::default()
            }
        },
        None => PolicyRegistry::default(),
    };

    let kts_signing_key = kts::KtsSigningKey::load_or_generate(&config.kts_signing_key_path)
        .unwrap_or_else(|e| panic!("failed to load KTS signing key: {e}"));

    let state = Arc::new(AppState {
        config: config.clone(),
        http,
        rate_limiter,
        policy_registry,
        kts_signing_key,
    });

    // ── Router ────────────────────────────────────────────────────────────────
    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/v1/health/full", get(handlers::health_full))
        .route("/v1/trust/evaluate", post(handlers::evaluate))
        .route("/v1/audit/:trace_id", get(handlers::audit_get))
        .route("/v1/audit/:trace_id/verify", get(handlers::audit_verify))
        .route("/v1/audit/:trace_id/export", get(handlers::audit_export))
        .layer(DefaultBodyLimit::max(config.max_body_bytes))
        .with_state(state);

    let addr = format!("0.0.0.0:{}", config.port);
    tracing::info!(addr = %addr, "gateway listening");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}
