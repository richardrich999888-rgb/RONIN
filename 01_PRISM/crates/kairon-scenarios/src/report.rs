//! Report generation for customer-facing scenario test results.

use crate::results::{BenchmarkResult, ScenarioResult};

/// Print a human-readable summary table to stdout.
pub fn print_summary_table(scenarios: &[ScenarioResult], benchmarks: &[BenchmarkResult]) {
    println!();
    println!("================================================================");
    println!(" KAIRON REAL-WORLD SCENARIO TEST REPORT");
    println!("================================================================");
    println!();

    if !scenarios.is_empty() {
        println!(" SCENARIO RESULTS");
        println!("----------------------------------------------------------------");
        println!(
            "  {:<6} {:<12} {:<26} {:>8} {:>7}",
            "ID", "Industry", "Scenario", "Accuracy", "Samples"
        );
        println!("----------------------------------------------------------------");
        for s in scenarios {
            println!(
                "  {:<6} {:<12} {:<26} {:>7.1}% {:>7}",
                s.scenario_id, s.industry, s.scenario_name, s.accuracy_percent, s.total_samples
            );
        }
        println!("----------------------------------------------------------------");
        println!();
    }

    if !benchmarks.is_empty() {
        println!(" BENCHMARK RESULTS");
        println!("----------------------------------------------------------------");
        println!(
            "  {:<6} {:<24} {:>14} {:>8} {:>8}",
            "ID", "Benchmark", "Throughput", "Avg", "P95"
        );
        println!("----------------------------------------------------------------");
        for b in benchmarks {
            let throughput = if b.throughput_per_sec > 1000.0 {
                format!("{:.0} ops/s", b.throughput_per_sec)
            } else {
                format!("{:.1} ops/s", b.throughput_per_sec)
            };
            let avg = format_duration(b.avg_duration_us);
            let p95 = format_duration(b.p95_us);
            println!(
                "  {:<6} {:<24} {:>14} {:>8} {:>8}",
                b.benchmark_id, b.benchmark_name, throughput, avg, p95
            );
        }
        println!("----------------------------------------------------------------");
    }

    println!();
    println!("================================================================");
}

fn format_duration(us: u64) -> String {
    if us >= 1_000_000 {
        format!("{:.2}s", us as f64 / 1_000_000.0)
    } else if us >= 1_000 {
        format!("{:.2}ms", us as f64 / 1_000.0)
    } else {
        format!("{}us", us)
    }
}
