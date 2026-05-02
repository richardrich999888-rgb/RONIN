#!/usr/bin/env python3
"""
verify_receipt.py — Inclusion Proof Verifier CLI (Phase 2, Task 2.5).

Usage:
    python3 verify_receipt.py \\
        --receipt     <path/to/receipt.cbor>       \\
        --batch       <path/to/batch.cbor>         \\
        --proof       <path/to/proof.json>         \\
        [--sth        <path/to/sth.cbor>]          \\
        [--sth-proof  <path/to/sth_proof.json>]

Exit codes:
    0   verified
    1   failed (structured reason printed to stdout as JSON)
    2   usage error

The tool is self-contained: only the standard library plus `cryptography`
and `cbor2` (both pinned in runtime/reference/requirements.txt) are needed.
No access to the node or the developer's environment is required.
See docs/verifier_cli.md for a one-page usage guide.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path
from typing import Optional

import cbor2
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey


# ── Crypto helpers ────────────────────────────────────────────────────────────

def _sha3(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _ed25519_verify(pubkey_bytes: bytes, message: bytes, signature: bytes) -> bool:
    try:
        pub = Ed25519PublicKey.from_public_bytes(bytes(pubkey_bytes))
        pub.verify(bytes(signature), message)
        return True
    except Exception:
        return False


# ── Receipt verification ──────────────────────────────────────────────────────

def _verify_receipt_signature(receipt: dict) -> tuple[bool, str]:
    """Verify the Ed25519 signature on the receipt body."""
    required = {
        "schema_version", "receipt_id", "prev_hash", "input_hash",
        "model_hash", "runtime_hash", "output_hash", "timestamp_ns",
        "monotonic_ns", "signer_id", "signature",
    }
    missing = required - receipt.keys()
    if missing:
        return False, f"receipt missing fields: {missing}"

    body = {k: bytes(v) if isinstance(v, (bytes, bytearray)) else v
            for k, v in receipt.items() if k != "signature"}
    body_cbor = cbor2.dumps(body, canonical=True)

    ok = _ed25519_verify(receipt["signer_id"], body_cbor, receipt["signature"])
    if not ok:
        return False, "receipt Ed25519 signature verification failed"
    return True, "ok"


def _receipt_hash(receipt: dict) -> bytes:
    body = {k: bytes(v) if isinstance(v, (bytes, bytearray)) else v
            for k, v in receipt.items() if k != "signature"}
    return _sha3(cbor2.dumps(body, canonical=True))


# ── Merkle inclusion proof verification ──────────────────────────────────────

_LEAF_PREFIX     = b"\x00"
_INTERNAL_PREFIX = b"\x01"


def _leaf_hash(value: bytes) -> bytes:
    return _sha3(_LEAF_PREFIX + value)


def _internal_hash(left: bytes, right: bytes) -> bytes:
    return _sha3(_INTERNAL_PREFIX + left + right)


def _verify_inclusion(leaf_value: bytes, proof: dict, expected_root: bytes) -> tuple[bool, str]:
    """
    Verify an RFC 6962-style inclusion proof.

    proof dict: {"leaf_index": int, "leaf_count": int, "root": bytes,
                 "path": [{"hash": bytes, "side": "left"|"right"}, ...]}
    """
    try:
        current = _leaf_hash(leaf_value)
        for step in proof.get("path", []):
            sibling = bytes(step["hash"])
            side = step["side"]
            if side == "right":
                current = _internal_hash(current, sibling)
            elif side == "left":
                current = _internal_hash(sibling, current)
            else:
                return False, f"invalid path side: {side!r}"
        if current != expected_root:
            return False, (
                f"computed root {current.hex()} does not match "
                f"expected root {expected_root.hex()}"
            )
        return True, "ok"
    except Exception as exc:
        return False, f"inclusion proof verification error: {exc}"


# ── Batch commitment signature verification ───────────────────────────────────

def _verify_batch(batch: dict) -> tuple[bool, str]:
    required = {
        "batch_id", "start_seq", "end_seq", "root_hash",
        "prev_batch_root", "signed_at", "signer_id", "signature",
    }
    missing = required - batch.keys()
    if missing:
        return False, f"batch missing fields: {missing}"

    body = {k: v for k, v in batch.items() if k != "signature"}
    body_cbor = cbor2.dumps(body, canonical=True)
    ok = _ed25519_verify(batch["signer_id"], body_cbor, batch["signature"])
    if not ok:
        return False, "batch commitment Ed25519 signature verification failed"
    return True, "ok"


# ── STH verification ──────────────────────────────────────────────────────────

def _verify_sth(sth: dict) -> tuple[bool, str]:
    required = {"sth_version", "tree_size", "root_hash", "timestamp_ns", "signer_id", "signature"}
    missing = required - sth.keys()
    if missing:
        return False, f"STH missing fields: {missing}"

    body = {k: v for k, v in sth.items() if k != "signature"}
    body_cbor = cbor2.dumps(body, canonical=True)
    ok = _ed25519_verify(sth["signer_id"], body_cbor, sth["signature"])
    if not ok:
        return False, "STH Ed25519 signature verification failed"
    return True, "ok"


# ── Proof file loading ────────────────────────────────────────────────────────

def _load_proof_json(path: Path) -> dict:
    """Load a proof JSON file, converting hex strings to bytes where needed."""
    raw = json.loads(path.read_text())
    # Convert hex-encoded fields back to bytes.
    if "root" in raw and isinstance(raw["root"], str):
        raw["root"] = bytes.fromhex(raw["root"])
    if "path" in raw:
        for step in raw["path"]:
            if isinstance(step.get("hash"), str):
                step["hash"] = bytes.fromhex(step["hash"])
    return raw


# ── Main verification flow ────────────────────────────────────────────────────

def verify(
    receipt_path: Path,
    batch_path: Path,
    proof_path: Path,
    sth_path: Optional[Path] = None,
    sth_proof_path: Optional[Path] = None,
) -> dict:
    """
    Run all verification steps and return a structured result dict:
      {"verified": bool, "steps": [{step, ok, detail}, ...], "reason": str}
    """
    steps = []
    failed = False

    def step(name: str, ok: bool, detail: str) -> None:
        nonlocal failed
        steps.append({"step": name, "ok": ok, "detail": detail})
        if not ok:
            failed = True

    # ── Step 1: load receipt ──────────────────────────────────────────────────
    try:
        receipt = cbor2.loads(receipt_path.read_bytes())
    except Exception as exc:
        step("load_receipt", False, f"CBOR decode failed: {exc}")
        return _result(False, steps)

    ok, detail = _verify_receipt_signature(receipt)
    step("verify_receipt_signature", ok, detail)
    if not ok:
        return _result(False, steps)

    rh = _receipt_hash(receipt)
    step("compute_receipt_hash", True, rh.hex())

    # ── Step 2: load batch commitment ─────────────────────────────────────────
    try:
        batch = cbor2.loads(batch_path.read_bytes())
    except Exception as exc:
        step("load_batch", False, f"CBOR decode failed: {exc}")
        return _result(False, steps)

    ok, detail = _verify_batch(batch)
    step("verify_batch_signature", ok, detail)
    if not ok:
        return _result(False, steps)

    # ── Step 3: verify receipt hash appears in Merkle tree root ───────────────
    try:
        proof = _load_proof_json(proof_path)
    except Exception as exc:
        step("load_proof", False, f"Proof load failed: {exc}")
        return _result(False, steps)

    batch_root = bytes(batch["root_hash"])
    ok, detail = _verify_inclusion(rh, proof, batch_root)
    step("verify_inclusion_proof", ok, detail)

    # ── Step 4 (optional): verify batch in transparency log STH ───────────────
    if sth_path is not None:
        try:
            sth = cbor2.loads(sth_path.read_bytes())
        except Exception as exc:
            step("load_sth", False, f"STH load failed: {exc}")
            return _result(False, steps)

        ok_sth, detail_sth = _verify_sth(sth)
        step("verify_sth_signature", ok_sth, detail_sth)

        if ok_sth and sth_proof_path is not None:
            try:
                sth_proof = _load_proof_json(sth_proof_path)
            except Exception as exc:
                step("load_sth_proof", False, f"STH proof load failed: {exc}")
                return _result(False, steps)

            batch_id = bytes(batch["batch_id"])
            sth_root = bytes(sth["root_hash"])
            ok_sp, detail_sp = _verify_inclusion(batch_id, sth_proof, sth_root)
            step("verify_batch_in_sth", ok_sp, detail_sp)

    verified = not failed and all(s["ok"] for s in steps)
    return _result(verified, steps)


def _result(verified: bool, steps: list) -> dict:
    failing = [s for s in steps if not s["ok"]]
    reason = "all checks passed" if verified else f"failed: {failing[0]['step']}: {failing[0]['detail']}"
    return {"verified": verified, "steps": steps, "reason": reason}


# ── CLI ───────────────────────────────────────────────────────────────────────

def main() -> None:
    parser = argparse.ArgumentParser(
        description="Verifiable AI Decision Infrastructure — Receipt Verifier CLI"
    )
    parser.add_argument("--receipt",    required=True,  help="Path to receipt.cbor")
    parser.add_argument("--batch",      required=True,  help="Path to batch commitment CBOR")
    parser.add_argument("--proof",      required=True,  help="Path to node-side inclusion proof JSON")
    parser.add_argument("--sth",        default=None,   help="(optional) Path to transparency log STH CBOR")
    parser.add_argument("--sth-proof",  default=None,   help="(optional) Path to server-side inclusion proof JSON")
    args = parser.parse_args()

    result = verify(
        receipt_path  = Path(args.receipt),
        batch_path    = Path(args.batch),
        proof_path    = Path(args.proof),
        sth_path      = Path(args.sth)       if args.sth       else None,
        sth_proof_path= Path(args.sth_proof) if args.sth_proof else None,
    )

    print(json.dumps(result, indent=2, default=lambda x: x.hex() if isinstance(x, bytes) else x))
    sys.exit(0 if result["verified"] else 1)


if __name__ == "__main__":
    main()
