use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::pipeline::openwiki_polyglot::{
    PolyglotWikiSnapshot, extract_polyglot_wiki_snapshot, openwiki_diff_with_snapshot,
    openwiki_pages_dir, openwiki_pages_rel,
};

use super::git_helpers::{
    GitRangeResolution, resolve_git_changed_files_since, sanitized_git_command,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImpactedDocTarget {
    pub doc_path: String,
    pub reasons: Vec<String>,
    pub cited_symbols: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BlastRadiusReport {
    pub changed_inputs: Vec<String>,
    pub impacted_docs: Vec<ImpactedDocTarget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Resolve affected documentation pages by tracing modified file paths and symbol names across
/// reverse `documented_in`, `cites_symbol`, and `governed_by_adr` links (`WIKI-03`).
pub fn resolve_blast_radius(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
) -> BlastRadiusReport {
    let snapshot = extract_polyglot_wiki_snapshot(repo_root);
    resolve_blast_radius_with_snapshot(repo_root, changed_paths_or_symbols, None, false, &snapshot)
        .unwrap_or(BlastRadiusReport {
            changed_inputs: Vec::new(),
            impacted_docs: Vec::new(),
            warnings: Vec::new(),
        })
}

/// Same as [`resolve_blast_radius`] but reuses a snapshot the caller already extracted (parsing the
/// whole polyglot repo is the dominant fixed cost, so callers that also need it should share it)
/// and supports explicit `<since_commit>..HEAD` ranges (`WIKI-03`).
pub fn resolve_blast_radius_with_snapshot(
    repo_root: &Path,
    changed_paths_or_symbols: &[String],
    since_commit: Option<&str>,
    strict: bool,
    snapshot: &PolyglotWikiSnapshot,
) -> Result<BlastRadiusReport, String> {
    let mut changed_inputs: Vec<String> = changed_paths_or_symbols
        .iter()
        .map(|s| s.trim().replace('\\', "/"))
        .filter(|s| !s.is_empty())
        .collect();
    let pages_rel = openwiki_pages_rel(repo_root);
    let pages_prefix = format!("{pages_rel}/");

    if changed_inputs.is_empty() {
        if let Some(sha) = since_commit {
            match resolve_git_changed_files_since(repo_root, sha, strict)? {
                GitRangeResolution::Skipped { warning } => {
                    return Ok(BlastRadiusReport {
                        changed_inputs: Vec::new(),
                        impacted_docs: Vec::new(),
                        warnings: vec![warning],
                    });
                }
                GitRangeResolution::Files(files) => {
                    if files.is_empty() {
                        return Ok(BlastRadiusReport {
                            changed_inputs: Vec::new(),
                            impacted_docs: Vec::new(),
                            warnings: Vec::new(),
                        });
                    }
                    changed_inputs = files;
                }
            }
        } else {
            if let Ok(out) = sanitized_git_command(repo_root)
                .args(["diff", "--name-only", "HEAD"])
                .output()
                && out.status.success()
            {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    let norm = line.trim().replace('\\', "/");
                    if !norm.is_empty() {
                        changed_inputs.push(norm);
                    }
                }
            }
            if openwiki_pages_dir(repo_root).is_dir()
                && let Ok(diff) = openwiki_diff_with_snapshot(repo_root, snapshot, None)
            {
                for d in diff.diffs {
                    if d.changed {
                        changed_inputs.push(format!("{pages_rel}/{}", d.rel_path));
                    }
                }
            }
        }
    }
    changed_inputs.sort();
    changed_inputs.dedup();

    if changed_inputs.is_empty() {
        return Ok(BlastRadiusReport {
            changed_inputs,
            impacted_docs: Vec::new(),
            warnings: Vec::new(),
        });
    }

    let mut active_symbols: BTreeSet<String> = BTreeSet::new();
    for item in snapshot
        .interfaces
        .iter()
        .chain(snapshot.schemas.iter())
        .chain(snapshot.gui_surfaces.iter())
        .chain(snapshot.workflows.iter())
    {
        if changed_inputs
            .iter()
            .any(|inp| inp == &item.rel_path || inp == &item.name)
        {
            active_symbols.insert(item.name.clone());
        }
    }
    for inp in &changed_inputs {
        if !inp.contains('/') {
            active_symbols.insert(inp.clone());
        }
    }

    let mut doc_files = Vec::new();
    let docs_dir = repo_root.join("docs");
    if docs_dir.is_dir() {
        gather_doc_candidates(&docs_dir, repo_root, &mut doc_files);
    }
    if !pages_rel.starts_with("docs/") {
        let pages_dir = repo_root.join(&pages_rel);
        if pages_dir.is_dir() {
            gather_doc_candidates(&pages_dir, repo_root, &mut doc_files);
        }
    }
    doc_files.sort();
    doc_files.dedup();

    // One multi-pattern scan per page instead of (changed inputs x pages) separate substring
    // searches: the blast radius was O(pages * inputs * page length) and took tens of minutes on a
    // large diff. Same match semantics (plain substring containment), found in a single pass.
    let mut pattern_ids: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    let mut patterns: Vec<String> = Vec::new();
    let mut intern = |s: &str| -> Option<usize> {
        if s.is_empty() {
            return None;
        }
        if let Some(id) = pattern_ids.get(s) {
            return Some(*id);
        }
        let id = patterns.len();
        patterns.push(s.to_string());
        pattern_ids.insert(s.to_string(), id);
        Some(id)
    };
    let input_ids: Vec<(Option<usize>, Option<usize>)> = changed_inputs
        .iter()
        .map(|inp| {
            let basename_id = if inp.contains('/') {
                Path::new(inp)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|b| !is_ambiguous_basename(b))
                    .and_then(&mut intern)
            } else {
                None
            };
            (intern(inp), basename_id)
        })
        .collect();
    let symbol_ids: Vec<(&String, Option<usize>)> = active_symbols
        .iter()
        .map(|sym| (sym, intern(sym)))
        .collect();
    let automaton = aho_corasick::AhoCorasick::new(&patterns).ok();

    let mut impacted: Vec<ImpactedDocTarget> = Vec::new();
    for doc_rel in doc_files {
        let full = repo_root.join(&doc_rel);
        let Ok(md) = vox_bounded_fs::read_utf8_path_capped(&full) else {
            continue;
        };
        let mut reasons: BTreeSet<String> = BTreeSet::new();
        let mut cited_symbols: BTreeSet<String> = BTreeSet::new();

        let mut present = vec![false; patterns.len()];
        match &automaton {
            Some(ac) => {
                for m in ac.find_overlapping_iter(md.as_str()) {
                    present[m.pattern().as_usize()] = true;
                }
            }
            None => {
                for (i, pat) in patterns.iter().enumerate() {
                    present[i] = md.contains(pat.as_str());
                }
            }
        }
        let has = |id: Option<usize>| id.is_some_and(|i| present[i]);

        for (inp, (inp_id, base_id)) in changed_inputs.iter().zip(&input_ids) {
            if inp == &doc_rel {
                reasons.insert("direct_doc_drift".to_string());
            } else if has(*inp_id) || has(*base_id) {
                reasons.insert(format!("documented_in:{inp}"));
            } else if (inp.contains("/adr/") || inp.ends_with(".adr.md"))
                && (doc_rel.starts_with(&pages_prefix) || md.contains("adr"))
            {
                reasons.insert(format!("governed_by_adr:{inp}"));
            }
        }
        for (sym, id) in &symbol_ids {
            // The substring scan is only a cheap filter: `id` is also in "valid".
            if has(*id) && page_names_symbol(&md, sym) {
                reasons.insert(format!("cites_symbol:{sym}"));
                cited_symbols.insert((*sym).clone());
            }
        }

        // Fallback layer affinity for newly introduced files before any doc link existed.
        if reasons.is_empty() && doc_rel.starts_with(&pages_prefix) {
            for inp in &changed_inputs {
                let layer_file = classify_source_to_wiki_layer(inp);
                if doc_rel.ends_with(layer_file)
                    || doc_rel.ends_with(&format!("{pages_prefix}README.md"))
                {
                    reasons.insert(format!("layer_affinity:{inp}"));
                }
            }
        }

        if !reasons.is_empty() {
            impacted.push(ImpactedDocTarget {
                doc_path: doc_rel,
                reasons: reasons.into_iter().collect(),
                cited_symbols: cited_symbols.into_iter().collect(),
            });
        }
    }

    Ok(BlastRadiusReport {
        changed_inputs,
        impacted_docs: impacted,
        warnings: Vec::new(),
    })
}

/// True when `md` names the code symbol `sym`, not just text that happens to contain it. Names
/// that are also everyday words (`run`, `all`, `Tier`) count only where they are written as code.
fn page_names_symbol(md: &str, sym: &str) -> bool {
    let bytes = sym.as_bytes();
    let unmistakable = sym.contains('_')
        || bytes
            .windows(2)
            .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase());
    if unmistakable {
        return crate::claims::llm_verifier::contains_whole_identifier_token(md, sym);
    }
    ["`", "::", "."].iter().any(|before| {
        ["`", "(", "::"]
            .iter()
            .any(|after| md.contains(&format!("{before}{sym}{after}")))
    })
}

