use thiserror::Error;

/// Core errors for StateWeave operations
#[derive(Error, Debug)]
pub enum StateWeaveError {
    #[error("Operation verification failed: {0}")]
    VerificationFailed(String),

    #[error("Invalid operation payload: {0}")]
    InvalidPayload(String),

    #[error("Signature error: {0}")]
    SignatureError(String),

    #[error("Storage error: {0}")]
    StorageError(String),

    #[error("Serialization error: {0}")]
    SerializationError(String),

    #[error("WASM execution error: {0}")]
    WasmError(String),

    #[error("Sync error: {0}")]
    SyncError(String),

    #[error("Key not found: {0}")]
    KeyNotFound(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// Result type for StateWeave operations
pub type Result<T> = std::result::Result<T, StateWeaveError>;

// Conversion implementations
impl From<serde_json::Error> for StateWeaveError {
    fn from(err: serde_json::Error) -> Self {
        StateWeaveError::SerializationError(err.to_string())
    }
}

impl From<rusqlite::Error> for StateWeaveError {
    fn from(err: rusqlite::Error) -> Self {
        StateWeaveError::StorageError(err.to_string())
    }
}

impl From<ed25519_dalek::SignatureError> for StateWeaveError {
    fn from(err: ed25519_dalek::SignatureError) -> Self {
        StateWeaveError::SignatureError(err.to_string())
    }
}
