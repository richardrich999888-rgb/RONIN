# execution-engine — Kinetic Contract Runtime

Evaluates conditions, executes actions, updates ledger state.

**Structure (planned):**
```
execution-engine/
├── vm/
├── scheduler/
├── trigger-evaluator/
├── action-dispatcher/
└── sandbox/
```

**Responsibilities:** Condition evaluation, kinetic transition (latent → kinetic), action dispatch, policy/rate limits. MVP: `execute_kinetic_contract` in `aeon/protocol.py`.
