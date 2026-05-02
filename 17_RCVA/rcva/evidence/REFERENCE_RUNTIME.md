# REFERENCE_RUNTIME.md
## Phase 1 — Reference Runtime Specification

**Purpose:** Document the exact environment required for deterministic replay.
Any deviation from this specification changes the `runtime_hash` and causes
the replay harness to refuse execution.

---

## Runtime Identity

| Property | Value |
|---|---|
| Python version | 3.13.x (CPython) |
| Base image | python:3.13.3-slim (see Dockerfile for digest) |
| OS | Debian Bookworm slim |
| Architecture | linux/amd64 or linux/arm64 (replay determinism is within-architecture) |
| runtime_hash | SHA3-256 of `runtime/reference/requirements.txt` |

**Current runtime_hash:** `66a48019a57826e7692501d1c2997030117b7c302f6cd022b735a75fcb77dd3c`

---

## Pinned Dependencies

| Package | Version | Purpose |
|---|---|---|
| cbor2 | 6.0.1 | Deterministic CBOR encoding (RFC 8949 §4.2) |
| cryptography | 47.0.0 | Ed25519 signing and verification |

Full pin in `runtime/reference/requirements.txt`.

---

## Environment Variables

| Variable | Value | Effect |
|---|---|---|
| `PYTHONDONTWRITEBYTECODE` | `1` | No .pyc files (reproducibility) |
| `PYTHONUNBUFFERED` | `1` | Unbuffered stdout |
| `SOURCE_DATE_EPOCH` | `0` | Deterministic file timestamps in builds |

---

## runtime_hash Computation

The `runtime_hash` field in every receipt is:

```
runtime_hash = SHA3-256(contents of runtime/reference/requirements.txt)
```

The `runtime.hash` file at `runtime/reference/runtime.hash` stores the expected hex value.
The replay CLI reads `requirements.txt` and computes this hash at runtime; if it does not
match the hash recorded in the receipt, replay refuses with `{"result": "refused", "reason": "runtime_mismatch"}`.

---

## Reconstruction Instructions

To reproduce the reference runtime from scratch:

```bash
# 1. Install exact Python version
# Use python:3.13.3-slim Docker image or equivalent CPython 3.13.x build.

# 2. Install pinned packages
pip install --no-deps cbor2==6.0.1 cryptography==47.0.0

# 3. Verify runtime_hash
python3 -c "
import hashlib
with open('runtime/reference/requirements.txt', 'rb') as f:
    data = f.read()
print(hashlib.sha3_256(data).hexdigest())
"
# Expected: 66a48019a57826e7692501d1c2997030117b7c302f6cd022b735a75fcb77dd3c

# 4. Run a test replay to confirm
python3 replay <receipt-file> <input-bundle> workload/prism_heuristic.py
```

---

## Cross-Hardware Disclaimer

Bitwise replay determinism is guaranteed **within the same architecture** (x86_64, ARM64).
Cross-architecture bitwise determinism is **not provided** for this workload.
The PRISM heuristic detector uses only integer arithmetic and is platform-independent
in theory, but floating-point rounding in `math.sqrt`, `math.log2` may vary across
architectures in edge cases. This is an acknowledged limitation; see THREAT_MODEL.md.
