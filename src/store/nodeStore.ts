import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';

export interface Node {
    id: string;
    name: string;
    type: string;
    delay?: number;
    config?: any;
}

interface NodeState {
    nodes: Node[];
    groups: string[];
    activeGroup: string;
    fetchNodes: () => Promise<void>;
    setActiveGroup: (group: string) => void;
    testLatency: (id: string) => Promise<void>;
    addSubscription: (url: string) => Promise<void>;
    deleteNode: (id: string) => void;
    addNodeFromUri: (uri: string) => Promise<boolean>;
}

export const useNodeStore = create<NodeState>((set, get) => ({
    nodes: [],
    groups: ['All'],
    activeGroup: 'All',

    fetchNodes: async () => {
        try {
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
        } catch (e) {
            console.error('Failed to fetch nodes', e);
        }
    },

    setActiveGroup: (group) => set({ activeGroup: group }),

    testLatency: async (id) => {
        const { nodes } = get();
        const node = nodes.find(n => n.id === id);

        if (!node || !node.config?.server) {
            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay: -1 } : n)
            }));
            return;
        }

        try {
            const delay = await invoke<number>('test_node_latency', {
                nodeId: id,
                server: node.config.server,
                port: node.config.server_port || 443
            });

            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay } : n)
            }));
        } catch (e) {
            console.error('Ping failed:', e);
            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay: -1 } : n)
            }));
        }
    },

    addSubscription: async (url) => {
        try {
            await invoke('add_subscription', { url });
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
            console.log('Added subscription:', url);
        } catch (e) {
            console.error('Failed to add subscription:', e);
            throw e;
        }
    },

    deleteNode: async (id) => {
        try {
            const proxyStore = (await import('./proxyStore')).useProxyStore.getState();
            if (proxyStore.activeNodeId === id) {
                if (proxyStore.isConnected) {
                    await proxyStore.toggleConnect();
                }
                await proxyStore.selectNode('');
            }

            await invoke('delete_node', { id });
            set((state) => ({
                nodes: state.nodes.filter((node) => node.id !== id),
            }));
        } catch (e) {
            console.error('Failed to delete node', e);
        }
    },

    addNodeFromUri: async (uri) => {
        const trimmed = uri.trim();
        if (trimmed.startsWith('vmess://') || trimmed.startsWith('vless://') ||
            trimmed.startsWith('ss://') || trimmed.startsWith('trojan://')) {
            try {
                await invoke('add_subscription', { url: trimmed });
                const result = await invoke<Node[]>('get_nodes');
                set({ nodes: result || [] });
                return true;
            } catch (e) {
                console.error('Failed to add node from URI:', e);
                return false;
            }
        }
        return false;
    },
}));

