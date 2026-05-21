/**
 * KAIRON - Causal Logic
 * Utilities for causal clock management and CRDT operations
 */

import { HLC, compareHLC, mergeHLC } from '../types';

export const CausalLogic = {
    /**
     * Compare two Hybrid Logical Clocks
     * Returns > 0 if a is after b, < 0 if a is before b, 0 if equal
     */
    compareClocks(a: HLC, b: HLC): number {
        return compareHLC(a, b);
    },

    /**
     * Merge two Hybrid Logical Clocks
     * Used for causal tracking during synchronization
     */
    mergeClocks(local: HLC, remote: HLC): HLC {
        // Note: In a cloud context, we use a system time provider
        // but since we're in a static utility, we assume systemic convergence
        return mergeHLC(local, remote, local.nodeId);
    }
};
