//! Phase 41 (`STALE-01..04`): KB Staleness Detection, Hash-Jittered `review_by`,
//! Mechanical Re-Verification Gate, and Demote-to-Legacy Lifecycle.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Deterministic FNV-1a 64-bit hash used to jitter `review_by` horizons (`STALE-01`)
/// so docs edited on the same day do not all expire on the exact same date.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Base horizon in days by facet (`kb_tier` / `scope`) before hash jitter (`STALE-01`).
pub fn base_horizon_days(kb_tier: Option<&str>, scope: Option<&str>) -> u32 {
    match (kb_tier.unwrap_or("reference"), scope.unwrap_or("vox")) {
        (_, "external") => 30,
        ("ssot" | "architecture-ssot", _) => 60,
        ("tutorial" | "how-to", _) => 90,
        ("archive" | "historical", _) => 365,
        _ => 120,
    }
}

/// Deterministic jitter in days `[-7, +7]` derived from `doc_path` (`STALE-01`).
pub fn jitter_days_for_path(doc_path: &str) -> i32 {
    let h = fnv1a64(doc_path.as_bytes());
    ((h % 15) as i32) - 7
}

/// Parse `YYYY-MM-DD` to days since Unix epoch (civil calendar arithmetic).
pub fn parse_ymd_to_epoch_days(ymd: &str) -> Option<i64> {
    let parts: Vec<&str> = ymd.trim().split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let d: i64 = parts[2].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's civil_from_days / days_from_civil algorithm
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

/// Format days since Unix epoch as `YYYY-MM-DD`.
pub fn format_epoch_days_to_ymd(days: i64) -> String {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y_final = y + if m <= 2 { 1 } else { 0 };
    format!("{y_final:04}-{m:02}-{d:02}")
}

/// Compute hash-jittered `review_by` date (`YYYY-MM-DD`) from `verified_at` (`STALE-01`).
pub fn compute_review_by_date(
    doc_path: &str,
    verified_at_ymd: &str,
    kb_tier: Option<&str>,
    scope: Option<&str>,
) -> Option<String> {
    let base_days = parse_ymd_to_epoch_days(verified_at_ymd)?;
    let horizon = base_horizon_days(kb_tier, scope) as i64;
    let jitter = jitter_days_for_path(doc_path) as i64;
    let total = (horizon + jitter).max(7);
    Some(format_epoch_days_to_ymd(base_days + total))
}

/// Returns `Some(days_overdue)` when `today_ymd > review_by_ymd`, or `None` if current (`STALE-01`).
pub fn days_overdue(review_by_ymd: &str, today_ymd: &str) -> Option<u32> {
    let rev = parse_ymd_to_epoch_days(review_by_ymd)?;
    let now = parse_ymd_to_epoch_days(today_ymd)?;
    if now > rev {
        Some((now - rev) as u32)
    } else {
        None
    }
}

/// Down-ranking multiplier for overdue docs (`STALE-01`):
/// Overdue docs show a `stale` badge and are gently down-ranked (`0.75..0.95`), never hidden (`> 0.0`).
pub fn staleness_rank_multiplier(days_overdue: Option<u32>) -> f64 {
    match days_overdue {
        None | Some(0) => 1.0,
        Some(1..=30) => 0.90,
        Some(31..=90) => 0.82,
        Some(_) => 0.75,
    }
}

/// Candidate item for the bounded `@scheduled` verification queue (`STALE-02`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationQueueCandidate {
    pub doc_path: String,
    pub review_by: String,
    pub retrieval_usage_count: u64,
    pub estimated_tokens: usize,
}

/// Prioritized verification queue entry ordered by `usage * days_overdue` (`STALE-02`, `GUI-KB-07`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationQueueItem {
    pub doc_path: String,
    pub days_overdue: u32,
    pub retrieval_usage_count: u64,
    pub priority_score: u64,
    pub estimated_tokens: usize,
}

