//! Draft-PR patch scope/gate validation and acceptance-rate metrics ledger (`BOT-01..04`).

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::claims::llm_verifier::is_valid_line_range_citation;
use crate::pipeline::fence_issues;
use crate::pipeline::mermaid::validate_and_repair_markdown_mermaid;
use crate::pipeline::types::DiagramIssue;

/// Maximum concurrent open draft PRs permitted across the repository (`BOT-04`).
pub const MAX_CONCURRENT_BOT_DRAFT_PRS: usize = 3;

/// Minimum rolling acceptance precision before the self-healing bot auto-pauses (`BOT-04`).
pub const MIN_BOT_ACCEPTANCE_PRECISION: f64 = 0.80;

/// Candidate documentation patch proposed for a `drifting` or `broken` page (`BOT-01..03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateDocPatch {
    pub subsystem: String,
    pub target_doc_path: String,
    pub updated_markdown: String,
    pub evidence_citations: Vec<String>,
    pub summary: String,
}

/// Reason a candidate bot patch was rejected before opening a draft PR (`BOT-02`, `BOT-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BotPatchRejection {
    OutOfScopePath(String),
    GeneratedDocForbidden(String),
    ArchiveDocForbidden(String),
    MissingEvidenceCitations,
    InvalidEvidenceCitation(String),
    MissingFrontmatter,
    UnbalancedCodeFence,
    MermaidValidationFailed(String),
    /// A `vox-diagram` fence fails `vox_diagram::check` (warnings do not block).
    DiagramValidationFailed(String),
}

/// Validates strict path scope (`BOT-02`): only `docs/src/**` (excluding `*.generated.md`,
/// `*.generated.mdx`, `.well-known/`, `SUMMARY.md`, and `docs/src/archive/**`). Never permits
/// `..` traversal, absolute/root prefixes, backslashes, NUL bytes, `.rs`, `.vox`, `Cargo.toml`,
/// or `contracts/**`.
pub fn validate_bot_target_path(rel_path: &str) -> Result<(), BotPatchRejection> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') {
        return Err(BotPatchRejection::OutOfScopePath(trimmed.to_string()));
    }
    let path = Path::new(trimmed);
    if path.is_absolute() {
        return Err(BotPatchRejection::OutOfScopePath(trimmed.to_string()));
    }
    let mut parts = Vec::new();
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(seg) => {
                let s = seg
                    .to_str()
                    .ok_or_else(|| BotPatchRejection::OutOfScopePath(trimmed.to_string()))?;
                parts.push(s);
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => {
                return Err(BotPatchRejection::OutOfScopePath(trimmed.to_string()));
            }
        }
    }
    let norm = parts.join("/");
    if !norm.starts_with("docs/src/") || !(norm.ends_with(".md") || norm.ends_with(".mdx")) {
        return Err(BotPatchRejection::OutOfScopePath(norm));
    }
    if norm.ends_with(".generated.md") || norm.ends_with(".generated.mdx") {
        return Err(BotPatchRejection::GeneratedDocForbidden(norm));
    }
    if norm.starts_with("docs/src/archive/") || norm.contains("/archive/") {
        return Err(BotPatchRejection::ArchiveDocForbidden(norm));
    }
    if norm.starts_with("docs/src/.well-known/") || norm.contains("/.well-known/") {
        return Err(BotPatchRejection::OutOfScopePath(norm));
    }
    if parts
        .last()
        .is_some_and(|name| name.eq_ignore_ascii_case("SUMMARY.md"))
    {
        return Err(BotPatchRejection::OutOfScopePath(norm));
    }
    Ok(())
}

/// Validates the branch-safe subsystem slug (`[a-z0-9][a-z0-9-]{0,47}`) used for
/// `bot/doc-self-heal-<subsystem>` branches (`BOT-01`, `BOT-04`).
pub fn validate_bot_subsystem_slug(subsystem: &str) -> Result<(), BotPatchRejection> {
    let subsystem_ok = !subsystem.is_empty()
        && subsystem.len() <= 48
        && subsystem.as_bytes()[0].is_ascii_alphanumeric()
        && subsystem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !subsystem_ok {
        return Err(BotPatchRejection::OutOfScopePath(format!(
            "invalid subsystem slug `{subsystem}`"
        )));
    }
    Ok(())
}

