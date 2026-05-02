use rcva_core::{DerivationDag, RcvaVerifier, RevocationSnapshotBuilder};
use rcva_exec::{build_record, verify_record, DecisionCode, ExecutionInput};
use rcva_liability::{derive_liability, LiabilityInput, RiskClass};
use rcva_types::{Commitment, NodeId, VerificationResult};

fn c(v: u8) -> Commitment {
    [v; 32]
}

#[test]
fn mdal_valid_path_allows_action() {
    let mut dag = DerivationDag::new();
    dag.issue_root(NodeId::from_u64(1), 1).unwrap();
    let node = dag
        .derive_node(NodeId::from_u64(2), vec![NodeId::from_u64(1)], 1)
        .unwrap();
    let node_witness = dag.issuance_witness(&NodeId::from_u64(2)).unwrap();

    let mut snapshots = RevocationSnapshotBuilder::new();
    let snap = snapshots
        .build_snapshot(1, vec![NodeId::from_u64(99)])
        .unwrap();
    let (rcva_result, _) =
        RcvaVerifier::verify_action(&node, &node_witness, &snap.snapshot, &snap).unwrap();
    assert_eq!(rcva_result, VerificationResult::Valid);

    let liability = derive_liability(&LiabilityInput {
        parent_liability_commitments: vec![c(1)],
        parent_scores_ppm: vec![100_000],
        training_delta_hash: c(7),
        authorization_scope_hash: c(8),
        jurisdiction_code: *b"US",
        risk_class: RiskClass::Medium,
    })
    .unwrap();

    let record = build_record(&ExecutionInput {
        payload_hash: c(9),
        node_id: node.node_id,
        lineage_root: node.ancestor_commitment,
        liability_commitment: liability.liability_commitment,
        liability_score_ppm: liability.liability_score_ppm,
        revocation_snapshot_id: snap.snapshot.snapshot_id,
        revocation_commitment: snap.snapshot.revocation_commitment,
        execution_context_hash: c(10),
        policy_version: 1,
        max_allowed_liability_ppm: 700_000,
        rcva_result,
    })
    .unwrap();

    let decision = verify_record(&record).unwrap();
    assert_eq!(decision, DecisionCode::Allow);
}

#[test]
fn mdal_revocation_forces_reject() {
    let mut dag = DerivationDag::new();
    dag.issue_root(NodeId::from_u64(1), 1).unwrap();
    let node = dag
        .derive_node(NodeId::from_u64(2), vec![NodeId::from_u64(1)], 1)
        .unwrap();
    let node_witness = dag.issuance_witness(&NodeId::from_u64(2)).unwrap();

    let mut snapshots = RevocationSnapshotBuilder::new();
    let snap = snapshots
        .build_snapshot(1, vec![NodeId::from_u64(1)])
        .unwrap();
    let (rcva_result, _) =
        RcvaVerifier::verify_action(&node, &node_witness, &snap.snapshot, &snap).unwrap();

    let liability = derive_liability(&LiabilityInput {
        parent_liability_commitments: vec![c(1)],
        parent_scores_ppm: vec![1],
        training_delta_hash: c(7),
        authorization_scope_hash: c(8),
        jurisdiction_code: *b"US",
        risk_class: RiskClass::Low,
    })
    .unwrap();

    let record = build_record(&ExecutionInput {
        payload_hash: c(9),
        node_id: node.node_id,
        lineage_root: node.ancestor_commitment,
        liability_commitment: liability.liability_commitment,
        liability_score_ppm: liability.liability_score_ppm,
        revocation_snapshot_id: snap.snapshot.snapshot_id,
        revocation_commitment: snap.snapshot.revocation_commitment,
        execution_context_hash: c(10),
        policy_version: 1,
        max_allowed_liability_ppm: 1_000_000,
        rcva_result,
    })
    .unwrap();

    let decision = verify_record(&record).unwrap();
    assert_eq!(decision, DecisionCode::RejectCascadeRevoked);
}

#[test]
fn mdal_liability_policy_rejects_even_if_rcva_valid() {
    let mut dag = DerivationDag::new();
    dag.issue_root(NodeId::from_u64(1), 1).unwrap();
    let node = dag
        .derive_node(NodeId::from_u64(2), vec![NodeId::from_u64(1)], 1)
        .unwrap();
    let node_witness = dag.issuance_witness(&NodeId::from_u64(2)).unwrap();

    let mut snapshots = RevocationSnapshotBuilder::new();
    let snap = snapshots.build_snapshot(1, vec![]).unwrap();
    let (rcva_result, _) =
        RcvaVerifier::verify_action(&node, &node_witness, &snap.snapshot, &snap).unwrap();
    assert_eq!(rcva_result, VerificationResult::Valid);

    let liability = derive_liability(&LiabilityInput {
        parent_liability_commitments: vec![c(1)],
        parent_scores_ppm: vec![300_000],
        training_delta_hash: [0xFF; 32],
        authorization_scope_hash: c(8),
        jurisdiction_code: *b"US",
        risk_class: RiskClass::Critical,
    })
    .unwrap();

    let record = build_record(&ExecutionInput {
        payload_hash: c(9),
        node_id: node.node_id,
        lineage_root: node.ancestor_commitment,
        liability_commitment: liability.liability_commitment,
        liability_score_ppm: liability.liability_score_ppm,
        revocation_snapshot_id: snap.snapshot.snapshot_id,
        revocation_commitment: snap.snapshot.revocation_commitment,
        execution_context_hash: c(10),
        policy_version: 1,
        max_allowed_liability_ppm: 200_000,
        rcva_result,
    })
    .unwrap();

    let decision = verify_record(&record).unwrap();
    assert_eq!(decision, DecisionCode::RejectLiabilityPolicy);
}