/// Build the bounded re-verification queue ordered by `(usage.max(1)) * days_overdue` descending (`STALE-02`).
pub fn build_verification_queue(
    candidates: &[VerificationQueueCandidate],
    today_ymd: &str,
    max_pages: usize,
    max_token_budget: usize,
) -> Vec<VerificationQueueItem> {
    let mut overdue_items: Vec<VerificationQueueItem> = candidates
        .iter()
        .filter_map(|c| {
            let overdue = days_overdue(&c.review_by, today_ymd)?;
            let usage_weight = c.retrieval_usage_count.max(1);
            let priority_score = usage_weight.saturating_mul(overdue as u64);
            Some(VerificationQueueItem {
                doc_path: c.doc_path.clone(),
                days_overdue: overdue,
                retrieval_usage_count: c.retrieval_usage_count,
                priority_score,
                estimated_tokens: c.estimated_tokens,
            })
        })
        .collect();

    overdue_items.sort_by(|a, b| {
        b.priority_score
            .cmp(&a.priority_score)
            .then_with(|| a.doc_path.cmp(&b.doc_path))
    });

    let mut selected = Vec::new();
    let mut used_tokens = 0usize;
    for item in overdue_items {
        if selected.len() >= max_pages {
            break;
        }
        if used_tokens + item.estimated_tokens > max_token_budget && !selected.is_empty() {
            continue;
        }
        used_tokens += item.estimated_tokens;
        selected.push(item);
    }
    selected
}

/// Input to the mechanical evidence verifier (`STALE-03`).
#[derive(Debug, Clone, Default)]
pub struct MechanicalEvidenceInput {
    pub doc_path: String,
    pub referenced_paths: Vec<String>,
    pub referenced_symbols: Vec<String>,
    pub referenced_cli_commands: Vec<String>,
    pub referenced_links: Vec<String>,
    pub existing_paths: BTreeSet<String>,
    pub resolved_graph_symbols: BTreeSet<String>,
    pub valid_cli_commands: BTreeSet<String>,
    pub valid_links: BTreeSet<String>,
    /// Optional advisory LLM verdict (`true` = claims look valid, `false` = prose drift suspected).
    pub llm_advisory_verdict: Option<bool>,
}

/// Outcome of `verify_doc_mechanically` (`STALE-03`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MechanicalVerificationResult {
    pub doc_path: String,
    pub mechanical_passed: bool,
    pub advance_verified_at: bool,
    pub open_inbox_finding: bool,
    pub missing_paths: Vec<String>,
    pub unresolved_symbols: Vec<String>,
    pub missing_cli_commands: Vec<String>,
    pub broken_links: Vec<String>,
}

/// Verify a document mechanically (`STALE-03`):
/// - `verified_at` advances ONLY when all mechanical checks pass (`missing_paths`, `unresolved_symbols`,
///   `missing_cli_commands`, `broken_links` are all empty).
/// - An LLM verdict alone NEVER advances `verified_at`; if mechanical checks fail or the LLM flags
///   prose drift, `open_inbox_finding` is set to `true`.
pub fn verify_doc_mechanically(
    input: &MechanicalEvidenceInput,
    has_mechanical_anchors: bool,
) -> MechanicalVerificationResult {
    let missing_paths: Vec<String> = input
        .referenced_paths
        .iter()
        .filter(|p| !input.existing_paths.contains(*p))
        .cloned()
        .collect();
    let unresolved_symbols: Vec<String> = input
        .referenced_symbols
        .iter()
        .filter(|s| !input.resolved_graph_symbols.contains(*s))
        .cloned()
        .collect();
    let missing_cli_commands: Vec<String> = input
        .referenced_cli_commands
        .iter()
        .filter(|c| !input.valid_cli_commands.contains(*c))
        .cloned()
        .collect();
    let broken_links: Vec<String> = input
        .referenced_links
        .iter()
        .filter(|l| !input.valid_links.contains(*l))
        .cloned()
        .collect();

    let all_checks_clean = missing_paths.is_empty()
        && unresolved_symbols.is_empty()
        && missing_cli_commands.is_empty()
        && broken_links.is_empty();

    let mechanical_passed = has_mechanical_anchors && all_checks_clean;
    let llm_flagged_drift = input.llm_advisory_verdict == Some(false);
    let advance_verified_at = mechanical_passed && !llm_flagged_drift;
    let open_inbox_finding = !all_checks_clean || llm_flagged_drift;

    MechanicalVerificationResult {
        doc_path: input.doc_path.clone(),
        mechanical_passed,
        advance_verified_at,
        open_inbox_finding,
        missing_paths,
        unresolved_symbols,
        missing_cli_commands,
        broken_links,
    }
}

