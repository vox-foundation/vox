import React, { useCallback, useMemo, useState } from 'react';
import { PlanPanel, type PlanNodeView } from './PlanPanel';
import {
  applyHumanStickyEdit,
  mergeAgentPlanNodes,
  splitStickyTask,
  type StickyRegistry,
} from '../../../lib/taskStickyMerge';
import { recordTaskLedgerOp } from '../../../lib/taskLedgerSync';
import {
  planNodesToParallelBatch,
  type ParallelChildSpec,
} from '../../../lib/parallelAgents';
import { ParallelBatchConfirm } from '../SubAgents/ParallelBatchConfirm';

export interface TaskCockpitProps {
  planSessionId: string | null | undefined;
  planVersion: number | null | undefined;
  /** Agent/backend nodes — merged with sticky human edits before display. */
  nodes: PlanNodeView[];
  onDiscard?: () => void;
  /** Optional controlled sticky registry (tests / parent ownership). */
  stickyRegistry?: StickyRegistry;
  onStickyRegistryChange?: (next: StickyRegistry) => void;
  /** When true, cockpit chrome is always visible even with zero nodes (TASK-01). */
  alwaysOn?: boolean;
}

/**
 * Always-on editable task cockpit (v12.0 TASK-01..04).
 * Composes PlanPanel with sticky merge, pin, and split controls.
 */
export function TaskCockpit({
  planSessionId,
  planVersion,
  nodes,
  onDiscard,
  stickyRegistry: controlledReg,
  onStickyRegistryChange,
  alwaysOn = true,
}: TaskCockpitProps) {
  const [localReg, setLocalReg] = useState<StickyRegistry>({});
  const [forceSerial, setForceSerial] = useState(false);
  const [parallelBatch, setParallelBatch] = useState<ParallelChildSpec[] | null>(null);
  const registry = controlledReg ?? localReg;
  const setRegistry = useCallback(
    (next: StickyRegistry) => {
      if (onStickyRegistryChange) onStickyRegistryChange(next);
      else setLocalReg(next);
    },
    [onStickyRegistryChange],
  );

  const displayNodes = useMemo(
    () =>
      mergeAgentPlanNodes(
        nodes as Array<PlanNodeView & { pinned?: boolean }>,
        registry,
      ),
    [nodes, registry],
  );

  const pinTask = (taskId: string, title: string) => {
    const next = applyHumanStickyEdit(registry, taskId, {
      title,
      pinned: !(registry[taskId]?.pinned ?? false),
    });
    setRegistry(next);
    recordTaskLedgerOp({
      kind: 'edit',
      taskId,
      title,
      actor: 'human',
      summary: `pin ${taskId}`,
    });
  };

  const splitTask = (taskId: string, title: string) => {
    const newId = `${taskId}-split-${Date.now().toString(36)}`;
    const next = splitStickyTask(registry, taskId, title, newId);
    setRegistry(next);
    recordTaskLedgerOp({
      kind: 'add',
      taskId: newId,
      title: next[newId]?.title,
      actor: 'human',
      summary: `split ${taskId} -> ${newId}`,
    });
  };

  const openParallelBatch = () => {
    if (forceSerial || displayNodes.length === 0) return;
    setParallelBatch(
      planNodesToParallelBatch(
        displayNodes.map((n) => ({ id: n.node_id, title: n.description })),
        { baseWorktree: '.vox-worktrees', baseBranch: 'axis-parallel' },
      ),
    );
  };

  const showEmptyChrome = alwaysOn && displayNodes.length === 0 && !planSessionId;

  return (
    <section
      data-testid="task-cockpit"
      aria-label="Task list"
      className="flex min-h-0 flex-col gap-1"
    >
      <header className="flex items-center justify-between gap-2 px-1">
        <h2 className="text-[11px] font-semibold uppercase tracking-[0.08em] text-text-muted">
          Task list
        </h2>
        <div className="flex items-center gap-2">
          <label className="flex cursor-pointer items-center gap-1 text-[11px] text-text-muted">
            <input
              type="checkbox"
              data-testid="task-cockpit-force-serial"
              checked={forceSerial}
              onChange={(e) => {
                setForceSerial(e.target.checked);
                if (e.target.checked) setParallelBatch(null);
              }}
            />
            <span>Force serial</span>
          </label>
          <button
            type="button"
            data-testid="task-cockpit-run-parallel"
            disabled={forceSerial || displayNodes.length === 0}
            onClick={openParallelBatch}
            className="rounded border border-border-subtle px-1.5 py-0.5 text-[11px] text-text-secondary hover:text-brass disabled:opacity-40"
          >
            Run parallel
          </button>
          <span className="font-mono text-[11px] tabular-nums text-text-muted" data-testid="task-cockpit-count">
            {displayNodes.length}
          </span>
        </div>
      </header>

      {parallelBatch ? (
        <ParallelBatchConfirm
          initialChildren={parallelBatch}
          onCancel={() => setParallelBatch(null)}
        />
      ) : null}

      {showEmptyChrome ? (
        <p className="px-1 text-[12px] text-text-muted" data-testid="task-cockpit-empty-hint">
          Tasks from this chat appear here. You can edit, pin, and split them anytime.
        </p>
      ) : null}

      <PlanPanel
        planSessionId={planSessionId}
        planVersion={planVersion}
        nodes={displayNodes}
        onDiscard={onDiscard}
      />

      {displayNodes.length > 0 ? (
        <ul className="flex flex-col gap-0.5 px-1" data-testid="task-cockpit-sticky-actions" aria-label="Task actions">
          {displayNodes.slice(0, 12).map((n) => (
            <li key={n.node_id} className="flex items-center gap-1">
              <button
                type="button"
                data-testid={`task-cockpit-pin-${n.node_id}`}
                className="rounded px-1 text-[11px] text-text-muted hover:text-brass"
                onClick={() => pinTask(n.node_id, n.description)}
              >
                {registry[n.node_id]?.pinned || (n as { pinned?: boolean }).pinned ? 'Unpin' : 'Pin'}
              </button>
              <button
                type="button"
                data-testid={`task-cockpit-split-${n.node_id}`}
                className="rounded px-1 text-[11px] text-text-muted hover:text-brass"
                onClick={() => splitTask(n.node_id, n.description)}
              >
                Split
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
