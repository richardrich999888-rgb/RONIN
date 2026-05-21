# KAIRON AIP + Chrono

This repository is being reduced to one honest open-source product:

- `05_SERVICES/aip`: Ed25519 JWT identity service for issuing, verifying, delegating, and revoking agent identities.
- `05_SERVICES/chrono`: append-only tamper-evident audit log service.
- `09_TOOLS/verify_offline.py`: offline verifier for KTS-style signed JSON artifacts.

Verified local test counts:

- AIP: 28 tests pass. The original AIP suite had 22 tests; 6 hardening tests were added.
- Chrono: 20 tests pass. The original Chrono suite had 19 tests; 1 hardening test was added.

## Build

```bash
cd 05_SERVICES/aip
cargo build --release
cargo test

cd ../chrono
cargo build --release
cargo test
```

## Required Environment

AIP listens on port `8081` by default. Required key/admin variables:

- `AIP_SERVICE_TOKEN`: bearer token required for `/v1/identity/issue` and `/v1/identity/revoke`.
- `AIP_KEY_PATH`: local development path for the Ed25519 seed used to sign identity JWTs.

Optional AIP variables:

- `AIP_PORT`: defaults to `8081`.
- `AIP_DELEGATION_LOG_PATH`: defaults to `/var/lib/aip/delegation.jsonl`.
- `AIP_REVOCATION_LOG_PATH`: defaults to `/var/lib/aip/revocation.jsonl`.
- `AIP_ISSUER_URL`: defaults to `http://aip:8081` for the well-known discovery document.

Chrono listens on port `8084` by default. Required key variable:

- `CHRONO_KEY_PATH`: local development path for the Ed25519 seed used to sign trace exports.

Optional Chrono variables:

- `CHRONO_PORT`: defaults to `8084`.
- `CHRONO_LOG_DIR`: defaults to `/data/chrono`.

## Quickstart

Run from the repository root.

```bash
export RUN_DIR="$(mktemp -d)"

export AIP_SERVICE_TOKEN="local-admin-token"
export AIP_KEY_PATH="$RUN_DIR/aip-signing.key"
export AIP_DELEGATION_LOG_PATH="$RUN_DIR/aip-delegation.jsonl"
export AIP_REVOCATION_LOG_PATH="$RUN_DIR/aip-revocation.jsonl"

export CHRONO_KEY_PATH="$RUN_DIR/chrono-signing.key"
export CHRONO_LOG_DIR="$RUN_DIR/chrono-log"

(cd 05_SERVICES/aip && cargo run --release) >"$RUN_DIR/aip.log" 2>&1 &
export AIP_PID=$!

(cd 05_SERVICES/chrono && cargo run --release) >"$RUN_DIR/chrono.log" 2>&1 &
export CHRONO_PID=$!

for i in $(seq 1 40); do
  curl -fsS http://127.0.0.1:8081/health >/dev/null &&
  curl -fsS http://127.0.0.1:8084/health >/dev/null &&
  break
  sleep 0.25
done

export AGENT_ID="550e8400-e29b-41d4-a716-446655440000"
curl -fsS -X POST http://127.0.0.1:8081/v1/identity/issue \
  -H "Authorization: Bearer $AIP_SERVICE_TOKEN" \
  -H "Content-Type: application/json" \
  -d "{\"agent_id\":\"$AGENT_ID\",\"agent_type\":\"service\",\"ttl_seconds\":3600}" \
  > "$RUN_DIR/identity.json"

python3 - "$RUN_DIR/identity.json" <<'PY'
import json, sys
doc = json.load(open(sys.argv[1]))
assert doc["token"]
print("identity issued")
PY

export TRACE_ID="$(python3 - <<'PY'
import uuid
print(uuid.uuid4())
PY
)"

curl -fsS -X POST http://127.0.0.1:8084/v1/trace/begin \
  -H "Content-Type: application/json" \
  -d "{\"trace_id\":\"$TRACE_ID\",\"metadata\":{\"agent_id\":\"$AGENT_ID\"}}" \
  > "$RUN_DIR/trace-begin.json"

curl -fsS -X POST http://127.0.0.1:8084/v1/trace/append \
  -H "Content-Type: application/json" \
  -d "{\"trace_id\":\"$TRACE_ID\",\"event\":\"agent_action\",\"data\":{\"action\":\"demo.action\",\"agent_id\":\"$AGENT_ID\"}}" \
  > "$RUN_DIR/trace-append.json"

python3 - "$RUN_DIR/trace-append.json" <<'PY'
import json, sys
doc = json.load(open(sys.argv[1]))
print(f"chrono appended sequence={doc['sequence']}")
PY
```

The offline verifier requires both arguments shown in its usage: an artifact path and a 64-character hex Ed25519 public key.

```bash
python3 -m pip install --user pynacl

python3 - "$RUN_DIR/trace-append.json" "$RUN_DIR/artifact.json" "$RUN_DIR/public_key.hex" <<'PY'
import base64
import hashlib
import json
import sys
from nacl.signing import SigningKey

append = json.load(open(sys.argv[1]))
artifact_path = sys.argv[2]
public_key_path = sys.argv[3]

content_hash = hashlib.sha256(b"demo.action").hexdigest()
decision_hash = hashlib.sha256(b"trusted-demo-decision").hexdigest()
trace_id = append["trace_id"]
timestamp = append["appended_at"]
chain_position = append["sequence"]
entry_hash = append["entry_hash"]
proof_hash = hashlib.sha256(
    f"{content_hash}|{decision_hash}|{trace_id}|{timestamp}|{chain_position}|{entry_hash}".encode()
).hexdigest()

signing_key = SigningKey.generate()
public_key_hex = signing_key.verify_key.encode().hex()
payload = f"KTSv1|KTS/v1|{content_hash}|{decision_hash}|{proof_hash}|{trace_id}|{chain_position}"
signature = base64.b64encode(signing_key.sign(payload.encode()).signature).decode()

artifact = {
    "kts": {
        "version": "KTS/v1",
        "proof": {
            "content_hash": content_hash,
            "decision_hash": decision_hash,
            "proof_hash": proof_hash,
            "signature": signature
        },
        "audit": {
            "trace_id": trace_id,
            "timestamp": timestamp,
            "chain_position": chain_position,
            "entry_hash": entry_hash
        }
    }
}

json.dump(artifact, open(artifact_path, "w"), indent=2)
open(public_key_path, "w").write(public_key_hex)
print("artifact generated")
PY

python3 09_TOOLS/verify_offline.py "$RUN_DIR/artifact.json" "$(cat "$RUN_DIR/public_key.hex")"

python3 - "$RUN_DIR/artifact.json" "$RUN_DIR/tampered-artifact.json" <<'PY'
import json, sys
doc = json.load(open(sys.argv[1]))
doc["kts"]["proof"]["content_hash"] = "0" + doc["kts"]["proof"]["content_hash"][1:]
json.dump(doc, open(sys.argv[2], "w"), indent=2)
PY

python3 09_TOOLS/verify_offline.py "$RUN_DIR/tampered-artifact.json" "$(cat "$RUN_DIR/public_key.hex")" || true
```

Stop the local services:

```bash
kill "$AIP_PID" "$CHRONO_PID"
```
