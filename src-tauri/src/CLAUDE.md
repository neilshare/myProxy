# Rust Backend

- Entry point: `main.rs`
- Tauri commands: `commands/` module (handles IPC).
- Core logic: `core/` module (singbox manager, tun, sysproxy, config generation, subscription).
- Use `serde` and `serde_json` heavily for config generation.
- Spawning child processes: `tauri-plugin-shell`.
- Always verify administrator privileges when managing TUN.
