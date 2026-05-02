# SEEDS.md
## RNG Seed Sources — Phase 1

**Status:** Complete  
**Date:** 2026-05-01

---

## Audit Result

The PRISM heuristic workload (`workload/prism_heuristic.py`) contains **zero RNG calls**.
All computations are pure deterministic arithmetic (integer math, regex, string operations).

The receipt issuance code (`core/receipt/issue.py`) uses `os.urandom(16)` for `receipt_id`.

---

## Receipt ID (`receipt_id`)

| Field | Source | Deterministic? | Notes |
|---|---|---|---|
| `receipt_id` | `os.urandom(16)` | No — by design | Ephemeral identifier; not security-critical; not part of chain hash or signature input |

`receipt_id` is **explicitly excluded** from determinism requirements. It is an ephemeral
random identifier for correlation purposes only. The receipt schema doc (`docs/receipt_schema_v1.md`)
marks it as "not security-critical."

For deterministic test scenarios (e.g., `tests/schema/`, `tests/determinism/`), `receipt_id`
is injected as `bytes(16)` via the `receipt_id=` parameter of `build_receipt()`.

---

## Other Sources

| Module | RNG calls | Notes |
|---|---|---|
| `workload/prism_heuristic.py` | None | Pure arithmetic |
| `core/receipt/schema.py` | None | Pure encoding |
| `core/receipt/chain.py` | None | Pure validation |
| `core/receipt/signer.py` | `Ed25519PrivateKey.generate()` in tests only | Key generation; not in production replay path |
| Rust crates | None | Confirmed in DETERMINISM_AUDIT.md |

---

## Summary

No RNG seeds are required for replay determinism. The only random call is `receipt_id`
generation, which is intentionally non-deterministic and excluded from all hash computations.
