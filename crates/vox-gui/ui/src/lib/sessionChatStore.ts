/**
 * Per-session chat state: Loquela composer and Chat surface share one store keyed by session_id.
 */

import {
  type AgentEventFrame,
  type ChatMessage,
  type ChatState,
  chatReducer,
  initialChatState,
} from './chatCorrelation';
import {
  type NormalizedAgentEventFrame,
  normalizeAgentEventFrame,
} from './mapAgentEvent';

export interface SessionChatStore {
  sessions: Record<string, ChatState>;
  /** task_id → session_id for routing agent events */
  taskToSession: Record<string, string>;
  /** Unroutable token_streamed/task_started frames buffered until the
   *  submit that owns them resolves; replayed in `submitResolved`. Fixes
   *  the token-loss race where task_started precedes submitResolved. */
  pending: AgentEventFrame[];
  /** Seen replay op_ids namespaced as `${repoOrScope}::${op_id}` to guarantee idempotent replay frame handling. */
  seenReplayOpIds?: Record<string, true>;
  /** Insertion-ordered ring tracking seen replay keys so eviction is FIFO instead of Object.keys numeric sort. */
  seenReplayOpIdOrder?: string[];
}

export const initialSessionChatStore: SessionChatStore = {
  sessions: {},
  taskToSession: {},
  pending: [],
  seenReplayOpIds: {},
  seenReplayOpIdOrder: [],
};

const MAX_SEEN_REPLAY_OP_IDS = 500;

function extractReplayKey(frame: NormalizedAgentEventFrame): string | undefined {
  let opId: string | undefined;
  if (frame.replay) {
    opId = typeof frame.op_id === 'string' && frame.op_id.trim() ? frame.op_id.trim() : undefined;
  } else {
    const idStr = String(frame.id);
    if (idStr.startsWith('replay:') && idStr.length > 'replay:'.length) {
      const suffix = idStr.slice('replay:'.length).trim();
      if (suffix && suffix.toLowerCase() !== 'undefined' && suffix.toLowerCase() !== 'nan') {
        opId = suffix;
      }
    }
  }
  if (!opId) return undefined;
  const rawScope =
    typeof frame.repository_id === 'string' && frame.repository_id.trim()
      ? frame.repository_id.trim()
      : typeof frame.kind?.repository_id === 'string' && frame.kind.repository_id.trim()
        ? frame.kind.repository_id.trim()
        : 'default';
  return `${rawScope}::${opId}`;
}

function recordReplayOpId(
  seen: Record<string, true> | undefined,
  order: string[] | undefined,
  key: string,
): { seenReplayOpIds: Record<string, true>; seenReplayOpIdOrder: string[] } {
  const prevSeen = seen ?? {};
  const prevOrder = order ?? (Object.keys(prevSeen).length > 0 ? Object.keys(prevSeen) : []);
  if (prevSeen[key]) {
    return { seenReplayOpIds: prevSeen, seenReplayOpIdOrder: prevOrder };
  }
  const nextOrder = [...prevOrder, key];
  if (nextOrder.length > MAX_SEEN_REPLAY_OP_IDS) {
    const trimmedOrder = nextOrder.slice(nextOrder.length - MAX_SEEN_REPLAY_OP_IDS);
    const trimmedSeen: Record<string, true> = {};
    for (const k of trimmedOrder) {
      trimmedSeen[k] = true;
    }
    return { seenReplayOpIds: trimmedSeen, seenReplayOpIdOrder: trimmedOrder };
  }
  return {
    seenReplayOpIds: { ...prevSeen, [key]: true },
    seenReplayOpIdOrder: nextOrder,
  };
}

/** Replay window for unroutable frames: anything older than this (relative
 *  to the newest buffered frame) is a lost cause, not a race, and is evicted. */
const PENDING_REPLAY_WINDOW_MS = 30_000;
/** Hard cap so a runaway stream cannot grow the buffer without bound. */
const PENDING_MAX_FRAMES = 200;
/** Frame types that participate in the submit race and are worth holding. */
const BUFFERABLE_TYPES = new Set(['token_streamed', 'task_started']);

function bufferPending(
  pending: AgentEventFrame[],
  norm: NormalizedAgentEventFrame,
): AgentEventFrame[] {
  const replayKey = extractReplayKey(norm);
  if (replayKey && pending.some((f) => extractReplayKey(f as NormalizedAgentEventFrame) === replayKey)) {
    return pending;
  }
  const cutoff = norm.timestamp_ms - PENDING_REPLAY_WINDOW_MS;
  return [...pending.filter((f) => f.timestamp_ms >= cutoff), norm].slice(-PENDING_MAX_FRAMES);
}

