//! HARN-01 serve target resolution: `--model` must be a run **directory**, never the
//! adapter file (Phase 320 gate bypass hazard).

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};

pub(crate) const ADAPTER_FILENAME: &str = "candle_qlora_adapter.safetensors";
#[cfg(test)]
pub(crate) const MANIFEST_FILENAME: &str = "training_manifest.json";

fn default_hf_hub_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HF_HUB_CACHE").filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(p) = std::env::var_os("HF_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(p).join("hub");
    }
    vox_config::paths::user_home_dir()
        .join(".cache")
        .join("huggingface")
        .join("hub")
}

fn snapshot_has_weights(dir: &Path) -> bool {
    dir.is_dir()
        && (dir.join("model.safetensors").is_file()
            || dir.join("model.safetensors.index.json").is_file())
}

fn is_safe_single_component(raw: &str) -> bool {
    if raw.is_empty()
        || raw == "."
        || raw == ".."
        || raw.contains('/')
        || raw.contains('\\')
        || raw.contains(':')
    {
        return false;
    }
    let mut comps = Path::new(raw).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

fn validated_snapshot_dir(
    snapshots_dir: &Path,
    canon_snapshots_dir: &Path,
    segment: &str,
) -> Option<PathBuf> {
    if !is_safe_single_component(segment) {
        return None;
    }
    let cand = snapshots_dir.join(segment);
    if std::fs::symlink_metadata(&cand)
        .ok()
        .is_some_and(|m| m.file_type().is_symlink())
    {
        return None;
    }
    let canon = std::fs::canonicalize(&cand).ok()?;
    if !canon.starts_with(canon_snapshots_dir) {
        return None;
    }
    snapshot_has_weights(&cand).then_some(cand)
}

fn resolve_hf_local_snapshot_in(model: &Path, hub_dir: &Path) -> Option<PathBuf> {
    let raw = model.to_str()?.trim();
    if raw.is_empty() || raw.starts_with('/') || raw.starts_with('.') || raw.contains('\\') {
        return None;
    }
    let (repo_id, rev) = raw
        .split_once('@')
        .map(|(r, v)| (r.trim(), Some(v.trim())))
        .unwrap_or((raw, None));
    let mut parts = repo_id.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if parts.next().is_some() || !is_safe_single_component(owner) || !is_safe_single_component(repo)
    {
        return None;
    }

    let repo_cache = hub_dir.join(format!("models--{owner}--{repo}"));
    let snapshots_dir = repo_cache.join("snapshots");
    if !snapshots_dir.is_dir() {
        return None;
    }
    let canon_snapshots_dir = std::fs::canonicalize(&snapshots_dir).ok()?;

    if let Some(r) = rev {
        if !is_safe_single_component(r) {
            return None;
        }
        if let Some(direct) = validated_snapshot_dir(&snapshots_dir, &canon_snapshots_dir, r) {
            return Some(direct);
        }
        let ref_file = repo_cache.join("refs").join(r);
        if let Ok(hash) = std::fs::read_to_string(&ref_file)
            && let Some(cand) =
                validated_snapshot_dir(&snapshots_dir, &canon_snapshots_dir, hash.trim())
        {
            return Some(cand);
        }
        return None;
    }

    let main_ref = repo_cache.join("refs").join("main");
    if let Ok(hash) = std::fs::read_to_string(&main_ref)
        && let Some(cand) =
            validated_snapshot_dir(&snapshots_dir, &canon_snapshots_dir, hash.trim())
    {
        return Some(cand);
    }

    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&snapshots_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|ent| {
            let name = ent.file_name();
            let seg = name.to_str()?;
            validated_snapshot_dir(&snapshots_dir, &canon_snapshots_dir, seg)
        })
        .collect();
    dirs.sort();
    dirs.into_iter().next()
}

fn resolve_hf_local_snapshot(model: &Path) -> Option<PathBuf> {
    resolve_hf_local_snapshot_in(model, &default_hf_hub_dir())
}

