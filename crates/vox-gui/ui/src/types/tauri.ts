/**
 * Typed Tauri invoke payloads shared across the GUI shell.
 * Wire shapes mirror Rust command DTOs in `crates/vox-gui/src/commands/`.
 */

import type { CommandCatalogEntry } from './catalog';
import type { Agent, LudusAlert, Peer, StreamItem } from './dashboard';

export type { Agent, StreamItem, LudusAlert };
export type CatalogEntry = CommandCatalogEntry;

export type ToastCause =
  | 'backend-ok'      // an async Tauri command / mutation succeeded
  | 'backend-error'   // an async Tauri command / mutation failed
  | 'validation'      // user input rejected before any effect
  | 'clipboard'       // copied to clipboard (real OS effect)
  | 'external'        // opened an external app/url
  | 'backend-pending'; // a backend call is still running (progress, not a result)
// NOTE: deliberately NO cause for navigation or a routine, already-visible synchronous
// action — those must NOT toast. A toast with no honest cause is a compile error.

/** Toast input before the shell assigns an `id`. */
export type Toast = {
  tone: 'ok' | 'warn' | 'info' | 'error';
  title: string;
  body?: string;
  cmd?: string;
  cause: ToastCause; // required
  /**
   * Optional coalescing identity: a toast that arrives while another
   * visible toast shares the same `groupKey` merges into it (shown with a
   * count) instead of adding a new entry. Defaults to `title` when omitted.
   */
  groupKey?: string;
  /** A button in the toast (e.g. "View full output"). It must not navigate. */
  action?: { label: string; onClick: () => void };
};

/** Mirrors `ChatSessionDto` from `commands/chat.rs`. */
export interface Session {
  session_id: string;
  title: string;
  updated_at: string;
  message_count: number;
  conversation_id: number;
  parent_session_id?: string | null;
  fork_from_message_id?: number | null;
}

/** Single candidate reply inside an Arena turn comparison (`ARENA-COMPARE-01`). */
export interface ArenaCandidateTurnDto {
  arm: string;
  model_id: string;
  content: string;
  latency_ms: number;
  ttft_ms?: number | null;
  selection_reason?: string | null;
  estimated_tokens: number;
  is_local_or_mens: boolean;
}

/** Side-by-side Arena turn comparison payload (`ARENA-COMPARE-01`). */
export interface ArenaTurnComparisonDto {
  comparison_id: string;
  session_id: string;
  prompt: string;
  arm_a: ArenaCandidateTurnDto;
  arm_b: ArenaCandidateTurnDto;
}

/** Outcome of voting on an Arena comparison (`ARENA-COMPARE-02..03`). */
export interface ArenaVoteOutcomeDto {
  comparison_id: string;
  session_id: string;
  winner: string;
  chosen_model_id: string;
  persisted_message_id: number;
  quality_a: number;
  quality_b: number;
  quality_delta_winner: number;
  dpo_harvested: boolean;
  telemetry_queued: boolean;
}

/** Outcome of rewinding a chat session to a historical turn (`BRANCH-REWIND-03`). */
export interface ChatRewindOutcomeDto {
  session_id: string;
  rewound_to_message_id: number;
  kept_messages: number;
  dropped_messages: number;
  files: { restored: string[]; skipped: string[] } | null;
  files_error: string | null;
}

/** Outcome of surgical sub-transcript tool-result clearing (`CONTEXT-SURGERY-02`). */
export interface ClearToolResultsOutcomeDto {
  session_id: string;
  cleared_tool_outputs: number;
  reclaimed_tool_tokens: number;
  preserved_recent_tool_outputs: number;
  updated_used_tokens: number;
}

/** Composer interaction mode (plan / act / verify). */
export type ComposerInteractionMode = 'plan' | 'act' | 'verify';

/** @kb session context injection scope selector in Loquela. */
export type KbScopeMode = 'auto' | 'docs' | 'code' | 'memory' | 'verified' | 'off';

/** Unified Oversight 1..5 composer governance posture. */
export type OversightLevelId = 'relaxed' | 'guided' | 'balanced' | 'cautious' | 'strict';

/** Real-time persisted session chat posture across turns, plans, and background tasks. */
export interface SessionChatPostureDto {
  clutch?: string | null;
  risk?: string | null;
  tier?: string | null;
  mode?: ComposerInteractionMode | string | null;
  execution_mode?: 'chat' | 'task' | 'plan' | string | null;
  oversight_level?: OversightLevelId | string | null;
  kb_scope?: KbScopeMode | string | null;
  grounding_check_enabled?: boolean | null;
  compaction_strategy?: 'balanced' | 'aggressive' | 'conservative' | string | null;
  research_mode?: 'off' | 'auto' | 'fast' | 'deep' | string | null;
  domain_mode?: string | null;
  target_profile?: string | null;
  spoke_policy?: string | null;
}

