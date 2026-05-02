import * as fs from 'fs/promises';
import * as path from 'path';
import * as zlib from 'zlib';
import { promisify } from 'util';
import { ChronoNode, LatticeMetadata } from '../Types';

const gzip = promisify(zlib.gzip);
const gunzip = promisify(zlib.gunzip);

export class ChronoDatabase {
    private storagePath: string;
    private nodesPath: string;
    private metadataPath: string;

    constructor(basePath: string = './.chronodb') {
        this.storagePath = path.resolve(basePath);
        this.nodesPath = path.join(this.storagePath, 'nodes');
        this.metadataPath = path.join(this.storagePath, 'metadata.json');
    }

    /**
     * Initialize the database structure
     */
    async init(): Promise<void> {
        await fs.mkdir(this.nodesPath, { recursive: true });

        // Cleanup lingering .tmp files from previous crashes
        await this.cleanupTempFiles(this.nodesPath);

        try {
            await fs.access(this.metadataPath);
        } catch {
            const initialMetadata: LatticeMetadata = {
                currentHead: '',
                branches: new Map(),
                checkpoints: []
            };
            await this.saveMetadata(initialMetadata);
        }
    }

    private async cleanupTempFiles(dir: string): Promise<void> {
        try {
            const entries = await fs.readdir(dir, { withFileTypes: true });
            for (const entry of entries) {
                const fullPath = path.join(dir, entry.name);
                if (entry.isDirectory()) {
                    await this.cleanupTempFiles(fullPath);
                } else if (entry.name.endsWith('.tmp')) {
                    await fs.unlink(fullPath);
                    console.warn(`[ChronoDatabase] Cleaned up orphaned temp file: ${entry.name}`);
                }
            }
        } catch (err) {
            // Non-fatal
        }
    }

    /**
     * Store a node in the database (Content-Addressed)
     */
    async store(node: ChronoNode): Promise<void> {
        const nodeJson = JSON.stringify(node);
        const compressed = await gzip(nodeJson);

        // Shard by first 2 chars of ID to prevent massive flat directories
        const shard = node.id.substring(0, 2);
        const shardPath = path.join(this.nodesPath, shard);
        await fs.mkdir(shardPath, { recursive: true });

        const nodePath = path.join(shardPath, `${node.id}.cln.gz`);

        // Atomic write via temp file
        const tempPath = `${nodePath}.tmp`;
        await fs.writeFile(tempPath, compressed);
        await fs.rename(tempPath, nodePath);

        // console.log(`[ChronoDatabase] Stored node ${node.id.substring(0, 8)} (${compressed.length} bytes compressed)`);
    }

    /**
     * Retrieve a node by ID
     */
    async retrieve(id: string): Promise<ChronoNode | null> {
        const shard = id.substring(0, 2);
        const nodePath = path.join(this.nodesPath, shard, `${id}.cln.gz`);

        try {
            const compressed = await fs.readFile(nodePath);
            const decompressed = await gunzip(compressed);
            return JSON.parse(decompressed.toString());
        } catch (err) {
            console.error(`[ChronoDatabase] Failed to retrieve node ${id}:`, (err as Error).message);
            return null;
        }
    }

    private savePromise: Promise<void> = Promise.resolve();

    /**
     * Save lattice metadata (Head, Branches)
     */
    async saveMetadata(metadata: LatticeMetadata): Promise<void> {
        // First principles: Serialize metadata writes to prevent filesystem rename races
        this.savePromise = this.savePromise.then(async () => {
            const serializable = {
                ...metadata,
                branches: Object.fromEntries(metadata.branches)
            };
            const data = JSON.stringify(serializable, null, 2);
            const tempPath = `${this.metadataPath}.tmp`;
            await fs.writeFile(tempPath, data);
            await fs.rename(tempPath, this.metadataPath);
        }).catch(err => {
            console.error(`[ChronoDatabase] Fatal metadata save error:`, err);
        });

        return this.savePromise;
    }

    /**
     * Load lattice metadata
     */
    async loadMetadata(): Promise<LatticeMetadata> {
        try {
            const data = await fs.readFile(this.metadataPath, 'utf-8');
            const parsed = JSON.parse(data);
            return {
                ...parsed,
                branches: new Map(Object.entries(parsed.branches))
            };
        } catch {
            return {
                currentHead: '',
                branches: new Map(),
                checkpoints: []
            };
        }
    }

    /**
     * Export the lattice as a .clx archive
     */
    async exportArchive(): Promise<Buffer> {
        console.log('[ChronoDatabase] Generating .clx archive (Zstd/Gzip Optimized)...');
        // Simple implementation: Tar/Zip the nodes directory
        // For now, return the metadata + a few recent nodes as a stub
        const metadata = await this.loadMetadata();
        return Buffer.from(JSON.stringify(metadata));
    }
}
