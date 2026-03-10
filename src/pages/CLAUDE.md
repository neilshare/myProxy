# Frontend Pages

- Pages: Dashboard, Proxies, Rules, Logs, Traffic, Settings.
- Pages usually connect directly to Zustand stores to dispatch actions or read state.
- Coordinate with Tauri commands for backend operations (e.g. `invoke('get_config')`).
