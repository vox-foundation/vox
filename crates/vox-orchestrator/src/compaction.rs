//! Context compaction engine for Vox agents.
//!
//! Prevents context window overflow by summarizing old conversation turns.
//! Adopts OpenClaw's compaction strategies:
//! - **Context window guard** — hard-stops if available tokens < minimum
//! - **Turn-based trimming** — trims whole turns, never mid-message
//! - **Head/tail preservation** — keeps first N + last M tokens of the context
//! - **Pre-compaction hook** — fires before summarization so memory can flush
//! - **Three strategies**: `Aggressive`, `Balanced`, `Conservative`

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// CompactionStrategy
// ---------------------------------------------------------------------------

fn default_complexity_token_weight() -> usize {
    32
}

/// Strategy that controls how aggressively stale context is trimmed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionStrategy {
    /// Trim as much as possible: keep only the tail + head guard.
    Aggressive,
    /// Default: trim turns beyond the threshold, preserving recent turns.
    #[default]
    Balanced,
    /// Only trim when absolutely necessary (above 95% capacity).
    Conservative,
}

impl std::fmt::Display for CompactionStrategy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Aggressive => write!(f, "aggressive"),
            Self::Balanced => write!(f, "balanced"),
            Self::Conservative => write!(f, "conservative"),
        }
    }
}

// ---------------------------------------------------------------------------
// CompactionConfig
// ---------------------------------------------------------------------------

/// Configuration for the compaction engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionConfig {
    /// Maximum tokens the model's context can hold. Default: 128 000.
    pub max_context_tokens: usize,
    /// Tokens always reserved for the model's response. Default: 10 000.
    pub reserved_tokens: usize,
    /// Fraction of `max_context_tokens` at which compaction triggers. Default: 0.80.
    pub compaction_threshold: f64,
    /// Minimum tokens that MUST remain after compaction or we error. Default: 2 000.
    pub min_viable_tokens: usize,
    /// Strategy to use when trimming. Default: `Balanced`.
    pub strategy: CompactionStrategy,
    /// Number of head tokens to always preserve. Default: 2 000.
    pub head_preserve_tokens: usize,
    /// Number of tail tokens to always preserve. Default: 8 000.
    pub tail_preserve_tokens: usize,
    /// Extra token weight per complexity unit (1–10) on a turn for budgeting / compaction. Default: 32.
    #[serde(default = "default_complexity_token_weight")]
    pub complexity_token_weight: usize,
}

impl Default for CompactionConfig {
    fn default() -> Self {
        Self {
            max_context_tokens: 128_000,
            reserved_tokens: 10_000,
            compaction_threshold: 0.80,
            min_viable_tokens: 2_000,
            strategy: CompactionStrategy::Balanced,
            head_preserve_tokens: 2_000,
            tail_preserve_tokens: 8_000,
            complexity_token_weight: default_complexity_token_weight(),
        }
    }
}

impl CompactionConfig {
    /// Returns the token count at which compaction should trigger.
    pub fn trigger_at(&self) -> usize {
        (((self.max_context_tokens as f64) * self.compaction_threshold).floor() as usize)
            .saturating_sub(self.reserved_tokens)
    }

    /// Returns the usable token budget (max − reserved).
    pub fn usable_budget(&self) -> usize {
        self.max_context_tokens.saturating_sub(self.reserved_tokens)
    }

    /// Build a [`CompactionConfig`] calibrated for a model's context window size.
    #[must_use]
    pub fn for_model_window(
        max_context_tokens: usize,
        reserved_tokens: usize,
        compaction_threshold: f64,
        strategy: CompactionStrategy,
    ) -> Self {
        let max_ctx = max_context_tokens.max(1_024);
        let reserved = reserved_tokens.min(max_ctx / 2);
        let thresh = compaction_threshold.clamp(0.10, 0.98);
        let usable = max_ctx.saturating_sub(reserved);
        Self {
            max_context_tokens: max_ctx,
            reserved_tokens: reserved,
            compaction_threshold: thresh,
            min_viable_tokens: (usable / 10).clamp(64, 2_000),
            strategy,
            head_preserve_tokens: (max_ctx / 16).clamp(128, 4_000),
            tail_preserve_tokens: (usable / 2).clamp(256, 24_000),
            complexity_token_weight: default_complexity_token_weight(),
        }
    }
}

// ---------------------------------------------------------------------------
// Turn / CompactionInput
// ---------------------------------------------------------------------------

/// A single conversation turn (user message or assistant response).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// `"user"` or `"assistant"` (or `"system"`).
    pub role: String,
    /// Raw text content.
    pub content: String,
    /// Estimated token count. Fill with [`ContextCompactor::estimate_tokens`].
    pub token_estimate: usize,
}

impl Turn {
    /// Create a turn with an estimated token count.
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        let content = content.into();
        let token_estimate = ContextCompactor::estimate_tokens(&content);
        Self {
            role: role.into(),
            content,
            token_estimate,
        }
    }
}

// ---------------------------------------------------------------------------
// CompactionResult
// ---------------------------------------------------------------------------

/// Outcome of a compaction pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionResult {
    /// Turns that survived the compaction pass.
    pub retained_turns: Vec<Turn>,
    /// Turns that were dropped by this pass, in their original order.
    ///
    /// This is the lossless-archival contract: callers MUST persist
    /// `dropped_turns` somewhere retrievable (e.g. [`crate::session::Session`]'s
    /// `archived_turns`) before discarding them from the live/working set.
    /// `compact()` itself never discards data — it only classifies turns as
    /// retained vs. dropped and hands both back to the caller.
    pub dropped_turns: Vec<Turn>,
    /// Number of turns that were dropped (`dropped_turns.len()`, kept as a
    /// separate field for cheap access/back-compat with count-only readers).
    pub dropped_count: usize,
    /// Tokens before compaction.
    pub tokens_before: usize,
    /// Estimated tokens after compaction.
    pub tokens_after: usize,
    /// Whether compaction was actually performed.
    pub compacted: bool,
}

// ---------------------------------------------------------------------------
// CompactionError
// ---------------------------------------------------------------------------

/// Errors from the compaction engine.
#[derive(Debug, thiserror::Error)]
pub enum CompactionError {
    #[error(
        "Context window guard exceeded: {current} tokens in use, only {available} available (min viable: {min})"
    )]
    ContextWindowExceeded {
        current: usize,
        available: usize,
        min: usize,
    },
}

// ---------------------------------------------------------------------------
// ArchivedContextBlob / CompactionPassOutcome / ContextCompactor Helpers
// ---------------------------------------------------------------------------

/// Content-addressed blob emitted whenever a tool observation or conversation turn is
/// masked or dropped so callers can persist lossless backups.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedContextBlob {
    pub blake3_full: String,
    pub blake3_short: String,
    pub turn_id: Option<String>,
    pub role: String,
    pub content: String,
}

/// Full outcome of a unified [`ContextCompactor::compact_messages`] pass.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompactionPassOutcome {
    pub result: CompactionResult,
    pub observations_masked: usize,
    pub observation_tokens_saved: usize,
    pub prefix_stable: bool,
    pub archived_blobs: Vec<ArchivedContextBlob>,
    pub cache_signal: crate::cache_predictor::CacheSignal,
}

/// Compute full and 16-char short BLAKE3 hex digests for context archival.
#[must_use]
pub fn compute_context_blake3(content: &str) -> (String, String) {
    let full = vox_crypto::hex_encode(&vox_crypto::secure_hash(content.as_bytes()));
    let short = full[..16.min(full.len())].to_string();
    (full, short)
}

/// Returns `true` if `err` indicates an upstream model context-window overflow error.
#[must_use]
pub fn is_context_overflow_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("context_length_exceeded")
        || lower.contains("maximum context length")
        || lower.contains("context window")
        || lower.contains("too many tokens")
        || lower.contains("prompt is too long")
        || lower.contains("input token count exceeds")
        || lower.contains("exceeds the maximum number of tokens")
}

// ---------------------------------------------------------------------------
// ContextCompactor
// ---------------------------------------------------------------------------

/// Manages context window usage and trims conversation history when required.
pub struct ContextCompactor {
    config: CompactionConfig,
}

/// Backwards-compatible type alias for [`ContextCompactor`].
pub type CompactionEngine = ContextCompactor;

impl ContextCompactor {
    /// Create with explicit config.
    pub fn new(config: CompactionConfig) -> Self {
        Self { config }
    }

    /// Reference to the active config.
    pub fn config(&self) -> &CompactionConfig {
        &self.config
    }

    /// tiktoken-compatible BPE token estimator.
    pub fn estimate_tokens(text: &str) -> usize {
        crate::context::token_optimization::count_tokens(text)
    }

    /// Model-aware tiktoken-compatible BPE token estimator.
    pub fn estimate_tokens_for_model(text: &str, model_id: Option<&str>) -> usize {
        crate::context::token_optimization::count_tokens_for_model(text, model_id)
    }

    /// Returns `true` if current token usage warrants compaction.
    pub fn should_compact(&self, current_tokens: usize) -> bool {
        current_tokens >= self.config.trigger_at()
    }

    /// Returns `Err` if context is so full that the model cannot respond.
    pub fn guard(&self, current_tokens: usize) -> Result<(), CompactionError> {
        let available = self.config.usable_budget().saturating_sub(current_tokens);
        if available < self.config.min_viable_tokens {
            Err(CompactionError::ContextWindowExceeded {
                current: current_tokens,
                available,
                min: self.config.min_viable_tokens,
            })
        } else {
            Ok(())
        }
    }

