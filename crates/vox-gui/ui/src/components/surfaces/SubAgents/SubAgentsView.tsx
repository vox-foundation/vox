import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { consumeOrchestrationDeepLink } from '../../../lib/orchestrationDeepLink';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import type { SurfaceDecoratorProps } from '../decoratorRegistry';
import { useSubAgentStore } from './subAgentStore';
import { fetchTree, listenActivity } from './subAgentClient';
import { SubAgentActivityStream } from './SubAgentActivityStream';
import type { SubAgentNode } from './types';
import { ConciliumView } from '../Concilium/ConciliumView';
import { ParallelBatchConfirm } from './ParallelBatchConfirm';

type ScopedSubAgentNode = SubAgentNode & {
  project_id?: string | null;
  repository_id?: string | null;
  session_id?: string | null;
  chat_session_id?: string | null;
  worktree_path?: string | null;
  branch?: string | null;
  prompt?: string | null;
};

function findNode(nodes: SubAgentNode[], id: string): SubAgentNode | null {
  for (const n of nodes) {
    if (n.windowId === id) return n;
    const found = findNode(n.children, id);
    if (found) return found;
  }
  return null;
}

function flattenNodes(nodes: SubAgentNode[]): ScopedSubAgentNode[] {
  const out: ScopedSubAgentNode[] = [];
  const walk = (list: SubAgentNode[]) => {
    for (const n of list) {
      out.push(n as ScopedSubAgentNode);
      walk(n.children);
    }
  };
  walk(nodes);
  return out;
}

function filterTreeByScope(
  nodes: SubAgentNode[],
  scope: { projectId: string | null; repoId: string | null; sessionId: string | null },
): SubAgentNode[] {
  const out: SubAgentNode[] = [];
  for (const raw of nodes) {
    const n = raw as ScopedSubAgentNode;
    const filteredChildren = filterTreeByScope(n.children, scope);
    const projectOk = !scope.projectId || n.project_id === scope.projectId;
    const repoOk = !scope.repoId || n.repository_id === scope.repoId;
    const nodeSession = n.chat_session_id ?? n.session_id ?? null;
    const sessionOk = !scope.sessionId || nodeSession === scope.sessionId;
    if ((projectOk && repoOk && sessionOk) || filteredChildren.length > 0) {
      out.push({ ...n, children: filteredChildren });
    }
  }
  return out;
}

type S = ReturnType<typeof useSubAgentStore.getState>;
const selTree = (s: S) => s.tree;
const selSelected = (s: S) => s.selectedWindowId;
const selSetTree = (s: S) => s.setTree;
const selPushEvent = (s: S) => s.pushEvent;

/**
 * Mode 1 Compatibility Route (`surfaceDecorators['sub-agents']`).
 * Consolidates SubAgents onto `<ConciliumView initialFocus="board" />` while preserving
 * `useSubAgentStore`, `fetchTree`, and `listenActivity` contracts.
 */
