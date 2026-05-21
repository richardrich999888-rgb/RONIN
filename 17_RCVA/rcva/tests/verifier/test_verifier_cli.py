"""
tests/verifier/test_verifier_cli.py — Task 2.5 acceptance tests.

Checks:
  - CLI verifies a valid receipt + batch + inclusion proof, returns verified=True.
  - CLI rejects a tampered receipt (wrong signature), returns verified=False.
  - CLI rejects a tampered proof, returns verified=False.
  - CLI rejects a tampered batch commitment, returns verified=False.
  - Full end-to-end with STH + server-side proof verifies.
  - docs/verifier_cli.md exists and is one page or less.
"""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
from pathlib import Path

import cbor2
import pytest

from core.identity import load_or_create_software_key
from core.merkle.batch import build_batch_commitment, encode_batch_commitment
from core.merkle.tree import MerkleTree, verify_inclusion_proof, InclusionProof
from core.receipt.schema import (
    GENESIS_PREV_HASH,
    build_receipt,
    encode_receipt,
    receipt_hash as compute_receipt_hash,
)
from transparency.store import BatchStore, verify_sth
from transparency.server import TransparencyApp

_DUMMY32 = bytes(32)
_CLI = Path(__file__).parent.parent.parent / "verify_receipt.py"


def _make_receipt(signer, i=0):
    r = build_receipt(
        prev_hash=GENESIS_PREV_HASH,
        input_hash=hashlib.sha3_256(str(i).encode()).digest(),
        model_hash=_DUMMY32,
        runtime_hash=_DUMMY32,
        output_hash=_DUMMY32,
        signer_id=signer.signer_id,
        sign_fn=signer.sign,
        receipt_id=i.to_bytes(16, "big"),
        timestamp_ns=i + 1,
        monotonic_ns=i + 1,
    )
    return r, encode_receipt(r)


def _proof_to_json_file(proof: InclusionProof, path: Path) -> None:
    d = {
        "leaf_index": proof.leaf_index,
        "leaf_count": proof.leaf_count,
        "root":       proof.root.hex(),
        "path": [
            {"hash": h.hex(), "side": s}
            for h, s in proof.path
        ],
    }
    path.write_text(json.dumps(d))


def _run_cli(*args) -> tuple[int, dict]:
    result = subprocess.run(
        [sys.executable, str(_CLI)] + list(args),
        capture_output=True, text=True,
    )
    try:
        out = json.loads(result.stdout)
    except Exception:
        out = {"raw_stdout": result.stdout, "raw_stderr": result.stderr}
    return result.returncode, out


# ── Fixtures ─────────────────────────────────────────────────────────────────

def _setup(tmp_path, n_receipts=10, target=3):
    """Return (receipt_cbor_path, batch_cbor_path, proof_json_path, signer, batch)."""
    signer = load_or_create_software_key(tmp_path / "node.pem")

    receipts = []
    hashes = []
    for i in range(n_receipts):
        r, enc = _make_receipt(signer, i)
        receipts.append(enc)
        hashes.append(compute_receipt_hash(r))

    batch = build_batch_commitment(hashes, 0, signer, signed_at=1)

    receipt_path = tmp_path / "receipt.cbor"
    receipt_path.write_bytes(receipts[target])

    batch_path = tmp_path / "batch.cbor"
    batch_path.write_bytes(encode_batch_commitment(batch))

    proof = batch.tree.inclusion_proof(target)
    proof_path = tmp_path / "proof.json"
    _proof_to_json_file(proof, proof_path)

    return receipt_path, batch_path, proof_path, signer, batch


# ── Tests ─────────────────────────────────────────────────────────────────────