/** Turn-level BPE compaction audit receipt emitted by `vox_chat_message`. */
export interface CompactionAuditDto {
  strategy: 'balanced' | 'aggressive' | 'conservative' | string;
  budget_tokens: number;
  head_anchor_preserved: boolean;
  total_loaded: number;
  kept_messages: number;
  dropped_messages: number;
  reclaimed_tool_tokens?: number;
}

/** Turn-level session posture audit receipt emitted by `vox_chat_message`. */
export interface PostureAuditDto {
  clutch?: string | null;
  risk?: string | null;
  tier?: string | null;
  mode?: string | null;
  oversight_level?: string | null;
  kb_scope?: string | null;
  grounding_check_enabled?: boolean | null;
  research_mode?: string | null;
  domain_mode?: string | null;
  classified_spoke?: string | null;
  workspace_target?: string | null;
  code_language?: string | null;
  spoke_policy?: string | null;
  detection_tier?: string | null;
  detection_reason?: string | null;
  hydrated_from_session_posture: boolean;
}

/** Canonical routing tier identifiers before a specific model card is pinned. */
export type RoutingTierId = 'auto' | 'local' | 'mesh' | 'cloud';

/** Lightweight agent reference used by Loquela `@` mentions and Resume controls. */
export interface ComposerAgentRef {
  id: string;
  codename?: string;
  phase?: string;
}

/** Mirrors `SubmitTaskInput` / Loquela composer dispatch payload. */
export interface ChatPayload {
  description: string;
  session_id?: string;
  priority?: string | null;
  mode?: ComposerInteractionMode | string | null;
  model_hint?: string | null;
  tier?: RoutingTierId | string | null;
  dry_run?: boolean | null;
  active_skill?: string | null;
  files?: string[];
  /** Drive Console clutch detent — how aggressively to spend on models. Track D wires this to the orchestrator. */
  clutch?: string | null;
  /** Drive Console risk posture — safety gate level. Track D wires this to the orchestrator. */
  risk?: string | null;
  /** Unified Oversight 1..5 level from the Loquela composer. */
  oversight_level?: OversightLevelId | null;
  /** Session-pinned @kb context scope from the Loquela composer. */
  kb_scope?: KbScopeMode | null;
  /** Chat In-Place CV Flywheel mode override (`off|auto|dom|vlm|deep_audit`). */
  cv_mode?: 'off' | 'auto' | 'dom' | 'vlm' | 'deep_audit' | string | null;
  /** Chat In-Place CV Flywheel pass budget (`0..=5`). */
  cv_max_passes?: number | null;
  /** Explicit workspace target profile override (`auto|vox_app|vox_arch|rust_external|typescript|python|go|general`). */
  target_profile?: string | null;
  /** Explicit MENS spoke routing policy (`auto|base_plus_harness|pin:<spoke>`). */
  spoke_policy?: string | null;
  /** Explicit model pick for this submit; maps to the model_override enqueue hint. */
  model_override?: string | null;
  /**
   * Which lifecycle this turn takes. Set explicitly by the composer's send-mode
   * toggle (Loquela.tsx's `executionMode`) and by every other call site
   * (`/spawn`, skill deploy pass `'task'`). `buildChatTurn` maps it to
   * `ChatTurnInput.execution`; both values reach the SAME `chat_turn` command,
   * which forks server-side. `'chat'` (the default when omitted) is the
   * synchronous request/response path; `'task'` enqueues an orchestrator task
   * with a correlated event stream.
   */
  execution_mode?: 'chat' | 'task' | 'plan';
  /**
   * Opt-in, per-session grounding/hallucination-check toggle from the chat
   * composer (see `hooks/useGroundingCheck.ts`). `undefined`/`null` leaves
   * the daemon's default (off) in place.
   */
  grounding_check_enabled?: boolean | null;
  /** Drive-minted turn id; when set, App must not re-mint. */
  turn_id?: string | null;
  /** Drive-minted trace id; when set, App must not re-mint. */
  trace_id?: string | null;
  /** Explicit research override (true to force, false to bypass, null/undefined for auto). */
  force_research?: boolean | null;
  /** Orthogonal research continuum mode ('off' | 'auto' | 'fast' | 'deep'). */
  research_mode?: 'off' | 'auto' | 'fast' | 'deep' | null;
  /** Orthogonal research corpus scope ('web' | 'local' | 'both', or legacy fallback). */
  research_scope?: string | null;
  /** Research domain mode ('general' | 'codegen' | 'shopping' | 'scholarly'). */
  domain_mode?: string | null;
  /** Optional site scope to restrict search (e.g. 'github.com', 'docs.rs'). */
  site_scope?: string | null;
  /** Multi-wave deep research iteration count (1..=5). */
  waves?: number | null;
}

