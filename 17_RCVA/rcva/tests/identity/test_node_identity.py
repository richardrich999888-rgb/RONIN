"""
tests/identity/test_node_identity.py — Task 2.1 acceptance tests.

Checks:
  - Software-mode key generation: file created, mode 0600, public key 32 bytes.
  - Load-or-create idempotency: second call loads the same key.
  - Software-mode sign+verify round trip.
  - Hardware-stub raises HardwareUnavailable on sign() and signer_id.
  - load_signer(hardware) raises HardwareUnavailable (node refuses to start).
  - SoftwareSigner and HardwareStubSigner implement the Signer interface.
  - Receipts signed in software mode verify against the node public key.
  - Sidecar build / encode / decode / verify round trip.
  - Sidecar signer_capability distinguishes software from hardware modes.
  - Sidecar commit references the correct receipt_hash.
  - export_public_key writes evidence/NODE_IDENTITY_<host>.pub.
"""

import hashlib
import os
import socket
import stat
import time
from pathlib import Path

import pytest

from core.identity import (
    HardwareStubSigner,
    HardwareUnavailable,
    SOFTWARE_MODE,
    HARDWARE_MODE,
    SoftwareSigner,
    build_sidecar,
    decode_sidecar,
    encode_sidecar,
    export_public_key,
    load_or_create_software_key,
    load_signer,
    verify_sidecar,
)
from core.receipt.schema import (
    GENESIS_PREV_HASH,
    build_receipt,
    canonical_body_bytes,
    receipt_hash,
)


# ── Software mode ────────────────────────────────────────────────────────────

