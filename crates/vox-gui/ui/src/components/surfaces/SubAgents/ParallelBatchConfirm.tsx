import React, { useMemo, useState } from 'react';
import {
  type ParallelChildSpec,
  type ParallelChildState,
  advanceLifecycle,
  validateWorktreeIsolation,
} from '../../../lib/parallelAgents';
import { hopperSubmit, provisionParallelWorktrees } from '../../../transport';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';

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
  const [drafts, setDrafts] = useState(initialChildren);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState<ParallelChildState[] | null>(null);

  const isolation = useMemo(() => validateWorktreeIsolation(drafts), [drafts]);

  const [provisioning, setProvisioning] = useState(false);

  const launch = () => {
    if (!isolation.ok) {
      setError('reason' in isolation ? isolation.reason : 'Worktree isolation check failed');
      return;
    }
    setError(null);
    setProvisioning(true);
    void (async () => {
      let provisionedMap = new Map<string, { worktreePath: string; branch: string }>();
      try {
        const provisioned = await provisionParallelWorktrees(
          drafts.map((c) => ({
            name: c.name,
            worktreePath: c.worktreePath,
            branch: c.branch,
          })),
        );
        for (const p of provisioned ?? []) {
          provisionedMap.set(p.name, { worktreePath: p.worktreePath, branch: p.branch });
        }
      } catch (err) {
        setError(sanitizeErrorForToast(err));
        setProvisioning(false);
        return;
      }

      setProvisioning(false);
      onLaunch?.(drafts);
      setLive(
        drafts.map((c) => ({
          ...c,
          lifecycle: advanceLifecycle('pending', 'start'),
        })),
      );
      // PAR-01: submit each child through hopper with provisioned worktree affinity tags.
      await Promise.all(
        drafts.map(async (c) => {
          const target = provisionedMap.get(c.name) ?? c;
          try {
            await hopperSubmit(`[parallel:${c.name}] ${c.prompt}`, [
              `worktree:${target.worktreePath}`,
              `branch:${target.branch}`,
            ]);
            setLive((prev) =>
              (prev ?? []).map((x) =>
                x.name === c.name
                  ? { ...x, lifecycle: advanceLifecycle(x.lifecycle, 'succeed') }
                  : x,
              ),
            );
          } catch (err) {
            setLive((prev) =>
              (prev ?? []).map((x) =>
                x.name === c.name
                  ? { ...x, lifecycle: advanceLifecycle(x.lifecycle, 'fail') }
                  : x,
              ),
            );
            setError(sanitizeErrorForToast(err));
          }
        }),
      );
    })();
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
            <span className="font-mono text-[10px] text-text-muted">{c.name}</span>
            <span className="text-[10px] text-text-muted">
              {c.worktreePath} · {c.branch}
            </span>
            <textarea
              data-testid={`parallel-child-prompt-${c.name}`}
              aria-label={`Prompt for ${c.name}`}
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
          className="rounded bg-brass/20 px-3 py-1 text-[12px] text-brass"
          onClick={launch}
          disabled={!isolation.ok || provisioning}
        >
          {provisioning ? 'Provisioning…' : 'Launch'}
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
