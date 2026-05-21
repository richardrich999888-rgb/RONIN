# KAIRON Platform

**Multi-tenant managed service for KAIRON - Transforming from library to platform infrastructure**

## Overview

KAIRON Platform is the infrastructure layer that transforms KAIRON from a library into a platform. It addresses the critical blind spots identified in the architecture blueprint:

- ✅ **Multi-tenant platform** (not just a library)
- ✅ **Infrastructure layer** (managed service)
- ✅ **Authentication & authorization** (JWT, OAuth2, RBAC, API keys)
- ✅ **API Gateway** (routing, middleware, rate limiting)
- ✅ **Managed storage** (distributed storage, snapshots, backups)
- ✅ **Monitoring & observability** (metrics, logging, health checks)

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│              KAIRON PLATFORM                             │
│  (The $10B Infrastructure Layer)                       │
├─────────────────────────────────────────────────────────┤
│                                                          │
│  ┌──────────────────────────────────────────────────┐  │
│  │         API Gateway                               │  │
│  │  - Authentication                                 │  │
│  │  - Rate Limiting                                 │  │
│  │  - Request Routing                               │  │
│  └──────────────────────────────────────────────────┘  │
│                                                          │
│  ┌──────────────────────────────────────────────────┐  │
│  │         Multi-Tenant Service                     │  │
│  │  - Tenant Isolation                              │  │
│  │  - Quota Enforcement                            │  │
│  │  - Resource Management                           │  │
│  └──────────────────────────────────────────────────┘  │
│                                                          │
│  ┌──────────────────────────────────────────────────┐  │
│  │         Storage Service                          │  │
│  │  - Distributed Storage (S3)                     │  │
│  │  - Snapshots                                     │  │
│  │  - Backups                                       │  │
│  └──────────────────────────────────────────────────┘  │
│                                                          │
│  ┌──────────────────────────────────────────────────┐  │
│  │         Monitoring                                │  │
│  │  - Metrics (Prometheus)                          │  │
│  │  - Logging (Structured)                          │  │
│  │  - Health Checks                                 │  │
│  └──────────────────────────────────────────────────┘  │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Installation

```bash
cd platform
npm install
npm run build
```

## Quick Start

### Basic Usage

```typescript
import { createExpressApp } from '@kairon/platform';

const app = await createExpressApp({
    jwtSecret: process.env.JWT_SECRET || 'your-secret-key',
    jwtExpiresIn: '24h',
    storage: {
        s3Bucket: 'kairon-storage',
        s3Region: 'us-east-1',
        awsAccessKeyId: process.env.AWS_ACCESS_KEY_ID,
        awsSecretAccessKey: process.env.AWS_SECRET_ACCESS_KEY,
    },
    rateLimit: {
        requestsPerMinute: 100,
        requestsPerHour: 1000,
        requestsPerDay: 10000,
    },
    logLevel: 'info',
});

app.listen(3000, () => {
    console.log('KAIRON Platform running on port 3000');
});
```

### Programmatic Usage

```typescript
import { KaironPlatform } from '@kairon/platform';

const platform = new KaironPlatform({
    jwtSecret: 'your-secret-key',
});

await platform.initialize();

// Create tenant
const tenant = await platform.createTenant({
    name: 'My Company',
    slug: 'my-company',
});

// Get health status
const health = await platform.getHealth();
console.log(health);

// Get metrics
const metrics = await platform.getMetrics();
console.log(metrics);
```

## Features

### 1. Multi-Tenant Platform

- **Tenant Isolation**: Complete isolation between tenants
- **Quota Management**: Per-tenant quotas (operations, storage, connections)
- **Resource Management**: Automatic resource allocation and cleanup

```typescript
const tenant = await platform.createTenant({
    name: 'My Company',
    quota: {
        maxOperations: 1_000_000,
        maxStorage: 10 * 1024 * 1024 * 1024, // 10GB
        maxConnections: 100,
    },
});
```

### 2. Authentication & Authorization

- **JWT Authentication**: Secure token-based authentication
- **API Keys**: Long-lived API keys for service-to-service
- **RBAC**: Role-based access control (admin, editor, viewer, user)
- **OAuth2 Support**: Ready for OAuth2 integration