class TestVerifierCLI:

    def test_valid_receipt_exits_0(self, tmp_path):
        receipt_path, batch_path, proof_path, *_ = _setup(tmp_path)
        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 0, out
        assert out["verified"] is True

    def test_tampered_receipt_exits_1(self, tmp_path):
        receipt_path, batch_path, proof_path, *_ = _setup(tmp_path)
        # Flip a byte inside the receipt CBOR.
        data = bytearray(receipt_path.read_bytes())
        data[-10] ^= 0xFF
        receipt_path.write_bytes(bytes(data))
        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 1
        assert out["verified"] is False

    def test_wrong_receipt_for_proof_exits_1(self, tmp_path):
        """Proof was built for receipt[3]; submit receipt[0] instead."""
        signer = load_or_create_software_key(tmp_path / "node.pem")
        hashes = []
        receipts_enc = []
        for i in range(10):
            r, enc = _make_receipt(signer, i)
            receipts_enc.append(enc)
            hashes.append(compute_receipt_hash(r))

        batch = build_batch_commitment(hashes, 0, signer, signed_at=1)

        # proof is for index 3, but we submit receipt[0]
        receipt_path = tmp_path / "receipt.cbor"
        receipt_path.write_bytes(receipts_enc[0])
        batch_path = tmp_path / "batch.cbor"
        batch_path.write_bytes(encode_batch_commitment(batch))
        proof_path = tmp_path / "proof.json"
        _proof_to_json_file(batch.tree.inclusion_proof(3), proof_path)

        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 1
        assert out["verified"] is False

    def test_tampered_proof_exits_1(self, tmp_path):
        receipt_path, batch_path, proof_path, *_ = _setup(tmp_path)
        # Corrupt the proof by flipping a bit in the first path hash.
        proof = json.loads(proof_path.read_text())
        if proof["path"]:
            h = bytearray(bytes.fromhex(proof["path"][0]["hash"]))
            h[0] ^= 0xFF
            proof["path"][0]["hash"] = bytes(h).hex()
        else:
            # Single-leaf tree has no path; tamper root instead.
            r = bytearray(bytes.fromhex(proof["root"]))
            r[0] ^= 0xFF
            proof["root"] = bytes(r).hex()
        proof_path.write_text(json.dumps(proof))

        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 1
        assert out["verified"] is False

    def test_tampered_batch_signature_exits_1(self, tmp_path):
        receipt_path, batch_path, proof_path, *_ = _setup(tmp_path)
        batch = cbor2.loads(batch_path.read_bytes())
        batch["signature"] = bytes(64)  # zero signature
        batch_path.write_bytes(cbor2.dumps(batch, canonical=True))

        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 1
        assert out["verified"] is False

    def test_full_pipeline_with_sth(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        svc_signer = load_or_create_software_key(tmp_path / "svc.pem")
        store = BatchStore(tmp_path / "store", svc_signer)
        app = TransparencyApp(store)

        # Generate 10 receipts, build batch, submit to transparency log.
        hashes = []
        receipts_enc = []
        for i in range(10):
            r, enc = _make_receipt(signer, i)
            receipts_enc.append(enc)
            hashes.append(compute_receipt_hash(r))

        batch = build_batch_commitment(hashes, 0, signer, signed_at=1)

        import cbor2 as _cbor2
        body = _cbor2.dumps(batch.to_dict(), canonical=True)
        sig = signer.sign(body)
        status, _, resp_body = app.handle(
            "POST", "/v1/batches",
            {"x-node-signature": sig.hex()},
            body,
        )
        assert status == 200
        resp = json.loads(resp_body)

        # Save all artefacts.
        target = 4
        receipt_path = tmp_path / "receipt.cbor"
        receipt_path.write_bytes(receipts_enc[target])

        batch_path = tmp_path / "batch.cbor"
        batch_path.write_bytes(_cbor2.dumps(batch.to_dict(), canonical=True))

        proof_path = tmp_path / "proof.json"
        _proof_to_json_file(batch.tree.inclusion_proof(target), proof_path)

        # Get STH.
        _, _, sth_body = app.handle("GET", "/v1/log/sth", {}, b"")
        sth_path = tmp_path / "sth.cbor"
        sth_path.write_bytes(sth_body)

        # Build server-side inclusion proof (batch in log-of-logs).
        proof_j = resp["inclusion_proof"]
        sth_proof = {
            "leaf_index": proof_j["leaf_index"],
            "leaf_count": proof_j["leaf_count"],
            "root":       proof_j["root"],
            "path":       proof_j["path"],
        }
        sth_proof_path = tmp_path / "sth_proof.json"
        sth_proof_path.write_text(json.dumps(sth_proof))

        rc, out = _run_cli(
            "--receipt",   str(receipt_path),
            "--batch",     str(batch_path),
            "--proof",     str(proof_path),
            "--sth",       str(sth_path),
            "--sth-proof", str(sth_proof_path),
        )
        assert rc == 0, out
        assert out["verified"] is True

    def test_structured_reason_on_failure(self, tmp_path):
        receipt_path, batch_path, proof_path, *_ = _setup(tmp_path)
        # Zero out the receipt signature.
        r = cbor2.loads(receipt_path.read_bytes())
        r["signature"] = bytes(64)
        receipt_path.write_bytes(cbor2.dumps(r, canonical=True))

        rc, out = _run_cli(
            "--receipt", str(receipt_path),
            "--batch",   str(batch_path),
            "--proof",   str(proof_path),
        )
        assert rc == 1
        assert "reason" in out
        assert len(out["reason"]) > 0


# ── Docs check ────────────────────────────────────────────────────────────────

class TestDocs:
    def test_verifier_cli_doc_exists(self):
        doc = Path(__file__).parent.parent.parent / "docs" / "verifier_cli.md"
        assert doc.exists(), f"docs/verifier_cli.md not found at {doc}"

    def test_verifier_cli_doc_is_one_page(self):
        doc = Path(__file__).parent.parent.parent / "docs" / "verifier_cli.md"
        lines = doc.read_text().splitlines()
        # One page ~ 60 lines (generous upper bound for markdown).
        assert len(lines) <= 80, f"verifier_cli.md is {len(lines)} lines — must be one page or less"
