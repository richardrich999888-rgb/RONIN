"use strict";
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
Object.defineProperty(exports, "__esModule", { value: true });
exports.PROTOCOL_VERSION = void 0;
/** Protocol version. Bump on breaking schema changes; enables replay across versions. */
exports.PROTOCOL_VERSION = "1.0";
