/**
 * @aeon/event-bus — Event registry
 *
 * Channel names and event-type → channel / tier mapping.
 * Enforces protocol version compatibility and routing.
 */

import type { AEONEventType } from "@aeon/event-schema";
import { KERNEL_ACCEPTED_TYPES } from "@aeon/event-schema";
import type { OrderingTier } from "./transport_adapter.js";

/** Routing channels. Services subscribe by channel or event type. */
export const CHANNELS = {
  KERNEL_EVENTS: "kernel.events",
  VERIFICATION_EVENTS: "verification.events",
  RUNTIME_EVENTS: "runtime.events",
  TELEMETRY_EVENTS: "telemetry.events",
} as const;

export type Channel = (typeof CHANNELS)[keyof typeof CHANNELS];

/** Map event type to channel. */
const EVENT_TYPE_TO_CHANNEL: Record<AEONEventType, Channel> = {
  SIGNAL_RECEIVED: CHANNELS.VERIFICATION_EVENTS,
  SIGNAL_VERIFIED: CHANNELS.KERNEL_EVENTS,
  STATE_CHANGED: CHANNELS.KERNEL_EVENTS,
  POLICY_DECISION: CHANNELS.KERNEL_EVENTS,
  EXECUTION_ELIGIBLE: CHANNELS.KERNEL_EVENTS,
  EXECUTE_ACTION: CHANNELS.RUNTIME_EVENTS,
  EXECUTION_CONFIRMED: CHANNELS.KERNEL_EVENTS,
  EXECUTION_FAILED: CHANNELS.KERNEL_EVENTS,
  RESOURCE_ACCOUNTED: CHANNELS.RUNTIME_EVENTS,
  LEDGER_APPENDED: CHANNELS.TELEMETRY_EVENTS,
  TELEMETRY_CAPTURED: CHANNELS.TELEMETRY_EVENTS,
  TIME_TICK: CHANNELS.KERNEL_EVENTS,
};

/** Tier 1: kernel-critical (strict ordering). Tier 2: telemetry (best-effort). Tier 3: external gateway (buffered). */
const EVENT_TYPE_TO_TIER: Record<AEONEventType, OrderingTier> = {
  SIGNAL_RECEIVED: 3,
  SIGNAL_VERIFIED: 1,
  STATE_CHANGED: 1,
  POLICY_DECISION: 1,
  EXECUTION_ELIGIBLE: 1,
  EXECUTE_ACTION: 1,
  EXECUTION_CONFIRMED: 1,
  EXECUTION_FAILED: 1,
  RESOURCE_ACCOUNTED: 2,
  LEDGER_APPENDED: 2,
  TELEMETRY_CAPTURED: 2,
  TIME_TICK: 1,
};

export function getChannelForEventType(type: AEONEventType): Channel {
  return EVENT_TYPE_TO_CHANNEL[type];
}

export function getTierForEventType(type: AEONEventType): OrderingTier {
  return EVENT_TYPE_TO_TIER[type];
}

export function isKernelCritical(type: AEONEventType): boolean {
  return (KERNEL_ACCEPTED_TYPES as readonly string[]).includes(type);
}
