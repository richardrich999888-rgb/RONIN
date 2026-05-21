//! kairon-aip — Agent Identity Protocol service (v2)
//!
//! Issues and verifies Ed25519-signed JWTs that authenticate agents and services
//! within the KAIRON Trust Pipeline.  v2 adds capability scopes, delegation chains,
//! cascade revocation, and well-known discovery endpoints.
//!
//! Environment variables:
//!   AIP_PORT                — listen port (default 8081)
//!   AIP_SERVICE_TOKEN       — bearer token required for issue/revoke admin endpoints
//!   AIP_KEY_PATH            — required path to persist the Ed25519 seed
//!   AIP_DELEGATION_LOG_PATH — path to the delegation JSONL log (default /var/lib/aip/delegation.jsonl)
//!   AIP_REVOCATION_LOG_PATH — path to the revocation JSONL log (default /var/lib/aip/revocation.jsonl)
//!   AIP_ISSUER_URL          — base URL returned in /.well-known/aip-configuration (default http://aip:8081)
//!   RUST_LOG                — log filter (default info)

mod capability;
mod delegation;
mod handlers;
mod keys;
mod models;
mod revocation;
mod tokens;
mod wellknown;

use std::sync::Arc;

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use jsonwebtoken::{DecodingKey, EncodingKey};
use tracing_subscriber::{fmt, EnvFilter};

use delegation::DelegationLog;
use keys::KeyPair;
use revocation::RevocationSet;

// ── Shared application state ──────────────────────────────────────────────────

pub struct AppState {
    /// PKCS#8 EdDSA encoding key — used only in the issue handler.
    pub encoding_key: EncodingKey,
    /// SPKI EdDSA decoding key — used in the hot-path verify handler.
    pub decoding_key: DecodingKey,
    /// SPKI PEM of the public key — returned from GET /v1/identity/public-key.
    pub public_pem: String,
    /// SHA-256 fingerprint of the public key bytes — included in issue responses.
    pub fingerprint: String,
    /// Path to the delegation JSONL log (for append operations).
    pub delegation_log_path: String,
    /// In-memory delegation log (loaded at startup, updated on delegate calls).
    pub delegation_log: DelegationLog,
    /// Path to the revocation JSONL log (for append operations).
    pub revocation_log_path: String,
    /// In-memory revocation set (loaded at startup, O(1) lookup in verify hot path).
    pub revocation_set: RevocationSet,
    /// Bearer token required for privileged identity administration endpoints.
    pub service_token: String,
}

// AppState is behind Arc; all fields are Send + Sync.
// EncodingKey and DecodingKey contain Vec<u8> / Arc<Vec<u8>> — both are Send + Sync.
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

