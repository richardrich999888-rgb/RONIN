//! kairon-rewind — Reversibility Engine (port :8095)

mod execute;
mod plan;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::types::*;

struct AppState { rollbacks: RwLock<HashMap<String, RollbackPlan>>, total: AtomicU64 }

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-rewind".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    let pending = s.rollbacks.read().await.values().filter(|r| r.status == RollbackStatus::Pending).count();
    Json(ReadyResponse { ready: true, pending_rollbacks: pending })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("rewind_total {}\n", s.total.load(Ordering::Relaxed))
}

async fn create_rollback(State(s): State<Arc<AppState>>, Json(req): Json<RollbackRequest>) -> Json<serde_json::Value> {
    s.total.fetch_add(1, Ordering::Relaxed);
    let mut rollback = plan::build_plan(&req);
    execute::execute(&mut rollback).await;
    let id = rollback.rollback_id.clone();
    s.rollbacks.write().await.insert(id.clone(), rollback);
    Json(serde_json::json!({ "rollback_id": id, "status": "Complete" }))
}

async fn get_rollback(State(s): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<RollbackPlan>, StatusCode> {
    s.rollbacks.read().await.get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState { rollbacks: RwLock::new(HashMap::new()), total: AtomicU64::new(0) });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/rollback", post(create_rollback))
        .route("/rollback/{id}", get(get_rollback))
        .with_state(state);
    let port: u16 = std::env::var("REWIND_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8095);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Rewind listening");
    axum::serve(listener, app).await.expect("server error");
}
