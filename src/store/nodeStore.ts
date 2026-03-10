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
}

export const useNodeStore = create<NodeState>((set, get) => ({
    nodes: [],
    groups: ['All', 'Proxies', 'Direct', 'Reject'],
    activeGroup: 'All',

    fetchNodes: async () => {
        try {
            const result = await invoke<Node[]>('get_nodes');
            // Assuming result can be mapped into valid nodes at runtime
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
            // Since there's no get() initially in generic setup, let's fetchNodes via standard update
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
            console.log('Added subscription:', url);
        } catch (e) {
            console.error('Failed to add subscription:', e);
            throw e;
        }
    }
}));
