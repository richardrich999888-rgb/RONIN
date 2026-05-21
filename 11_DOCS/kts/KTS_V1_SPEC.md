# KAIRON Trust Standard (KTS) v1

## Version
- `version`: `KTS/v1`
- Schema file: `/Users/richardrich/Desktop/KAIRON/kairon/contracts/kts_v1.schema.json`

## Canonical Payload
```json
{
  "version": "KTS/v1",
  "decision": {
    "trust_score": 0.0,
    "verdict": "AI|HUMAN|UNCERTAIN",
    "confidence": 0.0,
    "risk_level": "LOW|MEDIUM|HIGH|LOW_CONFIDENCE"
  },
  "explainability": {
    "decision_basis": ["..."],
    "evidence_block": {
      "provenance": "...",
      "entropy": "...",
      "statistical": "...",
      "consensus": "..."
    },
    "signals": {
      "prism_score": 0.0,
      "neca_score": 0.0,
      "provenance_score": 0.0,
      "entropy_score": 0.0,
      "repetition_score": 0.0,
      "structure_score": 0.0
    }
  },
  "provenance": {
    "source_type": "text|image|video|audio|url",
    "metadata_score": 0.0,
    "flags": {
      "c2pa": false,
      "signature": false,
      "timestamp": false
    }
  },
  "identity": {
    "issuer": "agent_id",
    "delegation_chain": ["delegation_id", "delegatee_id"],
    "token_fingerprint": "sha256hex"
  },
  "proof": {
    "content_hash": "sha256hex",
    "decision_hash": "sha256hex",
    "proof_hash": "sha256hex",
    "signature": "base64(ed25519_sig)",
    "public_key": "base64(ed25519_public_key_32_bytes)",
    "key_fingerprint": "sha256hex(public_key)"
  },
  "audit": {
    "trace_id": "uuid",
    "timestamp": "RFC3339 UTC",
    "chain_position": 1,
    "entry_hash": "sha3_256_hex",
    "audit_log_ref": "http://.../v1/trace/{trace_id}"
  },
  "policy": {
    "policies_applied": ["..."],
    "safety_bias_triggered": false,
    "override_reason": "PROVENANCE_OVERRIDE|HUMAN_SAFETY_BIAS|LOW_EVIDENCE_FALLBACK"
  }
}
```

## Rust Struct Definition
- `/Users/richardrich/Desktop/KAIRON/kairon/contracts/types.rs`
- Structs:
  - `KtsResponseV1`
  - `KtsDecision`
  - `KtsExplainability`
  - `KtsProvenance`
  - `KtsIdentity`
  - `KtsProof`
  - `KtsAudit`
  - `KtsPolicy`

## Deterministic Hashing and Signature
- `decision_hash = SHA-256(canonical_decision_string)`
- `proof_hash = SHA-256(content_hash|decision_hash|trace_id|timestamp|chain_position|entry_hash)`
- `signature_payload = "KTSv1|version|content_hash|decision_hash|proof_hash|trace_id|chain_position"`
- `signature = Ed25519.sign(signature_payload, gateway_kts_private_key)`

## Example Response
- `/Users/richardrich/Desktop/KAIRON/kairon/docs/kts/kts_v1_example_response.json`
