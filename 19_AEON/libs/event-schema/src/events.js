"use strict";
/**
 * @aeon/event-schema — Canonical event type union
 *
 * Full AEON lifecycle as strongly typed events. No service may communicate
 * outside this model. Event contract rules:
 *
 * - Kernel ACCEPTS only: SIGNAL_VERIFIED, TIME_TICK, EXECUTION_CONFIRMED, EXECUTION_FAILED
 * - Execution Runtime ACCEPTS only: EXECUTE_ACTION
 * - Verification layer EMITS only: SIGNAL_VERIFIED
 *
 * Replay: replaying the full event stream must rebuild identical kernel state.
 * Payloads are deterministic (no optional ambient state).
 */
Object.defineProperty(exports, "__esModule", { value: true });
exports.VERIFICATION_EMITS_TYPE = exports.RUNTIME_ACCEPTED_TYPES = exports.KERNEL_ACCEPTED_TYPES = exports.AEON_EVENT_TYPES = void 0;
/** All event type tags (for validation and routing). */
exports.AEON_EVENT_TYPES = [
    "SIGNAL_RECEIVED",
    "SIGNAL_VERIFIED",
    "STATE_CHANGED",
    "POLICY_DECISION",
    "EXECUTION_ELIGIBLE",
    "EXECUTE_ACTION",
    "EXECUTION_CONFIRMED",
    "EXECUTION_FAILED",
    "RESOURCE_ACCOUNTED",
    "LEDGER_APPENDED",
    "TELEMETRY_CAPTURED",
    "TIME_TICK",
];
// --- Event contract: who accepts/emits what (for validation and docs) ---
/** Kernel accepts only these event types. Reject others at boundary. */
exports.KERNEL_ACCEPTED_TYPES = [
    "SIGNAL_VERIFIED",
    "TIME_TICK",
    "EXECUTION_CONFIRMED",
    "EXECUTION_FAILED",
];
/** Execution Runtime accepts only these event types. */
exports.RUNTIME_ACCEPTED_TYPES = ["EXECUTE_ACTION"];
/** Verification layer emits only this event type. */
exports.VERIFICATION_EMITS_TYPE = "SIGNAL_VERIFIED";
