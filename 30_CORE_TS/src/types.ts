/**
 * KAIRON - Core Type System
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 * Invented by Katta Naga Sri Ganesh.
 * 
 * This module defines the Causal Computation Algebra (CCA) foundations:
 * - Hybrid Logical Clocks for causal ordering
 * - Algebraic value types (Scalar, Tensor, List, Map, Document, Function)
 * - Expression types for computation
 * - Capability-based security
 */

// ═══════════════════════════════════════════════════════════════════════════════
// HYBRID LOGICAL CLOCK - The heart of causal ordering
// ═══════════════════════════════════════════════════════════════════════════════

export interface HLC {
    wallTime: number;  // Physical time (ms since epoch)
    logical: number;   // Logical counter for same-time events
    nodeId: string;    // Node identifier for tie-breaking
}

export function compareHLC(a: HLC, b: HLC): number {
    if (a.wallTime !== b.wallTime) return a.wallTime < b.wallTime ? -1 : 1;
    if (a.logical !== b.logical) return a.logical < b.logical ? -1 : 1;
    return a.nodeId.localeCompare(b.nodeId);
}

// ═══════════════════════════════════════════════════════════════════════════════
// TIME PROVIDER - For Determinism & Certification
// ═══════════════════════════════════════════════════════════════════════════════

export interface TimeProvider {
    now(): number;
}

export class SystemTimeProvider implements TimeProvider {
    now(): number { return Date.now(); }
}

const defaultTimeProvider = new SystemTimeProvider();

export function createHLC(nodeId: string, lastHLC?: HLC, timeProvider: TimeProvider = defaultTimeProvider): HLC {
    const now = timeProvider.now();
    if (!lastHLC) return { wallTime: now, logical: 0, nodeId };
    if (now > lastHLC.wallTime) return { wallTime: now, logical: 0, nodeId };
    return { wallTime: lastHLC.wallTime, logical: lastHLC.logical + 1, nodeId };
}

export function mergeHLC(local: HLC, remote: HLC, nodeId: string, timeProvider: TimeProvider = defaultTimeProvider): HLC {
    const now = timeProvider.now();
    const maxWall = Math.max(now, local.wallTime, remote.wallTime);
    let logical = 0;

    // If maxWall equals both local and remote, increment from max of both
    if (maxWall === local.wallTime && maxWall === remote.wallTime) {
        logical = Math.max(local.logical, remote.logical) + 1;
    }
    // If maxWall equals local (but not remote), increment from local
    else if (maxWall === local.wallTime) {
        logical = local.logical + 1;
    }
    // If maxWall equals remote (but not local), increment from remote
    else if (maxWall === remote.wallTime) {
        logical = remote.logical + 1;
    }
    // If maxWall > both (i.e., now > both), reset to 0 (current time)
    else {
        logical = 0;
    }

    return { wallTime: maxWall, logical, nodeId };
}

// ═══════════════════════════════════════════════════════════════════════════════
// ALGEBRAIC VALUE TYPES
// ═══════════════════════════════════════════════════════════════════════════════

export type Value =
    | ScalarValue | TensorValue | ListValue | MapValue
    | DocumentValue | FunctionValue | CapabilityValue | CausalRefValue | NullValue;

export interface ScalarValue { type: 'scalar'; value: number | string | boolean | null; }
export interface TensorValue { type: 'tensor'; shape: number[]; data: Float64Array | number[]; dtype: 'f64' | 'f32' | 'i64' | 'i32'; }
export interface ListValue { type: 'list'; elements: Value[]; }
export interface MapValue { type: 'map'; entries: Map<string, Value>; }
export interface DocumentValue { type: 'document'; schema: string; fields: Map<string, Value>; version: HLC; }
export interface FunctionValue { type: 'function'; params: string[]; body: Expression; env: Map<string, Value>; }
export interface CapabilityValue { type: 'capability'; cap: Capability; }
export interface CausalRefValue { type: 'causal_ref'; ref: CausalRef; }
export interface NullValue { type: 'null'; }

