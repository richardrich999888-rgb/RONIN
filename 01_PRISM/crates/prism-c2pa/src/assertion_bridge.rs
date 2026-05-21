//! PRISM assertion encoding helpers.
//!
//! Helper functions to convert between PRISM domain types and their C2PA
//! assertion JSON representations for each of the `prism.*` assertion labels.

use crate::assertion_types::{
    AmisAssertionV1, CpcAssertionV1, EacdAssertionV1, EntropyAssertionV1, EntropyFeaturesDto,
    MpcvAssertionV1, PqcAssertionV1,
};
use crate::types::PrismC2paError;
use prism_types::{
    attestation::ContentAttestation,
    certificate::ContentProvCertificate,
    content::Modality,
    entropy::{AuthenticityEntropyScore, Classification, EntropyProfile},
    identity::{AIEntityIdentity, Capability},
};
use sha3::{Digest, Sha3_256};

// ═══════════════════════════════════════════════════════════════════════════
// EACD Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Encodes an EACD Authenticity Entropy Score as a `prism.eacd.v1` assertion.
pub fn encode_eacd_assertion(score: &AuthenticityEntropyScore) -> EacdAssertionV1 {
    EacdAssertionV1 {
        aes_score: score.score,
        confidence: score.confidence,
        modality: modality_to_str(score.modality),
        classification: classification_to_str(score.classification),
        detector_version: score.detector_version,
        features: EntropyFeaturesDto {
            global: score.features.global,
            spatial: score.features.spatial,
            spectral: score.features.spectral,
            color_cross: score.features.color_cross,
            noise_residual: score.features.noise_residual,
            temporal: score.features.temporal,
        },
    }
}

/// Decodes a `prism.eacd.v1` assertion JSON value into a structured type.
pub fn decode_eacd_assertion(value: &serde_json::Value) -> Result<EacdAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.eacd.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// MPCV Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Encodes a PRISM `ContentAttestation` as a `prism.mpcv.v1` assertion.
pub fn encode_mpcv_assertion(attest: &ContentAttestation) -> MpcvAssertionV1 {
    MpcvAssertionV1 {
        content_hash_hex: hex::encode(attest.content_hash),
        attestation_type: attestation_type_to_str(attest.attestation_type),
        confidence: attest.confidence,
        authentic_votes: attest.evidence.authentic_count,
        synthetic_votes: attest.evidence.synthetic_count,
        manipulated_votes: attest.evidence.manipulated_count,
        uncertain_votes: attest.evidence.uncertain_count,
        committee_size: attest.verifier_signatures.len(),
        committee_root_hex: hex::encode(attest.committee_root),
        timestamp_ms: attest.timestamp,
        master_signature_hex: hex::encode(&attest.master_signature.0),
    }
}

/// Decodes a `prism.mpcv.v1` assertion JSON value.
pub fn decode_mpcv_assertion(value: &serde_json::Value) -> Result<MpcvAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.mpcv.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// AMIS Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Encodes a PRISM `AIEntityIdentity` as a `prism.amis.v1` assertion.
pub fn encode_amis_assertion(identity: &AIEntityIdentity) -> AmisAssertionV1 {
    // Hash the full authorization chain for compact representation
    let auth_chain_bytes: Vec<u8> = identity.authorization_chain.iter()
        .flat_map(|a| a.canonical_bytes())
        .collect();
    let auth_chain_hash = Sha3_256::digest(&auth_chain_bytes);

    AmisAssertionV1 {
        entity_id_hex: hex::encode(&identity.entity_id.0),
        entity_type: entity_type_to_str(identity.entity_type),
        dilithium_pk_hex: hex::encode(&identity.dilithium_pk.0),
        model_lineage_root_hex: hex::encode(identity.model_lineage_root),
        parent_entity_id_hex: identity.parent_entity.as_ref().map(|p| hex::encode(&p.0)),
        capabilities: identity.capabilities.iter().map(capability_to_str).collect(),
        authorization_chain_hash_hex: hex::encode(auth_chain_hash.as_slice()),
        created_at_ms: identity.created_at,
    }
}

/// Decodes a `prism.amis.v1` assertion JSON value.
pub fn decode_amis_assertion(value: &serde_json::Value) -> Result<AmisAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.amis.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// Entropy Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Encodes a PRISM `EntropyProfile` as a `prism.entropy.v1` assertion.
pub fn encode_entropy_assertion(profile: &EntropyProfile) -> EntropyAssertionV1 {
    EntropyAssertionV1 {
        output_entropy: profile.output_entropy,
        spectral_entropy: profile.spectral_entropy,
        spatial_entropy: profile.spatial_entropy,
        temporal_entropy: profile.temporal_entropy,
        noise_residual_entropy: profile.noise_residual_entropy,
        color_cross_entropy: profile.color_cross_entropy,
        token_entropy: profile.token_entropy,
        process_entropy_min: profile.process_entropy_bounds.0,
        process_entropy_max: profile.process_entropy_bounds.1,
    }
}

