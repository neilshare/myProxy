import { StrictMode, useEffect } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import './i18n'; // Initialize i18n
import './styles/global.css'; // Load global CSS styles
import { useSettingsStore } from './store/settingsStore';

function ThemeManager({ children }: { children: React.ReactNode }) {
  const { theme } = useSettingsStore();

  useEffect(() => {
    const root = window.document.documentElement;
    if (theme === 'dark') {
      root.removeAttribute('data-theme');
    } else if (theme === 'light') {
      root.setAttribute('data-theme', 'light');
    } else {
      // System
      const systemDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      if (systemDark) {
        root.removeAttribute('data-theme');
      } else {
        root.setAttribute('data-theme', 'light');
      }
    }
  }, [theme]);

  // Apply basic dark mode background to body directly to prevent flash
  useEffect(() => {
    document.body.style.backgroundColor = 'var(--bg-primary)';
  }, []);

  return <>{children}</>;
}

const rootElement = document.getElementById('root');
if (rootElement) {
  createRoot(rootElement).render(
    <StrictMode>
      <ThemeManager>
        <App />
      </ThemeManager>
    </StrictMode>
  );
}
