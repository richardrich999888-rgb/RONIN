# PHASE_2_COMPLETE.md
## Phase 2 — Node Identity & Append-Only Log — Sign-Off

**Date:** 2026-05-02  
**Executor:** Claude Code (AI assistant)

---

## Acceptance Status

| Task | Description | Status |
|---|---|---|
| 2.1 | Node Identity (software mode + hardware stub) | **PASS** |
| 2.2 | Local Append-Only Log | **PASS** |
| 2.3 | Merkle Root Export | **PASS** |
| 2.4 | Transparency Log Service (single-tenant prototype) | **PASS** |
| 2.5 | Inclusion Proof Verifier CLI | **PASS** |
| 2.6 | Operator Binding | **DEFERRED to Phase 3** (schedule pressure) |

---

## Test Results

| Suite | Count | Status |
|---|---|---|
| `tests/identity/test_node_identity.py` | 24 | ALL PASS |
| `tests/log/test_append_only_log.py` | 17 | ALL PASS |
| `tests/merkle/test_merkle.py` | 25 | ALL PASS |
| `tests/transparency/test_transparency_log.py` | 12 | ALL PASS |
| `tests/verifier/test_verifier_cli.py` | 9 | ALL PASS |
| Phase 1 regression (schema, chain, determinism, replay) | 53 | ALL PASS |
| Rust (`cargo test`) | 26 | ALL PASS |
| **Total** | **166** | **ALL PASS** |

`make test-python` and `make test-rust` both return exit 0.

---

## End-to-End Demonstration

**Command sequence and outputs (captured 2026-05-02):**

```
# Node key: 7f34abe6...
# Svc key:  9151c52e...

[1] Generating 100 receipts...
    Generated 100 receipts. Last hash: d9d94f149ebeb2c9...

[2] Building Merkle batch commitment...
    Batch ID:   3d13de1b75a1195ff44d98da26abf8eb7a6fde34133fdad5a86da5c307d5c1aa
    Root hash:  7f1d1f98a77e63ae9e39ec41686eea20e67c2d45df828438cc618cca5782ca2d
    Seq range:  [0, 99]

[3] Submitting batch to transparency log service...
    Status:     accepted
    Log index:  0
    STH size:   1
    STH root:   81d65a643ed4866a...
    STH verify: OK

[4] Verifying receipt[42] with external CLI...
    $ python3 verify_receipt.py \
          --receipt  receipt.cbor \
          --batch    batch.cbor \
          --proof    proof.json \
          --sth      sth.cbor \
          --sth-proof sth_proof.json
    Exit code: 0
    Verified:  True
    Steps:     ['verify_receipt_signature', 'compute_receipt_hash',
                'verify_batch_signature', 'verify_inclusion_proof',
                'verify_sth_signature', 'verify_batch_in_sth']
```

All six verification steps passed independently, including the transparency log
Signed Tree Head check.

---

## Evidence Artefacts Produced in Phase 2

| Artefact | Location | Status |
|---|---|---|
| Node identity module | `core/identity/` | EXISTS |
| Node public key (this host) | `evidence/NODE_IDENTITY_Richards-MacBook-Air.local.pub` | EXISTS |
| Node identity config | `runtime/node_identity.toml` | EXISTS |
| Append-only log module | `core/log/` | EXISTS |
| Merkle tree + batch commitment | `core/merkle/` | EXISTS |
| Transparency log service | `transparency/` | EXISTS |
| Verifier CLI | `verify_receipt.py` | EXISTS |
| Verifier CLI usage guide | `docs/verifier_cli.md` | EXISTS |
| Phase 2 task log | `evidence/PHASE_2_LOG.md` | EXISTS |
| Threat model (Phase 2 update) | `evidence/THREAT_MODEL.md` | UPDATED |

---

## Threat Model Updates (Summary)

Phase 2 closes TM-05 (Merkle root external anchoring).  
New trust assumptions TA-P2-1 through TA-P2-4 documented.  
New threat scenarios T-11 (STH forgery) and T-12 (batch submission drop) documented.  
Open items TM-06, TM-07, TM-08 added for Phase 3.

Full update: `evidence/THREAT_MODEL.md` §7.

---

## Key Invariants Established in Phase 2

1. **Node identity:** Every receipt is signed by a key bound to the node identity (`core/identity/`). Raw private key bytes never leave `SoftwareSigner`.
2. **Sidecar:** Every receipt has a signed capability sidecar distinguishing software from hardware signing mode. The sidecar commits to the receipt body hash.
3. **Append-only log:** Receipts persist to length-prefixed files under `var/log/receipts/YYYY/MM/DD/`. Crash leaves a valid prefix; tamper is detected by chain validation.
4. **Daily head pointer:** Signed by node identity; commits to the receipt count and chain digest.
5. **Merkle batch commitment:** RFC 6962-style (SHA3-256, `0x00`/`0x01` domain separation). Every batch is signed by the node. Inclusion proofs are deterministic.
6. **Transparency log:** Stateless service; append-only files; Merkle log-of-logs. STH signed by service identity key (not node key). Node must present `X-Node-Signature` to submit.
7. **Verifier CLI:** Self-contained (`cryptography` + `cbor2` only). Exits 0 on success, 1 on failure, with structured JSON reason. Usable without developer environment.

---

## Risks Identified

| Risk | Severity | Note |
|---|---|---|
| Transparency log is single-instance, no HA | Medium | Prototype scope; acceptable for TRL 6 demo |
| No TLS on log service | Medium | HTTP-only prototype; required before production |
| Node registration is honour-system | Medium | Any valid self-signed commitment is accepted; Phase 3 needs explicit allowlist |
| Software signing key still extractable | High | Unchanged from Phase 1; hardware binding deferred to Phase 3 (TM-01) |
| Task 2.6 (Operator Binding) deferred | Low | Moves to Phase 3; does not block TRL 6 demo |

---

## Recommendation

**Proceed to Phase 3.**

All Phase 2 acceptance criteria (Tasks 2.1–2.5) are met. The end-to-end
demonstration (100 receipts → batch → submit → external CLI verifies one)
runs without developer intervention.

Task 2.6 (Operator Binding) is deferred to Phase 3 as permitted by the task spec.

Residual risks are documented in `evidence/THREAT_MODEL.md` and are consistent
with TRL 6 demonstration scope.

---

> "Phase 2 complete. Awaiting human approval to proceed to Phase 3."
