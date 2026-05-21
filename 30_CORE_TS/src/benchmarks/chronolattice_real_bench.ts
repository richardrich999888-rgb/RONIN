
import { ChronoLattice } from '../temporal/ChronoLattice'; // No extension for CJS
import * as fs from 'fs';
import * as path from 'path';

async function runBenchmark() {
    console.log('Starting ChronoLattice REAL Benchmark (CJS Mode)...');

    const dbPath = './.chronodb-bench-node';
    // Cleanup previous run
    if (fs.existsSync(dbPath)) {
        fs.rmSync(dbPath, { recursive: true, force: true });
    }

    const lattice = new ChronoLattice({}, 'bench-node');
    await lattice.init();

    const ITERATIONS = 10000;
    const start = Date.now();

    console.log(`Executing ${ITERATIONS} real operations (Hashing + Persistence)...`);

    for (let i = 0; i < ITERATIONS; i++) {
        // Record operation - this triggers SHA-256 and creating ChronoNode objects
        await lattice.record('counter', i, 'set', false);

        if (i % 1000 === 0) {
            await lattice.flush();
            // Prune memory
            const recorder = lattice.getRecorder();
            // @ts-ignore
            if (recorder.prune) recorder.prune(false);
        }
    }

    await lattice.flush();

    const duration = Date.now() - start;
    const opsPerSec = (ITERATIONS / duration) * 1000;

    console.log('\n\n--- BENCHMARK RESULTS ---');
    console.log(`Throughput:       ${opsPerSec.toFixed(2)} ops/sec`);

    const getDirSize = (dirPath: string) => {
        let size = 0;
        if (fs.existsSync(dirPath)) {
            const files = fs.readdirSync(dirPath);
            for (const i of files) {
                const fullPath = path.join(dirPath, i);
                const stats = fs.statSync(fullPath);
                if (stats.isDirectory()) {
                    size += getDirSize(fullPath);
                } else {
                    size += stats.size;
                }
            }
        }
        return size;
    };

    const finalDbPath = path.resolve(process.cwd(), '.chronodb-bench-node');
    const diskUsage = getDirSize(finalDbPath);
    console.log(`Disk Usage:       ${(diskUsage / 1024 / 1024).toFixed(2)} MB`);
    console.log('-------------------------');
}

runBenchmark().catch(console.error);
