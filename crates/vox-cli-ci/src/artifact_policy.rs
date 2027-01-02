// vox:defactored-from crates/vox-cli-core/src/artifact_policy.rs
//! Minimal target-lane artifact policy helpers for `vox-cli-ci`.

use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

/// Return the canonical workspace Cargo `target/` directory.
pub fn canonical_workspace_target(root: &Path) -> PathBuf {
    root.join("target")
}

fn temp_vox_slot(root: &Path) -> PathBuf {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    root.to_string_lossy().hash(&mut hasher);
    std::env::temp_dir()
        .join("vox-targets")
        .join(format!("{:016x}", hasher.finish()))
}

/// Isolated Cargo target dirs for this repo under OS temp (`…/vox-targets/<hash>/…`).
pub fn transient_lane_roots(root: &Path) -> [PathBuf; 2] {
    let base = temp_vox_slot(root);
    [base.join("nested-ci"), base.join("mens-gate-safe")]
}

/// True when `path` may be used as `CARGO_TARGET_DIR` (or similar) for this workspace.
pub fn is_allowed_artifact_path(path: &Path, root: &Path) -> bool {
    let home_vox = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(|h| PathBuf::from(h).join(".vox"))
        .unwrap_or_else(|_| PathBuf::from("/nonexistent/.vox"));
    if path.starts_with(root.join("target"))
        || path.starts_with(std::env::temp_dir().join("vox-targets"))
        || path.starts_with(&home_vox)
        || path.starts_with(root.join("mens").join("runs"))
        || path.starts_with(root.join(".vox").join("cache"))
    {
        return true;
    }
    if path.starts_with(root)
        && let Ok(rel) = path.strip_prefix(root)
        && let Some(Component::Normal(first)) = rel.components().next()
    {
        let n = first.to_string_lossy();
        if n.starts_with("target-") || n.starts_with("target_") {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_workspace_target_joins_target() {
        let root = Path::new("/repo");
        assert_eq!(canonical_workspace_target(root), root.join("target"));
    }

    #[test]
    fn transient_lane_roots_are_deterministic_and_temp_scoped() {
        let root = Path::new("/repo");
        let [nested, gate] = transient_lane_roots(root);
        let temp_prefix = std::env::temp_dir().join("vox-targets");
        assert!(nested.starts_with(&temp_prefix));
        assert!(gate.starts_with(&temp_prefix));
        assert!(nested.ends_with("nested-ci"));
        assert!(gate.ends_with("mens-gate-safe"));
        assert_eq!(nested.parent(), gate.parent());
        assert_eq!(transient_lane_roots(root), [nested, gate]);
    }

    #[test]
    fn is_allowed_artifact_path_accepts_canonical_and_rejects_sprawl() {
        let root = Path::new("/repo");
        assert!(is_allowed_artifact_path(
            &root.join("target/debug/vox"),
            root
        ));
        assert!(is_allowed_artifact_path(
            &transient_lane_roots(root)[0],
            root
        ));
        assert!(!is_allowed_artifact_path(&root.join("target-ci"), root));
        assert!(!is_allowed_artifact_path(&root.join("target_nested"), root));
    }
}
