/**
 * ChronoLattice - Reversible Delta Algebra (RDA) Implementation
 * Handles the logic of applying and inverting mutations.
 */

import { Delta, Inverse } from './Types';

export class RDA {
    /**
     * Apply a delta to a state object (mutates in place or returns clone based on need)
     * For ChronoLattice, we often mutate the live program state.
     */
    static apply(state: any, delta: Delta): void {
        let current = state;
        for (let i = 0; i < delta.path.length - 1; i++) {
            current = current[delta.path[i]];
        }

        const lastKey = delta.path[delta.path.length - 1];

        switch (delta.op) {
            case 'set':
                current[lastKey] = delta.value;
                break;
            case 'delete':
                delete current[lastKey];
                break;
            case 'push':
                if (Array.isArray(current[lastKey])) {
                    current[lastKey].push(delta.value);
                }
                break;
            case 'pop':
                if (Array.isArray(current[lastKey])) {
                    current[lastKey].pop();
                }
                break;
        }
    }

    /**
     * Apply an inverse to restore prior state
     */
    static invert(state: any, inverse: Inverse): void {
        // Inverting is essentially applying the "before" value back
        this.apply(state, {
            op: inverse.op,
            path: inverse.path,
            value: inverse.value
        });
    }

    /**
     * Compute commutator [Δ1, Δ2] = Δ1 ∘ Δ2 ∘ Δ1⁻¹ ∘ Δ2⁻¹
     * Returns true if they commute (commutator = I)
     */
    static doCommute(d1: Delta, d2: Delta): boolean {
        // Simplistic commutativity check: different paths usually commute
        // In real RDA, we'd check if paths overlap or if operations are independent
        const p1 = d1.path.join('.');
        const p2 = d2.path.join('.');
        return p1 !== p2;
    }
}
