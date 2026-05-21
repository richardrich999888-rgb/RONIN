//! kairon-vcp — Verifiable Cognition Protocol service
//!
//! Generates and verifies SHA3-256 proof hashes that bind together all pipeline
//! inputs for a single evaluation, making the trust decision auditable.
//!
//! Environment variables:
//!   VCP_PORT  — listen port (default 8083)
//!   RUST_LOG  — log filter (default info)

mod handlers;
mod models;
mod proof;

use axum::{
    routing::{get, post},
    Router,
};
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .with_current_span(false)
        .init();

    let port: u16 = std::env::var("VCP_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8083);

    let app = Router::new()
        .route("/health", get(handlers::health))
        .route("/v1/proof/generate", post(handlers::generate))
        .route("/v1/proof/verify", get(handlers::verify));

    let addr = format!("0.0.0.0:{port}");
    tracing::info!(port, "kairon-vcp starting");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}
