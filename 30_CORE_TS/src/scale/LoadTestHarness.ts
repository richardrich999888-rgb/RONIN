/**
 * KAIRON - Load Test Harness
 * Benchmark for billion-scale validation
 * Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { ScalableSyncServer, createScalableCluster } from './ScalableSyncServer';
import { ShardingManager } from './ShardingManager';
import { DistributedCache } from './DistributedCache';
import { ConnectionPool } from './ConnectionPool';

export interface LoadTestConfig {
    targetConnections: number;      // Target concurrent connections
    targetOpsPerSecond: number;     // Target operations/second
    duration: number;               // Test duration (ms)
    rampUpTime: number;             // Ramp up period (ms)
    nodeCount: number;              // Number of server nodes
}

export interface LoadTestResult {
    actualConnections: number;
    actualOpsPerSecond: number;
    avgLatency: number;
    p99Latency: number;
    errors: number;
    duration: number;
    passed: boolean;
}

/**
 * Load Test Harness
 */
export class LoadTestHarness {
    private config: LoadTestConfig;
    private servers: ScalableSyncServer[] = [];
    private metrics: {
        latencies: number[];
        errors: number;
        operations: number;
    } = { latencies: [], errors: 0, operations: 0 };

    constructor(config: Partial<LoadTestConfig> = {}) {
        this.config = {
            targetConnections: config.targetConnections ?? 10000,
            targetOpsPerSecond: config.targetOpsPerSecond ?? 10000,
            duration: config.duration ?? 60000,
            rampUpTime: config.rampUpTime ?? 10000,
            nodeCount: config.nodeCount ?? 3
        };
    }

    /**
     * Run load test
     */
    async run(): Promise<LoadTestResult> {
        console.log(`\n🚀 KAIRON Load Test Starting`);
        console.log(`   Target: ${this.config.targetConnections} connections, ${this.config.targetOpsPerSecond} ops/sec`);
        console.log(`   Duration: ${this.config.duration / 1000}s, Nodes: ${this.config.nodeCount}\n`);

        // Create server cluster
        const nodeConfigs = Array.from({ length: this.config.nodeCount }, (_, i) => ({
            nodeId: `loadtest_node_${i}`,
            port: 9000 + i
        }));
        this.servers = createScalableCluster(nodeConfigs);

        // Start all servers
        for (const server of this.servers) {
            await server.start();
        }

        const startTime = Date.now();

        // Simulate connections
        const connectionResults = await this.simulateConnections();

        // Simulate operations
        const operationResults = await this.simulateOperations();

        // Stop servers
        for (const server of this.servers) {
            await server.stop();
        }

        const duration = Date.now() - startTime;

        // Calculate results
        const result = this.calculateResults(duration);
        this.printResults(result);

        return result;
    }

    /**
     * Simulate connections
     */
    private async simulateConnections(): Promise<number> {
        const server = this.servers[0];
        let connected = 0;

        for (let i = 0; i < this.config.targetConnections; i++) {
            const userId = `user_${i}`;
            const connId = `conn_${i}`;

            const ctx = server.handleConnection(connId, userId);
            if (ctx) connected++;

            // Ramp up rate
            if (i % 1000 === 0) {
                console.log(`   Connections: ${connected}/${this.config.targetConnections}`);
            }
        }

        return connected;
    }

    /**
     * Simulate operations
     */
    private async simulateOperations(): Promise<void> {
        const server = this.servers[0];
        const opsPerBatch = Math.min(1000, this.config.targetOpsPerSecond);
        const batches = Math.ceil(this.config.targetOpsPerSecond / opsPerBatch);
        const delayPerBatch = 1000 / batches;

        const testDuration = this.config.duration - this.config.rampUpTime;
        const endTime = Date.now() + testDuration;

        while (Date.now() < endTime) {
            const batchStart = Date.now();

            for (let i = 0; i < opsPerBatch; i++) {
                const connId = `conn_${i % this.config.targetConnections}`;
                const start = Date.now();

                try {
                    await server.handleMessage(connId, {
                        type: 'operation',
                        payload: {
                            type: 'set',
                            key: `key_${i}`,
                            value: { data: `value_${i}`, ts: Date.now() }
                        },
                        timestamp: Date.now(),
                        from: connId
                    });

                    this.metrics.latencies.push(Date.now() - start);
                    this.metrics.operations++;
                } catch (error) {
                    this.metrics.errors++;
                }
            }

            // Wait for next batch
            const elapsed = Date.now() - batchStart;
            if (elapsed < delayPerBatch) {
                await this.sleep(delayPerBatch - elapsed);
            }
        }
    }

