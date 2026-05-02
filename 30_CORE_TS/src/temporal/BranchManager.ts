/**
 * ChronoLattice - Branch & Merge Manager
 * implements commutator-based conflict resolution.
 */

import { ChronoNode, Delta } from './Types';
import { RDA } from './RDA';

export class BranchManager {
    /**
     * Check if two branches are mergeable without conflicts
     */
    static checkCommutativity(b1Deltas: Delta[], b2Deltas: Delta[]): boolean {
        console.log(`[BranchManager] Checking commutativity for ${b1Deltas.length} vs ${b2Deltas.length} deltas`);

        for (const d1 of b1Deltas) {
            for (const d2 of b2Deltas) {
                if (!RDA.doCommute(d1, d2)) {
                    console.warn(`[BranchManager] Collision detected at path ${d1.path.join('.')}`);
                    return false;
                }
            }
        }

        return true;
    }

    /**
     * Perform a merge of branch B into A
     */
    static merge(headA: string, headB: string, policy: 'LWW' | 'CRDT' = 'LWW'): string {
        console.log(`[BranchManager] Merging ${headB.substring(0, 8)} into ${headA.substring(0, 8)} using ${policy}`);
        // Combine DAG heads
        return headA; // Resulting merge head
    }
}
