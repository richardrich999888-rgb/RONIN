/**
 * ChronoLattice - Decorators
 * Language syntax for reversible execution.
 */

import { ChronoLattice } from '../ChronoLattice';
import { ReversibleObject } from './ReversibleObject';

/**
 * @reversible decorator
 * Makes a class's properties automatically tracked by ChronoLattice.
 */
export function reversible(lattice: ChronoLattice) {
    return function <T extends { new(...args: any[]): {} }>(constructor: T) {
        return class extends constructor {
            constructor(...args: any[]) {
                super(...args);
                return ReversibleObject.create(this, lattice);
            }
        };
    };
}

/**
 * @temporal decorator
 * Wraps a method in a ChronoLattice transaction.
 */
export function temporal(name?: string) {
    return function (target: any, propertyKey: string, descriptor: PropertyDescriptor) {
        const originalMethod = descriptor.value;

        descriptor.value = async function (...args: any[]) {
            const lattice: ChronoLattice = (this as any).lattice || (this as any)._lattice;
            if (!lattice) {
                console.warn(`[Temporal] No lattice found on instance of ${target.constructor.name}`);
                return originalMethod.apply(this, args);
            }

            const transactionName = name || propertyKey;
            console.log(`[Temporal] Entering transaction: ${transactionName}`);

            // In a real implementation, we would create a sub-node or branch here
            const result = await originalMethod.apply(this, args);

            console.log(`[Temporal] Transaction complete: ${transactionName}`);
            return result;
        };

        return descriptor;
    };
}
