# zk-verifier — Proof Validation Gateway

Outcome validation proofs. Don’t overbuild circuits at first.

**Structure (planned):**
```
zk-verifier/
├── stark/
├── circuits/
├── verifier-api/
└── queue/
```

**Focus:** Prove “condition was met” (outcome validation), not entropy. MVP: `verify_por` stub (delta_s > 0).
