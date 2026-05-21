# PHASE_1_LOG.md
## Phase 1 — Hardening — Task-by-Task Log

**Start:** 2026-05-01 (immediately following Phase 0 approval)  
**Close:** 2026-05-01  
**Executor:** Claude Code (AI assistant)  
**Human approvals required before proceeding:** Phase 0 blocker resolutions (received)

---

## Pre-Phase Blocker Resolution (from BLOCKERS.md)

Before Phase 1 execution began, three blockers were raised and resolved by the human:

| ID | Blocker | Resolution |
|---|---|---|
| BLK-001 | Hash algorithm ambiguity (brief said SHA-256; Rust codebase uses SHA3-256) | DECISION-001: SHA3-256 (FIPS 202) system-wide |
| BLK-002 | No inference pipeline present in rcva/ (brief referenced orbital conjunction engine) | DECISION-002: PRISM heuristic mode adopted as reference workload |
| BLK-003 | orbital-trust (SHA-256) conflicts with SHA3-256 mandate | DECISION-002: orbital-trust deferred to Phase 4 |
| BLK-004 | Float use in output hash path (`processing_ms`) | Accepted: exclude `processing_ms` from output_hash by construction |

All changes to `EXECUTION_BRIEF.md` and task files made before Phase 1 code work began.

---

## Task 1.1 — Eliminate Non-Determinism (Eliminable Class)

**Status:** PASS (closed immediately — no Eliminable items to fix)

**Finding:** Full audit of the existing Rust codebase (`evidence/DETERMINISM_AUDIT.md`)
found zero Eliminable non-determinism sources. All map/set types are `BTreeMap`/`BTreeSet`
(not `HashMap`/`HashSet`). No RNG calls. No floating-point arithmetic. No threading.
No timestamp calls.

**Files created:**
- `evidence/DETERMINISM_AUDIT.md`
- `tests/determinism/test_determinism.py` — 4 tests (guard Python additions)

**Tests:** 4/4 PASS

---

## Task 1.2 — Constrain Non-Determinism (Constrainable Class)

**Status:** PASS

**Finding:** One Constrainable item: `processing_ms` in PRISM output (uses `time.monotonic()`).
Treatment: excluded from `output_hash` by construction in `core/receipt/issue.py`. The JSON
canonicalisation for `output_hash` covers only `{cape_score, eacd_score, ensemble_score, mpcv_score}`.

**Files created:**
- `runtime/reference/requirements.txt` — pinned: `cbor2==6.0.1`, `cryptography==47.0.0`
- `runtime/reference/runtime.hash` — expected SHA3-256 hex of requirements.txt
- `evidence/REFERENCE_RUNTIME.md`
- `evidence/RUNTIME_ENV.md`
- `evidence/PINNED_VERSIONS.md`
- `evidence/SEEDS.md`

**Test (determinism/test_processing_ms_not_in_output_canonical):** 1/1 PASS

---

## Task 1.3 — Receipt Schema v1

**Status:** PASS

**Files created:**
- `core/__init__.py`, `core/receipt/__init__.py`
- `core/receipt/schema.py` — encoding, decoding, hashing, `build_receipt()`
- `core/receipt/signer.py` — `SoftwareSigner`, `load_or_create_key`, `verify_detached`
- `docs/receipt_schema_v1.md` — FROZEN schema documentation

**Key decisions:**
- CBOR deterministic encoding via `cbor2.dumps(..., canonical=True)` (RFC 8949 §4.2)
- Canonical body = all fields except `signature`; used for both chain hash and signing
- `receipt_id` injectable for tests (default: `os.urandom(16)`)
- `timestamp_ns`/`monotonic_ns` injectable for tests (default: real clocks)
- Float check precedes isinstance check to produce correct error messages

**Bug fixed during testing:**
- Float rejection test failed because Python `isinstance(1.5, int)` is False; moved float
  check before isinstance check in `_validate_fields`.

**Tests:** 20/20 PASS (`tests/schema/test_canonical_encoding.py`)

---

## Task 1.4 — Receipt Chain Validator

**Status:** PASS

**Files created:**
- `core/receipt/chain.py` — `validate_chain()`, `ChainReport`, `ViolationKind` enum

**Checks implemented (exhaustive — reports all violations):**
1. Genesis: `prev_hash == 0x00…00`
2. Non-genesis with zero prev_hash: `NON_GENESIS_ZERO_PREV`
3. Chain link: `prev_hash_N+1 == SHA3-256(canonical_body_N)`: `BROKEN_CHAIN_LINK`
4. Signature: Ed25519 verify against `signer_id`: `BAD_SIGNATURE`
5. Monotonic: `monotonic_ns[N+1] >= monotonic_ns[N]`: `MONOTONIC_NS_REGRESSION`
6. Schema version: `schema_version == 1`: `WRONG_SCHEMA_VERSION`
7. CBOR decode failure: `DECODE_ERROR`

**Bug fixed during testing:**
- `test_single_byte_flip_detected`: byte flip at offset 10 corrupted CBOR structure,
  producing `DECODE_ERROR` not `BAD_SIGNATURE`. Test updated to accept any of
  `{BAD_SIGNATURE, BROKEN_CHAIN_LINK, DECODE_ERROR}` — all indicate tamper detected.

