# acceptance/phase_1.md
## Phase 1 Acceptance Criteria — Machine-Checkable

Each criterion is binary: pass or fail. No subjective judgement.

---

### Task 1.1 — Eliminate Non-Determinism (Eliminable Class)

```bash
# Run the same input twice on the same host, same process group.
# Outputs must be byte-identical.
make test-determinism-eliminable
```

PASS if:
- Every test in `tests/determinism/` passes.
- Two consecutive runs of the reference workload on the same host produce byte-identical output bundles (verified by SHA3-256).
- `evidence/DETERMINISM_AUDIT.md` shows every Eliminable item with status `RESOLVED` and a commit SHA.

FAIL if:
- Any non-determinism source listed as Eliminable in the audit remains observable.
- Tests pass but the regression test for the fix is missing.

---

### Task 1.2 — Constrain Non-Determinism (Constrainable Class)

PASS if:
- `runtime/reference/` exists and contains: pinned dependency manifest, env var spec, thread/CPU pinning config, GPU mode config.
- Replay invoked with a runtime hash that does not match the reference runtime hash refuses to proceed and exits non-zero with a clear error message.
- `evidence/REFERENCE_RUNTIME.md` documents the runtime in sufficient detail for independent reconstruction.

FAIL if:
- Replay produces output when run on a non-reference runtime (must refuse, not best-effort).

---

### Task 1.3 — Receipt Schema v1

PASS if:
- `tests/schema/test_canonical_encoding.py` passes including known-vector encoding tests.
- Encoding is deterministic CBOR per RFC 8949 §4.2: round-trip stability holds (encode → decode → encode produces identical bytes).
- The schema implementation rejects (a) non-canonical input on decode-with-strict mode, (b) floats in the receipt body, (c) extra fields not in the schema.
- A frozen schema document exists at `docs/receipt_schema_v1.md` and is referenced from `core/receipt/`.

FAIL if:
- Any field present at runtime is not in the documented schema.
- Encoding is non-deterministic for any valid input.
- Floats are accepted in the receipt body.

---

### Task 1.4 — Receipt Chain Validator

PASS if:
- All chain validator tests in `tests/chain/` pass:
  - Valid chain accepted.
  - Single-byte tamper rejected.
  - Removed receipt rejected.
  - Reordered receipt rejected.
  - Re-signed receipt with different key rejected.
  - Genesis receipt with non-zero `prev_hash` rejected.
  - Backwards `monotonic_ns` rejected.

FAIL if:
- Any tamper-detection test does not detect the tamper.
- Validator accepts a chain it should reject.

---

### Task 1.5 — Replay Harness

PASS if:
- `replay <receipt> <input> <model>` on a fresh receipt produces `{"result": "ok"}`.
- Replay on tampered input produces `{"result": "mismatch", "reason": "input_hash"}`.
- Replay on a runtime whose hash does not match the receipt's `runtime_hash` produces `{"result": "refused", "reason": "runtime_mismatch"}`.
- Exit codes: 0 for `ok`, non-zero for `mismatch` or `refused` (distinguishable codes).

FAIL if:
- Replay attempts inference on a non-matching runtime.
- Replay returns success for a tampered input.
- Output schema deviates from `{result, reason}`.

---

### Task 1.6 — Reproducible Reference Runtime Image

PASS if:
- Two builds of the reference runtime image (different host or different timestamp with `SOURCE_DATE_EPOCH` controlled) produce byte-identical artefacts (SHA3-256 match).
- `evidence/REPRODUCIBILITY_PROOF.md` shows both build hashes and the commands used.
- Build instructions are in the repo (`Dockerfile` / `flake.nix` / equivalent) and reference only pinned inputs.

FAIL if:
- Two builds produce different hashes.
- Build pulls any unpinned input.

---

### Task 1.7 — Conjunction Engine Inside Receipt Boundary

PASS if:
- Each propagation+conjunction operation that produces an operationally significant output emits a receipt.
- Determinism audit re-run on the engine shows no Eliminable items remaining.
- Replay of an engine receipt reproduces the output bytewise on the reference runtime.

FAIL if:
- Engine still emits operationally significant outputs without corresponding receipts.
- Engine output is non-deterministic on the reference runtime.

---

### Phase 1 Overall PASS Gate

All Task 1.1–1.7 PASS.
`evidence/PHASE_1_COMPLETE.md` exists and ends with the required closing line.
A clean checkout + `make build && make test` produces all green on a fresh machine matching the reference runtime spec.
