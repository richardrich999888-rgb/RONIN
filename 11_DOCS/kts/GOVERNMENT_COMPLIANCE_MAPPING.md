# Government Compliance Mapping (Explainability + Audit)

## Compliance Objectives
- Deterministic decision path
- Explainable output with auditable evidence
- Cryptographic non-repudiation
- External verifiability without trusting KAIRON runtime

## KTS v1 Control Mapping

| Control Area | KTS Field(s) | Implementation |
|---|---|---|
| Deterministic scoring | `decision.trust_score`, `proof.decision_hash` | Canonical string hashing; no random branches |
| Explainability | `explainability.decision_basis`, `explainability.evidence_block` | EEE deterministic basis + evidence domains |
| Provenance transparency | `provenance.source_type`, `provenance.flags` | PCE metadata + C2PA/signature/timestamp flags |
| Identity and delegation | `identity.issuer`, `identity.delegation_chain`, `identity.token_fingerprint` | AIP verification + delegation binding |
| Cryptographic proof | `proof.content_hash`, `proof.decision_hash`, `proof.proof_hash`, `proof.signature` | Hash chaining + Ed25519 signature |
| Audit integrity | `audit.trace_id`, `audit.chain_position`, `audit.entry_hash` | Chrono append-only hash chain linkage |
| Policy accountability | `policy.policies_applied`, `policy.safety_bias_triggered`, `policy.override_reason` | Deterministic policy engine with traceable overrides |

## Independent Regulator Verification Procedure
1. Validate KTS schema.
2. Recompute `decision_hash` and `proof_hash`.
3. Verify Ed25519 signature with `proof.public_key`.
4. Verify Chrono chain integrity and linkage to `audit.chain_position` + `audit.entry_hash`.
5. Confirm policy reasons in `policy.*` align with decision output.

## Data Retention and Evidence Export
- Primary reference: `audit.audit_log_ref`
- Immutable chain validation endpoint: `/v1/trace/{trace_id}/verify`
- Signed export endpoint: `/v1/trace/{trace_id}/export`

## Regulatory Readiness Notes
- No non-deterministic decisions.
- No opaque-only outputs; explainability is mandatory.
- Third-party verifiers can validate end-to-end with open KTS schema and public proof fields.
