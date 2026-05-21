//! kairon-kvs — KAIRON Verification Service.
//!
//! Enables third-party verification of KAIRON trust artifacts (KTS v1)
//! using only public cryptographic keys. No authentication required.
//!
//! Routes:
//!   GET  /health                        → service health
//!   GET  /ready                         → readiness (key store loaded)
//!   GET  /metrics                       → Prometheus-style metrics
//!   GET  /v1/keys                       → public key distribution
//!   GET  /.well-known/kairon-keys.json  → JWKS-compatible key endpoint
//!   POST /v1/verify                     → artifact verification (5 checks)
//!   POST /v1/verify/replay              → replay verification (Phase 2)

mod canonical;
mod keys;
mod replay;
mod types;
mod verify;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

use crate::keys::KeyStore;
use crate::types::{HealthResponse, ReadyResponse};

// ── Application state ─────────────────────────────────────────────────────────

pub struct AppState {
    pub key_store: KeyStore,
    pub verify_count: AtomicU64,
    pub verify_pass_count: AtomicU64,
    pub verify_fail_count: AtomicU64,
}

// ── Handlers ──────────────────────────────────────────────────────────────────

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "kairon-kvs".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        keys_loaded: 0, // filled by health_with_state
    })
}

async fn health_with_state(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "kairon-kvs".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        keys_loaded: state.key_store.key_count(),
    })
}

async fn ready(State(state): State<Arc<AppState>>) -> (StatusCode, Json<ReadyResponse>) {
    let keys = state.key_store.key_count();
    let status = if keys > 0 {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(ReadyResponse {
            ready: keys > 0,
            keys_loaded: keys,
        }),
    )
}

async fn metrics(State(state): State<Arc<AppState>>) -> String {
    let total = state.verify_count.load(Ordering::Relaxed);
    let pass = state.verify_pass_count.load(Ordering::Relaxed);
    let fail = state.verify_fail_count.load(Ordering::Relaxed);
    format!(
        "# HELP kvs_verify_total Total verification requests\n\
         # TYPE kvs_verify_total counter\n\
         kvs_verify_total {}\n\
         # HELP kvs_verify_pass Passed verifications\n\
         # TYPE kvs_verify_pass counter\n\
         kvs_verify_pass {}\n\
         # HELP kvs_verify_fail Failed verifications\n\
         # TYPE kvs_verify_fail counter\n\
         kvs_verify_fail {}\n\
         # HELP kvs_keys_loaded Number of verification keys\n\
         # TYPE kvs_keys_loaded gauge\n\
         kvs_keys_loaded {}\n",
        total,
        pass,
        fail,
        state.key_store.key_count()
    )
}

async fn get_keys(
    State(state): State<Arc<AppState>>,
) -> Json<types::KeysResponse> {
    Json(state.key_store.keys_response())
}

async fn verify_artifact(
    State(state): State<Arc<AppState>>,
    Json(artifact): Json<serde_json::Value>,
) -> Json<types::VerifyResponse> {
    state.verify_count.fetch_add(1, Ordering::Relaxed);

    let response = verify::verify_artifact(&artifact, &state.key_store);

    if response.verified {
        state.verify_pass_count.fetch_add(1, Ordering::Relaxed);
    } else {
        state.verify_fail_count.fetch_add(1, Ordering::Relaxed);
    }

    tracing::info!(
        verified = response.verified,
        verification_id = %response.verification_id,
        us = response.verification_us,
        "verification complete"
    );

    Json(response)
}

async fn verify_replay(
    Json(request): Json<replay::ReplayRequest>,
) -> Json<replay::ReplayResponse> {
    Json(replay::replay_verify(&request).await)
}

// ── Main ──────────────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    // Tracing
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Key store
    let key_store = KeyStore::from_env();
    tracing::info!(keys = key_store.key_count(), "key store initialized");

    let state = Arc::new(AppState {
        key_store,
        verify_count: AtomicU64::new(0),
        verify_pass_count: AtomicU64::new(0),
        verify_fail_count: AtomicU64::new(0),
    });

    // Router
    let app = Router::new()
        .route("/health", get(health_with_state))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/v1/keys", get(get_keys))
        .route("/.well-known/kairon-keys.json", get(get_keys))
        .route("/v1/verify", post(verify_artifact))
        .route("/v1/verify/replay", post(verify_replay))
        .with_state(state);

    let port: u16 = std::env::var("KVS_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8088);

    let addr = format!("0.0.0.0:{}", port);
    tracing::info!(addr = %addr, "KVS listening");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}
