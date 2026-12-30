import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { PlanPanel, type PlanNodeView } from './PlanPanel';
import {
  applyHumanStickyEdit,
  mergeAgentPlanNodes,
  splitStickyTask,
  type StickyRegistry,
} from '../../../lib/taskStickyMerge';
import { makeTaskLedgerScopeKey, recordTaskLedgerOp } from '../../../lib/taskLedgerSync';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { hopperRename, hopperSubmit, insertPlanNode, updatePlanNode } from '../../../transport';

export interface TaskCockpitProps {
  planSessionId: string | null | undefined;
  planVersion: number | null | undefined;
  /** Optional project capsule id for ledger scoping. */
  projectId?: string | null;
  /** Optional chat session id threaded onto standalone hopper splits. */
  sessionId?: string | null;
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
  projectId,
  sessionId,
  nodes,
  onDiscard,
  stickyRegistry: controlledReg,
  onStickyRegistryChange,
  alwaysOn = true,
}: TaskCockpitProps) {
  const scopeKey = makeTaskLedgerScopeKey(projectId, sessionId);
  const scopeGenRef = useRef(0);
  const [localReg, setLocalReg] = useState<StickyRegistry>({});
  const [error, setError] = useState<string | null>(null);
  const splittingRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    scopeGenRef.current += 1;
    setLocalReg({});
    setError(null);
    splittingRef.current.clear();
  }, [planSessionId, projectId, sessionId]);
  const registry = controlledReg ?? localReg;
  const setRegistry = useCallback(
    (next: StickyRegistry) => {
      if (onStickyRegistryChange) onStickyRegistryChange(next);
      else setLocalReg(next);
    },
    [onStickyRegistryChange],
  );

  const displayNodes = useMemo(
    () => mergeAgentPlanNodes(nodes, registry),
    [nodes, registry],
  );

  const pinTask = (taskId: string, title: string) => {
    const capturedScopeKey = scopeKey;
    const next = applyHumanStickyEdit(registry, taskId, {
      title,
      pinned: !(registry[taskId]?.pinned ?? false),
    });
    setRegistry(next);
    recordTaskLedgerOp(
      {
        kind: 'edit',
        taskId,
        title,
        actor: 'human',
        summary: `pin ${taskId}`,
      },
      capturedScopeKey,
    );
  };

  const splitTask = async (taskId: string, title: string) => {
    if (splittingRef.current.has(taskId)) return;
    splittingRef.current.add(taskId);
    const capturedScopeKey = scopeKey;
    const capturedGen = scopeGenRef.current;
    const newId = `${taskId}-split-${crypto.randomUUID()}`;
    const prevReg = registry;
    const next = splitStickyTask(registry, taskId, title, newId);
    const partATitle = next[taskId]?.title ?? `${title} (part A)`;
    const partBTitle = next[newId]?.title ?? `${title} (part B)`;
    setError(null);
    setRegistry(next);
    try {
      if (planSessionId && planVersion != null) {
        await updatePlanNode(planSessionId, planVersion, taskId, partATitle);
        await insertPlanNode(planSessionId, planVersion, newId, partBTitle, []);
        recordTaskLedgerOp(
          {
            kind: 'edit',
            taskId,
            title: partATitle,
            origin: 'plan',
            planSessionId,
            actor: 'human',
            summary: `split rename ${taskId} -> ${partATitle}`,
          },
          capturedScopeKey,
        );
        recordTaskLedgerOp(
          {
            kind: 'add',
            taskId: newId,
            title: partBTitle,
            origin: 'plan',
            planSessionId,
            actor: 'human',
            summary: `split ${taskId} -> ${newId}`,
          },
          capturedScopeKey,
        );
      } else {
        const created = await hopperSubmit(partBTitle, [], sessionId?.trim() || undefined);
        const realId = created?.item_id;
        if (!realId) {
          throw new Error('Split task created without server item_id');
        }
        await hopperRename(taskId, partATitle);
        if (scopeGenRef.current === capturedGen) {
          const reconciled: StickyRegistry = { ...next };
          delete reconciled[newId];
          reconciled[realId] = {
            ...next[newId],
            title: created.intent ?? partBTitle,
          };
          setRegistry(reconciled);
        }
        recordTaskLedgerOp(
          {
            kind: 'edit',
            taskId,
            title: partATitle,
            origin: 'hopper',
            sessionId: sessionId ?? null,
            actor: 'human',
            summary: `split rename ${taskId} -> ${partATitle}`,
          },
          capturedScopeKey,
        );
        recordTaskLedgerOp(
          {
            kind: 'add',
            taskId: realId,
            title: created.intent ?? partBTitle,
            origin: 'hopper',
            sessionId: sessionId ?? null,
            actor: 'human',
            summary: `split ${taskId} -> ${realId}`,
          },
          capturedScopeKey,
        );
      }
    } catch (err) {
      if (scopeGenRef.current === capturedGen) {
        setRegistry(prevReg);
        setError(sanitizeErrorForToast(err));
      }
    } finally {
      if (scopeGenRef.current === capturedGen) {
        splittingRef.current.delete(taskId);
      }
    }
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
        <span className="font-mono text-[11px] tabular-nums text-text-muted" data-testid="task-cockpit-count">
          {displayNodes.length}
        </span>
      </header>

      {error ? (
        <div
          role="alert"
          data-testid="task-cockpit-error"
          className="mx-1 rounded-sm border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-2 py-1 text-[11px] text-(--color-status-fail)"
        >
          {error}
        </div>
      ) : null}

      {showEmptyChrome ? (
        <p className="px-1 text-[12px] text-text-muted" data-testid="task-cockpit-empty-hint">
          Tasks from this chat appear here. You can edit, pin, and split them anytime.
        </p>
      ) : null}

      <PlanPanel
        planSessionId={planSessionId}
        planVersion={planVersion}
        projectId={projectId}
        sessionId={sessionId}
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
                onClick={() => {
                  void splitTask(n.node_id, n.description);
                }}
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
