/**
 * ChronoLattice - TranscriptManager
 * Exporting/importing signed execution transcripts (RFC 0002 Section 11).
 */

import { ChronoNode, SignedTranscript, calculateNodeHash } from '../Types';
import { ChronoRecorder } from '../ChronoRecorder';
import { TemporalCrypto } from '../crypto/TemporalCrypto';

export class TranscriptManager {
    constructor(
        private recorder: ChronoRecorder,
        private crypto: TemporalCrypto
    ) { }

    /**
     * Export a range of nodes as a signed transcript
     */
    async exportTranscript(fromNode: string, toNode: string): Promise<SignedTranscript> {
        console.log(`[Transcript] Exporting history from ${fromNode.substring(0, 8)} to ${toNode.substring(0, 8)}`);

        const nodes: ChronoNode[] = [];
        let cursor: string | null = toNode;

        while (cursor && cursor !== fromNode) {
            const node = this.recorder.getNode(cursor);
            if (!node) break;
            nodes.push(node);
            cursor = node.parents.length > 0 ? node.parents[0] : null;
        }

        // Add the root node too
        const rootNode = this.recorder.getNode(fromNode);
        if (rootNode) nodes.push(rootNode);

        const merkleRoot = await this.calculateMerkleRoot(nodes);
        const signature = await this.crypto.sign(merkleRoot);

        return {
            id: `transcript-${Date.now()}`,
            root: fromNode,
            head: toNode,
            nodes: nodes.reverse(), // Topographical order
            checkpoints: [],
            merkleRoot,
            signatures: [signature],
            metadata: { exportedAt: Date.now() }
        };
    }

    /**
     * Verify an imported transcript
     */
    async verifyTranscript(transcript: SignedTranscript, publicKey: Uint8Array): Promise<boolean> {
        console.log(`[Transcript] Verifying transcript ${transcript.id}`);

        // 1. Verify signatures
        const sigValid = this.crypto.verify(transcript.merkleRoot, transcript.signatures[0], publicKey);
        if (!sigValid) return false;

        // 2. Recalculate Merkle root
        const actualRoot = await this.calculateMerkleRoot(transcript.nodes);
        return actualRoot === transcript.merkleRoot;
    }

    private async calculateMerkleRoot(nodes: ChronoNode[]): Promise<string> {
        // Simplistic Merkle root: hash of all node IDs concatenated
        const combinedIds = nodes.map(n => n.id).join('|');
        const buffer = new TextEncoder().encode(combinedIds);
        const hash = await crypto.subtle.digest('SHA-256', buffer);
        return Array.from(new Uint8Array(hash))
            .map(b => b.toString(16).padStart(2, '0'))
            .join('');
    }
}
