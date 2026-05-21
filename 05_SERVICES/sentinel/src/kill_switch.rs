use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Fail-safe kill switch. Default: KILLED (true = killed).
/// Agent only runs when Sentinel explicitly clears the flag.
/// If SAR crashes, the kill switch defaults to TRUE (agent killed).
#[derive(Clone)]
pub struct KillSwitch {
    /// true = agent is KILLED, false = agent is alive
    flag: Arc<AtomicBool>,
    last_heartbeat_ms: Arc<AtomicU64>,
    heartbeat_timeout_ms: u64,
}

fn current_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl KillSwitch {
    /// Create a new kill switch. Default state: KILLED.
    pub fn new(heartbeat_timeout_ms: u64) -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(true)), // DEFAULT: KILLED
            last_heartbeat_ms: Arc::new(AtomicU64::new(0)),
            heartbeat_timeout_ms,
        }
    }

    /// Returns true if the agent is allowed to run.
    /// Returns false if killed or heartbeat expired.
    #[inline(always)]
    pub fn is_alive(&self) -> bool {
        if self.flag.load(Ordering::Acquire) {
            return false; // explicitly killed
        }
        let now = current_time_ms();
        let last = self.last_heartbeat_ms.load(Ordering::Acquire);
        if last == 0 {
            return false; // no heartbeat ever received
        }
        now.saturating_sub(last) <= self.heartbeat_timeout_ms
    }

    /// Release the kill switch (agent allowed to run).
    pub fn release(&self) {
        self.flag.store(false, Ordering::Release);
        self.last_heartbeat_ms.store(current_time_ms(), Ordering::Release);
    }

    /// Kill the agent.
    pub fn kill(&self) {
        self.flag.store(true, Ordering::Release);
    }

    /// Update the heartbeat timestamp (called by SAR).
    pub fn heartbeat(&self) {
        self.last_heartbeat_ms.store(current_time_ms(), Ordering::Release);
    }
}
