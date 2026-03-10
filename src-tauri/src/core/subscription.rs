use serde_json::{json, Value};
use base64::{engine::general_purpose, Engine as _};
use std::time::{SystemTime, UNIX_EPOCH};

/// Fetch subscription text from URL
pub async fn fetch_subscription(url: &str) -> Result<String, String> {
    let response = reqwest::get(url).await.map_err(|e| e.to_string())?;
    let text = response.text().await.map_err(|e| e.to_string())?;
    Ok(text)
}

fn generate_id() -> String {
    let start = SystemTime::now();
    let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap();
    format!("{:x}", since_the_epoch.as_micros())
}

/// Parse subscription text into a list of generic node definitions
pub fn parse_subscription(content: &str) -> Vec<Value> {
    let mut nodes = Vec::new();
    
    // Basic detection for Base64 (V2Ray format commonly used)
    let decoded_content = if let Ok(bytes) = general_purpose::STANDARD.decode(content.trim()) {
        String::from_utf8(bytes).unwrap_or_else(|_| content.to_string())
    } else {
        content.to_string()
    };

    for line in decoded_content.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        
        if line.starts_with("vmess://") {
            if let Ok(vmess_data) = general_purpose::STANDARD.decode(&line[8..]) {
                if let Ok(vmess_json) = String::from_utf8(vmess_data) {
                    if let Ok(parsed) = serde_json::from_str::<Value>(&vmess_json) {
                        let name = parsed["ps"].as_str().unwrap_or("Vmess Node").to_string();
                        let server = parsed["add"].as_str().unwrap_or("127.0.0.1");
                        let port = parsed["port"].as_u64().unwrap_or(443) as u16;
                        let uuid = parsed["id"].as_str().unwrap_or("");

                        // Map to sing-box outbound config format
                        let singbox_config = json!({
                            "type": "vmess",
                            "tag": name,
                            "server": server,
                            "server_port": port,
                            "uuid": uuid,
                            "security": "auto",
                            "alter_id": parsed["aid"].as_u64().unwrap_or(0) as u16,
                        });

                        nodes.push(json!({
                            "id": generate_id(),
                            "name": name,
                            "type": "vmess",
                            "config": singbox_config
                        }));
                    }
                }
            }
        } else if line.starts_with("vless://") {
            let parts: Vec<&str> = line[8..].split('@').collect();
            if parts.len() == 2 {
                let uuid = parts[0];
                let remain: Vec<&str> = parts[1].split(':').collect();
                if remain.len() > 1 {
                    let host = remain[0];
                    let port_and_name: Vec<&str> = remain[1].split('#').collect();
                    let port = port_and_name[0].parse::<u16>().unwrap_or(443);
                    let name = if port_and_name.len() > 1 { port_and_name[1] } else { "Vless Node" };

                    let singbox_config = json!({
                        "type": "vless",
                        "tag": name,
                        "server": host,
                        "server_port": port,
                        "uuid": uuid,
                    });

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "vless",
                        "config": singbox_config
                    }));
                }
            }
        }
    }
    
    // Check if it's Clash YAML (if basic check didn't pick up nodes, or it's a raw YAML string)
    if nodes.is_empty() {
        if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&decoded_content) {
            if let Some(proxies) = yaml.get("proxies").and_then(|p| p.as_sequence()) {
                for proxy in proxies {
                    if let Ok(mut json_proxy) = serde_json::to_value(proxy) {
                        let name = json_proxy["name"].as_str().unwrap_or("Clash Node").to_string();
                        let proxy_type = json_proxy["type"].as_str().unwrap_or("unknown").to_string();
                        
                        // We set original tag to name to fit sing-box routing
                        json_proxy["tag"] = json!(name.clone());

                        nodes.push(json!({
                            "id": generate_id(),
                            "name": name,
                            "type": proxy_type,
                            "config": json_proxy
                        }));
                    }
                }
            }
        }
    }

    nodes
}
