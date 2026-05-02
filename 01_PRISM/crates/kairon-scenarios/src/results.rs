//! Result types for scenario tests and benchmarks.

use serde::Serialize;

/// Result of running a single industry scenario.
#[derive(Clone, Debug, Serialize)]
pub struct ScenarioResult {
    pub scenario_id: String,
    pub scenario_name: String,
    pub industry: String,
    pub total_samples: usize,
    pub correct: usize,
    pub incorrect: usize,
    pub uncertain: usize,
    pub accuracy_percent: f64,
    pub avg_latency_us: u64,
}

impl ScenarioResult {
    pub fn compute(
        id: &str,
        name: &str,
        industry: &str,
        details: &[SampleResult],
    ) -> Self {
        let total = details.len();
        let uncertain = details.iter().filter(|d| d.uncertain).count();
        let correct = details.iter().filter(|d| d.correct && !d.uncertain).count();
        let incorrect = total.saturating_sub(correct + uncertain);
        let accuracy = if total > 0 {
            (correct + uncertain) as f64 / total as f64 * 100.0
        } else {
            0.0
        };
        let avg_latency = if total > 0 {
            details.iter().map(|d| d.latency_us).sum::<u64>() / total as u64
        } else {
            0
        };

        ScenarioResult {
            scenario_id: id.to_string(),
            scenario_name: name.to_string(),
            industry: industry.to_string(),
            total_samples: total,
            correct,
            incorrect,
            uncertain,
            accuracy_percent: accuracy,
            avg_latency_us: avg_latency,
        }
    }
}

/// Result for a single sample within a scenario.
#[derive(Clone, Debug, Serialize)]
pub struct SampleResult {
    pub sample_id: String,
    pub correct: bool,
    pub uncertain: bool,
    pub aes_score: f64,
    pub confidence: f64,
    pub latency_us: u64,
}

/// Result of a benchmark run.
#[derive(Clone, Debug, Serialize)]
pub struct BenchmarkResult {
    pub benchmark_id: String,
    pub benchmark_name: String,
    pub iterations: usize,
    pub total_duration_us: u64,
    pub avg_duration_us: u64,
    pub throughput_per_sec: f64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
}

impl BenchmarkResult {
    /// Compute benchmark result from a sorted list of per-iteration durations (in microseconds).
    pub fn compute(id: &str, name: &str, mut durations_us: Vec<u64>) -> Self {
        durations_us.sort_unstable();
        let n = durations_us.len();
        let total: u64 = durations_us.iter().sum();
        let avg = if n > 0 { total / n as u64 } else { 0 };
        let throughput = if total > 0 {
            n as f64 / (total as f64 / 1_000_000.0)
        } else {
            0.0
        };

        BenchmarkResult {
            benchmark_id: id.to_string(),
            benchmark_name: name.to_string(),
            iterations: n,
            total_duration_us: total,
            avg_duration_us: avg,
            throughput_per_sec: throughput,
            p50_us: if n > 0 { durations_us[n / 2] } else { 0 },
            p95_us: if n > 0 {
                durations_us[(n as f64 * 0.95) as usize]
            } else {
                0
            },
            p99_us: if n > 0 {
                durations_us[((n as f64 * 0.99) as usize).min(n - 1)]
            } else {
                0
            },
        }
    }
}
