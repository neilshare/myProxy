use crate::commands::subscription::NodeState;
use crate::core::config_gen::generate_config;
use crate::core::singbox::SingBoxManager;
use crate::core::state::{AppState, ProxyLifecycle};
use crate::tray::update_tray_menu;
use serde_json::Value;
use std::fs;
use tauri::{command, AppHandle, Emitter, Manager, State};

// ────────────────────────────────────────────────────────────────────
// A-2: Decomposed helper functions for start_proxy pipeline
// ────────────────────────────────────────────────────────────────────

/// H-2: Generate a random secret for Clash API authentication
fn generate_clash_secret() -> String {
    use rand::RngCore;

    let mut bytes = [0_u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|byte| format!("{:02x}", byte)).collect()
}

fn should_preserve_system_proxy_state(mode: &str) -> bool {
    matches!(mode, "system" | "rule" | "global")
}

/// Step 0: Validate mode-specific prerequisites
fn validate_prerequisites(mode: &str) -> Result<(), String> {
    if !matches!(mode, "off" | "system" | "tun" | "rule" | "global") {
        return Err(format!("Unsupported proxy mode: {mode}"));
    }
    if should_preserve_system_proxy_state(mode) {
        crate::core::sysproxy::check_proxy_permissions()?;
        log::info!("System proxy permissions verified");
    }

    if mode == "tun" {
        log::info!("TUN mode selected — UAC elevation will be requested when launching sing-box");
    }

    Ok(())
}

/// Step 1-3: Prepare the configuration file and ensure dependencies
async fn prepare_config(
    app: &AppHandle,
    mode: &str,
    node_state: State<'_, NodeState>,
    selected_node_id: &str,
    dns_config: Value,
    port_config: &Value,
    clash_secret: &str,
) -> Result<std::path::PathBuf, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "无法获取配置目录".to_string())?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir).map_err(|e| format!("无法创建配置目录: {}", e))?;
    }

    let config_path = app_dir.join("config.json");

    // Fetch all nodes
    let all_nodes = crate::commands::subscription::get_nodes(app.clone(), node_state).await?;
    if selected_node_id.is_empty()
        || !all_nodes
            .iter()
            .any(|node| node["id"].as_str() == Some(selected_node_id))
    {
        return Err("Selected proxy node does not exist".to_string());
    }

    // Fetch user rules, rule subscriptions, and routing settings
    let user_rules = crate::commands::rules::get_rules(app.clone()).unwrap_or_else(|_| vec![]);
    let rule_subs =
        crate::commands::rules::get_rule_subscriptions(app.clone()).unwrap_or_else(|_| vec![]);
    let routing_settings = crate::commands::rules::get_routing_settings(app.clone())
        .unwrap_or_else(|_| {
            serde_json::json!({
                "bypass_cn": true,
                "bypass_lan": true,
                "china_dns": true
            })
        });

    // Generate and write config (H-1: now generates selector outbound, H-2: includes secret)
    let full_config = generate_config(
        mode,
        all_nodes,
        selected_node_id,
        user_rules,
        rule_subs,
        dns_config,
        port_config,
        routing_settings,
        &app_dir,
        clash_secret,
    )
    .map_err(|e| format!("配置生成失败: {}", e))?;

    let config_str =
        serde_json::to_string_pretty(&full_config).map_err(|e| format!("无法序列化配置: {}", e))?;

    crate::core::storage::atomic_write(&config_path, config_str.as_bytes(), true)?;

    Ok(config_path)
}

/// Step 6.5: Wait for proxy port to become reachable (increased to 30s for rule-set download)
fn read_port(port_config: &Value, name: &str, default: u16) -> Result<u16, String> {
    match port_config.get(name).and_then(|value| value.as_u64()) {
        None => Ok(default),
        Some(0) => Err(format!("Port {name} must be greater than zero")),
        Some(value) => {
            u16::try_from(value).map_err(|_| format!("Port {name} is outside the valid range"))
        }
    }
}

async fn wait_for_ready(mode: &str, port_config: &Value) -> Result<(), String> {
    if mode == "off" {
        return Ok(());
    }

    let http_port = read_port(port_config, "http", 27890)?;
    let max_retries = 30;
    let mut retries = 0;

    log::info!("等待代理服务启动，端口: {}", http_port);

    while retries < max_retries {
        if std::net::TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", http_port).parse().unwrap(),
            std::time::Duration::from_secs(1),
        )
        .is_ok()
        {
            log::info!("代理服务已启动，端口 {} 可连接 ({}s)", http_port, retries);
            return Ok(());
        }

        retries += 1;
        if retries % 5 == 0 {
            log::info!(
                "仍在等待代理启动... (已等待 {}s / {}s)",
                retries,
                max_retries
            );
        }
        if retries < max_retries {
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    }

    let err_msg = format!(
        "代理服务启动超时({}s)，端口 {} 不可连接",
        max_retries, http_port
    );
    log::error!("{}", err_msg);
    Err(err_msg)
}

