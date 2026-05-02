use stateweave_core::{State, OpLog, CheckpointManager, Operation, OperationPayload, Timestamp};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use tempfile::tempdir;

#[test]
fn test_storage_and_recovery() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("ops.db");
    let checkpoint_dir = dir.path().join("checkpoints");

    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);

    // 1. Initial run: append operations and save checkpoint
    {
        let log = OpLog::open(&db_path).unwrap();
        let checkpoint = CheckpointManager::new(&checkpoint_dir).unwrap();

        let op1 = Operation::new(
            OperationPayload::Set { key: "a".into(), value: 10 },
            Timestamp::new(1, 100),
            &signing_key,
        ).unwrap();
        
        let op2 = Operation::new(
            OperationPayload::Increment { key: "a".into(), delta: 5 },
            Timestamp::new(2, 200),
            &signing_key,
        ).unwrap();

        log.append(&op1).unwrap();
        log.append(&op2).unwrap();

        let ops = log.get_all().unwrap();
        let mut state = State::new();
        for op in ops {
            state.apply_operation(&op);
        }

        checkpoint.save_checkpoint(&state, 2).unwrap();
    }

    // 2. Simulate crash/restart and recover
    {
        let log = OpLog::open(&db_path).unwrap();
        let checkpoint = CheckpointManager::new(&checkpoint_dir).unwrap();

        // Load latest checkpoint
        let (mut state, last_lamport) = checkpoint.load_latest().unwrap().unwrap();
        assert_eq!(last_lamport, 2);
        
        use stateweave_core::Value;
        assert_eq!(state.get("a"), Some(&Value::Integer(15)));

        // Add more operations after checkpoint
        let op3 = Operation::new(
            OperationPayload::Decrement { key: "a".into(), delta: 3 },
            Timestamp::new(3, 300),
            &signing_key,
        ).unwrap();
        log.append(&op3).unwrap();

        // Replay operations since last checkpoint
        let tail_ops = log.get_since(last_lamport + 1).unwrap();
        assert_eq!(tail_ops.len(), 1);
        
        for op in tail_ops {
            state.apply_operation(&op);
        }

        assert_eq!(state.get("a"), Some(&Value::Integer(12)));
    }
}

#[test]
fn test_merkle_inclusion_proof() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("test_merkle.db");
    let log = OpLog::open(&db_path).unwrap();

    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);

    let mut ops = Vec::new();
    for i in 0..10 {
        let op = Operation::new(
            OperationPayload::Increment { key: "a".into(), delta: i as i64 },
            Timestamp::new(i as u64, 1000 + i as i64),
            &signing_key,
        ).unwrap();
        log.append(&op).unwrap();
        ops.push(op);
    }

    // Generate proof for operation at index 5
    let index = 5;
    let (proof, root) = log.get_inclusion_proof(index).unwrap();
    
    // Verify proof
    use stateweave_core::storage::MerkleTree;
    let is_valid = MerkleTree::verify_proof(&ops[index].id, &proof, &root);
    
    assert!(is_valid, "Merkle inclusion proof should be valid");

    // Verify root matches computed root
    let computed_root = log.compute_merkle_root().unwrap();
    assert_eq!(root, computed_root);
}