/// Validates `BOT-02` path scope, branch-safe subsystem slug, and `BOT-03` pre-PR verification
/// gates (frontmatter, balanced code fences, Mermaid structural validation, and
/// `[path:Lstart-Lend]` evidence citations).
pub fn validate_bot_patch_scope_and_gates(
    patch: &CandidateDocPatch,
) -> Result<(), BotPatchRejection> {
    validate_bot_target_path(&patch.target_doc_path)?;
    validate_bot_subsystem_slug(&patch.subsystem)?;

    if patch.evidence_citations.is_empty() {
        return Err(BotPatchRejection::MissingEvidenceCitations);
    }
    for c in &patch.evidence_citations {
        if !is_valid_line_range_citation(c) {
            return Err(BotPatchRejection::InvalidEvidenceCitation(c.clone()));
        }
    }

    let md = &patch.updated_markdown;
    let has_frontmatter = (md.starts_with("---\n") && md[4..].contains("\n---"))
        || (md.starts_with("---\r\n") && md[5..].contains("\r\n---"));
    if !has_frontmatter {
        return Err(BotPatchRejection::MissingFrontmatter);
    }

    let fence_count = md
        .lines()
        .filter(|line| line.trim_start().starts_with("```"))
        .count();
    if fence_count % 2 != 0 {
        return Err(BotPatchRejection::UnbalancedCodeFence);
    }

    let (_, mermaid_diags, _) = validate_and_repair_markdown_mermaid(md);
    if let Some(first) = mermaid_diags.first() {
        return Err(BotPatchRejection::MermaidValidationFailed(format!(
            "{} at line {}: {}",
            first.code, first.line, first.message
        )));
    }

    if let Some(issue) = fence_issues(md)
        .into_iter()
        .find(|i| !matches!(i, DiagramIssue::Check { error: false, .. }))
    {
        return Err(BotPatchRejection::DiagramValidationFailed(format!(
            "{issue:?}"
        )));
    }

    Ok(())
}

/// Draft PR specification produced by `vox ci doc-self-heal --open-draft-pr` (`BOT-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotDraftPrSpec {
    pub branch_name: String,
    pub target_base: String,
    pub is_draft: bool,
    pub auto_merge: bool,
    pub updated_in_place: bool,
    pub title: String,
    pub body: String,
    pub modified_paths: Vec<String>,
}

/// Metrics ledger tracking open draft PRs, in-place updates, and acceptance/rejection rate (`BOT-04`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotMetricsLedger {
    pub schema_version: u32,
    pub open_draft_branches: BTreeMap<String, String>,
    pub accepted_prs: usize,
    pub rejected_prs: usize,
    pub discarded_candidates: usize,
}

impl Default for BotMetricsLedger {
    fn default() -> Self {
        Self {
            schema_version: 1,
            open_draft_branches: BTreeMap::new(),
            accepted_prs: 0,
            rejected_prs: 0,
            discarded_candidates: 0,
        }
    }
}

impl BotMetricsLedger {
    /// Current rolling precision (`accepted / (accepted + rejected)`), defaulting to `1.0` until
    /// at least 5 PRs have been reviewed (`BOT-04`).
    pub fn acceptance_precision(&self) -> f64 {
        let total = self.accepted_prs + self.rejected_prs;
        if total == 0 {
            1.0
        } else {
            self.accepted_prs as f64 / total as f64
        }
    }

    /// Returns true if the bot should auto-pause due to low precision (`BOT-04`).
    ///
    /// **Cold-start contract:** intentionally returns `false` while
    /// `accepted_prs + rejected_prs < 5`, so an honest `0/0` reset does not block initial
    /// Draft-PR staging before at least 5 human PR outcomes have been recorded.
    pub fn is_auto_paused(&self) -> bool {
        let total = self.accepted_prs + self.rejected_prs;
        total >= 5 && self.acceptance_precision() < MIN_BOT_ACCEPTANCE_PRECISION
    }

