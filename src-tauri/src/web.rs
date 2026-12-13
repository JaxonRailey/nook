//! Web access for the model's tools: a search (DuckDuckGo, no key) and a page reader.
//! Only what the model asks for leaves the PC, and only when the user enabled web search.

use serde::Serialize;
use std::net::IpAddr;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

#[derive(Serialize)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// Local and private addresses are never fetched: a page must not be a way into this PC or its network.
fn blocked(url: &reqwest::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return true;
    }
    let Some(host) = url.host_str() else { return true };
    let host = host.trim_matches(|c| c == '[' || c == ']').to_ascii_lowercase();
    if let Ok(ip) = host.parse::<IpAddr>() {
        return private(ip);
    }
    host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || host.ends_with(".internal")
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (o[1] & 0xc0) == 64) // carrier-grade NAT, 100.64.0.0/10
                || (o[0] == 198 && (o[1] & 0xfe) == 18) // benchmarking, 198.18.0.0/15
                || o[0] >= 240 // reserved
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            // An IPv4 address wrapped in IPv6 (::ffff:a.b.c.d, or the NAT64 prefix) is judged as the IPv4 one.
            if let Some(v4) = v.to_ipv4_mapped() {
                return private(IpAddr::V4(v4));
            }
            if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                let [a, b] = s[6].to_be_bytes();
                let [c, d] = s[7].to_be_bytes();
                return private(IpAddr::V4(std::net::Ipv4Addr::new(a, b, c, d)));
            }
            v.is_loopback() || v.is_unspecified() || v.is_multicast() || (s[0] & 0xfe00) == 0xfc00 || (s[0] & 0xffc0) == 0xfe80
        }
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(UA)
        .gzip(false)
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() >= 5 || blocked(a.url()) {
                a.stop()
            } else {
                a.follow()
            }
        }))
        .build()
        .map_err(|e| e.to_string())
}

pub async fn search(query: &str) -> Result<Vec<Hit>, String> {
    let res = client()?
        .get("https://html.duckduckgo.com/html/")
        .query(&[("q", query)])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }
    let html = res.text().await.map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    for block in html.split("class=\"result__a\"").skip(1) {
        let Some(href) = attr(block, "href=\"") else { continue };
        let url = real_url(&href);
        if url.is_empty() {
            continue;
        }
        let title = text(inner(block, '>', "</a>"));
        let snippet = block
            .split_once("result__snippet")
            .map(|(_, s)| text(inner(s, '>', "</a>")))
            .unwrap_or_default();
        hits.push(Hit { title, url, snippet });
        if hits.len() >= 8 {
            break;
        }
    }
    Ok(hits)
}

/// Looks the host up and connects to the address that was checked, so a name cannot answer with a public
/// address for the check and a private one for the connection. Redirects are followed here, one by one,
/// each hop going through the same checks.
async fn get_checked(start: reqwest::Url) -> Result<reqwest::Response, String> {
    let mut url = start;
    for _ in 0..=5 {
        if blocked(&url) {
            return Err("address not allowed".into());
        }
        let host = url.host_str().ok_or("address not allowed")?.trim_matches(|c| c == '[' || c == ']').to_string();
        let port = url.port_or_known_default().ok_or("address not allowed")?;
        let mut builder = reqwest::Client::builder()
            .user_agent(UA)
            .gzip(false)
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none());
        if host.parse::<IpAddr>().is_err() {
            let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), port)).await.map_err(|e| e.to_string())?.collect();
            if addrs.is_empty() || addrs.iter().any(|a| private(a.ip())) {
                return Err("address not allowed".into());
            }
            builder = builder.resolve_to_addrs(&host, &addrs);
        }
        let res = builder.build().map_err(|e| e.to_string())?.get(url.clone()).send().await.map_err(|e| e.to_string())?;
        if res.status().is_redirection() {
            let next = res
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|l| l.to_str().ok())
                .and_then(|l| url.join(l).ok())
                .ok_or("bad redirect")?;
            url = next;
            continue;
        }
        return Ok(res);
    }
    Err("too many redirects".into())
}

pub async fn fetch(url: &str) -> Result<String, String> {
    let url = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    let res = get_checked(url).await?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }
    let body = res.bytes().await.map_err(|e| e.to_string())?;
    let html = String::from_utf8_lossy(&body[..body.len().min(2_000_000)]).into_owned();
    let mut out = text(&strip_blocks(&html));
    out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if out.len() > 12_000 {
        let mut end = 12_000;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out.push('…');
    }
    Ok(out)
}

fn attr(s: &str, key: &str) -> Option<String> {
    let start = s.find(key)? + key.len();
    let end = s[start..].find('"')?;
    Some(s[start..start + end].to_string())
}

/// Text between the first `open` character and the closing marker.
fn inner<'a>(s: &'a str, open: char, close: &str) -> &'a str {
    let Some(a) = s.find(open) else { return "" };
    let rest = &s[a + 1..];
    &rest[..rest.find(close).unwrap_or(rest.len())]
}

/// DuckDuckGo wraps the target in a redirect: `//duckduckgo.com/l/?uddg=<encoded url>&...`.
fn real_url(href: &str) -> String {
    let href = decode_entities(href);
    if let Some((_, rest)) = href.split_once("uddg=") {
        return percent_decode(rest.split('&').next().unwrap_or(""));
    }
    if href.starts_with("http") {
        href
    } else {
        String::new()
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// Removes tags and decodes entities.
fn text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out).trim().to_string()
}

/// Drops <script>, <style> and similar blocks before the tags are stripped.
fn strip_blocks(html: &str) -> String {
    let mut s = html.to_string();
    for tag in ["script", "style", "noscript", "svg", "head"] {
        let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
        loop {
            let lower = s.to_ascii_lowercase();
            let Some(a) = lower.find(&open) else { break };
            let end = lower[a..].find(&close).map(|e| a + e + close.len()).unwrap_or(s.len());
            s.replace_range(a..end, " ");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_redirect() {
        assert_eq!(
            real_url("//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1&amp;rut=x"),
            "https://example.com/a?b=1"
        );
    }

    #[test]
    fn blocks_local() {
        for u in ["http://localhost:8080", "http://127.0.0.1", "http://192.168.1.1", "file:///c:/x", "http://[::1]/"] {
            assert!(blocked(&reqwest::Url::parse(u).unwrap()), "{u}");
        }
        assert!(!blocked(&reqwest::Url::parse("https://example.com").unwrap()));
    }

    #[test]
    fn blocks_wrapped_and_shared_addresses() {
        for u in [
            "http://[::ffff:127.0.0.1]/",
            "http://[::ffff:7f00:1]/",
            "http://[::ffff:192.168.1.1]/",
            "http://[64:ff9b::7f00:1]/",
            "http://100.64.0.1/",
            "http://0.1.2.3/",
            "http://2130706433/",
            "http://0x7f.1/",
            "http://[ff02::1]/",
        ] {
            assert!(blocked(&reqwest::Url::parse(u).unwrap()), "{u}");
        }
        assert!(!blocked(&reqwest::Url::parse("http://[2606:4700::1111]/").unwrap()));
    }

    /// A name that resolves to this PC is refused, a redirect to it too.
    #[tokio::test]
    #[ignore = "network"]
    async fn live_refuses_names_that_resolve_locally() {
        // localtest.me (and *.localtest.me) resolve to 127.0.0.1
        assert_eq!(fetch("http://anything.localtest.me:8080/").await.unwrap_err(), "address not allowed");
        assert!(fetch("https://example.com").await.is_ok());
    }
}
