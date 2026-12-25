//! Vox-native VCS value types. jj-lib types never leak across this boundary.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChangeId(pub u64);

impl fmt::Display for ChangeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "chg-{:06}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: ChangeId,
    pub label: Option<String>,
    pub changed_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diff {
    pub changed_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conflict {
    pub path: PathBuf,
    pub sides: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResolveStrategy {
    TakeLeft,
    TakeRight,
    Manual,
}

/// True Jujutsu Change ID (`commit.change_id().reverse_hex()`, invariant across amends/rebases).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JjChangeId(pub String);

/// Content-addressed Jujutsu Commit ID (`commit.id().hex()`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JjCommitId(pub String);

/// Jujutsu Operation ID (`repo.op_id().hex()`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JjOperationId(pub String);

/// Triple identity for a Jujutsu working-copy revision (`DDD-P4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JjRevisionMeta {
    pub change_id: JjChangeId,
    pub commit_id: JjCommitId,
    pub op_id: JjOperationId,
}

/// Bounded ignore-aware working-copy snapshot policy (`DDD-P2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotPolicy {
    pub max_new_file_size_bytes: u64,
    pub extra_ignores: Vec<String>,
}

impl Default for SnapshotPolicy {
    fn default() -> Self {
        Self {
            max_new_file_size_bytes: 16 * 1024 * 1024,
            extra_ignores: vec![
                "target/".into(),
                "node_modules/".into(),
                ".jj/".into(),
                ".git/".into(),
            ],
        }
    }
}

/// Policy protecting Git-facing named bookmarks behind automated gates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkFirewallPolicy {
    pub protected_patterns: Vec<String>,
}

impl Default for BookmarkFirewallPolicy {
    fn default() -> Self {
        Self {
            protected_patterns: vec!["main".into(), "master".into(), "proj/*/integration".into()],
        }
    }
}

fn glob_segment_match(pattern: &str, text: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() {
        return text == first;
    }
    if !text.starts_with(first) {
        return false;
    }
    let mut cursor = first.len();
    for (idx, part) in rest.iter().enumerate() {
        let is_last = idx + 1 == rest.len();
        if is_last {
            if !text[cursor..].ends_with(part) {
                return false;
            }
            let middle_end = text.len() - part.len();
            return middle_end >= cursor && !text[cursor..middle_end].contains('/');
        }
        let Some(pos) = text[cursor..].find(part) else {
            return false;
        };
        if text[cursor..cursor + pos].contains('/') {
            return false;
        }
        cursor += pos + part.len();
    }
    true
}

impl BookmarkFirewallPolicy {
    /// Return true when `bookmark` matches any protected pattern. Normalizes
    /// case and strips optional `refs/heads/` prefix, supports multi-wildcard
    /// single-segment `*`, and prevents overlapping prefix/suffix matches.
    #[must_use]
    pub fn is_protected(&self, bookmark: &str) -> bool {
        let norm = bookmark
            .trim()
            .strip_prefix("refs/heads/")
            .unwrap_or(bookmark.trim())
            .to_ascii_lowercase();
        self.protected_patterns.iter().any(|pat| {
            let pnorm = pat
                .trim()
                .strip_prefix("refs/heads/")
                .unwrap_or(pat.trim())
                .to_ascii_lowercase();
            glob_segment_match(&pnorm, &norm)
        })
    }

    /// Enforce Bookmark Firewall before moving a protected Git-facing bookmark.
    pub fn validate_promotion(
        &self,
        bookmark: &str,
        proof: &PromotionGateProof,
    ) -> Result<(), String> {
        if !self.is_protected(bookmark) {
            return Ok(());
        }
        if !proof.checks_passed {
            return Err(format!(
                "BOOKMARK_FIREWALL: refusing to move protected bookmark '{bookmark}' (checks_passed=false)"
            ));
        }
        if !proof.conflicts_zero {
            return Err(format!(
                "BOOKMARK_FIREWALL: refusing to move protected bookmark '{bookmark}' (conflicts_zero=false)"
            ));
        }
        Ok(())
    }
}

/// Proof required by [`BookmarkFirewallPolicy::validate_promotion`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionGateProof {
    pub commit_id: JjCommitId,
    pub checks_passed: bool,
    pub conflicts_zero: bool,
    pub fencing_epoch: u64,
}

/// Freshness state of a workspace relative to the latest operation head (`DDD-P5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceFreshnessStatus {
    Fresh,
    Updated,
    Stale,
    SiblingOperation,
}

/// Summary returned by non-interactive curation operations (`DDD-P6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurationReport {
    pub new_revision: JjRevisionMeta,
    pub rebased_descendants: usize,
    pub skipped_paths: Vec<String>,
}

/// Transactional `jj` operation checkpoint for rollback via `restore_checkpoint`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpCheckpoint {
    pub op_id: JjOperationId,
    pub description: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn change_id_displays_with_prefix() {
        assert_eq!(format!("{}", ChangeId(42)), "chg-000042");
    }
    #[test]
    fn diff_default_is_empty() {
        assert!(Diff::default().changed_paths.is_empty());
    }
    #[test]
    fn snapshot_policy_defaults_to_16_mib_and_ignores() {
        let p = SnapshotPolicy::default();
        assert_eq!(p.max_new_file_size_bytes, 16 * 1024 * 1024);
        assert!(p.extra_ignores.contains(&"target/".to_owned()));
        assert!(p.extra_ignores.contains(&"node_modules/".to_owned()));
    }
    #[test]
    fn bookmark_firewall_gates_protected_bookmarks() {
        let policy = BookmarkFirewallPolicy::default();
        assert!(policy.is_protected("main"));
        assert!(policy.is_protected("MAIN"));
        assert!(policy.is_protected("refs/heads/main"));
        assert!(policy.is_protected("proj/alpha/integration"));
        assert!(!policy.is_protected("proj/a/b/integration"));
        assert!(!policy.is_protected("scratch/agent-1"));

        let overlap_policy = BookmarkFirewallPolicy {
            protected_patterns: vec!["a*a".into(), "proj/*/env/*/main".into()],
        };
        assert!(!overlap_policy.is_protected("a"));
        assert!(overlap_policy.is_protected("axa"));
        assert!(overlap_policy.is_protected("proj/alpha/env/prod/main"));

        let bad_checks = PromotionGateProof {
            commit_id: JjCommitId("abc".into()),
            checks_passed: false,
            conflicts_zero: true,
            fencing_epoch: 1,
        };
        assert!(policy.validate_promotion("main", &bad_checks).is_err());
        assert!(
            policy
                .validate_promotion("proj/alpha/integration", &bad_checks)
                .is_err()
        );
        assert!(
            policy
                .validate_promotion("scratch/agent-1", &bad_checks)
                .is_ok()
        );

        let bad_conflicts = PromotionGateProof {
            conflicts_zero: false,
            checks_passed: true,
            ..bad_checks.clone()
        };
        assert!(policy.validate_promotion("main", &bad_conflicts).is_err());

        let good = PromotionGateProof {
            commit_id: JjCommitId("abc".into()),
            checks_passed: true,
            conflicts_zero: true,
            fencing_epoch: 2,
        };
        assert!(policy.validate_promotion("main", &good).is_ok());
    }
}
