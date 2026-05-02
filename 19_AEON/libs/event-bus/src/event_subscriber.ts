/**
 * @aeon/event-bus — Typed subscriber
 *
 * Declarative subscription by event type. Handlers must be async-safe,
 * idempotent, non-blocking. Router delivers by channel; subscriber registers per type.
 */

import type { AEONEvent, AEONEventType } from "@aeon/event-schema";
import { getChannelForEventType } from "./event_registry.js";
import type { EventEnvelope, EventHandler, Transport } from "./transport_adapter.js";

export interface SubscriptionOptions {
  eventType: AEONEventType;
  /** Handler: async-safe, idempotent, non-blocking. Receives envelope and ack. */
  handler: (event: AEONEvent, ack: (eventId: string) => void) => void | Promise<void>;
}

export interface EventSubscriber {
  /** Subscribe to event type. Returns unsubscribe. */
  subscribe(options: SubscriptionOptions): () => void;
}

export function createEventSubscriber(transport: Transport): EventSubscriber {
  const unsubs: (() => void)[] = [];

  return {
    subscribe(options: SubscriptionOptions): () => void {
      const channel = getChannelForEventType(options.eventType);
      const handler: EventHandler = (envelope, ack) => {
        if (envelope.event.type !== options.eventType) return;
        return options.handler(envelope.event, ack);
      };
      const unsub = transport.subscribe(channel, handler);
      unsubs.push(unsub);
      return () => {
        unsub();
        const i = unsubs.indexOf(unsub);
        if (i >= 0) unsubs.splice(i, 1);
      };
    },
  };
}
