//! Cross-platform path and directory resolution.
//!
//! Single source of truth for VOX_DATA_DIR, VOX_USER_ID, and platform data dirs.
//! Precedence: env vars > platform defaults.

use std::path::{Path, PathBuf};

/// Application directory name under the base data dir.
pub const APP_DIR_NAME: &str = "vox";
/// Default database filename.
pub const DEFAULT_DB_FILENAME: &str = "vox.db";
/// Subdirectory under `<data_dir>` holding per-account directories and `index.toml`.
pub const ACCOUNTS_DIR_NAME: &str = "accounts";
/// Account registry filename under `<data_dir>/accounts/`.
pub const ACCOUNTS_INDEX_FILENAME: &str = "index.toml";
/// Per-account preferences filename under `<data_dir>/accounts/<id>/`.
pub const ACCOUNT_PREFS_FILENAME: &str = "prefs.json";

#[derive(Debug, serde::Deserialize)]
struct MinimalAccountIndex {
    active_account: Option<String>,
    #[serde(default)]
    accounts: Vec<MinimalAccountEntry>,
}

#[derive(Debug, serde::Deserialize)]
struct MinimalAccountEntry {
    id: String,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    in_place_db: bool,
}

/// Validate an account identifier so it can never traverse outside `<data_dir>/accounts/`.
pub fn is_valid_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Accounts root under a given data dir (`<data_dir>/accounts`).
pub fn accounts_dir_in(data_dir: &Path) -> PathBuf {
    data_dir.join(ACCOUNTS_DIR_NAME)
}

/// Account index path under a given data dir (`<data_dir>/accounts/index.toml`).
pub fn accounts_index_path_in(data_dir: &Path) -> PathBuf {
    accounts_dir_in(data_dir).join(ACCOUNTS_INDEX_FILENAME)
}

/// Account-scoped directory (`<data_dir>/accounts/<account_id>`), or `None` if `account_id` is invalid.
pub fn account_dir_in(data_dir: &Path, account_id: &str) -> Option<PathBuf> {
    if !is_valid_account_id(account_id) {
        return None;
    }
    Some(accounts_dir_in(data_dir).join(account_id))
}

/// Resolve the database path for an account under `data_dir`.
///
/// The first adopted local profile uses `in_place_db = true` (`<data_dir>/vox.db`).
/// Additional accounts use `<data_dir>/accounts/<account_id>/vox.db`.
pub fn account_db_path_in(data_dir: &Path, account_id: &str, in_place_db: bool) -> Option<PathBuf> {
    if !is_valid_account_id(account_id) {
        return None;
    }
    if in_place_db {
        Some(data_dir.join(DEFAULT_DB_FILENAME))
    } else {
        Some(
            accounts_dir_in(data_dir)
                .join(account_id)
                .join(DEFAULT_DB_FILENAME),
        )
    }
}

/// Per-account preferences JSON path (`<data_dir>/accounts/<account_id>/prefs.json`).
pub fn account_prefs_path_in(data_dir: &Path, account_id: &str) -> Option<PathBuf> {
    account_dir_in(data_dir, account_id).map(|d| d.join(ACCOUNT_PREFS_FILENAME))
}

/// Resolve `(active_account_id, in_place_db)` from `accounts/index.toml` and optional `VOX_ACCOUNT` override.
pub fn resolve_active_account_in(
    data_dir: &Path,
    env_override: Option<&str>,
) -> Option<(String, bool)> {
    let index_path = accounts_index_path_in(data_dir);
    let parsed: Option<MinimalAccountIndex> = std::fs::read_to_string(&index_path)
        .ok()
        .and_then(|raw| toml::from_str(&raw).ok());

    if let Some(raw_override) = env_override {
        let trimmed = raw_override.trim();
        if !trimmed.is_empty() {
            if let Some(ref idx) = parsed
                && let Some(found) = idx.accounts.iter().find(|entry| {
                    entry.id == trimmed
                        || entry
                            .handle
                            .as_deref()
                            .is_some_and(|h| h.eq_ignore_ascii_case(trimmed))
                })
                && is_valid_account_id(&found.id)
            {
                return Some((found.id.clone(), found.in_place_db));
            }
            if is_valid_account_id(trimmed) {
                return Some((trimmed.to_string(), false));
            }
            return None;
        }
    }

    let idx = parsed?;
    let active_id = idx.active_account.filter(|id| is_valid_account_id(id))?;
    let in_place = idx
        .accounts
        .iter()
        .find(|e| e.id == active_id)
        .is_some_and(|e| e.in_place_db);
    Some((active_id, in_place))
}

/// Resolve the default database path for `data_dir`, honoring `accounts/index.toml` and `VOX_ACCOUNT`.
pub fn resolve_default_db_path_in(data_dir: &Path, env_override: Option<&str>) -> PathBuf {
    if let Some((account_id, in_place)) = resolve_active_account_in(data_dir, env_override)
        && let Some(path) = account_db_path_in(data_dir, &account_id, in_place)
    {
        return path;
    }
    data_dir.join(DEFAULT_DB_FILENAME)
}

/// Resolve the Vox data directory. Env `VOX_DATA_DIR` overrides; else platform default.
pub fn data_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("VOX_DATA_DIR")
        && !dir.is_empty()
    {
        let path = PathBuf::from(dir);
        std::fs::create_dir_all(&path).ok();
        return Some(path);
    }
    let base = platform_data_dir()?;
    let path = base.join(APP_DIR_NAME);
    std::fs::create_dir_all(&path).ok();
    Some(path)
}