/// Demote a superseded or failed doc to `status: "legacy"` without deleting it (`STALE-04`).
pub fn demote_to_legacy_markdown(markdown: &str, superseded_by: Option<&str>) -> String {
    let Some(rest) = markdown.strip_prefix("---\n") else {
        return markdown.to_string();
    };
    let Some(end_idx) = rest.find("\n---") else {
        return markdown.to_string();
    };
    let fm = &rest[..end_idx];
    let after_fm = &rest[end_idx + 4..];

    let mut lines: Vec<String> = Vec::new();
    let mut had_status = false;
    let mut had_superseded = false;
    for line in fm.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("status:") {
            lines.push("status: \"legacy\"".to_string());
            had_status = true;
        } else if trimmed.starts_with("superseded_by:") {
            if let Some(target) = superseded_by
                && !target.contains('\n')
                && !target.contains('\r')
                && !target.contains('\0')
            {
                let quoted = serde_json::to_string(target).unwrap_or_else(|_| "\"\"".to_string());
                lines.push(format!("superseded_by: {quoted}"));
            } else {
                lines.push(line.to_string());
            }
            had_superseded = true;
        } else {
            lines.push(line.to_string());
        }
    }
    if !had_status {
        lines.push("status: \"legacy\"".to_string());
    }
    if !had_superseded
        && let Some(target) = superseded_by
        && !target.contains('\n')
        && !target.contains('\r')
        && !target.contains('\0')
    {
        let quoted = serde_json::to_string(target).unwrap_or_else(|_| "\"\"".to_string());
        lines.push(format!("superseded_by: {quoted}"));
    }
    format!("---\n{}\n---{}", lines.join("\n"), after_fm)
}

/// Helper to parse status from frontmatter lines.
fn extract_status(fm: &str) -> Option<String> {
    for line in fm.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("status:") {
            let val = rest.trim().trim_matches('"').trim_matches('\'').trim();
            return Some(val.to_string());
        }
    }
    None
}

/// Walk corpus files permitted by `manifest` without requiring `tantivy-lexical`.
fn walk_manifest_doc_files(
    repo_root: &Path,
    manifest: &crate::kb_ids::KbCorpusManifest,
) -> Vec<(std::path::PathBuf, String)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let excluded = &manifest.excluded_dir_names;

    for root in &manifest.root_dirs {
        let root_path = if root == "." {
            repo_root.to_path_buf()
        } else {
            repo_root.join(root)
        };
        if !root_path.is_dir() {
            continue;
        }
        let walker = walkdir::WalkDir::new(&root_path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                !(e.file_type().is_dir()
                    && e.file_name()
                        .to_str()
                        .is_some_and(|n| excluded.iter().any(|ex| ex == n)))
            });
        for entry in walker.flatten() {
            if entry.path_is_symlink() || !entry.file_type().is_file() {
                continue;
            }
            let Ok(stripped) = entry.path().strip_prefix(repo_root) else {
                continue;
            };
            let Some(parts) = stripped
                .components()
                .map(|c| c.as_os_str().to_str())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let rel_path = parts.join("/");
            if manifest.includes_rel_path(&rel_path) && seen.insert(rel_path.clone()) {
                out.push((entry.into_path(), rel_path));
            }
        }
    }

    for rel in &manifest.root_files {
        let abs = repo_root.join(rel);
        if let Ok(meta) = std::fs::symlink_metadata(&abs)
            && !meta.file_type().is_symlink()
            && meta.is_file()
            && manifest.includes_rel_path(rel)
            && seen.insert(rel.clone())
        {
            out.push((abs, rel.clone()));
        }
    }

    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Discovers overdue docs under `repo_root` using `KbCorpusManifest::discover_for_repo`,
