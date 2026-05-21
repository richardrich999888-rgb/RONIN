/**
 * @aeon/telemetry
 *
 * Event tap (read-only subscription to kernel/runtime events), metric engine,
 * trace collector. Kernel MUST NOT wait for telemetry ack; non-intrusive.
 *
 * RFC-AEON-0007: decision_latency_index, execution_density_ratio, etc.
 */

export function createTelemetry(): { shutdown: () => Promise<void> } {
  return {
    shutdown: async () => {},
  };
}
