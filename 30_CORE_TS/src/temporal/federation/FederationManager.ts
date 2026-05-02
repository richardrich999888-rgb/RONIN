/**
 * ChronoLattice - FederationManager
 * Coordination of federated lattices and cross-process causality (RFC 0002).
 */

import { ChronoNode, LinkNode, calculateNodeHash } from '../Types';
import { ChronoRecorder } from '../ChronoRecorder';
import { TemporalCrypto } from '../crypto/TemporalCrypto';

export class FederationManager {
    private externalPublicKeys: Map<string, Uint8Array> = new Map();

    constructor(
        private recorder: ChronoRecorder,
        private crypto: TemporalCrypto,
        private serviceId: string
    ) { }

    /**
     * Temporal Handshake (RFC 0002 Section 7)
     * Register an external service's public key
     */
    registerExternalService(id: string, publicKey: Uint8Array) {
        this.externalPublicKeys.set(id, publicKey);
        console.log(`[Federation] Registered external service: ${id}`);
    }

    /**
     * Link an external node into the local lattice (RFC 0002 Section 6)
     */
    async linkExternal(externalSource: string, externalId: string, signature: string): Promise<string> {
        // 1. Verify signature if we have the PK
        const pk = this.externalPublicKeys.get(externalSource);
        if (pk) {
            const valid = this.crypto.verify(externalId, signature, pk);
            if (!valid) throw new Error(`Invalid signature from ${externalSource} for node ${externalId}`);
        } else {
            console.warn(`[Federation] Linking unverified node from ${externalSource} (PK missing)`);
        }

        // 2. Create a Link Node
        const linkNodeData: Omit<LinkNode, 'id'> = {
            parents: this.recorder.getHead() ? [this.recorder.getHead()!] : [],
            capsules: [],
            stateHash: 'link-node-hash',
            type: 'link',
            externalId,
            externalSource,
            externalSignature: signature,
            metadata: {
                timestamp: Date.now(),
                branch: 'main',
                source: this.serviceId
            }
        };

        // We use a simplified hash for link nodes for now
        const id = `link:${externalSource}:${externalId.substring(0, 8)}`;
        const node: ChronoNode = { ...linkNodeData, id } as any;

        // 3. Insert into recorder
        this.recorder.insertNode(node);
        this.recorder.setHead(id);

        console.log(`[Federation] Linked external node ${externalId.substring(0, 8)} from ${externalSource}`);
        return id;
    }

    /**
     * Export a local node for external consumption (signing it)
     */
    async exportNode(nodeId: string): Promise<{ id: string; signature: string }> {
        const node = this.recorder.getNode(nodeId);
        if (!node) throw new Error(`Node ${nodeId} not found`);

        const signature = await this.crypto.sign(node.id);
        return { id: node.id, signature };
    }
}
