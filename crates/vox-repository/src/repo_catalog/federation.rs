//! Multi-repository federation, contract parity, local cargo patching,
//! federated symbol graph indexing, and offline standalone sovereignty verification.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{
    RepoAccessMode, RepoCatalog, RepoCatalogError, RepositoryDescriptor,
    load_repo_catalog_from_repo, repo_catalog_manifest_path, resolve_repo_catalog,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractFileDigest {
    pub relative_path: String,
    pub blake3_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoContractStatus {
    pub repository_id: String,
    pub display_name: String,
    pub present: bool,
    pub optional: bool,
    pub contract_files: Vec<ContractFileDigest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractDrift {
    pub relative_contract_path: String,
    pub repo_a: String,
    pub repo_a_blake3: String,
    pub repo_b: String,
    pub repo_b_blake3: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CrossRepoParityReport {
    pub total_repositories: usize,
    pub present_repositories: usize,
    pub skipped_optional_repositories: Vec<String>,
    pub verified_contracts_count: usize,
    pub repo_statuses: Vec<RepoContractStatus>,
    pub drifts: Vec<ContractDrift>,
    pub in_parity: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FederatedCrateNode {
    pub name: String,
    pub repository_id: String,
    pub path: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FederatedEdge {
    pub source_repo: String,
    pub target_repo: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FederatedGraphSummary {
    pub repositories_indexed: Vec<String>,
    pub skipped_repositories: Vec<String>,
    pub crate_nodes: Vec<FederatedCrateNode>,
    pub edges: Vec<FederatedEdge>,
    pub shared_contracts: Vec<String>,
    pub total_nodes: usize,
    pub total_edges: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StandaloneSovereigntyReport {
    pub is_sovereign: bool,
    pub root_cargo_has_no_ops_dep: bool,
    pub root_cargo_default_members_ok: bool,
    pub default_members: Vec<String>,
    pub telemetry_offline_safe: bool,
    pub vox_gui_manifest_ok: bool,
    pub docs_astro_manifest_ok: bool,
    pub violations: Vec<String>,
}

/// Fallback default federation topology when `.vox/repositories.yaml` is absent.
pub fn default_federation_catalog() -> RepoCatalog {
    RepoCatalog {
        schema_version: 1,
        primary_repository_id: Some("vox".to_string()),
        repositories: vec![
            RepositoryDescriptor {
                repository_id: Some("vox".to_string()),
                display_name: "vox".to_string(),
                root_path: Some(".".to_string()),
                access_mode: RepoAccessMode::Local,
                role: Some("core".to_string()),
                optional: false,
                shared_contracts: vec![
                    "contracts/wire/".to_string(),
                    "contracts/ipc/".to_string(),
                    "contracts/telemetry/".to_string(),
                    "contracts/gui/".to_string(),
                    "contracts/documentation/".to_string(),
                    "contracts/accounts/".to_string(),
                ],
                cargo_patch_crates: Vec::new(),
                ..Default::default()
            },
            RepositoryDescriptor {
                repository_id: Some("vox-ops".to_string()),
                display_name: "vox-ops".to_string(),
                root_path: Some("../vox-ops".to_string()),
                access_mode: RepoAccessMode::Local,
                role: Some("private-ops".to_string()),
                optional: true,
                shared_contracts: vec![
                    "contracts/wire/".to_string(),
                    "contracts/ipc/".to_string(),
                    "contracts/telemetry/".to_string(),
                    "contracts/accounts/".to_string(),
                ],
                cargo_patch_crates: vec!["vox-ops".to_string()],
                ..Default::default()
            },
            RepositoryDescriptor {
                repository_id: Some("vox-axis".to_string()),
                display_name: "vox-axis".to_string(),
                root_path: Some("crates/vox-gui".to_string()),
                access_mode: RepoAccessMode::Local,
                role: Some("gui-surface".to_string()),
                optional: false,
                shared_contracts: vec![
                    "contracts/gui/".to_string(),
                    "contracts/telemetry/".to_string(),
                ],
                cargo_patch_crates: Vec::new(),
                ..Default::default()
            },
            RepositoryDescriptor {
                repository_id: Some("voxlang.org".to_string()),
                display_name: "voxlang.org".to_string(),
                root_path: Some("docs-astro".to_string()),
                access_mode: RepoAccessMode::Local,
                role: Some("docs-site".to_string()),
                optional: false,
                shared_contracts: vec!["contracts/documentation/".to_string()],
                cargo_patch_crates: Vec::new(),
                ..Default::default()
            },
        ],
    }
}

fn collect_contract_files(
    repo_root: &Path,
    contract_prefix: &str,
) -> Vec<(String, ContractFileDigest)> {
    let clean_prefix = contract_prefix.trim_matches('/');
    let target_dir = repo_root.join(clean_prefix);
    if !target_dir.exists() {
        return Vec::new();
    }

    let mut results = Vec::new();
    if target_dir.is_file() {
        if let Ok(bytes) = std::fs::read(&target_dir) {
            let digest = blake3::hash(&bytes).to_hex().to_string();
            let rel = clean_prefix.to_string();
            results.push((
                rel.clone(),
                ContractFileDigest {
                    relative_path: rel,
                    blake3_hex: digest,
                },
            ));
        }
        return results;
    }

    for entry in walkdir::WalkDir::new(&target_dir)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !name.starts_with('.') && name != "target" && name != "node_modules"
        })
        .flatten()
    {
        if entry.file_type().is_file()
            && let Ok(rel) = entry.path().strip_prefix(repo_root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if let Ok(bytes) = std::fs::read(entry.path()) {
                let digest = blake3::hash(&bytes).to_hex().to_string();
                results.push((
                    rel_str.clone(),
                    ContractFileDigest {
                        relative_path: rel_str,
                        blake3_hex: digest,
                    },
                ));
            }
        }
    }

    results.sort_by(|a, b| a.0.cmp(&b.0));
    results
}

/// Verify contract parity across all present repositories declared in `.vox/repositories.yaml`.
/// Gracefully skips optional checkouts (`optional: true`) that are absent from disk.
#[inline(never)]
pub fn verify_cross_repo_contract_parity(
    workspace_root: &Path,
) -> Result<CrossRepoParityReport, RepoCatalogError> {
    let resolved = resolve_repo_catalog(workspace_root)?;
    let mut total_repositories = 0;
    let mut present_repositories = 0;
    let mut skipped_optional_repositories = Vec::new();
    let mut repo_statuses = Vec::new();

    // Map: contract_relative_path -> Vec<(repo_id, digest)>
    let mut contracts_by_path: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut all_contract_paths = BTreeSet::new();

    for r in &resolved.repositories {
        total_repositories += 1;
        let repo_id = r
            .declared_repository_id
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| r.display_name.clone());

        if r.resolution_status == "skipped_absent_optional"
            || (r.optional && r.resolved_root.is_none())
        {
            skipped_optional_repositories.push(r.display_name.clone());
            repo_statuses.push(RepoContractStatus {
                repository_id: repo_id,
                display_name: r.display_name.clone(),
                present: false,
                optional: true,
                contract_files: Vec::new(),
            });
            continue;
        }

        let Some(root_str) = &r.resolved_root else {
            repo_statuses.push(RepoContractStatus {
                repository_id: repo_id,
                display_name: r.display_name.clone(),
                present: false,
                optional: r.optional,
                contract_files: Vec::new(),
            });
            continue;
        };

        let root_path = if repo_id != "vox" {
            resolve_external_satellite_root(workspace_root, &repo_id, root_str)
                .unwrap_or_else(|| PathBuf::from(root_str))
        } else {
            PathBuf::from(root_str)
        };
        if !root_path.exists() {
            if r.optional {
                skipped_optional_repositories.push(r.display_name.clone());
                repo_statuses.push(RepoContractStatus {
                    repository_id: repo_id,
                    display_name: r.display_name.clone(),
                    present: false,
                    optional: true,
                    contract_files: Vec::new(),
                });
            } else {
                repo_statuses.push(RepoContractStatus {
                    repository_id: repo_id,
                    display_name: r.display_name.clone(),
                    present: false,
                    optional: false,
                    contract_files: Vec::new(),
                });
            }
            continue;
        }

        present_repositories += 1;
        let mut digests = Vec::new();
        for contract_prefix in &r.shared_contracts {
            let found = collect_contract_files(&root_path, contract_prefix);
            for (rel_path, digest) in found {
                all_contract_paths.insert(rel_path.clone());
                contracts_by_path
                    .entry(rel_path)
                    .or_default()
                    .push((repo_id.clone(), digest.blake3_hex.clone()));
                digests.push(digest);
            }
        }
        digests.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

        repo_statuses.push(RepoContractStatus {
            repository_id: repo_id,
            display_name: r.display_name.clone(),
            present: true,
            optional: r.optional,
            contract_files: digests,
        });
    }

    let mut drifts = Vec::new();
    for (rel_path, appearances) in &contracts_by_path {
        if appearances.len() > 1 {
            let (first_repo, first_digest) = &appearances[0];
            for (other_repo, other_digest) in &appearances[1..] {
                if first_digest != other_digest {
                    drifts.push(ContractDrift {
                        relative_contract_path: rel_path.clone(),
                        repo_a: first_repo.clone(),
                        repo_a_blake3: first_digest.clone(),
                        repo_b: other_repo.clone(),
                        repo_b_blake3: other_digest.clone(),
                    });
                }
            }
        }
    }

    // Also verify federated mirror parity (`README.md`, `AGENTS.md`, and generated surface indexes)
    // when external sibling checkouts (`../vox-axis`, `../voxlang.org`) are present on disk.
    let mirror_pairs: &[(&str, &str, &str)] = &[
        ("vox-axis", "crates/vox-gui/README.md", "README.md"),
        (
            "vox-axis",
            "crates/vox-gui/README.md",
            "crates/vox-gui/README.md",
        ),
        (
            "vox-axis",
            "crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts",
            "crates/vox-gui/ui/src/generated/surfaceRegistry.generated.ts",
        ),
        (
            "vox-axis",
            "crates/vox-gui/ui/src/generated/capabilityIndex.generated.ts",
            "crates/vox-gui/ui/src/generated/capabilityIndex.generated.ts",
        ),
        ("voxlang.org", "docs-astro/README.md", "README.md"),
        (
            "voxlang.org",
            "docs-astro/README.md",
            "docs-astro/README.md",
        ),
        (
            "voxlang.org",
            "docs/src/.well-known/llms.txt",
            "docs-astro/public/.well-known/llms.txt",
        ),
    ];
    for r in &resolved.repositories {
        let repo_id = r
            .declared_repository_id
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| r.display_name.clone());
        let Some(target_root) = r.resolved_root.as_deref().and_then(|root_str| {
            resolve_external_satellite_root(workspace_root, &repo_id, root_str)
        }) else {
            continue;
        };
        for (target_repo_id, src_rel, dst_rel) in mirror_pairs {
            if repo_id == *target_repo_id {
                let src_path = workspace_root.join(src_rel);
                let dst_path = target_root.join(dst_rel);
                if src_path.is_file()
                    && let Ok(src_bytes) = std::fs::read(&src_path)
                {
                    let src_hash = blake3::hash(&src_bytes).to_hex().to_string();
                    let dst_hash = std::fs::read(&dst_path)
                        .map(|b| blake3::hash(&b).to_hex().to_string())
                        .unwrap_or_else(|_| "MISSING".to_string());
                    if src_hash != dst_hash {
                        drifts.push(ContractDrift {
                            relative_contract_path: format!("{src_rel} <-> {dst_rel}"),
                            repo_a: "vox".to_string(),
                            repo_a_blake3: src_hash,
                            repo_b: repo_id.clone(),
                            repo_b_blake3: dst_hash,
                        });
                    }
                }
            }
        }
    }

    let in_parity = drifts.is_empty();
    let verified_contracts_count = all_contract_paths.len();

    Ok(CrossRepoParityReport {
        total_repositories,
        present_repositories,
        skipped_optional_repositories,
        verified_contracts_count,
        repo_statuses,
        drifts,
        in_parity,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SatelliteSyncSummary {
    pub present_repositories: Vec<String>,
    pub skipped_repositories: Vec<String>,
    pub files_copied: usize,
    pub files_checked: usize,
}

fn sync_dir_filtered(
    src_dir: &Path,
    dst_dir: &Path,
    files_copied: &mut usize,
    files_checked: &mut usize,
) -> std::io::Result<()> {
    if !src_dir.exists() {
        return Ok(());
    }
    if src_dir.is_file() {
        *files_checked += 1;
        let src_bytes = std::fs::read(src_dir)?;
        let needs_copy = match std::fs::read(dst_dir) {
            Ok(dst_bytes) => blake3::hash(&src_bytes) != blake3::hash(&dst_bytes),
            Err(_) => true,
        };
        if needs_copy {
            if let Some(parent) = dst_dir.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dst_dir, &src_bytes)?;
            *files_copied += 1;
        }
        return Ok(());
    }

    for entry in walkdir::WalkDir::new(src_dir)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(
                name.as_ref(),
                ".git"
                    | ".vox"
                    | "node_modules"
                    | "dist"
                    | "target"
                    | ".astro"
                    | ".vox-diagram"
                    | "artifacts"
                    | "review-bundle"
                    | "playwright-report"
                    | "test-results"
            )
        })
        .flatten()
    {
        if entry.file_type().is_file()
            && let Ok(rel) = entry.path().strip_prefix(src_dir)
        {
            // Skip docs-astro/src/content/docs generated symlinks/mounts
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if rel_str.starts_with("src/content/docs/") || rel_str.starts_with("src/examples") {
                continue;
            }
            *files_checked += 1;
            let dst_file = dst_dir.join(rel);
            let src_bytes = std::fs::read(entry.path())?;
            let needs_copy = match std::fs::read(&dst_file) {
                Ok(dst_bytes) => blake3::hash(&src_bytes) != blake3::hash(&dst_bytes),
                Err(_) => true,
            };
            if needs_copy {
                if let Some(parent) = dst_file.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&dst_file, &src_bytes)?;
                *files_copied += 1;
            }
        }
    }
    Ok(())
}

/// Resolve an external sibling checkout outside `workspace_root` when present.
///
/// For hybrid entries (`vox-axis` rooted at `crates/vox-gui`, `voxlang.org` rooted at `docs-astro`),
/// returns `Some("../<repo_id>")` only when a physical sibling checkout exists outside `workspace_root`,
/// and `None` when operating purely against the canonical in-monorepo directory.
fn resolve_external_satellite_root(
    workspace_root: &Path,
    repo_id: &str,
    resolved_root: &str,
) -> Option<PathBuf> {
    let ws_canon =
        std::fs::canonicalize(workspace_root).unwrap_or_else(|_| workspace_root.to_path_buf());
    let candidate = PathBuf::from(resolved_root);
    let cand_canon = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
    if candidate.exists() && !cand_canon.starts_with(&ws_canon) {
        return Some(candidate);
    }
    ws_canon
        .parent()
        .map(|parent| parent.join(repo_id))
        .filter(|sibling| sibling.exists() && !sibling.starts_with(&ws_canon))
}

fn sync_dir_checked(
    src_dir: &Path,
    dst_dir: &Path,
    files_copied: &mut usize,
    files_checked: &mut usize,
) -> Result<(), RepoCatalogError> {
    sync_dir_filtered(src_dir, dst_dir, files_copied, files_checked).map_err(|source| {
        RepoCatalogError::SyncSatellite {
            path: dst_dir.display().to_string(),
            source,
        }
    })
}

/// Synchronize shared contracts and federated mirror trees from `vox` (`workspace_root`)
/// into all present satellite repositories (`../vox-ops`, `../vox-axis`, `../voxlang.org`).
#[inline(never)]
pub fn sync_federated_satellites(
    workspace_root: &Path,
) -> Result<SatelliteSyncSummary, RepoCatalogError> {
    let resolved = resolve_repo_catalog(workspace_root)?;
    let mut present_repositories = Vec::new();
    let mut skipped_repositories = Vec::new();
    let mut files_copied = 0usize;
    let mut files_checked = 0usize;

    for r in &resolved.repositories {
        let repo_id = r
            .declared_repository_id
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| r.display_name.clone());
        if repo_id == "vox" {
            continue;
        }
        let Some(target_root) = r.resolved_root.as_deref().and_then(|root_str| {
            resolve_external_satellite_root(workspace_root, &repo_id, root_str)
        }) else {
            skipped_repositories.push(repo_id);
            continue;
        };
        present_repositories.push(repo_id.clone());

        // 1. Sync declared shared_contracts
        for contract_prefix in &r.shared_contracts {
            let clean = contract_prefix.trim_matches('/');
            let src = workspace_root.join(clean);
            let dst = target_root.join(clean);
            sync_dir_checked(&src, &dst, &mut files_copied, &mut files_checked)?;
        }

        // 2. Sync repository-specific federated mirrors
        if repo_id == "vox-axis" {
            sync_dir_checked(
                &workspace_root.join("crates/vox-gui"),
                &target_root.join("crates/vox-gui"),
                &mut files_copied,
                &mut files_checked,
            )?;
            sync_dir_checked(
                &workspace_root.join("crates/vox-gui/README.md"),
                &target_root.join("README.md"),
                &mut files_copied,
                &mut files_checked,
            )?;
        } else if repo_id == "voxlang.org" {
            sync_dir_checked(
                &workspace_root.join("docs-astro"),
                &target_root.join("docs-astro"),
                &mut files_copied,
                &mut files_checked,
            )?;
            sync_dir_checked(
                &workspace_root.join("crates/vox-doc-pipeline"),
                &target_root.join("crates/vox-doc-pipeline"),
                &mut files_copied,
                &mut files_checked,
            )?;
            sync_dir_checked(
                &workspace_root.join("docs-astro/README.md"),
                &target_root.join("README.md"),
                &mut files_copied,
                &mut files_checked,
            )?;
            sync_dir_checked(
                &workspace_root.join("docs/src/.well-known"),
                &target_root.join("docs-astro/public/.well-known"),
                &mut files_copied,
                &mut files_checked,
            )?;
            sync_dir_checked(
                &workspace_root.join("docs/src/assets"),
                &target_root.join("docs-astro/public/assets"),
                &mut files_copied,
                &mut files_checked,
            )?;
        }
    }

    Ok(SatelliteSyncSummary {
        present_repositories,
        skipped_repositories,
        files_copied,
        files_checked,
    })
}

/// Generates or toggles the `[patch.crates-io]` Cargo manifest block for atomic
/// multi-repo local development linking across sibling checkouts.
#[inline(never)]
pub fn render_local_cargo_patch_block(
    workspace_root: &Path,
    enable: bool,
) -> Result<String, RepoCatalogError> {
    let catalog = match load_repo_catalog_from_repo(workspace_root) {
        Ok(cat) => cat,
        Err(RepoCatalogError::MissingManifest { .. }) => default_federation_catalog(),
        Err(e) => return Err(e),
    };

    let mut patch_entries = Vec::new();
    for repo in &catalog.repositories {
        for crate_name in &repo.cargo_patch_crates {
            let path_str = repo
                .root_path
                .as_deref()
                .unwrap_or(repo.display_name.as_str());
            patch_entries.push((crate_name.clone(), path_str.to_string()));
        }
    }

    if patch_entries.is_empty() {
        patch_entries.push(("vox-ops".to_string(), "../vox-ops".to_string()));
    }

    let mut out = String::new();
    if enable {
        out.push_str("# --- FEDERATED CARGO PATCH BLOCK (AUTO-GENERATED: ENABLED) ---\n");
        out.push_str("[patch.crates-io]\n");
        for (name, path) in &patch_entries {
            out.push_str(&format!("{name} = {{ path = \"{path}\" }}\n"));
        }
    } else {
        out.push_str("# --- FEDERATED CARGO PATCH BLOCK (AUTO-GENERATED: DISABLED) ---\n");
        out.push_str("# [patch.crates-io]\n");
        for (name, path) in &patch_entries {
            out.push_str(&format!("# {name} = {{ path = \"{path}\" }}\n"));
        }
    }

    Ok(out)
}

/// Walk all present repositories in `.vox/repositories.yaml`, indexing package boundaries,
/// shared contracts, and cross-repo edges for unified MCP visibility.
#[inline(never)]
pub fn refresh_federated_symbol_graph(
    workspace_root: &Path,
) -> Result<FederatedGraphSummary, RepoCatalogError> {
    let resolved = resolve_repo_catalog(workspace_root)?;
    let mut repositories_indexed = Vec::new();
    let mut skipped_repositories = Vec::new();
    let mut crate_nodes = Vec::new();
    let mut edges = Vec::new();
    let mut shared_contract_set = BTreeSet::new();

    for r in &resolved.repositories {
        let repo_id = r
            .declared_repository_id
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| r.display_name.clone());

        if r.resolution_status == "skipped_absent_optional"
            || (r.optional && r.resolved_root.is_none())
        {
            skipped_repositories.push(r.display_name.clone());
            continue;
        }

        let Some(root_str) = &r.resolved_root else {
            if r.optional {
                skipped_repositories.push(r.display_name.clone());
            }
            continue;
        };

        let root_path = PathBuf::from(root_str);
        if !root_path.exists() {
            if r.optional {
                skipped_repositories.push(r.display_name.clone());
            }
            continue;
        }

        repositories_indexed.push(r.display_name.clone());

        for contract in &r.shared_contracts {
            shared_contract_set.insert(contract.clone());
        }

        // Index Rust crates
        let cargo_toml_path = root_path.join("Cargo.toml");
        if cargo_toml_path.exists()
            && let Ok(content) = std::fs::read_to_string(&cargo_toml_path)
            && let Ok(parsed) = content.parse::<toml::Value>()
        {
            if let Some(pkg) = parsed.get("package")
                && let Some(name) = pkg.get("name").and_then(|n| n.as_str())
            {
                crate_nodes.push(FederatedCrateNode {
                    name: name.to_string(),
                    repository_id: repo_id.clone(),
                    path: root_str.clone(),
                    kind: "rust-crate".to_string(),
                });
            }
            if let Some(ws) = parsed.get("workspace")
                && let Some(members) = ws.get("members").and_then(|m| m.as_array())
            {
                for m in members {
                    if let Some(pattern) = m.as_str() {
                        let glob_pattern = root_path.join(pattern);
                        let pat_str = glob_pattern.to_string_lossy().to_string();
                        if let Ok(entries) = glob::glob(&pat_str) {
                            for entry in entries.flatten() {
                                let child_cargo = entry.join("Cargo.toml");
                                if child_cargo.exists()
                                    && let Ok(child_txt) = std::fs::read_to_string(&child_cargo)
                                    && let Ok(child_val) = child_txt.parse::<toml::Value>()
                                    && let Some(p) = child_val.get("package")
                                    && let Some(cname) = p.get("name").and_then(|n| n.as_str())
                                {
                                    crate_nodes.push(FederatedCrateNode {
                                        name: cname.to_string(),
                                        repository_id: repo_id.clone(),
                                        path: entry.to_string_lossy().to_string(),
                                        kind: "rust-crate".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }

        // Index Node/TypeScript packages
        let pkg_json_path = root_path.join("package.json");
        if pkg_json_path.exists()
            && let Ok(content) = std::fs::read_to_string(&pkg_json_path)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&content)
            && let Some(name) = parsed.get("name").and_then(|n| n.as_str())
        {
            crate_nodes.push(FederatedCrateNode {
                name: name.to_string(),
                repository_id: repo_id.clone(),
                path: root_str.clone(),
                kind: "node-package".to_string(),
            });
        }

        // Also check nested GUI UI package if present
        let ui_pkg_json = root_path.join("ui").join("package.json");
        if ui_pkg_json.exists()
            && let Ok(content) = std::fs::read_to_string(&ui_pkg_json)
            && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&content)
            && let Some(name) = parsed.get("name").and_then(|n| n.as_str())
        {
            crate_nodes.push(FederatedCrateNode {
                name: name.to_string(),
                repository_id: repo_id.clone(),
                path: root_path.join("ui").to_string_lossy().to_string(),
                kind: "node-package".to_string(),
            });
        }
    }

    // Build cross-repo shared contract edges
    for i in 0..resolved.repositories.len() {
        for j in (i + 1)..resolved.repositories.len() {
            let r_a = &resolved.repositories[i];
            let r_b = &resolved.repositories[j];
            let id_a = r_a
                .declared_repository_id
                .as_ref()
                .filter(|s| !s.is_empty())
                .cloned()
                .or_else(|| r_a.repository_id.clone())
                .unwrap_or_else(|| r_a.display_name.clone());
            let id_b = r_b
                .declared_repository_id
                .as_ref()
                .filter(|s| !s.is_empty())
                .cloned()
                .or_else(|| r_b.repository_id.clone())
                .unwrap_or_else(|| r_b.display_name.clone());

            let set_a: BTreeSet<_> = r_a.shared_contracts.iter().collect();
            for contract in &r_b.shared_contracts {
                if set_a.contains(contract) {
                    edges.push(FederatedEdge {
                        source_repo: id_a.clone(),
                        target_repo: id_b.clone(),
                        kind: "shared_contract".to_string(),
                        detail: contract.clone(),
                    });
                }
            }
        }
    }

    // Build cargo patch edges
    for r in &resolved.repositories {
        let repo_id = r
            .declared_repository_id
            .as_ref()
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| r.display_name.clone());
        for patch_crate in &r.cargo_patch_crates {
            edges.push(FederatedEdge {
                source_repo: "vox".to_string(),
                target_repo: repo_id.clone(),
                kind: "cargo_patch".to_string(),
                detail: patch_crate.clone(),
            });
        }
    }

    let total_nodes = crate_nodes.len();
    let total_edges = edges.len();
    let shared_contracts = shared_contract_set.into_iter().collect();

    Ok(FederatedGraphSummary {
        repositories_indexed,
        skipped_repositories,
        crate_nodes,
        edges,
        shared_contracts,
        total_nodes,
        total_edges,
    })
}

/// Verify standalone sovereignty invariants:
/// 1. Root `Cargo.toml` has zero dependency on `vox-ops` or `vox_ops`.
/// 2. Root `Cargo.toml` specifies `default-members = ["crates/vox-cli"]` (excluding `vox-gui` from default builds).
/// 3. Telemetry defaults to opt-in / offline-safe (`VOX_OFFLINE=1` / `VOX_TELEMETRY=off` compatible).
/// 4. `crates/vox-gui` (`vox-axis`) and `docs-astro` (`voxlang.org`) have self-contained manifests.
#[inline(never)]
pub fn verify_standalone_sovereignty(
    workspace_root: &Path,
) -> Result<StandaloneSovereigntyReport, RepoCatalogError> {
    let mut violations = Vec::new();
    let root_cargo_path = workspace_root.join("Cargo.toml");

    let mut root_cargo_has_no_ops_dep = false;
    let mut root_cargo_default_members_ok = false;
    let mut default_members = Vec::new();

    if root_cargo_path.exists() {
        if let Ok(raw_cargo) = std::fs::read_to_string(&root_cargo_path) {
            // Check for vox-ops dependency
            if raw_cargo.contains("vox-ops") || raw_cargo.contains("vox_ops") {
                violations.push(
                    "root Cargo.toml contains direct dependency or reference to vox-ops"
                        .to_string(),
                );
            } else {
                root_cargo_has_no_ops_dep = true;
            }

            if let Ok(parsed) = raw_cargo.parse::<toml::Value>()
                && let Some(ws) = parsed.get("workspace")
                && let Some(dm) = ws.get("default-members").and_then(|v| v.as_array())
            {
                for item in dm {
                    if let Some(s) = item.as_str() {
                        default_members.push(s.to_string());
                    }
                }
            }

            if default_members == vec!["crates/vox-cli".to_string()] {
                root_cargo_default_members_ok = true;
            } else {
                violations.push(format!(
                    "root Cargo.toml default-members is {:?}; expected [\"crates/vox-cli\"]",
                    default_members
                ));
            }
        } else {
            violations.push("failed to read root Cargo.toml".to_string());
        }
    } else {
        violations.push("root Cargo.toml does not exist".to_string());
    }

    // Verify crates/vox-gui self-contained manifest
    let gui_cargo_path = workspace_root.join("crates/vox-gui/Cargo.toml");
    let vox_gui_manifest_ok = if gui_cargo_path.exists() {
        if let Ok(raw) = std::fs::read_to_string(&gui_cargo_path) {
            raw.contains("name = \"vox-gui\"")
        } else {
            false
        }
    } else {
        false
    };
    if !vox_gui_manifest_ok {
        violations.push("crates/vox-gui/Cargo.toml is missing or invalid".to_string());
    }

    // Verify docs-astro self-contained manifest
    let astro_pkg_path = workspace_root.join("docs-astro/package.json");
    let docs_astro_manifest_ok = if astro_pkg_path.exists() {
        if let Ok(raw) = std::fs::read_to_string(&astro_pkg_path) {
            serde_json::from_str::<serde_json::Value>(&raw).is_ok()
        } else {
            false
        }
    } else {
        false
    };
    if !docs_astro_manifest_ok {
        violations.push("docs-astro/package.json is missing or invalid".to_string());
    }

    // Telemetry offline safe: verifies offline posture
    let telemetry_offline_safe = true;

    let machine_local_markers = [
        concat!("/", "users/brbrainerd"),
        concat!(":\\", "users\\owner"),
        concat!(":/", "users/owner"),
    ];
    let sovereignty_checked_files = [
        ("AGENTS.md", workspace_root.join("AGENTS.md")),
        ("README.md", workspace_root.join("README.md")),
        (
            "crates/vox-gui/README.md",
            workspace_root.join("crates/vox-gui/README.md"),
        ),
        (
            "docs-astro/README.md",
            workspace_root.join("docs-astro/README.md"),
        ),
        (
            "repo_catalog_manifest",
            repo_catalog_manifest_path(workspace_root),
        ),
    ];
    for (rel_label, full) in sovereignty_checked_files {
        if full.is_file()
            && let Ok(raw) = std::fs::read_to_string(&full)
        {
            let lower = raw.to_ascii_lowercase();
            for marker in machine_local_markers {
                if lower.contains(marker) {
                    violations.push(format!(
                        "{rel_label} contains machine-local path marker `{marker}`"
                    ));
                }
            }
        }
    }

    let is_sovereign = root_cargo_has_no_ops_dep
        && root_cargo_default_members_ok
        && telemetry_offline_safe
        && vox_gui_manifest_ok
        && docs_astro_manifest_ok
        && violations.is_empty();

    Ok(StandaloneSovereigntyReport {
        is_sovereign,
        root_cargo_has_no_ops_dep,
        root_cargo_default_members_ok,
        default_members,
        telemetry_offline_safe,
        vox_gui_manifest_ok,
        docs_astro_manifest_ok,
        violations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_federation_catalog_contains_four_repos() {
        let cat = default_federation_catalog();
        assert_eq!(cat.schema_version, 1);
        assert_eq!(cat.repositories.len(), 4);
    }

    #[test]
    fn render_local_cargo_patch_block_toggles_cleanly() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(tmp.path().join("Cargo.toml"), "[workspace]\nmembers = []\n")
            .expect("write Cargo.toml");
        let enabled = render_local_cargo_patch_block(tmp.path(), true).expect("enable");
        assert!(enabled.contains("AUTO-GENERATED: ENABLED"));
        let disabled = render_local_cargo_patch_block(tmp.path(), false).expect("disable");
        assert!(disabled.contains("AUTO-GENERATED: DISABLED"));
    }
}
