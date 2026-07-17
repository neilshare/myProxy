# Patterns

- State Management: Use standard Zustand stores.
- Tauri IPC: Define commands in `src-tauri/src/commands` and invoke them via `@tauri-apps/api/core`.
- Remote Downloads: Use `core::http::fetch_limited` / `fetch_limited_text` so schemes, redirects, status codes, and streamed body sizes are bounded consistently.
- Persistent Writes: Use `core::storage::atomic_write`; pass `sensitive = true` for generated proxy configuration, node data, PID records, and system-proxy recovery state.
- Rule Tags: Canonicalize tags with `core::rule_tag::canonical_rule_tag` at the persistence boundary and reject collisions.
- Zustand: Subscribe with selectors instead of destructuring an entire store when a component needs only a few fields.
- Pages: Lazy-load entries from the typed route table in `App.tsx`.
