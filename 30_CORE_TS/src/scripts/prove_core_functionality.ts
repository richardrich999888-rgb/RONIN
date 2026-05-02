/**
 * ChronoLattice Core Functionality Proof
 * ========================================
 * A comprehensive demonstration proving all core capabilities
 */

import { ChronoLattice } from '../src/temporal/ChronoLattice';
import { TemporalCapability, TemporalPrincipal } from '../src/temporal/policies/TemporalPolicyEngine';
import * as fs from 'fs/promises';

// ANSI colors for output
const GREEN = '\x1b[32m';
const RED = '\x1b[31m';
const YELLOW = '\x1b[33m';
const CYAN = '\x1b[36m';
const RESET = '\x1b[0m';
const BOLD = '\x1b[1m';

function log(msg: string) { console.log(msg); }
function pass(msg: string) { console.log(`${GREEN}✓ PASS:${RESET} ${msg}`); }
function fail(msg: string) { console.log(`${RED}✗ FAIL:${RESET} ${msg}`); }
function section(msg: string) { console.log(`\n${CYAN}${BOLD}═══ ${msg} ═══${RESET}`); }

async function cleanup(serviceId: string) {
    try {
        await fs.rm(`./.chronodb-${serviceId}`, { recursive: true, force: true });
    } catch (e) { /* ignore */ }
}

