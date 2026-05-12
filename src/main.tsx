import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import App from './App';
import './i18n'; // Initialize i18n
import './styles/global.css'; // Load global CSS styles
import { ThemeManager } from './components/ThemeManager';

console.log('[PERF] JS main.tsx execution start at', performance.now().toFixed(0), 'ms');

// Dismiss the HTML-level splash screen
function dismissSplash() {
  const splash = document.getElementById('root-splash');
  if (splash) {
    splash.classList.add('hidden');
    setTimeout(() => splash.remove(), 350);
  }
}

const rootElement = document.getElementById('root');
if (rootElement) {
  console.time('[PERF] React createRoot + render');
  createRoot(rootElement).render(
    <StrictMode>
      <ThemeManager>
        <App onReady={dismissSplash} />
      </ThemeManager>
    </StrictMode>
  );
  console.timeEnd('[PERF] React createRoot + render');
}
