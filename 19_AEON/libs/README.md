# ÆON Libs — Shared Libraries

Reusable code so services stay clean. **Put Φ math primitives here — not inside services.**

**Structure:**
```
libs/
├── crypto/
├── math/           # Φ decay, scoring primitives
├── graph/          # DAG primitives
├── common-types/   # Phi, PhiState, constants
└── logging/        # observability
```

**Important:** Φ math (decay formula, mint value, scoring) lives in libs/math; services import, not duplicate.

**Spec:** [docs/aeon/PRODUCTION_TREE.md](../../docs/aeon/PRODUCTION_TREE.md)
