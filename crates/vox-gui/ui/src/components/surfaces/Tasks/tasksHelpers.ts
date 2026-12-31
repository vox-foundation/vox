import { formatTaskHandle } from '../../../lib/taskHandle';
import { priorityLabel } from '../../../lib/taskPriority';
import type { PlanNodeDto } from '../../../transport';

export interface HopperTaskDto {
  item_id: string;
  intent: string;
  priority: number;
  state: string;
  task_id: number;
  session_id?: string | null;
  chat_session_id?: string | null;
  agent_id?: string | null;
  remote_node?: string | null;
  project_id?: string | null;
  repository_id?: string | null;
  orch_task_id?: number | null;
  queue_reason?: string | null;
}

export interface TaskRow {
  id: number | string;
  description: string;
  priority: string; // 'urgent' | 'normal' | 'background' (normalized by the Tauri DTO)
  lifecycle: string; // 'queued' | 'in_progress' | 'blocked' | 'completed' | 'cancelled' | 'failed' | 'unknown'
  agent_id: number | string | null;
  session_id: string | null;
  chat_session_id?: string | null;
  estimated_complexity: number;
  depends_on: (number | string)[];
  write_files: string[];
  read_files?: string[];
  remote_node: string | null;
  origin: 'hopper' | 'orchestrator' | 'plan';
  orch_task_id?: number | null;
  project_id?: string | null;
  repository_id?: string | null;
  queue_reason?: string | null;
  plan_session_id?: string | null;
  plan_version?: number | null;
  plan_node_id?: string | null;
  handle?: string;
}

export interface GroupedTasks {
  inProgress: TaskRow[];
  queued: TaskRow[];
  blocked: TaskRow[];
  completed: TaskRow[];
  cancelled: TaskRow[];
  failed: TaskRow[];
}

const PRIORITY_ORDER: Record<string, number> = { urgent: 0, normal: 1, background: 2 };

export function groupTasks(rows: TaskRow[]): GroupedTasks {
  const inProgress = rows.filter(t => t.lifecycle === 'in_progress');
  const blocked = rows.filter(t => t.lifecycle === 'blocked');
  const completed = rows.filter(t => t.lifecycle === 'completed');
  const cancelled = rows.filter(t => t.lifecycle === 'cancelled');
  const failed = rows.filter(t => t.lifecycle === 'failed');
  const queued = rows
    .filter(
      t =>
        t.lifecycle !== 'in_progress' &&
        t.lifecycle !== 'blocked' &&
        t.lifecycle !== 'completed' &&
        t.lifecycle !== 'cancelled' &&
        t.lifecycle !== 'failed',
    )
    .sort(
      (a, b) =>
        (PRIORITY_ORDER[a.priority] ?? 1) - (PRIORITY_ORDER[b.priority] ?? 1) ||
        String(a.id).localeCompare(String(b.id)),
    );
  return { inProgress, queued, blocked, completed, cancelled, failed };
}

/**
 * Map each task id to the other queued task ids that write at least one of the
 * same files. The orchestrator serializes these via file locks (and may split
 * VCS changes); surfacing it tells the user why two tasks won't run in parallel.
 */
export function findWriteOverlaps(rows: TaskRow[]): Map<string | number, (string | number)[]> {
  const byFile = new Map<string, (string | number)[]>();
  for (const t of rows) {
    for (const f of t.write_files) {
      const list = byFile.get(f) ?? [];
      list.push(t.id);
      byFile.set(f, list);
    }
  }
  const out = new Map<string | number, (string | number)[]>();
  for (const ids of byFile.values()) {
    if (ids.length < 2) continue;
    for (const id of ids) {
      const others = ids.filter(o => o !== id);
      const cur = out.get(id) ?? [];
      out.set(id, [...new Set([...cur, ...others])].sort((a, b) => String(a).localeCompare(String(b))));
    }
  }
  return out;
}

/**
 * Map raw hopper task DTOs into display rows, marking any task gated by a
 * pending needs-you feedback item as 'blocked'. Shared by TasksView's
 * self-fetch path and its shared-attention-inbox path so both derive rows
 * identically regardless of where the underlying data came from.
 */
export function mapHopperTasksToRows(tasks: HopperTaskDto[], gatedTaskIds: Set<number>): TaskRow[] {
  return tasks.map(dto => ({
    id: dto.item_id,
    description: dto.intent,
    priority: priorityLabel(dto.priority),
    lifecycle: dto.orch_task_id != null && gatedTaskIds.has(dto.orch_task_id)
      ? 'blocked'
      : dto.state === 'assigned'
      ? 'in_progress'
      : dto.state === 'inbox'
      ? 'queued'
      : dto.state === 'done'
      ? 'completed'
      : dto.state === 'cancelled'
      ? 'cancelled'
      : dto.state === 'failed'
      ? 'failed'
      : 'unknown',
    agent_id: dto.agent_id ?? null,
    session_id: dto.session_id ?? null,
    chat_session_id: dto.chat_session_id ?? null,
    // Not persisted by the hopper store (sqlite_store.rs) — real values for
    // these arrive on orchestrator-origin rows via the merge-view read.
    estimated_complexity: 1,
    depends_on: [],
    write_files: [],
    remote_node: dto.remote_node ?? null,
    origin: 'hopper' as const,
    orch_task_id: dto.orch_task_id ?? null,
    project_id: dto.project_id ?? null,
    repository_id: dto.repository_id ?? null,
    queue_reason: dto.queue_reason ?? null,
    handle: formatTaskHandle({ origin: 'hopper', itemId: dto.item_id }),
  }));
}

