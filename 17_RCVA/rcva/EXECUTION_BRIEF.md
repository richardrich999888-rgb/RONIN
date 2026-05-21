# EXECUTION_BRIEF.md
## Verifiable AI Decision Infrastructure — Path to TRL 6 Readiness

> **Read this file completely before taking any action.**
> **Do not skip to tasks.**

---

## 0. Mission

Take the existing prototype (TRL 4–5) of the Verifiable AI Decision Infrastructure to a state where a TRL 6 demonstration can be performed by an external evaluator on a relevant-environment workload.

You are **not** building features. You are **enforcing invariants** and producing the substrate for a verifiable demonstration.

The substrate is complete when an external evaluator can, without the original developers in the room:

1. Build the reference runtime image from source, reproducibly.
2. Execute the reference workload on the deployed runtime.
3. Generate a receipt chain.
4. Replay any receipt on the reference runtime and obtain a bitwise-identical output.
5. Verify the receipt chain's signature and tamper-evidence properties.
6. Detect any deliberate tampering injected by the evaluator.

If any of those six steps requires the original developer to assist, the substrate is not ready.

---

## 1. Operating Rules (Non-Negotiable)

**Rule 1 — Discovery before action.**
You will execute Phase 0 (Discovery) before touching any code. You will produce a discovery report and stop. The human will review and approve before you proceed.

**Rule 2 — No new abstractions until existing ones are mapped.**
The repository contains a working deterministic pipeline, a receipt system, and a propagation + conjunction engine. You will identify and document each before proposing changes. Duplicating crypto, hashing, or pipeline primitives is a hard failure.

**Rule 3 — One task at a time.**
Tasks are numbered. Each has acceptance criteria. You will not advance to task N+1 until task N's acceptance criteria are met *and verified by the test harness*.

**Rule 4 — Determinism is a contract, not a goal.**
Any change that breaks bitwise determinism on the reference runtime is a regression and must be reverted. Any change that introduces a new source of non-determinism (threading, RNG, unordered collections, time-dependent behaviour, hash-randomised iteration) must be flagged in the discovery report and addressed explicitly.

**Rule 5 — No invented APIs.**
If an external library, system call, or hardware capability is needed, verify it exists in the target environment (Jetson Orin / x86 audit station) before relying on it. Do not assume.

**Rule 6 — Cryptographic primitives are fixed.**
SHA3-256 (FIPS 202) for all hashing. Ed25519 (RFC 8032) for signatures. RFC 8949 §4.2 deterministic CBOR (canonical serialisation). Merkle tree for append-only log inclusion proofs (SHA3-256 with RFC 6962-style domain-separation prefixes: `0x00` for leaves, `0x01` for internal nodes). **Do not introduce other primitives.** No ZK, no zkML, no novel hash constructions, no homebrew signature schemes. (Amended by DECISION-001 — see `evidence/DECISION_LOG.md`.)

**Rule 7 — Stop points are mandatory.**
After Phase 0 (Discovery) and after each Phase (1, 2, 3), you stop and produce a phase report. The human reviews before you proceed.

**Rule 8 — Evidence is a deliverable.**
Every task produces both code and evidence (test logs, benchmark output, threat model entries, reproducibility proofs). Evidence files go in `evidence/`. Code without evidence is incomplete.

**Rule 9 — Threat model is live.**
The threat model is a living document maintained at `evidence/THREAT_MODEL.md`. Every change that affects the trust boundary updates the threat model in the same commit.

**Rule 10 — When uncertain, stop and ask.**
If a task's acceptance criterion is ambiguous given the actual code, stop and write a clarification request to `BLOCKERS.md`. Do not guess.

---

## 2. What "TRL 6 Readiness" Means Here (Explicit Scope)

**In scope:**

- Hardening of deterministic pipeline (input canonicalisation, runtime pinning, FP determinism, threading discipline).
- Receipt schema v1 frozen and canonically serialised (deterministic CBOR).
- Receipt chain validator.
- HSM/TPM-backed node identity (with software fallback for development).
- Append-only local log + Merkle root export.
- Coalition-side transparency log service (single-tenant prototype).
- Inclusion-proof verifier CLI.
- Operator binding (signed acknowledgement of human-on-the-loop decisions).
- Hardware attestation **evaluation report** (not necessarily integration; platform-dependent).
- Reproducible build pipeline for reference runtime images.
- Reference workload integration (one of: image classifier, anomaly detector, text classifier — pick during Phase 0).
- Threat model document.
- Red-team test harness (the engagement is external; the harness is yours).
- Demonstration script runnable by external evaluator.

