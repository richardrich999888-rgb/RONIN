/**
 * @aeon/execution-runtime — Sandbox executor
 *
 * Enforces: no filesystem, no unrestricted network, instruction count limit.
 * Runs instruction list in bounded loop; resets after every execution.
 * v0: in-process with strict limits. No dynamic loading.
 */

import type { Instruction } from "./instruction_engine.js";
import {
  evaluateInstruction,
  type ExecutionContext,
  type StepResult,
} from "./instruction_engine.js";
import type { AdapterRegistry } from "./adapter_interface.js";

export interface SandboxLimits {
  maxInstructions: number;
}

const DEFAULT_LIMITS: SandboxLimits = {
  maxInstructions: 1000,
};

export interface SandboxResult {
  success: boolean;
  result_ref?: string;
  error_code?: string;
  instruction_count: number;
}

export type ResourceMeterLike = {
  addInstruction(units?: number): void;
  addAdapterCall(): void;
  getExecutionReport(success: boolean, errorCode?: string): { instruction_count: number };
};

/**
 * Execute instruction list in sandbox. Throws on limit breach or invalid adapter.
 * Deterministic; no fs/network except via adapter interface.
 */
export async function runSandbox(
  instructions: Instruction[],
  context: ExecutionContext,
  adapterRegistry: AdapterRegistry,
  allowedAdapters: Set<string>,
  meter: ResourceMeterLike,
  limits: SandboxLimits = DEFAULT_LIMITS
): Promise<SandboxResult> {
  let resultRef: string | undefined;
  let pc = 0;

  while (pc < instructions.length) {
    if (meter.getExecutionReport(true).instruction_count >= limits.maxInstructions) {
      return {
        success: false,
        error_code: "INSTRUCTION_LIMIT_EXCEEDED",
        instruction_count: meter.getExecutionReport(true).instruction_count,
      };
    }

    const instruction = instructions[pc];
    meter.addInstruction(1);

    let step: StepResult;
    try {
      step = evaluateInstruction(instruction, context, pc);
    } catch (e) {
      const msg = e instanceof Error ? e.message : "VM_ERROR";
      return {
        success: false,
        error_code: msg,
        instruction_count: meter.getExecutionReport(true).instruction_count,
      };
    }

    if (step.kind === "halt") {
      break;
    }
    if (step.kind === "call_adapter") {
      if (!allowedAdapters.has(step.adapter_id)) {
        return {
          success: false,
          error_code: "ADAPTER_NOT_ALLOWED",
          instruction_count: meter.getExecutionReport(true).instruction_count,
        };
      }
      const adapter = adapterRegistry.get(step.adapter_id);
      if (!adapter) {
        return {
          success: false,
          error_code: "ADAPTER_NOT_FOUND",
          instruction_count: meter.getExecutionReport(true).instruction_count,
        };
      }
      meter.addAdapterCall();
      const adapterResult = await Promise.resolve(
        adapter.execute(step.payload_hash, context.policy_token)
      );
      if (!adapterResult.success) {
        return {
          success: false,
          error_code: adapterResult.error_code ?? "ADAPTER_FAILED",
          instruction_count: meter.getExecutionReport(true).instruction_count,
        };
      }
      resultRef = adapterResult.result_ref;
    }
    pc += 1;
  }

  return {
    success: true,
    result_ref: resultRef,
    instruction_count: meter.getExecutionReport(true).instruction_count,
  };
}
