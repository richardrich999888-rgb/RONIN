/**
 * KAIRON - State Transition Contracts
 * Explicit pre/post conditions and invariants for merge operations
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 */

import { Value, HLC, CausalOperation, MergeStrategy } from '../types';

/**
 * Contract Violation - thrown when a transition fails validation
 */
export class ContractViolationError extends Error {
    constructor(
        public readonly phase: 'precondition' | 'postcondition' | 'invariant',
        public readonly contractName: string,
        public readonly details: string
    ) {
        super(`[${phase.toUpperCase()}] ${contractName}: ${details}`);
        this.name = 'ContractViolationError';
    }
}

/**
 * Precondition - must be true before a merge
 */
export interface Precondition {
    name: string;
    check: (state: Map<string, Value>, operation: CausalOperation) => boolean;
    message: string;
}

/**
 * Postcondition - must be true after a merge
 */
export interface Postcondition {
    name: string;
    check: (oldState: Map<string, Value>, newState: Map<string, Value>, operation: CausalOperation) => boolean;
    message: string;
}

/**
 * Invariant - must always be true
 */
export interface Invariant {
    name: string;
    check: (state: Map<string, Value>) => boolean;
    message: string;
}

/**
 * Transition Contract Definition
 */
export interface TransitionContract {
    name: string;
    strategy: MergeStrategy;
    preconditions: Precondition[];
    postconditions: Postcondition[];
    invariants: Invariant[];
}

/**
 * Transition Contract Enforcer
 * 
 * Enforces formal contracts during state transitions:
 * - Preconditions: Checked before merge
 * - Postconditions: Checked after merge
 * - Invariants: Checked before and after
 */
export class TransitionContractEnforcer {
    private contracts: Map<MergeStrategy, TransitionContract> = new Map();
    private globalInvariants: Invariant[] = [];

    constructor() {
        this.registerBuiltinContracts();
    }

    /**
     * Register a custom contract
     */
    registerContract(contract: TransitionContract): void {
        this.contracts.set(contract.strategy, contract);
    }

    /**
     * Add a global invariant (applies to all strategies)
     */
    addGlobalInvariant(invariant: Invariant): void {
        this.globalInvariants.push(invariant);
    }

    /**
     * Validate a transition
     */
    validate(
        oldState: Map<string, Value>,
        newState: Map<string, Value>,
        operation: CausalOperation,
        strategy: MergeStrategy
    ): void {
        const contract = this.contracts.get(strategy);

        // Check global invariants on old state
        for (const inv of this.globalInvariants) {
            if (!inv.check(oldState)) {
                throw new ContractViolationError('invariant', inv.name, inv.message);
            }
        }

        if (contract) {
            // Check preconditions
            for (const pre of contract.preconditions) {
                if (!pre.check(oldState, operation)) {
                    throw new ContractViolationError('precondition', pre.name, pre.message);
                }
            }

            // Check postconditions
            for (const post of contract.postconditions) {
                if (!post.check(oldState, newState, operation)) {
                    throw new ContractViolationError('postcondition', post.name, post.message);
                }
            }

            // Check contract-specific invariants
            for (const inv of contract.invariants) {
                if (!inv.check(newState)) {
                    throw new ContractViolationError('invariant', inv.name, inv.message);
                }
            }
        }

        // Check global invariants on new state
        for (const inv of this.globalInvariants) {
            if (!inv.check(newState)) {
                throw new ContractViolationError('invariant', inv.name, inv.message);
            }
        }
    }

    /**
     * Get all registered contracts
     */
    getContracts(): TransitionContract[] {
        return Array.from(this.contracts.values());
    }

    /**
     * Register built-in contracts for standard strategies
     */
    private registerBuiltinContracts(): void {
        // Last-Write-Wins Contract
        this.contracts.set('last_write_wins', {
            name: 'LWW Contract',
            strategy: 'last_write_wins',
            preconditions: [
                {
                    name: 'clock_monotonicity',
                    check: (_, op) => op.clock.wallTime > 0,
                    message: 'Clock must be positive'
                }
            ],
            postconditions: [
                {
                    name: 'value_updated',
                    check: (_, newState, op) => newState.has(op.key),
                    message: 'Key must exist in new state after set'
                }
            ],
            invariants: []
        });

        // Counter Merge Contract
        this.contracts.set('add', {
            name: 'Counter Contract',
            strategy: 'add',
            preconditions: [
                {
                    name: 'numeric_payload',
                    check: (_, op) => op.payload.type === 'scalar' && typeof op.payload.value === 'number',
                    message: 'Counter operations require numeric payloads'
                }
            ],
            postconditions: [
                {
                    name: 'counter_monotonicity',
                    check: (oldState, newState, op) => {
                        const oldVal = oldState.get(op.key);
                        const newVal = newState.get(op.key);
                        if (!oldVal || !newVal) return true;
                        if (oldVal.type !== 'scalar' || newVal.type !== 'scalar') return true;
                        return (newVal.value as number) >= (oldVal.value as number);
                    },
                    message: 'Counter value must not decrease'
                }
            ],
            invariants: []
        });

        // Max Merge Contract
        this.contracts.set('max', {
            name: 'Max Contract',
            strategy: 'max',
            preconditions: [
                {
                    name: 'comparable_payload',
                    check: (_, op) => op.payload.type === 'scalar',
                    message: 'Max operations require comparable scalar values'
                }
            ],
            postconditions: [
                {
                    name: 'max_correctness',
                    check: (oldState, newState, op) => {
                        const oldVal = oldState.get(op.key);
                        const newVal = newState.get(op.key);
                        if (!oldVal || !newVal) return true;
                        if (oldVal.type !== 'scalar' || newVal.type !== 'scalar') return true;
                        return (newVal.value as number) >= (oldVal.value as number);
                    },
                    message: 'Max merge must preserve maximum value'
                }
            ],
            invariants: []
        });

        // Union Merge Contract
        this.contracts.set('union', {
            name: 'Union Contract',
            strategy: 'union',
            preconditions: [
                {
                    name: 'collection_payload',
                    check: (_, op) => op.payload.type === 'list' || op.payload.type === 'map',
                    message: 'Union operations require collection payloads'
                }
            ],
            postconditions: [
                {
                    name: 'union_superset',
                    check: (oldState, newState, op) => {
                        const newVal = newState.get(op.key);
                        if (!newVal || newVal.type !== 'list') return true;
                        // New state should contain at least as many elements
                        const oldVal = oldState.get(op.key);
                        if (!oldVal || oldVal.type !== 'list') return true;
                        return newVal.elements.length >= oldVal.elements.length;
                    },
                    message: 'Union must not remove elements'
                }
            ],
            invariants: []
        });
    }
}
