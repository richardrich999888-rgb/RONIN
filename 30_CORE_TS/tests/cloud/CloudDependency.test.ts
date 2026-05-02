/**
 * KAIRON - CloudDependency Tests
 * Comprehensive tests for cloud dependency layer
 */

import { CloudDependency, CloudDependencyError, FEATURE_MATRIX } from '../../../core/src/cloud/CloudDependency';

// Mock license enforcer
jest.mock('../../../core/src/licensing/LicenseEnforcer', () => ({
    default: {
        enforceFeature: jest.fn((feature: string) => {
            // Simulate feature check - throw for unlicensed
            const licensedFeatures = [
                'cloud_sync',
                'multi_region',
                'ai_optimization',
                'analytics',
                'cloud_backup',
                'collaboration',
                'vector_search'
            ];
            if (!licensedFeatures.includes(feature)) {
                throw new Error(`Feature '${feature}' requires enterprise license`);
            }
        })
    }
}));

describe('CloudDependency', () => {
    let cloud: CloudDependency;

    beforeEach(() => {
        cloud = new CloudDependency({
            endpoint: 'https://cloud.kairon.dev',
            apiKey: 'test-api-key',
            region: 'us-west'
        });
    });

    describe('connect', () => {
        it('should connect to cloud service', async () => {
            const connected = await cloud.connect();
            expect(connected).toBe(true);
        });

        it('should update connection status', async () => {
            await cloud.connect();
            const status = cloud.getStatus();
            expect(status.connected).toBe(true);
        });

        it('should set region', async () => {
            await cloud.connect();
            const status = cloud.getStatus();
            expect(status.region).toBe('us-west');
        });
    });

    describe('globalSync', () => {
        it('should sync when connected', async () => {
            await cloud.connect();
            await expect(cloud.globalSync({ key: 'value' })).resolves.not.toThrow();
        });

        it('should throw when not connected', async () => {
            await expect(cloud.globalSync({ key: 'value' }))
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('replicateToRegions', () => {
        it('should replicate when connected', async () => {
            await cloud.connect();
            await expect(
                cloud.replicateToRegions(['us-east', 'eu-west'])
            ).resolves.not.toThrow();
        });

        it('should throw when not connected', async () => {
            await expect(cloud.replicateToRegions(['us-east']))
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('optimizeQuery', () => {
        it('should optimize when connected', async () => {
            await cloud.connect();
            const query = { type: 'select', table: 'users' };
            const optimized = await cloud.optimizeQuery(query);
            expect(optimized).toEqual(query);
        });

        it('should return unoptimized when not connected', async () => {
            const query = { type: 'select', table: 'users' };
            const result = await cloud.optimizeQuery(query);
            expect(result).toEqual(query);
        });
    });

    describe('getAnalytics', () => {
        it('should return analytics when connected', async () => {
            await cloud.connect();
            const analytics = await cloud.getAnalytics();
            expect(analytics).toHaveProperty('metrics');
            expect(analytics).toHaveProperty('insights');
        });

        it('should throw when not connected', async () => {
            await expect(cloud.getAnalytics())
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('backupToCloud', () => {
        it('should create backup when connected', async () => {
            await cloud.connect();
            const backupId = await cloud.backupToCloud({ data: 'test' });
            expect(backupId).toContain('backup-id-');
        });

        it('should throw when not connected', async () => {
            await expect(cloud.backupToCloud({ data: 'test' }))
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('enableCollaboration', () => {
        it('should enable collaboration when connected', async () => {
            await cloud.connect();
            await expect(cloud.enableCollaboration('doc-123'))
                .resolves.not.toThrow();
        });

        it('should throw when not connected', async () => {
            await expect(cloud.enableCollaboration('doc-123'))
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('vectorSearch', () => {
        it('should perform search when connected', async () => {
            await cloud.connect();
            const results = await cloud.vectorSearch([0.1, 0.2, 0.3], 10);
            expect(Array.isArray(results)).toBe(true);
        });

        it('should throw when not connected', async () => {
            await expect(cloud.vectorSearch([0.1, 0.2], 5))
                .rejects.toThrow(CloudDependencyError);
        });
    });

    describe('isCloudRequired', () => {
        it('should identify cloud-only features', () => {
            expect(cloud.isCloudRequired('global_sync')).toBe(true);
            expect(cloud.isCloudRequired('multi_region')).toBe(true);
            expect(cloud.isCloudRequired('vector_search')).toBe(true);
        });

        it('should identify local features', () => {
            expect(cloud.isCloudRequired('local_sync')).toBe(false);
            expect(cloud.isCloudRequired('unknown_feature')).toBe(false);
        });
    });

    describe('getStatus', () => {
        it('should return status object', () => {
            const status = cloud.getStatus();
            expect(status).toHaveProperty('connected');
            expect(status).toHaveProperty('region');
            expect(status).toHaveProperty('lastHeartbeat');
        });

        it('should update after connection', async () => {
            const before = cloud.getStatus();
            await cloud.connect();
            const after = cloud.getStatus();

            expect(before.connected).toBe(false);
            expect(after.connected).toBe(true);
        });
    });

    describe('FEATURE_MATRIX', () => {
        it('should define all features', () => {
            expect(FEATURE_MATRIX.length).toBeGreaterThan(0);
        });

        it('should have required properties for each feature', () => {
            FEATURE_MATRIX.forEach(feature => {
                expect(feature).toHaveProperty('name');
                expect(feature).toHaveProperty('requiresCloud');
                expect(feature).toHaveProperty('fallbackAvailable');
            });
        });

        it('should include local_sync as non-cloud feature', () => {
            const localSync = FEATURE_MATRIX.find(f => f.name === 'local_sync');
            expect(localSync).toBeDefined();
            expect(localSync?.requiresCloud).toBe(false);
        });

        it('should include global_sync as cloud feature', () => {
            const globalSync = FEATURE_MATRIX.find(f => f.name === 'global_sync');
            expect(globalSync).toBeDefined();
            expect(globalSync?.requiresCloud).toBe(true);
        });
    });
});
