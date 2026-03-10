use serde_json::{json, Value};

/// Generates the full sing-box config.json based on selected node, mode, and custom rules
pub fn generate_config(
    proxy_mode: &str, // "system" or "tun"
    outbound_node: Value, // the selected node configuration (e.g. vmess/vless)
    user_rules: Vec<Value>, 
    dns_config: Value,
    port_config: &Value,
) -> Value {

    let socks_port = port_config.get("socks").and_then(|v| v.as_u64()).unwrap_or(2080) as u16;
    let mixed_port = port_config.get("mixed").and_then(|v| v.as_u64()).unwrap_or(2081) as u16;
    let allow_lan = port_config.get("allow_lan").and_then(|v| v.as_bool()).unwrap_or(true);
    let listen_addr = if allow_lan { "0.0.0.0" } else { "127.0.0.1" };

    let mut inbounds = vec![
        json!({
            "type": "mixed",
            "tag": "mixed-in",
            "listen": listen_addr,
            "listen_port": mixed_port,
        }),
        json!({
            "type": "socks",
            "tag": "socks-in",
            "listen": listen_addr,
            "listen_port": socks_port,
        }),
    ];

    if proxy_mode == "tun" {
        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": "sing-box-tun",
            "inet4_address": "172.19.0.1/30",
            "auto_route": true,
            "strict_route": true,
            "stack": "system",
            "sniff": true
        }));
    }

    let mut routing_rules = vec![
        json!({"protocol": "dns", "outbound": "dns-out"}),
    ];

    // Read custom user rules from frontend format onto sing-box format
    for rule in user_rules {
        let r_type = rule["type"].as_str().unwrap_or("");
        let r_match = rule["match"].as_str().unwrap_or("");
        let r_policy = rule["policy"].as_str().unwrap_or("proxy");

        // Validate policy name matches valid outbounds
        let target_outbound = match r_policy {
            "proxy" => {
                // If a node exists and has a tag, use it, else default to 'proxy'
                if let Some(tag) = outbound_node["tag"].as_str() {
                    tag.to_string()
                } else {
                    "proxy".to_string()
                }
            },
            "direct" => "direct".to_string(),
            "block" => "block".to_string(),
            _ => "direct".to_string()
        };

        if r_match.is_empty() {
             routing_rules.push(json!({ "outbound": target_outbound }));
        } else {
             // Depending on the rule type format the JSON correctly
             match r_type {
                "domain_suffix" => routing_rules.push(json!({"domain_suffix": [r_match], "outbound": target_outbound})),
                "domain_keyword" => routing_rules.push(json!({"domain_keyword": [r_match], "outbound": target_outbound})),
                "geosite" => routing_rules.push(json!({"geosite": [r_match], "outbound": target_outbound})),
                "geoip" => routing_rules.push(json!({"geoip": [r_match], "outbound": target_outbound})),
                "ip_cidr" => routing_rules.push(json!({"ip_cidr": [r_match], "outbound": target_outbound})),
                _ => {}
            }
        }
    }

    // Default catch-all (Optional base rules)
    routing_rules.push(json!({"geosite": ["cn"], "geoip": ["cn"], "outbound": "direct"}));

    // If outbound node is an object without a tag, give it a default one so it acts predictably 
    let mut final_outbound = outbound_node.clone();
    if final_outbound.is_object() && final_outbound.get("tag").is_none() && final_outbound.get("type").is_some() {
         final_outbound["tag"] = json!("proxy");
    }

    // Process custom DNS variables
    let remote_dns = dns_config.get("remote").and_then(|v| v.as_str()).unwrap_or("tls://8.8.8.8");
    let local_dns = dns_config.get("local").and_then(|v| v.as_str()).unwrap_or("223.5.5.5");

    json!({
        "experimental": {
            "clash_api": {
                "external_controller": "127.0.0.1:9090"
            }
        },
        "log": {
            "level": "info",
            "timestamp": true
        },
        "dns": {
            "servers": [
                {"tag": "remote", "address": remote_dns},
                {"tag": "local", "address": local_dns, "detour": "direct"}
            ],
            "rules": [
                {"geosite": ["cn"], "server": "local"}
            ]
        },
        "inbounds": inbounds,
        "outbounds": [
            final_outbound,
            {
                "type": "direct",
                "tag": "direct"
            },
            {
                "type": "block",
                "tag": "block"
            },
            {
                "type": "dns",
                "tag": "dns-out"
            }
        ],
        "route": {
            "rules": routing_rules,
            "auto_detect_interface": true
        }
    })
}
