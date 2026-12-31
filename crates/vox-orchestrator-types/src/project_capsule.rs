//! L0 pure-data contracts for One-Tab-Per-Project multi-repo capsules and
//! cross-tab intent leases (`CAPSULE-01`, `COORD-01`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Validate a project slug (`[a-z0-9_-]`, 1..=64 chars, no traversal).
pub fn validate_project_slug(slug: &str) -> Result<(), String> {
    if slug.is_empty() || slug.len() > 64 {
        return Err(format!("project slug length must be 1..=64: '{slug}'"));
    }
    if slug.contains("..") || slug.contains('/') || slug.contains('\\') {
        return Err(format!("project slug contains traversal chars: '{slug}'"));
    }
    if !slug
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(format!("project slug must match [a-z0-9_-]: '{slug}'"));
    }
    Ok(())
}

/// Stable identifier for a logical Project Tab spanning `1..N` repositories.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct ProjectId(pub String);

impl TryFrom<String> for ProjectId {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl ProjectId {
    /// Validate and construct a [`ProjectId`].
    pub fn new(id: impl Into<String>) -> Result<Self, String> {
        let s = id.into();
        validate_project_slug(&s)?;
        Ok(Self(s))
    }
}

/// Scheduling priority tier assigned to a Project Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPriorityTier {
    ForegroundInteractive,
    ActiveBackground,
    ScheduledBatch,
}

impl ProjectPriorityTier {
    /// Default base scheduling weight before pity-timer aging and affinity.
    #[must_use]
    pub const fn default_base_weight(self) -> f64 {
        match self {
            Self::ForegroundInteractive => 100.0,
            Self::ActiveBackground => 40.0,
            Self::ScheduledBatch => 10.0,
        }
    }
}

/// Source surface from which an agent task entered the unified orchestrator bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSourceKind {
    UiTab,
    Cli,
    Mcp,
    Cron,
    SubAgent,
}

/// Access mode for a repository mounted inside a [`ProjectCapsuleV1`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapsuleRepoMode {
    ReadOnly,
    WorkspaceIsolated,
}

/// Binding between a Project Tab capsule and one local repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectRepoBinding {
    pub repository_id: String,
    pub root_path: PathBuf,
    pub access_mode: CapsuleRepoMode,
    pub integration_bookmark: String,
    pub verification_cmd: Option<String>,
}

/// Persistent v1 definition of a One-Tab-Per-Project multi-repo capsule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectCapsuleV1 {
    pub project_id: ProjectId,
    pub slug: String,
    pub display_name: String,
    pub priority_tier: ProjectPriorityTier,
    pub repo_bindings: Vec<ProjectRepoBinding>,
    pub scoped_instructions: String,
    pub pinned_kb_shards: Vec<String>,
    pub protected_bookmarks: Vec<String>,
    pub created_at_ms: u64,
    #[serde(default)]
    pub archived: bool,
}

/// Granularity of a cross-tab intent lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentScopeKind {
    File,
    Symbol,
    Contract,
}

/// Cross-tab intent lease specification tied to a `jj` Change ID and fencing epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentLeaseSpec {
    pub repository_id: String,
    pub scope_kind: IntentScopeKind,
    pub normalized_scope: String,
    pub holder_project_id: ProjectId,
    pub agent_source: AgentSourceKind,
    pub jj_change_id: String,
    pub ttl_ms: u64,
    pub fencing_epoch: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_slugs_and_rejects_traversal() {
        assert!(ProjectId::new("alpha-1_ok").is_ok());
        assert!(ProjectId::new("../bad").is_err());
        assert!(ProjectId::new("a/b").is_err());
        assert!(ProjectId::new("a\\b").is_err());
        assert!(ProjectId::new("Upper").is_err());
        assert!(ProjectId::new("").is_err());
        assert!(ProjectId::new("a".repeat(65)).is_err());
    }

    #[test]
    fn priority_tier_weights_are_ordered() {
        assert!(
            ProjectPriorityTier::ForegroundInteractive.default_base_weight()
                > ProjectPriorityTier::ActiveBackground.default_base_weight()
        );
        assert!(
            ProjectPriorityTier::ActiveBackground.default_base_weight()
                > ProjectPriorityTier::ScheduledBatch.default_base_weight()
        );
    }

    #[test]
    fn project_capsule_serde_round_trip() {
        let capsule = ProjectCapsuleV1 {
            project_id: ProjectId::new("proj-alpha").unwrap(),
            slug: "alpha".into(),
            display_name: "Alpha".into(),
            priority_tier: ProjectPriorityTier::ForegroundInteractive,
            repo_bindings: vec![ProjectRepoBinding {
                repository_id: "vox-api".into(),
                root_path: PathBuf::from("/tmp/vox-api"),
                access_mode: CapsuleRepoMode::WorkspaceIsolated,
                integration_bookmark: "proj/alpha/integration".into(),
                verification_cmd: Some("cargo test -p vox-api".into()),
            }],
            scoped_instructions: "Keep contracts paired.".into(),
            pinned_kb_shards: vec!["kb:alpha".into()],
            protected_bookmarks: vec!["main".into()],
            created_at_ms: 10,
            archived: false,
        };
        let json = serde_json::to_string(&capsule).unwrap();
        let back: ProjectCapsuleV1 = serde_json::from_str(&json).unwrap();
        assert_eq!(back, capsule);
    }

    #[test]
    fn project_id_deserialize_enforces_validation() {
        assert!(serde_json::from_str::<ProjectId>(r#""../escape""#).is_err());
        assert!(serde_json::from_str::<ProjectId>(r#""Upper""#).is_err());
        assert_eq!(
            serde_json::from_str::<ProjectId>(r#""proj-alpha""#).unwrap(),
            ProjectId::new("proj-alpha").unwrap()
        );
    }
}