fn is_ambiguous_basename(name: &str) -> bool {
    matches!(
        name,
        "lib.rs"
            | "mod.rs"
            | "main.rs"
            | "build.rs"
            | "tests.rs"
            | "types.rs"
            | "error.rs"
            | "utils.rs"
            | "index.ts"
            | "index.tsx"
            | "index.js"
            | "index.jsx"
            | "__init__.py"
            | "Cargo.toml"
            | "package.json"
            | "README.md"
    )
}

fn gather_doc_candidates(dir: &Path, repo_root: &Path, out: &mut Vec<String>) {
    for entry in walkdir::WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 || !e.file_type().is_dir() {
                return true;
            }
            let Some(name) = e.file_name().to_str() else {
                return true;
            };
            if name == "archive" {
                return false;
            }
            let rel = e
                .path()
                .strip_prefix(repo_root)
                .unwrap_or(e.path())
                .to_string_lossy()
                .replace('\\', "/");
            !matches!(
                rel.as_str(),
                "docs/superpowers" | "docs/plans" | "docs/audits"
            )
        })
        .flatten()
    {
        let p = entry.path();
        if !entry.file_type().is_file()
            || !matches!(p.extension().and_then(|e| e.to_str()), Some("md" | "mdx"))
        {
            continue;
        }
        let rel = p
            .strip_prefix(repo_root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        if rel.contains("/archive/")
            || rel.starts_with("docs/superpowers/")
            || rel.starts_with("docs/plans/")
            || rel.starts_with("docs/audits/")
            || rel.ends_with(".generated.md")
            || rel.ends_with("/SUMMARY.md")
        {
            continue;
        }
        out.push(rel);
    }
}

