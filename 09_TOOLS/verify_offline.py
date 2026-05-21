#!/usr/bin/env python3
"""
verify_offline.py — Verify a KAIRON KTS v1 artifact offline.

Depends only on pynacl (Ed25519) and the Python standard library.
No KAIRON account, no API key, no network connection required.

Usage:
    python3 verify_offline.py <artifact.json> <public_key_hex>

    artifact.json    — KTS v1 JSON artifact (from POST /v1/trust or GET /v1/verify)
    public_key_hex   — 64-char hex-encoded Ed25519 public key
                       (obtain from: GET https://kvs.kairon.vanian.tech/v1/keys)

Exit codes:
    0 — verified
    1 — verification failed (see output for reason)
    2 — usage error

Example:
    python3 verify_offline.py response.json 3b6a27bcceb6a42d...

Install dependencies:
    pip install pynacl
"""

import hashlib
import json
import sys
from datetime import datetime, timezone

try:
    from nacl.signing import VerifyKey
    from nacl.exceptions import BadSignatureError
except ImportError:
    print(
        "ERROR: pynacl is not installed. Run: pip install pynacl",
        file=sys.stderr,
    )
    sys.exit(2)


def sha256_hex(s: str) -> str:
    return hashlib.sha256(s.encode()).hexdigest()


def build_canonical_payload(
    version: str,
    content_hash: str,
    decision_hash: str,
    proof_hash: str,
    trace_id: str,
    chain_position: int,
) -> str:
    """
    Build the domain-separated canonical payload that Gateway signs.

    MUST match contracts/types.rs :: build_canonical_signing_payload exactly.
    Format: KTSv1|{version}|{content_hash}|{decision_hash}|{proof_hash}|{trace_id}|{chain_position}
    """
    return f"KTSv1|{version}|{content_hash}|{decision_hash}|{proof_hash}|{trace_id}|{chain_position}"


def verify(artifact: dict, pubkey_hex: str) -> dict:
    """
    Run 5 verification checks on a KTS v1 artifact.

    Returns a dict with keys: verified, signature_valid, proof_hash_valid,
    decision_hash_format_ok, temporal_valid, content_hash_format_ok, details.
    """
    results = {
        "verified": False,
        "signature_valid": False,
        "proof_hash_valid": False,
        "decision_hash_format_ok": False,
        "temporal_valid": False,
        "content_hash_format_ok": False,
        "details": {},
    }

    # ── Navigate to the KTS sub-object (accept both wrapped and flat artifacts) ──
    kts = artifact.get("kts") or artifact

    proof = kts.get("proof", {})
    audit = kts.get("audit", {})
    version = kts.get("version", "1.0")

    content_hash = proof.get("content_hash", "")
    decision_hash = proof.get("decision_hash", "")
    proof_hash = proof.get("proof_hash", "")
    signature_b64 = proof.get("signature", "")
    trace_id = audit.get("trace_id", "")
    timestamp_str = audit.get("timestamp", "")
    chain_position = audit.get("chain_position", 0)
    entry_hash = audit.get("entry_hash", "")

    # ── Check 1: Signature validity ───────────────────────────────────────────
    try:
        import base64
        sig_bytes = base64.b64decode(signature_b64)
        canonical = build_canonical_payload(
            version, content_hash, decision_hash, proof_hash, trace_id, chain_position
        )
        vk = VerifyKey(bytes.fromhex(pubkey_hex))
        vk.verify(canonical.encode(), sig_bytes)
        results["signature_valid"] = True
        results["details"]["signature"] = "ok"
    except BadSignatureError:
        results["details"]["signature"] = "INVALID: signature does not match canonical payload"
    except Exception as e:
        results["details"]["signature"] = f"ERROR: {e}"

    # ── Check 2: Proof hash chain ─────────────────────────────────────────────
    proof_input = f"{content_hash}|{decision_hash}|{trace_id}|{timestamp_str}|{chain_position}|{entry_hash}"
    expected_proof_hash = sha256_hex(proof_input)
    if expected_proof_hash == proof_hash:
        results["proof_hash_valid"] = True
        results["details"]["proof_hash"] = "ok"
    else:
        results["details"]["proof_hash"] = (
            f"INVALID: expected {expected_proof_hash}, got {proof_hash}"
        )

    # ── Check 3: Decision hash format ─────────────────────────────────────────
    # Decision hash must be a valid 64-char hex SHA-256 digest.
    if len(decision_hash) == 64 and all(c in "0123456789abcdef" for c in decision_hash):
        results["decision_hash_format_ok"] = True
        results["details"]["decision_hash_format"] = "ok"
    else:
        results["details"]["decision_hash_format"] = (
            f"INVALID: decision_hash must be 64 hex chars, got {len(decision_hash)}"
        )

    # ── Check 4: Temporal validity ────────────────────────────────────────────
    MAX_FUTURE_SKEW_SECS = 300
    try:
        ts = datetime.fromisoformat(timestamp_str.replace("Z", "+00:00"))
        now = datetime.now(timezone.utc)
        skew = (ts - now).total_seconds()
        if skew <= MAX_FUTURE_SKEW_SECS:
            results["temporal_valid"] = True
            results["details"]["temporal"] = "ok"
        else:
            results["details"]["temporal"] = (
                f"INVALID: timestamp is {skew:.0f}s in the future (max: {MAX_FUTURE_SKEW_SECS}s)"
            )
    except ValueError as e:
        results["details"]["temporal"] = f"ERROR parsing timestamp: {e}"

    # ── Check 5: Content hash format ──────────────────────────────────────────
    if len(content_hash) == 64 and all(c in "0123456789abcdef" for c in content_hash):
        results["content_hash_format_ok"] = True
        results["details"]["content_hash_format"] = "ok"
    else:
        results["details"]["content_hash_format"] = (
            f"INVALID: content_hash must be 64 hex chars, got {len(content_hash)}"
        )

    # ── Overall result ────────────────────────────────────────────────────────
    results["verified"] = (
        results["signature_valid"]
        and results["proof_hash_valid"]
        and results["decision_hash_format_ok"]
        and results["temporal_valid"]
        and results["content_hash_format_ok"]
    )

    return results


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2

    artifact_path = sys.argv[1]
    pubkey_hex = sys.argv[2]

    try:
        with open(artifact_path) as f:
            artifact = json.load(f)
    except FileNotFoundError:
        print(f"ERROR: file not found: {artifact_path}", file=sys.stderr)
        return 2
    except json.JSONDecodeError as e:
        print(f"ERROR: invalid JSON in {artifact_path}: {e}", file=sys.stderr)
        return 2

    if len(pubkey_hex) != 64:
        print(
            f"ERROR: public_key_hex must be 64 hex chars (got {len(pubkey_hex)})",
            file=sys.stderr,
        )
        return 2

    result = verify(artifact, pubkey_hex)
    print(json.dumps(result, indent=2))
    return 0 if result["verified"] else 1


if __name__ == "__main__":
    sys.exit(main())