export function SubAgentsView(props: SurfaceDecoratorProps) {
  const { activeProject, activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id ?? null;
  const tree = useSubAgentStore(selTree);
  const selected = useSubAgentStore(selSelected);
  const setTree = useSubAgentStore(selSetTree);
  const pushEvent = useSubAgentStore(selPushEvent);
  const [showBatchLauncher, setShowBatchLauncher] = useState(false);
  const [scopeToActiveProject, setScopeToActiveProject] = useState(false);
  const [sessionFilter, setSessionFilter] = useState<string | null>(null);
  const pendingDeepLinkRef = useRef<string | null>(null);

  useEffect(() => {
    const link = consumeOrchestrationDeepLink('agent');
    if (!link) return;
    const rawId = link.entityId;
    if (link.sessionId) setSessionFilter(link.sessionId);
    pendingDeepLinkRef.current = rawId;
    const st = useSubAgentStore.getState();
    const candidates = [rawId, rawId.startsWith('agent-') ? rawId : `agent-${rawId}`];
    const match = candidates.find((c) => findNode(st.tree, c) != null) ?? rawId;
    st.select(match);
  }, []);

  useEffect(() => {
    let live = true;
    fetchTree()
      .then((t) => {
        if (!live) return;
        setTree(t);
        const st = useSubAgentStore.getState();
        if (pendingDeepLinkRef.current) {
          const rawId = pendingDeepLinkRef.current;
          const candidates = [rawId, rawId.startsWith('agent-') ? rawId : `agent-${rawId}`];
          const match = candidates.find((c) => findNode(t, c) != null);
          if (match) {
            st.select(match);
            pendingDeepLinkRef.current = null;
          }
        }
        if (st.expanded.size === 0) {
          for (const root of t) {
            if (root.children.length > 0) {
              st.toggleExpand(root.windowId);
            }
          }
        }
      })
      .catch((err: unknown) => {
        if (!live) return;
        props.pushToast({
          tone: 'error',
          title: 'Sub-agent tree load failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      });
    return () => {
      live = false;
    };
  }, [setTree, props.pushToast]);

  useEffect(() => {
    let disposed = false;
    let un: (() => void) | undefined;
    listenActivity((e) => {
      const w =
        (e.kind as { window_id?: string }).window_id ??
        useSubAgentStore.getState().selectedWindowId;
      if (w) pushEvent(w, e);
    })
      .then((u) => {
        if (disposed) u();
        else un = u;
      })
      .catch((err: unknown) => {
        if (!disposed) {
          console.warn('SubAgents: live activity stream unavailable', err);
        }
      });
    return () => {
      disposed = true;
      un?.();
    };
  }, [pushEvent]);

  const handleSelectAgent = useCallback((id: string) => {
    useSubAgentStore.getState().select(id);
  }, []);

  const handlePushToast = useCallback(
    (msg: string, kind?: 'info' | 'error') => {
      props.pushToast({
        tone: kind === 'error' ? 'error' : 'info',
        title: kind === 'error' ? 'Vox Concilium Error' : 'Vox Concilium',
        body: msg,
        cause: kind === 'error' ? 'backend-error' : 'backend-ok',
      });
    },
    [props.pushToast],
  );

  const visibleTree = useMemo(() => {
    if (!scopeToActiveProject) return tree;
    return filterTreeByScope(tree, {
      projectId: activeProjectId ?? null,
      repoId: activeRepoId,
      sessionId: sessionFilter,
    });
  }, [tree, scopeToActiveProject, activeProjectId, activeRepoId, sessionFilter]);

  const scopedBadgeNodes = useMemo(() => flattenNodes(visibleTree), [visibleTree]);

  const renderSelectedAgentExtra = useCallback(
    (windowId: string) => {
      const found = findNode(visibleTree, windowId) as ScopedSubAgentNode | null;
      if (!found) return null;
      const repoLabel = found.repository_id ?? (scopeToActiveProject ? activeRepoId : null);
      return (
        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center gap-1.5 font-mono text-[11px] text-text-secondary">
            {repoLabel && (
              <span
                data-testid="subagent-node-repo-badge"
                className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5"
              >
                repo:{repoLabel}
              </span>
            )}
            {found.worktree_path && (
              <span
                data-testid="subagent-node-worktree-badge"
                className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 break-all"
              >
                wt:{found.worktree_path}
              </span>
            )}
            {found.branch && (
              <span
                data-testid="subagent-node-branch-badge"
                className="rounded border border-brass/40 bg-brass/10 px-1.5 py-0.5 text-brass"
              >
                branch:{found.branch}
              </span>
            )}
          </div>
          {found.prompt && (
            <div className="rounded border border-border-subtle bg-bg-base p-2 font-mono text-[11px] text-text-secondary">
              {found.prompt}
            </div>
          )}
          <SubAgentActivityStream windowId={windowId} />
        </div>
      );
    },
    [visibleTree, scopeToActiveProject, activeRepoId],
  );

  return (
    <div data-testid="sub-agents-surface" className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-center justify-end gap-2 px-1">
        {scopedBadgeNodes.length > 0 && (
          <div className="mr-auto flex flex-wrap items-center gap-1.5 font-mono text-[11px] text-text-muted">
            <span data-testid="subagents-visible-count">
              {scopedBadgeNodes.length} visible
            </span>
            {activeRepoId && (
              <span className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5">
                repo:{activeRepoId}
              </span>
            )}
            {scopedBadgeNodes.slice(0, 4).map((node) =>
              node.worktree_path || node.branch || node.repository_id ? (
                <span
                  key={node.windowId}
                  className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 text-text-secondary"
                >
                  {[
                    node.title,
                    node.repository_id ? `repo:${node.repository_id}` : null,
                    node.branch ? `branch:${node.branch}` : null,
                    node.worktree_path ? `wt:${node.worktree_path}` : null,
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </span>
              ) : null,
            )}
          </div>
        )}
        {sessionFilter && (
          <button
            type="button"
            data-testid="subagents-clear-session-filter"
            onClick={() => setSessionFilter(null)}
            className="rounded-md border border-brass/40 bg-brass/10 px-2.5 py-1 font-mono text-[11px] text-brass"
          >
            Session: {sessionFilter} (clear)
          </button>
        )}
        {activeProjectId && (
          <>
            <button
              type="button"
              data-testid="subagents-project-scope-toggle"
              aria-pressed={scopeToActiveProject}
              onClick={() => setScopeToActiveProject((v) => !v)}
              className={`rounded-md border px-2.5 py-1 font-mono text-[11px] transition-colors ${
                scopeToActiveProject
                  ? 'border-brass/40 bg-brass/10 text-brass'
                  : 'border-border-subtle bg-bg-elevated text-text-secondary hover:text-text-primary'
              }`}
            >
              {scopeToActiveProject ? 'Active Project' : 'All Projects'}
            </button>
            {scopeToActiveProject && (
              <span data-testid="subagents-active-scope" className="font-mono text-[11px] text-text-muted">
                Scope: {activeProject?.display_name ?? activeProjectId}
                {activeRepoId ? ` / ${activeRepoId}` : ''}
                {sessionFilter ? ` / ${sessionFilter}` : ''}
              </span>
            )}
          </>
        )}
        <button
          type="button"
          data-testid="toggle-parallel-batch-launcher"
          onClick={() => setShowBatchLauncher((v) => !v)}
          className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 font-mono text-[11px] text-text-secondary hover:border-brass/50 hover:text-text-primary"
        >
          {showBatchLauncher ? 'Hide Batch Launcher' : 'New Parallel Batch'}
        </button>
      </div>
      {showBatchLauncher && (
        <ParallelBatchConfirm
          initialChildren={[]}
          onCancel={() => setShowBatchLauncher(false)}
        />
      )}
      <div className="min-h-0 flex-1">
        <ConciliumView
          initialFocus="board"
          subAgentNodes={visibleTree}
          selectedAgentId={selected}
          onSelectAgent={handleSelectAgent}
          pushToast={handlePushToast}
          gamifyEnabled={props.gamifyEnabled}
          renderSelectedAgentExtra={renderSelectedAgentExtra}
        />
      </div>
    </div>
  );
}
