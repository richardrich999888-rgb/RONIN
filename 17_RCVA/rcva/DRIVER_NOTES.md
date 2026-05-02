# DRIVER_NOTES.md
## How to Run Claude Code Against This Package

Read this before invoking the agent. It will save days of wasted work.

---

## 1. Install the package into your repo

The package goes at the **repo root**, not in a subdirectory. The agent needs to see it in its initial working directory listing.

```bash
cd /path/to/your/prototype
cp -r /path/to/execution_package/* .
git add EXECUTION_BRIEF.md tasks/ acceptance/ evidence/EVIDENCE_CHECKLIST.md DRIVER_NOTES.md
git commit -m "execution package: TRL 6 readiness brief"
```

Commit before invoking the agent. You want a clean baseline to diff against.

---

## 2. Pre-flight checks

Before the agent starts, confirm:

- [ ] Repo builds cleanly on a fresh clone.
- [ ] Tests run (pass or fail — both are fine, but they must run without setup hand-holding).
- [ ] You have a separate working branch: `git checkout -b trl6-readiness`.
- [ ] You have a backup. The agent should not destroy work, but treat it like surgery: assume the worst.

If the build is broken, **fix it first**. The agent should not be debugging your local environment in Phase 0.

---

## 3. Initial invocation

Open Claude Code in the repo root. First message to the agent:

> Read `EXECUTION_BRIEF.md` in full before taking any action. Then read `tasks/phase_0_discovery.md`. Execute Phase 0. Stop at the Phase 0 stop point. Do not proceed.

That's it. Do not give the agent multi-phase instructions in one shot. The brief itself enforces the stop points; your initial message just kicks it off.

---

## 4. After Phase 0

The agent will produce:
- `evidence/DISCOVERY_REPORT.md`
- `evidence/DETERMINISM_AUDIT.md`
- `evidence/PHASE_0_COMPLETE.md`
- possibly `BLOCKERS.md`

**Read all of them.** This is the cheapest review you'll do in the whole programme. Specifically check:

1. Does the module inventory match what you actually have? (Ground truth check.)
2. Does the determinism audit identify sources you already knew about, and any you didn't?
3. Are the proposed treatments reasonable?
4. Is the conjunction engine actually surveyed, or did the agent skip it?

If something is wrong, do **not** proceed. Send corrections back to the agent and ask it to update the discovery report. Iterate until the discovery is accurate.

When you're satisfied, your next message:

> Discovery approved. Proceed to Phase 1. Read `tasks/phase_1_hardening.md` and `acceptance/phase_1.md`. Execute Phase 1 task by task. Stop at the Phase 1 stop point.

---

## 5. After Phase 1 and Phase 2

Same drill. Read the phase report. Run the acceptance checks yourself — don't trust the agent's pass claim without spot-checking. Specifically:

- Run `make test` (or your equivalent) on a fresh clone. Confirm green.
- Pick one acceptance criterion at random per task and verify by hand.
- Read the diff, especially around the receipt schema and crypto code. If anything looks novel, ask why.

---

## 6. Phase 3 is different

Phase 3 ends with an **independent walkthrough**. The agent cannot perform this. You need a human (you, a colleague, ideally someone who has not seen the codebase) to follow `evidence/DEMONSTRATION_RUNBOOK.md` on a clean machine and report back.

If the walkthrough fails, the substrate is not ready. The agent fixes the documented issues, the walkthrough repeats. This loop closes when a clean walkthrough completes.

---

## 7. Anti-patterns to watch for

The agent will fail in these specific ways. Watch for them.

**Pattern 1: Phase advancement without acceptance.** The agent declares a task done, the acceptance check is missing or trivially weak. Mitigation: read every acceptance result. If it says "test passed" but the test is `assert True`, that's a failure.

**Pattern 2: New abstractions instead of using existing primitives.** The agent writes a new SHA-256 wrapper because it didn't find the existing one in Phase 0. Mitigation: cross-reference the discovery report against any new code.

**Pattern 3: Schema drift after freeze.** Receipt schema is supposed to be frozen at Task 1.3. The agent sneaks a field in during Task 2.x. Mitigation: `git diff` against the schema docs before accepting Phase 2.

**Pattern 4: Test theatre.** The agent writes lots of tests but they don't exercise the failure modes. Mitigation: read the red-team test report carefully. Every "expected: detected" outcome should fail loudly when you manually break it.

**Pattern 5: Determinism erosion.** The agent adds a feature that introduces non-determinism (a thread pool, a timestamp, an unsorted set). Mitigation: re-run the full determinism check at every phase boundary.

**Pattern 6: Buzzword regression.** The agent reaches for ZK proofs, blockchain, or "novel cryptography" because it sounds right. The brief forbids this. If it appears, halt the run and roll back.

---

## 8. Cost discipline

This is a multi-day, multi-session run. Practical cost notes:

- Phase 0 is cheap. Don't rush it.
- Phase 1 is the most expensive in agent time. Most fixes are small but the audit is wide.
- Phase 2 has external service work (transparency log) — keep that scope tight; single-tenant prototype is enough.
- Phase 3 is documentation-heavy. The agent is fast at documentation. Use that.

Estimate: 30–60 hours of agent time across the whole run if the prototype is in good shape. Double that if Phase 0 turns up architectural issues.

---

## 9. When to abort

Abort the run and reset if:

- The agent is making more than two consecutive task failures with the same root cause (it's stuck in a loop).
- The acceptance gate for a task is silently relaxed (the agent edits the acceptance file instead of meeting it).
- A new cryptographic primitive appears in the diff.
- The receipt schema changes after the Phase 1 freeze without your explicit sign-off.

Reset = revert to the last clean commit, write a clarification, restart the affected task.

---

## 10. What success looks like

You end the run with:

- A repo where `make ci-full` is green on a clean clone.
- An `evidence/` directory containing every artefact in `EVIDENCE_CHECKLIST.md`.
- A demonstration runbook that a stranger can execute and obtain a green result.
- A frozen receipt schema, a hardened pipeline, an audited determinism story, a red-team-tested chain.
- An honest threat model that names what the system does **not** protect against.

That state, witnessed by an external evaluator on a relevant-environment workload, is your TRL 6 demonstration. The substrate this package builds is the prerequisite. The demonstration itself is the next conversation, not this one.
