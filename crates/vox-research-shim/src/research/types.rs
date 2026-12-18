//! Shared types for the research pipeline. Phase 0a stub — types are real;
//! values populated by stub modules are typically empty/default.

use serde::{Deserialize, Serialize};

// Re-export verifier types used directly from `super::super::types` in stages.rs.
pub use super::verifier::{ClaimVerdict, EvidenceSpan, SpanType, Verdict};

/// Scope of a research query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchScope {
    /// Web sources only.
    Web,
    /// Local Codex only.
    Local,
    /// Web + local.
    Both,
}

/// Domain engine mode for specialized research decomposition and synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResearchDomainMode {
    #[default]
    General,
    Shopping,
    CodeGen,
    Scholarly,
}

impl ResearchDomainMode {
    /// Canonical snake_case wire label.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Shopping => "shopping",
            Self::CodeGen => "code_gen",
            Self::Scholarly => "scholarly",
        }
    }
}

impl std::str::FromStr for ResearchDomainMode {
    type Err = String;

    /// Parse the `general` / `shopping` / `codegen` / `scholarly` wire and CLI label (case-insensitive).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "general" => Ok(Self::General),
            "shopping" => Ok(Self::Shopping),
            "codegen" | "code_gen" => Ok(Self::CodeGen),
            "scholarly" => Ok(Self::Scholarly),
            _ => Err(format!(
                "Unknown domain mode: {s}. Expected general|shopping|codegen|scholarly"
            )),
        }
    }
}

fn default_waves() -> usize {
    1
}

/// A single research query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchQuery {
    pub query: String,
    pub scope: ResearchScope,
    pub max_sources: usize,
    // vox-deprecated-since="0.6.0" retire-by="0.8.0" reason="kb-leak-closure: research answers no longer write docs/src" canonical="kb_findings inbox"
    pub persist_to_docs: bool,
    pub verify_claims: bool,
    /// Optional site-scoped crawl restriction (domain only, no scheme).
    /// When set, `web_gather` will also call `ProviderRegistry::map_site`.
    pub site_scope: Option<String>,
    #[serde(default)]
    pub domain_mode: ResearchDomainMode,
    #[serde(default = "default_waves")]
    pub waves: usize,
    #[serde(default)]
    pub lane: vox_search::policy::ResearchLane,
}

impl Default for ResearchQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            scope: ResearchScope::Web,
            max_sources: 10,
            persist_to_docs: false,
            verify_claims: true,
            site_scope: None,
            domain_mode: ResearchDomainMode::General,
            waves: 1,
            lane: vox_search::policy::ResearchLane::Fast,
        }
    }
}

/// A decomposed research plan: original query + N subqueries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchPlan {
    pub original_query: String,
    pub subqueries: Vec<String>,
    pub scope: ResearchScope,
    pub max_sources_per_subquery: usize,
    /// `true` when the planner fell back to a single-subquery passthrough after LLM failure.
    pub planner_degraded: bool,
}

/// One retrieved source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchHit {
    pub url: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    /// HTTP status returned when crawling this source (0 = not crawled).
    pub http_status: i32,
    /// Trust score from the provider (>=1.0 = high-trust domain).
    pub trust_score: f64,
    /// Full page content after extraction (empty = not extracted).
    pub raw_content: String,
}

/// Retrieval-stage diagnostics surfaced to the gate and to telemetry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetrievalDiagnostics {
    pub coverage_pct: f64,
    pub subquery_coverage_pct: f64,
    pub avg_provider_score: f64,
    pub fusion_weights: (f64, f64, f64),
    pub dropped_source_count: usize,
    pub hit_rate: f64,
    /// Distinct registrable domains among retrieved source URLs.
    #[serde(default)]
    pub distinct_domain_count: usize,
    /// True when `distinct_domain_count` is below `ResearchConfig::min_distinct_domains`.
    #[serde(default)]
    pub citation_diversity_below_threshold: bool,
    /// Per-provider web-search outcomes across every subquery of the run —
    /// the deep chat trace's provider table (same shape as quick mode's).
    #[serde(default)]
    pub providers: Vec<ProviderCallSummary>,
    /// Session Tavily credits after the run's last web search; `None` when
    /// Tavily is not configured.
    #[serde(default)]
    pub tavily_credits: Option<TavilyCredits>,
}

