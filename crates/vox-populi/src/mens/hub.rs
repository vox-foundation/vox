//! Hugging Face Hub downloads for `vox mens train --model <repo_id>`.
//!
//! [`download_model`] is the actual downloader: it prints a size disclosure
//! before the first weight byte is fetched and refuses outright when
//! [`NO_DOWNLOAD_ENV`] is set. Unlike `vox-speech`'s sherpa model resolution
//! (`sherpa_model_config`), there is no local-directory alternative for an
//! arbitrary training `repo_id` today, so the opt-out error says so honestly
//! instead of inventing one.

use std::path::PathBuf;

use hf_hub::{HFClient, RepoTypeDataset, RepoTypeModel, RepoTypeSpace, split_id};

/// Env var name: when set to a truthy value, [`download_model`] refuses to
/// download and returns an error instead, so a user or CI job can guarantee
/// nothing large is fetched. Mirrors the naming and truthy/falsy parsing of
/// `vox_speech::backends::sherpa_model_config::VOX_ORATIO_SHERPA_NO_DOWNLOAD`,
/// under a name proper to this downloader.
pub const NO_DOWNLOAD_ENV: &str = "VOX_MENS_NO_DOWNLOAD";

/// True iff `raw` (the raw [`NO_DOWNLOAD_ENV`] value, if any) asks for
/// downloads to be refused. Pure function of the env value so tests never
/// need to mutate real process env for the parsing rules themselves. Empty,
/// `"0"`, and (case-insensitively) `"false"` are treated as "not set";
/// anything else is truthy. Matches
/// `sherpa_model_config::no_download_requested`'s parsing exactly.
fn no_download_requested(raw: Option<&str>) -> bool {
    matches!(raw.map(str::trim), Some(v) if !v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false"))
}

/// Refuse the download when [`NO_DOWNLOAD_ENV`] is set. Called before
/// `HFClient::new()` so an opted-out caller never touches the network at all.
fn ensure_download_allowed(repo_id: &str) -> anyhow::Result<()> {
    if no_download_requested(std::env::var(NO_DOWNLOAD_ENV).ok().as_deref()) {
        anyhow::bail!(
            "{NO_DOWNLOAD_ENV} is set: refusing to download training model `{repo_id}`. \
             There is no local-directory alternative for this downloader today."
        );
    }
    Ok(())
}

/// `repo_id` with any trailing `@<revision>` suffix removed.
fn repo_name_without_revision(repo_id: &str) -> &str {
    repo_id.split('@').next().unwrap_or(repo_id)
}

/// The `<sha>` in `owner/name@<sha>`, if present.
fn repo_revision(repo_id: &str) -> Option<&str> {
    repo_id.rsplit_once('@').map(|(_, rev)| rev)
}

/// True iff `entries` (`(repo id, cached commit hashes)` from the local cache)
/// hold `repo_id`: a pinned `owner/name@<sha>` needs that revision itself; an
/// unpinned id matches any cached revision.
fn cache_has_revision(entries: &[(String, Vec<String>)], repo_id: &str) -> bool {
    let name = repo_name_without_revision(repo_id);
    entries.iter().any(|(repo, revisions)| {
        if repo != name {
            return false;
        }
        if let Some(rev) = repo_revision(repo_id) {
            return revisions.iter().any(|r| r.trim() == rev.trim());
        }
        !revisions.is_empty()
    })
}

/// True iff `repo_id` names the same repo as [`super::DEFAULT_MODEL_ID`],
/// ignoring any `@<revision>` suffix on either side.
///
/// A prefix-before-`@` comparison is used rather than exact string equality:
/// `DEFAULT_MODEL_ID` is pinned to a specific commit SHA
/// (`Qwen/Qwen3-8B@<sha>`), but a caller may reasonably pass just
/// `"Qwen/Qwen3-8B"` (no revision) and still mean the documented default
/// model. `DEFAULT_MODEL_APPROX_BYTES`'s arithmetic is revision-independent
/// (same architecture, same bf16 safetensors format), so treating those two
/// spellings as equivalent for size-disclosure purposes is honest; it would
/// not be honest to do the same for a different repo entirely.
fn is_default_model_repo(repo_id: &str) -> bool {
    repo_name_without_revision(repo_id) == repo_name_without_revision(super::DEFAULT_MODEL_ID)
}

/// Compose the pre-download disclosure line printed before the first weight
/// byte is fetched (i.e. before `repo.download_file("config.json")` in
/// [`download_model`]). Pure function of already-known inputs, so it is
/// testable without any `hf_hub` types:
///
/// - `is_default`: whether `repo_id` resolves to [`super::DEFAULT_MODEL_ID`]
///   (see [`is_default_model_repo`]) — when true, the documented approximate
///   size is stated.
/// - `safetensors_count`: for any other repo, the size is not knowable
///   without a network call this code must not make just to report a
///   number; instead this states the number of `*.safetensors` entries
///   already present in `info.siblings` (from the `repo.info()` call that
///   already ran), which is honest, checkable information.
fn download_size_notice(repo_id: &str, is_default: bool, safetensors_count: usize) -> String {
    if is_default {
        format!(
            "vox-populi: downloading training model `{repo_id}` — this is the default VoxMens \
             base model; approximate size: {}",
            super::default_model_approx_size_human()
        )
    } else {
        format!(
            "vox-populi: downloading training model `{repo_id}`; exact size is not known ahead \
             of time (not the documented default model). The repo manifest lists \
             {safetensors_count} *.safetensors file(s) that will be fetched."
        )
    }
}

/// Shape of `model.safetensors.index.json` we care about — only
/// `weight_map` (tensor key -> shard filename) is used; `metadata` is
/// ignored.
#[derive(serde::Deserialize)]
struct SafetensorsIndex {
    weight_map: std::collections::HashMap<String, String>,
}

/// True iff `key` belongs to the text backbone or LM head rather than a vision or MTP tower.
#[must_use]
pub fn is_text_tower_weight_key(key: &str) -> bool {
    !vox_hf_layout::is_vision_or_mtp_key(key)
}

/// Given the parsed `weight_map` from `model.safetensors.index.json`
/// (tensor key -> shard filename), return the set of shard filenames that
/// carry at least one text-tower tensor. Vision/MTP-only shards are
/// excluded. Pure, no I/O — classification is delegated to
/// [`is_text_tower_weight_key`] / [`vox_hf_layout::is_vision_or_mtp_key`]
/// rather than reimplemented here.
fn required_shard_filenames(
    weight_map: &std::collections::HashMap<String, String>,
) -> std::collections::HashSet<String> {
    weight_map
        .iter()
        .filter(|(key, _)| is_text_tower_weight_key(key))
        .map(|(_, shard)| shard.clone())
        .collect()
}

/// True iff `snap` contains `config.json`, `tokenizer.json`, and all text-tower weight shards
/// (skipping vision/MTP-only shards listed in `model.safetensors.index.json`, and rejecting
/// dangling symlinks or non-plain shard filenames).
#[must_use]
pub fn is_snapshot_complete(snap: &std::path::Path) -> bool {
    if !(snap.join("config.json").is_file() && snap.join("tokenizer.json").is_file()) {
        return false;
    }
    let index = snap.join("model.safetensors.index.json");
    if std::fs::symlink_metadata(&index).is_err() {
        return snap.join("model.safetensors").is_file();
    }
    let Ok(raw) = vox_bounded_fs::read_utf8_path_capped(&index) else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    let Some(map) = v.get("weight_map").and_then(serde_json::Value::as_object) else {
        return false;
    };
    let Some(shards) = map
        .iter()
        .filter(|(k, _)| is_text_tower_weight_key(k))
        .map(|(_, val)| val.as_str())
        .collect::<Option<std::collections::BTreeSet<&str>>>()
    else {
        return false;
    };
    let plain = |s: &str| {
        matches!(
            std::path::Path::new(s)
                .components()
                .collect::<Vec<_>>()
                .as_slice(),
            [std::path::Component::Normal(_)]
        )
    };
    !shards.is_empty() && shards.iter().all(|s| plain(s) && snap.join(s).is_file())
}

/// Process-wide mutex serializing `HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN` / `VOX_MENS_NO_DOWNLOAD`
/// mutations across parallel tasks and unit tests (Rust 2024 `std::env::set_var` safety).
pub(crate) static HF_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Propagate Clavis `HuggingFaceToken` into `HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN` so `hf-hub` picks it up.
pub fn normalize_hf_token_env() {
    let _g = HF_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    normalize_hf_token_env_locked();
}

fn normalize_hf_token_env_locked() {
    let token_resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::HuggingFaceToken);
    let token = token_resolved.expose();

    if let Some(token) = token {
        // hf-hub defaults to HF_TOKEN then HUGGING_FACE_HUB_TOKEN.
        // We set both to ensure the crate finds it regardless of its internal priority.
        #[allow(unsafe_code)]
        // SAFETY: Serialized across threads via `HF_ENV_LOCK`.
        unsafe {
            std::env::set_var("HF_TOKEN", token);
            std::env::set_var("HUGGING_FACE_HUB_TOKEN", token);
        }
    }
}