/** What `handleLoquelaSubmit` returns so Drive send can parse last_error. */
export type ChatSubmitResult =
  | { ok: true; text?: string; modelId?: string }
  | { ok: false; error: string };

export interface RoutingPriority {
  efficiency: number;
  precision: number;
  latency: number;
  availability: number;
  balance: number;
  mobile: number;
}

export interface DecisionPreview {
  selected_model: string;
  discovery_state: string;
  alternatives: string[];
  rejection_reasons: string[];
  intelligence_score: number;
  efficiency_score: number;
  latency_score: number;
}

/** Mirrors `RoutingSummaryDto` from `commands/models.rs`. */
export interface RoutingSummary {
  active_model: string | null;
  exploration_spent_usd: number;
  exploration_budget_usd: number;
  routing_priority: RoutingPriority;
  arm_count: number;
  model_count: number;
  decision_preview: DecisionPreview | null;
  /** Family of the preview pick (Rust `models::family::family_key`). */
  family?: string | null;
  /** Where the pick's id came from; show a concrete version only for `catalog`. */
  resolved_from?: 'catalog' | 'bootstrap' | 'local' | null;
  /** `SelectionReason` display text of the preview pick. */
  reason?: string | null;
}

/** Raw agent row from orchestrator status before `mapAgent`. */
export interface RawAgentSummary {
  id: number | string;
  codename?: string;
  name?: string;
  in_progress?: boolean;
  paused?: boolean;
  progress?: number | null;
  current_phase?: string;
  task_description?: string;
  cost?: number;
  budget?: number | null;
  eta?: string;
  active_skill?: string;
}

/** Raw stream event from orchestrator status before `mapStream`. */
export interface RawStreamEvent {
  id?: number | string;
  kind?: StreamItem['kind'];
  tag?: string;
  title?: string;
  body?: string;
  timestamp?: string;
}

/** Raw Ludus alert from orchestrator status before `mapAlert`. */
export interface RawLudusAlert {
  id: string;
  level: LudusAlert['level'];
  title: string;
  body: string;
}

/** Orchestrator status snapshot (msgpack/JSON wire shape). */
export interface OrchestratorStatus {
  agent_count?: number;
  total_queued?: number;
  total_in_progress?: number;
  total_completed?: number;
  total_doubted?: number;
  total_weighted_load?: number;
  predicted_load?: number;
  agents?: RawAgentSummary[];
  recent_events?: RawStreamEvent[];
  alerts?: RawLudusAlert[];
  peers?: Peer[];
  total_cost?: number;
  budget_cap?: number;
  mesh_throughput?: number;
  total_vram_gb?: number;
  /** Present when the daemon reports the live attention budget (Track D). */
  attention_budget?: AttentionBudgetSnapshot | null;
}

/** Flat attention-budget snapshot (Rust `AttentionBudget`), surfaced via the orchestrator status stream. */
export interface AttentionBudgetSnapshot {
  max_attention_ms: number;
  spent_ms: number;
  total_requests: number;
  auto_approved: number;
  rejected: number;
  interrupt_freq_per_hour: number;
  last_interrupt_ms: number;
  inbox_suppressed_count: number;
  exhausted?: boolean;
  alert_level?: string;
}


export interface CommandCatalog {
  generated_from?: string;
  entries: CatalogEntry[];
}

export interface ActiveSkill {
  id: string;
  name?: string;
  command?: string;
}

export interface ContextChip {
  id: string;
  kind: 'file' | 'skill' | 'agent' | 'branch' | 'url' | 'image';
  label: string;
  meta?: string;
}

/**
 * A locator the Rust `open_locator` command can act on. Mirrors the backend
 * `OpenLocatorDto { kind, value }` (see `crates/vox-gui/src/commands/search.rs`).
 * `kind` selects the handler (file → editor, web → browser); other kinds are no-ops.
 */
