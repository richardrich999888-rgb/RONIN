"""
transparency/store.py — Append-only batch store + log-of-logs (Phase 2, Task 2.4).

Storage layout (single-instance prototype, no replication):

  <base_dir>/
    batches/
      <batch_id_hex>.cbor      — encoded batch commitment
    log_of_logs/
      entries.log              — length-prefixed append-only log of batch_ids
                                  (same framing as core.log.appender)
      sth.cbor                 — latest signed tree head (sealed after each submit)

log-of-logs Merkle tree is rebuilt in memory from entries.log on each read.
This is fine for a prototype; production would maintain an incremental tree.
"""

from __future__ import annotations

import hashlib
import os
import struct
import time
from pathlib import Path
from typing import Optional

import cbor2

from core.identity.signer import Signer
from core.merkle.tree import MerkleTree

_LEN_FMT = ">I"
_LEN_SIZE = 4

STH_VERSION = 1


def _sha3(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


class BatchStore:
    """
    Append-only store for batch commitments.

    Maintains a log-of-logs Merkle tree over batch_ids.
    After each submit, a new signed tree head (STH) is written.
    """

    def __init__(self, base_dir: str | Path, service_signer: Signer) -> None:
        self._base = Path(base_dir)
        self._signer = service_signer
        self._batches_dir = self._base / "batches"
        self._lol_dir = self._base / "log_of_logs"
        self._batches_dir.mkdir(parents=True, exist_ok=True)
        self._lol_dir.mkdir(parents=True, exist_ok=True)

    # ── Submission ────────────────────────────────────────────────────────────

    def submit(self, commitment_dict: dict) -> dict:
        """
        Store a batch commitment and return a server-side inclusion proof
        (position in log-of-logs and the new STH).

        Raises ValueError if the commitment is malformed or signature fails.
        """
        self._validate_commitment(commitment_dict)

        batch_id = bytes(commitment_dict["batch_id"])
        batch_id_hex = batch_id.hex()

        # Write the batch file (idempotent: second submit of same batch_id
        # is a no-op; the log-of-logs append is skipped if already present).
        batch_path = self._batches_dir / f"{batch_id_hex}.cbor"
        is_new = not batch_path.exists()
        if is_new:
            batch_path.write_bytes(cbor2.dumps(commitment_dict, canonical=True))
            self._append_to_log(batch_id)

        # Build current tree and STH.
        batch_ids = self._load_batch_ids()
        tree = MerkleTree(batch_ids)
        sth = self._build_sth(tree, len(batch_ids))
        self._write_sth(sth)

        # Inclusion proof for this batch in the log-of-logs.
        idx = next(i for i, b in enumerate(batch_ids) if b == batch_id)
        from core.merkle.tree import InclusionProof, verify_inclusion_proof
        proof = tree.inclusion_proof(idx)

        return {
            "status":         "accepted",
            "batch_id":       batch_id,
            "log_index":      idx,
            "inclusion_proof": proof.to_dict(),
            "sth":            sth,
        }

    # ── Retrieval ─────────────────────────────────────────────────────────────

    def get_batch(self, batch_id_hex: str) -> Optional[dict]:
        """Return the stored commitment dict, or None if not found."""
        path = self._batches_dir / f"{batch_id_hex}.cbor"
        if not path.exists():
            return None
        return cbor2.loads(path.read_bytes())

    def get_sth(self) -> Optional[dict]:
        """Return the latest signed tree head dict, or None if no batches yet."""
        path = self._lol_dir / "sth.cbor"
        if not path.exists():
            return None
        return cbor2.loads(path.read_bytes())

    # ── Internal helpers ──────────────────────────────────────────────────────

    def _validate_commitment(self, d: dict) -> None:
        from core.merkle.batch import verify_batch_signature
        required = {
            "batch_id", "start_seq", "end_seq", "root_hash",
            "prev_batch_root", "signed_at", "signer_id", "signature",
        }
        missing = required - d.keys()
        if missing:
            raise ValueError(f"Malformed commitment: missing fields {missing}")
        if not verify_batch_signature(d):
            raise ValueError("Batch commitment signature verification failed")

    def _append_to_log(self, batch_id: bytes) -> None:
        log_path = self._lol_dir / "entries.log"
        frame = struct.pack(_LEN_FMT, len(batch_id)) + batch_id
        fd = os.open(
            str(log_path),
            os.O_WRONLY | os.O_CREAT | os.O_APPEND,
            0o644,
        )
        try:
            os.write(fd, frame)
        finally:
            os.close(fd)

    def _load_batch_ids(self) -> list[bytes]:
        log_path = self._lol_dir / "entries.log"
        if not log_path.exists():
            return []
        ids = []
        with open(log_path, "rb") as fh:
            while True:
                header = fh.read(_LEN_SIZE)
                if len(header) < _LEN_SIZE:
                    break
                (length,) = struct.unpack(_LEN_FMT, header)
                body = fh.read(length)
                if len(body) < length:
                    break
                ids.append(body)
        return ids

    def _build_sth(self, tree: MerkleTree, tree_size: int) -> dict:
        sth: dict = {
            "sth_version":   STH_VERSION,
            "tree_size":     tree_size,
            "root_hash":     tree.root,
            "timestamp_ns":  time.time_ns(),
            "signer_id":     self._signer.signer_id,
            "signature":     bytes(64),
        }
        body = cbor2.dumps(
            {k: v for k, v in sth.items() if k != "signature"},
            canonical=True,
        )
        sth["signature"] = self._signer.sign(body)
        return sth

    def _write_sth(self, sth: dict) -> None:
        path = self._lol_dir / "sth.cbor"
        path.write_bytes(cbor2.dumps(sth, canonical=True))


def verify_sth(sth: dict) -> bool:
    """Verify a signed tree head using the embedded signer_id (service key)."""
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        pub = Ed25519PublicKey.from_public_bytes(bytes(sth["signer_id"]))
        body = cbor2.dumps(
            {k: v for k, v in sth.items() if k != "signature"},
            canonical=True,
        )
        pub.verify(bytes(sth["signature"]), body)
        return True
    except Exception:
        return False
