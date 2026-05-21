# DECISION_LOG.md
## Brief Amendments and Human Approvals

All amendments to EXECUTION_BRIEF.md, task files, or acceptance criteria require an entry here.
An agent must not modify any rule or acceptance criterion without a corresponding DECISION-N entry
approved by the human. This file is the authoritative audit trail.

---

## DECISION-001 — SHA3-256 replaces SHA-256 as system-wide hash algorithm

**Date:** 2026-05-01  
**Resolves:** BLK-001  
**Approved by:** Human (repository owner)

**Decision:** SHA3-256 (FIPS 202, Keccak-256, 32-byte output) is the system-wide hash algorithm
for all receipt fields, Merkle tree nodes, commitment derivations, and chain links.
SHA-256 (SHA-2 family) is not used anywhere in this system.

**Files amended:**
- `EXECUTION_BRIEF.md` Rule 6 — "SHA-256" replaced with "SHA3-256 (FIPS 202)"
- `tasks/phase_1_hardening.md` Task 1.3 schema field comments — all "SHA-256" replaced with "SHA3-256"
- `tasks/phase_1_hardening.md` Task 1.4 chain validator check #2 — "SHA-256" replaced with "SHA3-256"
- `tasks/phase_2_identity_and_log.md` Task 2.3 Merkle tree — "SHA-256" replaced with "SHA3-256 (FIPS 202)"
- `acceptance/phase_1.md` — all "SHA-256" replaced with "SHA3-256"

**Rationale:**
The existing RCVA codebase (all five crates) uses SHA3-256 throughout, including Merkle tree
construction (`hash.rs`), commitment derivation, execution record IDs, and snapshot IDs.
Migrating to SHA-256 would: (1) invalidate all existing test vectors, (2) introduce a schema-v2
migration before v1 is frozen, and (3) provide no security improvement (SHA3-256 is FIPS 202
approved and cryptographically at least as strong as SHA-256, using a sponge construction
rather than Merkle-Damgård). The brief's SHA-256 mandate was a default for greenfield systems
and does not apply to an existing codebase with working test evidence.

**Constraint introduced:** The orbital-trust codebase (`/Users/richardrich/orbital-trust/`)
uses SHA-256 in `ot-core/src/receipt.rs`. Any future integration of orbital-trust receipts
into this system's chain must include a hash-algorithm migration or boundary adapter.
This is a Phase 4 concern; not in scope for this run.

---

## DECISION-002 — Reference workload is PRISM heuristic mode (text classification)

**Date:** 2026-05-01  
**Resolves:** BLK-002 and BLK-003  
**Approved by:** Human (to be confirmed — recorded here pending explicit approval message)

**Decision:** The TRL 6 reference workload is the PRISM heuristic-mode text classifier
located at `kairon/services/prism/app/detector.py` (~313 LOC of pure Python math).
This is real, production-ready AI content detection code — not a stub.

**Rationale:**
- PRISM heuristic mode is fully deterministic today: pure `math`, `re`, `Counter`, `hashlib`.
  No RNG, no GPU, no model files, no sklearn non-determinism.
- 313 LOC is tractable for Phase 1 hardening and wrapping.
- The reference workload demonstrates the substrate is model-agnostic (it can wrap any
  deterministic function) in a realistic AI-decision context.
- The ML path (Phase-12 ONNX + sklearn SVD) is deferred to Phase 4.
  Known non-determinism source in ML path: `TruncatedSVD(random_state=None)` in `features.py`.
  Treatment: add `random_state=0`. Deferred — not blocking Phase 1–3.

**Scope of workload integration (Phase 3 Task 3.5):**
Wrap `detector.py`'s `detect(text: str) -> DetectionResult` function with the receipt machinery.
Input canonicalisation: UTF-8 encode + SHA3-256 → `input_hash`.
Model artefact: the `detector.py` source file itself (SHA3-256 of the file bytes) → `model_hash`.
Output canonicalisation: JSON-encode `{ai_score, cape_score, eacd_score, mpcv_score}` with
sorted keys, then SHA3-256 → `output_hash`.

**Orbital-trust / space domain (BLK-003 resolution):**
`/Users/richardrich/orbital-trust/` exists and contains a full 12-crate Rust orbital propagation
and conjunction-detection workspace. It is substantial, uses SHA-256 (conflicting with DECISION-001),
and integrating it is out of scope for this run. Documented as Phase 4 deliverable in
`evidence/REFERENCE_WORKLOAD.md` (to be written in Phase 3). No orbital-trust code is
modified or incorporated in this run.
