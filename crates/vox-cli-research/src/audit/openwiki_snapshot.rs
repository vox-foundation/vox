//! OpenWiki corpus audit snapshot capture (`AUDIT-01`).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Current schema version for [`OpenWikiAuditSnapshot`] and delta reports.
pub const OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MAX_TOP_RATIONALES: usize = 10;

/// Stable deficit identity recorded in an [`OpenWikiAuditSnapshot`] for two-pass multiset matching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditDeficitIdentity {
    pub fingerprint: String,
    pub norm_page_path: String,
    pub raw_text: String,
    pub claim_type: String,
    pub status: String,
}

/// Schema-versioned corpus telemetry snapshot for `vox audit docs --snapshot-out` (`AUDIT-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWikiAuditSnapshot {
    pub schema_version: u32,
    pub generated_at: String,
    pub head_commit: Option<String>,
    pub authored_reader_pages: usize,
    pub active_non_archive_pages: usize,
    pub openwiki_auto_reader_pages: usize,
    pub openwiki_auto_total_pages: usize,
    pub openwiki_auto_total_regions: usize,
    pub code_anchors_reader_pages: usize,
    pub code_anchors_total_pages: usize,
    pub ledger_states: BTreeMap<String, usize>,
    pub cache_verdicts: BTreeMap<String, usize>,
    pub cache_top_rationales: BTreeMap<String, usize>,
    pub baseline_deficits: usize,
    pub ratchet_deficits: usize,
    pub open_p0: usize,
    pub open_p1: usize,
    pub redirects_rule_count: usize,
    pub deficit_identities: Vec<AuditDeficitIdentity>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub page_statuses: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub redirected_sources: BTreeSet<String>,
}

impl OpenWikiAuditSnapshot {
    /// Semantic equality stripping wall-clock `generated_at` and run-specific `head_commit`.
    #[must_use]
    pub fn same_semantic_content(&self, other: &Self) -> bool {
        self.schema_version == other.schema_version
            && self.authored_reader_pages == other.authored_reader_pages
            && self.active_non_archive_pages == other.active_non_archive_pages
            && self.openwiki_auto_reader_pages == other.openwiki_auto_reader_pages
            && self.openwiki_auto_total_pages == other.openwiki_auto_total_pages
            && self.openwiki_auto_total_regions == other.openwiki_auto_total_regions
            && self.code_anchors_reader_pages == other.code_anchors_reader_pages
            && self.code_anchors_total_pages == other.code_anchors_total_pages
            && self.ledger_states == other.ledger_states
            && self.cache_verdicts == other.cache_verdicts
            && self.cache_top_rationales == other.cache_top_rationales
            && self.baseline_deficits == other.baseline_deficits
            && self.ratchet_deficits == other.ratchet_deficits
            && self.open_p0 == other.open_p0
            && self.open_p1 == other.open_p1
            && self.redirects_rule_count == other.redirects_rule_count
            && self.deficit_identities == other.deficit_identities
            && self.page_statuses == other.page_statuses
            && self.redirected_sources == other.redirected_sources
    }
}

pub(super) fn norm_rel_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

pub(super) fn norm_redirect_key(url_or_path: &str) -> String {
    let trimmed = url_or_path.trim().to_ascii_lowercase();
    let stripped = trimmed.trim_end_matches('/');
    if stripped.is_empty() {
        "/".to_string()
    } else {
        stripped.to_string()
    }
}

fn parse_frontmatter_status_and_code_anchors(content: &str) -> (String, bool) {
    let norm = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let Some(rest) = norm.strip_prefix("---\n") else {
        return ("current".to_string(), false);
    };
    let fm = rest
        .split_once("\n---\n")
        .map(|(head, _)| head)
        .or_else(|| rest.strip_suffix("\n---"));
    let Some(fm) = fm else {
        return ("current".to_string(), false);
    };
    let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(fm) else {
        return ("current".to_string(), false);
    };
    let status = val
        .get("status")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "current".to_string());
    let has_code_anchors = val
        .get("code_anchors")
        .and_then(|v| v.as_sequence())
        .is_some_and(|seq| {
            seq.iter()
                .any(|item| item.as_str().is_some_and(|s| !s.trim().is_empty()))
        });
    (status, has_code_anchors)
}

