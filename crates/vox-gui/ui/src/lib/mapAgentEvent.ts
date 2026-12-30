import type { AgentEventFrame } from './chatCorrelation';
import type { StreamItem } from '../types/dashboard';

export interface NormalizedAgentEventFrame extends AgentEventFrame {
  replay?: boolean;
  op_id?: string;
  repository_id?: string;
}

const AGENT_EVENT_LABELS: Record<string, string> = {
  token_streamed: 'TOKEN',
  task_started: 'TASK',
  task_submitted: 'TASK',
  task_phase_changed: 'PHASE',
  task_completed: 'DONE',
  task_failed: 'FAILED',
  task_doubted: 'DOUBTED',
  agent_spawned: 'SPAWN',
  agent_retired: 'RETIRE',
  cost_incurred: 'COST',
  snapshot_captured: 'CHECKPOINT',
  activity_changed: 'ACTIVITY',
  tool_call_started: 'TOOL',
  tool_call_completed: 'TOOL',
  tool_timed_out: 'TOOL',
  lock_acquired: 'LOCK',
  lock_released: 'UNLOCK',
  file_edit: 'EDIT',
  rebalance: 'REBALANCE',
  approval_requested: 'APPROVAL',
  approval_resolved: 'APPROVAL',
  feedback_requested: 'FEEDBACK',
  feedback_resolved: 'FEEDBACK',
  hopper_admitted: 'HOPPER',
  hopper_assigned: 'HOPPER',
  hopper_completed: 'HOPPER',
  replay_event: 'REPLAY',
};

const OPERATION_KIND_ALIASES: Record<string, string> = {
  TaskSubmit: 'task_submitted',
  TaskComplete: 'task_completed',
  TaskFail: 'task_failed',
  LockAcquire: 'lock_acquired',
  LockRelease: 'lock_released',
  HopperAdmit: 'hopper_admitted',
  HopperAssign: 'hopper_assigned',
  HopperComplete: 'hopper_completed',
};

function pascalToSnake(name: string): string {
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .replace(/[\s-]+/g, '_')
    .toLowerCase();
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function sanitizeEventType(rawType: unknown, fallback: string): string {
  if (typeof rawType !== 'string') return fallback;
  const trimmed = rawType.trim();
  if (!trimmed || trimmed.toLowerCase() === 'unknown' || trimmed.toLowerCase() === 'undefined') {
    return fallback;
  }
  return pascalToSnake(trimmed);
}

function normalizeReplayKind(
  rawKind: unknown,
  topAgentId: unknown,
  topDescription: unknown,
): { type: string; [k: string]: unknown } {
  const base: Record<string, unknown> = {};
  let type = 'replay_event';

  if (typeof rawKind === 'string' && rawKind.trim()) {
    const key = rawKind.trim();
    type = OPERATION_KIND_ALIASES[key] ?? sanitizeEventType(key, 'replay_event');
  } else if (isPlainObject(rawKind)) {
    if (typeof rawKind.type === 'string') {
      Object.assign(base, rawKind);
      type = sanitizeEventType(rawKind.type, 'replay_event');
    } else {
      const entries = Object.entries(rawKind);
      if (entries.length > 0) {
        const [variantName, payload] = entries[0]!;
        type = OPERATION_KIND_ALIASES[variantName] ?? sanitizeEventType(variantName, 'replay_event');
        if (isPlainObject(payload)) {
          Object.assign(base, payload);
        }
      }
    }
  }

  if (base.agent_id == null && topAgentId != null) {
    base.agent_id = topAgentId;
  }
  if (base.description == null && typeof topDescription === 'string' && topDescription.trim()) {
    base.description = topDescription.trim();
  }
  if (type === 'task_failed' && base.error == null && typeof base.reason === 'string') {
    base.error = base.reason;
  }
  base.type = type;
  return base as { type: string; [k: string]: unknown };
}

function parseNumericTaskId(raw: unknown): number | undefined {
  if (typeof raw === 'number') {
    return Number.isFinite(raw) ? raw : undefined;
  }
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    if (!trimmed) return undefined;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) ? parsed : undefined;
  }
  return undefined;
}

