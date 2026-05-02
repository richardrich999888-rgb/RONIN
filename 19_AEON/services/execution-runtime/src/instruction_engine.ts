/**
 * @aeon/execution-runtime — Deterministic instruction model (v0)
 *
 * Minimal instruction set: ASSERT, IF, CALL_ADAPTER, HALT.
 * No loops or dynamic loading. RFC-AEON-0002.
 */

export type InstructionType = "ASSERT" | "IF" | "CALL_ADAPTER" | "HALT";

/** Deterministic instruction. payload_hash required for ASSERT/CALL_ADAPTER context. */
export interface Instruction {
  type: InstructionType;
  /** Hash of payload used for ASSERT/IF and passed to adapter. */
  payload_hash?: string;
  /** Adapter id for CALL_ADAPTER; must be whitelisted. */
  adapter_id?: string;
  /** For IF: condition key; v0 only "payload_hash_present". */
  condition?: "payload_hash_present";
}

/** Execution context: payload hash from EXECUTE_ACTION, used for IF and adapters. */
export interface ExecutionContext {
  payload_hash: string;
  policy_token: string;
}

/** Result of evaluating one instruction (continue, halt, or call adapter). */
export type StepResult =
  | { kind: "continue" }
  | { kind: "halt" }
  | { kind: "call_adapter"; adapter_id: string; payload_hash: string };

/**
 * Evaluate a single instruction. Deterministic; no I/O.
 * IF uses condition payload_hash_present: continue if context.payload_hash non-empty.
 */
export function evaluateInstruction(
  instruction: Instruction,
  context: ExecutionContext,
  pc: number
): StepResult {
  switch (instruction.type) {
    case "ASSERT":
      if (!instruction.payload_hash || instruction.payload_hash !== context.payload_hash) {
        throw new Error("VM_ASSERT_FAILED");
      }
      return { kind: "continue" };

    case "IF":
      if (instruction.condition === "payload_hash_present") {
        if (!context.payload_hash) return { kind: "halt" };
      }
      return { kind: "continue" };

    case "CALL_ADAPTER":
      if (!instruction.adapter_id) throw new Error("VM_INVALID_INSTRUCTION");
      return {
        kind: "call_adapter",
        adapter_id: instruction.adapter_id,
        payload_hash: instruction.payload_hash ?? context.payload_hash,
      };
    case "HALT":
      return { kind: "halt" };
    default:
      throw new Error("VM_UNKNOWN_INSTRUCTION");
  }
}