/// Canonical run directory for local `vox mens serve --model`.
///
/// Refuses a path whose final component is [`ADAPTER_FILENAME`] (filePath gate bypass).
/// Refuses symlinks at the supplied path. Resolves local HuggingFace cache snapshots
/// when `--model` is a cached `<owner>/<repo>` ID. Missing directories are returned as
/// canonicalized as far as resolution allows (same discipline as `reasoning_compare`).
pub(crate) fn resolve_serve_run_dir(model: &Path) -> Result<PathBuf> {
    if model
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(ADAPTER_FILENAME))
    {
        anyhow::bail!(
            "--model must be the adapter run directory (e.g. mens/runs/qwen3-0.6b), \
             not the {ADAPTER_FILENAME} file — serving the file skips collateral gate checks \
             (see Phase 320 LADDER-REPORT finding / D-321-10)"
        );
    }
    if std::fs::symlink_metadata(model)
        .ok()
        .is_some_and(|m| m.file_type().is_symlink())
    {
        anyhow::bail!(
            "--model {} is a symlink; refusing (use a plain run directory path)",
            model.display()
        );
    }
    let hf_snapshot = if !model.exists() {
        resolve_hf_local_snapshot(model)
    } else {
        None
    };
    let model_buf = if let Some(snap) = hf_snapshot {
        snap
    } else {
        #[cfg(any(feature = "gpu", feature = "mens-hf-hub"))]
        {
            if !model.exists()
                && vox_populi::mens::hub_sync::resolve_ladder_adapter_target(model, None).is_some()
            {
                vox_populi::mens::hub_sync::pull_adapter_if_missing_blocking(
                    model, None, None, true,
                )?
            } else {
                model.to_path_buf()
            }
        }
        #[cfg(not(any(feature = "gpu", feature = "mens-hf-hub")))]
        {
            model.to_path_buf()
        }
    };
    let model = model_buf.as_path();

    let meta = std::fs::metadata(model).with_context(|| {
        format!(
            "--model {} must exist (run directory for serve)",
            model.display()
        )
    })?;
    if meta.is_file() {
        anyhow::bail!(
            "--model {} is a file, not a run directory; pass the directory containing {}",
            model.display(),
            ADAPTER_FILENAME
        );
    }
    resolved(model)
}

