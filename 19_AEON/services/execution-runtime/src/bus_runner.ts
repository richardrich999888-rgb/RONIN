/**
 * @aeon/execution-runtime — Bus wiring
 *
 * Subscribes to EXECUTE_ACTION; runs processExecuteAction; publishes EXECUTION_CONFIRMED or EXECUTION_FAILED.
 * Uses same transport as kernel-adapter, policy-engine, verification.
 */

import type { Transport } from "@aeon/event-bus";
import { createEventPublisher, createEventSubscriber } from "@aeon/event-bus";
import type {
  ExecuteActionEvent,
  ExecutionConfirmedEvent,
  ExecutionFailedEvent,
} from "@aeon/event-schema";
import { PROTOCOL_VERSION } from "@aeon/event-schema";
import { randomUUID } from "node:crypto";
import type { ContractRegistry } from "./vm_runtime.js";
import type { AdapterRegistry } from "./adapter_interface.js";
import { processExecuteAction } from "./execution_dispatcher.js";

export interface BusRunnerOptions {
  /** Shared event bus transport. */
  transport: Transport;
  contractRegistry: ContractRegistry;
  adapterRegistry: AdapterRegistry;
  getAllowedAdapters: (policyToken: string) => Set<string>;
  maxInstructions?: number;
  /** Origin DID for emitted events. Default "did:aeon:execution-runtime". */
  originDid?: string;
}

function buildExecutionConfirmed(
  executeAction: ExecuteActionEvent,
  resultRef: string,
  originDid: string
): ExecutionConfirmedEvent {
  return {
    type: "EXECUTION_CONFIRMED",
    metadata: {
      event_id: `evt_${randomUUID()}`,
      decision_id: executeAction.metadata.decision_id,
      nonce: executeAction.metadata.nonce + 1,
      timestamp: Date.now(),
      payload_hash: executeAction.metadata.payload_hash,
      protocol_version: PROTOCOL_VERSION,
      origin_did: originDid,
      previous_event_hash: executeAction.metadata.event_id,
    },
    payload: {
      contract_id: executeAction.payload.contract_id,
      result_ref: resultRef,
    },
  };
}

function buildExecutionFailed(
  executeAction: ExecuteActionEvent,
  errorCode: string,
  originDid: string
): ExecutionFailedEvent {
  return {
    type: "EXECUTION_FAILED",
    metadata: {
      event_id: `evt_${randomUUID()}`,
      decision_id: executeAction.metadata.decision_id,
      nonce: executeAction.metadata.nonce + 1,
      timestamp: Date.now(),
      payload_hash: executeAction.metadata.payload_hash,
      protocol_version: PROTOCOL_VERSION,
      origin_did: originDid,
      previous_event_hash: executeAction.metadata.event_id,
    },
    payload: {
      contract_id: executeAction.payload.contract_id,
      error_code: errorCode,
    },
  };
}

/**
 * Create bus-wired execution runtime: subscribe EXECUTE_ACTION, run VM, publish CONFIRMED/FAILED.
 */
export function createBusRunner(options: BusRunnerOptions): {
  start: () => void;
  shutdown: () => Promise<void>;
} {
  const { transport, contractRegistry, adapterRegistry, getAllowedAdapters, maxInstructions } = options;
  const originDid = options.originDid ?? "did:aeon:execution-runtime";
  const publisher = createEventPublisher(transport);
  const subscriber = createEventSubscriber(transport);

  subscriber.subscribe({
    eventType: "EXECUTE_ACTION",
    handler: async (event, ack) => {
      const executeAction = event as ExecuteActionEvent;
      const result = await processExecuteAction(
        executeAction.metadata.decision_id,
        executeAction.payload,
        {
          contractRegistry,
          adapterRegistry,
          getAllowedAdapters,
          maxInstructions,
        }
      );
      if (result.kind === "EXECUTION_CONFIRMED") {
        publisher.publish(
          buildExecutionConfirmed(executeAction, result.result_ref, originDid)
        );
      } else {
        publisher.publish(
          buildExecutionFailed(executeAction, result.error_code, originDid)
        );
      }
      ack(executeAction.metadata.event_id);
    },
  });

  return {
    start() {},
    async shutdown() {},
  };
}
