/**
 * KAIRON - Advanced Threat Detection System
 * Anomaly detection, intrusion detection, and security threat analysis
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { AuditLogger, AuditEventType } from './AuditLogger';

export enum ThreatLevel {
    LOW = 'low',
    MEDIUM = 'medium',
    HIGH = 'high',
    CRITICAL = 'critical'
}

export interface ThreatEvent {
    id: string;
    timestamp: number;
    type: ThreatType;
    level: ThreatLevel;
    source: string;
    details: Record<string, any>;
    score: number; // 0-100 threat score
}

export enum ThreatType {
    BRUTE_FORCE = 'brute_force',
    DDoS_ATTACK = 'ddos_attack',
    DATA_EXFILTRATION = 'data_exfiltration',
    PRIVILEGE_ESCALATION = 'privilege_escalation',
    ANOMALOUS_BEHAVIOR = 'anomalous_behavior',
    MALICIOUS_PAYLOAD = 'malicious_payload',
    RATE_LIMIT_ABUSE = 'rate_limit_abuse',
    SQL_INJECTION = 'sql_injection',
    XSS_ATTACK = 'xss_attack',
    CSRF_ATTACK = 'csrf_attack',
    SESSION_HIJACKING = 'session_hijacking',
    CRYPTOGRAPHIC_ATTACK = 'cryptographic_attack'
}

export interface ThreatDetectionConfig {
    enableAnomalyDetection: boolean;
    enableBehaviorAnalysis: boolean;
    enableMLDetection: boolean;
    threatScoreThreshold: number; // 0-100
    autoBlockThreshold: number; // Auto-block if score exceeds this
    analysisWindow: number; // milliseconds
    maxFailedAttempts: number;
    suspiciousPatternThreshold: number;
}

export class ThreatDetector {
    private config: Required<ThreatDetectionConfig>;
    private auditLogger: AuditLogger;
    private threatHistory: Map<string, ThreatEvent[]> = new Map();
    private behaviorBaseline: Map<string, BehaviorProfile> = new Map();
    private blockedIPs: Set<string> = new Set();
    private suspiciousPatterns: Map<string, number> = new Map();

    constructor(config: Partial<ThreatDetectionConfig>, auditLogger: AuditLogger) {
        this.config = {
            enableAnomalyDetection: config.enableAnomalyDetection !== false,
            enableBehaviorAnalysis: config.enableBehaviorAnalysis !== false,
            enableMLDetection: config.enableMLDetection !== false,
            threatScoreThreshold: config.threatScoreThreshold || 50,
            autoBlockThreshold: config.autoBlockThreshold || 80,
            analysisWindow: config.analysisWindow || 60000, // 1 minute
            maxFailedAttempts: config.maxFailedAttempts || 5,
            suspiciousPatternThreshold: config.suspiciousPatternThreshold || 3,
            ...config
        };
        this.auditLogger = auditLogger;
    }

    /**
     * Analyze event for threats
     */
    async analyzeEvent(
        eventType: string,
        source: string,
        details: Record<string, any>
    ): Promise<ThreatEvent | null> {
        // Check if IP is blocked
        if (this.blockedIPs.has(source)) {
            return this.createThreatEvent(
                ThreatType.DDoS_ATTACK,
                source,
                { reason: 'Blocked IP attempted access', ...details },
                100
            );
        }

        // Analyze for brute force
        const bruteForceThreat = this.detectBruteForce(source, eventType, details);
        if (bruteForceThreat) return bruteForceThreat;

        // Analyze for DDoS
        const ddosThreat = this.detectDDoS(source, details);
        if (ddosThreat) return ddosThreat;

        // Analyze for anomalous behavior
        if (this.config.enableAnomalyDetection) {
            const anomalyThreat = await this.detectAnomaly(source, eventType, details);
            if (anomalyThreat) return anomalyThreat;
        }

        // Analyze for malicious payloads
        const payloadThreat = this.detectMaliciousPayload(details);
        if (payloadThreat) return payloadThreat;

        // Analyze for data exfiltration
        const exfiltrationThreat = this.detectDataExfiltration(source, details);
        if (exfiltrationThreat) return exfiltrationThreat;

        return null;
    }

    /**
     * Detect brute force attacks
     */
    private detectBruteForce(
        source: string,
        eventType: string,
        details: Record<string, any>
    ): ThreatEvent | null {
        if (eventType !== 'AUTH_FAILURE') return null;

        const recentFailures = this.getRecentEvents(source, 'AUTH_FAILURE');
        if (recentFailures.length >= this.config.maxFailedAttempts) {
            const score = Math.min(100, recentFailures.length * 20);
            const threat = this.createThreatEvent(
                ThreatType.BRUTE_FORCE,
                source,
                { failures: recentFailures.length, ...details },
                score
            );

            if (score >= this.config.autoBlockThreshold) {
                this.blockIP(source, 'Brute force attack detected');
            }

            return threat;
        }

        return null;
    }

    /**
     * Detect DDoS attacks
     */
    private detectDDoS(source: string, details: Record<string, any>): ThreatEvent | null {
        const recentRequests = this.getRecentEvents(source, 'OPERATION');
        const requestRate = recentRequests.length / (this.config.analysisWindow / 1000);

        // Threshold: 1000 requests per second
        if (requestRate > 1000) {
            const score = Math.min(100, (requestRate / 10) * 10);
            const threat = this.createThreatEvent(
                ThreatType.DDoS_ATTACK,
                source,
                { requestRate, ...details },
                score
            );

            if (score >= this.config.autoBlockThreshold) {
                this.blockIP(source, 'DDoS attack detected');
            }

            return threat;
        }

        return null;
    }

    /**
     * Detect anomalous behavior using ML-inspired feature analysis
     */
    private async detectAnomaly(
        source: string,
        eventType: string,
        details: Record<string, any>
    ): Promise<ThreatEvent | null> {
        const profile = this.getBehaviorProfile(source);
        const currentBehavior = this.extractBehaviorMetrics(eventType, details);

        // Feature extraction for ML model
        const features = [
            currentBehavior.requestRate / (profile.avgRequestRate || 1),
            currentBehavior.operationSize / (profile.avgOperationSize || 1),
            this.calculateTimeAnomaly(profile, currentBehavior.timestamp),
            this.calculateVarietyAnomaly(profile, eventType)
        ];

        // ML Scoring (Simple weighted model mimicking a Logistic Regression)
        const weights = [0.4, 0.3, 0.2, 0.1];
        const rawScore = features.reduce((acc, f, i) => acc + (f * weights[i]), 0);
        const threatScore = 100 / (1 + Math.exp(-2 * (rawScore - 2.5))); // Sigmoid normalization

        if (threatScore > this.config.threatScoreThreshold && profile.eventCount > 10) {
            const threat = this.createThreatEvent(
                ThreatType.ANOMALOUS_BEHAVIOR,
                source,
                { threatScore, features, baseline: profile, current: currentBehavior, ...details },
                threatScore
            );

            if (threatScore >= this.config.autoBlockThreshold) {
                this.blockIP(source, `High anomaly threat score: ${threatScore.toFixed(2)}`);
            }

            return threat;
        }

        // Update baseline with exponential moving average
        this.updateBehaviorProfile(source, currentBehavior);

        return null;
    }

    private calculateTimeAnomaly(profile: BehaviorProfile, timestamp: number): number {
        const hour = new Date(timestamp).getHours();
        const frequency = profile.timePattern.get(hour) || 0;
        const total = Array.from(profile.timePattern.values()).reduce((a, b) => a + b, 0) || 1;
        return 1 - (frequency / total);
    }

    private calculateVarietyAnomaly(profile: BehaviorProfile, eventType: string): number {
        const frequency = profile.commonOperations.get(eventType) || 0;
        const total = Array.from(profile.commonOperations.values()).reduce((a, b) => a + b, 0) || 1;
        return 1 - (frequency / total);
    }

    /**
     * Detect malicious payloads
     */
    private detectMaliciousPayload(details: Record<string, any>): ThreatEvent | null {
        const payload = JSON.stringify(details);

        // SQL injection patterns
        const sqlPatterns = [
            /('|(\\')|(;)|(\\;)|(\%27)|(\%3B)|(\%00)|(\%2D)|(\%2D)|(\%5F))/i,
            /(union|select|insert|update|delete|drop|create|alter|exec|execute)/i
        ];

        for (const pattern of sqlPatterns) {
            if (pattern.test(payload)) {
                return this.createThreatEvent(
                    ThreatType.SQL_INJECTION,
                    details.ip || 'unknown',
                    { pattern: pattern.toString(), ...details },
                    90
                );
            }
        }

        // XSS patterns
        const xssPatterns = [
            /<script[^>]*>.*?<\/script>/gi,
            /javascript:/i,
            /on\w+\s*=/i,
            /<iframe[^>]*>/gi
        ];

        for (const pattern of xssPatterns) {
            if (pattern.test(payload)) {
                return this.createThreatEvent(
                    ThreatType.XSS_ATTACK,
                    details.ip || 'unknown',
                    { pattern: pattern.toString(), ...details },
                    85
                );
            }
        }

        // Command injection patterns
        const cmdPatterns = [
            /[;&|`$(){}[\]]/,
            /(rm\s+-rf|del\s+\/|format\s+c:)/i
        ];

        for (const pattern of cmdPatterns) {
            if (pattern.test(payload)) {
                return this.createThreatEvent(
                    ThreatType.MALICIOUS_PAYLOAD,
                    details.ip || 'unknown',
                    { pattern: pattern.toString(), ...details },
                    95
                );
            }
        }

        return null;
    }

    /**
     * Detect data exfiltration attempts
     */
    private detectDataExfiltration(
        source: string,
        details: Record<string, any>
    ): ThreatEvent | null {
        // Check for unusual data access patterns
        const recentAccess = this.getRecentEvents(source, 'OPERATION');
        const uniqueKeys = new Set(recentAccess.map(e => e.details.key));

        // Suspicious: accessing many different keys rapidly
        if (uniqueKeys.size > 1000 && recentAccess.length > 1000) {
            const score = Math.min(100, (uniqueKeys.size / 10) * 10);
            return this.createThreatEvent(
                ThreatType.DATA_EXFILTRATION,
                source,
                { uniqueKeys: uniqueKeys.size, totalAccess: recentAccess.length, ...details },
                score
            );
        }

        return null;
    }

    /**
     * Block IP address
     */
    blockIP(ip: string, reason: string): void {
        this.blockedIPs.add(ip);
        this.auditLogger.logSecurityEvent('IP_BLOCKED', `IP ${ip} blocked: ${reason}`, ip);
    }

    /**
     * Unblock IP address
     */
    unblockIP(ip: string): void {
        this.blockedIPs.delete(ip);
        this.auditLogger.logSecurityEvent('IP_UNBLOCKED', `IP ${ip} unblocked`, ip);
    }

    /**
     * Check if IP is blocked
     */
    isBlocked(ip: string): boolean {
        return this.blockedIPs.has(ip);
    }

    /**
     * Get threat statistics
     */
    getThreatStats(): {
        totalThreats: number;
        blockedIPs: number;
        threatsByType: Record<string, number>;
        topThreatSources: Array<{ source: string; count: number }>;
    } {
        const threatsByType: Record<string, number> = {};
        const sourceCounts: Map<string, number> = new Map();

        for (const events of this.threatHistory.values()) {
            for (const event of events) {
                threatsByType[event.type] = (threatsByType[event.type] || 0) + 1;
                sourceCounts.set(event.source, (sourceCounts.get(event.source) || 0) + 1);
            }
        }

        const topThreatSources = Array.from(sourceCounts.entries())
            .map(([source, count]) => ({ source, count }))
            .sort((a, b) => b.count - a.count)
            .slice(0, 10);

        return {
            totalThreats: Array.from(this.threatHistory.values()).flat().length,
            blockedIPs: this.blockedIPs.size,
            threatsByType,
            topThreatSources
        };
    }

    // Private helper methods

    private createThreatEvent(
        type: ThreatType,
        source: string,
        details: Record<string, any>,
        score: number
    ): ThreatEvent {
        const level = score >= 80 ? ThreatLevel.CRITICAL :
            score >= 60 ? ThreatLevel.HIGH :
                score >= 40 ? ThreatLevel.MEDIUM : ThreatLevel.LOW;

        const event: ThreatEvent = {
            id: `threat_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`,
            timestamp: Date.now(),
            type,
            level,
            source,
            details,
            score
        };

        // Store in history
        if (!this.threatHistory.has(source)) {
            this.threatHistory.set(source, []);
        }
        this.threatHistory.get(source)!.push(event);

        // Log threat
        this.auditLogger.logSecurityEvent(
            `THREAT_${type}`,
            `Threat detected: ${type} from ${source} (score: ${score})`,
            source
        );

        return event;
    }

    private getRecentEvents(source: string, eventType: string): ThreatEvent[] {
        const events = this.threatHistory.get(source) || [];
        const cutoff = Date.now() - this.config.analysisWindow;
        return events.filter(e => e.timestamp > cutoff && e.details.eventType === eventType);
    }

    private getBehaviorProfile(source: string): BehaviorProfile {
        if (!this.behaviorBaseline.has(source)) {
            this.behaviorBaseline.set(source, {
                avgRequestRate: 0,
                avgOperationSize: 0,
                commonOperations: new Map(),
                timePattern: new Map(),
                lastUpdated: Date.now(),
                eventCount: 0
            });
        }
        return this.behaviorBaseline.get(source)!;
    }

    private updateBehaviorProfile(source: string, current: BehaviorMetrics): void {
        const profile = this.getBehaviorProfile(source);
        // Exponential moving average
        const alpha = 0.1;
        profile.avgRequestRate = alpha * current.requestRate + (1 - alpha) * profile.avgRequestRate;
        profile.avgOperationSize = alpha * current.operationSize + (1 - alpha) * profile.avgOperationSize;
        profile.lastUpdated = Date.now();
        profile.eventCount++;

        // Update patterns
        const hour = new Date(current.timestamp).getHours();
        profile.timePattern.set(hour, (profile.timePattern.get(hour) || 0) + 1);
        profile.commonOperations.set(current.operationType, (profile.commonOperations.get(current.operationType) || 0) + 1);
    }

    private extractBehaviorMetrics(eventType: string, details: Record<string, any>): BehaviorMetrics {
        return {
            requestRate: 1,
            operationSize: JSON.stringify(details).length,
            operationType: eventType,
            timestamp: Date.now()
        };
    }

    private calculateDeviation(profile: BehaviorProfile, current: BehaviorMetrics): number {
        const rateDeviation = Math.abs(current.requestRate - profile.avgRequestRate) / (profile.avgRequestRate || 1);
        const sizeDeviation = Math.abs(current.operationSize - profile.avgOperationSize) / (profile.avgOperationSize || 1);
        return (rateDeviation + sizeDeviation) / 2;
    }
}

interface BehaviorProfile {
    avgRequestRate: number;
    avgOperationSize: number;
    commonOperations: Map<string, number>;
    timePattern: Map<number, number>;
    lastUpdated: number;
    eventCount: number;
}

interface BehaviorMetrics {
    requestRate: number;
    operationSize: number;
    operationType: string;
    timestamp: number;
}






















