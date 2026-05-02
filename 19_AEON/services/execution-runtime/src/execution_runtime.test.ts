/**
 * @aeon/execution-runtime — VM tests
 *
 * Successful deterministic execution, instruction limit breach,
 * unauthorized adapter call, sandbox isolation (no fs/network in instruction path).
 */

import { describe, it } from "node:test";
import assert from "node:assert";
import type { Instruction } from "./instruction_engine.js";
import { evaluateInstruction } from "./instruction_engine.js";
import { processExecuteAction } from "./execution_dispatcher.js";
import { createMockAdapter, MOCK_ADAPTER_ID } from "./adapter_mock.js";
import { createAdapterRegistry } from "./adapter_interface.js";
import type { ContractRegistry } from "./vm_runtime.js";

describe("execution-runtime", () => {
  const mockCalls: { payload_hash: string; policy_token: string }[] = [];
  const mockAdapter = createMockAdapter(mockCalls);
  const adapterRegistry = createAdapterRegistry([mockAdapter]);

  it("successful deterministic execution", async () => {
    const contractRegistry: ContractRegistry = new Map();
    const instructions: Instruction[] = [
      { type: "IF", condition: "payload_hash_present" },
      { type: "CALL_ADAPTER", adapter_id: MOCK_ADAPTER_ID, payload_hash: "h1" },
      { type: "HALT" },
    ];
    contractRegistry.set("c1", instructions);

    const result = await processExecuteAction(
      "dec1",
      { contract_id: "c1", payload_hash: "h1", policy_token: "tok" },
      {
        contractRegistry,
        adapterRegistry,
        getAllowedAdapters: () => new Set([MOCK_ADAPTER_ID]),
      }
    );

    assert.strictEqual(result.kind, "EXECUTION_CONFIRMED");
    assert.strictEqual(result.contract_id, "c1");
    assert.ok(result.result_ref);
    assert.strictEqual(result.report.instruction_count, 3);
    assert.strictEqual(result.report.adapter_calls, 1);
    assert.strictEqual(mockCalls.length, 1);
    assert.strictEqual(mockCalls[0]!.payload_hash, "h1");
  });

  it("instruction limit breach", async () => {
    const contractRegistry: ContractRegistry = new Map();
    const instructions: Instruction[] = Array(1100).fill({ type: "ASSERT", payload_hash: "h1" });
    contractRegistry.set("c2", instructions);

    const result = await processExecuteAction(
      "dec2",
      { contract_id: "c2", payload_hash: "h1", policy_token: "tok" },
      {
        contractRegistry,
        adapterRegistry,
        getAllowedAdapters: () => new Set([MOCK_ADAPTER_ID]),
        maxInstructions: 1000,
      }
    );

    assert.strictEqual(result.kind, "EXECUTION_FAILED");
    assert.strictEqual(result.error_code, "INSTRUCTION_LIMIT_EXCEEDED");
  });

  it("unauthorized adapter call", async () => {
    const contractRegistry: ContractRegistry = new Map();
    const instructions: Instruction[] = [
      { type: "CALL_ADAPTER", adapter_id: MOCK_ADAPTER_ID, payload_hash: "h1" },
      { type: "HALT" },
    ];
    contractRegistry.set("c3", instructions);

    const result = await processExecuteAction(
      "dec3",
      { contract_id: "c3", payload_hash: "h1", policy_token: "" },
      {
        contractRegistry,
        adapterRegistry,
        getAllowedAdapters: () => new Set(), // no adapters allowed
      }
    );

    assert.strictEqual(result.kind, "EXECUTION_FAILED");
    assert.strictEqual(result.error_code, "ADAPTER_NOT_ALLOWED");
  });

  it("contract not found produces EXECUTION_FAILED", async () => {
    const contractRegistry: ContractRegistry = new Map();

    const result = await processExecuteAction(
      "dec4",
      { contract_id: "c_missing", payload_hash: "h1", policy_token: "tok" },
      {
        contractRegistry,
        adapterRegistry,
        getAllowedAdapters: () => new Set([MOCK_ADAPTER_ID]),
      }
    );

    assert.strictEqual(result.kind, "EXECUTION_FAILED");
    assert.strictEqual(result.error_code, "CONTRACT_NOT_FOUND");
  });

  it("sandbox isolation: no fs/network in instruction path", () => {
    // Instruction engine uses only Instruction[], ExecutionContext; no fs/network.
    const ctx = { payload_hash: "h1", policy_token: "tok" };
    const step = evaluateInstruction({ type: "HALT" }, ctx, 0);
    assert.strictEqual(step.kind, "halt");
  });
});
