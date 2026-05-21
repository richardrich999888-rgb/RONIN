/**
 * KAIRON - Network Manager
 * Multi-transport network abstraction
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. All rights reserved.
 * Invented by Katta Naga Sri Ganesh.
 */

import { HLC } from '../types';

// ═══════════════════════════════════════════════════════════════════════════════
// TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export interface CausalOperation {
    id: string;
    type: 'set' | 'delete' | 'merge';
    key: string;
    payload: any;
    clock: HLC;
    identity: string;
    deps: string[];
    hash: string;
    room?: string;
}

export interface TransportAdapter {
    connect(url: string): Promise<void>;
    send(ops: CausalOperation[]): Promise<void>;
    receive(): Promise<CausalOperation[]>;
    disconnect(): Promise<void>;
    isConnected(): boolean;
    onMessage(callback: (ops: CausalOperation[]) => void): void;
    onError(callback: (error: Error) => void): void;
    onConnect(callback: () => void): void;
    onDisconnect(callback: () => void): void;
}

export interface NetworkConfig {
    transport: 'websocket' | 'http' | 'p2p' | 'mqtt';
    url?: string;
    endpoint?: string;
    [key: string]: any;
}

// ═══════════════════════════════════════════════════════════════════════════════
// RETRY STRATEGY
// ═══════════════════════════════════════════════════════════════════════════════

export class ExponentialBackoffRetry {
    private maxRetries: number;
    private baseDelay: number;
    private maxDelay: number;

    constructor(maxRetries: number = 5, baseDelay: number = 1000, maxDelay: number = 30000) {
        this.maxRetries = maxRetries;
        this.baseDelay = baseDelay;
        this.maxDelay = maxDelay;
    }

    async wait(attempt: number): Promise<void> {
        const delay = Math.min(
            this.baseDelay * Math.pow(2, attempt),
            this.maxDelay
        );
        await new Promise(resolve => setTimeout(resolve, delay));
    }

