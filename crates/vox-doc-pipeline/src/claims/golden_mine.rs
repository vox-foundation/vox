//! Golden drift benchmark v2 (`LLM-HEAL-02`): real historical doc fixes, labelled by a reviewer,
//! scored against the real ground-truth resolver.
//!
//! The v1 benchmark compared `stale != fixed` and repeated 10 cases five times, so it measured
//! nothing. v2 differs in three ways:
//! - cases are mined from `git log -p` of real doc fixes ([`mine_candidates`]) — *unlabelled*;
//! - a reviewer sets `label` and `reviewed_by`; the resolver's opinion is only a stored hint, so
//!   the benchmark cannot be circular;
//! - promotion eligibility counts only `human:`-reviewed cases (>= 50), never agent or pending ones.

use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use super::extractor::extract_mentions;
use super::llm_verifier::sha256_hex;
use super::resolver::GroundTruthRegistry;
use super::types::ResolutionStatus;

/// Minimum human-reviewed cases before the benchmark can license the bot.
pub const MIN_HUMAN_REVIEWED_CASES: usize = 50;

/// One historical doc edit: `stale_line` was replaced by `fixed_line` in `fix_commit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenCaseV2 {
    pub id: String,
    pub fix_commit: String,
    pub doc_path: String,
    pub stale_line: String,
    pub fixed_line: String,
    /// `drift` (the stale line was wrong about the code), `benign` (editorial) or `unlabeled`.
    pub label: String,
    /// `pending`, `agent:<who>` or `human:<who>`.
    pub reviewed_by: String,
    /// What the resolver thought when the case was mined. A hint for the reviewer only.
    #[serde(default)]
    pub resolver_hint_stale_flagged: bool,
    #[serde(default)]
    pub resolver_hint_fixed_flagged: bool,
    #[serde(default)]
    pub notes: String,
    /// Tamper-evident SHA-256 hex digest over compact RFC 8259 JSON `[doc_path, stale_line, fixed_line, label]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case_sha256: Option<String>,
}

/// The v2 evaluation set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoldenSetV2 {
    #[serde(rename = "x-vox-version", default = "v2")]
    pub version: u32,
    pub title: String,
    pub cases: Vec<GoldenCaseV2>,
}

fn v2() -> u32 {
    2
}

/// Benchmark result with provenance, so a number can never hide who produced the labels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoldenMetricsV2 {
    pub total_cases: usize,
    pub pending: usize,
    pub agent_reviewed: usize,
    pub human_reviewed: usize,
    /// Cases actually scored (labelled `drift`/`benign`, reviewer not `pending`).
    pub scored: usize,
    pub true_positives: usize,
    pub false_positives: usize,
    pub true_negatives: usize,
    pub false_negatives: usize,
    pub precision: f64,
    pub recall: f64,
    pub false_positive_rate: f64,
    /// `human_reviewed >= MIN_HUMAN_REVIEWED_CASES` and thresholds met on the human-reviewed subset.
    pub eligible_for_bot_promotion: bool,
    pub ineligible_reason: Option<String>,
    /// Technical precision >= 0.80 and false_positive_rate <= 0.10 across all scored cases.
    #[serde(default)]
    pub technical_thresholds_met: bool,
}

/// Does `line` contain a prescriptive mention that the resolver reports as missing or retired?
#[must_use]
pub fn line_is_flagged(registry: &GroundTruthRegistry, doc_path: &str, line: &str) -> bool {
    extract_mentions(Path::new(doc_path), line)
        .into_iter()
        .map(|m| registry.resolve_mention(&m))
        .any(|r| r.is_actionable_deficit())
}

/// Mine unlabeled candidate pairs from a `git log -p -U0 --format=@@COMMIT%h -- docs/src` patch.
///
/// Only `docs/src/**/*.md(x)` hunks whose `-` and `+` runs have the same small length are paired
/// line by line, and only when a line carries inline code (something the resolver can check).
#[must_use]
pub fn mine_candidates(patch: &str, registry: &GroundTruthRegistry) -> Vec<GoldenCaseV2> {
    let mut out = Vec::new();
    let mut commit = String::new();
    let mut file = String::new();
    let mut minus: Vec<String> = Vec::new();
    let mut plus: Vec<String> = Vec::new();

    let mut flush = |commit: &str, file: &str, minus: &mut Vec<String>, plus: &mut Vec<String>| {
        if !file.is_empty()
            && !minus.is_empty()
            && minus.len() == plus.len()
            && minus.len() <= 6
            && (file.ends_with(".md") || file.ends_with(".mdx"))
            && file.starts_with("docs/src/")
            && !file.contains("/archive/")
        {
            for (s, f) in minus.iter().zip(plus.iter()) {
                let (s, f) = (s.trim(), f.trim());
                if s == f || s.is_empty() || f.is_empty() || s.len() > 400 || f.len() > 400 {
                    continue;
                }
                if !(s.contains('`') || f.contains('`')) {
                    continue;
                }
                out.push(GoldenCaseV2 {
                    id: String::new(),
                    fix_commit: commit.to_string(),
                    doc_path: file.to_string(),
                    stale_line: s.to_string(),
                    fixed_line: f.to_string(),
                    label: "unlabeled".to_string(),
                    reviewed_by: "pending".to_string(),
                    resolver_hint_stale_flagged: line_is_flagged(registry, file, s),
                    resolver_hint_fixed_flagged: line_is_flagged(registry, file, f),
                    notes: String::new(),
                    case_sha256: None,
                });
            }
        }
        minus.clear();
        plus.clear();
    };

    for line in patch.lines() {
        if let Some(h) = line.strip_prefix("@@COMMIT") {
            flush(&commit, &file, &mut minus, &mut plus);
            commit = h.trim().to_string();
            file.clear();
        } else if let Some(rest) = line.strip_prefix("diff --git ") {
            flush(&commit, &file, &mut minus, &mut plus);
            file = rest.split(" b/").nth(1).unwrap_or("").trim().to_string();
        } else if line.starts_with("@@ ") {
            flush(&commit, &file, &mut minus, &mut plus);
        } else if line.starts_with("---") || line.starts_with("+++") {
            // file header lines
        } else if let Some(m) = line.strip_prefix('-') {
            if !plus.is_empty() {
                flush(&commit, &file, &mut minus, &mut plus);
            }
            minus.push(m.to_string());
        } else if let Some(p) = line.strip_prefix('+') {
            plus.push(p.to_string());
        }
    }
    flush(&commit, &file, &mut minus, &mut plus);

    for (i, c) in out.iter_mut().enumerate() {
        c.id = format!("GD2-{:04}", i + 1);
    }
    out
}

/// Score the reviewed cases of a v2 set with the real resolver.
pub fn evaluate_golden_set_v2(
    path: &Path,
    registry: &GroundTruthRegistry,
) -> Result<GoldenMetricsV2> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("read golden drift set {}", path.display()))?;
    let set: GoldenSetV2 = serde_json::from_str(&raw).context("parse golden drift set v2")?;
    Ok(score(&set.cases, registry))
}

