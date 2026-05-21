/**
 * @aeon/event-bus — Event router
 *
 * Validates event schema before publish, attaches causal metadata,
 * routes by type, enforces protocol version. Ordering tiers enforced by transport.
 */

import type { AEONEvent, AEONEventType } from "@aeon/event-schema";
import { PROTOCOL_VERSION, validateEventStructure, validateProtocolVersion } from "@aeon/event-schema";
import type { EventEnvelope, OrderingTier } from "./transport_adapter.js";
import { getChannelForEventType, getTierForEventType } from "./event_registry.js";

export interface RouterOptions {
  /** Last event hash for causal chain (optional). */
  previousEventHash?: string;
  /** Override publishedAt (replay); default Date.now(). */
  publishedAt?: number;
}

/**
 * Validate event schema and protocol version. Returns error message or null.
 */
export function validateForPublish(event: AEONEvent): string | null {
  const structure = validateEventStructure(event);
  if (!structure.valid) return structure.error ?? "invalid structure";
  const version = validateProtocolVersion(event.metadata.protocol_version);
  if (!version.valid) return version.error ?? "unsupported protocol version";
  return null;
}

/**
 * Build envelope: attach causal metadata, route by type, assign tier.
 * Call after validateForPublish. Ordering enforced by transport per tier.
 */
export function routeEvent(event: AEONEvent, options: RouterOptions = {}): EventEnvelope {
  const type = event.type as AEONEventType;
  const channel = getChannelForEventType(type);
  const tier = getTierForEventType(type);
  const publishedAt = options.publishedAt ?? Date.now();
  return {
    event,
    channel,
    tier,
    publishedAt,
    previousEnvelopeHash: options.previousEventHash,
  };
}

/**
 * Validate and route. Returns envelope or throws/returns error.
 */
export function validateAndRoute(
  event: AEONEvent,
  options: RouterOptions = {}
): EventEnvelope | { error: string } {
  const err = validateForPublish(event);
  if (err) return { error: err };
  return routeEvent(event, options);
}
