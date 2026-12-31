import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TermBlockDto } from '../transport';
import {
  consumePendingConsoleBlockFocus,
  consumePendingOpenRunbook,
  getTerminalBridgeState,
  publishTerminalSnapshot,
  requestConsoleBlockFocus,
  requestOpenRunbook,
  resetTerminalBridgeForTests,
  setActiveTerminalBridgeProject,
  subscribeTerminalBridge,
} from './terminalBridge';

const makeBlock = (id: number, command: string): TermBlockDto =>
  ({
    id,
    command,
    output: '',
    exit_code: 0,
    started_at_ms: id,
    finished_at_ms: id,
    cwd: '/tmp',
    status: 'completed',
  }) as unknown as TermBlockDto;

describe('terminalBridge per-project isolation', () => {
  beforeEach(() => {
    resetTerminalBridgeForTests();
  });

  it('keeps Project A and Project B terminal snapshots isolated and notifies on switch', () => {
    const seenSessions: Array<string | null> = [];
    const listener = vi.fn((state) => {
      seenSessions.push(state.activeSessionId);
    });
    const unsub = subscribeTerminalBridge(listener);

    setActiveTerminalBridgeProject('proj-a');
    publishTerminalSnapshot({
      activeSessionId: 'term-a',
      cwd: '/repos/alpha',
      blocks: [makeBlock(1, 'echo a')],
      pinnedBlockIds: [1],
      controlMode: 'manual',
    });

    setActiveTerminalBridgeProject('proj-b');
    expect(getTerminalBridgeState().activeSessionId).toBeNull();
    expect(getTerminalBridgeState().blocks).toEqual([]);
    expect(getTerminalBridgeState().pinnedBlockIds).toEqual([]);
    expect(getTerminalBridgeState().controlMode).toBe('co_pilot');

    publishTerminalSnapshot({
      activeSessionId: 'term-b',
      cwd: '/repos/beta',
      blocks: [makeBlock(2, 'echo b')],
      pinnedBlockIds: [2],
    });

    // Switching to the same project is a no-op (no extra notification).
    const callsBeforeNoop = listener.mock.calls.length;
    setActiveTerminalBridgeProject('  proj-b  ');
    expect(listener.mock.calls.length).toBe(callsBeforeNoop);

    // Switching back restores Project A's isolated snapshot and notifies subscribers.
    setActiveTerminalBridgeProject('proj-a');
    const stateA = getTerminalBridgeState();
    expect(stateA.activeSessionId).toBe('term-a');
    expect(stateA.cwd).toBe('/repos/alpha');
    expect(stateA.blocks.map((b) => b.id)).toEqual([1]);
    expect(stateA.pinnedBlockIds).toEqual([1]);
    expect(stateA.controlMode).toBe('manual');

    expect(seenSessions).toEqual([null, 'term-a', null, 'term-b', 'term-a']);

    unsub();
    resetTerminalBridgeForTests();
    expect(getTerminalBridgeState().activeSessionId).toBeNull();
    expect(getTerminalBridgeState().blocks).toEqual([]);
  });

  it('partitions pendingConsoleFocus and pendingOpenRunbook per project and clears on reset', () => {
    setActiveTerminalBridgeProject('proj-a');
    requestConsoleBlockFocus({ sessionId: 'sess-a', blockId: 10 });
    requestOpenRunbook({ runbookId: 'rb-a', mode: 'insert' });

    setActiveTerminalBridgeProject('proj-b');
    expect(consumePendingConsoleBlockFocus()).toBeNull();
    expect(consumePendingOpenRunbook()).toBeNull();
    requestConsoleBlockFocus({ sessionId: 'sess-b', blockId: 20 });
    requestOpenRunbook({ runbookId: 'rb-b', mode: 'run' });

    setActiveTerminalBridgeProject('proj-a');
    expect(consumePendingConsoleBlockFocus()).toEqual({ sessionId: 'sess-a', blockId: 10 });
    expect(consumePendingConsoleBlockFocus()).toBeNull();
    expect(consumePendingOpenRunbook()).toEqual({ runbookId: 'rb-a', mode: 'insert' });
    expect(consumePendingOpenRunbook()).toBeNull();

    setActiveTerminalBridgeProject('proj-b');
    resetTerminalBridgeForTests();
    expect(consumePendingConsoleBlockFocus()).toBeNull();
    expect(consumePendingOpenRunbook()).toBeNull();
  });

  it('routes late project-scoped publishTerminalSnapshot to its own slot without notifying active tab', () => {
    const listener = vi.fn();
    const unsub = subscribeTerminalBridge(listener);

    setActiveTerminalBridgeProject('proj-a');
    publishTerminalSnapshot({ activeSessionId: 'term-a' }, 'proj-a');

    setActiveTerminalBridgeProject('proj-b');
    publishTerminalSnapshot({ activeSessionId: 'term-b' }, 'proj-b');
    const callsBeforeLate = listener.mock.calls.length;

    // Late async poll from proj-a arrives while proj-b is active.
    publishTerminalSnapshot({ activeSessionId: 'term-a-late' }, 'proj-a');
    expect(listener.mock.calls.length).toBe(callsBeforeLate);
    expect(getTerminalBridgeState().activeSessionId).toBe('term-b');
    expect(getTerminalBridgeState('proj-b').activeSessionId).toBe('term-b');
    expect(getTerminalBridgeState('proj-a').activeSessionId).toBe('term-a-late');

    setActiveTerminalBridgeProject('proj-a');
    expect(getTerminalBridgeState().activeSessionId).toBe('term-a-late');

    unsub();
  });
});
