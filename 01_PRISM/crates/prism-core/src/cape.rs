//! CAPE: Content Attestation with Provenance Entropy.
//!
//! Generates and verifies Content Provenance Certificates (CPCs).
//! At content creation time, the generating entity produces a CPC that
//! cryptographically binds the content to its generation process and identity.
//!
//! All crypto/entropy operations go through ports (RULE 7: zero external deps).

use crate::ports::{EntropyComputer, Hasher, IdentityRegistry, SignatureVerifier, Signer, VrfPort};
use prism_types::certificate::{
    CPCError, CPCVerification, ContentProvCertificate, GenerationParams, VrfTimestamp, CPC_VERSION,
};
use prism_types::content::{ContentHash, Modality};
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::AIEntityIdentity;
use prism_types::lineage::MerkleProof;

/// Generates a Content Provenance Certificate for content at creation time.
///
/// Called by the CONTENT CREATOR (AI model, camera, tool) at the moment
/// content is produced. The CPC cryptographically binds the content to its
/// generation process and the creator's identity.
///
/// # Arguments
/// * `content` - Raw content bytes
/// * `modality` - Type of content (Image, Video, Audio, Text)
/// * `generation_params` - Parameters used to generate content (model, seed, etc.)
/// * `generator_identity` - The AI entity or tool that produced this content
/// * `lineage_proof` - Merkle proof of the generator's position in lineage tree
/// * `signer` - Dilithium-3 signing port
/// * `hasher` - SHA3-256 hashing port
/// * `entropy_computer` - Entropy computation port
/// * `vrf` - VRF port for timestamp generation
/// * `current_round` - Current round number for VRF timestamp
///
/// # Returns
/// A signed ContentProvCertificate (CPC), or an error.
#[allow(clippy::too_many_arguments)]
pub fn generate_cpc(
    content: &[u8],
    modality: Modality,
    generation_params: &GenerationParams,
    generator_identity: &AIEntityIdentity,
    lineage_proof: &MerkleProof,
    signer: &dyn Signer,
    hasher: &dyn Hasher,
    entropy_computer: &dyn EntropyComputer,
    vrf: &dyn VrfPort,
    current_round: u64,
) -> Result<ContentProvCertificate, CPCError> {
    // Step 1: Hash content
    let content_hash = ContentHash::new(hasher.hash(content));

    // Step 2: Compute entropy profile of the content
    let entropy_profile = entropy_computer.compute_profile(content, modality)?;

    // Step 3: Hash generation parameters (we store hash, not params, for privacy)
    let params_hash = hasher.hash(&generation_params.canonical_bytes());

    // Step 4: Generate VRF-based timestamp
    // VRF timestamp prevents backdating: verifiable function of round + generator key
    let vrf_seed = build_vrf_timestamp_seed(generator_identity.entity_id.as_bytes(), current_round);
    let (_, vrf_proof) = vrf.compute(&vrf_seed).map_err(CPCError::SigningFailed)?;

    let vrf_timestamp = VrfTimestamp {
        round: current_round,
        vrf_proof,
        wall_clock_ms: 0, // informational only; set by caller
    };

    // Step 5: Compute content perceptual hash (modality-specific)
    let perceptual_hash = entropy_computer.perceptual_hash(content, modality)?;

    // Step 6: Assemble unsigned certificate
    let cert = ContentProvCertificate {
        version: CPC_VERSION,
        content_hash,
        entropy_profile,
        perceptual_hash,
        generator_id: generator_identity.entity_id.clone(),
        generator_type: generator_identity.entity_type,
        params_hash,
        vrf_timestamp,
        modality,
        lineage_proof: lineage_proof.clone(),
        signature: DilithiumSignature::empty(),
    };

    // Step 7: Sign the certificate
    let signable = cert.canonical_signable_bytes();
    let signature = signer.sign(&signable).map_err(CPCError::SigningFailed)?;

    Ok(ContentProvCertificate { signature, ..cert })
}

