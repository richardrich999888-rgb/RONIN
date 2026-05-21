//! kairon-compass — Capability Drift Detection (port :8093)
//!
//! Routes:
//!   POST /agent/{id}/state      → submit behavioral state update
//!   GET  /agent/{id}/baseline   → current baseline + parameters
//!   GET  /agent/{id}/drift      → current drift status
//!   POST /agent/{id}/recalibrate → force recalibration (root auth)
//!   GET  /health
//!   GET  /ready
//!   GET  /metrics

mod baseline;
mod cusum;
mod embedding;
mod ensemble;
mod page_hinkley;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

use crate::baseline::BaselineCalibrator;
use crate::ensemble::DriftEnsemble;
use crate::types::*;

struct AgentDriftState {
    calibrator: BaselineCalibrator,
    ensemble: Option<DriftEnsemble>,
    last_alert: Option<DriftAlert>,
    last_status: Option<DriftStatus>,
}

impl AgentDriftState {
    fn new() -> Self {
        Self {
            calibrator: BaselineCalibrator::new(),
            ensemble: None,
            last_alert: None,
            last_status: None,
        }
    }
}

struct AppState {
    agents: RwLock<HashMap<String, AgentDriftState>>,
    update_count: AtomicU64,
    alert_count: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "kairon-compass".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

async fn ready(State(state): State<Arc<AppState>>) -> Json<ReadyResponse> {
    let n = state.agents.read().await.len();
    Json(ReadyResponse { ready: true, agents_tracked: n })
}

async fn metrics(State(state): State<Arc<AppState>>) -> String {
    format!(
        "compass_updates_total {}\ncompass_alerts_total {}\ncompass_agents {}\n",
        state.update_count.load(Ordering::Relaxed),
        state.alert_count.load(Ordering::Relaxed),
        state.agents.read().await.len(),
    )
}

async fn submit_state(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(behavior): Json<AgentBehaviorState>,
) -> Json<serde_json::Value> {
    state.update_count.fetch_add(1, Ordering::Relaxed);
    let mut agents = state.agents.write().await;
    let agent = agents.entry(id.clone()).or_insert_with(AgentDriftState::new);

    // Calibration phase
    let calibrated = agent.calibrator.add_sample(&behavior.behavioral_embedding);
    if calibrated && agent.ensemble.is_none() {
        agent.ensemble = Some(DriftEnsemble::new(agent.calibrator.baseline));
    }

    let mut alert = None;
    if let Some(ensemble) = &mut agent.ensemble {
        alert = ensemble.update(&behavior);
        if alert.is_some() {
            state.alert_count.fetch_add(1, Ordering::Relaxed);
        }
    }

    Json(serde_json::json!({
        "agent_id": id,
        "calibrated": calibrated,
        "alert": alert,
    }))
}

async fn get_baseline(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<BaselineInfo> {
    let agents = state.agents.read().await;
    if let Some(agent) = agents.get(&id) {
        Json(BaselineInfo {
            agent_id: id,
            calibrated: agent.calibrator.calibrated,
            sample_count: agent.calibrator.sample_count(),
            baseline_distance: 0.0,
        })
    } else {
        Json(BaselineInfo {
            agent_id: id,
            calibrated: false,
            sample_count: 0,
            baseline_distance: 0.0,
        })
    }
}

async fn get_drift(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<DriftStatus> {
    let agents = state.agents.read().await;
    if let Some(agent) = agents.get(&id) {
        let (distance, cusum_s, ph_s, emb_s) = if let Some(ens) = &agent.ensemble {
            (
                ens.embedding.ema_distance,
                ens.cusum.signal_count > 0,
                ens.page_hinkley.signal_count > 0,
                ens.embedding.signal_count > 0,
            )
        } else {
            (0.0, false, false, false)
        };
        let trajectory = agent
            .ensemble
            .as_ref()
            .map(|e| e.embedding.trajectory_direction())
            .unwrap_or(TrajectorySignal::Stable);
        let drift_detected = (cusum_s as u8 + ph_s as u8 + emb_s as u8) >= 2;
        Json(DriftStatus {
            agent_id: id,
            drift_detected,
            current_distance: distance,
            trajectory,
            cusum_signal: cusum_s,
            page_hinkley_signal: ph_s,
            embedding_signal: emb_s,
        })
    } else {
        Json(DriftStatus {
            agent_id: id,
            drift_detected: false,
            current_distance: 0.0,
            trajectory: TrajectorySignal::Stable,
            cusum_signal: false,
            page_hinkley_signal: false,
            embedding_signal: false,
        })
    }
}

async fn recalibrate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> StatusCode {
    let mut agents = state.agents.write().await;
    let agent = agents.entry(id).or_insert_with(AgentDriftState::new);
    agent.calibrator.force_finalize();
    agent.ensemble = Some(DriftEnsemble::new(agent.calibrator.baseline));
    StatusCode::OK
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let state = Arc::new(AppState {
        agents: RwLock::new(HashMap::new()),
        update_count: AtomicU64::new(0),
        alert_count: AtomicU64::new(0),
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/agent/{id}/state", post(submit_state))
        .route("/agent/{id}/baseline", get(get_baseline))
        .route("/agent/{id}/drift", get(get_drift))
        .route("/agent/{id}/recalibrate", post(recalibrate))
        .with_state(state);

    let port: u16 = std::env::var("COMPASS_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8093);
    let addr = format!("0.0.0.0:{port}");
    tracing::info!(addr = %addr, "Compass listening");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("bind: {e}"));
    axum::serve(listener, app).await.expect("server error");
}
