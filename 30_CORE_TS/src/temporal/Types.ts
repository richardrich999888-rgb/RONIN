/**
 * ChronoLattice - Core Type Definitions (RFC 0001)
 * treat program execution as a reversible, branchable, and mergeable lattice.
 */

export interface Delta {
    op: 'set' | 'delete' | 'push' | 'pop' | 'custom';
    path: string[];
    value: any;
    metadata?: Record<string, any>;
}

export interface Inverse {
    op: 'set' | 'delete' | 'push' | 'pop' | 'custom';
    path: string[];
    value: any; // The prior value
}

export interface Capsule {
    type: 'time' | 'random' | 'io' | 'network';
    id: string;
    value: any;
    observedAt: number;
}

export interface ChronoNode {
    id: string; // Hash of state + delta + parents
    parents: string[];
    delta: Delta;
    inverse: Inverse;
    capsules: string[];
    stateHash: string;
    head?: string;
    signature?: string; // PQC signature of id
    type?: 'local' | 'link'; // link node refers to external lattice
    metadata: {
        timestamp: number;
        branch: string;
        author?: string;
        source?: string; // service identifier
    };
}

/**
 * Link Node represents an external causal dependency (RFC 0002 Section 6)
 */
export interface LinkNode extends Omit<ChronoNode, 'delta' | 'inverse'> {
    externalId: string;
    externalSource: string;
    externalSignature: string;
}

/**
 * Signed Checkpoint for fast seek (RFC 0002 Section 12)
 */
export interface SignedCheckpoint {
    nodeId: string;
    merkleRoot: string;
    signature: string;
    timestamp: number;
}

/**
 * Portable Signed Execution Transcript (RFC 0002 Section 11)
 */
export interface SignedTranscript {
    id: string;
    root: string;
    head: string;
    nodes: ChronoNode[];
    checkpoints: SignedCheckpoint[];
    merkleRoot: string;
    signatures: string[]; // Federated signatures
    metadata: Record<string, any>;
}

export interface LatticeMetadata {
    currentHead: string;
    branches: Map<string, string>; // Name -> NodeId
    checkpoints: string[]; // List of NodeIds that are checkpoints
}

/**
 * Utility to calculate deterministic Merkle hash for a node
 */
export async function calculateNodeHash(node: Omit<ChronoNode, 'id'>): Promise<string> {
    const data = JSON.stringify({
        parents: node.parents.sort(),
        delta: node.delta,
        inverse: node.inverse,
        capsules: node.capsules.sort(),
        stateHash: node.stateHash,
        metadata: node.metadata
    });

    const msgUint8 = new TextEncoder().encode(data);
    const hashBuffer = await crypto.subtle.digest('SHA-256', msgUint8);
    const hashArray = Array.from(new Uint8Array(hashBuffer));
    return hashArray.map(b => b.toString(16).padStart(2, '0')).join('');
}
