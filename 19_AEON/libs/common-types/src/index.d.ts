/**
 * @aeon/common-types
 *
 * Shared types for AEON protocol. Used by kernel (via FFI/bindings), orchestration
 * services, and event schema. No business logic — types only.
 *
 * Aligns with RFC-AEON-0001 (Decision object), RFC-AEON-0005 (Policy).
 */
export type DecisionState = "PROPOSED" | "VALIDATED" | "ELIGIBLE" | "EXECUTING" | "EXECUTED" | "FAILED";
export interface DecisionId {
    readonly value: string;
}
export interface Decision {
    decision_id: string;
    origin_did: string;
    confidence_score: number;
    threshold: number;
    policy_ref: string;
    expiry_time: number;
    verification_flag: boolean;
    state: DecisionState;
    nonce: number;
}
export interface PolicyRef {
    readonly value: string;
}
export interface Policy {
    policy_id: string;
    version: number;
    allowed_adapters: string[];
    max_execution_rate: number;
    risk_threshold: number;
    resource_limits: Record<string, number>;
    expiry_time: number;
}
export interface AdapterId {
    readonly value: string;
}
