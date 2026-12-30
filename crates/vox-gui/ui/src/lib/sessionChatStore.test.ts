import { describe, expect, it } from 'vitest';
import {
  getSessionMessages,
  initialSessionChatStore,
  resolveSessionForEvent,
  sessionChatReducer,
} from './sessionChatStore';

const evt = (kind: Record<string, unknown>) => ({
  id: Math.floor(Math.random() * 100000),
  timestamp_ms: 0,
  kind: kind as { type: string; [k: string]: unknown },
});

describe('sessionChatStore', () => {
  it('keeps Loquela and chat sessions isolated', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'hello a',
    });
    store = sessionChatReducer(store, {
      type: 'submit',
      sessionId: 'sess-b',
      runId: 'R2',
      prompt: 'hello b',
    });
    expect(getSessionMessages(store, 'sess-a').length).toBe(2);
    expect(getSessionMessages(store, 'sess-b').length).toBe(2);
    expect(getSessionMessages(store, 'sess-a')[0].text).toBe('hello a');
    expect(getSessionMessages(store, 'sess-b')[0].text).toBe('hello b');
  });

  it('routes token_streamed to the session that owns the task mapping', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'q',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R1',
      taskId: '7',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 7, agent_id: 3, session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 3, text: 'Hi' }),
    });
    const assistant = getSessionMessages(store, 'sess-a').find(m => m.role === 'assistant');
    expect(assistant?.text).toBe('Hi');
    expect(getSessionMessages(store, 'sess-b').length).toBe(0);
  });

  it('hydrates DB rows while preserving in-flight local messages', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'live',
    });
    store = sessionChatReducer(store, {
      type: 'hydrate',
      sessionId: 'sess-a',
      messages: [
        {
          id: 'db-1',
          role: 'user',
          text: 'old',
          status: 'done',
          runId: 'db',
        },
      ],
    });
    const msgs = getSessionMessages(store, 'sess-a');
    expect(msgs[0].id).toBe('db-1');
    expect(msgs.some(m => m.text === 'live')).toBe(true);
    expect(msgs.some(m => m.id === 'R1:asst' && m.status === 'pending')).toBe(true);
  });

  it('reconciles hydrate in DB order without duplicating IDs and keeps streaming/failed local rows', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-done',
      prompt: 'already saved',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R-done',
      taskId: '1',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_completed', task_id: 1, agent_id: 10 }),
    });
    store = sessionChatReducer(store, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-stream',
      prompt: 'streaming now',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 0, text: 'par', session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-fail',
      prompt: 'failed local',
    });
    store = sessionChatReducer(store, {
      type: 'failRun',
      sessionId: 'sess-a',
      runId: 'R-fail',
      error: 'boom',
    });

    store = sessionChatReducer(store, {
      type: 'hydrate',
      sessionId: 'sess-a',
      messages: [
        { id: 'db-1', role: 'user', text: 'first', status: 'done', runId: 'db1' },
        { id: 'db-2', role: 'assistant', text: 'second', status: 'done', runId: 'db1' },
        { id: 'db-1', role: 'user', text: 'duplicate', status: 'done', runId: 'db1' },
        { id: 'R-stream:user', role: 'user', text: 'streaming now', status: 'done', runId: 'R-stream' },
      ],
    });

    const ids = getSessionMessages(store, 'sess-a').map((m) => m.id);
    expect(ids).toEqual([
      'db-1',
      'db-2',
      'R-stream:user',
      'R-done:user',
      'R-done:asst',
      'R-stream:asst',
      'R-fail:user',
      'R-fail:asst',
    ]);
  });

  it('deduplicates numeric DB user and failed rows while retaining unpersisted done messages', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-fail',
      prompt: 'failed prompt',
    });
    store = sessionChatReducer(store, {
      type: 'failRun',
      sessionId: 'sess-a',
      runId: 'R-fail',
      error: 'boom',
    });
    store = sessionChatReducer(store, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-stream',
      prompt: 'streaming prompt',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 0, text: 'partial', session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-done',
      prompt: 'unpersisted done prompt',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R-done',
      taskId: '99',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 0, text: 'local done answer', session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_completed', task_id: 99, agent_id: 10 }),
    });

    store = sessionChatReducer(store, {
      type: 'hydrate',
      sessionId: 'sess-a',
      messages: [
        { id: '101', role: 'user', text: 'failed prompt', status: 'done', runId: 'persist-101' },
        { id: '102', role: 'assistant', text: 'boom', status: 'done', runId: 'persist-102' },
        { id: '103', role: 'user', text: 'streaming prompt', status: 'done', runId: 'persist-103' },
      ],
    });

    const msgs = getSessionMessages(store, 'sess-a');
    expect(msgs.map((m) => m.id)).toEqual([
      '101',
      '102',
      '103',
      'R-stream:asst',
      'R-done:user',
      'R-done:asst',
    ]);
  });

  it('deduplicates failed local row when DB matches by taskId', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-fail-task',
      prompt: 'task prompt',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R-fail-task',
      taskId: '77',
    });
    store = sessionChatReducer(store, {
      type: 'failRun',
      sessionId: 'sess-a',
      runId: 'R-fail-task',
      error: 'local error wording',
    });

    store = sessionChatReducer(store, {
      type: 'hydrate',
      sessionId: 'sess-a',
      messages: [
        { id: '101', role: 'user', text: 'task prompt', status: 'done', runId: '77', taskId: '77' },
        { id: '102', role: 'assistant', text: 'persisted failure', status: 'done', runId: '77', taskId: '77' },
      ],
    });

    expect(getSessionMessages(store, 'sess-a').map((m) => m.id)).toEqual(['101', '102']);
  });

  it('marks matching pending/streaming bubble failed with cancellation text on task_cancelled', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R-cancel',
      prompt: 'cancel me',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R-cancel',
      taskId: '55',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 55, agent_id: 505, session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 505, text: 'working...' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_cancelled', task_id: 55, agent_id: 505, reason: 'Cancelled by user' }),
    });

    const assistant = getSessionMessages(store, 'sess-a').find((m) => m.role === 'assistant');
    expect(assistant?.status).toBe('failed');
    expect(assistant?.error).toBe('Cancelled by user');
    expect(store.sessions['sess-a'].agentToTask).toEqual({});
  });

  it('cleans up agentToTask on failRun, task_failed, task_cancelled, task_completed, and tool_timed_out', () => {
    const seed = (taskId: string, agentId: number) => {
      let s = sessionChatReducer(initialSessionChatStore, {
        type: 'submit',
        sessionId: 'sess-a',
        runId: 'R1',
        prompt: 'work',
      });
      s = sessionChatReducer(s, {
        type: 'submitResolved',
        sessionId: 'sess-a',
        runId: 'R1',
        taskId,
      });
      s = sessionChatReducer(s, {
        type: 'agentEvent',
        event: evt({ type: 'task_started', task_id: Number(taskId), agent_id: agentId, session_id: 'sess-a' }),
      });
      return s;
    };

    let s = seed('10', 100);
    expect(s.sessions['sess-a'].agentToTask['100']).toBe('10');
    s = sessionChatReducer(s, { type: 'failRun', sessionId: 'sess-a', runId: 'R1', error: 'err' });
    expect(s.sessions['sess-a'].agentToTask).toEqual({});

    s = seed('11', 101);
    s = sessionChatReducer(s, {
      type: 'agentEvent',
      event: evt({ type: 'task_failed', task_id: 11, error: 'failed' }),
    });
    expect(s.sessions['sess-a'].agentToTask).toEqual({});

    s = seed('12', 102);
    s = sessionChatReducer(s, {
      type: 'agentEvent',
      event: evt({ type: 'task_cancelled', task_id: 12 }),
    });
    expect(s.sessions['sess-a'].agentToTask).toEqual({});

    s = seed('13', 103);
    s = sessionChatReducer(s, {
      type: 'agentEvent',
      event: evt({ type: 'task_completed', task_id: 13 }),
    });
    expect(s.sessions['sess-a'].agentToTask).toEqual({});

    s = seed('14', 104);
    s = sessionChatReducer(s, {
      type: 'agentEvent',
      event: evt({ type: 'tool_timed_out', agent_id: 104, tool_key: 'shell' }),
    });
    expect(s.sessions['sess-a'].agentToTask).toEqual({});
  });

  it('failRun marks the optimistic assistant bubble as failed (duplicate-skip retraction)', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'build the thing',
    });
    // Daemon refused as a near-duplicate -> retract the pending bubble.
    store = sessionChatReducer(store, {
      type: 'failRun',
      sessionId: 'sess-a',
      runId: 'R1',
      error: 'duplicate of task #7',
    });
    const assistant = getSessionMessages(store, 'sess-a').find(m => m.role === 'assistant');
    expect(assistant?.status).toBe('failed');
    expect(assistant?.error).toBe('duplicate of task #7');
    // Other sessions untouched.
    expect(getSessionMessages(store, 'sess-b').length).toBe(0);
  });

  it('resolveSessionForEvent prefers taskToSession', () => {
    const store = {
      sessions: {},
      taskToSession: { '42': 'sess-x' },
      pending: [],
    };
    expect(
      resolveSessionForEvent(store, evt({ type: 'task_completed', task_id: 42, agent_id: 1 })),
    ).toBe('sess-x');
  });

  // Task G1: the sync chat path (`chat_turn`'s `run_sync`) has no
  // submit/submitResolved/task_started correlation at all -- it drives the
  // store via `chatPending`/`chatReplySettled` keyed by a client-minted
  // `tempId`, with no task_id or agentToTask entry ever populated. Before
  // this, `token_streamed` could ONLY resolve a session via the
  // agentToTask scan, so tokens streamed during a sync turn had nowhere to
  // route. `resolveSessionForEvent` must route a `token_streamed` frame
  // that carries `session_id` DIRECTLY, with no task/agent bookkeeping
  // required at all.
  it('resolveSessionForEvent routes token_streamed directly via session_id, with no task/agent mapping', () => {
    const store = { sessions: {}, taskToSession: {}, pending: [] };
    expect(
      resolveSessionForEvent(
        store,
        evt({ type: 'token_streamed', agent_id: 0, text: 'Hi', session_id: 'sess-sync' }),
      ),
    ).toBe('sess-sync');
  });

  it('sync quick-chat: token_streamed with session_id appends to the chatPending bubble with no task/agent correlation', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'chatPending',
      sessionId: 'sess-a',
      tempId: 'temp-1',
      userText: 'hello',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 0, text: 'Hi ', session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 0, text: 'there', session_id: 'sess-a' }),
    });
    const assistant = getSessionMessages(store, 'sess-a').find((m) => m.role === 'assistant');
    expect(assistant?.text).toBe('Hi there');
    expect(assistant?.status).toBe('streaming');
    // Never touches the background-task correlation maps.
    expect(store.taskToSession).toEqual({});
  });

  it('routes activity_changed to the session that owns the agent mapping', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'q',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R1',
      taskId: '7',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 7, agent_id: 3, session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({
        type: 'activity_changed',
        agent_id: 3,
        activity: 'executing',
        active_skill: 'vox_git_diff',
      }),
    });
    expect(
      getSessionMessages(store, 'sess-a').some((m) => m.role === 'system' && m.text.includes('vox_git_diff')),
    ).toBe(true);
  });

  it('routes snapshot_captured via session_id on the event frame', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-b',
      runId: 'R2',
      prompt: 'checkpoint test',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({
        type: 'snapshot_captured',
        agent_id: 9,
        session_id: 'sess-b',
        snapshot_id: 'snap-1',
        file_count: 2,
        description: 'pre-edit',
      }),
    });
    expect(
      getSessionMessages(store, 'sess-b').some((m) => m.text.includes('snap-1')),
    ).toBe(true);
  });

  it('buffers frames that race ahead of submitResolved and replays them (token-loss fix)', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'q',
    });
    // task_started arrives BEFORE submitResolved and carries no session_id —
    // unroutable at this point.
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 7, agent_id: 3 }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'token_streamed', agent_id: 3, text: 'Hi' }),
    });
    // Nothing routed yet; both frames are held, not dropped.
    expect(getSessionMessages(store, 'sess-a').find(m => m.role === 'assistant')?.text).toBe('');
    expect(store.pending.length).toBe(2);
    // The submit resolves — buffered frames replay in order.
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R1',
      taskId: '7',
    });
    const assistant = getSessionMessages(store, 'sess-a').find(m => m.role === 'assistant');
    expect(assistant?.text).toBe('Hi');
    expect(assistant?.status).toBe('streaming');
    expect(store.pending.length).toBe(0);
  });

  it('evicts buffered frames older than the replay window', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'agentEvent',
      event: { id: 1, timestamp_ms: 1_000, kind: { type: 'token_streamed', agent_id: 9, text: 'stale' } },
    });
    // 60s later — the stale frame is outside the 30s window and gets evicted.
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: { id: 2, timestamp_ms: 61_000, kind: { type: 'token_streamed', agent_id: 9, text: 'fresh' } },
    });
    expect(store.pending.map(f => f.id)).toEqual([2]);
  });

  it('does not buffer unroutable frame types outside the race (task_completed etc.)', () => {
    const store = sessionChatReducer(initialSessionChatStore, {
      type: 'agentEvent',
      event: evt({ type: 'task_completed', task_id: 999 }),
    });
    expect(store.pending.length).toBe(0);
  });

  it('routes cost_incurred through the agent map and stamps modelId end-to-end', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-a',
      runId: 'R1',
      prompt: 'q',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-a',
      runId: 'R1',
      taskId: '7',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 7, agent_id: 3, session_id: 'sess-a' }),
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'cost_incurred', agent_id: 3, provider: 'openrouter', model: 'anthropic/claude-opus' }),
    });
    const assistant = getSessionMessages(store, 'sess-a').find(m => m.role === 'assistant');
    expect(assistant?.modelId).toBe('anthropic/claude-opus');
  });

  it('normalizes and deduplicates replayed daemon frames by op_id without stalling bubbles', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-replay',
      runId: 'R-rep',
      prompt: 'replay task',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-replay',
      runId: 'R-rep',
      taskId: '88',
    });
    store = sessionChatReducer(store, {
      type: 'agentEvent',
      event: evt({ type: 'task_started', task_id: 88, agent_id: 5, session_id: 'sess-replay' }),
    });

    const replayComplete = {
      replay: true,
      op_id: 404,
      agent_id: 5,
      timestamp_ms: 1_700_000_005_000,
      description: 'Task completed while disconnected',
      kind: { TaskComplete: { task_id: 88 } },
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;

    store = sessionChatReducer(store, { type: 'agentEvent', event: replayComplete });
    // Duplicate replay frame with the same op_id must be a no-op
    const afterFirst = store;
    store = sessionChatReducer(store, { type: 'agentEvent', event: replayComplete });
    expect(store).toBe(afterFirst);

    const msgs = getSessionMessages(store, 'sess-replay');
    expect(msgs).toHaveLength(2);
    const assistant = msgs.find((m) => m.role === 'assistant');
    expect(assistant?.status).toBe('done');
    expect(store.sessions['sess-replay'].agentToTask).toEqual({});
  });

  it('transitions stalled pending bubble to failed on replayed TaskFail and ignores duplicate op_id', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-replay-fail',
      runId: 'R-fail-rep',
      prompt: 'failing replay task',
    });
    store = sessionChatReducer(store, {
      type: 'submitResolved',
      sessionId: 'sess-replay-fail',
      runId: 'R-fail-rep',
      taskId: '91',
    });
    const replayFail = {
      replay: true,
      op_id: 505,
      agent_id: 9,
      timestamp_ms: 1_700_000_010_000,
      description: 'Task failed',
      kind: { TaskFail: { task_id: 91, reason: 'compile error' } },
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;

    store = sessionChatReducer(store, { type: 'agentEvent', event: replayFail });
    const afterFirst = store;
    store = sessionChatReducer(store, { type: 'agentEvent', event: replayFail });
    expect(store).toBe(afterFirst);

    const assistant = getSessionMessages(store, 'sess-replay-fail').find((m) => m.role === 'assistant');
    expect(assistant?.status).toBe('failed');
    expect(assistant?.error).toBe('compile error');
  });

  it('handles replay frame with null kind cleanly without stalling or duplicating messages', () => {
    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-null',
      runId: 'R-null',
      prompt: 'hi',
    });
    const beforeCount = getSessionMessages(store, 'sess-null').length;
    const replayNull = {
      replay: true,
      op_id: 606,
      agent_id: 1,
      timestamp_ms: 1_700_000_020_000,
      description: 'opaque op',
      kind: null,
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
    store = sessionChatReducer(store, { type: 'agentEvent', event: replayNull });
    expect(getSessionMessages(store, 'sess-null')).toHaveLength(beforeCount);
    expect(store.seenReplayOpIds?.['default::606']).toBe(true);
    expect(store.seenReplayOpIdOrder).toContain('default::606');
  });

  it('namespaces seenReplayOpIds by repository_id so distinct repos do not collide', () => {
    let store = initialSessionChatStore;
    const repoA = {
      replay: true,
      op_id: 7,
      repository_id: 'repo-alpha',
      timestamp_ms: 1000,
      kind: null,
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
    const repoB = {
      replay: true,
      op_id: 7,
      repository_id: 'repo-beta',
      timestamp_ms: 1001,
      kind: null,
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
    store = sessionChatReducer(store, { type: 'agentEvent', event: repoA });
    const afterA = store;
    store = sessionChatReducer(store, { type: 'agentEvent', event: repoB });
    expect(store).not.toBe(afterA);
    expect(store.seenReplayOpIds?.['repo-alpha::7']).toBe(true);
    expect(store.seenReplayOpIds?.['repo-beta::7']).toBe(true);
    // Replaying repoA op_id 7 again is deduped
    expect(sessionChatReducer(store, { type: 'agentEvent', event: repoA })).toBe(store);
  });

  it('evicts seenReplayOpIds in FIFO insertion order when exceeding cap', () => {
    let store = initialSessionChatStore;
    // Emit op_id 1000 first, then 1..500 so numeric sorting would have evicted 1 instead of 1000.
    const first = {
      replay: true,
      op_id: 1000,
      timestamp_ms: 1,
      kind: null,
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
    store = sessionChatReducer(store, { type: 'agentEvent', event: first });
    for (let i = 1; i <= 500; i += 1) {
      const f = {
        replay: true,
        op_id: i,
        timestamp_ms: i + 1,
        kind: null,
      } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
      store = sessionChatReducer(store, { type: 'agentEvent', event: f });
    }
    expect(store.seenReplayOpIdOrder).toHaveLength(500);
    expect(store.seenReplayOpIds?.['default::1000']).toBeUndefined();
    expect(store.seenReplayOpIds?.['default::1']).toBe(true);
    expect(store.seenReplayOpIds?.['default::500']).toBe(true);
  });

  it('skips replay dedup when op_id is missing on replay frame', () => {
    const missing = {
      replay: true,
      timestamp_ms: 5000,
      kind: null,
    } as unknown as Parameters<typeof sessionChatReducer>[1] extends { event: infer E } ? E : never;
    const store = sessionChatReducer(initialSessionChatStore, { type: 'agentEvent', event: missing });
    expect(store.seenReplayOpIds).toEqual({});
    expect(store.seenReplayOpIdOrder).toEqual([]);
  });

  it('routes task_submitted and OBS-01 tool_call lifecycle events via session_id or taskToSession', () => {
    const store = {
      sessions: {},
      taskToSession: { '55': 'sess-task' },
      pending: [],
    };
    expect(
      resolveSessionForEvent(store, evt({ type: 'task_submitted', task_id: 55 })),
    ).toBe('sess-task');
    expect(
      resolveSessionForEvent(store, evt({ type: 'task_submitted', task_id: 99, session_id: 'sess-new' })),
    ).toBe('sess-new');
    expect(
      resolveSessionForEvent(store, evt({ type: 'tool_call_started', tool_name: 'vox_git_status', session_id: 'sess-obs' })),
    ).toBe('sess-obs');
    expect(
      resolveSessionForEvent(store, evt({ type: 'tool_call_completed', tool_name: 'vox_git_status', session_id: 'sess-obs' })),
    ).toBe('sess-obs');
  });

  it('prefers repo-qualified taskToSession keys and retains pending duplicate-prompt messages during hydrate (CR-18)', () => {
    const scopedStore = {
      sessions: {},
      taskToSession: { '55': 'sess-default', 'repo-b:55': 'sess-repo-b' },
      pending: [],
    };
    expect(
      resolveSessionForEvent(
        scopedStore,
        evt({ type: 'task_submitted', task_id: 55, repository_id: 'repo-b' }),
      ),
    ).toBe('sess-repo-b');
    // Unmatched repo-qualified event must NOT fall back to unqualified taskToSession['55'] (P2-2)
    expect(
      resolveSessionForEvent(
        scopedStore,
        evt({ type: 'task_submitted', task_id: 55, repository_id: 'repo-c' }),
      ),
    ).toBeUndefined();

    let store = sessionChatReducer(initialSessionChatStore, {
      type: 'submit',
      sessionId: 'sess-h',
      runId: 'R-dup-2',
      prompt: 'repeat me',
    });
    store = sessionChatReducer(store, {
      type: 'hydrate',
      sessionId: 'sess-h',
      messages: [{ id: 'db-1', role: 'user', text: 'repeat me', status: 'done', runId: 'db-1' }],
    });
    const msgs = getSessionMessages(store, 'sess-h');
    expect(msgs.some((m) => m.id === 'db-1')).toBe(true);
    expect(msgs.some((m) => m.status === 'pending' && m.role === 'assistant')).toBe(true);
  });
});
