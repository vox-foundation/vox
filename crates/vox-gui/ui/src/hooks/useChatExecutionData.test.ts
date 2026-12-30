import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { renderHook, act, waitFor } from '@testing-library/react';
import type { TaskRow } from '../components/surfaces/Tasks/tasksHelpers';
import type { RoutingSummary } from '../types/tauri';
import type { ActivityRowDto } from '../transport';
import {
  useChatExecutionData,
  mapOrchestratorTasksForSession,
  CHAT_EXECUTION_POLL_MS,
  CHAT_LOCK_ACTIVITY_LIMIT,
  lockStatesFromActivity,
} from './useChatExecutionData';

const mockListOrchestratorTasks = vi.fn();
const mockHopperList = vi.fn();
const mockGetRoutingSummaryLive = vi.fn();
const mockGetOrchestratorStatusBin = vi.fn();
const mockActivityQuery = vi.fn();

vi.mock('@msgpack/msgpack', () => ({
  decode: vi.fn(() => ({ peers: [{ id: 'p1' }, { id: 'p2' }] })),
}));

vi.mock('../transport', () => ({
  voxTransport: {
    listOrchestratorTasks: () => mockListOrchestratorTasks(),
    getRoutingSummaryLive: () => mockGetRoutingSummaryLive(),
    getOrchestratorStatusBin: () => mockGetOrchestratorStatusBin(),
  },
  hopperList: () => mockHopperList(),
  activityQuery: (filter: unknown) => mockActivityQuery(filter),
}));


const taskRow = (over: Partial<TaskRow>): TaskRow => ({
  id: 1,
  description: 'Fix CI',
  priority: 'normal',
  lifecycle: 'in_progress',
  agent_id: null,
  session_id: 'sess-a',
  estimated_complexity: 1,
  depends_on: [],
  write_files: [],
  remote_node: null,
  ...over,
});

const routingSummary = (preview: RoutingSummary['decision_preview']): RoutingSummary => ({
  active_model: 'deepseek/deepseek-flash',
  exploration_spent_usd: 0,
  exploration_budget_usd: 1,
  routing_priority: {
    efficiency: 50,
    precision: 50,
    latency: 50,
    availability: 50,
    balance: 50,
    mobile: 50,
  },
  arm_count: 1,
  model_count: 1,
  decision_preview: preview,
});

describe('mapOrchestratorTasksForSession', () => {
  it('filters list_orchestrator_tasks rows by session_id and preserves completed rows', () => {
    const rows = [
      taskRow({ id: 1, session_id: 'sess-a', description: 'Task A' }),
      taskRow({ id: 2, session_id: 'sess-b', description: 'Task B' }),
      taskRow({ id: 3, session_id: 'sess-a', description: 'Task C', lifecycle: 'completed' }),
    ];

    expect(mapOrchestratorTasksForSession(rows, 'sess-a')).toEqual([
      {
        id: '1',
        title: 'Task A',
        status: 'in_progress',
        priority: 1,
        origin: 'orchestrator',
        handle: 'orch:1',
        orchTaskId: 1,
      },
      {
        id: '3',
        title: 'Task C',
        status: 'completed',
        priority: 1,
        origin: 'orchestrator',
        handle: 'orch:3',
        orchTaskId: 3,
      },
    ]);
  });

  it('returns no tasks when session_id is empty', () => {
    const rows = [taskRow({ id: 1 })];
    expect(mapOrchestratorTasksForSession(rows, '')).toEqual([]);
  });
});

const activityRow = (over: Partial<ActivityRowDto>): ActivityRowDto => ({
  id: 1,
  ts_ms: 1000,
  agent_id: 'agent-1',
  session_id: 'sess-a',
  kind: 'LockAcquired',
  summary: 'Lock acquired',
  detail_json: JSON.stringify({ task_id: 1, path: 'db://a' }),
  ...over,
});