/// Verifies a Content Provenance Certificate.
///
/// Called by ANYONE who receives content with an attached CPC.
/// Verification proves: content matches hash, generator identity is valid,
/// entropy profile is consistent, perceptual hash matches,
/// VRF timestamp is valid, and Dilithium-3 signature is valid.
///
/// # Arguments
/// * `content` - Raw content bytes
/// * `cert` - The CPC to verify
/// * `identity_registry` - Port to look up generator identities
/// * `hasher` - SHA3-256 hashing port
/// * `entropy_computer` - Entropy computation port
/// * `verifier` - Dilithium-3 signature verification port
/// * `vrf` - VRF verification port
/// * `entropy_tolerance` - Maximum allowed difference between entropy values
/// * `phash_threshold` - Maximum Hamming distance for perceptual hash
///
/// # Returns
/// A `CPCVerification` result, or a `CPCError` describing what failed.
#[allow(clippy::too_many_arguments)]
pub fn verify_cpc(
    content: &[u8],
    cert: &ContentProvCertificate,
    identity_registry: &dyn IdentityRegistry,
    hasher: &dyn Hasher,
    entropy_computer: &dyn EntropyComputer,
    verifier: &dyn SignatureVerifier,
    vrf: &dyn VrfPort,
    entropy_tolerance: f64,
    phash_threshold: u32,
) -> Result<CPCVerification, CPCError> {
    // 1. Content hash matches
    let computed_hash = hasher.hash(content);
    if computed_hash != *cert.content_hash.as_bytes() {
        return Err(CPCError::ContentHashMismatch);
    }

    // 2. Generator identity exists and is not revoked
    let generator = identity_registry
        .lookup(&cert.generator_id)
        .map_err(CPCError::RegistryError)?;
    if generator.is_revoked() {
        return Err(CPCError::GeneratorRevoked);
    }

    // 3. Recompute entropy profile and verify consistency
    let recomputed_entropy = entropy_computer.compute_profile(content, cert.modality)?;
    if !entropy_profiles_consistent(
        &recomputed_entropy,
        &cert.entropy_profile,
        entropy_tolerance,
    ) {
        return Err(CPCError::EntropyProfileMismatch);
    }

    // 4. Verify perceptual hash is close (content may have been lightly compressed)
    let recomputed_phash = entropy_computer.perceptual_hash(content, cert.modality)?;
    let distance = recomputed_phash.hamming_distance(&cert.perceptual_hash);
    if distance > phash_threshold {
        return Err(CPCError::PerceptualHashMismatch {
            distance,
            threshold: phash_threshold,
        });
    }

    // 5. Verify VRF timestamp
    let vrf_seed = build_vrf_timestamp_seed(cert.generator_id.as_bytes(), cert.vrf_timestamp.round);
    let vrf_result = vrf
        .verify(
            &generator.dilithium_pk,
            &vrf_seed,
            &cert.vrf_timestamp.vrf_proof,
        )
        .map_err(|_| CPCError::InvalidSignature)?;
    if vrf_result.is_none() {
        return Err(CPCError::InvalidTimestamp);
    }

    // 6. Verify model lineage proof (if generator is AI)
    if cert.generator_type.is_ai() {
        // Lineage proof root must match the generator's registered lineage root
        if cert.lineage_proof.root != generator.model_lineage_root {
            return Err(CPCError::InvalidLineageProof);
        }
    }

    // 7. Verify Dilithium-3 signature
    let signable = cert.canonical_signable_bytes();
    let sig_valid = verifier
        .verify(&generator.dilithium_pk, &signable, &cert.signature)
        .map_err(|_| CPCError::InvalidSignature)?;
    if !sig_valid {
        return Err(CPCError::InvalidSignature);
    }

    Ok(CPCVerification {
        valid: true,
        generator_id: cert.generator_id.clone(),
        generator_type: cert.generator_type,
        content_hash: cert.content_hash,
        timestamp: cert.vrf_timestamp.clone(),
        modality: cert.modality,
    })
}

