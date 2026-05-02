//! kairon-ccvl — Cross-Channel Verification Logic service
//!
//! Computes a weighted trust score from PRISM and AIP outputs.
//!
//! Environment variables:
//!   CCVL_PORT       — listen port (default 8082)
//!   PRISM_WEIGHT    — multiplier on (1 - prism_score), default 0.70
//!   IDENTITY_BONUS  — additive bonus when AIP verified, default 0.15
//!   VIDEO_PENALTY   — subtractive penalty for video content, default 0.05
//!   AUDIO_PENALTY   — subtractive penalty for audio content, default 0.03
//!   RUST_LOG        — log filter (default info)

mod config;
mod handlers;
mod models;
mod scoring;

use axum::{
    routing::{get, post},
    Router,
};
use tracing_subscriber::{fmt, EnvFilter};

use config::Weights;

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .with_current_span(false)
        .init();

    let port: u16 = std::env::var("CCVL_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8082);

    let weights = Weights::from_env();

    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/v1/score", post(handlers::score))
        .with_state(weights);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!(port, "kairon-ccvl starting");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}
