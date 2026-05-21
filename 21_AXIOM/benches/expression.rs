use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use axiom::{Expr, Value, Runtime};

fn bench_expression_eval(c: &mut Criterion) {
    let mut group = c.benchmark_group("expression_eval");
    
    let runtime = Runtime::new();
    
    // Simple constant expression
    let const_expr = Expr::constant(Value::int(42));
    group.bench_function("const", |b| {
        b.iter(|| runtime.execute(black_box(const_expr.clone())))
    });
    
    // Function application with add
    let add_expr = Expr::apply_named("add", vec![
        Expr::constant(Value::int(10)),
        Expr::constant(Value::int(32))
    ]);
    group.bench_function("apply_add", |b| {
        b.iter(|| runtime.execute(black_box(add_expr.clone())))
    });
    
    // Nested let expression
    let let_expr = Expr::let_binding(
        "x",
        Expr::constant(Value::int(10)),
        Expr::apply_named("add", vec![
            Expr::Var("x".to_string()),
            Expr::constant(Value::int(5))
        ])
    );
    group.bench_function("let_binding", |b| {
        b.iter(|| runtime.execute(black_box(let_expr.clone())))
    });
    
    group.finish();
}

fn bench_caching(c: &mut Criterion) {
    let mut group = c.benchmark_group("caching");
    
    let expr = Expr::apply_named("add", vec![
        Expr::constant(Value::int(100)),
        Expr::constant(Value::int(200))
    ]);
    
    // Cold cache (new runtime each time)
    group.bench_function("cold_cache", |b| {
        b.iter(|| {
            let r = Runtime::new();
            r.execute(black_box(expr.clone()))
        })
    });
    
    // Warm cache (reuse runtime)
    let runtime = Runtime::new();
    let _ = runtime.execute(expr.clone()); // Prime cache
    group.bench_function("warm_cache", |b| {
        b.iter(|| runtime.execute(black_box(expr.clone())))
    });
    
    group.finish();
}

fn bench_parallel(c: &mut Criterion) {
    let mut group = c.benchmark_group("parallel");
    
    let runtime = Runtime::new();
    
    // Parallel composition of multiple expressions
    let par_expr = Expr::par(vec![
        Expr::constant(Value::int(1)),
        Expr::constant(Value::int(2)),
        Expr::constant(Value::int(3)),
        Expr::constant(Value::int(4)),
    ]);
    
    group.bench_function("par_4", |b| {
        b.iter(|| runtime.execute(black_box(par_expr.clone())))
    });
    
    group.finish();
}

fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    
    for size in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::new("evals", size), size, |b, &size| {
            let runtime = Runtime::new();
            let exprs: Vec<Expr> = (0..size)
                .map(|i| Expr::constant(Value::int(i as i64)))
                .collect();
            
            b.iter(|| {
                for expr in &exprs {
                    black_box(runtime.execute(expr.clone()));
                }
            })
        });
    }
    
    group.finish();
}

criterion_group!(benches, bench_expression_eval, bench_caching, bench_parallel, bench_throughput);
criterion_main!(benches);
