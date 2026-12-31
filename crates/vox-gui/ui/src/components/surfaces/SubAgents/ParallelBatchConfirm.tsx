import React, { useMemo, useState } from 'react';
import {
  type ParallelChildSpec,
  type ParallelChildState,
  advanceLifecycle,
  validateWorktreeIsolation,
} from '../../../lib/parallelAgents';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { voxTransport } from '../../../transport';
import { unwrapMcpData } from '../../../transport/t3Wave3Shared';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';

export interface ParallelBatchConfirmProps {
  initialChildren: ParallelChildSpec[];
  onLaunch?: (children: ParallelChildSpec[]) => void;
  onCancel?: () => void;
}

/**
 * Warp-style batch confirmation before parallel child launch (PAR-01/04/05).
 */
export function ParallelBatchConfirm({
  initialChildren,
  onLaunch,
  onCancel,
}: ParallelBatchConfirmProps) {
  const { activeProjectId, activeRepoBinding } = useProjectTabs();
  const [drafts, setDrafts] = useState(initialChildren);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState<ParallelChildState[] | null>(null);

  const isolation = useMemo(() => validateWorktreeIsolation(drafts), [drafts]);

  const launch = () => {
    if (drafts.length === 0) {
      setError('Add at least one child spec before launching.');
      return;
    }
    if (!isolation.ok) {
      setError('reason' in isolation ? isolation.reason : 'Worktree isolation check failed');
      return;
    }
    setError(null);
    setLive(
      drafts.map((c) => ({
        ...c,
        lifecycle: 'pending',
      })),
    );
    void voxTransport
      .invokeMcpTool('vox_subagent_batch_spawn', {
        children: drafts.map((c) => ({
          name: c.name,
          prompt: c.prompt,
          worktree_path: c.worktreePath,
          branch: c.branch,
        })),
        project_id: activeProjectId ?? undefined,
        repository_id: activeRepoBinding?.repository_id ?? undefined,
      })
      .then((res) => {
        if (!res) {
          throw new Error('Parallel subagent batch spawn failed');
        }
        unwrapMcpData<unknown>(res);
        if (res.is_error) {
          throw new Error(
            typeof res.result === 'string' && res.result.trim()
              ? res.result
              : JSON.stringify(res.result ?? 'Parallel subagent batch spawn failed'),
          );
        }
        setLive((prev) =>
          (prev ?? []).map((x) => ({
            ...x,
            lifecycle: advanceLifecycle(x.lifecycle, 'start'),
          })),
        );
        onLaunch?.(drafts);
      })
      .catch((err) => {
        setLive((prev) =>
          (prev ?? []).map((x) => ({
            ...x,
            lifecycle: advanceLifecycle(x.lifecycle, 'fail'),
          })),
        );
        setError(sanitizeErrorForToast(err));
      });
  };

  return (
    <section
      data-testid="parallel-batch-confirm"
      aria-label="Confirm parallel agents"
      className="flex flex-col gap-2 rounded-md border border-border-subtle p-3"
    >
      <h2 className="text-[12px] font-semibold text-text-primary">Start helper agents</h2>
      <p className="text-[11px] text-text-muted">
        Each agent gets its own worktree. Edit prompts before launch.
      </p>
      <ul className="flex flex-col gap-2">
        {drafts.map((c, i) => (
          <li key={c.name} className="flex flex-col gap-1 rounded border border-border-subtle p-2">
            <span className="font-mono text-[11px] text-text-muted">{c.name}</span>
            <span className="text-[11px] text-text-muted">
              {c.worktreePath} · {c.branch}
            </span>
            <textarea
              data-testid={`parallel-child-prompt-${c.name}`}
              className="min-h-[48px] w-full rounded border border-border-subtle bg-transparent p-1 text-[12px] text-text-secondary"
              value={c.prompt}
              onChange={(e) => {
                const next = [...drafts];
                next[i] = { ...c, prompt: e.target.value };
                setDrafts(next);
              }}
            />
          </li>
        ))}
      </ul>
      {error ? (
        <p data-testid="parallel-batch-error" className="text-[11px] text-(--color-status-fail)">
          {error}
        </p>
      ) : null}
      {!isolation.ok ? (
        <p data-testid="parallel-batch-isolation-warn" className="text-[11px] text-(--color-status-warn)">
          {'reason' in isolation ? isolation.reason : 'Worktree isolation check failed'}
        </p>
      ) : null}
      <div className="flex gap-2">
        <button
          type="button"
          data-testid="parallel-batch-launch"
          className="rounded bg-brass/20 px-3 py-1 text-[12px] text-brass disabled:opacity-50"
          onClick={launch}
          disabled={!isolation.ok || drafts.length === 0}
        >
          Launch
        </button>
        <button
          type="button"
          data-testid="parallel-batch-cancel"
          className="rounded px-3 py-1 text-[12px] text-text-muted"
          onClick={onCancel}
        >
          Cancel
        </button>
      </div>
      {live ? (
        <ul data-testid="parallel-batch-lifecycle" className="flex flex-col gap-1">
          {live.map((c) => (
            <li key={c.name} className="font-mono text-[11px] text-text-secondary">
              {c.name}: {c.lifecycle}
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