export type SessionChatAction =
  | { type: 'submit'; sessionId: string; runId: string; prompt: string }
  | { type: 'submitResolved'; sessionId: string; runId: string; taskId: string; repositoryId?: string | null }
  | { type: 'failRun'; sessionId: string; runId: string; error: string }
  | { type: 'agentEvent'; event: AgentEventFrame }
  | { type: 'hydrate'; sessionId: string; messages: ChatMessage[] }
  | { type: 'chatPending'; sessionId: string; tempId: string; userText: string }
  | {
      type: 'chatReplySettled';
      sessionId: string;
      tempId: string;
      result:
        | { ok: true; message: ChatMessage }
        | { ok: false; error: string };
    };

function ensureSession(store: SessionChatStore, sessionId: string): ChatState {
  return store.sessions[sessionId] ?? initialChatState;
}

function withSession(
  store: SessionChatStore,
  sessionId: string,
  state: ChatState,
): SessionChatStore {
  return {
    ...store,
    sessions: { ...store.sessions, [sessionId]: state },
  };
}

/** Remove every `agent_id -> task_id` entry referencing `taskId`. */
export function clearAgentMappingsForTask(
  state: ChatState,
  taskId: string | undefined,
): ChatState {
  if (!taskId) return state;
  let changed = false;
  const agentToTask: Record<string, string> = {};
  for (const [agentId, mappedTaskId] of Object.entries(state.agentToTask)) {
    if (mappedTaskId === taskId) {
      changed = true;
    } else {
      agentToTask[agentId] = mappedTaskId;
    }
  }
  return changed ? { ...state, agentToTask } : state;
}

/** Remove the `agent_id -> task_id` entry for `agentId`, if present. */
export function clearAgentMapping(state: ChatState, agentId: unknown): ChatState {
  if (agentId == null) return state;
  const key = String(agentId);
  if (!key || !(key in state.agentToTask)) return state;
  const agentToTask = { ...state.agentToTask };
  // toestub-ignore(vox/ui/layout-and-perf-hazards) -- shallow-clone key removal (not V8 dictionary-mode hot path)
  delete agentToTask[key];
  return { ...state, agentToTask };
}

/** Resolve which session should receive a live agent event. */
export function resolveSessionForEvent(store: SessionChatStore, event: AgentEventFrame): string | undefined {
  const kind = event.kind ?? { type: 'unknown' };
  const type = kind.type ?? 'unknown';

  if (
    type === 'task_started' ||
    type === 'task_submitted' ||
    type === 'task_completed' ||
    type === 'task_failed' ||
    type === 'task_cancelled' ||
    type === 'task_phase_changed'
  ) {
    const taskId = kind.task_id != null ? String(kind.task_id) : '';
    const repoId = typeof kind.repository_id === 'string' ? kind.repository_id.trim() : '';
    if (taskId && repoId) {
      const scoped = store.taskToSession[`${repoId}:${taskId}`];
      if (scoped) return scoped;
      if (kind.session_id != null && String(kind.session_id)) return String(kind.session_id);
      return undefined;
    }
    if (taskId && store.taskToSession[taskId]) return store.taskToSession[taskId];
    if (kind.session_id != null && String(kind.session_id)) return String(kind.session_id);
  }

  if (
    (type === 'tool_call_started' || type === 'tool_call_completed') &&
    kind.session_id != null &&
    String(kind.session_id)
  ) {
    return String(kind.session_id);
  }

  if (type === 'snapshot_captured' && kind.session_id != null && String(kind.session_id)) {
    return String(kind.session_id);
  }

  // Task G1: the sync chat path (`chat_turn`'s `run_sync` -> `vox_chat_message`
  // -> `run_agent_turn`) streams tokens with no background task/agent
  // correlation at all -- there is no `task_started`/`submitResolved` for a
  // sync turn to populate `agentToTask`/`taskToSession` with. When the
  // orchestrator sets `TokenStreamed.session_id` (real for the sync path,
  // `None`/absent for the pre-existing background `AiTaskProcessor` stream),
  // route directly to that session instead of falling through to the
  // agent-scan below, which would never find anything for a sync turn.
  if (type === 'token_streamed' && kind.session_id != null && String(kind.session_id)) {
    return String(kind.session_id);
  }

  if (
    type === 'token_streamed' ||
    type === 'tool_timed_out' ||
    type === 'activity_changed' ||
    type === 'snapshot_captured' ||
    type === 'cost_incurred'
  ) {
    const agentId = kind.agent_id != null ? String(kind.agent_id) : '';
    if (agentId) {
      for (const [sessionId, state] of Object.entries(store.sessions)) {
        if (state.agentToTask[agentId]) return sessionId;
      }
    }
  }

  return undefined;
}

