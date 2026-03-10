import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface RouteRule {
    id: string;
    type: string;
    match: string;
    policy: string;
}

interface RuleState {
    rules: RouteRule[];
    fetchRules: () => Promise<void>;
    saveRules: (rules: RouteRule[]) => Promise<void>;
}

export const useRuleStore = create<RuleState>((set) => ({
    rules: [],

    fetchRules: async () => {
        try {
            const rules: RouteRule[] = await invoke('get_rules');
            set({ rules: rules || [] });
        } catch (e) {
            console.error('Failed to fetch rules', e);
        }
    },

    saveRules: async (newRules) => {
        try {
            await invoke('save_rules', { rules: newRules });
            set({ rules: newRules });
        } catch (e) {
            console.error('Failed to save rules', e);
            throw e;
        }
    },
}));
