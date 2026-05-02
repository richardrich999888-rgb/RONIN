/**
 * KAIRON Platform - WebSocket Message Handler
 * Handles WebSocket messages and operations
 */

import { WebSocket } from 'ws';
import { SyncOperation, HLC } from '../../types';
import { ConnectionManager, ConnectionInfo } from './connection_manager';
import { MessageQueue } from './message_queue';
import { KaironPlatform } from '../../service/platform';
import { KSPProtocol, KSPMessage, KSPOperation } from '@kairon/core';

export interface WebSocketMessage {
    type: string;
    payload?: any;
    operation?: SyncOperation;
    since?: HLC;
    nodeId?: string;
    clock?: HLC;
}

export class WebSocketHandler {
    private connectionManager: ConnectionManager;
    private messageQueue: MessageQueue;
    private platform: KaironPlatform;

    constructor(platform: KaironPlatform) {
        this.platform = platform;
        this.connectionManager = new ConnectionManager();
        this.messageQueue = new MessageQueue();
    }

    /**
     * Handle WebSocket message
     */
    async handleMessage(ws: WebSocket, message: string | Buffer): Promise<void> {
        try {
            // Try to parse as KSP message
            const kspMessage = KSPProtocol.deserialize(message.toString());
            const connection = this.connectionManager.getConnection(ws);

            if (!connection) {
                ws.send(KSPProtocol.error('AUTHENTICATION_FAILED', 'Not authenticated'));
                return;
            }

            // Update activity
            this.connectionManager.updateActivity(ws);

            // Handle KSP message types
            switch (kspMessage.ksp.type) {
                case 'hello':
                    await this.handleHello(ws, kspMessage, connection);
                    break;

                case 'operation':
                    await this.handleOperation(ws, kspMessage, connection);
                    break;

                case 'sync_request':
                    await this.handleSyncRequest(ws, kspMessage, connection);
                    break;

                case 'ping':
                    const pingPayload = kspMessage.payload as any;
                    ws.send(KSPProtocol.pong(pingPayload.timestamp));
                    break;

                default:
                    ws.send(KSPProtocol.error('INVALID_MESSAGE', `Unknown message type: ${kspMessage.ksp.type}`));
            }
        } catch (error: any) {
            // If not KSP format, try legacy format for backward compatibility
            try {
                const data = JSON.parse(message.toString()) as WebSocketMessage;
                await this.handleLegacyMessage(ws, data);
            } catch {
                ws.send(KSPProtocol.error('INVALID_MESSAGE', error.message || 'Invalid message'));
            }
        }
    }

    /**
     * Handle legacy message format (for backward compatibility)
     */
    private async handleLegacyMessage(ws: WebSocket, data: WebSocketMessage): Promise<void> {
        const connection = this.connectionManager.getConnection(ws);
        if (!connection) {
            ws.send(KSPProtocol.error('AUTHENTICATION_FAILED', 'Not authenticated'));
            return;
        }

        this.connectionManager.updateActivity(ws);

        switch (data.type) {
            case 'hello':
                await this.handleHello(ws, { ksp: { version: '1.0.0', type: 'hello', timestamp: Date.now() }, payload: data }, connection);
                break;
            case 'operation':
                await this.handleOperation(ws, { ksp: { version: '1.0.0', type: 'operation', timestamp: Date.now() }, payload: data }, connection);
                break;
            case 'sync_request':
                await this.handleSyncRequest(ws, { ksp: { version: '1.0.0', type: 'sync_request', timestamp: Date.now() }, payload: data }, connection);
                break;
            case 'ping':
                ws.send(KSPProtocol.pong(Date.now()));
                break;
            default:
                ws.send(KSPProtocol.error('INVALID_MESSAGE', `Unknown message type: ${data.type}`));
        }
    }

    /**
     * Handle connection close
     */
    handleClose(ws: WebSocket): void {
        this.connectionManager.removeConnection(ws);
    }

    /**
     * Handle connection error
     */
    handleError(ws: WebSocket, error: Error): void {
        console.error('WebSocket error:', error);
        this.connectionManager.removeConnection(ws);
    }

    /**
     * Add connection
     */
    addConnection(ws: WebSocket, tenantId: string, namespace: string, nodeId: string): void {
        this.connectionManager.addConnection(ws, {
            tenantId,
            namespace,
            nodeId,
        });

        // Send queued messages if any
        const connectionId = `${tenantId}:${namespace}:${nodeId}`;
        const queued = this.messageQueue.getQueuedMessages(connectionId);
        for (const msg of queued) {
            ws.send(JSON.stringify({
                type: msg.type,
                ...msg.payload,
            }));
        }
    }

    /**
     * Broadcast operation to namespace
     */
    async broadcastOperation(tenantId: string, namespace: string, operation: KSPOperation, exclude?: WebSocket): Promise<void> {
        const connections = this.connectionManager.getNamespaceConnections(tenantId, namespace);

        for (const ws of connections) {
            if (ws !== exclude && ws.readyState === WebSocket.OPEN) {
                ws.send(KSPProtocol.operation(operation));
            }
        }
    }

    /**
     * Get connection manager
     */
    getConnectionManager(): ConnectionManager {
        return this.connectionManager;
    }

    // Private handlers

    private async handleHello(ws: WebSocket, message: KSPMessage, connection: ConnectionInfo): Promise<void> {
        const payload = message.payload as any;
        
        // Send hello response with current state
        const nodeId = connection.nodeId;
        const clock = payload.clock || { logical: 0, node: nodeId };
        
        ws.send(KSPProtocol.helloResponse(nodeId, clock));
    }

    private async handleOperation(ws: WebSocket, message: KSPMessage, connection: ConnectionInfo): Promise<void> {
        const payload = message.payload as { operation?: KSPOperation };
        
        if (!payload.operation) {
            ws.send(KSPProtocol.error('INVALID_MESSAGE', 'Missing operation'));
            return;
        }

        // Convert KSP operation to CausalOperation
        const causalOp = KSPProtocol.toCausalOperation(payload.operation);

        // Apply operation via platform sync
        const result = await this.platform.sync(
            connection.tenantId,
            connection.namespace,
            [causalOp]
        );

        if (result.applied > 0) {
            // Acknowledge
            ws.send(KSPProtocol.operationAck(payload.operation.id, result.clock));

            // Broadcast to other clients
            await this.broadcastOperation(
                connection.tenantId,
                connection.namespace,
                payload.operation,
                ws
            );
        } else {
            ws.send(KSPProtocol.operationRejected(
                payload.operation.id,
                'QUOTA_EXCEEDED',
                'Operation not applied'
            ));
        }
    }

    private async handleSyncRequest(ws: WebSocket, message: KSPMessage, connection: ConnectionInfo): Promise<void> {
        const payload = message.payload as { since?: HLC; namespace?: string };
        
        // Get operations since the specified clock
        // For now, we'll send a simplified response
        // In production, you would query the operation log
        const since = payload.since || { logical: 0, node: connection.nodeId };
        const clock = since;

        ws.send(KSPProtocol.syncResponse([], clock));
    }
}

