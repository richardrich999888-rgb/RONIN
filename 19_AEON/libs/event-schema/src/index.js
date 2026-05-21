"use strict";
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
Object.defineProperty(exports, "__esModule", { value: true });
exports.allExamples = exports.exampleTimeTick = exports.exampleTelemetryCaptured = exports.exampleLedgerAppended = exports.exampleResourceAccounted = exports.exampleExecutionFailed = exports.exampleExecutionConfirmed = exports.exampleExecuteAction = exports.exampleExecutionEligible = exports.examplePolicyDecision = exports.exampleStateChanged = exports.exampleSignalVerified = exports.exampleSignalReceived = exports.isVerificationEmittedType = exports.isRuntimeAcceptedEventType = exports.isKernelAcceptedEventType = exports.validateProtocolVersion = exports.validatePayloadHash = exports.validateNonceSequence = exports.validateEventStructure = exports.VERIFICATION_EMITS_TYPE = exports.RUNTIME_ACCEPTED_TYPES = exports.KERNEL_ACCEPTED_TYPES = exports.AEON_EVENT_TYPES = exports.PROTOCOL_VERSION = void 0;
// Base and metadata
var base_js_1 = require("./base.js");
Object.defineProperty(exports, "PROTOCOL_VERSION", { enumerable: true, get: function () { return base_js_1.PROTOCOL_VERSION; } });
var events_js_1 = require("./events.js");
Object.defineProperty(exports, "AEON_EVENT_TYPES", { enumerable: true, get: function () { return events_js_1.AEON_EVENT_TYPES; } });
Object.defineProperty(exports, "KERNEL_ACCEPTED_TYPES", { enumerable: true, get: function () { return events_js_1.KERNEL_ACCEPTED_TYPES; } });
Object.defineProperty(exports, "RUNTIME_ACCEPTED_TYPES", { enumerable: true, get: function () { return events_js_1.RUNTIME_ACCEPTED_TYPES; } });
Object.defineProperty(exports, "VERIFICATION_EMITS_TYPE", { enumerable: true, get: function () { return events_js_1.VERIFICATION_EMITS_TYPE; } });
// Validation (deterministic; no I/O)
var validation_js_1 = require("./validation.js");
Object.defineProperty(exports, "validateEventStructure", { enumerable: true, get: function () { return validation_js_1.validateEventStructure; } });
Object.defineProperty(exports, "validateNonceSequence", { enumerable: true, get: function () { return validation_js_1.validateNonceSequence; } });
Object.defineProperty(exports, "validatePayloadHash", { enumerable: true, get: function () { return validation_js_1.validatePayloadHash; } });
Object.defineProperty(exports, "validateProtocolVersion", { enumerable: true, get: function () { return validation_js_1.validateProtocolVersion; } });
Object.defineProperty(exports, "isKernelAcceptedEventType", { enumerable: true, get: function () { return validation_js_1.isKernelAcceptedEventType; } });
Object.defineProperty(exports, "isRuntimeAcceptedEventType", { enumerable: true, get: function () { return validation_js_1.isRuntimeAcceptedEventType; } });
Object.defineProperty(exports, "isVerificationEmittedType", { enumerable: true, get: function () { return validation_js_1.isVerificationEmittedType; } });
// Example payloads (tests/docs)
var examples_js_1 = require("./examples.js");
Object.defineProperty(exports, "exampleSignalReceived", { enumerable: true, get: function () { return examples_js_1.exampleSignalReceived; } });
Object.defineProperty(exports, "exampleSignalVerified", { enumerable: true, get: function () { return examples_js_1.exampleSignalVerified; } });
Object.defineProperty(exports, "exampleStateChanged", { enumerable: true, get: function () { return examples_js_1.exampleStateChanged; } });
Object.defineProperty(exports, "examplePolicyDecision", { enumerable: true, get: function () { return examples_js_1.examplePolicyDecision; } });
Object.defineProperty(exports, "exampleExecutionEligible", { enumerable: true, get: function () { return examples_js_1.exampleExecutionEligible; } });
Object.defineProperty(exports, "exampleExecuteAction", { enumerable: true, get: function () { return examples_js_1.exampleExecuteAction; } });
Object.defineProperty(exports, "exampleExecutionConfirmed", { enumerable: true, get: function () { return examples_js_1.exampleExecutionConfirmed; } });
Object.defineProperty(exports, "exampleExecutionFailed", { enumerable: true, get: function () { return examples_js_1.exampleExecutionFailed; } });
Object.defineProperty(exports, "exampleResourceAccounted", { enumerable: true, get: function () { return examples_js_1.exampleResourceAccounted; } });
Object.defineProperty(exports, "exampleLedgerAppended", { enumerable: true, get: function () { return examples_js_1.exampleLedgerAppended; } });
Object.defineProperty(exports, "exampleTelemetryCaptured", { enumerable: true, get: function () { return examples_js_1.exampleTelemetryCaptured; } });
Object.defineProperty(exports, "exampleTimeTick", { enumerable: true, get: function () { return examples_js_1.exampleTimeTick; } });
Object.defineProperty(exports, "allExamples", { enumerable: true, get: function () { return examples_js_1.allExamples; } });
