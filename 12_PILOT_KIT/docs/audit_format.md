# KAIRON Audit Log Format

**Standard:** KTS v1 + AGE-1.0  
**Storage:** Chrono append-only audit trail  
**Integrity:** SHA-256 hash chain — each entry includes hash of previous entry  
**Immutability:** Entries cannot be modified or deleted after creation

---

## 1. Audit Trail Structure

Every evaluation generates a Chrono trace containing ordered events. Each event is an immutable, hash-chained entry.

### Trace Lifecycle

```
begin → parallel_complete → ccvl_complete → vcp_complete → verdict
```

Each step is appended as a separate entry with its own hash, sequence number, and timestamp.

---

## 2. Individual Audit Entry

Every Chrono entry has this structure:

```json
{
  "trace_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "sequence": 3,
  "event": "verdict",
  "data": {
    "trust_score": 0.23,
    "verdict": "Rejected",
    "risk_verdict": "AI",
    "risk_level": "HIGH",
    "decision_basis": [
      "PRISM detection score 0.87 exceeds AI threshold",
      "Low entropy variance indicates synthetic generation",
      "High repetition score consistent with LLM output"
    ],
    "confidence": 0.54,
    "policies_applied": ["default"],
    "content_classification_hash": "sha3-256-hex-64-chars",
    "transaction_proof_hash": "sha3-256-hex-64-chars",
    "latency_ms": 342
  },
  "entry_hash": "a1b2c3d4e5f67890abcdef1234567890abcdef1234567890abcdef1234567890",
  "appended_at": "2026-04-01T10:15:30.127Z",
  "delegation_binding": {
    "delegation_id": "del-001",
    "delegatee_id": "agent-sub-003"
  }
}
```

### Entry Hash Computation

```
entry_hash = SHA-256(
  previous_entry_hash ||
  trace_id ||
  sequence ||
  event ||
  JSON(data) ||
  delegation_binding (if present)
)
```

The first entry in a trace uses a zero hash as `previous_entry_hash`.

---

## 3. Complete Audit Trail Example

A full evaluation produces 5 entries in this exact order:

### Entry 0: `begin`

```json
{
  "trace_id": "f47ac10b...",
  "sequence": 0,
  "event": "begin",
  "data": {
    "request_id": "a1b2c3d4...",
    "agent_id": "agent-007",
    "content_type": "text",
    "content_hash": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
  },
  "entry_hash": "...",
  "appended_at": "2026-04-01T10:15:29.800Z"
}
```

### Entry 1: `parallel_complete`

```json
{
  "trace_id": "f47ac10b...",
  "sequence": 1,
  "event": "parallel_complete",
  "data": {
    "prism_score": 0.87,
    "content_hash": "e3b0c442...",
    "model_backend": "torch",
    "processing_ms": 120,
    "pce_score": 0.50,
    "pce_available": true,
    "neca_ai_score": 0.82,
    "neca_available": true
  },
  "entry_hash": "...",
  "appended_at": "2026-04-01T10:15:29.950Z"
}
```

### Entry 2: `ccvl_complete`

```json
{
  "trace_id": "f47ac10b...",
  "sequence": 2,
  "event": "ccvl_complete",
  "data": {
    "ccvl_score": 0.23,
    "prism_weight": 0.50,
    "identity_weight": 0.20,
    "content_type_penalty": 0.00
  },
  "entry_hash": "...",
  "appended_at": "2026-04-01T10:15:30.050Z"
}
```

### Entry 3: `vcp_complete`

```json
{
  "trace_id": "f47ac10b...",
  "sequence": 3,
  "event": "vcp_complete",
  "data": {
    "content_classification_hash": "sha3-256...",
    "transaction_proof_hash": "sha3-256...",
    "canonical_input": "content_hash=...&prism_score=0.870000&...",
    "model_version": "prism-torch"
  },
  "entry_hash": "...",
  "appended_at": "2026-04-01T10:15:30.100Z"
}
```

### Entry 4: `verdict`

```json
{
  "trace_id": "f47ac10b...",
  "sequence": 4,
  "event": "verdict",
  "data": {
    "trust_score": 0.23,
    "verdict": "Rejected",
    "risk_verdict": "AI",
    "risk_level": "HIGH",
    "decision_basis": ["..."],
    "confidence": 0.54,
    "policies_applied": ["default"],
    "content_classification_hash": "sha3-256...",
    "transaction_proof_hash": "sha3-256...",
    "latency_ms": 342
  },
  "entry_hash": "...",
  "appended_at": "2026-04-01T10:15:30.127Z"
}
```

---

## 4. AGE Governance Audit Entry

When AGE services are active, governance events extend the standard audit format:

```json
{
  "authorizing_jti": "jwt-unique-token-id",
  "effective_scope": "content:evaluate",
  "chain_depth": 0,
  "root_principal": "org-admin-001",
  "sentinel_verdict": {
    "type": "Allow"
  },
  "sentinel_policy_hash": "sha256-of-compiled-policy-bytecode",
  "compass_drift_distance": 0.04,
  "compass_trajectory": "Stable",
  "beacon_escalation_id": null,
  "enforcement_zone": 1,
  "governance_version": "AGE-1.0"
}
```

### AGE Governance Events

| Event Type | Description | Emitted By |
|------------|-------------|------------|
| `ViolationDetected` | Agent violated policy rule | Sentinel |
| `AgentKilled` | Kill switch activated | Sentinel |
| `DriftSignal` | Behavioral drift detected | Compass |
| `EscalationCreated` | Human review requested | Beacon |
| `EscalationTimeout` | Deadman switch expired | Beacon |
| `HumanOverride` | Human responded to escalation | Beacon |
| `AgreementFormed` | Inter-agent pact established | Pact |
| `PolicyReconciled` | Conflicting policies merged | Arbiter |
| `LifecycleTransition` | Agent state changed | Cradle |
| `AttestationBroken` | Model lineage chain broken | Lineage |
| `SwarmAlert` | Swarm constraint violated | Hive |
| `BudgetExhausted` | Agent cost budget exceeded | Ledger |
| `RollbackComplete` | Compensating actions executed | Rewind |

---

## 5. Audit Verification

### Programmatic Verification

```bash
# Verify audit trail hash chain integrity
GET /v1/audit/{trace_id}/verify
```

Returns:
```json
{
  "chain_valid": true,
  "entries_verified": 5,
  "first_entry_hash": "...",
  "last_entry_hash": "..."
}
```

### Export for External Audit

```bash
# Export signed, self-contained audit package
GET /v1/audit/{trace_id}/export
```

Returns a JSON document containing:
- All trace entries with hashes
- Cryptographic signature over the complete chain
- Public key for independent verification

---

## 6. Retention & Compliance

| Property | Value |
|----------|-------|
| Storage model | Append-only (no UPDATE, no DELETE) |
| Hash algorithm | SHA-256 |
| Chain structure | Linear — each entry hashes previous |
| Timestamp precision | Millisecond (ISO 8601) |
| Artifact signing | Ed25519 |
| Export format | JSON with embedded signature |
| Offline verification | Supported via `verify_offline.py` |