/// Named Chromium profile roots (`{id}/` + `consents.json`).
///
/// `VOX_BROWSER_PROFILES_DIR` overrides; otherwise `<data_dir>/browser-profiles`.
/// This is user data, not a Tier D cache.
pub fn browser_profiles_dir() -> PathBuf {
    resolve_browser_profiles_dir(
        std::env::var("VOX_BROWSER_PROFILES_DIR").ok().as_deref(),
        data_dir(),
    )
}

fn resolve_browser_profiles_dir(override_dir: Option<&str>, data: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = override_dir
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    data.unwrap_or_else(|| std::env::temp_dir().join("vox"))
        .join("browser-profiles")
}

/// Tier D cache leaf for browser viewport/screencast frames.
pub const BROWSER_FRAMES_CACHE_LEAF: &str = "browser-frames";

/// Resolve the Vox cache directory. Env `VOX_CACHE_DIR` overrides; else platform default.
pub fn cache_dir() -> PathBuf {
    let override_dir = std::env::var("VOX_CACHE_DIR").ok();
    resolve_cache_dir(override_dir.as_deref(), platform_cache_dir())
}

fn resolve_cache_dir(override_dir: Option<&str>, platform: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = override_dir
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    platform
        .unwrap_or_else(|| std::env::temp_dir().join("vox-cache"))
        .join(APP_DIR_NAME)
}

pub fn browser_frames_cache_dir() -> PathBuf {
    cache_dir().join(BROWSER_FRAMES_CACHE_LEAF)
}

/// True iff both sides canonicalize and `candidate` is under `root`.
///
/// Either canonicalize failure is a reject (no raw-path fallback). Uses
/// `strip_prefix`, not `Path::starts_with`, so a sibling such as
/// `profiles-evil` is not treated as inside `profiles`.
pub fn path_is_under(root: &Path, candidate: &Path) -> bool {
    let Ok(root_cmp) = std::fs::canonicalize(root) else {
        return false;
    };
    let Ok(cand_cmp) = std::fs::canonicalize(candidate) else {
        return false;
    };
    cand_cmp.strip_prefix(&root_cmp).is_ok()
}

pub fn cookie_import_path_ok(root: &Path, candidate: &Path) -> bool {
    path_is_under(root, candidate)
}

fn platform_cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
    #[cfg(target_os = "macos")]
    return Some(user_home_dir().join("Library").join("Caches"));
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg));
        }
        Some(user_home_dir().join(".cache"))
    }
}

/// Accounts root (`<data_dir>/accounts`).
pub fn accounts_dir() -> Option<PathBuf> {
    data_dir().map(|d| accounts_dir_in(&d))
}

/// Accounts registry file (`<data_dir>/accounts/index.toml`).
pub fn accounts_index_path() -> Option<PathBuf> {
    data_dir().map(|d| accounts_index_path_in(&d))
}

/// Active account ID from `VOX_ACCOUNT` or `<data_dir>/accounts/index.toml`.
pub fn active_account_id() -> Option<String> {
    let data = data_dir()?;
    let env_override = std::env::var("VOX_ACCOUNT").ok();
    resolve_active_account_in(&data, env_override.as_deref()).map(|(id, _)| id)
}

/// Account-scoped directory under `<data_dir>/accounts/<account_id>`.
pub fn account_dir(account_id: &str) -> Option<PathBuf> {
    data_dir().and_then(|d| account_dir_in(&d, account_id))
}

/// Per-account preferences JSON file path (`<data_dir>/accounts/<account_id>/prefs.json`).
pub fn account_prefs_path(account_id: &str) -> Option<PathBuf> {
    data_dir().and_then(|d| account_prefs_path_in(&d, account_id))
}

/// Default database path: account-scoped when an account is active, else `<data_dir>/vox.db`.
pub fn default_db_path() -> Option<PathBuf> {
    let data = data_dir()?;
    let env_override = std::env::var("VOX_ACCOUNT").ok();
    Some(resolve_default_db_path_in(&data, env_override.as_deref()))
}

/// State directory for durable objects: `<data_dir>/state/`.
pub fn state_dir() -> Option<PathBuf> {
    data_dir().map(|d| {
        let p = d.join("state");
        std::fs::create_dir_all(&p).ok();
        p
    })
}

/// Config directory: `<data_dir>/config/`.
pub fn config_dir() -> Option<PathBuf> {
    data_dir().map(|d| {
        let p = d.join("config");
        std::fs::create_dir_all(&p).ok();
        p
    })
}

/// Skill discovery roots, highest precedence first.
///
/// `.vox/skills` is Vox-native; `.cursor/skills` is the Cursor IDE convention;
/// `.agents/skills` is the vendor-neutral
/// [agentskills.io](https://agentskills.io) convention (Codex, Cursor, Copilot,
/// Amp); `.claude/skills` is the most widely honored compatibility path.
/// Workspace beats user-home. On id collision, callers install first-root-wins.
///
/// `assets/skills` (last) holds Apache-2.0 vendored skills shipped with the
/// Vox source tree. It is shadowed by every interop root so workspace or user
/// skills always win.
pub fn skill_search_roots(workspace_root: &Path) -> Vec<PathBuf> {
    const SUBDIRS: [&str; 4] = [
        REPO_SKILLS_DIR,
        ".cursor/skills",
        ".agents/skills",
        ".claude/skills",
    ];
    let mut roots: Vec<PathBuf> = SUBDIRS.iter().map(|d| workspace_root.join(d)).collect();
    if let Some(home) = dirs::home_dir() {
        roots.extend(SUBDIRS.iter().map(|d| home.join(d)));
    }
    // Lowest precedence: vendored Apache-2.0 skills bundled with the repo.
    roots.push(workspace_root.join("assets/skills"));
    roots
}

