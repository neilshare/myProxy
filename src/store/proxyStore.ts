import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { useNodeStore } from './nodeStore';
import { useSettingsStore } from './settingsStore';

export type ProxyMode = 'off' | 'system' | 'tun';

interface ProxyState {
    mode: ProxyMode;
    isConnected: boolean;
    activeNode: string | null;
    setMode: (mode: ProxyMode) => Promise<void>;
    setActiveNode: (nodeId: string) => Promise<void>;
    checkStatus: () => Promise<void>;
    _startProxy: (mode: ProxyMode, nodeId: string | null) => Promise<void>;
}

export const useProxyStore = create<ProxyState>((set, get) => ({
    mode: 'off',
    isConnected: false,
    activeNode: null,

    _startProxy: async (mode, nodeId) => {
        try {
            if (mode === 'off') {
                await invoke('stop_proxy');
                set({ isConnected: false });
                return;
            }

            // Get node config from nodeStore
            const nodes = useNodeStore.getState().nodes;
            const node = nodes.find(n => n.id === nodeId);

            if (!node) {
                console.warn("No active node selected!");
                // Still we might just start with direct
            }

            // Fallback direct outbound if no node selected
            const outboundNode = node?.config ? node.config : {
                type: "direct",
                tag: "proxy"
            };

            // Grab custom DNS settings and ports
            const settings = useSettingsStore.getState();

            await invoke('start_proxy', {
                mode,
                node_config: outboundNode,
                dns_config: {
                    remote: settings.dnsRemote,
                    local: settings.dnsLocal
                },
                port_config: {
                    socks: settings.socksPort,
                    mixed: settings.mixedPort,
                    allow_lan: settings.allowLan
                }
            });

            set({ isConnected: true });
        } catch (e) {
            console.error('Failed to start proxy:', e);
            set({ isConnected: false, mode: 'off' });
        }
    },

    setMode: async (mode) => {
        const { activeNode, _startProxy } = get();
        await _startProxy(mode, activeNode);
        set({ mode });
    },

    setActiveNode: async (nodeId) => {
        set({ activeNode: nodeId });
        const { mode, _startProxy } = get();
        if (mode !== 'off') {
            await _startProxy(mode, nodeId);
        }
    },

    checkStatus: async () => {
        // Fetch current UI status if needed
    }
}));