export function getSessionMessages(store: SessionChatStore, sessionId: string): ChatMessage[] {
  return store.sessions[sessionId]?.messages ?? [];
}

export function sessionChatReducer(store: SessionChatStore, action: SessionChatAction): SessionChatStore {
  switch (action.type) {
    case 'submit': {
      const sid = action.sessionId;
      const prev = ensureSession(store, sid);
      const next = chatReducer(prev, {
        type: 'submit',
        runId: action.runId,
        prompt: action.prompt,
      });
      return withSession(store, sid, next);
    }

    case 'submitResolved': {
      const sid = action.sessionId;
      const taskId = String(action.taskId);
      const prev = ensureSession(store, sid);
      const resolved = chatReducer(prev, {
        type: 'submitResolved',
        runId: action.runId,
        taskId,
      });
      const repoId =
        typeof action.repositoryId === 'string' ? action.repositoryId.trim() : '';
      const mapKey = repoId ? `${repoId}:${taskId}` : taskId;
      let next: SessionChatStore = {
        ...withSession(store, sid, resolved),
        taskToSession: { ...store.taskToSession, [mapKey]: sid },
      };
      // Replay frames that raced ahead of this resolution, in arrival
      // order. Frames that are STILL unroutable re-buffer themselves via
      // the agentEvent case, so nothing is lost or reordered.
      const queued = next.pending;
      if (queued.length > 0) {
        next = { ...next, pending: [] };
        for (const event of queued) {
          next = sessionChatReducer(next, { type: 'agentEvent', event });
        }
      }
      return next;
    }

    case 'failRun': {
      const sid = action.sessionId;
      const prev = ensureSession(store, sid);
      const failed = chatReducer(prev, {
        type: 'failRun',
        runId: action.runId,
        error: action.error,
      });
      const failedTaskIds = new Set<string>();
      for (const [tid, rid] of Object.entries(prev.taskToRun)) {
        if (rid === action.runId) failedTaskIds.add(tid);
      }
      for (const msg of failed.messages) {
        if (msg.role === 'assistant' && msg.runId === action.runId && msg.taskId) {
          failedTaskIds.add(msg.taskId);
        }
      }
      let next = failed;
      for (const tid of failedTaskIds) {
        next = clearAgentMappingsForTask(next, tid);
      }
      return withSession(store, sid, next);
    }

    case 'agentEvent': {
      const normalized = normalizeAgentEventFrame(action.event);
      const replayKey = extractReplayKey(normalized);
      if (replayKey && store.seenReplayOpIds?.[replayKey]) {
        return store;
      }

      const kind = normalized.kind;
      let taskToSession = store.taskToSession;
      if (kind.type === 'task_started' && kind.task_id != null) {
        const taskId = String(kind.task_id);
        const repoId = typeof kind.repository_id === 'string' ? kind.repository_id.trim() : '';
        const mapKey = repoId ? `${repoId}:${taskId}` : taskId;
        const sid =
          kind.session_id != null
            ? String(kind.session_id)
            : (store.taskToSession[mapKey] ?? (!repoId ? store.taskToSession[taskId] : undefined));
        if (sid) {
          taskToSession = { ...taskToSession, [mapKey]: sid };
        }
      }

      const base = { ...store, taskToSession };
      const sessionId = resolveSessionForEvent(base, normalized);
      if (!sessionId) {
        // Race: token_streamed/task_started can precede submitResolved (no
        // task→session mapping yet, no session_id on the frame). Buffer
        // instead of dropping; `submitResolved` replays the queue.
        if (BUFFERABLE_TYPES.has(kind.type)) {
          return { ...base, pending: bufferPending(base.pending, normalized) };
        }
        if (replayKey) {
          const recorded = recordReplayOpId(base.seenReplayOpIds, base.seenReplayOpIdOrder, replayKey);
          return { ...base, ...recorded };
        }
        return base;
      }

      const withSeen = replayKey
        ? {
            ...base,
            ...recordReplayOpId(base.seenReplayOpIds, base.seenReplayOpIdOrder, replayKey),
          }
        : base;

      const prev = ensureSession(withSeen, sessionId);
      let next = chatReducer(prev, { type: 'agentEvent', event: normalized });
      if (
        kind.type === 'task_failed' ||
        kind.type === 'task_cancelled' ||
        kind.type === 'task_completed'
      ) {
        if (kind.task_id != null) {
          next = clearAgentMappingsForTask(next, String(kind.task_id));
        }
        if (kind.agent_id != null) {
          next = clearAgentMapping(next, kind.agent_id);
        }
      } else if (kind.type === 'tool_timed_out') {
        if (kind.agent_id != null) {
          next = clearAgentMapping(next, kind.agent_id);
        }
        if (kind.task_id != null) {
          next = clearAgentMappingsForTask(next, String(kind.task_id));
        }
      }
      return withSession(withSeen, sessionId, next);
    }

    case 'chatPending': {
      const sid = action.sessionId;
      const prev = ensureSession(store, sid);
      const next = chatReducer(prev, {
        type: 'chatPending',
        sessionId: sid,
        tempId: action.tempId,
        userText: action.userText,
      });
      return withSession(store, sid, next);
    }

    case 'chatReplySettled': {
      const sid = action.sessionId;
      const prev = ensureSession(store, sid);
      const next = chatReducer(prev, {
        type: 'chatReplySettled',
        sessionId: sid,
        tempId: action.tempId,
        result: action.result,
      });
      return withSession(store, sid, next);
    }

    case 'hydrate': {
      const sid = action.sessionId;
      const existing = store.sessions[sid];
      if (!existing || existing.messages.length === 0) {
        return withSession(store, sid, {
          ...initialChatState,
          messages: action.messages,
        });
      }
      const seenDbIds = new Set<string>();
      const dbRoleTaskIds = new Set<string>();
      const dbRoleTextKeys = new Set<string>();
      const dbMessages: ChatMessage[] = [];
      const roleTaskKey = (role: string, taskId: string) => `${role}\u0000${taskId}`;
      const roleTextKey = (role: string, text: string) => `${role}\u0000${text.trim()}`;

      for (const msg of action.messages) {
        if (seenDbIds.has(msg.id)) continue;
        seenDbIds.add(msg.id);
        dbMessages.push(msg);
        if (msg.taskId) {
          dbRoleTaskIds.add(roleTaskKey(msg.role, String(msg.taskId)));
        }
        const text = msg.text.trim();
        if (text) {
          dbRoleTextKeys.add(roleTextKey(msg.role, text));
        }
        const err = msg.error?.trim();
        if (err) {
          dbRoleTextKeys.add(roleTextKey(msg.role, err));
        }
      }

      const isSettledLocal = (mStatus: ChatMessage['status']) =>
        mStatus === 'done' || mStatus === 'failed';
      const matchesDb = (m: ChatMessage): boolean => {
        if (seenDbIds.has(m.id)) return true;
        if (m.taskId && dbRoleTaskIds.has(roleTaskKey(m.role, String(m.taskId)))) {
          return true;
        }
        if (isSettledLocal(m.status)) {
          const text = m.text.trim();
          if (text && dbRoleTextKeys.has(roleTextKey(m.role, text))) {
            return true;
          }
          const err = m.error?.trim();
          if (err && dbRoleTextKeys.has(roleTextKey(m.role, err))) {
            return true;
          }
        }
        return false;
      };

      const isRetainableLocal = (m: ChatMessage) =>
        m.status === 'done' ||
        m.status === 'pending' ||
        m.status === 'streaming' ||
        m.status === 'failed' ||
        Boolean(m.error);

      const localOnly: ChatMessage[] = [];
      const seenLocalIds = new Set<string>();
      for (const msg of existing.messages) {
        if (seenLocalIds.has(msg.id) || matchesDb(msg)) continue;
        if (isRetainableLocal(msg)) {
          seenLocalIds.add(msg.id);
          localOnly.push(msg);
        }
      }
      return withSession(store, sid, {
        ...existing,
        messages: [...dbMessages, ...localOnly],
      });
    }

    default:
      return store;
  }
}
