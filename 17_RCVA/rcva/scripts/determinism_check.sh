#!/usr/bin/env bash
# determinism_check.sh — verify PRISM output is byte-identical across two runs
# Usage: ./scripts/determinism_check.sh [input-text]
# Exit: 0 = determinism confirmed, 1 = mismatch detected, 2 = error

set -euo pipefail

RCVA_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RCVA_ROOT"

INPUT="${1:-The quick brown fox jumps over the lazy dog. This is a determinism check input.}"
TMPDIR_LOCAL="$(mktemp -d)"
trap 'rm -rf "$TMPDIR_LOCAL"' EXIT

# Write input to a temp file so Python reads it safely — avoids any shell/Python
# quoting boundary when embedding the input string directly in Python source.
INPUT_FILE="$TMPDIR_LOCAL/input.txt"
printf '%s' "$INPUT" > "$INPUT_FILE"

echo "=== RCVA Determinism Check ===" >&2
echo "Input length: ${#INPUT} chars" >&2
export RCVA_ROOT RCVA_INPUT_FILE="$INPUT_FILE"

run_inference() {
    local run_id="$1"
    local out_file="$TMPDIR_LOCAL/run_${run_id}.json"
    python3 - "$out_file" <<'PYEOF'
import sys, os, json, importlib.util

rcva_root = os.environ["RCVA_ROOT"]
input_file = os.environ["RCVA_INPUT_FILE"]
out_file = sys.argv[1]

with open(input_file, "r", encoding="utf-8") as f:
    text = f.read()

sys.path.insert(0, rcva_root)
spec = importlib.util.spec_from_file_location(
    "prism", os.path.join(rcva_root, "workload", "prism_heuristic.py")
)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
r = mod.detect(text)

result = json.dumps({
    "cape_score":     r.cape_score,
    "eacd_score":     r.eacd_score,
    "ensemble_score": r.ensemble_score,
    "mpcv_score":     r.mpcv_score,
}, sort_keys=True, separators=(",", ":"))

with open(out_file, "w") as f:
    f.write(result)
PYEOF
    echo "$out_file"
}

OUT1=$(run_inference 1)
OUT2=$(run_inference 2)

HASH1=$(python3 -c "import hashlib; d=open('$OUT1','rb').read(); print(hashlib.sha3_256(d).hexdigest())")
HASH2=$(python3 -c "import hashlib; d=open('$OUT2','rb').read(); print(hashlib.sha3_256(d).hexdigest())")

echo "Run 1 hash: $HASH1" >&2
echo "Run 2 hash: $HASH2" >&2

if [ "$HASH1" = "$HASH2" ]; then
    echo "PASS: output_hash is byte-identical across two independent runs." >&2
    echo "{\"result\": \"deterministic\", \"hash\": \"$HASH1\"}"
    exit 0
else
    echo "FAIL: output hashes differ — non-determinism detected." >&2
    echo "{\"result\": \"non_deterministic\", \"hash_1\": \"$HASH1\", \"hash_2\": \"$HASH2\"}"
    exit 1
fi
