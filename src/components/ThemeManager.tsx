import { useEffect, type ReactNode } from 'react';
import { useSettingsStore } from '../store/settingsStore';

export function ThemeManager({ children }: { children: ReactNode }) {
  const { theme } = useSettingsStore();

  useEffect(() => {
    const root = window.document.documentElement;
    if (theme === 'dark') {
      root.removeAttribute('data-theme');
    } else if (theme === 'light') {
      root.setAttribute('data-theme', 'light');
    } else {
      const systemDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      if (systemDark) {
        root.removeAttribute('data-theme');
      } else {
        root.setAttribute('data-theme', 'light');
      }
    }
  }, [theme]);

  useEffect(() => {
    document.body.style.backgroundColor = 'var(--bg-primary)';
  }, []);

  return <>{children}</>;
}
