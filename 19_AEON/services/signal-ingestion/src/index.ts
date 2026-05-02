/**
 * @aeon/signal-ingestion
 *
 * Entry point for external signals. ingest(signal) builds SIGNAL_RECEIVED and publishes to bus.
 * Verification consumes SIGNAL_RECEIVED and emits SIGNAL_VERIFIED. No execution here.
 *
 * RFC-AEON-0003: Adapters, normalizers; only entry point for external signals.
 */

import type { Transport } from "@aeon/event-bus";
import { createEventPublisher } from "@aeon/event-bus";
import type { SignalReceivedEvent } from "@aeon/event-schema";
import { PROTOCOL_VERSION } from "@aeon/event-schema";
import { randomUUID } from "node:crypto";

export interface SignalIngestionOptions {
  /** Shared event bus transport. */
  transport: Transport;
  /** Origin DID for emitted events. Default "did:aeon:signal-ingestion". */
  originDid?: string;
}

export interface IngestSignalInput {
  source: string;
  raw_ref: string;
  payload_hash: string;
  /** Optional; if omitted a new decision_id is generated per ingest. */
  decision_id?: string;
  /** Optional nonce; default 0 for first event in decision. */
  nonce?: number;
}

/**
 * Build SIGNAL_RECEIVED from external signal. decision_id defaults to new UUID.
 */
export function buildSignalReceived(
  signal: IngestSignalInput,
  options: { originDid: string }
): SignalReceivedEvent {
  const decisionId = signal.decision_id ?? `dec_${randomUUID()}`;
  const nonce = signal.nonce ?? 0;
  return {
    type: "SIGNAL_RECEIVED",
    metadata: {
      event_id: `evt_${randomUUID()}`,
      decision_id: decisionId,
      nonce,
      timestamp: Date.now(),
      payload_hash: signal.payload_hash,
      protocol_version: PROTOCOL_VERSION,
      origin_did: options.originDid,
      previous_event_hash: "",
    },
    payload: {
      source: signal.source,
      raw_ref: signal.raw_ref,
      payload_hash: signal.payload_hash,
    },
  };
}

/**
 * Create signal ingestion: expose ingest(signal) to publish SIGNAL_RECEIVED to bus.
 */
export function createSignalIngestion(options: SignalIngestionOptions): {
  ingest: (signal: IngestSignalInput) => void;
  start: () => void;
  shutdown: () => Promise<void>;
} {
  const { transport } = options;
  const originDid = options.originDid ?? "did:aeon:signal-ingestion";
  const publisher = createEventPublisher(transport);

  return {
    ingest(signal: IngestSignalInput) {
      const event = buildSignalReceived(signal, { originDid });
      publisher.publish(event);
    },
    start() {},
    async shutdown() {},
  };
}
