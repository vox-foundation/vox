//! Task 1.2 (harness implementation spec,
//! `docs/src/architecture/vox-harness-implementation-spec-2026-07-31.md` §3.2):
//! deterministic, unit-testable tool-selection filter for a single chat turn.
//!
//! Vox's MCP tool registry ([`vox_mcp_registry::TOOL_REGISTRY`]) has 330
//! entries. Published research on tool-selection accuracy (cited in the
//! implementation spec) documents degradation once a model is offered more
//! than roughly 30-50 tools in one turn — 330 is 6.6x that. This module does
//! NOT send anything to a model; it only narrows `TOOL_REGISTRY` down to a
//! small relevant subset for a turn, which a *future* task (1.3, the agent
//! loop) will use to build the wire-format tool list actually sent.
//!
//! Filters are applied in a fixed order: permission -> lane -> active-skill
//! allowlist -> cap. See [`select_tools_for_turn`].

use vox_mcp_registry::{McpToolRegistryEntry, SideEffectClass};
use vox_skills::SkillRegistry;

use crate::skill_permissions::check_skill_tool_permission;
use crate::tool_search::{score_entry, turn_terms};

/// Thin re-export of `vox_skills::new_registry_arc` so `vox-cli`'s
/// `tool-cap-never-exceeds-cap` golden task (`vox harness eval`) can build a
/// fixture [`SkillRegistry`] for [`select_tools_for_turn`] without taking a
/// direct (optional, `ars`-feature-gated) dependency on `vox-skills` itself —
/// `vox-orchestrator-mcp` already depends on it unconditionally.
#[must_use]
pub fn new_registry_arc_for_eval() -> std::sync::Arc<SkillRegistry> {
    vox_skills::new_registry_arc()
}

/// Default cap on the number of tools offered per turn.
///
/// Chosen well under the ~30-50-tool degradation threshold cited in the
/// implementation spec, while leaving headroom for the always-on skill
/// infrastructure tools (`vox_skill_*`, `vox_chat_*`) that
/// [`check_skill_tool_permission`] never filters out. 40 sits comfortably
/// inside that range without hugging its upper edge.
pub const DEFAULT_MAX_TOOLS: usize = 40;

/// Most read-only tools from outside `ctx.lanes` that relevance may pull into one turn.
pub const MAX_OFF_LANE_RELEVANT: usize = 3;

/// Lowest relevance score at which a tool outside `ctx.lanes` may be offered: one
/// exact tool-name segment hit (see `tool_search::score_entry`).
const OFF_LANE_MIN_SCORE: u32 = 8;

/// Wire-string used by [`crate::permission_modes::PermissionMode::from_wire`]
/// for its read-only/planning mode. `PermissionMode::Plan` is documented there
/// as "Read-only/planning mode" — the closest existing canonical concept to
/// "read-only" in this crate's permission vocabulary, so this filter reuses
/// the literal `"plan"` rather than inventing a new string. Note that for the
/// *dispatch* HITL gate `Plan` behaves identically to `Ask` (auto-approves
/// nothing); here we additionally interpret it as "restrict the tool surface
/// to `http_read_role_eligible` tools only". If task 1.3 (the agent loop)
/// establishes a different / more granular read-only vocabulary, this
/// constant should be reconciled with it then.
pub const READ_ONLY_PERMISSION_MODE: &str = "plan";

/// Everything needed to filter [`vox_mcp_registry::TOOL_REGISTRY`] down to a
/// small, relevant subset for one chat turn.
#[derive(Debug, Clone)]
pub struct TurnContext {
    /// Wire-level permission mode string (see
    /// `DispatchRequest::permission_mode` / `PermissionMode::from_wire`).
    /// `Some(READ_ONLY_PERMISSION_MODE)` restricts selection to
    /// `http_read_role_eligible` tools only. Any other value (including
    /// `None`) is a no-op for this filter — permission-mode enforcement for
    /// non-read-only modes already happens later, in `dispatch.rs`'s HITL
    /// gate, not here.
    pub permission_mode: Option<String>,
    /// Which `product_lane`s are relevant for this turn (e.g. a plain chat
    /// turn might want `["ai", "app"]` but not `"platform"`/`"interop"`).
    /// An empty vec means "no lane restriction" (all lanes pass) rather than
    /// "nothing passes" — callers that want zero tools should not call this
    /// function at all.
    pub lanes: Vec<&'static str>,
    /// The currently active skill, if any, for the per-skill allowlist
    /// filter (see [`check_skill_tool_permission`]).
    pub active_skill_id: Option<String>,
    /// Hard cap on the number of tools returned. See [`DEFAULT_MAX_TOOLS`].
    pub max_tools: usize,
    /// Tool-name prefixes to exclude from the candidate set entirely, applied
    /// BEFORE the `max_tools` cap (unlike a post-hoc filter, this guarantees
    /// excluded tools never consume a cap slot). Callers that must never offer
    /// a given family of tools — e.g. the agent loop excluding `vox_chat_*` to
    /// prevent unbounded re-entrant recursion into `run_agent_turn` — should
    /// list those prefixes here rather than filtering the already-capped
    /// result, which can silently shrink the effective tool count below
    /// `max_tools` and can drop a genuinely useful tool that only lost its cap
    /// slot to an excluded one. Empty by default (no exclusion).
    pub exclude_name_prefixes: Vec<&'static str>,
    /// Tool names hoisted to the front of the candidate list, applied BEFORE
    /// the `max_tools` cap. Registry order is alphabetical, so a plain
    /// truncation silently makes late-alphabet tools unreachable no matter how
    /// relevant they are — `vox_spawn_agent` sits at index ~166 of the ~188
    /// candidates a default chat turn produces, well past the 40-tool cut.
    /// Listing a name here guarantees it a cap slot.
    ///
    /// Pins are subject to every other filter (read-only permission, lane,
    /// active-skill allowlist, prefix exclusion) — a pin is a priority hint,
    /// not a permission bypass. Names not present in the registry, or filtered
    /// out by an earlier step, are simply ignored.
    pub pin_names: Vec<&'static str>,
    /// The user text for this turn. `None` keeps registry order inside the lanes
    /// (callers that are not a chat turn). `Some` ranks survivors with
    /// `turn_terms` / `score_entry` and may pull in a few read-only tools
    /// from outside `ctx.lanes`.
    pub query: Option<String>,
}

impl Default for TurnContext {
    /// A plain chat turn: `ai` + `app` lanes, no active skill, default cap,
    /// no permission restriction, no name-prefix exclusions.
    fn default() -> Self {
        Self {
            permission_mode: None,
            lanes: vec!["ai", "app"],
            active_skill_id: None,
            max_tools: DEFAULT_MAX_TOOLS,
            exclude_name_prefixes: Vec::new(),
            pin_names: Vec::new(),
            query: None,
        }
    }
}

impl TurnContext {
    fn is_read_only(&self) -> bool {
        self.permission_mode.as_deref() == Some(READ_ONLY_PERMISSION_MODE)
    }

    fn lane_allowed(&self, lane: &str) -> bool {
        self.lanes.is_empty() || self.lanes.contains(&lane)
    }
}