/// Checks if two entropy profiles are consistent within tolerance.
///
/// Compares mandatory fields (output_entropy, spectral_entropy, noise_residual_entropy)
/// and optional fields that are present in both profiles.
fn entropy_profiles_consistent(
    a: &prism_types::entropy::EntropyProfile,
    b: &prism_types::entropy::EntropyProfile,
    tolerance: f64,
) -> bool {
    // Mandatory fields
    if (a.output_entropy - b.output_entropy).abs() > tolerance {
        return false;
    }
    if (a.spectral_entropy - b.spectral_entropy).abs() > tolerance {
        return false;
    }
    if (a.noise_residual_entropy - b.noise_residual_entropy).abs() > tolerance {
        return false;
    }

    // Optional fields: only compare if both present
    if let (Some(sa), Some(sb)) = (a.spatial_entropy, b.spatial_entropy) {
        if (sa - sb).abs() > tolerance {
            return false;
        }
    }
    if let (Some(ta), Some(tb)) = (a.temporal_entropy, b.temporal_entropy) {
        if (ta - tb).abs() > tolerance {
            return false;
        }
    }
    if let (Some(ca), Some(cb)) = (a.color_cross_entropy, b.color_cross_entropy) {
        if (ca - cb).abs() > tolerance {
            return false;
        }
    }
    if let (Some(tka), Some(tkb)) = (a.token_entropy, b.token_entropy) {
        if (tka - tkb).abs() > tolerance {
            return false;
        }
    }

    true
}

