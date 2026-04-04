use serde_json::{json, Value};

/// Generates the full sing-box config.json based on selected node, mode, and custom rules
pub fn generate_config(
    proxy_mode: &str, // "system" or "tun"
    outbound_node: Value, // the selected node configuration
    user_rules: Vec<Value>, 
    rule_subs: Vec<Value>,
    _dns_config: Value, // unused for now as we hardcode user's preference
    port_config: &Value,
    app_data_path: &std::path::Path,
    global_proxy: bool,
) -> Result<Value, String> {
    // 0. Validation
    if outbound_node.get("type").is_none() {
        return Err("节点配置缺少类型(type)".to_string());
    }
    if !global_proxy && outbound_node.get("server").is_none() && outbound_node["type"] != "direct" {
         return Err("非直连节点必须包含服务器地址(server)".to_string());
    }

    // 1. Port Logic
    let http_port = port_config.get("http").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(7890);
    let socks_port = port_config.get("socks").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(7891);
    
    if http_port == 0 || socks_port == 0 {
        return Err("端口号不能为0".to_string());
    }
    if http_port == socks_port {
        return Err("HTTP和SOCKS端口不能相同".to_string());
    }
    
    let mut inbounds = vec![
        json!({
            "type": "http",
            "tag": "http-in",
            "listen": "127.0.0.1",
            "listen_port": http_port,
            "sniff": true,
            "sniff_override_destination": true
        }),
        json!({
            "type": "socks",
            "tag": "socks-in",
            "listen": "127.0.0.1",
            "listen_port": socks_port,
            "sniff": true,
            "sniff_override_destination": true
        }),
    ];

    if proxy_mode == "tun" {
        // R-4: Use configurable TUN addresses to avoid subnet conflicts
        let tun_ipv4 = port_config.get("tun_ipv4")
            .and_then(|v| v.as_str())
            .unwrap_or("198.18.0.1/15");
        let tun_ipv6 = port_config.get("tun_ipv6")
            .and_then(|v| v.as_str())
            .unwrap_or("fdfe:dcba:9876::1/126");
        let tun_mtu = port_config.get("tun_mtu")
            .and_then(|v| v.as_u64())
            .unwrap_or(9000);

        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": "sing-box-tun",
            "address": [tun_ipv4, tun_ipv6],
            "mtu": tun_mtu,
            "auto_route": true,
            "strict_route": true,
            "stack": "gvisor",
            "endpoint_independent_nat": true,
            "sniff": true,
            "sniff_override_destination": true,
            "include_uid": [],
            "include_android_user": [],
            "exclude_package": [],
            "exclude_uid": [],
            "exclude_android_user": []
        }));
    }

    // 2. Routing Logic
    let mut rule_sets = Vec::new();
    let mut routing_rules = Vec::new();

    // 2.1 基础直连规则 (通用)
    if let Some(server) = outbound_node.get("server").and_then(|v| v.as_str()) {
        if let Some(port) = outbound_node.get("server_port").and_then(|v| v.as_u64()) {
            routing_rules.push(json!({
                "domain": [server],
                "port": [port as u32],
                "outbound": "direct"
            }));
        }
    }

    // 2.2 TUN模式特殊路由规则
    if proxy_mode == "tun" {
        // 本地流量直连
        routing_rules.push(json!({
            "ip_is_private": true,
            "outbound": "direct"
        }));

        // DNS查询直连
        routing_rules.push(json!({
            "protocol": "dns",
            "outbound": "dns-out"
        }));

        // 本地回环直连
        routing_rules.push(json!({
            "ip_cidr": ["127.0.0.0/8", "::1/128"],
            "outbound": "direct"
        }));
    }

    if !global_proxy {
        // Add Rule Sets from Subscription
        for sub in rule_subs {
            let tag = sub["tag"].as_str().unwrap_or("remote-rules");
            let url = sub["url"].as_str().unwrap_or("");
            let enabled = sub["enabled"].as_bool().unwrap_or(true);
            if !enabled || url.is_empty() { continue; }

            rule_sets.push(json!({
                "type": "remote",
                "tag": tag,
                "format": if url.ends_with(".srs") { "binary" } else { "source" },
                "url": url,
                "download_detour": "direct",
                "update_interval": "24h"
            }));

            let action = match sub["policy"].as_str().unwrap_or("proxy") {
                "reject" => "block",
                p => p,
            };

            routing_rules.push(json!({
                "rule_set": tag,
                "outbound": action
            }));
        }

        // Process Custom User Rules
        for rule in user_rules {
            let r_type = rule["type"].as_str().unwrap_or("");
            let r_match = rule["match"].as_str().unwrap_or("");
            let r_policy = rule["policy"].as_str().unwrap_or("proxy");
            let target_action = match r_policy {
                "proxy" => "proxy",
                "reject" => "block",
                _ => r_policy,
            };

            if !r_match.is_empty() {
                match r_type {
                    "domain_suffix" => routing_rules.push(json!({"domain_suffix": [r_match], "outbound": target_action})),
                    "domain_keyword" => routing_rules.push(json!({"domain_keyword": [r_match], "outbound": target_action})),
                    "geosite" => routing_rules.push(json!({"rule_set": [r_match], "outbound": target_action})),
                    "geoip" => routing_rules.push(json!({"rule_set": [r_match], "outbound": target_action})),
                    "ip_cidr" => routing_rules.push(json!({"ip_cidr": [r_match], "outbound": target_action})),
                    _ => {}
                }
            }
        }
    }

    // Standard high-priority DNS rule
    routing_rules.push(json!({
        "protocol": "dns",
        "outbound": "dns-out"
    }));

    // Local Paths
    let _geoip_path = app_data_path.join("geoip.db");
    let _geosite_path = app_data_path.join("geosite.db");

    // Outbounds
    let mut final_proxy = outbound_node.clone();
    if !final_proxy.get("type").is_some() {
        // Fallback placeholder if no valid node type
        final_proxy = json!({ "type": "direct", "tag": "proxy" });
    } else {
        final_proxy["tag"] = json!("proxy");
    }

    let log_path_str = app_data_path.join("box.log");
    let _log_path_val = log_path_str.to_str().unwrap_or("box.log");
    
    // 3. DNS Rules Logic
    let mut dns_rules = Vec::new();
    
    // 代理服务器域名使用当地DNS解析，防止循环
    if let Some(server) = outbound_node.get("server").and_then(|v| v.as_str()) {
        dns_rules.push(json!({
            "domain": [server],
            "server": "cn-dns"
        }));
    }

    if !global_proxy {
        dns_rules.push(json!({ "rule_set": "geosite-cn", "server": "cn-dns" }));
    }

    let mut config = json!({
        "log": { 
            "level": "info", 
            "timestamp": true,
            "output": app_data_path.join("engine.log").to_string_lossy()
        },
        "dns": {
            "servers": if proxy_mode == "tun" {
                vec![
                    json!({
                        "tag": "local-dns",
                        "address": "local",
                        "detour": "direct"
                    }),
                    json!({
                        "tag": "cn-dns",
                        "address": "223.5.5.5",
                        "detour": "direct"
                    }),
                    json!({
                        "tag": "global-dns",
                        "address": "https://1.1.1.1/dns-query",
                        "detour": "proxy",
                        "address_resolver": "local-dns"
                    }),
                    json!({
                        "tag": "google-dns",
                        "address": "https://8.8.8.8/dns-query",
                        "detour": "proxy",
                        "address_resolver": "local-dns"
                    })
                ]
            } else {
                vec![
                    json!({
                        "tag": "cn-dns",
                        "address": "223.5.5.5",
                        "detour": "direct"
                    }),
                    json!({
                        "tag": "global-dns",
                        "address": "8.8.8.8",
                        "detour": "proxy"
                    })
                ]
            },
            "rules": dns_rules,
            "final": "global-dns",
            "disable_cache": false,
            "disable_expire": false
        },
        "inbounds": inbounds,
        "outbounds": [
            final_proxy,
            { "type": "direct", "tag": "direct" },
            { "type": "block", "tag": "block" },
            { "type": "dns", "tag": "dns-out" }
        ],
        "route": {
            "rule_set": if global_proxy { 
                vec![] 
            } else { 
                let mut rules = vec![
                    json!({
                        "tag": "geosite-cn",
                        "type": "remote",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs",
                        "download_detour": "direct"
                    }),
                    json!({
                        "tag": "geoip-cn",
                        "type": "remote",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs",
                        "download_detour": "direct"
                    })
                ];
                rules.extend(rule_sets);
                rules
            },
            "rules": routing_rules,
            "final": "proxy",
            "auto_detect_interface": true
        },
        "experimental": {
            "clash_api": {
                "external_controller": "127.0.0.1:9090",
                "store_selected": false
            }
        }
    });

    // I-5: Only add DNS strategy for TUN mode, avoid empty string
    if proxy_mode == "tun" {
        config["dns"]["strategy"] = json!("prefer_ipv4");
    }

    Ok(config)
}

