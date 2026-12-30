//! Phase 720 (`ORG-02`, `ORG-03`): Deterministic documentation corpus lifecycle triage,
//! `status: "research"` demotion with protected-set enforcement, and 5-category ratchet burn-down
//! reporting distinguishing fixed active prose vs. demoted/excluded deficits.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;
use walkdir::WalkDir;

use super::consolidation::{
    is_managed_redirect_source_doc, load_managed_redirect_source_routes, starlight_doc_slug,
};
use super::extractor::is_non_prescriptive_document;
use super::findings::RealityAuditFinding;
use super::gate::{CorpusRatchetFile, is_active_corpus_page};
use super::resolver::GroundTruthRegistry;
use std::collections::VecDeque;

static RE_ISO_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b20\d{2}-\d{2}-\d{2}\b").unwrap());
static RE_DOCS_SRC_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"docs/src/[A-Za-z0-9_./-]+\.mdx?").unwrap());
static RE_BARE_MD_FILENAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[^A-Za-z0-9_./-])([A-Za-z0-9][A-Za-z0-9_.-]*\.mdx?)\b").unwrap()
});
static RE_VOXLANG_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\((https://voxlang\.org/[^)]+)\)").unwrap());
static RE_ARCH_HISTORICAL_STEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[-_])(plan|audit|spike|outcome|handoff|backlog|research|findings|scoping|snapshot|ledger|inventory)(?:$|[-_])|(?:[-_])(spec|design|strategy)-20\d{2}(?:$|[-_])").unwrap()
});
static RE_ARCH_ADR_STEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^adr-\d+-").unwrap());
static RE_ADR_TRANSIENT_STEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[-_])(spike|eval|audit)(?:$|[-_])").unwrap());
static RE_ADR_SUPERSEDED_BODY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)^(?:\*\*status\*\*\s*:|\*\*status:\*\*|status\s*:)\s*superseded\b").unwrap()
});
static RE_ARCH_TRANSIENT_BODY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:\*\*status\*\*|status)\s*:\s*(?:superseded|deprecated|historical|archived|draft|obsolete|retired)\b")
        .unwrap()
});
static RE_TRUE_SSOT_STEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[-_])ssot(?:[-_](?:202\d|v\d+(?:\.\d+)?))?$").unwrap());

const DEFAULT_HISTORICAL_TRAINING_RATIONALE: &str =
    "Historical architecture and design context retained for model grounding.";

