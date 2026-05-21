# DISCOVERY_REPORT.md
## Phase 0 — Repository Survey, Module Inventory, Verifiability Primitives,
## Pipeline Survey, and Initial Threat Surface

**Status:** Complete  
**Date:** 2026-05-01  
**Auditor:** Claude Code (Phase 0, read-only)

---

## 1. Repository Survey

### 1.1 Identity

- **Git root:** `/Users/richardrich/Desktop/KAIRON` (parent monorepo)
- **RCVA workspace root:** `rcva/` subdirectory — has its own `Cargo.toml` workspace but no independent `.git`
- **HEAD commit (parent repo):** `0f5648a` (Auto-sync after agent response)
- **Working tree (rcva/ only):** All files untracked in parent repo. No uncommitted source changes within `rcva/`.

> **Note (DRIVER_NOTES caveat):** The DRIVER_NOTES recommend `git checkout -b trl6-readiness`. Because `rcva/` has no independent git repo, any branch would span the entire KAIRON monorepo. See **BLK-004** for the resolution options.

### 1.2 Directory Structure

```
rcva/
├── Cargo.toml            # Workspace root
├── Cargo.lock            # Fully pinned
├── crates/
│   ├── rcva-types/       # Shared type definitions
│   │   └── src/lib.rs
│   ├── rcva-core/        # DAG + Merkle + revocation + verification
│   │   └── src/{lib,dag,hash,merkle,snapshot,verify}.rs
│   ├── rcva-liability/   # Fixed-point liability scoring
│   │   └── src/lib.rs
│   ├── rcva-exec/        # Execution record build + verify
│   │   └── src/lib.rs
│   └── rcva-test/        # Integration tests (no library surface)
│       ├── src/lib.rs
│       └── tests/{mdal_stack,rcva_core}.rs
├── tasks/                # Execution package (read-only)
├── acceptance/           # Acceptance criteria (read-only)
└── evidence/             # This directory (write target)
```

### 1.3 Build System

- **Tool:** Cargo workspace, `resolver = "2"`, Rust edition 2021
- **Build command:** `cargo build`
- **Build result:** Clean — `Finished dev profile in 3.20s`, zero errors, zero warnings

### 1.4 Dependencies (Cargo.lock — all pinned)

| Crate | Version | Purpose |
|---|---|---|
| sha3 | 0.10.8 | SHA3-256 (Keccak) hashing |
| thiserror | 2.x | Error macro |
| proptest | 1.9.0 | Property-based testing (test-only) |
| libc | 0.2.182 | Transitive (sha3 → cpufeatures) |
| cpufeatures | 0.2.17 | Transitive |
| keccak | 0.1.6 | Transitive (sha3 core) |

All dependencies are registry-pinned with exact checksums in Cargo.lock. No floating version ranges in workspace dependencies.

### 1.5 Test Results

```
cargo test — 29 tests, 29 PASS, 0 FAIL
```

Breakdown by crate:

| Crate | Tests | Result |
|---|---|---|
| rcva-core (unit) | 7 | PASS |
| rcva-exec (unit) | 3 | PASS |
| rcva-liability (unit) | 3 | PASS |
| rcva-test / mdal_stack | 3 | PASS |
| rcva-test / rcva_core | 10 | PASS |
| rcva-types (unit) | 0 | — |
| rcva-test (lib) | 0 | — |
| Doc-tests (all crates) | 0 | — |
| **Total** | **29** | **29 PASS** |

### 1.6 Languages and LOC

100% Rust. ~1,555 total lines of source.

| File | LOC |
|---|---|
| rcva-core/src/merkle.rs | 294 |
| rcva-exec/src/lib.rs | 221 |
| rcva-test/tests/rcva_core.rs | 188 |
| rcva-liability/src/lib.rs | 178 |
| rcva-core/src/dag.rs | 168 |
| rcva-core/src/verify.rs | 149 |
| rcva-test/tests/mdal_stack.rs | 143 |
| rcva-types/src/lib.rs | 89 |
| rcva-core/src/snapshot.rs | 79 |
| rcva-core/src/hash.rs | 27 |
| rcva-core/src/lib.rs | 18 |
| rcva-test/src/lib.rs | 1 |
| **Total** | **~1,555** |

---

## 2. Module Inventory

### 2.1 `rcva-types` — `crates/rcva-types/src/lib.rs`