    getMaxRetries(): number {
        return this.maxRetries;
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// WEBSOCKET TRANSPORT
// ═══════════════════════════════════════════════════════════════════════════════

export class WebSocketTransport implements TransportAdapter {
    private ws: WebSocket | null = null;
    private url: string;
    private messageCallbacks: ((ops: CausalOperation[]) => void)[] = [];
    private errorCallbacks: ((error: Error) => void)[] = [];
    private connectCallbacks: (() => void)[] = [];
    private disconnectCallbacks: (() => void)[] = [];
    private reconnectAttempts: number = 0;
    private maxReconnectAttempts: number = 5;
    private reconnectDelay: number = 1000;

    constructor(url: string) {
        this.url = url;
    }

    async connect(url?: string): Promise<void> {
        if (url) this.url = url;

        return new Promise((resolve, reject) => {
            try {
                this.ws = new WebSocket(this.url);

                this.ws.onopen = () => {
                    this.reconnectAttempts = 0;
                    this.connectCallbacks.forEach(cb => cb());
                    resolve();
                };

                this.ws.onmessage = (event) => {
                    try {
                        const ops = JSON.parse(event.data) as CausalOperation[];
                        this.messageCallbacks.forEach(cb => cb(ops));
                    } catch (error) {
                        this.errorCallbacks.forEach(cb => cb(error as Error));
                    }
                };

                this.ws.onerror = (error) => {
                    this.errorCallbacks.forEach(cb => cb(new Error('WebSocket error')));
                    reject(error);
                };

                this.ws.onclose = () => {
                    this.disconnectCallbacks.forEach(cb => cb());
                    this.attemptReconnect();
                };
            } catch (error) {
                reject(error);
            }
        });
    }

    private attemptReconnect(): void {
        if (this.reconnectAttempts < this.maxReconnectAttempts) {
            this.reconnectAttempts++;
            setTimeout(() => {
                this.connect().catch(() => {
                    // Reconnection failed, will retry on next attempt
                });
            }, this.reconnectDelay * this.reconnectAttempts);
        }
    }

    async send(ops: CausalOperation[]): Promise<void> {
        if (!this.isConnected()) {
            throw new Error('WebSocket is not connected');
        }
        this.ws!.send(JSON.stringify(ops));
    }

    async receive(): Promise<CausalOperation[]> {
        // For WebSocket, receiving is handled via onMessage callbacks
        return new Promise(() => {
            // This is handled asynchronously via callbacks
        });
    }

    async disconnect(): Promise<void> {
        if (this.ws) {
            this.ws.close();
            this.ws = null;
        }
    }

    isConnected(): boolean {
        return this.ws !== null && this.ws.readyState === WebSocket.OPEN;
    }

    onMessage(callback: (ops: CausalOperation[]) => void): void {
        this.messageCallbacks.push(callback);
    }

    onError(callback: (error: Error) => void): void {
        this.errorCallbacks.push(callback);
    }

    onConnect(callback: () => void): void {
        this.connectCallbacks.push(callback);
    }

    onDisconnect(callback: () => void): void {
        this.disconnectCallbacks.push(callback);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// HTTP TRANSPORT (Fallback)
// ═══════════════════════════════════════════════════════════════════════════════

export class HTTPTransport implements TransportAdapter {
    private endpoint: string;
    private isConnectedState: boolean = false;
    private pollInterval: number = 5000;
    private pollTimer: NodeJS.Timeout | null = null;
    private lastClock: HLC | null = null;
    private messageCallbacks: ((ops: CausalOperation[]) => void)[] = [];
    private errorCallbacks: ((error: Error) => void)[] = [];
    private connectCallbacks: (() => void)[] = [];
    private disconnectCallbacks: (() => void)[] = [];

    constructor(endpoint: string) {
        this.endpoint = endpoint;
    }

    async connect(url?: string): Promise<void> {
        if (url) this.endpoint = url;
        this.isConnectedState = true;
        this.connectCallbacks.forEach(cb => cb());
        this.startPolling();
    }

    private startPolling(): void {
        this.pollTimer = setInterval(async () => {
            try {
                const response = await fetch(`${this.endpoint}/sync?since=${this.lastClock ? JSON.stringify(this.lastClock) : ''}`);
                const ops = await response.json() as CausalOperation[];
                if (ops.length > 0) {
                    this.messageCallbacks.forEach(cb => cb(ops));
                    // Update last clock
                    if (ops.length > 0) {
                        this.lastClock = ops[ops.length - 1].clock;
                    }
                }
            } catch (error) {
                this.errorCallbacks.forEach(cb => cb(error as Error));
            }
        }, this.pollInterval);
    }

    async send(ops: CausalOperation[]): Promise<void> {
        const response = await fetch(`${this.endpoint}/sync`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(ops)
        });

        if (!response.ok) {
            throw new Error(`HTTP sync failed: ${response.statusText}`);
        }
    }

    async receive(): Promise<CausalOperation[]> {
        const response = await fetch(`${this.endpoint}/sync`);
        return response.json() as Promise<CausalOperation[]>;
    }

    async disconnect(): Promise<void> {
        this.isConnectedState = false;
        if (this.pollTimer) {
            clearInterval(this.pollTimer);
            this.pollTimer = null;
        }
        this.disconnectCallbacks.forEach(cb => cb());
    }

    isConnected(): boolean {
        return this.isConnectedState;
    }

    onMessage(callback: (ops: CausalOperation[]) => void): void {
        this.messageCallbacks.push(callback);
    }

    onError(callback: (error: Error) => void): void {
        this.errorCallbacks.push(callback);
    }

    onConnect(callback: () => void): void {
        this.connectCallbacks.push(callback);
    }

    onDisconnect(callback: () => void): void {
        this.disconnectCallbacks.push(callback);
    }
}

// ═══════════════════════════════════════════════════════════════════════════════
// NETWORK MANAGER
// ═══════════════════════════════════════════════════════════════════════════════

export class NetworkManager {
    private transport: TransportAdapter;
    private retryStrategy: ExponentialBackoffRetry;

    constructor(transport: TransportAdapter, retryStrategy?: ExponentialBackoffRetry) {
        this.transport = transport;
        this.retryStrategy = retryStrategy || new ExponentialBackoffRetry();
    }

    /**
     * Create a transport adapter based on config
     */
    static create(config: NetworkConfig): TransportAdapter {
        switch (config.transport) {
            case 'websocket':
                if (!config.url) {
                    throw new Error('WebSocket transport requires url');
                }
                return new WebSocketTransport(config.url);

            case 'http':
                if (!config.endpoint) {
                    throw new Error('HTTP transport requires endpoint');
                }
                return new HTTPTransport(config.endpoint);

            case 'p2p':
                throw new Error('P2P transport is not yet implemented');

            case 'mqtt':
                throw new Error('MQTT transport is not yet implemented');

            default:
                throw new Error(`Unknown transport type: ${config.transport}`);
        }
    }

    /**
     * Connect with retry logic
     */
    async connectWithRetry(url?: string): Promise<void> {
        const maxRetries = this.retryStrategy.getMaxRetries();

        for (let attempt = 0; attempt < maxRetries; attempt++) {
            try {
                await this.transport.connect(url ?? '');
                return;
            } catch (error) {
                if (attempt === maxRetries - 1) {
                    throw error;
                }
                await this.retryStrategy.wait(attempt);
            }
        }
    }

    /**
     * Send operations with retry
     */
    async sendWithRetry(ops: CausalOperation[]): Promise<void> {
        const maxRetries = this.retryStrategy.getMaxRetries();

        for (let attempt = 0; attempt < maxRetries; attempt++) {
            try {
                await this.transport.send(ops);
                return;
            } catch (error) {
                if (attempt === maxRetries - 1) {
                    throw error;
                }
                await this.retryStrategy.wait(attempt);
            }
        }
    }

    /**
     * Get the underlying transport
     */
    getTransport(): TransportAdapter {
        return this.transport;
    }

    // Delegate transport methods
    async connect(url?: string): Promise<void> {
        return this.transport.connect(url ?? '');
    }

    async send(ops: CausalOperation[]): Promise<void> {
        return this.transport.send(ops);
    }

    async receive(): Promise<CausalOperation[]> {
        return this.transport.receive();
    }

    async disconnect(): Promise<void> {
        return this.transport.disconnect();
    }

    isConnected(): boolean {
        return this.transport.isConnected();
    }

    onMessage(callback: (ops: CausalOperation[]) => void): void {
        this.transport.onMessage(callback);
    }

    onError(callback: (error: Error) => void): void {
        this.transport.onError(callback);
    }

    onConnect(callback: () => void): void {
        this.transport.onConnect(callback);
    }

    onDisconnect(callback: () => void): void {
        this.transport.onDisconnect(callback);
    }
}




















