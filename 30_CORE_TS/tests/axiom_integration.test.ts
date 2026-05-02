/**
 * KAIRON Core - AXIOM Integration Test
 * Verifies that AXIOM Bridge works correctly within HardwareManager
 */

import { HardwareManager } from '../src/hardware/hardware_manager';
import { AxiomBridge } from '../src/axiom/bridge';
import { AxiomExpr } from '../src/axiom';

describe('AXIOM Integration (via HardwareManager)', () => {
    let hw: HardwareManager;

    beforeEach(async () => {
        hw = new HardwareManager({
            axiom: { enabled: true }
        });
        await hw.initialize();
    });

    test('should initialize AXIOM bridge', () => {
        const caps = hw.getCapabilities();
        expect(caps.axiom).toBe(true);
        expect(hw.getAxiom()).toBeInstanceOf(AxiomBridge);
    });

    test('should execute AXIOM expressions through bridge', () => {
        const axiom = hw.getAxiom();
        if (!axiom) throw new Error('AXIOM not initialized');

        // Expr: 10 + 20
        const expr: AxiomExpr = {
            kind: 'apply',
            function: 'add',
            args: [
                { kind: 'constant', value: { type: 'int', value: BigInt(10) } },
                { kind: 'constant', value: { type: 'int', value: BigInt(20) } }
            ]
        };

        const result = axiom.execute(expr);
        expect(result).toEqual({ type: 'int', value: BigInt(30) });
    });

    test('should cache results', () => {
        const axiom = hw.getAxiom();
        if (!axiom) throw new Error('AXIOM not initialized');

        const expr: AxiomExpr = {
            kind: 'constant', 
            value: { type: 'string', value: 'test-cache' }
        };

        // First execution
        axiom.execute(expr);
        const initialStats = axiom.getStats();
        expect(initialStats.cacheSize).toBeGreaterThan(0);

        // Second execution (should hit cache - implementation detail of bridge simulation)
        axiom.execute(expr);
        const finalStats = axiom.getStats();
        expect(finalStats.cacheSize).toBe(initialStats.cacheSize); // Size shouldn't grow
    });
});
