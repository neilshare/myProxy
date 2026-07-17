use reqwest::Url;
use std::net::{IpAddr, SocketAddr};

const USER_AGENT: &str = "myProxy/1.0";

fn parse_remote_url(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        scheme => Err(format!("Unsupported URL scheme: {scheme}")),
    }
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
                || ip.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..=127).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 192 && b == 0 && c == 2)
                || (a == 198 && (b == 18 || b == 19))
                || (a == 198 && b == 51 && c == 100)
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            let segments = ip.segments();
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00
                || (segments[0] & 0xffc0) == 0xfe80
                || (segments[0] == 0x2001 && segments[1] == 0x0db8))
        }
    }
}

async fn validated_addresses(url: &Url) -> Result<(String, Vec<SocketAddr>), String> {
    let host = url
        .host_str()
        .ok_or_else(|| "Remote URL must include a host".to_string())?
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "Remote URL has no usable port".to_string())?;
    let addresses: Vec<_> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "Remote host could not be resolved".to_string())?
        .collect();
    if addresses.is_empty() || addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err("Remote URL resolves to a non-public network address".to_string());
    }
    Ok((host, addresses))
}

/// Download a remote resource while enforcing the limit for fixed-length and
/// chunked responses. Checking Content-Length alone is not sufficient.
pub async fn fetch_limited(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    fetch_limited_with_user_agent(url, max_bytes, USER_AGENT).await
}

async fn fetch_limited_with_user_agent(
    url: &str,
    max_bytes: usize,
    user_agent: &str,
) -> Result<Vec<u8>, String> {
    let mut current_url = parse_remote_url(url)?;
    let mut redirect_count = 0;
    let mut response = loop {
        let (host, addresses) = validated_addresses(&current_url).await?;
        let client = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            // Pin the validated addresses to close the DNS rebinding window.
            .resolve_to_addrs(&host, &addresses)
            .build()
            .map_err(|e| e.to_string())?;
        let candidate = client
            .get(current_url.clone())
            .send()
            .await
            .map_err(|e| format!("Network error: {}", e.without_url()))?;
        if candidate.status().is_redirection() {
            if redirect_count >= 5 {
                return Err("Remote server exceeded the redirect limit".to_string());
            }
            let location = candidate
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "Remote redirect did not include a valid Location".to_string())?;
            current_url = parse_remote_url(
                current_url
                    .join(location)
                    .map_err(|_| "Remote redirect URL is invalid".to_string())?
                    .as_str(),
            )?;
            redirect_count += 1;
            continue;
        }
        break candidate
            .error_for_status()
            .map_err(|e| format!("Server returned an error: {}", e.without_url()))?;
    };

    if response
        .content_length()
        .is_some_and(|size| size > max_bytes as u64)
    {
        return Err(format!("Remote content exceeds the {max_bytes} byte limit"));
    }

    let mut body =
        Vec::with_capacity(response.content_length().unwrap_or(0).min(max_bytes as u64) as usize);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Failed to read response: {e}"))?
    {
        if body.len().saturating_add(chunk.len()) > max_bytes {
            return Err(format!("Remote content exceeds the {max_bytes} byte limit"));
        }
        body.extend_from_slice(&chunk);
    }

    Ok(body)
}

pub async fn fetch_limited_text(url: &str, max_bytes: usize) -> Result<String, String> {
    String::from_utf8(fetch_limited(url, max_bytes).await?)
        .map_err(|_| "Remote content is not valid UTF-8".to_string())
}

pub async fn fetch_limited_text_with_user_agent(
    url: &str,
    max_bytes: usize,
    user_agent: &str,
) -> Result<String, String> {
    String::from_utf8(fetch_limited_with_user_agent(url, max_bytes, user_agent).await?)
        .map_err(|_| "Remote content is not valid UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use super::{is_public_ip, parse_remote_url};
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn only_http_urls_are_accepted() {
        assert!(parse_remote_url("https://example.com/sub").is_ok());
        assert!(parse_remote_url("http://example.com/sub").is_ok());
        assert!(parse_remote_url("file:///etc/passwd").is_err());
        assert!(parse_remote_url("not a url").is_err());
    }

    #[test]
    fn private_and_metadata_addresses_are_rejected() {
        for ip in [
            Ipv4Addr::LOCALHOST,
            Ipv4Addr::new(10, 0, 0, 1),
            Ipv4Addr::new(169, 254, 169, 254),
            Ipv4Addr::new(100, 64, 0, 1),
            Ipv4Addr::new(192, 0, 2, 1),
        ] {
            assert!(!is_public_ip(IpAddr::V4(ip)), "{ip} must be blocked");
        }
        assert!(!is_public_ip(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(is_public_ip(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    }
}
