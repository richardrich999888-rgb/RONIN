# BLOCKERS.md
## Phase 0 — Blockers Requiring Human Resolution

**Created:** 2026-05-01  
**Status:** Open — awaiting human response before Phase 1 can proceed on affected tasks

---

## BLK-001 — Hash Algorithm Mismatch: SHA3-256 vs SHA-256

**Severity: HIGH — affects Phase 1 Task 1.3 design**

**Observation:** The EXECUTION_BRIEF Rule 6 states:
> "SHA-256 (hashing) [...] Do not introduce other primitives."

The RCVA codebase uses **SHA3-256** (Keccak-256) throughout — in the Merkle tree, commitment derivations, snapshot IDs, execution record IDs, and liability commitments. This is a different algorithm from SHA-256.

**Decision required:**

Option A — *Segregate*: Keep SHA3-256 for internal RCVA commitment operations (Merkle roots, record IDs). Use SHA-256 for the new receipt chain fields (`prev_hash`, `input_hash`, `model_hash`, `output_hash`, `runtime_hash`). The two systems use different algorithms for different purposes, explicitly documented.

Option B — *Migrate*: Migrate the RCVA core to SHA-256. This is a breaking change to all commitment values and requires re-running all tests with new known vectors.

Option C — *Clarify brief*: If the EXECUTION_BRIEF's SHA-256 mandate was intended to cover only the receipt system (not the pre-existing RCVA commitment layer), confirm that SHA3-256 is acceptable for RCVA internals.

**Recommended resolution:** Option A, with explicit documentation that RCVA uses SHA3-256 and the receipt chain uses SHA-256. This preserves existing test vectors and avoids a risky migration. But human must approve before Phase 1 Task 1.3 proceeds.

---

## BLK-002 — No Inference Pipeline Found

**Severity: HIGH — blocks Phase 1 Task 1.5 and Phase 3 Task 3.5**

**Observation:** The EXECUTION_BRIEF describes a "deterministic inference pipeline" supporting model formats (PyTorch state_dict, ONNX, TensorRT). No such pipeline exists in `rcva/` or any visible adjacent directory.

The `rcva-exec` crate accepts a `payload_hash: Commitment` field, which is designed to receive the hash of an inference output — but the inference system itself is completely absent.

**Impact:**
- Phase 1 Task 1.5 (Replay Harness): requires an actual inference pipeline to re-execute against
- Phase 3 Task 3.5 (Reference Workload Integration): requires a workload choice and integration

**Questions for human:**
1. Does the inference pipeline exist elsewhere (different repo, directory, or branch)?
2. If not, should Phase 1 Task 1.5 build a *stub* reference workload (e.g., a deterministic Rust function as a stand-in)?
3. Is the iDEX submission's PRISM/CCVL text-classification pipeline (from the KAIRON/kairon/services/ directory) the intended workload?

---

## BLK-003 — No Propagation + Conjunction Engine Found

**Severity: MEDIUM — blocks Phase 1 Task 1.7 and Phase 3 Task 3.5 (if SSA workload chosen)**

**Observation:** The EXECUTION_BRIEF references a "propagation + conjunction engine (space situational awareness, per submission §5.2)." This does not exist in `rcva/`. No TLE parsing, no orbital propagation, no conjunction-risk computation was found.

**Impact:**
- Phase 1 Task 1.7 (Bring Conjunction Engine Inside Receipt Boundary): flagged `RECEIPT_GAP` — the engine is not present to wrap
- Phase 3 Task 3.5: if the SSA workload is chosen, this engine is the reference workload

**Questions for human:**
1. Does the conjunction engine exist elsewhere (orbital-trust crates? other directory)?
2. If not, should Phase 3 Task 3.5 default to the image classifier or text classifier workload instead?
3. Is this engine planned as future work, or was it part of the original iDEX submission code?

> Note: A directory at `/Users/richardrich/orbital-trust/` was found in the environment context. This may contain the orbital propagation engine. Surveying it is outside Phase 0 scope (Phase 0 is confined to rcva/) but it is likely relevant.

---

## BLK-004 — No Independent Git Repository for RCVA

**Severity: LOW — workflow issue, does not block code changes**

**Observation:** `rcva/` is a subdirectory of the KAIRON monorepo (`/Users/richardrich/Desktop/KAIRON`). It has no independent `.git`. The DRIVER_NOTES recommend `git checkout -b trl6-readiness` — this would branch the entire KAIRON monorepo, not just the RCVA workspace.

**Options:**
A — Create a branch at the KAIRON monorepo level scoped to the `rcva/` path. All commits to `rcva/` during this programme go on that branch.
B — Initialize a new git repo at `rcva/` root (`git init`), import current state as the baseline commit, and work independently.

**Recommended:** Option A is lower overhead. All work is already happening in `rcva/` subdirectory; the branch just needs to be named explicitly.

---

## BLK-005 — No Ed25519 Signing Infrastructure

**Severity: LOW — expected gap; Phase 2 Task 2.1 addresses this**

**Observation:** No Ed25519 key generation, loading, signing, or verification code exists. This is expected at TRL 4–5.

**No action required** before Phase 1. Flagged here for completeness. Phase 2 Task 2.1 builds this.

---

## BLK-006 — No CBOR Encoding, Receipt Schema, or Chain

**Severity: LOW — expected gap; Phase 1 Tasks 1.3–1.4 address this**

**Observation:** No CBOR, no receipt schema, no chain structure, no replay harness. This is expected.

**No action required** before Phase 1. Phase 1 Tasks 1.3–1.5 build these.

---

## Resolution Status

| Blocker | Severity | Blocking Phase | Status |
|---|---|---|---|
| BLK-001 SHA3 vs SHA-256 | HIGH | Phase 1 Task 1.3 | **CLOSED** — SHA3-256 approved system-wide. DECISION-001. |
| BLK-002 No inference pipeline | HIGH | Phase 1 Task 1.5, Phase 3 Task 3.5 | **CLOSED** — PRISM heuristic mode is the reference workload. DECISION-002. |
| BLK-003 No conjunction engine | MEDIUM | Phase 1 Task 1.7, Phase 3 Task 3.5 | **CLOSED** — orbital-trust exists but deferred to Phase 4. DECISION-002. |
| BLK-004 No independent git repo | LOW | Workflow | **ACCEPTED** — working in rcva/ subdirectory of KAIRON monorepo; all changes traceable. |
| BLK-005 No signing | LOW | Phase 2 Task 2.1 | Not blocking Phase 1 — expected gap. |
| BLK-006 No CBOR/receipt/chain | LOW | Phase 1 Tasks 1.3–1.5 | Not blocking other Phase 1 tasks — expected gap. |

**All HIGH and MEDIUM blockers closed. Phase 1 is unblocked.**