/// One (provider, outcome) row aggregated over a run's web-search calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderCallSummary {
    pub provider: String,
    /// Representative status; for `Ok` the hits are summed over `calls`.
    pub status: vox_search::web_dispatcher::ProviderStatus,
    /// Slowest call in this row.
    pub elapsed_ms: u64,
    pub calls: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TavilyCredits {
    pub used: usize,
    pub remaining: usize,
}

/// A research run that failed after retrieval started, carrying the run's
/// per-provider log (and the sources it had kept) so a trace can show which
/// provider failed. Recover it with
/// `anyhow::Error::downcast_ref::<ResearchRunFailure>()`.
///
/// Transparent for printing: `Display` and `source()` are the wrapped error's,
/// so `{}`, `{:#}`, `chain()` and `root_cause()` read exactly as before.
/// NOT transparent for type inspection: `err.downcast_ref::<InnerType>()` on
/// the outer error now returns `None` (downcast `.error` instead), and the
/// captured backtrace is the wrapper's, not the inner error's.
#[derive(Debug)]
pub struct ResearchRunFailure {
    pub error: anyhow::Error,
    pub providers: Vec<ProviderCallSummary>,
    pub tavily_credits: Option<TavilyCredits>,
    /// Hits kept after dedupe/filtering when the run failed (empty on the
    /// zero-hits halt).
    pub sources: Vec<ResearchHit>,
}

impl std::fmt::Display for ResearchRunFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&*self.error, f)
    }
}

impl std::error::Error for ResearchRunFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.error.source()
    }
}

impl Default for RetrievalDiagnostics {
    fn default() -> Self {
        Self {
            coverage_pct: 0.0,
            subquery_coverage_pct: 0.0,
            avg_provider_score: 0.0,
            fusion_weights: (0.0, 0.0, 0.0),
            dropped_source_count: 0,
            hit_rate: 0.0,
            distinct_domain_count: 0,
            citation_diversity_below_threshold: false,
            providers: Vec::new(),
            tavily_credits: None,
        }
    }
}

/// One citation in the final answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Citation {
    pub source_id: i64,
    pub url: String,
    pub title: String,
    pub snippet: String,
    pub confidence: f64,
}

/// Claim-to-evidence support relation used by citation auditing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimSupport {
    pub claim_id: u64,
    pub citation_source_id: i64,
    pub quote: String,
    pub support_type: SpanType,
}

/// Post-synthesis check that citations are backed by verifier evidence spans.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CitationAuditResult {
    pub checked_citations: usize,
    pub supported_citations: usize,
    pub unsupported_citation_indices: Vec<usize>,
    pub precision: f64,
    pub supports: Vec<ClaimSupport>,
}

/// Routing tier the gate selects per query.
///
/// **Stability guarantee:** the `Debug` representation of each variant is
/// used as a telemetry value (`format!("{:?}", routing_tier)`). Changing
/// a variant name is a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutingTier {
    Direct,
    Light,
    DeepResearch,
}

/// Aggregated competence signal derived from the run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetenceSignal {
    pub confidence: f32,
    pub quality: f32,
    pub verified_claim_count: usize,
    pub had_verification: bool,
}

impl CompetenceSignal {
    /// Build a competence signal from the gate's confidence score, the
    /// judge's quality score, and the verifier's per-claim verdicts.
    #[must_use]
    pub fn from_verdicts(
        confidence: f32,
        quality: i32,
        verdicts: &[ClaimVerdict],
        had_verification: bool,
    ) -> Self {
        Self {
            confidence,
            // Safe: judge_quality returns 0..=100 i32; lossless to f32.
            quality: quality as f32,
            verified_claim_count: verdicts.len(),
            had_verification,
        }
    }
}

/// Result of the CoVE-style self-verification step.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfVerificationResult {
    pub checked: bool,
    pub questions_generated: usize,
    pub inconsistency_count: usize,
    pub critical_inconsistency: bool,
}

