/**
 * @aeon/event-schema
 *
 * Canonical AEON event model. Nothing in AEON moves without events.
 * - AEONEvent base + strongly typed union
 * - Deterministic validators (structure, nonce, payload_hash)
 * - Event contract rules (kernel/runtime/verification)
 * - Replay-safe: state from event stream only; no dynamic timestamps in state logic.
 *
 * RFC-AEON-0001 through RFC-AEON-0011. ARCHITECTURE_FOUNDATION.md.
 */

// Base and metadata
export {
  PROTOCOL_VERSION,
  type EventMetadata,
  type AEONEventBase,
} from "./base.js";

// Canonical event union and payloads
export type {
  AEONEvent,
  AEONEventType,
  DecisionState,
  SignalReceivedPayload,
  SignalVerifiedPayload,
  StateChangedPayload,
  PolicyDecisionPayload,
  ExecutionEligiblePayload,
  ExecuteActionPayload,
  ExecutionConfirmedPayload,
  ExecutionFailedPayload,
  ResourceAccountedPayload,
  LedgerAppendedPayload,
  TelemetryCapturedPayload,
  TimeTickPayload,
  SignalReceivedEvent,
  SignalVerifiedEvent,
  StateChangedEvent,
  PolicyDecisionEvent,
  ExecutionEligibleEvent,
  ExecuteActionEvent,
  ExecutionConfirmedEvent,
  ExecutionFailedEvent,
  ResourceAccountedEvent,
  LedgerAppendedEvent,
  TelemetryCapturedEvent,
  TimeTickEvent,
} from "./events.js";

export {
  AEON_EVENT_TYPES,
  KERNEL_ACCEPTED_TYPES,
  RUNTIME_ACCEPTED_TYPES,
  VERIFICATION_EMITS_TYPE,
} from "./events.js";

// Validation (deterministic; no I/O)
export {
  validateEventStructure,
  validateNonceSequence,
  validatePayloadHash,
  validateProtocolVersion,
  isKernelAcceptedEventType,
  isRuntimeAcceptedEventType,
  isVerificationEmittedType,
  type ValidationResult,
} from "./validation.js";

// Example payloads (tests/docs)
export {
  exampleSignalReceived,
  exampleSignalVerified,
  exampleStateChanged,
  examplePolicyDecision,
  exampleExecutionEligible,
  exampleExecuteAction,
  exampleExecutionConfirmed,
  exampleExecutionFailed,
  exampleResourceAccounted,
  exampleLedgerAppended,
  exampleTelemetryCaptured,
  exampleTimeTick,
  allExamples,
} from "./examples.js";
