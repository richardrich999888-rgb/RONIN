/**
 * @aeon/event-bus — NATS transport (placeholder)
 *
 * Production transport: NATS JetStream or Core. Not implemented yet.
 * Use InMemoryTransport for dev/single-node; swap to this when cluster is required.
 */

import type { EventEnvelope, EventHandler, Transport } from "./transport_adapter.js";

export class NatsTransport implements Transport {
  constructor(_options: { url?: string; stream?: string }) {
    /* placeholder: connect to NATS when implementing */
  }

  publish(_envelope: EventEnvelope): void {
    throw new Error("NatsTransport not implemented; use InMemoryTransport");
  }

  subscribe(_channel: string, _handler: EventHandler): () => void {
    throw new Error("NatsTransport not implemented; use InMemoryTransport");
  }
}
