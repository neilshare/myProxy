import { create } from 'zustand';

export interface LogEntry {
    id: string;
    time: string;
    level: string;
    message: string;
}

interface LogState {
    logs: LogEntry[];
    addLog: (entry: LogEntry) => void;
    clearLogs: () => void;
}

export const useLogStore = create<LogState>((set) => ({
    logs: [],
    addLog: (entry) => set((state) => ({ logs: [entry, ...state.logs].slice(0, 1000) })), // keep last 1000
    clearLogs: () => set({ logs: [] }),
}));
