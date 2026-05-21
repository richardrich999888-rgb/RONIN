/**
 * @aeon/execution-runtime — Mock adapter
 *
 * No real-world side effects. Records calls for tests.
 * RFC-AEON-0002: adapter mock only in v0.
 */

import type { Adapter, AdapterResult } from "./adapter_interface.js";

export const MOCK_ADAPTER_ID = "mock";

export interface MockAdapterCall {
  payload_hash: string;
  policy_token: string;
}

export function createMockAdapter(calls: MockAdapterCall[]): Adapter {
  return {
    id: MOCK_ADAPTER_ID,
    execute(payload_hash: string, policy_token: string): AdapterResult {
      calls.push({ payload_hash, policy_token });
      return {
        success: true,
        result_ref: `mock:${payload_hash.slice(0, 8)}`,
      };
    },
  };
}
