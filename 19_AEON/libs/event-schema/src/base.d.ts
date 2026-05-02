/**
 * @aeon/event-schema — Canonical event base
 *
 * Every AEON event is immutable and carries metadata required for:
 * - Deterministic ordering (nonce, timestamp)
 * - Causal replay (previous_event_hash)
 * - Protocol versioning (protocol_version)
 * - Origin accountability (origin_did)
 *
 * REPLAY SAFETY: Kernel and services MUST derive state from the event stream
 * only. No "now()" or dynamic timestamps in state transition logic; use
 * event.timestamp. No floating state outside events.
 *
 * RFC-AEON-0001 through RFC-AEON-0011. Aligns with ARCHITECTURE_FOUNDATION.md.
 */
/** Protocol version. Bump on breaking schema changes; enables replay across versions. */
export declare const PROTOCOL_VERSION = "1.0";
/**
 * Metadata present on every AEON event. Immutable once emitted.
 * Enables deterministic ordering and causal replay.
 */
export interface EventMetadata {
    /** Unique event identifier (e.g. UUID or hash). */
    event_id: string;
    /** Decision this event is scoped to; empty string for global events (e.g. TIME_TICK). */
    decision_id: string;
    /** Monotonic sequence per decision_id; used for validateNonceSequence(). */
    nonce: number;
    /** Epoch milliseconds. For replay: state logic MUST use this, not system time. */
    timestamp: number;
    /** Hash of the deterministic payload (e.g. SHA-256 of canonical JSON). */
    payload_hash: string;
    /** Schema version; e.g. "1.0". Enables safe upgrades. */
    protocol_version: string;
    /** Origin DID (identity of emitter or delegator). */
    origin_did: string;
    /** Hash of the previous event in the causal chain; empty for genesis. */
    previous_event_hash: string;
}
/**
 * Base type for all AEON events. All events are immutable and carry metadata.
 * Type-specific payloads are in the discriminated union AEONEvent.
 */
export interface AEONEventBase {
    metadata: EventMetadata;
}