**Out of scope:**

- Operational pilot with a real user unit (Phase 4 of iDEX roadmap; requires a partner).
- Cross-hardware bitwise determinism (explicitly disclaimed in submission).
- Production-grade fleet management (out of TRL 6 scope).
- Any cryptographic primitive beyond the fixed set in Rule 6.
- New ML models. Existing models are the unit of work; verifiability wraps them.

---

## 3. Phase Structure

```
Phase 0 — Discovery                   STOP → human review
   ↓
Phase 1 — Hardening                   STOP → human review
   ↓
Phase 2 — Identity & Append-Only Log  STOP → human review
   ↓
Phase 3 — Evidence Readiness          STOP → demonstration rehearsal
```

Each phase has tasks. Tasks are in `tasks/`. Acceptance criteria for each task are in `acceptance/`.

---

## 4. Phase 0 — Discovery (MANDATORY FIRST STEP)

Before touching code, you produce `evidence/DISCOVERY_REPORT.md` answering every question below. If a question cannot be answered from the codebase, mark it `UNKNOWN` and add it to `BLOCKERS.md` for human resolution.

### 4.1 Repository Survey

- Top-level structure (`tree -L 3`, with `.git`, `node_modules`, `__pycache__`, `.venv` excluded).
- Build system in use (Makefile, pyproject, package.json, Bazel, etc.).
- Dependency manifests and pinned versions.
- Test framework in use, current test count, current pass rate.
- Languages and approximate LOC per language.
- Existing CI/CD configuration if present.

### 4.2 Module Inventory

For each top-level module, produce a one-paragraph summary covering:
- Purpose.
- Public surface (exported functions, classes, CLI entry points).
- Dependencies (internal and external).
- Determinism characteristics observed (seeded RNG? threaded? uses sets/dicts in iteration?).

### 4.3 Existing Verifiability Primitives

Locate and document, with file paths and line ranges:
- Hashing functions used. Algorithm, library, canonicalisation strategy.
- Signature functions used. Algorithm, key management.
- Receipt schema. Field list. Serialisation format. Canonical ordering rules if any.
- Receipt chaining mechanism.
- Replay logic. Entry point, scope, current limitations.
- Any existing append-only log or transparency log scaffolding.

### 4.4 Pipeline + Domain Engine Survey

- The deterministic inference pipeline: entry point, supported model formats, runtime backends.
- The propagation + conjunction engine (space situational awareness, per submission §5.2): entry point, inputs, outputs, integration with the receipt system.
- Identify whether the engine is currently a receipt-emitting pipeline stage or sits outside the receipt boundary.

### 4.5 Determinism Audit

Run a determinism audit on the existing pipeline:
- Execute the same input twice on the same hardware. Diff outputs bytewise.
- Identify any source of non-determinism. Categorise as:
  - **Eliminable** (seed it, sort it, pin it).
  - **Constrainable** (run on reference runtime only).
  - **Architectural** (requires redesign — must be flagged immediately).

Produce `evidence/DETERMINISM_AUDIT.md`.

### 4.6 Threat Surface

Initial threat enumeration. Not the full threat model yet — that comes in Phase 1. Just a first pass:
- Where does input enter the system?
- Where is the signing key stored today? Who can read it?
- Where can logs be written? Can they be modified post-hoc?
- What does a compromised node operator gain?

### 4.7 Phase 0 Stop Point

Produce:
- `evidence/DISCOVERY_REPORT.md` (covers 4.1–4.6).
- `evidence/DETERMINISM_AUDIT.md`.
- `BLOCKERS.md` if any.
- `evidence/PHASE_0_COMPLETE.md` — a one-page summary with the explicit line:

  > "Discovery complete. Phase 1 task list ready for human review. Awaiting approval to proceed."

**Stop. Do not proceed to Phase 1 until the human approves.**

---

## 5. Phases 1–3

Detailed task lists for Phases 1, 2, and 3 are in `tasks/`. Acceptance criteria are in `acceptance/`. You read those after Phase 0 approval.

Summary only:

**Phase 1 — Hardening.** Eliminate non-determinism. Freeze receipt schema v1 with deterministic CBOR. Build receipt chain validator with tamper-detection tests. Establish reproducible reference runtime image. See `tasks/phase_1_*.md`.

