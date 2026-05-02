use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Global metrics collector for StateWeave
pub struct Metrics {
    pub operations_created: AtomicU64,
    pub operations_applied: AtomicU64,
    pub merges_performed: AtomicU64,
    pub sync_messages_sent: AtomicU64,
    pub sync_messages_received: AtomicU64,
    pub storage_writes: AtomicU64,
    pub storage_reads: AtomicU64,
    pub wasm_executions: AtomicU64,
    pub errors: AtomicU64,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            operations_created: AtomicU64::new(0),
            operations_applied: AtomicU64::new(0),
            merges_performed: AtomicU64::new(0),
            sync_messages_sent: AtomicU64::new(0),
            sync_messages_received: AtomicU64::new(0),
            storage_writes: AtomicU64::new(0),
            storage_reads: AtomicU64::new(0),
            wasm_executions: AtomicU64::new(0),
            errors: AtomicU64::new(0),
        }
    }

    pub fn inc_operations_created(&self) {
        self.operations_created.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_operations_applied(&self) {
        self.operations_applied.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_merges(&self) {
        self.merges_performed.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_sync_sent(&self) {
        self.sync_messages_sent.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_sync_received(&self) {
        self.sync_messages_received.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_storage_writes(&self) {
        self.storage_writes.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_storage_reads(&self) {
        self.storage_reads.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_wasm_executions(&self) {
        self.wasm_executions.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_errors(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }

    /// Export metrics in Prometheus format
    pub fn to_prometheus(&self) -> String {
        format!(
            r#"# HELP stateweave_operations_created_total Total number of operations created
# TYPE stateweave_operations_created_total counter
stateweave_operations_created_total {}

# HELP stateweave_operations_applied_total Total number of operations applied
# TYPE stateweave_operations_applied_total counter
stateweave_operations_applied_total {}

# HELP stateweave_merges_total Total number of state merges performed
# TYPE stateweave_merges_total counter
stateweave_merges_total {}

# HELP stateweave_sync_sent_total Total sync messages sent
# TYPE stateweave_sync_sent_total counter
stateweave_sync_sent_total {}

# HELP stateweave_sync_received_total Total sync messages received
# TYPE stateweave_sync_received_total counter
stateweave_sync_received_total {}

# HELP stateweave_storage_writes_total Total storage write operations
# TYPE stateweave_storage_writes_total counter
stateweave_storage_writes_total {}

# HELP stateweave_storage_reads_total Total storage read operations
# TYPE stateweave_storage_reads_total counter
stateweave_storage_reads_total {}

# HELP stateweave_wasm_executions_total Total WASM executions
# TYPE stateweave_wasm_executions_total counter
stateweave_wasm_executions_total {}

# HELP stateweave_errors_total Total errors
# TYPE stateweave_errors_total counter
stateweave_errors_total {}
"#,
            self.operations_created.load(Ordering::Relaxed),
            self.operations_applied.load(Ordering::Relaxed),
            self.merges_performed.load(Ordering::Relaxed),
            self.sync_messages_sent.load(Ordering::Relaxed),
            self.sync_messages_received.load(Ordering::Relaxed),
            self.storage_writes.load(Ordering::Relaxed),
            self.storage_reads.load(Ordering::Relaxed),
            self.wasm_executions.load(Ordering::Relaxed),
            self.errors.load(Ordering::Relaxed),
        )
    }
}
