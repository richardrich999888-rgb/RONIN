//! kairon-pce — Provenance and Content Evidence engine.
//!
//! Routes:
//!   GET  /health
//!   POST /v1/provenance/evaluate   — six-submodule provenance evaluation
//!
//! ## Design
//!
//! PCE does NOT detect AI content. That is PRISM's job.
//! PCE answers: "Where did this content come from, and can that origin be proven?"
//!
//! Six submodules run concurrently, each with a hard 50ms timeout:
//!   SVE  — Ed25519 signature verification
//!   C2PA — C2PA manifest chain validation
//!   CHA  — Content hash anchoring via Chrono
//!   WDE  — Watermark detection
//!   SrVE — Source domain reputation and TLS verification
//!   TCE  — Temporal consistency of all timestamps
//!
//! Their outputs feed into scorer::compute_provenance_score() which produces
//! a single provenance_score ∈ [0.0, 1.0] that the CCVL layer uses as a
//! third input alongside PRISM detection and identity verification.
//!
//! PATENT NOTE: The concurrent six-signal composition with hard timeout
//! fallback is the novel claim. The pipeline never blocks waiting for PCE.

mod config;
mod handlers;
mod models;
mod scorer;
mod submodules;

use std::sync::Arc;

use axum::{
    routing::{get, post},
    Router,
};
use reqwest::Client;

use crate::config::Config;

// ── Shared application state ──────────────────────────────────────────────────

pub struct AppState {
    pub config: Config,
    pub http: Client,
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
    let port = config.port;

    tracing::info!(
        port          = port,
        chrono_url    = %config.chrono_url,
        timeout_ms    = config.submodule_timeout.as_millis(),
        "pce starting"
    );

    // ── HTTP client ───────────────────────────────────────────────────────────
    let http = Client::builder()
        .timeout(config.network_timeout)
        .build()
        .expect("failed to build HTTP client");

    let state = Arc::new(AppState { config, http });

    // ── Router ────────────────────────────────────────────────────────────────
    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/v1/provenance/evaluate", post(handlers::evaluate))
        .with_state(state);

    let bind_addr = format!("0.0.0.0:{port}");
    tracing::info!(port, "pce listening");

    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {bind_addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}
