# KTS v1 Verification Guide

## Rust Library + CLI
- Library crate: `/Users/richardrich/Desktop/KAIRON/kairon/verification/kts-verify`
- CLI binary: `kairon-verify`

### Build
```bash
cd /Users/richardrich/Desktop/KAIRON/kairon
cargo build -p kairon-kts-verify
```

### Run
```bash
cd /Users/richardrich/Desktop/KAIRON/kairon
cargo run -p kairon-kts-verify --bin kairon-verify -- ./response.json --chrono-url http://localhost:8084
```

### Output
- `VALID`
- `INVALID`
- Per-check breakdown:
  - `schema`
  - `decision_hash`
  - `proof_hash`
  - `key_fingerprint`
  - `signature`
  - `audit_chain`
  - `determinism_replay` (optional)

## Python Library
- Module: `/Users/richardrich/Desktop/KAIRON/sdk-python/kairon/kts_verify.py`

### Usage
```python
import json
from kairon.kts_verify import verify_kts_response

with open("response.json", "r", encoding="utf-8") as f:
    resp = json.load(f)

report = verify_kts_response(resp, chrono_base_url="http://localhost:8084")
print("VALID" if report.valid else "INVALID")
for c in report.checks:
    print(c.check, c.valid, c.detail)
```

## Verification Algorithm
1. Parse KTS payload (`response.kts` or root object).
2. Recompute `decision_hash`.
3. Recompute `proof_hash`.
4. Validate `key_fingerprint = SHA-256(public_key_bytes)`.
5. Validate Ed25519 signature over deterministic `signature_payload`.
6. Verify Chrono audit chain and entry linkage:
   - `GET /v1/trace/{trace_id}/verify`
   - `GET /v1/trace/{trace_id}`
7. (Optional) Determinism replay.
