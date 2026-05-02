//! Deterministic Liability Inheritance Engine (Layer 2 of M-DAL).
//!
//! Fixed-point, reproducible liability derivation without floating-point math.

use rcva_types::Commitment;
use sha3::{Digest, Sha3_256};

const TAG_LIABILITY_DERIVE: &[u8] = b"RCVA_LIABILITY_V1";
pub const SCORE_SCALE_PPM: u32 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RiskClass {
    Low,
    Medium,
    High,
    Critical,
    Malicious,
}

impl RiskClass {
    fn to_byte(self) -> u8 {
        match self {
            RiskClass::Low => 0,
            RiskClass::Medium => 1,
            RiskClass::High => 2,
            RiskClass::Critical => 3,
            RiskClass::Malicious => 4,
        }
    }

    fn base_increment_ppm(self) -> u32 {
        match self {
            RiskClass::Low => 50_000,
            RiskClass::Medium => 150_000,
            RiskClass::High => 300_000,
            RiskClass::Critical => 500_000,
            RiskClass::Malicious => 700_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiabilityInput {
    /// Canonically sorted unique parent liability commitments.
    pub parent_liability_commitments: Vec<Commitment>,
    /// Parent liability scores aligned by index with commitments.
    pub parent_scores_ppm: Vec<u32>,
    pub training_delta_hash: Commitment,
    pub authorization_scope_hash: Commitment,
    /// Deterministic jurisdiction code (e.g., US, IN).
    pub jurisdiction_code: [u8; 2],
    pub risk_class: RiskClass,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiabilityOutput {
    pub liability_commitment: Commitment,
    pub liability_score_ppm: u32,
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum LiabilityError {
    #[error("parent commitment list must be canonical (sorted and unique)")]
    NonCanonicalParentCommitments,
    #[error("parent scores length must match parent commitments length")]
    ParentLengthMismatch,
    #[error("liability score must be <= SCORE_SCALE_PPM")]
    InvalidScore,
}

pub fn derive_liability(input: &LiabilityInput) -> Result<LiabilityOutput, LiabilityError> {
    if !is_sorted_unique(&input.parent_liability_commitments) {
        return Err(LiabilityError::NonCanonicalParentCommitments);
    }
    if input.parent_liability_commitments.len() != input.parent_scores_ppm.len() {
        return Err(LiabilityError::ParentLengthMismatch);
    }
    if input.parent_scores_ppm.iter().any(|s| *s > SCORE_SCALE_PPM) {
        return Err(LiabilityError::InvalidScore);
    }

    let parent_base = input.parent_scores_ppm.iter().copied().max().unwrap_or(0);

    let delta_u16 =
        u16::from_be_bytes([input.training_delta_hash[0], input.training_delta_hash[1]]);
    let delta_factor = (delta_u16 as u64 * 50_000u64) / 65_535u64;

    let sum = parent_base as u64 + input.risk_class.base_increment_ppm() as u64 + delta_factor;
    let liability_score_ppm = sum.min(SCORE_SCALE_PPM as u64) as u32;

    let liability_commitment = compute_liability_commitment(input, liability_score_ppm);

    Ok(LiabilityOutput {
        liability_commitment,
        liability_score_ppm,
    })
}

fn compute_liability_commitment(input: &LiabilityInput, score_ppm: u32) -> Commitment {
    let mut h = Sha3_256::new();
    h.update(TAG_LIABILITY_DERIVE);

    h.update((input.parent_liability_commitments.len() as u32).to_be_bytes());
    for c in &input.parent_liability_commitments {
        h.update(c);
    }

    h.update((input.parent_scores_ppm.len() as u32).to_be_bytes());
    for s in &input.parent_scores_ppm {
        h.update(s.to_be_bytes());
    }

    h.update(input.training_delta_hash);
    h.update(input.authorization_scope_hash);
    h.update(input.jurisdiction_code);
    h.update([input.risk_class.to_byte()]);
    h.update(score_ppm.to_be_bytes());

    h.finalize().into()
}

fn is_sorted_unique(cs: &[Commitment]) -> bool {
    cs.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: u8) -> Commitment {
        [v; 32]
    }

    #[test]
    fn deterministic_derivation() {
        let input = LiabilityInput {
            parent_liability_commitments: vec![c(1), c(2)],
            parent_scores_ppm: vec![100_000, 200_000],
            training_delta_hash: c(10),
            authorization_scope_hash: c(11),
            jurisdiction_code: *b"US",
            risk_class: RiskClass::High,
        };

        let a = derive_liability(&input).unwrap();
        let b = derive_liability(&input).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn non_canonical_parent_commitments_rejected() {
        let input = LiabilityInput {
            parent_liability_commitments: vec![c(9), c(1)],
            parent_scores_ppm: vec![1, 2],
            training_delta_hash: c(10),
            authorization_scope_hash: c(11),
            jurisdiction_code: *b"US",
            risk_class: RiskClass::Low,
        };
        let err = derive_liability(&input).unwrap_err();
        assert_eq!(err, LiabilityError::NonCanonicalParentCommitments);
    }

    #[test]
    fn score_is_capped_to_scale() {
        let input = LiabilityInput {
            parent_liability_commitments: vec![c(1)],
            parent_scores_ppm: vec![950_000],
            training_delta_hash: [0xFF; 32],
            authorization_scope_hash: c(11),
            jurisdiction_code: *b"US",
            risk_class: RiskClass::Malicious,
        };

        let out = derive_liability(&input).unwrap();
        assert_eq!(out.liability_score_ppm, SCORE_SCALE_PPM);
    }
}
