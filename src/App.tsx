import { useEffect } from 'react';
import { HashRouter, Routes, Route } from 'react-router-dom';
import { AppLayout } from './components/Layout/AppLayout';
import { useSettingsStore } from './store/settingsStore';
import { useProxyStore } from './store/proxyStore';
import { useNodeStore } from './store/nodeStore';
import { useRuleStore } from './store/ruleStore';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

import Dashboard from './pages/Dashboard';
import Proxies from './pages/Proxies';
import Rules from './pages/Rules';
import Logs from './pages/Logs';
import Traffic from './pages/Traffic';
import Settings from './pages/Settings';

export default function App() {
  const theme = useSettingsStore(s => s.theme);
  const { setMode, fetchProxyState } = useProxyStore();
  const fetchNodes = useNodeStore(s => s.fetchNodes);
  const fetchRules = useRuleStore(s => s.fetchRules);

  useEffect(() => {
    const initData = async () => {
      await fetchProxyState();
      await fetchNodes();
      await fetchRules();
    };
    initData();
  }, [fetchProxyState, fetchNodes, fetchRules]);

  useEffect(() => {
    if (theme === 'system') {
      const isDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      document.documentElement.className = isDark ? 'dark-theme' : 'light-theme';
    } else {
      document.documentElement.className = theme === 'dark' ? 'dark-theme' : 'light-theme';
    }
  }, [theme]);

  // Handle tray quick actions
  useEffect(() => {
    let unlistenTray: UnlistenFn | null = null;
    const setupListener = async () => {
      unlistenTray = await listen<string>('tray-mode-switch', (event) => {
        setMode(event.payload as any);
      });
    };
    setupListener();

    return () => {
      if (unlistenTray) unlistenTray();
    };
  }, [setMode]);

  return (
    <HashRouter>
      <Routes>
        <Route path="/" element={<AppLayout />}>
          <Route index element={<Dashboard />} />
          <Route path="proxies" element={<Proxies />} />
          <Route path="rules" element={<Rules />} />
          <Route path="logs" element={<Logs />} />
          <Route path="traffic" element={<Traffic />} />
          <Route path="settings" element={<Settings />} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