    /// Count the total estimated tokens across a slice of turns.
    pub fn count_tokens(turns: &[Turn]) -> usize {
        turns.iter().map(|t| t.token_estimate).sum()
    }

    /// Perform a compaction pass over `history`.
    ///
    /// Returns a [`CompactionResult`] describing what was retained/dropped.
    /// Does NOT modify `history` in place — caller replaces accordingly.
    ///
    /// **Lossless contract:** every turn removed from `history` is returned in
    /// [`CompactionResult::dropped_turns`] in its original order — `compact()`
    /// never discards a turn's content, it only classifies it as retained or
    /// dropped. Callers that need durable archival (e.g. [`crate::session`])
    /// must persist `dropped_turns` before dropping their own working copy.
    pub fn compact(&self, history: &[Turn]) -> Result<CompactionResult, CompactionError> {
        let tokens_before = Self::count_tokens(history);

        if !self.should_compact(tokens_before) {
            return Ok(CompactionResult {
                retained_turns: history.to_vec(),
                dropped_turns: Vec::new(),
                dropped_count: 0,
                tokens_before,
                tokens_after: tokens_before,
                compacted: false,
            });
        }

        let keep_indices: std::collections::HashSet<usize> = match self.config.strategy {
            CompactionStrategy::Aggressive => self.trim_aggressive(history),
            CompactionStrategy::Balanced => self.trim_balanced(history),
            CompactionStrategy::Conservative => self.trim_conservative(history),
        };

        let mut retained_turns = Vec::with_capacity(keep_indices.len());
        let mut dropped_turns = Vec::with_capacity(history.len() - keep_indices.len());
        for (i, t) in history.iter().enumerate() {
            if keep_indices.contains(&i) {
                retained_turns.push(t.clone());
            } else {
                dropped_turns.push(t.clone());
            }
        }

        let tokens_after = Self::count_tokens(&retained_turns);
        let dropped_count = dropped_turns.len();

        // Guard: after compaction we must have enough headroom
        self.guard(tokens_after)?;

        Ok(CompactionResult {
            retained_turns,
            dropped_turns,
            dropped_count,
            tokens_before,
            tokens_after,
            compacted: true,
        })
    }

    // ── Private trim strategies ─────────────────────────────────────────
    // Each returns the set of *retained* indices into `history`; `compact()`
    // derives both `retained_turns` and `dropped_turns` from that single
    // source of truth so the two lists always partition `history` exactly.

    /// Keep only the system prompt (if any) + the last N tokens of tail.
    fn trim_aggressive(&self, history: &[Turn]) -> std::collections::HashSet<usize> {
        let target = self.config.tail_preserve_tokens;
        let mut keep = std::collections::HashSet::new();

        // Always keep system turns at the head
        for (i, t) in history.iter().enumerate() {
            if t.role == "system" {
                keep.insert(i);
            }
        }

        // Fill from the tail backwards until we hit target
        let mut accumulated = 0usize;
        for (i, t) in history.iter().enumerate().rev() {
            if t.role == "system" {
                continue;
            }
            if accumulated + t.token_estimate <= target {
                accumulated += t.token_estimate;
                keep.insert(i);
            } else {
                break;
            }
        }
        keep
    }

    /// Head/tail preservation: keep head_preserve_tokens at the front and
    /// tail_preserve_tokens at the back, dropping the middle. Always preserves system messages.
    fn trim_balanced(&self, history: &[Turn]) -> std::collections::HashSet<usize> {
        let head_budget = self.config.head_preserve_tokens;
        let tail_budget = self.config.tail_preserve_tokens;

        let mut head_tokens = 0usize;
        let mut keep_indices = std::collections::HashSet::new();

        // 1. Always keep system messages
        for (i, t) in history.iter().enumerate() {
            if t.role == "system" {
                keep_indices.insert(i);
            }
        }

        // 2. Keep head turns until budget
        for (i, t) in history.iter().enumerate() {
            if keep_indices.contains(&i) {
                continue;
            }
            if head_tokens + t.token_estimate <= head_budget {
                head_tokens += t.token_estimate;
                keep_indices.insert(i);
            } else {
                break;
            }
        }

        // 3. Keep tail turns until budget
        let mut tail_tokens = 0usize;
        for (i, t) in history.iter().enumerate().rev() {
            if keep_indices.contains(&i) {
                continue;
            }
            if tail_tokens + t.token_estimate <= tail_budget {
                tail_tokens += t.token_estimate;
                keep_indices.insert(i);
            } else {
                break;
            }
        }

        keep_indices
    }

    /// Only drop whole turns from the middle until we fall below the trigger.
    fn trim_conservative(&self, history: &[Turn]) -> std::collections::HashSet<usize> {
        let trigger = self.config.trigger_at();
        let mut keep: std::collections::HashSet<usize> = (0..history.len()).collect();
        let mut total = Self::count_tokens(history);

        // Find the midpoint; drop turns outward from the middle
        let preserve_head = 1; // keep at least first turn
        let preserve_tail = 2; // keep at least last 2 turns

        let mut lo = preserve_head;
        while total >= trigger && lo < history.len().saturating_sub(preserve_tail) {
            if history[lo].role == "system" {
                lo += 1;
                continue;
            }
            if keep.remove(&lo) {
                total = total.saturating_sub(history[lo].token_estimate);
            }
            lo += 1;
        }
        keep
    }
}

impl Default for ContextCompactor {
    fn default() -> Self {
        Self::new(CompactionConfig::default())
    }
}

// ---------------------------------------------------------------------------
// SessionWorkingMemory & Observation Masking (`SOTA-SPEED-02..04`)
// ---------------------------------------------------------------------------

/// Persistent session working memory that pins active code artifacts, active spoke state,
/// and unresolved compiler diagnostics across compaction passes so multi-turn coreferences
/// ("that actor we wrote earlier", "what we just built") survive 30+ turn sessions (`SOTA-SPEED-02`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWorkingMemory {
    /// Active spoke name (`vox_lang`, `rust_workspace`, `mcp_tool_chain`, etc.).
    pub active_spoke: Option<String>,
    /// Keyed working code/schema artifacts (`path` or `role_key` -> verified snippet).
    pub working_artifacts_by_key: std::collections::BTreeMap<String, String>,
    /// Unresolved compiler/oracle diagnostics from the latest failed check.
    pub unresolved_diagnostics: Vec<String>,
}

impl SessionWorkingMemory {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record or update a verified working artifact and active spoke.
    pub fn record_turn_artifact(
        &mut self,
        spoke: impl Into<String>,
        key: impl Into<String>,
        artifact: impl Into<String>,
    ) {
        self.active_spoke = Some(spoke.into());
        self.working_artifacts_by_key
            .insert(key.into(), artifact.into());
    }

    /// Record an unresolved compiler/oracle diagnostic.
    pub fn record_diagnostic(&mut self, diagnostic: impl Into<String>) {
        self.unresolved_diagnostics.push(diagnostic.into());
    }

    /// Clear unresolved diagnostics once a repair turn succeeds.
    pub fn clear_diagnostics(&mut self) {
        self.unresolved_diagnostics.clear();
    }

    /// Render a deterministic, compact `role = "system"` anchor turn that survives all
    /// compaction strategies (`Aggressive`, `Balanced`, `Conservative`).
    #[must_use]
    pub fn to_pinned_system_turn(&self) -> Option<Turn> {
        if self.active_spoke.is_none()
            && self.working_artifacts_by_key.is_empty()
            && self.unresolved_diagnostics.is_empty()
        {
            return None;
        }
        let mut lines = Vec::new();
        lines.push(format!(
            "[SESSION WORKING MEMORY | active_spoke={}]",
            self.active_spoke.as_deref().unwrap_or("none")
        ));
        for (k, v) in &self.working_artifacts_by_key {
            let compact: String = v.lines().take(6).collect::<Vec<_>>().join(" \\n ");
            lines.push(format!("artifact[{k}]: {compact}"));
        }
        if !self.unresolved_diagnostics.is_empty() {
            lines.push(format!(
                "unresolved_diagnostics: {}",
                self.unresolved_diagnostics.join(" | ")
            ));
        }
        Some(Turn::new("system", lines.join("\n")))
    }
}

