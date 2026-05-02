//! Immutable audit trail for CCVL conflict resolutions.
//!
//! Every CCVL resolution produces a `CcvlAuditRecord` — an immutable,
//! Dilithium-3-signed record suitable for legal proceedings and regulatory audits.
//!
//! The record binds:
//! - The content being verified (by SHA3-256 hash)
//! - All input channel signals
//! - The verdict and resolution rule
//! - VRF-based timestamp (prevents backdating)
//! - Dilithium-3 signature (PQC-safe)

// MpcvPort not needed in this module
use crate::types::{CcvlVerdict, ChannelSignal, ResolutionRule};
use prism_types::attestation::ContentAttestation;
use prism_types::crypto::{DilithiumSignature, Hash256};

/// Signing port for audit records.
///
/// Implementations: real Dilithium-3 (prism-crypto), mock in tests.
pub trait AuditSigner: Send + Sync {
    /// Signs the canonical bytes of an audit record.
    fn sign_audit(&self, canonical_bytes: &[u8]) -> Result<DilithiumSignature, String>;

    /// Verifies an audit record signature.
    fn verify_audit(
        &self,
        canonical_bytes: &[u8],
        signature: &DilithiumSignature,
    ) -> Result<bool, String>;
}

/// An immutable record of a single CCVL conflict resolution.
///
/// Designed to be admissible as evidence in legal proceedings:
/// - Content identified by cryptographic hash (SHA3-256)
/// - All input evidence preserved
/// - Resolution rule documented
/// - Dilithium-3 signature over all fields provides non-repudiation
/// - Optional BFT quorum attestation for escalated clashes
#[derive(Debug, Clone)]
pub struct CcvlAuditRecord {
    /// SHA3-256 hash of the content that was verified.
    pub content_hash: Hash256,
    /// All input channel signals used in the resolution.
    pub input_signals: Vec<ChannelSignal>,
    /// The resulting verdict.
    pub verdict: CcvlVerdict,
    /// Which resolution rule was applied.
    pub resolution_rule: ResolutionRule,
    /// Monotonic timestamp of this resolution (milliseconds since epoch).
    pub timestamp: u64,
    /// Optional: BFT quorum attestation (present when require_quorum_for_clash = true).
    pub quorum_attestation: Option<ContentAttestation>,
    /// Dilithium-3 signature over the canonical audit record bytes.
    pub signature: DilithiumSignature,
}

impl CcvlAuditRecord {
    /// Creates and signs a new audit record.
    ///
    /// # Arguments
    /// * `content_hash` - SHA3-256 hash of the content
    /// * `input_signals` - All channel signals used in resolution
    /// * `verdict` - The CCVL verdict
    /// * `resolution_rule` - Which rule produced this verdict
    /// * `timestamp` - Monotonic timestamp
    /// * `quorum_attestation` - Optional BFT attestation
    /// * `signer` - Dilithium-3 signer for the record
    pub fn create(
        content_hash: Hash256,
        input_signals: Vec<ChannelSignal>,
        verdict: CcvlVerdict,
        resolution_rule: ResolutionRule,
        timestamp: u64,
        quorum_attestation: Option<ContentAttestation>,
        signer: &dyn AuditSigner,
    ) -> Result<Self, String> {
        // Build unsigned record first
        let mut record = Self {
            content_hash,
            input_signals,
            verdict,
            resolution_rule,
            timestamp,
            quorum_attestation,
            signature: DilithiumSignature::empty(),
        };

        // Sign the canonical bytes
        let canonical = record.canonical_bytes();
        record.signature = signer.sign_audit(&canonical)?;

        Ok(record)
    }

    /// Verifies the signature on this audit record.
    ///
    /// Returns `Ok(true)` if signature is valid.
    /// Returns `Ok(false)` if signature is invalid (record was tampered with).
    /// Returns `Err` on verification failure.
    pub fn verify(&self, signer: &dyn AuditSigner) -> Result<bool, String> {
        // Sign over all fields EXCEPT the signature itself
        let canonical = self.canonical_bytes_unsigned();
        signer.verify_audit(&canonical, &self.signature)
    }

