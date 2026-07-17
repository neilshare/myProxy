import { create } from 'zustand';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

interface TrafficData {
    up: number;
    down: number;
    connections: number;
}

interface TrafficState {
    realtime: TrafficData;
    total: { up: number; down: number };
    isPolling: boolean;
    startPolling: () => Promise<void>;
    stopPolling: () => Promise<void>;
    resetTotal: () => void;
}

let unlistenTraffic: UnlistenFn | null = null;
let lastTrafficSave = 0;
let pollingGeneration = 0;

// Initialize total from localStorage if it's the same day
const getInitialTotal = () => {
    const saved = localStorage.getItem('traffic_total');
    if (saved) {
        try {
            const parsed = JSON.parse(saved);
            const today = new Date().toDateString();
            if (parsed.date === today) {
                return { up: parsed.up, down: parsed.down };
            }
        } catch (e) {
            console.error('Failed to parse saved traffic total', e);
        }
    }
    return { up: 0, down: 0 };
};

export const useTrafficStore = create<TrafficState>((set, get) => ({
    realtime: { up: 0, down: 0, connections: 0 },
    total: getInitialTotal(),
    isPolling: false,

    startPolling: async () => {
        if (get().isPolling) return;
        const generation = ++pollingGeneration;
        set({ isPolling: true });

        try {
            await invoke('start_traffic_push');
            const unlisten = await listen<TrafficData>('traffic-update', (event) => {
                const state = get();
                const newTotal = {
                    up: state.total.up + event.payload.up,
                    down: state.total.down + event.payload.down
                };
                
                // Persist max once every 5 seconds to avoid UI lag
                if (Date.now() - lastTrafficSave > 5000 || !lastTrafficSave) {
                    localStorage.setItem('traffic_total', JSON.stringify({
                        date: new Date().toDateString(),
                        ...newTotal
                    }));
                    lastTrafficSave = Date.now();
                }

                set({
                    realtime: {
                        up: event.payload.up,
                        down: event.payload.down,
                        connections: event.payload.connections || 0
                    },
                    total: newTotal
                });
            });
            if (generation !== pollingGeneration || !get().isPolling) {
                unlisten();
                return;
            }
            unlistenTraffic?.();
            unlistenTraffic = unlisten;
        } catch (e) {
            console.error('Failed to start traffic push', e);
            set({ isPolling: false });
        }
    },

    stopPolling: async () => {
        pollingGeneration += 1;
        const unlisten = unlistenTraffic;
        unlistenTraffic = null;
        unlisten?.();
        set({ isPolling: false, realtime: { up: 0, down: 0, connections: 0 } });
        try {
            await invoke('stop_traffic_push');
        } catch (e) {
            console.error('Failed to stop traffic push', e);
        }
    },

    resetTotal: () => {
        const resetValue = { up: 0, down: 0 };
        localStorage.setItem('traffic_total', JSON.stringify({
            date: new Date().toDateString(),
            ...resetValue
        }));
        set({ total: resetValue });
    }
}));
