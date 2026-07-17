import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface RouteRule {
    id: string;
    type: string;
    match: string;
    policy: string;
}

export interface RuleSubscription {
    id: string;
    tag: string;
    url: string;
    policy: string;
    enabled: boolean;
}

export interface RoutingSettings {
    bypass_cn: boolean;
    bypass_lan: boolean;
    china_dns: boolean;
}

interface RuleState {
    rules: RouteRule[];
    ruleSubscriptions: RuleSubscription[];
    routingSettings: RoutingSettings;
    fetchRules: () => Promise<void>;
    saveRules: (rules: RouteRule[]) => Promise<void>;
    saveRuleSubscriptions: (subs: RuleSubscription[]) => Promise<void>;
    refreshSubscription: (tag: string, url: string) => Promise<void>;
    getRuleContent: (url: string) => Promise<string>;
    fetchRoutingSettings: () => Promise<void>;
    saveRoutingSettings: (settings: RoutingSettings) => Promise<void>;
}

export const useRuleStore = create<RuleState>((set, get) => ({
    rules: [],
    ruleSubscriptions: [],
    routingSettings: {
        bypass_cn: true,
        bypass_lan: true,
        china_dns: true,
    },

    fetchRules: async () => {
        try {
            const rules: RouteRule[] = await invoke('get_rules');
            const subs = await invoke<RuleSubscription[]>('get_rule_subscriptions').catch(() => [] as RuleSubscription[]);
            set({ rules: rules || [], ruleSubscriptions: subs || [] });
            await get().fetchRoutingSettings();
        } catch (e) {
            console.error('Failed to fetch rules', e);
        }
    },

    fetchRoutingSettings: async () => {
        try {
            const settings: RoutingSettings = await invoke('get_routing_settings');
            set({ routingSettings: settings });
        } catch (e) {
            console.error('Failed to fetch routing settings', e);
        }
    },

    saveRoutingSettings: async (newSettings) => {
        try {
            await invoke('save_routing_settings', { settings: newSettings });
            set({ routingSettings: newSettings });
        } catch (e) {
            console.error('Failed to save routing settings', e);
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

    saveRuleSubscriptions: async (newSubs) => {
        try {
            const canonical = await invoke<RuleSubscription[]>('save_rule_subscriptions', { subscriptions: newSubs });
            set({ ruleSubscriptions: canonical });
        } catch (e) {
            console.error('Failed to save rule subscriptions', e);
            throw e;
        }
    },

    refreshSubscription: async (tag, url) => {
        try {
            await invoke('refresh_rule_subscription', { tag, url });
        } catch (e) {
            console.error('Failed to refresh rule subscription', e);
            throw e;
        }
    },

    getRuleContent: async (url) => {
        try {
            return await invoke<string>('get_rule_set_content', { url });
        } catch (e: unknown) {
            console.error('Failed to get rule content', e);
            return `Error: ${String(e)}`;
        }
    },
}));
