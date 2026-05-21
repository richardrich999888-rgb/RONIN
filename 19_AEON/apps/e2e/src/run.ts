/**
 * AEON single-node E2E
 *
 * One process: InMemoryTransport, verification, kernel-adapter, policy-engine,
 * execution-runtime (createRuntime + createBusRunner), signal-ingestion.
 * Ingest one signal; assert EXECUTION_CONFIRMED on the bus.
 *
 * Prereqs: build kernel (cargo build --release in services/kernel), build libs + services.
 */

import { InMemoryTransport } from "@aeon/event-bus";
import { createEventSubscriber } from "@aeon/event-bus";
import type { AEONEvent } from "@aeon/event-schema";
import { createKernelAdapter } from "@aeon/kernel-adapter";
import { createPolicyEngine } from "@aeon/policy-engine";
import { createRuntime, createBusRunner } from "@aeon/execution-runtime";
import { createSignalIngestion } from "@aeon/signal-ingestion";
import { createVerification } from "@aeon/verification";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const E2E_DECISION_ID = "dec_e2e_test";
const E2E_CONTRACT_ID = `contract:${E2E_DECISION_ID}`;

/** Monorepo root (aeon/): from apps/e2e/dist/run.js go up two levels. */
const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const kernelPath = join(repoRoot, "services", "kernel", "target", "release", "aeon-kernel");

function main(): void {
  const transport = new InMemoryTransport();

  const verification = createVerification({ transport });
  const kernelAdapter = createKernelAdapter({ transport, kernelPath });
  const policyEngine = createPolicyEngine({ transport });
  const runtime = createRuntime();
  runtime.contractRegistry.set(E2E_CONTRACT_ID, [{ type: "HALT" }]);
  const busRunner = createBusRunner({
    transport,
    contractRegistry: runtime.contractRegistry,
    adapterRegistry: runtime.adapterRegistry,
    getAllowedAdapters: runtime.getAllowedAdapters,
  });
  const signalIngestion = createSignalIngestion({ transport });

  const confirmed: AEONEvent[] = [];
  const subscriber = createEventSubscriber(transport);
  subscriber.subscribe({
    eventType: "EXECUTION_CONFIRMED",
    handler: (event, ack) => {
      confirmed.push(event);
      ack(event.metadata.event_id);
    },
  });

  verification.start();
  kernelAdapter.start();
  policyEngine.start();
  busRunner.start();
  signalIngestion.start();

  signalIngestion.ingest({
    source: "e2e",
    raw_ref: "r1",
    payload_hash: "h1",
    decision_id: E2E_DECISION_ID,
    nonce: 0,
  });

  setTimeout(() => {
    if (confirmed.length === 0) {
      console.error("E2E FAIL: no EXECUTION_CONFIRMED received");
      process.exit(1);
    }
    const ev = confirmed[0];
    if (ev.type !== "EXECUTION_CONFIRMED") {
      console.error("E2E FAIL: expected EXECUTION_CONFIRMED, got", ev.type);
      process.exit(1);
    }
    console.log("E2E OK: EXECUTION_CONFIRMED", ev.payload.result_ref);
    process.exit(0);
  }, 5000);
}

main();