    /**
     * Calculate results
     */
    private calculateResults(duration: number): LoadTestResult {
        const latencies = this.metrics.latencies.sort((a, b) => a - b);
        const avgLatency = latencies.length > 0
            ? latencies.reduce((a, b) => a + b, 0) / latencies.length
            : 0;
        const p99Index = Math.floor(latencies.length * 0.99);
        const p99Latency = latencies[p99Index] || 0;

        const actualOps = this.metrics.operations / (duration / 1000);
        const stats = this.servers[0].getStats();

        const passed =
            stats.connections >= this.config.targetConnections * 0.9 &&
            actualOps >= this.config.targetOpsPerSecond * 0.9 &&
            this.metrics.errors < this.config.targetOpsPerSecond * 0.01;

        return {
            actualConnections: stats.connections,
            actualOpsPerSecond: Math.round(actualOps),
            avgLatency: Math.round(avgLatency * 100) / 100,
            p99Latency: Math.round(p99Latency * 100) / 100,
            errors: this.metrics.errors,
            duration,
            passed
        };
    }

    /**
     * Print results
     */
    private printResults(result: LoadTestResult): void {
        console.log(`\n${'═'.repeat(50)}`);
        console.log(`  KAIRON Load Test Results`);
        console.log(`${'═'.repeat(50)}`);
        console.log(`  Status: ${result.passed ? '✅ PASSED' : '❌ FAILED'}`);
        console.log(`  Connections: ${result.actualConnections}/${this.config.targetConnections}`);
        console.log(`  Ops/Second: ${result.actualOpsPerSecond}/${this.config.targetOpsPerSecond}`);
        console.log(`  Avg Latency: ${result.avgLatency}ms`);
        console.log(`  P99 Latency: ${result.p99Latency}ms`);
        console.log(`  Errors: ${result.errors}`);
        console.log(`  Duration: ${result.duration / 1000}s`);
        console.log(`${'═'.repeat(50)}\n`);
    }

    private sleep(ms: number): Promise<void> {
        return new Promise(resolve => setTimeout(resolve, ms));
    }
}

/**
 * Benchmark individual components
 */
export class ComponentBenchmark {
    /**
     * Benchmark sharding performance
     */
    static async benchmarkSharding(keyCount: number = 1000000): Promise<{
        keysPerSecond: number;
        avgLookupNs: number;
    }> {
        const sharding = new ShardingManager({ totalShards: 256 });

        // Add some nodes
        for (let i = 0; i < 10; i++) {
            sharding.registerNode({
                id: `node_${i}`,
                host: `10.0.0.${i}`,
                port: 8080,
                weight: 1,
                zone: 'default',
                status: 'active'
            });
        }

        const keys = Array.from({ length: keyCount }, (_, i) => `user_${i}:key_${i}`);

        const start = Date.now();
        for (const key of keys) {
            sharding.getNodesForKey(key);
        }
        const elapsed = Date.now() - start;

        return {
            keysPerSecond: Math.round(keyCount / (elapsed / 1000)),
            avgLookupNs: Math.round((elapsed / keyCount) * 1000000)
        };
    }

    /**
     * Benchmark cache performance
     */
    static async benchmarkCache(operations: number = 1000000): Promise<{
        readsPerSecond: number;
        writesPerSecond: number;
        hitRate: number;
    }> {
        const cache = new DistributedCache({ maxSize: 100000 });

        // Writes
        const writeStart = Date.now();
        for (let i = 0; i < operations; i++) {
            cache.set(`key_${i % 100000}`, { value: i });
        }
        const writeElapsed = Date.now() - writeStart;

        // Reads
        const readStart = Date.now();
        for (let i = 0; i < operations; i++) {
            cache.get(`key_${i % 100000}`);
        }
        const readElapsed = Date.now() - readStart;

        const stats = cache.getStats();
        cache.close();

        return {
            readsPerSecond: Math.round(operations / (readElapsed / 1000)),
            writesPerSecond: Math.round(operations / (writeElapsed / 1000)),
            hitRate: stats.hitRate
        };
    }

    /**
     * Run all benchmarks
     */
    static async runAll(): Promise<void> {
        console.log('\n📊 KAIRON Component Benchmarks\n');

        console.log('Sharding Benchmark...');
        const shardingResult = await this.benchmarkSharding();
        console.log(`  Keys/sec: ${shardingResult.keysPerSecond.toLocaleString()}`);
        console.log(`  Avg lookup: ${shardingResult.avgLookupNs}ns\n`);

        console.log('Cache Benchmark...');
        const cacheResult = await this.benchmarkCache();
        console.log(`  Reads/sec: ${cacheResult.readsPerSecond.toLocaleString()}`);
        console.log(`  Writes/sec: ${cacheResult.writesPerSecond.toLocaleString()}`);
        console.log(`  Hit rate: ${(cacheResult.hitRate * 100).toFixed(1)}%\n`);
    }
}

// CLI runner
if (require.main === module) {
    const args = process.argv.slice(2);

    if (args.includes('--benchmark')) {
        ComponentBenchmark.runAll().catch(console.error);
    } else {
        const harness = new LoadTestHarness({
            targetConnections: parseInt(args[0]) || 10000,
            targetOpsPerSecond: parseInt(args[1]) || 10000,
            duration: parseInt(args[2]) || 30000
        });
        harness.run().catch(console.error);
    }
}
