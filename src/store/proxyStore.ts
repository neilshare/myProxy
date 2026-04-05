import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { useNodeStore } from './nodeStore';
import { useLogStore } from './logStore';

export type ProxyMode = 'off' | 'system' | 'tun' | 'rule';

interface ProxyState {
    isConnected: boolean;
    isConnecting: boolean;
    mode: string;
    globalProxy: boolean;
    activeNodeId: string;
    recentNodes: string[];
    lastError: string | null;
    isHealthy: boolean;
    lastHealthCheck: Date | null;
    fetchProxyState: () => Promise<void>;
    setMode: (mode: string) => Promise<void>;
    toggleGlobalProxy: (global: boolean) => Promise<void>;
    selectNode: (nodeId: string) => Promise<void>;
    toggleConnect: () => Promise<void>;
    clearError: () => void;
    checkProxyHealth: () => Promise<void>;
    startHealthCheck: () => void;
    stopHealthCheck: () => void;
    lastHealthStatus: boolean | null; // R-6: track status changes to avoid log flooding
}

let healthCheckInterval: ReturnType<typeof setInterval> | null = null;

export const useProxyStore = create<ProxyState>((set, get) => ({
    isConnected: false,
    isConnecting: false,
    mode: 'rule',
    globalProxy: false,
    activeNodeId: '',
    recentNodes: [],
    lastError: null,
    isHealthy: false,
    lastHealthCheck: null,
    lastHealthStatus: null,

    fetchProxyState: async () => {
        try {
            const state: any = await invoke('get_proxy_state');
            set({
                activeNodeId: state.active_node_id || '',
                mode: state.mode || 'rule',
                globalProxy: state.global_proxy || false,
            });
            useLogStore.getState().addOperationLog('代理状态已加载', 
                `节点: ${state.active_node_id}, 模式: ${state.mode}, 全局代理: ${state.global_proxy}`);
        } catch (e) {
            console.error('Failed to fetch proxy state', e);
            useLogStore.getState().addErrorLog('加载代理状态失败', String(e));
        }
    },

    setMode: async (mode) => {
        const { isConnected, activeNodeId, globalProxy } = get();
        const logStore = useLogStore.getState();

        // 1. Update state and persist
        set({ mode });
        await invoke('save_proxy_state', { nodeId: activeNodeId, mode, globalProxy });
        logStore.addOperationLog(`代理模式已切换为: ${mode}`);

        // 2. If connected, restart engine to apply new mode
        if (isConnected) {
            logStore.addOperationLog('模式切换中，正在重启代理引擎...');
            try {
                const nodeId = activeNodeId;
                const appConfig: any = await invoke('get_app_config');
                
                await invoke('restart_proxy', {
                    mode,
                    nodeId,
                    dnsConfig: {},
                    portConfig: appConfig.default_ports
                });
                
                // Sync settings after restart
                await invoke('update_proxy_settings', { nodeId, globalProxy });
                logStore.addOperationLog('代理模式切换完成');
            } catch (e) {
                logStore.addErrorLog('模式切换失败', String(e));
                set({ isConnected: false }); // Force disconnect on failure
            }
        }
    },

    toggleGlobalProxy: async (globalProxy) => {
        const { mode, isConnected, activeNodeId } = get();
        const logStore = useLogStore.getState();

        set({ globalProxy });
        await invoke('save_proxy_state', { nodeId: activeNodeId, mode, globalProxy });
        logStore.addOperationLog(`全局代理已${globalProxy ? '启用' : '禁用'}`);

        if (isConnected) {
            logStore.addOperationLog('正在通过 API 热重载全局代理设置...');
            try {
                await invoke('update_proxy_settings', {
                    nodeId: activeNodeId,
                    globalProxy
                });
                logStore.addOperationLog('全局代理设置已热重载');
            } catch (e) {
                logStore.addErrorLog('全局代理设置热重载失败，正在尝试全量重启...', String(e));
                // Fallback to restart if API fails
                try {
                    const appConfig: any = await invoke('get_app_config');
                    await invoke('restart_proxy', {
                        mode,
                        nodeId: activeNodeId,
                        dnsConfig: {},
                        portConfig: appConfig.default_ports
                    });
                    logStore.addOperationLog('全量重启完成');
                } catch (restartErr) {
                    logStore.addErrorLog('全量重启也失败了', String(restartErr));
                    set({ isConnected: false });
                }
            }
        }
    },

    selectNode: async (nodeId) => {
        const { mode, globalProxy, isConnected } = get();
        const nodes = useNodeStore.getState().nodes;
        const selectedNode = nodes.find(n => n.id === nodeId);
        const logStore = useLogStore.getState();

        if (!selectedNode) {
            logStore.addErrorLog('选择节点失败', '未找到指定节点');
            return;
        }

        // 1. Update state and persist
        set({ activeNodeId: nodeId });
        await invoke('save_proxy_state', { nodeId, mode, globalProxy });
        logStore.addOperationLog(`已选择节点: ${selectedNode.name}`, 
            `类型: ${selectedNode.type}, ID: ${nodeId}`);

        // 2. If connected, hot-reload node via API
        if (isConnected) {
            logStore.addOperationLog('正在通过 API 热切换节点...');
            try {
                await invoke('update_proxy_settings', {
                    nodeId,
                    globalProxy
                });
                logStore.addOperationLog('节点已成功热切换');
            } catch (e) {
                logStore.addErrorLog('节点热切换失败，正在尝试全量重启...', String(e));
                // Fallback to restart
                try {
                    const appConfig: any = await invoke('get_app_config');
                    await invoke('restart_proxy', {
                        mode,
                        nodeId,
                        dnsConfig: {},
                        portConfig: appConfig.default_ports
                    });
                    logStore.addOperationLog('全量重启完成');
                } catch (restartErr) {
                    logStore.addErrorLog('全量重启也失败了', String(restartErr));
                    set({ isConnected: false });
                }
            }
        }
    },

    toggleConnect: async () => {
        const { isConnected, activeNodeId, mode, globalProxy } = get();
        const logStore = useLogStore.getState();
        set({ lastError: null });

        if (!isConnected) {
            // Get node config from nodeStore
            const nodes = useNodeStore.getState().nodes;
            const selectedNode = nodes.find(n => n.id === activeNodeId);

            if (!selectedNode) {
                const errMsg = "No node selected. Please select a node before connecting.";
                set({ lastError: errMsg });
                logStore.addErrorLog('连接失败', '未选择节点');
                return;
            }

            set({ isConnecting: true });
            logStore.addOperationLog('正在连接代理...', 
                `节点: ${selectedNode.name}, 模式: ${mode}`);

            try {
                const appConfig: any = await invoke('get_app_config');
                const dnsConfig = {};
                const portConfig = appConfig.default_ports;

                await invoke('start_proxy', {
                    mode,
                    nodeId: activeNodeId,
                    dnsConfig,
                    portConfig
                });

                // Important: Sync the runtime settings (node and global mode) immediately after start
                await invoke('update_proxy_settings', {
                    nodeId: activeNodeId,
                    globalProxy
                });

                set({ isConnected: true });
                logStore.addOperationLog('代理连接成功');
                // 启动健康检查
                get().startHealthCheck();
            } catch (err: any) {
                console.error('Connection failed', err);
                set({ isConnected: false, lastError: String(err) });
                logStore.addErrorLog('代理连接失败', String(err));
            } finally {
                set({ isConnecting: false });
            }
        } else {
            logStore.addOperationLog('正在断开代理...');
            try {
                // 停止健康检查
                get().stopHealthCheck();
                await invoke('stop_proxy');
                set({ isConnected: false, isHealthy: false });
                logStore.addOperationLog('代理已断开');
            } catch (err) {
                console.error('Disconnection failed', err);
                set({ lastError: String(err) });
                logStore.addErrorLog('断开代理失败', String(err));
            }
        }
    },

    clearError: () => set({ lastError: null }),

    checkProxyHealth: async () => {
        const { isConnected } = get();
        if (!isConnected) {
            set({ isHealthy: false, lastHealthCheck: new Date() });
            get().stopHealthCheck();
            return;
        }

        try {
            const result: any = await invoke('check_proxy_health');
            const nowHealthy = result.healthy;
            
            // R-6: Only log on status change to avoid flooding
            if (get().lastHealthStatus !== nowHealthy) {
                const logStore = useLogStore.getState();
                if (nowHealthy) {
                    logStore.addOperationLog('代理服务健康检查通过');
                } else {
                    logStore.addErrorLog('代理服务健康检查失败', result.message);
                }
                set({ 
                    isHealthy: nowHealthy, 
                    lastHealthCheck: new Date(),
                    lastHealthStatus: nowHealthy 
                });
            } else {
                set({ 
                    isHealthy: nowHealthy, 
                    lastHealthCheck: new Date() 
                });
            }
        } catch (e) {
            console.error('Failed to check proxy health', e);
            // R-6: Only log error transition
            if (get().lastHealthStatus !== false) {
                const logStore = useLogStore.getState();
                logStore.addErrorLog('代理服务健康检查出错', String(e));
                set({ 
                    isHealthy: false, 
                    lastHealthCheck: new Date(),
                    lastHealthStatus: false
                });
            } else {
                set({ 
                    isHealthy: false, 
                    lastHealthCheck: new Date() 
                });
            }
        }
    },

    startHealthCheck: () => {
        const { isConnected } = get();
        if (!isConnected || healthCheckInterval) return;

        // 立即执行一次健康检查
        get().checkProxyHealth();

        // 每30秒执行一次健康检查
        healthCheckInterval = setInterval(() => {
            get().checkProxyHealth();
        }, 30000);
    },

    stopHealthCheck: () => {
        if (healthCheckInterval) {
            clearInterval(healthCheckInterval);
            healthCheckInterval = null;
        }
        set({ lastHealthStatus: null });
    },
}));
