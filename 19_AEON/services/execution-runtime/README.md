# @aeon/execution-runtime (TS)

Execution VM: runs only kernel-authorized actions in a strict sandbox. Consumes EXECUTE_ACTION; emits EXECUTION_CONFIRMED or EXECUTION_FAILED. RFC-AEON-0002.

## Modules

- **instruction_engine** — Minimal instruction set: ASSERT, IF, CALL_ADAPTER, HALT. No loops or dynamic loading.
- **resource_meter** — instruction_count, adapter_calls, resource_units, time_slice_ms; getExecutionReport().
- **adapter_interface** — execute(payload_hash, policy_token); whitelisted, deterministic, idempotent.
- **adapter_mock** — Mock adapter; no real side effects; records calls for tests.
- **sandbox_executor** — Runs instruction list with limits; no fs/network; instruction count limit; reset after run.
- **vm_runtime** — Loads contract instructions, runs sandbox, returns execution report.
- **execution_dispatcher** — processExecuteAction(decisionId, payload, options) → EXECUTION_CONFIRMED | EXECUTION_FAILED.

## Usage

```ts
import { createRuntime, processExecuteAction } from "@aeon/execution-runtime";

const runtime = createRuntime();
runtime.contractRegistry.set("c1", [
  { type: "IF", condition: "payload_hash_present" },
  { type: "CALL_ADAPTER", adapter_id: "mock", payload_hash: "h1" },
  { type: "HALT" },
]);

const result = await processExecuteAction(
  "dec1",
  { contract_id: "c1", payload_hash: "h1", policy_token: "tok" },
  {
    contractRegistry: runtime.contractRegistry,
    adapterRegistry: runtime.adapterRegistry,
    getAllowedAdapters: runtime.getAllowedAdapters,
  }
);
// result.kind === "EXECUTION_CONFIRMED" | "EXECUTION_FAILED"
```

## Build and test

```bash
npm run build
npm run test
```

No kernel logic; does not emit kernel events directly. VM decides HOW; kernel decides IF.
