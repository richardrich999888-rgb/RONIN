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
import type { AEONEventBase } from "./base.js";
/** Must stay in sync with @aeon/common-types DecisionState. Used for STATE_CHANGED payload. */
export type DecisionState = "PROPOSED" | "VALIDATED" | "ELIGIBLE" | "EXECUTING" | "EXECUTED" | "FAILED";
export interface SignalReceivedPayload {
    source: string;
    raw_ref: string;
    payload_hash: string;
}
export interface SignalVerifiedPayload {
    payload_hash: string;
    confidence_score: number;
    verification_flag: true;
}
export interface StateChangedPayload {
    previous_state: DecisionState;
    new_state: DecisionState;
}
export interface PolicyDecisionPayload {
    policy_id: string;
    outcome: "ALLOW" | "DENY" | "DELAY";
}
export interface ExecutionEligiblePayload {
    contract_id: string;
    payload_hash: string;
}
export interface ExecuteActionPayload {
    contract_id: string;
    payload_hash: string;
    policy_token: string;
}
export interface ExecutionConfirmedPayload {
    contract_id: string;
    result_ref: string;
}
export interface ExecutionFailedPayload {
    contract_id: string;
    error_code: string;
}
export interface ResourceAccountedPayload {
    contract_id: string;
    resource_type: string;
    amount: number;
    unit: string;
}
export interface LedgerAppendedPayload {
    node_type: string;
    node_id: string;
    previous_hash: string;
}
export interface TelemetryCapturedPayload {
    metric_name: string;
    value: number;
    dimensions: Record<string, string>;
}
export interface TimeTickPayload {
    tick_id: string;
    epoch_ms: number;
}
export interface SignalReceivedEvent extends AEONEventBase {
    type: "SIGNAL_RECEIVED";
    payload: SignalReceivedPayload;
}
export interface SignalVerifiedEvent extends AEONEventBase {
    type: "SIGNAL_VERIFIED";
    payload: SignalVerifiedPayload;
}
export interface StateChangedEvent extends AEONEventBase {
    type: "STATE_CHANGED";
    payload: StateChangedPayload;
}
export interface PolicyDecisionEvent extends AEONEventBase {
    type: "POLICY_DECISION";
    payload: PolicyDecisionPayload;
}
export interface ExecutionEligibleEvent extends AEONEventBase {
    type: "EXECUTION_ELIGIBLE";
    payload: ExecutionEligiblePayload;
}
export interface ExecuteActionEvent extends AEONEventBase {
    type: "EXECUTE_ACTION";
    payload: ExecuteActionPayload;
}
export interface ExecutionConfirmedEvent extends AEONEventBase {
    type: "EXECUTION_CONFIRMED";
    payload: ExecutionConfirmedPayload;
}
export interface ExecutionFailedEvent extends AEONEventBase {
    type: "EXECUTION_FAILED";
    payload: ExecutionFailedPayload;
}
export interface ResourceAccountedEvent extends AEONEventBase {
    type: "RESOURCE_ACCOUNTED";
    payload: ResourceAccountedPayload;
}
export interface LedgerAppendedEvent extends AEONEventBase {
    type: "LEDGER_APPENDED";
    payload: LedgerAppendedPayload;
}
export interface TelemetryCapturedEvent extends AEONEventBase {
    type: "TELEMETRY_CAPTURED";
    payload: TelemetryCapturedPayload;
}
export interface TimeTickEvent extends AEONEventBase {
    type: "TIME_TICK";
    payload: TimeTickPayload;
}
/** Canonical AEON event union. Single source of truth for protocol events. */
export type AEONEvent = SignalReceivedEvent | SignalVerifiedEvent | StateChangedEvent | PolicyDecisionEvent | ExecutionEligibleEvent | ExecuteActionEvent | ExecutionConfirmedEvent | ExecutionFailedEvent | ResourceAccountedEvent | LedgerAppendedEvent | TelemetryCapturedEvent | TimeTickEvent;
/** All event type tags (for validation and routing). */
export declare const AEON_EVENT_TYPES: readonly ["SIGNAL_RECEIVED", "SIGNAL_VERIFIED", "STATE_CHANGED", "POLICY_DECISION", "EXECUTION_ELIGIBLE", "EXECUTE_ACTION", "EXECUTION_CONFIRMED", "EXECUTION_FAILED", "RESOURCE_ACCOUNTED", "LEDGER_APPENDED", "TELEMETRY_CAPTURED", "TIME_TICK"];
export type AEONEventType = (typeof AEON_EVENT_TYPES)[number];
/** Kernel accepts only these event types. Reject others at boundary. */
export declare const KERNEL_ACCEPTED_TYPES: readonly AEONEventType[];
/** Execution Runtime accepts only these event types. */
export declare const RUNTIME_ACCEPTED_TYPES: readonly AEONEventType[];
/** Verification layer emits only this event type. */
export declare const VERIFICATION_EMITS_TYPE: AEONEventType;