impl ContextCompactor {
    /// SWE-agent-style observation masking (`SOTA-SPEED-03`) with lossless CAS blob emission:
    /// Collapses stale verbose tool observations older than `keep_recent_turns` into
    /// 1-line content-addressed `blake3` receipts while keeping prefix turns block-aligned
    /// for high KV/prompt-cache hit ratios (`CachePrediction::Hit`).
    ///
    /// Returns `(masked_turns, observations_masked, tokens_saved, cache_signal, archived_blobs)`.
    #[must_use]
    pub fn mask_stale_tool_observations_with_blobs(
        history: &[Turn],
        keep_recent_turns: usize,
    ) -> (
        Vec<Turn>,
        usize,
        usize,
        crate::cache_predictor::CacheSignal,
        Vec<ArchivedContextBlob>,
    ) {
        let cutoff = history.len().saturating_sub(keep_recent_turns);
        let turn_tokens = |t: &Turn| -> usize { t.token_estimate.max(t.content.len() / 4) };
        let tokens_before: usize = history.iter().map(turn_tokens).sum();

        let is_maskable = |t: &Turn| -> bool {
            let not_already = !t.content.starts_with("[Collapsed tool observation:")
                && !t.content.starts_with("[cleared to save context");
            not_already
                && ((t.role == "tool" && t.content.len() > 160)
                    || (t.content.starts_with("[TURN TOOL LEDGER:") && t.content.len() > 160)
                    || (t.role == "assistant"
                        && t.content.len() > 240
                        && (t.content.starts_with('{') || t.content.contains("\"success\":"))))
        };

        let mut masked = Vec::with_capacity(history.len());
        let mut archived_blobs = Vec::new();
        let mut observations_masked = 0usize;
        let mut prefix_tokens = 0u32;

        for (idx, turn) in history.iter().enumerate() {
            if idx < cutoff && is_maskable(turn) {
                let (blake3_full, blake3_short) = compute_context_blake3(&turn.content);
                let preview: String = turn
                    .content
                    .chars()
                    .take(48)
                    .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                    .collect();
                let summary = format!(
                    "[Collapsed tool observation: len={}B, blake3={blake3_short}, preview=\"{preview}...\"]",
                    turn.content.len()
                );
                archived_blobs.push(ArchivedContextBlob {
                    blake3_full,
                    blake3_short,
                    turn_id: None,
                    role: turn.role.clone(),
                    content: turn.content.clone(),
                });
                let new_turn = Turn::new(turn.role.clone(), summary);
                observations_masked += 1;
                prefix_tokens = prefix_tokens.saturating_add(turn_tokens(&new_turn) as u32);
                masked.push(new_turn);
            } else {
                if idx < cutoff {
                    prefix_tokens = prefix_tokens.saturating_add(turn_tokens(turn) as u32);
                }
                masked.push(turn.clone());
            }
        }

        let tokens_after: usize = masked.iter().map(turn_tokens).sum();
        let tokens_saved = tokens_before.saturating_sub(tokens_after);
        let cache_signal = crate::cache_predictor::CacheSignal {
            prefix_overlap_tokens: prefix_tokens,
            total_context_tokens: tokens_after as u32,
        };
        (
            masked,
            observations_masked,
            tokens_saved,
            cache_signal,
            archived_blobs,
        )
    }

    /// SWE-agent-style observation masking (`SOTA-SPEED-03`):
    /// Collapses verbose read-only tool observations older than `keep_recent_turns` into
    /// 1-line content-addressed `blake3` receipts while keeping prefix turns block-aligned
    /// for high KV/prompt-cache hit ratios (`CachePrediction::Hit`).
    ///
    /// Returns `(masked_turns, tokens_saved, cache_signal)`.
    #[must_use]
    pub fn mask_stale_tool_observations(
        history: &[Turn],
        keep_recent_turns: usize,
    ) -> (Vec<Turn>, usize, crate::cache_predictor::CacheSignal) {
        let (masked, _count, tokens_saved, cache_signal, _blobs) =
            Self::mask_stale_tool_observations_with_blobs(history, keep_recent_turns);
        (masked, tokens_saved, cache_signal)
    }

