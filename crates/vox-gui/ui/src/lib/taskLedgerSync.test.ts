import { describe, it, expect, beforeEach } from 'vitest';
import {
  __resetTaskLedgerForTests,
  acknowledgeTaskLedgerDeltas,
  formatTaskLedgerDeltaBlock,
  getTaskLedgerSnapshot,
  makeTaskLedgerScopeKey,
  recordTaskLedgerOp,
  setActiveTaskLedgerScope,
  TASK_LEDGER_DELTA_EVENT,
  type TaskLedgerDeltaEventDetail,
} from './taskLedgerSync';

describe('taskLedgerSync (Human <-> LLM CAS Ledger)', () => {
  beforeEach(() => {
    __resetTaskLedgerForTests();
  });

  it('increments monotonic CAS rev and formats <task_ledger_delta> preamble', () => {
    expect(getTaskLedgerSnapshot().rev).toBe(1);
    expect(formatTaskLedgerDeltaBlock()).toBe(
      '<task_ledger_delta base_rev="1" head_rev="1" status="synced" />',
    );

    recordTaskLedgerOp({
      kind: 'add',
      taskId: 't-101',
      title: 'Wire BPE slice breakdown',
      priority: 1,
      actor: 'human',
    });
    recordTaskLedgerOp({
      kind: 'status',
      taskId: 't-101',
      status: 'completed',
      actor: 'human',
    });

    const snap = getTaskLedgerSnapshot();
    expect(snap.rev).toBe(3);
    expect(snap.pendingDeltas).toHaveLength(2);

    const block = formatTaskLedgerDeltaBlock(snap);
    expect(block).toContain('<task_ledger_delta base_rev="1" head_rev="3">');
    expect(block).toContain('[rev:2] ADD (t-101)');
    expect(block).toContain('[rev:3] STATUS (t-101)');

    const acked = acknowledgeTaskLedgerDeltas();
    expect(acked.lastAckedRev).toBe(3);
    expect(acked.pendingDeltas).toHaveLength(0);
    expect(formatTaskLedgerDeltaBlock(acked)).toBe(
      '<task_ledger_delta base_rev="3" head_rev="3" status="synced" />',
    );
  });

  it('retains pending deltas created after upToRev when acknowledging an in-flight rev', () => {
    const first = recordTaskLedgerOp({
      kind: 'add',
      taskId: 'h-1',
      title: 'Before send',
      origin: 'hopper',
      sessionId: 'sess-1',
      actor: 'human',
    });
    const sentRev = first.rev;

    const second = recordTaskLedgerOp({
      kind: 'edit',
      taskId: 'n-1',
      title: 'During send',
      origin: 'plan',
      planSessionId: 'plan-1',
      actor: 'human',
    });

    const acked = acknowledgeTaskLedgerDeltas(sentRev);
    expect(acked.lastAckedRev).toBe(sentRev);
    expect(acked.rev).toBe(second.rev);
    expect(acked.pendingDeltas).toHaveLength(1);
    expect(acked.pendingDeltas[0]).toMatchObject({
      rev: second.rev,
      taskId: 'n-1',
      origin: 'plan',
      planSessionId: 'plan-1',
    });

    const staleAck = acknowledgeTaskLedgerDeltas(1);
    expect(staleAck.lastAckedRev).toBe(sentRev);
    expect(staleAck.pendingDeltas).toHaveLength(1);
  });

  it('isolates revisions, pending deltas, and event scopeKey across scopes', () => {
    const events: TaskLedgerDeltaEventDetail[] = [];
    const listener = (e: Event) => {
      events.push((e as CustomEvent<TaskLedgerDeltaEventDetail>).detail);
    };
    window.addEventListener(TASK_LEDGER_DELTA_EVENT, listener);

    try {
      const scopeA = setActiveTaskLedgerScope('proj-a', 'sess-1');
      expect(scopeA).toBe('proj-a::sess-1');
      expect(makeTaskLedgerScopeKey('  ', null)).toBe('default::default');

      const opA = recordTaskLedgerOp({
        kind: 'add',
        taskId: 'a-1',
        title: 'Task A',
        actor: 'human',
      });
      expect(opA.rev).toBe(2);

      const scopeB = setActiveTaskLedgerScope('proj-b', 'sess-2');
      expect(scopeB).toBe('proj-b::sess-2');
      expect(getTaskLedgerSnapshot().rev).toBe(1);
      expect(getTaskLedgerSnapshot().pendingDeltas).toHaveLength(0);

      const opB = recordTaskLedgerOp({
        kind: 'add',
        taskId: 'b-1',
        title: 'Task B',
        actor: 'human',
      });
      expect(opB.rev).toBe(2);

      acknowledgeTaskLedgerDeltas(opB.rev);
      expect(getTaskLedgerSnapshot(scopeB).pendingDeltas).toHaveLength(0);

      const snapA = getTaskLedgerSnapshot(scopeA);
      expect(snapA.rev).toBe(2);
      expect(snapA.lastAckedRev).toBe(1);
      expect(snapA.pendingDeltas.map((d) => d.taskId)).toEqual(['a-1']);

      expect(events.map((e) => e.scopeKey)).toEqual([scopeA, scopeB, scopeB]);

      __resetTaskLedgerForTests();
      expect(getTaskLedgerSnapshot().rev).toBe(1);
      expect(getTaskLedgerSnapshot(scopeA).pendingDeltas).toHaveLength(0);
    } finally {
      window.removeEventListener(TASK_LEDGER_DELTA_EVENT, listener);
    }
  });
});
