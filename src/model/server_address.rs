use std::net::IpAddr;
use url::Url;

/// The port Downtify listens on by default.
pub const DEFAULT_PORT: u16 = 8000;

/// Turning what the user typed into a server base URL.
pub fn normalize(input: &str) -> Option<String> {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return None;
    }
    if !text.contains("://") {
        text = format!("http://{text}");
    }
    let url = Url::parse(&text).ok()?;
    let scheme = url.scheme().to_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let host = url.host_str()?.to_string();
    if host.trim().is_empty() {
        return None;
    }
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    let host_part = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host
    };
    let path = url.path().trim_end_matches('/').to_string();
    Some(format!("{scheme}://{host_part}{port}{path}"))
}

/// Base URLs to try for `input`, best first: as typed, then — when no port
/// was typed on a plain `http` address — on Downtify's default port.
pub fn candidates(input: &str) -> Vec<String> {
    let Some(base) = normalize(input) else {
        return vec![];
    };
    let Ok(url) = Url::parse(&base) else {
        return vec![base];
    };
    let typed_scheme = input.trim().contains("://");
    if url.port().is_none() && url.scheme() == "http" {
        let path = url.path().trim_end_matches('/');
        let with_port = format!("http://{}:{}{}", url.host_str().unwrap_or(""), DEFAULT_PORT, path);
        if typed_scheme {
            vec![base, with_port]
        } else {
            vec![with_port, base]
        }
    } else {
        vec![base]
    }
}

/// Whether `base_url` sends credentials in the clear over a network other than the local one.
pub fn is_cleartext_beyond_lan(base_url: &str) -> bool {
    let Ok(url) = Url::parse(base_url) else {
        return false;
    };
    if url.scheme() != "http" {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    !is_local_host(host.trim_matches(|c| c == '[' || c == ']'))
}

const LOCAL_SUFFIXES: [&str; 5] = [".local", ".lan", ".home.arpa", ".internal", ".localdomain"];

/// Private, loopback and link-local IPs, `.local`/`.lan`/`.home.arpa` names and single-label names.
pub fn is_local_host(host: &str) -> bool {
    let lower = host.to_lowercase();
    if lower == "localhost" || LOCAL_SUFFIXES.iter().any(|s| lower.ends_with(s)) {
        return true;
    }
    if is_ip_literal(&lower) {
        let Ok(ip) = lower.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() else {
            return false;
        };
        return match ip {
            IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local() || is_cgnat(v4.octets()),
            IpAddr::V6(v6) => v6.is_loopback() || is_unique_local_v6(v6.segments()[0]),
        };
    }
    !lower.contains('.')
}

fn is_ip_literal(host: &str) -> bool {
    host.contains(':') || (host.chars().all(|c| c.is_ascii_digit() || c == '.') && host.matches('.').count() == 3)
}

fn is_unique_local_v6(first: u16) -> bool {
    (first & 0xFE00) == 0xFC00
}

/// 100.64.0.0/10, used by Tailscale and other overlay VPNs.
fn is_cgnat(bytes: [u8; 4]) -> bool {
    bytes[0] == 100 && (bytes[1] & 0xC0) == 64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_addresses() {
        assert_eq!(normalize(" 192.168.1.20:8000 "), Some("http://192.168.1.20:8000".into()));
        assert_eq!(normalize("https://music.example.com/"), Some("https://music.example.com".into()));
        assert_eq!(normalize("ftp://x"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn candidates_add_default_port() {
        assert_eq!(
            candidates("192.168.1.20"),
            vec!["http://192.168.1.20:8000".to_string(), "http://192.168.1.20".to_string()]
        );
        assert_eq!(candidates("http://host:9000"), vec!["http://host:9000".to_string()]);
    }

    #[test]
    fn local_hosts() {
        assert!(is_local_host("192.168.1.5"));
        assert!(is_local_host("localhost"));
        assert!(is_local_host("nas.local"));
        assert!(is_local_host("100.64.0.1"));
        assert!(!is_local_host("8.8.8.8"));
        assert!(!is_local_host("music.example.com"));
    }
}
