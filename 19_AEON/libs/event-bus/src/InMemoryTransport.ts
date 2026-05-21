/**
 * @aeon/event-bus — In-memory transport (dev / single-node)
 *
 * Tier 1: strict FIFO per channel. Tier 2/3: best-effort FIFO.
 * No persistence; replay must use EventReplayEngine.
 */

import type { EventEnvelope, EventHandler, OrderingTier, Transport } from "./transport_adapter.js";

type Sub = { channel: string; handler: EventHandler };

export class InMemoryTransport implements Transport {
  private subs: Sub[] = [];
  private readonly tier1Queues: Map<string, EventEnvelope[]> = new Map();
  private drainScheduled = false;

  publish(envelope: EventEnvelope): void {
    if (envelope.tier === 1) {
      const q = this.tier1Queues.get(envelope.channel) ?? [];
      q.push(envelope);
      this.tier1Queues.set(envelope.channel, q);
      this.scheduleDrain();
    } else {
      this.deliver(envelope);
    }
  }

  private scheduleDrain(): void {
    if (this.drainScheduled) return;
    this.drainScheduled = true;
    setImmediate(() => {
      this.drainScheduled = false;
      this.drainTier1();
    });
  }

  private drainTier1(): void {
    let hasMore = false;
    for (const [channel, q] of Array.from(this.tier1Queues.entries())) {
      if (q.length === 0) {
        this.tier1Queues.delete(channel);
        continue;
      }
      const env = q.shift()!;
      this.deliver(env);
      if (q.length > 0) hasMore = true;
      else this.tier1Queues.delete(channel);
    }
    if (hasMore) this.scheduleDrain();
  }

  private deliver(envelope: EventEnvelope): void {
    const ack = (eventId: string): void => {
      /* no-op in-memory; NatsTransport would ack to broker */
    };
    for (const sub of this.subs) {
      if (sub.channel !== envelope.channel) continue;
      try {
        const r = sub.handler(envelope, ack);
        if (r && typeof (r as Promise<unknown>).then === "function") {
          (r as Promise<void>).catch(() => {});
        }
      } catch (_) {
        /* handler error; log in production */
      }
    }
  }

  subscribe(channel: string, handler: EventHandler): () => void {
    const sub: Sub = { channel, handler };
    this.subs.push(sub);
    return () => {
      const i = this.subs.indexOf(sub);
      if (i >= 0) this.subs.splice(i, 1);
    };
  }
}
