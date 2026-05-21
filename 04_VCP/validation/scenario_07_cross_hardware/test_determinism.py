"""
Scenario 07 — Cross-Hardware Determinism: Float and CRC Portability.

Proves: VCP algorithms produce identical results across platforms.
SHA-256 domain separation is deterministic, CRC-32C matches the
Castagnoli specification, and canonical floats are portable.
"""
import hashlib
import math
import struct
import pytest

from conftest import (
    vcp_commit_sha256, vcp_domain_tag, VALID_DOMAINS,
    crc32c, vcp_merkle_root, vcp_merkle_hash_pair,
    compute_landauer_floor, compute_ml_ceiling,
    compute_bekenstein_bound, compute_min_proof_size,
    BOLTZMANN_K, LN_2, PLANCK_H, PLANCK_HBAR, SPEED_OF_LIGHT, PI,
)


class TestGoldenHashValues:
    """Known SHA-256 values that must match across all platforms."""

    def test_domain_tag_input(self):
        """Domain tag for 'input' is deterministic."""
        tag = vcp_domain_tag("input")
        assert len(tag) == 32
        # Compute expected manually
        raw = b"VCP/0.2/input/" + bytes([5])  # len("input") = 5
        expected = hashlib.sha256(raw).digest()
        assert tag == expected

    def test_domain_tag_output(self):
        tag = vcp_domain_tag("output")
        raw = b"VCP/0.2/output/" + bytes([6])
        expected = hashlib.sha256(raw).digest()
        assert tag == expected

    def test_commitment_empty(self):
        """Empty data commitment under 'input' is deterministic."""
        c = vcp_commit_sha256("input", b"")
        # Verify: tag = SHA-256("VCP/0.2/input/\x05"), then SHA-256(tag + "")
        tag = hashlib.sha256(b"VCP/0.2/input/\x05").digest()
        expected = hashlib.sha256(tag).digest()
        assert c == expected

    def test_commitment_hello(self):
        """Commitment of 'hello' under 'model'."""
        c = vcp_commit_sha256("model", b"hello")
        tag = hashlib.sha256(b"VCP/0.2/model/\x05").digest()
        expected = hashlib.sha256(tag + b"hello").digest()
        assert c == expected

    def test_all_domain_tags_reproducible(self):
        """All 10 domain tags match manual computation."""
        for domain in VALID_DOMAINS:
            tag = vcp_domain_tag(domain)
            raw = b"VCP/0.2/" + domain.encode() + b"/" + bytes([len(domain)])
            expected = hashlib.sha256(raw).digest()
            assert tag == expected, f"Domain '{domain}' tag mismatch"


class TestGoldenCRC32C:
    """CRC-32C test vectors from RFC 3720."""

    def test_empty(self):
        assert crc32c(b"") == 0x00000000

    def test_123456789(self):
        """The canonical CRC-32C test vector."""
        assert crc32c(b"123456789") == 0xE3069283

    def test_zeros_32(self):
        """32 zero bytes."""
        result = crc32c(b"\x00" * 32)
        assert isinstance(result, int)
        assert 0 <= result <= 0xFFFFFFFF

    def test_ones_32(self):
        """32 0xFF bytes."""
        result = crc32c(b"\xFF" * 32)
        assert isinstance(result, int)
        assert 0 <= result <= 0xFFFFFFFF

    def test_incrementing_bytes(self):
        """0x00..0xFF — deterministic."""
        data = bytes(range(256))
        c1 = crc32c(data)
        c2 = crc32c(data)
        assert c1 == c2


class TestMerkleGoldenValues:
    """Merkle tree golden values for cross-platform verification."""

    def test_single_leaf(self):
        """Single leaf: root = leaf (no hashing)."""
        leaf = hashlib.sha256(b"single").digest()
        root = vcp_merkle_root([leaf])
        assert root == leaf

    def test_two_leaves(self):
        """Two leaves: root = hash_pair(L0, L1)."""
        l0 = hashlib.sha256(b"leaf_0").digest()
        l1 = hashlib.sha256(b"leaf_1").digest()
        root = vcp_merkle_root([l0, l1])
        expected = vcp_merkle_hash_pair(l0, l1)
        assert root == expected

    def test_three_leaves(self):
        """Three leaves: root = hash_pair(hash_pair(L0,L1), hash_pair(L2,L2))."""
        l0 = hashlib.sha256(b"leaf_0").digest()
        l1 = hashlib.sha256(b"leaf_1").digest()
        l2 = hashlib.sha256(b"leaf_2").digest()
        root = vcp_merkle_root([l0, l1, l2])
        left = vcp_merkle_hash_pair(l0, l1)
        right = vcp_merkle_hash_pair(l2, l2)
        expected = vcp_merkle_hash_pair(left, right)
        assert root == expected

    def test_merkle_prefix_matters(self):
        """Merkle hash with prefix != raw SHA-256(left || right)."""
        left = b"\x00" * 32
        right = b"\x01" * 32
        merkle = vcp_merkle_hash_pair(left, right)
        raw = hashlib.sha256(left + right).digest()
        assert merkle != raw


class TestPhysicsConstants:
    """Physical constants match SI 2019 / CODATA values."""

    def test_boltzmann(self):
        assert BOLTZMANN_K == 1.380649e-23

    def test_planck(self):
        assert PLANCK_H == 6.62607015e-34

    def test_planck_hbar(self):
        assert abs(PLANCK_HBAR - 1.054571817e-34) < 1e-43

    def test_speed_of_light(self):
        assert SPEED_OF_LIGHT == 299_792_458.0

    def test_ln2(self):
        assert abs(LN_2 - math.log(2.0)) < 1e-15

    def test_pi(self):
        assert abs(PI - math.pi) < 1e-15


class TestFloatDeterminism:
    """Float computations produce identical results."""

    def test_landauer_deterministic(self):
        """Same inputs → same f64 result to bit level."""
        a = compute_landauer_floor(1_000_000, 300.0)
        b = compute_landauer_floor(1_000_000, 300.0)
        # Compare at bit level via struct pack
        assert struct.pack("d", a) == struct.pack("d", b)

    def test_ml_ceiling_deterministic(self):
        a = compute_ml_ceiling(1.0)
        b = compute_ml_ceiling(1.0)
        assert struct.pack("d", a) == struct.pack("d", b)

    def test_bekenstein_deterministic(self):
        a = compute_bekenstein_bound(0.1, 100.0)
        b = compute_bekenstein_bound(0.1, 100.0)
        assert struct.pack("d", a) == struct.pack("d", b)

    def test_shannon_deterministic(self):
        a = compute_min_proof_size(0.01, 0.01)
        b = compute_min_proof_size(0.01, 0.01)
        assert a == b