function normalizeId(rawId: unknown): number | string {
  if (typeof rawId === 'number' && Number.isFinite(rawId)) {
    return rawId;
  }
  if (typeof rawId === 'string') {
    const trimmed = rawId.trim();
    if (trimmed && trimmed.toLowerCase() !== 'undefined' && trimmed.toLowerCase() !== 'nan') {
      return trimmed;
    }
  }
  return 0;
}

function normalizeOptString(value: unknown): string | undefined {
  if (typeof value !== 'string') return undefined;
  const trimmed = value.trim();
  if (!trimmed || trimmed.toLowerCase() === 'undefined') return undefined;
  return trimmed;
}

function promoteMessageSentToolLifecycle(
  rawKind: Record<string, unknown>,
  type: string,
): string {
  if (type !== 'message_sent' || typeof rawKind.summary !== 'string') {
    return type;
  }
  const trimmed = rawKind.summary.trim();
  if (!trimmed.startsWith('{')) return type;
  let parsed: unknown;
  try {
    parsed = JSON.parse(trimmed);
  } catch {
    return type;
  }
  if (!isPlainObject(parsed)) return type;
  const ev = normalizeOptString(parsed.event);
  if (ev !== 'tool_call_started' && ev !== 'tool_call_completed') {
    return type;
  }
  const toolName = normalizeOptString(parsed.tool_name);
  const sessionId = normalizeOptString(parsed.session_id);
  const projectId = normalizeOptString(parsed.project_id);
  const repositoryId = normalizeOptString(parsed.repository_id);
  const status =
    normalizeOptString(parsed.status) ??
    (ev === 'tool_call_started'
      ? 'started'
      : parsed.ok === false
        ? 'error'
        : parsed.ok === true
          ? 'ok'
          : undefined);
  rawKind.type = ev;
  if (toolName) rawKind.tool_name = toolName;
  if (sessionId) rawKind.session_id = sessionId;
  if (projectId) rawKind.project_id = projectId;
  if (repositoryId) rawKind.repository_id = repositoryId;
  if (status) rawKind.status = status;
  if (typeof parsed.ok === 'boolean') rawKind.ok = parsed.ok;
  if (rawKind.agent_id == null && rawKind.from != null) {
    rawKind.agent_id = rawKind.from;
  }
  return ev;
}

/**
 * Normalize either a live `AgentEvent` (`{ id, timestamp_ms, kind: { type, ... } }`)
 * or a daemon `replay_frame_value` (`{ replay: true, op_id, agent_id, timestamp_ms,
 * description, kind: <OperationKind> }`) into a stable `AgentEventFrame`.
 * Never produces `kind.type === "UNKNOWN"` / `"unknown"` or `id === "undefined"`.
 */
export function normalizeAgentEventFrame(raw: unknown): NormalizedAgentEventFrame {
  if (!isPlainObject(raw)) {
    return {
      id: 0,
      timestamp_ms: 0,
      kind: { type: 'event' },
    };
  }

  const timestamp_ms =
    typeof raw.timestamp_ms === 'number' && Number.isFinite(raw.timestamp_ms)
      ? raw.timestamp_ms
      : 0;

  if (raw.replay === true) {
    const rawOpId = raw.op_id;
    const opIdStr =
      typeof rawOpId === 'number' && Number.isFinite(rawOpId)
        ? String(rawOpId)
        : normalizeOptString(rawOpId);
    const kind = normalizeReplayKind(raw.kind, raw.agent_id, raw.description);
    const repositoryId =
      normalizeOptString(raw.repository_id) ?? normalizeOptString(kind.repository_id);
    if (repositoryId && kind.repository_id == null) {
      kind.repository_id = repositoryId;
    }
    const replayId =
      opIdStr !== undefined ? `replay:${opIdStr}` : `replay:unkeyed:${timestamp_ms}`;
    return {
      id: replayId as unknown as number,
      timestamp_ms,
      replay: true,
      ...(opIdStr !== undefined ? { op_id: opIdStr } : {}),
      ...(repositoryId !== undefined ? { repository_id: repositoryId } : {}),
      kind,
    };
  }

  const id = normalizeId(raw.id);
  const rawKind = isPlainObject(raw.kind) ? { ...raw.kind } : {};
  const initialType = sanitizeEventType(rawKind.type, 'event');
  const type = promoteMessageSentToolLifecycle(rawKind, initialType);
  rawKind.type = type;
  const repositoryId =
    normalizeOptString(raw.repository_id) ?? normalizeOptString(rawKind.repository_id);
  if (repositoryId && rawKind.repository_id == null) {
    rawKind.repository_id = repositoryId;
  }

  return {
    id: id as number,
    timestamp_ms,
    ...(repositoryId !== undefined ? { repository_id: repositoryId } : {}),
    kind: rawKind as { type: string; [k: string]: unknown },
  };
}

