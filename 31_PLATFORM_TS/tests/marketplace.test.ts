/**
 * KAIRON Platform - Marketplace Tests
 * Comprehensive tests for marketplace
 */

import { MarketplaceAPI } from '../src/marketplace/marketplace_api';
import { Value } from '@kairon/core';

describe('MarketplaceAPI', () => {
    let marketplace: MarketplaceAPI;

    beforeEach(() => {
        marketplace = new MarketplaceAPI();
    });

    describe('publishExtension', () => {
        it('should publish extension', async () => {
            const extension = await marketplace.publishExtension({
                name: 'User Profile Schema',
                description: 'Pre-built user profile schema',
                type: 'schema',
                author: 'developer@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: ['user', 'profile'],
                price: 0,
                metadata: {
                    schema: { fields: ['name', 'email'] },
                },
            });

            expect(extension).toBeDefined();
            expect(extension.id).toMatch(/^ext_/);
            expect(extension.status).toBe('published');
            expect(extension.downloads).toBe(0);
        });
    });

    describe('searchExtensions', () => {
        beforeEach(async () => {
            await marketplace.publishExtension({
                name: 'User Schema',
                description: 'User schema',
                type: 'schema',
                author: 'dev1@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: ['user'],
                price: 0,
                metadata: {},
            });

            await marketplace.publishExtension({
                name: 'Order Schema',
                description: 'Order schema',
                type: 'schema',
                author: 'dev2@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: ['order'],
                price: 0,
                metadata: {},
            });
        });

        it('should search by type', () => {
            const results = marketplace.searchExtensions({ type: 'schema' });
            expect(results.length).toBe(2);
        });

        it('should search by text', () => {
            const results = marketplace.searchExtensions({ search: 'User' });
            expect(results.length).toBe(1);
            expect(results[0].name).toBe('User Schema');
        });

        it('should search by tags', () => {
            const results = marketplace.searchExtensions({ tags: ['user'] });
            expect(results.length).toBe(1);
        });

        it('should filter free extensions', () => {
            const results = marketplace.searchExtensions({ freeOnly: true });
            expect(results.every(e => e.price === 0)).toBe(true);
        });
    });

    describe('downloadExtension', () => {
        it('should increment download count', async () => {
            const extension = await marketplace.publishExtension({
                name: 'Test Extension',
                description: 'Test',
                type: 'schema',
                author: 'dev@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: [],
                price: 0,
                metadata: {},
            });

            expect(extension.downloads).toBe(0);

            await marketplace.downloadExtension(extension.id);
            const updated = marketplace.getExtension(extension.id);
            expect(updated?.downloads).toBe(1);
        });
    });

    describe('addReview', () => {
        it('should add review and update rating', async () => {
            const extension = await marketplace.publishExtension({
                name: 'Test Extension',
                description: 'Test',
                type: 'schema',
                author: 'dev@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: [],
                price: 0,
                metadata: {},
            });

            expect(extension.rating).toBe(0);

            await marketplace.addReview(extension.id, {
                userId: 'user1',
                rating: 5,
                comment: 'Great extension!',
            });

            const updated = marketplace.getExtension(extension.id);
            expect(updated?.rating).toBe(5);
        });

        it('should calculate average rating', async () => {
            const extension = await marketplace.publishExtension({
                name: 'Test Extension',
                description: 'Test',
                type: 'schema',
                author: 'dev@test.com',
                version: '1.0.0',
                category: 'schemas',
                tags: [],
                price: 0,
                metadata: {},
            });

            await marketplace.addReview(extension.id, {
                userId: 'user1',
                rating: 4,
                comment: 'Good',
            });

            await marketplace.addReview(extension.id, {
                userId: 'user2',
                rating: 5,
                comment: 'Excellent',
            });

            const updated = marketplace.getExtension(extension.id);
            expect(updated?.rating).toBe(4.5);
        });
    });
});

