use base64::{engine::general_purpose, Engine as _};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const SUBSCRIPTION_USER_AGENT: &str = "ClashMetaForAndroid/2.11.0 myProxy/0.2.0";

/// R-5: Fetch subscription text from URL with timeout and size limit
pub async fn fetch_subscription(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent(SUBSCRIPTION_USER_AGENT)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;

    let response = client.get(url).send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!("Server returned error: {}", response.status()));
    }

    // R-5 + M-2: Check Content-Length before downloading (10MB limit)
    const MAX_SUB_SIZE: u64 = 10 * 1024 * 1024;
    if let Some(len) = response.content_length() {
        if len > MAX_SUB_SIZE {
            return Err(format!(
                "订阅内容过大 ({:.1}MB)，上限为10MB",
                len as f64 / 1024.0 / 1024.0
            ));
        }
    }

    // M-2: Stream download with byte limit (handles missing Content-Length)
    let mut total_bytes: u64 = 0;
    let mut body_bytes = Vec::new();
    let mut stream = response.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|e| format!("下载中断: {}", e))?;
        total_bytes += chunk.len() as u64;
        if total_bytes > MAX_SUB_SIZE {
            return Err("订阅内容超过10MB限制，已中止下载".to_string());
        }
        body_bytes.extend_from_slice(&chunk);
    }

    String::from_utf8(body_bytes).map_err(|e| format!("订阅内容不是有效的 UTF-8 文本: {}", e))
}

/// I-6: Atomic counter to ensure unique IDs within a parse run
static ID_COUNTER: AtomicU32 = AtomicU32::new(0);

fn generate_id() -> String {
    let start = SystemTime::now();
    let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap();
    let counter = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}", since_the_epoch.as_micros(), counter)
}

fn normalized_str(value: Option<&str>) -> String {
    value.unwrap_or("").trim().to_ascii_lowercase()
}

fn clash_field_is_anytls(json_clash: &Value, field: &str) -> bool {
    normalized_str(json_clash[field].as_str()) == "anytls"
}

fn infer_clash_proxy_type(json_clash: &Value) -> String {
    let raw_type = normalized_str(json_clash["type"].as_str());

    if raw_type == "trojan"
        && (clash_field_is_anytls(json_clash, "network")
            || clash_field_is_anytls(json_clash, "protocol")
            || clash_field_is_anytls(json_clash, "transport"))
    {
        return "anytls".to_string();
    }

    match raw_type.as_str() {
        "ss" => "shadowsocks".to_string(),
        "hy2" => "hysteria2".to_string(),
        "anytls" => "anytls".to_string(),
        "tuic" => "tuic".to_string(),
        t => t.to_string(),
    }
}

fn is_clash_policy_group(proxy_type: &str) -> bool {
    matches!(
        proxy_type,
        "selector" | "urltest" | "fallback" | "load-balance" | "relay" | "direct" | "reject"
    )
}

