use reqwest::Url;

const USER_AGENT: &str = "myProxy/0.3";

fn parse_remote_url(url: &str) -> Result<Url, String> {
    let parsed = Url::parse(url.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        scheme => Err(format!("Unsupported URL scheme: {scheme}")),
    }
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
    let url = parse_remote_url(url)?;
    let client = reqwest::Client::builder()
        .user_agent(user_agent)
        .timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;

    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e.without_url()))?
        .error_for_status()
        .map_err(|e| format!("Server returned an error: {}", e.without_url()))?;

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
    use super::parse_remote_url;

    #[test]
    fn only_http_urls_are_accepted() {
        assert!(parse_remote_url("https://example.com/sub").is_ok());
        assert!(parse_remote_url("http://example.com/sub").is_ok());
        assert!(parse_remote_url("file:///etc/passwd").is_err());
        assert!(parse_remote_url("not a url").is_err());
    }
}
