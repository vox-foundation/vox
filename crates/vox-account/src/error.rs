use thiserror::Error;

/// Errors returned by account registry, session storage, and per-account preference operations.
#[derive(Debug, Error)]
pub enum AccountError {
    #[error("invalid account id '{0}' (must be 1..=128 ASCII alphanumeric, '_' or '-')")]
    InvalidAccountId(String),
    #[error("account not found: '{0}'")]
    NotFound(String),
    #[error("account already exists: '{0}'")]
    AlreadyExists(String),
    #[error("cannot remove the last local offline profile")]
    CannotRemoveLastLocal,
    #[error("vox data directory is unavailable")]
    DataDirUnavailable,
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serialize(String),
    #[error("secret store error: {0}")]
    Secret(#[from] vox_secrets::SecretError),
}
