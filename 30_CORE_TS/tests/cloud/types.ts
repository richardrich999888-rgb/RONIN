/**
 * Types for KAIRON Cloud Testing
 */

export enum TestScenario {
    LLM_CACHE_SYNC = 'LLM_CACHE_SYNC',
    BYZANTINE_SWARM = 'BYZANTINE_SWARM',
    FEDERATED_GRADIENT = 'FEDERATED_GRADIENT',
    AGI_DEBATE = 'AGI_DEBATE'
}

export interface TestConfig {
    scenario: TestScenario;
    numNodes: number;
    regions?: string[];
    durationSeconds: number;
    byzantinePercent?: number;
    cleanup?: boolean;
}

export interface TestMetrics {
    mergeLatencyP50: number;
    mergeLatencyP99: number;
    convergenceTimeMs: number;
    bandwidthUsedMb: number;
    cacheHitRate?: number;
    byzantineDetectionRate?: number;
    rejectedUpdatePercent?: number;
    roleConflictRate?: number;
    stalenessRejectionRate?: number;
    authViolationRate?: number;
}

export interface TestResults {
    scenario: TestScenario;
    config: TestConfig;
    metrics: TestMetrics;
    durationMs: number;
    passed: boolean;
    timestamp: string;
}
