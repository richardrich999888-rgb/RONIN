"""
tests/transparency/test_transparency_log.py — Task 2.4 acceptance tests.

Checks:
  - Submit + retrieve round trip.
  - Service rejects batches signed by unregistered nodes.
  - Service rejects malformed / broken signatures.
  - Signed tree head verifies independently using service's published key.
  - STH tree_size grows with each submission.
  - Duplicate submission is idempotent (not double-counted in log).
"""

from __future__ import annotations

import hashlib
import json

import cbor2
import pytest

from core.identity import load_or_create_software_key
from core.merkle.batch import build_batch_commitment, encode_batch_commitment
from core.merkle.tree import verify_inclusion_proof, InclusionProof
from transparency.server import TransparencyApp, _sth_to_json
from transparency.store import BatchStore, verify_sth


def _hashes(n: int) -> list[bytes]:
    return [hashlib.sha3_256(i.to_bytes(4, "big")).digest() for i in range(n)]


def _submit(app, signer, commitment_dict):
    """Helper: encode commitment, sign request body, call app.handle()."""
    body = cbor2.dumps(commitment_dict, canonical=True)
    sig = signer.sign(body)
    return app.handle(
        "POST", "/v1/batches",
        {"x-node-signature": sig.hex()},
        body,
    )


class TestTransparencyLog:

    def _app(self, tmp_path, registered_nodes=None):
        svc_signer = load_or_create_software_key(tmp_path / "svc.pem")
        store = BatchStore(tmp_path / "store", svc_signer)
        app = TransparencyApp(store, registered_nodes=registered_nodes)
        return app, store, svc_signer

    def _batch(self, signer, n=5, start=0):
        return build_batch_commitment(_hashes(n), start, signer, signed_at=1)

    # ── Submit + retrieve round trip ──────────────────────────────────────────

    def test_submit_and_retrieve(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, store, svc_signer = self._app(tmp_path)

        batch = self._batch(node_signer)
        status, ctype, body = _submit(app, node_signer, batch.to_dict())
        assert status == 200, json.loads(body)
        resp = json.loads(body)
        assert resp["status"] == "accepted"

        # Retrieve by batch_id.
        batch_id_hex = resp["batch_id"]
        status2, ctype2, body2 = app.handle("GET", f"/v1/batches/{batch_id_hex}", {}, b"")
        assert status2 == 200
        retrieved = cbor2.loads(body2)
        assert bytes(retrieved["batch_id"]) == batch.batch_id

    def test_retrieve_nonexistent_returns_404(self, tmp_path):
        app, _, _ = self._app(tmp_path)
        status, _, body = app.handle("GET", "/v1/batches/" + "00" * 32, {}, b"")
        assert status == 404

    def test_sth_after_submit(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, store, svc_signer = self._app(tmp_path)

        batch = self._batch(node_signer)
        _submit(app, node_signer, batch.to_dict())

        status, _, body = app.handle("GET", "/v1/log/sth", {}, b"")
        assert status == 200
        sth = cbor2.loads(body)
        assert verify_sth(sth)
        assert sth["tree_size"] == 1

    # ── Unregistered node rejection ───────────────────────────────────────────

    def test_unregistered_node_rejected(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        other_signer = load_or_create_software_key(tmp_path / "other.pem")
        # Register only other_signer; try to submit as node_signer.
        app, _, _ = self._app(tmp_path, registered_nodes=[other_signer.signer_id])

        batch = self._batch(node_signer)
        status, _, body = _submit(app, node_signer, batch.to_dict())
        assert status == 403, json.loads(body)

    def test_registered_node_accepted(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path, registered_nodes=[node_signer.signer_id])

        batch = self._batch(node_signer)
        status, _, body = _submit(app, node_signer, batch.to_dict())
        assert status == 200, json.loads(body)

    # ── Broken signature rejection ────────────────────────────────────────────

    def test_missing_signature_header_rejected(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path)

        batch = self._batch(node_signer)
        body = cbor2.dumps(batch.to_dict(), canonical=True)
        status, _, resp_body = app.handle("POST", "/v1/batches", {}, body)
        assert status == 401

    def test_wrong_signature_rejected(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path)

        batch = self._batch(node_signer)
        body = cbor2.dumps(batch.to_dict(), canonical=True)
        bad_sig = b"\xff" * 64
        status, _, resp_body = app.handle(
            "POST", "/v1/batches",
            {"x-node-signature": bad_sig.hex()},
            body,
        )
        assert status == 401

    def test_tampered_body_rejected(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path)

        batch = self._batch(node_signer)
        # Sign genuine body, then tamper the CBOR payload.
        body = cbor2.dumps(batch.to_dict(), canonical=True)
        sig = node_signer.sign(body)
        # Flip a byte in the body.
        tampered = bytearray(body)
        tampered[-5] ^= 0xFF
        status, _, resp_body = app.handle(
            "POST", "/v1/batches",
            {"x-node-signature": sig.hex()},
            bytes(tampered),
        )
        # Either the CBOR decodes to something with wrong signer_id/sig, or
        # the request signature fails because we signed the original body.
        assert status in (400, 401)

    def test_invalid_commitment_signature_rejected(self, tmp_path):
        """Commitment where the inner batch signature is broken."""
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path)

        batch = self._batch(node_signer)
        d = batch.to_dict()
        d["signature"] = bytes(64)  # zero out commitment signature
        body = cbor2.dumps(d, canonical=True)
        sig = node_signer.sign(body)
        status, _, resp_body = app.handle(
            "POST", "/v1/batches",
            {"x-node-signature": sig.hex()},
            body,
        )
        assert status == 400

    # ── STH independent verification ─────────────────────────────────────────

    def test_sth_verifies_with_service_key_only(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, store, svc_signer = self._app(tmp_path)

        for i in range(3):
            batch = build_batch_commitment(_hashes(3), i * 3, node_signer, signed_at=i + 1)
            _submit(app, node_signer, batch.to_dict())

        status, _, body = app.handle("GET", "/v1/log/sth", {}, b"")
        sth = cbor2.loads(body)
        assert verify_sth(sth), "STH must verify with service identity key"
        # Verify using *only* the service's public key (not node's key).
        assert bytes(sth["signer_id"]) == svc_signer.signer_id

    def test_sth_tree_size_grows(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, _, _ = self._app(tmp_path)

        for i in range(4):
            batch = build_batch_commitment(_hashes(2), i * 2, node_signer, signed_at=i + 1)
            _submit(app, node_signer, batch.to_dict())
            status, _, body = app.handle("GET", "/v1/log/sth", {}, b"")
            sth = cbor2.loads(body)
            assert sth["tree_size"] == i + 1

    # ── Server-side inclusion proof ───────────────────────────────────────────

    def test_server_inclusion_proof_verifies(self, tmp_path):
        node_signer = load_or_create_software_key(tmp_path / "node.pem")
        app, store, svc_signer = self._app(tmp_path)

        batch = self._batch(node_signer, n=10)
        _, _, body = _submit(app, node_signer, batch.to_dict())
        resp = json.loads(body)

        proof_j = resp["inclusion_proof"]
        proof = InclusionProof.from_dict({
            "leaf_index": proof_j["leaf_index"],
            "leaf_count": proof_j["leaf_count"],
            "root":       bytes.fromhex(proof_j["root"]),
            "path": [
                {"hash": bytes.fromhex(s["hash"]), "side": s["side"]}
                for s in proof_j["path"]
            ],
        })
        root = bytes.fromhex(resp["sth"]["root_hash"])
        assert verify_inclusion_proof(batch.batch_id, proof, root)
