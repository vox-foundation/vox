//! Minimal RFC 8252 (OAuth for Native Apps) loopback-server PKCE flow,
//! provider-agnostic core + an OpenRouter-specific driver.

pub mod loopback;
pub mod openrouter;
pub mod pkce;

pub use loopback::{LoopbackCallback, LoopbackListener};
pub use openrouter::OAuthError;
pub use pkce::{PkcePair, generate as generate_pkce, generate_state};

/// Open an OAuth authorization or device-verification URL in the OS default browser.
pub fn open_browser(url: &str) -> Result<(), OAuthError> {
    open::that(url).map_err(|source| OAuthError::BrowserOpen {
        url: url.to_string(),
        source,
    })
}
