use tauri::{AppHandle, command, State, Manager};
use serde_json::Value;
use std::fs;
use crate::core::singbox::SingBoxManager;
use crate::core::state::{AppState, ProxyLifecycle};
use crate::core::config_gen::generate_config;
use crate::commands::subscription::NodeState;
use crate::tray::update_tray_menu;

// ────────────────────────────────────────────────────────────────────
// A-2: Decomposed helper functions for start_proxy pipeline
// ────────────────────────────────────────────────────────────────────

/// Step 0: Validate mode-specific prerequisites
fn validate_prerequisites(mode: &str) -> Result<(), String> {

    if mode == "system" {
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
) -> Result<std::path::PathBuf, String> {
    let app_dir = app.path().app_config_dir()
        .map_err(|_| "无法获取配置目录".to_string())?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir).map_err(|e| format!("无法创建配置目录: {}", e))?;
    }

    let config_path = app_dir.join("config.json");

    // Fetch all nodes
    let all_nodes = crate::commands::subscription::get_nodes(app.clone(), node_state).await?;

    // Fetch user rules, rule subscriptions, and routing settings
    let user_rules = crate::commands::rules::get_rules(app.clone())
        .unwrap_or_else(|_| vec![]);
    let rule_subs = crate::commands::rules::get_rule_subscriptions(app.clone())
        .unwrap_or_else(|_| vec![]);
    let routing_settings = crate::commands::rules::get_routing_settings(app.clone())
        .unwrap_or_else(|_| serde_json::json!({
            "bypass_cn": true,
            "bypass_lan": true,
            "china_dns": true
        }));

    // Ensure Geo data files exist
    ensure_geo_files(&app_dir).await.map_err(|e| format!("无法获取Geo数据库文件: {}", e))?;

    // Generate and write config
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
    ).map_err(|e| format!("配置生成失败: {}", e))?;

    let config_str = serde_json::to_string_pretty(&full_config)
        .map_err(|e| format!("无法序列化配置: {}", e))?;

    fs::write(&config_path, config_str)
        .map_err(|e| format!("无法写入配置文件: {}", e))?;

    Ok(config_path)
}

/// Step 6.5: Wait for proxy port to become reachable (increased to 30s for rule-set download)
async fn wait_for_ready(mode: &str, port_config: &Value) -> Result<(), String> {
    if mode != "system" && mode != "tun" {
        return Ok(());
    }

    let http_port = port_config.get("http").and_then(|v| v.as_u64()).unwrap_or(27890) as u16;
    let max_retries = 30;
    let mut retries = 0;

    log::info!("等待代理服务启动，端口: {}", http_port);

    while retries < max_retries {
        if std::net::TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", http_port).parse().unwrap(),
            std::time::Duration::from_secs(1)
        ).is_ok() {
            log::info!("代理服务已启动，端口 {} 可连接 ({}s)", http_port, retries);
            return Ok(());
        }

        retries += 1;
        if retries % 5 == 0 {
            log::info!("仍在等待代理启动... (已等待 {}s / {}s)", retries, max_retries);
        }
        if retries < max_retries {
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    }

    let err_msg = format!("代理服务启动超时({}s)，端口 {} 不可连接", max_retries, http_port);
    log::error!("{}", err_msg);
    Err(err_msg)
}

/// Step 7: Configure system proxy settings
fn configure_system_proxy(mode: &str, port_config: &Value) -> Result<(), String> {
    // Enable system proxy for non-TUN, non-Direct modes
    if mode == "system" || mode == "rule" || mode == "global" {
        let http_port = port_config.get("http").and_then(|v| v.as_u64()).unwrap_or(27890) as u16;
        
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
            },
            Err(e) => {
                log::error!("无法启用系统代理: {}", e);
                return Err(format!("无法启用系统代理: {}", e));
            }
        }
    } else {
        log::info!("模式为 {}，正在禁用系统代理", mode);
        let _ = crate::core::sysproxy::disable_system_proxy();
    }

    Ok(())
}

// ────────────────────────────────────────────────────────────────────
// Tauri command handlers
// ────────────────────────────────────────────────────────────────────

