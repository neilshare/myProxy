# Rust Backend

- Entry point: `main.rs`
- Tauri commands: `commands/` module (handles IPC).
- Core logic: `core/` module (singbox manager, tun, sysproxy, config generation, subscription).
- Use `serde` and `serde_json` heavily for config generation.
- Spawning child processes: `tauri-plugin-shell`.
- Always verify administrator privileges when managing TUN.
- Stop only process handles/PIDs owned by `SingBoxManager`; never use name-based global process killing.
- Route normal shutdown and partial-startup cleanup through `core::cleanup_proxy_runtime` so prior system proxy settings are restored.
- Use `core::http` for bounded remote downloads.