**Purpose:** Shared deterministic data structures and error types for the RCVA identity and accountability system.

**Public surface:**
- `type Commitment = [u8; 32]` — 32-byte hash output alias
- `struct NodeId([u8; 32])` — deterministic 32-byte agent identity
- `struct NodeRecord` — issued node fields: node_id, parent_ids, ancestor_commitment, depth, version
- `struct RevocationSnapshot` — immutable revocation state: snapshot_id, revocation_commitment, monotonic_index
- `enum VerificationResult` — `Valid` or `CascadeRevoked { revoked_ancestor: NodeId }`
- `enum RcvaError` — typed errors for all RCVA operations

**Internal deps:** none  
**External deps:** thiserror  
**Determinism:** No mutable state, no collections, no RNG, no time. Fully deterministic.

---

### 2.2 `rcva-core` — `crates/rcva-core/src/`

**Purpose:** Core RCVA engine implementing the derivation DAG, ordered-Merkle set commitments, revocation snapshot management, and cascade-revocation verification.

**Public surface:**
- `DerivationDag` — in-memory DAG; `issue_root()`, `derive_node()`, `get_record()`, `issuance_witness()`
- `NodeIssuanceWitness` — ordered ancestor list for verification
- `OrderedMerkleTree` — sorted-unique Merkle tree; membership/non-membership proofs
- `MembershipProof`, `NonMembershipProof`, `NeighborWitness` — proof types
- `RevocationSnapshotBuilder` — monotonic snapshot construction; `build_snapshot()`
- `RevocationSnapshotWitness` — snapshot + revoked ID list for verification
- `RcvaVerifier::verify_action()` — stateless cascade-revocation check
- `RcvaVerificationStats` — diagnostic counters

**Internal deps:** rcva-types  
**External deps:** sha3 (SHA3-256)  
**Determinism:** All collections use `BTreeMap`/`BTreeSet` exclusively — sorted, deterministic iteration. No `HashMap`, `HashSet`. No threading, no RNG, no I/O, no time. Hash inputs use fixed-order field concatenation with domain-separation tags.

**Known limitation:** Hash algorithm is **SHA3-256**, not SHA-256. See BLK-001.

---

### 2.3 `rcva-liability` — `crates/rcva-liability/src/lib.rs`

**Purpose:** Deterministic fixed-point liability score derivation (Layer 2 of M-DAL). Computes an inherited liability score from parent commitments using integer arithmetic.

**Public surface:**
- `derive_liability(input: &LiabilityInput) -> Result<LiabilityOutput, LiabilityError>`
- `LiabilityInput` — parent commitments + scores + training delta + jurisdiction + risk class
- `LiabilityOutput` — commitment + score (PPM scale, 0–1,000,000)
- `RiskClass` — Low / Medium / High / Critical / Malicious
- `SCORE_SCALE_PPM = 1_000_000`

**Internal deps:** rcva-types  
**External deps:** sha3  
**Determinism:** Integer-only arithmetic (no floats). All inputs deterministically ordered. Score capped at SCORE_SCALE_PPM. Fully deterministic.

**Note:** `delta_factor` computation uses `u16::from_be_bytes([hash[0], hash[1]])` — this is a fixed-point extraction from the training delta hash, not random. Deterministic.

---

### 2.4 `rcva-exec` — `crates/rcva-exec/src/lib.rs`

**Purpose:** Build and verify deterministic execution accountability records (Layer 4 of M-DAL). Takes all pre-computed hashes and a RCVA result, applies decision logic, and produces a tamper-detectable `ExecutionRecord`.

**Public surface:**
- `build_record(input: &ExecutionInput) -> Result<ExecutionRecord, ExecError>`
- `verify_record(record: &ExecutionRecord) -> Result<DecisionCode, ExecError>`
- `ExecutionInput` — 12 fields: payload_hash, node_id, lineage_root, liability_commitment, liability_score_ppm, revocation_snapshot_id, revocation_commitment, execution_context_hash, policy_version, max_allowed_liability_ppm, rcva_result
- `ExecutionRecord` — all input fields + `decision_code` + `record_id` (SHA3-256 over all fields)
- `DecisionCode` — Allow / RejectCascadeRevoked / RejectLiabilityPolicy

**Internal deps:** rcva-types  
**External deps:** sha3  
**Determinism:** Pure functions. No state. Fixed-order field hashing. All inputs are fixed-width types (no variable-length strings). Fully deterministic.

