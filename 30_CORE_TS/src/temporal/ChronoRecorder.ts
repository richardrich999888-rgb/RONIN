/**
 * ChronoLattice - ChronoRecorder
 * Intercepts mutations and builds the execution lattice.
 */

import { ChronoNode, Delta, Inverse, calculateNodeHash } from './Types';
import { RDA } from './RDA';
import { createHash } from 'crypto';

export class ChronoRecorder {
    private head: string | null = null;
    private nodes: Map<string, ChronoNode> = new Map();
    private currentBranch: string = 'main';

    constructor(private state: any) { }

    /**
     * Record a state mutation
     */
    async record(op: Delta['op'], path: string[], newValue: any): Promise<string> {
        // 1. Capture inverse (current value)
        let current = this.state;
        for (const segment of path.slice(0, -1)) {
            current = current[segment];
        }
        const oldValue = current[path[path.length - 1]];

        const delta: Delta = { op, path, value: newValue };
        const inverse: Inverse = { op: 'set', path, value: oldValue };

        // 2. Apply mutation to live state
        RDA.apply(this.state, delta);

        // 3. Create node
        const stateHash = createHash('sha256').update(JSON.stringify(delta)).digest('hex');

        const nodeData: Omit<ChronoNode, 'id'> = {
            parents: this.head ? [this.head] : [],
            delta,
            inverse,
            capsules: [],
            stateHash, // Real hash of the delta
            metadata: {
                timestamp: Date.now(),
                branch: this.currentBranch
            }
        };

        const id = await calculateNodeHash(nodeData);
        const node: ChronoNode = { ...nodeData, id };

        this.nodes.set(id, node);
        this.head = id;

        // console.log(`[ChronoLattice] Recorded node ${id.substring(0, 8)} on branch ${this.currentBranch}`);
        return id;
    }

    getHead(): string | null {
        return this.head;
    }

    getNode(id: string): ChronoNode | undefined {
        return this.nodes.get(id);
    }

    getNodes(): ChronoNode[] {
        return Array.from(this.nodes.values());
    }

    getNodesAfter(timestamp: number): ChronoNode[] {
        return this.getNodes().filter(n => n.metadata.timestamp > timestamp);
    }

    insertNode(node: ChronoNode) {
        this.nodes.set(node.id, node);
    }

    setBranch(name: string) {
        this.currentBranch = name;
    }

    getBranch(): string {
        return this.currentBranch;
    }

    setHead(id: string) {
        this.head = id;
    }

    /**
     * Prune nodes from memory (used after flushing to disk)
     * Keeps the head node to maintain continuity
     */
    prune(all: boolean = false) {
        if (all) {
            this.nodes.clear();
            this.head = null;
        } else {
            // Keep only the head
            const headNode = this.head ? this.nodes.get(this.head) : null;
            this.nodes.clear();
            if (headNode && this.head) {
                this.nodes.set(this.head, headNode);
            }
        }
    }
}
