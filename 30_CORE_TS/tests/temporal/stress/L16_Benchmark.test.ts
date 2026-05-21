/**
 * ChronoLattice - Layer 16 (Benchmark Suite)
 * Generates detailed performance metrics and comparison reports
 */

import { ChronoLattice } from '../../../src/temporal/ChronoLattice';
import * as fs from 'fs/promises';

interface BenchmarkResult {
    name: string;
    operations: number;
    duration: number;
    tps: number;
    memoryDelta: number;
    p50Latency?: number;
    p95Latency?: number;
    p99Latency?: number;
}

describe('ChronoLattice Performance Benchmarks', () => {
    let results: BenchmarkResult[] = [];

    afterAll(async () => {
        await generateReport(results);
    });

    const cleanup = async (serviceId: string) => {
        try {
            await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
        } catch (e) {
            // Ignore
        }
    };

    test('Sequential Writes Benchmark', async () => {
        const serviceId = `bench-seq-${Date.now()}`;
        console.log('\n📝 Benchmark: Sequential Writes');
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();

        const OPERATIONS = 5000;
        const startMem = process.memoryUsage().heapUsed;
        const startTime = Date.now();

        for (let i = 0; i < OPERATIONS; i++) {
            await lattice.record(`key-${i}`, i);
        }

        const duration = Date.now() - startTime;
        const endMem = process.memoryUsage().heapUsed;

        results.push({
            name: 'Sequential Writes',
            operations: OPERATIONS,
            duration,
            tps: (OPERATIONS / duration) * 1000,
            memoryDelta: (endMem - startMem) / 1024 / 1024
        });

        console.log(`  ✓ ${OPERATIONS} ops in ${duration}ms`);
        await cleanup(serviceId);
    }, 60000);

    test('Batch Writes Benchmark', async () => {
        const serviceId = `bench-batch-${Date.now()}`;
        console.log('\n📦 Benchmark: Batch Writes (skipPersist)');
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();

        const OPERATIONS = 5000;
        const startMem = process.memoryUsage().heapUsed;
        const startTime = Date.now();

        for (let i = 0; i < OPERATIONS; i++) {
            await lattice.record(`key-${i}`, i, 'set', true);
        }
        await lattice.flush();

        const duration = Date.now() - startTime;
        const endMem = process.memoryUsage().heapUsed;

        results.push({
            name: 'Batch Writes',
            operations: OPERATIONS,
            duration,
            tps: (OPERATIONS / duration) * 1000,
            memoryDelta: (endMem - startMem) / 1024 / 1024
        });

        console.log(`  ✓ ${OPERATIONS} ops in ${duration}ms`);
        await cleanup(serviceId);
    }, 60000);

    test('Random Seeks Benchmark', async () => {
        const serviceId = `bench-seek-${Date.now()}`;
        console.log('\n🔍 Benchmark: Random Seeks');
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();

        // Build history
        const nodeIds: string[] = [];
        for (let i = 0; i < 1000; i++) {
            const id = await lattice.record(`key-${i}`, i);
            nodeIds.push(id);
        }

        // Measure seek latency
        const SEEKS = 100;
        const latencies: number[] = [];

        for (let i = 0; i < SEEKS; i++) {
            const randomNode = nodeIds[Math.floor(Math.random() * nodeIds.length)];
            const start = Date.now();
            await lattice.seek(randomNode);
            latencies.push(Date.now() - start);
        }

        latencies.sort((a, b) => a - b);

        results.push({
            name: 'Random Seeks',
            operations: SEEKS,
            duration: latencies.reduce((a, b) => a + b, 0),
            tps: (SEEKS / (latencies.reduce((a, b) => a + b, 0))) * 1000,
            memoryDelta: 0,
            p50Latency: latencies[Math.floor(SEEKS * 0.5)],
            p95Latency: latencies[Math.floor(SEEKS * 0.95)],
            p99Latency: latencies[Math.floor(SEEKS * 0.99)]
        });

        console.log(`  ✓ ${SEEKS} seeks completed`);
        await cleanup(serviceId);
    }, 60000);

    test('Branch Creation Benchmark', async () => {
        const serviceId = `bench-branch-${Date.now()}`;
        console.log('\n🌿 Benchmark: Branch Creation');
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();
        // Boost budget
        (lattice as any).economics.budget = 100000;

        await lattice.record('root', 'data');
        const root = lattice.getRecorder().getHead()!;

        const BRANCHES = 50;
        const startTime = Date.now();

        for (let i = 0; i < BRANCHES; i++) {
            await lattice.seek(root);
            await lattice.branch(`branch-${i}`);
        }

        const duration = Date.now() - startTime;

        results.push({
            name: 'Branch Creation',
            operations: BRANCHES,
            duration,
            tps: (BRANCHES / duration) * 1000,
            memoryDelta: 0
        });

        console.log(`  ✓ ${BRANCHES} branches in ${duration}ms`);
        await cleanup(serviceId);
    }, 60000);

    test('Concurrent Writes Benchmark', async () => {
        const serviceId = `bench-concurrent-${Date.now()}`;
        console.log('\n⚡ Benchmark: Concurrent Writes');
        const lattice = new ChronoLattice({}, serviceId);
        await lattice.init();

        const OPERATIONS = 1000;
        const startTime = Date.now();

        const promises = [];
        for (let i = 0; i < OPERATIONS; i++) {
            promises.push(lattice.record(`key-${i}`, i, 'set', true));
        }

        await Promise.all(promises);
        await lattice.flush();

        const duration = Date.now() - startTime;

        results.push({
            name: 'Concurrent Writes',
            operations: OPERATIONS,
            duration,
            tps: (OPERATIONS / duration) * 1000,
            memoryDelta: 0
        });

        console.log(`  ✓ ${OPERATIONS} concurrent ops in ${duration}ms`);
        await cleanup(serviceId);
    }, 60000);
});

