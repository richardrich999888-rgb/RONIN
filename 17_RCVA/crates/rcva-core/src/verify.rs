use crate::dag::NodeIssuanceWitness;
use crate::merkle::{NonMembershipProof, OrderedMerkleTree};
use crate::snapshot::RevocationSnapshotWitness;
use rcva_types::{NodeRecord, RcvaError, RevocationSnapshot, VerificationResult};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RcvaVerificationStats {
    pub revoked_ids_checked: usize,
    pub membership_paths_verified: usize,
    pub total_hash_steps: usize,
    pub max_path_depth: usize,
}

pub struct RcvaVerifier;

impl RcvaVerifier {
    pub fn verify_action(
        node: &NodeRecord,
        node_witness: &NodeIssuanceWitness,
        snapshot: &RevocationSnapshot,
        snapshot_witness: &RevocationSnapshotWitness,
    ) -> Result<(VerificationResult, RcvaVerificationStats), RcvaError> {
        if snapshot_witness.snapshot != *snapshot {
            return Err(RcvaError::CommitmentMismatch);
        }

        if !is_sorted_unique(&node_witness.ordered_ancestors) {
            return Err(RcvaError::NonCanonicalClosure);
        }
        if node_witness
            .ordered_ancestors
            .binary_search(&node.node_id)
            .is_err()
        {
            return Err(RcvaError::MissingSelfInClosure);
        }

        if !is_sorted_unique(&snapshot_witness.revoked_ids) {
            return Err(RcvaError::NonCanonicalClosure);
        }

        let ancestor_tree =
            OrderedMerkleTree::from_sorted_unique(node_witness.ordered_ancestors.clone())?;
        if ancestor_tree.root() != node.ancestor_commitment {
            return Err(RcvaError::CommitmentMismatch);
        }

        let rev_tree = OrderedMerkleTree::from_sorted_unique(snapshot_witness.revoked_ids.clone())?;
        if rev_tree.root() != snapshot.revocation_commitment {
            return Err(RcvaError::CommitmentMismatch);
        }

        let mut stats = RcvaVerificationStats::default();

        for revoked_id in &snapshot_witness.revoked_ids {
            stats.revoked_ids_checked += 1;
            let proof = ancestor_tree.non_membership_proof(revoked_id);
            update_stats(&proof, &mut stats);

            let is_non_member = OrderedMerkleTree::verify_non_membership(
                &node.ancestor_commitment,
                revoked_id,
                &proof,
            );

            if !is_non_member {
                if ancestor_tree.membership_proof(revoked_id).is_some() {
                    return Ok((
                        VerificationResult::CascadeRevoked {
                            revoked_ancestor: *revoked_id,
                        },
                        stats,
                    ));
                }
                return Err(RcvaError::InvalidProof);
            }
        }

        Ok((VerificationResult::Valid, stats))
    }
}

fn update_stats(proof: &NonMembershipProof, stats: &mut RcvaVerificationStats) {
    match proof {
        NonMembershipProof::EmptySet => {}
        NonMembershipProof::Present(p) => {
            stats.membership_paths_verified += 1;
            stats.total_hash_steps += p.siblings.len();
            stats.max_path_depth = stats.max_path_depth.max(p.siblings.len());
        }
        NonMembershipProof::BeforeFirst { successor } => {
            stats.membership_paths_verified += 1;
            stats.total_hash_steps += successor.proof.siblings.len();
            stats.max_path_depth = stats.max_path_depth.max(successor.proof.siblings.len());
        }
        NonMembershipProof::AfterLast { predecessor } => {
            stats.membership_paths_verified += 1;
            stats.total_hash_steps += predecessor.proof.siblings.len();
            stats.max_path_depth = stats.max_path_depth.max(predecessor.proof.siblings.len());
        }
        NonMembershipProof::Between {
            predecessor,
            successor,
        } => {
            stats.membership_paths_verified += 2;
            stats.total_hash_steps +=
                predecessor.proof.siblings.len() + successor.proof.siblings.len();
            stats.max_path_depth = stats
                .max_path_depth
                .max(predecessor.proof.siblings.len())
                .max(successor.proof.siblings.len());
        }
    }
}

fn is_sorted_unique(ids: &[rcva_types::NodeId]) -> bool {
    ids.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dag::DerivationDag;
    use crate::snapshot::RevocationSnapshotBuilder;
    use rcva_types::NodeId;

    #[test]
    fn test_cascade_revoked_parent() {
        let mut dag = DerivationDag::new();
        let p = NodeId::from_u64(1);
        let c = NodeId::from_u64(2);

        dag.issue_root(p, 1).unwrap();
        let child = dag.derive_node(c, vec![p], 1).unwrap();
        let child_witness = dag.issuance_witness(&c).unwrap();

        let mut snapshots = RevocationSnapshotBuilder::new();
        let snap = snapshots.build_snapshot(1, vec![p]).unwrap();

        let (result, _) =
            RcvaVerifier::verify_action(&child, &child_witness, &snap.snapshot, &snap).unwrap();
        assert_eq!(
            result,
            VerificationResult::CascadeRevoked {
                revoked_ancestor: p
            }
        );
    }
}
