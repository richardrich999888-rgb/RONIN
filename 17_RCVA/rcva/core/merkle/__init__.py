"""core.merkle — RFC 6962-style Merkle tree (Phase 2, Task 2.3)."""
from .tree import MerkleTree, InclusionProof, verify_inclusion_proof
from .batch import BatchCommitment, build_batch_commitment, encode_batch_commitment, decode_batch_commitment

__all__ = [
    "MerkleTree",
    "InclusionProof",
    "verify_inclusion_proof",
    "BatchCommitment",
    "build_batch_commitment",
    "encode_batch_commitment",
    "decode_batch_commitment",
]