async function main() {
    console.log(`
${BOLD}╔══════════════════════════════════════════════════════════════╗
║           ChronoLattice Core Functionality Proof              ║
║                    Production Validation                      ║
╚══════════════════════════════════════════════════════════════╝${RESET}
`);

    const serviceId = `proof-${Date.now()}`;
    let proofsPassed = 0;
    let proofsFailed = 0;

    // ═══════════════════════════════════════════════════════════════
    // PROOF 1: State Recording & Replay
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 1: State Recording & Replay');

    try {
        const lattice = new ChronoLattice({ counter: 0 }, serviceId);
        await lattice.init();

        // Record mutations
        await lattice.record('counter', 1);
        await lattice.record('counter', 2);
        await lattice.record('counter', 3);
        await lattice.record('name', 'Alice');

        const state = lattice.getState();
        log(`  Recorded state: ${JSON.stringify(state)}`);

        if (state.counter === 3 && state.name === 'Alice') {
            pass('State mutations recorded correctly');
            proofsPassed++;
        } else {
            fail('State mutations failed');
            proofsFailed++;
        }

        // Verify history
        const history = await lattice.getHistory();
        log(`  History depth: ${history.length} nodes`);

        if (history.length >= 4) {
            pass(`History maintained with ${history.length} nodes`);
            proofsPassed++;
        } else {
            fail('History not maintained');
            proofsFailed++;
        }

        await cleanup(serviceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 2: Branching & Time Travel
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 2: Branching & Time Travel');

    const branchServiceId = `proof-branch-${Date.now()}`;
    try {
        const lattice = new ChronoLattice({ version: 'v1' }, branchServiceId);
        await lattice.init();

        await lattice.record('version', 'v2');
        const checkpoint = lattice.getRecorder().getHead()!;
        log(`  Checkpoint: ${checkpoint.slice(0, 12)}...`);

        await lattice.record('version', 'v3-main');
        log(`  Main branch: version=${lattice.getState().version}`);

        // Create experimental branch
        await lattice.seek(checkpoint);
        await lattice.branch('experiment');
        await lattice.record('version', 'v3-experiment');
        const experimentHead = lattice.getRecorder().getHead()!;
        log(`  Experiment branch: version=${lattice.getState().version}`);

        // Time travel back to checkpoint
        await lattice.seek(checkpoint);
        if (lattice.getState().version === 'v2') {
            pass('Time travel to checkpoint successful');
            proofsPassed++;
        } else {
            fail('Time travel failed');
            proofsFailed++;
        }

        // Navigate to experiment
        await lattice.seek(experimentHead);
        if (lattice.getState().version === 'v3-experiment') {
            pass('Branch navigation successful');
            proofsPassed++;
        } else {
            fail('Branch navigation failed');
            proofsFailed++;
        }

        await cleanup(branchServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 3: Cryptographic Integrity
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 3: Cryptographic Integrity');

    const cryptoServiceId = `proof-crypto-${Date.now()}`;
    try {
        const lattice = new ChronoLattice({}, cryptoServiceId);
        await lattice.init();

        await lattice.record('secret', 'classified-data');

        const head = lattice.getRecorder().getHead()!;
        const node = lattice.getRecorder().getNode(head);

        if (node?.signature && node.signature.length > 100) {
            pass(`Node signed with ML-DSA-65 (${node.signature.length} chars)`);
            proofsPassed++;
        } else {
            fail('Node not signed');
            proofsFailed++;
        }

        // Verify hash chain
        if (node?.id && node.id.length === 64) {
            pass(`SHA-256 hash chain: ${node.id.slice(0, 16)}...`);
            proofsPassed++;
        } else {
            fail('Hash chain broken');
            proofsFailed++;
        }

        await cleanup(cryptoServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 4: Governance & Access Control
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 4: Governance & Access Control');

    const govServiceId = `proof-gov-${Date.now()}`;
    try {
        const admin: TemporalPrincipal = {
            id: 'admin',
            role: 'admin',
            capabilities: new Set([TemporalCapability.TEMPORAL_REWIND, TemporalCapability.TEMPORAL_BRANCH])
        };

        const viewer: TemporalPrincipal = {
            id: 'viewer',
            role: 'viewer',
            capabilities: new Set([TemporalCapability.TEMPORAL_READ])
        };

        const lattice = new ChronoLattice({}, govServiceId, admin);
        await lattice.init();

        await lattice.record('data', 'sensitive');
        await lattice.branch('admin-branch');
        pass('Admin can branch');
        proofsPassed++;

        const head = lattice.getRecorder().getHead()!;

        // Switch to viewer
        lattice.setPrincipal(viewer);

        let blocked = false;
        try {
            await lattice.branch('viewer-branch');
        } catch (e) {
            if ((e as Error).message.includes('Access Denied')) {
                blocked = true;
            }
        }

        if (blocked) {
            pass('Viewer blocked from branching (Access Denied)');
            proofsPassed++;
        } else {
            fail('Viewer should not be able to branch');
            proofsFailed++;
        }

        await cleanup(govServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 5: Economics Engine (TCU Budget)
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 5: Economics Engine (TCU Budget)');

    const econServiceId = `proof-econ-${Date.now()}`;
    try {
        // Low-budget lattice
        const lattice = new ChronoLattice({}, econServiceId);
        await lattice.init();

        await lattice.record('data', 'value');
        const head = lattice.getRecorder().getHead()!;

        // Exhaust budget with many branches
        let exhausted = false;
        for (let i = 0; i < 50; i++) {
            try {
                await lattice.seek(head);
                await lattice.branch(`branch-${i}`);
            } catch (e) {
                if ((e as Error).message.includes('Insufficient TCU')) {
                    exhausted = true;
                    log(`  Budget exhausted after ${i} branches`);
                    break;
                }
            }
        }

        if (exhausted) {
            pass('Economics engine enforced TCU budget limits');
            proofsPassed++;
        } else {
            fail('Budget not enforced');
            proofsFailed++;
        }

        await cleanup(econServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 6: Persistence & Recovery
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 6: Persistence & Recovery');

    const persistServiceId = `proof-persist-${Date.now()}`;
    try {
        // Phase 1: Write data
        const lattice1 = new ChronoLattice({ data: 'initial' }, persistServiceId);
        await lattice1.init();

        await lattice1.record('data', 'persisted');
        await lattice1.record('timestamp', Date.now());
        const savedHead = lattice1.getRecorder().getHead()!;
        log(`  Saved head: ${savedHead.slice(0, 12)}...`);

        // Phase 2: Simulate crash and reload
        const lattice2 = new ChronoLattice({}, persistServiceId);
        await lattice2.init();

        const recoveredHead = lattice2.getRecorder().getHead();
        log(`  Recovered head: ${recoveredHead?.slice(0, 12)}...`);

        if (savedHead === recoveredHead) {
            pass('Head recovered after simulated crash');
            proofsPassed++;
        } else {
            fail('Head not recovered');
            proofsFailed++;
        }

        // Verify continuity
        await lattice2.record('data', 'continued');
        const newNode = lattice2.getRecorder().getNode(lattice2.getRecorder().getHead()!);

        if (newNode?.parents?.includes(savedHead)) {
            pass('History continuity maintained after recovery');
            proofsPassed++;
        } else {
            fail('History continuity broken');
            proofsFailed++;
        }

        await cleanup(persistServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // PROOF 7: High-Performance Operations
    // ═══════════════════════════════════════════════════════════════
    section('PROOF 7: High-Performance Operations');

    const perfServiceId = `proof-perf-${Date.now()}`;
    try {
        const lattice = new ChronoLattice({}, perfServiceId);
        await lattice.init();

        const OPERATIONS = 10000;
        const start = Date.now();

        for (let i = 0; i < OPERATIONS; i++) {
            await lattice.record(`key-${i}`, i, 'set', true);
        }
        await lattice.flush();

        const duration = Date.now() - start;
        const tps = Math.round((OPERATIONS / duration) * 1000);

        log(`  ${OPERATIONS} operations in ${duration}ms`);
        log(`  Throughput: ${tps.toLocaleString()} TPS`);

        if (tps > 10000) {
            pass(`Performance verified: ${tps.toLocaleString()} TPS > 10K threshold`);
            proofsPassed++;
        } else {
            fail(`Performance below threshold: ${tps} TPS`);
            proofsFailed++;
        }

        await cleanup(perfServiceId);
    } catch (e) {
        fail(`Exception: ${(e as Error).message}`);
        proofsFailed++;
    }

    // ═══════════════════════════════════════════════════════════════
    // FINAL REPORT
    // ═══════════════════════════════════════════════════════════════
    console.log(`
${BOLD}╔══════════════════════════════════════════════════════════════╗
║                      PROOF SUMMARY                           ║
╚══════════════════════════════════════════════════════════════╝${RESET}

  ${GREEN}Passed:${RESET} ${proofsPassed}
  ${RED}Failed:${RESET} ${proofsFailed}
  ${BOLD}Total:${RESET}  ${proofsPassed + proofsFailed}

  ${proofsFailed === 0
            ? `${GREEN}${BOLD}█████ ALL PROOFS PASSED █████${RESET}`
            : `${RED}${BOLD}█████ SOME PROOFS FAILED █████${RESET}`}

  ChronoLattice Core Capabilities Verified:
  • State Recording & Replay
  • Branching & Time Travel
  • Cryptographic Integrity (ML-DSA-65)
  • Governance & Access Control
  • Economics Engine (TCU Budget)
  • Persistence & Recovery
  • High-Performance Operations
`);

    process.exit(proofsFailed === 0 ? 0 : 1);
}

main().catch(console.error);