fn build_app(state: Arc<AppState>) -> Router {
    let protected_identity_admin = Router::new()
        .route("/v1/identity/issue", post(handlers::issue))
        .route("/v1/identity/revoke", post(handlers::revoke))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            handlers::require_service_token,
        ));

    Router::new()
        // Core endpoints
        .route("/health", get(handlers::health))
        .route("/v1/identity/verify", post(handlers::verify))
        .route("/v1/identity/public-key", get(handlers::public_key))
        // v2: delegation
        .route("/v1/identity/delegate", post(handlers::delegate))
        .route("/v1/identity/verify-chain", post(handlers::verify_chain))
        .route(
            "/v1/identity/revocation-status/:jti",
            get(handlers::revocation_status),
        )
        // v2: well-known discovery
        .route(
            "/.well-known/aip-configuration",
            get(wellknown::aip_configuration),
        )
        .route("/.well-known/jwks.json", get(wellknown::jwks))
        .merge(protected_identity_admin)
        .with_state(state)
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .json()
        .with_current_span(false)
        .init();

    let port: u16 = std::env::var("AIP_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8081);

    let service_token = match required_env("AIP_SERVICE_TOKEN") {
        Ok(value) => value,
        Err(e) => {
            tracing::error!(error = %e, "fatal configuration error");
            std::process::exit(1);
        }
    };

    let key_path = match required_env("AIP_KEY_PATH") {
        Ok(value) => value,
        Err(e) => {
            tracing::error!(error = %e, "fatal configuration error");
            std::process::exit(1);
        }
    };

    let delegation_log_path = std::env::var("AIP_DELEGATION_LOG_PATH")
        .unwrap_or_else(|_| "/var/lib/aip/delegation.jsonl".to_owned());

    let revocation_log_path = std::env::var("AIP_REVOCATION_LOG_PATH")
        .unwrap_or_else(|_| "/var/lib/aip/revocation.jsonl".to_owned());

    // Ensure the key directory exists.
    if let Some(parent) = std::path::Path::new(&key_path).parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            tracing::warn!(path = %parent.display(), error = %e, "Could not create key directory");
        }
    }

    let kp = KeyPair::load_or_generate(&key_path);

    let encoding_key = EncodingKey::from_ed_pem(kp.private_pem.as_bytes())
        .expect("generated private PEM must always be valid");
    let decoding_key = DecodingKey::from_ed_pem(kp.public_pem.as_bytes())
        .expect("generated public PEM must always be valid");

    // Load delegation and revocation logs from disk into memory.
    let del_log = delegation::load_delegation_log(&delegation_log_path);
    let rev_set = revocation::load_revocation_set(&revocation_log_path);

    tracing::info!(
        delegation_entries = del_log.lock().unwrap().len(),
        revocation_entries = rev_set.lock().unwrap().len(),
        "AIP v2 logs loaded"
    );

    let state = Arc::new(AppState {
        encoding_key,
        decoding_key,
        public_pem: kp.public_pem.clone(),
        fingerprint: kp.fingerprint.clone(),
        delegation_log_path,
        delegation_log: del_log,
        revocation_log_path,
        revocation_set: rev_set,
        service_token,
    });

    let app = build_app(state);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!(
        port,
        fingerprint = %kp.fingerprint,
        key_path,
        "kairon-aip v2 starting"
    );

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));

    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod http_auth_tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::{header::AUTHORIZATION, Request, StatusCode},
    };
    use jsonwebtoken::{DecodingKey, EncodingKey};
    use serde_json::json;
    use tower::ServiceExt;

    fn test_state() -> Arc<AppState> {
        let tmp = tempfile::tempdir().expect("tempdir");
        let key_path = tmp.path().join("signing.key");
        let delegation_log_path = tmp.path().join("delegation.jsonl");
        let revocation_log_path = tmp.path().join("revocation.jsonl");
        let kp = KeyPair::load_or_generate(key_path.to_str().expect("utf8 path"));
        Arc::new(AppState {
            encoding_key: EncodingKey::from_ed_pem(kp.private_pem.as_bytes()).expect("private pem"),
            decoding_key: DecodingKey::from_ed_pem(kp.public_pem.as_bytes()).expect("public pem"),
            public_pem: kp.public_pem,
            fingerprint: kp.fingerprint,
            delegation_log_path: delegation_log_path.to_string_lossy().into_owned(),
            delegation_log: delegation::load_delegation_log(
                delegation_log_path.to_str().expect("utf8 path"),
            ),
            revocation_log_path: revocation_log_path.to_string_lossy().into_owned(),
            revocation_set: revocation::load_revocation_set(
                revocation_log_path.to_str().expect("utf8 path"),
            ),
            service_token: "test-admin-token".to_owned(),
        })
    }

    async fn body_json(response: axum::response::Response) -> serde_json::Value {
        let bytes = to_bytes(response.into_body(), 1024 * 1024)
            .await
            .expect("body");
        serde_json::from_slice(&bytes).expect("json body")
    }

    #[tokio::test]
    async fn issue_without_bearer_token_returns_401() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/identity/issue")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "agent_id": "550e8400-e29b-41d4-a716-446655440000",
                            "agent_type": "service",
                            "ttl_seconds": 60
                        })
                        .to_string(),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn issue_with_bearer_token_succeeds() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/identity/issue")
                    .header("content-type", "application/json")
                    .header(AUTHORIZATION, "Bearer test-admin-token")
                    .body(Body::from(
                        json!({
                            "agent_id": "550e8400-e29b-41d4-a716-446655440000",
                            "agent_type": "service",
                            "ttl_seconds": 60
                        })
                        .to_string(),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");

        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert!(body["token"].as_str().is_some());
    }

    #[tokio::test]
    async fn revoke_without_bearer_token_returns_401() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/identity/revoke")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        json!({
                            "jti": "test-jti",
                            "revoked_by": "admin",
                            "reason": "test",
                            "cascade": false
                        })
                        .to_string(),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn revoke_with_bearer_token_succeeds() {
        let app = build_app(test_state());
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/identity/revoke")
                    .header("content-type", "application/json")
                    .header(AUTHORIZATION, "Bearer test-admin-token")
                    .body(Body::from(
                        json!({
                            "jti": "test-jti",
                            "revoked_by": "admin",
                            "reason": "test",
                            "cascade": false
                        })
                        .to_string(),
                    ))
                    .expect("request"),
            )
            .await
            .expect("response");

        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert_eq!(body["revoked_count"], 1);
    }

    #[test]
    fn required_env_rejects_unset_service_token() {
        std::env::remove_var("AIP_SERVICE_TOKEN");
        assert_eq!(
            required_env("AIP_SERVICE_TOKEN"),
            Err("AIP_SERVICE_TOKEN must be set".to_owned())
        );
    }

    #[test]
    fn required_env_rejects_unset_key_path() {
        std::env::remove_var("AIP_KEY_PATH");
        assert_eq!(
            required_env("AIP_KEY_PATH"),
            Err("AIP_KEY_PATH must be set".to_owned())
        );
    }
}
