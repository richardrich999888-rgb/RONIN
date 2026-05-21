#!/usr/bin/env bash
# receipt_chain_verify.sh — validate a receipt chain file
# Usage: ./scripts/receipt_chain_verify.sh <chain-file-or-dir>
#   chain-file: path to a file containing newline-separated hex-encoded CBOR receipts,
#               OR a directory containing receipt files named *.cbor in sort order.
# Exit: 0 = valid chain, 1 = violations found, 2 = usage error, 3 = error

set -euo pipefail

RCVA_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RCVA_ROOT"

if [ $# -lt 1 ]; then
    echo "Usage: $0 <chain-file-or-dir>" >&2
    exit 2
fi

CHAIN_PATH="$1"
export RCVA_CHAIN_PATH="$CHAIN_PATH"

python3 - <<'PYEOF'
import sys, os, json

rcva_root = os.environ.get("RCVA_ROOT", os.getcwd())
chain_path = os.environ["RCVA_CHAIN_PATH"]

sys.path.insert(0, rcva_root)
from core.receipt.chain import validate_chain

encoded_receipts = []

if os.path.isdir(chain_path):
    import glob
    files = sorted(glob.glob(os.path.join(chain_path, "*.cbor")))
    if not files:
        print(json.dumps({"result": "error", "reason": "no .cbor files found in directory"}))
        sys.exit(3)
    for f in files:
        with open(f, "rb") as fh:
            encoded_receipts.append(fh.read())
else:
    with open(chain_path, "rb") as fh:
        content = fh.read()
    lines = content.decode("ascii", errors="replace").strip().splitlines()
    if all(set(line.lower()) <= set("0123456789abcdef") for line in lines if line.strip()):
        encoded_receipts = [bytes.fromhex(line.strip()) for line in lines if line.strip()]
    else:
        encoded_receipts = [content]

report = validate_chain(encoded_receipts)

output = {
    "result": "ok" if report.valid else "violations_found",
    "receipt_count": report.receipt_count,
    "violations": [
        {"index": v.index, "kind": v.kind.name, "detail": v.detail}
        for v in report.violations
    ],
}
print(json.dumps(output, indent=2))
sys.exit(0 if report.valid else 1)
PYEOF
