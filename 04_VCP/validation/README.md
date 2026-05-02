# VCP v0.2.0 Production Validation Suite

Python-based black-box validation of every VCP subsystem. Each scenario
reimplements the Rust algorithm in Python and cross-checks against golden
values extracted from `cargo test`.

## Quick Start

```bash
cd vcp-core/validation
pip install -r requirements.txt
pytest -v --timeout=120
```

## Scenarios

| # | Scenario | Tests | What It Proves |
|---|----------|-------|----------------|
| 01 | Model Substitution | LBCC energy + CognoPrint + DVP | Detects smaller model impersonating larger |
| 02 | EU AI Act Compliance | Article 12 audit trail | Regulatory retention and deletion rules |
| 03 | Multi-Agent Delegation | Cascade algebra chains | Weakest-link composition, lattice laws |
| 04 | Adversarial Attacks | Forgery, replay, tamper | Commitment resistance to active attacks |
| 05 | GPU Inference | PyTorch + NVML energy | Landauer bound on real hardware (skippable) |
| 06 | Scale & Stress | 10K+ verifications | Concurrency and throughput |
| 07 | Cross-Hardware | Float determinism, CRC | Portability across architectures |
| 08 | Wire Protocol | Frame encode/decode, corruption | CRC-32C integrity, 25 message types |
| 09 | Temporal Ordering | Anchor chains, trust decay | Step/linear/exponential decay functions |
| 10 | Physics Verification | All 6 physics layers | Landauer, ML, Bekenstein, Shannon, entropy, TES |
| 11 | Compliance Frameworks | 9 frameworks, retention policies | HIPAA, GDPR, FDA, FINRA, SOC2, etc. |
| 12 | Escalation Pipeline | Anomaly → escalation → audit | Graded trust and severity-based escalation |

## GPU Tests

Scenarios 05 (GPU Inference) auto-skip when no NVIDIA GPU or PyTorch is
available. All other scenarios run on CPU-only machines.

## Running Individual Scenarios

```bash
pytest scenario_01_model_substitution/ -v
pytest scenario_10_physics_verification/ -v
```