/// excluding `status: "legacy"`, calculating hash-jittered `review_by` when only `verified_at`
/// is present, and ordering them descending by `usage.max(1) * days_overdue` (`D-03`, `CI-LOOP-04`).
pub fn collect_repo_staleness_queue(
    repo_root: &Path,
    today_ymd: &str,
    usage_map: &BTreeMap<String, u64>,
    max_pages: usize,
    max_token_budget: usize,
) -> Vec<VerificationQueueItem> {
    let manifest = crate::kb_ids::KbCorpusManifest::discover_for_repo(repo_root);
    let corpus_files = walk_manifest_doc_files(repo_root, &manifest);

    let mut candidates = Vec::new();
    for (abs_path, rel_path) in corpus_files {
        let Ok(text) = std::fs::read_to_string(&abs_path) else {
            continue;
        };

        let fm_block = if let Some(rest) = text.strip_prefix("---\n") {
            rest.find("\n---").map(|end| &rest[..end])
        } else {
            None
        };

        if let Some(fm) = fm_block
            && let Some(status) = extract_status(fm)
            && status.eq_ignore_ascii_case("legacy")
        {
            continue;
        }

        let facets = vox_kb_facets::parse_facets(&text).unwrap_or_default();
        let review_by = if let Some(rb) = facets.review_by {
            rb
        } else if let Some(va) = facets.verified_at {
            let kb_tier = facets.kb_tier.map(|t| match t {
                vox_kb_facets::KbTier::Vox => "vox",
                vox_kb_facets::KbTier::Library => "library",
            });
            let scope = facets.scope.map(|s| match s {
                vox_kb_facets::Scope::VoxInternal => "vox-internal",
                vox_kb_facets::Scope::External => "external",
            });
            let Some(computed) = compute_review_by_date(&rel_path, &va, kb_tier, scope) else {
                continue;
            };
            computed
        } else {
            continue;
        };

        let usage = usage_map.get(&rel_path).copied().unwrap_or(0);
        let estimated_tokens = text.len() / 4;

        candidates.push(VerificationQueueCandidate {
            doc_path: rel_path,
            review_by,
            retrieval_usage_count: usage,
            estimated_tokens,
        });
    }

    build_verification_queue(&candidates, today_ymd, max_pages, max_token_budget)
}

