use proptest::prelude::*;
use rcva_core::{DerivationDag, OrderedMerkleTree, RcvaVerifier, RevocationSnapshotBuilder};
use rcva_types::{NodeId, RcvaError, VerificationResult};

fn id(x: u64) -> NodeId {
    NodeId::from_u64(x)
}

#[test]
fn single_parent_derivation_works() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    let child = dag.derive_node(id(2), vec![id(1)], 1).unwrap();
    let w = dag.issuance_witness(&id(2)).unwrap();

    assert_eq!(child.depth, 1);
    assert_eq!(w.ordered_ancestors, vec![id(1), id(2)]);
}

#[test]
fn multi_parent_derivation_union_works() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    dag.issue_root(id(2), 1).unwrap();
    dag.derive_node(id(3), vec![id(1)], 1).unwrap();
    dag.derive_node(id(4), vec![id(2)], 1).unwrap();

    let node = dag.derive_node(id(5), vec![id(3), id(4)], 1).unwrap();
    let w = dag.issuance_witness(&id(5)).unwrap();

    assert_eq!(node.depth, 2);
    assert_eq!(w.ordered_ancestors, vec![id(1), id(2), id(3), id(4), id(5)]);
}

#[test]
fn ancestor_commitment_deterministic_across_runs() {
    let mut dag1 = DerivationDag::new();
    dag1.issue_root(id(1), 1).unwrap();
    dag1.issue_root(id(2), 1).unwrap();
    let n1 = dag1.derive_node(id(10), vec![id(1), id(2)], 1).unwrap();

    let mut dag2 = DerivationDag::new();
    dag2.issue_root(id(1), 1).unwrap();
    dag2.issue_root(id(2), 1).unwrap();
    let n2 = dag2.derive_node(id(10), vec![id(1), id(2)], 1).unwrap();

    assert_eq!(n1.ancestor_commitment, n2.ancestor_commitment);
}

#[test]
fn revoking_parent_invalidates_child() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    let child = dag.derive_node(id(2), vec![id(1)], 1).unwrap();
    let child_w = dag.issuance_witness(&id(2)).unwrap();

    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, vec![id(1)]).unwrap();

    let (res, _) = RcvaVerifier::verify_action(&child, &child_w, &snap.snapshot, &snap).unwrap();
    assert_eq!(
        res,
        VerificationResult::CascadeRevoked {
            revoked_ancestor: id(1)
        }
    );
}

#[test]
fn revoking_grandparent_invalidates_grandchild() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    dag.derive_node(id(2), vec![id(1)], 1).unwrap();
    let gc = dag.derive_node(id(3), vec![id(2)], 1).unwrap();
    let gc_w = dag.issuance_witness(&id(3)).unwrap();

    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, vec![id(1)]).unwrap();

    let (res, _) = RcvaVerifier::verify_action(&gc, &gc_w, &snap.snapshot, &snap).unwrap();
    assert_eq!(
        res,
        VerificationResult::CascadeRevoked {
            revoked_ancestor: id(1)
        }
    );
}

#[test]
fn revoking_unrelated_node_does_not_affect_child() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    dag.issue_root(id(99), 1).unwrap();
    let child = dag.derive_node(id(2), vec![id(1)], 1).unwrap();
    let child_w = dag.issuance_witness(&id(2)).unwrap();

    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, vec![id(99)]).unwrap();

    let (res, _) = RcvaVerifier::verify_action(&child, &child_w, &snap.snapshot, &snap).unwrap();
    assert_eq!(res, VerificationResult::Valid);
}

#[test]
fn tampering_with_commitment_fails_verification() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    let mut child = dag.derive_node(id(2), vec![id(1)], 1).unwrap();
    let child_w = dag.issuance_witness(&id(2)).unwrap();

    child.ancestor_commitment[0] ^= 0xFF;

    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, vec![id(99)]).unwrap();

    let err = RcvaVerifier::verify_action(&child, &child_w, &snap.snapshot, &snap).unwrap_err();
    assert_eq!(err, RcvaError::CommitmentMismatch);
}

#[test]
fn parent_order_reshuffle_fails_derivation_and_verification() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();
    dag.issue_root(id(2), 1).unwrap();

    // Derivation requires canonical parent ordering.
    let err = dag.derive_node(id(3), vec![id(2), id(1)], 1).unwrap_err();
    assert_eq!(err, RcvaError::NonCanonicalParents);

    // Also ensure witness reordering is rejected at verify time.
    let node = dag.derive_node(id(3), vec![id(1), id(2)], 1).unwrap();
    let mut witness = dag.issuance_witness(&id(3)).unwrap();
    witness.ordered_ancestors.swap(0, 1);

    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, vec![]).unwrap();
    let verify_err =
        RcvaVerifier::verify_action(&node, &witness, &snap.snapshot, &snap).unwrap_err();
    assert_eq!(verify_err, RcvaError::NonCanonicalClosure);
}

#[test]
fn complexity_smoke_proof_depth_is_logarithmic() {
    let mut dag = DerivationDag::new();
    dag.issue_root(id(1), 1).unwrap();

    // Build a linear chain so ancestor set size grows to n.
    let n = 1024u64;
    for i in 2..=n {
        dag.derive_node(id(i), vec![id(i - 1)], 1).unwrap();
    }

    let node = dag.get_record(&id(n)).unwrap().clone();
    let witness = dag.issuance_witness(&id(n)).unwrap();

    // 128 revoked IDs outside the ancestor set.
    let revoked: Vec<NodeId> = (10_000..10_128).map(id).collect();
    let mut builder = RevocationSnapshotBuilder::new();
    let snap = builder.build_snapshot(1, revoked).unwrap();

    let (_, stats) = RcvaVerifier::verify_action(&node, &witness, &snap.snapshot, &snap).unwrap();

    let bound = (n as f64).log2().ceil() as usize + 1;
    assert!(
        stats.max_path_depth <= bound,
        "max depth {} exceeds log bound {}",
        stats.max_path_depth,
        bound
    );
}

proptest! {
    #[test]
    fn ordered_merkle_deterministic_and_membership_round_trip(mut raw in prop::collection::vec(1u64..2000, 1..64)) {
        raw.sort_unstable();
        raw.dedup();

        let ids: Vec<NodeId> = raw.iter().copied().map(id).collect();
        let tree1 = OrderedMerkleTree::from_sorted_unique(ids.clone()).unwrap();
        let tree2 = OrderedMerkleTree::from_sorted_unique(ids.clone()).unwrap();
        prop_assert_eq!(tree1.root(), tree2.root());

        for nid in ids {
            let mp = tree1.membership_proof(&nid).unwrap();
            prop_assert!(OrderedMerkleTree::verify_membership(&tree1.root(), &mp));
        }
    }
}
