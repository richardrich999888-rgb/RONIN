/**
 * KAIRON Platform - REST API Router
 * Main router that registers all REST API routes
 */

import { KaironPlatform } from '../../service/platform';
import { createTenantRoutes } from './routes/tenants';
import { createCollectionRoutes } from './routes/collections';
import { createDocumentRoutes } from './routes/documents';
import { createSyncRoutes } from './routes/sync';
import { createAuthRoutes } from './routes/auth';
import { createKeyRoutes } from './routes/keys';
import { createAgentRoutes } from './routes/agents';
import { createHardwareRoutes } from './routes/hardware';
import { createComplianceRoutes } from './routes/compliance';
import { APIGateway } from '../../gateway/gateway';

/**
 * Register all REST API routes with the gateway
 */
export function registerRestRoutes(platform: KaironPlatform, gateway: APIGateway): void {
    const tenantRoutes = createTenantRoutes(platform);
    const collectionRoutes = createCollectionRoutes(platform);
    const documentRoutes = createDocumentRoutes(platform);
    const syncRoutes = createSyncRoutes(platform);
    const authRoutes = createAuthRoutes(platform);
    const keyRoutes = createKeyRoutes(platform);
    const agentRoutes = createAgentRoutes(platform);
    const hardwareRoutes = createHardwareRoutes(platform);
    const complianceRoutes = createComplianceRoutes(platform);

    // ═══════════════════════════════════════════════════════════════════════════════
    // TENANT ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/tenants', tenantRoutes.createTenant);
    gateway.addRoute('GET', '/api/tenants', tenantRoutes.listTenants);
    gateway.addRoute('GET', '/api/tenants/:id', tenantRoutes.getTenant);
    gateway.addRoute('PUT', '/api/tenants/:id', tenantRoutes.updateTenant);
    gateway.addRoute('DELETE', '/api/tenants/:id', tenantRoutes.deleteTenant);
    gateway.addRoute('GET', '/api/tenants/:id/usage', tenantRoutes.getTenantUsage);

    // ═══════════════════════════════════════════════════════════════════════════════
    // COLLECTION ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/collections', collectionRoutes.createCollection);
    gateway.addRoute('GET', '/api/collections', collectionRoutes.listCollections);
    gateway.addRoute('GET', '/api/collections/:id', collectionRoutes.getCollection);
    gateway.addRoute('DELETE', '/api/collections/:id', collectionRoutes.deleteCollection);

    // ═══════════════════════════════════════════════════════════════════════════════
    // DOCUMENT ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('GET', '/api/collections/:id/documents', documentRoutes.queryDocuments);
    gateway.addRoute('POST', '/api/collections/:id/documents', documentRoutes.createDocument);
    gateway.addRoute('GET', '/api/collections/:id/documents/:docId', documentRoutes.getDocument);
    gateway.addRoute('PUT', '/api/collections/:id/documents/:docId', documentRoutes.updateDocument);
    gateway.addRoute('DELETE', '/api/collections/:id/documents/:docId', documentRoutes.deleteDocument);

    // ═══════════════════════════════════════════════════════════════════════════════
    // SYNC ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/sync', syncRoutes.sync);
    gateway.addRoute('POST', '/api/sync/batch', syncRoutes.batchSync);
    gateway.addRoute('GET', '/api/sync/status', syncRoutes.getSyncStatus);

    // ═══════════════════════════════════════════════════════════════════════════════
    // AUTH ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/auth/login', authRoutes.login);
    gateway.addRoute('POST', '/api/auth/refresh', authRoutes.refresh);
    gateway.addRoute('POST', '/api/auth/logout', authRoutes.logout);
    gateway.addRoute('GET', '/api/auth/me', authRoutes.getCurrentUser);

    // ═══════════════════════════════════════════════════════════════════════════════
    // API KEY ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/keys', keyRoutes.createAPIKey);
    gateway.addRoute('GET', '/api/keys', keyRoutes.listAPIKeys);
    gateway.addRoute('GET', '/api/keys/:id', keyRoutes.getAPIKey);
    gateway.addRoute('DELETE', '/api/keys/:id', keyRoutes.revokeAPIKey);

    // ═══════════════════════════════════════════════════════════════════════════════
    // AGENT ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/agents', agentRoutes.registerAgent);
    gateway.addRoute('GET', '/api/agents', agentRoutes.listAgents);
    gateway.addRoute('GET', '/api/agents/:id', agentRoutes.getAgent);
    gateway.addRoute('DELETE', '/api/agents/:id', agentRoutes.removeAgent);
    gateway.addRoute('POST', '/api/agents/coordinate', agentRoutes.coordinateAgents);

    // ═══════════════════════════════════════════════════════════════════════════════
    // HARDWARE ACCELERATION ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('GET', '/api/hardware/capabilities', hardwareRoutes.getCapabilities);
    gateway.addRoute('GET', '/api/hardware/metrics', hardwareRoutes.getMetrics);
    gateway.addRoute('POST', '/api/hardware/optimize', hardwareRoutes.optimizeOperations);

    // ═══════════════════════════════════════════════════════════════════════════════
    // COMPLIANCE & TAX ROUTES
    // ═══════════════════════════════════════════════════════════════════════════════
    
    gateway.addRoute('POST', '/api/compliance/optimize-region', complianceRoutes.optimizeRegion);
    gateway.addRoute('GET', '/api/compliance/status/:tenantId', complianceRoutes.getComplianceStatus);
}

