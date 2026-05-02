/**
 * NOVEL COMPONENT #6: Divergence-Adaptive Sync Protocol
 */

export interface DivergenceConfig {
    fields: { fieldPath: string, weight: number, fieldType?: 'numeric' | 'object' }[];
    totalWeight?: number;
}

export const DEFAULT_DIVERGENCE_CONFIG: DivergenceConfig = {
    fields: []
};

export function computeFieldDivergence(valA: any, valB: any): number {
    if (valA === valB) return 0;

    if (typeof valA === 'number' && typeof valB === 'number') {
        if (valA === 0 && valB === 0) return 0;
        const diff = Math.abs(valA - valB);
        const max = Math.max(Math.abs(valA), Math.abs(valB));
        return max === 0 ? 0 : diff / max; // Relative error
    }

    if (Array.isArray(valA) && Array.isArray(valB)) {
        // Jaccard Distance
        const setA = new Set(valA);
        const setB = new Set(valB);
        let intersection = 0;
        let union = setA.size;

        for (const item of setB) {
            if (setA.has(item)) intersection++;
            else union++;
        }

        if (union === 0) return 0;
        return 1 - (intersection / union);
    }

    // Default: binary change
    return 1;
}

export function computeTotalDivergence(stateA: any, stateB: any, config: DivergenceConfig): number {
    if (stateA === stateB) return 0;

    // Stub: usually recurses or iterates config paths
    return 0;
}

export class DivergenceAdaptiveSyncScheduler {
    constructor(private config: DivergenceConfig) { }
    // ...
}
