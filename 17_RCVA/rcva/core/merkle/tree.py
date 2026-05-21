"""
core/merkle/tree.py — RFC 6962-style Merkle tree (Phase 2, Task 2.3).

Hash function: SHA3-256 (FIPS 202).

Domain separation (RFC 6962 §2.1):
  leaf hash:     SHA3-256( 0x00 ‖ leaf_data )
  internal hash: SHA3-256( 0x01 ‖ left_hash ‖ right_hash )

The tree is built over an ordered list of *leaf values* (arbitrary bytes;
in our usage these are 32-byte receipt hashes).  The root is deterministic
for a given ordered input.

Empty tree: root is SHA3-256(b"") by convention (consistent with RFC 6962
empty-tree definition).

Inclusion proof:
  A list of (sibling_hash, position) pairs where position is 'left' or
  'right' indicating which side the sibling is on at that level.  The
  verifier recomputes the root starting from the leaf hash.
"""

from __future__ import annotations

import hashlib
from dataclasses import dataclass
from typing import Literal

_LEAF_PREFIX = b"\x00"
_INTERNAL_PREFIX = b"\x01"


def _sha3(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _leaf_hash(value: bytes) -> bytes:
    return _sha3(_LEAF_PREFIX + value)


def _internal_hash(left: bytes, right: bytes) -> bytes:
    return _sha3(_INTERNAL_PREFIX + left + right)


@dataclass
class InclusionProof:
    """Merkle inclusion proof for a single leaf."""
    leaf_index: int
    leaf_count: int
    # Each element: (sibling_hash, side_of_sibling) where side is 'left' or 'right'.
    path: list[tuple[bytes, Literal["left", "right"]]]
    root: bytes  # expected root for verification

    def to_dict(self) -> dict:
        return {
            "leaf_index": self.leaf_index,
            "leaf_count": self.leaf_count,
            "root":       self.root,
            "path": [
                {"hash": h, "side": s}
                for h, s in self.path
            ],
        }

    @classmethod
    def from_dict(cls, d: dict) -> "InclusionProof":
        path = [
            (bytes(step["hash"]), step["side"])
            for step in d["path"]
        ]
        return cls(
            leaf_index=d["leaf_index"],
            leaf_count=d["leaf_count"],
            root=bytes(d["root"]),
            path=path,
        )


class MerkleTree:
    """
    Deterministic RFC 6962-style binary Merkle tree.

    Build over a list of leaf byte values, then query root and inclusion proofs.
    """

    def __init__(self, leaves: list[bytes]) -> None:
        self._leaves = list(leaves)
        self._leaf_hashes = [_leaf_hash(v) for v in self._leaves]
        self._levels: list[list[bytes]] = self._build()

    def _build(self) -> list[list[bytes]]:
        if not self._leaf_hashes:
            return [[_sha3(b"")]]

        level = list(self._leaf_hashes)
        levels = [level]

        while len(level) > 1:
            next_level: list[bytes] = []
            for i in range(0, len(level) - 1, 2):
                next_level.append(_internal_hash(level[i], level[i + 1]))
            if len(level) % 2 == 1:
                # Odd node: promote (RFC 6962 §2.1 — copy up)
                next_level.append(level[-1])
            level = next_level
            levels.append(level)

        return levels

    @property
    def root(self) -> bytes:
        return self._levels[-1][0]

    @property
    def leaf_count(self) -> int:
        return len(self._leaves)

    def inclusion_proof(self, index: int) -> InclusionProof:
        """
        Generate an inclusion proof for the leaf at *index*.
        Raises IndexError for out-of-range index.
        """
        n = len(self._leaf_hashes)
        if n == 0:
            raise IndexError("Tree is empty")
        if not (0 <= index < n):
            raise IndexError(f"Index {index} out of range [0, {n})")

        path: list[tuple[bytes, Literal["left", "right"]]] = []
        pos = index
        level = self._levels[0]

        for lvl_idx in range(len(self._levels) - 1):
            level = self._levels[lvl_idx]
            sibling_pos = pos ^ 1  # XOR with 1 toggles between even/odd

            if sibling_pos < len(level):
                if pos % 2 == 0:
                    # Current is left; sibling is right.
                    path.append((level[sibling_pos], "right"))
                else:
                    # Current is right; sibling is left.
                    path.append((level[sibling_pos], "left"))
            # If no sibling (odd node promoted), no path entry for this level.

            pos //= 2

        return InclusionProof(
            leaf_index=index,
            leaf_count=n,
            path=path,
            root=self.root,
        )


def verify_inclusion_proof(
    leaf_value: bytes,
    proof: InclusionProof,
    expected_root: bytes,
) -> bool:
    """
    Verify that *leaf_value* is included at proof.leaf_index in a tree
    with the given *expected_root*.

    Returns True if valid, False otherwise.
    """
    try:
        current = _leaf_hash(leaf_value)
        pos = proof.leaf_index

        for sibling_hash, side in proof.path:
            if side == "right":
                current = _internal_hash(current, sibling_hash)
            else:
                current = _internal_hash(sibling_hash, current)
            pos //= 2

        return current == expected_root
    except Exception:
        return False
