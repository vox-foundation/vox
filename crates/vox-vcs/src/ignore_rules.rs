//! Pure ignore-pattern loading for bounded `jj` snapshots (`DDD-P2`).
//! Zero `jj_lib::` imports — keeps `layers.toml` `jj-lib-confined` intact.

use crate::types::SnapshotPolicy;
use std::path::Path;

/// Build deterministic ignore patterns from `.gitignore`, `.voxignore`, and
/// [`SnapshotPolicy::extra_ignores`], preserving rule ordering without
/// duplicating blank lines or comments.
pub fn build_ignore_patterns(root: &Path, policy: &SnapshotPolicy) -> Vec<String> {
    let mut out = Vec::new();
    for file_name in [".gitignore", ".voxignore"] {
        let path = root.join(file_name);
        if let Ok(contents) = std::fs::read_to_string(&path) {
            for line in contents.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with('#') {
                    out.push(trimmed.to_owned());
                }
            }
        }
    }
    for pat in &policy.extra_ignores {
        let trimmed = pat.trim();
        if !trimmed.is_empty() && !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_gitignore_voxignore_and_policy_extras() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".gitignore"), "# comment\ntarget/\n\n").unwrap();
        std::fs::write(dir.path().join(".voxignore"), "*.bin\n").unwrap();
        let policy = SnapshotPolicy::default();
        let patterns = build_ignore_patterns(dir.path(), &policy);
        assert!(patterns.contains(&"target/".to_owned()));
        assert!(patterns.contains(&"*.bin".to_owned()));
        assert!(patterns.contains(&"node_modules/".to_owned()));
        assert!(!patterns.iter().any(|p| p.starts_with('#')));
        let target_count = patterns.iter().filter(|p| p.as_str() == "target/").count();
        assert_eq!(
            target_count, 1,
            "policy defaults must not duplicate .gitignore entries"
        );
    }
}
