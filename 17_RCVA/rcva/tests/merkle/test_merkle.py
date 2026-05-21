"""
tests/merkle/test_merkle.py — Task 2.3 acceptance tests.

Checks:
  - Known-vector tests (RFC 6962 §2.1 domain separation, SHA3-256).
  - Inclusion proof generation + verification for every leaf in a 1,000-leaf batch.
  - Non-included hash fails verification.
  - Modified leaf invalidates all proofs in the batch.
  - Batch commitment: build, encode, decode, signature verify round trip.
  - Batch commitment chain (prev_batch_root linkage).
"""

from __future__ import annotations

import hashlib

import pytest

from core.identity import load_or_create_software_key
from core.merkle.tree import (
    MerkleTree,
    InclusionProof,
    verify_inclusion_proof,
    _leaf_hash,
    _internal_hash,
    _sha3,
)
from core.merkle.batch import (
    build_batch_commitment,
    decode_batch_commitment,
    encode_batch_commitment,
    verify_batch_signature,
    GENESIS_PREV_BATCH_ROOT,
)


# ── Known vectors ─────────────────────────────────────────────────────────────

class TestKnownVectors:
    """
    Manually computed vectors to confirm RFC 6962-style domain separation.

    domain: leaf = SHA3-256(0x00 ‖ value), internal = SHA3-256(0x01 ‖ l ‖ r)
    """

    def test_leaf_hash_domain_separation(self):
        value = b"hello"
        lh = _leaf_hash(value)
        assert lh == hashlib.sha3_256(b"\x00" + value).digest()

    def test_internal_hash_domain_separation(self):
        left = _leaf_hash(b"a")
        right = _leaf_hash(b"b")
        ih = _internal_hash(left, right)
        assert ih == hashlib.sha3_256(b"\x01" + left + right).digest()

    def test_single_leaf_root(self):
        value = b"singleton"
        tree = MerkleTree([value])
        expected_root = _leaf_hash(value)
        assert tree.root == expected_root

    def test_two_leaf_root(self):
        a, b = b"alpha", b"beta"
        tree = MerkleTree([a, b])
        expected = _internal_hash(_leaf_hash(a), _leaf_hash(b))
        assert tree.root == expected

    def test_three_leaf_root(self):
        """Three leaves: [a, b, c] → internal(internal(a,b), c)."""
        a, b, c = b"x", b"y", b"z"
        tree = MerkleTree([a, b, c])
        ab = _internal_hash(_leaf_hash(a), _leaf_hash(b))
        expected = _internal_hash(ab, _leaf_hash(c))
        assert tree.root == expected

    def test_four_leaf_root(self):
        a, b, c, d = b"1", b"2", b"3", b"4"
        tree = MerkleTree([a, b, c, d])
        ab = _internal_hash(_leaf_hash(a), _leaf_hash(b))
        cd = _internal_hash(_leaf_hash(c), _leaf_hash(d))
        expected = _internal_hash(ab, cd)
        assert tree.root == expected

    def test_deterministic_for_same_input(self):
        leaves = [str(i).encode() for i in range(50)]
        t1 = MerkleTree(leaves)
        t2 = MerkleTree(leaves)
        assert t1.root == t2.root

    def test_different_inputs_different_root(self):
        t1 = MerkleTree([b"a", b"b"])
        t2 = MerkleTree([b"a", b"c"])
        assert t1.root != t2.root

    def test_empty_tree_root(self):
        tree = MerkleTree([])
        # Empty tree root defined as SHA3-256(b"")
        assert tree.root == hashlib.sha3_256(b"").digest()


# ── Inclusion proofs ──────────────────────────────────────────────────────────

