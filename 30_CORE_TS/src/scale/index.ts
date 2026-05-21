/**
 * KAIRON - Scale Module
 * Billion-user infrastructure components
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

// Sharding
export {
    ShardingManager,
    UserShardingManager,
    GeoShardingManager,
    ShardConfig,
    ShardNode,
    ShardAssignment
} from './ShardingManager';

// Connection Pool
export {
    ConnectionPool,
    ShardedConnectionPool,
    PoolConfig,
    PooledConnection,
    PoolStats
} from './ConnectionPool';

// Distributed Cache
export {
    DistributedCache,
    TieredCache,
    CacheConfig,
    CacheEntry,
    CacheStats
} from './DistributedCache';

// Cluster Coordination
export {
    ClusterCoordinator,
    LoadBalancer,
    ClusterNode,
    ClusterConfig,
    ClusterState
} from './ClusterCoordinator';

// Scalable Server
export {
    ScalableSyncServer,
    ScalableServerConfig,
    ConnectionContext,
    SyncMessage,
    ServerStats,
    createScalableCluster
} from './ScalableSyncServer';
