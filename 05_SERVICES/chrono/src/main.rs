//! kairon-chrono — append-only cryptographic audit trace service.
//!
//! Endpoints:
//!   GET  /health
//!   GET  /v1/trace/public-key
//!   POST /v1/trace/begin
//!   POST /v1/trace/append
//!   GET  /v1/trace/{trace_id}
//!   GET  /v1/trace/{trace_id}/verify
//!   GET  /v1/trace/{trace_id}/export
//!   GET  /v1/hash/lookup/{hash}         — PCE content hash anchoring

mod chain;
mod handlers;
mod models;
mod signing;
mod store;

use std::{collections::HashMap, path::PathBuf, sync::Arc};
use tokio::sync::Mutex;

pub struct AppState {
    /// Directory where JSONL trace files are stored.
    pub log_dir: PathBuf,
    /// Ed25519 keypair used to sign export documents.
    pub signing_key: Arc<signing::KeyPair>,
    /// In-memory cache of the most recent entry for each trace.
    /// Protected by a tokio Mutex so concurrent appends are serialised.
    pub traces: Mutex<HashMap<String, store::TraceHead>>,
}

// AppState contains only Send+Sync types:
//   - PathBuf: Send + Sync
//   - Arc<KeyPair>: KeyPair fields are all primitive/String/[u8;32] — Send + Sync
//   - Mutex<HashMap<..>>: Send + Sync
unsafe impl Send for AppState {}
unsafe impl Sync for AppState {}

fn required_env(name: &str) -> Result<String, String> {
    let value = std::env::var(name).map_err(|_| format!("{name} must be set"))?;
    if value.trim().is_empty() {
        Err(format!("{name} must not be empty"))
    } else {
        Ok(value)
    }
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
    let port: u16 = std::env::var("CHRONO_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8084);

    let log_dir = PathBuf::from(
        std::env::var("CHRONO_LOG_DIR").unwrap_or_else(|_| "/data/chrono".to_owned()),
    );

    let key_path = match required_env("CHRONO_KEY_PATH") {
        Ok(value) => value,
        Err(e) => {
            tracing::error!(error = %e, "fatal configuration error");
            std::process::exit(1);
        }
    };

    // ── Ensure log directory exists ───────────────────────────────────────────
    if let Err(e) = std::fs::create_dir_all(&log_dir) {
        tracing::error!(path = %log_dir.display(), error = %e, "Failed to create log dir");
        std::process::exit(1);
    }

    // ── Load or generate signing keypair ──────────────────────────────────────
    let signing_key = Arc::new(signing::KeyPair::load_or_generate(&key_path));

    // ── Recover in-memory trace heads from disk ───────────────────────────────
    let recovered = match store::recover_all(&log_dir) {
        Ok(m) => {
            tracing::info!(count = m.len(), "Recovered trace heads from disk");
            m
        }
        Err(e) => {
            tracing::error!(error = %e, "Failed to recover traces from disk");
            std::process::exit(1);
        }
    };

    // ── Build shared state ────────────────────────────────────────────────────
    let state = Arc::new(AppState {
        log_dir,
        signing_key,
        traces: Mutex::new(recovered),
    });

    // ── Router ────────────────────────────────────────────────────────────────
    use axum::routing::{get, post};

    let app = axum::Router::new()
        .route("/health", get(handlers::health))
        .route("/v1/trace/public-key", get(handlers::public_key))
        .route("/v1/trace/begin", post(handlers::begin_trace))
        .route("/v1/trace/append", post(handlers::append_entry))
        .route("/v1/trace/:trace_id", get(handlers::get_trace))
        .route("/v1/trace/:trace_id/verify", get(handlers::verify_trace))
        .route("/v1/trace/:trace_id/export", get(handlers::export_trace))
        .route("/v1/hash/lookup/:hash", get(handlers::hash_lookup))
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!(addr = %addr, "chrono listening");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("Failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod config_tests {
    use super::*;

    #[test]
    fn required_env_rejects_unset_chrono_key_path() {
        std::env::remove_var("CHRONO_KEY_PATH");
        assert_eq!(
            required_env("CHRONO_KEY_PATH"),
            Err("CHRONO_KEY_PATH must be set".to_owned())
        );
    }
}
