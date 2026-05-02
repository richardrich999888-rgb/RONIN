use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use stateweave_core::{OpLog, Operation, OperationPayload, Timestamp};
use ed25519_dalek::SigningKey;
use rand::rngs::OsRng;
use tempfile::tempdir;

fn bench_durable_single_write(c: &mut Criterion) {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("bench_single.db");
    let log = OpLog::open(&db_path).unwrap();
    
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    let mut lamport = 0u64;
    
    c.bench_function("durable_write_single", |b| {
        b.iter(|| {
            lamport += 1;
            let op = Operation::new(
                OperationPayload::Set { key: "key".into(), value: lamport as i64 },
                Timestamp::new(lamport, 1000),
                &signing_key,
            ).unwrap();
            log.append(&op).unwrap();
            black_box(())
        })
    });
}

fn bench_durable_batch_write(c: &mut Criterion) {
    let mut group = c.benchmark_group("durable_batch");
    
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    for size in [10, 100].iter() { // Reduced sizes for disk I/O
        let dir = tempdir().unwrap();
        let db_path = dir.path().join(format!("bench_batch_{}.db", size));
        let log = OpLog::open(&db_path).unwrap();
        let mut lamport = 0u64;

        group.bench_function(BenchmarkId::new("ops", size), |b| {
            b.iter(|| {
                for _ in 0..*size {
                    lamport += 1;
                    let op = Operation::new(
                        OperationPayload::Increment { key: "counter".into(), delta: 1 },
                        Timestamp::new(lamport, lamport as i64 * 1000),
                        &signing_key,
                    ).unwrap();
                    log.append(&op).unwrap();
                }
                black_box(())
            })
        });
    }
    
    group.finish();
}

fn bench_recovery_time(c: &mut Criterion) {
    let mut group = c.benchmark_group("recovery");
    
    let mut csprng = OsRng;
    let signing_key = SigningKey::generate(&mut csprng);
    
    for size in [100, 1000, 10000].iter() {
        // Pre-populate database
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("bench.db");
        {
            let log = OpLog::open(&db_path).unwrap();
            for i in 0..*size {
                let op = Operation::new(
                    OperationPayload::Increment { key: "counter".into(), delta: 1 },
                    Timestamp::new(i, i as i64 * 1000),
                    &signing_key,
                ).unwrap();
                log.append(&op).unwrap();
            }
        }
        
        group.bench_with_input(BenchmarkId::new("ops", size), size, |b, _| {
            b.iter(|| {
                // Simulate restart - reopen and read all
                let log = OpLog::open(&db_path).unwrap();
                let ops = log.get_all().unwrap();
                black_box(ops.len())
            })
        });
    }
    
    group.finish();
}

criterion_group!(
    durable_benches,
    bench_durable_single_write,
    bench_durable_batch_write,
    bench_recovery_time,
);

criterion_main!(durable_benches);
