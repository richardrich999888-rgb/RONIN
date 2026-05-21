/**
 * KAIRON Platform - Managed Storage Service
 * Distributed storage, snapshots, backups
 */

import { State, Snapshot, Backup } from '../types';
import { HLC } from '@kairon/core';
import * as AWS from 'aws-sdk';

export interface StorageConfig {
    s3Bucket?: string;
    s3Region?: string;
    awsAccessKeyId?: string;
    awsSecretAccessKey?: string;
    localPath?: string;
}

export class StorageService {
    private config: StorageConfig;
    private s3?: AWS.S3;
    private localSnapshots: Map<string, Snapshot> = new Map();

    constructor(config: StorageConfig) {
        this.config = config;
        
        if (config.s3Bucket && config.awsAccessKeyId) {
            this.s3 = new AWS.S3({
                accessKeyId: config.awsAccessKeyId,
                secretAccessKey: config.awsSecretAccessKey,
                region: config.s3Region || 'us-east-1',
            });
        }
    }

    /**
     * Store state for tenant namespace
     */
    async store(tenantId: string, namespace: string, state: State, clock: HLC): Promise<void> {
        const key = this.getKey(tenantId, namespace, 'state');
        const data = JSON.stringify({ state, clock });

        if (this.s3) {
            await this.s3.putObject({
                Bucket: this.config.s3Bucket!,
                Key: key,
                Body: data,
                ContentType: 'application/json',
            }).promise();
        } else {
            // Local storage (in-memory for now)
            // In production, would use file system or database
            this.localSnapshots.set(key, {
                id: key,
                tenantId,
                namespace,
                state,
                clock,
                createdAt: Date.now(),
                size: data.length,
            });
        }
    }

    /**
     * Retrieve state for tenant namespace
     */
    async retrieve(tenantId: string, namespace: string): Promise<{ state: State; clock: HLC } | null> {
        const key = this.getKey(tenantId, namespace, 'state');

        if (this.s3) {
            try {
                const result = await this.s3.getObject({
                    Bucket: this.config.s3Bucket!,
                    Key: key,
                }).promise();

                const data = JSON.parse(result.Body!.toString());
                return { state: data.state, clock: data.clock };
            } catch (error: any) {
                if (error.code === 'NoSuchKey') {
                    return null;
                }
                throw error;
            }
        } else {
            const snapshot = this.localSnapshots.get(key);
            if (!snapshot) return null;
            return { state: snapshot.state, clock: snapshot.clock };
        }
    }

    /**
     * Create snapshot
     */
    async createSnapshot(tenantId: string, namespace: string, state: State, clock: HLC): Promise<Snapshot> {
        const snapshotId = `snapshot_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        const key = this.getKey(tenantId, namespace, `snapshots/${snapshotId}`);
        const data = JSON.stringify({ state, clock });

        const snapshot: Snapshot = {
            id: snapshotId,
            tenantId,
            namespace,
            state,
            clock,
            createdAt: Date.now(),
            size: data.length,
        };

        if (this.s3) {
            await this.s3.putObject({
                Bucket: this.config.s3Bucket!,
                Key: key,
                Body: data,
                ContentType: 'application/json',
                Metadata: {
                    tenantId,
                    namespace,
                    snapshotId,
                    createdAt: new Date().toISOString(),
                },
            }).promise();
        } else {
            this.localSnapshots.set(key, snapshot);
        }

        return snapshot;
    }

    /**
     * Restore snapshot
     */
    async restoreSnapshot(tenantId: string, namespace: string, snapshotId: string): Promise<{ state: State; clock: HLC } | null> {
        const key = this.getKey(tenantId, namespace, `snapshots/${snapshotId}`);

        if (this.s3) {
            try {
                const result = await this.s3.getObject({
                    Bucket: this.config.s3Bucket!,
                    Key: key,
                }).promise();

                const data = JSON.parse(result.Body!.toString());
                return { state: data.state, clock: data.clock };
            } catch (error: any) {
                if (error.code === 'NoSuchKey') {
                    return null;
                }
                throw error;
            }
        } else {
            const snapshot = this.localSnapshots.get(key);
            if (!snapshot) return null;
            return { state: snapshot.state, clock: snapshot.clock };
        }
    }

    /**
     * List snapshots for tenant namespace
     */
    async listSnapshots(tenantId: string, namespace: string): Promise<Snapshot[]> {
        const prefix = this.getKey(tenantId, namespace, 'snapshots/');

        if (this.s3) {
            const result = await this.s3.listObjectsV2({
                Bucket: this.config.s3Bucket!,
                Prefix: prefix,
            }).promise();

            const snapshots: Snapshot[] = [];
            for (const obj of result.Contents || []) {
                try {
                    const result = await this.s3.getObject({
                        Bucket: this.config.s3Bucket!,
                        Key: obj.Key!,
                    }).promise();

                    const data = JSON.parse(result.Body!.toString());
                    snapshots.push({
                        id: obj.Key!.split('/').pop() || '',
                        tenantId,
                        namespace,
                        state: data.state,
                        clock: data.clock,
                        createdAt: obj.LastModified?.getTime() || Date.now(),
                        size: obj.Size || 0,
                    });
                } catch {
                    // Skip invalid snapshots
                }
            }
            return snapshots;
        } else {
            return Array.from(this.localSnapshots.values())
                .filter(s => s.tenantId === tenantId && s.namespace === namespace);
        }
    }

    /**
     * Create backup (collection of snapshots)
     */
    async createBackup(tenantId: string, namespaces: string[]): Promise<Backup> {
        const backupId = `backup_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
        const snapshots: Snapshot[] = [];

        for (const namespace of namespaces) {
            const state = await this.retrieve(tenantId, namespace);
            if (state) {
                const snapshot = await this.createSnapshot(tenantId, namespace, state.state, state.clock);
                snapshots.push(snapshot);
            }
        }

        const backup: Backup = {
            id: backupId,
            tenantId,
            snapshots,
            createdAt: Date.now(),
            size: snapshots.reduce((sum, s) => sum + s.size, 0),
        };

        // Store backup metadata
        const key = this.getKey(tenantId, 'backups', backupId);
        const data = JSON.stringify(backup);

        if (this.s3) {
            await this.s3.putObject({
                Bucket: this.config.s3Bucket!,
                Key: key,
                Body: data,
                ContentType: 'application/json',
            }).promise();
        }

        return backup;
    }

    /**
     * Get storage usage for tenant
     */
    async getStorageUsage(tenantId: string): Promise<number> {
        const prefix = `${tenantId}/`;

        if (this.s3) {
            let totalSize = 0;
            let continuationToken: string | undefined;

            do {
                const result = await this.s3.listObjectsV2({
                    Bucket: this.config.s3Bucket!,
                    Prefix: prefix,
                    ContinuationToken: continuationToken,
                }).promise();

                totalSize += (result.Contents || []).reduce((sum, obj) => sum + (obj.Size || 0), 0);
                continuationToken = result.NextContinuationToken;
            } while (continuationToken);

            return totalSize;
        } else {
            return Array.from(this.localSnapshots.values())
                .filter(s => s.tenantId === tenantId)
                .reduce((sum, s) => sum + s.size, 0);
        }
    }

    // Private helpers

    private getKey(tenantId: string, namespace: string, resource: string): string {
        return `${tenantId}/${namespace}/${resource}`;
    }
}

