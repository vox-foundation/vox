// The single seam between the composer and the backend. Before this file,
// App.tsx forked on `task_category === 'chat'` and the sync branch mapped four
// fields while the background branch mapped sixteen — so the model picker,
// tier, chips, priority, clutch, risk and dry-run silently did nothing on a
// quick chat. One mapping now, guarded by the key-set assertion.
import { contextRefsFromPayload } from './loquelaContext';
import type { ChatTurnInput } from '../transport';

import { parseResearchSlashCommand } from './slashRouter';

export const CHAT_TURN_KEYS = [
  'session_id', 'content', 'execution', 'model_override', 'tier',
  'clutch', 'risk', 'context_files', 'active_skill', 'skill_exclusions',
  'grounding_check_enabled', 'priority', 'dry_run', 'allow_duplicate',
  'mode', 'oversight_level', 'kb_scope', 'chat_session_id', 'force_research',
  'research_mode', 'research_scope', 'domain_mode', 'site_scope', 'waves',
  'cv_mode', 'cv_max_passes', 'target_profile', 'spoke_policy',
  'trace_id', 'turn_id', 'task_ledger_delta', 'project_id', 'repository_id',
] as const;

export type ScopedChatTurnInput = ChatTurnInput & {
  project_id: string | null;
  repository_id: string | null;
};

export interface BuildChatTurnCtx {
  sessionId: string;
  modelOverride?: string | null;
  groundingCheckEnabled?: boolean;
  activeSkillId?: string | null;
  skillExclusions?: string[];
  allowDuplicate?: boolean;
  /** The real originating chat session (e.g. App.tsx's `activeSessionId`),
   *  distinct from `sessionId` above -- which on the background dispatch
   *  path can be a synthetic, throwaway session id (see `newBackgroundSessionId`
   *  call sites in App.tsx). Falls back to `sessionId` when omitted, so
   *  callers that don't set it (the sync path, where the two are the same)
   *  still get a correct value. */
  chatSessionId?: string | null;
  /** Optional pre-minted correlation ids (App mints once per send). */
  traceId?: string | null;
  turnId?: string | null;
  /** Optional serialized `<task_ledger_delta>` block for CAS sync. */
  taskLedgerDelta?: string | null;
  /** Optional Project Capsule scope identifier. */
  projectId?: string | null;
  /** Optional target repository identifier within a capsule or workspace. */
  repositoryId?: string | null;
}

function mintId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `id-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

/** The composer-payload subset the builder reads. Structural rather than
 *  `ChatPayload` so the pure unit test can construct one without the whole
 *  dispatch type. */
export interface ChatTurnSource {
  description: string;
  execution_mode?: 'chat' | 'task' | 'plan';
  model_override?: string | null;
  tier?: string | null;
  clutch?: string | null;
  risk?: string | null;
  active_skill?: string | null;
  priority?: string | null;
  dry_run?: boolean | null;
  /** Interaction mode from the composer (plan|act|verify); forwarded as an
   *  enqueue hint on the background path. */
  mode?: string | null;
  oversight_level?: string | null;
  kb_scope?: string | null;
  files?: string[];
  context?: unknown;
  force_research?: boolean | null;
  research_mode?: 'off' | 'auto' | 'fast' | 'deep' | null;
  research_scope?: string | null;
  domain_mode?: string | null;
  site_scope?: string | null;
  waves?: number | null;
  cv_mode?: string | null;
  cv_max_passes?: number | null;
  target_profile?: string | null;
  spoke_policy?: string | null;
  /** Pre-minted correlation ids (Drive send); App must prefer these. */
  turn_id?: string | null;
  trace_id?: string | null;
  task_ledger_delta?: string | null;
  project_id?: string | null;
  repository_id?: string | null;
}

export function buildChatTurn(payload: ChatTurnSource, ctx: BuildChatTurnCtx): ScopedChatTurnInput {
  // D4: the daemon's research classifier owns routing now — slash commands stay
  // on the sync chat path with their raw text, so the turn carries its own
  // research_trace event (events[0]).
  // Only the domain/site hints are still lifted from the slash flags.
  const researchSlash = parseResearchSlashCommand(payload.description);
  const content = payload.description;

  const fromPayloadTrace = payload.trace_id?.trim();
  const fromPayloadTurn = payload.turn_id?.trim();
  const traceId = (ctx.traceId && ctx.traceId.trim())
    || fromPayloadTrace
    || mintId();
  const turnId = (ctx.turnId && ctx.turnId.trim())
    || fromPayloadTurn
    || mintId();
  return {
    session_id: ctx.sessionId,
    content,
    execution:
      payload.execution_mode === 'plan'
        ? 'plan'
        : payload.execution_mode === 'task' ? 'background' : 'sync',
    model_override: payload.model_override ?? ctx.modelOverride ?? null,
    tier: payload.tier ?? null,
    clutch: payload.clutch ?? null,
    risk: payload.risk ?? null,
    context_files: contextRefsFromPayload(payload),
    active_skill: payload.active_skill ?? ctx.activeSkillId ?? null,
    skill_exclusions: ctx.skillExclusions ?? [],
    grounding_check_enabled: ctx.groundingCheckEnabled ?? null,
    priority: payload.priority ?? null,
    dry_run: payload.dry_run ?? null,
    allow_duplicate: ctx.allowDuplicate ?? null,
    mode: payload.mode ?? null,
    oversight_level: payload.oversight_level ?? null,
    kb_scope: payload.kb_scope ?? null,
    chat_session_id: ctx.chatSessionId ?? ctx.sessionId ?? null,
    force_research: payload.force_research ?? null,
    research_mode: payload.research_mode ?? null,
    research_scope: payload.research_scope ?? null,
    domain_mode: payload.domain_mode ?? researchSlash?.domainMode ?? null,
    site_scope: payload.site_scope ?? researchSlash?.siteScope ?? null,
    waves: payload.waves ?? null,
    cv_mode: payload.cv_mode ?? null,
    cv_max_passes:
      typeof payload.cv_max_passes === 'number' && Number.isFinite(payload.cv_max_passes)
        ? Math.max(0, Math.min(5, Math.round(payload.cv_max_passes)))
        : null,
    target_profile: payload.target_profile ?? null,
    spoke_policy: payload.spoke_policy ?? null,
    trace_id: traceId,
    turn_id: turnId,
    task_ledger_delta: payload.task_ledger_delta ?? ctx.taskLedgerDelta ?? null,
    project_id: payload.project_id ?? ctx.projectId ?? null,
    repository_id: payload.repository_id ?? ctx.repositoryId ?? null,
  };
}
