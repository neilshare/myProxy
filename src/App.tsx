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
  return (
    <div className="page-loading" aria-busy="true">
      <div className="splash-logo">myProxy</div>
      <div className="loading-spinner"></div>
      <div className="splash-status">Initializing System...</div>
    </div>
  );
}

export default function App({ onReady }: { onReady?: () => void }) {
  const theme = useSettingsStore(s => s.theme);
  const { setMode, fetchProxyState } = useProxyStore();
  const fetchNodes = useNodeStore(s => s.fetchNodes);
  const fetchRules = useRuleStore(s => s.fetchRules);

  console.log('[PERF] App component rendering at', performance.now().toFixed(0), 'ms');

  // Dismiss the HTML splash screen as soon as App mounts (UI is visible)
  useEffect(() => {
    console.log('[PERF] App mounted, dismissing splash at', performance.now().toFixed(0), 'ms');
    onReady?.();
  }, [onReady]);

  // Load data in background — UI is already visible
  useEffect(() => {
    const initData = async () => {
      console.time('[PERF] initData-total');
      try {
        console.time('[PERF] fetchProxyState');
        const p1 = fetchProxyState().then(() => console.timeEnd('[PERF] fetchProxyState'));
        
        console.time('[PERF] fetchNodes');
        const p2 = fetchNodes().then(() => console.timeEnd('[PERF] fetchNodes'));
        
        console.time('[PERF] fetchRules');
        const p3 = fetchRules().then(() => console.timeEnd('[PERF] fetchRules'));
        
        await Promise.all([p1, p2, p3]);
      } finally {
        console.timeEnd('[PERF] initData-total');
      }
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

  // Handle tray quick actions and engine errors
  useEffect(() => {
    let unlistenTray: UnlistenFn | null = null;
    let unlistenError: UnlistenFn | null = null;
    
    const setupListeners = async () => {
      unlistenTray = await listen<string>('tray-mode-switch', (event) => {
        setMode(event.payload);
      });
      
      unlistenError = await listen<string>('singbox-error', (event) => {
        console.error('Core engine error:', event.payload);
        useProxyStore.getState().handleExternalError(event.payload);
      });
    };
    setupListeners();

    return () => {
      if (unlistenTray) unlistenTray();
      if (unlistenError) unlistenError();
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
