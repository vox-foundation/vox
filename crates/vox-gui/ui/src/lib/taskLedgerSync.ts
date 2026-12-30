/**
 * Bi-directional Human <-> LLM Task Ledger CAS Revision & Delta Synchronization Bus.
 *
 * Bridges `ChatExecutionRail`, `PlanPanel`, and `Loquela` so that user task mutations
 * (add, rename, status toggle, priority reorder, remove, doubt, force-verify, approve)
 * increment a monotonic CAS revision (`rev`) and emit a structured `<task_ledger_delta>`
 * envelope for the LLM's next turn without clobbering concurrent agent updates.
 */

export type TaskLedgerOpKind =
  | 'add'
  | 'edit'
  | 'rename'
  | 'status'
  | 'priority'
  | 'remove'
  | 'doubt'
  | 'verify'
  | 'approve';

export interface TaskLedgerDeltaEntry {
  rev: number;
  tsMs: number;
  kind: TaskLedgerOpKind;
  taskId: string;
  summary: string;
  title?: string;
  status?: string;
  priority?: number;
  reason?: string;
  actor?: 'human' | 'llm';
  origin?: 'hopper' | 'orchestrator' | 'plan';
  planSessionId?: string | null;
  sessionId?: string | null;
}

export interface TaskLedgerSnapshot {
  rev: number;
  lastAckedRev: number;
  pendingDeltas: TaskLedgerDeltaEntry[];
}

export interface TaskLedgerDeltaEventDetail {
  scopeKey: string;
  delta: TaskLedgerDeltaEntry | null;
  entry: TaskLedgerDeltaEntry | null;
  snapshot: TaskLedgerSnapshot;
}

export const TASK_LEDGER_DELTA_EVENT = 'vox:task-ledger-delta';

interface LedgerScopeState {
  currentRev: number;
  lastAckedRev: number;
  pendingDeltas: TaskLedgerDeltaEntry[];
}

export function makeTaskLedgerScopeKey(
  projectId?: string | null,
  sessionId?: string | null,
): string {
  return `${projectId?.trim() || 'default'}::${sessionId?.trim() || 'default'}`;
}

const scopeStates = new Map<string, LedgerScopeState>();
let activeScopeKey = makeTaskLedgerScopeKey();

function getOrCreateScopeState(scopeKey: string): LedgerScopeState {
  let state = scopeStates.get(scopeKey);
  if (!state) {
    state = { currentRev: 1, lastAckedRev: 1, pendingDeltas: [] };
    scopeStates.set(scopeKey, state);
  }
  return state;
}

export function setActiveTaskLedgerScope(
  projectId?: string | null,
  sessionId?: string | null,
): string {
  activeScopeKey = makeTaskLedgerScopeKey(projectId, sessionId);
  getOrCreateScopeState(activeScopeKey);
  return activeScopeKey;
}

export function getTaskLedgerSnapshot(
  scopeKey: string = activeScopeKey,
): TaskLedgerSnapshot {
  const state = getOrCreateScopeState(scopeKey);
  return {
    rev: state.currentRev,
    lastAckedRev: state.lastAckedRev,
    pendingDeltas: [...state.pendingDeltas],
  };
}

export function recordTaskLedgerOp(
  op: Omit<TaskLedgerDeltaEntry, 'rev' | 'tsMs' | 'summary'> & { summary?: string },
  scopeKey: string = activeScopeKey,
): TaskLedgerDeltaEntry {
  const state = getOrCreateScopeState(scopeKey);
  state.currentRev += 1;
  const computedSummary =
    op.summary ??
    `${op.kind} ${op.taskId}${op.title ? ` "${op.title}"` : ''}${op.status ? ` -> ${op.status}` : ''}${op.priority != null ? ` (P${op.priority})` : ''}`;
  const entry: TaskLedgerDeltaEntry = {
    ...op,
    summary: computedSummary,
    rev: state.currentRev,
    tsMs: Date.now(),
  };
  state.pendingDeltas = [...state.pendingDeltas.slice(-24), entry];
  if (typeof window !== 'undefined') {
    window.dispatchEvent(
      new CustomEvent<TaskLedgerDeltaEventDetail>(TASK_LEDGER_DELTA_EVENT, {
        detail: {
          scopeKey,
          delta: entry,
          entry,
          snapshot: getTaskLedgerSnapshot(scopeKey),
        },
      }),
    );
  }
  return entry;
}

export function formatTaskLedgerDeltaBlock(snapshot = getTaskLedgerSnapshot()): string {
  if (snapshot.pendingDeltas.length === 0) {
    return `<task_ledger_delta base_rev="${snapshot.lastAckedRev}" head_rev="${snapshot.rev}" status="synced" />`;
  }
  const lines = snapshot.pendingDeltas.map(
    (d) => `  - [rev:${d.rev}] ${d.kind.toUpperCase()} (${d.taskId}): ${d.summary}`,
  );
  return `<task_ledger_delta base_rev="${snapshot.lastAckedRev}" head_rev="${snapshot.rev}">\n${lines.join('\n')}\n</task_ledger_delta>`;
}

export function acknowledgeTaskLedgerDeltas(
  upToRev?: number,
  scopeKey: string = activeScopeKey,
): TaskLedgerSnapshot {
  const state = getOrCreateScopeState(scopeKey);
  if (upToRev != null) {
    state.lastAckedRev = Math.max(state.lastAckedRev, upToRev);
    state.pendingDeltas = state.pendingDeltas.filter((entry) => entry.rev > upToRev);
  } else {
    state.lastAckedRev = state.currentRev;
    state.pendingDeltas = [];
  }
  const snap = getTaskLedgerSnapshot(scopeKey);
  if (typeof window !== 'undefined') {
    window.dispatchEvent(
      new CustomEvent<TaskLedgerDeltaEventDetail>(TASK_LEDGER_DELTA_EVENT, {
        detail: {
          scopeKey,
          delta: null,
          entry: null,
          snapshot: snap,
        },
      }),
    );
  }
  return snap;
}

export function __resetTaskLedgerForTests(): void {
  scopeStates.clear();
  activeScopeKey = makeTaskLedgerScopeKey();
}