class TestSoftwareMode:
    def test_creates_key_file(self, tmp_path):
        key_path = tmp_path / "node.pem"
        signer = load_or_create_software_key(key_path)
        assert key_path.exists()

    def test_key_file_mode_0600(self, tmp_path):
        key_path = tmp_path / "node.pem"
        load_or_create_software_key(key_path)
        mode = stat.S_IMODE(key_path.stat().st_mode)
        assert mode == 0o600, f"Expected 0600, got {oct(mode)}"

    def test_public_key_is_32_bytes(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        assert len(signer.signer_id) == 32

    def test_load_idempotent(self, tmp_path):
        key_path = tmp_path / "node.pem"
        s1 = load_or_create_software_key(key_path)
        s2 = load_or_create_software_key(key_path)
        assert s1.signer_id == s2.signer_id

    def test_sign_returns_64_bytes(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        sig = signer.sign(b"test payload")
        assert len(sig) == 64

    def test_sign_verify_round_trip(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        msg = b"hello identity"
        sig = signer.sign(msg)
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        pub = Ed25519PublicKey.from_public_bytes(signer.signer_id)
        pub.verify(sig, msg)  # raises on failure

    def test_mode_property(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        assert signer.mode == SOFTWARE_MODE

    def test_load_signer_software(self, tmp_path):
        signer = load_signer(SOFTWARE_MODE, key_path=tmp_path / "node.pem")
        assert isinstance(signer, SoftwareSigner)

    def test_refuses_bad_permissions(self, tmp_path):
        key_path = tmp_path / "node.pem"
        load_or_create_software_key(key_path)
        os.chmod(key_path, 0o644)
        with pytest.raises(PermissionError):
            load_or_create_software_key(key_path)

    def test_receipt_signed_by_software_mode_verifies(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        dummy32 = bytes(32)
        receipt = build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=dummy32,
            model_hash=dummy32,
            runtime_hash=dummy32,
            output_hash=dummy32,
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=bytes(16),
            timestamp_ns=1,
            monotonic_ns=1,
        )
        body = canonical_body_bytes(receipt)
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        pub = Ed25519PublicKey.from_public_bytes(signer.signer_id)
        pub.verify(receipt["signature"], body)  # raises on failure


# ── Hardware stub ────────────────────────────────────────────────────────────

class TestHardwareStub:
    def test_mode_property(self):
        stub = HardwareStubSigner()
        assert stub.mode == HARDWARE_MODE

    def test_sign_raises_hardware_unavailable(self):
        stub = HardwareStubSigner()
        with pytest.raises(HardwareUnavailable):
            stub.sign(b"data")

    def test_signer_id_raises_hardware_unavailable(self):
        stub = HardwareStubSigner()
        with pytest.raises(HardwareUnavailable):
            _ = stub.signer_id

    def test_load_signer_hardware_raises(self):
        with pytest.raises(HardwareUnavailable):
            load_signer(HARDWARE_MODE)

    def test_invalid_mode_raises(self, tmp_path):
        with pytest.raises(ValueError):
            load_signer("bogus_mode", key_path=tmp_path / "k.pem")


# ── Sidecar ──────────────────────────────────────────────────────────────────

class TestSidecar:
    def _signer(self, tmp_path):
        return load_or_create_software_key(tmp_path / "node.pem")

    def test_build_round_trip(self, tmp_path):
        signer = self._signer(tmp_path)
        rh = bytes(range(32))
        sidecar = build_sidecar(rh, signer, timestamp_ns=1_000_000)
        assert verify_sidecar(sidecar)

    def test_signer_capability_software(self, tmp_path):
        signer = self._signer(tmp_path)
        sidecar = build_sidecar(bytes(32), signer, timestamp_ns=1)
        assert sidecar["signer_capability"] == SOFTWARE_MODE

    def test_sidecar_references_receipt_hash(self, tmp_path):
        signer = self._signer(tmp_path)
        rh = hashlib.sha3_256(b"body").digest()
        sidecar = build_sidecar(rh, signer, timestamp_ns=1)
        assert sidecar["receipt_hash"] == rh

    def test_encode_decode_round_trip(self, tmp_path):
        signer = self._signer(tmp_path)
        sidecar = build_sidecar(bytes(32), signer, timestamp_ns=1)
        encoded = encode_sidecar(sidecar)
        decoded = decode_sidecar(encoded)
        assert decoded["receipt_hash"] == sidecar["receipt_hash"]
        assert decoded["signer_id"] == sidecar["signer_id"]
        assert verify_sidecar(decoded)

    def test_tampered_sidecar_fails_verify(self, tmp_path):
        signer = self._signer(tmp_path)
        sidecar = build_sidecar(bytes(32), signer, timestamp_ns=1)
        sidecar["signer_capability"] = "hardware"  # tamper
        assert not verify_sidecar(sidecar)

    def test_wrong_receipt_hash_fails_verify(self, tmp_path):
        signer = self._signer(tmp_path)
        sidecar = build_sidecar(bytes(32), signer, timestamp_ns=1)
        sidecar["receipt_hash"] = bytes(range(32))  # tamper
        assert not verify_sidecar(sidecar)

    def test_sidecar_for_real_receipt(self, tmp_path):
        signer = self._signer(tmp_path)
        dummy32 = bytes(32)
        receipt = build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=dummy32,
            model_hash=dummy32,
            runtime_hash=dummy32,
            output_hash=dummy32,
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=bytes(16),
            timestamp_ns=1,
            monotonic_ns=1,
        )
        rh = receipt_hash(receipt)
        sidecar = build_sidecar(rh, signer, timestamp_ns=2)
        assert sidecar["receipt_hash"] == rh
        assert verify_sidecar(sidecar)

    def test_decode_bad_capability_raises(self, tmp_path):
        signer = self._signer(tmp_path)
        sidecar = build_sidecar(bytes(32), signer, timestamp_ns=1)
        sidecar["signer_capability"] = "quantum"
        import cbor2
        bad_data = cbor2.dumps(sidecar, canonical=True)
        with pytest.raises(ValueError):
            decode_sidecar(bad_data)


# ── Public key export ────────────────────────────────────────────────────────

class TestExportPublicKey:
    def test_exports_to_evidence(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "node.pem")
        evidence_dir = tmp_path / "evidence"
        evidence_dir.mkdir()
        path = export_public_key(signer, str(evidence_dir))
        host = socket.gethostname()
        assert Path(path).name == f"NODE_IDENTITY_{host}.pub"
        content = Path(path).read_text().strip()
        assert content == signer.signer_id.hex()
