import {
  applySet,
  emptyLiveState,
  executionToComposerMode,
  snapshotCatalog,
  type DriveExecution,
  type DriveSet,
  type DriveState,
} from './axisDrive';
import type { PickerModel, ProviderStatus } from './modelPicker';
import {
  appendDriveEvent,
  clearDriveEvents,
  type DriveEventState,
} from './driveEvents';
import { sanitizeErrorForToast } from './backendGuard';

function mintCorrelationId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `id-${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

export interface DriveSetters {
  setChatModelOverride: (id: string | null) => void;
  setGroundingCheckEnabled?: (enabled: boolean) => void;
  setActiveSkill?: (id: string | null) => void;
  setSkillExclusions?: (ids: string[]) => void;
  setTier?: (tier: string) => void;
  setClutch?: (clutch: string) => void;
  setRisk?: (risk: string) => void;
  setMode?: (mode: string) => void;
  setCvMode?: (cvMode: string) => void;
  setCvMaxPasses?: (cvMaxPasses: number | null) => void;
  setDryRun?: (dryRun: boolean) => void;
  setExecution?: (execution: DriveExecution) => void;
  setContextFiles?: (files: string[]) => void;
}

export interface DriveSubmitPayload {
  description: string;
  execution_mode?: 'chat' | 'task' | 'plan';
  model_override?: string | null;
  tier?: string | null;
  clutch?: string | null;
  risk?: string | null;
  dry_run?: boolean | null;
  mode?: string | null;
  cv_mode?: string | null;
  cv_max_passes?: number | null;
  files?: string[];
  priority?: string | null;
  active_skill?: string | null;
  /** Minted once in Drive send; App must reuse so ChatHop matches last_turn_id. */
  turn_id?: string | null;
  /** Minted once in Drive send; pairs with ChatHop JSONL `trace_id`. */
  trace_id?: string | null;
}

/** Result of App `onSubmit` / `handleLoquelaSubmit`. Drive send must surface this. */
export type DriveSubmitResult =
  | { ok: true; text?: string; modelId?: string }
  | { ok: false; error: string };

export function interpretDriveSubmit(result: unknown): {
  lastError: string | null;
  assistantText: string | null;
} {
  if (result == null) {
    return { lastError: 'submit_unspecified', assistantText: null };
  }
  if (typeof result !== 'object') return { lastError: null, assistantText: null };
  const rec = result as { ok?: unknown; error?: unknown; text?: unknown };
  if (rec.ok === false) {
    return {
      lastError: typeof rec.error === 'string' && rec.error.trim() ? rec.error : 'submit_failed',
      assistantText: null,
    };
  }
  if (typeof rec.error === 'string' && rec.error.trim()) {
    return { lastError: rec.error, assistantText: null };
  }
  if (rec.ok === true && typeof rec.text === 'string' && rec.text.trim()) {
    const text = rec.text;
    if (/^\[error:/i.test(text) || text.startsWith('error:')) {
      return { lastError: text, assistantText: null };
    }
    return { lastError: null, assistantText: text };
  }
  return { lastError: null, assistantText: null };
}

export interface DriveRequest {
  id: string;
  verb: 'set' | 'send' | 'state' | 'show';
  body: unknown;
}

export interface DriveHttpLike {
  status: number;
  plane: 'live';
  error?: string;
  reason?: string | null;
  state: DriveState;
}

export interface HandleDriveRequestArgs {
  state: DriveState;
  models: PickerModel[];
  statuses: ProviderStatus[];
  setters?: DriveSetters;
  submit: (payload: DriveSubmitPayload) => Promise<unknown> | unknown;
  req: DriveRequest;
  onTurnStart?: (turnId: string, state: DriveEventState) => void;
  getActiveEventState?: () => DriveEventState;
}

/** Drive-only: click path does not 409 an unselectable pin. */
export function assertPinSelectable(
  state: DriveState,
  models: PickerModel[],
  statuses: ProviderStatus[],
): DriveHttpLike | null {
  const id = state.knobs.model_override ?? state.pin;
  const policy = state.knobs.pin_policy ?? 'fail';
  if (!id || policy !== 'fail') return null;
  const catalog = snapshotCatalog(models, statuses);
  const row = catalog.find(r => r.id === id);
  if (row && row.selectable) return null;
  return {
    status: 409,
    plane: 'live',
    error: 'model_not_selectable',
    reason: row?.reason ?? 'not_listed',
    state: { ...state, catalog },
  };
}

export function driveVerbNeedsCatalog(verb: DriveRequest['verb']): boolean {
  // `state` / `show` must not refresh catalog — `wait --until` polls `state`
  // every ~200ms and would otherwise hammer model IPC (~600 rebuilds / 120s).
  return verb === 'set' || verb === 'send';
}

/** Catalog for a Drive response: refresh when models were loaded; else keep prior. */
export function catalogForDriveVerb(
  models: HandleDriveRequestArgs['models'],
  statuses: HandleDriveRequestArgs['statuses'],
  prior: DriveState['catalog'],
): DriveState['catalog'] {
  if (models.length > 0 || statuses.length > 0) {
    return snapshotCatalog(models, statuses);
  }
  return prior ?? [];
}

export async function handleDriveRequest(args: HandleDriveRequestArgs): Promise<DriveHttpLike> {
  let state = args.state;
  // `state`/`show` skip catalog IPC (empty models) — must not wipe a prior set/send catalog.
  const catalog = catalogForDriveVerb(args.models, args.statuses, state.catalog);
  if (args.req.verb === 'state') {
    return { status: 200, plane: 'live', state: { ...state, catalog } };
  }
  if (args.req.verb === 'show') {
    return { status: 200, plane: 'live', state: { ...state, catalog } };
  }
  if (args.req.verb === 'set') {
    const body = (args.req.body ?? {}) as DriveSet;
    try {
      state = applySet(state, body);
    } catch (err) {
      const message = err instanceof Error ? err.message : sanitizeErrorForToast(err);
      return {
        status: 400,
        plane: 'live',
        error: message,
        state: { ...state, catalog },
      };
    }
    const blocked = assertPinSelectable(state, args.models, args.statuses);
    if (blocked) return blocked;
    applySetters(state, args.setters);
    return { status: 200, plane: 'live', state: { ...state, catalog: snapshotCatalog(args.models, args.statuses) } };
  }
  if (args.req.verb === 'send') {
    const text = String((args.req.body as { text?: unknown } | null)?.text ?? '').trim();
    if (!text) {
      return { status: 400, plane: 'live', error: 'empty_text', state: { ...state, catalog } };
    }
    const blocked = assertPinSelectable(state, args.models, args.statuses);
    if (blocked) return blocked;
    const turnId = mintCorrelationId();
    const traceId = mintCorrelationId();
    const payload: DriveSubmitPayload = {
      description: text,
      execution_mode: executionToComposerMode(state.knobs.execution),
      model_override: state.knobs.model_override ?? state.pin,
      tier: state.knobs.tier ?? null,
      clutch: state.knobs.clutch ?? null,
      risk: state.knobs.risk ?? null,
      dry_run: state.knobs.dry_run ?? null,
      mode: state.knobs.mode ?? null,
      cv_mode: state.knobs.cv_mode ?? null,
      cv_max_passes: state.knobs.cv_max_passes ?? null,
      files: state.knobs.context_files,
      priority: state.knobs.priority ?? null,
      active_skill: state.knobs.active_skill ?? null,
      turn_id: turnId,
      trace_id: traceId,
    };
    let lastError: string | null = null;
    let assistantText: string | null = null;
    let eventState = clearDriveEvents({
      events: state.events,
      events_dropped: state.events_dropped,
      last_turn_id: state.last_turn_id,
      next_seq: state.next_seq,
    });
    eventState = { ...eventState, last_turn_id: turnId };
    args.onTurnStart?.(turnId, eventState);
    try {
      const interpreted = interpretDriveSubmit(await args.submit(payload));
      lastError = interpreted.lastError;
      assistantText = interpreted.assistantText;
    } catch (err) {
      lastError = err instanceof Error ? err.message : sanitizeErrorForToast(err);
    }
    const activeEventState = args.getActiveEventState?.();
    if (activeEventState?.last_turn_id === turnId) {
      eventState = activeEventState;
    }
    eventState = appendDriveEvent(eventState, {
      turn_id: turnId,
      kind: lastError ? 'submit_err' : 'submit_ok',
      text: lastError ?? assistantText ?? undefined,
    });
    const bubbles: unknown[] = [...state.bubbles, { role: 'user', content: text }];
    if (lastError) {
      bubbles.push({ role: 'assistant', content: lastError, error: true });
    } else if (assistantText) {
      bubbles.push({ role: 'assistant', content: assistantText });
    }
    return {
      status: 200,
      plane: 'live',
      state: {
        ...state,
        catalog,
        bubbles,
        last_error: lastError,
        events: eventState.events,
        events_dropped: eventState.events_dropped,
        last_turn_id: eventState.last_turn_id,
        next_seq: eventState.next_seq,
      },
    };
  }
  return { status: 404, plane: 'live', error: 'not_found', state: { ...state, catalog } };
}

function applySetters(state: DriveState, setters?: DriveSetters): void {
  if (!setters) return;
  if (state.knobs.model_override !== undefined) {
    setters.setChatModelOverride(state.knobs.model_override);
  }
  if (state.knobs.grounding_check_enabled !== undefined) {
    setters.setGroundingCheckEnabled?.(state.knobs.grounding_check_enabled);
  }
  if (state.knobs.active_skill !== undefined) {
    setters.setActiveSkill?.(state.knobs.active_skill);
  }
  if (state.knobs.skill_exclusions.length > 0 || state.knobs.skill_exclusions) {
    setters.setSkillExclusions?.(state.knobs.skill_exclusions);
  }
  if (state.knobs.tier !== undefined) setters.setTier?.(state.knobs.tier);
  if (state.knobs.clutch !== undefined) setters.setClutch?.(state.knobs.clutch);
  if (state.knobs.risk !== undefined) setters.setRisk?.(state.knobs.risk);
  if (state.knobs.mode !== undefined) setters.setMode?.(state.knobs.mode);
  if (state.knobs.cv_mode !== undefined) setters.setCvMode?.(state.knobs.cv_mode);
  if (state.knobs.cv_max_passes !== undefined) setters.setCvMaxPasses?.(state.knobs.cv_max_passes);
  if (state.knobs.dry_run !== undefined) setters.setDryRun?.(state.knobs.dry_run);
  if (state.knobs.execution !== undefined) setters.setExecution?.(state.knobs.execution);
  if (state.knobs.context_files.length > 0) setters.setContextFiles?.(state.knobs.context_files);
}

let loquelaApi: DriveSetters | null = null;

export function registerLoquelaDriveApi(api: DriveSetters | null): void {
  loquelaApi = api;
}

export function loquelaDriveApi(): DriveSetters | null {
  return loquelaApi;
}

export { emptyLiveState };
