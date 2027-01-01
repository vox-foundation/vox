import type { TurnEventDto } from '../types/dashboard';

/**
 * Turn-event kinds Rust puts in a chat reply's `events` (`contracts/gui/turn-event-kinds.v1.json`;
 * producers in `crates/vox-orchestrator-mcp/src/chat_tools/chat/{agent_loop,turn_events}.rs`).
 */
export const TURN_EVENT_KINDS: readonly string[] = [
  'skill_activated',
  'delegation_spawned',
  'research_milestone',
  'tool_receipt',
  'receipt_claims',
  'routing_decision',
  'research_trace',
  'cv_flywheel_pass',
  'cv_flywheel_verdict',
  'pester_auto_steered',
];

const isText = (v: unknown): v is string => typeof v === 'string' && v.length > 0;
const isCount = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const isFlag = (v: unknown): v is boolean => typeof v === 'boolean';
const optionalText = (v: unknown) => v === undefined || isText(v);

const RESOLVED_FROM = new Set(['catalog', 'bootstrap', 'local', 'mesh']);
const PROVENANCE_TIERS = new Set(['local', 'mesh', 'free_cloud', 'paid_cloud']);

/** Reject unsafe or credential-bearing endpoint labels (e.g. javascript:, http://user:pass@...). */
export function isSafeEndpointLabel(label: unknown): boolean {
  if (typeof label !== 'string' || label.length === 0) return false;
  const trimmed = label.trim();
  if (trimmed.length > 512) return false;
  const lower = trimmed.toLowerCase();
  if (lower.startsWith('javascript:') || lower.startsWith('data:') || lower.startsWith('vbscript:')) {
    return false;
  }
  // Reject raw credentials in URLs (e.g., https://user:pass@host)
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\/[^/]*:[^/]*@/.test(trimmed)) {
    return false;
  }
  // Reject script tags / HTML injections
  if (/[<>]/.test(trimmed)) {
    return false;
  }
  return true;
}

/** Validate optional provenance fields attached to a routing_decision event or message provenance. */
export function validateOptionalProvenance(e: TurnEventDto): boolean {
  if (e.tier !== undefined) {
    if (typeof e.tier !== 'string' || (!PROVENANCE_TIERS.has(e.tier) && e.tier.length > 64)) return false;
  }
  if (e.provider !== undefined && !optionalText(e.provider)) return false;
  if (e.endpoint_label !== undefined && !isSafeEndpointLabel(e.endpoint_label)) return false;
  if (e.via_gateway !== undefined && e.via_gateway !== null && !optionalText(e.via_gateway)) return false;
  if (e.selection_source !== undefined && !optionalText(e.selection_source)) return false;
  if (e.repaired_by_model !== undefined && e.repaired_by_model !== null && !optionalText(e.repaired_by_model)) return false;
  if (e.ttft_ms !== undefined && e.ttft_ms !== null && !isCount(e.ttft_ms)) return false;
  if (e.tpot_ms !== undefined && e.tpot_ms !== null && !isCount(e.tpot_ms)) return false;
  if (e.tokens_in !== undefined && e.tokens_in !== null && !isCount(e.tokens_in)) return false;
  if (e.tokens_out !== undefined && e.tokens_out !== null && !isCount(e.tokens_out)) return false;
  if (e.cost_usd !== undefined && e.cost_usd !== null && !isCount(e.cost_usd)) return false;

  if (e.top_candidates !== undefined) {
    if (!Array.isArray(e.top_candidates)) return false;
    for (const c of e.top_candidates) {
      if (!c || typeof c !== 'object') return false;
      const cand = c as Record<string, unknown>;
      if (!isText(cand.id) || !isText(cand.provider) || typeof cand.is_free !== 'boolean' || !isCount(cand.score)) {
        return false;
      }
    }
  }

  if (e.fallback_hops !== undefined) {
    if (!Array.isArray(e.fallback_hops)) return false;
    for (const h of e.fallback_hops) {
      if (!h || typeof h !== 'object') return false;
      const hop = h as Record<string, unknown>;
      if (!isText(hop.from_model) || !isText(hop.to_model) || !isText(hop.reason)) {
        return false;
      }
    }
  }

  return true;
}

