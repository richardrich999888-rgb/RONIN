/**
 * NOVEL COMPONENT #3: Staleness-Bounded Gradient CRDT
 */
import { HLC, HLCTimestamp } from '../core/types';

export interface GradientTensor {
    values: Float32Array;
    shape: number[];
    layerName: string;
}

export interface GradientContribution {
    contributionId: string;
    contributorId: string;
    modelVersion: number;
    computedAt: HLCTimestamp;
    sampleCount: number;
    gradients: GradientTensor[];
    maxStaleness: number;
}

export interface AggregatedGradientState {
    currentModelVersion: number;
    contributions: Map<string, GradientContribution>; // Keyed by contributionId
    contributionCount: number;
    lastUpdatedAt: HLCTimestamp;
}

export function createAggregatedGradient(
    version: number,
    ts: HLCTimestamp
): AggregatedGradientState {
    return {
        currentModelVersion: version,
        contributions: new Map(),
        contributionCount: 0,
        lastUpdatedAt: ts
    };
}

export function computeStaleness(
    contribution: GradientContribution,
    currentModelVersion: number
): number {
    return Math.max(0, currentModelVersion - contribution.modelVersion);
}

export interface AddResult {
    accepted: boolean;
    reason?: string;
    state: AggregatedGradientState;
}

export function addGradientContribution(
    state: AggregatedGradientState,
    contribution: GradientContribution
): AddResult {
    const staleness = computeStaleness(contribution, state.currentModelVersion);

    if (staleness > contribution.maxStaleness) {
        return {
            accepted: false,
            reason: `Staleness ${staleness} exceeds limit ${contribution.maxStaleness}`,
            state
        };
    }

    const newContributions = new Map(state.contributions);
    newContributions.set(contribution.contributionId, contribution);

    return {
        accepted: true,
        state: {
            ...state,
            contributions: newContributions,
            contributionCount: newContributions.size
        }
    };
}

export function mergeAggregatedGradients(
    local: AggregatedGradientState,
    remote: AggregatedGradientState
): AggregatedGradientState {
    // Simple set union of contributions
    // In real impl, we would handle model version updates
    const mergedContribs = new Map(local.contributions);
    for (const [id, c] of remote.contributions) {
        mergedContribs.set(id, c);
    }

    return {
        ...local,
        contributions: mergedContribs,
        contributionCount: mergedContribs.size
    };
}

export function getAveragedGradients(state: AggregatedGradientState): GradientTensor[] {
    // Stub for computing staleness-weighted average
    // weight = 1 / (1 + staleness)
    return [];
}
