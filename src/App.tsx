import { lazy, Suspense, useEffect, useState } from 'react';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { AppLayout } from './components/Layout/AppLayout';
import { useNodeStore } from './store/nodeStore';
import { useProxyStore, type ProxyMode } from './store/proxyStore';
import { useRuleStore } from './store/ruleStore';
import { useSettingsStore } from './store/settingsStore';

const Dashboard = lazy(() => import('./pages/Dashboard'));
const Proxies = lazy(() => import('./pages/Proxies'));
const Rules = lazy(() => import('./pages/Rules'));
const Logs = lazy(() => import('./pages/Logs'));
const Traffic = lazy(() => import('./pages/Traffic'));
const Settings = lazy(() => import('./pages/Settings'));

export type AppPath = '/' | '/proxies' | '/rules' | '/logs' | '/traffic' | '/settings';

const PAGE_BY_PATH: Record<AppPath, React.LazyExoticComponent<() => React.ReactNode>> = {
  '/': Dashboard,
  '/proxies': Proxies,
  '/rules': Rules,
  '/logs': Logs,
  '/traffic': Traffic,
  '/settings': Settings,
};

function getHashPath(): AppPath {
  const path = window.location.hash.slice(1).split('?')[0] || '/';
  return path in PAGE_BY_PATH ? path as AppPath : '/';
}

function RouteLoading() {
  return (
    <div className="page-loading" aria-busy="true">
      <div className="splash-logo">myProxy</div>
      <div className="loading-spinner" />
      <div className="splash-status">Initializing System...</div>
    </div>
  );
}

export default function App({ onReady }: { onReady?: () => void }) {
  const setMode = useProxyStore(s => s.setMode);
  const fetchProxyState = useProxyStore(s => s.fetchProxyState);
  const fetchNodes = useNodeStore(s => s.fetchNodes);
  const fetchRules = useRuleStore(s => s.fetchRules);
  const theme = useSettingsStore(s => s.theme);
  const [path, setPath] = useState<AppPath>(getHashPath);

  useEffect(() => onReady?.(), [onReady]);

  useEffect(() => {
    void Promise.all([fetchProxyState(), fetchNodes(), fetchRules()]);
  }, [fetchProxyState, fetchNodes, fetchRules]);

  useEffect(() => {
    const handleHashChange = () => setPath(getHashPath());
    window.addEventListener('hashchange', handleHashChange);
    return () => window.removeEventListener('hashchange', handleHashChange);
  }, []);

  useEffect(() => {
    const applyTheme = () => {
      const resolvedTheme = theme === 'system'
        ? (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')
        : theme;
      document.documentElement.className = `${resolvedTheme}-theme`;
    };

    applyTheme();
    if (theme !== 'system') return;

    const media = window.matchMedia('(prefers-color-scheme: dark)');
    media.addEventListener('change', applyTheme);
    return () => media.removeEventListener('change', applyTheme);
  }, [theme]);

  useEffect(() => {
    let unlistenTray: UnlistenFn | null = null;
    let unlistenError: UnlistenFn | null = null;
    let cancelled = false;

    const setupListeners = async () => {
      const [stopTray, stopError] = await Promise.all([
        listen<ProxyMode>('tray-mode-switch', event => void setMode(event.payload)),
        listen<string>('singbox-error', event => {
          useProxyStore.getState().handleExternalError(event.payload);
        }),
      ]);
      if (cancelled) {
        stopTray();
        stopError();
      } else {
        unlistenTray = stopTray;
        unlistenError = stopError;
      }
    };
    void setupListeners();

    return () => {
      cancelled = true;
      unlistenTray?.();
      unlistenError?.();
    };
  }, [setMode]);

  const Page = PAGE_BY_PATH[path];
  return (
    <AppLayout currentPath={path}>
      <Suspense fallback={<RouteLoading />}>
        <Page />
      </Suspense>
    </AppLayout>
  );
}
