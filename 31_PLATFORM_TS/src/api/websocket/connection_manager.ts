/**
 * KAIRON Platform - WebSocket Connection Manager
 * Manages WebSocket connections for real-time sync
 */

import { WebSocket } from 'ws';
import { SyncOperation, HLC } from '../../types';

export interface ConnectionInfo {
    ws: WebSocket;
    tenantId: string;
    namespace: string;
    nodeId: string;
    connectedAt: number;
    lastActivity: number;
}

export class ConnectionManager {
    private connections: Map<WebSocket, ConnectionInfo> = new Map();
    private namespaceConnections: Map<string, Set<WebSocket>> = new Map();

    /**
     * Add connection
     */
    addConnection(ws: WebSocket, info: Omit<ConnectionInfo, 'ws' | 'connectedAt' | 'lastActivity'>): void {
        const connectionInfo: ConnectionInfo = {
            ws,
            ...info,
            connectedAt: Date.now(),
            lastActivity: Date.now(),
        };

        this.connections.set(ws, connectionInfo);

        // Track by namespace
        const namespaceKey = `${info.tenantId}:${info.namespace}`;
        if (!this.namespaceConnections.has(namespaceKey)) {
            this.namespaceConnections.set(namespaceKey, new Set());
        }
        this.namespaceConnections.get(namespaceKey)!.add(ws);
    }

    /**
     * Remove connection
     */
    removeConnection(ws: WebSocket): void {
        const info = this.connections.get(ws);
        if (info) {
            const namespaceKey = `${info.tenantId}:${info.namespace}`;
            const connections = this.namespaceConnections.get(namespaceKey);
            if (connections) {
                connections.delete(ws);
                if (connections.size === 0) {
                    this.namespaceConnections.delete(namespaceKey);
                }
            }
        }
        this.connections.delete(ws);
    }

    /**
     * Get connection info
     */
    getConnection(ws: WebSocket): ConnectionInfo | null {
        return this.connections.get(ws) || null;
    }

    /**
     * Get all connections for a namespace
     */
    getNamespaceConnections(tenantId: string, namespace: string): WebSocket[] {
        const namespaceKey = `${tenantId}:${namespace}`;
        const connections = this.namespaceConnections.get(namespaceKey);
        return connections ? Array.from(connections) : [];
    }

    /**
     * Update last activity
     */
    updateActivity(ws: WebSocket): void {
        const info = this.connections.get(ws);
        if (info) {
            info.lastActivity = Date.now();
        }
    }

    /**
     * Get all connections
     */
    getAllConnections(): ConnectionInfo[] {
        return Array.from(this.connections.values());
    }

    /**
     * Get connection count
     */
    getConnectionCount(): number {
        return this.connections.size;
    }

    /**
     * Get connection count for namespace
     */
    getNamespaceConnectionCount(tenantId: string, namespace: string): number {
        const namespaceKey = `${tenantId}:${namespace}`;
        return this.namespaceConnections.get(namespaceKey)?.size || 0;
    }

    /**
     * Clean up stale connections
     */
    cleanupStaleConnections(maxAge: number = 3600000): void {
        const now = Date.now();
        const stale: WebSocket[] = [];

        for (const [ws, info] of this.connections.entries()) {
            if (now - info.lastActivity > maxAge) {
                stale.push(ws);
            }
        }

        for (const ws of stale) {
            ws.terminate();
            this.removeConnection(ws);
        }
    }
}




















