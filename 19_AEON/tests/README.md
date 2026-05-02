# ÆON Tests — Protocol Stack Tests

**Structure:**
```
tests/
├── integration/   # Cross-service flows: SDK → kernel → ledger → execution
├── load/          # Throughput, latency
├── simulation/    # Critical for economic systems (decay, scoring, incentives)
└── fuzz/          # Protocol and ledger fuzzing
```

**Note:** Current unit tests for MVP live at repo root: `tests/unit_aeon/`. Production integration/load/simulation/fuzz live here under aeon/.

**Spec:** [docs/aeon/PRODUCTION_TREE.md](../../docs/aeon/PRODUCTION_TREE.md)
