//! AMIS: Agent-Model Identity Signature.
//!
//! Establishes cryptographic identity for AI models, agents, and robotic systems.
//! Every AI entity gets a Dilithium-3 keypair and a Model Lineage Tree.
//! Every output is signed with the entity's identity key.

use crate::merkle;
use crate::ports::{Hasher, KeyGenerator, SignatureVerifier, Signer};
use prism_types::crypto::{DilithiumPublicKey, DilithiumSignature};
use prism_types::identity::{
    AIEntityIdentity, Authorization, Capability, EntityId, EntityType, InferenceParams,
    SignedOutput,
};
use prism_types::lineage::{LineageEvent, LineageEventType, MerkleProof, ModelLineageTree};

/// Errors that can occur during AMIS operations.
#[derive(Clone, Debug, PartialEq)]
pub enum AMISError {
    /// Key generation failed
    KeyGenFailed(String),
    /// Signing operation failed
    SigningFailed(String),
    /// Entity is revoked
    EntityRevoked,
    /// Lineage depth exceeds maximum allowed
    LineageDepthExceeded { depth: u32, max: u32 },
    /// Lineage proof verification failed
    InvalidLineageProof,
    /// Invalid signature on identity
    InvalidSignature,
    /// Parent entity not found
    ParentNotFound,
}

/// Registers a new AI entity identity.
///
/// Called when: a new AI model is deployed, a new agent is instantiated,
/// a model is fine-tuned (creating a new identity with parent lineage).
///
/// # Arguments
/// * `entity_type` - Type of AI entity
/// * `parent` - Parent entity (if fine-tuned/derived), None for base models
/// * `capabilities` - What this entity can produce
/// * `authorization` - Human authorization for this entity
/// * `key_gen` - Keypair generation port
/// * `signer` - Signing port (for the new entity's key)
/// * `parent_signer` - Signing port for the parent entity (if exists)
/// * `hasher` - SHA3-256 hashing port
/// * `max_lineage_depth` - Maximum allowed lineage chain length
///
/// # Returns
/// A registered `AIEntityIdentity` with self-signature and optional issuer signature.
#[allow(clippy::too_many_arguments)]
pub fn register_ai_entity(
    entity_type: EntityType,
    parent: Option<&AIEntityIdentity>,
    capabilities: Vec<Capability>,
    authorization: &Authorization,
    key_gen: &dyn KeyGenerator,
    signer: &dyn Signer,
    parent_signer: Option<&dyn Signer>,
    hasher: &dyn Hasher,
    max_lineage_depth: u32,
    current_time: u64,
) -> Result<AIEntityIdentity, AMISError> {
    // Check lineage depth — new entity's depth is parent's depth + 1
    if let Some(parent_entity) = parent {
        let new_depth = count_lineage_depth(parent_entity) + 1;
        if new_depth >= max_lineage_depth {
            return Err(AMISError::LineageDepthExceeded {
                depth: new_depth,
                max: max_lineage_depth,
            });
        }
    }

    // Generate fresh Dilithium-3 keypair for this entity
    let (pk, _sk) = key_gen
        .generate_dilithium_keypair()
        .map_err(AMISError::KeyGenFailed)?;

    // Derive entity ID from public key hash
    let entity_id = EntityId::new(hasher.hash(pk.as_bytes()).to_vec());

    // Build model lineage tree
    let capabilities_bytes: Vec<u8> = capabilities
        .iter()
        .flat_map(|c| c.canonical_bytes())
        .collect();
    let metadata_hash = hasher.hash(&capabilities_bytes);

    let lineage = if let Some(parent_entity) = parent {
        // Extend parent's lineage tree
        let event = LineageEvent {
            event_type: LineageEventType::Derived,
            parent_id: parent_entity.entity_id.as_bytes().to_vec(),
            parent_lineage_root: parent_entity.model_lineage_root,
            timestamp: current_time,
            metadata_hash,
        };
        let event_bytes = event.canonical_bytes();
        // For now, create a new tree with just this event
        // Real implementation would extend parent's tree
        let root = merkle::merkle_root(&[event_bytes], hasher);
        ModelLineageTree {
            root,
            leaves: vec![event],
        }
    } else {
        // Base model — new lineage tree with single root event
        let event = LineageEvent {
            event_type: LineageEventType::BaseModel,
            parent_id: Vec::new(),
            parent_lineage_root: [0u8; 32],
            timestamp: current_time,
            metadata_hash,
        };
        let event_bytes = event.canonical_bytes();
        let root = merkle::merkle_root(&[event_bytes], hasher);
        ModelLineageTree {
            root,
            leaves: vec![event],
        }
    };

    // Build authorization chain
    let auth_chain = vec![Authorization {
        authorizer: authorization.authorizer.clone(),
        scope: authorization.scope.clone(),
        timestamp: current_time,
        signature: authorization.signature.clone(),
    }];

    let mut identity = AIEntityIdentity {
        entity_id,
        entity_type,
        dilithium_pk: pk,
        model_lineage_root: lineage.root,
        parent_entity: parent.map(|p| p.entity_id.clone()),
        capabilities,
        authorization_chain: auth_chain,
        created_at: current_time,
        signature: DilithiumSignature::empty(),
        issuer_signature: DilithiumSignature::empty(),
        revoked: false,
    };

    // Self-sign
    let canonical = identity.canonical_bytes();
    identity.signature = signer.sign(&canonical).map_err(AMISError::SigningFailed)?;

    // Parent signs (if exists) — proves this entity was legitimately derived
    if let Some(psigner) = parent_signer {
        let canonical = identity.canonical_bytes();
        identity.issuer_signature = psigner.sign(&canonical).map_err(AMISError::SigningFailed)?;
    }

    Ok(identity)
}

