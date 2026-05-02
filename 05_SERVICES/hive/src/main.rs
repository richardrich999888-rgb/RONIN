//! kairon-hive — Collective Swarm Constraints (port :8099)

mod hyperloglog;
mod monitor;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::monitor::SwarmMonitor;
use crate::types::*;

struct AppState {
    swarms: RwLock<HashMap<String, SwarmMonitor>>,
    total_alerts: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-hive".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, swarms_tracked: s.swarms.read().await.len() })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("hive_alerts_total {}\nhive_swarms {}\n", s.total_alerts.load(Ordering::Relaxed), s.swarms.read().await.len())
}

async fn register_swarm(State(s): State<Arc<AppState>>, Json(policy): Json<SwarmPolicy>) -> StatusCode {
    let id = policy.swarm_id.clone();
    s.swarms.write().await.insert(id, SwarmMonitor::new(policy));
    StatusCode::CREATED
}

async fn update_swarm(
    State(s): State<Arc<AppState>>,
    Json(update): Json<SwarmMemberUpdate>,
) -> Json<serde_json::Value> {
    let mut swarms = s.swarms.write().await;
    let swarm_id = update.swarm_id.clone();
    if let Some(monitor) = swarms.get_mut(&swarm_id) {
        let alerts = monitor.update(&update);
        s.total_alerts.fetch_add(alerts.len() as u64, Ordering::Relaxed);
        Json(serde_json::json!({ "alerts": alerts }))
    } else {
        Json(serde_json::json!({ "error": "swarm not found" }))
    }
}

async fn get_swarm_state(
    State(s): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<SwarmAggregateState>, StatusCode> {
    let swarms = s.swarms.read().await;
    swarms.get(&id).map(|m| Json(m.aggregate_state())).ok_or(StatusCode::NOT_FOUND)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState { swarms: RwLock::new(HashMap::new()), total_alerts: AtomicU64::new(0) });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/swarm", post(register_swarm))
        .route("/swarm/update", post(update_swarm))
        .route("/swarm/{id}/state", get(get_swarm_state))
        .with_state(state);
    let port: u16 = std::env::var("HIVE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8099);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Hive listening");
    axum::serve(listener, app).await.expect("server error");
}
