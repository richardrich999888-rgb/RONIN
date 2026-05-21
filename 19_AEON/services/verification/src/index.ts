/**
 * @aeon/verification
 *
 * Consumes SIGNAL_RECEIVED from bus; validates (payload_hash, origin_did); emits SIGNAL_VERIFIED.
 * Rejected signals are never published. Kernel accepts only SIGNAL_VERIFIED.
 *
 * RFC-AEON-0003: Verification boundary; kernel accepts only verified input.
 */

import type { Transport } from "@aeon/event-bus";
import { createEventPublisher, createEventSubscriber } from "@aeon/event-bus";
import type { SignalReceivedEvent, SignalVerifiedEvent } from "@aeon/event-schema";
import { PROTOCOL_VERSION } from "@aeon/event-schema";
import { randomUUID } from "node:crypto";

export interface VerificationOptions {
  /** Shared event bus transport. */
  transport: Transport;
  /** Confidence score for verified signals (0–1). Default 0.9. */
  confidenceScore?: number;
  /** Origin DID for emitted events. Default "did:aeon:verification". */
  originDid?: string;
}

/**
 * Validates a SIGNAL_RECEIVED payload. v0: payload_hash non-empty; origin_did not checked for validity.
 * Returns error message or null if valid.
 */
export function validateSignalReceived(event: SignalReceivedEvent): string | null {
  const { payload, metadata } = event;
  if (!payload.payload_hash || typeof payload.payload_hash !== "string" || payload.payload_hash.trim() === "") {
    return "payload_hash required and must be non-empty";
  }
  if (!metadata.origin_did || typeof metadata.origin_did !== "string") {
    return "metadata.origin_did required";
  }
  return null;
}

/**
 * Build SIGNAL_VERIFIED from validated SIGNAL_RECEIVED. Same decision_id; new event_id; nonce + 1.
 */
export function buildSignalVerified(
  received: SignalReceivedEvent,
  options: { confidenceScore?: number; originDid?: string }
): SignalVerifiedEvent {
  const confidence = options.confidenceScore ?? 0.9;
  const originDid = options.originDid ?? "did:aeon:verification";
  return {
    type: "SIGNAL_VERIFIED",
    metadata: {
      event_id: `evt_${randomUUID()}`,
      decision_id: received.metadata.decision_id,
      nonce: received.metadata.nonce + 1,
      timestamp: Date.now(),
      payload_hash: received.payload.payload_hash,
      protocol_version: PROTOCOL_VERSION,
      origin_did: originDid,
      previous_event_hash: received.metadata.event_id,
    },
    payload: {
      payload_hash: received.payload.payload_hash,
      confidence_score: confidence,
      verification_flag: true,
    },
  };
}

/**
 * Create verification service: subscribe to SIGNAL_RECEIVED, validate, publish SIGNAL_VERIFIED.
 */
export function createVerification(options: VerificationOptions): {
  start: () => void;
  shutdown: () => Promise<void>;
} {
  const { transport } = options;
  const publisher = createEventPublisher(transport);
  const subscriber = createEventSubscriber(transport);

  subscriber.subscribe({
    eventType: "SIGNAL_RECEIVED",
    handler: (event, ack) => {
      const received = event as SignalReceivedEvent;
      const err = validateSignalReceived(received);
      if (err) {
        ack(received.metadata.event_id);
        return;
      }
      const verified = buildSignalVerified(received, {
        confidenceScore: options.confidenceScore,
        originDid: options.originDid,
      });
      publisher.publish(verified);
      ack(received.metadata.event_id);
    },
  });

  return {
    start() {},
    async shutdown() {},
  };
}
