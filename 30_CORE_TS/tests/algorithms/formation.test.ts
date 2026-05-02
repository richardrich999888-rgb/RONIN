// using jest globals
import { HLC } from '../../src/core/types';
import {
    createFormation,
    claimSlot,
    getAvailableSlots
} from '../../src/algorithms/formation-assignment';
import { AuthenticatedHLCService, MockPQCProvider } from '../../src/crypto/authenticated-hlc';

describe('Byzantine-Tolerant Formation Assignment', () => {
    const hlc = new HLC('drone-1');
    const crypto = new MockPQCProvider();

    describe('Consensus-Free Claiming', () => {
        it('should claim empty slot successfully', async () => {
            const ts = hlc.now();
            const formation = createFormation('squad-alpha', 'wedge', 5, ts);

            const keyPair = await crypto.generateKeyPair('ML-DSA-65');
            const authHlc = {
                ...hlc.now(),
                signature: new Uint8Array(64), // Mock signature
                signerKeyId: 'k1'
            };

            const result = claimSlot(formation, 'slot-0', 'drone-1', authHlc as any);

            expect(result.success).toBe(true);
            expect(result.formation.assignments.get('slot-0')?.agentId).toBe('drone-1');
        });

        it('should correctly identify available slots', async () => {
            const ts = hlc.now();
            const formation = createFormation('squad-beta', 'line', 3, ts);
            // 3 slots total

            const available = getAvailableSlots(formation);
            expect(available.length).toBe(3);
        });
    });
});