```typescript
// Create API key
const apiKey = await authService.createAPIKey(tenantId, {
    name: 'Production API Key',
    permissions: [
        { resource: 'collections:*', actions: ['read', 'write'] },
    ],
});

// Authenticate
const authResult = await authService.authenticateAPIKey(apiKey.key);
```

### 3. API Gateway

- **Request Routing**: Automatic request routing
- **Middleware Chain**: CORS, auth, rate limiting, logging
- **Rate Limiting**: Per-tenant and per-endpoint rate limits

```typescript
// Add custom route
gateway.addRoute('GET', '/api/collections', async (req) => {
    return {
        status: 200,
        body: { collections: [] },
    };
});
```

### 4. Managed Storage

- **Distributed Storage**: S3-compatible storage
- **Snapshots**: Point-in-time state snapshots
- **Backups**: Automated backup creation

```typescript
// Create snapshot
const snapshot = await storageService.createSnapshot(
    tenantId,
    namespace,
    state,
    clock
);

// Restore snapshot
const restored = await storageService.restoreSnapshot(
    tenantId,
    namespace,
    snapshotId
);
```

### 5. Monitoring & Observability

- **Metrics**: Prometheus-compatible metrics
- **Logging**: Structured JSON logging
- **Health Checks**: System health monitoring

```typescript
// Get metrics (Prometheus format)
const metrics = await platform.getMetrics();

// Get health status
const health = await platform.getHealth();
```

## API Endpoints

### Health & Metrics

- `GET /health` - Health check
- `GET /metrics` - Prometheus metrics

### Authentication

- `POST /api/auth/login` - Login (JWT)
- `POST /api/auth/refresh` - Refresh token
- `POST /api/keys` - Create API key
- `GET /api/keys` - List API keys
- `DELETE /api/keys/:id` - Revoke API key

### Tenants

- `POST /api/tenants` - Create tenant
- `GET /api/tenants/:id` - Get tenant
- `PUT /api/tenants/:id` - Update tenant
- `DELETE /api/tenants/:id` - Delete tenant

### Collections & Documents

- `POST /api/collections` - Create collection
- `GET /api/collections/:id/documents` - Query documents
- `POST /api/collections/:id/documents` - Create document
- `PUT /api/collections/:id/documents/:docId` - Update document
- `DELETE /api/collections/:id/documents/:docId` - Delete document

### Sync

- `POST /api/sync` - Sync operations
- `GET /api/sync/status` - Get sync status
- `WebSocket /api/sync/stream` - Real-time sync stream

## Configuration

### Environment Variables

```bash
JWT_SECRET=your-secret-key
JWT_EXPIRES_IN=24h
AWS_ACCESS_KEY_ID=your-access-key
AWS_SECRET_ACCESS_KEY=your-secret-key
S3_BUCKET=kairon-storage
S3_REGION=us-east-1
LOG_LEVEL=info
```

### Platform Config

```typescript
interface PlatformConfig {
    jwtSecret: string;
    jwtExpiresIn?: string;
    storage?: {
        s3Bucket?: string;
        s3Region?: string;
        awsAccessKeyId?: string;
        awsSecretAccessKey?: string;
        localPath?: string;
    };
    rateLimit?: {
        requestsPerMinute?: number;
        requestsPerHour?: number;
        requestsPerDay?: number;
    };
    logLevel?: string;
}
```

## Development

```bash
# Install dependencies
npm install

# Build
npm run build

# Development mode (watch)
npm run dev

# Start server
npm start

# Run tests
npm test
```

## Next Steps

This Phase 1 implementation addresses the critical blind spots:

1. ✅ **Platform Infrastructure** - Multi-tenant managed service
2. ✅ **Authentication** - JWT, API keys, RBAC
3. ✅ **API Gateway** - Routing, middleware, rate limiting
4. ✅ **Storage** - Distributed storage, snapshots, backups
5. ✅ **Monitoring** - Metrics, logging, health checks

**Next Phase:** Phase 2 - Developer Ecosystem (CLI, Dashboard, SDKs)

## License

Apache 2.0





