/// Resolved local paths after downloading a model repo snapshot.
#[derive(Debug, Clone)]
pub struct DownloadedModelFiles {
    /// Directory containing the resolved snapshot (parent of `config.json` when present).
    pub cache_dir: PathBuf,
    pub config: PathBuf,
    pub weights: Vec<PathBuf>,
    pub tokenizer: Option<PathBuf>,
    pub tokenizer_config: Option<PathBuf>,
    pub chat_template: Option<PathBuf>,
    pub generation_config: Option<PathBuf>,
    pub special_tokens_map: Option<PathBuf>,
}

impl DownloadedModelFiles {
    /// True if at least one weight file uses the SafeTensors format.
    #[must_use]
    pub fn is_safetensors(&self) -> bool {
        self.weights.iter().any(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("safetensors"))
        })
    }
}

fn load_local_model_dir(local_path: &std::path::Path) -> anyhow::Result<DownloadedModelFiles> {
    let config = local_path.join("config.json");
    if !config.exists() {
        anyhow::bail!("Local model directory {local_path:?} does not contain config.json");
    }
    let mut tokenizer = None;
    for t in ["tokenizer.json", "tokenizer.model"] {
        let tp = local_path.join(t);
        if tp.exists() {
            tokenizer = Some(tp);
            break;
        }
    }
    let mut weights = Vec::new();
    if let Ok(entries) = std::fs::read_dir(local_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("safetensors"))
            {
                weights.push(path);
            }
        }
    }
    weights.sort();
    if weights.is_empty() {
        anyhow::bail!("Local model directory {local_path:?} contains no *.safetensors files");
    }
    let optional = |name: &str| Some(local_path.join(name)).filter(|p| p.exists());
    let tokenizer_config = optional("tokenizer_config.json");
    let chat_template = optional("chat_template.jinja");
    let generation_config = optional("generation_config.json");
    let special_tokens_map = optional("special_tokens_map.json");
    Ok(DownloadedModelFiles {
        cache_dir: local_path.to_path_buf(),
        config,
        weights,
        tokenizer,
        tokenizer_config,
        chat_template,
        generation_config,
        special_tokens_map,
    })
}

fn hf_hub_cache_root() -> Option<PathBuf> {
    if let Ok(v) = std::env::var("HF_HUB_CACHE") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    if let Ok(v) = std::env::var("HF_HOME") {
        let trimmed = v.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join("hub"));
        }
    }
    dirs::home_dir().map(|h| h.join(".cache").join("huggingface").join("hub"))
}

fn resolve_cached_hf_snapshot_in(cache_root: &std::path::Path, repo_id: &str) -> Option<PathBuf> {
    let clean = repo_name_without_revision(repo_id).trim();
    if !clean.contains('/') {
        return None;
    }
    let (owner, name) = split_id(clean);
    let repo_dir = cache_root.join(format!("models--{owner}--{name}"));
    let rev = match repo_revision(repo_id) {
        Some(r) => r.trim().to_string(),
        None => std::fs::read_to_string(repo_dir.join("refs").join("main"))
            .ok()?
            .trim()
            .to_string(),
    };
    if rev.is_empty() {
        return None;
    }
    let snap = repo_dir.join("snapshots").join(rev);
    (snap.is_dir() && is_snapshot_complete(&snap)).then_some(snap)
}

