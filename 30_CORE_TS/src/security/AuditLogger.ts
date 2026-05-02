/**
 * KAIRON - Audit Logger
 * Security audit logging for compliance and monitoring
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

export enum AuditEventType {
    AUTH_SUCCESS = 'AUTH_SUCCESS',
    AUTH_FAILURE = 'AUTH_FAILURE',
    OPERATION = 'OPERATION',
    RATE_LIMIT = 'RATE_LIMIT',
    CONNECTION_LIMIT = 'CONNECTION_LIMIT',
    INVALID_MESSAGE = 'INVALID_MESSAGE',
    SECURITY_EVENT = 'SECURITY_EVENT',
    UNAUTHORIZED_ACCESS = 'UNAUTHORIZED_ACCESS',
    OPERATION_SIGNED = 'OPERATION_SIGNED',
    OPERATION_VERIFIED = 'OPERATION_VERIFIED',
    OPERATION_VERIFICATION_FAILED = 'OPERATION_VERIFICATION_FAILED'
}

export interface AuditLogEntry {
    timestamp: number;
    eventType: AuditEventType;
    nodeId?: string;
    userId?: string;
    ip?: string;
    details: Record<string, any>;
}

import { TimeProvider, SystemTimeProvider } from '../types';

export type AuditLogHandler = (entry: AuditLogEntry) => void | Promise<void>;

export class AuditLogger {
    private handlers: AuditLogHandler[] = [];
    private buffer: AuditLogEntry[] = [];
    private maxBufferSize: number = 1000;
    private autoFlush: boolean;
    private flushInterval: any = null;
    private timeProvider: TimeProvider;

    constructor(handlers: AuditLogHandler[] = [], autoFlush: boolean = true, timeProvider: TimeProvider = new SystemTimeProvider()) {
        this.handlers = handlers;
        this.timeProvider = timeProvider;
        this.autoFlush = autoFlush;
    }

    private ensureStarted(): void {
        if (this.autoFlush && !this.flushInterval && typeof setInterval !== 'undefined') {
            // Flush buffer every 5 seconds
            this.flushInterval = setInterval(() => {
                this.flush();
            }, 5000);
        }
    }

    /**
     * Log an audit event
     */
    log(
        eventType: AuditEventType,
        details: Record<string, any>,
        nodeId?: string,
        userId?: string,
        ip?: string
    ): void {
        this.ensureStarted();
        const entry: AuditLogEntry = {
            timestamp: this.timeProvider.now(),
            eventType,
            nodeId,
            userId,
            ip,
            details
        };

        this.buffer.push(entry);

        // Flush if buffer is full
        if (this.buffer.length >= this.maxBufferSize) {
            this.flush();
        }
    }

    /**
     * Log authentication success
     */
    logAuthSuccess(nodeId: string, authType: string, ip?: string): void {
        this.log(AuditEventType.AUTH_SUCCESS, { authType }, nodeId, undefined, ip);
    }

    /**
     * Log authentication failure
     */
    logAuthFailure(nodeId: string | undefined, reason: string, ip?: string): void {
        this.log(AuditEventType.AUTH_FAILURE, { reason }, nodeId, undefined, ip);
    }

    /**
     * Log operation
     */
    logOperation(nodeId: string, opType: string, key: string, ip?: string): void {
        this.log(AuditEventType.OPERATION, { opType, key }, nodeId, undefined, ip);
    }

    /**
     * Log rate limit
     */
    logRateLimit(nodeId: string, ip?: string): void {
        this.log(AuditEventType.RATE_LIMIT, {}, nodeId, undefined, ip);
    }

    /**
     * Log connection limit
     */
    logConnectionLimit(ip?: string): void {
        this.log(AuditEventType.CONNECTION_LIMIT, {}, undefined, undefined, ip);
    }

    /**
     * Log invalid message
     */
    logInvalidMessage(nodeId: string | undefined, reason: string, ip?: string): void {
        this.log(AuditEventType.INVALID_MESSAGE, { reason }, nodeId, undefined, ip);
    }

    /**
     * Log security event (extended for ExecutionGate) - 4 args
     */
    logSecurityEvent(eventType: string, userId: string, details: Record<string, any>, severity: string): void;
    /**
     * Log security event (simple) - 3 args
     */
    logSecurityEvent(eventType: string, message: string, nodeId?: string): void;
    /**
     * Log security event implementation
     */
    logSecurityEvent(eventType: string, arg2: string | Record<string, any>, arg3?: string | Record<string, any>, arg4?: string): void {
        if (typeof arg3 === 'object' && arg4 !== undefined) {
            // 4-arg version: (eventType, userId, details, severity)
            this.log(AuditEventType.SECURITY_EVENT, { eventType, details: arg3, severity: arg4 }, undefined, arg2 as string);
        } else {
            // 3-arg version: (eventType, message, nodeId)
            this.log(AuditEventType.SECURITY_EVENT, { eventType, message: arg2 }, arg3 as string | undefined);
        }
    }

    /**
     * Log generic event (for ComplianceLayer)
     */
    logEvent(eventType: string, details: string): void {
        this.log(AuditEventType.SECURITY_EVENT, { eventType, details });
    }

    /**
     * Log unauthorized access
     */
    logUnauthorizedAccess(nodeId: string, resource: string, action: string, ip?: string): void {
        this.log(AuditEventType.UNAUTHORIZED_ACCESS, { resource, action }, nodeId, undefined, ip);
    }

    /**
     * Log operation signing
     */
    logOperationSigned(nodeId: string, operationId: string): void {
        this.log(AuditEventType.OPERATION_SIGNED, { operationId }, nodeId);
    }

    /**
     * Log operation verification
     */
    logOperationVerified(nodeId: string, operationId: string, valid: boolean): void {
        this.log(
            valid ? AuditEventType.OPERATION_VERIFIED : AuditEventType.OPERATION_VERIFICATION_FAILED,
            { operationId, valid },
            nodeId
        );
    }

    /**
     * Flush buffered logs
     */
    async flush(): Promise<void> {
        const entries = [...this.buffer];
        this.buffer = [];

        for (const entry of entries) {
            for (const handler of this.handlers) {
                try {
                    await handler(entry);
                } catch (error) {
                    console.error('Audit log handler error:', error);
                }
            }
        }
    }
    /**
     * Get recent logs from buffer (Note: only returns unflushed logs)
     */
    getLogs(): AuditLogEntry[] {
        return [...this.buffer];
    }

    /**
     * Add a log handler
     */
    addHandler(handler: AuditLogHandler): void {
        this.handlers.push(handler);
    }

    /**
     * Remove a log handler
     */
    removeHandler(handler: AuditLogHandler): void {
        const index = this.handlers.indexOf(handler);
        if (index > -1) {
            this.handlers.splice(index, 1);
        }
    }

    /**
     * Destroy logger and cleanup
     */
    destroy(): void {
        if (this.flushInterval) {
            clearInterval(this.flushInterval);
            this.flushInterval = null;
        }
        this.flush();
    }
}

/**
 * Console audit log handler (for development)
 */
export function createConsoleAuditHandler(): AuditLogHandler {
    return (entry: AuditLogEntry) => {
        const timestamp = new Date(entry.timestamp).toISOString();
        const prefix = `[${timestamp}] [${entry.eventType}]`;
        const details = Object.entries(entry.details)
            .map(([k, v]) => `${k}=${v}`)
            .join(' | ');

        const parts = [
            prefix,
            entry.nodeId && `node=${entry.nodeId}`,
            entry.userId && `user=${entry.userId}`,
            entry.ip && `ip=${entry.ip}`,
            details
        ].filter(Boolean);

        console.log(parts.join(' | '));
    };
}

/**
 * File audit log handler (for production)
 */
export function createFileAuditHandler(filePath: string): AuditLogHandler {
    const fs = require('fs');
    const path = require('path');

    // Ensure directory exists
    const dir = path.dirname(filePath);
    if (!fs.existsSync(dir)) {
        fs.mkdirSync(dir, { recursive: true });
    }

    return async (entry: AuditLogEntry) => {
        const line = JSON.stringify(entry) + '\n';
        await fs.promises.appendFile(filePath, line, 'utf8');
    };
}




















