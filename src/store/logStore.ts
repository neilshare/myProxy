import { create } from 'zustand';

export const LogLevel = {
    DEBUG: 'DEBUG',
    INFO: 'INFO',
    WARN: 'WARN',
    ERROR: 'ERROR',
    FATAL: 'FATAL'
} as const;
export type LogLevel = typeof LogLevel[keyof typeof LogLevel];

export const LogSource = {
    ENGINE: 'engine',      // sing-box引擎日志
    FRONTEND: 'frontend',  // 前端操作日志
    BACKEND: 'backend',    // 后端命令日志
    SYSTEM: 'system'       // 系统事件日志
} as const;
export type LogSource = typeof LogSource[keyof typeof LogSource];

export interface LogEntry {
    id: string;
    time: string;
    level: LogLevel;
    source: LogSource;
    message: string;
    details?: string;       // 详细信息，如错误堆栈
    context?: Record<string, unknown>; // 上下文信息
}

interface LogState {
    logs: LogEntry[];
    maxEntries: number;
    addLog: (entry: LogEntry | LogEntry[]) => void;
    addOperationLog: (operation: string, details?: string) => void;
    addErrorLog: (error: string, details?: string) => void;
    clearLogs: () => void;
    exportLogs: () => string;
    setMaxEntries: (maxEntries: number) => void;
}

export const useLogStore = create<LogState>((set, get) => ({
    logs: [],
    maxEntries: 1000,

    addLog: (entryOrArray) => set((state) => {
        const maxEntries = state.maxEntries || 1000;
        const newEntries = Array.isArray(entryOrArray) ? entryOrArray : [entryOrArray];
        
        // C-1: Batch prepend + slice to respect maxEntries
        const mergedLogs = [...newEntries, ...state.logs];
        return { logs: mergedLogs.slice(0, maxEntries) };
    }),

    addOperationLog: (operation, details) => {
        const entry: LogEntry = {
            id: `op-${Date.now()}-${Math.random()}`,
            time: new Date().toLocaleTimeString('zh-CN', { hour12: false }),
            level: LogLevel.INFO,
            source: LogSource.FRONTEND,
            message: operation,
            details
        };
        get().addLog(entry);
    },

    addErrorLog: (error, details) => {
        const entry: LogEntry = {
            id: `${Date.now()}-${Math.random()}`,
            time: new Date().toLocaleTimeString('zh-CN', { hour12: false }),
            level: LogLevel.ERROR,
            source: LogSource.FRONTEND,
            message: error,
            details
        };
        get().addLog(entry);
    },

    clearLogs: () => set({ logs: [] }),

    exportLogs: () => {
        const logs = get().logs;
        return JSON.stringify(logs, null, 2);
    },

    setMaxEntries: (maxEntries) => set({ maxEntries })
}));