/// Parse subscription text into a list of generic node definitions
pub fn parse_subscription(content: &str) -> Vec<Value> {
    let mut nodes = Vec::new();

    log::info!(
        "Starting subscription parsing (content length: {})",
        content.len()
    );

    // Improve Base64 robustness by removing all whitespace/newlines
    let trimmed_content = content
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>();
        
    let padded_content = match trimmed_content.len() % 4 {
        2 => format!("{}==", trimmed_content),
        3 => format!("{}=", trimmed_content),
        _ => trimmed_content.clone(),
    };

    let decoded_content = if let Ok(bytes) = general_purpose::STANDARD.decode(&padded_content) {
        log::debug!("Successfully decoded subscription via Standard Base64");
        String::from_utf8(bytes).unwrap_or_else(|e| {
            log::warn!("Base64 decoded bytes are not valid UTF-8: {}", e);
            content.to_string()
        })
    } else if let Ok(bytes) = general_purpose::URL_SAFE.decode(&padded_content) {
        log::debug!("Successfully decoded subscription via URL-safe Base64");
        String::from_utf8(bytes).unwrap_or_else(|e| {
            log::warn!("Base64 decoded bytes are not valid UTF-8: {}", e);
            content.to_string()
        })
    } else {
        log::debug!("Subscription content does not appear to be Base64 encoded or decoding failed, treating as raw");
        content.to_string()
    };

    // 1. Check if it's a sing-box JSON (directly has 'outbounds')
    if content.trim().starts_with('{') {
        if let Ok(json_val) = serde_json::from_str::<Value>(content.trim()) {
            if let Some(outbounds) = json_val.get("outbounds").and_then(|o| o.as_array()) {
                log::info!(
                    "Detected sing-box JSON format with {} outbounds",
                    outbounds.len()
                );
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
                if !nodes.is_empty() {
                    return nodes;
                }
            }
        }
    }

    // 2. Iterate lines for URI schemes
    let mut line_count = 0;
    for line in decoded_content.lines() {
        line_count += 1;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if let Some(encoded_part) = line.strip_prefix("vmess://") {
            let b64_raw = encoded_part.split('#').next().unwrap_or("").trim();
            let b64_str = b64_raw
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>();

            let mut decode_res = general_purpose::STANDARD.decode(&b64_str);
            if decode_res.is_err() {
                decode_res = general_purpose::URL_SAFE.decode(&b64_str);
            }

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

                        let port = if let Some(p) = parsed["port"].as_u64() {
                            p as u16
                        } else {
                            parsed["port"]
                                .as_str()
                                .and_then(|s| s.parse::<u16>().ok())
                                .unwrap_or(443)
                        };

                        let uuid = parsed["id"].as_str().unwrap_or("");
                        let alter_id = if let Some(a) = parsed["aid"].as_u64() {
                            a as u16
                        } else {
                            parsed["aid"]
                                .as_str()
                                .and_then(|s| s.parse::<u16>().ok())
                                .unwrap_or(0)
                        };

                        let security = parsed["scy"].as_str().unwrap_or("auto");
                        let net = parsed["net"].as_str().unwrap_or("none");
                        let tls = parsed["tls"].as_str().unwrap_or("");

                        let mut singbox_config = json!({
                            "type": "vmess",
                            "tag": name,
                            "server": server,
                            "server_port": port,
                            "uuid": uuid,
                            "security": security,
                            "alter_id": alter_id,
                        });

                        if net == "ws" {
                            singbox_config["transport"] = json!({
                                "type": "ws",
                                "path": parsed["path"].as_str().unwrap_or("/"),
                                "headers": {
                                    "Host": parsed["host"].as_str().unwrap_or("")
                                }
                            });
                        }

                        if tls == "tls" {
                            let mut tls_config = json!({
                                "enabled": true,
                                "server_name": parsed["sni"].as_str().unwrap_or(parsed["host"].as_str().unwrap_or("")),
                                "utls": {
                                    "enabled": true,
                                    "fingerprint": parsed["fp"].as_str().unwrap_or("chrome")
                                }
                            });

                            let insecure = if let Some(i) = parsed["insecure"].as_str() {
                                i == "1" || i == "true"
                            } else if let Some(i) = parsed["insecure"].as_i64() {
                                i == 1
                            } else {
                                parsed["insecure"].as_bool().unwrap_or(false)
                            };

                            if insecure {
                                tls_config["insecure"] = json!(true);
                            }

                            singbox_config["tls"] = tls_config;
                        }

                        nodes.push(json!({
                            "id": generate_id(),
                            "name": name,
                            "type": "vmess",
                            "config": singbox_config
                        }));
                    } else {
                        log::warn!(
                            "Line {}: Failed to parse vmess JSON: {}",
                            line_count,
                            vmess_json
                        );
                    }
                } else {
                    log::warn!(
                        "Line {}: Base64 decoded vmess data is not UTF-8",
                        line_count
                    );
                }
            } else {
                log::warn!("Line {}: Failed to decode Base64 for vmess URI", line_count);
            }
        } else if let Some(remaining) = line.strip_prefix("vless://") {
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
            } else {
                "Vless Node".to_string()
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let uuid = core_parts[0];
                let addr_query: Vec<&str> = core_parts[1].split('?').collect();
                let addr_parts: Vec<&str> = addr_query[0].split(':').collect();

                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

                    let mut singbox_config = json!({
                        "type": "vless",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "uuid": uuid,
                    });

                    if addr_query.len() > 1 {
                        let query = addr_query[1];
                        let params: Vec<&str> = query.split('&').collect();

                        let mut tls_enabled = false;
                        let mut tls_config = json!({ "enabled": true });

                        for param in params {
                            let kv: Vec<&str> = param.split('=').collect();
                            if kv.len() == 2 {
                                match kv[0] {
                                    "security" => {
                                        if kv[1] == "tls" || kv[1] == "reality" {
                                            tls_enabled = true;
                                            if kv[1] == "reality" {
                                                tls_config["reality"] = json!({ "enabled": true });
                                            }
                                        }
                                    }
                                    "sni" => {
                                        tls_config["server_name"] = json!(kv[1]);
                                    }
                                    "fp" => {
                                        tls_config["utls"] = json!({
                                            "enabled": true,
                                            "fingerprint": kv[1]
                                        });
                                    }
                                    "pbk" => {
                                        if let Some(r) = tls_config.get_mut("reality") {
                                            r["public_key"] = json!(kv[1]);
                                        }
                                    }
                                    "sid" => {
                                        if let Some(r) = tls_config.get_mut("reality") {
                                            r["short_id"] = json!(kv[1]);
                                        }
                                    }
                                    "flow" => {
                                        singbox_config["flow"] = json!(kv[1]);
                                    }
                                    "type" => {
                                        if kv[1] == "ws" || kv[1] == "grpc" {
                                            singbox_config["transport"] = json!({ "type": kv[1] });
                                        }
                                    }
                                    "path" => {
                                        if let Some(t) = singbox_config.get_mut("transport") {
                                            t["path"] = json!(kv[1]);
                                        }
                                    }
                                    "serviceName" => {
                                        if let Some(t) = singbox_config.get_mut("transport") {
                                            t["service_name"] = json!(kv[1]);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        if tls_enabled {
                            singbox_config["tls"] = tls_config;
                        }
                    }

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "vless",
                        "config": singbox_config
                    }));
                } else {
                    log::warn!(
                        "Line {}: Invalid vless address: {}",
                        line_count,
                        addr_query[0]
                    );
                }
            } else {
                log::warn!(
                    "Line {}: Invalid vless URI format (missing @): {}",
                    line_count,
                    line
                );
            }
        } else if let Some(remaining) = line.strip_prefix("ss://") {
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
            } else {
                "Shadowsocks Node".to_string()
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let addr_parts: Vec<&str> = core_parts[1].split(':').collect();
                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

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
                            } else {
                                log::warn!("Line {}: Shadowsocks info format invalid (expecting method:pass): {}", line_count, info_str);
                            }
                        }
                    } else {
                        log::warn!(
                            "Line {}: Failed to decode shadowsocks info Base64",
                            line_count
                        );
                    }
                }
            }
        } else if let Some(remaining) = line.strip_prefix("trojan://") {
            // M-3: Trojan-only parser (trojan:// = 9 chars)
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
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
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

                    let mut singbox_config = json!({
                        "type": "trojan",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "password": password,
                    });

                    // Trojan always uses TLS
                    let mut tls_config = json!({ "enabled": true });
                    if addr_query.len() > 1 {
                        for param in addr_query[1].split('&') {
                            let kv: Vec<&str> = param.split('=').collect();
                            if kv.len() == 2 {
                                match kv[0] {
                                    "sni" => {
                                        tls_config["server_name"] = json!(kv[1]);
                                    }
                                    "insecure" => {
                                        if kv[1] == "1" {
                                            tls_config["insecure"] = json!(true);
                                        }
                                    }
                                    "fp" => {
                                        tls_config["utls"] = json!({
                                            "enabled": true,
                                            "fingerprint": kv[1]
                                        });
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    singbox_config["tls"] = tls_config;

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "trojan",
                        "config": singbox_config
                    }));
                }
            }
        } else if let Some(remaining) = line.strip_prefix("anytls://") {
            // M-3: AnyTLS independent parser — type="anytls" (since sing-box 1.12.0)
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
            } else {
                "AnyTLS Node".to_string()
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let password = core_parts[0];
                let addr_query: Vec<&str> = core_parts[1].split('?').collect();
                let addr_parts: Vec<&str> = addr_query[0].split(':').collect();

                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

                    let mut singbox_config = json!({
                        "type": "anytls",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "password": password,
                    });

                    // AnyTLS always requires TLS
                    let mut tls_config = json!({ "enabled": true });
                    if addr_query.len() > 1 {
                        for param in addr_query[1].split('&') {
                            let kv: Vec<&str> = param.split('=').collect();
                            if kv.len() == 2 {
                                match kv[0] {
                                    "sni" => {
                                        tls_config["server_name"] = json!(kv[1]);
                                    }
                                    "insecure" => {
                                        if kv[1] == "1" {
                                            tls_config["insecure"] = json!(true);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    singbox_config["tls"] = tls_config;

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "anytls",
                        "config": singbox_config
                    }));
                }
            }
        } else if line.starts_with("hysteria2://") || line.starts_with("hy2://") {
            let remaining = if let Some(stripped) = line.strip_prefix("hysteria2://") {
                stripped
            } else {
                line.strip_prefix("hy2://").unwrap_or_default()
            };
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
            } else {
                "Hysteria2 Node".to_string()
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                let password = core_parts[0];
                let addr_query: Vec<&str> = core_parts[1].split('?').collect();
                let addr_parts: Vec<&str> = addr_query[0].split(':').collect();

                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

                    let mut singbox_config = json!({
                        "type": "hysteria2",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "password": password,
                    });

                    if addr_query.len() > 1 {
                        let mut tls_config = json!({ "enabled": true });
                        for param in addr_query[1].split('&') {
                            let kv: Vec<&str> = param.split('=').collect();
                            if kv.len() == 2 {
                                match kv[0] {
                                    "sni" => {
                                        tls_config["server_name"] = json!(kv[1]);
                                    }
                                    "insecure" => {
                                        if kv[1] == "1" {
                                            tls_config["insecure"] = json!(true);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        singbox_config["tls"] = tls_config;
                    }

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "hysteria2",
                        "config": singbox_config
                    }));
                }
            }
        } else if let Some(remaining) = line.strip_prefix("tuic://") {
            // M-3: TUIC parser — tuic://uuid:password@server:port?params#name
            let parts: Vec<&str> = remaining.split('#').collect();
            let name = if parts.len() > 1 {
                urlencoding::decode(parts[1])
                    .map(|s| s.into_owned())
                    .unwrap_or(parts[1].to_string())
            } else {
                "TUIC Node".to_string()
            };

            let core_parts: Vec<&str> = parts[0].split('@').collect();
            if core_parts.len() == 2 {
                // uuid:password
                let cred_parts: Vec<&str> = core_parts[0].splitn(2, ':').collect();
                let uuid = cred_parts[0];
                let password = if cred_parts.len() > 1 {
                    cred_parts[1]
                } else {
                    ""
                };

                let addr_query: Vec<&str> = core_parts[1].split('?').collect();
                let addr_parts: Vec<&str> = addr_query[0].split(':').collect();

                if addr_parts.len() == 2 {
                    let server = addr_parts[0];
                    let port = addr_parts[1].trim_end_matches('/').parse::<u16>().unwrap_or(443);

                    let mut singbox_config = json!({
                        "type": "tuic",
                        "tag": name,
                        "server": server,
                        "server_port": port,
                        "uuid": uuid,
                        "password": password,
                    });

                    // TUIC always requires TLS
                    let mut tls_config = json!({ "enabled": true });
                    let mut congestion = "cubic";
                    let mut udp_relay = "native";

                    if addr_query.len() > 1 {
                        for param in addr_query[1].split('&') {
                            let kv: Vec<&str> = param.split('=').collect();
                            if kv.len() == 2 {
                                match kv[0] {
                                    "sni" => {
                                        tls_config["server_name"] = json!(kv[1]);
                                    }
                                    "insecure" => {
                                        if kv[1] == "1" {
                                            tls_config["insecure"] = json!(true);
                                        }
                                    }
                                    "alpn" => {
                                        let alpns: Vec<&str> = kv[1].split(',').collect();
                                        tls_config["alpn"] = json!(alpns);
                                    }
                                    "congestion_control" => {
                                        congestion = kv[1];
                                    }
                                    "udp_relay_mode" => {
                                        udp_relay = kv[1];
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    singbox_config["tls"] = tls_config;
                    singbox_config["congestion_control"] = json!(congestion);
                    singbox_config["udp_relay_mode"] = json!(udp_relay);

                    nodes.push(json!({
                        "id": generate_id(),
                        "name": name,
                        "type": "tuic",
                        "config": singbox_config
                    }));
                }
            }
        }
    }

    // Check if it's Clash YAML
    if nodes.is_empty() {
        log::debug!("Nodes list empty, checking if content is Clash YAML");
        if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(&decoded_content) {
            if let Some(proxies) = yaml.get("proxies").and_then(|p| p.as_sequence()) {
                log::info!("Detected Clash YAML format with {} proxies", proxies.len());
                for proxy in proxies {
                    if let Ok(json_clash) = serde_json::to_value(proxy) {
                        let name = json_clash["name"]
                            .as_str()
                            .unwrap_or("Clash Node")
                            .to_string();
                        let singbox_type = infer_clash_proxy_type(&json_clash);
                        if is_clash_policy_group(&singbox_type) {
                            continue;
                        }

                        // DEEP CONVERSION: Clash -> SingBox
                        let mut sb_config = json!({
                            "type": singbox_type,
                            "tag": name,
                            "server": json_clash["server"].as_str().unwrap_or("127.0.0.1"),
                            "server_port": json_clash["port"].as_u64().unwrap_or(443)
                        });

                        // Standard fields
                        if let Some(pw) = json_clash["password"].as_str() {
                            sb_config["password"] = json!(pw);
                        }
                        if let Some(uuid) = json_clash["uuid"].as_str() {
                            sb_config["uuid"] = json!(uuid);
                        }
                        if let Some(alter_id) = json_clash["alterId"].as_u64() {
                            sb_config["alter_id"] = json!(alter_id);
                        }
                        if let Some(cipher) = json_clash["cipher"].as_str() {
                            sb_config["method"] = json!(cipher);
                        }
                        if let Some(flow) = json_clash["flow"].as_str() {
                            sb_config["flow"] = json!(flow);
                        }
                        // TUIC-specific fields
                        if let Some(cc) = json_clash["congestion-controller"].as_str() {
                            sb_config["congestion_control"] = json!(cc);
                        }
                        if let Some(ur) = json_clash["udp-relay-mode"].as_str() {
                            sb_config["udp_relay_mode"] = json!(ur);
                        }

                        // TLS Nesting
                        let tls_enabled = json_clash["tls"].as_bool().unwrap_or(false)
                            || sb_config["type"] == "anytls"
                            || sb_config["type"] == "trojan"
                            || sb_config["type"] == "tuic";
                        if tls_enabled {
                            let mut tls_obj = json!({ "enabled": true });
                            if let Some(sni) = json_clash["sni"].as_str() {
                                tls_obj["server_name"] = json!(sni);
                            }
                            if let Some(insecure) = json_clash["skip-cert-verify"].as_bool() {
                                tls_obj["insecure"] = json!(insecure);
                            }
                            if let Some(alpn) = json_clash["alpn"].as_array() {
                                tls_obj["alpn"] = json!(alpn);
                            }

                            // uTLS / Fingerprint
                            if let Some(fp) = json_clash["client-fingerprint"].as_str() {
                                tls_obj["utls"] = json!({
                                    "enabled": true,
                                    "fingerprint": fp
                                });
                            }
                            sb_config["tls"] = tls_obj;
                        }

                        // Transport Nesting (WS)
                        let network = normalized_str(json_clash["network"].as_str());
                        if network == "ws" {
                            let mut ws_obj = json!({ "type": "ws" });
                            if let Some(opts) = json_clash.get("ws-opts") {
                                if let Some(path) = opts["path"].as_str() {
                                    ws_obj["path"] = json!(path);
                                }
                                if let Some(headers) = opts["headers"].as_object() {
                                    ws_obj["headers"] = json!(headers);
                                }
                            }
                            sb_config["transport"] = ws_obj;
                        }

                        nodes.push(json!({
                            "id": generate_id(),
                            "name": name,
                            "type": sb_config["type"].as_str().unwrap_or("unknown"),
                            "config": sb_config
                        }));
                    }
                }
            }
        }
    }

    log::info!("Parsed {} nodes from subscription", nodes.len());
    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscription_fetch_prefers_clash_meta_format() {
        assert!(SUBSCRIPTION_USER_AGENT.contains("ClashMeta"));
        assert!(!SUBSCRIPTION_USER_AGENT.contains("clash"));
    }

    #[test]
    fn clash_trojan_compat_anytls_marker_imports_as_anytls() {
        let nodes = parse_subscription(
            r#"
proxies:
  - name: jp02
    type: trojan
    server: jp02.shcdn.xyz
    port: 21103
    password: secret
    network: anytls
    tls: true
    alpn:
      - h2
      - http/1.1
"#,
        );

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["server"], "jp02.shcdn.xyz");
        assert_eq!(nodes[0]["config"]["server_port"], 21103);
        assert_eq!(nodes[0]["config"]["tls"]["enabled"], true);
    }

    #[test]
    fn clash_yaml_native_anytls_imports_as_anytls() {
        let nodes = parse_subscription(
            r#"
proxies:
  - name: jp02
    type: anytls
    server: jp02.shcdn.xyz
    port: 21103
    password: secret
    tls: true
    alpn:
      - h2
      - http/1.1
"#,
        );

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["tls"]["alpn"][0], "h2");
    }

    #[test]
    fn clash_yaml_policy_groups_are_not_imported_as_nodes() {
        let nodes = parse_subscription(
            r#"
proxies:
  - name: real
    type: vmess
    server: example.com
    port: 443
    uuid: 00000000-0000-0000-0000-000000000000
    cipher: auto
  - name: 节点选择
    type: selector
    proxies:
      - real
  - name: 自动选择
    type: urltest
    proxies:
      - real
  - name: direct
    type: direct
"#,
        );

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0]["name"], "real");
        assert_eq!(nodes[0]["type"], "vmess");
    }

    #[test]
    fn sing_box_json_anytls_outbound_is_preserved() {
        let nodes = parse_subscription(
            r#"
{
  "outbounds": [
    {
      "type": "anytls",
      "tag": "jp02",
      "server": "jp02.shcdn.xyz",
      "server_port": 21103,
      "password": "secret",
      "tls": {
        "enabled": true,
        "alpn": ["h2", "http/1.1"]
      }
    }
  ]
}
"#,
        );

        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["type"], "anytls");
        assert_eq!(nodes[0]["config"]["tls"]["alpn"][0], "h2");
    }
}
