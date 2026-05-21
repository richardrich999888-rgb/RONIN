# PHASE_1_COMPLETE.md
## Phase 1 — Hardening — Sign-Off

**Date:** 2026-05-01  
**Executor:** Claude Code (AI assistant)

---

## Acceptance Status

| Task | Description | Status |
|---|---|---|
| 1.1 | Eliminate Non-Determinism (Eliminable) | **PASS** |
| 1.2 | Constrain Non-Determinism (Constrainable) | **PASS** |
| 1.3 | Receipt Schema v1 | **PASS** |
| 1.4 | Receipt Chain Validator | **PASS** |
| 1.5 | Replay Harness | **PASS** |
| 1.6 | Reproducible Reference Runtime Image | **PASS** |
| 1.7 | Conjunction Engine Inside Receipt Boundary | **N/A (closed per DECISION-002)** |

---

## Test Results

| Suite | Count | Status |
|---|---|---|
| `tests/schema/test_canonical_encoding.py` | 21 | ALL PASS |
| `tests/chain/test_chain_validator.py` | 17 | ALL PASS |
| `tests/determinism/test_determinism.py` | 4 | ALL PASS |
| `tests/replay/test_replay_harness.py` | 11 | ALL PASS |
| Rust (`cargo test`) | 26 | ALL PASS |
| **Total** | **79** | **ALL PASS** |

`make test-python` and `make test-rust` both return exit 0.

---

## Gate Review Closures (post-initial submission)

Two gaps identified in the Phase 1 gate review were closed before final submission:

| Gap | Resolution |
|---|---|
| No automated test for replay refusal path | Added `tests/replay/test_replay_harness.py` — 11 tests covering ok/mismatch/refused/error paths as subprocess invocations |
| Threat model three disclosures paraphrased, not verbatim | Added `THREAT_MODEL.md` Section 0 with three explicit verbatim disclosure statements |

Additionally, 9 bugs were fixed after initial Phase 1 implementation (see `evidence/PHASE_1_LOG.md` Bug Fix Addendum).

---

## Evidence Artefacts Produced in Phase 1

| Artefact | Location | Status |
|---|---|---|
| Schema documentation | `docs/receipt_schema_v1.md` | EXISTS |
| Determinism audit | `evidence/DETERMINISM_AUDIT.md` | EXISTS |
| Reference runtime spec | `evidence/REFERENCE_RUNTIME.md` | EXISTS |
| Reproducibility proof | `evidence/REPRODUCIBILITY_PROOF.md` | EXISTS |
| Environment variables | `evidence/RUNTIME_ENV.md` | EXISTS |
| Pinned versions | `evidence/PINNED_VERSIONS.md` | EXISTS |
| RNG seed audit | `evidence/SEEDS.md` | EXISTS |
| Threat model (draft) | `evidence/THREAT_MODEL.md` | EXISTS |
| Decision log | `evidence/DECISION_LOG.md` | EXISTS |
| Phase 1 task log | `evidence/PHASE_1_LOG.md` | EXISTS |

---

## Key Invariants Established

1. **All hashing**: SHA3-256 (FIPS 202), 32-byte output. System-wide. No exceptions.
2. **All signatures**: Ed25519 (RFC 8032), 64-byte output, 32-byte raw public key as `signer_id`.
3. **All serialisation**: Deterministic CBOR per RFC 8949 §4.2 (`cbor2.dumps(..., canonical=True)`).
4. **Canonical body**: All receipt fields except `signature`. Input to both chain hash and signature.
5. **Chain link**: `prev_hash_{N+1} = SHA3-256(canonical_body_N)`.
6. **output_hash**: SHA3-256 of `json.dumps({cape,eacd,ensemble,mpcv}, sort_keys=True, separators=(",",":"))`; `processing_ms` excluded by construction.
7. **runtime_hash**: SHA3-256 of `runtime/reference/requirements.txt`.
8. **model_hash**: SHA3-256 of `workload/prism_heuristic.py` bytes.
9. **Replay refuses** on runtime mismatch before executing inference (exit 2, not 1).
10. **Floats forbidden** in receipt body. Chain validator and schema decoder both enforce this.

---

## Reproducibility Proof Summary

Source-tree hash (all `.py`, `.rs`, `.toml`, `.lock`, `.txt`, `.hash`, `Dockerfile`, `replay` files):

| Run | Hash |
|---|---|
| Build 1 | `f5c44c6832311a7c7ddacae0a46046f8124138f51a237354bd7e9853ca7502ee` |
| Build 2 | `f5c44c6832311a7c7ddacae0a46046f8124138f51a237354bd7e9853ca7502ee` |
| Match | **YES** |

Full proof: `evidence/REPRODUCIBILITY_PROOF.md`

---

## What Phase 2 Requires

Phase 2 adds identity and logging:
- Task 2.1: Node identity (software Ed25519 key + hardware stub interface)
- Task 2.2: Local append-only receipt log
- Task 2.3: Merkle root export (batch commitment over receipt chain)
- Task 2.4: Transparency log service (append Merkle roots to external log)
- Task 2.5: Inclusion proof verifier CLI
- Task 2.6: Operator binding (if time permits)

No schema changes are permitted in Phase 2 without explicit human approval and a
DECISION_LOG.md entry per `docs/receipt_schema_v1.md`.

---

Phase 1 complete. Awaiting human approval to proceed to Phase 2.
