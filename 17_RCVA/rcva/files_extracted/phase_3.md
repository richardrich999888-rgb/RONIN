# acceptance/phase_3.md
## Phase 3 Acceptance Criteria — Machine-Checkable

---

### Task 3.1 — Threat Model

PASS if:
- `evidence/THREAT_MODEL.md` covers all four required sections: assets, trust boundaries, adversary roles, capability matrix + mitigations.
- The three explicit honest disclosures (software-mode key extraction, no cross-hardware determinism, no hardware attestation in this build) are present verbatim.
- Every "can forge" or "can silently substitute" entry has a mitigation row, even if the mitigation is "operational controls during this phase".

FAIL if:
- Any trust boundary is undocumented.
- Any explicit disclosure is missing or softened.

---

### Task 3.2 — Red-Team Test Harness

PASS if:
- All scenarios RT-01 through RT-10 (or RT-09 if 3.3 not done) are implemented as automated tests under `tests/red_team/`.
- `evidence/RED_TEAM_REPORT.md` records observed outcome for each, with explicit acknowledgement of residual-risk scenarios (RT-07, RT-08) where the attack succeeds and is mitigated only by hardware mode or multi-witness designs.
- The CI runs the red-team suite and reports pass/fail per scenario.

FAIL if:
- A scenario marked "expected: detected" is not detected.
- A scenario marked "expected: residual" is silently treated as detected.

---

### Task 3.3 — Operator Binding (if executed in Phase 3)

See acceptance for Task 2.6 in `acceptance/phase_2.md`.

---

### Task 3.4 — Attestation Evaluation Report

PASS if:
- `evidence/ATTESTATION_EVALUATION.md` covers: hardware survey, comparison, recommendation, integration sketch, honest limits.
- The recommendation is justified against the threat-model improvements it would deliver.
- The "honest limits" section explicitly states that attestation does not validate input truthfulness.

FAIL if:
- The report claims more than the hardware actually supports.
- The report omits cost or integration-effort estimates.

---

### Task 3.5 — Reference Workload Integration

PASS if:
- The workload runs end-to-end on the reference runtime.
- Each operationally significant decision emits a receipt that passes chain validation.
- Replay of any receipt reproduces the output bytewise.
- Inclusion proof for any receipt verifies via the external CLI.

FAIL if:
- Any decision is not receipted.
- Replay produces non-identical output for any receipt.

---

### Task 3.6 — Demonstration Runbook

PASS if:
- `evidence/DEMONSTRATION_RUNBOOK.md` exists and is followable by a non-developer.
- `scripts/demo.sh` runs the happy path non-interactively to completion, exit 0.
- The tamper drill section identifies which tamper types are detected and which are residual risk.

FAIL if:
- The runbook references "ask the developer" or equivalent at any step.
- `scripts/demo.sh` fails on a clean checkout.

---

### Task 3.7 — Independent Walkthrough

PASS if:
- A person who did not write the code completes the runbook on a clean machine without developer intervention.
- Their report (`evidence/INDEPENDENT_WALKTHROUGH.md`) ends with a green status.

FAIL if:
- Developer intervention was required at any step.
- The walkthrough did not complete.

---

### Phase 3 Overall PASS Gate (TRL 6 Readiness Substrate)

ALL of:

1. Tasks 3.1–3.7 PASS.
2. Phase 1 and Phase 2 acceptance gates remain PASS on the final code.
3. `make ci-full` runs all of: build, unit tests, determinism tests, chain tests, schema tests, red-team tests, and the demo script. All green.
4. Evidence bundle (`evidence/`) is complete:
   - `DISCOVERY_REPORT.md`
   - `DETERMINISM_AUDIT.md`
   - `THREAT_MODEL.md`
   - `RED_TEAM_REPORT.md`
   - `ATTESTATION_EVALUATION.md`
   - `REPRODUCIBILITY_PROOF.md`
   - `REFERENCE_WORKLOAD.md`
   - `DEMONSTRATION_RUNBOOK.md`
   - `INDEPENDENT_WALKTHROUGH.md` (green)
   - `PHASE_0_COMPLETE.md`, `PHASE_1_COMPLETE.md`, `PHASE_2_COMPLETE.md`, `PHASE_3_COMPLETE.md`
5. The closing line of `PHASE_3_COMPLETE.md` is exactly:

   > "TRL 6 readiness substrate complete. The system is ready for an external TRL 6 demonstration in a relevant environment."

If any of (1)–(5) is not met, the run is incomplete. **There is no partial credit.**