describe('lockStatesFromActivity', () => {
  it('derives holding lock state from newest row and respects LockReleased tombstones', () => {
    const rows = [
      activityRow({
        id: 3,
        kind: 'LockReleased',
        detail_json: JSON.stringify({ task_id: 5, path: 'db://a' }),
      }),
      activityRow({
        id: 2,
        kind: 'LockAcquired',
        detail_json: JSON.stringify({ task_id: 5, path: 'db://a' }),
      }),
      activityRow({
        id: 1,
        kind: 'LockAcquired',
        detail_json: JSON.stringify({ task_id: 7, path: 'db://b' }),
      }),
    ];

    const result = lockStatesFromActivity(rows);
    expect(result.get('7')).toEqual({ resourceId: 'db://b', state: 'holding' });
    expect(result.has('5')).toBe(false);
  });

  it('ignores rows whose detail_json is not JSON or lacks numeric task_id or string path', () => {
    const rows = [
      activityRow({ id: 1, kind: 'LockAcquired', detail_json: 'not valid json' }),
      activityRow({ id: 2, kind: 'LockAcquired', detail_json: JSON.stringify({ task_id: 'nan', path: 'db://a' }) }),
      activityRow({ id: 3, kind: 'LockAcquired', detail_json: JSON.stringify({ task_id: 10, path: 12345 }) }),
      activityRow({ id: 4, kind: 'LockAcquired', detail_json: JSON.stringify({ missing: true }) }),
      activityRow({ id: 5, kind: 'TaskStarted', detail_json: JSON.stringify({ task_id: 11, path: 'db://valid' }) }),
    ];

    const result = lockStatesFromActivity(rows);
    expect(result.size).toBe(0);
  });

  it('bounds long resource paths to 64 chars ending in an ellipsis', () => {
    const longPath = 'db://' + 'x'.repeat(300);
    const rows = [
      activityRow({
        id: 1,
        kind: 'LockAcquired',
        detail_json: JSON.stringify({ task_id: 42, path: longPath }),
      }),
    ];

    const result = lockStatesFromActivity(rows);
    const lock = result.get('42');
    expect(lock).toBeDefined();
    expect(lock?.resourceId.length).toBe(64);
    expect(lock?.resourceId.endsWith('...')).toBe(true);
  });

  it('derives waiting lock state from LockWaiting and handles supersession by LockAcquired and clearing by LockReleased', () => {
    const waitingRows = [
      activityRow({
        id: 1,
        kind: 'LockWaiting',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          type: 'lock_waiting',
          resource_id: 'db://orders/42',
          task_id: 88,
          session_id: 'sess-a',
        }),
      }),
    ];
    const waitingResult = lockStatesFromActivity(waitingRows);
    expect(waitingResult.get('88')).toEqual({
      resourceId: 'db://orders/42',
      state: 'waiting',
    });

    const acquiredSuperRows = [
      activityRow({
        id: 2,
        kind: 'LockAcquired',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          task_id: 88,
          path: 'db://orders/42',
        }),
      }),
      activityRow({
        id: 1,
        kind: 'LockWaiting',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          type: 'lock_waiting',
          resource_id: 'db://orders/42',
          task_id: 88,
          session_id: 'sess-a',
        }),
      }),
    ];
    const superResult = lockStatesFromActivity(acquiredSuperRows);
    expect(superResult.get('88')).toEqual({
      resourceId: 'db://orders/42',
      state: 'holding',
    });

    const releasedSuperRows = [
      activityRow({
        id: 3,
        kind: 'LockReleased',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          task_id: 88,
          path: 'db://orders/42',
        }),
      }),
      activityRow({
        id: 1,
        kind: 'LockWaiting',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          type: 'lock_waiting',
          resource_id: 'db://orders/42',
          task_id: 88,
          session_id: 'sess-a',
        }),
      }),
    ];
    const releasedResult = lockStatesFromActivity(releasedSuperRows);
    expect(releasedResult.has('88')).toBe(false);
  });
});