fn classify_source_to_wiki_layer(rel_path: &str) -> &'static str {
    if rel_path.ends_with("Cargo.toml")
        || rel_path.ends_with("package.json")
        || rel_path.ends_with("pyproject.toml")
        || rel_path.ends_with("go.mod")
        || rel_path.ends_with("Vox.toml")
        || rel_path.ends_with("layers.toml")
    {
        "architecture-topology.md"
    } else if rel_path.ends_with(".sql")
        || rel_path.contains("schema")
        || rel_path.contains("model")
    {
        "data-models-and-schemas.md"
    } else if rel_path.ends_with(".tsx")
        || rel_path.ends_with(".jsx")
        || rel_path.contains("/components/")
    {
        "gui-surfaces-and-flows.md"
    } else if rel_path.starts_with(".github/workflows/") || rel_path.starts_with("scripts/") {
        "workflows-and-runbooks.md"
    } else {
        "interfaces-and-apis.md"
    }
}

#[cfg(test)]
mod symbol_match_tests {
    use super::page_names_symbol;

    #[test]
    fn everyday_words_count_only_when_written_as_code() {
        let prose = "Run all valid steps to provide a_thing_else at the top Tier.";
        for sym in ["id", "all", "Tier", "a_thing", "top"] {
            assert!(!page_names_symbol(prose, sym), "{sym}");
        }
        for (md, sym) in [
            ("Call `run` first.", "run"),
            ("See `Registry::load()`.", "load"),
            ("the infer_with_retry helper", "infer_with_retry"),
            ("a BlastRadiusReport value", "BlastRadiusReport"),
        ] {
            assert!(page_names_symbol(md, sym), "{sym}");
        }
    }
}
