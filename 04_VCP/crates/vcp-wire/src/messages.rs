//! VCP wire protocol message types and codes.
//!
//! Each message type has a unique 16-bit code. Codes are organized
//! by subsystem in ranges of 0x0010.

/// Version handshake message.
pub const MSG_VERSION_HANDSHAKE: u16 = 0x0001;

/// Self-attestation (Level 0).
pub const MSG_SELF_ATTESTATION: u16 = 0x0010;
/// TEE attestation (Level 4).
pub const MSG_TEE_ATTESTATION: u16 = 0x0011;
/// CognoPrint challenge request.
pub const MSG_COGNOPRINT_CHALLENGE: u16 = 0x0012;
/// CognoPrint challenge response.
pub const MSG_COGNOPRINT_RESPONSE: u16 = 0x0013;

/// Checkpoint data.
pub const MSG_CHECKPOINT: u16 = 0x0020;
/// Checkpoint Merkle proof.
pub const MSG_CHECKPOINT_PROOF: u16 = 0x0021;
/// Entropy-Based Error Correction data.
pub const MSG_EBEC: u16 = 0x0022;

/// ZKML proof request.
pub const MSG_ZKML_REQUEST: u16 = 0x0030;
/// ZKML proof data.
pub const MSG_ZKML_PROOF: u16 = 0x0031;
/// ZKML verification result.
pub const MSG_ZKML_VERIFY: u16 = 0x0032;

/// Differential Verification Protocol challenge.
pub const MSG_DVP_CHALLENGE: u16 = 0x0040;
/// DVP result.
pub const MSG_DVP_RESULT: u16 = 0x0041;

/// Adaptive Verification Escalation event.
pub const MSG_AVE_ESCALATION: u16 = 0x0050;

/// Audit record.
pub const MSG_AUDIT_RECORD: u16 = 0x0060;
/// Audit query request.
pub const MSG_AUDIT_QUERY: u16 = 0x0061;
/// Audit query response.
pub const MSG_AUDIT_RESPONSE: u16 = 0x0062;

/// Verification task submission.
pub const MSG_VTASK_SUBMIT: u16 = 0x0070;
/// Verification task claim.
pub const MSG_VTASK_CLAIM: u16 = 0x0071;
/// Verification task result.
pub const MSG_VTASK_RESULT: u16 = 0x0072;
/// Verification task challenge.
pub const MSG_VTASK_CHALLENGE: u16 = 0x0073;

/// Landauer-Bound Computation Certificate.
pub const MSG_LBCC: u16 = 0x0080;
/// Margolus-Levitin rate verification.
pub const MSG_ML_RATE: u16 = 0x0081;
/// Thermodynamic Execution Signature.
pub const MSG_TES: u16 = 0x0082;
/// Physics stack verification result.
pub const MSG_PHYSICS_RESULT: u16 = 0x0083;

/// All known message type codes for validation.
pub const ALL_MESSAGE_TYPES: &[u16] = &[
    MSG_VERSION_HANDSHAKE,
    MSG_SELF_ATTESTATION,
    MSG_TEE_ATTESTATION,
    MSG_COGNOPRINT_CHALLENGE,
    MSG_COGNOPRINT_RESPONSE,
    MSG_CHECKPOINT,
    MSG_CHECKPOINT_PROOF,
    MSG_EBEC,
    MSG_ZKML_REQUEST,
    MSG_ZKML_PROOF,
    MSG_ZKML_VERIFY,
    MSG_DVP_CHALLENGE,
    MSG_DVP_RESULT,
    MSG_AVE_ESCALATION,
    MSG_AUDIT_RECORD,
    MSG_AUDIT_QUERY,
    MSG_AUDIT_RESPONSE,
    MSG_VTASK_SUBMIT,
    MSG_VTASK_CLAIM,
    MSG_VTASK_RESULT,
    MSG_VTASK_CHALLENGE,
    MSG_LBCC,
    MSG_ML_RATE,
    MSG_TES,
    MSG_PHYSICS_RESULT,
];

/// Returns a human-readable name for a message type code.
pub fn message_type_name(msg_type: u16) -> &'static str {
    match msg_type {
        MSG_VERSION_HANDSHAKE => "VERSION_HANDSHAKE",
        MSG_SELF_ATTESTATION => "SELF_ATTESTATION",
        MSG_TEE_ATTESTATION => "TEE_ATTESTATION",
        MSG_COGNOPRINT_CHALLENGE => "COGNOPRINT_CHALLENGE",
        MSG_COGNOPRINT_RESPONSE => "COGNOPRINT_RESPONSE",
        MSG_CHECKPOINT => "CHECKPOINT",
        MSG_CHECKPOINT_PROOF => "CHECKPOINT_PROOF",
        MSG_EBEC => "EBEC",
        MSG_ZKML_REQUEST => "ZKML_REQUEST",
        MSG_ZKML_PROOF => "ZKML_PROOF",
        MSG_ZKML_VERIFY => "ZKML_VERIFY",
        MSG_DVP_CHALLENGE => "DVP_CHALLENGE",
        MSG_DVP_RESULT => "DVP_RESULT",
        MSG_AVE_ESCALATION => "AVE_ESCALATION",
        MSG_AUDIT_RECORD => "AUDIT_RECORD",
        MSG_AUDIT_QUERY => "AUDIT_QUERY",
        MSG_AUDIT_RESPONSE => "AUDIT_RESPONSE",
        MSG_VTASK_SUBMIT => "VTASK_SUBMIT",
        MSG_VTASK_CLAIM => "VTASK_CLAIM",
        MSG_VTASK_RESULT => "VTASK_RESULT",
        MSG_VTASK_CHALLENGE => "VTASK_CHALLENGE",
        MSG_LBCC => "LBCC",
        MSG_ML_RATE => "ML_RATE",
        MSG_TES => "TES",
        MSG_PHYSICS_RESULT => "PHYSICS_RESULT",
        _ => "UNKNOWN",
    }
}

/// Check if a message type code is known.
pub fn is_known_message_type(msg_type: u16) -> bool {
    ALL_MESSAGE_TYPES.contains(&msg_type)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_types_have_names() {
        for &msg_type in ALL_MESSAGE_TYPES {
            let name = message_type_name(msg_type);
            assert_ne!(name, "UNKNOWN", "msg_type {msg_type:#06x} has no name");
        }
    }

    #[test]
    fn unknown_type_returns_unknown() {
        assert_eq!(message_type_name(0xFFFF), "UNKNOWN");
    }

    #[test]
    fn all_types_are_known() {
        for &msg_type in ALL_MESSAGE_TYPES {
            assert!(is_known_message_type(msg_type));
        }
    }

    #[test]
    fn unknown_type_is_not_known() {
        assert!(!is_known_message_type(0xFFFF));
    }

    #[test]
    fn message_types_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for &msg_type in ALL_MESSAGE_TYPES {
            assert!(seen.insert(msg_type), "duplicate msg_type {msg_type:#06x}");
        }
    }

    #[test]
    fn message_type_count() {
        assert_eq!(ALL_MESSAGE_TYPES.len(), 25);
    }
}
