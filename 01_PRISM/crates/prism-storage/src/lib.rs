//! PRISM Storage Adapter crate.
//!
//! Implements the [`IdentityRegistry`] and [`AttestationStore`] port traits
//! from `prism-core::ports` using in-memory storage.
//!
//! Phase 2: In-memory `HashMap` storage for both registries.
//! Phase 3: RocksDB persistent storage backend.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use prism_core::ports::{AttestationStore, IdentityRegistry};
use prism_types::attestation::ContentAttestation;
use prism_types::crypto::Hash256;
use prism_types::identity::{AIEntityIdentity, EntityId};

/// In-memory identity registry implementing `IdentityRegistry`.
///
/// Thread-safe via `Arc<RwLock<...>>`. Suitable for testing and
/// single-node deployments. Production deployments should use
/// the RocksDB backend (Phase 3).
#[derive(Clone)]
pub struct InMemoryIdentityRegistry {
    store: Arc<RwLock<HashMap<Vec<u8>, AIEntityIdentity>>>,
}

impl InMemoryIdentityRegistry {
    pub fn new() -> Self {
        Self {
            store: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Returns the number of registered identities.
    pub fn len(&self) -> usize {
        self.store.read().unwrap().len()
    }

    /// Returns true if no identities are registered.
    pub fn is_empty(&self) -> bool {
        self.store.read().unwrap().is_empty()
    }
}

impl Default for InMemoryIdentityRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl IdentityRegistry for InMemoryIdentityRegistry {
    fn lookup(&self, entity_id: &EntityId) -> Result<AIEntityIdentity, String> {
        let store = self.store.read().map_err(|e| format!("Lock poisoned: {e}"))?;
        store
            .get(entity_id.as_bytes())
            .cloned()
            .ok_or_else(|| format!("Entity not found: {:?}", entity_id.as_bytes()))
    }

    fn register(&self, identity: &AIEntityIdentity) -> Result<(), String> {
        let mut store = self
            .store
            .write()
            .map_err(|e| format!("Lock poisoned: {e}"))?;

        if identity.revoked {
            return Err("Cannot register a revoked identity".to_string());
        }

        store.insert(identity.entity_id.as_bytes().to_vec(), identity.clone());
        Ok(())
    }

    fn revoke(&self, entity_id: &EntityId) -> Result<(), String> {
        let mut store = self
            .store
            .write()
            .map_err(|e| format!("Lock poisoned: {e}"))?;

        match store.get_mut(entity_id.as_bytes()) {
            Some(identity) => {
                identity.revoked = true;
                Ok(())
            }
            None => Err(format!("Entity not found: {:?}", entity_id.as_bytes())),
        }
    }
}

/// In-memory attestation store implementing `AttestationStore`.
///
/// Thread-safe via `Arc<RwLock<...>>`.
#[derive(Clone)]
pub struct InMemoryAttestationStore {
    store: Arc<RwLock<HashMap<Hash256, ContentAttestation>>>,
}

impl InMemoryAttestationStore {
    pub fn new() -> Self {
        Self {
            store: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Returns the number of stored attestations.
    pub fn len(&self) -> usize {
        self.store.read().unwrap().len()
    }

    /// Returns true if no attestations are stored.
    pub fn is_empty(&self) -> bool {
        self.store.read().unwrap().is_empty()
    }
}

impl Default for InMemoryAttestationStore {
    fn default() -> Self {
        Self::new()
    }
}

impl AttestationStore for InMemoryAttestationStore {
    fn store(&self, attestation: &ContentAttestation) -> Result<(), String> {
        let mut store = self
            .store
            .write()
            .map_err(|e| format!("Lock poisoned: {e}"))?;
        store.insert(attestation.content_hash, attestation.clone());
        Ok(())
    }

    fn lookup(&self, content_hash: &Hash256) -> Result<Option<ContentAttestation>, String> {
        let store = self.store.read().map_err(|e| format!("Lock poisoned: {e}"))?;
        Ok(store.get(content_hash).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_types::attestation::{ContentAttestation, VerifierSig};
    use prism_types::crypto::{DilithiumPublicKey, DilithiumSignature, VrfProof};
    use prism_types::identity::{
        AIEntityIdentity, Authorization, Capability, EntityId, EntityType,
    };
    use prism_types::verifier::{
        AttestationEvidence, AttestationType, VerifierAnalysisSummary, VerifierId,
    };

    fn make_identity(id: u8) -> AIEntityIdentity {
        AIEntityIdentity {
            entity_id: EntityId::new(vec![id; 32]),
            entity_type: EntityType::LargeLanguageModel,
            dilithium_pk: DilithiumPublicKey(vec![id; 1952]),
            model_lineage_root: [id; 32],
            parent_entity: None,
            capabilities: vec![Capability::TextGeneration],
            authorization_chain: vec![],
            created_at: 1000,
            signature: DilithiumSignature(vec![id; 3293]),
            issuer_signature: DilithiumSignature(vec![id; 3293]),
            revoked: false,
        }
    }

    fn make_attestation(hash: [u8; 32]) -> ContentAttestation {
        ContentAttestation {
            content_hash: hash,
            attestation_type: AttestationType::Authentic,
            confidence: 0.95,
            verifier_signatures: vec![VerifierSig {
                verifier_id: VerifierId::new(vec![1; 32]),
                signature: DilithiumSignature(vec![1; 3293]),
            }],
            committee_root: [0xAA; 32],
            vrf_proofs: vec![VrfProof(vec![0xBB; 32])],
            timestamp: 1000,
            evidence: AttestationEvidence {
                summaries: vec![VerifierAnalysisSummary {
                    verifier_id: VerifierId::new(vec![1; 32]),
                    attestation_type: AttestationType::Authentic,
                    aes_score: 0.9,
                    confidence: 0.95,
                }],
                authentic_count: 1,
                synthetic_count: 0,
                manipulated_count: 0,
                uncertain_count: 0,
            },
            master_signature: DilithiumSignature(vec![0xCC; 3293]),
        }
    }

    // ═══════ IdentityRegistry Tests ═══════

    #[test]
    fn test_register_and_lookup() {
        let registry = InMemoryIdentityRegistry::new();
        let identity = make_identity(1);
        registry.register(&identity).unwrap();
        let found = registry.lookup(&identity.entity_id).unwrap();
        assert_eq!(found.entity_id, identity.entity_id);
    }

    #[test]
    fn test_lookup_not_found() {
        let registry = InMemoryIdentityRegistry::new();
        let result = registry.lookup(&EntityId::new(vec![99; 32]));
        assert!(result.is_err());
    }

    #[test]
    fn test_register_revoked_fails() {
        let registry = InMemoryIdentityRegistry::new();
        let mut identity = make_identity(2);
        identity.revoked = true;
        let result = registry.register(&identity);
        assert!(result.is_err());
    }

    #[test]
    fn test_revoke_identity() {
        let registry = InMemoryIdentityRegistry::new();
        let identity = make_identity(3);
        registry.register(&identity).unwrap();

        registry.revoke(&identity.entity_id).unwrap();
        let found = registry.lookup(&identity.entity_id).unwrap();
        assert!(found.revoked);
    }

    #[test]
    fn test_revoke_not_found() {
        let registry = InMemoryIdentityRegistry::new();
        let result = registry.revoke(&EntityId::new(vec![99; 32]));
        assert!(result.is_err());
    }

    #[test]
    fn test_registry_len() {
        let registry = InMemoryIdentityRegistry::new();
        assert!(registry.is_empty());
        registry.register(&make_identity(1)).unwrap();
        registry.register(&make_identity(2)).unwrap();
        assert_eq!(registry.len(), 2);
    }

    #[test]
    fn test_register_overwrites() {
        let registry = InMemoryIdentityRegistry::new();
        let mut id1 = make_identity(1);
        id1.capabilities = vec![Capability::TextGeneration];
        registry.register(&id1).unwrap();

        let mut id2 = make_identity(1); // Same entity_id
        id2.capabilities = vec![Capability::ImageGeneration];
        registry.register(&id2).unwrap();

        let found = registry.lookup(&EntityId::new(vec![1; 32])).unwrap();
        assert_eq!(found.capabilities, vec![Capability::ImageGeneration]);
        assert_eq!(registry.len(), 1);
    }

    // ═══════ AttestationStore Tests ═══════

    #[test]
    fn test_store_and_lookup_attestation() {
        let store = InMemoryAttestationStore::new();
        let hash = [0x42; 32];
        let att = make_attestation(hash);
        store.store(&att).unwrap();

        let found = store.lookup(&hash).unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().content_hash, hash);
    }

    #[test]
    fn test_lookup_attestation_not_found() {
        let store = InMemoryAttestationStore::new();
        let result = store.lookup(&[0xFF; 32]).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_store_overwrites() {
        let store = InMemoryAttestationStore::new();
        let hash = [0x42; 32];

        let att1 = make_attestation(hash);
        store.store(&att1).unwrap();

        let mut att2 = make_attestation(hash);
        att2.confidence = 0.5;
        store.store(&att2).unwrap();

        let found = store.lookup(&hash).unwrap().unwrap();
        assert!((found.confidence - 0.5).abs() < f64::EPSILON);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn test_store_multiple_attestations() {
        let store = InMemoryAttestationStore::new();
        store.store(&make_attestation([1; 32])).unwrap();
        store.store(&make_attestation([2; 32])).unwrap();
        store.store(&make_attestation([3; 32])).unwrap();
        assert_eq!(store.len(), 3);
    }

    #[test]
    fn test_store_is_empty() {
        let store = InMemoryAttestationStore::new();
        assert!(store.is_empty());
        store.store(&make_attestation([1; 32])).unwrap();
        assert!(!store.is_empty());
    }
}