export interface OpenLocator {
  /** `setting` is GUI-only (Search/palette seed); not handled by Rust `open_locator`. */
  kind: 'file' | 'web' | 'memory' | 'chat' | 'command' | 'setting' | 'none';
  value: string;
}

/** Outcome of an `open_locator` call. Mirrors the backend `OpenOutcomeDto`. */
export interface OpenOutcome {
  /** "spawned" (launched an external app) or "opened". */
  action: string;
}

/** Union accepted by the command palette `onAction` handler. */
export type CommandPaletteAction =
  | Agent
  | CatalogEntry
  | { id: 'submit' | 'search' | 'pause-all' | 'resume-all' | 'ack-all' }
  | { id: string; type?: 'navigate' | 'agent' | 'command' | 'hit'; viewKey?: string; locator?: OpenLocator; label?: string };

export interface SubmitTaskResult {
  ok: boolean;
  message: string;
  task_id: string | null;
  /** Set when the daemon refused a near-duplicate; the id of the existing task. */
  duplicate_of?: string | null;
}

export interface CorpusStatusDto {
  corpus_id: string;
  title: string;
  graph_exists: boolean;
  manifest_exists: boolean;
  node_count: number | null;
  edge_count: number | null;
  built_at: string | null;
  manifest_git_sha: string | null;
  head_git_sha: string | null;
  stale_reasons: string[];
  warnings: string[];
  is_fresh: boolean;
}

export interface GraphifyStatusDto {
  default_corpus_id: string;
  /** Effective staleness TTL in days after env > contract precedence.
   *  Optional: older backends omit it, and the editor hides itself when absent. */
  ttl_days?: number;
  /** The stored contract value (`ttl_days_default`), before env precedence —
   *  i.e. what a TTL save actually overwrites. */
  ttl_days_contract?: number;
  /** True when VOX_GRAPHIFY_TTL_DAYS is forcing `ttl_days`, so a stored
   *  contract value would have no local effect. */
  ttl_days_env_forced?: boolean;
  corpora: CorpusStatusDto[];
}

export interface RouteQuality {
  value: number;
  source: 'benchmark' | 'inherited' | 'estimate' | 'measured' | 'unknown';
  index: number | null;
  inherited_from: string | null;
}
export interface RouteScoreParts { quality: number; efficiency: number; latency: number; other: number; bonuses: number }
export interface RouteCandidate {
  id: string; provider: string; tier: string; is_free: boolean;
  price_out_per_m: number | null; score: number; quality: RouteQuality; parts: RouteScoreParts;
}
export interface RouteExclusionGroup { reason: string; count: number; examples: string[] }
export interface RouteExplanation {
  mode: string; task: string; complexity: number; chosen: string | null; only_candidate: boolean;
  total_models: number; candidates: RouteCandidate[]; excluded: RouteExclusionGroup[];
}
export interface RoutingHealthViolation { invariant: string; detail: string }
export interface RoutingHealth {
  schema_version: number; checked_at_unix: number; models: number; cloud_models: number;
  benchmarked: number; inherited: number; unknown_tier_cloud: number;
  quality_scale: 'derived' | 'fallback'; price_bands: 'derived' | 'fallback';
  efficient_pick: string | null;
  violations: RoutingHealthViolation[];
}


// ── Remote Axis (plan 06) — mirrors crates/vox-gui/src/remote/{backend,manifest,gateway_client,error}.rs ──

export type BackendMode = 'local' | 'remote';

export type SurfaceUnavailableReason = 'not_in_profile' | 'needs_local_machine' | 'not_remote_capable';

export interface SurfaceAvailability {
  surface: string;
  available: boolean;
  reason: SurfaceUnavailableReason | null;
}

/** `GET /v1/profile` as served by the gateway (00-contracts §Wire shapes). */
export interface ServerProfile {
  profiles: string[];
  max_exposure: 'public' | 'operator' | 'internal';
  subsystems: { booted: string[]; failed: { id: string; error: string }[] };
  tools: string[];
  axis_surfaces: string[];
  server_version: string;
}

export interface BackendStatus {
  mode: BackendMode;
  url: string | null;
  profile: ServerProfile | null;
  surfaces: SurfaceAvailability[];
}

/** `{"error":{...}}` envelope carried by rejected Axis remote commands. */
export interface AxisErrorPayload {
  code: string;
  message: string;
  fingerprint?: string;
  pinned?: string;
  server?: string;
  gui?: string;
  command?: string;
  module?: string;
  class?: string;
  method?: string;
}
