/**
 * KAIRON Core - KSP Protocol Types
 * Type definitions for Kairon State Protocol
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC, Value } from '../types';

/**
 * KSP Protocol Version
 */
export const KSP_VERSION = '1.0.0';

/**
 * KSP Message Header
 */
export interface KSPHeader {
    version: string;
    type: KSPMessageType;
    timestamp: number;
}

/**
 * KSP Message Types
 */
export type KSPMessageType =
    | 'hello'
    | 'hello_response'
    | 'operation'
    | 'operation_ack'
    | 'operation_rejected'
    | 'sync_request'
    | 'sync_response'
    | 'batch_operations'
    | 'batch_ack'
    | 'error'
    | 'ping'
    | 'pong';

/**
 * Base KSP Message
 */
export interface KSPMessage {
    ksp: KSPHeader;
    payload: any;
}

/**
 * Hello Message
 */
export interface KSPHello {
    nodeId: string;
    clock: HLC;
    capabilities?: string[];
}

/**
 * Hello Response
 */
export interface KSPHelloResponse {
    nodeId: string;
    clock: HLC;
    state?: Record<string, Value>;
    operations?: KSPOperation[];
}

/**
 * KSP Operation (simplified from CausalOperation)
 */
export interface KSPOperation {
    id: string;
    type: 'set' | 'delete' | 'merge' | 'compute';
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
    strategy?: string; // For merge operations
}

/**
 * Operation Ack
 */
export interface KSPOperationAck {
    operationId: string;
    clock: HLC;
}

/**
 * Operation Rejected
 */
export interface KSPOperationRejected {
    operationId: string;
    reason: KSPRejectionReason;
    message: string;
}

/**
 * Rejection Reasons
 */
export type KSPRejectionReason =
    | 'QUOTA_EXCEEDED'
    | 'INVALID_OPERATION'
    | 'CONFLICT'
    | 'UNAUTHORIZED';

/**
 * Sync Request
 */
export interface KSPSyncRequest {
    since: HLC;
    namespace?: string;
}

/**
 * Sync Response
 */
export interface KSPSyncResponse {
    operations: KSPOperation[];
    clock: HLC;
}

/**
 * Batch Operations
 */
export interface KSPBatchOperations {
    operations: KSPOperation[];
    namespace?: string;
}

/**
 * Batch Ack
 */
export interface KSPBatchAck {
    applied: number;
    rejected: number;
    clock: HLC;
}

/**
 * Error Message
 */
export interface KSPError {
    code: KSPErrorCode;
    message: string;
    details?: Record<string, any>;
}

/**
 * Error Codes
 */
export type KSPErrorCode =
    | 'INVALID_MESSAGE'
    | 'VERSION_MISMATCH'
    | 'AUTHENTICATION_FAILED'
    | 'AUTHORIZATION_FAILED'
    | 'INTERNAL_ERROR'
    | 'RATE_LIMIT_EXCEEDED';

/**
 * Ping/Pong
 */
export interface KSPPing {
    timestamp: number;
}

export interface KSPPong {
    timestamp: number;
    receivedAt: number;
}




















