//! PCE configuration — all values sourced from environment variables.

use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Config {
    /// Port the PCE service listens on.
    pub port: u16,

    /// Base URL of the Chrono audit service (for CHA hash lookups).
    pub chrono_url: String,

    /// Hard per-submodule timeout.  All 6 submodules must complete within
    /// this budget or they contribute null to their signal.
    pub submodule_timeout: Duration,

    /// Timeout for external network checks (SrVE TLS probe).
    pub network_timeout: Duration,
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            port: env_u16("PCE_PORT", 8086),
            chrono_url: env_str("CHRONO_URL", "http://chrono:8084"),
            submodule_timeout: Duration::from_millis(env_u64("PCE_TIMEOUT_MS", 50)),
            network_timeout: Duration::from_millis(env_u64("PCE_NETWORK_TIMEOUT_MS", 3000)),
        }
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
