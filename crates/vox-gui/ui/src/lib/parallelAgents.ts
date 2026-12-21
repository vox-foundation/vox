/**
 * Parallel child-agent batch policy (v12.0 PAR-*).
 * Isolation: one child ↔ one worktree path; same-checkout multi-write refused.
 */

export type ChildLifecycle = 'pending' | 'running' | 'blocked' | 'succeeded' | 'failed' | 'cancelled';

export type ParallelChildSpec = {
  name: string;
  prompt: string;
  worktreePath: string;
  branch: string;
};

export type ParallelBatch = {
  id: string;
  children: ParallelChildSpec[];
  confirmed: boolean;
};

export type ParallelChildState = ParallelChildSpec & {
  lifecycle: ChildLifecycle;
};

/** Refuse two children targeting the same worktree (PAR-02). */
export function validateWorktreeIsolation(
  children: ParallelChildSpec[],
): { ok: true } | { ok: false; reason: string } {
  const seen = new Map<string, string>();
  for (const c of children) {
    const key = c.worktreePath.replace(/\\/g, '/').replace(/\/$/, '').toLowerCase();
    if (!key || key === '.' || key === './') {
      return { ok: false, reason: `Child ${c.name} missing worktree path` };
    }
    const prev = seen.get(key);
    if (prev) {
      return {
        ok: false,
        reason: `Same-checkout multi-write refused: ${prev} and ${c.name} share ${c.worktreePath}`,
      };
    }
    seen.set(key, c.name);
  }
  return { ok: true };
}

/** Default fan-out: parallelizable nodes become children under max concurrency. */
export function planNodesToParallelBatch(
  nodes: { id: string; title: string; parallelizable?: boolean }[],
  opts: { baseWorktree: string; baseBranch: string; maxParallel?: number },
): ParallelChildSpec[] {
  const max = opts.maxParallel ?? 4;
  const parallel = nodes.filter((n) => n.parallelizable !== false).slice(0, max);
  return parallel.map((n, i) => ({
    name: n.id,
    prompt: n.title,
    worktreePath: `${opts.baseWorktree}/ws-${n.id}`,
    branch: `${opts.baseBranch}-agent-${n.id}`,
  }));
}

export function advanceLifecycle(
  state: ChildLifecycle,
  event: 'start' | 'block' | 'succeed' | 'fail' | 'cancel',
): ChildLifecycle {
  switch (event) {
    case 'start':
      return state === 'pending' || state === 'blocked' ? 'running' : state;
    case 'block':
      return state === 'running' ? 'blocked' : state;
    case 'succeed':
      return 'succeeded';
    case 'fail':
      return 'failed';
    case 'cancel':
      return 'cancelled';
    default:
      return state;
  }
}