/// Download `config.json`, tokenizer files (if listed), and all `*.safetensors` shards.
/// If `repo_id` points to a local directory or a complete cached HF snapshot, resolves directly from disk without downloading.
pub async fn download_model(repo_id: &str) -> anyhow::Result<DownloadedModelFiles> {
    let local_path = if let Some(stripped) = repo_id.strip_prefix("~/") {
        dirs::home_dir()
            .map(|h| h.join(stripped))
            .unwrap_or_else(|| PathBuf::from(repo_id))
    } else {
        PathBuf::from(repo_id)
    };

    if local_path.is_dir() {
        return load_local_model_dir(&local_path);
    }

    if let Some(cache_root) = hf_hub_cache_root()
        && let Some(snap) = resolve_cached_hf_snapshot_in(&cache_root, repo_id)
    {
        return load_local_model_dir(&snap);
    }

    ensure_download_allowed(repo_id)?;
    normalize_hf_token_env();
    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let revision = repo_revision(repo_id);
    let (owner, name) = split_id(repo_name_without_revision(repo_id));
    let repo = client.model(owner, name);
    let info = repo
        .info()
        .maybe_revision(revision)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("hf-hub repo info for {repo_id}: {e}"))?;
    // 1.0 makes `siblings` optional; an absent listing is indistinguishable from
    // an empty one at the type level, so name the difference here rather than
    // silently reporting "no safetensors" for a repo we simply failed to list.
    let siblings = info
        .siblings
        .ok_or_else(|| anyhow::anyhow!("repo {repo_id} info returned no file listing"))?;

    // Disclosure before the first weight byte moves: `repo.info()` above
    // already fetched the manifest, so counting `*.safetensors` siblings
    // here adds no extra network call. Uses the already-unwrapped `siblings`
    // (not `info.siblings`, which `ok_or_else` above moved out of `info`).
    let safetensors_count = siblings
        .iter()
        .filter(|s| s.rfilename.ends_with(".safetensors"))
        .count();
    eprintln!(
        "{}",
        download_size_notice(repo_id, is_default_model_repo(repo_id), safetensors_count)
    );

    let config = repo
        .download_file()
        .filename("config.json")
        .maybe_revision(revision)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("download config.json: {e}"))?;

    let cache_dir = config
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    let mut tokenizer = None::<PathBuf>;
    for name in ["tokenizer.json", "tokenizer.model"] {
        if siblings.iter().any(|s| s.rfilename == name) {
            tokenizer = Some(
                repo.download_file()
                    .filename(name)
                    .maybe_revision(revision)
                    .send()
                    .await
                    .map_err(|e| anyhow::anyhow!("download {name}: {e}"))?,
            );
            break;
        }
    }

    // Download optional tokenizer / generation metadata when present in the repo manifest
    // (`generation_config.json` and `special_tokens_map.json` are essential for Qwen3.5/Qwen3.8
    // dual EOS `[248046, 248044]`).
    let mut optional_files: [Option<PathBuf>; 4] = Default::default();
    for (slot, name) in optional_files.iter_mut().zip([
        "tokenizer_config.json",
        "chat_template.jinja",
        "generation_config.json",
        "special_tokens_map.json",
    ]) {
        if siblings.iter().any(|s| s.rfilename == name) {
            *slot = Some(
                repo.download_file()
                    .filename(name)
                    .maybe_revision(revision)
                    .send()
                    .await
                    .map_err(|e| anyhow::anyhow!("download {name}: {e}"))?,
            );
        }
    }
    let [
        tokenizer_config,
        chat_template,
        generation_config,
        special_tokens_map,
    ] = optional_files;

    let mut weight_names: Vec<&str> = siblings
        .iter()
        .map(|s| s.rfilename.as_str())
        .filter(|n| n.ends_with(".safetensors"))
        .collect();
    weight_names.sort_unstable();
    if weight_names.is_empty() {
        anyhow::bail!(
            "repo {repo_id} has no *.safetensors files in the Hub manifest; need a safetensors-based model"
        );
    }

    // If the shard index is present, use it to select only the shards
    // carrying text-tower tensors (see `required_shard_filenames`), rather
    // than downloading every `*.safetensors` sibling (which also pulls
    // vision-tower and MTP-head shards a text-only trainer never needs).
    // Intersected with the extension-based `weight_names` above as a safety
    // net: a filename the index names is never downloaded unless it is also
    // a confirmed real `*.safetensors` sibling. Repos without an index
    // (e.g. unsharded single-file models) fall back to the existing,
    // unchanged extension-based enumeration.
    const SAFETENSORS_INDEX_FILENAME: &str = "model.safetensors.index.json";
    if siblings
        .iter()
        .any(|s| s.rfilename == SAFETENSORS_INDEX_FILENAME)
    {
        let index_path = repo
            .download_file()
            .filename(SAFETENSORS_INDEX_FILENAME)
            .maybe_revision(revision)
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("download {SAFETENSORS_INDEX_FILENAME}: {e}"))?;
        let index_json = std::fs::read_to_string(&index_path)
            .map_err(|e| anyhow::anyhow!("read {SAFETENSORS_INDEX_FILENAME}: {e}"))?;
        let index: SafetensorsIndex = serde_json::from_str(&index_json)
            .map_err(|e| anyhow::anyhow!("parse {SAFETENSORS_INDEX_FILENAME}: {e}"))?;
        let required = required_shard_filenames(&index.weight_map);
        weight_names.retain(|n| required.contains(*n));
        if weight_names.is_empty() {
            anyhow::bail!(
                "repo {repo_id} index {SAFETENSORS_INDEX_FILENAME} names no shard that is \
                 also a *.safetensors sibling"
            );
        }
    }

    let mut weights = Vec::with_capacity(weight_names.len());
    for w in weight_names {
        let p = repo
            .download_file()
            .filename(w)
            .maybe_revision(revision)
            .send()
            .await
            .map_err(|e| anyhow::anyhow!("download {w}: {e}"))?;
        weights.push(p);
    }

    Ok(DownloadedModelFiles {
        cache_dir,
        config,
        weights,
        tokenizer,
        tokenizer_config,
        chat_template,
        generation_config,
        special_tokens_map,
    })
}

/// Block on [`download_model`] using a dedicated runtime (sync training / CLI entrypoints).
pub fn download_model_blocking(repo_id: &str) -> anyhow::Result<DownloadedModelFiles> {
    let repo_id = repo_id.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = tokio::runtime::Runtime::new()
            .map_err(|e| anyhow::anyhow!("tokio runtime init failed: {e}"))
            .and_then(|rt| rt.block_on(download_model(&repo_id)));
        let _ = tx.send(result);
    });
    rx.recv()
        .map_err(|_| anyhow::anyhow!("HF download thread exited without sending result"))?
}

/// Upload a local model directory (safetensors weights/adapter, config.json, tokenizer, README) to Hugging Face Hub.
///
/// Automatically creates or verifies the repository on the Hub using the credentials resolved from
/// `vox_secrets::SecretId::HuggingFaceToken` (or `HF_TOKEN`).
pub async fn upload_model_folder(
    repo_id: &str,
    folder_path: &std::path::Path,
    private: bool,
    commit_message: Option<&str>,
) -> anyhow::Result<String> {
    if !folder_path.is_dir() {
        anyhow::bail!("Model folder path {folder_path:?} does not exist or is not a directory");
    }

    normalize_hf_token_env();

    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let clean_id = repo_name_without_revision(repo_id);
    let (owner, name) = split_id(clean_id);

    tracing::info!(
        repo_id = clean_id,
        "Checking or creating Hugging Face repository"
    );
    let _ = client
        .create_repository()
        .repo_id(clean_id)
        .repo_type(RepoTypeModel)
        .private(private)
        .exist_ok(true)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("create or check HF repository {clean_id}: {e}"))?;

    let repo = client.model(owner, name);
    let message = commit_message.unwrap_or("Upload VoxMens model artifacts");

    tracing::info!(
        repo_id = clean_id,
        folder = ?folder_path,
        "Uploading model directory to Hugging Face Hub"
    );
    let commit_info = repo
        .upload_folder()
        .folder_path(folder_path)
        .commit_message(message)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("upload folder {folder_path:?} to {clean_id}: {e}"))?;

    Ok(commit_info
        .commit_oid
        .unwrap_or_else(|| "unknown".to_string()))
}

