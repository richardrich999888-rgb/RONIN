//! Gateway configuration — all values sourced from environment variables.

use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Config {
    /// Port the gateway listens on.
    pub port: u16,

    /// Valid API keys (comma-separated in KAIRON_API_KEYS env var).
    /// Stored as a sorted Vec for O(log n) binary-search.
    pub api_keys: Vec<String>,

    // ── Upstream service base URLs (no trailing slash) ────────────────────────
    pub aip_url: String,
    pub ccvl_url: String,
    pub vcp_url: String,
    pub chrono_url: String,
    pub prism_url: String,
    pub pce_url: String,
    pub neca_url: String,

    /// Timeout applied to every individual upstream service call.
    pub service_timeout: Duration,

    /// Max request body size in bytes (default 100 MiB).
    /// This matches the `DefaultBodyLimit` layer applied to the router.
    pub max_body_bytes: usize,

    /// Path to gateway KTS Ed25519 signing key (hex-encoded 32-byte secret).
    pub kts_signing_key_path: String,

    /// Optional path to policy configuration JSON/YAML.
    pub policy_config_path: Option<String>,

    /// HMAC secret used for webhook callback signatures.
    pub webhook_signing_secret: String,

    /// Maximum webhook retries (deterministic fixed backoff, no jitter).
    pub webhook_max_retries: u32,

    /// Webhook request timeout in milliseconds.
    pub webhook_timeout_ms: u64,
}

impl Config {
    pub fn from_env() -> Self {
        let port = env_u16("GATEWAY_PORT", 8080);

        let api_keys_raw =
            std::env::var("KAIRON_API_KEYS").unwrap_or_else(|_| "kairon-dev-key".to_owned());
        let mut api_keys: Vec<String> = api_keys_raw
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        api_keys.sort(); // sort for binary search
        api_keys.dedup();

        if api_keys.is_empty() {
            tracing::warn!("KAIRON_API_KEYS is empty — all requests will be rejected with 401");
        }

        let timeout_secs = env_u64("SERVICE_TIMEOUT_SECS", 30);

        Config {
            port,
            api_keys,
            aip_url: env_str("AIP_URL", "http://aip:8081"),
            ccvl_url: env_str("CCVL_URL", "http://ccvl:8082"),
            vcp_url: env_str("VCP_URL", "http://vcp:8083"),
            chrono_url: env_str("CHRONO_URL", "http://chrono:8084"),
            prism_url: env_str("PRISM_URL", "http://prism:8085"),
            pce_url: env_str("PCE_URL", "http://pce:8086"),
            neca_url: env_str("NECA_URL", "http://neca:8087"),
            service_timeout: Duration::from_secs(timeout_secs),
            max_body_bytes: 100 * 1024 * 1024,
            kts_signing_key_path: env_str(
                "GATEWAY_KTS_SIGNING_KEY_PATH",
                "/data/gateway-kts-signing.key",
            ),
            policy_config_path: std::env::var("POLICY_CONFIG_PATH").ok(),
            webhook_signing_secret: env_str("WEBHOOK_SIGNING_SECRET", "kairon-webhook-dev-secret"),
            webhook_max_retries: env_u32("WEBHOOK_MAX_RETRIES", 3),
            webhook_timeout_ms: env_u64("WEBHOOK_TIMEOUT_MS", 2000),
        }
    }

    /// Returns true if `key` is an authorised API key.
    /// O(log n) binary search on sorted Vec.
    pub fn is_valid_key(&self, key: &str) -> bool {
        self.api_keys
            .binary_search_by(|k| k.as_str().cmp(key))
            .is_ok()
    }
}

// ── Env helpers ───────────────────────────────────────────────────────────────

fn env_str(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_owned())
}

fn env_u16(key: &str, default: u16) -> u16 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_u64(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_u32(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
