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
}

let unlistenTraffic: UnlistenFn | null = null;

export const useTrafficStore = create<TrafficState>((set, get) => ({
    realtime: { up: 0, down: 0, connections: 0 },
    total: { up: 0, down: 0 },
    isPolling: false,

    startPolling: async () => {
        if (get().isPolling) return;
        set({ isPolling: true });

        try {
            await invoke('start_traffic_push');
            unlistenTraffic = await listen<TrafficData>('traffic-update', (event) => {
                set((state) => ({
                    realtime: {
                        up: event.payload.up,
                        down: event.payload.down,
                        connections: event.payload.connections || 0
                    },
                    total: {
                        up: state.total.up + event.payload.up,
                        down: state.total.down + event.payload.down
                    }
                }));
            });
        } catch (e) {
            console.error('Failed to start traffic push', e);
            set({ isPolling: false });
        }
    },

    stopPolling: async () => {
        try {
            await invoke('stop_traffic_push');
            if (unlistenTraffic) {
                unlistenTraffic();
                unlistenTraffic = null;
            }
        } catch (e) {
            console.error('Failed to stop traffic push', e);
        }
        set({ isPolling: false, realtime: { up: 0, down: 0, connections: 0 } });
    }
}));