fn normalize_rationale_bucket(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "(empty)".to_string();
    }
    for prefix in [
        "anchors not resolvable to evidence",
        "Downgraded to Uncertain (missing valid non-self [path:Lstart-Lend] citation)",
    ] {
        if trimmed.starts_with(prefix) {
            return prefix.to_string();
        }
    }
    trimmed.chars().take(120).collect()
}

fn read_optional_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    if !path.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let val = serde_json::from_str(&text).with_context(|| format!("parse {}", path.display()))?;
    Ok(Some(val))
}

fn parse_redirects_rules(path: &Path) -> Result<(usize, BTreeSet<String>)> {
    if !path.is_file() {
        return Ok((0, BTreeSet::new()));
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    let mut count = 0usize;
    let mut sources = BTreeSet::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        if let (Some(src), Some(_dst)) = (parts.next(), parts.next()) {
            count += 1;
            sources.insert(norm_redirect_key(src));
        }
    }
    Ok((count, sources))
}

/// Load a saved [`OpenWikiAuditSnapshot`] JSON file relative to `root` (or absolute).
pub(in crate::audit) fn load_openwiki_audit_snapshot(
    root: &Path,
    path: &Path,
) -> Result<OpenWikiAuditSnapshot> {
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let text = std::fs::read_to_string(&full)
        .with_context(|| format!("read audit snapshot {}", full.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parse audit snapshot {}", full.display()))
}

/// Capture an [`OpenWikiAuditSnapshot`] from live `docs/src/`, `contracts/reports/docs-freshness/`,
/// and `docs-astro/public/_redirects` under `root`, defaulting missing optional reports to 0/empty.
pub fn capture_openwiki_audit_snapshot(root: &Path) -> Result<OpenWikiAuditSnapshot> {
    let mut authored_reader_pages = 0usize;
    let mut active_non_archive_pages = 0usize;
    let mut openwiki_auto_reader_pages = 0usize;
    let mut openwiki_auto_total_pages = 0usize;
    let mut openwiki_auto_total_regions = 0usize;
    let mut code_anchors_reader_pages = 0usize;
    let mut code_anchors_total_pages = 0usize;
    let mut page_statuses = BTreeMap::new();

    let docs_dir = root.join("docs/src");
    if docs_dir.is_dir() {
        let mut md_paths: Vec<std::path::PathBuf> = walkdir::WalkDir::new(&docs_dir)
            .follow_links(false)
            .into_iter()
            .flatten()
            .map(|e| e.into_path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|e| e == "md" || e == "mdx")
            })
            .collect();
        md_paths.sort();

        for path in md_paths {
            let rel = norm_rel_path(&path.strip_prefix(root).unwrap_or(&path).to_string_lossy());
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let (status, has_code_anchors) = parse_frontmatter_status_and_code_anchors(&content);
            page_statuses.insert(rel.clone(), status);
            let is_active = vox_doc_pipeline::claims::is_active_corpus_page(&rel);
            let is_reader =
                !rel.contains("/archive/") && vox_doc_pipeline::claims::is_reader_facing_page(&rel);
            if is_active {
                active_non_archive_pages += 1;
            }
            if is_reader {
                authored_reader_pages += 1;
            }
            let regions =
                vox_doc_pipeline::pipeline::openwiki_polyglot::extract_openwiki_auto_regions(
                    &content,
                );
            if !regions.is_empty() && is_active {
                openwiki_auto_total_pages += 1;
                openwiki_auto_total_regions += regions.len();
                if is_reader {
                    openwiki_auto_reader_pages += 1;
                }
            }
            if has_code_anchors && is_active {
                code_anchors_total_pages += 1;
                if is_reader {
                    code_anchors_reader_pages += 1;
                }
            }
        }
    }
    for root_doc in ["README.md", "AGENTS.md"] {
        if let Ok(content) = std::fs::read_to_string(root.join(root_doc)) {
            let (status, _) = parse_frontmatter_status_and_code_anchors(&content);
            page_statuses.insert(root_doc.to_string(), status);
        }
    }

    let reports_dir = root.join("contracts/reports/docs-freshness");
    let ledger = vox_doc_pipeline::claims::FreshnessLedger::load_from_file(
        &reports_dir.join("ledger.v1.json"),
    );
    let mut ledger_states = BTreeMap::new();
    if let Some(ref l) = ledger {
        for page in l.pages.values() {
            let key = match page.state {
                vox_doc_pipeline::claims::DocState::Verified => "verified",
                vox_doc_pipeline::claims::DocState::Drifting => "drifting",
                vox_doc_pipeline::claims::DocState::Broken => "broken",
                vox_doc_pipeline::claims::DocState::Unanchored => "unanchored",
                vox_doc_pipeline::claims::DocState::Historical => "historical",
            };
            *ledger_states.entry(key.to_string()).or_insert(0) += 1;
        }
    }

    let mut cache_verdicts = BTreeMap::new();
    let mut raw_rationales: BTreeMap<String, usize> = BTreeMap::new();
    if let Some(cache) = read_optional_json::<vox_doc_pipeline::claims::llm_verifier::LlmVerifyCache>(
        &reports_dir.join("llm-verify-cache.v1.json"),
    )? {
        for entry in cache.entries.values() {
            let vk = match entry.verdict {
                vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Verified => "verified",
                vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Drifted => "drifted",
                vox_doc_pipeline::claims::llm_verifier::ClaimVerdictKind::Uncertain => "uncertain",
            };
            *cache_verdicts.entry(vk.to_string()).or_insert(0) += 1;
            *raw_rationales
                .entry(normalize_rationale_bucket(&entry.rationale))
                .or_insert(0) += 1;
        }
    }
    let mut ranked_rationales: Vec<(String, usize)> = raw_rationales.into_iter().collect();
    ranked_rationales.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let cache_top_rationales: BTreeMap<String, usize> = ranked_rationales
        .into_iter()
        .take(MAX_TOP_RATIONALES)
        .collect();

    let baseline = read_optional_json::<vox_doc_pipeline::claims::BaselineFile>(
        &reports_dir.join("baseline.v1.json"),
    )?;
    let ratchet = read_optional_json::<vox_doc_pipeline::claims::CorpusRatchetFile>(
        &reports_dir.join("corpus-ratchet.v1.json"),
    )?;
    let metrics = read_optional_json::<vox_doc_pipeline::claims::MetricsFile>(
        &reports_dir.join("metrics.v1.json"),
    )?;
    let findings = read_optional_json::<vox_doc_pipeline::claims::FindingsFile>(
        &reports_dir.join("findings.v1.json"),
    )?;

    let (open_p0, open_p1) = if let Some(ref m) = metrics {
        (m.open_p0, m.open_p1)
    } else if let Some(ref f) = findings {
        let p0 = f
            .findings
            .iter()
            .filter(|x| x.status != "closed" && x.priority_band == "P0")
            .count();
        let p1 = f
            .findings
            .iter()
            .filter(|x| x.status != "closed" && x.priority_band == "P1")
            .count();
        (p0, p1)
    } else {
        (0, 0)
    };

    let mut deficit_identities: Vec<AuditDeficitIdentity> = if let Some(ref f) = findings {
        f.findings
            .iter()
            .map(|item| AuditDeficitIdentity {
                fingerprint: item.fingerprint.clone().unwrap_or_else(|| item.id.clone()),
                norm_page_path: norm_rel_path(
                    item.doc_paths.first().map(String::as_str).unwrap_or(""),
                ),
                raw_text: item.claim_ids.first().cloned().unwrap_or_default(),
                claim_type: item.claim_type.clone(),
                status: item.status.clone(),
            })
            .collect()
    } else if let Some(ref r) = ratchet {
        r.deficits
            .iter()
            .map(|d| AuditDeficitIdentity {
                fingerprint: d.fingerprint.clone(),
                norm_page_path: norm_rel_path(&d.page_path),
                raw_text: d.raw_text.clone(),
                claim_type: "corpus_ratchet".to_string(),
                status: "ratcheted".to_string(),
            })
            .collect()
    } else {
        Vec::new()
    };
    deficit_identities.sort_by(|a, b| {
        (
            &a.norm_page_path,
            &a.raw_text,
            &a.claim_type,
            &a.status,
            &a.fingerprint,
        )
            .cmp(&(
                &b.norm_page_path,
                &b.raw_text,
                &b.claim_type,
                &b.status,
                &b.fingerprint,
            ))
    });

    let (redirects_rule_count, redirected_sources) =
        parse_redirects_rules(&root.join("docs-astro/public/_redirects"))?;

    let head_commit = super::super::git_cmd_isolated(root)
        .args(["rev-parse", "--verify", "HEAD^{commit}"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            ledger
                .as_ref()
                .map(|l| l.head_commit.clone())
                .filter(|s| !s.is_empty())
        });

    Ok(OpenWikiAuditSnapshot {
        schema_version: OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION,
        generated_at: chrono::Utc::now().to_rfc3339(),
        head_commit,
        authored_reader_pages,
        active_non_archive_pages,
        openwiki_auto_reader_pages,
        openwiki_auto_total_pages,
        openwiki_auto_total_regions,
        code_anchors_reader_pages,
        code_anchors_total_pages,
        ledger_states,
        cache_verdicts,
        cache_top_rationales,
        baseline_deficits: baseline.map_or(0, |b| b.deficits.len()),
        ratchet_deficits: ratchet.map_or(0, |r| r.deficits.len()),
        open_p0,
        open_p1,
        redirects_rule_count,
        deficit_identities,
        page_statuses,
        redirected_sources,
    })
}

