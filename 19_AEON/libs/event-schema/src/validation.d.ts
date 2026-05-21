/**
 * @aeon/event-schema — Deterministic event validators
 *
 * Used at service boundaries to reject malformed or out-of-order events.
 * All validators are pure and deterministic; no I/O or system time.
 *
 * REPLAY SAFETY: Validation uses only event fields. No external state
 * except optional nonce ledger (passed in) for sequence checks.
 */
import type { AEONEventType } from "./events.js";
import type { EventMetadata } from "./base.js";
export interface ValidationResult {
    valid: boolean;
    error?: string;
}
/**
 * Validates that an object has the structure of an AEON event: metadata + type + payload.
 * Does not validate payload_hash correctness (use validatePayloadHash for that).
 */
export declare function validateEventStructure(obj: unknown): ValidationResult;
/**
 * Validates nonce sequence per decision_id. Caller provides the last known nonce
 * for the decision (e.g. from replay or ledger). Event's nonce must be lastKnown + 1.
 * Deterministic: same (event, lastKnown) => same result.
 */
export declare function validateNonceSequence(event: {
    metadata: EventMetadata;
}, lastKnownNonce: number): ValidationResult;
/**
 * Validates that metadata.payload_hash matches the hash of the deterministic payload.
 * hashFn(payload) must equal metadata.payload_hash. Caller supplies hashFn (e.g. SHA-256
 * of canonical JSON) so this lib stays dependency-free and deterministic.
 */
export declare function validatePayloadHash(event: {
    metadata: EventMetadata;
    payload: unknown;
}, computedHash: string): ValidationResult;
/** Returns true if the event type is allowed as kernel input. */
export declare function isKernelAcceptedEventType(type: string): type is AEONEventType;
/** Returns true if the event type is allowed as execution-runtime input. */
export declare function isRuntimeAcceptedEventType(type: string): type is AEONEventType;
/** Returns true if the event type is the one verification layer may emit. */
export declare function isVerificationEmittedType(type: string): boolean;
/** Validates protocol_version is supported (current: PROTOCOL_VERSION). */
export declare function validateProtocolVersion(version: string): ValidationResult;
