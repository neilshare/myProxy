import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { useNodeStore } from './nodeStore';

export type ProxyMode = 'off' | 'system' | 'tun' | 'rule';

interface ProxyState {
    isConnected: boolean;
    mode: string;
    activeNodeId: string;
    recentNodes: string[];
    fetchProxyState: () => Promise<void>;
    setMode: (mode: string) => Promise<void>;
    selectNode: (nodeId: string) => Promise<void>;
    toggleConnect: () => Promise<void>;
}

export const useProxyStore = create<ProxyState>((set, get) => ({
    isConnected: false,
    mode: 'rule',
    activeNodeId: '',
    recentNodes: [],

    fetchProxyState: async () => {
        try {
            const state: any = await invoke('get_proxy_state');
            set({
                activeNodeId: state.active_node_id || '',
                mode: state.mode || 'rule'
            });
        } catch (e) {
            console.error('Failed to fetch proxy state', e);
        }
    },

    setMode: async (mode) => {
        set({ mode });
        const { activeNodeId } = get();
        await invoke('save_proxy_state', { nodeId: activeNodeId, mode });
    },

    selectNode: async (nodeId) => {
        const { mode } = get();
        set({ activeNodeId: nodeId });
        await invoke('save_proxy_state', { nodeId, mode });
    },

    toggleConnect: async () => {
        const { isConnected, mode, activeNodeId } = get();

        try {
            if (isConnected) {
                await invoke('stop_proxy');
                set({ isConnected: false });
            } else {
                // Get node config from nodeStore
                const nodes = useNodeStore.getState().nodes;
                const node = nodes.find(n => n.id === activeNodeId);

                // Get dynamic config from backend
                const appConfig: any = await invoke('get_app_config');
                const dnsConfig = {};
                const portConfig = appConfig.default_ports;

                await invoke('start_proxy', {
                    mode,
                    nodeConfig: node ? node.config : {},
                    dnsConfig,
                    portConfig
                });
                set({ isConnected: true });
            }
        } catch (e) {
            console.error('Connection failed', e);
            set({ isConnected: false });
            throw e;
        }
    },
}));
