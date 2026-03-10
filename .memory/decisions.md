# Architecture Decision Records (ADR)

1. **Proxy Core**: Chose sing-box over mihomo/xray because of comprehensive protocol support (AnyTLS, Hysteria2, TUIC) and built-in stable TUN.
2. **Framework**: Tauri v2 instead of Electron for smaller bundle size and less memory usage.
3. **Frontend**: React + Zustand + Vanilla CSS (No heavy UI frameworks) to maintain light weight and customizability.