    /// Cap an oversized tool output to head + tail + optional AST skeleton + BLAKE3 receipt,
    /// returning `(bounded_content, estimated_tokens_saved, archived_blob)`.
    #[must_use]
    pub fn cap_oversized_tool_output(
        tool_name: &str,
        content: &str,
        max_chars: usize,
        ast_skeleton: Option<&str>,
    ) -> (String, usize, Option<ArchivedContextBlob>) {
        if content.len() <= max_chars {
            return (content.to_string(), 0, None);
        }
        let before_tokens = Self::estimate_tokens(content).max(content.len() / 4);
        let head_target = (max_chars.saturating_mul(53) / 100).min(3_200);
        let tail_target = max_chars.saturating_mul(36) / 100;
        let mut head_end = head_target.min(content.len());
        while head_end > 0 && !content.is_char_boundary(head_end) {
            head_end -= 1;
        }
        let mut tail_start = content.len().saturating_sub(tail_target).max(head_end);
        while tail_start < content.len() && !content.is_char_boundary(tail_start) {
            tail_start += 1;
        }
        let omitted = tail_start.saturating_sub(head_end);
        let (blake3_full, blake3_short) = compute_context_blake3(content);
        let ast_skeleton_block = ast_skeleton
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("\n[OMITTED REGION AST SKELETON]:\n{s}"))
            .unwrap_or_default();
        let capped = format!(
            "{}\n...[INTRA-TURN TOOL OUTPUT CAPPED: tool={tool_name}, omitted_chars={omitted}, blake3={blake3_short}]{ast_skeleton_block}...\n{}",
            &content[..head_end],
            &content[tail_start..]
        );
        let after_tokens = Self::estimate_tokens(&capped).max(capped.len() / 4);
        let saved = before_tokens.saturating_sub(after_tokens);
        let blob = ArchivedContextBlob {
            blake3_full,
            blake3_short,
            turn_id: None,
            role: "tool".to_string(),
            content: content.to_string(),
        };
        (capped, saved, Some(blob))
    }

    /// Mask stale intra-turn `role == "tool"` turns from `>= 2` iterations ago,
    /// returning `(masked_turns, masked_count, tokens_saved, archived_blobs)`.
    #[must_use]
    pub fn mask_stale_intraturn_turns(
        turns: &[Turn],
        tool_msg_iterations: &[(usize, usize, String)],
        current_iteration: usize,
    ) -> (Vec<Turn>, usize, usize, Vec<ArchivedContextBlob>) {
        let mut masked_turns = turns.to_vec();
        let mut masked_count = 0usize;
        let mut tokens_saved = 0usize;
        let mut archived_blobs = Vec::new();

        for (msg_idx, iter_idx, tool_name) in tool_msg_iterations {
            if *iter_idx + 2 > current_iteration {
                continue;
            }
            let Some(turn) = masked_turns.get_mut(*msg_idx) else {
                continue;
            };
            if turn.role != "tool"
                || turn.content.len() <= 360
                || turn
                    .content
                    .starts_with("[INTRA-TURN TOOL OBSERVATION MASKED:")
                || turn.content.starts_with("[Collapsed tool observation:")
            {
                continue;
            }
            let before_tokens = turn.token_estimate.max(turn.content.len() / 4);
            let (blake3_full, blake3_short) = compute_context_blake3(&turn.content);
            let mut preview_end = 140.min(turn.content.len());
            while preview_end > 0 && !turn.content.is_char_boundary(preview_end) {
                preview_end -= 1;
            }
            let preview = turn.content[..preview_end].replace(['\n', '\r'], " ");
            let replacement = format!(
                "[INTRA-TURN TOOL OBSERVATION MASKED: tool={tool_name}, iter={iter_idx}, blake3={blake3_short}] {preview}..."
            );
            let after_tokens = Self::estimate_tokens(&replacement).max(replacement.len() / 4);
            if before_tokens > after_tokens {
                archived_blobs.push(ArchivedContextBlob {
                    blake3_full,
                    blake3_short,
                    turn_id: None,
                    role: turn.role.clone(),
                    content: turn.content.clone(),
                });
                *turn = Turn::new(turn.role.clone(), replacement);
                masked_count += 1;
                tokens_saved += before_tokens - after_tokens;
            }
        }

        (masked_turns, masked_count, tokens_saved, archived_blobs)
    }

    /// Unified single-source-of-truth compaction pass over `history`.
    ///
    /// Preserves the leading static `"system"` prefix verbatim (`prefix_stable == true`),
    /// applies observation masking before trimming, optionally pins `working_memory` strictly
    /// after the immutable system prefix, emits CAS [`ArchivedContextBlob`]s for masked/dropped
    /// turns, and supports forced emergency shrinkage on upstream context-overflow errors.
    pub fn compact_messages(
        &self,
        history: &[Turn],
        keep_recent_tool_turns: usize,
        working_memory: Option<&SessionWorkingMemory>,
        force_emergency: bool,
    ) -> Result<CompactionPassOutcome, CompactionError> {
        let tokens_before = Self::count_tokens(history);

        if !force_emergency && !self.should_compact(tokens_before) {
            return Ok(CompactionPassOutcome {
                result: CompactionResult {
                    retained_turns: history.to_vec(),
                    dropped_turns: Vec::new(),
                    dropped_count: 0,
                    tokens_before,
                    tokens_after: tokens_before,
                    compacted: false,
                },
                observations_masked: 0,
                observation_tokens_saved: 0,
                prefix_stable: true,
                archived_blobs: Vec::new(),
                cache_signal: crate::cache_predictor::CacheSignal {
                    prefix_overlap_tokens: tokens_before as u32,
                    total_context_tokens: tokens_before as u32,
                },
            });
        }

        let prefix_end = history
            .iter()
            .position(|t| t.role != "system")
            .unwrap_or(history.len());
        let immutable_prefix = &history[..prefix_end];
        let prefix_head_tokens = Self::count_tokens(immutable_prefix) as u32;

        let (masked_body, obs_count, obs_saved, mut cache_signal, mut archived_blobs) =
            Self::mask_stale_tool_observations_with_blobs(
                &history[prefix_end..],
                keep_recent_tool_turns,
            );

        cache_signal.prefix_overlap_tokens = cache_signal
            .prefix_overlap_tokens
            .saturating_add(prefix_head_tokens);
        cache_signal.total_context_tokens = cache_signal
            .total_context_tokens
            .saturating_add(prefix_head_tokens);

        let mut combined = Vec::with_capacity(history.len() + 1);
        combined.extend_from_slice(immutable_prefix);
        combined.extend(masked_body);

        let tokens_after_mask = Self::count_tokens(&combined);
        if !force_emergency
            && !self.should_compact(tokens_after_mask)
            && tokens_after_mask <= self.config.usable_budget()
        {
            if let Some(anchor) =
                working_memory.and_then(SessionWorkingMemory::to_pinned_system_turn)
            {
                if !combined
                    .iter()
                    .any(|t| t.role == "system" && t.content == anchor.content)
                {
                    combined.insert(prefix_end, anchor);
                }
            }
            let tokens_after = Self::count_tokens(&combined);
            cache_signal.total_context_tokens = tokens_after as u32;
            return Ok(CompactionPassOutcome {
                result: CompactionResult {
                    retained_turns: combined,
                    dropped_turns: Vec::new(),
                    dropped_count: 0,
                    tokens_before,
                    tokens_after,
                    compacted: obs_count > 0 || force_emergency,
                },
                observations_masked: obs_count,
                observation_tokens_saved: obs_saved,
                prefix_stable: true,
                archived_blobs,
                cache_signal,
            });
        }

        let body = &combined[prefix_end..];
        let mut keep_in_body = std::collections::HashSet::new();
        if force_emergency {
            let target_tail = (self.config.tail_preserve_tokens / 2).max(256);
            for (i, t) in body.iter().enumerate() {
                if t.role == "system" {
                    keep_in_body.insert(i);
                }
            }
            let mut accumulated = 0usize;
            for (i, t) in body.iter().enumerate().rev() {
                if t.role == "system" {
                    continue;
                }
                if accumulated + t.token_estimate <= target_tail {
                    accumulated += t.token_estimate;
                    keep_in_body.insert(i);
                } else {
                    break;
                }
            }
            let non_sys_indices: Vec<usize> = body
                .iter()
                .enumerate()
                .filter_map(|(i, t)| (t.role != "system").then_some(i))
                .collect();
            if non_sys_indices.len() >= 2 {
                let min_drop = non_sys_indices.len() / 2;
                let max_keep = non_sys_indices.len().saturating_sub(min_drop);
                let kept_non_sys = non_sys_indices
                    .iter()
                    .filter(|i| keep_in_body.contains(i))
                    .count();
                if kept_non_sys > max_keep {
                    let excess = kept_non_sys - max_keep;
                    let mut dropped_extra = 0usize;
                    for &idx in &non_sys_indices {
                        if dropped_extra >= excess {
                            break;
                        }
                        if keep_in_body.remove(&idx) {
                            dropped_extra += 1;
                        }
                    }
                }
            }
        } else {
            keep_in_body = match self.config.strategy {
                CompactionStrategy::Aggressive => self.trim_aggressive(body),
                CompactionStrategy::Balanced => self.trim_balanced(body),
                CompactionStrategy::Conservative => {
                    let trigger = self.config.trigger_at();
                    let mut keep: std::collections::HashSet<usize> = (0..body.len()).collect();
                    let mut total = Self::count_tokens(&combined);
                    let preserve_head = usize::from(prefix_end == 0);
                    let preserve_tail = 2usize;
                    let mut lo = preserve_head;
                    while total >= trigger && lo < body.len().saturating_sub(preserve_tail) {
                        if body[lo].role == "system" {
                            lo += 1;
                            continue;
                        }
                        if keep.remove(&lo) {
                            total = total.saturating_sub(body[lo].token_estimate);
                        }
                        lo += 1;
                    }
                    keep
                }
            };
        }

        let mut retained_turns = Vec::with_capacity(prefix_end + keep_in_body.len() + 1);
        retained_turns.extend_from_slice(immutable_prefix);
        let mut dropped_turns = Vec::with_capacity(body.len().saturating_sub(keep_in_body.len()));

        for (i, t) in body.iter().enumerate() {
            if keep_in_body.contains(&i) {
                retained_turns.push(t.clone());
            } else {
                let (blake3_full, blake3_short) = compute_context_blake3(&t.content);
                archived_blobs.push(ArchivedContextBlob {
                    blake3_full,
                    blake3_short,
                    turn_id: None,
                    role: t.role.clone(),
                    content: t.content.clone(),
                });
                dropped_turns.push(t.clone());
            }
        }

        if let Some(anchor) = working_memory.and_then(SessionWorkingMemory::to_pinned_system_turn) {
            if !retained_turns
                .iter()
                .any(|t| t.role == "system" && t.content == anchor.content)
            {
                retained_turns.insert(prefix_end, anchor);
            }
        }

        let tokens_after = Self::count_tokens(&retained_turns);
        if !force_emergency {
            self.guard(tokens_after)?;
        }

        let dropped_count = dropped_turns.len();
        let compacted = obs_count > 0 || dropped_count > 0 || force_emergency;
        cache_signal.prefix_overlap_tokens = prefix_head_tokens;
        cache_signal.total_context_tokens = tokens_after as u32;

        Ok(CompactionPassOutcome {
            result: CompactionResult {
                retained_turns,
                dropped_turns,
                dropped_count,
                tokens_before,
                tokens_after,
                compacted,
            },
            observations_masked: obs_count,
            observation_tokens_saved: obs_saved,
            prefix_stable: true,
            archived_blobs,
            cache_signal,
        })
    }

    /// Compact `history` while masking stale tool observations and injecting `working_memory`
    /// as a pinned system anchor so active artifacts and diagnostics never vanish (`SOTA-SPEED-02..03`).
    pub fn compact_with_working_memory(
        &self,
        history: &[Turn],
        working_memory: &SessionWorkingMemory,
        keep_recent_tool_turns: usize,
    ) -> Result<(CompactionResult, crate::cache_predictor::CacheSignal), CompactionError> {
        let (masked, _saved, cache_signal) =
            Self::mask_stale_tool_observations(history, keep_recent_tool_turns);
        let mut result = self.compact(&masked)?;
        if let Some(anchor) = working_memory.to_pinned_system_turn() {
            let insert_pos = result
                .retained_turns
                .iter()
                .position(|t| t.role != "system")
                .unwrap_or(0);
            result.tokens_after = result.tokens_after.saturating_add(anchor.token_estimate);
            result.retained_turns.insert(insert_pos, anchor);
        }
        Ok((result, cache_signal))
    }

    /// Partial history compaction (`CompactionDirection::UpToIndex` / `FromIndex`, adapted from `t3code`
    /// `Decider.compact.ts`) that preserves `thought_signature` on tool-calling assistant turns (`pi-t3chat` Gemini 3 parity).
    pub fn compact_partial_with_signatures(
        &self,
        turns: &[SignaturePreservingTurn],
        direction: CompactionDirection,
        summary_replacement: impl Into<String>,
    ) -> PartialCompactionOutcome {
        let total = turns.len();
        if total == 0 {
            return PartialCompactionOutcome {
                retained_turns: Vec::new(),
                compact_message_index: 0,
                preserved_thought_signatures: Vec::new(),
            };
        }
        let summary_text = summary_replacement.into();
        let summary_tokens = Self::estimate_tokens(&summary_text);

        match direction {
            CompactionDirection::UpToIndex(inclusive_idx) => {
                let bound = inclusive_idx.min(total.saturating_sub(1));
                let mut preserved_sigs = Vec::new();
                for t in &turns[..=bound] {
                    if let Some(sig) = &t.thought_signature {
                        preserved_sigs.push(sig.clone());
                    }
                }
                let mut retained = Vec::with_capacity(total - bound);
                retained.push(SignaturePreservingTurn {
                    message_id: "compacted-summary-up-to".to_string(),
                    role: "system".to_string(),
                    content: summary_text,
                    token_estimate: summary_tokens,
                    thought_signature: preserved_sigs.last().cloned(),
                });
                for t in &turns[(bound + 1)..] {
                    if let Some(sig) = &t.thought_signature {
                        preserved_sigs.push(sig.clone());
                    }
                    retained.push(t.clone());
                }
                PartialCompactionOutcome {
                    retained_turns: retained,
                    compact_message_index: 0,
                    preserved_thought_signatures: preserved_sigs,
                }
            }
            CompactionDirection::FromIndex(start_idx) => {
                let bound = start_idx.min(total.saturating_sub(1));
                let mut preserved_sigs = Vec::new();
                let mut retained = Vec::with_capacity(bound + 1);
                for t in &turns[..bound] {
                    if let Some(sig) = &t.thought_signature {
                        preserved_sigs.push(sig.clone());
                    }
                    retained.push(t.clone());
                }
                for t in &turns[bound..] {
                    if let Some(sig) = &t.thought_signature {
                        preserved_sigs.push(sig.clone());
                    }
                }
                let divider_idx = retained.len();
                retained.push(SignaturePreservingTurn {
                    message_id: "compacted-summary-from".to_string(),
                    role: "system".to_string(),
                    content: summary_text,
                    token_estimate: summary_tokens,
                    thought_signature: preserved_sigs.last().cloned(),
                });
                PartialCompactionOutcome {
                    retained_turns: retained,
                    compact_message_index: divider_idx,
                    preserved_thought_signatures: preserved_sigs,
                }
            }
        }
    }

    /// Inject (or replace) a structured [`AnchoredSummary`] turn strictly after any immutable
    /// leading static `"system"` prefix turns (keeping `0..prefix_end` byte-identical).
    pub fn inject_anchored_summary(retained: &mut Vec<Turn>, summary: &AnchoredSummary) {
        let Some(turn) = summary.to_pinned_system_turn() else {
            return;
        };
        retained.retain(|t| {
            !(t.role == "system" && t.content.starts_with(ANCHORED_SUMMARY_HEADER_PREFIX))
        });
        let prefix_end = retained
            .iter()
            .position(|t| t.role != "system" || t.content.starts_with("[SESSION WORKING MEMORY"))
            .unwrap_or(retained.len());
        retained.insert(prefix_end, turn);
    }
}

// ---------------------------------------------------------------------------
// AnchoredSummary / CompactionCondenseBudget / CondenseSummaryResult
// ---------------------------------------------------------------------------

