/**
 * @aeon/execution-runtime — Adapter contract
 *
 * Adapters must be whitelisted by policy engine, deterministic, idempotent.
 * VM calls execute(payload_hash, policy_token) only for allowed adapter_id.
 */

export interface AdapterResult {
  success: boolean;
  result_ref?: string;
  error_code?: string;
}

/**
 * Adapter contract. Implementations must be deterministic and idempotent.
 * policy_token is validated by dispatcher (whitelist) before invoke.
 */
export interface Adapter {
  readonly id: string;
  execute(payload_hash: string, policy_token: string): Promise<AdapterResult> | AdapterResult;
}

/** Registry: adapter_id → Adapter. Dispatcher uses this for CALL_ADAPTER. */
export type AdapterRegistry = Map<string, Adapter>;

export function createAdapterRegistry(adapters: Adapter[]): AdapterRegistry {
  const map = new Map<string, Adapter>();
  for (const a of adapters) {
    map.set(a.id, a);
  }
  return map;
}
