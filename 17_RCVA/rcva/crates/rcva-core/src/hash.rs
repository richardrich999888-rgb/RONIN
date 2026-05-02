use rcva_types::{Commitment, NodeId};
use sha3::{Digest, Sha3_256};

const TAG_LEAF: &[u8] = b"RCVA_LEAF_V1";
const TAG_NODE: &[u8] = b"RCVA_NODE_V1";
const TAG_EMPTY_SET: &[u8] = b"RCVA_EMPTY_SET_V1";

pub fn hash_leaf(id: &NodeId) -> Commitment {
    let mut h = Sha3_256::new();
    h.update(TAG_LEAF);
    h.update(id.as_bytes());
    h.finalize().into()
}

pub fn hash_internal(left: &Commitment, right: &Commitment) -> Commitment {
    let mut h = Sha3_256::new();
    h.update(TAG_NODE);
    h.update(left);
    h.update(right);
    h.finalize().into()
}

pub fn hash_empty_set() -> Commitment {
    let mut h = Sha3_256::new();
    h.update(TAG_EMPTY_SET);
    h.finalize().into()
}
