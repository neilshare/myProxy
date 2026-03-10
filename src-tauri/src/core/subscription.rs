use serde_json::{json, Value};
use base64::{engine::general_purpose, Engine as _};
use std::time::{SystemTime, UNIX_EPOCH};

/// Fetch subscription text from URL
pub async fn fetch_subscription(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent("clash-verge/v1.3.8") // Use a common proxy client user agent
        .build()
        .map_err(|e| e.to_string())?;

    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    
    if !response.status().is_success() {
        return Err(format!("Server returned error: {}", response.status()));
    }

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
    
    // Improve Base64 robustness by removing all whitespace/newlines
    let trimmed_content = content.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let decoded_content = if let Ok(bytes) = general_purpose::STANDARD.decode(&trimmed_content) {
        String::from_utf8(bytes).unwrap_or_else(|_| content.to_string())
    } else {
        content.to_string()
    };

    // 1. Check if it's a sing-box JSON (directly has 'outbounds')
    if let Ok(json_val) = serde_json::from_str::<Value>(content.trim()) {
        if let Some(outbounds) = json_val.get("outbounds").and_then(|o| o.as_array()) {
            for outbound in outbounds {
                if let Some(tag) = outbound["tag"].as_str() {
                    nodes.push(json!({
                        "id": generate_id(),
                        "name": tag,
                        "type": outbound["type"].as_str().unwrap_or("unknown"),
                        "config": outbound.clone()
                    }));
                }
            }
            if !nodes.is_empty() { return nodes; }
        }
    }

    // 2. Iterate lines for URI schemes
    for line in decoded_content.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        
        if line.starts_with("vmess://") {
            let encoded_part = &line[8..];
            // Remove any trailing path items if present (e.g. #name)
            let b64_str = encoded_part.split('#').next().unwrap_or("").trim();
            
            // Try standard base64 first
            let mut decode_res = general_purpose::STANDARD.decode(b64_str);
            
            // If failed, try URL-safe base64
            if decode_res.is_err() {
                decode_res = general_purpose::URL_SAFE.decode(b64_str);
            }

            // If still failed, try padding manually if length is not multiple of 4
            if decode_res.is_err() {
                 let padded = match b64_str.len() % 4 {
                    2 => format!("{}==", b64_str),
                    3 => format!("{}=", b64_str),
                    _ => b64_str.to_string(),
                };
                decode_res = general_purpose::STANDARD.decode(&padded);
                if decode_res.is_err() {
                    decode_res = general_purpose::URL_SAFE.decode(&padded);
                }
            }

            if let Ok(vmess_data) = decode_res {
                if let Ok(vmess_json) = String::from_utf8(vmess_data) {
                    if let Ok(parsed) = serde_json::from_str::<Value>(&vmess_json) {
                        let name = parsed["ps"].as_str().unwrap_or("Vmess Node").to_string();
                        let server = parsed["add"].as_str().unwrap_or("127.0.0.1");
                        
                        // Handle port as string or number
                        let port = if let Some(p) = parsed["port"].as_u64() {
                            p as u16
                        } else {
                            parsed["port"].as_str().and_then(|s| s.parse::<u16>().ok()).unwrap_or(443)
                        };

                        let uuid = parsed["id"].as_str().unwrap_or("");
                        let alter_id = if let Some(a) = parsed["aid"].as_u64() {
                            a as u16
                        } else {
                            parsed["aid"].as_str().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0)
                        };

                        let security = parsed["scy"].as_str().unwrap_or("auto");
                        let net = parsed["net"].as_str().unwrap_or("none");
                        let tls = parsed["tls"].as_str().unwrap_or("");

                        // Map to sing-box outbound config format
                        let mut singbox_config = json!({
                            "type": "vmess",
                            "tag": name,
                            "server": server,
                            "server_port": port,
                            "uuid": uuid,
                            "security": security,
                            "alter_id": alter_id,
                        });

                        // Transport: WebSocket
                        if net == "ws" {
                            singbox_config["transport"] = json!({
                                "type": "ws",
                                "path": parsed["path"].as_str().unwrap_or("/"),
                                "headers": {
                                    "Host": parsed["host"].as_str().unwrap_or("")
                                }
                            });
                        }

                        // TLS Settings
                        if tls == "tls" {
                            singbox_config["tls"] = json!({
                                "enabled": true,
                                "server_name": parsed["sni"].as_str().unwrap_or(parsed["host"].as_str().unwrap_or("")),
                                "utls": {
                                    "enabled": true,
                                    "fingerprint": parsed["fp"].as_str().unwrap_or("chrome")
                                }
                            });
                        }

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
        } else if line.starts_with("ss://") {
            // Simplified ss:// parsing: ss://base64(method:pass)@host:port#name
            let remaining = &line[5..];
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 { 
                urlencoding::decode(parts[1]).map(|s| s.into_owned()).unwrap_or(parts[1].to_string())
            } else { 
                "Shadowsocks Node".to_string() 
            };
            
            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let addr_parts: Vec<&str> = core_parts[1].split(':').collect();
                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].parse::<u16>().unwrap_or(443);
                    
                    if let Ok(decoded_info) = general_purpose::STANDARD.decode(core_parts[0]) {
                        if let Ok(info_str) = String::from_utf8(decoded_info) {
                            let method_pass: Vec<&str> = info_str.split(':').collect();
                            if method_pass.len() == 2 {
                                let singbox_config = json!({
                                    "type": "shadowsocks",
                                    "tag": name,
                                    "server": server,
                                    "server_port": port,
                                    "method": method_pass[0],
                                    "password": method_pass[1],
                                });

                                nodes.push(json!({
                                    "id": generate_id(),
                                    "name": name,
                                    "type": "shadowsocks",
                                    "config": singbox_config
                                }));
                            }
                        }
                    }
                }
            }
        } else if line.starts_with("trojan://") {
            // trojan://pass@host:port?sni=...#name
            let remaining = &line[9..];
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 { 
                urlencoding::decode(parts[1]).map(|s| s.into_owned()).unwrap_or(parts[1].to_string())
            } else { 
                "Trojan Node".to_string() 
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let password = core_parts[0];
                let addr_query: Vec<&str> = core_parts[1].split('?').collect();
                let addr_parts: Vec<&str> = addr_query[0].split(':').collect();
                
                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].parse::<u16>().unwrap_or(443);
                    
                    let mut singbox_config = json!({
                        "type": "trojan",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "password": password,
                    });

                    // Simple query param extraction for SNI
                    if addr_query.len() > 1 {
                        if let Some(sni_index) = addr_query[1].find("sni=") {
                            let sni = &addr_query[1][sni_index+4..].split('&').next().unwrap_or("");
                            singbox_config["tls"] = json!({
                                "enabled": true,
                                "server_name": sni,
                                "utls": { "enabled": true, "fingerprint": "chrome" }
                            });
                        }
                    }

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "trojan",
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