class TestInclusionProofs:
    def test_single_leaf_proof_verifies(self):
        leaf = b"only"
        tree = MerkleTree([leaf])
        proof = tree.inclusion_proof(0)
        assert verify_inclusion_proof(leaf, proof, tree.root)

    def test_all_leaves_in_1000_batch_verify(self):
        leaves = [hashlib.sha3_256(i.to_bytes(4, "big")).digest() for i in range(1000)]
        tree = MerkleTree(leaves)
        for i, leaf in enumerate(leaves):
            proof = tree.inclusion_proof(i)
            assert verify_inclusion_proof(leaf, proof, tree.root), f"proof failed for index {i}"

    def test_non_included_hash_fails(self):
        leaves = [f"leaf{i}".encode() for i in range(20)]
        tree = MerkleTree(leaves)
        proof = tree.inclusion_proof(0)
        non_member = b"not in tree"
        assert not verify_inclusion_proof(non_member, proof, tree.root)

    def test_wrong_index_proof_fails(self):
        leaves = [f"item{i}".encode() for i in range(10)]
        tree = MerkleTree(leaves)
        proof_0 = tree.inclusion_proof(0)
        # Try to verify leaf[1] with leaf[0]'s proof
        assert not verify_inclusion_proof(leaves[1], proof_0, tree.root)

    def test_proof_serialise_round_trip(self):
        leaves = [i.to_bytes(4, "big") for i in range(8)]
        tree = MerkleTree(leaves)
        proof = tree.inclusion_proof(3)
        restored = InclusionProof.from_dict(proof.to_dict())
        assert verify_inclusion_proof(leaves[3], restored, tree.root)

    def test_modified_leaf_invalidates_all_proofs(self):
        """Tampering with a leaf changes the root; all old proofs fail."""
        leaves = [f"data{i}".encode() for i in range(16)]
        tree = MerkleTree(leaves)
        original_root = tree.root

        # Build a tampered tree with leaf[5] changed.
        tampered = list(leaves)
        tampered[5] = b"TAMPERED"
        tampered_tree = MerkleTree(tampered)
        assert tampered_tree.root != original_root

        # All proofs from the original tree fail against the tampered root.
        for i, leaf in enumerate(leaves):
            proof = tree.inclusion_proof(i)
            assert not verify_inclusion_proof(leaf, proof, tampered_tree.root), (
                f"proof for index {i} should fail against tampered root"
            )

    def test_empty_tree_raises(self):
        tree = MerkleTree([])
        with pytest.raises(IndexError):
            tree.inclusion_proof(0)

    def test_out_of_range_raises(self):
        tree = MerkleTree([b"a", b"b"])
        with pytest.raises(IndexError):
            tree.inclusion_proof(5)


# ── Batch commitment ──────────────────────────────────────────────────────────

class TestBatchCommitment:
    def _hashes(self, n: int) -> list[bytes]:
        return [hashlib.sha3_256(i.to_bytes(4, "big")).digest() for i in range(n)]

    def test_build_and_signature_verify(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        batch = build_batch_commitment(self._hashes(10), 0, signer, signed_at=1)
        assert verify_batch_signature(batch.to_dict())

    def test_root_matches_tree(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        hashes = self._hashes(10)
        batch = build_batch_commitment(hashes, 0, signer, signed_at=1)
        tree = MerkleTree(hashes)
        assert batch.root_hash == tree.root

    def test_encode_decode_round_trip(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        batch = build_batch_commitment(self._hashes(5), 0, signer, signed_at=1)
        encoded = encode_batch_commitment(batch)
        decoded = decode_batch_commitment(encoded)
        assert verify_batch_signature(decoded)
        assert decoded["start_seq"] == 0
        assert decoded["end_seq"] == 4

    def test_seq_range(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        batch = build_batch_commitment(self._hashes(7), 100, signer, signed_at=1)
        assert batch.start_seq == 100
        assert batch.end_seq == 106

    def test_prev_batch_root_chain(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        b1 = build_batch_commitment(self._hashes(5), 0, signer, signed_at=1)
        b2 = build_batch_commitment(
            self._hashes(5), 5, signer,
            prev_batch_root=b1.root_hash, signed_at=2,
        )
        assert b2.prev_batch_root == b1.root_hash

    def test_tampered_commitment_fails_signature(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        batch = build_batch_commitment(self._hashes(3), 0, signer, signed_at=1)
        d = batch.to_dict()
        d["end_seq"] = 999
        assert not verify_batch_signature(d)

    def test_inclusion_proof_from_batch(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        hashes = self._hashes(20)
        batch = build_batch_commitment(hashes, 0, signer, signed_at=1)
        for i, rh in enumerate(hashes):
            proof = batch.tree.inclusion_proof(i)
            assert verify_inclusion_proof(rh, proof, batch.root_hash)

    def test_empty_batch_raises(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        with pytest.raises(ValueError):
            build_batch_commitment([], 0, signer)