/// Decodes a `prism.entropy.v1` assertion JSON value.
pub fn decode_entropy_assertion(value: &serde_json::Value) -> Result<EntropyAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.entropy.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// CPC Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Encodes a `ContentProvCertificate` reference as a `prism.cpc.v1` assertion.
///
/// Stores the CPC's hash, VRF timestamp, and Dilithium-3 signature.
pub fn encode_cpc_assertion(cpc: &ContentProvCertificate) -> Result<CpcAssertionV1, PrismC2paError> {
    // Compute CPC hash over its canonical bytes
    let cpc_bytes = cpc.canonical_signable_bytes();
    let cpc_hash = Sha3_256::digest(&cpc_bytes);

    Ok(CpcAssertionV1 {
        cpc_version: cpc.version,
        cpc_hash_hex: hex::encode(cpc_hash.as_slice()),
        content_hash_hex: hex::encode(cpc.content_hash.as_bytes()),
        vrf_timestamp_round: cpc.vrf_timestamp.round,
        vrf_proof_hex: hex::encode(&cpc.vrf_timestamp.vrf_proof.0),
        wall_clock_ms: cpc.vrf_timestamp.wall_clock_ms,
        modality: modality_to_str(cpc.modality),
        dilithium_signature_hex: hex::encode(&cpc.signature.0),
        generator_id_hex: hex::encode(&cpc.generator_id.0),
    })
}

/// Decodes a `prism.cpc.v1` assertion JSON value.
pub fn decode_cpc_assertion(value: &serde_json::Value) -> Result<CpcAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.cpc.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// PQC Assertion
// ═══════════════════════════════════════════════════════════════════════════

/// Creates a `prism.pqc.v1` assertion from a Dilithium-3 signer over manifest bytes.
pub fn encode_pqc_assertion(
    manifest_hash: &[u8],
    dilithium_sig: &[u8],
    dilithium_pk: &[u8],
    signed_at_ms: u64,
) -> PqcAssertionV1 {
    PqcAssertionV1 {
        manifest_hash_hex: hex::encode(manifest_hash),
        dilithium_signature_hex: hex::encode(dilithium_sig),
        dilithium_pk_hex: hex::encode(dilithium_pk),
        signed_at_ms,
        algorithm: "Dilithium3".to_string(),
    }
}

/// Decodes a `prism.pqc.v1` assertion JSON value.
pub fn decode_pqc_assertion(value: &serde_json::Value) -> Result<PqcAssertionV1, PrismC2paError> {
    serde_json::from_value(value.clone()).map_err(|e| {
        PrismC2paError::Serialization(format!("failed to decode prism.pqc.v1: {e}"))
    })
}

// ═══════════════════════════════════════════════════════════════════════════
// Domain ↔ String Conversion Helpers
// ═══════════════════════════════════════════════════════════════════════════

/// Converts a `Modality` to its canonical string representation.
pub fn modality_to_str(m: Modality) -> String {
    match m {
        Modality::Image => "Image".to_string(),
        Modality::Video => "Video".to_string(),
        Modality::Audio => "Audio".to_string(),
        Modality::Text => "Text".to_string(),
    }
}

/// Converts a `Classification` to its canonical string representation.
pub fn classification_to_str(c: Classification) -> String {
    match c {
        Classification::Natural => "Natural".to_string(),
        Classification::AiGenerated => "AiGenerated".to_string(),
        Classification::Uncertain => "Uncertain".to_string(),
        Classification::Manipulated => "Manipulated".to_string(),
    }
}

fn attestation_type_to_str(t: prism_types::verifier::AttestationType) -> String {
    use prism_types::verifier::AttestationType;
    match t {
        AttestationType::Authentic => "Authentic".to_string(),
        AttestationType::Synthetic => "Synthetic".to_string(),
        AttestationType::Manipulated => "Manipulated".to_string(),
        AttestationType::Uncertain => "Uncertain".to_string(),
        AttestationType::NoCertificate => "NoCertificate".to_string(),
    }
}

