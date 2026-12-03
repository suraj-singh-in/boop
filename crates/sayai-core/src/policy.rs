//! Endpoint classification for the privacy policy (PRIV-07).
//!
//! Only literal loopback hosts are local; everything else fails closed to cloud.

use std::net::Ipv6Addr;

use crate::domain::ProcessingLocation;

/// Classify an endpoint URL as local (loopback literal) or cloud.
pub fn classify_endpoint(url: &str) -> ProcessingLocation {
    match host_of(url) {
        Some(host) if is_loopback_host(&host) => ProcessingLocation::Local,
        _ => ProcessingLocation::Cloud,
    }
}

fn host_of(url: &str) -> Option<String> {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))?;
    // WHATWG URL parsing (used by our HTTP client) treats '\' like '/' for http(s),
    // so it also ends the authority: "evil.com\@localhost" connects to evil.com.
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let hostport = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    let host = if let Some(stripped) = hostport.strip_prefix('[') {
        let close = stripped.find(']')?;
        let after = &stripped[close + 1..];
        if !after.is_empty() && !is_port(after.strip_prefix(':')?) {
            return None;
        }
        stripped[..close].to_string()
    } else {
        match hostport.split_once(':') {
            Some((h, port)) if is_port(port) => h.to_string(),
            Some(_) => return None,
            None => hostport.to_string(),
        }
    };
    let host = host.strip_suffix('.').unwrap_or(&host).to_string();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

fn is_port(s: &str) -> bool {
    s.is_empty() || (s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()))
}

fn is_loopback_host(host: &str) -> bool {
    if host == "localhost" {
        return true;
    }
    if let Some(first) = ipv4_first_octet(host) {
        return first == 127;
    }
    if host.contains(':') {
        return host.parse::<Ipv6Addr>().is_ok_and(|a| a.is_loopback());
    }
    false
}

/// Returns the first octet if `host` is exactly four decimal octets 0-255.
fn ipv4_first_octet(host: &str) -> Option<u8> {
    let mut first = None;
    let mut count = 0;
    for part in host.split('.') {
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: u8 = part.parse().ok()?;
        if count == 0 {
            first = Some(n);
        }
        count += 1;
    }
    if count == 4 {
        first
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(u: &str) -> bool {
        classify_endpoint(u) == ProcessingLocation::Local
    }

    #[test]
    fn loopback_hosts_are_local() {
        assert!(local("http://localhost:11434"));
        assert!(local("HTTP://LOCALHOST/v1"));
        assert!(local("http://localhost./x"));
        assert!(local("http://127.0.0.1:11434/api"));
        assert!(local("https://127.1.2.3/"));
        assert!(local("http://[::1]:8080/x"));
        assert!(local("http://[::1]"));
        assert!(local("http://[0:0:0:0:0:0:0:1]:80"));
        assert!(local("http://user:pw@127.0.0.1:1/"));
    }

    #[test]
    fn localhost_lookalikes_are_cloud() {
        assert!(!local("http://localhost.example.com"));
        assert!(!local("http://localhost.evil.com:80"));
        assert!(!local("http://127.0.0.1.nip.io"));
        assert!(!local("http://evil.com#@localhost"));
        assert!(!local(r"http://evil.com\@localhost"));
        assert!(!local(r"http://evil.com\@127.0.0.1:11434"));
        assert!(!local("http://evil.com?@localhost"));
        assert!(!local("http://evil.com/@127.0.0.1"));
        assert!(!local("http://user@127.0.0.1@evil.com"));
        assert!(!local("http://localhost@evil.com"));
    }

    #[test]
    fn lan_and_public_are_cloud() {
        assert!(!local("http://192.168.1.10:11434"));
        assert!(!local("http://10.0.0.5"));
        assert!(!local("http://172.16.0.1"));
        assert!(!local("https://api.openai.com/v1"));
        assert!(!local("http://0.0.0.0"));
    }

    #[test]
    fn odd_forms_and_malformed_are_cloud() {
        assert!(!local("http://[::ffff:127.0.0.1]"));
        assert!(!local("http://2130706433"));
        assert!(!local("http://0x7f.0.0.1"));
        assert!(!local("http://127.0.0.1.5"));
        assert!(!local("http://127.0.1"));
        assert!(!local("http://127.0.0.256"));
        assert!(!local("ftp://localhost"));
        assert!(!local("localhost:11434"));
        assert!(!local("//localhost"));
        assert!(!local(""));
        assert!(!local("http://"));
        assert!(!local("http://localhost:abc"));
        assert!(!local("http://[::1"));
        assert!(!local("http://[::1]x"));
    }
}
