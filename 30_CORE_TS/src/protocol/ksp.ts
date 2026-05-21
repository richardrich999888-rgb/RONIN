/**
 * KAIRON Core - KSP Protocol Implementation
 * Serialization and deserialization for Kairon State Protocol
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import {
    KSPMessage,
    KSPMessageType,
    KSPHeader,
    KSP_VERSION,
    KSPHello,
    KSPHelloResponse,
    KSPOperation,
    KSPOperationAck,
    KSPOperationRejected,
    KSPSyncRequest,
    KSPSyncResponse,
    KSPBatchOperations,
    KSPBatchAck,
    KSPError,
    KSPPing,
    KSPPong,
} from './ksp_types';
import { CausalOperation } from '../runtime';
import { HLC, Value } from '../types';

/**
 * KSP Protocol Serializer/Deserializer
 */
export class KSPProtocol {
    /**
     * Create a KSP message
     */
    static createMessage(type: KSPMessageType, payload: any): KSPMessage {
        return {
            ksp: {
                version: KSP_VERSION,
                type,
                timestamp: Date.now(),
            },
            payload,
        };
    }

    /**
     * Serialize message to JSON string
     */
    static serialize(message: KSPMessage): string {
        return JSON.stringify(message);
    }

    /**
     * Deserialize JSON string to message
     */
    static deserialize(data: string): KSPMessage {
        const parsed = JSON.parse(data);

        // Validate message structure
        if (!parsed.ksp || !parsed.ksp.version || !parsed.ksp.type) {
            throw new Error('Invalid KSP message format');
        }

        return parsed as KSPMessage;
    }

    /**
     * Validate message version compatibility
     */
    static isVersionCompatible(version: string): boolean {
        // For now, only support 1.0.0
        // In future, implement version negotiation
        return version.startsWith('1.');
    }

    // ═══════════════════════════════════════════════════════════════════════════════
    // MESSAGE BUILDERS
    // ═══════════════════════════════════════════════════════════════════════════════

    /**
     * Create hello message
     */
    static hello(nodeId: string, clock: HLC, capabilities?: string[]): string {
        const message = this.createMessage('hello', {
            nodeId,
            clock,
            capabilities: capabilities || ['sync', 'operations'],
        } as KSPHello);
        return this.serialize(message);
    }

    /**
     * Create hello response
     */
    static helloResponse(
        nodeId: string,
        clock: HLC,
        state?: Record<string, Value>,
        operations?: KSPOperation[]
    ): string {
        const message = this.createMessage('hello_response', {
            nodeId,
            clock,
            state,
            operations,
        } as KSPHelloResponse);
        return this.serialize(message);
    }

    /**
     * Create operation message
     */
    static operation(operation: KSPOperation): string {
        const message = this.createMessage('operation', { operation });
        return this.serialize(message);
    }

    /**
     * Create operation ack
     */
    static operationAck(operationId: string, clock: HLC): string {
        const message = this.createMessage('operation_ack', {
            operationId,
            clock,
        } as KSPOperationAck);
        return this.serialize(message);
    }

    /**
     * Create operation rejected
     */
    static operationRejected(
        operationId: string,
        reason: string,
        message: string
    ): string {
        const msg = this.createMessage('operation_rejected', {
            operationId,
            reason,
            message,
        } as KSPOperationRejected);
        return this.serialize(msg);
    }

    /**
     * Create sync request
     */
    static syncRequest(since: HLC, namespace?: string): string {
        const message = this.createMessage('sync_request', {
            since,
            namespace,
        } as KSPSyncRequest);
        return this.serialize(message);
    }

    /**
     * Create sync response
     */
    static syncResponse(operations: KSPOperation[], clock: HLC): string {
        const message = this.createMessage('sync_response', {
            operations,
            clock,
        } as KSPSyncResponse);
        return this.serialize(message);
    }

    /**
     * Create batch operations
     */
    static batchOperations(operations: KSPOperation[], namespace?: string): string {
        const message = this.createMessage('batch_operations', {
            operations,
            namespace,
        } as KSPBatchOperations);
        return this.serialize(message);
    }

    /**
     * Create batch ack
     */
    static batchAck(applied: number, rejected: number, clock: HLC): string {
        const message = this.createMessage('batch_ack', {
            applied,
            rejected,
            clock,
        } as KSPBatchAck);
        return this.serialize(message);
    }

    /**
     * Create error message
     */
    static error(code: string, message: string, details?: Record<string, any>): string {
        const msg = this.createMessage('error', {
            code,
            message,
            details,
        } as KSPError);
        return this.serialize(msg);
    }

    /**
     * Create ping
     */
    static ping(): string {
        const message = this.createMessage('ping', {
            timestamp: Date.now(),
        } as KSPPing);
        return this.serialize(message);
    }

    /**
     * Create pong
     */
    static pong(timestamp: number): string {
        const message = this.createMessage('pong', {
            timestamp,
            receivedAt: Date.now(),
        } as KSPPong);
        return this.serialize(message);
    }

    // ═══════════════════════════════════════════════════════════════════════════════
    // CONVERSION HELPERS
    // ═══════════════════════════════════════════════════════════════════════════════

    /**
     * Convert CausalOperation to KSPOperation
     */
    static toKSPOperation(op: CausalOperation): KSPOperation {
        return {
            id: op.id,
            type: op.type as 'set' | 'delete' | 'merge' | 'compute',
            key: op.key,
            payload: op.payload,
            clock: op.clock,
            identity: op.identity,
            deps: op.deps,
            strategy: (op as any).strategy,
        };
    }

    /**
     * Convert KSPOperation to CausalOperation
     */
    static toCausalOperation(op: KSPOperation): CausalOperation {
        return {
            id: op.id,
            type: op.type,
            key: op.key,
            payload: op.payload,
            clock: op.clock,
            identity: op.identity,
            deps: op.deps,
            hash: '', // Will be computed by runtime
        };
    }

    /**
     * Convert array of CausalOperations to KSPOperations
     */
    static toKSPOperations(ops: CausalOperation[]): KSPOperation[] {
        return ops.map(op => this.toKSPOperation(op));
    }

    /**
     * Convert array of KSPOperations to CausalOperations
     */
    static toCausalOperations(ops: KSPOperation[]): CausalOperation[] {
        return ops.map(op => this.toCausalOperation(op));
    }
}




















