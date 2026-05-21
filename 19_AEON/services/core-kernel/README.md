# core-kernel — Execution Kernel (Architecture Council Spec)

Protocol state machine and execution eligibility. Kernel modules only emit events — they never execute actions.

**Canonical structure:** [docs/aeon/KERNEL_DESIGN_SPEC.md](../../../docs/aeon/KERNEL_DESIGN_SPEC.md)

**Council-agreed layout (execution-kernel):**
```
core-kernel/
├── event-core/         # internal_bus, event_schema
├── state-machine/     # lifecycle_states, transition_rules, guards
├── decision-model/    # commitment_object, thresholds, expiry
├── trigger-engine/    # evaluator, signal_matcher
├── execution-authority/  # eligibility_gate, policy_bridge
├── policy-engine/     # governance_rules, constraint_solver
├── scheduler/         # time_events, decay_manager
└── audit-log/         # append_store, hash_chain
```

**Lifecycle (deterministic):** PROPOSED → VALIDATED → ELIGIBLE → EXECUTING → EXECUTED | FAILED. MVP kernel lives at repo root (`types.py`, `protocol.py`) until refactor.
