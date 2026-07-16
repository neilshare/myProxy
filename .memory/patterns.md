# Patterns

- State Management: Use standard Zustand stores.
- Tauri IPC: Define commands in `src-tauri/src/commands` and invoke them via `@tauri-apps/api/core`.
- Remote Downloads: Use `core::http::fetch_limited` / `fetch_limited_text` so schemes, redirects, status codes, and streamed body sizes are bounded consistently.
- Zustand: Subscribe with selectors instead of destructuring an entire store when a component needs only a few fields.
- Pages: Lazy-load entries from the typed route table in `App.tsx`.
