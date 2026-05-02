"""
core/log/head.py — Signed daily head pointer (Phase 2, Task 2.2).

The head pointer is a small signed record committed once per day (or
on-demand) that records:
  - The receipt hash of the latest receipt in the log.
  - The count of receipts seen so far.
  - The signing day (UTC date string YYYY-MM-DD).
  - A SHA3-256 commitment over all receipt hashes in order (chain digest).
  - Signature from the node identity key.

Wire format (deterministic CBOR, canonical=True):
  {
    "head_version":  1          (uint)
    "day":           str        "YYYY-MM-DD"
    "receipt_count": uint       total receipts on this day
    "latest_hash":   bytes(32)  SHA3-256 of the last canonical receipt body
    "chain_digest":  bytes(32)  SHA3-256( latest_hash_0 ‖ ... ‖ latest_hash_N )
    "signer_id":     bytes(32)  Ed25519 public key
    "timestamp_ns":  uint
    "signature":     bytes(64)  Ed25519 sig over canonical body (excl. signature)
  }
"""

from __future__ import annotations

import hashlib
import time
from datetime import date
from pathlib import Path
from typing import Optional

import cbor2

from core.identity.signer import Signer

HEAD_VERSION = 1


def _sha3_256(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _canonical_body(head: dict) -> bytes:
    body = {k: v for k, v in head.items() if k != "signature"}
    return cbor2.dumps(body, canonical=True)


def build_head_pointer(
    day: date,
    receipt_hashes: list[bytes],
    signer: Signer,
    *,
    timestamp_ns: Optional[int] = None,
) -> dict:
    """
    Build and sign a head pointer for *day* given the ordered list of receipt
    hashes (SHA3-256 of each canonical receipt body).
    """
    if not receipt_hashes:
        raise ValueError("Cannot build head pointer over an empty log")
    for rh in receipt_hashes:
        if len(rh) != 32:
            raise ValueError("Each receipt hash must be 32 bytes")

    if timestamp_ns is None:
        timestamp_ns = time.time_ns()

    chain_digest = _sha3_256(b"".join(receipt_hashes))

    head: dict = {
        "head_version":  HEAD_VERSION,
        "day":           day.isoformat(),
        "receipt_count": len(receipt_hashes),
        "latest_hash":   receipt_hashes[-1],
        "chain_digest":  chain_digest,
        "signer_id":     signer.signer_id,
        "timestamp_ns":  timestamp_ns,
        "signature":     bytes(64),
    }
    body = _canonical_body(head)
    head["signature"] = signer.sign(body)
    return head


def encode_head_pointer(head: dict) -> bytes:
    return cbor2.dumps(head, canonical=True)


def decode_head_pointer(data: bytes) -> dict:
    try:
        h = cbor2.loads(data)
    except Exception as exc:
        raise ValueError(f"CBOR decode failed: {exc}") from exc
    if not isinstance(h, dict):
        raise ValueError("Head pointer must decode to a CBOR map")
    required = {
        "head_version", "day", "receipt_count", "latest_hash",
        "chain_digest", "signer_id", "timestamp_ns", "signature",
    }
    missing = required - h.keys()
    if missing:
        raise ValueError(f"Missing head pointer fields: {missing}")
    if h["head_version"] != HEAD_VERSION:
        raise ValueError(f"head_version must be {HEAD_VERSION}")
    return h


def verify_head_pointer(head: dict) -> bool:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        pub = Ed25519PublicKey.from_public_bytes(bytes(head["signer_id"]))
        body = _canonical_body(head)
        pub.verify(bytes(head["signature"]), body)
        return True
    except Exception:
        return False


def write_head_pointer(
    head: dict,
    base_dir: str | Path,
    day: date,
) -> Path:
    """Write the encoded head pointer to var/log/receipts/YYYY/MM/DD/head.cbor."""
    from core.log.appender import _log_dir
    log_dir = _log_dir(base_dir, day)
    log_dir.mkdir(parents=True, exist_ok=True)
    path = log_dir / "head.cbor"
    path.write_bytes(encode_head_pointer(head))
    return path


def read_head_pointer(base_dir: str | Path, day: date) -> Optional[dict]:
    """Read and decode the head pointer for a given day, or None if absent."""
    from core.log.appender import _log_dir
    path = _log_dir(base_dir, day) / "head.cbor"
    if not path.exists():
        return None
    return decode_head_pointer(path.read_bytes())


# Keep re-exported name
HeadPointer = dict