/// Select the tool subset for one chat turn.
///
/// Applies, in order:
/// 1. Permission filter — read-only mode keeps only `http_read_role_eligible`
///    tools.
/// 2. Lane filter — keeps only tools whose `product_lane` is in
///    `ctx.lanes` (no-op if `ctx.lanes` is empty).
/// 3. Active-skill filter — drops any tool [`check_skill_tool_permission`]
///    denies for `ctx.active_skill_id` (skill-infrastructure tools such as
///    `vox_skill_list`/`vox_chat_*` are never denied by that function, so
///    they always survive this step regardless of the active skill).
/// 4. Name-prefix exclusion — drops any tool whose name starts with one of
///    `ctx.exclude_name_prefixes` (no-op if empty).
/// 5. Pin hoist — moves any in-lane survivor named in `ctx.pin_names` to the
///    front, preserving registry order (no-op if empty).
/// 6. Relevance — the remaining in-lane survivors are ordered by
///    `score_entry` over `turn_terms` of `ctx.query`, best first. Ties and
///    a missing query keep registry order. Up to [`MAX_OFF_LANE_RELEVANT`]
///    read-only tools outside `ctx.lanes` whose name matches a turn term join
///    that ranking.
/// 7. Cap — truncates to the first `ctx.max_tools` survivors.
///
/// Filters, the pin hoist, and the ranking all run BEFORE the cap: excluded
/// tools never consume a cap slot, and pinned tools are always inside it.
#[must_use]
pub fn select_tools_for_turn(
    registry: &'static [McpToolRegistryEntry],
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
) -> Vec<&'static McpToolRegistryEntry> {
    let candidates: Vec<_> = registry
        .iter()
        .filter(|entry| admissible(skill_registry, ctx, entry))
        .collect();
    let pinned: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|entry| ctx.pin_names.contains(&entry.name) && ctx.lane_allowed(entry.product_lane))
        .collect();
    let terms = ctx.query.as_deref().map(turn_terms).unwrap_or_default();
    let mut ranked: Vec<(u32, &'static McpToolRegistryEntry)> = Vec::new();
    let mut off_lane: Vec<(u32, &'static McpToolRegistryEntry)> = Vec::new();
    for entry in candidates
        .iter()
        .copied()
        .filter(|entry| !ctx.pin_names.contains(&entry.name))
    {
        let score = score_entry(&terms, entry);
        if ctx.lane_allowed(entry.product_lane) {
            ranked.push((score, entry));
        } else if score >= OFF_LANE_MIN_SCORE
            && entry.side_effect_class == SideEffectClass::ReadOnly
        {
            off_lane.push((score, entry));
        }
    }
    off_lane.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    off_lane.truncate(MAX_OFF_LANE_RELEVANT);
    ranked.extend(off_lane);
    // `sort_by_key` is stable, so equal scores stay in registry order.
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    pinned
        .into_iter()
        .chain(ranked.into_iter().map(|(_, entry)| entry))
        .take(ctx.max_tools)
        .collect()
}

/// Whether a tool name is acceptable on a provider wire (`[A-Za-z0-9_-]{1,128}`).
/// One bad name fails the entire request, so such tools are never offered.
fn is_wire_safe_name(name: &str) -> bool {
    (1..=128).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Every filter except lanes and the cap.
fn admissible(
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
    entry: &McpToolRegistryEntry,
) -> bool {
    is_wire_safe_name(entry.name)
        && !crate::capture_exempt::is_exempt(entry.name)
        && (!ctx.is_read_only() || entry.http_read_role_eligible)
        && check_skill_tool_permission(skill_registry, ctx.active_skill_id.as_deref(), entry.name)
            .is_none()
        && !ctx
            .exclude_name_prefixes
            .iter()
            .any(|prefix| entry.name.starts_with(prefix))
}

/// Compact default tool-schema budget when spoke-conditioned BM25 + intent ranking is active (`SOTA-TOOLS-03`).
/// Reduces prompt tool-schema overhead by 50% compared to [`DEFAULT_MAX_TOOLS`] (40 -> 20) while
/// surfacing 100% of late-alphabet spoke priority tools.
pub const DEFAULT_RANKED_MAX_TOOLS: usize = 20;

/// Canonical high-signal MCP tools for each [`vox_corpus::training::contract::OrganicSpokeKind`] (`SOTA-TOOLS-02`).
#[must_use]
pub fn spoke_priority_tools(
    spoke: vox_corpus::training::contract::OrganicSpokeKind,
) -> &'static [&'static str] {
    use vox_corpus::training::contract::OrganicSpokeKind;
    match spoke {
        OrganicSpokeKind::VoxLang => &[
            "vox_apply_structured_edit",
            "vox_validate_file",
            "vox_validate_source",
            "vox_check",
            "vox_check_workspace",
            "vox_repo_query_file",
            "vox_git_status",
        ],
        OrganicSpokeKind::RustWorkspace => &[
            "vox_apply_structured_edit",
            "vox_run_tests",
            "vox_check_workspace",
            "vox_repo_query_file",
            "vox_repo_query_text",
            "vox_validate_file",
            "vox_git_status",
            "vox_terminal_exec",
            "vox_terminal_read",
        ],
        OrganicSpokeKind::StructuredShell => &[
            "vox_terminal_exec",
            "vox_terminal_read",
            "vox_terminal_send_input",
            "vox_terminal_sessions",
            "vox_repo_status",
            "vox_repo_query_file",
            "vox_repo_query_text",
            "vox_check_workspace",
            "vox_git_status",
        ],
        OrganicSpokeKind::McpToolChain => &[
            "vox_kb_search",
            "vox_search_query",
            "vox_validate_file",
            "vox_validate_mermaid",
            "vox_repo_status",
            "vox_skill_search",
            "vox_git_status",
        ],
        OrganicSpokeKind::AgentHarness => &[
            "vox_apply_structured_edit",
            "vox_spawn_agent",
            "vox_submit_task",
            "vox_task_status",
            "vox_verify_task_claims",
            "vox_repo_status",
            "vox_git_status",
            "vox_terminal_exec",
            "vox_terminal_read",
        ],
        OrganicSpokeKind::SpeechToCode => &[
            "vox_apply_structured_edit",
            "vox_validate_source",
            "vox_validate_file",
            "vox_check",
            "vox_repo_query_file",
            "vox_git_status",
        ],
        OrganicSpokeKind::PopuliMesh => &[
            "vox_populi_local_status",
            "vox_spawn_agent",
            "vox_submit_task",
            "vox_task_status",
            "vox_orchestrator_status",
            "vox_git_status",
        ],
        OrganicSpokeKind::SkillCreation => &[
            "vox_apply_structured_edit",
            "vox_skill_search",
            "vox_skill_list",
            "vox_skill_info",
            "vox_skill_parse",
            "vox_skill_use",
            "vox_validate_file",
            "vox_git_status",
        ],
    }
}

/// Core daily-driver tools that receive a baseline relevance boost so generic greetings ("hi")
/// still include git status, delegation, skill activation, and validation tools.
const CORE_DAILY_DRIVER_TOOLS: &[&str] = &[
    "vox_apply_structured_edit",
    "vox_answer_question",
    "vox_resolve_approval",
    "vox_git_status",
    "vox_skill_use",
    "vox_skill_list",
    "vox_skill_search",
    "vox_spawn_agent",
    "vox_submit_task",
    "vox_task_status",
    "vox_terminal_exec",
    "vox_terminal_read",
    "vox_validate_file",
    "vox_validate_mermaid",
    "vox_kb_search",
    "vox_repo_status",
    "vox_deep_research",
    "vox_verify_task_claims",
];

/// Neutral polyglot core priority tools surfaced when a turn targets a foreign-language or
/// general workspace with no specific Vox spoke match (`HARNESS-03`).
pub const POLYGLOT_CORE_PRIORITY_TOOLS: &[&str] = &[
    "vox_apply_structured_edit",
    "vox_repo_query_file",
    "vox_repo_query_text",
    "vox_run_tests",
    "vox_terminal_exec",
    "vox_terminal_read",
    "vox_git_status",
    "vox_repo_status",
];

/// Score a candidate [`McpToolRegistryEntry`] for a user turn using spoke priority, explicit pins,
/// exact identifier mention, and lexical BM25-style token overlap (`SOTA-TOOLS-01`, `SOTA-WRITE-PRIORITY-01..02`).
#[must_use]
pub fn score_tool_relevance_for_turn(
    entry: &McpToolRegistryEntry,
    user_prompt: &str,
    spoke: vox_corpus::training::contract::OrganicSpokeKind,
    is_pinned: bool,
) -> i32 {
    score_tool_relevance_for_turn_with_context(entry, user_prompt, Some(spoke), is_pinned)
}

/// Workspace-context-aware tool relevance scorer (`HARNESS-03`).
///
/// When `spoke` is `None` (foreign-language or general neutral turn), prioritizes
/// [`POLYGLOT_CORE_PRIORITY_TOOLS`] instead of `.vox`-compiler tools.
#[must_use]
pub fn score_tool_relevance_for_turn_with_context(
    entry: &McpToolRegistryEntry,
    user_prompt: &str,
    spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
    is_pinned: bool,
) -> i32 {
    let mut score = 0i32;
    if is_pinned {
        score += 1_000;
    }
    let priority_set = spoke
        .map(spoke_priority_tools)
        .unwrap_or(POLYGLOT_CORE_PRIORITY_TOOLS);
    if priority_set.contains(&entry.name) {
        score += 220;
    }
    if CORE_DAILY_DRIVER_TOOLS.contains(&entry.name) {
        score += 50;
    }

    let prompt_lower = user_prompt.to_ascii_lowercase();
    let name_lower = entry.name.to_ascii_lowercase();
    let desc_lower = entry.description.to_ascii_lowercase();

    if prompt_lower.contains(&name_lower) {
        score += 300;
    }

    let mut has_mutation_intent = false;
    for raw_tok in prompt_lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if matches!(
            raw_tok,
            "fix"
                | "add"
                | "create"
                | "update"
                | "implement"
                | "refactor"
                | "write"
                | "patch"
                | "replace"
                | "modify"
        ) {
            has_mutation_intent = true;
        }
        if raw_tok.len() < 3
            || matches!(
                raw_tok,
                "the" | "and" | "for" | "with" | "that" | "this" | "can" | "you" | "how" | "what"
            )
        {
            continue;
        }
        if name_lower.contains(raw_tok) {
            score += 40;
        }
        if desc_lower.contains(raw_tok) {
            score += 15;
        }
    }

    if has_mutation_intent
        && matches!(
            entry.name,
            "vox_apply_structured_edit" | "vox_generate_code" | "vox_repo_query_file"
        )
    {
        // Only boost `vox_generate_code` (.vox generator) when the turn is explicitly VoxLang/SpeechToCode.
        if entry.name != "vox_generate_code"
            || matches!(
                spoke,
                Some(
                    vox_corpus::training::contract::OrganicSpokeKind::VoxLang
                        | vox_corpus::training::contract::OrganicSpokeKind::SpeechToCode
                )
            )
        {
            score += 120;
        }
    }

    score
}

