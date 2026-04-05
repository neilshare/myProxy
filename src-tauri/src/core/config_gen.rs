use serde_json::{json, Value};

/// Generates the full sing-box config.json based on all available nodes, selected node, mode, and custom rules
pub fn generate_config(
    proxy_mode: &str, // "system" or "tun"
    all_nodes: Vec<Value>, // all available nodes
    selected_node_id: &str, // the currently selected node ID
    user_rules: Vec<Value>, 
    rule_subs: Vec<Value>,
    _dns_config: Value, 
    port_config: &Value,
    app_data_path: &std::path::Path,
) -> Result<Value, String> {
    // 1. Port Logic
    let http_port = port_config.get("http").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(7890);
    let socks_port = port_config.get("socks").and_then(|v| v.as_u64()).map(|v| v as u16).unwrap_or(7891);
    
    if http_port == 0 || socks_port == 0 {
        return Err("端口号不能为0".to_string());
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
        let tun_ipv4 = port_config.get("tun_ipv4").and_then(|v| v.as_str()).unwrap_or("198.18.0.1/15");
        let tun_ipv6 = port_config.get("tun_ipv6").and_then(|v| v.as_str()).unwrap_or("fdfe:dcba:9876::1/126");
        let tun_mtu = port_config.get("tun_mtu").and_then(|v| v.as_u64()).unwrap_or(9000);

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
            "sniff_override_destination": true
        }));
    }

    // 2. Outbounds Logic
    let mut outbounds = Vec::new();
    let mut node_tags = Vec::new();

    for node in all_nodes {
        let id = node["id"].as_str().unwrap_or("");
        if id.is_empty() { continue; }
        
        let mut config = node["config"].clone();
        if config.is_null() { continue; }
        
        config["tag"] = json!(id);
        outbounds.push(config);
        node_tags.push(id.to_string());
    }

    // If no nodes, add a dummy direct for the proxy tag
    if node_tags.is_empty() {
        outbounds.push(json!({ "type": "direct", "tag": "no-nodes-fallback" }));
        node_tags.push("no-nodes-fallback".to_string());
    }

    // Add the "proxy" selector group
    outbounds.insert(0, json!({
        "type": "selector",
        "tag": "proxy",
        "outbounds": node_tags,
        "default": if node_tags.contains(&selected_node_id.to_string()) { selected_node_id } else { &node_tags[0] }
    }));

    outbounds.push(json!({ "type": "direct", "tag": "direct" }));
    outbounds.push(json!({ "type": "block", "tag": "block" }));
    outbounds.push(json!({ "type": "dns", "tag": "dns-out" }));

    // 3. Routing Logic
    let mut rule_sets = Vec::new();
    let mut routing_rules = Vec::new();
    let mut available_rule_set_tags: Vec<String> = Vec::new();

    let cache_dir = app_data_path.join("rule_cache");
    let _ = std::fs::create_dir_all(&cache_dir);

    // 3.1 Clash Mode High Priority Rules
    routing_rules.push(json!({ "clash_mode": "Direct", "outbound": "direct" }));
    routing_rules.push(json!({ "clash_mode": "Global", "outbound": "proxy" }));

    // 3.2 Basic Rules
    if proxy_mode == "tun" {
        routing_rules.push(json!({ "ip_is_private": true, "outbound": "direct" }));
        routing_rules.push(json!({ "protocol": "dns", "outbound": "dns-out" }));
        routing_rules.push(json!({ "ip_cidr": ["127.0.0.0/8", "::1/128"], "outbound": "direct" }));
    }

    // 3.3 Rule Sets
    for sub in rule_subs {
        let tag = sub["tag"].as_str().unwrap_or("remote-rules");
        let enabled = sub["enabled"].as_bool().unwrap_or(true);
        if !enabled { continue; }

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

    // 3.4 Custom User Rules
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
                "geosite" => {
                    let tag = if r_match == "cn" { "geosite-cn" } else { r_match };
                    if available_rule_set_tags.contains(&tag.to_string()) {
                        routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}))
                    }
                },
                "geoip" => {
                    let tag = if r_match == "cn" { "geoip-cn" } else { r_match };
                    if available_rule_set_tags.contains(&tag.to_string()) {
                        routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}))
                    }
                },
                "ip_cidr" => routing_rules.push(json!({"ip_cidr": [r_match], "outbound": target_action})),
                _ => {}
            }
        }
    }

    // Default DNS rule
    routing_rules.push(json!({ "protocol": "dns", "outbound": "dns-out" }));

    // 4. DNS Logic
    let mut dns_rules = Vec::new();
    if available_rule_set_tags.contains(&"geosite-cn".to_string()) {
        dns_rules.push(json!({ "rule_set": "geosite-cn", "server": "cn-dns" }));
    }

    let mut config = json!({
        "log": { 
            "level": "info", 
            "timestamp": true,
            "output": app_data_path.join("engine.log").to_string_lossy()
        },
        "dns": {
            "servers": [
                { "tag": "cn-dns", "address": "223.5.5.5", "detour": "direct" },
                { "tag": "global-dns", "address": "8.8.8.8", "detour": "proxy" }
            ],
            "rules": dns_rules,
            "final": "global-dns"
        },
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": {
            "rule_set": rule_sets,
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

    if proxy_mode == "tun" {
        config["dns"]["strategy"] = json!("prefer_ipv4");
    }

    Ok(config)
}
