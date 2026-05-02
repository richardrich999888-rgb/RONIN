/**
 * @aeon/execution-runtime — VM runtime
 *
 * Loads instruction list for contract_id, runs sandbox, produces execution report.
 * Kernel-authorized only; stateless per execution. RFC-AEON-0002.
 */

import type { Instruction } from "./instruction_engine.js";
import type { ExecutionContext } from "./instruction_engine.js";
import { createResourceMeter } from "./resource_meter.js";
import type { ExecutionReport } from "./resource_meter.js";
import { runSandbox } from "./sandbox_executor.js";
import type { AdapterRegistry } from "./adapter_interface.js";

/** Contract registry: contract_id → instructions. v0: in-memory only. */
export type ContractRegistry = Map<string, Instruction[]>;

export interface VMRuntimeOptions {
  contractRegistry: ContractRegistry;
  adapterRegistry: AdapterRegistry;
  /** Adapter ids allowed for this execution (from policy_token / whitelist). */
  allowedAdapters: Set<string>;
  maxInstructions?: number;
}

export interface RunResult {
  success: boolean;
  result_ref?: string;
  error_code?: string;
  report: ExecutionReport;
}

/**
 * Run VM for one EXECUTE_ACTION. Load instructions by contract_id, run sandbox, return report.
 * Stateless; sandbox resets after run.
 */
export async function runVM(
  decisionId: string,
  contractId: string,
  context: ExecutionContext,
  options: VMRuntimeOptions
): Promise<RunResult> {
  const instructions = options.contractRegistry.get(contractId);
  if (!instructions || instructions.length === 0) {
    const meter = createResourceMeter(decisionId, contractId);
    meter.startTimer();
    meter.stopTimer();
    return {
      success: false,
      error_code: "CONTRACT_NOT_FOUND",
      report: meter.getExecutionReport(false, "CONTRACT_NOT_FOUND"),
    };
  }

  const meter = createResourceMeter(decisionId, contractId);
  meter.startTimer();

  const sandboxResult = await runSandbox(
    instructions,
    context,
    options.adapterRegistry,
    options.allowedAdapters,
    meter,
    { maxInstructions: options.maxInstructions ?? 1000 }
  );

  meter.stopTimer();

  const report = meter.getExecutionReport(
    sandboxResult.success,
    sandboxResult.error_code
  );

  return {
    success: sandboxResult.success,
    result_ref: sandboxResult.result_ref,
    error_code: sandboxResult.error_code,
    report,
  };
}