pub const ANCHORED_SUMMARY_HEADER_PREFIX: &str = "[ANCHORED SESSION SUMMARY";

/// Structured, incrementally-merged compaction summary (`COMPACT-03`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchoredSummary {
    pub intent: Vec<String>,
    pub decisions: Vec<String>,
    pub files_touched: Vec<String>,
    pub open_todos: Vec<String>,
    pub errors_blockers: Vec<String>,
    pub compaction_count: u32,
    pub summarized_turns: usize,
}

/// Token, latency, and cost budget for `context_condense` summarization (`COMPACT-06`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CompactionCondenseBudget {
    pub max_input_tokens: usize,
    pub max_output_tokens: usize,
    pub timeout_ms: u64,
    pub max_cost_usd: f64,
}

impl Default for CompactionCondenseBudget {
    fn default() -> Self {
        Self {
            max_input_tokens: 12_000,
            max_output_tokens: 1_024,
            timeout_ms: 8_000,
            max_cost_usd: 0.01,
        }
    }
}

/// Result returned by LLM-backed or deterministic fallback condensation (`COMPACT-06`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CondenseSummaryResult {
    pub summary: AnchoredSummary,
    pub summarizer_model: String,
    pub tokens_in: usize,
    pub tokens_out: usize,
    pub latency_ms: u64,
    pub used_fallback: bool,
}

fn push_unique_capped(target: &mut Vec<String>, raw: &str, cap: usize) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let normalized = truncate_clean(trimmed, 240);
    if target.len() >= cap {
        return;
    }
    let lower = normalized.to_ascii_lowercase();
    if target
        .iter()
        .any(|existing| existing.to_ascii_lowercase() == lower)
    {
        return;
    }
    target.push(normalized);
}

fn truncate_clean(s: &str, max_chars: usize) -> String {
    let single_line = s.replace(['\r', '\n'], " ");
    let collapsed = single_line.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        let head: String = collapsed
            .chars()
            .take(max_chars.saturating_sub(3))
            .collect();
        format!("{head}...")
    }
}

fn extract_file_tokens(line: &str) -> Vec<String> {
    const EXTS: &[&str] = &[
        ".rs", ".vox", ".ts", ".tsx", ".yaml", ".yml", ".json", ".toml", ".md", ".sql",
    ];
    const PREFIXES: &[&str] = &["crates/", "contracts/", "docs/", "src/", "tests/"];
    let mut out = Vec::new();
    for raw in line.split_whitespace() {
        let token = raw
            .trim_start_matches(['`', '\'', '"', '(', '[', '{', '<'])
            .trim_end_matches(['.', ',', ';', ':', '`', '\'', '"', ')', ']', '}', '>']);
        if token.len() < 3 || token.len() > 160 || !token.contains('/') {
            continue;
        }
        if token.starts_with("http://") || token.starts_with("https://") {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        let has_ext = EXTS.iter().any(|ext| lower.ends_with(ext));
        let has_prefix = PREFIXES.iter().any(|pref| lower.starts_with(pref));
        if has_ext || has_prefix {
            out.push(token.to_string());
        }
    }
    out
}

impl AnchoredSummary {
    /// Returns `true` when all five structured sections are empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.intent.is_empty()
            && self.decisions.is_empty()
            && self.files_touched.is_empty()
            && self.open_todos.is_empty()
            && self.errors_blockers.is_empty()
    }

    /// Deterministically extract structured facts from `dropped` turns and optional working memory.
    #[must_use]
    pub fn extract_deterministic(dropped: &[Turn], wm: Option<&SessionWorkingMemory>) -> Self {
        const CAP: usize = 24;
        let mut out = Self {
            compaction_count: 1,
            summarized_turns: dropped.len(),
            ..Self::default()
        };

        let mut user_turns_captured = 0usize;
        for turn in dropped {
            if turn.role == "system" {
                continue;
            }
            if turn.role == "user" && user_turns_captured < 3 {
                push_unique_capped(&mut out.intent, &turn.content, CAP);
                user_turns_captured += 1;
            }
            for line in turn.content.lines() {
                let t = line.trim();
                if t.is_empty() {
                    continue;
                }
                let lower = t.to_ascii_lowercase();

                if lower.contains("anchor_goal")
                    || lower.contains("goal:")
                    || lower.contains("objective:")
                    || lower.contains("intent:")
                    || (turn.role == "user"
                        && (lower.starts_with("implement ")
                            || lower.starts_with("build ")
                            || lower.starts_with("fix ")
                            || lower.starts_with("add ")))
                {
                    push_unique_capped(&mut out.intent, t, CAP);
                }

                if lower.contains("decision")
                    || lower.contains("decided")
                    || lower.contains("chose")
                    || lower.contains("will use")
                    || lower.contains("switched to")
                    || lower.contains("selected")
                    || lower.contains("constraint")
                    || lower.contains("must ")
                    || lower.contains("port")
                    || lower.contains("threshold")
                    || lower.contains("schema")
                    || lower.contains("endpoint")
                    || lower.contains("policy")
                    || lower.contains("locked")
                {
                    push_unique_capped(&mut out.decisions, t, CAP);
                }

                for path in extract_file_tokens(t) {
                    push_unique_capped(&mut out.files_touched, &path, CAP);
                }

                if lower.contains("todo")
                    || lower.contains("fixme")
                    || lower.contains("remaining")
                    || lower.contains("next step")
                    || lower.contains("still need")
                    || lower.contains("pending")
                    || lower.contains("follow-up")
                    || lower.contains("[ ]")
                    || lower.contains("open:")
                {
                    push_unique_capped(&mut out.open_todos, t, CAP);
                }

                if lower.contains("error")
                    || lower.contains("failed")
                    || lower.contains("panic")
                    || lower.contains("blocked")
                    || lower.contains("auto_verification_failed")
                    || lower.contains("timeout")
                    || lower.contains("error[e")
                    || lower.contains("e0")
                {
                    push_unique_capped(&mut out.errors_blockers, t, CAP);
                }
            }
        }

        if let Some(mem) = wm {
            for (key, artifact) in &mem.working_artifacts_by_key {
                for path in extract_file_tokens(key) {
                    push_unique_capped(&mut out.files_touched, &path, CAP);
                }
                if key.contains('/') || key.contains('.') {
                    push_unique_capped(&mut out.files_touched, key, CAP);
                } else {
                    push_unique_capped(&mut out.decisions, &format!("{key}: {artifact}"), CAP);
                }
            }
            for diag in &mem.unresolved_diagnostics {
                push_unique_capped(&mut out.errors_blockers, diag, CAP);
            }
        }

        out
    }

    /// Incrementally merge `incoming` into `self` while preserving existing head facts first.
    pub fn merge_incremental(&mut self, incoming: AnchoredSummary) {
        const MERGE_CAP: usize = 32;
        for item in incoming.intent {
            push_unique_capped(&mut self.intent, &item, MERGE_CAP);
        }
        for item in incoming.decisions {
            push_unique_capped(&mut self.decisions, &item, MERGE_CAP);
        }
        for item in incoming.files_touched {
            push_unique_capped(&mut self.files_touched, &item, MERGE_CAP);
        }
        for item in incoming.open_todos {
            push_unique_capped(&mut self.open_todos, &item, MERGE_CAP);
        }
        for item in incoming.errors_blockers {
            push_unique_capped(&mut self.errors_blockers, &item, MERGE_CAP);
        }
        self.compaction_count = self
            .compaction_count
            .saturating_add(incoming.compaction_count.max(1));
        self.summarized_turns = self
            .summarized_turns
            .saturating_add(incoming.summarized_turns);
    }

    /// Render the structured anchored summary as a pinned `"system"` turn.
    #[must_use]
    pub fn to_pinned_system_turn(&self) -> Option<Turn> {
        if self.is_empty() {
            return None;
        }
        let mut lines = vec![format!(
            "{ANCHORED_SUMMARY_HEADER_PREFIX} | compactions={} | summarized_turns={}]",
            self.compaction_count.max(1),
            self.summarized_turns
        )];
        let sections: [(&str, &[String]); 5] = [
            ("## Intent", &self.intent),
            ("## Decisions", &self.decisions),
            ("## Files Touched", &self.files_touched),
            ("## Open TODOs", &self.open_todos),
            ("## Errors / Blockers", &self.errors_blockers),
        ];
        for (heading, items) in sections {
            lines.push(heading.to_string());
            if items.is_empty() {
                lines.push("- (none)".to_string());
            } else {
                for item in items {
                    lines.push(format!("- {item}"));
                }
            }
        }
        Some(Turn::new("system", lines.join("\n")))
    }

    /// Parse markdown headings produced by `to_pinned_system_turn` or a `context_condense` LLM.
    #[must_use]
    pub fn parse_from_llm_output(text: &str) -> Option<Self> {
        #[derive(Clone, Copy)]
        enum Section {
            Intent,
            Decisions,
            Files,
            Todos,
            Errors,
        }
        let mut summary = Self {
            compaction_count: 1,
            summarized_turns: 0,
            ..Self::default()
        };
        let mut current: Option<Section> = None;
        let mut matched_headings = 0usize;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_ascii_lowercase();
            let heading_text = lower.trim_start_matches('#').trim();
            if trimmed.starts_with('#') {
                let next = if heading_text == "intent" {
                    Some(Section::Intent)
                } else if heading_text == "decisions" {
                    Some(Section::Decisions)
                } else if heading_text == "files touched" || heading_text == "files" {
                    Some(Section::Files)
                } else if heading_text == "open todos" || heading_text == "open todo" {
                    Some(Section::Todos)
                } else if heading_text == "errors / blockers"
                    || heading_text == "errors/blockers"
                    || heading_text == "errors and blockers"
                    || heading_text == "blockers"
                {
                    Some(Section::Errors)
                } else {
                    None
                };
                if next.is_some() {
                    matched_headings += 1;
                    current = next;
                }
                continue;
            }

            let Some(sec) = current else {
                continue;
            };
            let cleaned = trimmed
                .strip_prefix("- ")
                .or_else(|| trimmed.strip_prefix("* "))
                .or_else(|| trimmed.strip_prefix("• "))
                .unwrap_or(trimmed)
                .trim();
            let cleaned_lower = cleaned.to_ascii_lowercase();
            if cleaned.is_empty()
                || cleaned_lower == "(none)"
                || cleaned_lower == "none"
                || cleaned_lower == "n/a"
            {
                continue;
            }
            let dest = match sec {
                Section::Intent => &mut summary.intent,
                Section::Decisions => &mut summary.decisions,
                Section::Files => &mut summary.files_touched,
                Section::Todos => &mut summary.open_todos,
                Section::Errors => &mut summary.errors_blockers,
            };
            push_unique_capped(dest, cleaned, 32);
        }

        if matched_headings < 2 || summary.is_empty() {
            None
        } else {
            Some(summary)
        }
    }

    /// Build `(system_prompt, user_prompt)` for `context_condense` summarization within budgets.
    #[must_use]
    pub fn build_condense_prompt(
        prior: Option<&AnchoredSummary>,
        dropped: &[Turn],
        max_input_tokens: usize,
        max_output_tokens: usize,
    ) -> (String, String) {
        let system_prompt = format!(
            "You are a precision context-condensation engine. Summarize dropped conversation turns into exactly these five Markdown sections:\n\
## Intent\n\
## Decisions\n\
## Files Touched\n\
## Open TODOs\n\
## Errors / Blockers\n\
Preserve concrete file paths, symbol names, ports, numbers, constraints, unresolved blockers, and prior anchored facts verbatim in concise `- ` bullet points. Stay within {max_output_tokens} output tokens."
        );

        let mut body_parts = Vec::new();
        if let Some(prev) = prior.and_then(AnchoredSummary::to_pinned_system_turn) {
            body_parts.push(format!("### Prior Anchored Summary\n{}", prev.content));
        }
        body_parts.push("### Newly Dropped Turns".to_string());
        let mut used_tokens = ContextCompactor::estimate_tokens(&body_parts.join("\n"));
        for (idx, turn) in dropped.iter().enumerate() {
            let entry = format!("[{idx}] {}: {}", turn.role, turn.content.trim());
            let entry_tokens = ContextCompactor::estimate_tokens(&entry).max(1);
            if used_tokens + entry_tokens > max_input_tokens && idx > 0 {
                body_parts.push(format!(
                    "...({} remaining turns truncated by input token budget)",
                    dropped.len().saturating_sub(idx)
                ));
                break;
            }
            used_tokens += entry_tokens;
            body_parts.push(entry);
        }
        (system_prompt, body_parts.join("\n"))
    }

    /// Convert non-empty sections into key-value facts for `MemoryManager::flush_before_compaction`.
    #[must_use]
    pub fn to_memory_facts(&self, session_id: &str) -> std::collections::HashMap<String, String> {
        let mut facts = std::collections::HashMap::new();
        let pairs: [(&str, &[String]); 5] = [
            ("intent", &self.intent),
            ("decisions", &self.decisions),
            ("files_touched", &self.files_touched),
            ("open_todos", &self.open_todos),
            ("errors_blockers", &self.errors_blockers),
        ];
        for (suffix, items) in pairs {
            if !items.is_empty() {
                facts.insert(
                    format!("compaction:{session_id}:{suffix}"),
                    items.join(" | "),
                );
            }
        }
        facts
    }
}