describe('useChatExecutionData', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.useRealTimers();
    mockActivityQuery.mockResolvedValue([]);
    mockHopperList.mockResolvedValue([]);
    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 10, session_id: 'sess-a', description: 'Rail task' }),
    ]);
    mockGetRoutingSummaryLive.mockResolvedValue(
      routingSummary({
        selected_model: 'mens-v1',
        discovery_state: 'explore',
        alternatives: [],
        rejection_reasons: [],
        intelligence_score: 0.5,
        efficiency_score: 0.5,
        latency_score: 0.5,
      }),
    );
    mockGetOrchestratorStatusBin.mockResolvedValue(new Uint8Array([0x80]));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("loads tasks for the active session; routing and mesh are not this hook's job", async () => {
    const { result } = renderHook(() => useChatExecutionData('sess-a'));

    await waitFor(() => expect(result.current.tasks).toHaveLength(1));
    expect(result.current.tasks[0]).toEqual({
      id: '10',
      title: 'Rail task',
      status: 'in_progress',
      priority: 1,
      origin: 'orchestrator',
      handle: 'orch:10',
      orchTaskId: 10,
    });
    expect(Object.keys(result.current)).toEqual(['tasks', 'error']);
    expect(result.current.error).toBeNull();
    expect(mockListOrchestratorTasks).toHaveBeenCalled();
    expect(mockGetRoutingSummaryLive).not.toHaveBeenCalled();
    expect(mockGetOrchestratorStatusBin).not.toHaveBeenCalled();
  });

  it('queries activity log with session_id and attaches holding lock to matching task', async () => {
    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 7, session_id: 'sess-a', description: 'Task 7' }),
    ]);
    mockActivityQuery.mockResolvedValue([
      activityRow({
        id: 1,
        kind: 'LockAcquired',
        session_id: 'sess-a',
        detail_json: JSON.stringify({ task_id: 7, path: 'db://b' }),
      }),
    ]);

    const { result } = renderHook(() => useChatExecutionData('sess-a'));

    await waitFor(() => expect(result.current.tasks).toHaveLength(1));
    expect(result.current.tasks[0]).toEqual({
      id: '7',
      title: 'Task 7',
      status: 'in_progress',
      priority: 1,
      origin: 'orchestrator',
      handle: 'orch:7',
      orchTaskId: 7,
      lock: { resourceId: 'db://b', state: 'holding' },
    });
    expect(mockActivityQuery).toHaveBeenCalledWith({
      agent_id: null,
      kind: null,
      session_id: 'sess-a',
      limit: CHAT_LOCK_ACTIVITY_LIMIT,
      before_id: null,
    });
  });

  it('still loads tasks when activityQuery rejects', async () => {
    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 7, session_id: 'sess-a', description: 'Task 7' }),
    ]);
    mockActivityQuery.mockRejectedValue(new Error('activity db unavailable'));

    const { result } = renderHook(() => useChatExecutionData('sess-a'));

    await waitFor(() => expect(result.current.tasks).toHaveLength(1));
    expect(result.current.tasks[0]).toEqual({
      id: '7',
      title: 'Task 7',
      status: 'in_progress',
      priority: 1,
      origin: 'orchestrator',
      handle: 'orch:7',
      orchTaskId: 7,
    });
  });

  it('merges hopper tasks filtered to sessionId, deduplicates linked orch_task_id, and degrades if hopperList rejects', async () => {
    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 7, session_id: 'sess-a', description: 'Orch task 7', origin: 'orchestrator' }),
    ]);
    mockHopperList.mockResolvedValue([
      {
        item_id: 'h-linked',
        intent: 'Linked mirror',
        priority: 2,
        state: 'assigned',
        task_id: 7,
        orch_task_id: 7,
        session_id: 'sess-a',
      },
      {
        item_id: 'h-done',
        intent: 'Done hopper todo',
        priority: 2,
        state: 'done',
        task_id: 8,
        session_id: 'sess-a',
      },
      {
        item_id: 'h-other',
        intent: 'Other session todo',
        priority: 2,
        state: 'inbox',
        task_id: 9,
        session_id: 'sess-b',
      },
    ]);

    const { result, unmount } = renderHook(() => useChatExecutionData('sess-a'));
    await waitFor(() => expect(result.current.tasks).toHaveLength(2));
    expect(result.current.tasks).toEqual([
      {
        id: '7',
        title: 'Orch task 7',
        status: 'in_progress',
        priority: 1,
        origin: 'orchestrator',
        handle: 'orch:7',
        orchTaskId: 7,
      },
      {
        id: 'h-done',
        title: 'Done hopper todo',
        status: 'completed',
        priority: 2,
        origin: 'hopper',
        handle: 'hopper:h-done',
        orchTaskId: null,
        repositoryId: null,
      },
    ]);
    unmount();

    mockHopperList.mockRejectedValue(new Error('hopper down'));
    const { result: degraded } = renderHook(() => useChatExecutionData('sess-a'));
    await waitFor(() => expect(degraded.current.tasks).toHaveLength(1));
    expect(degraded.current.tasks[0].id).toBe('7');
    expect(degraded.current.error).toMatch(/hopper down/i);
  });

  it('does not poll when sessionId is empty', async () => {
    renderHook(() => useChatExecutionData(''));
    await act(async () => {
      await Promise.resolve();
    });
    expect(mockListOrchestratorTasks).not.toHaveBeenCalled();
  });

  it(`polls every ${CHAT_EXECUTION_POLL_MS / 1000}s when sessionId is set`, async () => {
    vi.useFakeTimers();
    renderHook(() => useChatExecutionData('sess-a'));
    await act(async () => {
      await Promise.resolve();
    });
    expect(mockListOrchestratorTasks).toHaveBeenCalledTimes(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(CHAT_EXECUTION_POLL_MS);
    });
    expect(mockListOrchestratorTasks).toHaveBeenCalledTimes(2);
  });

  it('appends a synthetic task when a waiting task is absent from listOrchestratorTasks, and avoids duplicate when row exists', async () => {
    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 7, session_id: 'sess-a', description: 'Task 7' }),
    ]);
    mockActivityQuery.mockResolvedValue([
      activityRow({
        id: 2,
        kind: 'LockWaiting',
        session_id: 'sess-a',
        detail_json: JSON.stringify({
          type: 'lock_waiting',
          resource_id: 'db://orders/42',
          task_id: 88,
          session_id: 'sess-a',
        }),
      }),
    ]);

    const { result, unmount } = renderHook(() => useChatExecutionData('sess-a'));

    await waitFor(() => expect(result.current.tasks).toHaveLength(2));
    expect(result.current.tasks[0]).toEqual({
      id: '7',
      title: 'Task 7',
      status: 'in_progress',
      priority: 1,
      origin: 'orchestrator',
      handle: 'orch:7',
      orchTaskId: 7,
    });
    expect(result.current.tasks[1]).toEqual({
      id: '88',
      title: 'Waiting for resource lock',
      status: 'waiting',
      origin: 'orchestrator',
      handle: 'orch:88',
      orchTaskId: 88,
      lock: { resourceId: 'db://orders/42', state: 'waiting' },
    });

    unmount();

    mockListOrchestratorTasks.mockResolvedValue([
      taskRow({ id: 7, session_id: 'sess-a', description: 'Task 7' }),
      taskRow({ id: 88, session_id: 'sess-a', description: 'Task 88 real' }),
    ]);

    const { result: resultWithRow } = renderHook(() => useChatExecutionData('sess-a'));
    await waitFor(() => expect(resultWithRow.current.tasks).toHaveLength(2));
    expect(resultWithRow.current.tasks).toEqual([
      {
        id: '7',
        title: 'Task 7',
        status: 'in_progress',
        priority: 1,
        origin: 'orchestrator',
        handle: 'orch:7',
        orchTaskId: 7,
      },
      {
        id: '88',
        title: 'Task 88 real',
        status: 'in_progress',
        priority: 1,
        origin: 'orchestrator',
        handle: 'orch:88',
        orchTaskId: 88,
        lock: { resourceId: 'db://orders/42', state: 'waiting' },
      },
    ]);
  });
});

