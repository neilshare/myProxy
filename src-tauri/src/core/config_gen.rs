use serde_json::{json, Value};

fn normalize_dns_server(server_type: Option<&str>, server: &str) -> String {
    let Some(server_type) = server_type else {
        return server.to_string();
    };

    let scheme = format!("{}://", server_type);
    if let Some(stripped) = server.strip_prefix(&scheme) {
        return stripped.trim_end_matches('/').to_string();
    }

    server.to_string()
}

fn is_remote_dns_server(server: &Value) -> bool {
    matches!(
        server.get("type").and_then(|v| v.as_str()),
        Some("tls" | "https" | "h3" | "quic" | "tcp")
    )
}

fn node_proxy_type(node: &Value) -> Option<&str> {
    node.get("config")
        .and_then(|config| config.get("type"))
        .and_then(|value| value.as_str())
        .or_else(|| node.get("type").and_then(|value| value.as_str()))
}

fn is_dialer_node(node: &Value) -> bool {
    matches!(
        node_proxy_type(node),
        Some(
            "shadowsocks"
                | "ss"
                | "vmess"
                | "vless"
                | "trojan"
                | "anytls"
                | "hysteria2"
                | "hy2"
                | "tuic"
        )
    ) && node
        .get("config")
        .and_then(|config| config.get("server"))
        .and_then(|value| value.as_str())
        .or_else(|| node.get("server").and_then(|value| value.as_str()))
        .is_some()
}

