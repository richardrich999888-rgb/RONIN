//! BFT-DHT port trait and in-memory implementation for DPRL.
//!
//! The DHT stores fingerprint → RecoveryRecord mappings in a BFT-verified
//! distributed hash table. Here we provide the port trait and an in-memory
//! implementation suitable for unit tests and single-node deployment.

use crate::types::{RecoveryRecord, RegistrationError};
use std::collections::HashMap;
use std::sync::Mutex;

/// Port for the BFT-verified distributed hash table.
///
/// In production, this maps to NIST-verified BFT consensus over DHT nodes.
/// In tests, `InMemoryDht` provides a single-node implementation.
pub trait DhtPort: Send + Sync {
    /// Stores a recovery record in the DHT.
    ///
    /// Returns `Ok(())` on success.
    /// Returns `Err(RegistrationError::ConflictingRegistration)` if the same
    /// fingerprint maps to a different CPC (possible attack).
    fn store(&self, record: &RecoveryRecord) -> Result<(), RegistrationError>;

    /// Retrieves all records whose fingerprint matches the given canonical bytes.
    ///
    /// The DHT is an approximate-match lookup — implementations may return
    /// records beyond exact matches. The caller (ResilienceEngine) applies
    /// dual-threshold filtering.
    fn lookup_by_fingerprint_bytes(&self, canonical_bytes: &[u8]) -> Result<Vec<RecoveryRecord>, String>;

    /// Returns the number of records in the DHT.
    fn record_count(&self) -> usize;
}

/// In-memory DHT implementation for tests and single-node deployment.
///
/// Keyed by the canonical fingerprint bytes. Thread-safe via `Mutex`.
pub struct InMemoryDht {
    records: Mutex<HashMap<Vec<u8>, RecoveryRecord>>,
}

impl InMemoryDht {
    /// Creates a new empty in-memory DHT.
    pub fn new() -> Self {
        Self { records: Mutex::new(HashMap::new()) }
    }
}

impl Default for InMemoryDht {
    fn default() -> Self { Self::new() }
}

impl DhtPort for InMemoryDht {
    fn store(&self, record: &RecoveryRecord) -> Result<(), RegistrationError> {
        let key = record.fingerprint.canonical_bytes();
        let mut map = self.records.lock().unwrap();

        if let Some(existing) = map.get(&key) {
            if existing.cpc_hash == record.cpc_hash {
                return Err(RegistrationError::DuplicateRegistration);
            } else {
                return Err(RegistrationError::ConflictingRegistration);
            }
        }

        map.insert(key, record.clone());
        Ok(())
    }

    fn lookup_by_fingerprint_bytes(&self, canonical_bytes: &[u8]) -> Result<Vec<RecoveryRecord>, String> {
        let map = self.records.lock().unwrap();
        // Exact key lookup + approximate: return all records for filtering
        let mut results = Vec::new();
        if let Some(r) = map.get(canonical_bytes) {
            results.push(r.clone());
        }
        // Also return all records (brute-force approx match for small DHTs)
        for r in map.values() {
            if r.fingerprint.canonical_bytes() != canonical_bytes {
                results.push(r.clone());
            }
        }
        Ok(results)
    }

    fn record_count(&self) -> usize {
        self.records.lock().unwrap().len()
    }
}