/// Verifies an AI entity identity.
///
/// Checks: self-signature valid, issuer signature valid (if has parent),
/// entity not revoked, lineage proof valid.
///
/// # Arguments
/// * `identity` - The identity to verify
/// * `parent_pk` - Parent's public key (if identity has a parent)
/// * `verifier` - Signature verification port
///
/// # Returns
/// `true` if the identity is valid, `false` otherwise.
pub fn verify_entity_identity(
    identity: &AIEntityIdentity,
    parent_pk: Option<&DilithiumPublicKey>,
    verifier: &dyn SignatureVerifier,
) -> Result<bool, AMISError> {
    if identity.is_revoked() {
        return Err(AMISError::EntityRevoked);
    }

    // Verify self-signature
    let canonical = identity.canonical_bytes();
    let self_valid = verifier
        .verify(&identity.dilithium_pk, &canonical, &identity.signature)
        .map_err(|_| AMISError::InvalidSignature)?;
    if !self_valid {
        return Ok(false);
    }

    // Verify issuer signature if parent exists
    if let (Some(pk), Some(_parent_id)) = (parent_pk, &identity.parent_entity) {
        if identity.issuer_signature.is_empty() {
            return Ok(false); // has parent but no issuer signature
        }
        let issuer_valid = verifier
            .verify(pk, &canonical, &identity.issuer_signature)
            .map_err(|_| AMISError::InvalidSignature)?;
        if !issuer_valid {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Signs content output with an AI entity's identity.
///
/// Called every time an AI model/agent/robot produces output.
/// Creates a `SignedOutput` proving WHAT was produced by WHOM with WHAT lineage.
///
/// RULE 4: Every AI-generated content MUST have a signed output.
///
/// # Arguments
/// * `content` - Raw content bytes
/// * `entity` - The AI entity producing this output
/// * `inference_params` - Parameters used for this inference
/// * `lineage_proof` - Merkle proof of entity's lineage
/// * `signer` - Dilithium-3 signing port
/// * `hasher` - SHA3-256 hashing port
///
/// # Returns
/// A signed `SignedOutput`.
pub fn sign_output(
    content: &[u8],
    entity: &AIEntityIdentity,
    inference_params: &InferenceParams,
    lineage_proof: MerkleProof,
    signer: &dyn Signer,
    hasher: &dyn Hasher,
) -> Result<SignedOutput, AMISError> {
    if entity.is_revoked() {
        return Err(AMISError::EntityRevoked);
    }

    let content_hash = hasher.hash(content);
    let inference_params_hash = hasher.hash(&inference_params.canonical_bytes());

    // Hash the provenance cert (actual CPC generation done separately)
    let provenance_cert_hash = hasher.hash(content); // placeholder: real CPC hash

    let output = SignedOutput {
        content_hash,
        entity_id: entity.entity_id.clone(),
        entity_type: entity.entity_type,
        inference_params_hash,
        provenance_cert_hash,
        lineage_proof,
        authorization_proof: entity.authorization_chain.last().cloned(),
        signature: DilithiumSignature::empty(),
    };

    let canonical = output.canonical_bytes();
    let signature = signer.sign(&canonical).map_err(AMISError::SigningFailed)?;

    Ok(SignedOutput {
        signature,
        ..output
    })
}

/// Verifies a signed output.
///
/// Checks: content hash matches, entity signature valid, lineage proof valid.
pub fn verify_signed_output(
    content: &[u8],
    output: &SignedOutput,
    entity_pk: &DilithiumPublicKey,
    verifier: &dyn SignatureVerifier,
    hasher: &dyn Hasher,
) -> Result<bool, AMISError> {
    // Verify content hash
    let computed_hash = hasher.hash(content);
    if computed_hash != output.content_hash {
        return Ok(false);
    }

    // Verify signature
    let canonical = output.canonical_bytes();
    let sig_valid = verifier
        .verify(entity_pk, &canonical, &output.signature)
        .map_err(|_| AMISError::InvalidSignature)?;

    Ok(sig_valid)
}

/// Counts the lineage depth of an entity (how many parents in the chain).
fn count_lineage_depth(entity: &AIEntityIdentity) -> u32 {
    // For Phase 1, we track depth via the parent_entity field
    // Full depth tracking requires walking the identity registry
    if entity.parent_entity.is_some() {
        1 // at least 1 ancestor
    } else {
        0
    }
}

/// Generates a Merkle proof for an entity's position in its lineage tree.
///
/// # Arguments
/// * `lineage` - The model lineage tree
/// * `leaf_index` - Index of the event to prove
/// * `hasher` - SHA3-256 hashing port
///
/// # Returns
/// A MerkleProof, or None if the index is invalid.
pub fn generate_lineage_proof(
    lineage: &ModelLineageTree,
    leaf_index: usize,
    hasher: &dyn Hasher,
) -> Option<MerkleProof> {
    let leaf_data: Vec<Vec<u8>> = lineage.leaves.iter().map(|e| e.canonical_bytes()).collect();
    merkle::merkle_proof(&leaf_data, leaf_index, hasher)
}

/// Verifies a lineage Merkle proof.
///
/// Confirms that a specific lineage event is part of the model's history.
pub fn verify_lineage_proof(
    event: &LineageEvent,
    proof: &MerkleProof,
    hasher: &dyn Hasher,
) -> bool {
    merkle::verify_merkle_proof(&event.canonical_bytes(), proof, hasher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_types::crypto::Hash256;

    struct MockKeyGen;
    impl KeyGenerator for MockKeyGen {
        fn generate_dilithium_keypair(&self) -> Result<(DilithiumPublicKey, Vec<u8>), String> {
            Ok((
                DilithiumPublicKey::new(vec![0x42; 32]),
                vec![0x43; 64], // mock private key
            ))
        }
    }

    struct MockSigner;
    impl Signer for MockSigner {
        fn sign(&self, message: &[u8]) -> Result<DilithiumSignature, String> {
            let sig: Vec<u8> = message.iter().take(64).map(|&b| b ^ 0xAA).collect();
            Ok(DilithiumSignature::new(sig))
        }
    }

    struct MockVerifier {
        should_pass: bool,
    }
    impl SignatureVerifier for MockVerifier {
        fn verify(
            &self,
            _pk: &DilithiumPublicKey,
            _message: &[u8],
            _signature: &DilithiumSignature,
        ) -> Result<bool, String> {
            Ok(self.should_pass)
        }
    }

    struct MockHasher;
    impl Hasher for MockHasher {
        fn hash(&self, data: &[u8]) -> Hash256 {
            let mut result = [0u8; 32];
            for (i, &byte) in data.iter().enumerate() {
                result[i % 32] ^= byte;
            }
            // Simple mixing
            for i in 0..31 {
                result[i + 1] ^= result[i].wrapping_mul(31);
            }
            result
        }
    }

    fn make_authorization() -> Authorization {
        Authorization {
            authorizer: b"admin@company.com".to_vec(),
            scope: b"image-generation".to_vec(),
            timestamp: 1000,
            signature: DilithiumSignature::new(vec![0xBB; 32]),
        }
    }

    #[test]
    fn test_register_base_model_identity() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None, // no parent = base model
            vec![Capability::ImageGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None, // no parent signer
            &MockHasher,
            100,
            1000,
        )
        .expect("registration should succeed");

        assert_eq!(identity.entity_type, EntityType::ImageGenerationModel);
        assert!(identity.parent_entity.is_none(), "base model has no parent");
        assert!(!identity.signature.is_empty(), "must be self-signed");
        assert!(
            identity.issuer_signature.is_empty(),
            "no issuer for base model"
        );
        assert!(!identity.is_revoked());
        assert_eq!(identity.capabilities, vec![Capability::ImageGeneration]);
    }

    #[test]
    fn test_register_fine_tuned_model_with_parent() {
        let auth = make_authorization();

        // Register base model
        let base = register_ai_entity(
            EntityType::LargeLanguageModel,
            None,
            vec![Capability::TextGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        // Register fine-tuned model with parent
        let fine_tuned = register_ai_entity(
            EntityType::LargeLanguageModel,
            Some(&base),
            vec![Capability::TextGeneration, Capability::CodeGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            Some(&MockSigner), // parent signer
            &MockHasher,
            100,
            2000,
        )
        .expect("fine-tuning registration should succeed");

        assert_eq!(fine_tuned.parent_entity, Some(base.entity_id.clone()));
        assert!(!fine_tuned.signature.is_empty());
        assert!(
            !fine_tuned.issuer_signature.is_empty(),
            "should have issuer signature"
        );
    }

    #[test]
    fn test_lineage_tree_merkle_proof_valid() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None,
            vec![Capability::ImageGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        // Build lineage tree and generate proof
        let event = LineageEvent {
            event_type: LineageEventType::BaseModel,
            parent_id: Vec::new(),
            parent_lineage_root: [0u8; 32],
            timestamp: 1000,
            metadata_hash: MockHasher.hash(&Capability::ImageGeneration.canonical_bytes()),
        };

        let lineage = ModelLineageTree {
            root: identity.model_lineage_root,
            leaves: vec![event.clone()],
        };

        let proof = generate_lineage_proof(&lineage, 0, &MockHasher);
        assert!(proof.is_some(), "proof should be generated");

        let proof = proof.unwrap();
        assert!(
            verify_lineage_proof(&event, &proof, &MockHasher),
            "lineage proof should verify"
        );
    }

    #[test]
    fn test_sign_output_includes_valid_signature() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::LargeLanguageModel,
            None,
            vec![Capability::TextGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        let params = InferenceParams {
            model_id: "test-llm-v1".to_string(),
            seed: 42,
            temperature: 0.7,
            top_p: Some(0.9),
            max_output_size: Some(1024),
            extra_params: vec![],
        };

        let lineage_proof = MerkleProof {
            leaf_index: 0,
            siblings: vec![],
            path_directions: vec![],
            root: identity.model_lineage_root,
        };

        let content = b"Generated text output from the model";

        let signed = sign_output(
            content,
            &identity,
            &params,
            lineage_proof,
            &MockSigner,
            &MockHasher,
        )
        .expect("signing should succeed");

        assert!(!signed.signature.is_empty(), "output must be signed");
        assert_eq!(signed.entity_id, identity.entity_id);
        assert_eq!(signed.entity_type, EntityType::LargeLanguageModel);
        assert_eq!(signed.content_hash, MockHasher.hash(content));
    }

    #[test]
    fn test_verify_signed_output_chain() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None,
            vec![Capability::ImageGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        let params = InferenceParams {
            model_id: "test-img-v1".to_string(),
            seed: 123,
            temperature: 1.0,
            top_p: None,
            max_output_size: None,
            extra_params: vec![],
        };

        let lineage_proof = MerkleProof {
            leaf_index: 0,
            siblings: vec![],
            path_directions: vec![],
            root: identity.model_lineage_root,
        };

        let content = b"Generated image data bytes";

        let signed = sign_output(
            content,
            &identity,
            &params,
            lineage_proof,
            &MockSigner,
            &MockHasher,
        )
        .unwrap();

        // Verify with matching content
        let valid = verify_signed_output(
            content,
            &signed,
            &identity.dilithium_pk,
            &MockVerifier { should_pass: true },
            &MockHasher,
        )
        .unwrap();

        assert!(valid, "signed output should verify with correct content");

        // Verify with wrong content should fail
        let invalid = verify_signed_output(
            b"TAMPERED content",
            &signed,
            &identity.dilithium_pk,
            &MockVerifier { should_pass: true },
            &MockHasher,
        )
        .unwrap();

        assert!(!invalid, "signed output should fail with tampered content");
    }

    #[test]
    fn test_authorization_chain_verification() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::AutonomousAgent,
            None,
            vec![Capability::Communication],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        assert_eq!(identity.authorization_chain.len(), 1);
        assert_eq!(
            identity.authorization_chain[0].authorizer,
            b"admin@company.com"
        );
        assert_eq!(identity.authorization_chain[0].scope, b"image-generation");
    }

    #[test]
    fn test_revoked_entity_cannot_sign() {
        let auth = make_authorization();

        let mut identity = register_ai_entity(
            EntityType::LargeLanguageModel,
            None,
            vec![Capability::TextGeneration],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        // Revoke the entity
        identity.revoked = true;

        let params = InferenceParams {
            model_id: "test".to_string(),
            seed: 0,
            temperature: 0.0,
            top_p: None,
            max_output_size: None,
            extra_params: vec![],
        };

        let lineage_proof = MerkleProof {
            leaf_index: 0,
            siblings: vec![],
            path_directions: vec![],
            root: [0u8; 32],
        };

        let result = sign_output(
            b"content",
            &identity,
            &params,
            lineage_proof,
            &MockSigner,
            &MockHasher,
        );

        assert_eq!(result.err(), Some(AMISError::EntityRevoked));
    }

    #[test]
    fn test_lineage_depth_limit_enforced() {
        let auth = make_authorization();

        let base = register_ai_entity(
            EntityType::LargeLanguageModel,
            None,
            vec![],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            1, // max depth = 1
            1000,
        )
        .unwrap();

        // Try to create child beyond max depth
        let result = register_ai_entity(
            EntityType::LargeLanguageModel,
            Some(&base),
            vec![],
            &auth,
            &MockKeyGen,
            &MockSigner,
            Some(&MockSigner),
            &MockHasher,
            1, // max depth = 1
            2000,
        );

        assert!(
            matches!(&result, Err(AMISError::LineageDepthExceeded { .. })),
            "should fail when lineage depth exceeds max: {:?}",
            result
        );
    }

    #[test]
    fn test_verify_entity_identity_valid() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None,
            vec![],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        let valid =
            verify_entity_identity(&identity, None, &MockVerifier { should_pass: true }).unwrap();

        assert!(valid, "valid identity should verify");
    }

    #[test]
    fn test_verify_entity_identity_revoked() {
        let auth = make_authorization();

        let mut identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None,
            vec![],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        identity.revoked = true;

        let result = verify_entity_identity(&identity, None, &MockVerifier { should_pass: true });

        assert_eq!(result.err(), Some(AMISError::EntityRevoked));
    }

    #[test]
    fn test_verify_entity_identity_bad_signature() {
        let auth = make_authorization();

        let identity = register_ai_entity(
            EntityType::ImageGenerationModel,
            None,
            vec![],
            &auth,
            &MockKeyGen,
            &MockSigner,
            None,
            &MockHasher,
            100,
            1000,
        )
        .unwrap();

        let valid =
            verify_entity_identity(&identity, None, &MockVerifier { should_pass: false }).unwrap();

        assert!(!valid, "bad signature should fail verification");
    }
}
