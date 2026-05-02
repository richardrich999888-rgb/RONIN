# AEON Ledger

**Domain:** Causal ledger — append-only DAG; decision graph.

**Responsibility:** Consume events (STATE_CHANGED, EXECUTION_CONFIRMED/FAILED, POLICY_AUDIT); append nodes/edges; expose query API. Does NOT drive execution. Does NOT receive unverified input.

**Tech:** TypeScript (Node.js). Event-driven; message-bus abstraction.

**Layer:** Ledger only. No mixing with Signal Ingestion, Verification, Kernel, Policy Engine, or Execution Runtime.

**RFC:** RFC-AEON-0004 (Causal Ledger & Decision Graph).
