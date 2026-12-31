import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { useLudusStore } from '../../gamify/store';
import { Icon } from '../../ui/Icons';
import { Button } from '../../ui/Button';
import { EmptyState } from '../../ui/EmptyState';
import { DataTable } from '../../ui/DataTable';
import { VoxSelect } from '../../ui/Select';
import { BentoCard, BentoGrid, BentoScrollRegion } from '../../ui/BentoGrid';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { TaskRow, dedupeLinkedTaskRows, filterBySession, findWriteOverlaps, mapHopperTasksToRows, mapOrchestratorTasksToRows, mapPlanNodesToRows, type HopperTaskDto, type OrchestratorTaskDto } from './tasksHelpers';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import { consumeOrchestrationDeepLink } from '../../../lib/orchestrationDeepLink';
import { TaskComposer } from './TaskComposer';
import { TaskInspectorDrawer } from './TaskInspectorDrawer';
import {
  feedbackList,
  hopperDispatch,
  hopperList,
  hopperMarkDone,
  hopperRename,
  hopperReopen,
  hopperSetRepository,
  hopperSubmit,
  invokeCmd,
  listPlanNodes,
  listenEvent,
  listenFeedbackChanged,
  setPlanNodeStatus,
  voxTransport,
  type FeedbackRow,
  type PlanNodeDto,
} from '../../../transport';
import {
  parsePendingApprovals,
  type McpInvokeResult,
  type PendingApprovalRow,
} from '../../../lib/mcpToolResult';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import { priorityLabel, TASK_PRIORITY_WIRE } from '../../../lib/taskPriority';
import type { AttentionInbox } from '../../../hooks/useAttentionInbox';
import type { Toast } from '../../../types/tauri';

const isTerminalLifecycle = (lifecycle: string): boolean =>
  lifecycle === 'completed' || lifecycle === 'cancelled' || lifecycle === 'failed';

const isHiddenTerminalLifecycle = (lifecycle: string): boolean =>
  lifecycle === 'completed' || lifecycle === 'cancelled';