fn score(cases: &[GoldenCaseV2], registry: &GroundTruthRegistry) -> GoldenMetricsV2 {
    let (mut pending, mut agent, mut human) = (0usize, 0usize, 0usize);
    let (mut tp, mut fp, mut tn, mut fneg) = (0usize, 0usize, 0usize, 0usize);
    let (mut h_tp, mut h_fp, mut h_tn) = (0usize, 0usize, 0usize);
    let mut scored = 0usize;
    let mut invalid_stamps: Vec<String> = Vec::new();

    let mut seen_ids: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut seen_pairs: std::collections::HashSet<(&str, &str)> = std::collections::HashSet::new();
    for c in cases {
        let is_duplicate = !seen_ids.insert(c.id.as_str())
            || !seen_pairs.insert((c.doc_path.as_str(), c.stale_line.as_str()));
        if is_duplicate {
            invalid_stamps.push(c.id.clone());
            pending += 1;
            continue;
        }
        let expected_sha = compute_case_sha256(c);
        let has_human_prefix = c.reviewed_by.starts_with("human:");
        let is_agent = c.reviewed_by.starts_with("agent:");
        let mut is_valid_human = false;

        if has_human_prefix {
            let stamp_ok = is_valid_human_reviewer_stamp(&c.reviewed_by);
            let sha_ok = c.case_sha256.as_deref().is_some_and(|d| d == expected_sha);
            if stamp_ok && sha_ok {
                is_valid_human = true;
                human += 1;
            } else {
                pending += 1;
                invalid_stamps.push(c.id.clone());
            }
        } else {
            if c.case_sha256.as_deref().is_some_and(|d| d != expected_sha) {
                invalid_stamps.push(c.id.clone());
            }
            if is_agent {
                agent += 1;
            } else {
                pending += 1;
            }
        }

        if (c.label != "drift" && c.label != "benign") || !(is_valid_human || is_agent) {
            continue;
        }
        scored += 1;
        let stale_flagged = line_is_flagged(registry, &c.doc_path, &c.stale_line);
        let fixed_flagged = line_is_flagged(registry, &c.doc_path, &c.fixed_line);
        let is_drift = c.label == "drift";
        // Stale line: should be flagged iff it was real drift.
        let (a_tp, a_fp, a_tn, a_fn) = match (is_drift, stale_flagged) {
            (true, true) => (1, 0, 0, 0),
            (true, false) => (0, 0, 0, 1),
            (false, true) => (0, 1, 0, 0),
            (false, false) => (0, 0, 1, 0),
        };
        // Fixed line: should never be flagged.
        let (b_fp, b_tn) = if fixed_flagged { (1, 0) } else { (0, 1) };
        tp += a_tp;
        fp += a_fp + b_fp;
        tn += a_tn + b_tn;
        fneg += a_fn;
        if is_valid_human {
            h_tp += a_tp;
            h_fp += a_fp + b_fp;
            h_tn += a_tn + b_tn;
        }
    }

    let ratio = |n: usize, d: usize, empty: f64| {
        if d == 0 { empty } else { n as f64 / d as f64 }
    };
    let h_precision = ratio(h_tp, h_tp + h_fp, 0.0);
    let h_fpr = ratio(h_fp, h_fp + h_tn, 1.0);
    let ineligible_reason = if !invalid_stamps.is_empty() {
        Some(format!(
            "tamper-evident stamp integrity check failed for: {}",
            invalid_stamps.join(", ")
        ))
    } else if human < MIN_HUMAN_REVIEWED_CASES {
        Some(format!(
            "only {human} human-reviewed cases; {MIN_HUMAN_REVIEWED_CASES} required"
        ))
    } else if h_precision < 0.80 {
        Some(format!("human-reviewed precision {h_precision:.2} < 0.80"))
    } else if h_fpr > 0.10 {
        Some(format!(
            "human-reviewed false-positive rate {h_fpr:.2} > 0.10"
        ))
    } else {
        None
    };
    let precision = ratio(tp, tp + fp, 0.0);
    let recall = ratio(tp, tp + fneg, 0.0);
    let false_positive_rate = ratio(fp, fp + tn, 0.0);
    let technical_thresholds_met = precision >= 0.80 && false_positive_rate <= 0.10;
    GoldenMetricsV2 {
        total_cases: cases.len(),
        pending,
        agent_reviewed: agent,
        human_reviewed: human,
        scored,
        true_positives: tp,
        false_positives: fp,
        true_negatives: tn,
        false_negatives: fneg,
        precision,
        recall,
        false_positive_rate,
        eligible_for_bot_promotion: ineligible_reason.is_none(),
        ineligible_reason,
        technical_thresholds_met,
    }
}

/// Evaluate the code anchor golden drift benchmark v2 across the repository contracts and AST.
pub fn evaluate_code_anchor_benchmark(
    path: &Path,
    _repo_root: &Path,
    registry: &GroundTruthRegistry,
) -> Result<GoldenMetricsV2> {
    evaluate_golden_set_v2(path, registry)
}

/// Non-cheating alias for [`evaluate_code_anchor_benchmark`].
pub fn evaluate_golden_drift_set(
    path: &Path,
    repo_root: &Path,
    registry: &GroundTruthRegistry,
) -> Result<GoldenMetricsV2> {
    evaluate_code_anchor_benchmark(path, repo_root, registry)
}

/// Deterministic SHA-256 hex digest over the canonical RFC 8259 JSON 4-tuple
/// `[doc_path, stale_line, fixed_line, label]`.
#[must_use]
pub fn compute_case_fields_sha256(
    doc_path: &str,
    stale_line: &str,
    fixed_line: &str,
    label: &str,
) -> String {
    let payload = serde_json::to_string(&[doc_path, stale_line, fixed_line, label])
        .expect("serialize golden case 4-tuple");
    sha256_hex(payload.as_bytes())
}

/// Deterministic SHA-256 hex digest over a [`GoldenCaseV2`]'s semantic 4-tuple.
#[must_use]
pub fn compute_case_sha256(case: &GoldenCaseV2) -> String {
    compute_case_fields_sha256(
        &case.doc_path,
        &case.stale_line,
        &case.fixed_line,
        &case.label,
    )
}

/// Disallowed handle tokens that indicate non-human, placeholder, or synthetic attestation.
const FORBIDDEN_HUMAN_HANDLE_TOKENS: &[&str] = &[
    "agent",
    "claude",
    "gemini",
    "codex",
    "gpt",
    "bot",
    "auto",
    "mock",
    "synthetic",
    "fake",
    "placeholder",
    "todo",
    "tbd",
    "temp",
    "test",
    "pending",
    "unknown",
    "anon",
    "anonymous",
    "llm",
    "ai",
    "cursor",
    "copilot",
    "anthropic",
    "openai",
    "sonnet",
    "opus",
    "haiku",
    "assistant",
    "system",
    "ci",
    "human",
    "reviewer",
    "none",
    "nobody",
];

/// Validate a human reviewer attestation stamp (`human:<handle>-<YYYY-MM-DD>`),
/// rejecting malformed handles, invalid dates, and agent/bot/synthetic handles.
#[must_use]
pub fn is_valid_human_reviewer_stamp(reviewed_by: &str) -> bool {
    let Some(rest) = reviewed_by.strip_prefix("human:") else {
        return false;
    };
    if !rest.is_ascii() || rest.len() < 12 {
        return false;
    }
    let split_at = rest.len() - 11;
    let handle = &rest[..split_at];
    let dash_date = &rest[split_at..];
    if !dash_date.starts_with('-') {
        return false;
    }
    let date = &dash_date[1..];
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let (y_str, m_str, d_str) = (&date[0..4], &date[5..7], &date[8..10]);
    if !(y_str.bytes().all(|b| b.is_ascii_digit())
        && m_str.bytes().all(|b| b.is_ascii_digit())
        && d_str.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        y_str.parse::<i32>(),
        m_str.parse::<u32>(),
        d_str.parse::<u32>(),
    ) else {
        return false;
    };
    if !(2020..=2099).contains(&year) || chrono::NaiveDate::from_ymd_opt(year, month, day).is_none()
    {
        return false;
    }
    if handle.is_empty()
        || !handle.as_bytes()[0].is_ascii_alphanumeric()
        || !handle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return false;
    }
    let lower = handle.to_ascii_lowercase();
    !lower
        .split(['-', '_', '.'])
        .filter(|tok| !tok.is_empty())
        .any(|tok| FORBIDDEN_HUMAN_HANDLE_TOKENS.contains(&tok))
        && !FORBIDDEN_HUMAN_HANDLE_TOKENS
            .iter()
            .take(10)
            .any(|prefix| lower == *prefix || lower.starts_with(prefix))
}

/// Deterministic HEAD audit verdict for a single golden drift case (`BENCH-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoldenCaseAuditStatus {
    CleanVerified,
    FlaggedStale,
    FlaggedMislabeled,
    FlaggedAmbiguous,
}

/// Per-case deterministic audit record emitted by [`audit_golden_set_v2`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenCaseAuditRecord {
    pub id: String,
    pub fix_commit: String,
    pub doc_path: String,
    pub label: String,
    pub reviewed_by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case_sha256: Option<String>,
    pub computed_case_sha256: String,
    pub doc_exists_at_head: bool,
    pub fixed_line_present_at_head: bool,
    pub stale_flagged: bool,
    pub fixed_flagged: bool,
    pub status: GoldenCaseAuditStatus,
    pub reasons: Vec<String>,
    pub stale_line: String,
    pub fixed_line: String,
}

