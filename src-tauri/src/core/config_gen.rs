use serde_json::{json, Value};

/// Generates the full sing-box config.json based on all available nodes, selected node, mode, and routing settings
pub fn generate_config(
    proxy_mode: &str, // "system", "tun", "rule", "global"
    all_nodes: Vec<Value>, // all available nodes
    selected_node_id: &str, // the currently selected node ID
    user_rules: Vec<Value>, 
    rule_subs: Vec<Value>,
    dns_config: Value, 
    port_config: &Value,
    routing_settings: Value,
    app_data_path: &std::path::Path,
) -> Result<Value, String> {
    // Extract routing settings with defaults
    let bypass_cn = routing_settings.get("bypass_cn").and_then(|v| v.as_bool()).unwrap_or(true);
    let bypass_lan = routing_settings.get("bypass_lan").and_then(|v| v.as_bool()).unwrap_or(true);
    let china_dns = routing_settings.get("china_dns").and_then(|v| v.as_bool()).unwrap_or(true);

    // 1. Port Logic
    let http_port = port_config.get("http").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(27890);
    let socks_port = port_config.get("socks").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(27891);
    
    let mut inbounds = vec![
        json!({
            "type": "http",
            "tag": "http-in",
            "listen": "127.0.0.1",
            "listen_port": http_port,
            "sniff": true
        }),
        json!({
            "type": "socks",
            "tag": "socks-in",
            "listen": "127.0.0.1",
            "listen_port": socks_port,
            "sniff": true
        }),
    ];

    if proxy_mode == "tun" {
        let tun_ipv4 = port_config.get("tun_ipv4").and_then(|v| v.as_str()).unwrap_or("198.18.0.1/15");
        let tun_ipv6 = port_config.get("tun_ipv6").and_then(|v| v.as_str()).unwrap_or("fdfe:dcba:9876::1/126");
        let tun_mtu = port_config.get("tun_mtu").and_then(|v| v.as_u64()).unwrap_or(9000);

        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": "myProxy-tun",
            "address": [tun_ipv4, tun_ipv6],
            "mtu": tun_mtu,
            "auto_route": true,
            "strict_route": true,
            "stack": "system",
            "sniff": true
        }));
    }

    // 2. Outbounds Logic
    let mut outbounds = Vec::new();
    let mut proxy_servers = Vec::new();

    // proxy outbound (the selected one)
    let mut proxy_outbound = json!({ "tag": "proxy" });
    let selected_node = all_nodes.iter().find(|n| n["id"].as_str() == Some(selected_node_id));
    
    if let Some(node) = selected_node {
        if let Some(node_json) = node.as_object() {
            for (k, v) in node_json {
                if k != "id" && k != "name" && k != "sub_tag" {
                    proxy_outbound[k] = v.clone();
                }
            }
        }
        if let Some(server) = node["server"].as_str() {
            proxy_servers.push(server.to_string());
        }
    } else {
        proxy_outbound = json!({ "type": "direct", "tag": "proxy" });
    }
    
    outbounds.push(proxy_outbound);
    outbounds.push(json!({ "type": "direct", "tag": "direct" }));
    outbounds.push(json!({ "type": "block", "tag": "block" }));
    outbounds.push(json!({ "type": "dns", "tag": "dns-out" }));

    // 3. DNS Logic
    let mut dns_servers = vec![
        json!({ "tag": "cn-dns", "address": "223.5.5.5", "detour": "direct" }),
        json!({ "tag": "global-dns", "address": "8.8.8.8" }),
    ];

    if let Some(user_dns) = dns_config.as_array() {
        for s in user_dns {
            dns_servers.push(s.clone());
        }
    }

    let mut dns_rules = vec![
        json!({ "outbound": "any", "server": "cn-dns" }),
        json!({ "clash_mode": "Direct", "server": "cn-dns" }),
        json!({ "clash_mode": "Global", "server": "global-dns" })
    ];

    // Added domain bypass for selected node servers to avoid bootstrap loops
    if !proxy_servers.is_empty() {
        let mut domains: Vec<String> = proxy_servers.into_iter()
            .filter(|s| !s.parse::<std::net::IpAddr>().is_ok())
            .collect();
        domains.sort();
        domains.dedup();
        if !domains.is_empty() {
            dns_rules.push(json!({ "domain": domains, "server": "cn-dns" }));
        }
    }

    if china_dns {
        dns_rules.push(json!({ "domain_suffix": [".cn", ".baidu.com", ".aliyun.com", ".alipay.com"], "server": "cn-dns" }));
    }

    if bypass_cn {
        dns_rules.push(json!({ "rule_set": "geosite-cn", "server": "cn-dns" }));
    }

    // 4. Routing Logic
    let mut routing_rules = vec![];
    let mut rule_sets = vec![];
    let mut available_rule_set_tags = vec![];

    // High Priority Actions (Sniffing & DNS Hijacking)
    routing_rules.push(json!({ "action": "sniff", "sniffer": ["http", "tls", "quic", "dns"], "timeout": "300ms" }));
    routing_rules.push(json!({ "protocol": "dns", "action": "hijack-dns" }));

    // Clash Mode Rules
    routing_rules.push(json!({ "clash_mode": "Direct", "outbound": "direct" }));
    routing_rules.push(json!({ "clash_mode": "Global", "outbound": "proxy" }));

    // Universal Bypass (LAN)
    if bypass_lan {
        routing_rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
        routing_rules.push(json!({ "ip_cidr": ["127.0.0.0/8", "::1/128"], "outbound": "direct" }));
        routing_rules.push(json!({ "ip_cidr": ["223.5.5.5", "223.6.6.6", "119.29.29.29", "180.76.76.76"], "outbound": "direct" }));
    }

    // Rule Subscriptions
    let cache_dir = app_data_path.join("rule_cache");
    for sub in rule_subs {
        let tag = sub["tag"].as_str().unwrap_or("remote-rules");
        if !sub["enabled"].as_bool().unwrap_or(true) { continue; }

        let cache_file = cache_dir.join(format!("{}.srs", tag));
        if cache_file.exists() {
            rule_sets.push(json!({
                "type": "local",
                "tag": tag,
                "format": "binary",
                "path": cache_file.to_string_lossy()
            }));
            available_rule_set_tags.push(tag.to_string());
            
            let action = match sub["policy"].as_str().unwrap_or("proxy") {
                "reject" => "block",
                p => p,
            };
            routing_rules.push(json!({ "rule_set": tag, "outbound": action }));
        }
    }

    // Ensure geosite-cn and geoip-cn rule-sets exist for bypass
    if bypass_cn {
        if !available_rule_set_tags.contains(&"geosite-cn".to_string()) {
            rule_sets.push(json!({
                "type": "remote",
                "tag": "geosite-cn",
                "format": "binary",
                "url": "https://github.com/SagerNet/sing-geosite/raw/main/rule-set/geosite-cn.srs",
                "download_detour": "proxy"
            }));
            available_rule_set_tags.push("geosite-cn".to_string());
        }
        if !available_rule_set_tags.contains(&"geoip-cn".to_string()) {
            rule_sets.push(json!({
                "type": "remote",
                "tag": "geoip-cn",
                "format": "binary",
                "url": "https://github.com/SagerNet/sing-geoip/raw/main/rule-set/geoip-cn.srs",
                "download_detour": "proxy"
            }));
            available_rule_set_tags.push("geoip-cn".to_string());
        }
    }

    // Custom User Rules
    for rule in user_rules {
        let r_type = rule["type"].as_str().unwrap_or("");
        let r_match = rule["match"].as_str().unwrap_or("");
        let r_policy = rule["policy"].as_str().unwrap_or("proxy");

        let target_action = match r_policy {
            "proxy" => "proxy",
            "reject" => "block",
            _ => r_policy,
        };

        if r_match.is_empty() {
            routing_rules.push(json!({ "outbound": target_action }));
        } else {
            match r_type {
                "domain_suffix" => routing_rules.push(json!({"domain_suffix": [r_match], "outbound": target_action})),
                "domain_keyword" => routing_rules.push(json!({"domain_keyword": [r_match], "outbound": target_action})),
                "geosite" => {
                    let tag = if r_match == "cn" { "geosite-cn".to_string() } else { r_match.to_string() };
                    routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}));
                },
                "geoip" => {
                    let tag = if r_match == "cn" { "geoip-cn".to_string() } else { r_match.to_string() };
                    routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}));
                },
                "ip_cidr" => routing_rules.push(json!({"ip_cidr": [r_match], "outbound": target_action})),
                _ => {}
            }
        }
    }

    if bypass_cn {
        routing_rules.push(json!({ "rule_set": "geosite-cn", "outbound": "direct" }));
        routing_rules.push(json!({ "rule_set": "geoip-cn", "outbound": "direct" }));
    }

    // Ultimate Final Rule: Default to proxy
    routing_rules.push(json!({ "outbound": "proxy" }));

    // 5. Build Final Object
    let config = json!({
        "log": {
            "level": "info",
            "timestamp": true,
            "output": app_data_path.join("engine.log").to_string_lossy()
        },
        "dns": {
            "servers": dns_servers,
            "rules": dns_rules,
            "final": "global-dns",
            "strategy": "prefer_ipv4",
            "default_domain_resolver": "cn-dns"
        },
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": {
            "rule_set": rule_sets,
            "rules": routing_rules,
            "auto_detect_interface": true
        },
        "experimental": {
            "clash_api": {
                "external_controller": "127.0.0.1:9090"
            }
        }
    });

    Ok(config)
}
