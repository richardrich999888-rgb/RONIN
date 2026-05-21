//! kairon-arbiter — Cross-Jurisdiction Policy (port :8094)

mod algebra;
mod types;

use std::sync::Arc;
use axum::{routing::{get, post}, Json, Router};
use crate::types::*;

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-arbiter".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready() -> Json<ReadyResponse> { Json(ReadyResponse { ready: true }) }
async fn metrics() -> String { "arbiter_reconciliations_total 0\n".to_owned() }

async fn reconcile(Json(req): Json<ReconciliationRequest>) -> Json<ReconciledPolicy> {
    Json(algebra::reconcile(&req.frameworks, &req.strategy))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/reconcile", post(reconcile));
    let port: u16 = std::env::var("ARBITER_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8094);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Arbiter listening");
    axum::serve(listener, app).await.expect("server error");
}