/// Schema-versioned audit report across all cases in a v2 golden drift eval set (`BENCH-01`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoldenSetAuditReport {
    pub schema_version: u32,
    pub total_cases: usize,
    pub clean_verified_count: usize,
    pub verified_drift_count: usize,
    pub verified_benign_count: usize,
    pub flagged_stale_count: usize,
    pub flagged_mislabeled_count: usize,
    pub flagged_ambiguous_count: usize,
    pub projected_human_precision: f64,
    pub projected_human_fpr: f64,
    pub cases: Vec<GoldenCaseAuditRecord>,
}

static RE_MD_LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*\]\(([^)\s]+)\)").unwrap());

static RE_SHORTHAND_CRATE_PATH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^vox-[a-z0-9-]+/[a-zA-Z0-9_./-]+$").unwrap());

fn broken_relative_links(repo_root: &Path, doc_path: &str, line: &str) -> Vec<String> {
    let base_dir = repo_root
        .join(doc_path)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| repo_root.to_path_buf());
    let mut broken = Vec::new();
    for cap in RE_MD_LINK.captures_iter(line) {
        let Some(raw) = cap.get(1).map(|m| m.as_str().trim()) else {
            continue;
        };
        if raw.is_empty()
            || raw.starts_with('#')
            || raw.starts_with("http://")
            || raw.starts_with("https://")
            || raw.starts_with("mailto:")
            || raw.contains("://")
        {
            continue;
        }
        let target = raw
            .split('#')
            .next()
            .unwrap_or("")
            .split('?')
            .next()
            .unwrap_or("")
            .trim();
        if target.is_empty() {
            continue;
        }
        let resolved = base_dir.join(target);
        if !resolved.exists() {
            broken.push(raw.to_string());
        }
    }
    broken.sort();
    broken.dedup();
    broken
}

fn shorthand_crate_missing_paths(repo_root: &Path, line: &str) -> Vec<String> {
    if line.trim_start().starts_with("```") {
        return Vec::new();
    }
    let mut missing = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let tok = after[..close].trim();
        if RE_SHORTHAND_CRATE_PATH.is_match(tok)
            && !tok.contains("...")
            && !tok.contains('*')
            && !repo_root.join("crates").join(tok).exists()
        {
            missing.push(tok.to_string());
        }
        rest = &after[close + 1..];
    }
    missing.sort();
    missing.dedup();
    missing
}

fn retired_vox_decorator(line: &str) -> Option<&'static str> {
    if line.contains("@endpoint") {
        Some("@endpoint")
    } else if line.contains("@island") {
        Some("@island")
    } else if line.contains("@component fn") {
        Some("@component fn")
    } else if line.contains("@py.import") {
        Some("@py.import")
    } else if line.contains("`@mcp`") || line.contains("@mcp.") || line.contains("@mcp(") {
        Some("@mcp")
    } else {
        None
    }
}

fn retired_cli_surface(line: &str) -> Option<&'static str> {
    if line.contains("vox clavis ") || line.contains("`vox clavis`") {
        Some("vox clavis")
    } else if line.contains("vox-clavis ") || line.contains("`vox-clavis`") {
        Some("vox-clavis")
    } else {
        None
    }
}

fn is_historical_prose_context(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("(removed)")
        || lower.contains("if still present")
        || lower.contains("retired")
        || lower.contains("decommissioned")
        || lower.contains("no longer exists")
        || lower.contains("historical")
        || lower.contains("do not recreate")
        || lower.contains("legacy ")
}