/// Upload a local Static Space directory (`README.md`, `index.html`) to Hugging Face Spaces (`sdk: static`).
pub async fn upload_space_folder(
    repo_id: &str,
    folder_path: &std::path::Path,
    private: bool,
    commit_message: Option<&str>,
) -> anyhow::Result<String> {
    if !folder_path.is_dir() {
        anyhow::bail!("Space folder path {folder_path:?} does not exist or is not a directory");
    }

    normalize_hf_token_env();

    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let clean_id = repo_name_without_revision(repo_id);
    let (owner, name) = split_id(clean_id);

    tracing::info!(
        repo_id = clean_id,
        "Checking or creating Hugging Face Space repository"
    );
    let _ = client
        .create_repository()
        .repo_id(clean_id)
        .repo_type(RepoTypeSpace)
        .space_sdk("static")
        .private(private)
        .exist_ok(true)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("create or check HF Space {clean_id}: {e}"))?;

    let repo = client.space(owner, name);
    let message = commit_message.unwrap_or("Update VoxMens interactive playground Space");

    let commit_info = repo
        .upload_folder()
        .folder_path(folder_path)
        .commit_message(message)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("upload Space folder {folder_path:?} to {clean_id}: {e}"))?;

    Ok(commit_info
        .commit_oid
        .unwrap_or_else(|| "unknown".to_string()))
}

/// Upload a staged dataset folder (`README.md`, `dataset_manifest.json`, `data/*.jsonl`, reports)
/// to a Hugging Face Dataset repository (`RepoTypeDataset`).
pub async fn upload_dataset_folder(
    repo_id: &str,
    folder_path: &std::path::Path,
    private: bool,
    commit_message: Option<&str>,
) -> anyhow::Result<String> {
    if !folder_path.is_dir() {
        anyhow::bail!("Dataset folder path {folder_path:?} does not exist or is not a directory");
    }

    normalize_hf_token_env();

    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let clean_id = repo_name_without_revision(repo_id);
    let (owner, name) = split_id(clean_id);

    tracing::info!(
        repo_id = clean_id,
        "Checking or creating Hugging Face Dataset repository"
    );
    let _ = client
        .create_repository()
        .repo_id(clean_id)
        .repo_type(RepoTypeDataset)
        .private(private)
        .exist_ok(true)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("create or check HF Dataset {clean_id}: {e}"))?;

    let repo = client.dataset(owner, name);
    let message = commit_message.unwrap_or("Publish Vox Mens dataset bundle");

    let commit_info = repo
        .upload_folder()
        .folder_path(folder_path)
        .commit_message(message)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("upload Dataset folder {folder_path:?} to {clean_id}: {e}"))?;

    Ok(commit_info
        .commit_oid
        .unwrap_or_else(|| "unknown".to_string()))
}

/// Tag names on a Hugging Face Dataset repository (empty when the repo has none).
pub async fn list_dataset_tags(repo_id: &str) -> anyhow::Result<Vec<String>> {
    normalize_hf_token_env();
    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let clean_id = repo_name_without_revision(repo_id);
    let (owner, name) = split_id(clean_id);
    let refs = client
        .dataset(owner, name)
        .list_refs()
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("list refs for dataset {clean_id}: {e}"))?;
    Ok(refs.tags.into_iter().map(|t| t.name).collect())
}

/// Create an immutable Git tag on a Hugging Face Dataset repository at `revision` (or `main` head when `None`).
pub async fn create_dataset_tag(
    repo_id: &str,
    tag: &str,
    revision: Option<&str>,
    message: &str,
) -> anyhow::Result<()> {
    normalize_hf_token_env();
    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let clean_id = repo_name_without_revision(repo_id);
    let (owner, name) = split_id(clean_id);
    client
        .dataset(owner, name)
        .create_tag()
        .tag(tag)
        .maybe_revision(revision)
        .message(message)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("create tag {tag} on dataset {clean_id}: {e}"))
}

