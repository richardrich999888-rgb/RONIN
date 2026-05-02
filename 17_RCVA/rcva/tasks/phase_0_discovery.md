# tasks/phase_0_discovery.md
## Phase 0 — Discovery (No Code Changes)

**Mode:** Read-only survey + audit.
**Output:** Markdown reports under `evidence/`.
**Forbidden:** Modifying source files. Adding dependencies. Refactoring.
**Allowed:** Running existing tests, executing existing scripts to observe behaviour, creating files **only** under `evidence/` and `BLOCKERS.md`.

---

### Task 0.1 — Repository Survey

```
Deliverable: evidence/DISCOVERY_REPORT.md, section "1. Repository Survey"
```

Execute:

```bash
git rev-parse HEAD                              # current commit
git log -10 --oneline                           # recent history
git status                                      # uncommitted state — flag if not clean
tree -L 3 -I '.git|node_modules|__pycache__|.venv|dist|build|target' || \
  find . -maxdepth 3 -type d \
    -not -path '*/\.git*' -not -path '*/node_modules*' \
    -not -path '*/__pycache__*' -not -path '*/\.venv*'
```

Identify and document:
- Build system (Makefile / pyproject.toml / package.json / Cargo.toml / Bazel / other).
- Dependency manifests with pinning state (pinned vs floating).
- Test command(s) and observed pass/fail count on a clean run.
- Languages used and rough LOC distribution (`cloc` if available, else `find . -name '*.py' | xargs wc -l` style).

If the repo does not build cleanly or tests do not run, **stop**, write to `BLOCKERS.md`, and do not proceed.

---

### Task 0.2 — Module Inventory

```
Deliverable: evidence/DISCOVERY_REPORT.md, section "2. Module Inventory"
```

For each top-level module (subdirectory containing source code), produce:

| Field | Notes |
|---|---|
| Path | Relative to repo root |
| Purpose | One sentence, derived from code, not from comments alone |
| Public surface | Exported functions / classes / CLI entry points |
| Internal deps | Other modules it imports |
| External deps | Third-party libraries used |
| Determinism flags | RNG usage, threading, set/dict iteration, time-dependent calls, file ordering assumptions |

If a module's purpose is unclear from the code, mark `PURPOSE_UNCLEAR` and add a blocker.

---

### Task 0.3 — Existing Verifiability Primitives

```
Deliverable: evidence/DISCOVERY_REPORT.md, section "3. Verifiability Primitives"
```

Locate and document with **file path + line range**:

1. **Hashing.** Which functions hash what. Algorithm. Library. Whether a canonical form is used before hashing (sorted keys, fixed encoding) or whether the implementation hashes whatever bytes arrive.
2. **Signing.** Algorithm (Ed25519 expected). Library. Where the private key lives at runtime. How the key is loaded.
3. **Receipt schema.** Field list. Serialisation format. Canonical ordering rules. Versioning (is there a `schema_version` field?).
4. **Receipt chaining.** How `prev_receipt_hash` is computed. Genesis-receipt handling. Validator location.
5. **Replay logic.** Entry point. Inputs required. What it actually re-executes vs what it just re-checks.
6. **Append-only log scaffolding.** If present: storage format, write discipline, recovery on partial write.

For each primitive, note:
- Test coverage (yes / partial / none).
- Known limitations (from comments, TODOs, or observation).

---

### Task 0.4 — Pipeline + Conjunction Engine Survey

```
Deliverable: evidence/DISCOVERY_REPORT.md, section "4. Pipeline & Domain Engine"
```

**Pipeline:**
- Entry point (CLI / library function).
- Supported model formats (PyTorch state_dict, ONNX, TensorRT engine, etc.).
- Runtime backends in use.
- Where determinism config (seeds, deterministic algorithms flag, thread count) is set.
- How a single inference call relates to a single receipt.

**Propagation + conjunction engine:**
- Entry point.
- Inputs (TLE, ephemerides, sensor tracks — document what is actually consumed).
- Outputs (conjunction-risk scores, manoeuvre recommendations — document what is actually produced).
- Whether each propagation/conjunction call currently emits a receipt.
- Whether the engine uses any non-deterministic numerical libraries (e.g., parallel reductions with non-associative FP).

If the engine sits outside the receipt boundary today, flag it as `RECEIPT_GAP` and add to blockers — it must be inside the boundary by end of Phase 1.

---

### Task 0.5 — Determinism Audit

```
Deliverable: evidence/DETERMINISM_AUDIT.md
```

Run a representative inference (or propagation+conjunction call) **twice** on the same hardware, same process, same inputs. Compare outputs bytewise.

Procedure:

```bash
# Pick the smallest representative workload that exercises the pipeline end-to-end.
# Run twice, capture raw output bytes.
./run_pipeline.sh --input fixtures/representative_input --output /tmp/run_a.bin
./run_pipeline.sh --input fixtures/representative_input --output /tmp/run_b.bin
sha256sum /tmp/run_a.bin /tmp/run_b.bin
diff <(xxd /tmp/run_a.bin) <(xxd /tmp/run_b.bin) | head -50
```

(Adapt to the actual entry point. Document the exact command used.)

Then run with **process restart between runs** and compare. Then on a different host of the same class if available.

Categorise every observed source of non-determinism:

| Source | Location | Category | Proposed Treatment |
|---|---|---|---|
| Example: `dict` iteration in serialisation | `core/serialise.py:42` | Eliminable | Replace with sorted key iteration |
| Example: cuDNN auto-tuning | `pipeline/runner.py:101` | Constrainable | Set deterministic flag, pin cuDNN version |
| Example: parallel sum in propagator | `propagator/integrate.py:88` | Architectural | Force serial reduction or fixed-order tree reduction |

Categories:
- **Eliminable** — fix in Phase 1 by code change.
- **Constrainable** — confined to reference runtime by configuration.
- **Architectural** — requires redesign; must be flagged immediately.

---

### Task 0.6 — Initial Threat Surface

```
Deliverable: evidence/DISCOVERY_REPORT.md, section "5. Initial Threat Surface"
```

Not the full threat model. First-pass enumeration only. Answer:

1. Where does input enter the system? List every external interface.
2. Where does the signing private key live at runtime? Filesystem path, permissions, process boundary.
3. Where can receipt logs be written? Are they append-only at the filesystem level or merely by convention?
4. What does an attacker who has compromised the host process gain immediately? What do they not gain?
5. What does an attacker who has compromised a downstream verifier gain?

Two paragraphs maximum per question. Be concrete; use file paths.

---

### Task 0.7 — Phase 0 Stop Point

```
Deliverable: evidence/PHASE_0_COMPLETE.md
```

A one-page summary containing:

- Headline status: GREEN (clean discovery, ready to plan Phase 1) / YELLOW (proceeding with caveats) / RED (blockers must be resolved first).
- Top 3 risks identified.
- Top 3 surprises (things found in the codebase that the iDEX submission did not anticipate).
- Recommended Phase 1 task ordering, given what was found.
- Explicit closing line:

  > "Discovery complete. Awaiting human approval to proceed to Phase 1."

**Stop here.** Do not read Phase 1 tasks. Do not write code. Wait.

---

### Failure Modes That Must Stop Phase 0

- Repo does not build.
- Existing tests fail and the failure is not understood.
- A core primitive (hashing, signing, receipt schema) cannot be located.
- Working tree is dirty and the human has not confirmed it should remain so.
- Determinism audit shows architectural non-determinism in the core pipeline (rare but possible).

In any of these cases: write `BLOCKERS.md`, write `evidence/PHASE_0_COMPLETE.md` with status RED, and stop.