const LLMS_NEEDS_REVIEW_HEADING: &str = "## Needs review (not yet verified)";
const PINNED_HUB_DOCS: &[&str] = &[
    "docs/src/architecture/where-things-live.md",
    "docs/src/architecture/v1-release-criteria.md",
    "docs/src/architecture/git-concurrency-policy.md",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleDisposition {
    KeepActive,
    AlreadyNonCurrent,
    ProtectedActive,
    ProtectedStaleNeedsManualReplacement,
    DemoteToResearch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageLifecycleRecord {
    pub doc_path: String,
    pub current_status: String,
    pub disposition: LifecycleDisposition,
    pub reasons: Vec<String>,
    pub protection_reasons: Vec<String>,
    pub dead_mentions_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifecycleTriageReport {
    pub schema_version: u32,
    pub architecture_files_scanned: usize,
    pub architecture_top_level_scanned: usize,
    pub adr_files_scanned: usize,
    pub demote_to_research_count: usize,
    pub protected_count: usize,
    pub protected_stale_pages: Vec<PageLifecycleRecord>,
    pub pages: Vec<PageLifecycleRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RatchetCategory {
    Readme,
    Adr,
    Dated,
    ArchOther,
    Other,
}

impl RatchetCategory {
    #[must_use]
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Readme => "README",
            Self::Adr => "adr",
            Self::Dated => "dated",
            Self::ArchOther => "arch-other",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryBurndownStats {
    pub before: usize,
    pub fixed_in_active_prose: usize,
    pub demoted_or_excluded: usize,
    pub remaining: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatchetBurndownReport {
    pub schema_version: u32,
    pub total_before: usize,
    pub total_fixed_in_active_prose: usize,
    pub total_demoted_or_excluded: usize,
    pub total_remaining: usize,
    pub baseline_reader_facing_deficits: usize,
    pub categories: BTreeMap<String, CategoryBurndownStats>,
}

#[derive(Debug, Deserialize)]
struct CanonicalMapFile {
    #[serde(default)]
    domains: Vec<CanonicalMapDomain>,
}

#[derive(Debug, Deserialize)]
struct CanonicalMapDomain {
    #[serde(default)]
    canon_doc: Option<String>,
}

fn norm_rel_path(path: &str) -> String {
    path.replace('\\', "/").trim_start_matches("./").to_string()
}

fn push_reason(map: &mut BTreeMap<String, Vec<String>>, doc_path: &str, reason: &str) {
    let key = norm_rel_path(doc_path);
    let entry = map.entry(key).or_default();
    if !entry.iter().any(|r| r == reason) {
        entry.push(reason.to_string());
    }
}

/// True only for genuine SSOT stems (`*-ssot.md`, `*_ssot.md`, `*-ssot-202\d.md`, `*-ssot-v\d+.md`),
/// excluding derivative audits, handoffs, plans, and spikes (`*-ssot-audit*`, `*-ssot-plan*`, etc.).
fn is_ssot_filename(fname_lower: &str) -> bool {
    let Some(stem) = fname_lower
        .strip_suffix(".mdx")
        .or_else(|| fname_lower.strip_suffix(".md"))
    else {
        return false;
    };
    RE_TRUE_SSOT_STEM.is_match(stem)
}

/// Collect all protected documentation paths and their protection reasons (`ORG-02`):
/// 1. `*.generated.md`, `index.md`, `index.mdx`, `README.md`
/// 2. `*-ssot*.md` / `*_ssot*.md` and pinned hubs (`where-things-live.md`, `v1-release-criteria.md`, `git-concurrency-policy.md`)
/// 3. `contracts/documentation/canonical-map.v1.yaml` `canon_doc`s
/// 4. All `docs/src/...` paths referenced in `docs/src/architecture/layers.toml`
/// 5. Direct curated `https://voxlang.org/...` links in `docs/src/.well-known/llms.txt`
pub fn collect_protected_lifecycle_paths(repo_root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut protected: BTreeMap<String, Vec<String>> = BTreeMap::new();

    // Pinned hubs
    for hub in PINNED_HUB_DOCS {
        push_reason(&mut protected, hub, "pinned-hub");
    }

    // Walk docs/src for generated docs, entrypoints, SSOTs, and build slug lookup for llms.txt
    let docs_dir = repo_root.join("docs/src");
    let mut slug_to_doc: HashMap<String, String> = HashMap::new();
    if docs_dir.is_dir() {
        for entry in WalkDir::new(&docs_dir)
            .follow_links(false)
            .into_iter()
            .flatten()
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext != "md" && ext != "mdx" {
                continue;
            }
            let Ok(rel) = path.strip_prefix(repo_root) else {
                continue;
            };
            let rel_str = norm_rel_path(&rel.to_string_lossy());
            let rel_from_docs = rel_str.strip_prefix("docs/src/").unwrap_or(&rel_str);
            slug_to_doc.insert(starlight_doc_slug(rel_from_docs), rel_str.clone());
            let clean_no_ext = rel_from_docs
                .strip_suffix(".mdx")
                .or_else(|| rel_from_docs.strip_suffix(".md"))
                .unwrap_or(rel_from_docs)
                .to_ascii_lowercase();
            slug_to_doc
                .entry(clean_no_ext)
                .or_insert_with(|| rel_str.clone());

            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if fname.ends_with(".generated.md") {
                push_reason(&mut protected, &rel_str, "generated-doc");
            }
            if matches!(fname.as_str(), "index.md" | "index.mdx" | "readme.md") {
                push_reason(&mut protected, &rel_str, "section-entrypoint");
            }
            if is_ssot_filename(&fname) {
                push_reason(&mut protected, &rel_str, "ssot-doc");
            }
        }
    }

    // canonical-map.v1.yaml canon_docs
    let canonical_map_path = repo_root.join("contracts/documentation/canonical-map.v1.yaml");
    if let Ok(text) = fs::read_to_string(&canonical_map_path)
        && let Ok(parsed) = serde_yaml::from_str::<CanonicalMapFile>(&text)
    {
        for domain in parsed.domains {
            if let Some(canon) = domain.canon_doc {
                push_reason(&mut protected, &canon, "canonical-map.v1.yaml");
            }
        }
    }

    // layers.toml referenced docs/src/... paths and bare .md/.mdx filenames in architecture/ or adr/
    let layers_path = repo_root.join("docs/src/architecture/layers.toml");
    if let Ok(text) = fs::read_to_string(&layers_path) {
        for mat in RE_DOCS_SRC_PATH.find_iter(&text) {
            push_reason(&mut protected, mat.as_str(), "layers.toml");
        }
        for cap in RE_BARE_MD_FILENAME.captures_iter(&text) {
            let fname = &cap[1];
            for dir in ["docs/src/architecture", "docs/src/adr"] {
                let candidate = format!("{dir}/{fname}");
                if repo_root.join(&candidate).is_file() {
                    push_reason(&mut protected, &candidate, "layers.toml");
                }
            }
        }
    }

    // Direct curated docs/src/.well-known/llms.txt links
    let llms_path = repo_root.join("docs/src/.well-known/llms.txt");
    if let Ok(text) = fs::read_to_string(&llms_path) {
        let mut in_needs_review = false;
        for line in text.lines() {
            if line.starts_with("## ") {
                in_needs_review = line.trim_end() == LLMS_NEEDS_REVIEW_HEADING;
            }
            if in_needs_review {
                continue;
            }
            for cap in RE_VOXLANG_LINK.captures_iter(line) {
                let url = cap[2].trim();
                let Some(rest) = url.strip_prefix("https://voxlang.org/") else {
                    continue;
                };
                let clean = rest
                    .split('#')
                    .next()
                    .unwrap_or(rest)
                    .split('?')
                    .next()
                    .unwrap_or(rest)
                    .trim_matches('/')
                    .to_ascii_lowercase();
                if let Some(doc_path) = slug_to_doc.get(&clean) {
                    push_reason(&mut protected, doc_path, "llms.txt");
                }
            }
        }
    }

    for reasons in protected.values_mut() {
        reasons.sort();
    }
    protected
}

/// True when a page claims to describe how things are now, going by its frontmatter `status`.
#[must_use]
pub fn describes_the_present(content: &str) -> bool {
    !matches!(
        extract_frontmatter_status_and_body(content).0.as_str(),
        "legacy" | "deprecated" | "research" | "roadmap" | "archived" | "superseded"
    )
}

fn extract_frontmatter_status_and_body(content: &str) -> (String, Option<String>, &str) {
    let trimmed = content.trim_start_matches('\u{feff}');
    let mut status = "current".to_string();
    let mut category = None;
    let mut body = trimmed;

    let open_len = if trimmed.starts_with("---\r\n") {
        5
    } else if trimmed.starts_with("---\n") {
        4
    } else {
        0
    };

    if open_len > 0 {
        let after_open = &trimmed[open_len..];
        let mut offset = 0usize;
        let mut fm_end = None;
        let mut body_start = None;
        for line in after_open.split_inclusive('\n') {
            let clean = line.trim_end_matches(&['\r', '\n'][..]).trim();
            if clean == "---" || clean == "..." {
                fm_end = Some(offset);
                body_start = Some(offset + line.len());
                break;
            }
            offset += line.len();
        }
        if let (Some(end), Some(b_start)) = (fm_end, body_start) {
            let fm_slice = &after_open[..end];
            body = &after_open[b_start..];
            if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(fm_slice)
                && let Some(map) = yaml.as_mapping()
            {
                if let Some(s) = map
                    .get(serde_yaml::Value::String("status".to_string()))
                    .and_then(|v| v.as_str())
                    && !s.trim().is_empty()
                {
                    status = s.trim().to_ascii_lowercase();
                }
                if let Some(c) = map
                    .get(serde_yaml::Value::String("category".to_string()))
                    .and_then(|v| v.as_str())
                    && !c.trim().is_empty()
                {
                    category = Some(c.trim().to_ascii_lowercase());
                }
            } else {
                for line in fm_slice.lines() {
                    let t = line.trim();
                    if let Some(v) = t.strip_prefix("status:") {
                        let s = v
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_ascii_lowercase();
                        if !s.is_empty() {
                            status = s;
                        }
                    } else if let Some(v) = t.strip_prefix("category:") {
                        let c = v
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_ascii_lowercase();
                        if !c.is_empty() {
                            category = Some(c);
                        }
                    }
                }
            }
        }
    }

    (status, category, body)
}

fn body_header_matches(body: &str, re: &Regex) -> bool {
    let mut in_fence = false;
    for line in body.lines().take(45) {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if re.is_match(trimmed) {
            return true;
        }
    }
    false
}

/// Deterministically classify every `.md`/`.mdx` file in `docs/src/architecture/` and `docs/src/adr/` (`ORG-02`).
pub fn triage_corpus_lifecycle(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
) -> Result<LifecycleTriageReport, String> {
    triage_corpus_lifecycle_with_min_age(repo_root, registry, 0)
}

/// Like [`triage_corpus_lifecycle`], but when `min_age_days > 0`, reads substantive commit timestamps
/// via [`super::prune::try_get_substantive_git_dates`] (propagating git failures) and skips demoting
/// any page whose newest commit is missing or strictly fewer than `min_age_days` days old (`TRIAGE-01`).
pub fn triage_corpus_lifecycle_with_min_age(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    min_age_days: u64,
) -> Result<LifecycleTriageReport, String> {
    let git_dates = if min_age_days > 0 {
        Some(super::prune::try_get_substantive_git_dates(repo_root)?)
    } else {
        None
    };
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    triage_corpus_lifecycle_inner(
        repo_root,
        registry,
        min_age_days,
        git_dates.as_ref(),
        now_ts,
    )
}

fn triage_corpus_lifecycle_inner(
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    min_age_days: u64,
    git_dates: Option<&HashMap<String, u64>>,
    now_ts: u64,
) -> Result<LifecycleTriageReport, String> {
    let protected_map = collect_protected_lifecycle_paths(repo_root);
    let arch_dir = repo_root.join("docs/src/architecture");
    let adr_dir = repo_root.join("docs/src/adr");

    let mut targets: Vec<String> = Vec::new();
    let mut architecture_files_scanned = 0usize;
    let mut architecture_top_level_scanned = 0usize;
    let mut adr_files_scanned = 0usize;

    for (dir, is_arch) in [(&arch_dir, true), (&adr_dir, false)] {
        if !dir.is_dir() {
            continue;
        }
        for entry in WalkDir::new(dir).follow_links(false).into_iter().flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if ext != "md" && ext != "mdx" {
                continue;
            }
            let Ok(rel) = path.strip_prefix(repo_root) else {
                continue;
            };
            let rel_str = norm_rel_path(&rel.to_string_lossy());
            if is_arch {
                architecture_files_scanned += 1;
                if path.parent() == Some(arch_dir.as_path()) {
                    architecture_top_level_scanned += 1;
                }
            } else {
                adr_files_scanned += 1;
            }
            targets.push(rel_str);
        }
    }
    targets.sort();

    let mut pages = Vec::with_capacity(targets.len());
    let mut protected_stale_pages = Vec::new();
    let mut demote_to_research_count = 0usize;
    let mut protected_count = 0usize;

    for rel_str in targets {
        let full = repo_root.join(&rel_str);
        let content = fs::read_to_string(&full)
            .map_err(|e| format!("failed to read {}: {e}", full.display()))?;
        let (current_status, _category, body) = extract_frontmatter_status_and_body(&content);
        let resolved = super::scan_file(Path::new(&rel_str), &content, registry);
        let dead_mentions_count = resolved
            .iter()
            .filter(|m| m.is_actionable_deficit())
            .count();

        let protection_reasons = protected_map.get(&rel_str).cloned().unwrap_or_default();

        let fname = Path::new(&rel_str)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let stem = Path::new(&rel_str)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let mut demotion_reasons = Vec::new();
        let is_adr_doc = rel_str.starts_with("docs/src/adr/")
            || (rel_str.starts_with("docs/src/architecture/") && RE_ARCH_ADR_STEM.is_match(&stem));
        if is_adr_doc {
            if RE_ADR_TRANSIENT_STEM.is_match(&stem) {
                demotion_reasons.push("adr-transient-stem".to_string());
            }
            if body_header_matches(body, &RE_ADR_SUPERSEDED_BODY) {
                demotion_reasons.push("adr-superseded".to_string());
            }
        } else if rel_str.starts_with("docs/src/architecture/") {
            if RE_ISO_DATE.is_match(fname) {
                demotion_reasons.push("iso-dated-filename".to_string());
            }
            if rel_str.starts_with("docs/src/architecture/history/")
                || rel_str.starts_with("docs/src/architecture/planning-meta/")
                || rel_str.starts_with("docs/src/architecture/fableforge-impl/")
            {
                demotion_reasons.push("historical-subdirectory".to_string());
            }
            if RE_ARCH_HISTORICAL_STEM.is_match(&stem) {
                demotion_reasons.push("historical-artifact-stem".to_string());
            }
            if body_header_matches(body, &RE_ARCH_TRANSIENT_BODY)
                || body_header_matches(body, &RE_ADR_SUPERSEDED_BODY)
            {
                demotion_reasons.push("body-superseded-or-transient".to_string());
            }
        }

        let is_non_current = !describes_the_present(&content);
        let (disposition, reasons) = if !protection_reasons.is_empty() {
            protected_count += 1;
            if is_non_current || dead_mentions_count > 0 || !demotion_reasons.is_empty() {
                let mut stale_reasons = demotion_reasons;
                if is_non_current {
                    stale_reasons.push(format!("existing-status:{current_status}"));
                }
                if dead_mentions_count > 0 {
                    stale_reasons.push(format!("dead-mentions:{dead_mentions_count}"));
                }
                (
                    LifecycleDisposition::ProtectedStaleNeedsManualReplacement,
                    stale_reasons,
                )
            } else {
                (LifecycleDisposition::ProtectedActive, Vec::new())
            }
        } else if is_non_current {
            (
                LifecycleDisposition::AlreadyNonCurrent,
                vec![format!("existing-status:{current_status}")],
            )
        } else if !demotion_reasons.is_empty() {
            let commit_ts = git_dates.and_then(|dates| dates.get(&rel_str).copied());
            let too_recent = min_age_days > 0
                && commit_ts.is_none_or(|ts| now_ts.saturating_sub(ts) / 86_400 < min_age_days);
            if too_recent {
                let reason = if commit_ts.is_none() {
                    format!("missing git history or untracked (< {min_age_days} days)")
                } else {
                    format!("recently edited (< {min_age_days} days)")
                };
                (LifecycleDisposition::KeepActive, vec![reason])
            } else {
                demote_to_research_count += 1;
                (LifecycleDisposition::DemoteToResearch, demotion_reasons)
            }
        } else {
            (LifecycleDisposition::KeepActive, Vec::new())
        };

        let record = PageLifecycleRecord {
            doc_path: rel_str,
            current_status,
            disposition,
            reasons,
            protection_reasons,
            dead_mentions_count,
        };
        if disposition == LifecycleDisposition::ProtectedStaleNeedsManualReplacement {
            protected_stale_pages.push(record.clone());
        }
        pages.push(record);
    }

    Ok(LifecycleTriageReport {
        schema_version: 1,
        architecture_files_scanned,
        architecture_top_level_scanned,
        adr_files_scanned,
        demote_to_research_count,
        protected_count,
        protected_stale_pages,
        pages,
    })
}

/// Update or insert `status: "research"` in YAML frontmatter while preserving UTF-8 BOM and LF/CRLF (`ORG-02`).
///
/// If frontmatter declares `training_eligible: true` without `training_rationale:`, inserts a default
/// rationale so the document remains lint-valid. Frontmatter-less documents are returned unchanged so
/// schema-invalid `status`-only frontmatter is never synthesized.
pub fn demote_to_research_markdown(markdown: &str) -> String {
    let (bom, rest) = match markdown.strip_prefix('\u{feff}') {
        Some(r) => ("\u{feff}", r),
        None => ("", markdown),
    };
    let eol = if rest.contains("\r\n") { "\r\n" } else { "\n" };

    let open_len = if rest.starts_with("---\r\n") {
        5
    } else if rest.starts_with("---\n") {
        4
    } else {
        0
    };

    if open_len == 0 {
        return markdown.to_string();
    }

    let open_delim = &rest[..open_len];
    let after_open = &rest[open_len..];
    let mut offset = 0usize;
    let mut fm_end = None;
    for line in after_open.split_inclusive('\n') {
        let clean = line.trim_end_matches(&['\r', '\n'][..]).trim();
        if clean == "---" || clean == "..." {
            fm_end = Some(offset);
            break;
        }
        offset += line.len();
    }

    let Some(end) = fm_end else {
        return markdown.to_string();
    };

    let fm_slice = &after_open[..end];
    let tail = &after_open[end..];

    let mut training_eligible_true = false;
    let mut has_training_rationale = false;
    if let Ok(yaml) = serde_yaml::from_str::<serde_yaml::Value>(fm_slice)
        && let Some(map) = yaml.as_mapping()
    {
        training_eligible_true = map
            .get(serde_yaml::Value::String("training_eligible".to_string()))
            .is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"));
        has_training_rationale =
            map.contains_key(serde_yaml::Value::String("training_rationale".to_string()));
    } else {
        for line in fm_slice.lines() {
            let trimmed = line.trim();
            if let Some(v) = trimmed.strip_prefix("training_eligible:")
                && v.trim().trim_matches('"').trim_matches('\'') == "true"
            {
                training_eligible_true = true;
            }
            if trimmed.starts_with("training_rationale:") {
                has_training_rationale = true;
            }
        }
    }

    let mut updated_fm = String::with_capacity(fm_slice.len() + 128);
    let mut replaced_status = false;

    for line in fm_slice.split_inclusive('\n') {
        let line_eol = if line.ends_with("\r\n") {
            "\r\n"
        } else if line.ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let content_part = line.trim_end_matches(&['\r', '\n'][..]);
        if !replaced_status && content_part.starts_with("status:") {
            updated_fm.push_str("status: \"research\"");
            updated_fm.push_str(if line_eol.is_empty() { eol } else { line_eol });
            replaced_status = true;
        } else {
            updated_fm.push_str(line);
        }
    }

    if !replaced_status {
        if !updated_fm.is_empty() && !updated_fm.ends_with('\n') {
            updated_fm.push_str(eol);
        }
        updated_fm.push_str("status: \"research\"");
        updated_fm.push_str(eol);
    }

    if training_eligible_true && !has_training_rationale {
        if !updated_fm.is_empty() && !updated_fm.ends_with('\n') {
            updated_fm.push_str(eol);
        }
        updated_fm.push_str(&format!(
            "training_rationale: \"{DEFAULT_HISTORICAL_TRAINING_RATIONALE}\"{eol}"
        ));
    }

    format!("{bom}{open_delim}{updated_fm}{tail}")
}

/// Apply `status: "research"` demotions on disk for all `DemoteToResearch` entries in `report` (`ORG-02`, `TRIAGE-01`).
/// Validates every target path through [`super::llm_verifier::validate_jailed_doc_path`] and
/// refuses paths outside `docs/src/` or matching `*.generated.md`.
pub fn apply_lifecycle_demotions(
    repo_root: &Path,
    report: &LifecycleTriageReport,
) -> Result<Vec<String>, String> {
    let mut modified = Vec::new();
    for page in &report.pages {
        if page.disposition != LifecycleDisposition::DemoteToResearch {
            continue;
        }
        let canon_full = super::llm_verifier::validate_jailed_doc_path(repo_root, &page.doc_path)?;
        let rel = norm_rel_path(&page.doc_path);
        let lower = rel.to_ascii_lowercase();
        if !rel.starts_with("docs/src/")
            || lower.ends_with(".generated.md")
            || lower.ends_with(".generated.mdx")
        {
            return Err(format!(
                "refusing protected or out-of-scope demotion path: {}",
                page.doc_path
            ));
        }

        let original = fs::read_to_string(&canon_full)
            .map_err(|e| format!("failed to read {}: {e}", canon_full.display()))?;
        let updated = demote_to_research_markdown(&original);
        if updated != original {
            fs::write(&canon_full, updated)
                .map_err(|e| format!("failed to write {}: {e}", canon_full.display()))?;
            modified.push(rel);
        } else {
            eprintln!(
                "warning: skipping lifecycle demotion for `{rel}`: file lacks valid YAML frontmatter or already matches target status"
            );
        }
    }
    Ok(modified)
}

/// Partition a documentation path into one of the 5 Phase 720 ratchet burn-down categories (`ORG-03`).
#[must_use]
pub fn classify_ratchet_category(page_path: &str) -> RatchetCategory {
    let norm = norm_rel_path(page_path);
    if norm == "README.md" {
        RatchetCategory::Readme
    } else if norm.starts_with("docs/src/adr/") {
        RatchetCategory::Adr
    } else if RE_ISO_DATE.is_match(&norm) {
        RatchetCategory::Dated
    } else if norm.starts_with("docs/src/architecture/") {
        RatchetCategory::ArchOther
    } else {
        RatchetCategory::Other
    }
}

fn page_is_demoted_or_excluded(
    repo_root: &Path,
    page_path: &str,
    managed_froms: &HashSet<String>,
) -> bool {
    let norm = norm_rel_path(page_path);
    if !is_active_corpus_page(&norm)
        || is_managed_redirect_source_doc(repo_root, &norm, managed_froms)
    {
        return true;
    }
    let full = repo_root.join(&norm);
    let Ok(content) = fs::read_to_string(&full) else {
        return true;
    };
    is_non_prescriptive_document(Path::new(&norm), &content)
}

/// Compute a schema-versioned 5-category before/after ratchet burn-down report (`ORG-03`),
/// preserving the exact accounting invariant `before = fixed_in_active_prose + demoted_or_excluded + remaining`.
pub fn compute_ratchet_burndown_report(
    repo_root: &Path,
    before_ratchet: &CorpusRatchetFile,
    live_findings: &[RealityAuditFinding],
    reader_baseline_len: usize,
) -> RatchetBurndownReport {
    let mut categories: BTreeMap<String, CategoryBurndownStats> = BTreeMap::new();
    for cat in [
        RatchetCategory::Readme,
        RatchetCategory::Adr,
        RatchetCategory::Dated,
        RatchetCategory::ArchOther,
        RatchetCategory::Other,
    ] {
        categories.insert(cat.as_key().to_string(), CategoryBurndownStats::default());
    }

    // Two-pass one-for-one matching: exact fingerprints first, then shifted (page_path, raw_text).
    let active_fps: HashSet<&str> = live_findings
        .iter()
        .map(|f| f.fingerprint.as_deref().unwrap_or(&f.id))
        .collect();
    let mut matched_exact = vec![false; before_ratchet.deficits.len()];
    let mut consumed_fps: HashSet<String> = HashSet::new();
    for (idx, deficit) in before_ratchet.deficits.iter().enumerate() {
        if active_fps.contains(deficit.fingerprint.as_str())
            && consumed_fps.insert(deficit.fingerprint.clone())
        {
            matched_exact[idx] = true;
        }
    }

    let mut unmatched_by_page_raw: HashMap<(String, String), VecDeque<String>> = HashMap::new();
    let mut queued_fps: HashSet<&str> = HashSet::new();
    for f in live_findings {
        let fp = f.fingerprint.as_deref().unwrap_or(&f.id);
        if consumed_fps.contains(fp) || !queued_fps.insert(fp) {
            continue;
        }
        if let Some(raw) = f.claim_ids.first() {
            for p in &f.doc_paths {
                unmatched_by_page_raw
                    .entry((norm_rel_path(p), raw.clone()))
                    .or_default()
                    .push_back(fp.to_string());
            }
        }
    }

    let managed_froms = load_managed_redirect_source_routes(repo_root);
    let mut page_demoted_cache: HashMap<String, bool> = HashMap::new();
    for (idx, deficit) in before_ratchet.deficits.iter().enumerate() {
        let norm_page = norm_rel_path(&deficit.page_path);
        let cat_key = classify_ratchet_category(&norm_page).as_key();
        let entry = categories.get_mut(cat_key).expect("category initialized");
        entry.before += 1;

        let still_active = if matched_exact[idx] {
            true
        } else if let Some(queue) =
            unmatched_by_page_raw.get_mut(&(norm_page.clone(), deficit.raw_text.clone()))
        {
            let mut found = false;
            while let Some(cand_fp) = queue.pop_front() {
                if consumed_fps.insert(cand_fp) {
                    found = true;
                    break;
                }
            }
            found
        } else {
            false
        };

        if still_active {
            entry.remaining += 1;
        } else {
            let is_demoted = *page_demoted_cache
                .entry(norm_page.clone())
                .or_insert_with(|| {
                    page_is_demoted_or_excluded(repo_root, &norm_page, &managed_froms)
                });
            if is_demoted {
                entry.demoted_or_excluded += 1;
            } else {
                entry.fixed_in_active_prose += 1;
            }
        }
    }

    let total_before = categories.values().map(|s| s.before).sum();
    let total_fixed_in_active_prose = categories.values().map(|s| s.fixed_in_active_prose).sum();
    let total_demoted_or_excluded = categories.values().map(|s| s.demoted_or_excluded).sum();
    let total_remaining = categories.values().map(|s| s.remaining).sum();

    RatchetBurndownReport {
        schema_version: 1,
        total_before,
        total_fixed_in_active_prose,
        total_demoted_or_excluded,
        total_remaining,
        baseline_reader_facing_deficits: reader_baseline_len,
        categories,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claims::findings::FindingScores;
    use crate::claims::gate::GrandfatheredDeficit;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempRepoGuard(PathBuf);

    impl TempRepoGuard {
        fn new(label: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "vox-lifecycle-test-{label}-{}-{seq}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create temp repo");
            Self(dir)
        }

        fn write(&self, rel: &str, content: &str) {
            let full = self.0.join(rel);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("create parent dirs");
            }
            fs::write(full, content).expect("write fixture file");
        }
    }

    impl Drop for TempRepoGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_finding(fp: &str, doc_path: &str, raw: &str) -> RealityAuditFinding {
        RealityAuditFinding {
            id: format!("finding-{fp}"),
            claim_ids: vec![raw.to_string()],
            doc_paths: vec![doc_path.to_string()],
            code_paths: Vec::new(),
            contract_paths: Vec::new(),
            claim_type: "normative_requirement".to_string(),
            classification: "DocDeficit".to_string(),
            secondary_tags: Vec::new(),
            scores: FindingScores {
                impact: 2,
                blast_radius: 2,
                staleness: 2,
                enforcement_gap: 3,
                tractability: 3,
            },
            priority_score: 16,
            priority_band: "P1".to_string(),
            recommended_action: "Update mention".to_string(),
            owner_candidate: None,
            status: "new".to_string(),
            notes: None,
            source: Some("mention_extractor".to_string()),
            fingerprint: Some(fp.to_string()),
            detector: Some("mention_extractor::cratename".to_string()),
        }
    }

    #[test]
    fn triage_corpus_lifecycle_demotes_dated_plans_spikes_and_superseded_adrs_while_protecting_ssots_layers_and_llms()
     {
        let repo = TempRepoGuard::new("triage");

        repo.write(
            "docs/src/architecture/layers.toml",
            concat!(
                "# See docs/src/architecture/crate-structure-audit-2026-05-15.md.\n",
                "[crates]\n",
                "vox-demo = { plan = \"docs/src/architecture/crate-structure-audit-2026-05-15.md\", layer = 1 }\n",
            ),
        );
        repo.write(
            "docs/src/.well-known/llms.txt",
            concat!(
                "# LLM Index\n",
                "- [Wire Format](https://voxlang.org/architecture/wire-format-v1-ssot/)\n",
                "- [ADR 021](https://voxlang.org/adr/021-generated-workflow-durability-parity/)\n",
            ),
        );
        repo.write(
            "contracts/documentation/canonical-map.v1.yaml",
            concat!(
                "schema_version: 1\n",
                "domains:\n",
                "  - id: wire-format\n",
                "    canon_doc: docs/src/architecture/wire-format-v1-ssot.md\n",
                "    aliases: []\n",
            ),
        );

        repo.write(
            "docs/src/architecture/wire-format-v1-ssot.md",
            "---\ntitle: \"Wire Format v1 SSOT\"\nstatus: \"current\"\n---\n\n# Wire Format\n\nClean prose without dead tokens.\n",
        );
        repo.write(
            "docs/src/architecture/where-things-live.md",
            "---\ntitle: \"Where Things Live\"\nstatus: \"current\"\n---\n\n# Where Things Live\n\nClean hub page.\n",
        );
        repo.write(
            "docs/src/architecture/subsystems/core.generated.md",
            "---\ntitle: \"Core Subsystem\"\nstatus: \"current\"\n---\n\n# Core\n",
        );
        repo.write(
            "docs/src/architecture/crate-structure-audit-2026-05-15.md",
            "---\ntitle: \"Crate Structure Audit\"\nstatus: \"current\"\n---\n\n# Audit\n\nUse `vox-pm` for packaging.\n",
        );
        repo.write(
            "docs/src/architecture/2026-05-08-followup-plan.md",
            "---\ntitle: \"Followup Plan\"\nstatus: \"current\"\n---\n\n# Plan\n\nHistorical sprint plan.\n",
        );
        repo.write(
            "docs/src/architecture/widget-gap-audit-2026.md",
            "---\ntitle: \"Widget Gap Audit\"\nstatus: \"current\"\n---\n\n# Audit\n\nHistorical audit.\n",
        );
        repo.write(
            "docs/src/architecture/already-legacy.md",
            "---\ntitle: \"Legacy Page\"\nstatus: \"legacy\"\n---\n\n# Legacy\n\nKeep legacy.\n",
        );

        repo.write(
            "docs/src/adr/021-generated-workflow-durability-parity.md",
            "---\ntitle: \"ADR 021\"\nstatus: \"current\"\n---\n\n# ADR 021\n\nActive ADR.\n",
        );
        repo.write(
            "docs/src/adr/047-iroh-transport.md",
            "---\ntitle: \"ADR 047\"\nstatus: \"current\"\n---\n\n# ADR 047\n\nActive ADR.\n",
        );
        repo.write(
            "docs/src/adr/014-async-openai-selective-adoption-spike.md",
            "---\r\ntitle: \"ADR 014 Spike\"\r\ncategory: \"Architecture Decisions (ADRs)\"\r\n---\r\n\r\n# ADR 014\r\n\r\nSpike outcome.\r\n",
        );
        repo.write(
            "docs/src/adr/024-dashboard-axum-spa.md",
            "---\ntitle: \"ADR 024\"\nstatus: \"current\"\n---\n\n# ADR 024\n\n**Status**: Superseded (2026-05-11) by ADR-045.\n",
        );

        let protected = collect_protected_lifecycle_paths(&repo.0);
        assert!(
            protected
                .get("docs/src/architecture/crate-structure-audit-2026-05-15.md")
                .is_some_and(|r| r.iter().any(|s| s.contains("layers.toml")))
        );
        assert!(
            protected
                .get("docs/src/adr/021-generated-workflow-durability-parity.md")
                .is_some_and(|r| r.iter().any(|s| s.contains("llms.txt")))
        );

        let registry = GroundTruthRegistry::empty();
        let report = triage_corpus_lifecycle(&repo.0, &registry).expect("triage lifecycle");
        assert_eq!(report.schema_version, 1);
        assert_eq!(report.architecture_files_scanned, 7);
        assert_eq!(report.architecture_top_level_scanned, 6);
        assert_eq!(report.adr_files_scanned, 4);

        let by_path: BTreeMap<&str, &PageLifecycleRecord> = report
            .pages
            .iter()
            .map(|p| (p.doc_path.as_str(), p))
            .collect();

        for demote in [
            "docs/src/architecture/2026-05-08-followup-plan.md",
            "docs/src/architecture/widget-gap-audit-2026.md",
            "docs/src/adr/014-async-openai-selective-adoption-spike.md",
            "docs/src/adr/024-dashboard-axum-spa.md",
        ] {
            assert_eq!(
                by_path[demote].disposition,
                LifecycleDisposition::DemoteToResearch,
                "expected DemoteToResearch for {demote}"
            );
        }

        for protected_active in [
            "docs/src/architecture/wire-format-v1-ssot.md",
            "docs/src/architecture/where-things-live.md",
            "docs/src/architecture/subsystems/core.generated.md",
            "docs/src/adr/021-generated-workflow-durability-parity.md",
        ] {
            assert_eq!(
                by_path[protected_active].disposition,
                LifecycleDisposition::ProtectedActive,
                "expected ProtectedActive for {protected_active}"
            );
        }

        assert_eq!(
            by_path["docs/src/adr/047-iroh-transport.md"].disposition,
            LifecycleDisposition::KeepActive
        );
        assert_eq!(
            by_path["docs/src/architecture/already-legacy.md"].disposition,
            LifecycleDisposition::AlreadyNonCurrent
        );

        let stale = report
            .protected_stale_pages
            .iter()
            .find(|p| p.doc_path == "docs/src/architecture/crate-structure-audit-2026-05-15.md")
            .expect("layers.toml-referenced stale audit must be reported");
        assert_eq!(
            stale.disposition,
            LifecycleDisposition::ProtectedStaleNeedsManualReplacement
        );
        assert!(
            stale
                .protection_reasons
                .iter()
                .any(|r| r.contains("layers.toml"))
        );
        assert!(stale.dead_mentions_count >= 1);

        let crlf_preview =
            demote_to_research_markdown("\u{feff}---\r\ntitle: \"X\"\r\n---\r\n\r\nBody\r\n");
        assert!(crlf_preview.starts_with("\u{feff}---\r\n"));
        assert!(crlf_preview.contains("status: \"research\"\r\n"));
        assert!(!crlf_preview.replace("\r\n", "").contains('\n'));

        let modified = apply_lifecycle_demotions(&repo.0, &report).expect("apply demotions");
        assert_eq!(modified.len(), 4);

        let spike_after = fs::read_to_string(
            repo.0
                .join("docs/src/adr/014-async-openai-selective-adoption-spike.md"),
        )
        .expect("read demoted spike");
        assert!(spike_after.contains("status: \"research\"\r\n"));
        assert!(
            !spike_after.replace("\r\n", "").contains('\n'),
            "CRLF line endings must be preserved"
        );
        let spike_fm = spike_after
            .strip_prefix("---\r\n")
            .unwrap()
            .split("\r\n---")
            .next()
            .unwrap();
        let parsed_yaml: serde_yaml::Value =
            serde_yaml::from_str(spike_fm).expect("valid YAML frontmatter after CRLF demotion");
        assert_eq!(parsed_yaml["status"].as_str(), Some("research"));

        let plan_after = fs::read_to_string(
            repo.0
                .join("docs/src/architecture/2026-05-08-followup-plan.md"),
        )
        .expect("read demoted plan");
        assert!(plan_after.contains("status: \"research\"\n"));
        assert!(
            !plan_after.contains("\r\n"),
            "LF line endings must be preserved"
        );

        let legacy_after =
            fs::read_to_string(repo.0.join("docs/src/architecture/already-legacy.md"))
                .expect("read untouched legacy");
        assert!(legacy_after.contains("status: \"legacy\""));

        let stale_after = fs::read_to_string(
            repo.0
                .join("docs/src/architecture/crate-structure-audit-2026-05-15.md"),
        )
        .expect("read untouched protected stale page");
        assert!(stale_after.contains("status: \"current\""));

        // Refuse unsafe or generated demotion targets
        for bad_path in [
            "docs/src/architecture/../escape.md",
            "/etc/passwd",
            "docs/src/architecture/subsystems/core.generated.md",
        ] {
            let bad_report = LifecycleTriageReport {
                schema_version: 1,
                architecture_files_scanned: 1,
                architecture_top_level_scanned: 0,
                adr_files_scanned: 0,
                demote_to_research_count: 1,
                protected_count: 0,
                protected_stale_pages: Vec::new(),
                pages: vec![PageLifecycleRecord {
                    doc_path: bad_path.to_string(),
                    current_status: "current".to_string(),
                    disposition: LifecycleDisposition::DemoteToResearch,
                    reasons: vec!["test".to_string()],
                    protection_reasons: Vec::new(),
                    dead_mentions_count: 0,
                }],
            };
            assert!(
                apply_lifecycle_demotions(&repo.0, &bad_report).is_err(),
                "expected refusal for {bad_path}"
            );
        }
    }

    #[test]
    fn ratchet_burndown_report_partitions_775_categories_and_distinguishes_fixed_vs_demoted() {
        let repo = TempRepoGuard::new("burndown");

        repo.write("README.md", "# Vox\n\nUse `vox secrets status`.\n");
        repo.write(
            "docs/src/adr/014-spike.md",
            "---\ntitle: \"Spike\"\nstatus: \"research\"\n---\n\n# Spike\n",
        );
        repo.write(
            "docs/src/architecture/2026-05-08-plan.md",
            "---\ntitle: \"Plan\"\nstatus: \"research\"\n---\n\n# Plan\n",
        );
        repo.write(
            "docs/src/architecture/runtime-overview.md",
            "---\ntitle: \"Runtime\"\nstatus: \"current\"\n---\n\n# Runtime\n\nUses `vox-pm`.\n",
        );
        repo.write(
            "docs/src/contributors/guide.md",
            "---\ntitle: \"Guide\"\nstatus: \"current\"\n---\n\n# Guide\n\nFixed active prose.\n",
        );

        assert_eq!(
            classify_ratchet_category("README.md"),
            RatchetCategory::Readme
        );
        assert_eq!(
            classify_ratchet_category("docs/src/adr/014-spike.md"),
            RatchetCategory::Adr
        );
        assert_eq!(
            classify_ratchet_category("docs/src/architecture/2026-05-08-plan.md"),
            RatchetCategory::Dated
        );
        assert_eq!(
            classify_ratchet_category("docs/src/architecture/runtime-overview.md"),
            RatchetCategory::ArchOther
        );
        assert_eq!(
            classify_ratchet_category("docs/src/contributors/guide.md"),
            RatchetCategory::Other
        );

        let before = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-25T00:00:00Z".to_string(),
            deficits: vec![
                GrandfatheredDeficit {
                    fingerprint: "fp-readme-1".to_string(),
                    page_path: "README.md".to_string(),
                    raw_text: "vox secrets doctor".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-adr-1".to_string(),
                    page_path: "docs/src/adr/014-spike.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-dated-1".to_string(),
                    page_path: "docs/src/architecture/2026-05-08-plan.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-arch-1".to_string(),
                    page_path: "docs/src/architecture/runtime-overview.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-other-1".to_string(),
                    page_path: "docs/src/contributors/guide.md".to_string(),
                    raw_text: "vox-arca".to_string(),
                },
            ],
        };

        let live_findings = vec![sample_finding(
            "fp-arch-1",
            "docs/src/architecture/runtime-overview.md",
            "vox-pm",
        )];

        let report = compute_ratchet_burndown_report(&repo.0, &before, &live_findings, 0);
        assert_eq!(report.schema_version, 1);
        assert_eq!(report.baseline_reader_facing_deficits, 0);
        assert_eq!(report.total_before, 5);
        assert_eq!(report.total_fixed_in_active_prose, 2);
        assert_eq!(report.total_demoted_or_excluded, 2);
        assert_eq!(report.total_remaining, 1);
        assert_eq!(
            report.total_before,
            report.total_fixed_in_active_prose
                + report.total_demoted_or_excluded
                + report.total_remaining
        );

        assert_eq!(
            report.categories["README"],
            CategoryBurndownStats {
                before: 1,
                fixed_in_active_prose: 1,
                demoted_or_excluded: 0,
                remaining: 0,
            }
        );
        assert_eq!(
            report.categories["adr"],
            CategoryBurndownStats {
                before: 1,
                fixed_in_active_prose: 0,
                demoted_or_excluded: 1,
                remaining: 0,
            }
        );
        assert_eq!(
            report.categories["dated"],
            CategoryBurndownStats {
                before: 1,
                fixed_in_active_prose: 0,
                demoted_or_excluded: 1,
                remaining: 0,
            }
        );
        assert_eq!(
            report.categories["arch-other"],
            CategoryBurndownStats {
                before: 1,
                fixed_in_active_prose: 0,
                demoted_or_excluded: 0,
                remaining: 1,
            }
        );
        assert_eq!(
            report.categories["other"],
            CategoryBurndownStats {
                before: 1,
                fixed_in_active_prose: 1,
                demoted_or_excluded: 0,
                remaining: 0,
            }
        );

        for stats in report.categories.values() {
            assert_eq!(
                stats.before,
                stats.fixed_in_active_prose + stats.demoted_or_excluded + stats.remaining
            );
        }
    }

    #[test]
    fn doubt_cycle_5_lifecycle_regressions_cover_adr_status_ssot_layers_frontmatter_and_multiset() {
        let repo = TempRepoGuard::new("doubt-cycle-5");

        repo.write(
            "docs/src/architecture/layers.toml",
            concat!(
                "# See cross-platform-guarantees-audit-and-enforcement-2026-06-15.md and adr-042-vox-populi-types.md.\n",
                "[crates]\n",
            ),
        );
        // Bare filename references in layers.toml must protect these pages
        repo.write(
            "docs/src/architecture/cross-platform-guarantees-audit-and-enforcement-2026-06-15.md",
            "---\ntitle: \"Cross Platform Audit\"\nstatus: \"research\"\n---\n\n# Audit\n",
        );
        // Accepted ADR under docs/src/architecture/ must stay current (not demoted by historical stem)
        repo.write(
            "docs/src/architecture/adr-042-vox-populi-types.md",
            "---\ntitle: \"ADR 042\"\nstatus: \"current\"\n---\n\n# ADR 042\n\n**Status**: Accepted\n",
        );
        repo.write(
            "docs/src/architecture/adr-043-live.md",
            "---\ntitle: \"ADR 043\"\nstatus: \"current\"\n---\n\n# ADR 043\n\n**Status**: Accepted\n\nPartially superseded in section 2; note previous draft was superseded by v2.\n",
        );
        // Derivative *-ssot-audit* and *-ssot-plan* must NOT be protected as true SSOTs
        repo.write(
            "docs/src/architecture/foo-ssot-audit-2026.md",
            "---\ntitle: \"Foo SSOT Audit\"\nstatus: \"current\"\n---\n\n# Audit\n",
        );
        repo.write(
            "docs/src/architecture/foo-ssot-plan.md",
            "---\ntitle: \"Foo SSOT Plan\"\nstatus: \"current\"\n---\n\n# Plan\n",
        );
        // True SSOT with year suffix MUST be protected
        repo.write(
            "docs/src/architecture/mesh-ssot-2026.md",
            "---\ntitle: \"Mesh SSOT\"\nstatus: \"current\"\n---\n\n# Mesh SSOT\n",
        );
        // ADR with "Partially superseded" or body prose "superseded by" must NOT be demoted
        repo.write(
            "docs/src/adr/030-partial.md",
            "---\ntitle: \"ADR 030\"\nstatus: \"current\"\n---\n\n# ADR 030\n\n**Status**: Partially superseded by ADR-040\n\nEarlier note was superseded by later work.\n",
        );
        // ADR with explicit Status: Superseded MUST be demoted
        repo.write(
            "docs/src/adr/031-superseded.md",
            "---\ntitle: \"ADR 031\"\nstatus: \"current\"\n---\n\n# ADR 031\n\n**Status**: Superseded by ADR-040\n",
        );

        let protected = collect_protected_lifecycle_paths(&repo.0);
        assert!(
            protected
                .get("docs/src/architecture/cross-platform-guarantees-audit-and-enforcement-2026-06-15.md")
                .is_some_and(|r| r.contains(&"layers.toml".to_string()))
        );
        assert!(
            protected
                .get("docs/src/architecture/adr-042-vox-populi-types.md")
                .is_some_and(|r| r.contains(&"layers.toml".to_string()))
        );
        assert!(
            protected
                .get("docs/src/architecture/mesh-ssot-2026.md")
                .is_some_and(|r| r.contains(&"ssot-doc".to_string()))
        );
        assert!(
            !protected.contains_key("docs/src/architecture/foo-ssot-audit-2026.md"),
            "derivative *-ssot-audit* must not be protected as ssot-doc"
        );
        assert!(
            !protected.contains_key("docs/src/architecture/foo-ssot-plan.md"),
            "derivative *-ssot-plan* must not be protected as ssot-doc"
        );

        let registry = GroundTruthRegistry::empty();
        let report = triage_corpus_lifecycle(&repo.0, &registry).expect("triage");
        let by_path: BTreeMap<&str, &PageLifecycleRecord> = report
            .pages
            .iter()
            .map(|p| (p.doc_path.as_str(), p))
            .collect();

        // Protected page that is already non-current must surface in protected_stale_pages
        assert_eq!(
            by_path["docs/src/architecture/cross-platform-guarantees-audit-and-enforcement-2026-06-15.md"]
                .disposition,
            LifecycleDisposition::ProtectedStaleNeedsManualReplacement
        );
        assert!(
            report.protected_stale_pages.iter().any(|p| {
                p.doc_path
                    == "docs/src/architecture/cross-platform-guarantees-audit-and-enforcement-2026-06-15.md"
            }),
            "protected non-current page must not be silently hidden as AlreadyNonCurrent"
        );
        assert_eq!(
            by_path["docs/src/architecture/adr-042-vox-populi-types.md"].disposition,
            LifecycleDisposition::ProtectedActive
        );
        assert_eq!(
            by_path["docs/src/architecture/adr-043-live.md"].disposition,
            LifecycleDisposition::KeepActive
        );
        assert_eq!(
            by_path["docs/src/adr/030-partial.md"].disposition,
            LifecycleDisposition::KeepActive
        );
        assert_eq!(
            by_path["docs/src/adr/031-superseded.md"].disposition,
            LifecycleDisposition::DemoteToResearch
        );
        assert_eq!(
            by_path["docs/src/architecture/foo-ssot-audit-2026.md"].disposition,
            LifecycleDisposition::DemoteToResearch
        );
        assert_eq!(
            by_path["docs/src/architecture/foo-ssot-plan.md"].disposition,
            LifecycleDisposition::DemoteToResearch
        );

        // #6: training_eligible: true auto-inserts training_rationale; frontmatter-less stays unchanged
        let with_training =
            "---\ntitle: \"T\"\nstatus: \"current\"\ntraining_eligible: true\n---\n\nBody\n";
        let demoted_training = demote_to_research_markdown(with_training);
        assert!(demoted_training.contains("status: \"research\"\n"));
        assert!(
            demoted_training.contains("training_rationale: \"Historical architecture and design context retained for model grounding.\""),
            "expected training_rationale in:\n{demoted_training}"
        );
        let no_fm = "# Bare Title\n\nNo frontmatter here.\n";
        assert_eq!(
            demote_to_research_markdown(no_fm),
            no_fm,
            "frontmatter-less markdown must be returned unchanged"
        );

        // #8: one-for-one multiset consumption in compute_ratchet_burndown_report
        repo.write(
            "docs/src/architecture/dup.md",
            "---\ntitle: \"Dup\"\nstatus: \"current\"\n---\n\nUses `vox-pm` once.\n",
        );
        let before = CorpusRatchetFile {
            schema_version: 1,
            generated_at: "2026-12-26T00:00:00Z".to_string(),
            deficits: vec![
                GrandfatheredDeficit {
                    fingerprint: "fp-dup-1".to_string(),
                    page_path: "docs/src/architecture/dup.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
                GrandfatheredDeficit {
                    fingerprint: "fp-dup-2".to_string(),
                    page_path: "docs/src/architecture/dup.md".to_string(),
                    raw_text: "vox-pm".to_string(),
                },
            ],
        };
        let live = vec![sample_finding(
            "fp-dup-shifted",
            "docs/src/architecture/dup.md",
            "vox-pm",
        )];
        let bd = compute_ratchet_burndown_report(&repo.0, &before, &live, 0);
        assert_eq!(bd.total_before, 2);
        assert_eq!(
            bd.total_remaining, 1,
            "one-for-one consumption must leave 1 remaining"
        );
        assert_eq!(
            bd.total_fixed_in_active_prose, 1,
            "second fixed duplicate must count as fixed"
        );
    }

    #[test]
    fn apply_lifecycle_demotions_rejects_jailed_path_violations_and_symlinks() {
        let repo = TempRepoGuard::new("jailed-demotion");
        repo.write(
            "docs/outside-src.md",
            "---\ntitle: \"Outside Src\"\nstatus: \"current\"\n---\n\nBody\n",
        );
        repo.write(
            "docs/src/architecture/real-plan.md",
            "---\ntitle: \"Real Plan\"\nstatus: \"current\"\n---\n\nBody\n",
        );

        let make_report = |doc_path: &str| LifecycleTriageReport {
            schema_version: 1,
            architecture_files_scanned: 1,
            architecture_top_level_scanned: 1,
            adr_files_scanned: 0,
            demote_to_research_count: 1,
            protected_count: 0,
            protected_stale_pages: Vec::new(),
            pages: vec![PageLifecycleRecord {
                doc_path: doc_path.to_string(),
                current_status: "current".to_string(),
                disposition: LifecycleDisposition::DemoteToResearch,
                reasons: vec!["test".to_string()],
                protection_reasons: Vec::new(),
                dead_mentions_count: 0,
            }],
        };

        for bad_path in [
            "docs/outside-src.md",
            "docs/src/architecture/../outside-src.md",
            "crates/foo/README.md",
            "/etc/passwd",
        ] {
            assert!(
                apply_lifecycle_demotions(&repo.0, &make_report(bad_path)).is_err(),
                "validate_jailed_doc_path must refuse {bad_path}"
            );
        }

        #[cfg(unix)]
        {
            let link_path = repo.0.join("docs/src/architecture/symlink-plan.md");
            std::os::unix::fs::symlink(
                repo.0.join("docs/src/architecture/real-plan.md"),
                &link_path,
            )
            .expect("create symlink");
            let err = apply_lifecycle_demotions(
                &repo.0,
                &make_report("docs/src/architecture/symlink-plan.md"),
            )
            .expect_err("symlink demotion target must be rejected");
            assert!(
                err.contains("symlink"),
                "expected symlink refusal error, got: {err}"
            );
        }
    }

    #[test]
    fn describes_the_present_goes_by_frontmatter_status() {
        assert!(describes_the_present(
            "---\nstatus: \"current\"\n---\n\n# T\n"
        ));
        assert!(describes_the_present("# No frontmatter\n"));
        assert!(!describes_the_present(
            "---\nstatus: \"roadmap\"\n---\n\n# T\n"
        ));
    }

    #[test]
    fn triage_corpus_lifecycle_with_min_age_skips_recently_edited_pages() {
        let repo = TempRepoGuard::new("min-age-days");
        repo.write(
            "docs/src/architecture/2026-12-25-recent-plan.md",
            "---\ntitle: \"Recent Plan\"\nstatus: \"current\"\n---\n\n# Recent\n",
        );
        repo.write(
            "docs/src/architecture/2026-11-01-boundary-plan.md",
            "---\ntitle: \"Boundary Plan\"\nstatus: \"current\"\n---\n\n# Boundary\n",
        );
        repo.write(
            "docs/src/architecture/2026-08-01-old-plan.md",
            "---\ntitle: \"Old Plan\"\nstatus: \"current\"\n---\n\n# Old\n",
        );

        let registry = GroundTruthRegistry::empty();
        // Smoke check: age gate disabled runs without git; positive age gate fails closed without git.
        let report_zero =
            triage_corpus_lifecycle_with_min_age(&repo.0, &registry, 0).expect("triage age 0");
        assert_eq!(report_zero.demote_to_research_count, 3);
        assert!(
            triage_corpus_lifecycle_with_min_age(&repo.0, &registry, 30).is_err(),
            "min_age_days > 0 must fail closed when git log fails"
        );

        let now_ts: u64 = 1_800_000_000;
        let mut git_dates = HashMap::new();
        git_dates.insert(
            "docs/src/architecture/2026-12-25-recent-plan.md".to_string(),
            now_ts - 5 * 86_400,
        );
        git_dates.insert(
            "docs/src/architecture/2026-11-01-boundary-plan.md".to_string(),
            now_ts - 30 * 86_400,
        );
        git_dates.insert(
            "docs/src/architecture/2026-08-01-old-plan.md".to_string(),
            now_ts - 90 * 86_400,
        );

        let report_30 =
            triage_corpus_lifecycle_inner(&repo.0, &registry, 30, Some(&git_dates), now_ts)
                .expect("triage with min_age_days=30");
        let by_path: BTreeMap<&str, &PageLifecycleRecord> = report_30
            .pages
            .iter()
            .map(|p| (p.doc_path.as_str(), p))
            .collect();

        assert_eq!(report_30.demote_to_research_count, 2);
        let recent = by_path["docs/src/architecture/2026-12-25-recent-plan.md"];
        assert_eq!(recent.disposition, LifecycleDisposition::KeepActive);
        assert_eq!(recent.reasons, vec!["recently edited (< 30 days)"]);
        assert_eq!(
            by_path["docs/src/architecture/2026-11-01-boundary-plan.md"].disposition,
            LifecycleDisposition::DemoteToResearch
        );
        assert_eq!(
            by_path["docs/src/architecture/2026-08-01-old-plan.md"].disposition,
            LifecycleDisposition::DemoteToResearch
        );

        // Missing git timestamp (e.g. untracked file) must fail closed to KeepActive.
        let empty_dates = HashMap::new();
        let report_missing =
            triage_corpus_lifecycle_inner(&repo.0, &registry, 45, Some(&empty_dates), now_ts)
                .expect("triage missing dates");
        assert_eq!(report_missing.demote_to_research_count, 0);
        assert!(
            report_missing
                .pages
                .iter()
                .all(|p| p.disposition == LifecycleDisposition::KeepActive)
        );
        assert!(
            report_missing
                .pages
                .iter()
                .any(|p| p.reasons.iter().any(|r| r.contains("missing git history")))
        );
    }
}
