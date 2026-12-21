import { describe, expect, it } from 'vitest';
import {
  advanceLifecycle,
  planNodesToParallelBatch,
  validateWorktreeIsolation,
} from './parallelAgents';

describe('parallelAgents (PAR)', () => {
  it('PAR-02 refuses shared worktree', () => {
    const r = validateWorktreeIsolation([
      { name: 'a', prompt: 'x', worktreePath: '/tmp/ws', branch: 'b-a' },
      { name: 'b', prompt: 'y', worktreePath: '/tmp/ws/', branch: 'b-b' },
    ]);
    expect(r.ok).toBe(false);
  });

  it('accepts isolated worktrees', () => {
    const r = validateWorktreeIsolation([
      { name: 'a', prompt: 'x', worktreePath: '/tmp/ws-a', branch: 'b-a' },
      { name: 'b', prompt: 'y', worktreePath: '/tmp/ws-b', branch: 'b-b' },
    ]);
    expect(r.ok).toBe(true);
  });

  it('PAR-03 fans out parallelizable nodes', () => {
    const kids = planNodesToParallelBatch(
      [
        { id: '1', title: 'A', parallelizable: true },
        { id: '2', title: 'B', parallelizable: true },
        { id: '3', title: 'C', parallelizable: false },
      ],
      { baseWorktree: '/repo', baseBranch: 'main', maxParallel: 4 },
    );
    expect(kids).toHaveLength(2);
    expect(kids[0]?.worktreePath).toContain('ws-1');
  });

  it('lifecycle transitions', () => {
    expect(advanceLifecycle('pending', 'start')).toBe('running');
    expect(advanceLifecycle('running', 'block')).toBe('blocked');
    expect(advanceLifecycle('running', 'succeed')).toBe('succeeded');
  });
});
