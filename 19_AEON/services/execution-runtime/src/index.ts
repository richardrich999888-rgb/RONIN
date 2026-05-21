/**
 * @aeon/execution-runtime
 *
 * Execution VM: runs only kernel-authorized actions in a strict sandbox.
 * Consumes EXECUTE_ACTION; emits EXECUTION_CONFIRMED or EXECUTION_FAILED.
 * RFC-AEON-0002. Does not modify kernel; does not emit kernel events directly.
 */

export type { Instruction, InstructionType, ExecutionContext, StepResult } from "./instruction_engine.js";
export { evaluateInstruction } from "./instruction_engine.js";

export type { ExecutionReport } from "./resource_meter.js";
export { createResourceMeter } from "./resource_meter.js";

export type { Adapter, AdapterResult, AdapterRegistry } from "./adapter_interface.js";
export { createAdapterRegistry } from "./adapter_interface.js";

export { createMockAdapter, MOCK_ADAPTER_ID } from "./adapter_mock.js";
export type { MockAdapterCall } from "./adapter_mock.js";

export type { SandboxLimits, SandboxResult } from "./sandbox_executor.js";
export { runSandbox } from "./sandbox_executor.js";

export type { ContractRegistry, VMRuntimeOptions, RunResult } from "./vm_runtime.js";
export { runVM } from "./vm_runtime.js";

export type { DispatchResult, ExecutionConfirmed, ExecutionFailed, DispatcherOptions } from "./execution_dispatcher.js";
export { processExecuteAction } from "./execution_dispatcher.js";

export type { BusRunnerOptions } from "./bus_runner.js";
export { createBusRunner } from "./bus_runner.js";

import { createAdapterRegistry } from "./adapter_interface.js";
import { createMockAdapter } from "./adapter_mock.js";
import type { ContractRegistry } from "./vm_runtime.js";
import { MOCK_ADAPTER_ID } from "./adapter_mock.js";

/**
 * Create runtime: contract registry, adapter registry (with mock), default allowed adapters.
 * Caller wires to event bus and passes processExecuteAction(decisionId, payload, options).
 */
export function createRuntime(): {
  contractRegistry: ContractRegistry;
  adapterRegistry: ReturnType<typeof createAdapterRegistry>;
  getAllowedAdapters: (policyToken: string) => Set<string>;
  shutdown: () => Promise<void>;
} {
  const mockCalls: { payload_hash: string; policy_token: string }[] = [];
  const mockAdapter = createMockAdapter(mockCalls);
  const adapterRegistry = createAdapterRegistry([mockAdapter]);
  const contractRegistry: ContractRegistry = new Map();

  return {
    contractRegistry,
    adapterRegistry,
    getAllowedAdapters(policyToken: string) {
      if (!policyToken) return new Set();
      return new Set([MOCK_ADAPTER_ID]);
    },
    shutdown: async () => {},
  };
}
