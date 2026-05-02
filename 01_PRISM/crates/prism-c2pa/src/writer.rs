//! PRISM-enhanced C2PA manifest writer.
//!
//! Produces a `ManifestDefinition` from PRISM analysis results,
//! dual-signs it with Ed25519 (C2PA) + Dilithium-3 (PRISM PQC),
//! and attaches the `prism.pqc.v1` assertion.

use crate::assertion_bridge::{encode_pqc_assertion};
use crate::manifest_bridge::{cpc_to_c2pa_manifest, compute_manifest_hash, ManifestDefinition};
use crate::signer_adapter::DilithiumC2paSigner;
use crate::types::{PrismC2paError, LABEL_PQC};
use prism_types::{
    attestation::ContentAttestation,
    certificate::ContentProvCertificate,
    entropy::AuthenticityEntropyScore,
    identity::AIEntityIdentity,
};

/// Writer that produces PRISM-enhanced C2PA manifests.
///
/// All C2PA + PRISM assertions are assembled from domain types.
/// The resulting `ManifestDefinition` can then be embedded into
/// a media file using the `c2pa` SDK's `Builder`.
pub struct PrismC2paWriter<'a> {
    signer: &'a DilithiumC2paSigner,
}

impl<'a> PrismC2paWriter<'a> {
    /// Creates a new writer using the given signer for both classical and PQC signing.
    pub fn new(signer: &'a DilithiumC2paSigner) -> Self {
        Self { signer }
    }

    /// Builds a PRISM-enhanced C2PA `ManifestDefinition` from a CPC + EACD result.
    ///
    /// # Pipeline
    ///
    /// 1. Convert CPC → C2PA manifest fields (entropy, CPC reference, modality)
    /// 2. Attach EACD assertion (if provided)
    /// 3. Attach MPCV attestation (if provided)
    /// 4. Attach AMIS entity identity (if provided)
    /// 5. Compute manifest hash
    /// 6. Sign hash with Dilithium-3 → attach as `prism.pqc.v1`
    ///
    /// # Errors
    /// Returns `PrismC2paError::EmptyContent` if the CPC has no content hash.
    pub fn build_manifest(
        &self,
        cpc: &ContentProvCertificate,
        eacd_result: Option<&AuthenticityEntropyScore>,
        mpcv_attestation: Option<&ContentAttestation>,
        entity_identity: Option<&AIEntityIdentity>,
    ) -> Result<ManifestDefinition, PrismC2paError> {
        if cpc.content_hash.as_bytes().is_empty() {
            return Err(PrismC2paError::EmptyContent);
        }

        // Build the base manifest with all prism.* assertions (except pqc)
        let mut manifest = cpc_to_c2pa_manifest(
            cpc,
            eacd_result,
            mpcv_attestation,
            entity_identity,
            self.signer,
        )?;

        // Compute manifest hash for PQC signing (covers all assertion content)
        let manifest_hash = compute_manifest_hash(&manifest);

        // Sign with Dilithium-3 and attach as prism.pqc.v1
        let pqc_sig = self.signer.sign_pqc(&manifest_hash)?;
        let timestamp_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        let pqc_assertion = encode_pqc_assertion(
            &manifest_hash,
            &pqc_sig,
            self.signer.dilithium_public_key(),
            timestamp_ms,
        );
        manifest.add_prism_assertion(LABEL_PQC, &pqc_assertion)?;

        Ok(manifest)
    }

    /// Returns the classical (Ed25519) signature over manifest hash bytes.
    ///
    /// Used when embedding the manifest into a file via `c2pa::Builder`.
    pub fn sign_manifest_classical(&self, manifest: &ManifestDefinition) -> Vec<u8> {
        let hash = compute_manifest_hash(manifest);
        self.signer.sign_classical(&hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer_adapter::DilithiumC2paSigner;
    use crate::types::{LABEL_CPC, LABEL_ENTROPY, LABEL_PQC};
    use prism_types::{
        certificate::{ContentProvCertificate, VrfTimestamp, CPC_VERSION},
        content::{ContentHash, Modality},
        crypto::{DilithiumSignature, PerceptualHash, VrfProof},
        entropy::EntropyProfile,
        identity::{EntityId, EntityType},
        lineage::MerkleProof,
    };

    fn make_test_cpc() -> ContentProvCertificate {
        ContentProvCertificate {
            version: CPC_VERSION,
            content_hash: ContentHash::new([0xab; 32]),
            entropy_profile: EntropyProfile {
                output_entropy: 7.5,
                spectral_entropy: 6.8,
                spatial_entropy: Some(6.2),
                temporal_entropy: None,
                noise_residual_entropy: 5.9,
                color_cross_entropy: Some(0.35),
                token_entropy: None,
                process_entropy_bounds: (5.0, 8.0),
            },
            perceptual_hash: PerceptualHash(vec![0x12; 8]),
            generator_id: EntityId::new(vec![0xcc; 32]),
            generator_type: EntityType::ImageGenerationModel,
            params_hash: [0u8; 32],
            vrf_timestamp: VrfTimestamp {
                round: 1234,
                vrf_proof: VrfProof(vec![0xdd; 64]),
                wall_clock_ms: 1_700_000_000_000,
            },
            modality: Modality::Image,
            lineage_proof: MerkleProof {
                root: [0xee; 32],
                leaf_index: 0,
                siblings: vec![],
                path_directions: vec![],
            },
            signature: DilithiumSignature(vec![0xff; 64]),
        }
    }

    #[test]
    fn test_writer_builds_manifest_with_pqc() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let writer = PrismC2paWriter::new(&signer);
        let cpc = make_test_cpc();

        let manifest = writer.build_manifest(&cpc, None, None, None)
            .expect("build ok");

        assert!(manifest.has_assertion(LABEL_CPC), "should have CPC assertion");
        assert!(manifest.has_assertion(LABEL_ENTROPY), "should have entropy assertion");
        assert!(manifest.has_assertion(LABEL_PQC), "should have PQC assertion");
        assert!(manifest.is_prism_enhanced());
    }

    #[test]
    fn test_writer_pqc_signature_is_verifiable() {
        use crate::signer_adapter::DilithiumKeypair;
        use crate::assertion_bridge::decode_pqc_assertion;

        let signer = DilithiumC2paSigner::new_ephemeral();
        let writer = PrismC2paWriter::new(&signer);
        let cpc = make_test_cpc();

        let manifest = writer.build_manifest(&cpc, None, None, None)
            .expect("build ok");

        let pqc_val = manifest.prism_assertions.get(LABEL_PQC)
            .expect("PQC assertion present");
        let pqc = decode_pqc_assertion(pqc_val).expect("decode ok");

        let manifest_hash = hex::decode(&pqc.manifest_hash_hex).expect("decode hex");
        let sig = hex::decode(&pqc.dilithium_signature_hex).expect("decode hex");
        let pk = hex::decode(&pqc.dilithium_pk_hex).expect("decode hex");

        let valid = DilithiumKeypair::verify(&pk, &manifest_hash, &sig)
            .expect("verify should not error");
        assert!(valid, "PQC signature should verify against the manifest hash");
    }

    #[test]
    fn test_writer_classical_signature_non_empty() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let writer = PrismC2paWriter::new(&signer);
        let cpc = make_test_cpc();

        let manifest = writer.build_manifest(&cpc, None, None, None)
            .expect("build ok");
        let sig = writer.sign_manifest_classical(&manifest);
        assert_eq!(sig.len(), 64, "Ed25519 signature must be 64 bytes");
    }
}
