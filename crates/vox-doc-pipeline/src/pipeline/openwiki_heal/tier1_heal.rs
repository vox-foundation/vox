use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pipeline::openwiki::{SUBSYSTEM_LAYERS, generate_subsystem_hubs};
use crate::pipeline::openwiki_inplace::{
    CanonicalAutoSyncError, sync_canonical_docs_auto_regions_with_snapshot,
};
use crate::pipeline::openwiki_polyglot::{
    extract_polyglot_wiki_snapshot, openwiki_build_with_snapshot, openwiki_pages_dir,
    openwiki_pages_rel,
};

use super::anchor_repair::{AnchorIndex, repair_shifted_line_anchors_with_index};
use super::blast_radius::{BlastRadiusReport, resolve_blast_radius_with_snapshot};
use super::git_helpers::{
    GitRangeResolution, is_non_doc_source_path, resolve_git_changed_files_since,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tier1HealReport {
    pub blast_radius: BlastRadiusReport,
    pub llm_calls: usize,
    pub updated_pages: Vec<String>,
    pub repaired_anchors: usize,
    pub auto_regions_updated: Vec<(String, Vec<String>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Execute Tier 1 deterministic self-healing: resolve blast radius, rebuild deterministic
/// `openwiki:auto` blocks with zero LLM calls, and repair shifted line anchors (`WIKI-03`).
pub fn heal_tier1_deterministic(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
    write: bool,
    output_override: Option<&Path>,
) -> Result<Tier1HealReport, String> {
    heal_tier1_deterministic_with_range(
        repo_root,
        changed_paths_or_symbols,
        None,
        false,
        write,
        output_override,
    )
}

/// Execute Tier 1 deterministic self-healing with optional `<since_commit>..HEAD` range resolution,
/// single-extraction `&PolyglotWikiSnapshot` reuse, canonical Vox in-place region sync (never
/// creating `docs/src/openwiki/` or `docs/wiki/` when `layers.toml` is present), and dual-syntax
/// shifted line anchor repair (`WIKI-03`).
pub fn heal_tier1_deterministic_with_range(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
    since_commit: Option<&str>,
    strict: bool,
    write: bool,
    output_override: Option<&Path>,
) -> Result<Tier1HealReport, String> {
    // Validate `since_commit` and short-circuit skipped or empty `HEAD..HEAD` ranges before
    // paying the cost of extracting the full polyglot repository snapshot.
    let mut prefetched_inputs: Option<Vec<String>> = None;
    if changed_paths_or_symbols.is_empty()
        && let Some(sha) = since_commit
    {
        match resolve_git_changed_files_since(repo_root, sha, strict)? {
            GitRangeResolution::Skipped { warning } => {
                return Ok(Tier1HealReport {
                    blast_radius: BlastRadiusReport {
                        changed_inputs: Vec::new(),
                        impacted_docs: Vec::new(),
                        warnings: vec![warning.clone()],
                    },
                    llm_calls: 0,
                    updated_pages: Vec::new(),
                    repaired_anchors: 0,
                    auto_regions_updated: Vec::new(),
                    warnings: vec![warning],
                });
            }
            GitRangeResolution::Files(files) => {
                if files.is_empty() {
                    return Ok(Tier1HealReport {
                        blast_radius: BlastRadiusReport {
                            changed_inputs: Vec::new(),
                            impacted_docs: Vec::new(),
                            warnings: Vec::new(),
                        },
                        llm_calls: 0,
                        updated_pages: Vec::new(),
                        repaired_anchors: 0,
                        auto_regions_updated: Vec::new(),
                        warnings: Vec::new(),
                    });
                }
                prefetched_inputs = Some(files);
            }
        }
    }

    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    let effective_inputs: &[String] = match prefetched_inputs.as_deref() {
        Some(files) => files,
        None => changed_paths_or_symbols,
    };
    let effective_since = if prefetched_inputs.is_some() {
        None
    } else {
        since_commit
    };
    let blast_radius = resolve_blast_radius_with_snapshot(
        repo_root,
        effective_inputs,
        effective_since,
        strict,
        &snapshot,
    )?;
    let mut warnings = blast_radius.warnings.clone();

    if since_commit.is_some()
        && changed_paths_or_symbols.is_empty()
        && blast_radius.changed_inputs.is_empty()
    {
        return Ok(Tier1HealReport {
            blast_radius,
            llm_calls: 0,
            updated_pages: Vec::new(),
            repaired_anchors: 0,
            auto_regions_updated: Vec::new(),
            warnings,
        });
    }

    let mut updated_pages: BTreeSet<String> = BTreeSet::new();
    let mut auto_regions_updated: Vec<(String, Vec<String>)> = Vec::new();
    let mut candidate_docs: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut repaired_anchors = 0usize;

    let is_canonical_vox = output_override.is_none()
        && repo_root
            .join("docs/src/architecture/layers.toml")
            .is_file();

    if is_canonical_vox {
        if write {
            let mut prior_hubs: BTreeMap<String, Option<String>> = BTreeMap::new();
            for spec in SUBSYSTEM_LAYERS {
                let rel = format!(
                    "docs/src/architecture/subsystems/{}.generated.md",
                    spec.slug
                );
                let prev = fs::read_to_string(repo_root.join(&rel)).ok();
                prior_hubs.insert(rel, prev);
            }
            let index_rel = "docs/src/architecture/subsystems/index.generated.md".to_string();
            let prev_index = fs::read_to_string(repo_root.join(&index_rel)).ok();
            prior_hubs.insert(index_rel, prev_index);

            let hubs = generate_subsystem_hubs(repo_root, true)?;
            for hub in hubs {
                let after = fs::read_to_string(repo_root.join(&hub)).ok();
                let before = prior_hubs.get(&hub).cloned().flatten();
                if before != after {
                    updated_pages.insert(hub);
                }
            }
        } else if let Err(err) = generate_subsystem_hubs(repo_root, false) {
            warnings.push(err);
        }

        match sync_canonical_docs_auto_regions_with_snapshot(repo_root, Some(&snapshot), write) {
            Ok(inplace) => {
                for f in inplace.updated_files {
                    updated_pages.insert(f);
                }
                auto_regions_updated.extend(inplace.updated_regions);
            }
            Err(CanonicalAutoSyncError::StaleRegions { stale_files }) if !write => {
                warnings.push(format!(
                    "stale in-place openwiki:auto region(s) in {} (preview mode; pass --write to update)",
                    stale_files.join(", ")
                ));
                for f in stale_files {
                    updated_pages.insert(f);
                }
            }
            Err(err) => return Err(err.to_string()),
        }
    } else {
        let build = openwiki_build_with_snapshot(repo_root, &snapshot, write, output_override)?;
        for p in &build.updated_pages {
            updated_pages.insert(p.clone());
        }
        auto_regions_updated.extend(build.updated_regions);

        let wiki_dir = match output_override {
            Some(dir) => dir.join("wiki"),
            None => openwiki_pages_dir(repo_root),
        };
        let pages_prefix = format!("{}/", openwiki_pages_rel(repo_root));
        for page in &build.generated_pages {
            let rel_within_wiki = page.strip_prefix(&pages_prefix).unwrap_or(page.as_str());
            candidate_docs.push((page.clone(), wiki_dir.join(rel_within_wiki)));
        }

        if output_override.is_none() && repo_root.join("docs/src").is_dir() {
            match sync_canonical_docs_auto_regions_with_snapshot(repo_root, Some(&snapshot), write)
            {
                Ok(inplace) => {
                    for f in inplace.updated_files {
                        updated_pages.insert(f);
                    }
                    auto_regions_updated.extend(inplace.updated_regions);
                }
                Err(CanonicalAutoSyncError::StaleRegions { stale_files }) if !write => {
                    warnings.push(format!(
                        "stale in-place openwiki:auto region(s) in {} (preview mode; pass --write to update)",
                        stale_files.join(", ")
                    ));
                    for f in stale_files {
                        updated_pages.insert(f);
                    }
                }
                Err(err) => return Err(err.to_string()),
            }
        }
    }

    if output_override.is_none() {
        for imp in &blast_radius.impacted_docs {
            if !candidate_docs.iter().any(|(r, _)| r == &imp.doc_path) {
                candidate_docs.push((imp.doc_path.clone(), repo_root.join(&imp.doc_path)));
            }
        }
    }

    let mut allowed_files: BTreeSet<String> = BTreeSet::new();
    for inp in &blast_radius.changed_inputs {
        if is_non_doc_source_path(inp) {
            allowed_files.insert(inp.clone());
        }
    }
    if allowed_files.is_empty() && !blast_radius.changed_inputs.is_empty() {
        for item in snapshot
            .interfaces
            .iter()
            .chain(snapshot.schemas.iter())
            .chain(snapshot.gui_surfaces.iter())
            .chain(snapshot.workflows.iter())
        {
            if blast_radius
                .changed_inputs
                .iter()
                .any(|inp| inp == &item.name || item.name.rsplit("::").next() == Some(inp.as_str()))
            {
                allowed_files.insert(item.rel_path.replace('\\', "/"));
            }
        }
    }
    // Never widen an empty `allowed_files` set to `None` when a commit range or explicit
    // input list was provided; doing so would rewrite anchors across unrelated source files.
    let allowed_opt = if blast_radius.changed_inputs.is_empty() && since_commit.is_none() {
        None
    } else {
        Some(&allowed_files)
    };

    let mut anchor_index: Option<Option<AnchorIndex>> = None;
    for (rel, path) in candidate_docs {
        if !path.is_file() {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(index) = anchor_index
            .get_or_insert_with(|| AnchorIndex::from_snapshot_filtered(&snapshot, allowed_opt))
            .as_ref()
        else {
            continue;
        };
        let (repaired, count) = repair_shifted_line_anchors_with_index(index, &rel, &raw);
        if count > 0 && repaired != raw {
            repaired_anchors += count;
            updated_pages.insert(rel);
            if write {
                fs::write(&path, repaired)
                    .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
            }
        }
    }

    Ok(Tier1HealReport {
        blast_radius,
        llm_calls: 0,
        updated_pages: updated_pages.into_iter().collect(),
        repaired_anchors,
        auto_regions_updated,
        warnings,
    })
}
