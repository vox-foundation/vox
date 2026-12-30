import { describe, it, expect } from 'vitest';
import { mapAgentEvent, normalizeAgentEventFrame } from './mapAgentEvent';
import type { AgentEventFrame } from './chatCorrelation';

describe('mapAgentEvent', () => {
  it('maps task_started to agent stream item with metadata', () => {
    const frame: AgentEventFrame = {
      id: 42,
      timestamp_ms: 1_700_000_000_000,
      kind: { type: 'task_started', task_id: 7, agent_id: 'agent-1' },
    };
    const item = mapAgentEvent(frame);
    expect(item.kind).toBe('agent');
    expect(item.tag).toBe('TASK');
    expect(item.metadata?.eventType).toBe('task_started');
    expect(item.metadata?.agentId).toBe('agent-1');
    expect(item.metadata?.timestampMs).toBe(1_700_000_000_000);
  });

  it('maps token_streamed with TOKEN tag and agent body', () => {
    const frame: AgentEventFrame = {
      id: 99,
      timestamp_ms: 1_700_000_001_000,
      kind: { type: 'token_streamed', agent_id: 'agent-2', text: 'hello' },
    };
    const item = mapAgentEvent(frame);
    expect(item.tag).toBe('TOKEN');
    expect(item.body).toBe('hello');
    expect(item.metadata?.eventType).toBe('token_streamed');
    expect(item.metadata?.agentId).toBe('agent-2');
  });

  it('maps task_failed to doubted kind', () => {
    const frame: AgentEventFrame = {
      id: 3,
      timestamp_ms: 0,
      kind: { type: 'task_failed', task_id: 1, error: 'boom' },
    };
    const item = mapAgentEvent(frame);
    expect(item.kind).toBe('doubted');
    expect(item.tag).toBe('FAILED');
    expect(item.body).toContain('boom');
  });

  it('carries numeric taskId on task events', () => {
    const frame: AgentEventFrame = {
      id: 1,
      timestamp_ms: 0,
      kind: { type: 'task_started', task_id: 42, agent_id: 'a' },
    };
    const item = mapAgentEvent(frame);
    expect(item.taskId).toBe(42);
  });

  it('leaves taskId undefined for non-task events', () => {
    const frame: AgentEventFrame = {
      id: 2,
      timestamp_ms: 0,
      kind: { type: 'agent_spawned', agent_id: 'a' },
    };
    const item = mapAgentEvent(frame);
    expect(item.taskId).toBeUndefined();
  });

  it('normalizes daemon replay_frame_value envelopes with stable replay:<op_id> IDs', () => {
    const norm = normalizeAgentEventFrame({
      replay: true,
      op_id: 77,
      agent_id: 4,
      timestamp_ms: 1_700_000_002_000,
      description: 'Completed build task',
      kind: { TaskComplete: { task_id: 12 } },
    });
    expect(String(norm.id)).toBe('replay:77');
    expect(norm.replay).toBe(true);
    expect(norm.op_id).toBe('77');
    expect(norm.kind.type).toBe('task_completed');
    expect(norm.kind.task_id).toBe(12);
    expect(norm.kind.agent_id).toBe(4);
    expect(norm.kind.description).toBe('Completed build task');

    const item = mapAgentEvent(norm);
    expect(item.id).toBe('replay:77');
    expect(item.tag).toBe('DONE');
    expect(item.taskId).toBe(12);
    expect(item.metadata?.replay).toBe(true);
    expect(item.metadata?.opId).toBe('77');
  });

  it('normalizes unit-variant, TaskFail, LockAcquire, and null-kind replay frames without UNKNOWN or undefined', () => {
    const rebalance = normalizeAgentEventFrame({
      replay: true,
      op_id: 10,
      agent_id: 1,
      timestamp_ms: 500,
      description: 'Queue rebalanced',
      kind: 'Rebalance',
    });
    expect(String(rebalance.id)).toBe('replay:10');
    expect(rebalance.kind.type).toBe('rebalance');
    expect(mapAgentEvent(rebalance).body).toBe('Queue rebalanced');

    const fail = normalizeAgentEventFrame({
      replay: true,
      op_id: 11,
      agent_id: 2,
      timestamp_ms: 600,
      description: 'Task failed',
      kind: { TaskFail: { task_id: 5, reason: 'disk full' } },
    });
    expect(fail.kind.type).toBe('task_failed');
    expect(fail.kind.error).toBe('disk full');
    expect(mapAgentEvent(fail).body).toContain('disk full');

    const lock = normalizeAgentEventFrame({
      replay: true,
      op_id: 12,
      agent_id: 3,
      timestamp_ms: 700,
      description: 'Acquired lock',
      kind: { LockAcquire: { path: 'src/lib.rs', agent_id: 3 } },
    });
    expect(lock.kind.type).toBe('lock_acquired');
    expect(lock.kind.path).toBe('src/lib.rs');

    const nullKind = normalizeAgentEventFrame({
      replay: true,
      op_id: 13,
      agent_id: 1,
      timestamp_ms: 800,
      description: 'Legacy op',
      kind: null,
    });
    expect(String(nullKind.id)).toBe('replay:13');
    expect(nullKind.kind.type).not.toMatch(/unknown/i);
    expect(nullKind.kind.type).toBe('replay_event');
  });

  it('sanitizes malformed live frames so id is never "undefined" and kind.type is never "UNKNOWN"', () => {
    const malformed = normalizeAgentEventFrame({
      timestamp_ms: 'bad',
      kind: { type: 'UNKNOWN' },
    });
    expect(String(malformed.id)).not.toBe('undefined');
    expect(malformed.id).toBe(0);
    expect(malformed.timestamp_ms).toBe(0);
    expect(malformed.kind.type).not.toMatch(/unknown/i);
    expect(malformed.kind.type).toBe('event');

    const badRoot = normalizeAgentEventFrame(null);
    expect(String(badRoot.id)).toBe('0');
    expect(badRoot.kind.type).toBe('event');
  });

  it('parses MessageSent OBS-01 tool_call_started and tool_call_completed summary JSON', () => {
    const started = normalizeAgentEventFrame({
      id: 201,
      timestamp_ms: 1_700_000_010_000,
      kind: {
        type: 'message_sent',
        from: 0,
        to: null,
        summary: JSON.stringify({
          event: 'tool_call_started',
          tool_name: 'vox_git_status',
          session_id: 'sess-obs',
          project_id: 'proj-obs',
          repository_id: 'repo-obs',
          status: 'started',
          ok: null,
        }),
      },
    });
    expect(started.kind.type).toBe('tool_call_started');
    expect(started.kind.tool_name).toBe('vox_git_status');
    expect(started.kind.session_id).toBe('sess-obs');
    expect(started.repository_id).toBe('repo-obs');

    const startedItem = mapAgentEvent(started);
    expect(startedItem.tag).toBe('TOOL');
    expect(startedItem.title).toBe('TOOL · vox_git_status');
    expect(startedItem.body).toContain('started');
    expect(startedItem.body).toContain('sess-obs');
    expect(startedItem.metadata?.toolName).toBe('vox_git_status');
    expect(startedItem.metadata?.status).toBe('started');
    expect(startedItem.metadata?.sessionId).toBe('sess-obs');

    const completed = mapAgentEvent({
      id: 202,
      timestamp_ms: 1_700_000_011_000,
      kind: {
        type: 'message_sent',
        from: 0,
        summary: JSON.stringify({
          event: 'tool_call_completed',
          tool_name: 'vox_git_status',
          session_id: 'sess-obs',
          status: 'ok',
          ok: true,
        }),
      },
    });
    expect(completed.tag).toBe('TOOL');
    expect(completed.title).toBe('TOOL · vox_git_status');
    expect(completed.body).toBe('ok · session sess-obs');
    expect(completed.metadata?.ok).toBe(true);
  });

  it('leaves op_id undefined when missing on replay frames instead of collapsing to "0"', () => {
    const missing = normalizeAgentEventFrame({
      replay: true,
      agent_id: 2,
      timestamp_ms: 1_700_000_020_000,
      description: 'no op id',
      kind: { TaskComplete: { task_id: 9 } },
    });
    expect(missing.replay).toBe(true);
    expect(missing.op_id).toBeUndefined();
    expect(String(missing.id)).not.toBe('replay:0');
    const item = mapAgentEvent(missing);
    expect(item.metadata?.opId).toBeUndefined();
  });

  it('guards taskId parsing against empty strings, booleans, and NaN ids', () => {
    const emptyStr = mapAgentEvent({
      id: Number.NaN,
      timestamp_ms: 0,
      kind: { type: 'task_started', task_id: '' },
    });
    expect(emptyStr.id).toBe('0');
    expect(emptyStr.taskId).toBeUndefined();

    const boolId = mapAgentEvent({
      id: 'NaN' as unknown as number,
      timestamp_ms: 0,
      kind: { type: 'task_started', task_id: false },
    });
    expect(boolId.id).toBe('0');
    expect(boolId.taskId).toBeUndefined();

    const validStr = mapAgentEvent({
      id: 5,
      timestamp_ms: 0,
      kind: { type: 'task_started', task_id: ' 42 ', project_id: 'proj-alpha' },
    });
    expect(validStr.taskId).toBe(42);
    expect(validStr.metadata?.projectId).toBe('proj-alpha');
  });
});