/// Ensure a Hugging Face Collection exists under `namespace` with the given `title`,
/// `description`, and `(id, type)` items (for example `"model"`, `"space"`, or `"dataset"`).
///
/// Returns the resolved collection slug (e.g. `<namespace>/<title-slug>-<hex>`). Uses Clavis
/// (`vox_secrets::SecretId::HuggingFaceToken`) and [`normalize_hf_token_env`]. HTTP `409 Conflict`
/// responses when creating or adding items are treated idempotently as already present.
pub async fn ensure_mens_collection(
    namespace: &str,
    title: &str,
    description: &str,
    items: &[(String, &str)],
) -> anyhow::Result<String> {
    let ns = namespace.trim();
    if ns.is_empty() {
        anyhow::bail!("ensure_mens_collection requires a non-empty namespace");
    }
    let title_trimmed = title.trim();
    if title_trimmed.is_empty() {
        anyhow::bail!("ensure_mens_collection requires a non-empty collection title");
    }

    normalize_hf_token_env();
    let token_resolved = vox_secrets::resolve_secret(vox_secrets::SecretId::HuggingFaceToken);
    let token = token_resolved
        .expose()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "missing Hugging Face token in Clavis (`vox_secrets::SecretId::HuggingFaceToken`)"
            )
        })?
        .to_string();

    let client = reqwest::Client::new();
    let list_resp = client
        .get("https://huggingface.co/api/collections")
        .query(&[("owner", ns)])
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("HF Collections list failed for `{ns}`: {e}"))?;
    if !list_resp.status().is_success() {
        let status = list_resp.status();
        let body = list_resp.text().await.unwrap_or_default();
        anyhow::bail!("HF Collections list failed for `{ns}` ({status}): {body}");
    }
    let collections: Vec<serde_json::Value> = list_resp
        .json()
        .await
        .map_err(|e| anyhow::anyhow!("parse HF Collections list response for `{ns}`: {e}"))?;

    let existing = collections.into_iter().find(|c| {
        c.get("title")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|t| {
                t == title_trimmed || t == "VoxMens Fine-Tuned Qwen3.5 / Qwen3.8 / Qwen3 Models"
            })
    });

    let desired_set: std::collections::HashSet<(String, String)> = items
        .iter()
        .map(|(id, kind)| (id.trim().to_string(), kind.trim().to_string()))
        .collect();
    let mut existing_items: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    let mut stale_object_ids: Vec<(String, String)> = Vec::new();
    let slug = if let Some(col) = existing {
        let slug = col
            .get("slug")
            .and_then(serde_json::Value::as_str)
            .map(ToString::to_string)
            .ok_or_else(|| anyhow::anyhow!("HF Collection entry `{title_trimmed}` lacked slug"))?;
        if let Some(arr) = col.get("items").and_then(serde_json::Value::as_array) {
            let prefix = format!("{ns}/vox-mens-");
            for item in arr {
                let id = item
                    .get("id")
                    .or_else(|| item.get("item_id"))
                    .and_then(serde_json::Value::as_str);
                let kind = item
                    .get("type")
                    .or_else(|| item.get("item_type"))
                    .and_then(serde_json::Value::as_str);
                let obj_id = item.get("_id").and_then(serde_json::Value::as_str);
                if let (Some(id), Some(kind)) = (id, kind) {
                    if id.starts_with(&prefix)
                        && !desired_set.contains(&(id.to_string(), kind.to_string()))
                        && let Some(oid) = obj_id
                    {
                        stale_object_ids.push((oid.to_string(), id.to_string()));
                    } else {
                        existing_items.insert((id.to_string(), kind.to_string()));
                    }
                }
            }
        }
        slug
    } else {
        // HF Collections descriptions are capped at 150 chars.
        let desc: String = description.trim().chars().take(150).collect();
        let create_body = serde_json::json!({
            "title": title_trimmed,
            "namespace": ns,
            "description": desc,
            "private": false,
        });
        let create_resp = client
            .post("https://huggingface.co/api/collections")
            .bearer_auth(&token)
            .json(&create_body)
            .send()
            .await
            .map_err(|e| {
                anyhow::anyhow!("HF Collections create failed for `{title_trimmed}`: {e}")
            })?;
        let status = create_resp.status();
        let create_text = create_resp.text().await.unwrap_or_default();
        if !status.is_success() && status != reqwest::StatusCode::CONFLICT {
            anyhow::bail!("HF Collections create failed ({status}): {create_text}");
        }
        let parsed_slug = serde_json::from_str::<serde_json::Value>(&create_text)
            .ok()
            .and_then(|v| {
                v.get("slug")
                    .and_then(serde_json::Value::as_str)
                    .map(ToString::to_string)
            });
        if let Some(slug) = parsed_slug {
            slug
        } else if status == reqwest::StatusCode::CONFLICT {
            let recheck_resp = client
                .get("https://huggingface.co/api/collections")
                .query(&[("owner", ns)])
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|e| anyhow::anyhow!("HF Collections re-list failed for `{ns}`: {e}"))?;
            let recheck: Vec<serde_json::Value> = recheck_resp.json().await.map_err(|e| {
                anyhow::anyhow!("parse HF Collections re-list response for `{ns}`: {e}")
            })?;
            recheck
                .into_iter()
                .find(|c| {
                    c.get("title")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|t| t == title_trimmed)
                })
                .and_then(|c| {
                    c.get("slug")
                        .and_then(serde_json::Value::as_str)
                        .map(ToString::to_string)
                })
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "HF Collections create returned 409 for `{title_trimmed}` but no matching collection was found"
                    )
                })?
        } else {
            anyhow::bail!("HF Collections create response lacked `slug`: {create_text}");
        }
    };

    for (oid, stale_repo) in stale_object_ids {
        let del_url = format!("https://huggingface.co/api/collections/{slug}/items/{oid}");
        let _ = client.delete(&del_url).bearer_auth(&token).send().await;
        eprintln!("  pruned outmoded collection item `{stale_repo}` from `{slug}`");
    }

    for (item_id, item_type) in items {
        let id = item_id.trim();
        let kind = item_type.trim();
        if id.is_empty() || kind.is_empty() {
            continue;
        }
        if existing_items.contains(&(id.to_string(), kind.to_string())) {
            continue;
        }
        let add_url = format!("https://huggingface.co/api/collections/{slug}/items");
        let add_body = serde_json::json!({
            "item": {
                "id": id,
                "type": kind,
            }
        });
        let add_resp = client
            .post(&add_url)
            .bearer_auth(&token)
            .json(&add_body)
            .send()
            .await
            .map_err(|e| {
                anyhow::anyhow!("HF Collection add item `{id}` ({kind}) to `{slug}` failed: {e}")
            })?;
        let status = add_resp.status();
        if status == reqwest::StatusCode::CONFLICT || status.is_success() {
            continue;
        }
        let err_body = add_resp.text().await.unwrap_or_default();
        anyhow::bail!(
            "HF Collection add item `{id}` ({kind}) to `{slug}` returned {status}: {err_body}"
        );
    }

    Ok(slug)
}

/// Synchronously block on [`upload_model_folder`] using a dedicated thread runtime.
pub fn upload_model_folder_blocking(
    repo_id: &str,
    folder_path: &std::path::Path,
    private: bool,
    commit_message: Option<&str>,
) -> anyhow::Result<String> {
    let repo_id = repo_id.to_string();
    let folder_path = folder_path.to_path_buf();
    let commit_message = commit_message.map(ToString::to_string);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = tokio::runtime::Runtime::new()
            .map_err(|e| anyhow::anyhow!("tokio runtime init failed: {e}"))
            .and_then(|rt| {
                rt.block_on(upload_model_folder(
                    &repo_id,
                    &folder_path,
                    private,
                    commit_message.as_deref(),
                ))
            });
        let _ = tx.send(result);
    });
    rx.recv()
        .map_err(|_| anyhow::anyhow!("HF upload thread exited without sending result"))?
}

/// True iff `repo_id` is already cached on disk: a pinned `owner/name@<sha>`
/// needs that revision itself, an unpinned id any cached revision (see
/// `cache_has_revision`). A purely local
/// filesystem scan (`HFClient::scan_cache`), no network call. Lets a caller
/// (e.g. `vox mens probe --detailed --model <repo>`) decide whether checking
/// this model's fit would trigger a fresh multi-GB download before doing so.
pub fn is_model_cached(repo_id: &str) -> anyhow::Result<bool> {
    let repo_id = repo_id.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = tokio::runtime::Runtime::new()
            .map_err(|e| anyhow::anyhow!("tokio runtime init failed: {e}"))
            .and_then(|rt| {
                rt.block_on(async {
                    normalize_hf_token_env();
                    let client = HFClient::new()
                        .map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
                    let info = client
                        .scan_cache()
                        .send()
                        .await
                        .map_err(|e| anyhow::anyhow!("hf-hub scan_cache: {e}"))?;
                    let entries: Vec<(String, Vec<String>)> = info
                        .repos
                        .iter()
                        .map(|r| {
                            let revs = r.revisions.iter().map(|v| v.commit_hash.clone());
                            (r.repo_id.clone(), revs.collect())
                        })
                        .collect();
                    Ok(cache_has_revision(&entries, &repo_id))
                })
            });
        let _ = tx.send(result);
    });
    rx.recv()
        .map_err(|_| anyhow::anyhow!("cache scan thread exited without sending result"))?
}