**Phase 2 — Identity & Append-Only Log.** Node identity with TPM/HSM (and dev-mode software key). Local append-only log. Merkle root export. Transparency log service prototype. Inclusion-proof verifier CLI. See `tasks/phase_2_*.md`.

**Phase 3 — Evidence Readiness.** Operator binding. Attestation evaluation report. Threat model document. Red-team test harness. Demonstration script. Reference workload integration. See `tasks/phase_3_*.md`.

---

## 6. File Layout (What You Produce)

```
<repo-root>/
├── EXECUTION_BRIEF.md           (this file — read-only)
├── BLOCKERS.md                  (you create when stuck)
├── tasks/                       (read-only, instruction set)
│   ├── phase_1_*.md
│   ├── phase_2_*.md
│   └── phase_3_*.md
├── acceptance/                  (read-only, machine-checkable specs)
│   ├── phase_1_*.md
│   ├── phase_2_*.md
│   └── phase_3_*.md
├── evidence/                    (you write — phase reports, audits, threat model)
│   ├── DISCOVERY_REPORT.md
│   ├── DETERMINISM_AUDIT.md
│   ├── THREAT_MODEL.md
│   ├── PHASE_0_COMPLETE.md
│   ├── PHASE_1_COMPLETE.md
│   ├── PHASE_2_COMPLETE.md
│   ├── PHASE_3_COMPLETE.md
│   ├── REPRODUCIBILITY_PROOF.md
│   └── DEMONSTRATION_RUNBOOK.md
└── scripts/
    ├── determinism_check.sh     (you write in Phase 1)
    ├── receipt_chain_verify.sh  (you write in Phase 1)
    ├── replay_check.sh          (you write in Phase 1)
    └── demo.sh                  (you write in Phase 3)
```

---

## 7. Acceptance Discipline

For every task:

1. Read the task file (`tasks/<task>.md`).
2. Read the acceptance file (`acceptance/<task>.md`).
3. Implement.
4. Run the acceptance check. It must pass without manual intervention.
5. Append a short entry to `evidence/PHASE_<N>_LOG.md`: task ID, files touched, test results, any deviations.
6. Move to the next task.

A task that "compiles and looks right" but does not pass its acceptance check is **not done**. Do not advance.

---

## 8. Anti-Patterns That End the Run

If you do any of these, the run is invalid and you must stop and report:

- Introducing a new cryptographic primitive outside the fixed set.
- Modifying the receipt schema after Phase 1 freezes it (without an explicit human-approved schema migration).
- Replacing the existing pipeline rather than wrapping it.
- Adding a dependency that is not pin-locked and license-checked.
- Writing tests that are not deterministic.
- Generating large amounts of new code in modules you have not surveyed in Phase 0.
- Skipping the threat model update on a trust-boundary change.
- Advancing past a stop point without an explicit human approval comment.

---

## 9. Communication With the Human

After each phase stop point, you produce a phase report. The phase report contains:

- What was done (task by task, file by file).
- Test results (pass/fail counts, key benchmark numbers).
- Deviations from the task spec, with rationale.
- Blockers encountered and how they were resolved.
- Risks identified.
- Explicit recommendation: proceed / hold / abort.

You do not proceed past a stop point on your own initiative. Ever.

---

## 10. Definition of Done (TRL 6 Readiness Substrate)

The run is complete when all of the following are true:

- All Phase 1, 2, 3 tasks have passed acceptance.
- `evidence/DEMONSTRATION_RUNBOOK.md` exists and has been executed end-to-end on a clean checkout by a person who did not write the code, with a successful outcome.
- `evidence/THREAT_MODEL.md` covers all trust boundaries the demonstration relies on.
- `evidence/REPRODUCIBILITY_PROOF.md` documents two independent reproducible builds of the reference runtime image producing identical hashes.
- The `scripts/demo.sh` script runs to completion, generates a receipt chain, replays it, verifies it, and detects an injected tamper — without any developer intervention.
- A red-team test harness exists in `tests/red_team/` and exercises at least: input swap, model swap, runtime swap, log truncation, log reordering, signature forgery attempt with stolen key (showing what is and is not detected).

That state — and only that state — is what we call TRL 6 readiness.

---

## 11. Begin

Your first action is to read `tasks/phase_0_discovery.md` and execute Phase 0.

You will produce **no code changes** in Phase 0. Only `evidence/` files.

Begin.