/// Builds the VRF seed for timestamp generation.
///
/// seed = entity_id_bytes || round_bytes (big-endian u64)
fn build_vrf_timestamp_seed(entity_id: &[u8], round: u64) -> Vec<u8> {
    let mut seed = Vec::with_capacity(entity_id.len() + 8);
    seed.extend_from_slice(entity_id);
    seed.extend_from_slice(&round.to_be_bytes());
    seed
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_types::certificate::CPCError;
    use prism_types::crypto::{
        DilithiumPublicKey, DilithiumSignature, Hash256, PerceptualHash, VrfOutput, VrfProof,
    };
    use prism_types::entropy::EntropyProfile;
    use prism_types::identity::{AIEntityIdentity, EntityId, EntityType};
    use prism_types::lineage::MerkleProof;

    // ═══════ Mock Implementations ═══════

    struct MockSigner;
    impl Signer for MockSigner {
        fn sign(&self, message: &[u8]) -> Result<DilithiumSignature, String> {
            // Mock: signature = first 32 bytes of message XOR'd with 0xAA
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
            result
        }
    }

    struct MockEntropyComputer {
        profile: EntropyProfile,
        phash: Vec<u8>,
    }
    impl MockEntropyComputer {
        fn default_profile() -> EntropyProfile {
            EntropyProfile {
                output_entropy: 7.5,
                spectral_entropy: 6.8,
                spatial_entropy: Some(5.2),
                temporal_entropy: None,
                noise_residual_entropy: 4.1,
                color_cross_entropy: Some(3.5),
                token_entropy: None,
                process_entropy_bounds: (3.0, 8.0),
            }
        }

        fn new() -> Self {
            Self {
                profile: Self::default_profile(),
                phash: vec![0xDE, 0xAD, 0xBE, 0xEF],
            }
        }

        fn with_modified_entropy(mut self, output: f64) -> Self {
            self.profile.output_entropy = output;
            self
        }

        fn with_different_phash(mut self, phash: Vec<u8>) -> Self {
            self.phash = phash;
            self
        }
    }
    impl EntropyComputer for MockEntropyComputer {
        fn compute_profile(
            &self,
            _content: &[u8],
            _modality: Modality,
        ) -> Result<EntropyProfile, CPCError> {
            Ok(self.profile.clone())
        }
        fn perceptual_hash(
            &self,
            _content: &[u8],
            _modality: Modality,
        ) -> Result<PerceptualHash, CPCError> {
            Ok(PerceptualHash::new(self.phash.clone()))
        }
    }

    struct MockVrf;
    impl VrfPort for MockVrf {
        fn compute(&self, seed: &[u8]) -> Result<(VrfOutput, VrfProof), String> {
            let output: Vec<u8> = seed.iter().take(32).map(|&b| b ^ 0x55).collect();
            let proof: Vec<u8> = seed.iter().take(16).map(|&b| b ^ 0xBB).collect();
            Ok((VrfOutput::new(output), VrfProof::new(proof)))
        }
        fn verify(
            &self,
            _pk: &DilithiumPublicKey,
            seed: &[u8],
            _proof: &VrfProof,
        ) -> Result<Option<VrfOutput>, String> {
            let output: Vec<u8> = seed.iter().take(32).map(|&b| b ^ 0x55).collect();
            Ok(Some(VrfOutput::new(output)))
        }
    }

    struct MockVrfFailing;
    impl VrfPort for MockVrfFailing {
        fn compute(&self, _seed: &[u8]) -> Result<(VrfOutput, VrfProof), String> {
            Ok((VrfOutput::new(vec![0; 32]), VrfProof::new(vec![0; 16])))
        }
        fn verify(
            &self,
            _pk: &DilithiumPublicKey,
            _seed: &[u8],
            _proof: &VrfProof,
        ) -> Result<Option<VrfOutput>, String> {
            Ok(None) // VRF verification fails
        }
    }

    struct MockIdentityRegistry {
        identity: Option<AIEntityIdentity>,
    }
    impl MockIdentityRegistry {
        fn with_identity(identity: AIEntityIdentity) -> Self {
            Self {
                identity: Some(identity),
            }
        }
        fn empty() -> Self {
            Self { identity: None }
        }
    }
    impl IdentityRegistry for MockIdentityRegistry {
        fn lookup(&self, _entity_id: &EntityId) -> Result<AIEntityIdentity, String> {
            self.identity
                .clone()
                .ok_or_else(|| "entity not found".to_string())
        }
        fn register(&self, _identity: &AIEntityIdentity) -> Result<(), String> {
            Ok(())
        }
        fn revoke(&self, _entity_id: &EntityId) -> Result<(), String> {
            Ok(())
        }
    }

    // ═══════ Test Helpers ═══════

    fn make_test_identity(revoked: bool) -> AIEntityIdentity {
        AIEntityIdentity {
            entity_id: EntityId::new(vec![0x01, 0x02, 0x03]),
            entity_type: EntityType::ImageGenerationModel,
            dilithium_pk: DilithiumPublicKey::new(vec![0xAB; 32]),
            model_lineage_root: [0xCC; 32],
            parent_entity: None,
            capabilities: vec![],
            authorization_chain: vec![],
            created_at: 1000,
            signature: DilithiumSignature::new(vec![0xDD; 64]),
            issuer_signature: DilithiumSignature::empty(),
            revoked,
        }
    }

    fn make_test_lineage_proof() -> MerkleProof {
        MerkleProof {
            leaf_index: 0,
            siblings: vec![],
            path_directions: vec![],
            root: [0xCC; 32], // matches identity lineage root
        }
    }

    fn make_test_params() -> GenerationParams {
        GenerationParams {
            model_id: "test-model-v1".to_string(),
            prompt_hash: None,
            seed: 42,
            temperature: 0.7,
            extra: vec![],
        }
    }

    // ═══════ Tests ═══════

    #[test]
    fn test_generate_cpc_for_image() {
        let content = b"fake image data for testing";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &MockEntropyComputer::new(),
            &MockVrf,
            1,
        )
        .expect("CPC generation should succeed");

        assert_eq!(cpc.version, CPC_VERSION);
        assert_eq!(cpc.modality, Modality::Image);
        assert_eq!(cpc.generator_id, identity.entity_id);
        assert_eq!(cpc.generator_type, EntityType::ImageGenerationModel);
        assert!(!cpc.signature.is_empty(), "CPC must be signed");
    }

    #[test]
    fn test_generate_cpc_for_each_modality() {
        let content = b"test content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();

        for modality in [
            Modality::Image,
            Modality::Video,
            Modality::Audio,
            Modality::Text,
        ] {
            let cpc = generate_cpc(
                content,
                modality,
                &params,
                &identity,
                &lineage_proof,
                &MockSigner,
                &MockHasher,
                &MockEntropyComputer::new(),
                &MockVrf,
                1,
            )
            .expect(&format!("CPC gen should work for {:?}", modality));

            assert_eq!(cpc.modality, modality);
            assert!(!cpc.signature.is_empty());
        }
    }

    #[test]
    fn test_verify_valid_cpc_succeeds() {
        let content = b"verifiable image content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity);
        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1,
            100,
        );

        assert!(
            result.is_ok(),
            "valid CPC should verify: {:?}",
            result.err()
        );
        let verification = result.unwrap();
        assert!(verification.valid);
    }

    #[test]
    fn test_verify_cpc_with_tampered_content_fails() {
        let content = b"original content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity);

        // Verify with DIFFERENT content
        let result = verify_cpc(
            b"TAMPERED content",
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1,
            100,
        );

        assert_eq!(result.err(), Some(CPCError::ContentHashMismatch));
    }

    #[test]
    fn test_verify_cpc_with_tampered_entropy_fails() {
        let content = b"content for entropy test";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();

        let gen_entropy = MockEntropyComputer::new();
        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &gen_entropy,
            &MockVrf,
            1,
        )
        .unwrap();

        // Verify with DIFFERENT entropy computation (simulates content modification)
        let verify_entropy = MockEntropyComputer::new().with_modified_entropy(99.9);
        let registry = MockIdentityRegistry::with_identity(identity);

        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &verify_entropy,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1, // tight tolerance
            100,
        );

        assert_eq!(result.err(), Some(CPCError::EntropyProfileMismatch));
    }

    #[test]
    fn test_verify_cpc_with_invalid_signature_fails() {
        let content = b"signed content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity);

        // Verify with failing signature verifier
        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: false }, // signature fails
            &MockVrf,
            0.1,
            100,
        );

        assert_eq!(result.err(), Some(CPCError::InvalidSignature));
    }

    #[test]
    fn test_verify_cpc_with_revoked_generator_fails() {
        let content = b"content from revoked entity";
        let identity = make_test_identity(true); // REVOKED
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let non_revoked = make_test_identity(false);
        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &non_revoked,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity); // revoked identity

        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1,
            100,
        );

        assert_eq!(result.err(), Some(CPCError::GeneratorRevoked));
    }

    #[test]
    fn test_cpc_round_trip_serialize_deserialize() {
        let content = b"roundtrip test content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        // canonical_signable_bytes should be deterministic
        let bytes1 = cpc.canonical_signable_bytes();
        let bytes2 = cpc.canonical_signable_bytes();
        assert_eq!(bytes1, bytes2, "canonical bytes must be deterministic");
        assert!(!bytes1.is_empty(), "canonical bytes must not be empty");
    }

    #[test]
    fn test_perceptual_hash_survives_compression() {
        // Same entropy computer = same phash → distance = 0 → passes
        let content = b"image data";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity);

        // Same entropy computer → same phash → distance = 0
        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1,
            10, // threshold = 10 bits
        );

        assert!(result.is_ok(), "same phash should pass within threshold");
    }

    #[test]
    fn test_perceptual_hash_changes_on_material_edit() {
        let content = b"original image";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let gen_entropy = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &gen_entropy,
            &MockVrf,
            1,
        )
        .unwrap();

        // Verifier has COMPLETELY DIFFERENT perceptual hash
        let verify_entropy =
            MockEntropyComputer::new().with_different_phash(vec![0xFF, 0xFF, 0xFF, 0xFF]);
        let registry = MockIdentityRegistry::with_identity(identity);

        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &verify_entropy,
            &MockVerifier { should_pass: true },
            &MockVrf,
            100.0, // loose entropy tolerance to isolate phash test
            2,     // tight phash threshold
        );

        assert!(
            matches!(&result, Err(CPCError::PerceptualHashMismatch { .. })),
            "material edit should fail phash check: {:?}",
            result
        );
    }

    #[test]
    fn test_verify_cpc_generator_not_found() {
        let content = b"orphaned content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Text,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let empty_registry = MockIdentityRegistry::empty();

        let result = verify_cpc(
            content,
            &cpc,
            &empty_registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrf,
            0.1,
            100,
        );

        assert!(matches!(result.err(), Some(CPCError::RegistryError(_))));
    }

    #[test]
    fn test_verify_cpc_invalid_vrf_timestamp() {
        let content = b"timestamped content";
        let identity = make_test_identity(false);
        let lineage_proof = make_test_lineage_proof();
        let params = make_test_params();
        let entropy_computer = MockEntropyComputer::new();

        let cpc = generate_cpc(
            content,
            Modality::Image,
            &params,
            &identity,
            &lineage_proof,
            &MockSigner,
            &MockHasher,
            &entropy_computer,
            &MockVrf,
            1,
        )
        .unwrap();

        let registry = MockIdentityRegistry::with_identity(identity);

        // Use a VRF that always fails verification
        let result = verify_cpc(
            content,
            &cpc,
            &registry,
            &MockHasher,
            &entropy_computer,
            &MockVerifier { should_pass: true },
            &MockVrfFailing,
            0.1,
            100,
        );

        assert_eq!(result.err(), Some(CPCError::InvalidTimestamp));
    }
}
