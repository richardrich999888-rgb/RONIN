
import { Evaluator } from '../src/evaluator';
import { V, createContext, HistoryProvider, HLC, Value, DifferentiateExpr, IntegrateExpr } from '../src/types';

describe('Evaluator Novel Operators', () => {
    let evaluator: Evaluator;
    let mockHistory: HistoryProvider;

    beforeEach(() => {
        evaluator = new Evaluator();
        mockHistory = {
            getPreviousValue: async (key: string, before: HLC) => {
                if (key === 'temp') {
                    // Return value at T=10
                    return {
                        value: V.scalar(20),
                        clock: { wallTime: 10, logical: 0, nodeId: 'test' }
                    };
                }
                return undefined;
            },
            getValueAt: async () => undefined,
            getHistorySince: async (key: string, since: HLC) => {
                if (key === 'temp') {
                    return [
                        { clock: { wallTime: 0, logical: 0, nodeId: 'test' }, value: V.scalar(10) },
                        { clock: { wallTime: 10, logical: 0, nodeId: 'test' }, value: V.scalar(20) }
                    ];
                }
                return [];
            }
        };
    });

    test('should differentiate variable w.r.t causal time', async () => {
        const now = Date.now();
        const prevTime = now - 1000; // 1 second ago

        // Override mock for this test
        mockHistory.getPreviousValue = async (key: string, before: HLC) => {
            if (key === 'temp') {
                return {
                    value: V.scalar(20),
                    clock: { wallTime: prevTime, logical: 0, nodeId: 'test' }
                };
            }
            return undefined;
        };

        const ctx = createContext('test', { id: 'test', publicKey: '', claims: new Map() });
        ctx.history = mockHistory;
        ctx.clock = { wallTime: now, logical: 0, nodeId: 'test' };
        ctx.env.set('temp', V.scalar(30));

        const expr: DifferentiateExpr = { kind: 'differentiate', expr: { kind: 'variable', name: 'temp' }, variable: 't' };

        const result = await evaluator.evaluate(expr, ctx);

        // Delta V = 30 - 20 = 10
        // Delta T = (now_ish) - (now - 1000) ≈ 1000
        // Rate = 10 / 1000 = 0.01
        expect((result.value as any).value).toBeCloseTo(0.01, 1);
    });

    test('should integrate variable over causal history', async () => {
        const ctx = createContext('test', { id: 'test', publicKey: '', claims: new Map() });
        ctx.history = mockHistory;

        const expr: IntegrateExpr = { kind: 'integrate', expr: { kind: 'variable', name: 'temp' }, variable: 't' };

        const result = await evaluator.evaluate(expr, ctx);

        // Sum = 10 + 20 = 30
        expect(result.value).toEqual(V.scalar(30));
    });

    test('should return 0 differentiation if no history', async () => {
        const ctx = createContext('test', { id: 'test', publicKey: '', claims: new Map() });
        // No history provider
        ctx.clock = { wallTime: 20, logical: 0, nodeId: 'test' };
        ctx.env.set('temp', V.scalar(30));

        const expr: DifferentiateExpr = { kind: 'differentiate', expr: { kind: 'variable', name: 'temp' }, variable: 't' };

        const result = await evaluator.evaluate(expr, ctx);
        expect(result.value).toEqual(V.scalar(0));
    });
});