async function generateReport(results: BenchmarkResult[]) {
    console.log('\n' + '='.repeat(60));
    console.log('📊 BENCHMARK RESULTS\n');

    // Console table
    console.log('Benchmark                    | Ops    | Duration | TPS      | Mem(MB) | p50  | p95  | p99');
    console.log('-'.repeat(95));

    for (const result of results) {
        const name = result.name.padEnd(28);
        const ops = result.operations.toString().padEnd(6);
        const duration = `${result.duration}ms`.padEnd(8);
        const tps = result.tps > 0 ? result.tps.toFixed(2).padEnd(8) : 'N/A'.padEnd(8);
        const mem = result.memoryDelta.toFixed(2).padEnd(7);
        const p50 = result.p50Latency ? `${result.p50Latency}ms`.padEnd(4) : 'N/A'.padEnd(4);
        const p95 = result.p95Latency ? `${result.p95Latency}ms`.padEnd(4) : 'N/A'.padEnd(4);
        const p99 = result.p99Latency ? `${result.p99Latency}ms`.padEnd(4) : 'N/A'.padEnd(4);

        console.log(`${name} | ${ops} | ${duration} | ${tps} | ${mem} | ${p50} | ${p95} | ${p99}`);
    }

    // JSON report
    const jsonReport = {
        timestamp: new Date().toISOString(),
        platform: process.platform,
        nodeVersion: process.version,
        results: results
    };

    await fs.writeFile(
        'benchmark_results.json',
        JSON.stringify(jsonReport, null, 2)
    );

    // Markdown report
    let markdown = '# ChronoLattice Benchmark Results\n\n';
    markdown += `**Date:** ${new Date().toISOString()}\n`;
    markdown += `**Platform:** ${process.platform}\n`;
    markdown += `**Node:** ${process.version}\n\n`;
    markdown += '## Results\n\n';
    markdown += '| Benchmark | Operations | Duration | TPS | Memory (MB) | p50 | p95 | p99 |\n';
    markdown += '|-----------|------------|----------|-----|-------------|-----|-----|-----|\n';

    for (const result of results) {
        const tps = result.tps > 0 ? result.tps.toFixed(2) : 'N/A';
        const p50 = result.p50Latency ? `${result.p50Latency}ms` : 'N/A';
        const p95 = result.p95Latency ? `${result.p95Latency}ms` : 'N/A';
        const p99 = result.p99Latency ? `${result.p99Latency}ms` : 'N/A';

        markdown += `| ${result.name} | ${result.operations} | ${result.duration}ms | ${tps} | ${result.memoryDelta.toFixed(2)} | ${p50} | ${p95} | ${p99} |\n`;
    }

    await fs.writeFile('BENCHMARK_REPORT.md', markdown);

    console.log('\n✅ Reports generated:');
    console.log('  - benchmark_results.json');
    console.log('  - BENCHMARK_REPORT.md\n');
}