fn entity_type_to_str(t: prism_types::identity::EntityType) -> String {
    use prism_types::identity::EntityType;
    match t {
        EntityType::LargeLanguageModel => "LargeLanguageModel".to_string(),
        EntityType::ImageGenerationModel => "ImageGenerationModel".to_string(),
        EntityType::VideoGenerationModel => "VideoGenerationModel".to_string(),
        EntityType::AudioGenerationModel => "AudioGenerationModel".to_string(),
        EntityType::MultiModalModel => "MultiModalModel".to_string(),
        EntityType::AutonomousAgent => "AutonomousAgent".to_string(),
        EntityType::RoboticSystem => "RoboticSystem".to_string(),
        EntityType::HumanWithTool => "HumanWithTool".to_string(),
        EntityType::Camera => "Camera".to_string(),
        EntityType::Microphone => "Microphone".to_string(),
        EntityType::Pipeline => "Pipeline".to_string(),
    }
}

fn capability_to_str(cap: &Capability) -> String {
    match cap {
        Capability::TextGeneration => "TextGeneration".to_string(),
        Capability::ImageGeneration => "ImageGeneration".to_string(),
        Capability::VideoGeneration => "VideoGeneration".to_string(),
        Capability::AudioGeneration => "AudioGeneration".to_string(),
        Capability::CodeGeneration => "CodeGeneration".to_string(),
        Capability::Reasoning => "Reasoning".to_string(),
        Capability::PhysicalAction => "PhysicalAction".to_string(),
        Capability::Communication => "Communication".to_string(),
        Capability::Custom(s) => format!("Custom:{s}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_types::entropy::{Classification, EntropyFeatures};

    fn make_test_score(score: f64, class: Classification) -> AuthenticityEntropyScore {
        AuthenticityEntropyScore {
            score,
            confidence: 0.9,
            features: EntropyFeatures {
                global: 7.2,
                spatial: 6.5,
                spectral: 7.0,
                color_cross: 0.3,
                noise_residual: 5.8,
                temporal: None,
                thermal_seed_validity: None,
            },
            classification: class,
            modality: Modality::Image,
            detector_version: 1,
        }
    }

    #[test]
    fn test_eacd_encode_decode_natural() {
        let score = make_test_score(0.85, Classification::Natural);
        let assertion = encode_eacd_assertion(&score);

        assert_eq!(assertion.aes_score, 0.85);
        assert_eq!(assertion.classification, "Natural");
        assert_eq!(assertion.modality, "Image");

        let json = serde_json::to_value(&assertion).expect("serialize ok");
        let decoded = decode_eacd_assertion(&json).expect("decode ok");
        assert_eq!(assertion, decoded);
    }

    #[test]
    fn test_eacd_encode_decode_ai_generated() {
        let score = make_test_score(0.15, Classification::AiGenerated);
        let assertion = encode_eacd_assertion(&score);

        assert_eq!(assertion.aes_score, 0.15);
        assert_eq!(assertion.classification, "AiGenerated");

        let json = serde_json::to_value(&assertion).expect("serialize ok");
        let decoded = decode_eacd_assertion(&json).expect("decode ok");
        assert_eq!(assertion, decoded);
    }

    #[test]
    fn test_entropy_encode_decode_roundtrip() {
        let profile = EntropyProfile {
            output_entropy: 7.5,
            spectral_entropy: 6.8,
            spatial_entropy: Some(6.2),
            temporal_entropy: None,
            noise_residual_entropy: 5.9,
            color_cross_entropy: Some(0.35),
            token_entropy: None,
            process_entropy_bounds: (5.0, 8.0),
        };

        let assertion = encode_entropy_assertion(&profile);
        assert_eq!(assertion.output_entropy, 7.5);
        assert_eq!(assertion.spatial_entropy, Some(6.2));
        assert!(assertion.temporal_entropy.is_none());

        let json = serde_json::to_value(&assertion).expect("serialize ok");
        let decoded = decode_entropy_assertion(&json).expect("decode ok");
        assert_eq!(assertion, decoded);
    }

    #[test]
    fn test_pqc_encode_decode_roundtrip() {
        let manifest_hash = b"test manifest hash bytes";
        let sig = b"dilithium3 signature bytes here for testing";
        let pk = b"dilithium3 public key bytes here";
        let timestamp = 1_700_000_000_000u64;

        let assertion = encode_pqc_assertion(manifest_hash, sig, pk, timestamp);
        assert_eq!(assertion.algorithm, "Dilithium3");
        assert_eq!(assertion.signed_at_ms, timestamp);

        let json = serde_json::to_value(&assertion).expect("serialize ok");
        let decoded = decode_pqc_assertion(&json).expect("decode ok");
        assert_eq!(assertion, decoded);
    }

    #[test]
    fn test_all_modalities_convert() {
        assert_eq!(modality_to_str(Modality::Image), "Image");
        assert_eq!(modality_to_str(Modality::Video), "Video");
        assert_eq!(modality_to_str(Modality::Audio), "Audio");
        assert_eq!(modality_to_str(Modality::Text), "Text");
    }
}