/// Current user id for local usage. Env `VOX_USER_ID` or platform username or `"local-user"`.
pub fn local_user_id() -> String {
    if let Ok(id) = std::env::var("VOX_USER_ID")
        && !id.is_empty()
    {
        return id;
    }
    #[cfg(target_os = "windows")]
    if let Ok(user) = std::env::var("USERNAME")
        && !user.is_empty()
    {
        return user;
    }
    #[cfg(not(target_os = "windows"))]
    if let Ok(user) = std::env::var("USER")
        && !user.is_empty()
    {
        return user;
    }
    "local-user".to_string()
}

fn platform_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    return std::env::var("APPDATA").ok().map(PathBuf::from);

    #[cfg(target_os = "macos")]
    return Some(user_home_dir().join("Library").join("Application Support"));

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg));
        }
        Some(user_home_dir().join(".local").join("share"))
    }
}

/// Best-effort user home (`HOME`, `USERPROFILE`, or `HOMEDRIVE`+`HOMEPATH`; else `.`).
pub fn user_home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(h) = std::env::var("USERPROFILE")
            && !h.is_empty()
        {
            return PathBuf::from(h);
        }
        if let (Ok(drive), Ok(path)) = (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
            let p = format!("{drive}{path}");
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
        PathBuf::from(".")
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

/// Env var overriding the root that [`dot_vox_user_dir`] resolves under.
///
/// Named without a `VOX_` prefix (unlike the env var it names) so the
/// `config-registry-parity` gate's `VOX_[A-Z0-9_]+` scan doesn't pick up this
/// identifier as a second, phantom knob distinct from the real `VOX_HOME`
/// string literal it holds.
pub const HOME_OVERRIDE_ENV_VAR: &str = "VOX_HOME";

/// `~/.vox` under [`user_home_dir`] (CLI script cache, etc.) — or `$VOX_HOME` when set.
///
/// Precedence matches [`data_dir`]: `VOX_HOME` wins when set and non-blank, otherwise
/// the platform default (`<home>/.vox`). An empty or whitespace-only value falls back
/// to the default rather than resolving to, say, the current directory. A relative
/// value is used exactly as given — resolved against whatever the process's current
/// directory is wherever the returned path is later joined or opened, not against
/// `home` — because canonicalizing it here would silently change behavior the caller
/// cannot see by inspecting the returned path.
///
/// Unlike [`data_dir`], this does **not** create the directory: every call site under
/// this root (`script_cache_dir` and its callers in `vox-cli`) already calls
/// `create_dir_all` itself before writing, so creating it here too would just be a
/// redundant syscall on every resolution, including read-only ones (e.g. doctor
/// checks that only want to know where the directory *would* be).
///
/// ## Known partial relocation (by design, not an oversight)
///
/// This is one of at least two independent `~/.vox` resolvers in the tree, and
/// `VOX_HOME` only relocates the consumers that go through this function:
///
/// - `crates/vox-secrets/src/sources/auth_json.rs::vox_dir()` builds `$HOME/.vox`
///   itself and does **not** consult `VOX_HOME`. In particular, **the vault's
///   fallback master key (`~/.vox/.vox-master-key`) stays under `$HOME/.vox`
///   regardless of `VOX_HOME`** — that file is 32 unrecoverable bytes, so relocating
///   it (or teaching that resolver to honour this env var) is deliberately out of
///   scope here.
/// - Roughly thirty other home-relative `.vox` joins exist across `crates/voxup/`,
///   `crates/vox-cli/`, `crates/vox-gui/`, `crates/vox-cli-core/`,
///   `crates/vox-runtime/`, and `crates/vox-plugin-host/`, each owned by its own work
///   stream and not migrated by this change.
///
/// So setting `VOX_HOME` relocates the script cache (and anything else built on this
/// function) but leaves the secrets vault and the other resolvers above pointed at
/// `$HOME/.vox`. That is accepted, not silent: this doc comment is the record of it.
///
/// **"Anything else built on this function" includes `vox mesh`'s identity key
/// and trust list** (`crates/vox-ml-cli/src/commands/mesh_cli.rs::key_path`/
/// `trust_path`), which is a materially different case from a cache: a cache
/// regenerating at a new location is expected and harmless, but an identity
/// key and a peer trust list do not "regenerate" — pointing `VOX_HOME`
/// somewhere new after already pairing mesh peers finds no existing
/// `mesh.key`/`mesh_trust.json` there, mints a fresh `EndpointId`, and starts
/// with an empty trust list, with no peer or file deleted anywhere. Calling
/// out this specific consequence here (not just "anything else") is
/// deliberate: a cache miss and a trust-relationship reset read very
/// differently to a user even though both are the same underlying mechanism.
pub fn dot_vox_user_dir() -> PathBuf {
    resolve_dot_vox_user_dir(
        std::env::var(HOME_OVERRIDE_ENV_VAR).ok().as_deref(),
        &user_home_dir(),
    )
}

/// Pure resolver behind [`dot_vox_user_dir`]: takes the raw `VOX_HOME` env value and
/// the resolved home dir as arguments so tests need neither `unsafe` env mutation
/// (required to set process env under edition 2024) nor a real `$HOME`.
fn resolve_dot_vox_user_dir(vox_home: Option<&str>, home: &Path) -> PathBuf {
    match vox_home {
        Some(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => home.join(".vox"),
    }
}

#[cfg(test)]
mod dot_vox_user_dir_tests {
    use super::*;

    #[test]
    fn unset_falls_back_to_home_dot_vox() {
        let home = Path::new("/home/alice");
        assert_eq!(resolve_dot_vox_user_dir(None, home), home.join(".vox"));
    }

    #[test]
    fn set_to_absolute_path_is_used_exactly() {
        let home = Path::new("/home/alice");
        assert_eq!(
            resolve_dot_vox_user_dir(Some("/mnt/vox-home"), home),
            PathBuf::from("/mnt/vox-home")
        );
    }

    #[test]
    fn empty_value_falls_back_to_default() {
        let home = Path::new("/home/alice");
        assert_eq!(resolve_dot_vox_user_dir(Some(""), home), home.join(".vox"));
    }

    #[test]
    fn whitespace_only_value_falls_back_to_default() {
        let home = Path::new("/home/alice");
        assert_eq!(
            resolve_dot_vox_user_dir(Some("   \t"), home),
            home.join(".vox")
        );
    }

    #[test]
    fn relative_value_is_used_as_given() {
        // Documented choice: a relative VOX_HOME is not resolved against `home` or
        // canonicalized here — it is returned exactly as given, to be interpreted
        // wherever it is later joined or opened (typically against the process cwd).
        let home = Path::new("/home/alice");
        assert_eq!(
            resolve_dot_vox_user_dir(Some("relative/vox-home"), home),
            PathBuf::from("relative/vox-home")
        );
    }

    #[test]
    fn script_cache_dir_follows_the_vox_home_root() {
        let home = Path::new("/home/alice");
        let root = resolve_dot_vox_user_dir(Some("/mnt/vox-home"), home);
        assert_eq!(
            root.join("script-cache"),
            PathBuf::from("/mnt/vox-home/script-cache")
        );
        assert_eq!(
            root.join("script-cache-wasi"),
            PathBuf::from("/mnt/vox-home/script-cache-wasi")
        );
    }

    #[test]
    fn browser_profiles_dir_uses_override_env() {
        // Explicit override arg avoids edition-2024 `set_var` (same style as
        // `resolve_dot_vox_user_dir`). Empty override falls back under data_dir.
        let override_dir = PathBuf::from("/tmp/vox-browser-profiles-override");
        assert_eq!(
            resolve_browser_profiles_dir(Some(override_dir.to_str().unwrap()), None),
            override_dir
        );
        let data = PathBuf::from("/data/vox");
        assert_eq!(
            resolve_browser_profiles_dir(None, Some(data.clone())),
            data.join("browser-profiles")
        );
        assert_eq!(
            resolve_browser_profiles_dir(Some(""), Some(data.clone())),
            data.join("browser-profiles")
        );
    }

    #[test]
    fn cache_dir_honors_vox_cache_dir() {
        let tmp = std::env::temp_dir().join(format!("vox-cache-test-{}", std::process::id()));
        let got = resolve_cache_dir(tmp.to_str(), Some(PathBuf::from("/ignored")));
        assert_eq!(got, tmp);
        assert_eq!(
            got.join(BROWSER_FRAMES_CACHE_LEAF),
            tmp.join("browser-frames")
        );
    }

    #[test]
    fn cookie_import_path_ok_rejects_sibling_prefix() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = std::env::temp_dir().join(format!(
            "vox-cookie-jail-config-{}-{nanos}",
            std::process::id()
        ));
        let root = tmp.join("profiles");
        let evil = tmp.join("profiles-evil");
        let allowed_dir = root.join("staging-1");
        std::fs::create_dir_all(&allowed_dir).expect("profiles/staging-1");
        std::fs::create_dir_all(&evil).expect("profiles-evil");
        let allowed = allowed_dir.join("cookies.json");
        let sibling = evil.join("cookies.json");
        std::fs::write(&allowed, b"[]").expect("write allowed cookies");
        std::fs::write(&sibling, b"[]").expect("write sibling cookies");
        assert!(cookie_import_path_ok(&root, &allowed));
        assert!(!cookie_import_path_ok(
            &root,
            &std::env::temp_dir().join("steal.json")
        ));
        assert!(!cookie_import_path_ok(&root, &sibling));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

/// The repository root containing `cwd`, found by walking up for `.git` or
/// `Vox.toml`. `None` when `cwd` is not inside a repository.
///
/// Exists so nothing has to reach for `current_dir()` when it means "this repo".
pub fn find_repo_root(start: &std::path::Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        if d.join(".git").exists() || d.join("Vox.toml").is_file() {
            return Some(d.to_path_buf());
        }
        dir = d.parent();
    }
    None
}

/// The `.vox` directory for repo-scoped state, anchored to the **repository
/// root** — never to the current working directory.
///
/// WHY THIS EXISTS. Several call sites used to build
/// `current_dir().join(".vox")`, so every `vox` invocation from a subdirectory
/// minted a fresh `.vox/` wherever the shell happened to be. Telemetry
/// initializes before command dispatch, so this fired on *every* command, and
/// two stray trees were found in one afternoon — one under
/// `crates/vox-cli/src/commands/diagnostics/doctor/`, one under
/// `docs/superpowers/plans/`. A stray `.vox` under `crates/` has previously
/// broken cargo outright, because the root manifest globs `crates/*`.
///
/// Falls back to `~/.vox` when not inside a repository, which is the correct
/// home for a user-scoped tool run from an arbitrary directory. It never
/// returns a bare-CWD path.
pub fn repo_dot_vox_dir() -> PathBuf {
    std::env::current_dir()
        .ok()
        .and_then(|cwd| find_repo_root(&cwd))
        .map(|root| root.join(".vox"))
        .unwrap_or_else(dot_vox_user_dir)
}

/// Script compilation cache under `~/.vox/script-cache` or `~/.vox/script-cache-wasi`.
pub fn script_cache_dir(wasi_target: bool) -> PathBuf {
    let name = if wasi_target {
        "script-cache-wasi"
    } else {
        "script-cache"
    };
    dot_vox_user_dir().join(name)
}

/// `.vox/cache/repos/<repository_id>` under a repository root (MCP index, orchestrator cache).
pub fn repo_tooling_cache_dir(repo_root: &Path, repository_id: &str) -> PathBuf {
    repo_root
        .join(".vox")
        .join("cache")
        .join("repos")
        .join(repository_id)
}

/// Memory shard directory under [`repo_tooling_cache_dir`].
pub fn repo_memory_cache_dir(repo_root: &Path, repository_id: &str) -> PathBuf {
    repo_tooling_cache_dir(repo_root, repository_id).join("memory")
}

/// Portable backend artifact lane metadata under `<repo_root>/.vox/backend-artifact/`
/// (SBOM and signing attestations before OCI promotion; see portability SSOT).
#[must_use]
pub fn repo_backend_artifact_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(".vox").join("backend-artifact")
}

/// SCIENTIA research mesh intake (orchestrator research broadcast → publisher scholarly pipeline).
///
/// Under `<repo_root>/.vox/scientia/research-mesh-intake/` — see `vox-publisher::research_mesh`.
#[must_use]
pub fn repo_scientia_research_mesh_intake_dir(repo_root: &Path) -> PathBuf {
    repo_root
        .join(".vox")
        .join("scientia")
        .join("research-mesh-intake")
}

/// Promoted SCIENTIA mesh ledger (JSONL) under `<repo_root>/.vox/scientia/research-mesh-promoted/`.
#[must_use]
pub fn repo_scientia_research_mesh_promoted_dir(repo_root: &Path) -> PathBuf {
    repo_root
        .join(".vox")
        .join("scientia")
        .join("research-mesh-promoted")
}

/// Basename for MCP session dirs (`.vox/sessions/<repository_id>` under repo root).
pub const MCP_SESSIONS_DIR_BASENAME: &str = ".vox/sessions";

// ─── repo-relative path string constants (consumed by globbers / config loaders) ───
//
// These are *raw path strings* — most callers should compose them via `PathBuf::join`,
// but globbers, manifest readers, and config keys need them as `&str`. Keeping them
// in one place lets `drift/vox-path-literal` flag stragglers.

/// `.vox/` repo subdirectory (root of all repo-scoped Vox state).
pub const REPO_DOT_VOX_DIR: &str = ".vox";
/// `.vox-cache` repo subdirectory (compiler / package cache).
pub const REPO_DOT_VOX_CACHE_DIR: &str = ".vox-cache";
/// `.vox/agents` glob — agent scope discovery.
pub const REPO_AGENTS_DIR: &str = ".vox/agents";
/// `.vox/agents/**` glob — recursive agent discovery.
pub const REPO_AGENTS_GLOB: &str = ".vox/agents/**";
/// `.vox/cache/` repo subdirectory.
pub const REPO_CACHE_DIR: &str = ".vox/cache";
/// `.vox/cache/ci-maps` — CI build/cycle/audit reports relocated out of `graphify-out/`.
pub const REPO_CI_MAPS_CACHE_DIR: &str = ".vox/cache/ci-maps";
/// `.vox/cache/graphify/<corpus_id>` — Tier D graphify map cache (see graphify SSOT).
pub const REPO_GRAPHIFY_CACHE_SUBDIR: &str = "graphify";

/// `.vox/cache/ci-maps` directory for non-Graphify CI reports (`DEP_CYCLES.md`, `build-bench`,
/// `crate_audit.json`, `edge_weights.json`, `rebuild_causes.json`).
#[must_use]
pub fn repo_ci_maps_cache_dir(repo_root: &Path) -> PathBuf {
    repo_root.join(".vox").join("cache").join("ci-maps")
}
/// `.vox/cache/` prefix (with trailing slash; for ignore-list prefix matching).
pub const REPO_CACHE_DIR_PREFIX: &str = ".vox/cache/";
/// `.vox/cache/drift` — drift-check cache root.
pub const REPO_DRIFT_CACHE_DIR: &str = ".vox/cache/drift";
/// `.vox/cache/drift/baseline.json` — drift-check baseline snapshot.
pub const REPO_DRIFT_BASELINE_FILE: &str = ".vox/cache/drift/baseline.json";
/// `.vox/models` directory — repo-local ML model fallback root.
pub const REPO_MODELS_DIR: &str = ".vox/models";
/// `.vox/memory` directory.
pub const REPO_MEMORY_DIR: &str = ".vox/memory";
/// `.vox/MEMORY.md` user-edited memory index.
pub const REPO_MEMORY_INDEX_FILE: &str = ".vox/MEMORY.md";
/// `.vox/ludus` ludus pack directory.
pub const REPO_LUDUS_DIR: &str = ".vox/ludus";
/// `.vox/ludus/lex-pack.toml` ludus manifest.
pub const REPO_LUDUS_PACK_FILE: &str = ".vox/ludus/lex-pack.toml";
/// `.vox/speech_lexicon.json` oratio lexicon override.
pub const REPO_SPEECH_LEXICON_FILE: &str = ".vox/speech_lexicon.json";
/// `.vox/toolchain-upgrade-rollback.json` repo upgrade rollback snapshot.
pub const REPO_TOOLCHAIN_ROLLBACK_FILE: &str = ".vox/toolchain-upgrade-rollback.json";
/// Project-level VOX.md memory file (agent memory for this repository).
pub const REPO_VOX_MD_FILE: &str = ".vox/VOX.md";

/// `.vox/skills` — repo-local Vox skill discovery root (highest precedence in skill search).
pub const REPO_SKILLS_DIR: &str = ".vox/skills";
/// `.vox/cache/vox-graph` — despite the name (a holdover from the pre-graphify code
/// graph), this is the **current** target for new corpus registrations: the runtime
/// overlay `graphify::REGISTERED_REL_PATH` (`.vox/cache/vox-graph/registered.v1.json`,
/// see [`REPO_VOX_GRAPH_REGISTERED_FILE`]) writes here, not to
/// [`REPO_GRAPHIFY_REGISTERED_FILE`]. Meanwhile the per-corpus graph *data* directories
/// (`repo_graphify_cache_dir` in `graphify.rs`, and every `graph_path` in
/// `contracts/retrieval/vox-graph-corpora.v1.yaml`) all still live under
/// `.vox/cache/graphify/<corpus_id>/`, i.e. [`REPO_GRAPHIFY_CACHE_SUBDIR`], not here.
/// So the "legacy" label on this constant and the "legacy" label on
/// [`REPO_GRAPHIFY_REGISTERED_FILE`] are inverted relative to which one new writes
/// actually go to for the registry overlay — this constant is the live one for that
/// one file. The migration between the two roots is not finished and this crate does
/// not attempt to finish it (see the module doc); this comment is the accurate map of
/// which surface uses which root today, not a description of an intended end state.
pub const REPO_VOX_GRAPH_CACHE_DIR: &str = ".vox/cache/vox-graph";
/// `.vox/cache/vox-graph/registered.v1.json` — the runtime corpus-registration overlay
/// `graphify::upsert_registered_corpus` writes to and `graphify::load_registered_corpora`
/// reads from first (falling back to [`REPO_GRAPHIFY_REGISTERED_FILE`] only if this is
/// absent). This is the currently-active overlay path, not the legacy one.
pub const REPO_VOX_GRAPH_REGISTERED_FILE: &str = ".vox/cache/vox-graph/registered.v1.json";
/// `.vox/cache/graphify/repo-code-graph` — Graphify repository code-graph corpus
/// directory. Graph *data* (`graph.json` + manifest) for every corpus in
/// `contracts/retrieval/vox-graph-corpora.v1.yaml` lives under this
/// `.vox/cache/graphify/` root regardless of which root the registry overlay above
/// uses — the two roots serve different files (graph data vs. registration overlay),
/// not two generations of the same file.
pub const REPO_GRAPHIFY_REPO_CODE_GRAPH_DIR: &str = ".vox/cache/graphify/repo-code-graph";
/// `.vox/cache/graphify/registered.v1.json` — one-release back-compat fallback for the
/// corpus-registration overlay (`graphify::LEGACY_REGISTERED_REL_PATH`). Despite the
/// non-"legacy" name of this Rust constant, this IS the legacy path: new registrations
/// go to [`REPO_VOX_GRAPH_REGISTERED_FILE`] instead, and this one is read only when
/// that path is absent.
pub const REPO_GRAPHIFY_REGISTERED_FILE: &str = ".vox/cache/graphify/registered.v1.json";
/// `.vox/cache/graphify/ext` — Graphify external-source corpus cache directory.
pub const REPO_GRAPHIFY_EXT_DIR: &str = ".vox/cache/graphify/ext";
/// `.vox/cache/graphify/ext/graph.json` — Graphify external-source graph file.
pub const REPO_GRAPHIFY_EXT_GRAPH_FILE: &str = ".vox/cache/graphify/ext/graph.json";
/// `.vox/cache/graphify/ext/.graphify_manifest.v1.json` — Graphify external-source manifest.
pub const REPO_GRAPHIFY_EXT_MANIFEST_FILE: &str =
    ".vox/cache/graphify/ext/.graphify_manifest.v1.json";
/// `.vox/cache/graphify/vox-gui-surface` — Graphify GUI surface corpus cache directory.
pub const REPO_GRAPHIFY_GUI_SURFACE_DIR: &str = ".vox/cache/graphify/vox-gui-surface";
/// `.vox/cache/graphify-src` — Graphify source-scan cache directory.
pub const REPO_GRAPHIFY_SRC_CACHE_DIR: &str = ".vox/cache/graphify-src";
/// `.vox/corpus/heal_pairs.jsonl` — MENS heal-pair training corpus (repo-local).
pub const REPO_CORPUS_HEAL_PAIRS_FILE: &str = ".vox/corpus/heal_pairs.jsonl";
/// `.vox/db/vox.db` — repo-scoped database path (distinct from the user data-dir DB).
pub const REPO_DB_PATH: &str = ".vox/db/vox.db";
/// `.vox/salvage/` prefix — local quarantined/salvaged scratch artifacts skipped by format/lint sweeps.
pub const REPO_SALVAGE_DIR_PREFIX: &str = ".vox/salvage/";
/// `.vox/python/pyproject.toml` — managed uv Python bridge project manifest.
pub const REPO_PYTHON_PYPROJECT_FILE: &str = ".vox/python/pyproject.toml";
/// `.vox/python/.venv/bin/python` — managed Posix uv virtualenv interpreter path.
pub const REPO_PYTHON_VENV_BIN: &str = ".vox/python/.venv/bin/python";

/// MCP session persistence: `.vox/sessions/<repository_id>` (relative to repository root).
pub fn mcp_sessions_dir(repository_id: &str) -> PathBuf {
    PathBuf::from(MCP_SESSIONS_DIR_BASENAME).join(repository_id)
}

/// Worktree isolation marker written by `scripts/worktree-setup.vox`.
pub const WORKTREE_SETUP_MARKER_REL: &str = ".vox/worktree-setup.marker";

/// KB auto-refresh and Tantivy isolation mode derived from git worktree layout and
/// [`WORKTREE_SETUP_MARKER_REL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeKbIsolationMode {
    /// Primary checkout (or non-worktree directory) without a worktree isolation marker.
    PrimaryCheckout,
    /// Secondary git worktree (`.git` file) missing `.vox/worktree-setup.marker`; auto-refresh
    /// skips so secondary worktrees never contend on live user home or `data_dir()`.
    UnstampedSecondaryWorktree,
    /// Stamped isolated worktree (`.vox/worktree-setup.marker` present); Tantivy writes under
    /// `<repo_root>/.vox/cache/kb/` and global `~/.vox/library` indexing is skipped.
    IsolatedWorktree,
}

