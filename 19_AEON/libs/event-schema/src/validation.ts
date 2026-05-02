/**
 * @aeon/event-schema — Deterministic event validators
 *
 * Used at service boundaries to reject malformed or out-of-order events.
 * All validators are pure and deterministic; no I/O or system time.
 *
 * REPLAY SAFETY: Validation uses only event fields. No external state
 * except optional nonce ledger (passed in) for sequence checks.
 */

import type { AEONEvent, AEONEventType } from "./events.js";
import { AEON_EVENT_TYPES, KERNEL_ACCEPTED_TYPES, RUNTIME_ACCEPTED_TYPES, VERIFICATION_EMITS_TYPE } from "./events.js";
import type { EventMetadata } from "./base.js";
import { PROTOCOL_VERSION } from "./base.js";

export interface ValidationResult {
  valid: boolean;
  error?: string;
}

/**
 * Validates that an object has the structure of an AEON event: metadata + type + payload.
 * Does not validate payload_hash correctness (use validatePayloadHash for that).
 */
export function validateEventStructure(obj: unknown): ValidationResult {
  if (obj === null || typeof obj !== "object") {
    return { valid: false, error: "event must be an object" };
  }
  const o = obj as Record<string, unknown>;
  if (!o.metadata || typeof o.metadata !== "object") {
    return { valid: false, error: "event.metadata required" };
  }
  const meta = o.metadata as Record<string, unknown>;
  const requiredMeta: (keyof EventMetadata)[] = [
    "event_id",
    "decision_id",
    "nonce",
    "timestamp",
    "payload_hash",
    "protocol_version",
    "origin_did",
    "previous_event_hash",
  ];
  for (const k of requiredMeta) {
    if (!(k in meta)) {
      return { valid: false, error: `event.metadata.${k} required` };
    }
  }
  if (typeof meta.event_id !== "string" || meta.event_id === "") {
    return { valid: false, error: "event.metadata.event_id must be non-empty string" };
  }
  if (typeof meta.decision_id !== "string") {
    return { valid: false, error: "event.metadata.decision_id must be string" };
  }
  if (typeof meta.nonce !== "number" || !Number.isInteger(meta.nonce) || meta.nonce < 0) {
    return { valid: false, error: "event.metadata.nonce must be non-negative integer" };
  }
  if (typeof meta.timestamp !== "number" || !Number.isInteger(meta.timestamp)) {
    return { valid: false, error: "event.metadata.timestamp must be integer (epoch ms)" };
  }
  if (typeof meta.payload_hash !== "string") {
    return { valid: false, error: "event.metadata.payload_hash must be string" };
  }
  if (typeof meta.protocol_version !== "string") {
    return { valid: false, error: "event.metadata.protocol_version must be string" };
  }
  if (typeof meta.origin_did !== "string") {
    return { valid: false, error: "event.metadata.origin_did must be string" };
  }
  if (typeof meta.previous_event_hash !== "string") {
    return { valid: false, error: "event.metadata.previous_event_hash must be string" };
  }
  if (typeof o.type !== "string") {
    return { valid: false, error: "event.type required" };
  }
  if (!AEON_EVENT_TYPES.includes(o.type as AEONEventType)) {
    return { valid: false, error: `event.type must be one of: ${AEON_EVENT_TYPES.join(", ")}` };
  }
  if (!("payload" in o) || typeof o.payload !== "object" || o.payload === null) {
    return { valid: false, error: "event.payload required and must be object" };
  }
  return { valid: true };
}

/**
 * Validates nonce sequence per decision_id. Caller provides the last known nonce
 * for the decision (e.g. from replay or ledger). Event's nonce must be lastKnown + 1.
 * Deterministic: same (event, lastKnown) => same result.
 */
export function validateNonceSequence(
  event: { metadata: EventMetadata },
  lastKnownNonce: number
): ValidationResult {
  const next = lastKnownNonce + 1;
  if (event.metadata.nonce !== next) {
    return {
      valid: false,
      error: `nonce out of sequence: expected ${next}, got ${event.metadata.nonce}`,
    };
  }
  return { valid: true };
}

/**
 * Validates that metadata.payload_hash matches the hash of the deterministic payload.
 * hashFn(payload) must equal metadata.payload_hash. Caller supplies hashFn (e.g. SHA-256
 * of canonical JSON) so this lib stays dependency-free and deterministic.
 */
export function validatePayloadHash(
  event: { metadata: EventMetadata; payload: unknown },
  computedHash: string
): ValidationResult {
  if (event.metadata.payload_hash !== computedHash) {
    return {
      valid: false,
      error: `payload_hash mismatch: expected ${event.metadata.payload_hash}, got ${computedHash}`,
    };
  }
  return { valid: true };
}

/** Returns true if the event type is allowed as kernel input. */
export function isKernelAcceptedEventType(type: string): type is AEONEventType {
  return (KERNEL_ACCEPTED_TYPES as readonly string[]).includes(type);
}

/** Returns true if the event type is allowed as execution-runtime input. */
export function isRuntimeAcceptedEventType(type: string): type is AEONEventType {
  return (RUNTIME_ACCEPTED_TYPES as readonly string[]).includes(type);
}

/** Returns true if the event type is the one verification layer may emit. */
export function isVerificationEmittedType(type: string): boolean {
  return type === VERIFICATION_EMITS_TYPE;
}

/** Validates protocol_version is supported (current: PROTOCOL_VERSION). */
export function validateProtocolVersion(version: string): ValidationResult {
  if (version !== PROTOCOL_VERSION) {
    return { valid: false, error: `unsupported protocol_version: ${version}, expected ${PROTOCOL_VERSION}` };
  }
  return { valid: true };
}