/// Direction for partial thread compaction (`t3code` `up_to` / `from` parity, `T3-BATTERY-LEDGER-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompactionDirection {
    /// Summarize all messages from `0..=index` while keeping messages after `index` verbatim.
    UpToIndex(usize),
    /// Keep messages `0..index` verbatim while summarizing `index..len()`.
    FromIndex(usize),
}

/// A turn record carrying an optional Gemini / provider `thoughtSignature` (`pi-t3chat` parity).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignaturePreservingTurn {
    pub message_id: String,
    pub role: String,
    pub content: String,
    pub token_estimate: usize,
    /// Provider-returned cryptographic thought signature (required by Gemini 3 thinking models on tool turns).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought_signature: Option<String>,
}

/// Result of a partial `up_to` or `from` compaction pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartialCompactionOutcome {
    pub retained_turns: Vec<SignaturePreservingTurn>,
    /// Index of the inserted summary divider turn for UI rendering (`compact_message_index`).
    pub compact_message_index: usize,
    /// All cryptographic `thoughtSignature` tokens preserved across the compaction boundary.
    pub preserved_thought_signatures: Vec<String>,
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make_turns(sizes: &[usize]) -> Vec<Turn> {
        sizes
            .iter()
            .enumerate()
            .map(|(i, &sz)| {
                let content = "x".repeat(sz * 4); // 4 chars per token
                Turn {
                    role: if i % 2 == 0 { "user" } else { "assistant" }.to_string(),
                    content,
                    token_estimate: sz,
                }
            })
            .collect()
    }

    #[test]
    fn estimate_tokens_reasonable() {
        let s = "Hello, world!"; // 13 chars → ~3 tokens
        let est = CompactionEngine::estimate_tokens(s);
        assert!((1..=10).contains(&est));
    }

    #[test]
    fn no_compaction_when_under_threshold() {
        let engine = CompactionEngine::default();
        let turns = make_turns(&[1_000, 1_000]); // 2k tokens, well under 128k threshold
        let result = engine.compact(&turns).expect("compact");
        assert!(!result.compacted);
        assert_eq!(result.dropped_count, 0);
        assert!(result.dropped_turns.is_empty());
    }

    #[test]
    fn balanced_compaction_drops_middle_turns() {
        let cfg = CompactionConfig {
            max_context_tokens: 100,
            reserved_tokens: 10,
            compaction_threshold: 0.5, // trigger at 50 tokens
            min_viable_tokens: 5,
            strategy: CompactionStrategy::Balanced,
            head_preserve_tokens: 10,
            tail_preserve_tokens: 15,
            complexity_token_weight: 32,
        };
        let engine = CompactionEngine::new(cfg);
        let turns = make_turns(&[5, 5, 20, 20, 5, 5]); // total 60, over threshold
        let result = engine.compact(&turns).expect("compact");
        assert!(result.compacted);
        assert!(result.dropped_count > 0);
        assert_eq!(result.dropped_turns.len(), result.dropped_count);
        // Lossless: retained + dropped accounts for every original turn.
        assert_eq!(
            result.retained_turns.len() + result.dropped_turns.len(),
            turns.len()
        );
        assert!(result.tokens_after <= 65); // should have reduced
    }

    #[test]
    fn aggressive_compaction_keeps_only_tail() {
        let cfg = CompactionConfig {
            max_context_tokens: 100,
            reserved_tokens: 10,
            compaction_threshold: 0.3, // very low trigger
            min_viable_tokens: 2,
            strategy: CompactionStrategy::Aggressive,
            head_preserve_tokens: 5,
            tail_preserve_tokens: 15,
            complexity_token_weight: 32,
        };
        let engine = CompactionEngine::new(cfg);
        let turns = make_turns(&[5, 5, 5, 5, 10]);
        let result = engine.compact(&turns).expect("compact");
        assert!(result.compacted);
    }

    /// RED-then-GREEN: `compact()` must return the actual dropped `Turn`
    /// content (lossless), not just a count — this is the T4.2 audit-defect
    /// fix. Every dropped turn's exact content must be present in
    /// `dropped_turns`, and retained ∪ dropped must equal the original set.
    #[test]
    fn compact_losslessly_returns_dropped_turn_content() {
        let cfg = CompactionConfig {
            max_context_tokens: 100,
            reserved_tokens: 10,
            compaction_threshold: 0.5,
            min_viable_tokens: 5,
            strategy: CompactionStrategy::Balanced,
            head_preserve_tokens: 10,
            tail_preserve_tokens: 15,
            complexity_token_weight: 32,
        };
        let engine = CompactionEngine::new(cfg);
        let turns = make_turns(&[5, 5, 20, 20, 5, 5]);
        let result = engine.compact(&turns).expect("compact");

        assert!(result.compacted);
        assert!(!result.dropped_turns.is_empty(), "must actually drop turns");

        // Every dropped turn must be traceable back to the original history
        // by exact content — nothing is summarized/mutated/lost at this layer.
        for dropped in &result.dropped_turns {
            assert!(
                turns.contains(dropped),
                "dropped turn content must match an original turn exactly"
            );
        }

        // Lossless partition: retained + dropped reconstructs the full turn set
        // (as a multiset — order/dedup are not required at this layer).
        let mut reconstructed: Vec<&Turn> = result
            .retained_turns
            .iter()
            .chain(result.dropped_turns.iter())
            .collect();
        let mut original: Vec<&Turn> = turns.iter().collect();
        reconstructed.sort_by_key(|t| t.token_estimate);
        original.sort_by_key(|t| t.token_estimate);
        assert_eq!(reconstructed, original);
    }

    #[test]
    fn guard_errors_when_over_minimum() {
        let cfg = CompactionConfig {
            max_context_tokens: 100,
            reserved_tokens: 50,
            min_viable_tokens: 60, // requires 60 usable, but only 50 usable
            ..Default::default()
        };
        let engine = CompactionEngine::new(cfg);
        // usable = 100-50 = 50; current = 0; available = 50; min = 60 → error
        let result = engine.guard(0);
        assert!(result.is_err());
    }

    #[test]
    fn config_trigger_at_calculation() {
        let cfg = CompactionConfig {
            max_context_tokens: 100_000,
            compaction_threshold: 0.8,
            ..Default::default()
        };
        assert_eq!(cfg.trigger_at(), 70_000);
    }

    #[test]
    fn should_compact_false_under_threshold() {
        let engine = CompactionEngine::default();
        assert!(!engine.should_compact(50_000));
    }

    #[test]
    fn should_compact_true_at_threshold() {
        let engine = CompactionEngine::default();
        assert!(engine.should_compact(128_000));
    }

    #[test]
    fn compaction_strategy_display() {
        assert_eq!(CompactionStrategy::Aggressive.to_string(), "aggressive");
        assert_eq!(CompactionStrategy::Balanced.to_string(), "balanced");
        assert_eq!(CompactionStrategy::Conservative.to_string(), "conservative");
    }

    #[test]
    fn observation_masking_and_working_memory_preserve_artifacts_and_kv_cache_hit() {
        use crate::cache_predictor::{CachePrediction, CachePredictor, CachePredictorConfig};

        let mut wm = SessionWorkingMemory::new();
        wm.record_turn_artifact(
            "vox_lang",
            "examples/golden/ref_actors.vox",
            "actor BuildMonitor { on record(count: int) to int { return count + 1 } }",
        );
        wm.record_diagnostic("E0502: cannot borrow *items as mutable");

        let mut history = vec![Turn::new(
            "system",
            "You are Vox Axis Agent, the multi-spoke local-first coding and orchestration harness for the Vox programming language and workspace.",
        )];
        for i in 0..10 {
            history.push(Turn::new(
                "user",
                format!(
                    "Turn {i}: inspect workspace files, verify actor state transitions, and check diagnostics for module {i}"
                ),
            ));
            // Verbose tool observation on older turns
            history.push(Turn::new(
                "tool",
                format!(
                    "{{\"tool_name\":\"vox_repo_query_file\",\"turn\":{i},\"payload\":\"{}\"}}",
                    "line content alpha beta gamma delta ".repeat(15)
                ),
            ));
            history.push(Turn::new(
                "assistant",
                format!(
                    "Turn {i} analysis complete: verified module {i} actor handlers, checked borrow lifetimes, and updated working memory."
                ),
            ));
        }

        let (masked, tokens_saved, cache_signal) =
            CompactionEngine::mask_stale_tool_observations(&history, 2);
        assert!(
            tokens_saved >= 900,
            "observation masking must save >=900 tokens across 9 stale tool turns (saved={tokens_saved})"
        );
        let predictor = CachePredictor::new(CachePredictorConfig::default());
        assert_eq!(
            predictor.predict(&cache_signal),
            CachePrediction::Hit,
            "masked prefix overlap ({:.2}) must exceed 0.70 KV cache hit threshold",
            CachePredictor::overlap_ratio(&cache_signal)
        );
        assert!(
            masked[2]
                .content
                .starts_with("[Collapsed tool observation: len="),
            "older tool turn must be collapsed to a content-addressed blake3 receipt"
        );

        // Even under Aggressive compaction, working memory artifacts & diagnostics survive!
        let cfg = CompactionConfig {
            max_context_tokens: 400,
            reserved_tokens: 50,
            compaction_threshold: 0.3,
            min_viable_tokens: 20,
            strategy: CompactionStrategy::Aggressive,
            head_preserve_tokens: 40,
            tail_preserve_tokens: 120,
            complexity_token_weight: 32,
        };
        let engine = CompactionEngine::new(cfg);
        let (compacted, _sig) = engine
            .compact_with_working_memory(&history, &wm, 2)
            .expect("compact with working memory");
        assert!(compacted.compacted);
        let combined_retained: String = compacted
            .retained_turns
            .iter()
            .map(|t| t.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            combined_retained.contains("actor BuildMonitor"),
            "pinned working memory must preserve BuildMonitor actor across aggressive compaction"
        );
        assert!(
            combined_retained.contains("E0502"),
            "pinned working memory must preserve unresolved diagnostics across aggressive compaction"
        );
    }

    #[test]
    fn partial_compaction_up_to_and_from_preserve_gemini_thought_signatures() {
        let engine = CompactionEngine::default();
        let turns = vec![
            SignaturePreservingTurn {
                message_id: "m0".into(),
                role: "user".into(),
                content: "Inspect crate graph".into(),
                token_estimate: 10,
                thought_signature: None,
            },
            SignaturePreservingTurn {
                message_id: "m1".into(),
                role: "assistant".into(),
                content: "Calling vox_read_file".into(),
                token_estimate: 12,
                thought_signature: Some("gemini-sig-alpha".into()),
            },
            SignaturePreservingTurn {
                message_id: "m2".into(),
                role: "user".into(),
                content: "Now update id_allocator".into(),
                token_estimate: 10,
                thought_signature: None,
            },
        ];

        let up_to = engine.compact_partial_with_signatures(
            &turns,
            CompactionDirection::UpToIndex(1),
            "[Summary of m0..m1]",
        );
        assert_eq!(up_to.compact_message_index, 0);
        assert_eq!(up_to.retained_turns.len(), 2);
        assert_eq!(up_to.retained_turns[1].message_id, "m2");
        assert_eq!(
            up_to.preserved_thought_signatures,
            vec!["gemini-sig-alpha".to_string()]
        );
        assert_eq!(
            up_to.retained_turns[0].thought_signature.as_deref(),
            Some("gemini-sig-alpha")
        );
    }

    #[test]
    fn for_model_window_clamps_and_scales_budgets() {
        let cfg =
            CompactionConfig::for_model_window(200_000, 16_000, 0.85, CompactionStrategy::Balanced);
        assert_eq!(cfg.max_context_tokens, 200_000);
        assert_eq!(cfg.reserved_tokens, 16_000);
        assert_eq!(cfg.head_preserve_tokens, 4_000);
        assert_eq!(cfg.tail_preserve_tokens, 24_000);
        assert_eq!(cfg.min_viable_tokens, 2_000);
        assert_eq!(cfg.trigger_at(), 154_000);

        let tiny =
            CompactionConfig::for_model_window(256, 10_000, 0.01, CompactionStrategy::Aggressive);
        assert_eq!(tiny.max_context_tokens, 1_024);
        assert_eq!(tiny.reserved_tokens, 512);
        assert!((tiny.compaction_threshold - 0.10).abs() < f64::EPSILON);
        assert_eq!(tiny.head_preserve_tokens, 128);
        assert_eq!(tiny.tail_preserve_tokens, 256);
        assert_eq!(tiny.min_viable_tokens, 64);
    }

    #[test]
    fn compact_messages_below_trigger_is_verbatim_noop() {
        let compactor = ContextCompactor::default();
        let history = vec![
            Turn::new("system", "System prefix"),
            Turn::new("user", "Hello"),
            Turn::new("assistant", "Hi there"),
        ];
        let outcome = compactor
            .compact_messages(&history, 2, None, false)
            .expect("compact_messages");
        assert!(!outcome.result.compacted);
        assert_eq!(outcome.result.retained_turns, history);
        assert!(outcome.result.dropped_turns.is_empty());
        assert_eq!(outcome.observations_masked, 0);
        assert!(outcome.archived_blobs.is_empty());
        assert!(outcome.prefix_stable);
    }

    #[test]
    fn compact_messages_above_trigger_preserves_prefix_and_emits_cas_blobs() {
        let cfg = CompactionConfig {
            max_context_tokens: 450,
            reserved_tokens: 50,
            compaction_threshold: 0.4, // trigger at 130
            min_viable_tokens: 20,
            strategy: CompactionStrategy::Aggressive,
            head_preserve_tokens: 40,
            tail_preserve_tokens: 100,
            complexity_token_weight: 32,
        };
        let compactor = ContextCompactor::new(cfg);

        let mut wm = SessionWorkingMemory::new();
        wm.record_turn_artifact("rust_workspace", "src/lib.rs", "pub fn ok() {}");

        let sys_prefix = Turn::new("system", "Immutable static system instructions.");
        let mut history = vec![sys_prefix.clone()];
        for i in 0..8 {
            history.push(Turn::new("user", format!("Inspect item {i} in workspace")));
            history.push(Turn::new(
                "tool",
                format!(
                    "{{\"tool\":\"read\",\"i\":{i},\"body\":\"{}\"}}",
                    "data ".repeat(50)
                ),
            ));
            history.push(Turn::new(
                "assistant",
                format!("Finished item {i} inspection."),
            ));
        }

        let outcome = compactor
            .compact_messages(&history, 2, Some(&wm), false)
            .expect("compact_messages");
        assert!(outcome.result.compacted);
        assert!(outcome.prefix_stable);
        assert_eq!(outcome.result.retained_turns[0], sys_prefix);
        assert_eq!(outcome.result.retained_turns[1].role, "system");
        assert!(
            outcome.result.retained_turns[1]
                .content
                .contains("[SESSION WORKING MEMORY")
        );
        assert!(!outcome.archived_blobs.is_empty());
        for blob in &outcome.archived_blobs {
            let (expected_full, expected_short) = compute_context_blake3(&blob.content);
            assert_eq!(blob.blake3_full, expected_full);
            assert_eq!(blob.blake3_short, expected_short);
        }
    }

    #[test]
    fn compact_messages_emergency_always_shrinks_and_skips_min_viable_guard() {
        let cfg = CompactionConfig {
            max_context_tokens: 100_000,
            reserved_tokens: 10_000,
            compaction_threshold: 0.8,
            min_viable_tokens: 99_000, // would fail normal guard!
            strategy: CompactionStrategy::Conservative,
            head_preserve_tokens: 1_000,
            tail_preserve_tokens: 10_000,
            complexity_token_weight: 32,
        };
        let compactor = ContextCompactor::new(cfg);

        let history = vec![
            Turn::new("system", "Static system prompt."),
            Turn::new("user", "Turn 1: check config"),
            Turn::new("assistant", "Turn 1 done"),
            Turn::new("user", "Turn 2: check tests"),
            Turn::new("assistant", "Turn 2 done"),
            Turn::new("user", "Turn 3: fix error"),
            Turn::new("assistant", "Turn 3 done"),
        ];

        let outcome = compactor
            .compact_messages(&history, 2, None, true)
            .expect("emergency compaction must skip min_viable_tokens guard");
        assert!(outcome.result.compacted);
        assert!(outcome.prefix_stable);
        assert_eq!(outcome.result.retained_turns[0], history[0]);
        assert!(outcome.result.dropped_count >= 3);
        assert!(outcome.result.tokens_after < outcome.result.tokens_before);
        assert_eq!(outcome.archived_blobs.len(), outcome.result.dropped_count);
    }

    #[test]
    fn is_context_overflow_error_detects_provider_messages() {
        assert!(is_context_overflow_error(
            "OpenAI error: context_length_exceeded for model"
        ));
        assert!(is_context_overflow_error(
            "This model's maximum context length is 128000 tokens"
        ));
        assert!(is_context_overflow_error(
            "Anthropic: prompt is too long: 210000 tokens > 200000 maximum"
        ));
        assert!(is_context_overflow_error(
            "Gemini: The input token count exceeds the maximum number of tokens allowed"
        ));
        assert!(is_context_overflow_error(
            "Request exceeds Context Window limit; Too Many Tokens"
        ));
        assert!(!is_context_overflow_error("rate limit exceeded (429)"));
    }

    #[test]
    fn cap_oversized_tool_output_and_mask_intraturn_emit_blobs() {
        let big = "alpha beta gamma delta ".repeat(400);
        let (capped, saved, blob) = ContextCompactor::cap_oversized_tool_output(
            "vox_read_file",
            &big,
            1_000,
            Some("fn demo()"),
        );
        assert!(saved > 0);
        assert!(capped.contains("[INTRA-TURN TOOL OUTPUT CAPPED: tool=vox_read_file"));
        assert!(capped.contains("[OMITTED REGION AST SKELETON]:\nfn demo()"));
        let blob = blob.expect("blob emitted");
        assert_eq!(blob.content, big);

        let turns = vec![
            Turn::new("user", "Read two files"),
            Turn::new("tool", "z".repeat(500)),
            Turn::new("assistant", "Thinking"),
            Turn::new("tool", "y".repeat(500)),
        ];
        let tool_iters = vec![(1, 0, "read_a".to_string()), (3, 2, "read_b".to_string())];
        let (masked, count, saved_intra, blobs) =
            ContextCompactor::mask_stale_intraturn_turns(&turns, &tool_iters, 2);
        assert_eq!(count, 1);
        assert!(saved_intra > 0);
        assert_eq!(blobs.len(), 1);
        assert!(
            masked[1]
                .content
                .starts_with("[INTRA-TURN TOOL OBSERVATION MASKED: tool=read_a, iter=0")
        );
        assert_eq!(masked[3].content, turns[3].content);
    }

    #[test]
    fn anchored_summary_incremental_merge_preserves_compaction1_facts_after_compaction2() {
        let pass1_turns = vec![
            Turn::new(
                "user",
                "Goal: migrate auth service to port 8443 using ed25519",
            ),
            Turn::new(
                "assistant",
                "Decision: chose vox-crypto in crates/vox-crypto/src/lib.rs. Error E0308 blocked build.\nTODO: update crates/vox-orchestrator/src/compaction.rs",
            ),
        ];
        let mut s1 = AnchoredSummary::extract_deterministic(&pass1_turns, None);
        assert!(
            s1.decisions.iter().any(|d| d.contains("8443")),
            "pass 1 must capture port decision: {:?}",
            s1.decisions
        );
        assert!(
            s1.files_touched
                .iter()
                .any(|f| f == "crates/vox-crypto/src/lib.rs"),
            "pass 1 must capture touched file: {:?}",
            s1.files_touched
        );
        assert!(
            s1.open_todos
                .iter()
                .any(|t| t.contains("crates/vox-orchestrator/src/compaction.rs")),
            "pass 1 must capture open todo: {:?}",
            s1.open_todos
        );
        assert!(
            s1.errors_blockers.iter().any(|e| e.contains("E0308")),
            "pass 1 must capture error: {:?}",
            s1.errors_blockers
        );

        let pass2_turns = vec![
            Turn::new("user", "Goal: wire ContextCompactor hooks in MCP"),
            Turn::new(
                "assistant",
                "Decision: will use HookEvent::BeforeCompaction in crates/vox-orchestrator-mcp/src/server_state.rs.",
            ),
        ];
        let s2 = AnchoredSummary::extract_deterministic(&pass2_turns, None);
        s1.merge_incremental(s2);

        assert_eq!(s1.compaction_count, 2);
        assert_eq!(s1.summarized_turns, 4);
        assert!(
            s1.decisions.iter().any(|d| d.contains("8443")),
            "compaction 1 decision must survive compaction 2 merge"
        );
        assert!(
            s1.decisions.iter().any(|d| d.contains("BeforeCompaction")),
            "compaction 2 decision must be merged"
        );
        assert!(
            s1.files_touched
                .iter()
                .any(|f| f == "crates/vox-crypto/src/lib.rs")
                && s1
                    .files_touched
                    .iter()
                    .any(|f| f == "crates/vox-orchestrator-mcp/src/server_state.rs")
        );
    }

    #[test]
    fn anchored_summary_round_trip_render_and_parse() {
        let summary = AnchoredSummary {
            intent: vec!["Fix compaction drift".to_string()],
            decisions: vec!["Use 80% window trigger minus reserved tokens".to_string()],
            files_touched: vec!["crates/vox-orchestrator/src/compaction.rs".to_string()],
            open_todos: vec!["Run vox harness eval compaction".to_string()],
            errors_blockers: vec!["error[E0599]: missing method resolved".to_string()],
            compaction_count: 2,
            summarized_turns: 14,
        };
        let pinned = summary
            .to_pinned_system_turn()
            .expect("non-empty summary renders pinned turn");
        assert!(pinned.content.contains("## Intent"));
        assert!(pinned.content.contains("## Decisions"));
        assert!(pinned.content.contains("## Files Touched"));
        assert!(pinned.content.contains("## Open TODOs"));
        assert!(pinned.content.contains("## Errors / Blockers"));

        let parsed = AnchoredSummary::parse_from_llm_output(&pinned.content)
            .expect("round-trip parse must succeed");
        assert_eq!(parsed.intent, summary.intent);
        assert_eq!(parsed.decisions, summary.decisions);
        assert_eq!(parsed.files_touched, summary.files_touched);
        assert_eq!(parsed.open_todos, summary.open_todos);
        assert_eq!(parsed.errors_blockers, summary.errors_blockers);
    }

    #[test]
    fn anchored_summary_parse_rejects_unstructured_output() {
        assert!(AnchoredSummary::parse_from_llm_output("Just a plain sentence.").is_none());
        assert!(
            AnchoredSummary::parse_from_llm_output(
                "## Intent\n- (none)\n## Decisions\n- none\n## Files Touched\n- (none)\n## Open TODOs\n- n/a\n## Errors / Blockers\n- (none)"
            )
            .is_none()
        );
    }

    #[test]
    fn anchored_summary_inject_preserves_static_system_prefix_bytes() {
        let static_sys = Turn::new("system", "STATIC PREFIX: Never mutate these exact bytes.");
        let wm_turn = Turn::new("system", "[SESSION WORKING MEMORY | active_spoke=rust]");
        let mut retained = vec![
            static_sys.clone(),
            wm_turn.clone(),
            Turn::new("user", "Latest user question"),
        ];
        let summary = AnchoredSummary {
            intent: vec!["Preserve KV cache prefix".to_string()],
            ..AnchoredSummary::default()
        };
        ContextCompactor::inject_anchored_summary(&mut retained, &summary);
        assert_eq!(retained[0], static_sys);
        assert_eq!(retained[1].role, "system");
        assert!(
            retained[1]
                .content
                .starts_with(ANCHORED_SUMMARY_HEADER_PREFIX)
        );
        assert_eq!(retained[2], wm_turn);
        assert_eq!(retained[3].content, "Latest user question");

        // Re-injecting replaces the prior anchored summary rather than duplicating it.
        let summary2 = AnchoredSummary {
            intent: vec!["Preserve KV cache prefix v2".to_string()],
            ..AnchoredSummary::default()
        };
        ContextCompactor::inject_anchored_summary(&mut retained, &summary2);
        assert_eq!(
            retained
                .iter()
                .filter(|t| t.content.starts_with(ANCHORED_SUMMARY_HEADER_PREFIX))
                .count(),
            1
        );
        assert!(retained[1].content.contains("Preserve KV cache prefix v2"));
    }
}
