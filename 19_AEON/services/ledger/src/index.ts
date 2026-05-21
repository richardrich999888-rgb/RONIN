/**
 * @aeon/ledger
 *
 * Causal ledger domain — append-only DAG; decision graph.
 * Responsibility: consume STATE_CHANGED / EXECUTION_* / POLICY_AUDIT; append nodes/edges; query API.
 * Does NOT trigger execution. Does NOT contain business logic in this scaffold.
 *
 * RFC-AEON-0004: Causal Ledger & Decision Graph.
 * Layer boundary: Ledger only. No mixing with Verification, Kernel, or Execution Runtime.
 */

export function createLedgerAdapter(_options: { bus: unknown }): { append: () => void; query: () => void } {
  return {
    append: () => {},
    query: () => {},
  };
}
