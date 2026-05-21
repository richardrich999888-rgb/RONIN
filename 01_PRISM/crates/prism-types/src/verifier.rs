//! Verifier network types for PRISM MPCV mechanism.
//!
//! Defines verifier identity, committee selection, and verification vote structures
//! used in the Multi-Party Content Verification protocol.

use crate::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256, VrfProof};

/// Unique identifier for a verifier node (derived from public key hash).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VerifierId(pub Vec<u8>);

impl VerifierId {
    /// Creates a verifier ID from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Ordered set of verifiers with their public keys.
///
/// Canonical ordering ensures all nodes agree on committee membership.
#[derive(Clone, Debug, PartialEq)]
pub struct VerifierSet {
    /// Ordered list of (verifier_id, public_key) pairs
    pub members: Vec<(VerifierId, DilithiumPublicKey)>,
}

impl VerifierSet {
    /// Creates a new verifier set from members.
    pub fn new(members: Vec<(VerifierId, DilithiumPublicKey)>) -> Self {
        Self { members }
    }

    /// Returns the number of verifiers.
    pub fn len(&self) -> usize {
        self.members.len()
    }

    /// Returns true if the set is empty.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Checks if a verifier ID is a member of this set.
    pub fn contains(&self, id: &VerifierId) -> bool {
        self.members.iter().any(|(mid, _)| mid == id)
    }

    /// Looks up a verifier's public key.
    pub fn get_pk(&self, id: &VerifierId) -> Option<&DilithiumPublicKey> {
        self.members
            .iter()
            .find(|(mid, _)| mid == id)
            .map(|(_, pk)| pk)
    }

    /// Computes the quorum threshold: 2f + 1.
    ///
    /// Where f = max Byzantine verifiers = floor((n-1)/3).
    pub fn quorum_threshold(&self) -> usize {
        let n = self.len();
        let f = (n - 1) / 3;
        2 * f + 1
    }
}

/// Information about a VRF-selected committee for a verification round.
#[derive(Clone, Debug, PartialEq)]
pub struct CommitteeInfo {
    /// The verifier IDs in this committee
    pub members: Vec<VerifierId>,
    /// VRF proofs for committee selection (one per member)
    pub vrf_proofs: Vec<VrfProof>,
    /// Merkle root of the committee member IDs
    pub committee_root: Hash256,
    /// The round number for which this committee was selected
    pub round: u64,
}

/// Attestation type — the verdict of a verification round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AttestationType {
    /// Verified natural origin with valid CPC
    Authentic,
    /// Verified AI-generated with valid CPC (not malicious, just AI-made)
    Synthetic,
    /// Altered from original (deepfake, edit, splice detected)
    Manipulated,
    /// Insufficient evidence to determine
    Uncertain,
    /// No CPC found — content origin unknown
    NoCertificate,
}

impl AttestationType {
    /// Returns the type tag byte for canonical serialization.
    pub fn type_tag(&self) -> u8 {
        match self {
            Self::Authentic => 0x00,
            Self::Synthetic => 0x01,
            Self::Manipulated => 0x02,
            Self::Uncertain => 0x03,
            Self::NoCertificate => 0x04,
        }
    }

    /// Creates an attestation type from a type tag byte.
    pub fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x00 => Some(Self::Authentic),
            0x01 => Some(Self::Synthetic),
            0x02 => Some(Self::Manipulated),
            0x03 => Some(Self::Uncertain),
            0x04 => Some(Self::NoCertificate),
            _ => None,
        }
    }
}

/// A single verifier's vote in an MPCV verification round.
///
/// Each committee member independently analyzes content and produces a vote.
/// The vote includes the verifier's assessment and AES score.
#[derive(Clone, Debug, PartialEq)]
pub struct VerifyVote {
    /// SHA3-256 hash of the content being verified
    pub content_hash: Hash256,
    /// This verifier's assessment
    pub attestation_type: AttestationType,
    /// Confidence in the assessment [0, 1]
    pub confidence: f64,
    /// Authenticity entropy score from EACD
    pub aes_score: f64,
    /// Whether a CPC was found and valid (None = no CPC present)
    pub cpc_valid: Option<bool>,
    /// ID of the verifier who cast this vote
    pub verifier_id: VerifierId,
    /// The round number
    pub round: u64,
    /// Dilithium-3 signature over the vote
    pub signature: DilithiumSignature,
}

impl VerifyVote {
    /// Serializes the vote to canonical bytes for signing.
    ///
    /// Includes all fields EXCEPT the signature.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Content hash
        buf.extend_from_slice(&self.content_hash);

        // Attestation type
        buf.push(self.attestation_type.type_tag());

        // Confidence (f64 IEEE754 BE)
        buf.extend_from_slice(&self.confidence.to_be_bytes());

        // AES score (f64 IEEE754 BE)
        buf.extend_from_slice(&self.aes_score.to_be_bytes());

        // CPC valid (optional bool)
        match self.cpc_valid {
            None => buf.push(0x00),
            Some(false) => buf.push(0x01),
            Some(true) => buf.push(0x02),
        }

        // Verifier ID
        buf.extend_from_slice(&(self.verifier_id.0.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.verifier_id.0);

        // Round
        buf.extend_from_slice(&self.round.to_be_bytes());

        buf
    }
}

/// Summary of a single verifier's analysis (included in attestation evidence).
#[derive(Clone, Debug, PartialEq)]
pub struct VerifierAnalysisSummary {
    /// The verifier's ID
    pub verifier_id: VerifierId,
    /// The verifier's attestation type vote
    pub attestation_type: AttestationType,
    /// AES score from this verifier
    pub aes_score: f64,
    /// Confidence level
    pub confidence: f64,
}

/// Aggregated evidence from all verifiers in a round.
#[derive(Clone, Debug, PartialEq)]
pub struct AttestationEvidence {
    /// Per-verifier analysis summaries
    pub summaries: Vec<VerifierAnalysisSummary>,
    /// Number of verifiers who voted Authentic
    pub authentic_count: usize,
    /// Number of verifiers who voted Synthetic
    pub synthetic_count: usize,
    /// Number of verifiers who voted Manipulated
    pub manipulated_count: usize,
    /// Number of verifiers who voted Uncertain or NoCertificate
    pub uncertain_count: usize,
}
