import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { useLogStore } from './logStore';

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
    pingAll: () => Promise<void>;
    pingNodes: (ids: string[]) => Promise<void>;
    deleteNodes: (ids: string[]) => Promise<void>;
}

export const useNodeStore = create<NodeState>((set, get) => ({
    nodes: [],
    groups: ['All'],
    activeGroup: 'All',

    fetchNodes: async () => {
        try {
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
            useLogStore.getState().addOperationLog('节点列表已加载', 
                `共 ${result?.length || 0} 个节点`);
        } catch (e) {
            console.error('Failed to fetch nodes', e);
            useLogStore.getState().addErrorLog('加载节点列表失败', String(e));
        }
    },

    setActiveGroup: (group) => {
        set({ activeGroup: group });
        useLogStore.getState().addOperationLog(`已切换到节点组: ${group}`);
    },

    testLatency: async (id) => {
        const { nodes } = get();
        const node = nodes.find(n => n.id === id);
        const logStore = useLogStore.getState();

        if (!node || !node.config?.server) {
            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay: -1 } : n)
            }));
            logStore.addErrorLog('延迟测试失败', 
                `节点 ${node?.name || id} 配置不完整`);
            return;
        }

        logStore.addOperationLog(`正在测试节点延迟: ${node.name}`, 
            `服务器: ${node.config.server}:${node.config.server_port || 443}`);

        try {
            const delay = await invoke<number>('test_node_latency', {
                nodeId: id,
                server: node.config.server,
                port: node.config.server_port || 443
            });

            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay } : n)
            }));
            logStore.addOperationLog(`节点延迟测试完成: ${node.name}`, 
                `延迟: ${delay}ms`);
        } catch (e) {
            console.error('Ping failed:', e);
            set((state) => ({
                nodes: state.nodes.map((n: Node) => n.id === id ? { ...n, delay: -1 } : n)
            }));
            logStore.addErrorLog('延迟测试失败', 
                `节点 ${node.name}: ${String(e)}`);
        }
    },

    addSubscription: async (url) => {
        const logStore = useLogStore.getState();
        logStore.addOperationLog('正在添加订阅...', `URL: ${url}`);

        try {
            await invoke('add_subscription', { url });
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
            logStore.addOperationLog('订阅添加成功', 
                `新增 ${result?.length || 0} 个节点`);
        } catch (e) {
            console.error('Failed to add subscription:', e);
            logStore.addErrorLog('订阅添加失败', String(e));
            throw e;
        }
    },

    deleteNode: async (id) => {
        const { nodes } = get();
        const node = nodes.find(n => n.id === id);
        const logStore = useLogStore.getState();

        try {
            const proxyStore = (await import('./proxyStore')).useProxyStore.getState();
            if (proxyStore.activeNodeId === id) {
                if (proxyStore.isConnected) {
                    logStore.addOperationLog('删除节点前先断开连接');
                    await proxyStore.toggleConnect();
                }
                await proxyStore.selectNode('');
            }

            await invoke('delete_node', { id });
            set((state) => ({
                nodes: state.nodes.filter((node) => node.id !== id),
            }));
            logStore.addOperationLog(`节点已删除: ${node?.name || id}`);
        } catch (e) {
            console.error('Failed to delete node', e);
            logStore.addErrorLog('删除节点失败', String(e));
        }
    },

    addNodeFromUri: async (uri) => {
        const trimmed = uri.trim();
        if (!trimmed) return false;

        const logStore = useLogStore.getState();
        logStore.addOperationLog('正在从URI添加节点...', 
            `URI前缀: ${uri.split('://')[0]}://`);

        try {
            await invoke('add_subscription', { url: trimmed });
            const result = await invoke<Node[]>('get_nodes');
            set({ nodes: result || [] });
            logStore.addOperationLog('节点添加成功', `从URI导入`);
            return true;
        } catch (e) {
            console.error('Failed to add node from URI:', e);
            logStore.addErrorLog('从URI添加节点失败', String(e));
            return false;
        }
    },

    pingAll: async () => {
        const { nodes, testLatency } = get();
        const logStore = useLogStore.getState();

        logStore.addOperationLog('开始批量延迟测试', 
            `测试 ${nodes.length} 个节点`);

        // Ping all nodes in parallel (limited by browser/os if too many, but usually fine for < 100)
        await Promise.all(nodes.map(node => testLatency(node.id)));

        logStore.addOperationLog('批量延迟测试完成');
    },
    
    pingNodes: async (ids) => {
        const { testLatency } = get();
        const logStore = useLogStore.getState();
        logStore.addOperationLog(`开始批量测试 ${ids.length} 个指定的节点`);
        await Promise.all(ids.map(id => testLatency(id)));
        logStore.addOperationLog('指定节点批量测速完成');
    },

    deleteNodes: async (ids) => {
        const { deleteNode } = get();
        const logStore = useLogStore.getState();
        logStore.addOperationLog(`正在批量删除 ${ids.length} 个节点`);
        
        // Sequence to avoid potential state race conditions with active node switching
        for (const id of ids) {
            await deleteNode(id);
        }
        
        logStore.addOperationLog('批量删除节点完成');
    },
}));

