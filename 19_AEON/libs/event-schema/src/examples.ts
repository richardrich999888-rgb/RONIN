/**
 * @aeon/event-schema — Example event payloads
 *
 * Canonical examples for tests and documentation. All payloads are
 * deterministic; hashes in metadata are placeholders (replace with
 * actual hash of payload in production).
 */

import type { AEONEvent } from "./events.js";
import { PROTOCOL_VERSION } from "./base.js";

const baseMeta = {
  event_id: "evt_550e8400-e29b-41d4-a716-446655440000",
  decision_id: "dec_7c9e6679-7425-40de-944b-e07fc1f90ae7",
  nonce: 1,
  timestamp: 1700000000000,
  payload_hash: "sha256:placeholder",
  protocol_version: PROTOCOL_VERSION,
  origin_did: "did:key:z6Mkf5rGMoatrSj1f4Md2xTp2F2oN2oN2oN2oN2oN2oN2o",
  previous_event_hash: "",
};

export const exampleSignalReceived: AEONEvent = {
  type: "SIGNAL_RECEIVED",
  metadata: { ...baseMeta, previous_event_hash: "genesis" },
  payload: {
    source: "adapter:price-feed",
    raw_ref: "ref_abc123",
    payload_hash: "sha256:raw_payload",
  },
};

export const exampleSignalVerified: AEONEvent = {
  type: "SIGNAL_VERIFIED",
  metadata: { ...baseMeta, nonce: 2 },
  payload: {
    payload_hash: "sha256:verified_payload",
    confidence_score: 0.92,
    verification_flag: true as const,
  },
};

export const exampleStateChanged: AEONEvent = {
  type: "STATE_CHANGED",
  metadata: { ...baseMeta, nonce: 3 },
  payload: {
    previous_state: "PROPOSED",
    new_state: "VALIDATED",
  },
};

export const examplePolicyDecision: AEONEvent = {
  type: "POLICY_DECISION",
  metadata: { ...baseMeta, nonce: 4 },
  payload: {
    policy_id: "policy_risk_01",
    outcome: "ALLOW" as const,
  },
};

export const exampleExecutionEligible: AEONEvent = {
  type: "EXECUTION_ELIGIBLE",
  metadata: { ...baseMeta, nonce: 5 },
  payload: {
    contract_id: "contract_kinetic_01",
    payload_hash: "sha256:exec_payload",
  },
};

export const exampleExecuteAction: AEONEvent = {
  type: "EXECUTE_ACTION",
  metadata: { ...baseMeta, nonce: 6 },
  payload: {
    contract_id: "contract_kinetic_01",
    payload_hash: "sha256:exec_payload",
    policy_token: "tok_allow_xyz",
  },
};

export const exampleExecutionConfirmed: AEONEvent = {
  type: "EXECUTION_CONFIRMED",
  metadata: { ...baseMeta, nonce: 7 },
  payload: {
    contract_id: "contract_kinetic_01",
    result_ref: "result_ref_123",
  },
};

export const exampleExecutionFailed: AEONEvent = {
  type: "EXECUTION_FAILED",
  metadata: { ...baseMeta, nonce: 7 },
  payload: {
    contract_id: "contract_kinetic_01",
    error_code: "ADAPTER_TIMEOUT",
  },
};

export const exampleResourceAccounted: AEONEvent = {
  type: "RESOURCE_ACCOUNTED",
  metadata: { ...baseMeta, nonce: 8 },
  payload: {
    contract_id: "contract_kinetic_01",
    resource_type: "instruction_count",
    amount: 1000,
    unit: "count",
  },
};

export const exampleLedgerAppended: AEONEvent = {
  type: "LEDGER_APPENDED",
  metadata: { ...baseMeta, nonce: 9 },
  payload: {
    node_type: "EXECUTION_NODE",
    node_id: "node_abc",
    previous_hash: "prev_sha256",
  },
};

export const exampleTelemetryCaptured: AEONEvent = {
  type: "TELEMETRY_CAPTURED",
  metadata: { ...baseMeta, nonce: 10 },
  payload: {
    metric_name: "decision_latency_ms",
    value: 42,
    dimensions: { decision_id: baseMeta.decision_id },
  },
};

export const exampleTimeTick: AEONEvent = {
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

export const allExamples: AEONEvent[] = [
  exampleSignalReceived,
  exampleSignalVerified,
  exampleStateChanged,
  examplePolicyDecision,
  exampleExecutionEligible,
  exampleExecuteAction,
  exampleExecutionConfirmed,
  exampleResourceAccounted,
  exampleLedgerAppended,
  exampleTelemetryCaptured,
  exampleTimeTick,
];