/// Classify `repo_root` into [`WorktreeKbIsolationMode`] by checking `.git` (`gitdir:` worktree
/// target vs primary checkout / submodule) and [`WORKTREE_SETUP_MARKER_REL`].
#[must_use]
pub fn detect_worktree_kb_isolation(repo_root: &Path) -> WorktreeKbIsolationMode {
    let has_marker = repo_root.join(WORKTREE_SETUP_MARKER_REL).is_file();
    let dot_git = repo_root.join(".git");
    let is_secondary_worktree = if dot_git.is_file() {
        match std::fs::read_to_string(&dot_git) {
            Ok(content) => content
                .lines()
                .find_map(|line| {
                    line.trim()
                        .strip_prefix("gitdir:")
                        .map(|rest| rest.trim().replace('\\', "/"))
                })
                .is_some_and(|target| target.contains("/.git/worktrees/")),
            // Fail closed: an unreadable `.git` pointer file must never write to live user KB.
            Err(_) => true,
        }
    } else {
        false
    };
    if is_secondary_worktree {
        if has_marker {
            WorktreeKbIsolationMode::IsolatedWorktree
        } else {
            WorktreeKbIsolationMode::UnstampedSecondaryWorktree
        }
    } else if has_marker {
        WorktreeKbIsolationMode::IsolatedWorktree
    } else {
        WorktreeKbIsolationMode::PrimaryCheckout
    }
}