---

### 2.5 `rcva-test` — `crates/rcva-test/`

**Purpose:** Integration tests for the complete M-DAL stack. No library surface.

**Tests:**
- `tests/mdal_stack.rs` — 3 end-to-end scenarios: allow / cascade-revocation / liability-policy-reject
- `tests/rcva_core.rs` — 10 tests: derivation, revocation, determinism, proptest complexity smoke

**Internal deps:** rcva-core, rcva-exec, rcva-liability, rcva-types  
**External deps:** proptest  
**Determinism flags:** proptest uses default seed (reproducible in cargo test); no observable non-determinism.

---

## 3. Verifiability Primitives

### 3.1 Hashing

**Algorithm:** SHA3-256 (Keccak-256)  
**Library:** sha3 v0.10.8 (pinned in Cargo.lock)  
**Location:** `crates/rcva-core/src/hash.rs:1-27`

Three pure hash functions, each with a domain-separation tag prefix:

```
hash_leaf(id)         = SHA3-256("RCVA_LEAF_V1"      ∥ id.bytes)
hash_internal(l, r)   = SHA3-256("RCVA_NODE_V1"      ∥ l ∥ r)
hash_empty_set()      = SHA3-256("RCVA_EMPTY_SET_V1")
```

Additional commitment hashes (same pattern, different tags):
- `compute_snapshot_id` — `crates/rcva-core/src/snapshot.rs:58-65` — tag `"RCVA_SNAPSHOT_ID_V1"`
- `compute_record_id` — `crates/rcva-exec/src/lib.rs:128-143` — tag `"RCVA_EXEC_RECORD_V1"`, 12 fields in fixed order
- `compute_liability_commitment` — `crates/rcva-liability/src/lib.rs:88-106` — tag `"RCVA_LIABILITY_V1"`, 7 fields in fixed order

**Canonical form:** All hashes consume fixed-width inputs only (`[u8; 32]`, `[u8; 2]`, `u32.to_be_bytes()`, `u64.to_be_bytes()`). No variable-length strings. No float inputs (all numeric values are integer). Canonicalization is enforced by type, not convention.

**Test coverage:** Tested via `ancestor_commitment_deterministic_across_runs` and `ordered_merkle_deterministic_and_membership_round_trip`. Partial — no explicit known-vector test against external reference.

**Critical discrepancy:** EXECUTION_BRIEF Rule 6 mandates **SHA-256** as the fixed hash primitive. The codebase uses **SHA3-256**. These are different algorithms. **See BLK-001.**

---

### 3.2 Signing

**None present.** No Ed25519 or other signature algorithm exists anywhere in the codebase. No key loading, no key storage, no signature generation, no signature verification.

This is expected for a TRL 4–5 prototype. Phase 2 Task 2.1 addresses node identity and signing. **See BLK-005.**

---

### 3.3 Receipt Schema

**None present.** No receipt schema, no CBOR encoding, no serialization format beyond Rust's in-memory representation. The `ExecutionRecord` is the closest analogue (a tamper-detectable record of a single decision), but it has no wire encoding, no versioning field, no chain linkage, and no signature.

Phase 1 Task 1.3 builds this from scratch. **See BLK-006.**

---

### 3.4 Receipt Chaining

**None present.** `ExecutionRecord` has no `prev_hash` field. No chain structure.

---

### 3.5 Replay Logic

**None present.** No replay harness, no CLI, no model loading. Phase 1 Task 1.5 builds this. **See BLK-002 for the prerequisite pipeline question.**

---

### 3.6 Append-Only Log

**None present.** No file I/O anywhere in the codebase. Phase 2 Task 2.2 builds this.

---

### 3.7 Summary

The RCVA codebase provides the **attribution and revocation logic layer**: commitment-based ancestry tracking, cascade-revocation proofs, and a tamper-detectable execution record. It does NOT yet have the receipt/chain/signing/replay/log layer that TRL 6 requires. That layer is the Phase 1–2 build target.

What exists is well-architected for Phase 1 integration: `ExecutionRecord` is the natural base for the receipt schema; `OrderedMerkleTree` is the basis for Merkle batch exports; `NodeId` / `NodeRecord` / `RevocationSnapshot` are the identity building blocks for AIP.

---

## 4. Pipeline & Domain Engine Survey