/// Step 7: Configure system proxy settings
fn configure_system_proxy(mode: &str, port_config: &Value) -> Result<(), String> {
    // Enable system proxy for non-TUN, non-Direct modes
    if should_preserve_system_proxy_state(mode) {
        let http_port = read_port(port_config, "http", 27890)?;

        let proxy_address = format!("http=127.0.0.1:{};https=127.0.0.1:{}", http_port, http_port);
        log::info!("正在为 {} 模式启用系统代理: {}", mode, proxy_address);

        let bypass = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

        match crate::core::sysproxy::enable_system_proxy(&proxy_address, bypass) {
            Ok(_) => {
                log::info!("系统代理启用成功");
                match crate::core::sysproxy::verify_system_proxy(&proxy_address, true) {
                    Ok(true) => log::info!("系统代理设置验证成功"),
                    Ok(false) => log::warn!("系统代理设置验证失败，但已尝试启用"),
                    Err(e) => log::error!("验证系统代理时出错: {}", e),
                }
            }
            Err(e) => {
                log::error!("无法启用系统代理: {}", e);
                return Err(format!("无法启用系统代理: {}", e));
            }
        }
    } else {
        log::info!("模式为 {}，不修改系统代理", mode);
    }

    Ok(())
}

// ────────────────────────────────────────────────────────────────────
// Tauri command handlers
// ────────────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
async fn start_proxy_inner(
    app: AppHandle,
    mode: String,
    node_id: String,
    dns_config: Value,
    port_config: Value,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>,
    node_state: State<'_, NodeState>,
) -> Result<(), String> {
    if state.system_proxy.lock().await.mutated {
        return Err(
            "A previous system proxy restoration is still pending; retry stop before starting"
                .to_string(),
        );
    }
    // A-1: Transition lifecycle → Starting
    {
        let mut lifecycle = state.lifecycle.lock().await;
        if matches!(
            *lifecycle,
            ProxyLifecycle::Starting { .. }
                | ProxyLifecycle::Running { .. }
                | ProxyLifecycle::Stopping
        ) {
            return Err(format!("Proxy is busy: {}", *lifecycle));
        }
        *lifecycle = ProxyLifecycle::Starting {
            mode: mode.clone(),
            started_at: std::time::Instant::now(),
        };
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    // H-2: Generate a fresh Clash API secret for this session
    let clash_secret = generate_clash_secret();
    manager.set_clash_secret(clash_secret.clone()).await;
    log::info!("Generated Clash API secret for this session");

    // A-2: Decomposed pipeline
    let result = async {
        // Step 0: validate
        validate_prerequisites(&mode)?;

        // Step 1-3: prepare config and dependencies
        log::info!(
            "Preparing sing-box config (Build Verify: {})",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        let config_path = prepare_config(
            &app,
            &mode,
            node_state,
            &node_id,
            dns_config,
            &port_config,
            &clash_secret,
        )
        .await?;
        log::info!("Config path: {:?}", config_path);

        // Step 4: save system proxy state
        if should_preserve_system_proxy_state(&mode) {
            let current_state = crate::core::sysproxy::save_proxy_state()?;
            crate::core::sysproxy::persist_proxy_state(&app, &current_state)?;
            let mut session = state.system_proxy.lock().await;
            session.snapshot = Some(current_state);
            // Mark ownership before the first system mutation so partial failures roll back.
            session.mutated = true;
            log::info!("Persisted system proxy snapshot and acquired ownership");
        }

        // Step 5: launch engine
        let config_path_str = config_path.to_str().ok_or("无效的路径字符串")?;
        manager.start(&app, config_path_str, &mode).await?;

        // Step 5.5: Allow a small window for the Clash API to initialize (R-1)
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;

        // Step 6: wait for ready
        wait_for_ready(&mode, &port_config).await?;

        // Step 7: configure system proxy
        configure_system_proxy(&mode, &port_config)?;

        log::info!("已启动sing-box，配置文件: {}", config_path_str);
        Ok::<(), String>(())
    }
    .await;

    if let Err(message) = &result {
        if let Err(cleanup_error) = crate::core::cleanup_proxy_runtime(&app, &manager, &state).await
        {
            log::error!("Failed to clean up partial startup: {}", cleanup_error);
        }
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Error {
            message: message.clone(),
        };
        log::error!("Proxy lifecycle: {}", *lifecycle);
    } else {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Running {
            mode: mode.clone(),
            pid: None,
        };
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    let lang = state.language.lock().await.clone();
    update_tray_menu(
        &app,
        if result.is_ok() { &mode } else { "off" },
        result.is_ok(),
        &lang,
    );

    result
}

#[command]
#[allow(clippy::too_many_arguments)]
pub async fn start_proxy(
    app: AppHandle,
    mode: String,
    node_id: String,
    dns_config: Value,
    port_config: Value,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>,
    node_state: State<'_, NodeState>,
) -> Result<(), String> {
    let _operation = state.operation.lock().await;
    start_proxy_inner(
        app,
        mode,
        node_id,
        dns_config,
        port_config,
        manager,
        state.clone(),
        node_state,
    )
    .await
}

async fn stop_proxy_inner(
    app: AppHandle,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    // A-1: Transition lifecycle → Stopping
    {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Stopping;
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    let cleanup_result = crate::core::cleanup_proxy_runtime(&app, &manager, &state).await;
    if cleanup_result.is_ok() {
        SingBoxManager::remove_pid_file(&app);
    }

    // A-1: Transition lifecycle → Idle
    {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = match &cleanup_result {
            Ok(()) => ProxyLifecycle::Idle,
            Err(message) => ProxyLifecycle::Error {
                message: message.clone(),
            },
        };
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    log::info!("已停止sing-box");
    // Update tray
    let lang = state.language.lock().await.clone();
    update_tray_menu(&app, "off", false, &lang);
    cleanup_result
}

#[command]
pub async fn stop_proxy(
    app: AppHandle,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let _operation = state.operation.lock().await;
    stop_proxy_inner(app, manager, state.clone()).await
}

#[command]
#[allow(clippy::too_many_arguments)]
pub async fn restart_proxy(
    app: AppHandle,
    mode: String,
    node_id: String,
    dns_config: Value,
    port_config: Value,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>,
    node_state: State<'_, NodeState>,
) -> Result<(), String> {
    let _operation = state.operation.lock().await;
    log::info!("正在重启代理服务...");

    // 1. Stop existing proxy first (don't worry about errors if already stopped)
    stop_proxy_inner(app.clone(), manager.clone(), state.clone()).await?;

    // 2. Small delay to ensure resources are freed
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // 3. Start proxy with new configuration
    start_proxy_inner(
        app,
        mode,
        node_id,
        dns_config,
        port_config,
        manager,
        state.clone(),
        node_state,
    )
    .await
}

/// Called by the engine monitor. Cleanup stays in the backend so the frontend
/// event is only a notification of the final authoritative state.
pub async fn handle_runtime_failure(app: AppHandle, message: String) {
    let (Some(manager), Some(state)) = (
        app.try_state::<SingBoxManager>(),
        app.try_state::<AppState>(),
    ) else {
        log::error!("Runtime failure cleanup could not access managed state");
        return;
    };
    let _operation = state.operation.lock().await;
    if !state.lifecycle.lock().await.is_running() {
        return;
    }

    let cleanup_error = crate::core::cleanup_proxy_runtime(&app, &manager, &state)
        .await
        .err();
    if cleanup_error.is_none() {
        SingBoxManager::remove_pid_file(&app);
    }
    let final_message = cleanup_error.map_or(message.clone(), |error| {
        format!("{message} Cleanup also failed: {error}")
    });
    *state.lifecycle.lock().await = ProxyLifecycle::Error {
        message: final_message.clone(),
    };
    let lang = state.language.lock().await.clone();
    update_tray_menu(&app, "off", false, &lang);
    let _ = app.emit("singbox-error", final_message);
}

#[command]
pub async fn update_proxy_settings(
    node_id: String,
    global_proxy: bool,
    manager: State<'_, SingBoxManager>,
) -> Result<(), String> {
    log::info!(
        "Updating proxy settings via hot-reload: node={}, global={}",
        node_id,
        global_proxy
    );

    // 1. Update mode (Rule is standard filter mode, Global is proxy-all)
    let mode = if global_proxy { "Global" } else { "Rule" };
    if let Err(e) = manager.update_clash_mode(mode).await {
        log::error!("Failed to update clash mode via API: {}", e);
        return Err(e);
    }

    // 2. H-1: Update selected node — use "node-{id}" tag format matching config_gen
    if !node_id.is_empty() {
        let node_tag = format!("node-{}", node_id);
        if let Err(e) = manager.update_clash_proxy(&node_tag).await {
            log::error!(
                "Failed to update clash proxy via API (node_tag={}): {}",
                node_tag,
                e
            );
            return Err(format!("无法切换节点: {}", e));
        }
    }

    log::info!("Proxy settings updated successfully via API");
    Ok(())
}

#[command]
pub async fn test_node_latency(node_id: String, server: String, port: u16) -> Result<u16, String> {
    log::info!("正在测试节点延迟: {} @ {}:{}", node_id, server, port);

    // Simple TCP connect test with timeout
    let addr = format!("{}:{}", server, port);
    let start = std::time::Instant::now();

    // We add a total timeout of 3 seconds for the test
    match tokio::time::timeout(
        std::time::Duration::from_secs(3),
        tokio::net::TcpStream::connect(&addr),
    )
    .await
    {
        Ok(Ok(_stream)) => {
            let elapsed = start.elapsed().as_millis();
            log::info!("节点延迟测试成功: {}ms", elapsed);
            Ok(elapsed as u16)
        }
        Ok(Err(e)) => {
            log::error!("连接被拒绝: {}", e);
            Err(format!("连接被拒绝: {}", e))
        }
        Err(_) => {
            log::error!("连接超时");
            Err("连接超时".to_string())
        }
    }
}

fn get_state_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("proxy_state.json"))
        .map_err(|_| "无法获取配置目录".to_string())
}

#[command]
pub fn save_proxy_state(
    app: AppHandle,
    node_id: String,
    mode: String,
    global_proxy: bool,
) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "无法获取配置目录".to_string())?;

    if !app_dir.exists() {
        let _ = fs::create_dir_all(&app_dir);
    }

    let path = get_state_path(&app)?;
    let state = serde_json::json!({
        "active_node_id": node_id,
        "mode": mode,
        "global_proxy": global_proxy,
        "timestamp": chrono::Utc::now().to_rfc3339()
    });
    let content = serde_json::to_string(&state).map_err(|e| e.to_string())?;
    crate::core::storage::atomic_write(&path, content.as_bytes(), true)?;

    log::info!(
        "已保存代理状态: 节点={}, 模式={}, 全局代理={}",
        node_id,
        mode,
        global_proxy
    );
    Ok(())
}

#[command]
pub fn get_proxy_state(app: AppHandle) -> Result<Value, String> {
    let path = get_state_path(&app)?;
    if !path.exists() {
        return Ok(serde_json::json!({
            "active_node_id": "",
            "mode": "rule",
            "global_proxy": false
        }));
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let state = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    Ok(state)
}

/// 检查代理服务健康状态 (I-1: accept port from frontend)
#[command]
pub async fn check_proxy_health(
    manager: State<'_, SingBoxManager>,
    port: Option<u16>,
) -> Result<Value, String> {
    let http_port = port.unwrap_or(27890);

    match manager.check_health(http_port).await {
        Ok(true) => Ok(serde_json::json!({
            "healthy": true,
            "message": "代理服务运行正常"
        })),
        Ok(false) => {
            log::warn!("代理服务健康检查失败 (port={})", http_port);
            Ok(serde_json::json!({
                "healthy": false,
                "message": "代理服务可能未正常运行"
            }))
        }
        Err(e) => {
            log::error!("代理服务健康检查出错: {}", e);
            Ok(serde_json::json!({
                "healthy": false,
                "message": format!("健康检查失败: {}", e)
            }))
        }
    }
}

#[command]
pub fn get_app_config() -> Result<Value, String> {
    Ok(serde_json::json!({
        "default_ports": {
            "http": 27890,
            "socks": 27891
        },
        "tun_mtu": 9000,
        "tun_ipv4": "198.18.0.1/15",
        "tun_ipv6": "fdfe:dcba:9876::1/126"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_system_proxy_state_for_every_mode_that_enables_it() {
        for mode in ["system", "rule", "global"] {
            assert!(
                should_preserve_system_proxy_state(mode),
                "{mode} changes system proxy"
            );
        }

        for mode in ["off", "tun", "direct"] {
            assert!(
                !should_preserve_system_proxy_state(mode),
                "{mode} should not save system proxy state"
            );
        }
    }

    #[test]
    fn clash_secret_is_high_entropy_shape() {
        let first = generate_clash_secret();
        let second = generate_clash_secret();

        assert_ne!(first, second);
        assert!(
            first.len() >= 32,
            "secret should have at least 128 bits encoded"
        );
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
