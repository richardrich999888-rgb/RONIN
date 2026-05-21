# evidence/EVIDENCE_CHECKLIST.md
## Required Evidence Artefacts (TRL 6 Readiness)

This is the canonical list. Every artefact is required for the readiness claim.

---

### Discovery & Audit

- [ ] `DISCOVERY_REPORT.md` — repository survey, module inventory, verifiability primitives, pipeline+engine survey, initial threat surface.
- [ ] `DETERMINISM_AUDIT.md` — every observed source of non-determinism, categorised, with treatment status.
- [ ] `BLOCKERS.md` — created only if blockers existed. Resolved entries marked with resolution commit.

### Phase Completion

- [ ] `PHASE_0_COMPLETE.md` — discovery sign-off.
- [ ] `PHASE_1_COMPLETE.md` — hardening sign-off.
- [ ] `PHASE_2_COMPLETE.md` — identity & log sign-off.
- [ ] `PHASE_3_COMPLETE.md` — readiness sign-off, ending with the prescribed closing line.

### Operational Logs

- [ ] `PHASE_1_LOG.md` — task-by-task log for Phase 1 (files touched, tests, deviations).
- [ ] `PHASE_2_LOG.md` — same for Phase 2.
- [ ] `PHASE_3_LOG.md` — same for Phase 3.

### Configuration & Reproducibility

- [ ] `RUNTIME_ENV.md` — exact environment variables for the reference runtime.
- [ ] `PINNED_VERSIONS.md` — exact versions of every numerical and crypto dependency.
- [ ] `SEEDS.md` — seed sources for every RNG in the pipeline.
- [ ] `REFERENCE_RUNTIME.md` — reproducible reference runtime specification.
- [ ] `REPRODUCIBILITY_PROOF.md` — two independent build hashes that match.

### Identity & Logging

- [ ] `NODE_IDENTITY_<host>.pub` — public key of the demonstration node.
- [ ] Sample receipt chain (at least 100 receipts) under `evidence/sample_chain/`.
- [ ] Sample Merkle batch commitment + inclusion proofs under `evidence/sample_proofs/`.
- [ ] Transparency log signed tree head sample.

### Threat & Adversarial

- [ ] `THREAT_MODEL.md` — definitive version.
- [ ] `RED_TEAM_REPORT.md` — all scenarios, observed outcomes, residual risk acknowledgements.
- [ ] `ATTESTATION_EVALUATION.md` — hardware attestation survey + recommendation.

### Workload & Demonstration

- [ ] `REFERENCE_WORKLOAD.md` — chosen workload, rationale, integration notes.
- [ ] `DEMONSTRATION_RUNBOOK.md` — step-by-step demonstration procedure.
- [ ] `INDEPENDENT_WALKTHROUGH.md` — independent reviewer's report, green status.

### Code-Level Evidence (linked from artefacts above)

- [ ] `tests/determinism/` — regression tests for every Eliminable item.
- [ ] `tests/schema/` — canonical encoding tests, known vectors, round-trip stability.
- [ ] `tests/chain/` — chain validator tamper-detection tests.
- [ ] `tests/red_team/` — automated adversarial scenarios.
- [ ] `scripts/demo.sh` — non-interactive happy-path demo.
- [ ] `scripts/inject_tamper.sh` — controlled tamper injection used in the runbook drill.

---

### Sign-Off Gate

The substrate is TRL 6 ready when:

1. Every checkbox above is checked.
2. Every cross-reference (e.g., a phase report references an evidence file) resolves to an existing file.
3. The independent walkthrough in `INDEPENDENT_WALKTHROUGH.md` is green.
4. `make ci-full` is green on a fresh clone of the final commit.

**One missing artefact = not ready.** Evidence is the deliverable.