/// Per-wave quality and cost metrics, computed from data the pipeline already holds.
///
/// Source and claim figures are cumulative as of the end of the wave; `novelty_gain_delta`,
/// `queries_executed`, tokens and `wall_clock_ms` are for the wave itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WaveMetrics {
    /// 1-based wave number (wave 1 is the initial retrieval).
    pub wave_index: usize,
    pub queries_executed: usize,
    /// Distinct source URLs retrieved so far.
    pub unique_sources: usize,
    /// Share of retrieved sources with `trust_score >= 1.0` (high-trust domains).
    pub primary_source_ratio: f64,
    /// Share of verified claims whose verdict is `Supported`.
    pub verified_citation_rate: f64,
    /// Share of verified claims with at least one supporting evidence span.
    pub claim_evidence_coverage: f64,
    /// Fraction of `unique_sources` first seen in this wave (1.0 for wave 1).
    pub novelty_gain_delta: f64,
    /// Contradictions no longer `Unresolved` so far.
    pub contradictions_resolved: usize,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub wall_clock_ms: u64,
    /// The wave engine's stability score `S` (0.0..=1.0).
    pub convergence_score: f64,
}

/// Cross-stage telemetry bundle attached to every result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchMetadata {
    pub session_id: i64,
    pub duration_ms: u64,
    pub provider: String,
    pub routing_tier: RoutingTier,
    pub confidence: f64,
    pub subquery_count: usize,
    pub source_count: usize,
    pub claim_verdicts: Vec<ClaimVerdict>,
    pub retrieval_diagnostics: RetrievalDiagnostics,
    /// Quality score from LLM-as-judge (0-100; i32 to match `judge_quality` return type).
    pub quality_score: i32,
    /// `true` when the planner fell back to a single-subquery passthrough after LLM failure.
    pub planner_degraded: bool,
    pub competence: Option<CompetenceSignal>,
    pub self_verification: Option<SelfVerificationResult>,
    pub citation_audit: Option<CitationAuditResult>,
    /// Independent-source corroboration count per claim: `(claim_id, count)`,
    /// where `count` is the number of distinct domains among that claim's
    /// supporting citations (see `vox_search::corroboration`). A
    /// domain-agnostic trust fallback for hits lacking DOI/academic venue
    /// data. Empty when no claims were verified.
    #[serde(default)]
    pub corroboration_counts: Vec<(u64, usize)>,
    #[serde(default = "default_waves")]
    pub wave_count: usize,
    #[serde(default)]
    pub wave_stability: Option<f64>,
    /// One entry per executed wave, in order.
    #[serde(default)]
    pub wave_metrics: Vec<WaveMetrics>,
    #[serde(default)]
    pub low_grounding_evidence: bool,
    #[serde(default)]
    pub subqueries: Vec<String>,
    /// Model that produced `answer` (the pin when `VOX_MODEL_FORCE` is set).
    #[serde(default)]
    pub synthesis_model: String,
    /// Set when the judge could not score the answer; `quality_score` is then 0, never a synthetic default.
    #[serde(default)]
    pub judge_error: Option<String>,
    #[serde(default)]
    pub served_from_cache: bool,
    /// Task 15d: total claims extracted (`draft_claims.len()` in
    /// `orchestrator/pipeline.rs`) before the per-run verification cap
    /// (`verifier::MAX_CLAIMS_VERIFIED_PER_RUN`) was applied. Review round 1
    /// correction: this is **not** always equal to `claim_verdicts.len()` —
    /// when `query.verify_claims` is false, or when there is no retrieval
    /// evidence at all (`verify_claims_with_config` returns an empty `Vec` for
    /// an empty `evidence_hits`), claims were extracted but never verified, so
    /// `claim_verdicts` stays empty while this count does not.
    #[serde(default)]
    pub claims_extracted_count: usize,
    /// Task 15d: how many of `claims_extracted_count` actually went through a
    /// real verification this run — at most `verifier::MAX_CLAIMS_VERIFIED_PER_RUN`
    /// fresh LLM calls, **plus every cache hit** (`cached_verdicts.len()` in
    /// `orchestrator/pipeline.rs` — a cache hit is a real verification from a
    /// prior run, not a fresh one, but it is not capped and it is not
    /// "unverified"). Review round 1 correction: this can therefore exceed
    /// `verifier::MAX_CLAIMS_VERIFIED_PER_RUN` when most claims are cache
    /// hits — it is not itself capped at that constant, only the *fresh* LLM
    /// calls within it are. The remainder of `claims_extracted_count` were
    /// capped out and marked `Unverified`. Surfaced in the chat "claims" trace
    /// stage as "K verified of M extracted".
    #[serde(default)]
    pub claims_verified_count: usize,
    /// LLM tokens, cost, latency, and call counts for this run; empty when served from cache.
    #[serde(default)]
    pub usage: super::metering::RunUsage,
}

