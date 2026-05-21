//! Attestation types for TEE-based verification.
//!
//! Defines the attestation types and TEE platform identifiers used in
//! VCP Level 4 (TEEAttested) verification. Each attestation type has
//! different trust properties and verification requirements.
//!
//! ## Invariant
//!
//! An attestation report is only as trustworthy as its platform's
//! root of trust. Platform-specific verification (e.g., Intel SGX
//! remote attestation, AMD SEV-SNP VCEK chain) is handled by
//! platform-specific modules, not this types crate.

use crate::errors::VCPError;
use core::fmt;

/// Type of attestation evidence provided by a prover.
///
/// Determines the verification procedure and trust assumptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AttestationType {
    /// Self-reported claim — no hardware attestation.
    /// Provides zero trust beyond the prover's assertion.
    SelfReport,
    /// Hardware attestation from a Trusted Execution Environment.
    /// The attestation report is verified against the platform's root of trust.
    TEEReport,
    /// Zero-knowledge proof of correct execution.
    /// Provides cryptographic verification without revealing the execution trace.
    ZKProof,
    /// Combination of TEE attestation and ZK proof for defense in depth.
    Hybrid,
}

impl AttestationType {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::SelfReport => 0,
            Self::TEEReport => 1,
            Self::ZKProof => 2,
            Self::Hybrid => 3,
        }
    }

    /// Creates an attestation type from its wire code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not recognized.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0 => Ok(Self::SelfReport),
            1 => Ok(Self::TEEReport),
            2 => Ok(Self::ZKProof),
            3 => Ok(Self::Hybrid),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "attestation_type",
                value: code.to_string(),
                min: "0".to_string(),
                max: "3".to_string(),
            }),
        }
    }
}

impl fmt::Display for AttestationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SelfReport => write!(f, "SelfReport"),
            Self::TEEReport => write!(f, "TEEReport"),
            Self::ZKProof => write!(f, "ZKProof"),
            Self::Hybrid => write!(f, "Hybrid"),
        }
    }
}

/// Supported TEE hardware platforms.
///
/// Each platform has distinct attestation report formats, verification
/// procedures, and trust assumptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TEEPlatform {
    /// Intel Software Guard Extensions (SGX).
    /// Remote attestation via Intel Attestation Service (IAS) or DCAP.
    IntelSGX,
    /// Intel Trust Domain Extensions (TDX).
    /// VM-level isolation with DCAP-based attestation.
    IntelTDX,
    /// AMD Secure Encrypted Virtualization — Secure Nested Paging.
    /// VCEK certificate chain verification.
    AMDSEVSNP,
    /// ARM Confidential Compute Architecture.
    /// Realm attestation via CCA attestation service.
    ARMCCA,
    /// NVIDIA Confidential Computing (Hopper H100+).
    /// GPU-level attestation via NVIDIA attestation service.
    NvidiaCC,
}

impl TEEPlatform {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::IntelSGX => 0,
            Self::IntelTDX => 1,
            Self::AMDSEVSNP => 2,
            Self::ARMCCA => 3,
            Self::NvidiaCC => 4,
        }
    }

    /// Creates a TEE platform from its wire code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not recognized.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0 => Ok(Self::IntelSGX),
            1 => Ok(Self::IntelTDX),
            2 => Ok(Self::AMDSEVSNP),
            3 => Ok(Self::ARMCCA),
            4 => Ok(Self::NvidiaCC),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "tee_platform",
                value: code.to_string(),
                min: "0".to_string(),
                max: "4".to_string(),
            }),
        }
    }

    /// Returns a human-readable label for the platform.
    pub fn label(self) -> &'static str {
        match self {
            Self::IntelSGX => "Intel SGX",
            Self::IntelTDX => "Intel TDX",
            Self::AMDSEVSNP => "AMD SEV-SNP",
            Self::ARMCCA => "ARM CCA",
            Self::NvidiaCC => "NVIDIA CC",
        }
    }
}

impl fmt::Display for TEEPlatform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attestation_type_roundtrip() {
        for code in 0..=3u8 {
            let at = AttestationType::from_u8(code).unwrap();
            assert_eq!(at.as_u8(), code);
        }
    }

    #[test]
    fn attestation_type_rejects_invalid() {
        assert!(AttestationType::from_u8(4).is_err());
        assert!(AttestationType::from_u8(255).is_err());
    }

    #[test]
    fn attestation_type_display() {
        assert_eq!(format!("{}", AttestationType::TEEReport), "TEEReport");
        assert_eq!(format!("{}", AttestationType::ZKProof), "ZKProof");
    }

    #[test]
    fn tee_platform_roundtrip() {
        for code in 0..=4u8 {
            let p = TEEPlatform::from_u8(code).unwrap();
            assert_eq!(p.as_u8(), code);
        }
    }

    #[test]
    fn tee_platform_rejects_invalid() {
        assert!(TEEPlatform::from_u8(5).is_err());
        assert!(TEEPlatform::from_u8(255).is_err());
    }

    #[test]
    fn tee_platform_labels() {
        assert_eq!(TEEPlatform::IntelSGX.label(), "Intel SGX");
        assert_eq!(TEEPlatform::AMDSEVSNP.label(), "AMD SEV-SNP");
        assert_eq!(TEEPlatform::NvidiaCC.label(), "NVIDIA CC");
    }

    #[test]
    fn tee_platform_display() {
        assert_eq!(format!("{}", TEEPlatform::IntelTDX), "Intel TDX");
    }

    #[test]
    fn attestation_type_equality_and_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(AttestationType::TEEReport);
        assert!(set.contains(&AttestationType::TEEReport));
        assert!(!set.contains(&AttestationType::ZKProof));
    }

    #[test]
    fn tee_platform_clone() {
        let p1 = TEEPlatform::ARMCCA;
        let p2 = p1;
        assert_eq!(p1, p2);
    }
}