/// Render an [`super::OpenWikiAuditDelta`] as a concise Markdown summary table.
#[must_use]
pub fn render_openwiki_audit_delta_markdown(d: &super::OpenWikiAuditDelta) -> String {
    let mut out = format!(
        "# OpenWiki Audit Delta (schema v{})\n\n| Metric | Before | After | Delta |\n|---|---:|---:|---:|\n",
        d.schema_version
    );
    for (label, c) in [
        ("Authored reader pages", d.authored_reader_pages),
        ("Active non-archive pages", d.active_non_archive_pages),
        ("`openwiki:auto` reader pages", d.openwiki_auto_reader_pages),
        ("`openwiki:auto` total pages", d.openwiki_auto_total_pages),
        (
            "`openwiki:auto` total regions",
            d.openwiki_auto_total_regions,
        ),
        ("`code_anchors` reader pages", d.code_anchors_reader_pages),
        ("`code_anchors` total pages", d.code_anchors_total_pages),
        ("Baseline deficits", d.baseline_deficits),
        ("Ratchet deficits", d.ratchet_deficits),
        ("Open P0", d.open_p0),
        ("Open P1", d.open_p1),
        ("Redirect rules", d.redirects_rule_count),
    ] {
        out.push_str(&format!(
            "| {label} | {} | {} | {:+} |\n",
            c.before, c.after, c.delta
        ));
    }
    out.push_str(&format!(
        "\n## Deficit Accounting\n\n| Bucket | Count |\n|---|---:|\n\
         | Unchanged (exact fingerprint) | {} |\n\
         | Unchanged (line-shifted identity) | {} |\n\
         | Fixed in active prose | {} |\n\
         | Demoted to research | {} |\n\
         | Consolidated redirect | {} |\n\
         | Newly introduced | {} |\n",
        d.matched_exact_fingerprint,
        d.matched_shifted_identity,
        d.fixed_in_active_prose.len(),
        d.demoted_to_research.len(),
        d.consolidated_redirect.len(),
        d.newly_introduced.len(),
    ));
    for (title, map) in [
        ("Ledger States", &d.ledger_states),
        ("Cache Verdicts", &d.cache_verdicts),
    ] {
        if !map.is_empty() {
            out.push_str(&format!(
                "\n## {title}\n\n| Key | Before | After | Delta |\n|---|---:|---:|---:|\n"
            ));
            for (k, c) in map {
                out.push_str(&format!(
                    "| `{k}` | {} | {} | {:+} |\n",
                    c.before, c.after, c.delta
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_openwiki_audit_snapshot_handles_missing_and_populated_reports() {
        let empty = tempfile::tempdir().expect("empty tempdir");
        let empty_snap =
            capture_openwiki_audit_snapshot(empty.path()).expect("empty repo snapshot");
        assert_eq!(
            empty_snap.schema_version,
            OPENWIKI_AUDIT_SNAPSHOT_SCHEMA_VERSION
        );
        assert_eq!(empty_snap.authored_reader_pages, 0);
        assert_eq!(empty_snap.baseline_deficits, 0);
        assert_eq!(empty_snap.ratchet_deficits, 0);
        assert_eq!(empty_snap.redirects_rule_count, 0);
        assert!(empty_snap.deficit_identities.is_empty());

        let populated = tempfile::tempdir().expect("populated tempdir");
        let root = populated.path();
        std::fs::create_dir_all(root.join("docs/src/reference")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/architecture")).unwrap();
        std::fs::create_dir_all(root.join("docs/src/archive")).unwrap();
        std::fs::create_dir_all(root.join("contracts/reports/docs-freshness")).unwrap();
        std::fs::create_dir_all(root.join("docs-astro/public")).unwrap();

        std::fs::write(
            root.join("docs/src/reference/cli.md"),
            "---\ntitle: \"CLI\"\nstatus: \"current\"\ncode_anchors:\n  - \"crates/vox-cli/src/main.rs\"\n---\n\n# CLI\n\n<!-- openwiki:auto:start id=\"cli-cmds\" -->\nauto\n<!-- openwiki:auto:end -->\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/architecture/notes.md"),
            "---\ntitle: \"Notes\"\nstatus: \"research\"\n---\n\n# Notes\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs/src/archive/old.md"),
            "---\ntitle: \"Old\"\nstatus: \"deprecated\"\n---\n\n# Old\n",
        )
        .unwrap();
        std::fs::write(
            root.join("docs-astro/public/_redirects"),
            "# comment\n/ref/cli/ /reference/cli/ 301\n",
        )
        .unwrap();
        std::fs::write(
            root.join("contracts/reports/docs-freshness/baseline.v1.json"),
            r#"{"schema_version":1,"generated_at":"2026-12-27T00:00:00Z","deficits":[]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("contracts/reports/docs-freshness/corpus-ratchet.v1.json"),
            r#"{"schema_version":1,"generated_at":"2026-12-27T00:00:00Z","deficits":[{"fingerprint":"fp1","page_path":"docs/src/architecture/notes.md","raw_text":"vox-pm"}]}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("contracts/reports/docs-freshness/llm-verify-cache.v1.json"),
            r#"{"entries":{"k1":{"doc_path":"docs/src/reference/cli.md","line":5,"verdict":"verified","evidence_citations":["[crates/vox-cli/src/main.rs:L1-L5]"],"rationale":"Matches code","estimated_tokens":10}},"cache_hits":0,"cache_misses":1,"tokens_spent":10}"#,
        )
        .unwrap();

        let snap = capture_openwiki_audit_snapshot(root).expect("populated snapshot");
        assert_eq!(snap.authored_reader_pages, 1);
        assert_eq!(snap.active_non_archive_pages, 2);
        assert_eq!(snap.openwiki_auto_reader_pages, 1);
        assert_eq!(snap.openwiki_auto_total_pages, 1);
        assert_eq!(snap.openwiki_auto_total_regions, 1);
        assert_eq!(snap.code_anchors_reader_pages, 1);
        assert_eq!(snap.code_anchors_total_pages, 1);
        assert_eq!(snap.baseline_deficits, 0);
        assert_eq!(snap.ratchet_deficits, 1);
        assert_eq!(snap.redirects_rule_count, 1);
        assert_eq!(snap.cache_verdicts.get("verified"), Some(&1));
        assert_eq!(snap.cache_top_rationales.get("Matches code"), Some(&1));
        assert_eq!(snap.deficit_identities.len(), 1);
        assert_eq!(snap.deficit_identities[0].fingerprint, "fp1");

        let out_file = root.join("snap.json");
        std::fs::write(&out_file, serde_json::to_string_pretty(&snap).unwrap()).unwrap();
        let reloaded = load_openwiki_audit_snapshot(root, Path::new("snap.json")).unwrap();
        assert!(snap.same_semantic_content(&reloaded));

        let delta = super::super::compare_openwiki_audit_snapshots(&snap, &reloaded).unwrap();
        let md = render_openwiki_audit_delta_markdown(&delta);
        assert!(md.contains("# OpenWiki Audit Delta (schema v1)"));
        assert!(md.contains("## Cache Verdicts"));
    }
}
