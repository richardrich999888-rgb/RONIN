#!/usr/bin/env bash
# replay_check.sh — replay a receipt and verify all hashes
# Usage: ./scripts/replay_check.sh <receipt-cbor> <input-bundle>
#   receipt-cbor:  path to a raw CBOR receipt file
#   input-bundle:  path to a UTF-8 text file containing the original input
# Exit: 0 = ok, 1 = mismatch, 2 = refused, 3 = error

set -euo pipefail

RCVA_ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ $# -lt 2 ]; then
    echo "Usage: $0 <receipt-cbor> <input-bundle>" >&2
    exit 3
fi

RECEIPT="$1"
INPUT_BUNDLE="$2"
MODEL="${RCVA_ROOT}/workload/prism_heuristic.py"

echo "=== RCVA Replay Check ===" >&2
echo "Receipt:  $RECEIPT" >&2
echo "Input:    $INPUT_BUNDLE" >&2
echo "Model:    $MODEL" >&2

python3 "${RCVA_ROOT}/replay" "$RECEIPT" "$INPUT_BUNDLE" "$MODEL"
EXIT=$?

case $EXIT in
    0) echo "=== REPLAY: OK ===" >&2 ;;
    1) echo "=== REPLAY: MISMATCH ===" >&2 ;;
    2) echo "=== REPLAY: REFUSED ===" >&2 ;;
    *) echo "=== REPLAY: ERROR (exit $EXIT) ===" >&2 ;;
esac

exit $EXIT
