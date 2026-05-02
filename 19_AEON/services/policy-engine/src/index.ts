/**
 * @aeon/policy-engine
 *
 * Subscribes to EXECUTION_ELIGIBLE; evaluates ALLOW/DENY/DELAY (v0: ALLOW when eligible);
 * publishes EXECUTE_ACTION with policy_token. Kernel only advances ELIGIBLE → EXECUTING on ALLOW.
 *
 * RFC-AEON-0005: Policy registry, rule evaluator, rate controller.
 */

import type { Transport } from "@aeon/event-bus";
import { createEventPublisher, createEventSubscriber } from "@aeon/event-bus";
import type { ExecutionEligibleEvent, ExecuteActionEvent } from "@aeon/event-schema";
import { PROTOCOL_VERSION } from "@aeon/event-schema";
import { randomUUID } from "node:crypto";

export type PolicyResult = "ALLOW" | "DENY" | "DELAY";

export interface PolicyEngineOptions {
  /** Shared event bus transport. */
  transport: Transport;
  /** v0: policy token string for EXECUTE_ACTION. Default "allow". */
  policyToken?: string;
  /** Origin DID for emitted events. Default "did:aeon:policy-engine". */
  originDid?: string;
}

/**
 * Evaluate policy for an EXECUTION_ELIGIBLE event. v0: always ALLOW.
 * Deterministic; no I/O. Extend for rate limits, governance rules.
 */
export function evaluate(_decisionId: string, _payload: ExecutionEligibleEvent["payload"]): PolicyResult {
  return "ALLOW";
}

/**
 * Build EXECUTE_ACTION from EXECUTION_ELIGIBLE. Same decision_id; new event_id; nonce + 1.
 */
function buildExecuteAction(
  eligible: ExecutionEligibleEvent,
  options: { policyToken: string; originDid: string }
): ExecuteActionEvent {
  return {
    type: "EXECUTE_ACTION",
    metadata: {
      event_id: `evt_${randomUUID()}`,
      decision_id: eligible.metadata.decision_id,
      nonce: eligible.metadata.nonce + 1,
      timestamp: Date.now(),
      payload_hash: eligible.metadata.payload_hash,
      protocol_version: PROTOCOL_VERSION,
      origin_did: options.originDid,
      previous_event_hash: eligible.metadata.event_id,
    },
    payload: {
      contract_id: eligible.payload.contract_id,
      payload_hash: eligible.payload.payload_hash,
      policy_token: options.policyToken,
    },
  };
}

/**
 * Create policy engine: subscribe to EXECUTION_ELIGIBLE, evaluate, publish EXECUTE_ACTION on ALLOW.
 */
export function createPolicyEngine(options: PolicyEngineOptions): {
  start: () => void;
  shutdown: () => Promise<void>;
} {
  const { transport } = options;
  const policyToken = options.policyToken ?? "allow";
  const originDid = options.originDid ?? "did:aeon:policy-engine";
  const publisher = createEventPublisher(transport);
  const subscriber = createEventSubscriber(transport);

  subscriber.subscribe({
    eventType: "EXECUTION_ELIGIBLE",
    handler: (event, ack) => {
      const eligible = event as ExecutionEligibleEvent;
      const outcome = evaluate(eligible.metadata.decision_id, eligible.payload);
      if (outcome !== "ALLOW") {
        ack(eligible.metadata.event_id);
        return;
      }
      const executeAction = buildExecuteAction(eligible, { policyToken, originDid });
      publisher.publish(executeAction);
      ack(eligible.metadata.event_id);
    },
  });

  return {
    start() {},
    async shutdown() {},
  };
}