/// Spoke-conditioned, relevance-ranked tool selector (`SOTA-TOOLS-01..04`).
///
/// Replaces blind alphabetical `.take(max_tools)` truncation with deterministic spoke + lexical
/// relevance ranking so late-alphabet tools (`vox_validate_file`, `vox_kb_search`, `vox_repo_status`,
/// `vox_skill_search`, `vox_spawn_agent`) are always surfaced when needed, while allowing callers
/// to use a smaller `max_tools` window (`DEFAULT_RANKED_MAX_TOOLS = 20`) to save ~50% schema tokens.
#[must_use]
pub fn select_tools_for_turn_ranked(
    registry: &'static [McpToolRegistryEntry],
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
    user_prompt: &str,
    prior_spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
) -> (
    Vec<&'static McpToolRegistryEntry>,
    vox_corpus::training::contract::OrganicSpokeKind,
    vox_orchestrator::models::ConversationalTurnMode,
) {
    let (selected, classified_opt, turn_mode) = select_tools_for_turn_ranked_with_context(
        registry,
        skill_registry,
        ctx,
        user_prompt,
        prior_spoke,
        None,
    );
    (
        selected,
        classified_opt.unwrap_or(vox_corpus::training::contract::OrganicSpokeKind::VoxLang),
        turn_mode,
    )
}

