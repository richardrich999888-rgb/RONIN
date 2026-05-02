/**
 * KAIRON Platform - WebSocket Message Queue
 * Queues messages for offline clients
 */

import { WebSocket } from 'ws';
import { SyncOperation } from '../../types';

export interface QueuedMessage {
    type: string;
    payload: any;
    timestamp: number;
}

export class MessageQueue {
    private queues: Map<string, QueuedMessage[]> = new Map();
    private maxQueueSize: number = 1000;

    /**
     * Queue message for a connection
     */
    queueMessage(connectionId: string, type: string, payload: any): void {
        if (!this.queues.has(connectionId)) {
            this.queues.set(connectionId, []);
        }

        const queue = this.queues.get(connectionId)!;
        queue.push({
            type,
            payload,
            timestamp: Date.now(),
        });

        // Limit queue size
        if (queue.length > this.maxQueueSize) {
            queue.shift();
        }
    }

    /**
     * Get and clear queued messages for a connection
     */
    getQueuedMessages(connectionId: string): QueuedMessage[] {
        const queue = this.queues.get(connectionId) || [];
        this.queues.delete(connectionId);
        return queue;
    }

    /**
     * Clear queue for a connection
     */
    clearQueue(connectionId: string): void {
        this.queues.delete(connectionId);
    }

    /**
     * Get queue size for a connection
     */
    getQueueSize(connectionId: string): number {
        return this.queues.get(connectionId)?.length || 0;
    }

    /**
     * Clean up old messages
     */
    cleanup(maxAge: number = 3600000): void {
        const now = Date.now();
        for (const [connectionId, queue] of this.queues.entries()) {
            const filtered = queue.filter(msg => now - msg.timestamp < maxAge);
            if (filtered.length === 0) {
                this.queues.delete(connectionId);
            } else {
                this.queues.set(connectionId, filtered);
            }
        }
    }
}




