/** Required-field checks, one per kind above (a Map, so `constructor` is not a kind). */
const VALIDATORS = new Map<string, (e: TurnEventDto) => boolean>([
  ['skill_activated', (e) => isText(e.skill_id)],
  ['delegation_spawned', (e) => isText(e.tool) && isCount(e.agent_id)],
  [
    'research_milestone',
    (e) =>
      isText(e.tool) &&
      isCount(e.waves_executed) &&
      isCount(e.claims_verified) &&
      isCount(e.contradictions_resolved),
  ],
  [
    'tool_receipt',
    (e) => isText(e.tool) && isText(e.receipt_id) && isFlag(e.fulfilled) && isFlag(e.verified),
  ],
  ['receipt_claims', (e) => isCount(e.valid) && isCount(e.fabricated) && isCount(e.unverified)],
  [
    'routing_decision',
    (e) =>
      isText(e.family) &&
      isText(e.resolved_id) &&
      typeof e.resolved_from === 'string' &&
      RESOLVED_FROM.has(e.resolved_from) &&
      isText(e.reason) &&
      optionalText(e.mode) &&
      optionalText(e.objective) &&
      validateOptionalProvenance(e),
  ],
  [
    'research_trace',
    (e) =>
      isText(e.mode) &&
      isText(e.status) &&
      isCount(e.source_count) &&
      Array.isArray(e.stages) &&
      Array.isArray(e.sources),
  ],
  [
    'cv_flywheel_pass',
    (e) =>
      isText(e.surface_id) &&
      isCount(e.pass) &&
      isCount(e.max_passes) &&
      isText(e.stage) &&
      isText(e.status) &&
      isCount(e.visual_score) &&
      isFlag(e.converged),
  ],
  [
    'cv_flywheel_verdict',
    (e) =>
      isText(e.surface_id) &&
      isCount(e.passes_run) &&
      isCount(e.max_passes) &&
      isCount(e.visual_before_score) &&
      isCount(e.visual_after_score) &&
      isCount(e.visual_delta) &&
      isCount(e.estimated_psnr_db) &&
      isFlag(e.converged) &&
      isFlag(e.promote_baseline_eligible),
  ],
  [
    'pester_auto_steered',
    (e) =>
      isText(e.pester_kind) &&
      isText(e.oversight_level) &&
      isCount(e.suppressed_count) &&
      optionalText(e.feedback_id) &&
      optionalText(e.channel) &&
      optionalText(e.reason),
  ],
]);

/** True for a known kind whose required fields are present and well-typed. */
export function isKnownTurnEvent(e: TurnEventDto | null | undefined): e is TurnEventDto {
  if (!e || typeof e.kind !== 'string') return false;
  const check = VALIDATORS.get(e.kind);
  return check !== undefined && check(e);
}

/**
 * Canonical mode names keyed by wire value (`ClutchId`). The one owner of these labels: the
 * composer, rail and status bar import them from here.
 */
export const MODE_NAMES = Object.freeze({
  free: 'Free',
  efficiency: 'Efficient',
  balanced: 'Balanced',
  genius: 'Genius',
} as const);

/** Canonical mode name for a wire value (`efficiency` → `Efficient`); unknown values pass through. */
export function modeLabel(wire: string): string {
  return Object.prototype.hasOwnProperty.call(MODE_NAMES, wire)
    ? MODE_NAMES[wire as keyof typeof MODE_NAMES]
    : wire;
}

/**
 * What a routing decision may show as the model (the one owner of this rule): the catalog id only
 * when it came from a live source, the local id marked local, the family marked offline for the
 * bootstrap fallback. Never a "(latest)" claim.
 */
export function routingModelLabel(e: TurnEventDto): string {
  if (e.resolved_from === 'catalog') return String(e.resolved_id);
  if (e.resolved_from === 'local') return `${String(e.resolved_id)} (local)`;
  if (e.resolved_from === 'mesh') return `${String(e.resolved_id)} (mesh)`;
  return `${String(e.family)} (offline)`;
}

/** One-sentence objective per mode, keyed by the `MODE_NAMES` wire value. */
export const MODE_OBJECTIVES: Readonly<Record<string, string>> = Object.freeze({
  free: 'free models only',
  efficiency: 'best quality per dollar; flagships only when nothing else fits',
  balanced: 'quality, cost and speed weighted evenly; flagships only when nothing else fits',
  genius: 'highest quality regardless of cost',
});

export function modeObjective(mode: string): string {
  return MODE_OBJECTIVES[mode] ?? '';
}

