/**
 * @aeon/event-bus
 *
 * AEON internal event bus — routing, ordering tiers, replay.
 * Event-first communication; no direct service-to-service calls.
 * Transport abstraction: InMemoryTransport (dev), NatsTransport (placeholder).
 */

export type {
  EventEnvelope,
  EventHandler,
  OrderingTier,
  Transport,
} from "./transport_adapter.js";

export { InMemoryTransport } from "./InMemoryTransport.js";
export { NatsTransport } from "./NatsTransport.js";

export {
  CHANNELS,
  getChannelForEventType,
  getTierForEventType,
  isKernelCritical,
} from "./event_registry.js";
export type { Channel } from "./event_registry.js";

export {
  validateForPublish,
  routeEvent,
  validateAndRoute,
} from "./event_router.js";
export type { RouterOptions } from "./event_router.js";

export { createEventPublisher } from "./event_publisher.js";
export type { EventPublisher } from "./event_publisher.js";

export { createEventSubscriber } from "./event_subscriber.js";
export type { EventSubscriber, SubscriptionOptions } from "./event_subscriber.js";

export { createReplayEngine } from "./event_replay_engine.js";
export type { ReplayEngine, ReplayHandler } from "./event_replay_engine.js";
