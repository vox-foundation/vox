//! Minimal RFC 8252 (OAuth for Native Apps) loopback-server PKCE flow,
//! provider-agnostic core + an OpenRouter-specific driver.

pub mod loopback;
pub mod openrouter;
pub mod pkce;

pub use loopback::{LoopbackCallback, LoopbackListener};
pub use openrouter::OAuthError;
pub use pkce::{PkcePair, generate as generate_pkce, generate_state};
