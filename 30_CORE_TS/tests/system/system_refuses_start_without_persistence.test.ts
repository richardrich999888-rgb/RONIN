/**
 * KAIRON - System Boot Test
 * 
 * MANDATORY: System refuses to boot without persistence
 * 
 * This test becomes the tripwire that prevents regression forever.
 * 
 * © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED.
 */

import { PolicyVM } from '../../src/enforcement/policy/policy_vm';
import { IntelligenceGraph } from '../../src/sig/IntelligenceGraph';
import { AgentWallet } from '../../src/wallet/AgentWallet';
import { AgentWalletConfig } from '../../src/wallet/AgentWallet';

describe('System Refuses Start Without Persistence', () => {
    /**
     * Test: System refuses to boot without persistence
     * 
     * MANDATORY: This test prevents regression forever.
     * 
     * After Day 7, all components must require persistence.
     * This test ensures the system cannot start without it.
     * 
     * If this test ever fails, roll back immediately.
     * This is the regression kill-switch.
     */
    test('system_refuses_start_without_persistence', () => {
        // Attempt to start PolicyVM without persistence
        expect(() => {
            // @ts-ignore - Testing that constructor requires persistence
            new PolicyVM();
        }).toThrow('Persistence is mandatory');

        // Attempt to start PolicyVM with null persistence
        expect(() => {
            // @ts-ignore - Testing that constructor rejects null
            new PolicyVM(null);
        }).toThrow('Persistence is mandatory');

        // Attempt to start IntelligenceGraph without persistence
        expect(() => {
            // @ts-ignore - Testing that constructor requires persistence
            new IntelligenceGraph({});
        }).toThrow('Persistence is mandatory');

        // Attempt to start IntelligenceGraph with null persistence
        expect(() => {
            // @ts-ignore - Testing that constructor rejects null
            new IntelligenceGraph({}, null);
        }).toThrow('Persistence is mandatory');

        // Attempt to start AgentWallet without persistence
        expect(() => {
            const config: AgentWalletConfig = {
                walletId: 'wallet-1',
                ownerAddress: '0x123',
                ownerPublicKey: '0xabc'
            };
            // @ts-ignore - Testing that constructor requires persistence
            new AgentWallet(config);
        }).toThrow('Persistence is mandatory');

        // Attempt to start AgentWallet with null persistence
        expect(() => {
            const config: AgentWalletConfig = {
                walletId: 'wallet-1',
                ownerAddress: '0x123',
                ownerPublicKey: '0xabc'
            };
            // @ts-ignore - Testing that constructor rejects null
            new AgentWallet(config, null);
        }).toThrow('Persistence is mandatory');
    });
});
