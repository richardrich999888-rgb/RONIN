/**
 * @aeon/execution-runtime — Execution dispatcher
 *
 * Subscribes to EXECUTE_ACTION; launches sandbox VM; emits EXECUTION_CONFIRMED or EXECUTION_FAILED.
 * Stateless. Does not modify kernel; does not emit kernel events directly.
 */

import type { ExecuteActionPayload } from "@aeon/event-schema";
import type { ExecutionReport } from "./resource_meter.js";
import type { ContractRegistry } from "./vm_runtime.js";
import type { AdapterRegistry } from "./adapter_interface.js";
import { runVM } from "./vm_runtime.js";

export interface ExecutionConfirmed {
  kind: "EXECUTION_CONFIRMED";
  contract_id: string;
  result_ref: string;
  report: ExecutionReport;
}

export interface ExecutionFailed {
  kind: "EXECUTION_FAILED";
  contract_id: string;
  error_code: string;
  report: ExecutionReport;
}

export type DispatchResult = ExecutionConfirmed | ExecutionFailed;

export interface DispatcherOptions {
  contractRegistry: ContractRegistry;
  adapterRegistry: AdapterRegistry;
  /** Resolve policy_token to allowed adapter ids. v0: allow all if token present. */
  getAllowedAdapters: (policyToken: string) => Set<string>;
  maxInstructions?: number;
}

/**
 * Process one EXECUTE_ACTION event. Returns EXECUTION_CONFIRMED or EXECUTION_FAILED.
 * Stateless; does not hold event stream.
 */
export async function processExecuteAction(
  decisionId: string,
  payload: ExecuteActionPayload,
  options: DispatcherOptions
): Promise<DispatchResult> {
  const { contract_id, payload_hash, policy_token } = payload;
  const allowedAdapters = options.getAllowedAdapters(policy_token);

  const result = await runVM(
    decisionId,
    contract_id,
    { payload_hash, policy_token },
    {
      contractRegistry: options.contractRegistry,
      adapterRegistry: options.adapterRegistry,
      allowedAdapters,
      maxInstructions: options.maxInstructions,
    }
  );

  if (result.success && result.result_ref) {
    return {
      kind: "EXECUTION_CONFIRMED",
      contract_id,
      result_ref: result.result_ref,
      report: result.report,
    };
  }

  return {
    kind: "EXECUTION_FAILED",
    contract_id,
    error_code: result.error_code ?? "EXECUTION_FAILED",
    report: result.report,
  };
}