#[cfg(test)]
mod repo_path_tests {

    #[test]
    fn repo_dot_vox_dir_anchors_to_the_repo_root_not_the_cwd() {
        // Guards the bug that produced two stray .vox trees in one afternoon:
        // `current_dir().join(".vox")` minted one wherever the shell happened to
        // be, and telemetry runs before command dispatch, so it fired on every
        // invocation. A stray .vox under crates/ has broken cargo before, because
        // the root manifest globs crates/*.
        let tmp = std::env::temp_dir().join(format!("voxroot-{}", std::process::id()));
        let deep = tmp.join("crates").join("some-crate").join("src");
        std::fs::create_dir_all(&deep).expect("mkdir");
        std::fs::create_dir_all(tmp.join(".git")).expect("mkdir .git");

        let found = find_repo_root(&deep).expect("repo root must be found from a deep subdir");
        assert_eq!(
            std::fs::canonicalize(&found).unwrap(),
            std::fs::canonicalize(&tmp).unwrap(),
            "walking up from a subdirectory must find the repo root, not the subdirectory"
        );

        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn repo_dot_vox_dir_never_returns_a_bare_cwd_path() {
        // The fallback when outside a repository must be ~/.vox, never ".".
        let got = repo_dot_vox_dir();
        assert!(
            got.is_absolute(),
            "repo_dot_vox_dir must be absolute, got {got:?}"
        );
        assert_ne!(
            got,
            std::path::PathBuf::from(".").join(".vox"),
            "repo_dot_vox_dir must never fall back to a bare CWD path"
        );
    }
    use super::*;

    #[test]
    fn scientia_research_mesh_intake_is_under_dot_vox() {
        let p = repo_scientia_research_mesh_intake_dir(Path::new("/workspace/repo"));
        let s = p.to_string_lossy();
        assert!(
            s.contains(".vox") && s.contains("scientia") && s.contains("research-mesh-intake"),
            "{s}"
        );
    }

    #[test]
    fn scientia_research_mesh_promoted_is_under_dot_vox() {
        let p = repo_scientia_research_mesh_promoted_dir(Path::new("/workspace/repo"));
        let s = p.to_string_lossy();
        assert!(
            s.contains(".vox") && s.contains("scientia") && s.contains("research-mesh-promoted"),
            "{s}"
        );
    }

    #[test]
    fn skill_search_roots_orders_vox_then_agents_then_claude() {
        let ws = Path::new("/repo");
        let roots = skill_search_roots(ws);
        // Workspace roots come first (highest precedence), in canonical order.
        let rel: Vec<String> = roots
            .iter()
            .take(4)
            .map(|p| {
                p.strip_prefix(ws)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(
            rel,
            vec![
                ".vox/skills",
                ".cursor/skills",
                ".agents/skills",
                ".claude/skills",
            ],
        );
        // assets/skills is always the last (lowest-precedence) entry.
        assert_eq!(
            roots.last().unwrap().to_string_lossy().replace('\\', "/"),
            "/repo/assets/skills"
        );
        // User-home roots mirror the same order under the home dir, when present.
        if let Some(home) = dirs::home_dir() {
            assert_eq!(roots.len(), 9);
            assert_eq!(roots[4], home.join(".vox/skills"));
            assert_eq!(roots[5], home.join(".cursor/skills"));
            assert_eq!(roots[6], home.join(".agents/skills"));
            assert_eq!(roots[7], home.join(".claude/skills"));
        } else {
            assert_eq!(roots.len(), 5);
        }
    }

    #[test]
    fn account_db_path_resolution_respects_in_place_isolation_and_override() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = tmp.path();

        // 1. No index.toml -> <data_dir>/vox.db
        assert_eq!(
            resolve_default_db_path_in(root, None),
            root.join(DEFAULT_DB_FILENAME)
        );

        // 2. Active account with in_place_db = true -> <data_dir>/vox.db
        let accounts_dir = accounts_dir_in(root);
        std::fs::create_dir_all(&accounts_dir).expect("mkdir accounts");
        std::fs::write(
            accounts_index_path_in(root),
            r#"
active_account = "acc_local"

[[accounts]]
id = "acc_local"
handle = "local"
in_place_db = true

[[accounts]]
id = "acc_second"
handle = "alice"
in_place_db = false
"#,
        )
        .expect("write index");

        assert_eq!(
            resolve_default_db_path_in(root, None),
            root.join(DEFAULT_DB_FILENAME)
        );

        // 3. VOX_ACCOUNT override by handle -> isolated <data_dir>/accounts/acc_second/vox.db
        assert_eq!(
            resolve_default_db_path_in(root, Some("ALICE")),
            root.join("accounts")
                .join("acc_second")
                .join(DEFAULT_DB_FILENAME)
        );

        // 4. Switching active_account in index -> isolated path
        std::fs::write(
            accounts_index_path_in(root),
            r#"
active_account = "acc_second"

[[accounts]]
id = "acc_local"
handle = "local"
in_place_db = true

[[accounts]]
id = "acc_second"
handle = "alice"
in_place_db = false
"#,
        )
        .expect("rewrite index");
        assert_eq!(
            resolve_default_db_path_in(root, None),
            root.join("accounts")
                .join("acc_second")
                .join(DEFAULT_DB_FILENAME)
        );

        // 5. Path traversal IDs are rejected
        assert!(!is_valid_account_id("../evil"));
        assert!(!is_valid_account_id("a/b"));
        assert_eq!(account_dir_in(root, "../evil"), None);
    }

    #[test]
    fn detect_worktree_kb_isolation_distinguishes_primary_stamped_and_unstamped_worktrees() {
        let primary = tempfile::tempdir().expect("primary tempdir");
        std::fs::create_dir_all(primary.path().join(".git")).expect("primary .git dir");
        assert_eq!(
            detect_worktree_kb_isolation(primary.path()),
            WorktreeKbIsolationMode::PrimaryCheckout
        );

        let unstamped = tempfile::tempdir().expect("unstamped tempdir");
        std::fs::write(
            unstamped.path().join(".git"),
            "gitdir: /tmp/main/.git/worktrees/wt1\n",
        )
        .expect("unstamped .git file");
        assert_eq!(
            detect_worktree_kb_isolation(unstamped.path()),
            WorktreeKbIsolationMode::UnstampedSecondaryWorktree
        );

        let stamped = tempfile::tempdir().expect("stamped tempdir");
        std::fs::write(
            stamped.path().join(".git"),
            "gitdir: /tmp/main/.git/worktrees/wt2\n",
        )
        .expect("stamped .git file");
        let marker = stamped.path().join(WORKTREE_SETUP_MARKER_REL);
        std::fs::create_dir_all(marker.parent().unwrap()).expect("marker parent");
        std::fs::write(&marker, "worktree-setup ok\n").expect("write marker");
        assert_eq!(
            detect_worktree_kb_isolation(stamped.path()),
            WorktreeKbIsolationMode::IsolatedWorktree
        );

        let submodule = tempfile::tempdir().expect("submodule tempdir");
        std::fs::write(
            submodule.path().join(".git"),
            "gitdir: ../.git/modules/sub\n",
        )
        .expect("submodule .git file");
        assert_eq!(
            detect_worktree_kb_isolation(submodule.path()),
            WorktreeKbIsolationMode::PrimaryCheckout
        );

        let win_wt = tempfile::tempdir().expect("win worktree tempdir");
        std::fs::write(
            win_wt.path().join(".git"),
            "gitdir: C:\\repo\\.git\\worktrees\\wt-win\n",
        )
        .expect("win worktree .git file");
        assert_eq!(
            detect_worktree_kb_isolation(win_wt.path()),
            WorktreeKbIsolationMode::UnstampedSecondaryWorktree
        );
    }
}