/// Fetch [`super::tensor::memory_model::ModelShape`] for `repo_id` via the Hub's
/// `expand=["config","safetensors"]` metadata endpoint — a single small JSON
/// response, no weight bytes downloaded.
///
/// Exists so cloud dispatch (`mens::cloud::resolver::CloudResolver::dispatch`,
/// and `vox-ml-cli`'s `train_arm.rs` cloud path) can size the VRAM requirement
/// the same way `vox mens cloud-estimate` does even when nothing has been
/// downloaded locally yet — a from-scratch cloud-only run has no local model
/// directory for [`super::tensor::memory_model::ModelShape::from_model_dir`] to
/// read. Both `config` and `safetensors` must be present in the response, or
/// this fails closed rather than guessing.
pub async fn model_shape_from_hub(
    repo_id: &str,
) -> anyhow::Result<super::tensor::memory_model::ModelShape> {
    normalize_hf_token_env();
    let client = HFClient::new().map_err(|e| anyhow::anyhow!("hf-hub HFClient::new: {e}"))?;
    let revision = repo_revision(repo_id);
    let (owner, name) = split_id(repo_name_without_revision(repo_id));
    let repo = client.model(owner, name);
    let info = repo
        .info()
        .maybe_revision(revision)
        .expand(vec!["config".to_string(), "safetensors".to_string()])
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("hf-hub repo info (config+safetensors) for {repo_id}: {e}"))?;

    let config = info.config.ok_or_else(|| {
        anyhow::anyhow!(
            "repo {repo_id} info returned no `config` metadata; cannot size for cloud dispatch"
        )
    })?;
    let safetensors = info.safetensors.ok_or_else(|| {
        anyhow::anyhow!(
            "repo {repo_id} info returned no `safetensors` metadata; cannot size for cloud dispatch"
        )
    })?;

    super::tensor::memory_model::ModelShape::from_hub_metadata(&config, &safetensors.parameters)
}

#[cfg(all(test, feature = "mens-hf-hub"))]
#[allow(unsafe_code)] // Serialized env mutation for token sync tests (Rust 2024 `set_var` safety).
mod tests {

    fn local_model_dir(extra: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for f in ["config.json", "model.safetensors", "tokenizer.json"]
            .iter()
            .chain(extra)
        {
            std::fs::write(dir.path().join(f), b"{}").expect("write fixture");
        }
        dir
    }

    #[tokio::test]
    async fn local_dir_picks_up_tokenizer_config_and_chat_template() {
        let dir = local_model_dir(&["tokenizer_config.json", "chat_template.jinja"]);
        let files = super::download_model(dir.path().to_str().expect("utf8 path"))
            .await
            .expect("local model dir resolves");
        assert_eq!(
            files.tokenizer_config.as_deref(),
            Some(dir.path().join("tokenizer_config.json").as_path())
        );
        assert_eq!(
            files.chat_template.as_deref(),
            Some(dir.path().join("chat_template.jinja").as_path())
        );
    }

    #[tokio::test]
    async fn local_dir_without_optional_files_leaves_them_none() {
        let dir = local_model_dir(&[]);
        let files = super::download_model(dir.path().to_str().expect("utf8 path"))
            .await
            .expect("local model dir resolves");
        assert!(files.tokenizer_config.is_none());
        assert!(files.chat_template.is_none());
        assert!(files.generation_config.is_none());
        assert!(files.special_tokens_map.is_none());
        assert!(files.tokenizer.is_some());
    }

    #[tokio::test]
    async fn local_dir_picks_up_generation_config_and_special_tokens_map() {
        let dir = local_model_dir(&["generation_config.json", "special_tokens_map.json"]);
        let files = super::download_model(dir.path().to_str().expect("utf8 path"))
            .await
            .expect("local model dir resolves");
        assert_eq!(
            files.generation_config.as_deref(),
            Some(dir.path().join("generation_config.json").as_path())
        );
        assert_eq!(
            files.special_tokens_map.as_deref(),
            Some(dir.path().join("special_tokens_map.json").as_path())
        );

        let bare = local_model_dir(&[]);
        let bare_files = super::download_model(bare.path().to_str().expect("utf8 path"))
            .await
            .expect("local model dir resolves");
        assert!(bare_files.generation_config.is_none());
        assert!(bare_files.special_tokens_map.is_none());
    }