    /// Attempts to stage or update a human-reviewed draft PR (`BOT-01..04`).
    ///
    /// - Rejects if auto-paused (`BOT-04`).
    /// - Validates scope and pre-PR gates (`BOT-02`, `BOT-03`), incrementing `discarded_candidates` on failure.
    /// - Updates in place if a draft PR for the subsystem is already open (`BOT-04`).
    /// - Enforces `<= 3` concurrent open draft PRs (`BOT-04`).
    pub fn plan_or_update_draft_pr(
        &mut self,
        patch: &CandidateDocPatch,
    ) -> Result<Option<BotDraftPrSpec>, BotPatchRejection> {
        let branch_name = format!("bot/doc-self-heal-{}", patch.subsystem);
        if !self.is_auto_paused()
            && self
                .open_draft_branches
                .get(&branch_name)
                .is_some_and(|open_for| open_for != &patch.target_doc_path)
            && validate_bot_patch_scope_and_gates(patch).is_ok()
        {
            return Ok(None);
        }
        self.plan_or_update_batch_draft_pr(&patch.subsystem, std::slice::from_ref(patch))
    }

    /// Stages or updates one draft PR on `bot/doc-self-heal-<subsystem>` holding every valid page
    /// patch in `patches` (one patch per page). Same pause, gate and concurrency rules as
    /// [`Self::plan_or_update_draft_pr`]; invalid pages are dropped and counted as discarded, and
    /// the first rejection is returned when no page is left.
    pub fn plan_or_update_batch_draft_pr(
        &mut self,
        subsystem: &str,
        patches: &[CandidateDocPatch],
    ) -> Result<Option<BotDraftPrSpec>, BotPatchRejection> {
        if self.is_auto_paused() {
            return Ok(None);
        }
        if let Err(rej) = validate_bot_subsystem_slug(subsystem) {
            self.discarded_candidates += patches.len();
            return Err(rej);
        }

        let mut valid = Vec::new();
        let mut first_rejection = None;
        for patch in patches {
            match validate_bot_patch_scope_and_gates(patch) {
                Ok(()) => valid.push(patch),
                Err(rej) => {
                    self.discarded_candidates += 1;
                    first_rejection.get_or_insert(rej);
                }
            }
        }
        let Some(first) = valid.first() else {
            return first_rejection.map_or(Ok(None), Err);
        };

        let branch_name = format!("bot/doc-self-heal-{subsystem}");
        let already_open = self.open_draft_branches.contains_key(&branch_name);
        if !already_open && self.open_draft_branches.len() >= MAX_CONCURRENT_BOT_DRAFT_PRS {
            return Ok(None);
        }
        self.open_draft_branches
            .insert(branch_name.clone(), first.target_doc_path.clone());

        let pages = valid
            .iter()
            .map(|p| {
                let citations = p
                    .evidence_citations
                    .iter()
                    .map(|c| format!("- `{c}`"))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "### `{}`\n{}\n\n**Ground-Truth Evidence Citations**\n{citations}",
                    p.target_doc_path, p.summary
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let what = match valid.len() {
            1 => first.target_doc_path.clone(),
            n => format!("{n} pages"),
        };

        Ok(Some(BotDraftPrSpec {
            branch_name,
            target_base: "main".to_string(),
            is_draft: true,
            auto_merge: false,
            updated_in_place: already_open,
            title: format!("docs({subsystem}): self-heal drift in {what}"),
            body: format!(
                "## Automated Documentation Self-Heal (Draft PR)\n\n\
                 **Subsystem:** `{subsystem}`\n\n{pages}\n\n\
                 > Human review required (`BOT-01`). Auto-merge is disabled."
            ),
            modified_paths: valid.iter().map(|p| p.target_doc_path.clone()).collect(),
        }))
    }

    /// Load `bot-metrics.v1.json` strictly: returns `Self::default()` only when the file does
    /// not exist (`ErrorKind::NotFound`), and fails closed on read or JSON parse errors.
    pub fn load_strict(path: &Path) -> Result<Self> {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str::<Self>(&raw).map_err(|e| {
                anyhow::anyhow!("corrupt bot-metrics ledger at {}: {e}", path.display())
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(anyhow::anyhow!(
                "failed to read bot-metrics ledger at {}: {e}",
                path.display()
            )),
        }
    }

    pub fn load_or_default(path: &Path) -> Self {
        Self::load_strict(path).unwrap_or_default()
    }

    pub fn save_to_file(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}
