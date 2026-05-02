/**
 * KAIRON Platform - WebSocket Server
 * Real-time sync server for KAIRON
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { WebSocketServer, WebSocket } from 'ws';
import { Server } from 'http';
import { KaironPlatform } from '../../service/platform';
import { AuthService } from '../../auth/auth_service';
import { WebSocketHandler } from './handler';
import { ConnectionInfo } from './connection_manager';

export interface WebSocketServerConfig {
    platform: KaironPlatform;
    path?: string;
    heartbeatInterval?: number;
}

export class KaironWebSocketServer {
    private wss: WebSocketServer;
    private handler: WebSocketHandler;
    private platform: KaironPlatform;
    private authService: AuthService;
    private heartbeatInterval?: NodeJS.Timeout;
    private config: WebSocketServerConfig;

    constructor(server: Server, config: WebSocketServerConfig) {
        this.config = config;
        this.platform = config.platform;
        this.authService = this.platform.getAuthService();
        this.handler = new WebSocketHandler(this.platform);

        this.wss = new WebSocketServer({
            server,
            path: config.path || '/api/sync/stream',
        });

        this.setupWebSocketServer();
        this.startHeartbeat(config.heartbeatInterval || 30000);
    }

    /**
     * Setup WebSocket server
     */
    private setupWebSocketServer(): void {
        this.wss.on('connection', async (ws: WebSocket, req) => {
            try {
                // Authenticate connection
                const authResult = await this.authenticateConnection(req);
                if ('error' in authResult) {
                    ws.close(1008, JSON.stringify(authResult));
                    return;
                }

                // Extract namespace from query or path
                const url = new URL(req.url || '', 'http://localhost');
                const namespace = url.searchParams.get('namespace') || 'default';
                const nodeId = url.searchParams.get('nodeId') || `node_${Date.now()}`;

                // Add connection
                this.handler.addConnection(
                    ws,
                    authResult.tenant.id,
                    namespace,
                    nodeId
                );

                // Setup message handlers
                ws.on('message', (message) => {
                    this.handler.handleMessage(ws, message);
                });

                ws.on('close', () => {
                    this.handler.handleClose(ws);
                });

                ws.on('error', (error) => {
                    this.handler.handleError(ws, error);
                });

                // Send welcome message
                ws.send(JSON.stringify({
                    type: 'connected',
                    namespace,
                    nodeId,
                }));

            } catch (error: any) {
                console.error('WebSocket connection error:', error);
                ws.close(1011, error.message);
            }
        });
    }

    /**
     * Authenticate WebSocket connection
     */
    private async authenticateConnection(req: any): Promise<any> {
        // Try to get auth from query parameter or header
        const url = new URL(req.url || '', 'http://localhost');
        const token = url.searchParams.get('token') ||
            req.headers['authorization']?.replace('Bearer ', '');

        if (!token) {
            return { error: 'No authentication token', code: 'NO_AUTH' };
        }

        // Verify token
        const authResult = await this.authService.authenticateJWT(token);
        return authResult;
    }

    /**
     * Start heartbeat
     */
    private startHeartbeat(interval: number): void {
        this.heartbeatInterval = setInterval(() => {
            const connections = this.handler.getConnectionManager().getAllConnections();

            for (const connection of connections) {
                if (connection.ws.readyState === WebSocket.OPEN) {
                    connection.ws.ping();
                } else {
                    // Remove stale connection
                    this.handler.getConnectionManager().removeConnection(connection.ws);
                }
            }
        }, interval);
    }

    /**
     * Stop server
     */
    stop(): void {
        if (this.heartbeatInterval) {
            clearInterval(this.heartbeatInterval);
        }
        this.wss.close();
    }

    /**
     * Get connection count
     */
    getConnectionCount(): number {
        return this.handler.getConnectionManager().getConnectionCount();
    }

    /**
     * Broadcast operation to namespace
     */
    async broadcastOperation(tenantId: string, namespace: string, operation: any): Promise<void> {
        await this.handler.broadcastOperation(tenantId, namespace, operation);
    }
}




















