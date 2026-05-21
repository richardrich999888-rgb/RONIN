# RUNTIME_ENV.md
## Reference Runtime — Environment Variables

**Phase 1 — Frozen**

These are the exact environment variables required for deterministic replay.
Any addition, removal, or value change that affects inference or hashing must be
documented in DECISION_LOG.md and reflected in the receipt schema if it affects
the runtime_hash definition.

---

## Required Variables

| Variable | Value | Effect |
|---|---|---|
| `PYTHONDONTWRITEBYTECODE` | `1` | Prevents `.pyc` file generation; keeps filesystem state deterministic |
| `PYTHONUNBUFFERED` | `1` | Unbuffered stdout/stderr; no output buffering side effects |
| `SOURCE_DATE_EPOCH` | `0` | Deterministic file timestamps during container builds |

## Variables Absent by Design

| Variable | Why Absent |
|---|---|
| `PYTHONHASHSEED` | Not needed — PRISM workload uses no `dict`/`set` hash order in output path |
| `CUBLAS_WORKSPACE_CONFIG` | No GPU / CUDA dependency in PRISM heuristic workload |
| `OMP_NUM_THREADS` | No OpenMP dependency |
| `OPENBLAS_NUM_THREADS` | No BLAS dependency |

## Docker Enforcement

All required variables are set in the `Dockerfile` via `ENV` directives.
The replay CLI does not enforce these variables at the Python level — they are
enforced by the container boundary. Running replay outside the container with
incorrect env vars may produce correct results for the PRISM workload (which
uses only pure Python integer arithmetic), but is outside the reference runtime
specification and voids the reproducibility claim.

---

## Cross-Reference

- `Dockerfile` — sets all three variables in `ENV` block
- `evidence/REFERENCE_RUNTIME.md` — full runtime specification
- `evidence/PINNED_VERSIONS.md` — package versions
