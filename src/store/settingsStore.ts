import { create } from 'zustand';
import { persist, createJSONStorage } from 'zustand/middleware';
import { invoke } from '@tauri-apps/api/core';
import i18n from '../i18n';

export type Theme = 'dark' | 'light' | 'system';

interface SettingsState {
    theme: Theme;
    language: string;
    dnsRemote: string;
    dnsLocal: string;
    socksPort: number;
    mixedPort: number;
    allowLan: boolean;
    autoStart: boolean;
    maxLogEntries: number;
    trafficTickRate: number;
    proxiesViewMode: 'grid' | 'list';
    setTheme: (theme: Theme) => void;
    setLanguage: (lang: string) => void;
    setDnsRemote: (dns: string) => void;
    setDnsLocal: (dns: string) => void;
    setSocksPort: (port: number) => void;
    setMixedPort: (port: number) => void;
    setAllowLan: (allow: boolean) => void;
    setAutoStart: (autoStart: boolean) => void;
    setMaxLogEntries: (maxEntries: number) => void;
    setTrafficTickRate: (tickRate: number) => void;
    setProxiesViewMode: (mode: 'grid' | 'list') => void;
}

export const useSettingsStore = create<SettingsState>()(
    persist(
        (set) => {
            // Detect system language
            const getInitialLanguage = () => {
                const navLang = window.navigator.language;
                if (navLang.startsWith('zh')) return 'zh-CN';
                return 'en-US';
            };

            return {
                theme: 'dark',
                language: getInitialLanguage(),
                dnsRemote: 'tls://8.8.8.8',
                dnsLocal: '223.5.5.5',
                socksPort: 2080,
                mixedPort: 2081,
                allowLan: true,
                autoStart: false,
                maxLogEntries: 1000,
                trafficTickRate: 200,
                proxiesViewMode: 'grid',
                setTheme: (theme) => set({ theme }),
                setLanguage: (language) => {
                    i18n.changeLanguage(language);
                    set({ language });
                    invoke('update_tray_language', { lang: language }).catch(console.error);
                },
                setDnsRemote: (dnsRemote) => set({ dnsRemote }),
                setDnsLocal: (dnsLocal) => set({ dnsLocal }),
                setSocksPort: (socksPort) => set({ socksPort }),
                setMixedPort: (mixedPort) => set({ mixedPort }),
                setAllowLan: (allowLan) => set({ allowLan }),
                setAutoStart: (autoStart) => {
                    set({ autoStart });
                    invoke('set_auto_start', { enable: autoStart }).catch(console.error);
                },
                setMaxLogEntries: (maxLogEntries) => set({ maxLogEntries }),
                setTrafficTickRate: (trafficTickRate) => set({ trafficTickRate }),
                setProxiesViewMode: (proxiesViewMode) => set({ proxiesViewMode }),
            };
        },
        {
            name: 'myproxy-settings-storage',
            storage: createJSONStorage(() => localStorage),
            onRehydrateStorage: () => (state) => {
                if (state?.language) {
                    i18n.changeLanguage(state.language);
                    invoke('update_tray_language', { lang: state.language }).catch(console.error);
                }
            },
        }
    )
);
