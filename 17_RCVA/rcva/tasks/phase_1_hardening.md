# tasks/phase_1_hardening.md
## Phase 1 — Hardening

**Precondition:** Phase 0 approved by human.
**Mode:** Code changes permitted within the constraints below.
**Forbidden:** Schema changes after Task 1.3 freeze without explicit human approval. New cryptographic primitives. Replacing the existing pipeline.

---

### Task 1.1 — Eliminate Non-Determinism (Eliminable Class)

```
Acceptance: acceptance/phase_1_task_1.md
```

For every entry in `evidence/DETERMINISM_AUDIT.md` categorised as **Eliminable**, apply the proposed treatment.

Required treatments include but are not limited to:

- Replace `dict`/`set` iteration in any path that affects hashing, serialisation, or output ordering with sorted iteration.
- Seed every RNG used in the pipeline. Document the seed source in `evidence/SEEDS.md`.
- For PyTorch: set `torch.use_deterministic_algorithms(True)`, `torch.backends.cudnn.deterministic = True`, `torch.backends.cudnn.benchmark = False`. Set `CUBLAS_WORKSPACE_CONFIG=:4096:8` in the runtime environment. Document the exact env vars in `evidence/RUNTIME_ENV.md`.
- For ONNX Runtime: set `enable_cpu_mem_arena = False` if observed to introduce variation; pin execution provider; force single-thread execution where determinism requires it.
- Pin all numerical libraries to exact versions. No version ranges. No `>=`. Document in `evidence/PINNED_VERSIONS.md`.

For each fix:
- Add a regression test that fails on the pre-fix code and passes on the post-fix code.
- Tests live in `tests/determinism/`.

**Do not** address Constrainable or Architectural items in this task — they are handled in 1.2.

---

### Task 1.2 — Constrain Non-Determinism (Constrainable Class)

```
Acceptance: acceptance/phase_1_task_2.md
```

For every Constrainable entry: confine the source to the reference runtime by configuration.

Concretely:

- Build a `runtime/reference/` directory containing the exact configuration that is allowed for replay determinism.
- This includes: pinned library versions, environment variables, CPU pinning rules, thread counts, GPU mode (if any), kernel selection flags.
- Replay enforces this configuration. If replay is invoked outside the reference runtime, it must refuse with a clear error, **not** produce best-effort output.
- Document the reference runtime in `evidence/REFERENCE_RUNTIME.md` with sufficient detail that a stranger can reconstruct it.

Architectural items: **stop and write a design note**, not a fix. The design note goes in `evidence/ARCHITECTURAL_DETERMINISM_ISSUES.md` with proposed treatments and rough effort estimates. The human decides whether to address them in Phase 1, defer to Phase 2, or descope.

---

### Task 1.3 — Freeze Receipt Schema v1

```
Acceptance: acceptance/phase_1_task_3.md
```

Define and freeze the receipt schema. Use deterministic CBOR (RFC 8949 §4.2) as the canonical serialisation. Not JSON.

Schema:

```
Receipt v1 :=
  schema_version : uint                      # always 1
  receipt_id     : bytes (16, random)        # ephemeral identifier; not security-critical
  prev_hash      : bytes (32)                # SHA3-256 of preceding canonical receipt body, or 32 zero bytes for genesis
  input_hash     : bytes (32)                # SHA3-256 over canonical input bundle
  model_hash     : bytes (32)                # SHA3-256 over model artefact
  runtime_hash   : bytes (32)                # SHA3-256 over runtime descriptor (binary digest + config)
  output_hash    : bytes (32)                # SHA3-256 over canonical output bundle
  timestamp_ns   : uint                      # wall-clock nanoseconds since epoch
  monotonic_ns   : uint                      # monotonic clock nanoseconds
  signer_id      : bytes (32)                # Ed25519 public key (raw, 32 bytes)
  signature      : bytes (64)                # Ed25519 signature over canonical receipt body excluding signature field
```

Canonicalisation rules (must be in code, must have tests):

- Map keys sorted lexicographically (CBOR deterministic encoding default).
- All integers minimally encoded.
- All byte strings tagged correctly.
- Floats forbidden in the receipt body. If a numerical output is part of the receipt, it is hashed as bytes upstream and the hash is stored, not the float.
- Tests: `tests/schema/test_canonical_encoding.py` covers known-vector encoding, round-trip stability, and rejection of non-canonical inputs.

Implementation lives in `core/receipt/` with hexagonal boundaries: pure functions for encoding/decoding/hashing/verification; no I/O.