/// Generates the full sing-box config.json based on all available nodes, selected node, mode, and routing settings
#[allow(clippy::too_many_arguments)]
pub fn generate_config(
    proxy_mode: &str,       // "system", "tun", "rule", "global"
    all_nodes: Vec<Value>,  // all available nodes
    selected_node_id: &str, // the currently selected node ID
    user_rules: Vec<Value>,
    rule_subs: Vec<Value>,
    dns_config: Value,
    port_config: &Value,
    routing_settings: Value,
    app_data_path: &std::path::Path,
    clash_secret: &str, // H-2: Clash API authentication secret
) -> Result<Value, String> {
    // Extract routing settings with defaults
    let bypass_cn = routing_settings
        .get("bypass_cn")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let bypass_lan = routing_settings
        .get("bypass_lan")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let china_dns = routing_settings
        .get("china_dns")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    // 1. Port Logic
    let read_port = |name: &str, default: u16| -> Result<u16, String> {
        match port_config.get(name).and_then(|value| value.as_u64()) {
            None => Ok(default),
            Some(0) => Err(format!("Port {name} must be greater than zero")),
            Some(value) => {
                u16::try_from(value).map_err(|_| format!("Port {name} is outside the valid range"))
            }
        }
    };
    let http_port = read_port("http", 27890)?;
    let socks_port = read_port("socks", 27891)?;

    let mut inbounds = vec![
        json!({
            "type": "http",
            "tag": "http-in",
            "listen": "127.0.0.1",
            "listen_port": http_port
        }),
        json!({
            "type": "socks",
            "tag": "socks-in",
            "listen": "127.0.0.1",
            "listen_port": socks_port
        }),
    ];

    if proxy_mode == "tun" {
        let tun_ipv4 = port_config
            .get("tun_ipv4")
            .and_then(|v| v.as_str())
            .unwrap_or("198.18.0.1/15");
        let tun_ipv6 = port_config
            .get("tun_ipv6")
            .and_then(|v| v.as_str())
            .unwrap_or("fdfe:dcba:9876::1/126");
        let tun_mtu = port_config
            .get("tun_mtu")
            .and_then(|v| v.as_u64())
            .unwrap_or(9000);

        let interface_name = if cfg!(target_os = "macos") {
            "utun233"
        } else {
            "myProxy-tun"
        };

        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": interface_name,
            "address": [tun_ipv4, tun_ipv6],
            "mtu": tun_mtu,
            "auto_route": true,
            "strict_route": true,
            "stack": "system"
        }));
    }

    // 2. Outbounds Logic — H-1: Generate selector with ALL nodes as individual outbounds
    let mut outbounds = Vec::new();
    let mut proxy_servers = Vec::new();
    let mut node_tags: Vec<String> = Vec::new();

    // Generate individual outbounds for ALL available nodes
    for node in &all_nodes {
        if !is_dialer_node(node) {
            continue;
        }

        let node_id = match node["id"].as_str() {
            Some(id) if !id.is_empty() => id,
            _ => continue,
        };

        let node_tag = format!("node-{}", node_id);
        let mut node_outbound = json!({ "tag": node_tag });

        if let Some(node_json) = node.as_object() {
            for (k, v) in node_json {
                if k == "config" {
                    if let Some(config_obj) = v.as_object() {
                        for (ck, cv) in config_obj {
                            node_outbound[ck] = cv.clone();
                        }
                    }
                } else if k != "id" && k != "name" && k != "sub_tag" && k != "tag" {
                    node_outbound[k] = v.clone();
                }
            }
        }
        // Force the tag to our unique format (overwrite any tag from config)
        node_outbound["tag"] = json!(node_tag);

        // Collect server addresses for DNS bypass (avoid bootstrap loops)
        if let Some(server) = node.get("config").and_then(|c| c["server"].as_str()) {
            proxy_servers.push(server.to_string());
        } else if let Some(server) = node["server"].as_str() {
            proxy_servers.push(server.to_string());
        }

        outbounds.push(node_outbound);
        node_tags.push(node_tag);
    }

    // Build the selector outbound (tag="proxy") that references all node outbounds
    let selected_tag = format!("node-{}", selected_node_id);
    let default_tag = if node_tags.contains(&selected_tag) {
        selected_tag
    } else if !node_tags.is_empty() {
        node_tags[0].clone()
    } else {
        "direct".to_string()
    };

    let mut selector_outbounds = node_tags.clone();
    selector_outbounds.push("direct".to_string()); // always allow "direct" as fallback

    // Insert selector at the beginning (conventional ordering)
    outbounds.insert(
        0,
        json!({
            "type": "selector",
            "tag": "proxy",
            "outbounds": selector_outbounds,
            "default": default_tag
        }),
    );

    outbounds.push(json!({ "type": "direct", "tag": "direct" }));
    outbounds.push(json!({ "type": "block", "tag": "block" }));

    // 3. DNS Logic
    let mut dns_servers = vec![
        json!({ "type": "udp", "tag": "cn-dns", "server": "223.5.5.5" }),
        json!({ "type": "tls", "tag": "global-dns", "server": "8.8.8.8", "detour": "proxy" }),
    ];

    if let Some(user_dns) = dns_config.as_array() {
        for s in user_dns {
            let mut s_updated = s.clone();
            // Ensure type is present for compatibility with sing-box 1.12+
            if s_updated.get("type").is_none() {
                s_updated["type"] = json!("udp");
            }
            // Rename address to server for 1.12+
            if let Some(addr) = s_updated.get("address") {
                s_updated["server"] = addr.clone();
                if let Some(obj) = s_updated.as_object_mut() {
                    obj.remove("address");
                }
            }
            if let Some(server) = s_updated.get("server").and_then(|v| v.as_str()) {
                let server_type = s_updated.get("type").and_then(|v| v.as_str());
                s_updated["server"] = json!(normalize_dns_server(server_type, server));
            }
            if is_remote_dns_server(&s_updated) && s_updated.get("detour").is_none() {
                s_updated["detour"] = json!("proxy");
            }
            dns_servers.push(s_updated);
        }
    }

    let mut dns_rules = vec![
        // Bootstrap: Ensure we can resolve rule providers without Geo databases
        json!({
            "domain": [
                "github.com",
                "githubusercontent.com",
                "raw.githubusercontent.com",
                "github-releases.githubusercontent.com"
            ],
            "server": "cn-dns"
        }),
        json!({ "clash_mode": "Direct", "server": "cn-dns" }),
        json!({ "clash_mode": "Global", "server": "global-dns" }),
    ];

    // Domain bypass for ALL node servers to avoid bootstrap loops
    {
        let mut domains: Vec<String> = proxy_servers
            .into_iter()
            .filter(|s| s.parse::<std::net::IpAddr>().is_err())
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
    routing_rules.push(
        json!({ "action": "sniff", "sniffer": ["http", "tls", "quic", "dns"], "timeout": "300ms" }),
    );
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

    // Rule Subscriptions & Geo Data
    let cache_dir = app_data_path.join("rule_cache");
    let geosite_path = cache_dir.join("geosite-cn.srs");
    let geoip_path = cache_dir.join("geoip-cn.srs");

    let geosite_exists = geosite_path.exists();
    let geoip_exists = geoip_path.exists();

    // 1. Static Bootstrap Bypass (If SRS files are missing)
    if !geosite_exists || !geoip_exists {
        routing_rules.push(json!({
            "domain_suffix": [".cn", ".baidu.com", ".aliyun.com", ".alipay.com", ".qq.com", ".jd.com"], 
            "outbound": "direct" 
        }));
    }

    // 2. Rule Subscriptions
    for sub in rule_subs {
        let tag = sub["tag"].as_str().unwrap_or("remote-rules");
        if !sub["enabled"].as_bool().unwrap_or(true) {
            continue;
        }

        // Keep rule tags consistent with the download command. Besides
        // preventing path traversal, this avoids generating a config that
        // points at a cache file which could never have been written.
        if tag.is_empty()
            || !tag.chars().all(|character| {
                character.is_alphanumeric() || character == '-' || character == '_'
            })
        {
            log::warn!("Ignoring rule subscription with an invalid tag");
            continue;
        }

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
                "url": "https://cdn.jsdelivr.net/gh/SagerNet/sing-geosite@rule-set/geosite-cn.srs",
                "download_detour": "direct",
                "update_interval": "7d"
            }));
            available_rule_set_tags.push("geosite-cn".to_string());
        }
        if !available_rule_set_tags.contains(&"geoip-cn".to_string()) {
            rule_sets.push(json!({
                "type": "remote",
                "tag": "geoip-cn",
                "format": "binary",
                "url": "https://cdn.jsdelivr.net/gh/SagerNet/sing-geoip@rule-set/geoip-cn.srs",
                "download_detour": "direct",
                "update_interval": "7d"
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
                "domain_suffix" => routing_rules
                    .push(json!({"domain_suffix": [r_match], "outbound": target_action})),
                "domain_keyword" => routing_rules
                    .push(json!({"domain_keyword": [r_match], "outbound": target_action})),
                "geosite" => {
                    let tag = if r_match == "cn" {
                        "geosite-cn".to_string()
                    } else {
                        r_match.to_string()
                    };
                    routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}));
                }
                "geoip" => {
                    let tag = if r_match == "cn" {
                        "geoip-cn".to_string()
                    } else {
                        r_match.to_string()
                    };
                    routing_rules.push(json!({"rule_set": [tag], "outbound": target_action}));
                }
                "ip_cidr" => {
                    routing_rules.push(json!({"ip_cidr": [r_match], "outbound": target_action}))
                }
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
            "strategy": "prefer_ipv4"
        },
        "inbounds": inbounds,
        "outbounds": outbounds,
        "route": {
            "rule_set": rule_sets,
            "rules": routing_rules,
            "final": "proxy",
            "auto_detect_interface": true,
            "default_domain_resolver": "cn-dns"
        },
        "experimental": {
            "cache_file": {
                "enabled": true,
                "path": app_data_path.join("cache.db").to_string_lossy()
            },
            "clash_api": {
                "external_controller": "127.0.0.1:9090",
                "secret": clash_secret,
                "access_control_allow_origin": ["http://tauri.localhost"],
                "access_control_allow_private_network": false
            }
        }
    });

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_scheme_from_tls_dns_server_values() {
        let config = generate_config(
            "rule",
            vec![],
            "",
            vec![],
            vec![],
            json!([{ "tag": "user-remote-dns", "type": "tls", "server": "tls://8.8.8.8" }]),
            &json!({ "http": 2081, "socks": 2080 }),
            json!({ "bypass_cn": true, "bypass_lan": true, "china_dns": true }),
            std::path::Path::new("."),
            "secret",
        )
        .expect("config should generate");

        let servers = config["dns"]["servers"].as_array().expect("dns servers");
        let remote = servers
            .iter()
            .find(|server| server["tag"] == "user-remote-dns")
            .expect("user remote dns server");

        assert_eq!(remote["type"], "tls");
        assert_eq!(remote["server"], "8.8.8.8");
    }

    #[test]
    fn remote_dns_servers_detour_through_proxy() {
        let config = generate_config(
            "tun",
            vec![],
            "",
            vec![],
            vec![],
            json!([{ "tag": "user-remote-dns", "type": "tls", "server": "8.8.8.8" }]),
            &json!({ "http": 2081, "socks": 2080 }),
            json!({ "bypass_cn": true, "bypass_lan": true, "china_dns": true }),
            std::path::Path::new("."),
            "secret",
        )
        .expect("config should generate");

        let servers = config["dns"]["servers"].as_array().expect("dns servers");
        let global = servers
            .iter()
            .find(|server| server["tag"] == "global-dns")
            .expect("global dns server");
        let user_remote = servers
            .iter()
            .find(|server| server["tag"] == "user-remote-dns")
            .expect("user remote dns server");

        assert_eq!(global["detour"], "proxy");
        assert_eq!(user_remote["detour"], "proxy");
    }

    #[test]
    fn skips_imported_clash_policy_groups_when_generating_node_outbounds() {
        let config = generate_config(
            "tun",
            vec![
                json!({
                    "id": "real-node",
                    "name": "real",
                    "type": "vmess",
                    "config": {
                        "type": "vmess",
                        "tag": "real",
                        "server": "example.com",
                        "server_port": 443,
                        "uuid": "00000000-0000-0000-0000-000000000000",
                        "security": "auto"
                    }
                }),
                json!({
                    "id": "group",
                    "name": "自动选择",
                    "type": "urltest",
                    "config": {
                        "type": "urltest",
                        "tag": "自动选择"
                    }
                }),
                json!({
                    "id": "direct-node",
                    "name": "direct",
                    "type": "direct",
                    "config": {
                        "type": "direct",
                        "tag": "direct"
                    }
                }),
            ],
            "real-node",
            vec![],
            vec![],
            json!([]),
            &json!({ "http": 2081, "socks": 2080 }),
            json!({ "bypass_cn": true, "bypass_lan": true, "china_dns": true }),
            std::path::Path::new("."),
            "secret",
        )
        .expect("config should generate");

        let outbounds = config["outbounds"].as_array().expect("outbounds");
        assert!(outbounds
            .iter()
            .any(|outbound| outbound["tag"] == "node-real-node"));
        assert!(!outbounds
            .iter()
            .any(|outbound| outbound["tag"] == "node-group"));
        assert!(!outbounds
            .iter()
            .any(|outbound| outbound["tag"] == "node-direct-node"));

        let selector = outbounds
            .iter()
            .find(|outbound| outbound["tag"] == "proxy")
            .expect("proxy selector");
        assert_eq!(selector["outbounds"], json!(["node-real-node", "direct"]));
    }
}
