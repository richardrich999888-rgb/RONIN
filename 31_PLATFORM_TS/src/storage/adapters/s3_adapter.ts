/**
 * KAIRON Platform - S3 Storage Adapter
 * AWS S3 implementation of StorageAdapter for snapshots and backups
 */

import { StorageAdapter } from '@kairon/core';
import { State, Snapshot } from '../../types';
import { HLC } from '@kairon/core';
import * as AWS from 'aws-sdk';

export interface S3AdapterConfig {
    bucket: string;
    region?: string;
    accessKeyId?: string;
    secretAccessKey?: string;
    prefix?: string; // Optional prefix for all keys
}

export class S3StorageAdapter implements StorageAdapter {
    private s3: AWS.S3;
    private config: S3AdapterConfig;

    constructor(config: S3AdapterConfig) {
        this.config = config;
        
        this.s3 = new AWS.S3({
            accessKeyId: config.accessKeyId,
            secretAccessKey: config.secretAccessKey,
            region: config.region || 'us-east-1',
        });
    }

    /**
     * Store state
     */
    async set(key: string, value: any): Promise<void> {
        const s3Key = this.getS3Key(key);
        const data = JSON.stringify(value);

        await this.s3.putObject({
            Bucket: this.config.bucket,
            Key: s3Key,
            Body: data,
            ContentType: 'application/json',
        }).promise();
    }

    /**
     * Get state
     */
    async get(key: string): Promise<any | null> {
        const s3Key = this.getS3Key(key);

        try {
            const result = await this.s3.getObject({
                Bucket: this.config.bucket,
                Key: s3Key,
            }).promise();

            return JSON.parse(result.Body!.toString());
        } catch (error: any) {
            if (error.code === 'NoSuchKey') {
                return null;
            }
            throw error;
        }
    }

    /**
     * Delete state
     */
    async delete(key: string): Promise<void> {
        const s3Key = this.getS3Key(key);

        try {
            await this.s3.deleteObject({
                Bucket: this.config.bucket,
                Key: s3Key,
            }).promise();
        } catch (error: any) {
            if (error.code !== 'NoSuchKey') {
                throw error;
            }
        }
    }

    /**
     * List keys with prefix
     */
    async list(prefix: string): Promise<string[]> {
        const s3Prefix = this.getS3Key(prefix);

        const result = await this.s3.listObjectsV2({
            Bucket: this.config.bucket,
            Prefix: s3Prefix,
        }).promise();

        const prefixLength = this.config.prefix ? this.config.prefix.length + 1 : 0;
        return (result.Contents || []).map(obj => {
            const key = obj.Key!;
            return prefixLength > 0 ? key.substring(prefixLength) : key;
        });
    }

    /**
     * Store snapshot
     */
    async storeSnapshot(tenantId: string, namespace: string, snapshot: Snapshot): Promise<void> {
        const key = `snapshots/${tenantId}/${namespace}/${snapshot.id}`;
        await this.set(key, snapshot);
    }

    /**
     * Get snapshot
     */
    async getSnapshot(tenantId: string, namespace: string, snapshotId: string): Promise<Snapshot | null> {
        const key = `snapshots/${tenantId}/${namespace}/${snapshotId}`;
        return await this.get(key);
    }

    /**
     * List snapshots for tenant namespace
     */
    async listSnapshots(tenantId: string, namespace: string): Promise<Snapshot[]> {
        const prefix = `snapshots/${tenantId}/${namespace}/`;
        const keys = await this.list(prefix);

        const snapshots: Snapshot[] = [];
        for (const key of keys) {
            const snapshot = await this.get(key);
            if (snapshot) {
                snapshots.push(snapshot as Snapshot);
            }
        }

        return snapshots.sort((a, b) => b.createdAt - a.createdAt);
    }

    /**
     * Delete snapshot
     */
    async deleteSnapshot(tenantId: string, namespace: string, snapshotId: string): Promise<void> {
        const key = `snapshots/${tenantId}/${namespace}/${snapshotId}`;
        await this.delete(key);
    }

    /**
     * Store state with clock
     */
    async storeState(tenantId: string, namespace: string, state: State, clock: HLC): Promise<void> {
        const key = `state/${tenantId}/${namespace}/current`;
        await this.set(key, { state, clock });
    }

    /**
     * Get state with clock
     */
    async getState(tenantId: string, namespace: string): Promise<{ state: State; clock: HLC } | null> {
        const key = `state/${tenantId}/${namespace}/current`;
        return await this.get(key);
    }

    /**
     * Get storage size for tenant
     */
    async getStorageSize(tenantId: string): Promise<number> {
        const prefix = this.getS3Key(`${tenantId}/`);
        let totalSize = 0;
        let continuationToken: string | undefined;

        do {
            const result = await this.s3.listObjectsV2({
                Bucket: this.config.bucket,
                Prefix: prefix,
                ContinuationToken: continuationToken,
            }).promise();

            totalSize += (result.Contents || []).reduce((sum, obj) => sum + (obj.Size || 0), 0);
            continuationToken = result.NextContinuationToken;
        } while (continuationToken);

        return totalSize;
    }

    /**
     * Create snapshot from state
     */
    async createSnapshot(tenantId: string, namespace: string, state: State, clock: HLC): Promise<Snapshot> {
        const snapshotId = `snapshot_${Date.now()}_${Math.random().toString(36).substring(2, 9)}`;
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

        await this.storeSnapshot(tenantId, namespace, snapshot);
        return snapshot;
    }

    /**
     * Restore state from snapshot
     */
    async restoreSnapshot(tenantId: string, namespace: string, snapshotId: string): Promise<{ state: State; clock: HLC } | null> {
        const snapshot = await this.getSnapshot(tenantId, namespace, snapshotId);
        if (!snapshot) {
            return null;
        }

        // Restore to current state
        await this.storeState(tenantId, namespace, snapshot.state, snapshot.clock);
        
        return {
            state: snapshot.state,
            clock: snapshot.clock,
        };
    }

    // Private helpers

    private getS3Key(key: string): string {
        if (this.config.prefix) {
            return `${this.config.prefix}/${key}`;
        }
        return key;
    }
}




















