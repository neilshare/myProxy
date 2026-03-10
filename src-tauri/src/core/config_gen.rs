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
) -> Value {
    // 1. Port Logic
    let http_port = port_config.get("http").and_then(|v| v.as_u64()).unwrap_or(7890) as u16;
    let socks_port = port_config.get("socks").and_then(|v| v.as_u64()).unwrap_or(7891) as u16;
    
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
        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": "sing-box-tun",
            "mtu": 9000,
            "auto_route": true,
            "strict_route": false,
            "sniff": true,
            "sniff_override_destination": true
        }));
    }

    // 2. Routing Logic
    let mut rule_sets = Vec::new();
    let mut routing_rules = Vec::new();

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
            "action": action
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
                "domain_suffix" => routing_rules.push(json!({"domain_suffix": [r_match], "action": target_action})),
                "domain_keyword" => routing_rules.push(json!({"domain_keyword": [r_match], "action": target_action})),
                "geosite" => routing_rules.push(json!({"geosite": [r_match], "action": target_action})),
                "geoip" => routing_rules.push(json!({"geoip": [r_match], "action": target_action})),
                "ip_cidr" => routing_rules.push(json!({"ip_cidr": [r_match], "action": target_action})),
                _ => {}
            }
        }
    }

    // Standard high-priority DNS rule
    routing_rules.push(json!({
        "protocol": "dns",
        "action": "dns-out"
    }));

    // Local Paths
    let geoip_path = app_data_path.join("geoip.db");
    let geosite_path = app_data_path.join("geosite.db");

    // Outbounds
    let mut final_proxy = outbound_node.clone();
    if final_proxy.is_object() {
        final_proxy["tag"] = json!("proxy");
    } else {
        // Fallback placeholder if no node selected
        final_proxy = json!({ "type": "direct", "tag": "proxy" });
    }

    json!({
        "log": { "level": "info", "timestamp": true },
        "dns": {
            "servers": [
                {
                    "tag": "cn-dns",
                    "address": "223.5.5.5",
                    "address_resolver": "direct",
                    "detour": "direct"
                },
                {
                    "tag": "global-dns",
                    "address": "8.8.8.8",
                    "address_resolver": "proxy",
                    "detour": "proxy"
                }
            ],
            "rules": [
                { "rule_set": "geosite-cn", "server": "cn-dns" },
                { "server": "global-dns" }
            ],
            "final": "global-dns",
            "enable_cache": true,
            "enable_expire": true
        },
        "inbounds": inbounds,
        "outbounds": [
            final_proxy,
            { "type": "direct", "tag": "direct" },
            { "type": "block", "tag": "block" },
            { "type": "dns", "tag": "dns-out" }
        ],
        "route": {
            "geoip": {
                "path": geoip_path.to_str().unwrap_or("geoip.db"),
                "download_url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip.srs",
                "download_detour": "direct"
            },
            "geosite": {
                "path": geosite_path.to_str().unwrap_or("geosite.db"),
                "download_url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite.srs",
                "download_detour": "direct"
            },
            "rule_set": rule_sets,
            "rules": routing_rules,
            "final": "proxy",
            "auto_detect_interface": true
        }
    })
}

