# tasks/phase_3_evidence.md
## Phase 3 — Evidence Readiness

**Precondition:** Phase 2 approved by human.
**Goal:** The system can be demonstrated to an external evaluator who has not seen the code, with all evidence artefacts in place to support a TRL 6 claim.

---

### Task 3.1 — Threat Model (Final Version)

```
Acceptance: acceptance/phase_3_task_1.md
Deliverable: evidence/THREAT_MODEL.md (definitive version)
```

Document, do not invent. The threat model describes the system **as it actually exists at end of Phase 2**, plus what changes in Phase 3.

Required structure:

1. **Assets.** Receipts, receipt chain, node identity key, transparency-log identity, model artefacts, input bundles, operator credential.
2. **Trust boundaries.** List each. For each: what crosses it, what enforces the boundary, what an attacker who controls one side gains.
3. **Adversary roles.** Honest node, compromised node operator, compromised host process, malicious software-supply-chain insertion, compromised verifier, network-only attacker, compromised transparency-log operator.
4. **For each adversary, for each asset: capability matrix.** What can they read / forge / silently substitute / detectably substitute?
5. **Mitigations and residual risk.** For every "can forge" or "can silently substitute," list the mitigation and the residual risk.

Explicit honest disclosures (these go in the model verbatim):

- **Software-mode signing keys are extractable by anyone with host process access.** Hardware-backed identity (Task 2.1) is the only mitigation. Until hardware mode is deployed, operational controls bear the load.
- **Replay determinism guarantee holds only on the reference runtime.** Cross-hardware bitwise determinism is not provided.
- **Hardware attestation is not implemented in this build.** Phase 3 produces an evaluation report only (Task 3.4). A node operator with full host control can produce valid-looking receipts for fabricated executions in this build; they remain detectable only if the tamper happens to also break the chain or fail replay.

---

### Task 3.2 — Red-Team Test Harness

```
Acceptance: acceptance/phase_3_task_2.md
Deliverable: tests/red_team/ + evidence/RED_TEAM_REPORT.md
```

Build a test harness that performs documented attacks against the system and records the outcome. This is a defensive test: every attack is one we expect either to succeed (detection) or to fail in a known way (residual risk that the threat model has acknowledged).

Required attack scenarios, minimum:

| ID | Attack | Expected Outcome |
|---|---|---|
| RT-01 | Flip one byte in the input after receipt issued; replay | Detected: `input_hash` mismatch |
| RT-02 | Substitute a different model artefact; replay | Detected: `model_hash` mismatch |
| RT-03 | Substitute a different runtime image; replay | Refused: `runtime_mismatch` |
| RT-04 | Truncate the local log (drop the last 5 receipts) | Detected by transparency log: missing batch or count mismatch |
| RT-05 | Reorder two receipts in the local log | Detected: chain validator fails on `prev_hash` |
| RT-06 | Re-sign a tampered receipt with a freshly-generated key | Detected: `signer_id` not the registered node identity |
| RT-07 | Steal software-mode signing key; produce fake receipts; submit batch | **Acknowledged residual risk in software mode**; document explicitly that this succeeds. Hardware mode mitigates. |
| RT-08 | Compromise transparency-log server; backdate a batch | Detected by independent witnesses if any; **single-server prototype is single point of trust** — document explicitly |
| RT-09 | Inject non-deterministic library version in runtime; attempt replay | Refused at runtime hash check before inference |
| RT-10 | Operator receipt forgery (if Task 2.6 done) | Detected: operator signature invalid |

For each scenario:
- Automated test script under `tests/red_team/`.
- Record in `evidence/RED_TEAM_REPORT.md`: scenario, attack steps, expected outcome, observed outcome, pass/fail.

A scenario where observed ≠ expected is a finding. Findings are not failures of this task — they are inputs to the threat model and to the human's decision about whether to fix or document.

---

### Task 3.3 — Operator Binding (if not done in Phase 2)

```
Acceptance: acceptance/phase_3_task_3.md
```

See Task 2.6 spec. Move it here if Phase 2 ran out of time.

---

### Task 3.4 — Hardware Attestation Evaluation Report

```
Acceptance: acceptance/phase_3_task_4.md
Deliverable: evidence/ATTESTATION_EVALUATION.md
```

This task produces a **report**, not an integration. Purpose: document what hardware attestation is achievable on the target deployment hardware, what it would cost to integrate, and what threat-model improvements it would deliver.

Required content:

1. **Target hardware survey.** Jetson Orin variants and their attestation primitives (TPM availability via carrier board, secure-boot chain, OP-TEE availability, ARM CCA status). x86 audit station: TDX availability, SEV-SNP availability.
2. **Comparison.** For each attestation option: what it attests, how it integrates with the receipt scheme, integration effort estimate, dependencies on vendor tooling, supply-chain implications.
3. **Recommendation.** Pick the most achievable option that delivers the largest threat-model improvement. Justify.
4. **Integration sketch.** Where the attestation quote enters the receipt flow (sidecar metadata block, since the receipt schema is frozen). What the verifier does with it.
5. **Honest limits.** What attestation does not solve. (e.g., it does not validate that the signed-by-attested-node receipt was for a real input; it confirms the executing environment, not the truthfulness of inputs.)

This is a written deliverable. No code change required unless an attestation option turns out to be a near-zero-effort integration during evaluation, in which case a small prototype is welcome but optional.

---

### Task 3.5 — Reference Workload Integration

```
Acceptance: acceptance/phase_3_task_5.md
```

Pick **one** workload from the iDEX submission §5 list. Document the choice and rationale in `evidence/REFERENCE_WORKLOAD.md`.

Suggested defaults if Phase 0 did not constrain the choice:
- **Image classifier** for OSINT triage. Smallest demonstration surface; easiest to reproduce on Jetson.
- **Conjunction-risk evaluation** for space situational awareness. Best fit if the propagation+conjunction engine is mature.

Integrate it end-to-end with the verifiability layer:
- Inputs flow through input canonicalisation → `input_hash`.
- Inference produces output → `output_hash`.
- Receipt generated, signed, appended to log.
- Receipt batched, committed to transparency log.
- External CLI verifies an inclusion proof for any receipt.
- Replay reproduces the output.

This integration is the demo. If something doesn't fit, prefer making the integration smaller and cleaner over making it broader and shakier.

---

### Task 3.6 — Demonstration Runbook

```
Acceptance: acceptance/phase_3_task_6.md
Deliverable: evidence/DEMONSTRATION_RUNBOOK.md + scripts/demo.sh
```

A runbook executable by an external evaluator. The runbook plus the public artefacts must be sufficient. The original developer is not present.

Runbook structure:

1. **Prerequisites.** Hardware, OS, network requirements. Exact versions.
2. **Build.** Reproducible build of reference runtime image. Two-host reproducibility verification (or single-host with `SOURCE_DATE_EPOCH` proof) recorded.
3. **Bootstrap.** Generate node identity (software mode, with explicit acknowledgement that hardware mode is the deployment target). Register identity with transparency log.
4. **Run reference workload.** Generate N receipts.
5. **Verify.** External CLI verifies inclusion proofs and signatures.
6. **Replay.** External CLI re-executes one inference from a receipt; confirms identical output.
7. **Tamper drill.** The evaluator runs `scripts/inject_tamper.sh <receipt-id> <attack-type>`. The verifier detects the tamper. The runbook lists which tamper types are detectable and which are residual-risk per the threat model.
8. **Exit.** Tear down, clear identity, archive evidence bundle.

`scripts/demo.sh` runs the entire happy path non-interactively for CI sanity. The runbook is the human-followable version.

---

### Task 3.7 — Independent Walkthrough

```
Acceptance: acceptance/phase_3_task_7.md
```

A person who did not write the code follows the demonstration runbook on a clean machine. They report:
- Steps that were unclear.
- Steps that did not work as documented.
- Anything that required the developer to intervene.

The deliverable is `evidence/INDEPENDENT_WALKTHROUGH.md` containing their report and any fixes applied.

If the walkthrough reveals that developer intervention was required, the substrate is not yet TRL 6 ready. Fix and repeat until a clean walkthrough is achieved.

---

### Phase 3 Stop Point

```
Deliverable: evidence/PHASE_3_COMPLETE.md
```

This is the final stop point. Required content:

- Task summary, every task green.
- Demonstration runbook attached.
- Independent walkthrough report attached, with green status.
- Threat model final version attached.
- Red-team report attached.
- Attestation evaluation attached.
- Reproducibility proof attached.
- Closing line:

  > "TRL 6 readiness substrate complete. The system is ready for an external TRL 6 demonstration in a relevant environment."

**This is not a TRL 6 claim. It is a readiness claim.** The TRL 6 demonstration is performed in a relevant environment, by or with an external evaluator, on a workload the evaluator chooses. That activity is downstream of this run.