#[command]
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
    // A-1: Transition lifecycle → Starting
    {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Starting {
            mode: mode.clone(),
            started_at: std::time::Instant::now(),
        };
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    // A-2: Decomposed pipeline
    let result = async {
        // Step 0: validate
        validate_prerequisites(&mode)?;
        
        // Step 1-3: prepare config and dependencies
        let config_path = prepare_config(&app, &mode, node_state, &node_id, dns_config, &port_config).await?;

        // Step 4: save system proxy state
        if mode == "system" {
            let current_state = crate::core::sysproxy::save_proxy_state()?;
            let mut sys_state_guard = state.saved_sysproxy_state.lock().await;
            *sys_state_guard = Some(current_state);
            log::info!("Saved current system proxy state to AppState");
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
    }.await;

    // A-1: Transition lifecycle based on result
    {
        let mut lifecycle = state.lifecycle.lock().await;
        match &result {
            Ok(_) => {
                *lifecycle = ProxyLifecycle::Running { mode: mode.clone(), pid: None };
                log::info!("Proxy lifecycle: {}", *lifecycle);
                // Update tray
                let lang = state.language.lock().await.clone();
                update_tray_menu(&app, &mode, true, &lang);
            }
            Err(msg) => {
                // Cleanup partial startup failures (zombies)
                let _ = manager.stop().await;
                
                *lifecycle = ProxyLifecycle::Error { message: msg.clone() };
                log::error!("Proxy lifecycle: {}", *lifecycle);
                // Update tray
                let lang = state.language.lock().await.clone();
                update_tray_menu(&app, "off", false, &lang);
            }
        }
    }

    result
}

#[command]
pub async fn stop_proxy(
    app: AppHandle,
    manager: State<'_, SingBoxManager>,
    state: State<'_, AppState>
) -> Result<(), String> {
    // A-1: Transition lifecycle → Stopping
    {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Stopping;
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    // Stop sing-box first
    manager.stop().await?;

    // I-2: Restore original proxy state OR disable — never both
    let mut sys_state_guard = state.saved_sysproxy_state.lock().await;
    let saved_state = sys_state_guard.take();
    
    if saved_state.is_some() {
        match crate::core::sysproxy::restore_proxy_state(saved_state) {
            Ok(_) => log::info!("已恢复原始系统代理设置"),
            Err(e) => {
                log::error!("恢复系统代理设置失败: {}，尝试直接禁用", e);
                let _ = crate::core::sysproxy::disable_system_proxy();
            }
        }
    } else {
        // No saved state — just disable
        match crate::core::sysproxy::disable_system_proxy() {
            Ok(_) => log::info!("系统代理已禁用"),
            Err(e) => log::error!("禁用系统代理失败: {}", e),
        }
    }

    // A-1: Transition lifecycle → Idle
    {
        let mut lifecycle = state.lifecycle.lock().await;
        *lifecycle = ProxyLifecycle::Idle;
        log::info!("Proxy lifecycle: {}", *lifecycle);
    }

    log::info!("已停止sing-box");
    // Update tray
    let lang = state.language.lock().await.clone();
    update_tray_menu(&app, "off", false, &lang);
    Ok(())
}

#[command]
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
    log::info!("正在重启代理服务...");
    
    // 1. Stop existing proxy first (don't worry about errors if already stopped)
    let _ = stop_proxy(app.clone(), manager.clone(), state.clone()).await;
    
    // 2. Small delay to ensure resources are freed
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    
    // 3. Start proxy with new configuration
    start_proxy(
        app,
        mode,
        node_id,
        dns_config,
        port_config,
        manager,
        state,
        node_state
    ).await
}

#[command]
pub async fn update_proxy_settings(
    node_id: String,
    global_proxy: bool,
    manager: State<'_, SingBoxManager>,
) -> Result<(), String> {
    log::info!("Updating proxy settings via hot-reload: node={}, global={}", node_id, global_proxy);
    
    // 1. Update mode (Rule is standard filter mode, Global is proxy-all)
    let mode = if global_proxy { "Global" } else { "Rule" };
    if let Err(e) = manager.update_clash_mode(mode).await {
        log::error!("Failed to update clash mode via API: {}", e);
        return Err(e);
    }

    // 2. Update selected node
    if !node_id.is_empty() {
        if let Err(e) = manager.update_clash_proxy(&node_id).await {
            log::error!("Failed to update clash proxy via API (node={}): {}", node_id, e);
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
    match tokio::time::timeout(std::time::Duration::from_secs(3), tokio::net::TcpStream::connect(&addr)).await {
        Ok(Ok(_stream)) => {
            let elapsed = start.elapsed().as_millis();
            log::info!("节点延迟测试成功: {}ms", elapsed);
            Ok(elapsed as u16)
        },
        Ok(Err(e)) => {
            log::error!("连接被拒绝: {}", e);
            Err(format!("连接被拒绝: {}", e))
        },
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
pub fn save_proxy_state(app: AppHandle, node_id: String, mode: String, global_proxy: bool) -> Result<(), String> {
    let app_dir = app.path().app_config_dir()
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
    fs::write(path, content).map_err(|e| e.to_string())?;

    log::info!("已保存代理状态: 节点={}, 模式={}, 全局代理={}", node_id, mode, global_proxy);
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
pub async fn check_proxy_health(manager: State<'_, SingBoxManager>, port: Option<u16>) -> Result<Value, String> {
    let http_port = port.unwrap_or(27890);
    
    match manager.check_health(http_port).await {
        Ok(true) => {
            Ok(serde_json::json!({
                "healthy": true,
                "message": "代理服务运行正常"
            }))
        },
        Ok(false) => {
            log::warn!("代理服务健康检查失败 (port={})", http_port);
            Ok(serde_json::json!({
                "healthy": false,
                "message": "代理服务可能未正常运行"
            }))
        },
        Err(e) => {
            log::error!("代理服务健康检查出错: {}", e);
            Ok(serde_json::json!({
                "healthy": false,
                "message": format!("健康检查失败: {}", e)
            }))
        }
    }
}

async fn ensure_geo_files(app_dir: &std::path::Path) -> Result<(), String> {
    let geoip_path = app_dir.join("geoip.db");
    let geosite_path = app_dir.join("geosite.db");
    let log_path = app_dir.join("box.log");

    fn log_append(log_path: &std::path::Path, msg: &str) {
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let log_entry = format!("[{}] [INFO] [System] {}\n", timestamp, msg);
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .and_then(|mut f| {
                use std::io::Write;
                f.write_all(log_entry.as_bytes())
            });
    }

    // Don't redownload if they exist
    if geoip_path.exists() && geosite_path.exists() {
        log::info!("Geo数据库文件已存在，跳过下载");
        log_append(&log_path, "Geo数据库文件已存在，跳过下载");
        return Ok(());
    }

    log_append(&log_path, "Geo数据库文件缺失，正在下载...");

    let client = reqwest::Client::builder()
        .user_agent("myProxy/0.1.0")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    // R-7: Helper with exponential backoff retry
    async fn download_with_retry(
        client: &reqwest::Client,
        url: &str,
        dest: &std::path::Path,
        name: &str,
        log_path: &std::path::Path,
    ) -> Result<(), String> {
        let max_attempts = 3;
        for attempt in 1..=max_attempts {
            log::info!("正在下载{} (尝试 {}/{})...", name, attempt, max_attempts);
            log_append(log_path, &format!("正在从GitHub下载{} (尝试 {}/{})...", name, attempt, max_attempts));
            match client.get(url).send().await {
                Ok(resp) => match resp.bytes().await {
                    Ok(bytes) => {
                        fs::write(dest, bytes)
                            .map_err(|e| format!("无法写入{}: {}", name, e))?;
                        log_append(log_path, &format!("{}下载成功", name));
                        return Ok(());
                    },
                    Err(e) if attempt < max_attempts => {
                        let delay = std::time::Duration::from_secs(2u64.pow(attempt as u32));
                        log::warn!("下载{}数据失败: {}，{}秒后重试", name, e, delay.as_secs());
                        tokio::time::sleep(delay).await;
                    },
                    Err(e) => return Err(format!("无法获取{}数据: {}", name, e)),
                },
                Err(e) if attempt < max_attempts => {
                    let delay = std::time::Duration::from_secs(2u64.pow(attempt as u32));
                    log::warn!("无法下载{}: {}，{}秒后重试", name, e, delay.as_secs());
                    log_append(log_path, &format!("下载{}失败，{}秒后重试...", name, delay.as_secs()));
                    tokio::time::sleep(delay).await;
                },
                Err(e) => {
                    let err_msg = format!("无法下载{}: {}", name, e);
                    log_append(log_path, &err_msg);
                    return Err(err_msg);
                }
            }
        }
        Err(format!("{}下载失败，已重试{}次", name, max_attempts))
    }

    if !geoip_path.exists() {
        let url = "https://github.com/SagerNet/sing-geoip/releases/latest/download/geoip.db";
        download_with_retry(&client, url, &geoip_path, "geoip.db", &log_path).await?;
    }

    if !geosite_path.exists() {
        let url = "https://github.com/SagerNet/sing-geosite/releases/latest/download/geosite.db";
        download_with_retry(&client, url, &geosite_path, "geosite.db", &log_path).await?;
    }

    log_append(&log_path, "Geo数据库准备完成");
    Ok(())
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
