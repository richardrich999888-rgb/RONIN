//! Compliance framework tagging.
//!
//! Each audit record can be tagged with one or more compliance frameworks.
//! The framework determines retention policies, deletion capabilities,
//! and audit requirements.

/// Regulatory compliance frameworks supported by VCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum ComplianceFramework {
    /// SOC 2 Type II.
    SOC2 = 0x01,
    /// HIPAA (Health Insurance Portability and Accountability Act).
    HIPAA = 0x02,
    /// GDPR (General Data Protection Regulation).
    GDPR = 0x03,
    /// PCI DSS (Payment Card Industry Data Security Standard).
    PCI_DSS = 0x04,
    /// FDA 21 CFR Part 11 (Electronic Records).
    FDA_21CFR11 = 0x05,
    /// FINRA (Financial Industry Regulatory Authority).
    FINRA = 0x06,
    /// EU AI Act.
    EU_AI_ACT = 0x07,
    /// ISO/IEC 42001 (AI Management System).
    ISO_42001 = 0x08,
    /// NIST AI Risk Management Framework.
    NIST_AI_RMF = 0x09,
}

impl ComplianceFramework {
    /// Returns a human-readable name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::SOC2 => "SOC 2",
            Self::HIPAA => "HIPAA",
            Self::GDPR => "GDPR",
            Self::PCI_DSS => "PCI DSS",
            Self::FDA_21CFR11 => "FDA 21 CFR Part 11",
            Self::FINRA => "FINRA",
            Self::EU_AI_ACT => "EU AI Act",
            Self::ISO_42001 => "ISO 42001",
            Self::NIST_AI_RMF => "NIST AI RMF",
        }
    }

    /// Returns the wire code for serialization.
    pub fn wire_code(&self) -> u8 {
        *self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_frameworks_have_names() {
        let frameworks = [
            ComplianceFramework::SOC2,
            ComplianceFramework::HIPAA,
            ComplianceFramework::GDPR,
            ComplianceFramework::PCI_DSS,
            ComplianceFramework::FDA_21CFR11,
            ComplianceFramework::FINRA,
            ComplianceFramework::EU_AI_ACT,
            ComplianceFramework::ISO_42001,
            ComplianceFramework::NIST_AI_RMF,
        ];
        for fw in &frameworks {
            assert!(!fw.name().is_empty());
        }
    }

    #[test]
    fn wire_codes_are_unique() {
        let frameworks = [
            ComplianceFramework::SOC2,
            ComplianceFramework::HIPAA,
            ComplianceFramework::GDPR,
            ComplianceFramework::PCI_DSS,
            ComplianceFramework::FDA_21CFR11,
            ComplianceFramework::FINRA,
            ComplianceFramework::EU_AI_ACT,
            ComplianceFramework::ISO_42001,
            ComplianceFramework::NIST_AI_RMF,
        ];
        let mut seen = std::collections::HashSet::new();
        for fw in &frameworks {
            assert!(seen.insert(fw.wire_code()), "duplicate wire code");
        }
    }

    #[test]
    fn wire_codes_are_sequential() {
        assert_eq!(ComplianceFramework::SOC2.wire_code(), 0x01);
        assert_eq!(ComplianceFramework::NIST_AI_RMF.wire_code(), 0x09);
    }
}
