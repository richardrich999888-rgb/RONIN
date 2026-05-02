use tracing::{info, error, debug};

/// Initialize the tracing subscriber with environment filter
pub fn init_logging() {
    use tracing_subscriber::{fmt, EnvFilter};
    
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .with_file(true)
        .with_line_number(true)
        .init();
}

/// Create a span for operation processing
#[macro_export]
macro_rules! operation_span {
    ($op_id:expr) => {
        tracing::span!(tracing::Level::INFO, "operation", id = %hex::encode(&$op_id[..4]))
    };
}

/// Log an operation creation
pub fn log_operation_created(op_id: &[u8; 32], issuer: &[u8; 32]) {
    info!(
        op_id = %hex::encode(&op_id[..8]),
        issuer = %hex::encode(&issuer[..8]),
        "Operation created"
    );
}

/// Log a merge operation
pub fn log_merge(ops_count: usize, result_keys: usize) {
    info!(
        ops_count = ops_count,
        result_keys = result_keys,
        "State merge completed"
    );
}

/// Log a sync event
pub fn log_sync_event(peer: &str, ops_received: usize) {
    info!(
        peer = peer,
        ops_received = ops_received,
        "Sync completed with peer"
    );
}

/// Log storage operation
pub fn log_storage_write(op_id: &[u8; 32]) {
    debug!(
        op_id = %hex::encode(&op_id[..8]),
        "Operation persisted to storage"
    );
}

/// Log an error
pub fn log_error(context: &str, error: &dyn std::error::Error) {
    error!(
        context = context,
        error = %error,
        "Error occurred"
    );
}
