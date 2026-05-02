# erl-ledger — Causal DAG Engine

Causal event graph: prediction → outcome links, causal indexing.

**Structure (planned):**
```
erl-ledger/
├── graph/        # node.rs, edge.rs, causal_rules.rs
├── storage/
├── indexer/
└── query-api/
```

**Responsibilities:** Maintain prediction → outcome links; append/get/update Phi; list by owner/state; DAG edges. MVP: `aeon/erl.py` at repo root.
