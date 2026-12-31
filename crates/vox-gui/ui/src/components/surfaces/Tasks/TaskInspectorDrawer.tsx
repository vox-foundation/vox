import React, { useCallback, useEffect, useRef, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import {
  parsePendingApprovals,
  type McpInvokeResult,
  type PendingApprovalRow,
} from '../../../lib/mcpToolResult';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import { TASK_PRIORITY_WIRE } from '../../../lib/taskPriority';
import {
  activityQuery,
  hopperDispatch,
  hopperMarkDone,
  hopperRename,
  hopperReopen,
  hopperReprioritize,
  hopperSetRepository,
  invokeCmd,
  setPlanNodeStatus,
  updatePlanNode,
  voxTransport,
  type ActivityRowDto,
} from '../../../transport';
import { TaskDiffDialog } from '../Chat/TaskDiffDialog';
import { Button } from '../../ui/Button';
import { Icon } from '../../ui/Icons';
import { VoxSelect, type VoxSelectOption } from '../../ui/Select';
import type { TaskRow } from './tasksHelpers';

const PRIORITY_OPTIONS: readonly VoxSelectOption[] = [
  { value: String(TASK_PRIORITY_WIRE.urgent), label: 'Urgent' },
  { value: String(TASK_PRIORITY_WIRE.normal), label: 'Normal' },
  { value: String(TASK_PRIORITY_WIRE.background), label: 'Background' },
];

const isTerminalLifecycle = (lifecycle: string): boolean =>
  lifecycle === 'completed' || lifecycle === 'cancelled' || lifecycle === 'failed';

function priorityToWire(priority: string): string {
  if (priority === 'urgent') return String(TASK_PRIORITY_WIRE.urgent);
  if (priority === 'background') return String(TASK_PRIORITY_WIRE.background);
  return String(TASK_PRIORITY_WIRE.normal);
}

function parseCsvList(raw: string): string[] {
  return raw
    .split(',')
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
}

function parseNumericCsvList(raw: string): number[] {
  return parseCsvList(raw)
    .map((s) => Number(s))
    .filter((n) => Number.isInteger(n) && n >= 0);
}

function extractMcpError(res: { is_error?: boolean; result?: unknown } | null | undefined, fallback: string): string {
  if (!res) return fallback;
  const r = res.result;
  if (typeof r === 'string' && r.trim()) return r;
  if (r && typeof r === 'object') {
    const rec = r as { error?: unknown; message?: unknown };
    if (typeof rec.error === 'string' && rec.error.trim()) return rec.error;
    if (typeof rec.message === 'string' && rec.message.trim()) return rec.message;
  }
  return fallback;
}

function matchesTaskApproval(approval: PendingApprovalRow, task: TaskRow): boolean {
  const tokens = [
    String(task.id),
    task.orch_task_id != null ? String(task.orch_task_id) : null,
    task.handle ?? null,
  ]
    .filter((t): t is string => Boolean(t && t.trim().length > 0))
    .map((t) => t.trim());

  const approvalTaskId =
    typeof approval.task_id === 'string' && approval.task_id.trim().length > 0
      ? approval.task_id.trim()
      : null;
  if (approvalTaskId !== null) {
    return tokens.some((tok) => tok === approvalTaskId);
  }

  const haystack = `${approval.summary} ${approval.command ?? ''}`;
  const mentionsThisTask = tokens.some((tok) => {
    const escaped = tok.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    return new RegExp(`(?:^|\\W)${escaped}(?:$|\\W)`).test(haystack);
  });
  if (mentionsThisTask) {
    return true;
  }

  // Only fall back to session_id when the approval has no explicit task_id
  // and does not reference another task identifier.
  const sessionId = task.session_id ?? task.chat_session_id ?? null;
  const mentionsOtherTask = /\btask(?:[\s_#-]+(?:id[\s:=#-]*)?)([a-z0-9:_-]+)\b/i.test(haystack);
  return Boolean(
    sessionId &&
      approval.session_id &&
      approval.session_id === sessionId &&
      !mentionsOtherTask,
  );
}

interface ExtendedApprovalRow extends PendingApprovalRow {
  args_json?: string | null;
  risk_class?: string | null;
  diff_preview?: string | null;
}

function sliceDiffForFiles(rawDiff: string, writeFiles: readonly string[]): string {
  if (!rawDiff || writeFiles.length === 0) return rawDiff;
  const sections = rawDiff.split(/(?=^diff --git )/m).filter((s) => s.trim().length > 0);
  if (sections.length <= 1) return rawDiff;
  const normalized = writeFiles
    .map((f) => f.replace(/\\/g, '/').replace(/^\.\//, '').trim())
    .filter((f) => f.length > 0);
  const matched = sections.filter((section) => {
    const header = section.split('\n')[0] ?? '';
    return normalized.some(
      (target) =>
        header.includes(` a/${target} b/`) ||
        header.endsWith(` b/${target}`) ||
        header.includes(` "a/${target}" "b/`) ||
        header.endsWith(` "b/${target}"`),
    );
  });
  return matched.length > 0 ? matched.join('') : rawDiff;
}

function formatArgsPreview(raw: string): string {
  try {
    return JSON.stringify(JSON.parse(raw), null, 2);
  } catch {
    return raw;
  }
}

export interface TaskInspectorDrawerProps {
  task: TaskRow;
  busy: boolean;
  repoOptions?: readonly VoxSelectOption[];
  onClose: () => void;
  onRefresh: () => Promise<void> | void;
  onError?: (msg: string) => void;
  onDispatch?: (task: TaskRow) => Promise<void> | void;
  onCancel?: (task: TaskRow) => Promise<void> | void;
  onMarkDone?: (task: TaskRow) => Promise<void> | void;
}

export function TaskInspectorDrawer({
  task,
  busy,
  repoOptions = [],
  onClose,
  onRefresh,
  onError,
  onDispatch,
  onCancel,
  onMarkDone,
}: TaskInspectorDrawerProps) {
  const taskKey = task.handle ?? String(task.id);
  const [descDraft, setDescDraft] = useState(task.description);
  const [priorityDraft, setPriorityDraft] = useState(priorityToWire(task.priority));
  const [repoDraft, setRepoDraft] = useState(task.repository_id ?? '');
  const [writeFilesDraft, setWriteFilesDraft] = useState(task.write_files.join(', '));
  const [readFilesDraft, setReadFilesDraft] = useState((task.read_files ?? []).join(', '));
  const [dependsOnDraft, setDependsOnDraft] = useState(task.depends_on.join(', '));
  const [localBusy, setLocalBusy] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  const [timeline, setTimeline] = useState<ActivityRowDto[]>([]);
  const [timelineLoading, setTimelineLoading] = useState(false);
  const [timelineError, setTimelineError] = useState<string | null>(null);

  const isApprovalBlocked =
    task.lifecycle === 'blocked' || task.queue_reason === 'waiting_on_approval';
  const [approvals, setApprovals] = useState<ExtendedApprovalRow[]>([]);
  const [approvalsLoading, setApprovalsLoading] = useState(false);
  const [approvalsError, setApprovalsError] = useState<string | null>(null);

  const [diffOpen, setDiffOpen] = useState(false);
  const [diffLoading, setDiffLoading] = useState(false);
  const [diffText, setDiffText] = useState('');

  useEffect(() => {
    setDescDraft(task.description);
    setPriorityDraft(priorityToWire(task.priority));
    setRepoDraft(task.repository_id ?? '');
    setWriteFilesDraft(task.write_files.join(', '));
    setReadFilesDraft((task.read_files ?? []).join(', '));
    setDependsOnDraft(task.depends_on.join(', '));
    setLocalError(null);
  }, [
    taskKey,
    task.description,
    task.priority,
    task.repository_id,
    task.write_files,
    task.read_files,
    task.depends_on,
  ]);

  const reportError = useCallback(
    (err: unknown) => {
      const msg = sanitizeErrorForToast(err);
      setLocalError(msg);
      onError?.(msg);
    },
    [onError],
  );

  // Live execution timeline scoped to the task's agent/session.
  useEffect(() => {
    let active = true;
    const agentId = task.agent_id != null ? String(task.agent_id) : null;
    const sessionId = task.session_id ?? task.chat_session_id ?? null;
    setTimelineLoading(true);
    setTimelineError(null);
    void activityQuery({
      agent_id: agentId,
      kind: null,
      session_id: sessionId,
      limit: 20,
      before_id: null,
    })
      .then((rows) => {
        if (!active) return;
        setTimeline(Array.isArray(rows) ? rows : []);
      })
      .catch((err: unknown) => {
        if (!active) return;
        console.warn('TaskInspectorDrawer: activityQuery failed', err);
        setTimelineError(sanitizeErrorForToast(err));
        setTimeline([]);
      })
      .finally(() => {
        if (active) setTimelineLoading(false);
      });
    return () => {
      active = false;
    };
  }, [taskKey, task.agent_id, task.session_id, task.chat_session_id]);

  const loadApprovals = useCallback(async () => {
    if (!isApprovalBlocked) {
      setApprovals([]);
      setApprovalsError(null);
      return;
    }
    if (typeof voxTransport.invokeMcpTool !== 'function') {
      setApprovals([]);
      setApprovalsError('Approval lookup unavailable in this runtime.');
      return;
    }
    setApprovalsLoading(true);
    setApprovalsError(null);
    try {
      const res = await voxTransport.invokeMcpTool('vox_pending_approvals', {});
      const parsed = parsePendingApprovals({
        tool: 'vox_pending_approvals',
        is_error: Boolean(res?.is_error),
        result: res?.result,
      } satisfies McpInvokeResult);
      const rawData =
        res?.result && typeof res.result === 'object' && 'data' in res.result
          ? (res.result as { data?: { approvals?: unknown[] } }).data
          : (res?.result as { approvals?: unknown[] } | null);
      const rawList = Array.isArray(rawData?.approvals) ? rawData.approvals : [];
      const extrasById = new Map<string, { args_json?: string; risk_class?: string; diff_preview?: string }>();
      for (const item of rawList) {
        if (!item || typeof item !== 'object') continue;
        const rec = item as Record<string, unknown>;
        const id = typeof rec.approval_id === 'string' ? rec.approval_id : '';
        if (!id) continue;
        extrasById.set(id, {
          ...(typeof rec.args_json === 'string' && rec.args_json.trim() ? { args_json: rec.args_json } : {}),
          ...(typeof rec.risk_class === 'string' && rec.risk_class.trim() ? { risk_class: rec.risk_class } : {}),
          ...(typeof rec.diff_preview === 'string' && rec.diff_preview.trim() ? { diff_preview: rec.diff_preview } : {}),
        });
      }
      setApprovals(
        parsed
          .filter((row) => matchesTaskApproval(row, task))
          .map((row) => ({ ...row, ...(extrasById.get(row.approval_id) ?? {}) })),
      );
    } catch (err) {
      console.warn('TaskInspectorDrawer: vox_pending_approvals failed', err);
      setApprovalsError(sanitizeErrorForToast(err));
      setApprovals([]);
    } finally {
      setApprovalsLoading(false);
    }
  }, [isApprovalBlocked, task]);

  useEffect(() => {
    void loadApprovals();
  }, [loadApprovals]);

  const runAction = async (fn: () => Promise<void>) => {
    setLocalBusy(true);
    setLocalError(null);
    try {
      await fn();
      await onRefresh();
    } catch (err) {
      reportError(err);
    } finally {
      setLocalBusy(false);
    }
  };

  const handleSaveSpec = () =>
    runAction(async () => {
      const trimmedDesc = descDraft.trim();
      if (!trimmedDesc) {
        throw new Error('Task description cannot be empty.');
      }
      const nextPriorityNum = Number(priorityDraft);

      if (task.origin === 'orchestrator') {
        const payload: Record<string, unknown> = {
          task_id: Number(task.id),
          description: trimmedDesc,
          priority: nextPriorityNum,
          write_files: parseCsvList(writeFilesDraft),
          read_files: parseCsvList(readFilesDraft),
          depends_on: parseNumericCsvList(dependsOnDraft),
        };
        if (repoOptions.length > 0) {
          if (repoDraft.trim()) {
            payload.repository_id = repoDraft.trim();
          } else {
            payload.clear_repository_id = true;
          }
        }
        const res = await voxTransport.invokeMcpTool('vox_task_edit_spec', payload);
        if (!res || res.is_error) {
          throw new Error(extractMcpError(res, `Failed to update task #${task.id}`));
        }
        return;
      }

      if (task.origin === 'plan') {
        const planSessionId = task.plan_session_id ?? task.session_id;
        const planNodeId = task.plan_node_id ?? String(task.id);
        const planVersion = task.plan_version ?? 1;
        if (!planSessionId) {
          throw new Error('Plan session id is missing for this plan node.');
        }
        await updatePlanNode(planSessionId, planVersion, planNodeId, trimmedDesc);
        return;
      }

      // Hopper origin
      if (trimmedDesc !== task.description) {
        await hopperRename(String(task.id), trimmedDesc);
      }
      if (repoOptions.length > 0 && (repoDraft || null) !== (task.repository_id ?? null)) {
        await hopperSetRepository(String(task.id), repoDraft.trim() || null);
      }
      if (priorityDraft !== priorityToWire(task.priority)) {
        await hopperReprioritize(String(task.id), nextPriorityNum);
      }
    });

  const handleDispatch = () =>
    runAction(async () => {
      if (onDispatch) {
        await onDispatch(task);
      } else {
        await hopperDispatch(String(task.id));
      }
    });

  const handleComplete = () =>
    runAction(async () => {
      if (task.origin === 'orchestrator') {
        const res = await voxTransport.invokeMcpTool('vox_task_complete', {
          task_id: Number(task.id),
        });
        if (!res || res.is_error) {
          throw new Error(extractMcpError(res, `Failed to complete task #${task.id}`));
        }
        return;
      }
      if (task.origin === 'plan') {
        const planSessionId = task.plan_session_id ?? task.session_id;
        const planNodeId = task.plan_node_id ?? String(task.id);
        const planVersion = task.plan_version ?? 1;
        if (!planSessionId) {
          throw new Error('Plan session id is missing for this plan node.');
        }
        await setPlanNodeStatus(planSessionId, planVersion, planNodeId, 'completed');
        return;
      }
      if (onMarkDone) {
        await onMarkDone(task);
      } else {
        await hopperMarkDone(String(task.id));
      }
    });

  const handleRetry = () =>
    runAction(async () => {
      if (task.origin === 'orchestrator') {
        const payload: Record<string, unknown> = { task_id: Number(task.id) };
        if (task.project_id) payload.project_id = task.project_id;
        if (task.repository_id) payload.repository_id = task.repository_id;
        const sessionId = task.session_id ?? task.chat_session_id;
        if (sessionId) payload.session_id = sessionId;
        const res = await voxTransport.invokeMcpTool('vox_task_retry', payload);
        if (!res || res.is_error) {
          throw new Error(extractMcpError(res, `Failed to retry task #${task.id}`));
        }
        return;
      }
      if (task.origin === 'hopper') {
        await hopperReopen(String(task.id));
        return;
      }
      const planSessionId = task.plan_session_id ?? task.session_id;
      const planNodeId = task.plan_node_id ?? String(task.id);
      const planVersion = task.plan_version ?? 1;
      if (!planSessionId) {
        throw new Error('Plan session id is missing for this plan node.');
      }
      await setPlanNodeStatus(planSessionId, planVersion, planNodeId, 'pending');
    });

  const handleCancel = () =>
    runAction(async () => {
      if (onCancel) {
        await onCancel(task);
      } else if (task.origin === 'orchestrator') {
        await invokeCmd('cancel_orchestrator_task', { taskId: Number(task.id) });
      } else if (task.origin === 'hopper') {
        await invokeCmd('hopper_cancel', { itemId: String(task.id) });
      } else {
        const planSessionId = task.plan_session_id ?? task.session_id;
        const planNodeId = task.plan_node_id ?? String(task.id);
        const planVersion = task.plan_version ?? 1;
        if (!planSessionId) {
          throw new Error('Plan session id is missing for this plan node.');
        }
        await setPlanNodeStatus(planSessionId, planVersion, planNodeId, 'cancelled');
      }
    });

  const handleOpenAgent = () => {
    if (task.agent_id == null) return;
    navigateToOrchestrationEntity({
      kind: 'agent',
      entityId: String(task.agent_id),
      projectId: task.project_id ?? null,
      repositoryId: task.repository_id ?? null,
      sessionId: task.session_id ?? task.chat_session_id ?? null,
      label: `Agent ${task.agent_id}`,
    });
  };

  const diffReqGenRef = useRef(0);
  const handleViewDiff = async () => {
    const reqGen = ++diffReqGenRef.current;
    setDiffOpen(true);
    setDiffLoading(true);
    setDiffText('');
    setLocalError(null);
    try {
      const taskDiffId =
        task.orch_task_id != null
          ? String(task.orch_task_id)
          : task.origin === 'orchestrator'
            ? String(task.id)
            : null;
      const text = await invokeCmd<string>('get_task_diff', {
        path: null,
        projectId: task.project_id ?? null,
        repositoryId: task.repository_id ?? null,
        ...(taskDiffId ? { taskId: taskDiffId } : {}),
      });
      if (reqGen !== diffReqGenRef.current) return;
      const raw = typeof text === 'string' ? text : '';
      setDiffText(sliceDiffForFiles(raw, task.write_files));
    } catch (err) {
      if (reqGen !== diffReqGenRef.current) return;
      reportError(err);
      setDiffText('');
    } finally {
      if (reqGen === diffReqGenRef.current) {
        setDiffLoading(false);
      }
    }
  };

  const handleResolveApproval = (approvalId: string, outcome: 'approved' | 'rejected') =>
    runAction(async () => {
      const res = await voxTransport.invokeMcpTool('vox_resolve_approval', {
        approval_id: approvalId,
        outcome,
      });
      if (!res || res.is_error) {
        throw new Error(extractMcpError(res, `Failed to resolve approval ${approvalId}`));
      }
      await loadApprovals();
    });

  const disabled = busy || localBusy;
  const repoSelectOptions: VoxSelectOption[] = [
    { value: '', label: 'Unscoped' },
    ...repoOptions,
  ];

  return (
    <>
      <aside
        data-testid="task-inspector-drawer"
        aria-label="Task inspector"
        className="flex flex-col gap-3 rounded-lg border border-border-subtle bg-bg-elevated p-3 text-xs"
      >
        <div className="flex items-center justify-between gap-2">
          <span className="font-display text-[11px] uppercase tracking-[0.16em] text-brass">
            Task Inspector · {taskKey}
          </span>
          <Button type="button" variant="ghost" size="xs" onClick={onClose}>
            Close
          </Button>
        </div>

        {localError && (
          <div
            role="alert"
            data-testid="task-inspector-error"
            className="rounded border border-(--color-status-fail)/30 bg-(--color-status-fail)/10 px-2.5 py-1.5 font-mono text-[11px] text-(--color-status-fail)"
          >
            {localError}
          </div>
        )}

        {/* Inline spec editor */}
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
          <label className="flex flex-col gap-1 sm:col-span-2 lg:col-span-3">
            <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
              Description
            </span>
            <input
              type="text"
              aria-label="Task description"
              value={descDraft}
              onChange={(e) => setDescDraft(e.target.value)}
              className="min-w-48 rounded border border-border-subtle bg-bg-base px-2 py-1 font-mono text-[11px] text-text-primary focus:border-brass focus:outline-hidden"
            />
          </label>

          {task.origin !== 'plan' && (
            <label className="flex flex-col gap-1">
              <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                Priority
              </span>
              <VoxSelect
                size="xs"
                aria-label="Inspector priority"
                value={priorityDraft}
                onValueChange={setPriorityDraft}
                options={PRIORITY_OPTIONS}
                disabled={disabled}
                className="w-full border-border-subtle bg-bg-base text-[11px] text-text-primary"
              />
            </label>
          )}

          {repoOptions.length > 0 && task.origin !== 'plan' && (
            <label className="flex flex-col gap-1">
              <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                Target repository
              </span>
              <VoxSelect
                size="xs"
                aria-label="Target repository"
                value={repoDraft}
                onValueChange={setRepoDraft}
                options={repoSelectOptions}
                disabled={disabled}
                className="w-full border-border-subtle bg-bg-base text-[11px] text-text-primary"
              />
            </label>
          )}

          {task.origin === 'orchestrator' && (
            <>
              <label className="flex flex-col gap-1">
                <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                  Write files
                </span>
                <input
                  type="text"
                  aria-label="Write files"
                  value={writeFilesDraft}
                  onChange={(e) => setWriteFilesDraft(e.target.value)}
                  placeholder="src/a.rs, src/b.rs"
                  className="rounded border border-border-subtle bg-bg-base px-2 py-1 font-mono text-[11px] text-text-primary focus:border-brass focus:outline-hidden"
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                  Read files
                </span>
                <input
                  type="text"
                  aria-label="Read files"
                  value={readFilesDraft}
                  onChange={(e) => setReadFilesDraft(e.target.value)}
                  placeholder="docs/spec.md"
                  className="rounded border border-border-subtle bg-bg-base px-2 py-1 font-mono text-[11px] text-text-primary focus:border-brass focus:outline-hidden"
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                  Depends on
                </span>
                <input
                  type="text"
                  aria-label="Depends on"
                  value={dependsOnDraft}
                  onChange={(e) => setDependsOnDraft(e.target.value)}
                  placeholder="10, 12"
                  className="rounded border border-border-subtle bg-bg-base px-2 py-1 font-mono text-[11px] text-text-primary focus:border-brass focus:outline-hidden"
                />
              </label>
            </>
          )}
        </div>

        {/* Lifecycle & navigation controls */}
        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="xs"
            data-testid="task-inspector-save-spec"
            disabled={disabled}
            onClick={() => void handleSaveSpec()}
            className="border border-brass/40 bg-brass/10 font-mono text-[11px] text-brass hover:bg-brass/20"
          >
            Save Spec
          </Button>
          {task.origin === 'hopper' && task.lifecycle === 'queued' && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid="task-inspector-dispatch"
              disabled={disabled}
              onClick={() => void handleDispatch()}
              className="border border-brass/30 bg-bg-base font-mono text-[11px] text-brass hover:bg-brass/10"
            >
              Dispatch Now
            </Button>
          )}
          {!isTerminalLifecycle(task.lifecycle) && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid="task-inspector-complete"
              disabled={disabled}
              onClick={() => void handleComplete()}
              className="border border-border-subtle bg-bg-base font-mono text-[11px] text-text-secondary hover:text-(--color-status-pass)"
            >
              Complete
            </Button>
          )}
          {(task.origin === 'orchestrator' || isTerminalLifecycle(task.lifecycle)) && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid="task-inspector-retry"
              disabled={disabled}
              onClick={() => void handleRetry()}
              className="border border-border-subtle bg-bg-base font-mono text-[11px] text-text-secondary hover:text-brass"
            >
              Retry
            </Button>
          )}
          {!isTerminalLifecycle(task.lifecycle) && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid="task-inspector-cancel"
              disabled={disabled}
              onClick={() => void handleCancel()}
              className="border border-border-subtle bg-bg-base font-mono text-[11px] text-text-secondary hover:text-(--color-status-fail)"
            >
              Cancel
            </Button>
          )}
          {task.agent_id != null && (
            <Button
              type="button"
              variant="ghost"
              size="xs"
              data-testid="task-inspector-open-agent"
              onClick={handleOpenAgent}
              className="border border-border-subtle bg-bg-base font-mono text-[11px] text-text-secondary hover:text-brass"
            >
              Open Agent
            </Button>
          )}
          <Button
            type="button"
            variant="ghost"
            size="xs"
            data-testid="task-inspector-view-diff"
            onClick={() => void handleViewDiff()}
            className="inline-flex items-center gap-1 border border-border-subtle bg-bg-base font-mono text-[11px] text-text-secondary hover:text-brass"
          >
            <Icon.file className="size-3" aria-hidden="true" />
            <span>View Task Diff</span>
          </Button>
        </div>

        {/* Inline Blocking HITL Approval Card (TASK-OBS-05) */}
        {isApprovalBlocked && (
          <section
            aria-label="Blocking approval"
            data-testid="task-inspector-approval-section"
            className="rounded-lg border border-(--color-status-warn)/40 bg-(--color-status-warn)/10 p-2.5 flex flex-col gap-2"
          >
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5 font-display text-[11px] uppercase tracking-wider text-(--color-status-warn)">
                <Icon.alert className="size-3.5 shrink-0" aria-hidden="true" />
                <span>Blocking Approval Required</span>
              </span>
              <Button
                type="button"
                variant="ghost"
                size="xs"
                onClick={() => void loadApprovals()}
                disabled={approvalsLoading || disabled}
                className="font-mono text-[11px]"
              >
                Reload
              </Button>
            </div>
            {approvalsLoading && (
              <p className="font-mono text-[11px] text-text-muted">Loading pending approvals...</p>
            )}
            {approvalsError && (
              <p role="alert" className="font-mono text-[11px] text-(--color-status-fail)">
                {approvalsError}
              </p>
            )}
            {!approvalsLoading && !approvalsError && approvals.length === 0 && (
              <p className="font-mono text-[11px] text-text-muted">
                No matching pending approval found for this task.
              </p>
            )}
            {approvals.map((approval) => (
              <div
                key={approval.approval_id}
                data-testid="task-inspector-approval-card"
                className="rounded border border-border-subtle bg-bg-base p-2 flex flex-col gap-1.5 font-mono text-[11px]"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-bold text-text-primary">{approval.tool}</span>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {approval.risk_class && (
                      <span
                        data-testid="task-approval-risk-class"
                        className="rounded border border-(--color-status-warn)/40 bg-(--color-status-warn)/10 px-1.5 py-0.5 text-[11px] uppercase text-(--color-status-warn)"
                      >
                        {approval.risk_class}
                      </span>
                    )}
                    <span className="text-text-muted">{approval.approval_id}</span>
                  </div>
                </div>
                <p className="text-text-secondary break-words">{approval.summary}</p>
                {approval.command && (
                  <pre className="overflow-x-auto rounded bg-bg-elevated px-2 py-1 text-[11px] text-text-primary">
                    {approval.command}
                  </pre>
                )}
                {approval.args_json && (
                  <div>
                    <div className="text-[11px] uppercase text-text-muted">Args</div>
                    <pre
                      data-testid="task-approval-args-json"
                      className="max-h-32 overflow-auto rounded bg-bg-elevated px-2 py-1 text-[11px] text-text-primary"
                    >
                      {formatArgsPreview(approval.args_json)}
                    </pre>
                  </div>
                )}
                {approval.diff_preview && (
                  <div>
                    <div className="text-[11px] uppercase text-text-muted">Diff Preview</div>
                    <pre
                      data-testid="task-approval-diff-preview"
                      className="max-h-36 overflow-auto rounded bg-bg-elevated px-2 py-1 text-[11px] text-text-primary"
                    >
                      {approval.diff_preview}
                    </pre>
                  </div>
                )}
                <div className="flex items-center gap-2 pt-1">
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    data-testid={`task-approval-approve-${approval.approval_id}`}
                    disabled={disabled}
                    onClick={() => void handleResolveApproval(approval.approval_id, 'approved')}
                    className="border border-(--color-status-pass)/40 bg-(--color-status-pass)/10 font-mono text-[11px] text-(--color-status-pass)"
                  >
                    Approve
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    data-testid={`task-approval-reject-${approval.approval_id}`}
                    disabled={disabled}
                    onClick={() => void handleResolveApproval(approval.approval_id, 'rejected')}
                    className="border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 font-mono text-[11px] text-(--color-status-fail)"
                  >
                    Reject
                  </Button>
                </div>
              </div>
            ))}
          </section>
        )}

        {/* Metadata strip */}
        <div className="flex flex-wrap gap-3 font-mono text-[11px] text-text-muted">
          <span>origin: {task.origin}</span>
          <span>lifecycle: {task.lifecycle}</span>
          {task.project_id && <span>project: {task.project_id}</span>}
          {task.repository_id && <span>repo: {task.repository_id}</span>}
          {task.orch_task_id != null && <span>orch_task_id: {task.orch_task_id}</span>}
          {task.queue_reason && <span>queue_reason: {task.queue_reason}</span>}
          {task.remote_node && <span>mesh: {task.remote_node}</span>}
          {task.depends_on.length > 0 && <span>depends_on: {task.depends_on.join(', ')}</span>}
          {task.write_files.length > 0 && <span>write_files: {task.write_files.join(', ')}</span>}
          {task.read_files && task.read_files.length > 0 && (
            <span>read_files: {task.read_files.join(', ')}</span>
          )}
        </div>

        {/* Live execution timeline */}
        <section aria-label="Task execution timeline" className="border-t border-border-subtle pt-2">
          <div className="font-mono text-[11px] uppercase tracking-wider text-text-muted mb-1.5">
            Live Execution Timeline
          </div>
          {timelineLoading && (
            <p className="font-mono text-[11px] text-text-muted">Loading activity...</p>
          )}
          {timelineError && (
            <p className="font-mono text-[11px] text-(--color-status-fail)">{timelineError}</p>
          )}
          {!timelineLoading && !timelineError && timeline.length === 0 && (
            <p className="font-mono text-[11px] text-text-muted">No recorded events for this task scope.</p>
          )}
          {timeline.length > 0 && (
            <ul data-testid="task-inspector-timeline" className="max-h-36 overflow-auto space-y-1 font-mono text-[11px]">
              {timeline.map((row) => (
                <li
                  key={row.id}
                  className="flex flex-wrap items-baseline justify-between gap-2 rounded border border-border-subtle bg-bg-base px-2 py-1"
                >
                  <span className="text-text-secondary break-words">
                    <span className="text-brass">{row.kind}</span> {row.summary}
                  </span>
                  <span className="shrink-0 text-text-muted">
                    {new Date(row.ts_ms).toLocaleTimeString()}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </aside>

      <TaskDiffDialog
        open={diffOpen}
        loading={diffLoading}
        text={diffText}
        onClose={() => setDiffOpen(false)}
      />
    </>
  );
}
