/**
 * @aeon/event-bus — Transport abstraction
 *
 * Pluggable transport layer. No hard vendor dependency in core code.
 * Implementations: InMemoryTransport (dev), NatsTransport (placeholder for production).
 */

import type { AEONEvent } from "@aeon/event-schema";

/** Envelope: event + routing metadata. Transport delivers by channel. */
export interface EventEnvelope {
  event: AEONEvent;
  channel: string;
  tier: OrderingTier;
  publishedAt: number;
  /** Causal chain: hash of previous envelope (optional; for ordering/replay). */
  previousEnvelopeHash?: string;
}

/** Ordering tier: Tier 1 strict, Tier 2 best-effort, Tier 3 buffered. */
export type OrderingTier = 1 | 2 | 3;

/** Handler: async-safe, idempotent, non-blocking. ack(event_id) when processed. */
export type EventHandler = (
  envelope: EventEnvelope,
  ack: (eventId: string) => void | Promise<void>
) => void | Promise<void>;

/**
 * Transport interface. Implementations must preserve Tier 1 ordering per channel.
 */
export interface Transport {
  /** Publish envelope. Tier 1: strict FIFO per channel. */
  publish(envelope: EventEnvelope): void | Promise<void>;

  /** Subscribe to channel. Handlers invoked in order for Tier 1. */
  subscribe(channel: string, handler: EventHandler): () => void;

  /** Acknowledge event (e.g. for at-least-once semantics). Optional. */
  ack?(eventId: string): void | Promise<void>;
}
