"""
Scenario 04 — Adversarial Attack Resistance: Forgery Attempts.

Proves: VCP commitments resist forgery, replay, and tampering.
Domain separation prevents cross-context hash collisions.
"""
import hashlib
import os
import struct
import pytest

from conftest import (
    vcp_commit_sha256, vcp_verify_commitment, vcp_domain_tag,
    vcp_merkle_root, vcp_merkle_proof, vcp_verify_merkle_proof,
    VALID_DOMAINS, VCPFrame, crc32c,
)


class TestCommitmentForgery:
    """Adversary tries to forge a commitment without knowing the data."""

    def test_preimage_resistance(self):
        """Cannot find data that produces a target commitment."""
        target = vcp_commit_sha256("input", b"secret_data")
        # Adversary tries random data — none should match
        for i in range(1000):
            guess = os.urandom(32)
            forged = vcp_commit_sha256("input", guess)
            assert forged != target

    def test_second_preimage_resistance(self):
        """Cannot find different data with the same commitment."""
        data = b"original_ai_output"
        commitment = vcp_commit_sha256("output", data)
        for i in range(1000):
            altered = data + struct.pack("<I", i)
            assert vcp_commit_sha256("output", altered) != commitment

    def test_domain_separation_prevents_collision(self):
        """Same data under all 10 domains → 10 distinct commitments."""
        data = b"cross_domain_test"
        commitments = set()
        for domain in VALID_DOMAINS:
            c = vcp_commit_sha256(domain, data)
            commitments.add(c)
        assert len(commitments) == len(VALID_DOMAINS)

    def test_domain_tags_unique(self):
        """All domain tags are distinct 32-byte values."""
        tags = set()
        for domain in VALID_DOMAINS:
            tag = vcp_domain_tag(domain)
            assert len(tag) == 32
            tags.add(tag)
        assert len(tags) == len(VALID_DOMAINS)

    def test_empty_data_commitment_nonzero(self):
        """Empty data still produces a valid (non-zero) commitment."""
        c = vcp_commit_sha256("input", b"")
        assert c != b"\x00" * 32

    def test_length_extension_resistance(self):
        """SHA-256 with domain separation resists length extension."""
        data = b"partial_data"
        c1 = vcp_commit_sha256("input", data)
        c2 = vcp_commit_sha256("input", data + b"\x80\x00")
        assert c1 != c2


class TestReplayAttacks:
    """Adversary replays a valid proof with different context."""

    def test_replay_different_domain(self):
        """Valid commitment for 'input' doesn't verify under 'output'."""
        data = b"replay_test_data"
        commitment = vcp_commit_sha256("input", data)
        assert vcp_verify_commitment("input", data, commitment) is True
        assert vcp_verify_commitment("output", data, commitment) is False

    def test_replay_modified_data(self):
        """Valid commitment doesn't verify with modified data."""
        data = b"original"
        commitment = vcp_commit_sha256("model", data)
        assert vcp_verify_commitment("model", b"modified", commitment) is False

    def test_replay_frame_with_wrong_msg_type(self):
        """Replaying a frame with a different message type fails CRC."""
        msg_id = os.urandom(16)
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=b"test")
        encoded = frame.encode()

        # Tamper with msg_type bytes (offset 6-7)
        tampered = bytearray(encoded)
        tampered[6] = 0x00
        tampered[7] = 0x10
        with pytest.raises(ValueError, match="Checksum mismatch"):
            VCPFrame.decode(bytes(tampered))


class TestMerkleTreeTampering:
    """Adversary tries to tamper with checkpoint Merkle proofs."""

    def _make_leaves(self, n: int) -> list[bytes]:
        leaves = []
        for i in range(n):
            leaf = bytearray(32)
            leaf[0] = i & 0xFF
            leaf[31] = (i >> 8) & 0xFF
            leaves.append(bytes(leaf))
        return leaves

    def test_tampered_leaf_detected(self):
        """Modifying a leaf invalidates the Merkle proof."""
        leaves = self._make_leaves(8)
        root = vcp_merkle_root(leaves)
        proof = vcp_merkle_proof(leaves, 3)

        # Genuine leaf verifies
        assert vcp_verify_merkle_proof(leaves[3], proof, root) is True

        # Tampered leaf fails
        tampered = bytearray(leaves[3])
        tampered[0] ^= 0xFF
        assert vcp_verify_merkle_proof(bytes(tampered), proof, root) is False

    def test_swapped_leaves_detected(self):
        """Swapping two leaves changes the root."""
        leaves = self._make_leaves(4)
        root1 = vcp_merkle_root(leaves)
        swapped = [leaves[1], leaves[0], leaves[2], leaves[3]]
        root2 = vcp_merkle_root(swapped)
        assert root1 != root2

    def test_all_proofs_verify(self):
        """All 16 leaf proofs verify against the root."""
        leaves = self._make_leaves(16)
        root = vcp_merkle_root(leaves)
        for i in range(16):
            proof = vcp_merkle_proof(leaves, i)
            assert vcp_verify_merkle_proof(leaves[i], proof, root)

    def test_proof_against_wrong_root_fails(self):
        """Proof for one tree doesn't verify against a different root."""
        leaves_a = self._make_leaves(4)
        leaves_b = self._make_leaves(8)
        root_b = vcp_merkle_root(leaves_b)
        proof_a = vcp_merkle_proof(leaves_a, 0)
        assert vcp_verify_merkle_proof(leaves_a[0], proof_a, root_b) is False


class TestBitFlipResilience:
    """Single bit-flip in any position is detected."""

    def test_commitment_single_bit_flip(self):
        data = b"bit_flip_test_data_32_bytes_long"
        commitment = vcp_commit_sha256("input", data)
        for byte_idx in range(len(data)):
            for bit in range(8):
                altered = bytearray(data)
                altered[byte_idx] ^= (1 << bit)
                assert vcp_commit_sha256("input", bytes(altered)) != commitment

    def test_frame_single_bit_flip_in_payload(self):
        """Flipping any payload bit changes CRC."""
        msg_id = b"\x00" * 16
        payload = b"test_payload_for_crc"
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=payload)
        encoded = frame.encode()

        # Flip each bit in the payload section
        payload_start = 28
        for i in range(len(payload)):
            for bit in range(8):
                tampered = bytearray(encoded)
                tampered[payload_start + i] ^= (1 << bit)
                with pytest.raises(ValueError, match="Checksum"):
                    VCPFrame.decode(bytes(tampered))