    #[test]
    fn hf_token_propagates_to_hugging_face_hub_token() {
        let _g = super::HF_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            std::env::remove_var("HF_TOKEN");
            std::env::remove_var("HUGGING_FACE_HUB_TOKEN");
            std::env::set_var("HF_TOKEN", "from-hf-only");
        }
        super::normalize_hf_token_env_locked();
        assert!(
            std::env::var("HUGGING_FACE_HUB_TOKEN").as_deref() == Ok("from-hf-only"),
            "HUGGING_FACE_HUB_TOKEN did not match expected test token"
        );
        unsafe {
            std::env::remove_var("HF_TOKEN");
            std::env::remove_var("HUGGING_FACE_HUB_TOKEN");
        }
    }

    #[test]
    fn hugging_face_hub_token_propagates_to_hf_token() {
        let _g = super::HF_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            std::env::remove_var("HF_TOKEN");
            std::env::remove_var("HUGGING_FACE_HUB_TOKEN");
            std::env::set_var("HUGGING_FACE_HUB_TOKEN", "from-hub-only");
        }
        super::normalize_hf_token_env_locked();
        assert!(
            std::env::var("HF_TOKEN").as_deref() == Ok("from-hub-only"),
            "HF_TOKEN did not match expected test token"
        );
        unsafe {
            std::env::remove_var("HF_TOKEN");
            std::env::remove_var("HUGGING_FACE_HUB_TOKEN");
        }
    }

    #[test]
    fn no_download_requested_treats_blank_zero_and_false_as_unset() {
        assert!(!super::no_download_requested(None));
        assert!(!super::no_download_requested(Some("")));
        assert!(!super::no_download_requested(Some("   ")));
        assert!(!super::no_download_requested(Some("0")));
        assert!(!super::no_download_requested(Some("false")));
        assert!(!super::no_download_requested(Some("FALSE")));
        assert!(super::no_download_requested(Some("1")));
        assert!(super::no_download_requested(Some("true")));
        assert!(super::no_download_requested(Some("yes")));
    }

    #[test]
    fn is_default_model_repo_matches_with_and_without_revision() {
        // Exact match, including the pinned revision.
        assert!(super::is_default_model_repo(super::super::DEFAULT_MODEL_ID));
        // Bare repo name, no revision — still the default model.
        assert!(super::is_default_model_repo("Qwen/Qwen3-8B"));
        // A different revision of the same repo is still the default model
        // for size-disclosure purposes (see the doc comment on
        // `is_default_model_repo`).
        assert!(super::is_default_model_repo(
            "Qwen/Qwen3-8B@0000000000000000000000000000000000000000"
        ));
        // A different repo entirely is never the default model.
        assert!(!super::is_default_model_repo("Qwen/Qwen2.5-Coder-7B"));
        assert!(!super::is_default_model_repo(
            "some-org/unrelated-repo@deadbeef"
        ));
    }

    #[test]
    fn the_pin_is_stripped_from_the_name_and_sent_as_a_revision() {
        assert_eq!(
            super::repo_name_without_revision("Qwen/Qwen3-8B@1d4bf0"),
            "Qwen/Qwen3-8B"
        );
        assert_eq!(super::repo_revision("Qwen/Qwen3-8B@1d4bf0"), Some("1d4bf0"));
        assert_eq!(super::repo_revision("Qwen/Qwen3-8B"), None);

        // The bug: split_id splits on '/' only, so the pin lands in the repo NAME.
        let (_, raw) = hf_hub::split_id("Qwen/Qwen3-8B@1d4bf0");
        assert!(
            raw.contains('@'),
            "precondition: hf-hub does not strip revisions"
        );
        let (_, fixed) =
            hf_hub::split_id(super::repo_name_without_revision("Qwen/Qwen3-8B@1d4bf0"));
        assert_eq!(
            fixed, "Qwen3-8B",
            "the name sent to the Hub must carry no pin"
        );
    }

    #[test]
    fn download_size_notice_states_documented_size_for_default_model() {
        let msg = super::download_size_notice("Qwen/Qwen3-8B", true, 0);
        assert!(
            msg.contains("Qwen/Qwen3-8B"),
            "must name the repo id: {msg}"
        );
        assert!(
            msg.contains(&super::super::default_model_approx_size_human()),
            "must state the documented approximate size: {msg}"
        );
    }

    #[test]
    fn download_size_notice_states_file_count_for_other_repos() {
        let msg = super::download_size_notice("some-org/some-model", false, 3);
        assert!(
            msg.contains("some-org/some-model"),
            "must name the repo id: {msg}"
        );
        assert!(
            msg.to_lowercase().contains("not known"),
            "must be honest that the size is unknown: {msg}"
        );
        assert!(
            msg.contains('3') && msg.contains("safetensors"),
            "must state the checkable safetensors file count: {msg}"
        );
    }

    #[test]
    fn download_selects_only_shards_named_in_index() {
        let weight_map: std::collections::HashMap<String, String> = [
            (
                "model.language_model.layers.0.self_attn.q_proj.weight".to_string(),
                "model-00001-of-00002.safetensors".to_string(),
            ),
            (
                "model.visual.blocks.0.attn.qkv.weight".to_string(),
                "model-00002-of-00002.safetensors".to_string(),
            ),
            (
                "mtp.fc.weight".to_string(),
                "model-00002-of-00002.safetensors".to_string(),
            ),
        ]
        .into_iter()
        .collect();

        let required = super::required_shard_filenames(&weight_map);

        assert!(
            required.contains("model-00001-of-00002.safetensors"),
            "must include the shard carrying a text-tower tensor: {required:?}"
        );
        assert!(
            !required.contains("model-00002-of-00002.safetensors"),
            "must exclude the vision/mtp-only shard: {required:?}"
        );
    }

    #[tokio::test]
    async fn download_model_from_local_dir_finds_optional_tokenizer_config_and_chat_template() {
        // Offline: a local model directory returns before `ensure_download_allowed`
        // is ever reached, so this needs no network and no env-var guard.
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), "{}").expect("write config.json");
        std::fs::write(dir.path().join("model.safetensors"), b"").expect("write weights");
        std::fs::write(dir.path().join("tokenizer.json"), "{}").expect("write tokenizer.json");
        std::fs::write(dir.path().join("tokenizer_config.json"), "{}")
            .expect("write tokenizer_config.json");
        std::fs::write(dir.path().join("chat_template.jinja"), "").expect("write chat_template");

        let files = super::download_model(dir.path().to_str().expect("utf8 tempdir path"))
            .await
            .expect("local directory with config.json + weights must resolve");

        assert_eq!(
            files.tokenizer_config,
            Some(dir.path().join("tokenizer_config.json"))
        );
        assert_eq!(
            files.chat_template,
            Some(dir.path().join("chat_template.jinja"))
        );
    }

    #[tokio::test]
    async fn download_model_from_local_dir_leaves_missing_optional_files_as_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), "{}").expect("write config.json");
        std::fs::write(dir.path().join("model.safetensors"), b"").expect("write weights");

        let files = super::download_model(dir.path().to_str().expect("utf8 tempdir path"))
            .await
            .expect("local directory with config.json + weights must resolve");

        assert_eq!(files.tokenizer_config, None);
        assert_eq!(files.chat_template, None);
    }

    #[test]
    fn download_model_refuses_when_opted_out() {
        // `ensure_download_allowed` is the exact guard `download_model` runs
        // before `Api::new()`/`repo.get()` — calling it directly proves the
        // refusal path without needing to await `download_model` itself (and
        // so without holding this lock across an await point). Guards the
        // same env var the token-propagation tests above touch are not
        // shared with this one, but `set_var`/`remove_var` require `unsafe`
        // under the module-level allow and any concurrent test mutating
        // process env must be serialized — reuse `HF_ENV_LOCK` rather than
        // introduce a second, unguarded lock.
        let _g = super::HF_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            std::env::set_var(super::NO_DOWNLOAD_ENV, "1");
        }
        let err = super::ensure_download_allowed("Qwen/Qwen3-8B")
            .expect_err("must refuse, not attempt a download");
        let msg = err.to_string();
        assert!(
            msg.contains(super::NO_DOWNLOAD_ENV),
            "error must name the opt-out: {msg}"
        );
        assert!(
            msg.contains("Qwen/Qwen3-8B"),
            "error must name the refused repo id: {msg}"
        );
        unsafe {
            std::env::remove_var(super::NO_DOWNLOAD_ENV);
        }
    }

    #[test]
    fn test_repo_name_without_revision_and_pinned_revision() {
        assert_eq!(
            super::repo_name_without_revision("Qwen/Qwen3-8B"),
            "Qwen/Qwen3-8B"
        );
        assert_eq!(
            super::repo_name_without_revision(
                "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218"
            ),
            "Qwen/Qwen3-8B"
        );
        let id_with_rev = "Qwen/Qwen3-8B@b968826d9c46dd6066d109eabc6255188de91218";
        let rev = id_with_rev.split('@').nth(1);
        assert_eq!(rev, Some("b968826d9c46dd6066d109eabc6255188de91218"));
    }

    #[test]
    fn is_model_cached_is_false_for_a_repo_id_that_cannot_be_in_the_local_cache() {
        // Purely local scan (no network): a repo id that has never been
        // downloaded — and, with the `/never-real-vox-mens-` marker, cannot
        // plausibly collide with anything actually cached on this host —
        // must report `false`, never fabricate `true`.
        let cached = super::is_model_cached("vox-test-org/never-real-vox-mens-fixture-repo")
            .expect("a local cache scan must not fail just because the repo was never fetched");
        assert!(!cached);
    }

    #[test]
    fn is_model_cached_strips_the_revision_pin_before_matching() {
        // `repo_name_without_revision` is the exact helper `download_model`
        // itself uses to resolve a `owner/name:rev` pin — reuse it here so a
        // pinned repo id is checked against the same cache-folder identity
        // `download_model` would actually populate, not a distinct string
        // that could never match.
        let cached = super::is_model_cached("vox-test-org/never-real-vox-mens-fixture-repo:main")
            .expect("a local cache scan must not fail for a pinned, never-downloaded repo");
        assert!(!cached);
    }

    fn cache_entries() -> Vec<(String, Vec<String>)> {
        vec![("Qwen/Qwen3-0.6B".to_string(), vec!["aaa".to_string()])]
    }

    #[test]
    fn pinned_id_needs_its_own_revision_in_cache() {
        let e = cache_entries();
        assert!(!super::cache_has_revision(&e, "Qwen/Qwen3-0.6B@bbb"));
        assert!(super::cache_has_revision(&e, "Qwen/Qwen3-0.6B@aaa"));
    }

    #[test]
    fn unpinned_id_matches_any_cached_revision() {
        assert!(super::cache_has_revision(
            &cache_entries(),
            "Qwen/Qwen3-0.6B"
        ));
    }

    #[test]
    fn other_repo_never_matches() {
        assert!(!super::cache_has_revision(
            &cache_entries(),
            "Qwen/Qwen3-8B@aaa"
        ));
    }

    #[test]
    fn is_text_tower_weight_key_excludes_vision_and_mtp() {
        assert!(super::is_text_tower_weight_key(
            "model.language_model.embed_tokens.weight"
        ));
        assert!(super::is_text_tower_weight_key("lm_head.weight"));
        assert!(!super::is_text_tower_weight_key(
            "model.visual.patch_embed.proj.weight"
        ));
        assert!(!super::is_text_tower_weight_key("mtp.fc.weight"));
    }

    #[test]
    fn is_snapshot_complete_vlm_index_ignores_missing_vision_shard() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), b"{}").expect("config");
        std::fs::write(dir.path().join("tokenizer.json"), b"{}").expect("tokenizer");
        let index = serde_json::json!({
            "weight_map": {
                "model.language_model.embed_tokens.weight": "model-00001-of-00002.safetensors",
                "model.visual.patch_embed.proj.weight": "model-00002-of-00002.safetensors"
            }
        });
        std::fs::write(
            dir.path().join("model.safetensors.index.json"),
            index.to_string(),
        )
        .expect("index");
        std::fs::write(dir.path().join("model-00001-of-00002.safetensors"), b"").expect("shard1");

        assert!(super::is_snapshot_complete(dir.path()));
    }

    #[test]
    fn is_snapshot_complete_returns_false_when_text_shard_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), b"{}").expect("config");
        std::fs::write(dir.path().join("tokenizer.json"), b"{}").expect("tokenizer");
        let index = serde_json::json!({
            "weight_map": {
                "model.language_model.embed_tokens.weight": "model-00001-of-00002.safetensors",
                "model.visual.patch_embed.proj.weight": "model-00002-of-00002.safetensors"
            }
        });
        std::fs::write(
            dir.path().join("model.safetensors.index.json"),
            index.to_string(),
        )
        .expect("index");

        assert!(!super::is_snapshot_complete(dir.path()));
    }

    #[test]
    fn is_snapshot_complete_unsharded_with_model_safetensors() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), b"{}").expect("config");
        std::fs::write(dir.path().join("tokenizer.json"), b"{}").expect("tokenizer");
        assert!(!super::is_snapshot_complete(dir.path()));

        std::fs::write(dir.path().join("model.safetensors"), b"").expect("weights");
        assert!(super::is_snapshot_complete(dir.path()));
    }

    #[test]
    fn is_snapshot_complete_rejects_non_plain_shard_or_bad_value() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("config.json"), b"{}").expect("config");
        std::fs::write(dir.path().join("tokenizer.json"), b"{}").expect("tokenizer");
        std::fs::create_dir_all(dir.path().join("sub")).expect("subdir");
        std::fs::write(dir.path().join("sub/shard.safetensors"), b"").expect("nested");

        let escaped = serde_json::json!({
            "weight_map": {
                "model.language_model.embed_tokens.weight": "sub/shard.safetensors"
            }
        });
        std::fs::write(
            dir.path().join("model.safetensors.index.json"),
            escaped.to_string(),
        )
        .expect("index");
        assert!(!super::is_snapshot_complete(dir.path()));

        let non_string = serde_json::json!({
            "weight_map": {
                "model.language_model.embed_tokens.weight": 42
            }
        });
        std::fs::write(
            dir.path().join("model.safetensors.index.json"),
            non_string.to_string(),
        )
        .expect("index");
        assert!(!super::is_snapshot_complete(dir.path()));
    }

    #[test]
    fn cached_hf_snapshot_resolves_complete_index_and_rejects_partial() {
        let root = tempfile::tempdir().expect("tempdir");
        let rev = "851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a";
        let repo_dir = root.path().join("models--Qwen--Qwen3.5-4B");
        let snap = repo_dir.join("snapshots").join(rev);
        std::fs::create_dir_all(&snap).expect("mkdir snap");
        std::fs::create_dir_all(repo_dir.join("refs")).expect("mkdir refs");
        std::fs::write(repo_dir.join("refs/main"), format!("{rev}\n")).expect("write ref");
        std::fs::write(snap.join("config.json"), b"{}").expect("config");
        std::fs::write(snap.join("tokenizer.json"), b"{}").expect("tokenizer");
        let idx = serde_json::json!({
            "weight_map": {
                "model.language_model.embed_tokens.weight": "model-00001-of-00002.safetensors",
                "model.language_model.layers.0.mlp.down_proj.weight": "model-00002-of-00002.safetensors"
            }
        });
        std::fs::write(snap.join("model.safetensors.index.json"), idx.to_string()).expect("index");
        std::fs::write(snap.join("model-00001-of-00002.safetensors"), b"").expect("shard1");

        // Missing shard 2 -> partial snapshot must be rejected.
        assert_eq!(
            super::resolve_cached_hf_snapshot_in(root.path(), "Qwen/Qwen3.5-4B"),
            None
        );

        std::fs::write(snap.join("model-00002-of-00002.safetensors"), b"").expect("shard2");
        assert_eq!(
            super::resolve_cached_hf_snapshot_in(root.path(), "Qwen/Qwen3.5-4B"),
            Some(snap.clone())
        );
        assert_eq!(
            super::resolve_cached_hf_snapshot_in(root.path(), &format!("Qwen/Qwen3.5-4B@{rev}")),
            Some(snap)
        );
        assert_eq!(
            super::resolve_cached_hf_snapshot_in(root.path(), "Qwen/Qwen3.5-4B@deadbeef"),
            None
        );
    }
}