export function TasksView({
  pushToast: _pushToast,
  gamifyEnabled = false,
  attention,
}: {
  pushToast?: (t: Toast) => void;
  gamifyEnabled?: boolean;
  /** When provided, this surface sources its task/feedback data from the
   *  shared inbox instead of self-fetching (App owns polling via
   *  useAttentionInbox) — mirrors NeedsYouSurface's dual-mode pattern. */
  attention?: AttentionInbox;
}) {
  const { activeProject, activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id ?? null;
  const [selfHopperTasks, setSelfHopperTasks] = useState<HopperTaskDto[]>([]);
  const [selfNeedsYou, setSelfNeedsYou] = useState<FeedbackRow[]>([]);
  const [orchTasks, setOrchTasks] = useState<OrchestratorTaskDto[]>([]);
  const [planNodes, setPlanNodes] = useState<PlanNodeDto[]>([]);
  const [planSessionId, setPlanSessionId] = useState<string | null>(null);
  const [planVersion, setPlanVersion] = useState<number>(1);
  const [loading, setLoading] = useState(!attention);
  const [error, setError] = useState<string | null>(null);
  const [degradedNotice, setDegradedNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [sessionFilter, setSessionFilter] = useState<string | null>(null);
  const [originFilter, setOriginFilter] = useState<'all' | 'hopper' | 'orchestrator' | 'plan'>('all');
  const [showAllSessions, setShowAllSessions] = useState(false);
  const [showBlocked, setShowBlocked] = useState(true);
  const [showTerminal, setShowTerminal] = useState(false);
  const [scopeToActiveProject, setScopeToActiveProject] = useState(false);
  const [scopeToActiveRepo, setScopeToActiveRepo] = useState(false);
  const [selectedRepoId, setSelectedRepoId] = useState<string>(activeRepoId ?? '');
  const [dispatchMode, setDispatchMode] = useState<'backlog' | 'run_now'>('backlog');
  const [selectedTaskHandle, setSelectedTaskHandle] = useState<string | null>(null);
  const [editingRowHandle, setEditingRowHandle] = useState<string | null>(null);
  const [editTitleDraft, setEditTitleDraft] = useState('');
  const [editRepoDraft, setEditRepoDraft] = useState('');
  const [pendingApprovals, setPendingApprovals] = useState<PendingApprovalRow[]>([]);
  const [sessionTitles, setSessionTitles] = useState<Record<string, string>>({});
  const [firstChatSessionId, setFirstChatSessionId] = useState<string | null>(null);
  const [lifecycleFilter, setLifecycleFilter] = useState<'all' | 'in_progress' | 'queued'>('all');
  const mounted = useRef(true);

  useEffect(() => {
    setSelectedRepoId(activeRepoId ?? '');
  }, [activeRepoId]);

  const selfRefresh = useCallback(async () => {
    try {
      const degraded: string[] = [];
      const [data, feedback, orch] = await Promise.all([
        hopperList(),
        feedbackList().catch((err: unknown) => {
          console.warn('TasksView: feedbackList degraded', err);
          degraded.push('feedback');
          return { needsYou: [] as FeedbackRow[] };
        }),
        voxTransport
          .listOrchestratorTasks()
          .then(r => (Array.isArray(r) ? (r as unknown as OrchestratorTaskDto[]) : []))
          .catch((err: unknown) => {
            console.warn('TasksView: listOrchestratorTasks degraded', err);
            degraded.push('orchestrator tasks');
            return [] as OrchestratorTaskDto[];
          }),
      ]);
      if (mounted.current) {
        setSelfHopperTasks(data);
        setSelfNeedsYou(feedback?.needsYou ?? []);
        setOrchTasks(orch);
        setError(null);
        setDegradedNotice(
          degraded.length > 0
            ? `Partial data: failed to refresh ${degraded.join(' and ')}. Hopper rows remain visible.`
            : null,
        );
      }
    } catch (e) {
      if (mounted.current) setError(sanitizeErrorForToast(e));
    } finally {
      if (mounted.current) setLoading(false);
    }
  }, []);

  const fetchOrch = useCallback(async () => {
    try {
      const rows = await voxTransport.listOrchestratorTasks() as unknown as OrchestratorTaskDto[];
      // Coerce non-arrays (mirrors useAttentionInbox's `tasks ?? []`): the
      // transport returns the raw invoke result with no null guard
      // (transport.ts:366-368), and both Phase-1 TasksView tests mock invoke to
      // RESOLVE null — `rows.map` in the memo would TypeError otherwise.
      if (mounted.current) {
        setOrchTasks(Array.isArray(rows) ? rows : []);
        setDegradedNotice(null);
      }
    } catch (err: unknown) {
      console.warn('TasksView: listOrchestratorTasks degraded (shared inbox mode)', err);
      if (mounted.current) {
        setDegradedNotice('Partial data: orchestrator tasks unavailable. Hopper rows remain visible.');
      }
    }
  }, []);

  const refresh = useCallback(async () => {
    if (attention) {
      await attention.refresh();
      return;
    }
    await selfRefresh();
  }, [attention, selfRefresh]);

  useEffect(() => {
    const link = consumeOrchestrationDeepLink('task');
    if (!link) return;
    setSelectedTaskHandle(link.entityId);
    if (link.sessionId) {
      setSessionFilter(link.sessionId);
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    if (typeof voxTransport.chatListSessions === 'function') {
      void voxTransport
        .chatListSessions()
        .then((list) => {
          if (!mounted.current || !Array.isArray(list)) return;
          setSessionTitles(Object.fromEntries(list.map((s) => [s.session_id, s.title])));
          if (list.length > 0 && list[0]?.session_id) {
            setFirstChatSessionId(list[0].session_id);
          }
        })
        .catch((err: unknown) => {
          // Session titles are decorative; keep session ids if lookup fails.
          console.warn('TasksView: chatListSessions failed', err);
        });
    }
    // Shared-inbox mode: App already owns polling via useAttentionInbox —
    // but the shared inbox supplies only hopper rows, so the orchestrator
    // read still runs here (mount + tasks-changed).
    if (attention) {
      fetchOrch();
      const orchSub = listenEvent<void>('vox://tasks-changed', () => {
        fetchOrch();
      }).catch((err: unknown) => {
        console.warn('TasksView: vox://tasks-changed listener unavailable', err);
        return undefined;
      });
      return () => {
        mounted.current = false;
        orchSub.then((fn) => fn?.());
      };
    }

    selfRefresh();
    // listen() rejects when the Tauri event bridge is unavailable (bare
    // browser, tests) — guard so nothing leaks an unhandled rejection and
    // cleanup still resolves.
    const sub = listenEvent<void>('vox://tasks-changed', () => {
      selfRefresh();
    }).catch((err: unknown) => {
      console.warn('TasksView: vox://tasks-changed listener unavailable', err);
      return undefined;
    });
    const subFeedback = listenFeedbackChanged(() => {
      selfRefresh();
    }).catch((err: unknown) => {
      console.warn('TasksView: feedback listener unavailable', err);
      return undefined;
    });
    return () => {
      mounted.current = false;
      sub.then((fn) => fn?.());
      subFeedback.then((fn) => fn?.());
    };
  }, [attention, selfRefresh, fetchOrch]);

  const activePlanSessionId = sessionFilter ?? firstChatSessionId;
  useEffect(() => {
    if (!activePlanSessionId) {
      setPlanNodes([]);
      setPlanSessionId(null);
      setPlanVersion(1);
      return;
    }
    let active = true;
    void (async () => {
      let resolvedSessionId = activePlanSessionId;
      let resolvedVersion = 1;
      try {
        const latest = await invokeCmd<{ plan_session_id?: string; plan_version?: number } | null>(
          'get_latest_plan_for_chat',
          { sessionId: activePlanSessionId },
        );
        if (latest && typeof latest === 'object') {
          if (typeof latest.plan_session_id === 'string' && latest.plan_session_id.trim()) {
            resolvedSessionId = latest.plan_session_id.trim();
          }
          if (typeof latest.plan_version === 'number' && Number.isFinite(latest.plan_version) && latest.plan_version > 0) {
            resolvedVersion = latest.plan_version;
          }
        }
      } catch (err: unknown) {
        console.warn('TasksView: get_latest_plan_for_chat unavailable, using version 1', err);
      }
      if (!active || !mounted.current) return;
      try {
        const nodes = await listPlanNodes(resolvedSessionId, resolvedVersion);
        if (!active || !mounted.current) return;
        setPlanNodes(Array.isArray(nodes) ? nodes : []);
        setPlanSessionId(resolvedSessionId);
        setPlanVersion(resolvedVersion);
      } catch (err: unknown) {
        if (!active || !mounted.current) return;
        console.warn('TasksView: list_plan_nodes failed', err);
        setPlanNodes([]);
        setPlanSessionId(null);
      }
    })();
    return () => {
      active = false;
    };
  }, [activePlanSessionId]);

  const rows: TaskRow[] = useMemo(() => {
    const tasks = attention ? attention.hopperTasks : selfHopperTasks;
    const feedbackNeedsYou = attention ? attention.needsYou : selfNeedsYou;
    const gateSet = new Set<number>(feedbackNeedsYou.flatMap(f => f.gates ?? []));
    const planRows =
      planSessionId && planNodes.length > 0
        ? mapPlanNodesToRows(planNodes, planSessionId, activeProjectId, activeRepoId, planVersion)
        : [];
    return dedupeLinkedTaskRows([
      ...mapOrchestratorTasksToRows(orchTasks, gateSet),
      ...mapHopperTasksToRows(tasks, gateSet),
      ...planRows,
    ]);
  }, [attention, selfHopperTasks, selfNeedsYou, orchTasks, planNodes, planSessionId, planVersion, activeProjectId, activeRepoId]);

  const hasBlockedRows = useMemo(() => rows.some((r) => r.lifecycle === 'blocked'), [rows]);
  useEffect(() => {
    if (!hasBlockedRows || typeof voxTransport.invokeMcpTool !== 'function') {
      setPendingApprovals([]);
      return;
    }
    let active = true;
    void voxTransport
      .invokeMcpTool('vox_pending_approvals', {})
      .then((res) => {
        if (!active || !mounted.current) return;
        const parsed = parsePendingApprovals({
          tool: 'vox_pending_approvals',
          is_error: Boolean(res?.is_error),
          result: res?.result,
        } satisfies McpInvokeResult);
        setPendingApprovals(parsed);
      })
      .catch((err: unknown) => {
        if (!active || !mounted.current) return;
        console.warn('TasksView: vox_pending_approvals failed', err);
        setPendingApprovals([]);
      });
    return () => {
      active = false;
    };
  }, [hasBlockedRows, rows.length]);

  const act = useCallback(
    async (fn: () => Promise<unknown>) => {
      setBusy(true);
      try {
        await fn();
        await refresh();
      } catch (e) {
        setError(sanitizeErrorForToast(e));
      } finally {
        setBusy(false);
      }
    },
    [refresh]
  );

  const addTask = (intent: string) => {
    act(async () => {
      const targetRepoId = selectedRepoId.trim() || activeRepoId || null;
      if (activeProjectId || targetRepoId || dispatchMode === 'run_now') {
        await hopperSubmit(
          intent,
          [],
          sessionFilter,
          null,
          activeProjectId ?? null,
          targetRepoId,
          dispatchMode,
        );
      } else {
        await hopperSubmit(intent, [], sessionFilter);
      }
      void recordGamifyGuiEvent('task_submitted', { description: intent }, { enabled: gamifyEnabled });
    });
  };

  const dispatchTask = (r: TaskRow) => act(() => hopperDispatch(String(r.id)));

  const remove = (r: TaskRow) =>
    act(() => {
      if (r.origin === 'orchestrator') {
        return invokeCmd('cancel_orchestrator_task', { taskId: Number(r.id) });
      }
      if (r.origin === 'plan') {
        const sid = r.plan_session_id ?? r.session_id;
        if (!sid) {
          throw new Error('Plan session id is missing for this plan node.');
        }
        return setPlanNodeStatus(sid, r.plan_version ?? planVersion, r.plan_node_id ?? String(r.id), 'cancelled');
      }
      return invokeCmd('hopper_cancel', { itemId: String(r.id) });
    });

  const markDone = (r: TaskRow) =>
    act(async () => {
      if (r.origin === 'orchestrator') {
        const res = await voxTransport.invokeMcpTool('vox_task_complete', { task_id: Number(r.id) });
        if (!res || res.is_error) throw new Error(`Failed to complete task #${r.id}`);
        return;
      }
      if (r.origin === 'plan') {
        const sid = r.plan_session_id ?? r.session_id;
        if (!sid) throw new Error('Plan session id is missing for this plan node.');
        await setPlanNodeStatus(sid, r.plan_version ?? planVersion, r.plan_node_id ?? String(r.id), 'completed');
        return;
      }
      await hopperMarkDone(String(r.id));
    });

  const reopen = (r: TaskRow) =>
    act(async () => {
      if (r.origin === 'orchestrator') {
        const res = await voxTransport.invokeMcpTool('vox_task_retry', { task_id: Number(r.id) });
        if (!res || res.is_error) throw new Error(`Failed to retry task #${r.id}`);
        return;
      }
      if (r.origin === 'plan') {
        const sid = r.plan_session_id ?? r.session_id;
        if (!sid) throw new Error('Plan session id is missing for this plan node.');
        await setPlanNodeStatus(sid, r.plan_version ?? planVersion, r.plan_node_id ?? String(r.id), 'pending');
        return;
      }
      await hopperReopen(String(r.id));
    });

  const saveInlineEdit = (r: TaskRow) =>
    act(async () => {
      const nextTitle = editTitleDraft.trim();
      if (!nextTitle) throw new Error('Task description cannot be empty.');
      const nextRepo = editRepoDraft.trim() || null;
      if (r.origin === 'hopper') {
        if (nextTitle !== r.description) await hopperRename(String(r.id), nextTitle);
        if (repoOptions.length > 0 && nextRepo !== (r.repository_id ?? null)) {
          await hopperSetRepository(String(r.id), nextRepo);
        }
      } else if (r.origin === 'orchestrator') {
        const payload: Record<string, unknown> = { task_id: Number(r.id), description: nextTitle };
        if (repoOptions.length > 0) {
          if (nextRepo) payload.repository_id = nextRepo;
          else payload.clear_repository_id = true;
        }
        const res = await voxTransport.invokeMcpTool('vox_task_edit_spec', payload);
        if (!res || res.is_error) throw new Error(`Failed to edit task #${r.id}`);
      } else if (r.origin === 'plan') {
        const sid = r.plan_session_id ?? r.session_id;
        if (!sid) throw new Error('Plan session id is missing for this plan node.');
        await invokeCmd('update_plan_node', {
          planSessionId: sid,
          planVersion: r.plan_version ?? planVersion,
          nodeId: r.plan_node_id ?? String(r.id),
          description: nextTitle,
        });
      }
      setEditingRowHandle(null);
    });

  const resolveRowApproval = (approvalId: string, outcome: 'approved' | 'rejected') =>
    act(async () => {
      const res = await voxTransport.invokeMcpTool('vox_resolve_approval', {
        approval_id: approvalId,
        outcome,
      });
      if (!res || res.is_error) throw new Error(`Failed to resolve approval ${approvalId}`);
    });

  const reprioritize = (r: TaskRow, priority: number) =>
    act(() =>
      r.origin === 'orchestrator'
        ? invokeCmd('reorder_orchestrator_task', { taskId: Number(r.id), priority: priorityLabel(priority) })
        : invokeCmd('hopper_reprioritize', { itemId: String(r.id), priority }),
    );

  const repoOptions = useMemo(
    () =>
      (activeProject?.repo_bindings ?? []).map((b) => ({
        value: b.repository_id,
        label: b.integration_bookmark ? `${b.repository_id} (${b.integration_bookmark})` : b.repository_id,
      })),
    [activeProject],
  );

  const presentSessions = Array.from(
    new Set(rows.map(r => r.session_id).filter((s): s is string => !!s))
  );
  const overlaps = findWriteOverlaps(rows);
  const projectFilteredRows =
    scopeToActiveProject && activeProjectId
      ? rows.filter(r => r.project_id === activeProjectId)
      : rows;
  const repoFilteredRows =
    scopeToActiveRepo && activeRepoId
      ? projectFilteredRows.filter(r => r.repository_id === activeRepoId)
      : projectFilteredRows;
  const sessionFilteredRows = filterBySession(repoFilteredRows, sessionFilter);
  const originFilteredRows =
    originFilter === 'all'
      ? sessionFilteredRows
      : sessionFilteredRows.filter(r => r.origin === originFilter);
  const terminalCount = originFilteredRows.filter(r => isHiddenTerminalLifecycle(r.lifecycle)).length;
  const filteredRows = originFilteredRows.filter(
    r => (showBlocked || r.lifecycle !== 'blocked') && (showTerminal || !isHiddenTerminalLifecycle(r.lifecycle))
  );
  const inspectedRow = selectedTaskHandle
    ? rows.find(
        r =>
          (r.handle ?? String(r.id)) === selectedTaskHandle ||
          String(r.id) === selectedTaskHandle,
      ) ?? null
    : null;

  const columns = [
    {
      key: 'priority',
      header: 'Priority',
      width: 114,
      render: (r: TaskRow) => (
        <VoxSelect
          size="xs"
          aria-label={`Priority for task #${r.id.toString().slice(0, 8)}`}
          value={String(
            r.priority === 'urgent'
              ? TASK_PRIORITY_WIRE.urgent
              : r.priority === 'background'
                ? TASK_PRIORITY_WIRE.background
                : TASK_PRIORITY_WIRE.normal
          )}
          onValueChange={(v) => {
            reprioritize(r, Number(v));
          }}
          disabled={busy || r.lifecycle === 'blocked'}
          options={[
            { value: String(TASK_PRIORITY_WIRE.urgent), label: 'Urgent' },
            { value: String(TASK_PRIORITY_WIRE.normal), label: 'Normal' },
            { value: String(TASK_PRIORITY_WIRE.background), label: 'Background' },
          ]}
          className="w-full max-w-24 bg-bg-elevated text-text-primary border-border-subtle text-xs"
        />
      ),
    },
    {
      key: 'id',
      header: 'Task ID',
      width: 96,
      render: (r: TaskRow) => <span className="font-mono text-text-muted break-all">#{r.id.toString().slice(0, 8)}</span>,
    },
    {
      key: 'description',
      header: 'Description',
      render: (r: TaskRow) => {
        const isBlocked = r.lifecycle === 'blocked';
        const rowKey = r.handle ?? String(r.id);
        const isEditing = editingRowHandle === rowKey;
        const matchedApproval = isBlocked
          ? pendingApprovals.find((a) => {
              const idTok = String(r.id);
              const orchTok = r.orch_task_id != null ? String(r.orch_task_id) : null;
              if (a.task_id) {
                return a.task_id === idTok || (orchTok !== null && a.task_id === orchTok);
              }
              return a.summary.includes(idTok) || (orchTok !== null && a.summary.includes(orchTok));
            })
          : undefined;
        return (
          <div className={`flex min-w-0 flex-col gap-1 ${isBlocked ? 'opacity-80' : ''}`}>
            {isEditing ? (
              <div className="flex flex-wrap items-center gap-1.5">
                <input
                  type="text"
                  aria-label={`Edit description for task #${String(r.id)}`}
                  value={editTitleDraft}
                  onChange={(e) => setEditTitleDraft(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      saveInlineEdit(r);
                    } else if (e.key === 'Escape') {
                      setEditingRowHandle(null);
                    }
                  }}
                  className="min-w-40 flex-1 rounded border border-brass/50 bg-bg-base px-2 py-0.5 text-xs text-text-primary focus:outline-hidden"
                />
                {repoOptions.length > 0 && r.origin !== 'plan' && (
                  <VoxSelect
                    size="xs"
                    aria-label={`Edit repo for task #${String(r.id)}`}
                    value={editRepoDraft}
                    onValueChange={setEditRepoDraft}
                    options={[{ value: '', label: 'Unscoped' }, ...repoOptions]}
                    className="w-36 border-border-subtle bg-bg-base text-[11px] text-text-primary"
                  />
                )}
                <Button type="button" variant="ghost" size="xs" disabled={busy} onClick={() => saveInlineEdit(r)} className="text-brass">
                  Save
                </Button>
                <Button type="button" variant="ghost" size="xs" onClick={() => setEditingRowHandle(null)}>
                  Cancel
                </Button>
              </div>
            ) : (
            <div className="flex min-w-0 flex-wrap items-center gap-2">
              <span
                onClick={() => {
                  if (!isBlocked && r.write_files && r.write_files.length > 0) {
                    useLudusStore.getState().setFocusedFile(r.write_files[0]);
                  }
                }}
                onDoubleClick={() => {
                  setEditingRowHandle(rowKey);
                  setEditTitleDraft(r.description);
                  setEditRepoDraft(r.repository_id ?? '');
                }}
                className={`min-w-0 break-words text-[13px] text-text-secondary line-clamp-2 ${isBlocked ? '' : 'cursor-pointer hover:text-brass'}`}
                title={`${r.description} (double-click to edit)`}
              >
                {r.description}
              </span>
              {isBlocked && (
                <button
                  type="button"
                  data-testid={`tasks-blocked-badge-${r.id}`}
                  onClick={() => setSelectedTaskHandle(rowKey)}
                  className="text-[11px] text-(--color-status-warn) font-medium inline-flex items-center gap-1 rounded border border-(--color-status-warn)/40 bg-(--color-status-warn)/10 px-1.5 py-0.5 hover:bg-(--color-status-warn)/20"
                >
                  <Icon.trendUp className="size-3 shrink-0" aria-hidden="true" />
                  <span>waiting on Needs You</span>
                </button>
              )}
              {matchedApproval && (
                <span className="inline-flex items-center gap-1">
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    disabled={busy}
                    data-testid={`tasks-inline-approve-${r.id}`}
                    onClick={() => resolveRowApproval(matchedApproval.approval_id, 'approved')}
                    className="border border-(--color-status-pass)/40 bg-(--color-status-pass)/10 px-1.5 text-[11px] text-(--color-status-pass)"
                  >
                    Approve
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    disabled={busy}
                    data-testid={`tasks-inline-reject-${r.id}`}
                    onClick={() => resolveRowApproval(matchedApproval.approval_id, 'rejected')}
                    className="border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-1.5 text-[11px] text-(--color-status-fail)"
                  >
                    Reject
                  </Button>
                </span>
              )}
            </div>
            )}
            <div className="flex min-w-0 flex-wrap items-center gap-1.5">
              <span className="font-mono text-[11px] uppercase tracking-widest text-text-muted">
                {r.agent_id != null ? `agent ${r.agent_id} · ` : ''}
                {r.lifecycle}
              </span>
              {r.depends_on.length > 0 && (
                <span
                  title="Runs after the listed task(s) complete"
                  className="max-w-full break-all rounded-sm border border-border-subtle bg-overlay-subtle px-1 font-mono text-[11px] text-text-muted"
                >
                  → after #{r.depends_on.join(', #')}
                </span>
              )}
              {(overlaps.get(r.id)?.length ?? 0) > 0 && (
                <span
                  title="These tasks write the same files — the orchestrator serializes them via file locks and may split VCS changes"
                  className="inline-flex max-w-full break-all items-center gap-1 rounded-sm border border-(--color-status-warn)/30 bg-(--color-status-warn)/10 px-1 font-mono text-[11px] text-(--color-status-warn)"
                >
                  <Icon.alert className="size-2.5 shrink-0" aria-hidden="true" />
                  <span>overlaps #{overlaps.get(r.id)!.join(', #')}</span>
                </span>
              )}
              {r.remote_node && (
                <span
                  title="Executing remotely on a mesh node via A2A lease"
                  className="max-w-full break-all rounded-sm border border-(--color-status-info)/30 bg-(--color-status-info)/10 px-1 font-mono text-[11px] text-(--color-status-info)"
                >
                  mesh: {r.remote_node}
                </span>
              )}
              <span className="rounded-sm border border-border-subtle px-1 font-mono text-[11px] text-text-muted">{r.origin}</span>
              {r.repository_id && (
                <span className="rounded-sm border border-border-subtle px-1 font-mono text-[11px] text-text-muted">
                  repo:{r.repository_id}
                </span>
              )}
              {r.queue_reason && (
                <span className="rounded-sm border border-border-subtle px-1 font-mono text-[11px] text-text-muted">
                  {r.queue_reason}
                </span>
              )}
            </div>
          </div>
        );
      },
    },
    {
      key: 'actions',
      header: 'Actions',
      width: 170,
      render: (r: TaskRow) => (
        <div className="flex flex-wrap justify-end gap-0.5">
          <Button
            type="button"
            variant="ghost"
            size="xs"
            data-testid={`tasks-inspect-${r.id}`}
            onClick={() => {
              setSelectedTaskHandle(r.handle ?? String(r.id));
            }}
            title="Inspect task"
            className="font-mono text-[11px] text-text-muted hover:text-brass"
          >
            Inspect
          </Button>
          {r.origin === 'hopper' && r.lifecycle === 'queued' && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid={`tasks-dispatch-${r.id}`}
              onClick={() => dispatchTask(r)}
              disabled={busy}
              title="Dispatch to AgentFleet"
              className="font-mono text-[11px] text-brass hover:bg-brass/10"
            >
              Dispatch
            </Button>
          )}
          {!isTerminalLifecycle(r.lifecycle) && (
            <Button type="button" variant="ghost" size="xs" onClick={() => markDone(r)} disabled={busy} title="Mark done">
              <Icon.check className="size-3.5 text-text-muted hover:text-(--color-status-pass) transition-colors" />
            </Button>
          )}
          {(r.lifecycle === 'completed' || r.lifecycle === 'cancelled' || r.lifecycle === 'failed') && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid={`tasks-reopen-${r.id}`}
              onClick={() => reopen(r)}
              disabled={busy}
              title="Reopen task"
              aria-label={`Reopen task ${r.description}`}
              className="font-mono text-[11px] text-text-muted hover:text-brass"
            >
              Reopen
            </Button>
          )}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            onClick={() => remove(r)}
            disabled={busy}
            title="Cancel task"
          >
            <Icon.x className="size-3.5 text-text-muted hover:text-(--color-status-fail) transition-colors" />
          </Button>
        </div>
      ),
    },
  ];

  const activeCount = filteredRows.filter((r) => r.lifecycle === 'in_progress').length;
  const queuedCount = filteredRows.filter(
    (r) => r.lifecycle !== 'in_progress' && !isTerminalLifecycle(r.lifecycle),
  ).length;
  const visibleRows = useMemo(() => {
    if (lifecycleFilter === 'in_progress') {
      return filteredRows.filter((r) => r.lifecycle === 'in_progress');
    }
    if (lifecycleFilter === 'queued') {
      return filteredRows.filter(
        (r) => r.lifecycle !== 'in_progress' && !isTerminalLifecycle(r.lifecycle),
      );
    }
    return filteredRows;
  }, [filteredRows, lifecycleFilter]);

  return (
    <div className="@container/surface flex h-full min-h-0 min-w-0 flex-col gap-4 p-4">
      <RomanSurfaceHeader
        domainTag="AGENTS · TASK LEDGER"
        title="Tasks"
        subtitle="Everything queued or running across the agent fleet — hopper to-dos and orchestrator task graph runs, tagged by origin."
        waxSealBadge="FLEET QUEUE"
        icon={<Icon.check className="size-5 text-text-primary" aria-hidden="true" />}
        gauges={[
          {
            label: 'Active',
            valueText: `${activeCount}`,
            ratio: filteredRows.length > 0 ? Math.max(0, Math.min(1, activeCount / filteredRows.length)) : 0,
            tone: 'emerald',
            purpose: 'Tasks currently executing across the agent fleet',
            actionHint: lifecycleFilter === 'in_progress' ? 'Show all tasks' : 'Filter to active tasks',
            active: lifecycleFilter === 'in_progress',
            onClick: () => setLifecycleFilter((prev) => (prev === 'in_progress' ? 'all' : 'in_progress')),
          },
          {
            label: 'Queued',
            valueText: `${queuedCount}`,
            ratio: filteredRows.length > 0 ? Math.max(0, Math.min(1, queuedCount / filteredRows.length)) : 0,
            tone: 'gold',
            purpose: 'Pending and blocked tasks waiting for execution',
            actionHint: lifecycleFilter === 'queued' ? 'Show all tasks' : 'Filter to queued tasks',
            active: lifecycleFilter === 'queued',
            onClick: () => setLifecycleFilter((prev) => (prev === 'queued' ? 'all' : 'queued')),
          },
        ]}
        actions={
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={refresh}
            aria-label="Refresh tasks"
            title="Refresh"
            className="border border-border-subtle bg-bg-elevated text-text-secondary hover:text-text-primary"
          >
            <Icon.refresh className="size-4" />
          </Button>
        }
      />

      {error && (
        <div
          role="alert"
          className="flex items-center gap-1.5 rounded-lg border border-(--color-status-fail)/20 bg-(--color-status-fail)/5 px-3 py-2 text-[11px] text-(--color-status-fail)"
        >
          <span className="font-bold">Error:</span>
          <span>{error}</span>
        </div>
      )}

      {degradedNotice && (
        <div
          role="status"
          data-testid="tasks-degraded-notice"
          className="flex items-center gap-1.5 rounded-lg border border-(--color-status-warn)/30 bg-(--color-status-warn)/10 px-3 py-1.5 text-[11px] text-(--color-status-warn)"
        >
          <Icon.alert className="size-3.5 shrink-0" aria-hidden="true" />
          <span>{degradedNotice}</span>
        </div>
      )}

      <BentoGrid preset="hero" className="min-w-0 flex-1 items-start">
        <BentoCard as="section" span="hero-rail" className="gap-3">
          <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-secondary">
            Queue Controls & Composer
          </div>
          <TaskComposer
            onSubmit={addTask}
            busy={busy}
            repoOptions={repoOptions}
            selectedRepoId={selectedRepoId}
            onSelectedRepoIdChange={setSelectedRepoId}
            dispatchMode={dispatchMode}
            onToggleDispatchMode={() => setDispatchMode((m) => (m === 'backlog' ? 'run_now' : 'backlog'))}
          />
          <div className="flex flex-wrap items-center justify-between gap-2">
            {presentSessions.length > 1 ? (
              <div className="flex flex-wrap items-center gap-1.5">
                {[null, ...(showAllSessions ? presentSessions : presentSessions.slice(0, 4))].map(sid => {
                  const active = sessionFilter === sid;
                  const label = sid == null ? 'All sessions' : (sessionTitles[sid] ?? sid);
                  return (
                    <button
                      key={sid ?? '__all__'}
                      type="button"
                      onClick={() => setSessionFilter(sid)}
                      aria-pressed={active}
                      className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] uppercase tracking-widest transition-colors focus:outline-hidden focus-visible:ring-1 focus-visible:ring-brass/40 ${
                        active
                          ? 'border-brass/40 bg-brass/10 text-brass'
                          : 'border-border-subtle bg-overlay-subtle text-text-muted hover:border-border-subtle hover:text-text-secondary'
                      }`}
                    >
                      {label}
                    </button>
                  );
                })}
                {presentSessions.length > 4 && (
                  <button
                    type="button"
                    onClick={() => setShowAllSessions((v) => !v)}
                    className="rounded-full border border-brass/30 bg-brass/10 px-2.5 py-0.5 font-mono text-[11px] text-brass hover:bg-brass/20"
                  >
                    {showAllSessions ? 'Show fewer' : `+${presentSessions.length - 4} sessions`}
                  </button>
                )}
              </div>
            ) : <div />}
            <div className="flex flex-wrap items-center gap-3">
              <div role="group" aria-label="Filter by task origin" className="flex flex-wrap items-center gap-1">
                {(['all', 'hopper', 'orchestrator', 'plan'] as const).map((origin) => {
                  const active = originFilter === origin;
                  return (
                    <button
                      key={origin}
                      type="button"
                      data-testid={`tasks-origin-filter-${origin}`}
                      aria-pressed={active}
                      onClick={() => setOriginFilter(origin)}
                      className={`rounded-full border px-2 py-0.5 font-mono text-[11px] capitalize transition-colors ${
                        active
                          ? 'border-brass/40 bg-brass/10 text-brass'
                          : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
                      }`}
                    >
                      {origin}
                    </button>
                  );
                })}
              </div>
              {activeProjectId && (
                <button
                  type="button"
                  data-testid="tasks-project-scope-toggle"
                  aria-pressed={scopeToActiveProject}
                  onClick={() => setScopeToActiveProject((v) => !v)}
                  className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] transition-colors ${
                    scopeToActiveProject
                      ? 'border-brass/40 bg-brass/10 text-brass'
                      : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
                  }`}
                >
                  {scopeToActiveProject ? 'Active Project' : 'All Projects'}
                </button>
              )}
              {activeRepoId && (
                <button
                  type="button"
                  data-testid="tasks-repo-scope-toggle"
                  aria-pressed={scopeToActiveRepo}
                  onClick={() => setScopeToActiveRepo((v) => !v)}
                  className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] transition-colors ${
                    scopeToActiveRepo
                      ? 'border-brass/40 bg-brass/10 text-brass'
                      : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
                  }`}
                >
                  {scopeToActiveRepo ? `Active Repo (${activeRepoId})` : 'All Repos'}
                </button>
              )}
              <button
                type="button"
                data-testid="tasks-show-terminal-toggle"
                aria-pressed={showTerminal}
                onClick={() => setShowTerminal((v) => !v)}
                className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] transition-colors focus:outline-hidden focus-visible:ring-1 focus-visible:ring-brass/40 ${
                  showTerminal
                    ? 'border-brass/40 bg-brass/10 text-brass'
                    : 'border-border-subtle bg-overlay-subtle text-text-muted hover:text-text-secondary'
                }`}
              >
                Done / Cancelled ({terminalCount})
              </button>
              <label className="flex items-center gap-2 text-[11px] text-text-muted cursor-pointer select-none">
                <input
                  type="checkbox"
                  checked={showBlocked}
                  onChange={(e) => setShowBlocked(e.target.checked)}
                  className="rounded-sm border-border-subtle bg-bg-base text-brass focus:ring-brass/40 focus:ring-offset-bg-base size-3.5"
                />
                Show blocked tasks
              </label>
            </div>
          </div>
        </BentoCard>

        <BentoCard as="section" span="hero-main" className="min-w-0 gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-secondary">
              Task Queue Matrix
            </div>
            <span className="font-mono text-[11px] text-text-muted">{visibleRows.length} visible</span>
          </div>
          <BentoScrollRegion ariaLabel="Task queue matrix" className="max-h-[38rem]">
            <DataTable
              rows={visibleRows}
              columns={columns}
              getRowId={r => r.handle ?? String(r.id)}
              groupBy={r =>
                r.lifecycle === 'in_progress'
                  ? 'In progress'
                  : r.lifecycle === 'blocked'
                    ? 'Blocked'
                    : r.lifecycle === 'completed'
                      ? 'Completed'
                      : r.lifecycle === 'failed'
                        ? 'Failed'
                        : r.lifecycle === 'cancelled'
                          ? 'Cancelled'
                          : 'Queued'
              }
              loading={loading}
              tableLayout="fixed"
              emptyState={
                <EmptyState
                  variant="no-data"
                  title="No tasks in this workspace"
                  description="Create a new task to instruct the background agent."
                />
              }
            />
          </BentoScrollRegion>
        </BentoCard>
      </BentoGrid>
      {inspectedRow && (
        <TaskInspectorDrawer
          task={inspectedRow}
          busy={busy}
          repoOptions={repoOptions}
          onClose={() => setSelectedTaskHandle(null)}
          onRefresh={refresh}
          onError={(msg) => setError(msg)}
          onDispatch={dispatchTask}
          onCancel={remove}
          onMarkDone={markDone}
        />
      )}
    </div>
  );
}

