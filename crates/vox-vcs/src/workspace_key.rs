//! Deterministic, traversal-safe `jj` workspace naming (`ws-<proj>-<repo>-<slot>`).
//! Zero `jj_lib::` imports — keeps `layers.toml` `jj-lib-confined` intact.

use crate::backend::VcsError;
use serde::{Deserialize, Serialize};

const MAX_WORKSPACE_NAME_LEN: usize = 80;

fn validate_segment(label: &str, value: &str) -> Result<String, VcsError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(VcsError::Unavailable(format!(
            "workspace key {label} must not be empty"
        )));
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(VcsError::Unavailable(format!(
            "workspace key {label} contains path traversal characters: {trimmed}"
        )));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(VcsError::Unavailable(format!(
            "workspace key {label} must match [a-z0-9_-]: {trimmed}"
        )));
    }
    Ok(trimmed.to_owned())
}

/// Logical identity for an isolated `jj` workspace keyed across Project Tabs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorkspaceKey {
    pub project_slug: String,
    pub repo_slug: String,
    pub agent_slot: String,
}

impl WorkspaceKey {
    /// Construct and validate a [`WorkspaceKey`].
    pub fn new(
        project_slug: impl AsRef<str>,
        repo_slug: impl AsRef<str>,
        agent_slot: impl AsRef<str>,
    ) -> Result<Self, VcsError> {
        let key = Self {
            project_slug: validate_segment("project_slug", project_slug.as_ref())?,
            repo_slug: validate_segment("repo_slug", repo_slug.as_ref())?,
            agent_slot: validate_segment("agent_slot", agent_slot.as_ref())?,
        };
        let full = key.jj_workspace_name();
        if full.len() > MAX_WORKSPACE_NAME_LEN {
            return Err(VcsError::Unavailable(format!(
                "workspace name exceeds {MAX_WORKSPACE_NAME_LEN} chars: {full}"
            )));
        }
        Ok(key)
    }

    /// Deterministic `jj` workspace name (`ws-<project>-<repo>-<slot>`).
    #[must_use]
    pub fn jj_workspace_name(&self) -> String {
        format!(
            "ws-{}-{}-{}",
            self.project_slug, self.repo_slug, self.agent_slot
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_deterministic_workspace_name() {
        let key = WorkspaceKey::new("alpha", "shared-api", "s1").unwrap();
        assert_eq!(key.jj_workspace_name(), "ws-alpha-shared-api-s1");
    }

    #[test]
    fn rejects_traversal_slashes_uppercase_and_oversize() {
        assert!(WorkspaceKey::new("../escape", "api", "s1").is_err());
        assert!(WorkspaceKey::new("alpha", "a/b", "s1").is_err());
        assert!(WorkspaceKey::new("alpha", "api", "a\\b").is_err());
        assert!(WorkspaceKey::new("Alpha", "api", "s1").is_err());
        assert!(WorkspaceKey::new("", "api", "s1").is_err());
        let long = "a".repeat(80);
        assert!(WorkspaceKey::new(&long, "api", "s1").is_err());
    }
}
