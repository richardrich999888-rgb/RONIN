//! kairon-ledger — Economic Accountability (port :8092)

mod cost;
mod propagation;
mod stake;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::types::*;

struct AppState {
    costs: RwLock<HashMap<String, Vec<CostEntry>>>,
    stakes: RwLock<HashMap<String, StakeRecord>>,
    total_events: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-ledger".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, agents_tracked: s.costs.read().await.len() })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("ledger_events_total {}\nledger_agents {}\n", s.total_events.load(Ordering::Relaxed), s.costs.read().await.len())
}

async fn record_cost(State(s): State<Arc<AppState>>, Json(body): Json<serde_json::Value>) -> StatusCode {
    s.total_events.fetch_add(1, Ordering::Relaxed);
    let agent_id = body["agent_id"].as_str().unwrap_or("unknown").to_owned();
    let amount = body["amount_cents"].as_u64().unwrap_or(0);
    let desc = body["description"].as_str().unwrap_or("").to_owned();
    let chain: Vec<String> = body["delegation_chain"].as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let entry = cost::record_cost(&agent_id, chain, amount, &desc);
    s.costs.write().await.entry(agent_id).or_default().push(entry);
    StatusCode::OK
}

async fn get_budget(State(s): State<Arc<AppState>>, Path(id): Path<String>) -> Json<BudgetStatus> {
    let costs = s.costs.read().await;
    let total: u64 = costs.get(&id).map(|v| v.iter().map(|e| e.amount_cents).sum()).unwrap_or(0);
    let budget: u64 = 100_000; // 1000 USD in cents
    Json(BudgetStatus { agent_id: id, total_cost_cents: total, budget_cents: budget, exhausted: total >= budget })
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState {
        costs: RwLock::new(HashMap::new()),
        stakes: RwLock::new(HashMap::new()),
        total_events: AtomicU64::new(0),
    });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/cost", post(record_cost))
        .route("/agent/{id}/budget", get(get_budget))
        .with_state(state);
    let port: u16 = std::env::var("LEDGER_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8092);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Ledger listening");
    axum::serve(listener, app).await.expect("server error");
}
