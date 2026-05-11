import { lazy, Suspense, useEffect } from 'react';
import { HashRouter, Routes, Route } from 'react-router-dom';
import { AppLayout } from './components/Layout/AppLayout';
import { useSettingsStore } from './store/settingsStore';
import { useProxyStore } from './store/proxyStore';
import { useNodeStore } from './store/nodeStore';
import { useRuleStore } from './store/ruleStore';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import Dashboard from './pages/Dashboard';

const Proxies = lazy(() => import('./pages/Proxies'));
const Rules = lazy(() => import('./pages/Rules'));
const Logs = lazy(() => import('./pages/Logs'));
const Traffic = lazy(() => import('./pages/Traffic'));
const Settings = lazy(() => import('./pages/Settings'));

function RouteLoading() {
  return <div className="page-loading" aria-busy="true" />;
}

export default function App() {
  const theme = useSettingsStore(s => s.theme);
  const { setMode, fetchProxyState } = useProxyStore();
  const fetchNodes = useNodeStore(s => s.fetchNodes);
  const fetchRules = useRuleStore(s => s.fetchRules);

  useEffect(() => {
    const initData = async () => {
      await Promise.all([
        fetchProxyState(),
        fetchNodes(),
        fetchRules(),
      ]);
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
        setMode(event.payload);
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
          <Route path="proxies" element={<Suspense fallback={<RouteLoading />}><Proxies /></Suspense>} />
          <Route path="rules" element={<Suspense fallback={<RouteLoading />}><Rules /></Suspense>} />
          <Route path="logs" element={<Suspense fallback={<RouteLoading />}><Logs /></Suspense>} />
          <Route path="traffic" element={<Suspense fallback={<RouteLoading />}><Traffic /></Suspense>} />
          <Route path="settings" element={<Suspense fallback={<RouteLoading />}><Settings /></Suspense>} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