After this task lands and the human approves, **the schema is frozen**. Any change requires explicit human approval and a migration plan.

---

### Task 1.4 — Receipt Chain Validator

```
Acceptance: acceptance/phase_1_task_4.md
```

Build a pure validator for receipt chains:

- Input: a sequence of canonically-encoded receipts.
- Output: pass/fail + a structured report of any violations.

Checks:

1. Genesis receipt has `prev_hash` of all zeros.
2. Each subsequent receipt's `prev_hash` equals SHA3-256 of the previous receipt's canonical body.
3. Every signature verifies against the embedded `signer_id`.
4. `monotonic_ns` is strictly non-decreasing across the chain.
5. `schema_version` is exactly 1 for every receipt.

Tamper-detection tests required (all must fail validation, by category):
- Single byte flipped in a receipt body.
- Receipt removed from the middle.
- Receipt reordered.
- Receipt re-signed with a different key.
- Genesis receipt with non-zero `prev_hash`.
- `monotonic_ns` going backwards.

Tests live in `tests/chain/`.

---

### Task 1.5 — Replay Harness

```
Acceptance: acceptance/phase_1_task_5.md
```

Given a receipt + the reference runtime + the recorded input + the model artefact, the harness:

1. Confirms the runtime hash matches the reference runtime's hash. Refuses to proceed otherwise.
2. Confirms the input bytes hash to `input_hash`.
3. Confirms the model artefact hashes to `model_hash`.
4. Re-executes inference.
5. Hashes the output. Confirms it matches `output_hash`.

Replay is a CLI: `replay <receipt-file> <input-bundle> <model-artefact>`.

Output is structured: a single JSON line with `result: ok|mismatch|refused`, plus a reason field. Mismatch must include which hash diverged.

Tests:
- Happy path: replay of freshly-generated receipt succeeds.
- Mismatch: tampered input produces `mismatch` with reason `input_hash`.
- Refusal: wrong runtime hash produces `refused` with reason `runtime_mismatch`.

---

### Task 1.6 — Reproducible Reference Runtime Image

```
Acceptance: acceptance/phase_1_task_6.md
```

Build a reproducible image of the reference runtime. Two independent builds on different hosts (or different timestamps with `SOURCE_DATE_EPOCH` controlled) must produce identical image hashes.

Approach (pick one based on Phase 0 findings; document choice and rationale):
- Container image with reproducible base (`debian:stable-<digest>` style), pinned apt versions, `--no-install-recommends`, sorted package install, `SOURCE_DATE_EPOCH` set.
- Nix flake with locked inputs.
- Bazel with hermetic toolchain.

Two reproducibility runs must be performed. Their digests must match. Document in `evidence/REPRODUCIBILITY_PROOF.md`.

If reproducibility cannot be achieved within reasonable effort, **stop** and produce a design note. Do not fake it.

---

### Task 1.7 — Bring Conjunction Engine Inside the Receipt Boundary

```
Acceptance: acceptance/phase_1_task_7.md
```

If Phase 0 flagged `RECEIPT_GAP` for the propagation + conjunction engine, address it here.

Each propagation+conjunction operation that produces an operationally significant output (a risk score, a recommendation) emits a receipt with:
- `input_hash`: hash of the canonical TLE/ephemeris/sensor-track bundle for that operation.
- `model_hash`: hash of the propagator + conjunction-detector code/config artefact (for traditional numerical engines, treat the code+config bundle as the "model").
- `runtime_hash`: same scheme as inference receipts.
- `output_hash`: hash of the canonical output (risk score + identified conjunction events).

Determinism requirements apply identically. Numerical reductions in the propagator that are order-sensitive must be made deterministic (fixed-order summation tree, or serial reduction if performance permits).

If this work is larger than expected and threatens the Phase 1 timeline, write `evidence/SCOPE_NOTE_TASK_1_7.md` and request human guidance.

---

### Phase 1 Stop Point

```
Deliverable: evidence/PHASE_1_COMPLETE.md
```

Required content:

- Task-by-task summary with acceptance status.
- Updated `evidence/DETERMINISM_AUDIT.md` showing all Eliminable items resolved and all Constrainable items confined.
- Reproducibility proof attached.
- Threat model first draft at `evidence/THREAT_MODEL.md` (full document — Phase 1 has hardened the trust assumptions, the model now reflects the post-Phase-1 state).
- Recommendation: proceed to Phase 2 / hold / abort.
- Closing line:

  > "Phase 1 complete. Awaiting human approval to proceed to Phase 2."

**Stop. Do not read Phase 2 tasks. Wait.**