export interface OrchestratorTaskDto {
  id: number;
  description: string;
  priority: string;   // normalized lowercase by the Tauri command
  lifecycle: string;  // normalized snake_case by the Tauri command
  agent_id: number | null;
  session_id: string | null;
  chat_session_id?: string | null;
  project_id?: string | null;
  repository_id?: string | null;
  estimated_complexity: number;
  depends_on: number[];
  write_files: string[];
  read_files?: string[];
  remote_node: string | null;
}

/** Orchestrator task-graph rows (chat submissions land here) mapped into the
 *  same TaskRow shape as hopper rows, origin-tagged for the merge-view. */
export function mapOrchestratorTasksToRows(
  tasks: OrchestratorTaskDto[],
  gatedTaskIds: Set<number>,
): TaskRow[] {
  return tasks.map(t => ({
    id: t.id,
    description: t.description,
    priority: t.priority,
    lifecycle: gatedTaskIds.has(t.id) ? 'blocked' : t.lifecycle,
    agent_id: t.agent_id,
    session_id: t.session_id,
    chat_session_id: t.chat_session_id ?? null,
    estimated_complexity: t.estimated_complexity,
    depends_on: t.depends_on,
    write_files: t.write_files,
    ...(t.read_files !== undefined ? { read_files: t.read_files } : {}),
    remote_node: t.remote_node,
    ...(t.project_id !== undefined ? { project_id: t.project_id } : {}),
    ...(t.repository_id !== undefined ? { repository_id: t.repository_id } : {}),
    origin: 'orchestrator' as const,
    handle: formatTaskHandle({ origin: 'orchestrator', taskId: t.id }),
  }));
}

function mapPlanNodeLifecycle(status: PlanNodeDto['status']): string {
  switch (status) {
    case 'in_progress':
      return 'in_progress';
    case 'completed':
      return 'completed';
    case 'failed':
      return 'failed';
    case 'cancelled':
    case 'superseded':
      return 'cancelled';
    case 'blocked_on_approval':
      return 'blocked';
    case 'pending':
    default:
      return 'queued';
  }
}

/**
 * Map plan nodes (`PlanNodeDto`) into unified `TaskRow` entries tagged with
 * `origin: 'plan'` and canonical handle `"plan:<planSessionId>:<node_id>"`.
 */
export function mapPlanNodesToRows(
  nodes: PlanNodeDto[],
  planSessionId: string,
  projectId?: string | null,
  repositoryId?: string | null,
  planVersion = 1,
): TaskRow[] {
  return nodes.map((node) => ({
    id: node.node_id,
    description: node.description,
    priority: 'normal',
    lifecycle: mapPlanNodeLifecycle(node.status),
    agent_id: null,
    session_id: planSessionId,
    chat_session_id: planSessionId,
    estimated_complexity: 1,
    depends_on: [],
    write_files: [],
    remote_node: null,
    origin: 'plan' as const,
    project_id: projectId ?? null,
    repository_id: repositoryId ?? null,
    queue_reason: node.status === 'blocked_on_approval' ? 'waiting_on_approval' : null,
    plan_session_id: planSessionId,
    plan_version: planVersion,
    plan_node_id: node.node_id,
    handle: `plan:${planSessionId}:${node.node_id}`,
  }));
}

/**
 * Deduplicate hopper rows whose explicit `orch_task_id` link matches an
 * orchestrator row present in the same merged list. Never dedupes on hash or text.
 */
export function dedupeLinkedTaskRows(rows: TaskRow[]): TaskRow[] {
  const orchIds = new Set<number>();
  for (const r of rows) {
    if (r.origin === 'orchestrator') {
      const numericId = typeof r.id === 'number' ? r.id : Number(r.id);
      if (Number.isInteger(numericId) && numericId >= 0) {
        orchIds.add(numericId);
      }
    }
  }
  if (orchIds.size === 0) return rows;
  return rows.filter(
    r => !(r.origin === 'hopper' && r.orch_task_id != null && orchIds.has(r.orch_task_id)),
  );
}

export function filterBySession(rows: TaskRow[], sessionId: string | null): TaskRow[] {
  if (!sessionId) return rows;
  return rows.filter(t => t.session_id === sessionId || t.chat_session_id === sessionId);
}

export function cyclePriority(p: string): string {
  if (p === 'background') return 'normal';
  if (p === 'normal') return 'urgent';
  if (p === 'urgent') return 'background';
  return 'normal';
}
