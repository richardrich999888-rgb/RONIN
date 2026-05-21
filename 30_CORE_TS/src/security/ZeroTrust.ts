/**
 * KAIRON - Zero Trust Security Architecture
 * Never trust, always verify - continuous authentication and authorization
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { AuditLogger } from './AuditLogger';

export interface ZeroTrustConfig {
    enableContinuousAuth: boolean;
    enableDeviceFingerprinting: boolean;
    enableBehavioralBiometrics: boolean;
    sessionTimeout: number; // milliseconds
    reauthInterval: number; // milliseconds
    maxConcurrentSessions: number;
    enableGeoFencing: boolean;
    allowedRegions?: string[];
}

export interface DeviceFingerprint {
    userAgent: string;
    screenResolution: string;
    timezone: string;
    language: string;
    platform: string;
    hardwareConcurrency: number;
    deviceMemory?: number;
    hash: string; // SHA-256 hash of fingerprint
}

export interface SessionContext {
    sessionId: string;
    userId: string;
    deviceFingerprint: DeviceFingerprint;
    ipAddress: string;
    location?: { country: string; region: string; city: string };
    lastActivity: number;
    createdAt: number;
    permissions: string[];
    riskScore: number; // 0-100
}

export interface AccessRequest {
    userId: string;
    resource: string;
    action: string;
    context: {
        ip: string;
        deviceFingerprint?: DeviceFingerprint;
        location?: { country: string; region: string; city: string };
        timeOfDay: number;
    };
}

export class ZeroTrustSecurity {
    private config: Required<ZeroTrustConfig>;
    private auditLogger: AuditLogger;
    private activeSessions: Map<string, SessionContext> = new Map();
    private deviceFingerprints: Map<string, DeviceFingerprint> = new Map();
    private riskScores: Map<string, number> = new Map();

    constructor(config: Partial<ZeroTrustConfig>, auditLogger: AuditLogger) {
        this.config = {
            enableContinuousAuth: config.enableContinuousAuth !== false,
            enableDeviceFingerprinting: config.enableDeviceFingerprinting !== false,
            enableBehavioralBiometrics: config.enableBehavioralBiometrics !== false,
            sessionTimeout: config.sessionTimeout || 3600000, // 1 hour
            reauthInterval: config.reauthInterval || 900000, // 15 minutes
            maxConcurrentSessions: config.maxConcurrentSessions || 5,
            enableGeoFencing: config.enableGeoFencing !== false,
            allowedRegions: config.allowedRegions || [],
            ...config
        };
        this.auditLogger = auditLogger;
    }

    /**
     * Create device fingerprint
     */
    createDeviceFingerprint(context: Record<string, any>): DeviceFingerprint {
        const fingerprint: DeviceFingerprint = {
            userAgent: context.userAgent || '',
            screenResolution: context.screenResolution || '',
            timezone: context.timezone || '',
            language: context.language || '',
            platform: context.platform || '',
            hardwareConcurrency: context.hardwareConcurrency || 0,
            deviceMemory: context.deviceMemory,
            hash: ''
        };

        // Create hash
        const fingerprintString = JSON.stringify(fingerprint);
        fingerprint.hash = this.hashString(fingerprintString);

        return fingerprint;
    }

    /**
     * Verify device fingerprint
     */
    verifyDeviceFingerprint(
        userId: string,
        fingerprint: DeviceFingerprint
    ): boolean {
        const stored = this.deviceFingerprints.get(userId);
        if (!stored) {
            // First time - store it
            this.deviceFingerprints.set(userId, fingerprint);
            return true;
        }

        // Compare fingerprints
        const similarity = this.compareFingerprints(stored, fingerprint);
        return similarity >= 0.8; // 80% similarity threshold
    }

    /**
     * Create session with zero trust verification
     */
    async createSession(
        userId: string,
        deviceFingerprint: DeviceFingerprint,
        ipAddress: string,
        location?: { country: string; region: string; city: string }
    ): Promise<SessionContext> {
        // Check concurrent sessions
        const userSessions = Array.from(this.activeSessions.values())
            .filter(s => s.userId === userId);
        
        if (userSessions.length >= this.config.maxConcurrentSessions) {
            // Revoke oldest session
            const oldest = userSessions.sort((a, b) => a.createdAt - b.createdAt)[0];
            this.revokeSession(oldest.sessionId);
        }

        // Verify device fingerprint
        if (this.config.enableDeviceFingerprinting) {
            if (!this.verifyDeviceFingerprint(userId, deviceFingerprint)) {
                throw new Error('Device fingerprint verification failed');
            }
        }

        // Check geo-fencing
        if (this.config.enableGeoFencing && location) {
            if (!this.isAllowedRegion(location.country, location.region)) {
                throw new Error(`Access denied: Region ${location.country}/${location.region} not allowed`);
            }
        }

        // Calculate risk score
        const riskScore = this.calculateRiskScore(userId, ipAddress, location, deviceFingerprint);

        const session: SessionContext = {
            sessionId: `session_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            userId,
            deviceFingerprint,
            ipAddress,
            location,
            lastActivity: Date.now(),
            createdAt: Date.now(),
            permissions: [], // Will be populated by authorization
            riskScore
        };

        this.activeSessions.set(session.sessionId, session);
        this.riskScores.set(userId, riskScore);

        this.auditLogger.logSecurityEvent(
            'SESSION_CREATED',
            `Session created for user ${userId} (risk: ${riskScore})`,
            ipAddress
        );

        return session;
    }

    /**
     * Verify access request with zero trust
     */
    async verifyAccess(request: AccessRequest): Promise<boolean> {
        const session = this.findSession(request.userId);
        
        if (!session) {
            this.auditLogger.logUnauthorizedAccess(
                request.userId,
                request.resource,
                request.action,
                request.context.ip
            );
            return false;
        }

        // Check session timeout
        if (Date.now() - session.lastActivity > this.config.sessionTimeout) {
            this.revokeSession(session.sessionId);
            return false;
        }

        // Check re-authentication interval
        if (this.config.enableContinuousAuth) {
            if (Date.now() - session.lastActivity > this.config.reauthInterval) {
                // Require re-authentication
                return false;
            }
        }

        // Verify device fingerprint
        if (this.config.enableDeviceFingerprinting && request.context.deviceFingerprint) {
            if (!this.verifyDeviceFingerprint(request.userId, request.context.deviceFingerprint)) {
                this.auditLogger.logSecurityEvent(
                    'DEVICE_MISMATCH',
                    `Device fingerprint mismatch for user ${request.userId}`,
                    request.context.ip
                );
                return false;
            }
        }

        // Check geo-fencing
        if (this.config.enableGeoFencing && request.context.location) {
            if (!this.isAllowedRegion(
                request.context.location.country,
                request.context.location.region
            )) {
                this.auditLogger.logSecurityEvent(
                    'GEO_BLOCKED',
                    `Access blocked from ${request.context.location.country}/${request.context.location.region}`,
                    request.context.ip
                );
                return false;
            }
        }

        // Check risk score
        const currentRisk = this.calculateRiskScore(
            request.userId,
            request.context.ip,
            request.context.location,
            request.context.deviceFingerprint
        );

        if (currentRisk > 70) {
            this.auditLogger.logSecurityEvent(
                'HIGH_RISK_ACCESS',
                `High risk access attempt (score: ${currentRisk})`,
                request.context.ip
            );
            return false;
        }

        // Update session activity
        session.lastActivity = Date.now();
        session.riskScore = currentRisk;

        return true;
    }

    /**
     * Revoke session
     */
    revokeSession(sessionId: string): void {
        const session = this.activeSessions.get(sessionId);
        if (session) {
            this.activeSessions.delete(sessionId);
            this.auditLogger.logSecurityEvent(
                'SESSION_REVOKED',
                `Session ${sessionId} revoked for user ${session.userId}`,
                session.ipAddress
            );
        }
    }

    /**
     * Calculate risk score
     */
    private calculateRiskScore(
        userId: string,
        ipAddress: string,
        location?: { country: string; region: string; city: string },
        fingerprint?: DeviceFingerprint
    ): number {
        let risk = 0;

        // IP reputation (simplified - would use real IP reputation service)
        if (this.isSuspiciousIP(ipAddress)) {
            risk += 30;
        }

        // Location anomaly
        const previousLocation = this.getPreviousLocation(userId);
        if (previousLocation && location) {
            if (previousLocation.country !== location.country) {
                risk += 20; // Different country
            }
            if (previousLocation.region !== location.region) {
                risk += 10; // Different region
            }
        }

        // Device fingerprint mismatch
        if (fingerprint) {
            const stored = this.deviceFingerprints.get(userId);
            if (stored) {
                const similarity = this.compareFingerprints(stored, fingerprint);
                risk += (1 - similarity) * 30;
            }
        }

        // Time-based risk (access outside normal hours)
        const hour = new Date().getHours();
        if (hour < 6 || hour > 22) {
            risk += 10;
        }

        return Math.min(100, risk);
    }

    /**
     * Compare device fingerprints
     */
    private compareFingerprints(a: DeviceFingerprint, b: DeviceFingerprint): number {
        let matches = 0;
        let total = 0;

        const fields: (keyof DeviceFingerprint)[] = [
            'userAgent', 'screenResolution', 'timezone', 'language',
            'platform', 'hardwareConcurrency'
        ];

        for (const field of fields) {
            total++;
            if (a[field] === b[field]) {
                matches++;
            }
        }

        return matches / total;
    }

    /**
     * Check if region is allowed
     */
    private isAllowedRegion(country: string, region: string): boolean {
        if (this.config.allowedRegions.length === 0) {
            return true; // No restrictions
        }
        return this.config.allowedRegions.some(r => 
            r === country || r === `${country}/${region}`
        );
    }

    /**
     * Find active session for user
     */
    private findSession(userId: string): SessionContext | undefined {
        return Array.from(this.activeSessions.values())
            .find(s => s.userId === userId && 
                (Date.now() - s.lastActivity) < this.config.sessionTimeout);
    }

    /**
     * Get previous location for user
     */
    private getPreviousLocation(userId: string): { country: string; region: string } | null {
        const session = this.findSession(userId);
        return session?.location || null;
    }

    /**
     * Check if IP is suspicious
     */
    private isSuspiciousIP(ip: string): boolean {
        // Simplified - would use real IP reputation service
        // Check for known VPN/proxy ranges, Tor exit nodes, etc.
        return false;
    }

    /**
     * Hash string
     */
    private hashString(str: string): string {
        // Simplified - would use crypto.subtle.digest
        let hash = 0;
        for (let i = 0; i < str.length; i++) {
            const char = str.charCodeAt(i);
            hash = ((hash << 5) - hash) + char;
            hash = hash & hash; // Convert to 32-bit integer
        }
        return Math.abs(hash).toString(16);
    }
}




