// ═══════════════════════════════════════════════════════════════════════════════
// EXPRESSION TYPES - Algebraic computation
// ═══════════════════════════════════════════════════════════════════════════════

export type Expression =
    | LiteralExpr | VariableExpr | LetExpr | IfExpr | LambdaExpr | ApplyExpr
    | BinaryOpExpr | UnaryOpExpr | FieldAccessExpr | IndexExpr
    | ComposeExpr | ParallelExpr | MergeExpr | QueryExpr | DifferentiateExpr | IntegrateExpr;

export interface LiteralExpr { kind: 'literal'; value: Value; }
export interface VariableExpr { kind: 'variable'; name: string; }
export interface LetExpr { kind: 'let'; name: string; value: Expression; body: Expression; }
export interface IfExpr { kind: 'if'; condition: Expression; then: Expression; else: Expression; }
export interface LambdaExpr { kind: 'lambda'; params: string[]; body: Expression; }
export interface ApplyExpr { kind: 'apply'; func: Expression; args: Expression[]; }
export interface BinaryOpExpr { kind: 'binary_op'; op: BinaryOp; left: Expression; right: Expression; }
export interface UnaryOpExpr { kind: 'unary_op'; op: UnaryOp; operand: Expression; }
export interface FieldAccessExpr { kind: 'field_access'; object: Expression; field: string; }
export interface IndexExpr { kind: 'index'; object: Expression; index: Expression; }
export interface ComposeExpr { kind: 'compose'; left: Expression; right: Expression; }
export interface ParallelExpr { kind: 'parallel'; branches: Expression[]; }
export interface MergeExpr { kind: 'merge'; left: Expression; right: Expression; strategy?: MergeStrategy; }
export interface QueryExpr { kind: 'query'; source: Expression; operations: QueryOp[]; }

export interface DifferentiateExpr { kind: 'differentiate'; expr: Expression; variable: string; }

export interface IntegrateExpr { kind: 'integrate'; expr: Expression; variable: string; }

export type BinaryOp = '+' | '-' | '*' | '/' | '%' | '**' | '==' | '!=' | '<' | '<=' | '>' | '>=' | '&&' | '||' | '++';
export type UnaryOp = '-' | '!' | 'typeof' | 'len';
export type MergeStrategy = 'last_write_wins' | 'first_write_wins' | 'union' | 'intersection' | 'add' | 'max' | 'min' | 'custom';
export type QueryOp = { kind: 'filter'; predicate: Expression } | { kind: 'map'; transform: Expression }
    | { kind: 'reduce'; init: Expression; reducer: Expression } | { kind: 'sort'; key: Expression; desc?: boolean }
    | { kind: 'take'; count: number } | { kind: 'skip'; count: number };

// ═══════════════════════════════════════════════════════════════════════════════
// CAPABILITY SYSTEM - Security
// ═══════════════════════════════════════════════════════════════════════════════

export interface Capability {
    id: string;
    holder: string;
    permissions: Permission[];
    scope: string[];
    expiresAt: number;
    parent?: string;
    signature: string;
    delegationDepth?: number; // Cached depth from root (immutable at issuance)
    parentHash?: string; // Hash of parent capability for integrity verification
}

export type Permission = 'read' | 'write' | 'execute' | 'delegate' | 'admin';

export interface CausalRef {
    hash: string;
    clock: HLC;
    deps: string[];
}

export interface CausalContext {
    identity: Identity;
    clock: HLC;
    dependencies: Set<string>;
    capabilities: Capability[];
    env: Map<string, Value>;
    nodeId: string;
    history?: HistoryProvider;
}

export interface HistoryProvider {
    getPreviousValue(key: string, before: HLC): Promise<{ value: Value, clock: HLC } | undefined>;
    getValueAt(key: string, at: HLC): Promise<{ value: Value, clock: HLC } | undefined>;
    getHistorySince(key: string, since: HLC): Promise<Array<{ clock: HLC, value: Value }>>;
}

export interface Identity {
    id: string;
    publicKey: string;
    name?: string;
    claims: Map<string, string>;
}

