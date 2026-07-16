# Architecture Decision Records (ADR)

1. **Proxy Core**: Chose sing-box over mihomo/xray because of comprehensive protocol support (AnyTLS, Hysteria2, TUIC) and built-in stable TUN.
2. **Framework**: Tauri v2 instead of Electron for smaller bundle size and less memory usage.
3. **Frontend**: React + Zustand + Vanilla CSS (No heavy UI frameworks) to maintain light weight and customizability.
4. **Frontend Routing**: Use a small typed hash router owned by `App.tsx`; the desktop app has a fixed six-page route table and does not need a general-purpose routing dependency.
5. **Privileged Cleanup**: All normal shutdown paths must stop only processes owned by `SingBoxManager` and restore the system proxy snapshot through `core::cleanup_proxy_runtime`.
6. **WebView Boundary**: The frontend does not receive arbitrary shell execution permission. Keep a restrictive CSP and expose privileged work only through explicit Tauri commands.
