use crate::model::AuthProviderKind;

/// Provider capability contract implemented by built-in and remote auth backends.
pub trait VoxAuthProvider: Send + Sync {
    /// Provider variant handled by this implementation.
    fn kind(&self) -> AuthProviderKind;

    /// Human-readable label shown in GUI/CLI pickers.
    fn display_name(&self) -> &'static str;

    /// Whether the provider has all configuration/secrets required to authenticate.
    fn is_configured(&self) -> bool;
}

/// Always-available offline profile provider (zero network or secret requirements).
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalOfflineProvider;

impl LocalOfflineProvider {
    /// Derive a sensible initial display name from OS user environment variables.
    #[must_use]
    pub fn default_display_name() -> String {
        std::env::var("USER")
            .ok()
            .or_else(|| std::env::var("USERNAME").ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Local Operator".to_string())
    }
}

impl VoxAuthProvider for LocalOfflineProvider {
    fn kind(&self) -> AuthProviderKind {
        AuthProviderKind::LocalOffline
    }

    fn display_name(&self) -> &'static str {
        "Local Offline Profile"
    }

    fn is_configured(&self) -> bool {
        true
    }
}