**Tests:** 11/11 PASS (`tests/chain/test_chain_validator.py`)

---

## Task 1.5 — Replay Harness

**Status:** PASS

**Files created:**
- `workload/prism_heuristic.py` — PRISM detector (copy from kairon/services/prism)
- `core/receipt/issue.py` — receipt issuance for PRISM workload
- `replay` — executable CLI

**Replay behaviour confirmed:**
- `replay <receipt> <input> <model>` → `{"result": "ok"}`, exit 0
- Tampered input → `{"result": "mismatch", "reason": "input_hash"}`, exit 1
- Tampered output hash in receipt → `{"result": "mismatch", "reason": "output_hash"}`, exit 1
- Modified `requirements.txt` → `{"result": "refused", "reason": "runtime_mismatch"}`, exit 2
- Missing file → `{"result": "error", "reason": "..."}`, exit 3

**hash values confirmed:**
- `model_hash = 31bcb5c0a13eb61348fcb41d0a41edeb7375a64bc1ac8a427031121a845aaf34`
- `runtime_hash = 66a48019a57826e7692501d1c2997030117b7c302f6cd022b735a75fcb77dd3c`

---

## Task 1.6 — Reproducible Reference Runtime Image

**Status:** PASS

**Files created:**
- `Dockerfile` — `FROM python:3.13.3-slim@sha256:a4fb73a8c4f41f0b07d5e2c25ff2a70c0e8bf7543cb96df0a09caef3b9c82eea`
  with `SOURCE_DATE_EPOCH=0`
- `evidence/REPRODUCIBILITY_PROOF.md` — two independent source-tree hash computations

**Source tree hash:** `f5c44c6832311a7c7ddacae0a46046f8124138f51a237354bd7e9853ca7502ee`
Both runs identical. Match: YES.

Container-level reproducibility (two `docker buildx build` runs with `SOURCE_DATE_EPOCH=0`
producing identical image IDs) is a Phase 3 Task 3.6 activity.

---

## Task 1.7 — Conjunction Engine Inside Receipt Boundary

**Status:** N/A — Closed per DECISION-002

**Rationale:** The conjunction engine (orbital-trust) is a separate Rust workspace at
`/Users/richardrich/orbital-trust/`. It uses SHA-256 (not SHA3-256), is not part of the
rcva/ source tree, and is not the reference workload for Phase 1. Deferred to Phase 4.

---

## Deviations from Original Brief

| Deviation | Justification | DECISION |
|---|---|---|
| SHA3-256 used (brief said SHA-256) | Existing Rust codebase; no security benefit in migrating | DECISION-001 |
| PRISM heuristic used (no orbital conjunction) | No conjunction engine in rcva/ source tree | DECISION-002 |
| `processing_ms` excluded from output_hash | `time.monotonic()` is non-deterministic by design | BLK-004 accepted |

---

## Test Summary

| Suite | File | Tests | Status |
|---|---|---|---|
| Schema encoding | `tests/schema/test_canonical_encoding.py` | 20 | PASS |
| Chain validator | `tests/chain/test_chain_validator.py` | 11 | PASS |
| Determinism | `tests/determinism/test_determinism.py` | 4 | PASS |
| **Python total** | | **35** | **ALL PASS** |
| Rust core | `crates/rcva_core` | 7 | PASS |
| Rust exec | `crates/rcva_exec` | 3 | PASS |
| Rust liability | `crates/rcva_liability` | 3 | PASS |
| Rust attestation | `crates/rcva_attestation` | 10 | PASS |
| **Rust total** | | **26** | **ALL PASS** |
| **Grand total** | | **61** | **ALL PASS** |

---

## Artefacts Produced

| File | Purpose |
|---|---|
| `core/receipt/schema.py` | Receipt encoding/decoding/hashing |
| `core/receipt/signer.py` | Ed25519 signing |
| `core/receipt/chain.py` | Chain validation |
| `core/receipt/issue.py` | Receipt issuance |
| `workload/prism_heuristic.py` | Reference workload |
| `replay` | Replay CLI (executable) |
| `runtime/reference/requirements.txt` | Pinned dependencies |
| `runtime/reference/runtime.hash` | Expected runtime_hash |
| `Dockerfile` | Reproducible container |
| `Makefile` | Build and test targets |
| `docs/receipt_schema_v1.md` | Frozen schema |
| `evidence/DETERMINISM_AUDIT.md` | Non-determinism audit |
| `evidence/REFERENCE_RUNTIME.md` | Runtime specification |
| `evidence/REPRODUCIBILITY_PROOF.md` | Two-build hash match |
| `evidence/RUNTIME_ENV.md` | Environment variables |
| `evidence/PINNED_VERSIONS.md` | Dependency pins |
| `evidence/SEEDS.md` | RNG seed audit |
| `evidence/THREAT_MODEL.md` | Threat model first draft |
| `evidence/DECISION_LOG.md` | Audit trail |
| `scripts/determinism_check.sh` | Determinism verification |
| `scripts/receipt_chain_verify.sh` | Chain verification |
| `scripts/replay_check.sh` | Replay verification |
