//! Minimal RFC 8252 (OAuth for Native Apps) loopback-server PKCE flow,
//! provider-agnostic core + an OpenRouter-specific driver.

pub mod loopback;
pub mod openrouter;
pub mod pkce;

pub use loopback::{LoopbackCallback, LoopbackListener};
pub use openrouter::OAuthError;
pub use pkce::{PkcePair, generate as generate_pkce, generate_state};

/// Validate that a browser launch URL has no control characters and uses either
/// `https://` or loopback `http://` (`127.0.0.1`, `localhost`, `[::1]`).
fn validate_browser_url(url: &str) -> Result<(), OAuthError> {
    if url.chars().any(char::is_control) {
        return Err(OAuthError::BrowserOpen {
            url: url.to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "browser URL contains control characters",
            ),
        });
    }
    let parsed = reqwest::Url::parse(url).map_err(|e| OAuthError::BrowserOpen {
        url: url.to_string(),
        source: std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid browser URL: {e}"),
        ),
    })?;
    let allowed = match parsed.scheme() {
        "https" => parsed.host_str().is_some_and(|h| !h.is_empty()),
        "http" => matches!(
            parsed.host_str(),
            Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
        ),
        _ => false,
    };
    if !allowed {
        return Err(OAuthError::BrowserOpen {
            url: url.to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "browser URL must use https or loopback http (127.0.0.1, localhost, ::1)",
            ),
        });
    }
    Ok(())
}

/// Open an OAuth authorization or device-verification URL in the OS default browser.
pub fn open_browser(url: &str) -> Result<(), OAuthError> {
    validate_browser_url(url)?;
    open::that(url).map_err(|source| OAuthError::BrowserOpen {
        url: url.to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_browser_url_allows_https_and_loopback_http() {
        assert!(validate_browser_url("https://accounts.google.com/o/oauth2/v2/auth").is_ok());
        assert!(validate_browser_url("http://127.0.0.1:8080/callback?code=1").is_ok());
        assert!(validate_browser_url("http://localhost:3000/callback").is_ok());
        assert!(validate_browser_url("http://[::1]:9000/callback").is_ok());
    }

    #[test]
    fn open_browser_rejects_unsafe_schemes_hosts_and_control_chars() {
        assert!(open_browser("file:///etc/passwd").is_err());
        assert!(open_browser("javascript:alert(1)").is_err());
        assert!(open_browser("http://example.com/auth").is_err());
        assert!(open_browser("https://example.com/auth\nopen").is_err());
        assert!(open_browser("https://example.com/auth\r").is_err());
        assert!(open_browser("not a url").is_err());
    }
}