fn resolved(p: &Path) -> Result<PathBuf> {
    let abs = std::path::absolute(p).with_context(|| format!("resolving {}", p.display()))?;
    let mut cur = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                cur.pop();
            }
            other => {
                cur.push(other);
                match cur.canonicalize() {
                    Ok(real) => cur = real,
                    Err(_) if std::fs::symlink_metadata(&cur).is_ok() => anyhow::bail!(
                        "{} exists but does not resolve (dangling symlink?); refusing",
                        cur.display()
                    ),
                    Err(_) => {}
                }
            }
        }
    }
    Ok(cur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write_adapter_tree(dir: &Path) {
        fs::write(dir.join(ADAPTER_FILENAME), b"stub").expect("adapter");
        fs::write(
            dir.join(MANIFEST_FILENAME),
            br#"{"schema":"vox_mens_training_manifest_v1"}"#,
        )
        .expect("manifest");
    }

    #[test]
    fn accepts_run_directory_with_adapter_markers() {
        let tmp = TempDir::new().expect("tempdir");
        write_adapter_tree(tmp.path());
        let got = resolve_serve_run_dir(tmp.path()).expect("ok");
        assert!(got.join(ADAPTER_FILENAME).exists());
    }

    #[test]
    fn accepts_directory_without_adapter_markers() {
        let tmp = TempDir::new().expect("tempdir");
        let got = resolve_serve_run_dir(tmp.path()).expect("ok");
        assert_eq!(got, tmp.path().canonicalize().expect("canon"));
    }

    #[test]
    fn refuses_adapter_file_path() {
        let tmp = TempDir::new().expect("tempdir");
        let adapter = tmp.path().join(ADAPTER_FILENAME);
        fs::write(&adapter, b"x").expect("write");
        let err = resolve_serve_run_dir(&adapter).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("run directory"), "{msg}");
        assert!(msg.contains(ADAPTER_FILENAME), "{msg}");
    }

    #[test]
    fn refuses_symlink_run_dir() {
        let tmp = TempDir::new().expect("tempdir");
        let real = tmp.path().join("real_run");
        fs::create_dir(&real).expect("mkdir");
        write_adapter_tree(&real);
        let link = tmp.path().join("link_run");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&real, &link).expect("symlink");
        let err = resolve_serve_run_dir(&link).unwrap_err();
        assert!(format!("{err:#}").contains("symlink"));
    }

    #[test]
    fn resolves_local_hf_snapshot_for_single_and_sharded_weights_with_symlinked_blobs() {
        let tmp = TempDir::new().expect("tempdir");
        let hub = tmp.path().join("hub");

        // Single-file HF repo with symlinked blob (real HF cache layout).
        let repo = hub.join("models--Qwen--Qwen3.5-2B");
        let blobs = repo.join("blobs");
        let snap_old = repo.join("snapshots").join("0000old");
        let snap_main = repo.join("snapshots").join("abc123main");
        fs::create_dir_all(&blobs).unwrap();
        fs::create_dir_all(&snap_old).unwrap();
        fs::create_dir_all(&snap_main).unwrap();
        fs::create_dir_all(repo.join("refs")).unwrap();
        fs::write(repo.join("refs").join("main"), "abc123main\n").unwrap();

        let blob = blobs.join("deadbeef");
        fs::write(&blob, b"safetensors-stub").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("../../blobs/deadbeef", snap_main.join("model.safetensors"))
            .unwrap();
        #[cfg(windows)]
        fs::write(snap_main.join("model.safetensors"), b"safetensors-stub").unwrap();
        fs::write(snap_old.join("model.safetensors"), b"old").unwrap();

        let got = resolve_hf_local_snapshot_in(Path::new("Qwen/Qwen3.5-2B"), &hub)
            .expect("must resolve HF snapshot via refs/main");
        assert_eq!(got, snap_main);

        // Passing resolved snapshot dir into resolve_serve_run_dir succeeds even though weights inside are symlinks.
        let served = resolve_serve_run_dir(&got).expect("resolved HF snapshot dir must serve");
        assert_eq!(served, got.canonicalize().unwrap());

        // Sharded HF repo with model.safetensors.index.json.
        let mlx_snap = hub
            .join("models--mlx-community--Qwen3.5-2B-4bit")
            .join("snapshots")
            .join("rev1");
        fs::create_dir_all(&mlx_snap).unwrap();
        fs::write(mlx_snap.join("model.safetensors.index.json"), b"{}").unwrap();
        let got_mlx =
            resolve_hf_local_snapshot_in(Path::new("mlx-community/Qwen3.5-2B-4bit"), &hub)
                .expect("must resolve sharded HF snapshot");
        assert_eq!(got_mlx, mlx_snap);

        // Non-repo, traversal, or missing repo returns None.
        assert!(resolve_hf_local_snapshot_in(Path::new("mens/runs/qwen3.5-2b"), &hub).is_none());
        assert!(resolve_hf_local_snapshot_in(Path::new("Qwen/NotCached"), &hub).is_none());

        let escaped = tmp.path().join("outside");
        fs::create_dir_all(&escaped).unwrap();
        fs::write(escaped.join("model.safetensors"), b"outside").unwrap();
        assert!(
            resolve_hf_local_snapshot_in(Path::new("Qwen/Qwen3.5-2B@../../outside"), &hub)
                .is_none(),
            "@rev traversal outside snapshots must be rejected"
        );
        fs::write(repo.join("refs").join("main"), "../../outside\n").unwrap();
        assert!(
            resolve_hf_local_snapshot_in(Path::new("Qwen/Qwen3.5-2B"), &hub)
                != Some(escaped.clone()),
            "malicious refs/main must not resolve outside snapshots"
        );
    }
}
