import { useEffect, useState } from 'react';
import {
  dedupeLinkedTaskRows,
  filterBySession,
  mapHopperTasksToRows,
  type TaskRow,
} from '../components/surfaces/Tasks/tasksHelpers';
import type { ChatExecutionTask } from '../components/surfaces/Chat/ChatExecutionRail';
import { sanitizeErrorForToast } from '../lib/backendGuard';
import { formatTaskHandle } from '../lib/taskHandle';
import { priorityValue } from '../lib/taskPriority';
import { voxTransport, activityQuery, hopperList, type ActivityRowDto } from '../transport';

export const CHAT_EXECUTION_POLL_MS = 5_000;
export const CHAT_LOCK_ACTIVITY_LIMIT = 200;

function boundResourceId(raw: string, maxLen = 64): string {
  if (raw.length <= maxLen) return raw;
  return raw.slice(0, maxLen - 3) + '...';
}

export function lockStatesFromActivity(
  rows: ActivityRowDto[],
): Map<string, NonNullable<ChatExecutionTask['lock']>> {
  const result = new Map<string, NonNullable<ChatExecutionTask['lock']>>();
  if (!Array.isArray(rows)) return result;

  const seen = new Set<string>();

  for (const row of rows) {
    if (
      row.kind !== 'LockAcquired' &&
      row.kind !== 'LockReleased' &&
      row.kind !== 'LockWaiting'
    ) {
      continue;
    }
    if (!row.detail_json) continue;
    let detail: Record<string, unknown>;
    try {
      const parsed = JSON.parse(row.detail_json);
      if (!parsed || typeof parsed !== 'object') continue;
      detail = parsed as Record<string, unknown>;
    } catch {
      continue;
    }

    const resourcePath =
      typeof detail.resource_id === 'string'
        ? detail.resource_id
        : typeof detail.path === 'string'
          ? detail.path
          : null;

    if (typeof detail.task_id !== 'number' || !resourcePath) {
      continue;
    }

    const taskIdKey = String(detail.task_id);
    if (seen.has(taskIdKey)) {
      continue;
    }
    seen.add(taskIdKey);

    if (row.kind === 'LockAcquired') {
      result.set(taskIdKey, {
        resourceId: boundResourceId(resourcePath),
        state: 'holding',
      });
    } else if (row.kind === 'LockWaiting') {
      result.set(taskIdKey, {
        resourceId: boundResourceId(resourcePath),
        state: 'waiting',
      });
    }
  }

  return result;
}

function toChatExecutionTask(t: TaskRow): ChatExecutionTask {
  const origin = t.origin ?? 'orchestrator';
  const numericId = typeof t.id === 'number' ? t.id : Number(t.id);
  const handle =
    t.handle ??
    (origin === 'orchestrator' && Number.isInteger(numericId) && numericId >= 0
      ? formatTaskHandle({ origin: 'orchestrator', taskId: numericId })
      : formatTaskHandle({ origin: 'hopper', itemId: String(t.id) }));
  const rawRepoId = t.repository_id;
  const task: ChatExecutionTask = {
    id: String(t.id),
    title: t.description,
    status: t.lifecycle,
    priority: typeof t.priority === 'number' ? t.priority : priorityValue(t.priority),
    origin,
    handle,
    orchTaskId:
      origin === 'hopper'
        ? (t.orch_task_id ?? null)
        : Number.isInteger(numericId) && numericId >= 0
          ? numericId
          : null,
  };
  if (rawRepoId !== undefined) {
    task.repositoryId = rawRepoId ?? null;
  }
  return task;
}

export function mapOrchestratorTasksForSession(
  rows: TaskRow[],
  sessionId: string | undefined,
): ChatExecutionTask[] {
  if (!sessionId) return [];
  const tagged = rows.map(r => ({ ...r, origin: r.origin ?? ('orchestrator' as const) }));
  return dedupeLinkedTaskRows(filterBySession(tagged, sessionId)).map(toChatExecutionTask);
}

export interface ChatExecutionData {
  tasks: ChatExecutionTask[];
  error: string | null;
}

export function useChatExecutionData(sessionId: string | undefined): ChatExecutionData {
  const [tasks, setTasks] = useState<ChatExecutionTask[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!sessionId) {
      setTasks([]);
      setError(null);
      return;
    }

    let cancelled = false;

    const refresh = async () => {
      try {
        let nextError: string | null = null;
        // ponytail: client-side kind filter over the newest 200 session rows; add a multi-kind server filter if a busy session pushes an old still-held lock out of that window.
        const [rows, hopperRows, activityRows] = await Promise.all([
          voxTransport.listOrchestratorTasks(),
          typeof hopperList === 'function'
            ? hopperList().catch((err) => {
                nextError = sanitizeErrorForToast(err);
                return [];
              })
            : Promise.resolve([]),
          activityQuery({
            agent_id: null,
            kind: null,
            session_id: sessionId,
            limit: CHAT_LOCK_ACTIVITY_LIMIT,
            before_id: null,
          }).catch((err) => {
            if (!nextError) nextError = sanitizeErrorForToast(err);
            return [];
          }),
        ]);
        if (cancelled) return;
        const orchForSession = (Array.isArray(rows) ? rows : []).map(r => ({
          ...r,
          origin: r.origin ?? ('orchestrator' as const),
        }));
        const hopperListRows = Array.isArray(hopperRows) ? hopperRows : [];
        const repoByHopperId = new Map<string, string | null>();
        for (const dto of hopperListRows) {
          if (dto && typeof dto.item_id === 'string' && 'repository_id' in dto) {
            repoByHopperId.set(dto.item_id, dto.repository_id ?? null);
          }
        }
        const hopperForSession = mapHopperTasksToRows(
          hopperListRows,
          new Set(),
        );
        const mappedTasks = dedupeLinkedTaskRows(
          filterBySession([...orchForSession, ...hopperForSession], sessionId),
        ).map(toChatExecutionTask);
        const lockMap = lockStatesFromActivity(activityRows);
        const tasksWithLocks = mappedTasks.map(t => {
          const lock = t.origin === 'orchestrator' ? lockMap.get(t.id) : undefined;
          const withLock = lock ? { ...t, lock } : t;
          if (t.origin === 'hopper' && repoByHopperId.has(t.id)) {
            return { ...withLock, repositoryId: repoByHopperId.get(t.id) ?? null };
          }
          return withLock;
        });
        const mappedOrchTaskIds = new Set(
          mappedTasks.filter(t => t.origin === 'orchestrator').map(t => t.id),
        );
        const syntheticTasks: ChatExecutionTask[] = [];
        for (const [taskId, lock] of lockMap.entries()) {
          if (lock.state === 'waiting' && !mappedOrchTaskIds.has(taskId)) {
            const numericTaskId = Number(taskId);
            const isNumeric = Number.isInteger(numericTaskId) && numericTaskId >= 0;
            syntheticTasks.push({
              id: taskId,
              title: 'Waiting for resource lock',
              status: 'waiting',
              origin: 'orchestrator',
              handle: isNumeric
                ? formatTaskHandle({ origin: 'orchestrator', taskId: numericTaskId })
                : taskId,
              orchTaskId: isNumeric ? numericTaskId : null,
              lock,
            });
          }
        }
        setTasks([...tasksWithLocks, ...syntheticTasks]);
        setError(nextError);
      } catch (err) {
        if (!cancelled) {
          setTasks([]);
          setError(sanitizeErrorForToast(err));
        }
      }
    };

    refresh();
    const id = window.setInterval(refresh, CHAT_EXECUTION_POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [sessionId]);

  return { tasks, error };
}
