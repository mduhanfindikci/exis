/// Validates that a URL targets strictly a local loopback host (`127.0.0.1`, `localhost`, or `[::1]`)
/// with an optional valid numeric TCP port (`1..=65535`).
///
/// Rejects URL authority spoofing (`http://127.0.0.1:80@evil.com`), backslash confusion,
/// embedded whitespace/control characters, invalid ports, and non-loopback hosts.
pub fn is_strictly_loopback_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }

    let rest = if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("http://") {
        &trimmed[7..]
    } else if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("https://") {
        &trimmed[8..]
    } else {
        return false;
    };

    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return false;
    }

    let (host, port_opt) = if let Some(after_ipv6) = authority.strip_prefix("[::1]") {
        if after_ipv6.is_empty() {
            ("[::1]", None)
        } else if let Some(port_str) = after_ipv6.strip_prefix(':') {
            ("[::1]", Some(port_str))
        } else {
            return false;
        }
    } else {
        let mut parts = authority.split(':');
        let Some(host) = parts.next() else {
            return false;
        };
        let port = parts.next();
        if parts.next().is_some() {
            return false;
        }
        (host, port)
    };

    if !(host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "[::1]") {
        return false;
    }

    if let Some(port_str) = port_opt {
        if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        matches!(port_str.parse::<u16>(), Ok(port) if port > 0)
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_valid_loopback_urls() {
        assert!(is_strictly_loopback_url("http://127.0.0.1"));
        assert!(is_strictly_loopback_url("http://127.0.0.1:11434"));
        assert!(is_strictly_loopback_url("http://127.0.0.1:11434/api/tags"));
        assert!(is_strictly_loopback_url("http://localhost:8080/v1/models"));
        assert!(is_strictly_loopback_url("HTTPS://LOCALHOST:8443/v1/models"));
        assert!(is_strictly_loopback_url("http://[::1]"));
        assert!(is_strictly_loopback_url("http://[::1]:8000/v1/models?x=1"));
    }

    #[test]
    fn rejects_ssrf_userinfo_and_authority_spoofing() {
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1:80@evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://localhost@evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://[::1]:80@evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1\\@evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1.evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url(
            "http://localhost.evil.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url("http://[::1]evil.com/v1/models"));
    }

    #[test]
    fn rejects_invalid_ports_schemes_remote_hosts_and_control_chars() {
        assert!(!is_strictly_loopback_url(""));
        assert!(!is_strictly_loopback_url("file:///etc/passwd"));
        assert!(!is_strictly_loopback_url("ftp://127.0.0.1:21"));
        assert!(!is_strictly_loopback_url(
            "https://api.openai.com/v1/models"
        ));
        assert!(!is_strictly_loopback_url("http://192.168.1.50:11434"));
        assert!(!is_strictly_loopback_url("http://0.0.0.0:11434"));
        assert!(!is_strictly_loopback_url("http://127.0.0.1:0/api/tags"));
        assert!(!is_strictly_loopback_url("http://127.0.0.1:99999/api/tags"));
        assert!(!is_strictly_loopback_url("http://127.0.0.1:abc/api/tags"));
        assert!(!is_strictly_loopback_url("http://127.0.0.1:/api/tags"));
        assert!(!is_strictly_loopback_url("http://127.0.0.1:1:2/api/tags"));
        assert!(!is_strictly_loopback_url(
            "http://127.0.0.1:11434/api\r\nHost: evil.com"
        ));
    }
}