/** Map a live `vox://agent-events` frame or replay frame to dashboard/chat stream item shape. */
export function mapAgentEvent(e: AgentEventFrame): StreamItem {
  const frame = normalizeAgentEventFrame(e);
  const kind = frame.kind;
  const type = kind.type;
  const tag = AGENT_EVENT_LABELS[type] ?? type.replace(/_/g, ' ').toUpperCase();
  const agentId = kind.agent_id != null ? String(kind.agent_id) : undefined;

  let title = type.replace(/_/g, ' ');
  let body = '';
  switch (type) {
    case 'token_streamed':
      title = `Token · ${agentId ?? '?'}`;
      body = String(kind.text ?? '');
      break;
    case 'task_started':
    case 'task_submitted':
    case 'task_phase_changed':
    case 'task_completed':
    case 'task_failed':
      title = `${tag} · task ${kind.task_id ?? '?'}`;
      body = kind.phase
        ? `phase: ${kind.phase}`
        : kind.error
          ? `error: ${kind.error}`
          : agentId
            ? `agent ${agentId}`
            : '';
      break;
    case 'agent_spawned':
    case 'agent_retired':
      title = `${tag} · agent ${agentId ?? '?'}`;
      break;
    case 'snapshot_captured':
      title = `${tag} · ${kind.snapshot_id ?? 'snapshot'}`;
      body = typeof kind.description === 'string' ? kind.description : '';
      break;
    case 'activity_changed':
      title = `${tag} · agent ${agentId ?? '?'}`;
      body = typeof kind.activity === 'string' ? kind.activity : '';
      break;
    case 'tool_call_started':
    case 'tool_call_completed': {
      const toolName = normalizeOptString(kind.tool_name) ?? 'tool';
      const status =
        normalizeOptString(kind.status) ??
        (type === 'tool_call_started'
          ? 'started'
          : kind.ok === false
            ? 'error'
            : 'ok');
      title = `${tag} · ${toolName}`;
      body = normalizeOptString(kind.session_id)
        ? `${status} · session ${String(kind.session_id)}`
        : status;
      break;
    }
    default:
      body = typeof kind.description === 'string' ? kind.description : '';
  }

  const isFailed = type === 'task_failed';
  const taskId = parseNumericTaskId(kind.task_id);
  const safeId =
    typeof frame.id === 'number' && Number.isNaN(frame.id) ? '0' : String(frame.id);

  return {
    id: safeId,
    kind: isFailed ? 'doubted' : 'agent',
    tag,
    title,
    body,
    ts: frame.timestamp_ms
      ? new Date(frame.timestamp_ms).toLocaleTimeString()
      : 'now',
    ...(taskId != null ? { taskId } : {}),
    metadata: {
      eventType: type,
      agentId,
      timestampMs: frame.timestamp_ms ?? 0,
      ...(frame.replay
        ? { replay: true, ...(frame.op_id !== undefined ? { opId: frame.op_id } : {}) }
        : {}),
      ...(typeof kind.phase === 'string' ? { phase: kind.phase } : {}),
      ...(typeof kind.cost_usd === 'number' ? { costUsd: kind.cost_usd } : {}),
      ...(typeof kind.tool_name === 'string' ? { toolName: kind.tool_name } : {}),
      ...(typeof kind.status === 'string' ? { status: kind.status } : {}),
      ...(typeof kind.session_id === 'string' ? { sessionId: kind.session_id } : {}),
      ...(typeof kind.project_id === 'string' ? { projectId: kind.project_id } : {}),
      ...(typeof kind.repository_id === 'string' ? { repositoryId: kind.repository_id } : {}),
      ...(typeof kind.ok === 'boolean' ? { ok: kind.ok } : {}),
    },
  };
}
