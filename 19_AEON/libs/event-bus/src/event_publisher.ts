/**
 * @aeon/event-bus — Typed publisher
 *
 * Publish events via router (validate, route) then transport.
 * Event-first: services publish events, not direct calls.
 */

import type { AEONEvent } from "@aeon/event-schema";
import type { Transport } from "./transport_adapter.js";
import type { RouterOptions } from "./event_router.js";
import { validateAndRoute } from "./event_router.js";

export interface EventPublisher {
  /** Publish event. Validates schema and protocol version; routes by type; delivers via transport. */
  publish(event: AEONEvent, options?: RouterOptions): void | Promise<void>;
}

export function createEventPublisher(transport: Transport): EventPublisher {
  return {
    publish(event: AEONEvent, options?: RouterOptions): void | Promise<void> {
      const result = validateAndRoute(event, options);
      if ("error" in result) {
        throw new Error(`event-bus: publish validation failed: ${result.error}`);
      }
      return transport.publish(result);
    },
  };
}