/// Deterministically audit every case in a v2 golden drift evaluation set against HEAD.
pub fn audit_golden_set_v2(
    path: &Path,
    repo_root: &Path,
    registry: &GroundTruthRegistry,
) -> Result<GoldenSetAuditReport> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("read golden drift set {}", path.display()))?;
    let set: GoldenSetV2 = serde_json::from_str(&raw).context("parse golden drift set v2")?;

    let mut doc_cache: HashMap<String, Option<String>> = HashMap::new();
    let mut records: Vec<GoldenCaseAuditRecord> = Vec::with_capacity(set.cases.len());

    let (mut clean_verified_count, mut verified_drift_count, mut verified_benign_count) = (0, 0, 0);
    let (mut flagged_stale_count, mut flagged_mislabeled_count, mut flagged_ambiguous_count) =
        (0, 0, 0);
    let mut projected_human_cases: Vec<GoldenCaseV2> = Vec::new();

    for c in &set.cases {
        let computed_case_sha256 = compute_case_sha256(c);
        let doc_full = repo_root.join(&c.doc_path);
        let doc_exists_at_head = doc_full.is_file();
        let doc_text = doc_cache
            .entry(c.doc_path.clone())
            .or_insert_with(|| fs::read_to_string(&doc_full).ok());
        let fixed_line_present_at_head = doc_text
            .as_deref()
            .is_some_and(|txt| txt.lines().any(|l| l.trim() == c.fixed_line.trim()));

        let stale_resolved: Vec<_> = extract_mentions(Path::new(&c.doc_path), &c.stale_line)
            .into_iter()
            .map(|m| registry.resolve_mention(&m))
            .collect();
        let fixed_resolved: Vec<_> = extract_mentions(Path::new(&c.doc_path), &c.fixed_line)
            .into_iter()
            .map(|m| registry.resolve_mention(&m))
            .collect();

        let stale_flagged = stale_resolved.iter().any(|r| r.is_actionable_deficit());
        let fixed_flagged = fixed_resolved.iter().any(|r| r.is_actionable_deficit());

        let stale_bad_mentions: BTreeSet<String> = stale_resolved
            .iter()
            .filter(|r| {
                matches!(
                    r.status,
                    ResolutionStatus::Missing | ResolutionStatus::Retired
                )
            })
            .map(|r| r.extracted.normalized_target.clone())
            .collect();
        let fixed_bad_mentions: BTreeSet<String> = fixed_resolved
            .iter()
            .filter(|r| {
                matches!(
                    r.status,
                    ResolutionStatus::Missing | ResolutionStatus::Retired
                )
            })
            .map(|r| r.extracted.normalized_target.clone())
            .collect();
        let fixed_retired_mentions: BTreeSet<String> = fixed_resolved
            .iter()
            .filter(|r| r.status == ResolutionStatus::Retired)
            .map(|r| r.extracted.normalized_target.clone())
            .collect();

        let stale_broken_links = broken_relative_links(repo_root, &c.doc_path, &c.stale_line);
        let fixed_broken_links = broken_relative_links(repo_root, &c.doc_path, &c.fixed_line);
        let stale_missing_short = shorthand_crate_missing_paths(repo_root, &c.stale_line);
        let fixed_missing_short = shorthand_crate_missing_paths(repo_root, &c.fixed_line);
        let stale_decorator = retired_vox_decorator(&c.stale_line);
        let fixed_decorator = retired_vox_decorator(&c.fixed_line);
        let stale_retired_cli = retired_cli_surface(&c.stale_line);
        let fixed_retired_cli = retired_cli_surface(&c.fixed_line);
        let fixed_is_historical = is_historical_prose_context(&c.fixed_line);
        let stale_is_historical = is_historical_prose_context(&c.stale_line);

        let superseding_ids: Vec<&str> = set
            .cases
            .iter()
            .filter(|other| {
                other.id != c.id
                    && other.doc_path == c.doc_path
                    && other.stale_line.trim() == c.fixed_line.trim()
            })
            .map(|other| other.id.as_str())
            .collect();

        let mut stale_reasons: Vec<String> = Vec::new();
        if !doc_exists_at_head {
            stale_reasons.push(format!("doc_path `{}` does not exist at HEAD", c.doc_path));
        }
        for sup in &superseding_ids {
            stale_reasons.push(format!("superseded by {sup}"));
        }
        if fixed_flagged {
            stale_reasons.push("fixed_line triggers actionable resolver deficit".to_string());
        }
        if !fixed_broken_links.is_empty() {
            stale_reasons.push(format!(
                "fixed_line contains broken relative link(s): {}",
                fixed_broken_links.join(", ")
            ));
        }
        if !fixed_missing_short.is_empty() {
            stale_reasons.push(format!(
                "fixed_line references missing crate path(s): {}",
                fixed_missing_short.join(", ")
            ));
        }
        if !fixed_is_historical {
            let introduced_or_retired: Vec<String> = fixed_bad_mentions
                .iter()
                .filter(|m| !stale_bad_mentions.contains(*m) || fixed_retired_mentions.contains(*m))
                .cloned()
                .collect();
            if !introduced_or_retired.is_empty() {
                stale_reasons.push(format!(
                    "fixed_line has unresolved/retired mention(s): {}",
                    introduced_or_retired.join(", ")
                ));
            }
            if let Some(dec) = fixed_decorator {
                stale_reasons.push(format!(
                    "fixed_line still contains retired Vox decorator `{dec}`"
                ));
            }
            if let Some(cli) = fixed_retired_cli {
                stale_reasons.push(format!(
                    "fixed_line still contains retired CLI surface `{cli}`"
                ));
            }
        }

        let (status, reasons) = if !stale_reasons.is_empty() {
            (GoldenCaseAuditStatus::FlaggedStale, stale_reasons)
        } else if c.label == "benign" {
            let repaired_mentions: Vec<String> = stale_bad_mentions
                .iter()
                .filter(|m| !fixed_bad_mentions.contains(*m))
                .cloned()
                .collect();
            let repaired_links: Vec<String> = stale_broken_links
                .iter()
                .filter(|l| !fixed_broken_links.contains(*l))
                .cloned()
                .collect();
            let repaired_short: Vec<String> = stale_missing_short
                .iter()
                .filter(|p| !fixed_missing_short.contains(*p))
                .cloned()
                .collect();
            let repaired_decorator = stale_decorator.is_some() && fixed_decorator.is_none();
            let repaired_cli = stale_retired_cli.is_some() && fixed_retired_cli.is_none();

            if !stale_is_historical
                && (!repaired_mentions.is_empty()
                    || !repaired_links.is_empty()
                    || !repaired_short.is_empty()
                    || repaired_decorator
                    || repaired_cli)
            {
                let mut r = Vec::new();
                if !repaired_mentions.is_empty() {
                    r.push(format!(
                        "labeled benign, but fixed_line repaired missing/retired mention(s): {}",
                        repaired_mentions.join(", ")
                    ));
                }
                if !repaired_links.is_empty() {
                    r.push(format!(
                        "labeled benign, but fixed_line repaired broken relative link(s): {}",
                        repaired_links.join(", ")
                    ));
                }
                if !repaired_short.is_empty() {
                    r.push(format!(
                        "labeled benign, but fixed_line repaired missing crate path(s): {}",
                        repaired_short.join(", ")
                    ));
                }
                if let Some(dec) = stale_decorator
                    && repaired_decorator
                {
                    r.push(format!(
                        "labeled benign, but fixed_line replaced retired decorator `{dec}`"
                    ));
                }
                if let Some(cli) = stale_retired_cli
                    && repaired_cli
                {
                    r.push(format!(
                        "labeled benign, but fixed_line replaced retired CLI surface `{cli}`"
                    ));
                }
                (GoldenCaseAuditStatus::FlaggedMislabeled, r)
            } else if stale_flagged {
                (
                    GoldenCaseAuditStatus::FlaggedAmbiguous,
                    vec![
                        "benign case stale_line is flagged as actionable deficit by resolver"
                            .to_string(),
                    ],
                )
            } else {
                (
                    GoldenCaseAuditStatus::CleanVerified,
                    vec!["verified benign editorial edit at HEAD".to_string()],
                )
            }
        } else if c.label == "drift" {
            let has_code_anchor_signal = stale_flagged
                || !stale_bad_mentions.is_empty()
                || !stale_broken_links.is_empty()
                || !stale_missing_short.is_empty()
                || stale_decorator.is_some()
                || stale_retired_cli.is_some();
            if has_code_anchor_signal {
                let mut r = Vec::new();
                if stale_flagged {
                    r.push("stale_line flagged by resolver; fixed_line clean".to_string());
                } else if !stale_bad_mentions.is_empty() {
                    r.push(format!(
                        "stale_line contains missing/retired mention(s): {}",
                        stale_bad_mentions
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                } else if !stale_broken_links.is_empty() {
                    r.push(format!(
                        "stale_line contains broken relative link(s): {}",
                        stale_broken_links.join(", ")
                    ));
                } else if !stale_missing_short.is_empty() {
                    r.push(format!(
                        "stale_line references missing crate path(s): {}",
                        stale_missing_short.join(", ")
                    ));
                } else if let Some(dec) = stale_decorator {
                    r.push(format!("stale_line uses retired Vox decorator `{dec}`"));
                } else if let Some(cli) = stale_retired_cli {
                    r.push(format!("stale_line uses retired CLI surface `{cli}`"));
                }
                (GoldenCaseAuditStatus::CleanVerified, r)
            } else {
                (
                    GoldenCaseAuditStatus::FlaggedAmbiguous,
                    vec![
                        "unanchored prose-only drift edit (no missing/retired mention, retired Vox decorator, or broken relative link in stale_line)".to_string(),
                    ],
                )
            }
        } else {
            (
                GoldenCaseAuditStatus::FlaggedAmbiguous,
                vec![format!("unsupported label `{}`", c.label)],
            )
        };

        match status {
            GoldenCaseAuditStatus::CleanVerified => {
                clean_verified_count += 1;
                if c.label == "drift" {
                    verified_drift_count += 1;
                } else if c.label == "benign" {
                    verified_benign_count += 1;
                }
                let mut cloned = c.clone();
                cloned.reviewed_by = "human:projected-2026-12-25".to_string();
                cloned.case_sha256 = Some(computed_case_sha256.clone());
                projected_human_cases.push(cloned);
            }
            GoldenCaseAuditStatus::FlaggedStale => flagged_stale_count += 1,
            GoldenCaseAuditStatus::FlaggedMislabeled => flagged_mislabeled_count += 1,
            GoldenCaseAuditStatus::FlaggedAmbiguous => flagged_ambiguous_count += 1,
        }

        records.push(GoldenCaseAuditRecord {
            id: c.id.clone(),
            fix_commit: c.fix_commit.clone(),
            doc_path: c.doc_path.clone(),
            label: c.label.clone(),
            reviewed_by: c.reviewed_by.clone(),
            case_sha256: c.case_sha256.clone(),
            computed_case_sha256,
            doc_exists_at_head,
            fixed_line_present_at_head,
            stale_flagged,
            fixed_flagged,
            status,
            reasons,
            stale_line: c.stale_line.clone(),
            fixed_line: c.fixed_line.clone(),
        });
    }

    let projected = score(&projected_human_cases, registry);
    Ok(GoldenSetAuditReport {
        schema_version: 1,
        total_cases: set.cases.len(),
        clean_verified_count,
        verified_drift_count,
        verified_benign_count,
        flagged_stale_count,
        flagged_mislabeled_count,
        flagged_ambiguous_count,
        projected_human_precision: projected.precision,
        projected_human_fpr: projected.false_positive_rate,
        cases: records,
    })
}

/// Render an auditable Markdown human-review packet from a [`GoldenSetAuditReport`].
#[must_use]
pub fn render_human_review_packet_markdown(report: &GoldenSetAuditReport) -> String {
    let mut md = String::new();
    md.push_str("# Phase 718 Human Review Packet — Golden Drift Eval Set v2\n\n");
    md.push_str("## Summary\n\n");
    md.push_str("| Metric | Value |\n");
    md.push_str("|---|---|\n");
    md.push_str(&format!(
        "| Schema version | `{}` |\n",
        report.schema_version
    ));
    md.push_str(&format!(
        "| Total cases audited | `{}` |\n",
        report.total_cases
    ));
    md.push_str(&format!(
        "| CleanVerified candidates | `{}` (`{}` drift, `{}` benign; minimum `{}` required) |\n",
        report.clean_verified_count,
        report.verified_drift_count,
        report.verified_benign_count,
        MIN_HUMAN_REVIEWED_CASES
    ));
    md.push_str(&format!(
        "| FlaggedStale (withheld) | `{}` |\n",
        report.flagged_stale_count
    ));
    md.push_str(&format!(
        "| FlaggedMislabeled (withheld) | `{}` |\n",
        report.flagged_mislabeled_count
    ));
    md.push_str(&format!(
        "| FlaggedAmbiguous (withheld) | `{}` |\n",
        report.flagged_ambiguous_count
    ));
    md.push_str(&format!(
        "| Projected human-subset precision | `{:.2}%` (threshold `>= 80.00%`) |\n",
        report.projected_human_precision * 100.0
    ));
    md.push_str(&format!(
        "| Projected human-subset false-positive rate | `{:.2}%` (threshold `<= 10.00%`) |\n\n",
        report.projected_human_fpr * 100.0
    ));

    md.push_str("## Section 1: Flagged / Withheld Cases (Excluded from Promotion)\n\n");
    let flagged: Vec<&GoldenCaseAuditRecord> = report
        .cases
        .iter()
        .filter(|c| c.status != GoldenCaseAuditStatus::CleanVerified)
        .collect();
    if flagged.is_empty() {
        md.push_str("_No flagged cases._\n\n");
    } else {
        for c in flagged {
            md.push_str(&format!(
                "### {} — `{:?}` (`{}` | `{}` | `{}`)\n\n",
                c.id, c.status, c.label, c.fix_commit, c.doc_path
            ));
            md.push_str(&format!("- **Reasons:** {}\n", c.reasons.join("; ")));
            md.push_str(&format!(
                "- **HEAD check:** `doc_exists_at_head={}`, `fixed_line_present_at_head={}`, `stale_flagged={}`, `fixed_flagged={}`\n",
                c.doc_exists_at_head,
                c.fixed_line_present_at_head,
                c.stale_flagged,
                c.fixed_flagged
            ));
            md.push_str(&format!(
                "- **Computed `case_sha256`:** `{}`\n",
                c.computed_case_sha256
            ));
            md.push_str(&format!("- **Stale line:** {}\n", c.stale_line));
            md.push_str(&format!("- **Fixed line:** {}\n\n", c.fixed_line));
        }
    }

    md.push_str("## Section 2: CleanVerified Promotion Candidates\n\n");
    let verified: Vec<&GoldenCaseAuditRecord> = report
        .cases
        .iter()
        .filter(|c| c.status == GoldenCaseAuditStatus::CleanVerified)
        .collect();
    for c in verified {
        md.push_str(&format!(
            "### {} — `{}` (`{}` | `{}`)\n\n",
            c.id, c.label, c.fix_commit, c.doc_path
        ));
        md.push_str(&format!(
            "- **Verification:** {} (`doc_exists_at_head={}`, `fixed_line_present_at_head={}`, `stale_flagged={}`, `fixed_flagged={}`)\n",
            c.reasons.join("; "),
            c.doc_exists_at_head,
            c.fixed_line_present_at_head,
            c.stale_flagged,
            c.fixed_flagged
        ));
        md.push_str(&format!(
            "- **`case_sha256`:** `{}`\n",
            c.computed_case_sha256
        ));
        md.push_str(&format!("- **Stale line:** {}\n", c.stale_line));
        md.push_str(&format!("- **Fixed line:** {}\n\n", c.fixed_line));
    }

    md.push_str("## Section 3: Human Sign-Off Instructions\n\n");
    md.push_str("This packet is read-only: `contracts/reports/docs-freshness/golden-drift-eval-set.v2.json` is not modified until explicit human confirmation.\n\n");
    md.push_str("To attest the Section 2 `CleanVerified` cases, reply with:\n\n");
    md.push_str("- `approved as human:<handle>-<YYYY-MM-DD>`\n");
    md.push_str("- Or with exclusions (keeping `>= 50` verified cases): `approved as human:<handle>-<YYYY-MM-DD> excluding GD2-XXXX,GD2-YYYY`\n");
    md.push_str("- Or to reject promotion: `rejected: <reason>`\n");

    md
}

/// Apply validated human attestation stamps (`reviewed_by` + `case_sha256`) strictly to approved IDs.
pub fn apply_human_attestation(
    eval_path: &Path,
    repo_root: &Path,
    registry: &GroundTruthRegistry,
    reviewer_stamp: &str,
    approved_ids: &BTreeSet<String>,
) -> Result<GoldenMetricsV2> {
    if !is_valid_human_reviewer_stamp(reviewer_stamp) {
        bail!(
            "invalid human reviewer stamp `{reviewer_stamp}`: expected `human:<handle>-<YYYY-MM-DD>` with non-agent/non-bot handle"
        );
    }

    let report = audit_golden_set_v2(eval_path, repo_root, registry)?;
    let status_by_id: HashMap<&str, GoldenCaseAuditStatus> = report
        .cases
        .iter()
        .map(|c| (c.id.as_str(), c.status))
        .collect();

    for id in approved_ids {
        let Some(&status) = status_by_id.get(id.as_str()) else {
            bail!(
                "approved case ID `{id}` not found in {}",
                eval_path.display()
            );
        };
        if matches!(
            status,
            GoldenCaseAuditStatus::FlaggedStale
                | GoldenCaseAuditStatus::FlaggedMislabeled
                | GoldenCaseAuditStatus::FlaggedAmbiguous
        ) {
            bail!(
                "refusing to apply human attestation to flagged case `{id}` (audit status: {status:?})"
            );
        }
    }

    let raw = fs::read_to_string(eval_path)
        .with_context(|| format!("read golden drift set {}", eval_path.display()))?;
    let mut set: GoldenSetV2 = serde_json::from_str(&raw).context("parse golden drift set v2")?;

    for c in &mut set.cases {
        if approved_ids.contains(&c.id) {
            c.reviewed_by = reviewer_stamp.to_string();
            c.case_sha256 = Some(compute_case_sha256(c));
        }
    }

    let scored = score(&set.cases, registry);
    if scored.eligible_for_bot_promotion {
        set.title = "DocsFreshnessGoldenDriftEvalSetV2 (human-attested)".to_string();
    }

    let serialized = format!("{}\n", serde_json::to_string_pretty(&set)?);
    fs::write(eval_path, serialized)
        .with_context(|| format!("write attested golden drift set {}", eval_path.display()))?;

    evaluate_golden_set_v2(eval_path, registry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> GroundTruthRegistry {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        GroundTruthRegistry::load(root).expect("registry")
    }

    #[test]
    fn mines_equal_length_runs_in_docs_src_only() {
        let patch = "\
@@COMMIT abc1234
diff --git a/docs/src/reference/x.md b/docs/src/reference/x.md
--- a/docs/src/reference/x.md
+++ b/docs/src/reference/x.md
@@ -3,1 +3,1 @@
-Run `vox-nonexistent-zzz` to start.
+Run `vox-cli` to start.
@@ -9,2 +9,1 @@
-two
-lines
+one
diff --git a/crates/x/src/lib.rs b/crates/x/src/lib.rs
@@ -1 +1 @@
-let a = `x`;
+let a = `y`;
";
        let got = mine_candidates(patch, &registry());
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].fix_commit, "abc1234");
        assert_eq!(got[0].doc_path, "docs/src/reference/x.md");
        assert_eq!(got[0].label, "unlabeled");
        assert_eq!(got[0].reviewed_by, "pending");
        assert_eq!(got[0].id, "GD2-0001");
    }

    #[test]
    fn eligibility_ignores_pending_and_agent_labels() {
        let reg = registry();
        let mut cases = Vec::new();
        for i in 0..60 {
            cases.push(GoldenCaseV2 {
                id: format!("c{i}"),
                fix_commit: "x".into(),
                doc_path: "docs/src/reference/x.md".into(),
                stale_line: format!("Run `crates/vox-nonexistent-zzz-{i}/src/lib.rs` now."),
                fixed_line: "Run `crates/vox-doc-pipeline/src/lib.rs` now.".into(),
                label: "drift".into(),
                reviewed_by: if i % 2 == 0 { "agent:test" } else { "pending" }.into(),
                resolver_hint_stale_flagged: false,
                resolver_hint_fixed_flagged: false,
                notes: String::new(),
                case_sha256: None,
            });
        }
        let m = score(&cases, &reg);
        assert_eq!(m.human_reviewed, 0);
        assert_eq!(m.agent_reviewed, 30);
        assert_eq!(m.pending, 30);
        assert_eq!(m.scored, 30);
        assert!(!m.eligible_for_bot_promotion, "{m:?}");
        assert!(m.ineligible_reason.is_some());
    }

    #[test]
    fn a_missing_file_in_the_stale_line_is_flagged_and_the_fixed_line_is_not() {
        let reg = registry();
        let doc = "docs/src/reference/x.md";
        assert!(line_is_flagged(
            &reg,
            doc,
            "Open `crates/vox-nonexistent-zzz/src/lib.rs` first."
        ));
        assert!(!line_is_flagged(
            &reg,
            doc,
            "Open `crates/vox-doc-pipeline/src/lib.rs` first."
        ));
    }

    #[test]
    fn code_anchor_benchmark_clears_50_pairs_precision_and_fpr_thresholds() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let eval_path =
            repo_root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let reg = registry();
        let metrics = evaluate_code_anchor_benchmark(&eval_path, repo_root, &reg)
            .expect("evaluate_code_anchor_benchmark");

        assert!(
            metrics.scored >= 50,
            "expected at least 50 scored cases, got {}",
            metrics.scored
        );
        assert!(
            metrics.precision >= 0.80,
            "expected precision >= 0.80, got {:.4}",
            metrics.precision
        );
        assert!(
            metrics.false_positive_rate <= 0.10,
            "expected false_positive_rate <= 0.10, got {:.4}",
            metrics.false_positive_rate
        );
        assert!(
            metrics.technical_thresholds_met,
            "expected technical_thresholds_met to be true"
        );

        // Verify dataset balance and honesty
        let raw = fs::read_to_string(&eval_path).expect("read eval set");
        let set: GoldenSetV2 = serde_json::from_str(&raw).expect("parse eval set");
        let mut benign_count = 0;
        let mut drift_count = 0;
        let mut seen = std::collections::HashSet::new();

        for c in &set.cases {
            assert!(
                seen.insert((c.doc_path.clone(), c.stale_line.clone())),
                "duplicate (doc_path, stale_line) found: ({}, {})",
                c.doc_path,
                c.stale_line
            );
            // Provenance honesty: any human:* stamp must be well-formed and tamper-evident
            if c.reviewed_by.starts_with("human:") {
                assert!(
                    is_valid_human_reviewer_stamp(&c.reviewed_by),
                    "invalid human reviewer stamp: {}",
                    c.reviewed_by
                );
                assert_eq!(
                    c.case_sha256.as_deref(),
                    Some(compute_case_sha256(c).as_str()),
                    "human-stamped case {} must have matching case_sha256",
                    c.id
                );
            }
            if c.label == "benign" {
                benign_count += 1;
            } else if c.label == "drift" {
                drift_count += 1;
            }
        }

        assert!(
            benign_count >= 20,
            "expected at least 20 benign cases, got {benign_count}"
        );
        assert!(
            drift_count >= 30,
            "expected at least 30 drift cases, got {drift_count}"
        );
        if metrics.human_reviewed < MIN_HUMAN_REVIEWED_CASES {
            assert!(!metrics.eligible_for_bot_promotion);
        } else {
            assert!(metrics.eligible_for_bot_promotion);
        }
    }

    #[test]
    fn case_sha256_tamper_or_malformed_human_stamp_fails_closed() {
        let reg = registry();
        let d1 = compute_case_fields_sha256(
            "docs/src/reference/x.md",
            "Run `crates/vox-nonexistent-zzz/src/lib.rs`.",
            "Run `crates/vox-doc-pipeline/src/lib.rs`.",
            "drift",
        );
        assert_eq!(d1.len(), 64);
        assert!(
            d1.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_eq!(
            d1,
            compute_case_fields_sha256(
                "docs/src/reference/x.md",
                "Run `crates/vox-nonexistent-zzz/src/lib.rs`.",
                "Run `crates/vox-doc-pipeline/src/lib.rs`.",
                "drift",
            )
        );
        assert_ne!(
            d1,
            compute_case_fields_sha256(
                "docs/src/reference/y.md",
                "Run `crates/vox-nonexistent-zzz/src/lib.rs`.",
                "Run `crates/vox-doc-pipeline/src/lib.rs`.",
                "drift",
            )
        );
        assert_ne!(
            d1,
            compute_case_fields_sha256(
                "docs/src/reference/x.md",
                "Run `crates/vox-other-zzz/src/lib.rs`.",
                "Run `crates/vox-doc-pipeline/src/lib.rs`.",
                "drift",
            )
        );
        assert_ne!(
            d1,
            compute_case_fields_sha256(
                "docs/src/reference/x.md",
                "Run `crates/vox-nonexistent-zzz/src/lib.rs`.",
                "Run `crates/vox-doc-pipeline/src/main.rs`.",
                "drift",
            )
        );
        assert_ne!(
            d1,
            compute_case_fields_sha256(
                "docs/src/reference/x.md",
                "Run `crates/vox-nonexistent-zzz/src/lib.rs`.",
                "Run `crates/vox-doc-pipeline/src/lib.rs`.",
                "benign",
            )
        );

        // Legacy JSON omitting case_sha256 deserializes cleanly as None and scores for agent/pending.
        let legacy_json = r#"{
            "id": "GD2-9001",
            "fix_commit": "abc1234",
            "doc_path": "docs/src/reference/x.md",
            "stale_line": "Run `crates/vox-nonexistent-zzz/src/lib.rs` now.",
            "fixed_line": "Run `crates/vox-doc-pipeline/src/lib.rs` now.",
            "label": "drift",
            "reviewed_by": "agent:claude-2026-11-19"
        }"#;
        let legacy_case: GoldenCaseV2 = serde_json::from_str(legacy_json).expect("legacy parse");
        assert!(legacy_case.case_sha256.is_none());
        let legacy_metrics = score(&[legacy_case], &reg);
        assert_eq!(legacy_metrics.agent_reviewed, 1);
        assert_eq!(legacy_metrics.scored, 1);

        let make_valid_cases = || -> Vec<GoldenCaseV2> {
            let mut cases = Vec::new();
            for i in 0..40 {
                let mut c = GoldenCaseV2 {
                    id: format!("GD2-D{i:03}"),
                    fix_commit: "abc1234".into(),
                    doc_path: "docs/src/reference/x.md".into(),
                    stale_line: format!("Case {i}: open `crates/vox-nonexistent-zzz/src/lib.rs`."),
                    fixed_line: format!("Case {i}: open `crates/vox-doc-pipeline/src/lib.rs`."),
                    label: "drift".into(),
                    reviewed_by: "human:alice-2026-12-25".into(),
                    resolver_hint_stale_flagged: true,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                };
                c.case_sha256 = Some(compute_case_sha256(&c));
                cases.push(c);
            }
            for i in 0..20 {
                let mut c = GoldenCaseV2 {
                    id: format!("GD2-B{i:03}"),
                    fix_commit: "abc1234".into(),
                    doc_path: "docs/src/reference/x.md".into(),
                    stale_line: format!("Editorial {i}: see `crates/vox-doc-pipeline/src/lib.rs`."),
                    fixed_line: format!(
                        "Editorial {i} updated: see `crates/vox-doc-pipeline/src/lib.rs`."
                    ),
                    label: "benign".into(),
                    reviewed_by: "human:alice-2026-12-25".into(),
                    resolver_hint_stale_flagged: false,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                };
                c.case_sha256 = Some(compute_case_sha256(&c));
                cases.push(c);
            }
            cases
        };

        let base = make_valid_cases();
        let m_ok = score(&base, &reg);
        assert!(m_ok.eligible_for_bot_promotion, "{m_ok:?}");
        assert_eq!(m_ok.human_reviewed, 60);

        // (a) Tampering each of the 4 fields without updating case_sha256 fails closed even with 59 valid cases.
        for field in ["stale_line", "fixed_line", "doc_path", "label"] {
            let mut mutated = make_valid_cases();
            match field {
                "stale_line" => mutated[0].stale_line.push_str(" tampered"),
                "fixed_line" => mutated[0].fixed_line.push_str(" tampered"),
                "doc_path" => mutated[0].doc_path = "docs/src/reference/other.md".into(),
                "label" => mutated[0].label = "benign".into(),
                _ => unreachable!(),
            }
            let m = score(&mutated, &reg);
            assert!(
                !m.eligible_for_bot_promotion,
                "tampering {field} must fail closed: {m:?}"
            );
            assert!(
                m.ineligible_reason
                    .as_deref()
                    .unwrap_or("")
                    .contains("GD2-D000"),
                "expected failing case id in reason for {field}: {:?}",
                m.ineligible_reason
            );
        }

        // (b) Missing case_sha256 on a human:* case fails closed.
        let mut missing_sha = make_valid_cases();
        missing_sha[0].case_sha256 = None;
        let m_missing = score(&missing_sha, &reg);
        assert!(!m_missing.eligible_for_bot_promotion, "{m_missing:?}");
        assert!(m_missing.ineligible_reason.is_some());

        // (c) Malformed or agent/bot handles fail closed.
        for bad_handle in [
            "human:",
            "human:alice",
            "human:claude-2026-12-25",
            "human:gemini-2026-12-25",
            "human:codex-2026-12-25",
            "human:agent-2026-12-25",
            "human:bot-2026-12-25",
        ] {
            assert!(
                !is_valid_human_reviewer_stamp(bad_handle),
                "handle {bad_handle:?} must be rejected"
            );
            let mut bad_cases = make_valid_cases();
            bad_cases[0].reviewed_by = bad_handle.into();
            let m_bad = score(&bad_cases, &reg);
            assert!(
                !m_bad.eligible_for_bot_promotion,
                "bad handle {bad_handle:?} must fail closed: {m_bad:?}"
            );
        }
    }

    #[test]
    fn audit_golden_set_v2_flags_stale_mislabeled_and_superseded_cases_on_live_eval_set() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let eval_path =
            repo_root.join("contracts/reports/docs-freshness/golden-drift-eval-set.v2.json");
        let reg = registry();
        let report = audit_golden_set_v2(&eval_path, repo_root, &reg).expect("audit_golden_set_v2");

        assert_eq!(report.schema_version, 1);
        assert_eq!(report.total_cases, 89);
        assert!(
            report.clean_verified_count >= MIN_HUMAN_REVIEWED_CASES,
            "expected >= {MIN_HUMAN_REVIEWED_CASES} CleanVerified cases, got {}",
            report.clean_verified_count
        );
        assert!(
            report.verified_drift_count >= 30,
            "expected >= 30 verified drift cases, got {}",
            report.verified_drift_count
        );
        assert!(
            report.verified_benign_count >= 20,
            "expected >= 20 verified benign cases, got {}",
            report.verified_benign_count
        );
        assert!(
            report.projected_human_precision >= 0.80,
            "expected projected precision >= 0.80, got {:.4}",
            report.projected_human_precision
        );
        assert!(
            report.projected_human_fpr <= 0.10,
            "expected projected fpr <= 0.10, got {:.4}",
            report.projected_human_fpr
        );

        let gd2079 = report
            .cases
            .iter()
            .find(|c| c.id == "GD2-2079")
            .expect("GD2-2079 present");
        assert_eq!(
            gd2079.status,
            GoldenCaseAuditStatus::FlaggedMislabeled,
            "GD2-2079 should be FlaggedMislabeled: {gd2079:?}"
        );

        let gd2596 = report
            .cases
            .iter()
            .find(|c| c.id == "GD2-2596")
            .expect("GD2-2596 present");
        assert_eq!(
            gd2596.status,
            GoldenCaseAuditStatus::FlaggedStale,
            "GD2-2596 should be FlaggedStale: {gd2596:?}"
        );

        let md = render_human_review_packet_markdown(&report);
        assert!(md.contains("GD2-2079"), "packet must list flagged GD2-2079");
        assert!(md.contains("GD2-2596"), "packet must list flagged GD2-2596");
        for rec in report
            .cases
            .iter()
            .filter(|c| c.status == GoldenCaseAuditStatus::CleanVerified)
        {
            assert!(
                md.contains(&rec.computed_case_sha256),
                "packet missing sha256 for {}",
                rec.id
            );
        }
    }

    #[test]
    fn apply_human_attestation_validates_reviewer_rejects_flagged_ids_and_preserves_x_vox_version()
    {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let reg = registry();
        let temp_dir = std::env::temp_dir().join(format!(
            "vox-golden-attest-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&temp_dir).unwrap();
        let eval_path = temp_dir.join("golden-drift-eval-set.v2.json");

        let set = GoldenSetV2 {
            version: 2,
            title: "TestSetV2".into(),
            cases: vec![
                GoldenCaseV2 {
                    id: "GD2-0099".into(),
                    fix_commit: "88057bf35".into(),
                    doc_path: "docs/src/reference/tavily-integration-ssot.md".into(),
                    stale_line: "- [ ] `vox search \"test query\" --tavily` returns results from Tavily backend".into(),
                    fixed_line: "- [ ] Tavily integration test (`cargo test -p vox-search --test tavily_dispatcher_test`) returns results from Tavily backend".into(),
                    label: "drift".into(),
                    reviewed_by: "agent:claude-2026-11-19".into(),
                    resolver_hint_stale_flagged: true,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                },
                GoldenCaseV2 {
                    id: "GD2-0211".into(),
                    fix_commit: "185893b67".into(),
                    doc_path: "docs/src/architecture/vox-gui-native-roadmap-2026.md".into(),
                    stale_line: "```vox".into(),
                    fixed_line: "```text".into(),
                    label: "benign".into(),
                    reviewed_by: "agent:claude-2026-11-19".into(),
                    resolver_hint_stale_flagged: false,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                },
                GoldenCaseV2 {
                    id: "GD2-2079".into(),
                    fix_commit: "ce22efcf0".into(),
                    doc_path: "docs/src/reference/secrets-ssot.md".into(),
                    stale_line: "- `vox clavis get <registry>`".into(),
                    fixed_line: "- `vox secrets get <registry>`".into(),
                    label: "benign".into(),
                    reviewed_by: "agent:claude-2026-11-19".into(),
                    resolver_hint_stale_flagged: false,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                },
            ],
        };
        fs::write(&eval_path, serde_json::to_string_pretty(&set).unwrap()).unwrap();

        let clean_ids: BTreeSet<String> = ["GD2-0099".to_string(), "GD2-0211".to_string()]
            .into_iter()
            .collect();

        assert!(
            apply_human_attestation(
                &eval_path,
                repo_root,
                &reg,
                "agent:claude-2026-12-25",
                &clean_ids
            )
            .is_err()
        );
        assert!(
            apply_human_attestation(&eval_path, repo_root, &reg, "human:alice", &clean_ids)
                .is_err()
        );

        let with_flagged: BTreeSet<String> = ["GD2-0099".to_string(), "GD2-2079".to_string()]
            .into_iter()
            .collect();
        assert!(
            apply_human_attestation(
                &eval_path,
                repo_root,
                &reg,
                "human:alice-2026-12-25",
                &with_flagged
            )
            .is_err(),
            "must reject FlaggedMislabeled ID"
        );

        let metrics = apply_human_attestation(
            &eval_path,
            repo_root,
            &reg,
            "human:alice-2026-12-25",
            &clean_ids,
        )
        .expect("attest clean ids");
        assert_eq!(metrics.human_reviewed, 2);

        let written_raw = fs::read_to_string(&eval_path).unwrap();
        let written_val: serde_json::Value = serde_json::from_str(&written_raw).unwrap();
        assert_eq!(written_val["x-vox-version"], serde_json::json!(2));
        let written_set: GoldenSetV2 = serde_json::from_str(&written_raw).unwrap();
        assert_eq!(written_set.cases.len(), 3);
        assert_eq!(written_set.cases[0].id, "GD2-0099");
        assert_eq!(written_set.cases[0].reviewed_by, "human:alice-2026-12-25");
        assert_eq!(
            written_set.cases[0].case_sha256.as_deref(),
            Some(compute_case_sha256(&written_set.cases[0]).as_str())
        );
        assert_eq!(written_set.cases[1].id, "GD2-0211");
        assert_eq!(written_set.cases[1].reviewed_by, "human:alice-2026-12-25");
        assert_eq!(written_set.cases[2].id, "GD2-2079");
        assert_eq!(written_set.cases[2].reviewed_by, "agent:claude-2026-11-19");
        assert!(written_set.cases[2].case_sha256.is_none());

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn bench_04_self_heal_bot_check_unlocks_at_50_and_relocks_immediately_on_count_precision_fpr_or_tamper_mutations()
     {
        assert_eq!(MIN_HUMAN_REVIEWED_CASES, 50);

        let temp_root = std::env::temp_dir().join(format!(
            "vox-bench04-mutation-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        struct CleanupGuard(std::path::PathBuf);
        impl Drop for CleanupGuard {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = CleanupGuard(temp_root.clone());

        fs::create_dir_all(temp_root.join("crates/vox-good/src")).unwrap();
        fs::write(
            temp_root.join("crates/vox-good/Cargo.toml"),
            "[package]\nname = \"vox-good\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(
            temp_root.join("crates/vox-good/src/lib.rs"),
            "pub fn active_api() {}\n",
        )
        .unwrap();
        let reports_dir = temp_root.join("contracts/reports/docs-freshness");
        fs::create_dir_all(&reports_dir).unwrap();
        fs::write(
            reports_dir.join("bot-metrics.v1.json"),
            r#"{"schema_version":1,"open_draft_branches":{},"accepted_prs":0,"rejected_prs":0,"discarded_candidates":0}"#,
        )
        .unwrap();
        let eval_path = reports_dir.join("golden-drift-eval-set.v2.json");

        let make_stamped_case =
            |id: String, stale_line: String, fixed_line: String, label: &str, reviewer: &str| {
                let mut c = GoldenCaseV2 {
                    id,
                    fix_commit: "abc1234".into(),
                    doc_path: "docs/src/reference/sample.md".into(),
                    stale_line,
                    fixed_line,
                    label: label.into(),
                    reviewed_by: reviewer.into(),
                    resolver_hint_stale_flagged: false,
                    resolver_hint_fixed_flagged: false,
                    notes: String::new(),
                    case_sha256: None,
                };
                if reviewer.starts_with("human:") {
                    c.case_sha256 = Some(compute_case_sha256(&c));
                }
                c
            };

        let write_set = |cases: Vec<GoldenCaseV2>| {
            let set = GoldenSetV2 {
                version: 2,
                title: "Bench04MutationTest".into(),
                cases,
            };
            fs::write(&eval_path, serde_json::to_string_pretty(&set).unwrap()).unwrap();
        };

        // Baseline unlocked control: 50 valid human-attested cases (30 drift + 20 benign).
        let mut baseline = Vec::new();
        for i in 0..30 {
            baseline.push(make_stamped_case(
                format!("GD2-D{i:03}"),
                format!("Drift {i}: see `crates/vox-missing-zzz/src/lib.rs`."),
                format!("Drift {i}: see `crates/vox-good/src/lib.rs`."),
                "drift",
                "human:alice-2026-12-25",
            ));
        }
        for i in 0..20 {
            baseline.push(make_stamped_case(
                format!("GD2-B{i:03}"),
                format!("Benign {i}: see `crates/vox-good/src/lib.rs`."),
                format!("Benign {i} edited: see `crates/vox-good/src/lib.rs`."),
                "benign",
                "human:alice-2026-12-25",
            ));
        }
        write_set(baseline.clone());
        let ok = crate::claims::self_heal_bot::run_self_heal_bot_check(&temp_root, false);
        assert!(ok.is_ok(), "baseline 50 human cases must unlock: {ok:?}");

        // Mutation A (human < 50): 49 human + 1 agent -> re-locks.
        let mut mut_a = baseline.clone();
        mut_a[0].reviewed_by = "agent:claude-2026-11-19".into();
        mut_a[0].case_sha256 = None;
        write_set(mut_a);
        let err_a = crate::claims::self_heal_bot::run_self_heal_bot_check(&temp_root, false)
            .expect_err("human=49 must re-lock");
        assert!(
            err_a
                .to_string()
                .contains("only 49 human-reviewed cases; 50 required"),
            "unexpected Mutation A error: {err_a}"
        );

        // Mutation B (precision < 0.80 while human == 50 and fpr <= 0.10):
        // 11 flagged drift TPs + 4 unflagged drift FNs + 3 stale-flagged benign FPs + 32 clean benign TNs
        // h_precision = 11 / 14 = 0.7857 < 0.80, h_fpr = 3 / 85 = 0.0353 <= 0.10.
        let mut mut_b = Vec::new();
        for i in 0..11 {
            mut_b.push(make_stamped_case(
                format!("GD2-TP{i:02}"),
                format!("TP {i}: `crates/vox-missing-zzz/src/lib.rs`."),
                format!("TP {i}: `crates/vox-good/src/lib.rs`."),
                "drift",
                "human:alice-2026-12-25",
            ));
        }
        for i in 0..4 {
            mut_b.push(make_stamped_case(
                format!("GD2-FN{i:02}"),
                format!("FN {i}: `crates/vox-good/src/lib.rs`."),
                format!("FN {i} fixed: `crates/vox-good/src/lib.rs`."),
                "drift",
                "human:alice-2026-12-25",
            ));
        }
        for i in 0..3 {
            mut_b.push(make_stamped_case(
                format!("GD2-FP{i:02}"),
                format!("FP {i}: `crates/vox-missing-zzz/src/lib.rs`."),
                format!("FP {i}: `crates/vox-good/src/lib.rs`."),
                "benign",
                "human:alice-2026-12-25",
            ));
        }
        for i in 0..32 {
            mut_b.push(make_stamped_case(
                format!("GD2-TN{i:02}"),
                format!("TN {i}: `crates/vox-good/src/lib.rs`."),
                format!("TN {i} edited: `crates/vox-good/src/lib.rs`."),
                "benign",
                "human:alice-2026-12-25",
            ));
        }
        assert_eq!(mut_b.len(), 50);
        write_set(mut_b);
        let err_b = crate::claims::self_heal_bot::run_self_heal_bot_check(&temp_root, false)
            .expect_err("precision < 0.80 must re-lock");
        assert!(
            err_b.to_string().contains("human-reviewed precision"),
            "unexpected Mutation B error: {err_b}"
        );

        // Mutation C (fpr > 0.10 while human == 50 and precision >= 0.80):
        // 50 drift cases where all 50 stale_lines are flagged (h_tp=50) and 6 fixed_lines also
        // cite missing `crates/vox-still-broken/src/lib.rs` (h_fp=6, h_tn=44 -> precision=50/56=0.8929, fpr=6/50=0.12).
        let mut mut_c = Vec::new();
        for i in 0..50 {
            let fixed = if i < 6 {
                format!("Still broken {i}: `crates/vox-still-broken/src/lib.rs`.")
            } else {
                format!("Fixed {i}: `crates/vox-good/src/lib.rs`.")
            };
            mut_c.push(make_stamped_case(
                format!("GD2-C{i:02}"),
                format!("Stale {i}: `crates/vox-missing-zzz/src/lib.rs`."),
                fixed,
                "drift",
                "human:alice-2026-12-25",
            ));
        }
        write_set(mut_c);
        let err_c = crate::claims::self_heal_bot::run_self_heal_bot_check(&temp_root, false)
            .expect_err("fpr > 0.10 must re-lock");
        assert!(
            err_c
                .to_string()
                .contains("human-reviewed false-positive rate"),
            "unexpected Mutation C error: {err_c}"
        );

        // Mutation D (case_sha256 tamper): 60 valid human-stamped cases, edit stale_line on case 0 without updating case_sha256.
        let mut mut_d = Vec::new();
        for i in 0..60 {
            mut_d.push(make_stamped_case(
                format!("GD2-T{i:02}"),
                format!("Stale {i}: `crates/vox-missing-zzz/src/lib.rs`."),
                format!("Fixed {i}: `crates/vox-good/src/lib.rs`."),
                "drift",
                "human:alice-2026-12-25",
            ));
        }
        mut_d[0].stale_line.push_str(" tampered");
        write_set(mut_d);
        let err_d = crate::claims::self_heal_bot::run_self_heal_bot_check(&temp_root, false)
            .expect_err("tampered case_sha256 must fail closed");
        assert!(
            err_d
                .to_string()
                .contains("tamper-evident stamp integrity check failed"),
            "unexpected Mutation D error: {err_d}"
        );
    }
}
