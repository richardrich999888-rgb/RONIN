"use strict";
/**
 * @aeon/event-schema — Example event payloads
 *
 * Canonical examples for tests and documentation. All payloads are
 * deterministic; hashes in metadata are placeholders (replace with
 * actual hash of payload in production).
 */
Object.defineProperty(exports, "__esModule", { value: true });
exports.allExamples = exports.exampleTimeTick = exports.exampleTelemetryCaptured = exports.exampleLedgerAppended = exports.exampleResourceAccounted = exports.exampleExecutionFailed = exports.exampleExecutionConfirmed = exports.exampleExecuteAction = exports.exampleExecutionEligible = exports.examplePolicyDecision = exports.exampleStateChanged = exports.exampleSignalVerified = exports.exampleSignalReceived = void 0;
const base_js_1 = require("./base.js");
const baseMeta = {
    event_id: "evt_550e8400-e29b-41d4-a716-446655440000",
    decision_id: "dec_7c9e6679-7425-40de-944b-e07fc1f90ae7",
    nonce: 1,
    timestamp: 1700000000000,
    payload_hash: "sha256:placeholder",
    protocol_version: base_js_1.PROTOCOL_VERSION,
    origin_did: "did:key:z6Mkf5rGMoatrSj1f4Md2xTp2F2oN2oN2oN2oN2oN2oN2o",
    previous_event_hash: "",
};
exports.exampleSignalReceived = {
    type: "SIGNAL_RECEIVED",
    metadata: { ...baseMeta, previous_event_hash: "genesis" },
    payload: {
        source: "adapter:price-feed",
        raw_ref: "ref_abc123",
        payload_hash: "sha256:raw_payload",
    },
};
exports.exampleSignalVerified = {
    type: "SIGNAL_VERIFIED",
    metadata: { ...baseMeta, nonce: 2 },
    payload: {
        payload_hash: "sha256:verified_payload",
        confidence_score: 0.92,
        verification_flag: true,
    },
};
exports.exampleStateChanged = {
    type: "STATE_CHANGED",
    metadata: { ...baseMeta, nonce: 3 },
    payload: {
        previous_state: "PROPOSED",
        new_state: "VALIDATED",
    },
};
exports.examplePolicyDecision = {
    type: "POLICY_DECISION",
    metadata: { ...baseMeta, nonce: 4 },
    payload: {
        policy_id: "policy_risk_01",
        outcome: "ALLOW",
    },
};
exports.exampleExecutionEligible = {
    type: "EXECUTION_ELIGIBLE",
    metadata: { ...baseMeta, nonce: 5 },
    payload: {
        contract_id: "contract_kinetic_01",
        payload_hash: "sha256:exec_payload",
    },
};
exports.exampleExecuteAction = {
    type: "EXECUTE_ACTION",
    metadata: { ...baseMeta, nonce: 6 },
    payload: {
        contract_id: "contract_kinetic_01",
        payload_hash: "sha256:exec_payload",
        policy_token: "tok_allow_xyz",
    },
};
exports.exampleExecutionConfirmed = {
    type: "EXECUTION_CONFIRMED",
    metadata: { ...baseMeta, nonce: 7 },
    payload: {
        contract_id: "contract_kinetic_01",
        result_ref: "result_ref_123",
    },
};
exports.exampleExecutionFailed = {
    type: "EXECUTION_FAILED",
    metadata: { ...baseMeta, nonce: 7 },
    payload: {
        contract_id: "contract_kinetic_01",
        error_code: "ADAPTER_TIMEOUT",
    },
};
exports.exampleResourceAccounted = {
    type: "RESOURCE_ACCOUNTED",
    metadata: { ...baseMeta, nonce: 8 },
    payload: {
        contract_id: "contract_kinetic_01",
        resource_type: "instruction_count",
        amount: 1000,
        unit: "count",
    },
};
exports.exampleLedgerAppended = {
    type: "LEDGER_APPENDED",
    metadata: { ...baseMeta, nonce: 9 },
    payload: {
        node_type: "EXECUTION_NODE",
        node_id: "node_abc",
        previous_hash: "prev_sha256",
    },
};
exports.exampleTelemetryCaptured = {
    type: "TELEMETRY_CAPTURED",
    metadata: { ...baseMeta, nonce: 10 },
    payload: {
        metric_name: "decision_latency_ms",
        value: 42,
        dimensions: { decision_id: baseMeta.decision_id },
    },
};
exports.exampleTimeTick = {
    type: "TIME_TICK",
    metadata: {
        ...baseMeta,
        decision_id: "",
        event_id: "tick_1700000000000",
        nonce: 0,
        previous_event_hash: "",
    },
    payload: {
        tick_id: "tick_1700000000000",
        epoch_ms: 1700000000000,
    },
};
exports.allExamples = [
    exports.exampleSignalReceived,
    exports.exampleSignalVerified,
    exports.exampleStateChanged,
    exports.examplePolicyDecision,
    exports.exampleExecutionEligible,
    exports.exampleExecuteAction,
    exports.exampleExecutionConfirmed,
    exports.exampleResourceAccounted,
    exports.exampleLedgerAppended,
    exports.exampleTelemetryCaptured,
    exports.exampleTimeTick,
];
