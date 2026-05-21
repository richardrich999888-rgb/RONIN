use crate::merkle::OrderedMerkleTree;
use rcva_types::{NodeId, RcvaError, RevocationSnapshot};
use sha3::{Digest, Sha3_256};

const TAG_SNAPSHOT_ID: &[u8] = b"RCVA_SNAPSHOT_ID_V1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevocationSnapshotWitness {
    pub snapshot: RevocationSnapshot,
    pub revoked_ids: Vec<NodeId>,
}

#[derive(Default)]
pub struct RevocationSnapshotBuilder {
    last_index: Option<u64>,
}

impl RevocationSnapshotBuilder {
    pub fn new() -> Self {
        Self { last_index: None }
    }

    pub fn build_snapshot(
        &mut self,
        monotonic_index: u64,
        revoked_ids: Vec<NodeId>,
    ) -> Result<RevocationSnapshotWitness, RcvaError> {
        if !is_sorted_unique(&revoked_ids) {
            return Err(RcvaError::NonCanonicalClosure);
        }

        if let Some(prev) = self.last_index {
            if monotonic_index <= prev {
                return Err(RcvaError::NonMonotonicSnapshot);
            }
        }

        let tree = OrderedMerkleTree::from_sorted_unique(revoked_ids.clone())?;
        let revocation_commitment = tree.root();
        let snapshot_id = compute_snapshot_id(monotonic_index, &revocation_commitment);

        let snapshot = RevocationSnapshot {
            snapshot_id,
            revocation_commitment,
            monotonic_index,
        };

        self.last_index = Some(monotonic_index);
        Ok(RevocationSnapshotWitness {
            snapshot,
            revoked_ids,
        })
    }
}

fn compute_snapshot_id(monotonic_index: u64, commitment: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha3_256::new();
    h.update(TAG_SNAPSHOT_ID);
    h.update(monotonic_index.to_be_bytes());
    h.update(commitment);
    h.finalize().into()
}

fn is_sorted_unique(ids: &[NodeId]) -> bool {
    ids.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_monotonic_snapshot_index() {
        let mut b = RevocationSnapshotBuilder::new();
        b.build_snapshot(1, vec![NodeId::from_u64(1)]).unwrap();
        let err = b.build_snapshot(1, vec![NodeId::from_u64(2)]).unwrap_err();
        assert_eq!(err, RcvaError::NonMonotonicSnapshot);
    }
}
