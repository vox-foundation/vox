//! Thin VCS facade re-exported by `vox-orchestrator` so downstream crates
//! (such as `vox-cli`) can drive the in-process `jj-lib` actor without adding
//! a direct `vox-vcs` workspace edge.

use std::path::{Path, PathBuf};

/// Typed error returned by [`vcs_bridge`](self) operations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VcsBridgeError {
    /// Compiled without the `jj` Cargo feature.
    #[error("jj feature is disabled in this build of vox-orchestrator")]
    FeatureDisabled,
    /// Underlying `vox-vcs` error formatted for transport.
    #[error("vcs operation failed: {0}")]
    Backend(String),
}

/// Line-level annotation entry produced in-process (no `jj` subprocess).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnnotateLine {
    pub line: usize,
    pub change_id: String,
    pub author: String,
    pub content: String,
}

/// Open an in-process Jujutsu actor handle at `root`.
#[cfg(feature = "jj")]
pub fn open_jj(root: PathBuf) -> Result<vox_vcs::JjActorHandle, VcsBridgeError> {
    vox_vcs::spawn_jj_actor(root).map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Stub when compiled without `jj`.
#[cfg(not(feature = "jj"))]
pub fn open_jj(_root: PathBuf) -> Result<(), VcsBridgeError> {
    Err(VcsBridgeError::FeatureDisabled)
}

/// Return current triple revision metadata (`change_id`, `commit_id`, `op_id`).
#[cfg(feature = "jj")]
pub async fn current_revision(root: &Path) -> Result<vox_vcs::JjRevisionMeta, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .current_revision()
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Return read-only changes (`--ignore-working-copy` equivalent).
#[cfg(feature = "jj")]
pub async fn readonly_changes(root: &Path) -> Result<Vec<vox_vcs::Change>, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .readonly_changes()
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Return read-only conflicts (`--ignore-working-copy` equivalent).
#[cfg(feature = "jj")]
pub async fn readonly_conflicts(root: &Path) -> Result<Vec<vox_vcs::Conflict>, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .readonly_conflicts()
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Diff working copy or between two change IDs.
#[cfg(feature = "jj")]
pub async fn diff(root: &Path) -> Result<vox_vcs::Diff, VcsBridgeError> {
    use vox_vcs::VcsBackend;
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .diff(None, None)
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Reconcile colocated raw-Git drift (`import_head` + `import_refs`).
#[cfg(feature = "jj")]
pub async fn reconcile_colocated_git(root: &Path) -> Result<bool, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .reconcile_colocated_git()
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// In-process file annotation returning structured line entries.
#[cfg(feature = "jj")]
pub async fn annotate_file(
    root: &Path,
    rel_path: &Path,
) -> Result<Vec<AnnotateLine>, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let rel_buf = rel_path.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    let rows = handle
        .annotate_file(&rel_buf)
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))?;
    Ok(rows
        .into_iter()
        .map(|(line, change_id, author, content)| AnnotateLine {
            line,
            change_id,
            author,
            content,
        })
        .collect())
}

/// Rebase working-copy revision onto `dest_commit_hex`.
#[cfg(feature = "jj")]
pub async fn rebase_onto(
    root: &Path,
    source_commit_hex: &str,
    dest_commit_hex: &str,
) -> Result<vox_vcs::CurationReport, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .rebase_onto(source_commit_hex, dest_commit_hex)
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Restore an operation checkpoint by hex ID.
#[cfg(feature = "jj")]
pub async fn restore_checkpoint(
    root: &Path,
    op_id_hex: &str,
) -> Result<vox_vcs::JjRevisionMeta, VcsBridgeError> {
    let root_buf = root.to_path_buf();
    let handle = tokio::task::spawn_blocking(move || open_jj(root_buf))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))??;
    handle
        .restore_checkpoint(vox_vcs::JjOperationId(op_id_hex.to_owned()))
        .await
        .map_err(|e| VcsBridgeError::Backend(e.to_string()))
}

/// Feature-disabled stub for callers compiled without `jj`.
#[cfg(not(feature = "jj"))]
pub async fn restore_checkpoint(_root: &Path, _op_id_hex: &str) -> Result<(), VcsBridgeError> {
    Err(VcsBridgeError::FeatureDisabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vcs_bridge_types_serialize_and_compile_with_or_without_jj() {
        let entry = AnnotateLine {
            line: 1,
            change_id: "kmpqrstu".into(),
            author: "agent".into(),
            content: "fn main() {}".into(),
        };
        let json = serde_json::to_string(&entry).unwrap();
        let back: AnnotateLine = serde_json::from_str(&json).unwrap();
        assert_eq!(back, entry);
        let _ = VcsBridgeError::FeatureDisabled.to_string();
    }
}
