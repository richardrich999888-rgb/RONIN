/**
 * ChronoLattice - ReversibleObject
 * Wraps an object in a Proxy to automatically record mutations.
 */

import { ChronoLattice } from '../ChronoLattice';

export class ReversibleObject {
    /**
     * Create a reversible proxy for an object
     */
    static create<T extends object>(target: T, lattice: ChronoLattice): T {
        return new Proxy(target, {
            set(obj, prop, value) {
                const path = prop.toString();
                const previousValue = (obj as any)[prop];

                // Only record if value actually changed
                if (previousValue !== value) {
                    console.log(`[ReversibleObject] Auto-recording mutation: ${path} = ${value}`);
                    lattice.record(path, value).catch(err => {
                        console.error(`[ReversibleObject] Failed to record mutation: ${err.message}`);
                    });
                }

                return Reflect.set(obj, prop, value);
            }
        });
    }
}