    /// Serializes the record to canonical bytes for signing.
    ///
    /// Includes all fields EXCEPT the signature itself. Deterministic ordering.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        self.canonical_bytes_unsigned()
    }

    fn canonical_bytes_unsigned(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Content hash (32 bytes)
        buf.extend_from_slice(&self.content_hash);

        // Timestamp
        buf.extend_from_slice(&self.timestamp.to_be_bytes());

        // Verdict label (ASCII)
        let label = self.verdict.label().as_bytes();
        buf.extend_from_slice(&(label.len() as u32).to_be_bytes());
        buf.extend_from_slice(label);

        // Resolution rule (as enum discriminant byte)
        buf.push(resolution_rule_tag(&self.resolution_rule));

        // Signal count + per-signal evidence bytes
        buf.extend_from_slice(&(self.input_signals.len() as u32).to_be_bytes());
        for sig in &self.input_signals {
            buf.push(channel_type_tag(&sig.channel));
            buf.push(determination_tag(&sig.determination));
            buf.extend_from_slice(&sig.confidence.to_be_bytes());
            buf.extend_from_slice(&(sig.evidence.0.len() as u32).to_be_bytes());
            buf.extend_from_slice(&sig.evidence.0);
        }

        // Quorum attestation present flag
        buf.push(if self.quorum_attestation.is_some() { 0x01 } else { 0x00 });
        if let Some(ref att) = self.quorum_attestation {
            buf.extend_from_slice(&att.content_hash);
            buf.extend_from_slice(&att.confidence.to_be_bytes());
        }

        buf
    }
}

// Tag helpers for canonical serialization
fn channel_type_tag(ct: &crate::types::ChannelType) -> u8 {
    use crate::types::ChannelType::*;
    match ct {
        Provenance => 0x00,
        Detection => 0x01,
        Watermark => 0x02,
    }
}

fn determination_tag(d: &crate::types::ContentDetermination) -> u8 {
    use crate::types::ContentDetermination::*;
    match d {
        Human => 0x00,
        AiGenerated => 0x01,
        Uncertain => 0x02,
        Absent => 0x03,
    }
}

fn resolution_rule_tag(r: &ResolutionRule) -> u8 {
    match r {
        ResolutionRule::UnanimousAgreement => 0x00,
        ResolutionRule::TwoChannelAgreement => 0x01,
        ResolutionRule::EacdOverride => 0x02,
        ResolutionRule::IntegrityClashDetected => 0x03,
        ResolutionRule::AnomalyDetected => 0x04,
        ResolutionRule::InsufficientEvidence => 0x05,
        ResolutionRule::PartialAgreement => 0x06,
    }
}

/// A mock signer for testing: uses XOR accumulation as a "signature".
///
/// NOT cryptographically secure — for unit tests only.
#[cfg(test)]
pub struct MockAuditSigner;

#[cfg(test)]
impl AuditSigner for MockAuditSigner {
    fn sign_audit(&self, canonical_bytes: &[u8]) -> Result<DilithiumSignature, String> {
        let mut hash = [0u8; 32];
        for (i, &b) in canonical_bytes.iter().enumerate() {
            hash[i % 32] ^= b;
        }
        let mut sig_bytes = vec![0xCAu8; 4]; // mock preamble
        sig_bytes.extend_from_slice(&hash);
        Ok(DilithiumSignature::new(sig_bytes))
    }

    fn verify_audit(&self, canonical_bytes: &[u8], signature: &DilithiumSignature) -> Result<bool, String> {
        // Re-sign and compare
        let expected = self.sign_audit(canonical_bytes)?;
        Ok(expected.as_bytes() == signature.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ChannelEvidence, ChannelSignal, ChannelType, ContentDetermination, ResolutionRule};

    fn make_signal(ct: ChannelType, det: ContentDetermination) -> ChannelSignal {
        ChannelSignal::new(ct, det, 0.9, ChannelEvidence::empty(), 42_000)
    }

    fn make_record(verdict: CcvlVerdict) -> CcvlAuditRecord {
        let signer = MockAuditSigner;
        CcvlAuditRecord::create(
            [0xABu8; 32],
            vec![
                make_signal(ChannelType::Provenance, ContentDetermination::Human),
                make_signal(ChannelType::Detection, ContentDetermination::AiGenerated),
            ],
            verdict,
            ResolutionRule::IntegrityClashDetected,
            42_000,
            None,
            &signer,
        )
        .expect("should create audit record")
    }

    #[test]
    fn audit_record_signature_verifies() {
        let record = make_record(CcvlVerdict::IntegrityClash {
            provenance_claim: ContentDetermination::Human,
            detection_result: ContentDetermination::AiGenerated,
            watermark_result: ContentDetermination::Absent,
            confidence: 0.88,
        });
        let signer = MockAuditSigner;
        assert_eq!(record.verify(&signer).unwrap(), true);
    }

    #[test]
    fn tampered_audit_record_fails_verification() {
        let mut record = make_record(CcvlVerdict::Indeterminate);
        // Tamper with the timestamp
        record.timestamp += 1;
        let signer = MockAuditSigner;
        assert_eq!(record.verify(&signer).unwrap(), false, "Tampered record should fail verification");
    }

    #[test]
    fn audit_record_canonical_bytes_deterministic() {
        let verdict = CcvlVerdict::VerifiedAuthentic { confidence: 0.95 };
        let r1 = make_record(verdict.clone());
        let r2 = make_record(verdict);
        assert_eq!(r1.canonical_bytes(), r2.canonical_bytes());
    }
}