// ═══════════════════════════════════════════════════════════════════════════════
// VALUE & EXPRESSION CONSTRUCTORS
// ═══════════════════════════════════════════════════════════════════════════════

export type State = Record<string, Value>;

export interface CausalOperation {
    id: string;
    type: 'set' | 'delete' | 'merge' | 'compute';
    key: string;
    payload: Value;
    clock: HLC;
    identity: string;
    deps: string[];
    hash: string;
}

export const V = {
    scalar: (value: number | string | boolean | null): ScalarValue => ({ type: 'scalar', value }),
    tensor: (shape: number[], data: number[], dtype: 'f64' = 'f64'): TensorValue => ({ type: 'tensor', shape, data: new Float64Array(data), dtype }),
    list: (elements: Value[]): ListValue => ({ type: 'list', elements }),
    map: (entries: Record<string, Value>): MapValue => ({ type: 'map', entries: new Map(Object.entries(entries)) }),
    func: (params: string[], body: Expression, env?: Map<string, Value>): FunctionValue => ({ type: 'function', params, body, env: env ?? new Map() }),
    null: (): NullValue => ({ type: 'null' })
};

export const E = {
    lit: (value: Value): LiteralExpr => ({ kind: 'literal', value }),
    var: (name: string): VariableExpr => ({ kind: 'variable', name }),
    let: (name: string, value: Expression, body: Expression): LetExpr => ({ kind: 'let', name, value, body }),
    if: (condition: Expression, then: Expression, else_: Expression): IfExpr => ({ kind: 'if', condition, then, else: else_ }),
    lambda: (params: string[], body: Expression): LambdaExpr => ({ kind: 'lambda', params, body }),
    apply: (func: Expression, ...args: Expression[]): ApplyExpr => ({ kind: 'apply', func, args }),
    binop: (op: BinaryOp, left: Expression, right: Expression): BinaryOpExpr => ({ kind: 'binary_op', op, left, right }),
    merge: (left: Expression, right: Expression, strategy?: MergeStrategy): MergeExpr => ({ kind: 'merge', left, right, strategy })
};

// ═══════════════════════════════════════════════════════════════════════════════
// UTILITY FUNCTIONS
// ═══════════════════════════════════════════════════════════════════════════════

export function isTruthy(v: Value): boolean {
    switch (v.type) {
        case 'null': return false;
        case 'scalar': return v.value !== 0 && v.value !== '' && v.value !== false;
        case 'list': return v.elements.length > 0;
        case 'map': return v.entries.size > 0;
        default: return true;
    }
}

export function valueEquals(a: Value, b: Value): boolean {
    if (a.type !== b.type) return false;
    switch (a.type) {
        case 'null': return true;
        case 'scalar': return a.value === (b as ScalarValue).value;
        case 'list': {
            const bList = b as ListValue;
            return a.elements.length === bList.elements.length && a.elements.every((el, i) => valueEquals(el, bList.elements[i]));
        }
        case 'map': {
            const bMap = b as MapValue;
            if (a.entries.size !== bMap.entries.size) return false;
            for (const [k, v] of a.entries) {
                const bv = bMap.entries.get(k);
                if (!bv || !valueEquals(v, bv)) return false;
            }
            return true;
        }
        default: return false;
    }
}

export async function hashValue(v: Value): Promise<string> {
    const json = JSON.stringify(v, (_, val) => {
        if (val instanceof Map) return { __map__: Array.from(val.entries()) };
        if (val instanceof Float64Array) return { __f64array__: Array.from(val) };
        return val;
    });
    const data = new TextEncoder().encode(json);
    const hashBuffer = await crypto.subtle.digest('SHA-256', data);
    return Array.from(new Uint8Array(hashBuffer)).map(b => b.toString(16).padStart(2, '0')).join('');
}

export function createContext(nodeId: string, identity: Identity): CausalContext {
    return { identity, clock: createHLC(nodeId), dependencies: new Set(), capabilities: [], env: new Map(), nodeId };
}