/// Workspace-context-aware spoke-conditioned tool selector (`HARNESS-03`).
///
/// When `workspace_ctx` is `Some`, routes turn classification through
/// [`vox_orchestrator::models::ModelRegistry::score_conversational_turn_with_context`] so foreign
/// or general workspaces never default to `VoxLang` or prioritize `.vox`-only compiler tools.
#[must_use]
pub fn select_tools_for_turn_ranked_with_context(
    registry: &'static [McpToolRegistryEntry],
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
    user_prompt: &str,
    prior_spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
    workspace_ctx: Option<&vox_orchestrator::mode::ResolvedWorkspaceContext>,
) -> (
    Vec<&'static McpToolRegistryEntry>,
    Option<vox_corpus::training::contract::OrganicSpokeKind>,
    vox_orchestrator::models::ConversationalTurnMode,
) {
    let (classified_spoke, turn_mode) = if let Some(ws_ctx) = workspace_ctx {
        let (spoke_opt, _score, _runner_up, _ru_score, _signals, mode, _used_ctx) =
            vox_orchestrator::models::ModelRegistry::score_conversational_turn_with_context(
                user_prompt,
                prior_spoke,
                ws_ctx,
            );
        (spoke_opt, mode)
    } else {
        let (spoke, _score, _runner_up, _ru_score, _signals, mode, _used_ctx) =
            vox_orchestrator::models::ModelRegistry::score_conversational_turn_across_spokes(
                user_prompt,
                prior_spoke,
            );
        (Some(spoke), mode)
    };
    let priority_set = classified_spoke
        .map(spoke_priority_tools)
        .unwrap_or(POLYGLOT_CORE_PRIORITY_TOOLS);

    let mut scored: Vec<(i32, usize, &'static McpToolRegistryEntry)> = registry
        .iter()
        .enumerate()
        .filter(|(_, entry)| admissible(skill_registry, ctx, entry))
        .filter(|(_, entry)| {
            ctx.lane_allowed(entry.product_lane)
                || ctx.pin_names.contains(&entry.name)
                || ((priority_set.contains(&entry.name)
                    || CORE_DAILY_DRIVER_TOOLS.contains(&entry.name))
                    && entry.side_effect_class == SideEffectClass::ReadOnly)
        })
        .map(|(idx, entry)| {
            let is_pinned = ctx.pin_names.contains(&entry.name);
            let rel = score_tool_relevance_for_turn_with_context(
                entry,
                user_prompt,
                classified_spoke,
                is_pinned,
            );
            (rel, idx, entry)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    let selected = scored
        .into_iter()
        .take(ctx.max_tools)
        .map(|(_, _, entry)| entry)
        .collect();

    (selected, classified_spoke, turn_mode)
}
/// Maximum number of immutable core tools locked on turn 1 (`TRIAGE-04`).
pub const KV_MONOTONIC_CORE_CAP: usize = 6;

/// Maximum number of overflow tools appended monotonically on later turns (`TRIAGE-04`).
pub const KV_MONOTONIC_OVERFLOW_CAP: usize = 4;

/// Maximum total active tools (`core + overflow`) in [`SessionMonotonicToolShortlist`] (`TRIAGE-04`).
pub const KV_MONOTONIC_TOTAL_CAP: usize = KV_MONOTONIC_CORE_CAP + KV_MONOTONIC_OVERFLOW_CAP;

/// Monotonic session tool shortlist preserving a KV-cache-safe prefix across turns (`TRIAGE-04`).
///
/// Turn 1 locks the top `<= 6` ranked tools as immutable `core` at index 0. Subsequent turns
/// never reorder or evict `core` or previously appended `overflow` tools; they only append new
/// top-ranked non-core tools to `overflow` (up to 4 overflow tools, total active `<= 10`).
#[derive(Debug, Clone, Default)]
pub struct SessionMonotonicToolShortlist {
    pub core: Vec<&'static McpToolRegistryEntry>,
    pub overflow: Vec<&'static McpToolRegistryEntry>,
    last_lanes: Option<Vec<&'static str>>,
}

impl SessionMonotonicToolShortlist {
    /// Construct an empty monotonic session shortlist.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Active tools in strictly monotonic prefix order (`core` followed by `overflow`).
    #[must_use]
    pub fn active_tools(&self) -> Vec<&'static McpToolRegistryEntry> {
        let mut out = Vec::with_capacity(self.core.len() + self.overflow.len());
        out.extend_from_slice(&self.core);
        out.extend_from_slice(&self.overflow);
        out
    }

    /// Total number of active tools (`core + overflow`).
    #[must_use]
    pub fn len(&self) -> usize {
        self.core.len() + self.overflow.len()
    }

    /// True when neither `core` nor `overflow` contains any tools.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.core.is_empty() && self.overflow.is_empty()
    }
}

/// Select tools across turns while keeping the KV-cache tool prefix strictly monotonic (`TRIAGE-04`).
///
/// - On the first turn (`shortlist.core.is_empty()`), locks up to `6` top-ranked tools from
///   [`select_tools_for_turn_ranked`] into `shortlist.core`.
/// - On later turns, leaves `shortlist.core` and existing `shortlist.overflow` intact and appends
///   newly ranked non-core tools into `shortlist.overflow` (up to `4` overflow, `<= 10` total).
#[must_use]
pub fn select_tools_for_turn_kv_monotonic(
    shortlist: &mut SessionMonotonicToolShortlist,
    registry: &'static [McpToolRegistryEntry],
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
    user_prompt: &str,
    prior_spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
) -> (
    Vec<&'static McpToolRegistryEntry>,
    vox_corpus::training::contract::OrganicSpokeKind,
    vox_orchestrator::models::ConversationalTurnMode,
) {
    let (active, classified_opt, turn_mode) = select_tools_for_turn_kv_monotonic_with_context(
        shortlist,
        registry,
        skill_registry,
        ctx,
        user_prompt,
        prior_spoke,
        None,
    );
    (
        active,
        classified_opt.unwrap_or(vox_corpus::training::contract::OrganicSpokeKind::VoxLang),
        turn_mode,
    )
}

/// Workspace-context-aware monotonic KV-prefix tool selector (`HARNESS-03`, `TRIAGE-04`).
#[must_use]
pub fn select_tools_for_turn_kv_monotonic_with_context(
    shortlist: &mut SessionMonotonicToolShortlist,
    registry: &'static [McpToolRegistryEntry],
    skill_registry: &SkillRegistry,
    ctx: &TurnContext,
    user_prompt: &str,
    prior_spoke: Option<vox_corpus::training::contract::OrganicSpokeKind>,
    workspace_ctx: Option<&vox_orchestrator::mode::ResolvedWorkspaceContext>,
) -> (
    Vec<&'static McpToolRegistryEntry>,
    Option<vox_corpus::training::contract::OrganicSpokeKind>,
    vox_orchestrator::models::ConversationalTurnMode,
) {
    let (ranked, classified_spoke, turn_mode) = select_tools_for_turn_ranked_with_context(
        registry,
        skill_registry,
        ctx,
        user_prompt,
        prior_spoke,
        workspace_ctx,
    );

    let lanes_changed = shortlist.last_lanes.as_ref() != Some(&ctx.lanes);
    let keep_existing = |entry: &&'static McpToolRegistryEntry| -> bool {
        if !admissible(skill_registry, ctx, entry) {
            return false;
        }
        if ctx.lane_allowed(entry.product_lane) || ctx.pin_names.contains(&entry.name) {
            return true;
        }
        // Preserve previously admitted read-only off-lane tools only while `ctx.lanes`
        // has not changed (maintaining byte-identical KV prefixes across spoke switches).
        !lanes_changed && entry.side_effect_class == SideEffectClass::ReadOnly
    };
    shortlist.core.retain(keep_existing);
    shortlist.overflow.retain(keep_existing);
    shortlist.last_lanes = Some(ctx.lanes.clone());

    let total_cap = KV_MONOTONIC_TOTAL_CAP.min(ctx.max_tools);
    let core_cap = KV_MONOTONIC_CORE_CAP.min(total_cap);
    shortlist.core.truncate(core_cap);
    let max_overflow =
        KV_MONOTONIC_OVERFLOW_CAP.min(total_cap.saturating_sub(shortlist.core.len()));
    shortlist.overflow.truncate(max_overflow);

    let already_in_shortlist = |core: &[&'static McpToolRegistryEntry],
                                overflow: &[&'static McpToolRegistryEntry],
                                name: &str| {
        core.iter().any(|e| e.name == name) || overflow.iter().any(|e| e.name == name)
    };

    if shortlist.core.is_empty() {
        for entry in &ranked {
            if shortlist.core.len() >= core_cap {
                break;
            }
            if !shortlist.core.iter().any(|e| e.name == entry.name) {
                shortlist.core.push(*entry);
            }
        }
        for entry in &ranked {
            if shortlist.overflow.len() >= max_overflow {
                break;
            }
            if ctx.pin_names.contains(&entry.name)
                && !already_in_shortlist(&shortlist.core, &shortlist.overflow, entry.name)
            {
                shortlist.overflow.push(*entry);
            }
        }
    } else {
        let unplaced_pins: Vec<&'static McpToolRegistryEntry> = ranked
            .iter()
            .copied()
            .filter(|entry| {
                ctx.pin_names.contains(&entry.name)
                    && !already_in_shortlist(&shortlist.core, &shortlist.overflow, entry.name)
            })
            .collect();

        // Make room in overflow for newly pinned tools by evicting trailing non-pinned overflow entries.
        let free_overflow = max_overflow.saturating_sub(shortlist.overflow.len());
        let need_evict = unplaced_pins.len().saturating_sub(free_overflow);
        if need_evict > 0 {
            let mut evicted = 0usize;
            let mut idx = shortlist.overflow.len();
            while idx > 0 && evicted < need_evict {
                idx -= 1;
                if !ctx.pin_names.contains(&shortlist.overflow[idx].name) {
                    shortlist.overflow.remove(idx);
                    evicted += 1;
                }
            }
        }

        for entry in unplaced_pins {
            if shortlist.overflow.len() >= max_overflow {
                break;
            }
            if !already_in_shortlist(&shortlist.core, &shortlist.overflow, entry.name) {
                shortlist.overflow.push(entry);
            }
        }

        for entry in ranked {
            if shortlist.overflow.len() >= max_overflow {
                break;
            }
            if !already_in_shortlist(&shortlist.core, &shortlist.overflow, entry.name) {
                shortlist.overflow.push(entry);
            }
        }
    }

    let mut active = shortlist.active_tools();
    active.truncate(ctx.max_tools);
    (active, classified_spoke, turn_mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use vox_mcp_registry::TOOL_REGISTRY;
    use vox_plugin_api::skill::LoadedSkill;
    use vox_skills::{SkillManifest, new_registry_arc};

    fn install_restrictive_skill(reg: &SkillRegistry) {
        reg.install(LoadedSkill {
            plugin_id: "narrow-skill".to_string(),
            format_version: 1,
            manifest: SkillManifest {
                id: "narrow-skill".to_string(),
                name: "narrow-skill".to_string(),
                version: "1.0.0".to_string(),
                description: "only allows one domain tool".to_string(),
                tools: vec!["vox_git_status".to_string()],
                ..Default::default()
            },
            body: String::new(),
            exposed_tools: vec!["vox_git_status".to_string()],
        });
    }

    #[test]
    fn default_context_on_real_registry_is_nonempty_and_capped() {
        let reg = new_registry_arc();
        let ctx = TurnContext::default();
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert!(!selected.is_empty());
        assert!(selected.len() <= ctx.max_tools);
    }

    #[test]
    fn prediction_tools_are_never_admissible_nor_offered_to_the_chat_model() {
        let reg = new_registry_arc();
        let ctx = TurnContext::default();
        let base =
            *vox_mcp_registry::registry_entry("vox_chat_stream_cancel").expect("sibling row");
        assert!(
            admissible(&reg, &ctx, &base),
            "control: a normal tool is admissible"
        );
        let mut rows = vec![base];
        for name in crate::capture_exempt::CAPTURE_EXEMPT_TOOLS {
            let entry = McpToolRegistryEntry { name, ..base };
            assert!(
                !admissible(&reg, &ctx, &entry),
                "{name} must not be admissible"
            );
            rows.push(entry);
        }
        let rows: &'static [McpToolRegistryEntry] = Box::leak(rows.into_boxed_slice());
        let prompt = "predict my next prompt and complete the ghost text";
        let (ranked, _, _) = select_tools_for_turn_ranked(rows, &reg, &ctx, prompt, None);
        let plain = select_tools_for_turn(rows, &reg, &ctx);
        for sel in [ranked, plain] {
            assert!(
                sel.iter().any(|e| e.name == base.name),
                "control row is offered"
            );
            assert!(
                sel.iter()
                    .all(|e| !crate::capture_exempt::is_exempt(e.name))
            );
        }
    }

    #[test]
    fn read_only_mode_keeps_only_http_read_role_eligible_tools() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            permission_mode: Some(READ_ONLY_PERMISSION_MODE.to_string()),
            lanes: vec![],
            active_skill_id: None,
            max_tools: TOOL_REGISTRY.len(),
            exclude_name_prefixes: vec![],
            pin_names: vec![],
            query: None,
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert!(!selected.is_empty());
        assert!(selected.iter().all(|t| t.http_read_role_eligible));
    }

    #[test]
    fn lane_filter_excludes_tools_outside_requested_lanes() {
        let reg = new_registry_arc();
        let allowed: HashSet<&'static str> = ["data", "interop"].into_iter().collect();
        let ctx = TurnContext {
            permission_mode: None,
            lanes: allowed.iter().copied().collect(),
            active_skill_id: None,
            max_tools: TOOL_REGISTRY.len(),
            exclude_name_prefixes: vec![],
            pin_names: vec![],
            query: None,
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert!(!selected.is_empty());
        assert!(selected.iter().all(|t| allowed.contains(t.product_lane)));
        // Sanity: the registry does contain tools outside {data, interop}
        // (e.g. ai/app/platform/workflow lanes), so this filter is doing real work.
        assert!(
            TOOL_REGISTRY
                .iter()
                .any(|t| !allowed.contains(t.product_lane))
        );
    }

    #[test]
    fn active_skill_allowlist_shrinks_the_selected_set() {
        let reg = new_registry_arc();
        install_restrictive_skill(&reg);
        let ctx_no_skill = TurnContext {
            permission_mode: None,
            lanes: vec![],
            active_skill_id: None,
            max_tools: TOOL_REGISTRY.len(),
            exclude_name_prefixes: vec![],
            pin_names: vec![],
            query: None,
        };
        let ctx_with_skill = TurnContext {
            active_skill_id: Some("narrow-skill".to_string()),
            ..ctx_no_skill.clone()
        };
        let without_skill = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx_no_skill);
        let with_skill = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx_with_skill);
        assert!(with_skill.len() < without_skill.len());
    }

    #[test]
    fn skill_infrastructure_tools_survive_restrictive_active_skill() {
        let reg = new_registry_arc();
        install_restrictive_skill(&reg);
        let ctx = TurnContext {
            permission_mode: None,
            lanes: vec![],
            active_skill_id: Some("narrow-skill".to_string()),
            max_tools: TOOL_REGISTRY.len(),
            exclude_name_prefixes: vec![],
            pin_names: vec![],
            query: None,
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        let selected_names: HashSet<&str> = selected.iter().map(|t| t.name).collect();
        for infra in ["vox_skill_list", "vox_skill_search"] {
            if TOOL_REGISTRY.iter().any(|t| t.name == infra) {
                assert!(
                    selected_names.contains(infra),
                    "expected skill-infrastructure tool {infra} to survive the active-skill filter"
                );
            }
        }
        for name in TOOL_REGISTRY.iter().map(|t| t.name) {
            if name.starts_with("vox_chat_") {
                assert!(
                    selected_names.contains(name),
                    "expected vox_chat_* tool {name} to survive the active-skill filter"
                );
            }
        }
    }

    /// Regression: an excluded prefix (e.g. `vox_chat_*` in the agent loop) must
    /// not consume a cap slot. Before the fix, excluding `vox_chat_*` happened
    /// AFTER `select_tools_for_turn`'s `.take(max_tools)`, so any `vox_chat_*`
    /// entries within the first `max_tools` registry-order entries would occupy a
    /// slot and then be discarded by the caller's post-filter — leaving turns
    /// with fewer than `max_tools` usable tools and potentially pushing a
    /// genuinely useful tool just past the cap boundary out of reach. Now the
    /// exclusion runs inside `select_tools_for_turn`, before the cap, so the
    /// full `max_tools` budget is always spent on genuinely-usable tools (up to
    /// however many survive every other filter).
    #[test]
    fn excluded_prefix_does_not_consume_a_cap_slot() {
        let reg = new_registry_arc();

        // Sanity: the real registry does contain vox_chat_* entries within
        // registry order, so this test exercises the bug it targets.
        assert!(
            TOOL_REGISTRY
                .iter()
                .any(|t| t.name.starts_with("vox_chat_")),
            "test assumption: TOOL_REGISTRY must contain at least one vox_chat_* tool"
        );

        // A small cap chosen so that, in plain registry order without exclusion,
        // at least one vox_chat_* tool would land inside the cap window (proving
        // the old post-filter bug would have shrunk the result below the cap).
        let small_cap = TOOL_REGISTRY
            .iter()
            .position(|t| t.name.starts_with("vox_chat_"))
            .map(|idx| idx + 1)
            .unwrap_or(TOOL_REGISTRY.len())
            .max(1);

        let ctx = TurnContext {
            permission_mode: None,
            lanes: vec![],
            active_skill_id: None,
            max_tools: small_cap,
            exclude_name_prefixes: vec!["vox_chat_"],
            pin_names: vec![],
            query: None,
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);

        assert!(
            selected.iter().all(|t| !t.name.starts_with("vox_chat_")),
            "excluded vox_chat_* tools must never appear in the result"
        );
        assert_eq!(
            selected.len(),
            small_cap,
            "the cap slot vacated by an excluded tool must be backfilled by the \
             next genuinely-usable tool, not left empty — got {} of {small_cap} \
             expected usable tools",
            selected.len()
        );
    }

    /// The three delegation tools the chat agent loop pins.
    const DELEGATION_TOOLS: [&str; 3] = ["vox_spawn_agent", "vox_submit_task", "vox_task_status"];

    /// Regression for the reachability bug this pin hatch exists to fix: on a
    /// default chat turn (`ai`+`app` lanes, cap 40) registry order is
    /// alphabetical, so `vox_spawn_agent` sat at candidate index ~166 of ~188
    /// and was never offered. Fails without `pin_names`.
    #[test]
    fn default_chat_turn_offers_the_delegation_tools_when_pinned() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            pin_names: DELEGATION_TOOLS.to_vec(),
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        let names: HashSet<&str> = selected.iter().map(|t| t.name).collect();
        for tool in DELEGATION_TOOLS {
            assert!(
                names.contains(tool),
                "pinned delegation tool {tool} missing from a default chat turn's \
                 offered set ({} tools)",
                selected.len()
            );
        }
    }

    #[test]
    fn pinning_does_not_exceed_the_cap() {
        let reg = new_registry_arc();
        let unpinned = select_tools_for_turn(TOOL_REGISTRY, &reg, &TurnContext::default());
        let ctx = TurnContext {
            pin_names: DELEGATION_TOOLS.to_vec(),
            ..TurnContext::default()
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert_eq!(selected.len(), unpinned.len());
        assert_eq!(selected.len(), ctx.max_tools);
    }

    #[test]
    fn pinning_a_tool_already_inside_the_cap_does_not_duplicate_it() {
        let reg = new_registry_arc();
        let base = select_tools_for_turn(TOOL_REGISTRY, &reg, &TurnContext::default());
        let already_in = base[0].name;
        let ctx = TurnContext {
            pin_names: vec![already_in],
            ..TurnContext::default()
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert_eq!(
            selected.iter().filter(|t| t.name == already_in).count(),
            1,
            "pinned tool {already_in} appeared more than once"
        );
        assert_eq!(selected.len(), base.len());
    }

    #[test]
    fn pinning_is_applied_before_the_cap() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            max_tools: 1,
            pin_names: vec!["vox_spawn_agent"],
            ..TurnContext::default()
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].name, "vox_spawn_agent");
    }

    /// The bug itself, pinned down so it cannot silently return.
    ///
    /// Without `pin_names`, a default chat turn's alphabetical truncation drops
    /// every delegation tool — which is why `run_agent_turn` pins them. If this
    /// ever starts failing it means the cap, the registry order, or the
    /// candidate count changed enough to make the pin redundant: verify that,
    /// then delete this test and the pin together. It is a canary for *why* the
    /// pin exists, not a requirement that the truncation stay broken.
    #[test]
    fn unpinned_chat_turn_cannot_reach_the_delegation_tools() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx);
        let names: HashSet<&str> = selected.iter().map(|t| t.name).collect();
        for tool in DELEGATION_TOOLS {
            assert!(
                !names.contains(tool),
                "{tool} is now reachable unpinned — the alphabetical-truncation \
                 bug the pin works around may be gone; re-verify before removing \
                 the pin (offered set was {} tools)",
                selected.len()
            );
        }
    }

    #[test]
    fn delegation_tools_survive_a_restrictive_active_skill() {
        let reg = new_registry_arc();
        install_restrictive_skill(&reg);
        let ctx = TurnContext {
            active_skill_id: Some("narrow-skill".to_string()),
            pin_names: DELEGATION_TOOLS.to_vec(),
            ..TurnContext::default()
        };
        let names: HashSet<&str> = select_tools_for_turn(TOOL_REGISTRY, &reg, &ctx)
            .iter()
            .map(|t| t.name)
            .collect();
        for tool in DELEGATION_TOOLS {
            assert!(names.contains(tool), "{tool} removed by the active skill");
        }
    }

    #[test]
    fn ranked_tool_selection_recalls_late_alphabet_tools_across_all_eight_spokes_at_half_cap() {
        use vox_corpus::training::contract::OrganicSpokeKind;

        let reg = new_registry_arc();
        let unpinned_ctx = TurnContext {
            max_tools: DEFAULT_RANKED_MAX_TOOLS, // 20 tools (50% reduction vs 40)
            exclude_name_prefixes: vec!["vox_chat_"],
            pin_names: vec![],
            ..TurnContext::default()
        };

        let cases: [(&str, OrganicSpokeKind, &str); 8] = [
            (
                "Hey! Can you help me plan out the steps we should take first?",
                OrganicSpokeKind::AgentHarness,
                "vox_spawn_agent",
            ),
            (
                "Before we write code, can you check the knowledge base to see if @island is supported?",
                OrganicSpokeKind::McpToolChain,
                "vox_kb_search",
            ),
            (
                "Can you check what example .vox files are in the examples/golden folder and how big they are?",
                OrganicSpokeKind::StructuredShell,
                "vox_repo_status",
            ),
            (
                "I'm dictating this on my phone: um define actor build monitor on record count int to int",
                OrganicSpokeKind::SpeechToCode,
                "vox_validate_source",
            ),
            (
                "In that .vox file, can you add a TelemetryRow table and a record_sample workflow?",
                OrganicSpokeKind::VoxLang,
                "vox_validate_file",
            ),
            (
                "Now we need a fast Rust helper function sliding_window_max over a slice of numbers.",
                OrganicSpokeKind::RustWorkspace,
                "vox_run_tests",
            ),
            (
                "Let's save what we just built as a reusable skill so the rest of the team and other agents can use it.",
                OrganicSpokeKind::SkillCreation,
                "vox_skill_search",
            ),
            (
                "Finally, let's deploy what we just built across 3 GPU worker nodes with 24GB VRAM on our cluster!",
                OrganicSpokeKind::PopuliMesh,
                "vox_populi_local_status",
            ),
        ];

        // Prove baseline alphabetical selector (at 40 tools, unpinned) misses late-alphabet tools
        let alpha_ctx = TurnContext {
            max_tools: DEFAULT_MAX_TOOLS,
            exclude_name_prefixes: vec!["vox_chat_"],
            pin_names: vec![],
            ..TurnContext::default()
        };
        let alpha_selected = select_tools_for_turn(TOOL_REGISTRY, &reg, &alpha_ctx);
        let alpha_names: HashSet<&str> = alpha_selected.iter().map(|t| t.name).collect();
        let mut alpha_hits = 0usize;
        for (_, _, required_tool) in &cases {
            if alpha_names.contains(required_tool) {
                alpha_hits += 1;
            }
        }
        assert_eq!(
            alpha_hits, 0,
            "baseline alphabetical 40-tool cut misses all 8 late-alphabet spoke tools"
        );

        // Prove spoke-ranked selector (at 20 tools, 50% smaller schema payload) hits 8/8 (100% recall)
        for (prompt, expected_spoke, required_tool) in cases {
            let (selected, classified_spoke, _mode) =
                select_tools_for_turn_ranked(TOOL_REGISTRY, &reg, &unpinned_ctx, prompt, None);
            assert_eq!(classified_spoke, expected_spoke);
            assert!(selected.len() <= DEFAULT_RANKED_MAX_TOOLS);
            let names: HashSet<&str> = selected.iter().map(|t| t.name).collect();
            assert!(
                names.contains(required_tool),
                "spoke {:?} ranked selection must include `{required_tool}` within top {} tools (got: {:?})",
                expected_spoke,
                DEFAULT_RANKED_MAX_TOOLS,
                selected.iter().map(|t| t.name).collect::<Vec<_>>()
            );
        }

        // Phase 163 (`SOTA-WRITE-PRIORITY-01..04`): Natural-language mutation prompts without
        // the literal word "edit" must rank `vox_apply_structured_edit` in the primary full-schema tier (`rank < 8`).
        for mutation_prompt in [
            "Fix the lifetime borrow error in crates/vox-orchestrator/src/models/select.rs",
            "Add a /health server route and counter component to src/main.vox",
            "Refactor the SKILL.md frontmatter for our new audit skill",
        ] {
            let (selected, _spoke, _mode) = select_tools_for_turn_ranked(
                TOOL_REGISTRY,
                &reg,
                &unpinned_ctx,
                mutation_prompt,
                None,
            );
            let edit_rank = selected
                .iter()
                .position(|t| t.name == "vox_apply_structured_edit")
                .expect("vox_apply_structured_edit must be included in top 20 tools");
            assert!(
                edit_rank < 8,
                "vox_apply_structured_edit must rank in the primary full-schema tier (< 8) for `{mutation_prompt}`, got rank {edit_rank}"
            );
        }
    }
    fn chat_turn(query: &str) -> TurnContext {
        TurnContext {
            exclude_name_prefixes: vec!["vox_chat_"],
            pin_names: DELEGATION_TOOLS.to_vec(),
            query: Some(query.to_string()),
            ..TurnContext::default()
        }
    }

    fn offered_names(query: &str) -> Vec<&'static str> {
        let reg = new_registry_arc();
        select_tools_for_turn(TOOL_REGISTRY, &reg, &chat_turn(query))
            .iter()
            .map(|t| t.name)
            .collect()
    }

    /// A question about a file must be offered `vox_repo_query_file` (lane
    /// `platform`), which alphabetical truncation of the `ai`/`app` lanes never
    /// reaches.
    #[test]
    fn file_questions_are_offered_a_file_reading_tool() {
        for prompt in [
            "does the file Cargo.toml exist in the repo root?",
            "how many lines are in crates/vox-cli/Cargo.toml?",
            "Use a tool to check whether Cargo.toml exists in the current directory, then report the result.",
            "Use a tool to read Cargo.toml in the current directory and report how many lines it has.",
        ] {
            let names = offered_names(prompt);
            assert!(
                names.contains(&"vox_repo_query_file"),
                "no file-reading tool offered for {prompt:?}: {names:?}"
            );
        }
    }

    #[test]
    fn file_question_selection_keeps_cap_and_pins() {
        let names = offered_names("does the file Cargo.toml exist in the repo root?");
        assert!(names.len() <= DEFAULT_MAX_TOOLS);
        for pin in DELEGATION_TOOLS {
            assert!(names.contains(&pin), "pin {pin} lost: {names:?}");
        }
        assert!(
            names.iter().all(|n| !n.starts_with("vox_chat_")),
            "{names:?}"
        );
    }

    #[test]
    fn relevance_admits_only_a_few_read_only_off_lane_tools() {
        for prompt in [
            "does the file Cargo.toml exist in the repo root?",
            "how many lines are in crates/vox-cli/Cargo.toml?",
            "read the file and the path and the repo and the history and the status",
        ] {
            let names = offered_names(prompt);
            let off_lane: Vec<&McpToolRegistryEntry> = TOOL_REGISTRY
                .iter()
                .filter(|e| names.contains(&e.name))
                .filter(|e| !["ai", "app"].contains(&e.product_lane))
                .filter(|e| !DELEGATION_TOOLS.contains(&e.name))
                .collect();
            assert!(
                off_lane.len() <= MAX_OFF_LANE_RELEVANT,
                "{prompt:?}: {:?}",
                off_lane.iter().map(|e| e.name).collect::<Vec<_>>()
            );
            assert!(
                off_lane
                    .iter()
                    .all(|e| e.side_effect_class == SideEffectClass::ReadOnly),
                "{prompt:?}: {:?}",
                off_lane.iter().map(|e| e.name).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn unrelated_turns_keep_the_plain_lane_selection() {
        let plain = offered_names("");
        for prompt in ["hello", "thanks!", "good morning, how are you?"] {
            assert_eq!(offered_names(prompt), plain, "{prompt:?}");
        }
    }

    #[test]
    fn file_tool_ranks_near_the_front_of_the_offered_set() {
        let names = offered_names("how many lines are in crates/vox-cli/Cargo.toml?");
        let pos = names
            .iter()
            .position(|n| *n == "vox_repo_query_file")
            .expect("offered");
        assert!(pos < DELEGATION_TOOLS.len() + 12, "ranked {pos}: {names:?}");
    }

    #[test]
    fn path_like_turns_do_not_pull_in_graph_path_tools() {
        let names = offered_names("how many lines are in crates/vox-cli/Cargo.toml?");
        assert!(!names.contains(&"vox_search_path"), "{names:?}");
    }

    #[test]
    fn offered_tools_always_have_provider_safe_names() {
        for prompt in [
            "parse the .vox file and show me its AST to inspect the compiler tree",
            "does the file Cargo.toml exist in the repo root?",
            "What is 17 times 23?",
        ] {
            for name in offered_names(prompt) {
                assert!(is_wire_safe_name(name), "{name} offered for {prompt:?}");
            }
        }
    }

    #[test]
    fn terminal_tools_surface_in_ranked_selection_and_respect_plan_read_only_mode() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            max_tools: DEFAULT_RANKED_MAX_TOOLS,
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let (selected, _spoke, _mode) = select_tools_for_turn_ranked(
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "run pwd and inspect the active terminal session output",
            None,
        );
        let names: HashSet<&str> = selected.iter().map(|t| t.name).collect();
        assert!(names.contains("vox_terminal_exec"), "{names:?}");
        assert!(names.contains("vox_terminal_read"), "{names:?}");

        let plan_ctx = TurnContext {
            permission_mode: Some(READ_ONLY_PERMISSION_MODE.to_string()),
            max_tools: 100,
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let (plan_selected, _, _) = select_tools_for_turn_ranked(
            TOOL_REGISTRY,
            &reg,
            &plan_ctx,
            "inspect terminal sessions and output",
            None,
        );
        let plan_names: HashSet<&str> = plan_selected.iter().map(|t| t.name).collect();
        assert!(plan_names.contains("vox_terminal_read"), "{plan_names:?}");
        assert!(
            plan_names.contains("vox_terminal_sessions"),
            "{plan_names:?}"
        );
        assert!(!plan_names.contains("vox_terminal_exec"), "{plan_names:?}");
        assert!(
            !plan_names.contains("vox_terminal_send_input"),
            "{plan_names:?}"
        );
    }

    #[test]
    fn kv_monotonic_shortlist_locks_core_and_preserves_byte_identical_prefix_across_turns() {
        let reg = new_registry_arc();
        let ctx = TurnContext {
            max_tools: DEFAULT_RANKED_MAX_TOOLS,
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let serialize_prefix = |tools: &[&'static McpToolRegistryEntry]| -> Vec<u8> {
            let pairs: Vec<(&str, &str)> = tools.iter().map(|t| (t.name, t.description)).collect();
            serde_json::to_vec(&pairs).expect("serialize tool prefix")
        };

        let mut shortlist = SessionMonotonicToolShortlist::new();

        // Turn 1: RustWorkspace prompt locks <= 6 core tools, 0 overflow
        let (t1_tools, spoke1, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "Fix the borrow checker error in crates/vox-cli/src/main.rs and run tests",
            None,
        );
        assert!(!shortlist.core.is_empty());
        assert!(shortlist.core.len() <= KV_MONOTONIC_CORE_CAP);
        assert!(shortlist.overflow.is_empty());
        assert_eq!(t1_tools.len(), shortlist.core.len());
        let t1_prefix_bytes = serialize_prefix(&t1_tools);

        // Turn 2: Completely different domain (PopuliMesh) appends to overflow, never mutates core
        let (t2_tools, spoke2, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "Check GPU cluster populi node status and orchestrator queue",
            Some(spoke1),
        );
        assert!(shortlist.overflow.len() <= KV_MONOTONIC_OVERFLOW_CAP);
        assert!(t2_tools.len() <= KV_MONOTONIC_TOTAL_CAP);
        assert!(t2_tools.len() >= t1_tools.len());
        assert_eq!(
            serialize_prefix(&t2_tools[..t1_tools.len()]),
            t1_prefix_bytes,
            "turn 1 prefix must remain byte-identical at index 0 on turn 2"
        );
        let t2_prefix_bytes = serialize_prefix(&t2_tools);

        // Turn 3: Another domain (SkillCreation) keeps turn-2 prefix byte-identical and caps at <= 10
        let (t3_tools, _, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "Search the skill registry and parse SKILL.md frontmatter",
            Some(spoke2),
        );
        assert!(shortlist.core.len() <= KV_MONOTONIC_CORE_CAP);
        assert!(shortlist.overflow.len() <= KV_MONOTONIC_OVERFLOW_CAP);
        assert!(t3_tools.len() <= KV_MONOTONIC_TOTAL_CAP);
        assert_eq!(
            serialize_prefix(&t3_tools[..t1_tools.len()]),
            t1_prefix_bytes,
            "turn 1 prefix must remain byte-identical at index 0 on turn 3"
        );
        assert_eq!(
            serialize_prefix(&t3_tools[..t2_tools.len()]),
            t2_prefix_bytes,
            "turn 2 prefix must remain byte-identical on turn 3"
        );

        let unique: HashSet<&str> = t3_tools.iter().map(|t| t.name).collect();
        assert_eq!(unique.len(), t3_tools.len(), "no duplicate tools allowed");
    }

    #[test]
    fn kv_monotonic_shortlist_refilters_on_context_changes_caps_and_pins() {
        let reg = new_registry_arc();
        install_restrictive_skill(&reg);
        let mut shortlist = SessionMonotonicToolShortlist::new();

        let turn1_ctx = TurnContext {
            max_tools: DEFAULT_RANKED_MAX_TOOLS,
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let (t1, _, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &turn1_ctx,
            "Fix crates/vox-cli/src/main.rs and run tests",
            None,
        );
        assert!(t1.iter().any(|e| !e.http_read_role_eligible));

        // Turn 2 switches to read-only ("plan") and narrows max_tools to 3: must evict non-read-only tools and truncate to 3.
        let turn2_ctx = TurnContext {
            permission_mode: Some(READ_ONLY_PERMISSION_MODE.to_string()),
            max_tools: 3,
            exclude_name_prefixes: vec!["vox_chat_"],
            ..TurnContext::default()
        };
        let (t2, _, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &turn2_ctx,
            "Check status",
            None,
        );
        assert!(t2.len() <= 3);
        assert!(t2.iter().all(|e| e.http_read_role_eligible));

        // Turn 3 pins an admissible tool and changes lanes: non-ReadOnly off-lane tools are evicted and pin is included.
        let turn3_ctx = TurnContext {
            lanes: vec!["data"],
            pin_names: vec!["vox_git_status"],
            max_tools: 5,
            ..TurnContext::default()
        };
        let (t3, _, _) = select_tools_for_turn_kv_monotonic(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &turn3_ctx,
            "Check data",
            None,
        );
        assert!(t3.len() <= 5);
        assert!(t3.iter().any(|e| e.name == "vox_git_status"));
        assert!(!t3.iter().any(|e| e.name == "vox_apply_structured_edit"));
        assert!(
            t3.iter().all(|e| {
                e.product_lane == "data"
                    || e.name == "vox_git_status"
                    || e.side_effect_class == SideEffectClass::ReadOnly
            }),
            "unexpected non-ReadOnly off-lane tool in t3: {:?}",
            t3.iter()
                .map(|e| (e.name, e.product_lane, e.side_effect_class))
                .collect::<Vec<_>>()
        );

        // Off-lane CORE_DAILY_DRIVER_TOOLS must not bypass non-empty lanes if non-ReadOnly unless pinned.
        let data_ctx = TurnContext {
            lanes: vec!["data"],
            max_tools: 40,
            ..TurnContext::default()
        };
        let (ranked_data, _, _) =
            select_tools_for_turn_ranked(TOOL_REGISTRY, &reg, &data_ctx, "hi", None);
        assert!(
            !ranked_data
                .iter()
                .any(|e| e.name == "vox_apply_structured_edit"),
            "non-ReadOnly CORE_DAILY_DRIVER_TOOLS must not leak off-lane"
        );
    }

    #[test]
    fn context_aware_tool_selection_uses_polyglot_core_on_foreign_python_repo() {
        use vox_orchestrator::mode::{
            RepoContextHints, TurnContextInput, WorkspaceTargetProfile,
            resolve_workspace_turn_context,
        };
        let reg = new_registry_arc();
        let ctx = TurnContext::default();
        let ws_ctx = resolve_workspace_turn_context(&TurnContextInput {
            prompt: "add a table query helper for users",
            active_file: Some("app/users.py"),
            repo_hints: RepoContextHints {
                python_project: true,
                ..Default::default()
            },
            ..Default::default()
        });
        assert_eq!(ws_ctx.target, WorkspaceTargetProfile::Python);
        let (selected, classified, _mode) = select_tools_for_turn_ranked_with_context(
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "add a table query helper for users",
            None,
            Some(&ws_ctx),
        );
        assert!(
            classified.is_none(),
            "generic words like table/query on a Python repo must not classify as VoxLang: {classified:?}"
        );
        let names: Vec<&str> = selected.iter().map(|e| e.name).collect();
        assert!(
            names.contains(&"vox_apply_structured_edit"),
            "polyglot core edit tool must be surfaced: {names:?}"
        );
        assert!(
            names.contains(&"vox_run_tests") || names.contains(&"vox_terminal_exec"),
            "polyglot verification/shell tool must be surfaced: {names:?}"
        );
        let mut shortlist = SessionMonotonicToolShortlist::new();
        let (mono_tools, mono_spoke, _) = select_tools_for_turn_kv_monotonic_with_context(
            &mut shortlist,
            TOOL_REGISTRY,
            &reg,
            &ctx,
            "add a table query helper for users",
            None,
            Some(&ws_ctx),
        );
        assert!(mono_spoke.is_none());
        assert!(!mono_tools.is_empty());
    }
}