### 4.1 Inference Pipeline

**Status: NOT FOUND. See BLK-002.**

No ML inference pipeline was found in the rcva/ workspace or any adjacent directory. The EXECUTION_BRIEF describes a "deterministic inference pipeline" supporting model formats (PyTorch state_dict, ONNX, TensorRT). This does not exist in the current codebase.

The `rcva-exec` crate accepts a `payload_hash: Commitment` field — this is intended to be a SHA-256/SHA3-256 hash of an inference output, but the inference itself is completely external and undefined. The crate makes no assumption about what produced the payload.

**Impact on phases:**
- Phase 1 Task 1.5 (Replay Harness): requires an actual inference pipeline to replay against. Cannot be built until BLK-002 is resolved.
- Phase 3 Task 3.5 (Reference Workload Integration): requires a workload choice and integration. Blocked by BLK-002.

---

### 4.2 Propagation + Conjunction Engine

**Status: EXISTS at `/Users/richardrich/orbital-trust/` — deferred to Phase 4. DECISION-002.**

A full 12-crate Rust Cargo workspace exists at `/Users/richardrich/orbital-trust/` containing: `ot-core` (TLE parsing, crypto, receipt), `ot-propagator`, `ot-consensus`, `ot-cascade`, `ot-collision-prob`, `ot-avoidance`, and more. The `ot-core/src/receipt.rs` file contains a `PipelineReceipt` structure with hash-chained fields — using SHA-256 (conflicts with DECISION-001 SHA3-256 mandate).

**Impact on this run:** Integration of orbital-trust is out of scope. Task 1.7 is not applicable for this run. The reference workload is PRISM text classification (DECISION-002). Orbital domain documented as Phase 4 deliverable in `evidence/REFERENCE_WORKLOAD.md`.

---

### 4.3 What Exists as "Pipeline"

The `build_record()` + `verify_record()` cycle in `rcva-exec` is effectively a single-step accountability pipeline: given pre-computed hashes from external computation, it produces and verifies a tamper-evident record. This is the correct architecture for wrapping an external inference or propagation engine.

The pipeline integration pattern in Phase 1 is: [external engine] → compute hashes → call `build_record()` → receipt → chain → log.

---

## 5. Initial Threat Surface

### 5.1 Input Entry Points

Currently the system has **no external interface**. It is a pure Rust library. All inputs are function call arguments from within the same process. There are no HTTP endpoints, no CLI, no file reading, no network calls.

After Phase 1–2, entry points will be:
- The inference engine output (bytes → `payload_hash`)
- The signing key file on disk (loaded by `core/identity/` in Phase 2)
- The local append-only log files (written and read by the log layer in Phase 2)
- The transparency log HTTP API (Phase 2 Task 2.4)

### 5.2 Signing Key at Runtime

**Currently: not applicable** — no signing exists.

After Phase 2: the Ed25519 private key will be loaded from a configured filesystem path. Security of that path is the primary protection. An attacker with read access to the process's filesystem can steal the key in software mode (acknowledged residual risk — see EXECUTION_BRIEF Task 3.1 disclosure).

### 5.3 Receipt Log Write Locations

**Currently: none.** No logs written.

After Phase 2: `var/log/receipts/YYYY/MM/DD/` append-only files. The append-only property will be enforced by file handle discipline (`O_APPEND`), not filesystem ACLs. An attacker with host process access can overwrite files if they bypass the process.

### 5.4 Compromised Host Process

**Gains:** All in-memory RCVA state (DAG, witnesses, records). In Phase 2, also the signing key (software mode). Can produce arbitrarily valid-looking `ExecutionRecord`s since no signing exists yet. Cannot produce valid signed receipts without the key (post-Phase 2).

**Does NOT gain:** The ability to retroactively forge commitment chain roots that have already been exported to the transparency log (post-Phase 2), because those are signed by the node identity key and the tree head is append-only server-side.

### 5.5 Compromised Downstream Verifier

**Gains:** Ability to produce false verification outcomes (return `Valid` when `CascadeRevoked`). Does NOT gain the ability to forge the commitments themselves — SHA3-256 preimage resistance holds.

### 5.6 Summary

The current attack surface is minimal because the system has no external interface. The risk expands significantly in Phase 2 when signing keys, file I/O, and the HTTP transparency log are introduced. The threat model document (Phase 3 Task 3.1) will address all post-integration boundaries.