/// Final research result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchResult {
    pub answer: String,
    pub sources: Vec<ResearchHit>,
    pub citations: Vec<Citation>,
    pub research_metadata: ResearchMetadata,
}

/// Typed status enum for a research-pipeline session.
///
/// The 8 progress stages (`Queued`..`Completed`) are listed in order in
/// [`ResearchStage::ORDERED`]. Terminal/error variants (`Failed`, `Orphaned`)
/// are excluded from `ORDERED` because they are not part of the forward
/// progress path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchStage {
    Queued,
    Planning,
    Retrieving,
    VerifyingClaims,
    Synthesizing,
    AuditingCitations,
    PersistingArtifact,
    Completed,
    Failed,
    Orphaned,
}

impl ResearchStage {
    /// Returns the snake_case wire string for this stage (matches the DB
    /// `status` column and the serde representation).
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Planning => "planning",
            Self::Retrieving => "retrieving",
            Self::VerifyingClaims => "verifying_claims",
            Self::Synthesizing => "synthesizing",
            Self::AuditingCitations => "auditing_citations",
            Self::PersistingArtifact => "persisting_artifact",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Orphaned => "orphaned",
        }
    }

    /// The 8 non-terminal progress stages in forward order (queued → completed).
    pub const ORDERED: [ResearchStage; 8] = [
        Self::Queued,
        Self::Planning,
        Self::Retrieving,
        Self::VerifyingClaims,
        Self::Synthesizing,
        Self::AuditingCitations,
        Self::PersistingArtifact,
        Self::Completed,
    ];
}

/// Durable artifact persisted for CLI/MCP result retrieval and report export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchRunArtifact {
    pub schema_version: u32,
    pub query: ResearchQuery,
    pub plan: ResearchPlan,
    pub result: ResearchResult,
    pub report_markdown: String,
}

#[cfg(test)]
mod tests {
    use super::{ResearchDomainMode, ResearchStage};

    #[test]
    fn domain_mode_parses_wire_labels() {
        assert_eq!("shopping".parse(), Ok(ResearchDomainMode::Shopping));
        assert_eq!("Code_Gen".parse(), Ok(ResearchDomainMode::CodeGen));
        assert_eq!("general".parse(), Ok(ResearchDomainMode::General));
        assert_eq!("scholarly".parse(), Ok(ResearchDomainMode::Scholarly));
        assert_eq!("SCHOLARLY".parse(), Ok(ResearchDomainMode::Scholarly));
        assert!("legal".parse::<ResearchDomainMode>().is_err());
    }

    #[test]
    fn scholarly_domain_mode_serde_round_trip() {
        let mode = ResearchDomainMode::Scholarly;
        assert_eq!(mode.as_str(), "scholarly");
        let json = serde_json::to_string(&mode).expect("serialize scholarly");
        assert_eq!(json, "\"scholarly\"");
        let back: ResearchDomainMode = serde_json::from_str(&json).expect("deserialize scholarly");
        assert_eq!(back, ResearchDomainMode::Scholarly);
    }

    #[test]
    fn research_stage_as_str_round_trips() {
        // Every variant's as_str() must survive JSON round-trip via serde.
        let all = [
            ResearchStage::Queued,
            ResearchStage::Planning,
            ResearchStage::Retrieving,
            ResearchStage::VerifyingClaims,
            ResearchStage::Synthesizing,
            ResearchStage::AuditingCitations,
            ResearchStage::PersistingArtifact,
            ResearchStage::Completed,
            ResearchStage::Failed,
            ResearchStage::Orphaned,
        ];
        for stage in all {
            let serialized = serde_json::to_string(&stage).expect("serializes");
            // serde produces a JSON string (with quotes); strip them for comparison.
            let wire = serialized.trim_matches('"');
            assert_eq!(wire, stage.as_str(), "as_str mismatch for {stage:?}");
        }
    }

    #[test]
    fn research_stage_ordered_first_and_last() {
        assert_eq!(ResearchStage::ORDERED[0], ResearchStage::Queued);
        assert_eq!(
            ResearchStage::ORDERED[ResearchStage::ORDERED.len() - 1],
            ResearchStage::Completed
        );
        assert_eq!(ResearchStage::ORDERED.len(), 8);
    }
}
