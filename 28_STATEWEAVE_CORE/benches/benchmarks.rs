use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use stateweave_core::{Operation, OperationPayload, State, Timestamp, merge};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;

fn bench_operation_creation(c: &mut Criterion) {
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    c.bench_function("operation_create", |b| {
        let mut lamport = 0u64;
        b.iter(|| {
            lamport += 1;
            let op = Operation::new(
                OperationPayload::Set { key: "key".into(), value: 42 },
                Timestamp::new(lamport, 1000),
                &signing_key,
            ).unwrap();
            black_box(op)
        })
    });
}

fn bench_operation_verification(c: &mut Criterion) {
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    let op = Operation::new(
        OperationPayload::Set { key: "key".into(), value: 42 },
        Timestamp::new(1, 1000),
        &signing_key,
    ).unwrap();
    
    c.bench_function("operation_verify", |b| {
        b.iter(|| {
            let result = op.verify();
            black_box(result)
        })
    });
}

fn bench_state_apply(c: &mut Criterion) {
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    let ops: Vec<Operation> = (0..1000)
        .map(|i| {
            Operation::new(
                OperationPayload::Increment { key: format!("key_{}", i % 10), delta: 1 },
                Timestamp::new(i, i as i64 * 1000),
                &signing_key,
            ).unwrap()
        })
        .collect();
    
    c.bench_function("state_apply_1000_ops", |b| {
        b.iter(|| {
            let mut state = State::new();
            for op in &ops {
                state.apply_operation(op);
            }
            black_box(state)
        })
    });
}

fn bench_merge(c: &mut Criterion) {
    let mut group = c.benchmark_group("merge");
    
    let mut csprng = OsRng;
    let signing_key_a = SigningKey::generate(&mut csprng);
    let signing_key_b = SigningKey::generate(&mut csprng);
    
    for size in [10, 100, 1000].iter() {
        let ops_a: Vec<Operation> = (0..*size)
            .map(|i| {
                Operation::new(
                    OperationPayload::Increment { key: "counter".into(), delta: 1 },
                    Timestamp::new(i * 2, i as i64 * 1000),
                    &signing_key_a,
                ).unwrap()
            })
            .collect();
        
        let ops_b: Vec<Operation> = (0..*size)
            .map(|i| {
                Operation::new(
                    OperationPayload::Increment { key: "counter".into(), delta: 1 },
                    Timestamp::new(i * 2 + 1, i as i64 * 1000 + 500),
                    &signing_key_b,
                ).unwrap()
            })
            .collect();
        
        let mut state_a = State::new();
        for op in &ops_a {
            state_a.apply_operation(op);
        }
        
        let mut state_b = State::new();
        for op in &ops_b {
            state_b.apply_operation(op);
        }
        
        group.bench_with_input(BenchmarkId::new("ops", size), size, |b, _| {
            b.iter(|| {
                let merged = merge(&state_a, &state_b);
                black_box(merged)
            })
        });
    }
    
    group.finish();
}

fn bench_serialization(c: &mut Criterion) {
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    let op = Operation::new(
        OperationPayload::Set { key: "test_key".into(), value: 12345 },
        Timestamp::new(1, 1000),
        &signing_key,
    ).unwrap();
    
    c.bench_function("operation_serialize", |b| {
        b.iter(|| {
            let bytes = serde_json::to_vec(&op).unwrap();
            black_box(bytes)
        })
    });
    
    let bytes = serde_json::to_vec(&op).unwrap();
    c.bench_function("operation_deserialize", |b| {
        b.iter(|| {
            let op: Operation = serde_json::from_slice(&bytes).unwrap();
            black_box(op)
        })
    });
}

criterion_group!(
    benches,
    bench_operation_creation,
    bench_operation_verification,
    bench_state_apply,
    bench_merge,
    bench_serialization,
);

criterion_main!(benches);