/// Batch demotes markdown docs under `repo_root` to `status: "legacy"`, optionally setting
/// `superseded_by` (`D-03`, `CI-LOOP-04`). Refuses path traversal (`..`), generated files (`*.generated.md`),
/// or out-of-scope paths. Returns the list of successfully updated relative paths.
pub fn demote_docs_batch(
    repo_root: &Path,
    doc_paths: &[String],
    superseded_by: Option<&str>,
) -> Result<Vec<String>, String> {
    if let Some(target) = superseded_by
        && (target.contains('\n') || target.contains('\r') || target.contains('\0'))
    {
        return Err("superseded_by must not contain control characters".to_string());
    }
    let mut updated = Vec::new();
    for doc_rel in doc_paths {
        let norm = doc_rel.trim().replace('\\', "/");
        if norm.ends_with(".generated.md") || norm.ends_with(".generated.mdx") {
            return Err(format!("refusing to demote generated file `{norm}`"));
        }
        let canon_full = crate::promotion::validate_jailed_docs_path(repo_root, doc_rel)
            .map_err(|e| format!("{e:#}"))?;
        let raw = std::fs::read_to_string(&canon_full)
            .map_err(|e| format!("failed to read `{norm}`: {e}"))?;
        let new_text = demote_to_legacy_markdown(&raw, superseded_by);
        std::fs::write(&canon_full, new_text)
            .map_err(|e| format!("failed to write `{norm}`: {e}"))?;
        updated.push(norm);
    }
    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_by_is_deterministic_and_jittered() {
        let d1 = compute_review_by_date(
            "docs/src/architecture/a.md",
            "2026-10-01",
            Some("ssot"),
            Some("vox"),
        )
        .unwrap();
        let d2 = compute_review_by_date(
            "docs/src/architecture/b.md",
            "2026-10-01",
            Some("ssot"),
            Some("vox"),
        )
        .unwrap();
        assert_eq!(
            d1,
            compute_review_by_date(
                "docs/src/architecture/a.md",
                "2026-10-01",
                Some("ssot"),
                Some("vox")
            )
            .unwrap()
        );
        // External docs have a shorter horizon (~30d) than architecture SSOT (~60d).
        let ext = compute_review_by_date(
            "docs/src/library/ext.md",
            "2026-10-01",
            Some("reference"),
            Some("external"),
        )
        .unwrap();
        assert!(ext < d1);
        assert!(ext < d2);
    }

    #[test]
    fn overdue_docs_are_down_ranked_never_zeroed() {
        let overdue = days_overdue("2026-09-01", "2026-10-15");
        assert_eq!(overdue, Some(44));
        let mult = staleness_rank_multiplier(overdue);
        assert!(mult > 0.0 && mult < 1.0);
    }

    #[test]
    fn verification_queue_orders_by_usage_times_days_overdue() {
        let candidates = vec![
            VerificationQueueCandidate {
                doc_path: "docs/low.md".into(),
                review_by: "2026-10-05".into(),
                retrieval_usage_count: 2,
                estimated_tokens: 500,
            },
            VerificationQueueCandidate {
                doc_path: "docs/high.md".into(),
                review_by: "2026-10-10".into(),
                retrieval_usage_count: 50,
                estimated_tokens: 500,
            },
        ];
        let q = build_verification_queue(&candidates, "2026-10-15", 10, 2000);
        assert_eq!(q.len(), 2);
        assert_eq!(q[0].doc_path, "docs/high.md");
        assert_eq!(q[0].priority_score, 50 * 5);
    }

    #[test]
    fn verified_at_requires_mechanical_anchors_not_llm_alone() {
        let mut input = MechanicalEvidenceInput {
            doc_path: "docs/test.md".into(),
            llm_advisory_verdict: Some(true),
            ..Default::default()
        };
        // LLM alone without mechanical anchors cannot advance verified_at
        let r1 = verify_doc_mechanically(&input, false);
        assert!(!r1.advance_verified_at);

        // Mechanical anchor present and resolves -> advances verified_at
        input
            .referenced_paths
            .push("crates/vox-search/src/lib.rs".into());
        input
            .existing_paths
            .insert("crates/vox-search/src/lib.rs".into());
        let r2 = verify_doc_mechanically(&input, true);
        assert!(r2.advance_verified_at);
        assert!(!r2.open_inbox_finding);
    }

    #[test]
    fn demote_to_legacy_updates_status_without_deleting_content() {
        let md = "---\ntitle: \"Old\"\nstatus: \"current\"\n---\n# Old\nBody text.";
        let demoted = demote_to_legacy_markdown(md, Some("docs/src/new.md"));
        assert!(demoted.contains("status: \"legacy\""));
        assert!(demoted.contains("superseded_by: \"docs/src/new.md\""));
        assert!(demoted.contains("Body text."));
    }

    #[test]
    fn collect_repo_staleness_queue_discovers_overdue_docs_and_ranks_by_usage_times_overdue() {
        let temp = tempfile::tempdir().unwrap();
        let docs_dir = temp.path().join("docs/src");
        std::fs::create_dir_all(&docs_dir).unwrap();

        // Doc 1: explicit review_by (overdue by 10 days relative to 2026-10-15), usage 5 => score 50
        std::fs::write(
            docs_dir.join("explicit.md"),
            "---\ntitle: Explicit\nstatus: \"current\"\nreview_by: \"2026-10-05\"\n---\n# Explicit\nBody",
        )
        .unwrap();

        // Doc 2: verified_at only (computed review_by using hash jitter), high usage (20)
        // verified_at 2026-06-01: default horizon ~120d puts review_by around late Sept/early Oct 2026.
        // Today is 2026-10-15, so it will be overdue.
        std::fs::write(
            docs_dir.join("verified.md"),
            "---\ntitle: Verified\nstatus: \"current\"\nverified_at: \"2026-06-01\"\n---\n# Verified\nBody",
        )
        .unwrap();

        // Doc 3: already legacy -> should be excluded
        std::fs::write(
            docs_dir.join("legacy.md"),
            "---\ntitle: Legacy\nstatus: \"legacy\"\nreview_by: \"2026-09-01\"\n---\n# Legacy\nBody",
        )
        .unwrap();

        // Doc 4: not overdue (review_by in the future)
        std::fs::write(
            docs_dir.join("future.md"),
            "---\ntitle: Future\nstatus: \"current\"\nreview_by: \"2026-12-01\"\n---\n# Future\nBody",
        )
        .unwrap();

        let mut usage_map = BTreeMap::new();
        usage_map.insert("docs/src/explicit.md".to_string(), 5);
        usage_map.insert("docs/src/verified.md".to_string(), 20);

        let queue =
            collect_repo_staleness_queue(temp.path(), "2026-10-15", &usage_map, 10, 100_000);

        assert_eq!(queue.len(), 2);
        assert!(
            !queue
                .iter()
                .any(|item| item.doc_path == "docs/src/legacy.md")
        );
        assert!(
            !queue
                .iter()
                .any(|item| item.doc_path == "docs/src/future.md")
        );

        // verified.md has usage 20 and is overdue, so priority_score = 20 * days_overdue
        // explicit.md has usage 5 and days_overdue 10, priority_score = 50
        assert_eq!(queue[0].doc_path, "docs/src/verified.md");
        assert_eq!(queue[1].doc_path, "docs/src/explicit.md");
        assert_eq!(queue[1].days_overdue, 10);
        assert_eq!(queue[1].priority_score, 50);
    }

    #[test]
    fn demote_docs_batch_writes_legacy_and_superseded_by_and_rejects_generated_or_escape() {
        let temp = tempfile::tempdir().unwrap();
        let docs_dir = temp.path().join("docs/src");
        std::fs::create_dir_all(&docs_dir).unwrap();

        let doc1 = "docs/src/page.md";
        std::fs::write(
            temp.path().join(doc1),
            "---\ntitle: Page\nstatus: \"current\"\n---\nContent",
        )
        .unwrap();

        let gen_doc = "docs/src/api.generated.md";
        std::fs::write(temp.path().join(gen_doc), "---\ntitle: Gen\n---\nContent").unwrap();

        // Batch demote valid doc
        let res = demote_docs_batch(
            temp.path(),
            &[doc1.to_string()],
            Some("docs/src/new_page.md"),
        );
        assert!(res.is_ok());
        let updated = res.unwrap();
        assert_eq!(updated, vec![doc1.to_string()]);

        let after = std::fs::read_to_string(temp.path().join(doc1)).unwrap();
        assert!(after.contains("status: \"legacy\""));
        assert!(after.contains("superseded_by: \"docs/src/new_page.md\""));

        // Reject generated file
        let err_gen = demote_docs_batch(temp.path(), &[gen_doc.to_string()], None);
        assert!(err_gen.is_err());
        assert!(err_gen.unwrap_err().contains("generated file"));

        // Reject path traversal
        let err_escape = demote_docs_batch(temp.path(), &["docs/../secret.md".to_string()], None);
        assert!(err_escape.is_err());
        assert!(err_escape.unwrap_err().contains("path traversal"));

        // Reject out-of-scope non-docs path
        let err_scope = demote_docs_batch(temp.path(), &["crates/foo/README.md".to_string()], None);
        assert!(err_scope.is_err());
        assert!(err_scope.unwrap_err().contains("out-of-scope"));
    }
}
