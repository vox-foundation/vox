//! Tiny blocking HTTP/1.0 client for operator-run local servers (embedding / llama.cpp) on
//! `http://host:port/...`. The Tier-1 encoder trait is synchronous, so this avoids an async hop.
// ponytail: plain http only, no TLS/redirects; these are localhost model servers.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(3);
/// Hard cap on a response body: a local model server never needs more, a hostile one must not exhaust memory.
const MAX_RESPONSE_BYTES: u64 = 8 * 1024 * 1024;

fn has_ctl_or_space(s: &str) -> bool {
    s.bytes().any(|b| b <= 0x20 || b == 0x7f)
}

/// True when `url` is `http://` and its host is loopback (`localhost`, 127.0.0.0/8, `::1`).
pub fn is_loopback_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    if has_ctl_or_space(rest) {
        return false;
    }
    let hostport = rest.split('/').next().unwrap_or("");
    if hostport.contains('@') {
        return false;
    }
    let host = match hostport.strip_prefix('[') {
        Some(h) => h.split(']').next().unwrap_or(""),
        None => hostport.rsplit_once(':').map_or(hostport, |(h, _)| h),
    };
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Send `method path` with optional JSON body; returns the response body on a 2xx status.
pub fn request(method: &str, url: &str, body: Option<&serde_json::Value>) -> Option<String> {
    // Reject CR/LF/space/control bytes so a hostile URL or method cannot inject headers or requests.
    if has_ctl_or_space(url) || has_ctl_or_space(method) {
        return None;
    }
    let rest = url.strip_prefix("http://")?;
    let (hostport, path) = rest
        .split_once('/')
        .map_or((rest, "/".to_string()), |(h, p)| (h, format!("/{p}")));
    let addr = hostport.to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, TIMEOUT).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    let payload = body.map(|b| b.to_string()).unwrap_or_default();
    // One write so a server that reads the request once never sees a half-sent request.
    let req = format!(
        "{method} {path} HTTP/1.0\r\nHost: {hostport}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{payload}",
        payload.len()
    );
    s.write_all(req.as_bytes()).ok()?;
    let mut buf = Vec::new();
    (&mut s)
        .take(MAX_RESPONSE_BYTES)
        .read_to_end(&mut buf)
        .ok()?;
    let text = String::from_utf8_lossy(&buf);
    let (head, body) = text.split_once("\r\n\r\n")?;
    let status: u16 = head.split_whitespace().nth(1)?.parse().ok()?;
    (200..300).contains(&status).then(|| body.to_string())
}

/// POST JSON, parse JSON response.
pub fn post_json(url: &str, body: &serde_json::Value) -> Option<serde_json::Value> {
    serde_json::from_str(&request("POST", url, Some(body))?).ok()
}

/// Test helper: serve `n` canned responses on an ephemeral port; returns the base URL.
#[cfg(any(test, feature = "test-support"))]
pub fn mock_server(responses: Vec<String>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for body in responses {
            let Ok((mut c, _)) = l.accept() else { return };
            // Read the whole request (headers + Content-Length body) before answering, so
            // closing never resets the client mid-write.
            let mut req = Vec::new();
            let mut b = [0u8; 8192];
            while let Ok(n) = c.read(&mut b) {
                req.extend_from_slice(&b[..n]);
                let t = String::from_utf8_lossy(&req).to_string();
                let Some((h, body)) = t.split_once("\r\n\r\n") else {
                    if n == 0 { break } else { continue }
                };
                let want = h
                    .to_lowercase()
                    .split("content-length:")
                    .nth(1)
                    .and_then(|v| v.split_whitespace().next()?.parse::<usize>().ok())
                    .unwrap_or(0);
                if n == 0 || body.len() >= want {
                    break;
                }
            }
            let _ = write!(
                c,
                "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_check_and_header_injection_are_refused() {
        assert!(is_loopback_url("http://127.0.0.1:8080/v1"));
        assert!(is_loopback_url("http://localhost:1/x"));
        assert!(is_loopback_url("http://[::1]:80"));
        assert!(!is_loopback_url("http://example.com/x"));
        assert!(!is_loopback_url("https://127.0.0.1/x"));
        assert!(!is_loopback_url("http://127.0.0.1@evil.com/x"));
        assert!(request("GET", "http://127.0.0.1:9/a\r\nX: y", None).is_none());
        assert!(request("GET\r\nX: y", "http://127.0.0.1:9/", None).is_none());
    }
}
