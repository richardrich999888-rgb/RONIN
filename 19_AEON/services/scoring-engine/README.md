# scoring-engine — Φ Computation Layer

Φ as real math: prediction accuracy, decay logic, trust weighting.

**Structure (planned):**
```
scoring-engine/
├── models/
├── scoring/      # bayesian.rs, calibration.rs, decay.rs
├── reputation/
└── simulation/
```

**Handles:** Decay Φ(t) = Φ₀·exp(-λt); Bayesian scoring; calibration curves; reputation aggregation. MVP: `aeon/decay.py`, decay in `protocol.py`.
