/**
 * ChronoLattice - ChronoReplayer
 * Navigates the lattice and reconstructs arbitrary states.
 */

import { ChronoNode } from './Types';
import { RDA } from './RDA';
import { ChronoRecorder } from './ChronoRecorder';

export class ChronoReplayer {
    constructor(private recorder: ChronoRecorder, private state: any) { }

    async seek(targetId: string): Promise<void> {
        const currentId = this.recorder.getHead();
        if (!currentId) return;
        if (currentId === targetId) return;

        console.log(`[ChronoLattice] Seeking from ${currentId.substring(0, 8)} to ${targetId.substring(0, 8)}`);

        // 1. Find LCA (Lowest Common Ancestor) and paths
        const currentPath: string[] = [];
        let curr: string | null = currentId;
        while (curr) {
            currentPath.push(curr);
            const node = this.recorder.getNode(curr);
            curr = node && node.parents.length > 0 ? node.parents[0] : null;
        }

        const targetPath: string[] = [];
        let targ: string | null = targetId;
        while (targ) {
            targetPath.push(targ);
            const node = this.recorder.getNode(targ);
            targ = node && node.parents.length > 0 ? node.parents[0] : null;
        }

        // Find LCA
        let lca: string | null = null;
        const targetPathSet = new Set(targetPath);
        for (const id of currentPath) {
            if (targetPathSet.has(id)) {
                lca = id;
                break;
            }
        }

        // 2. Rewind from current to LCA
        for (const id of currentPath) {
            if (id === lca) break;
            const node = this.recorder.getNode(id);
            if (node) {
                RDA.invert(this.state, node.inverse);
            }
        }

        // 3. Forward from LCA to target
        const forwardPath = [];
        for (const id of targetPath) {
            if (id === lca) break;
            forwardPath.push(id);
        }
        for (const id of forwardPath.reverse()) {
            const node = this.recorder.getNode(id);
            if (node) {
                RDA.apply(this.state, node.delta);
            }
        }

        this.recorder.setHead(targetId);
        console.log(`[ChronoLattice] State restored to ${targetId.substring(0, 8)}`);
    }

    /**
     * Branch-off from current head
     */
    branch(name: string): string {
        console.log(`[ChronoLattice] Creating branch: ${name}`);
        this.recorder.setBranch(name);
        return name;
    }
}
