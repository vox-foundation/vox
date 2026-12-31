import React, { useCallback, useEffect, useRef, useState } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import {
  consumeOrchestrationDeepLink,
  navigateToOrchestrationEntity,
  ORCHESTRATION_DEEP_LINK_EVENT,
  type OrchestrationDeepLinkTarget,
} from '../../../lib/orchestrationDeepLink';
import { unwrapMcpEnvelope } from '../../../lib/mcpToolResult';
import { invokeCmd, voxTransport } from '../../../transport';
import { Glass } from '../../ui/Glass';
import { EmptyState } from '../../ui/EmptyState';
import { StatusPill } from '../../ui/StatusPill';
import { DataTable } from '../../ui/DataTable';
import { Icon } from '../../ui/Icons';
import { BentoCard, BentoGrid, BentoScrollRegion } from '../../ui/BentoGrid';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { RUNS_POLL_MS, RUNS_LIST_LIMIT, SCOREBOARD_WINDOW_DAYS } from '../../../config/constants';
import { recordGamifyGuiEvent } from '../../../lib/gamifyGuiEvents';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import type { Toast } from '../../../types/tauri';

interface ScoreboardRow {
  model_id: string;
  task_category: string;
  strength_tag: string;
  n_calls: number;
  success_rate: number;
  p50_latency_ms?: number | null;
  cost_per_success_usd?: number | null;
  quality_score: number;
}

interface RunStepRow {
  step_id?: string;
  index?: number;
  name?: string;
  label?: string;
  status: string;
  started_at_ms?: number | null;
  completed_at_ms?: number | null;
  duration_ms?: number | null;
  error?: string | null;
}

interface RunRow {
  run_id: string;
  workflow_name: string;
  status: string;
  planned_steps: number;
  completed_steps: number;
  updated_at_ms: number;
  last_error?: string | null;
  command?: string | null;
  model?: string | null;
  cost_usd?: number | null;
  project_id?: string | null;
  repository_id?: string | null;
  task_id?: string | null;
  session_id?: string | null;
  steps?: RunStepRow[] | null;
}

interface RunsViewProps {
  pushToast: (t: Toast) => void;
  gamifyEnabled?: boolean;
}

function isRunCompleted(status: string): boolean {
  return /complete|done|success/i.test(status);
}

function isRunFailed(status: string): boolean {
  return /fail|error/i.test(status);
}

function isRunCancelled(status: string): boolean {
  return /cancel/i.test(status);
}

function isRunRunning(status: string): boolean {
  return !isRunCompleted(status) && !isRunFailed(status) && !isRunCancelled(status);
}

function extractMcpError(result: unknown, fallback: string): string {
  if (result && typeof result === 'object' && 'error' in result) {
    const err = (result as { error?: unknown }).error;
    if (typeof err === 'string' && err.trim().length > 0) return err.trim();
  }
  return fallback;
}

function runStatusTone(status: string): 'pass' | 'fail' | 'Executing' {
  if (isRunCompleted(status)) return 'pass';
  if (isRunFailed(status) || isRunCancelled(status)) return 'fail';
  return 'Executing';
}

export function RunsView({ pushToast, gamifyEnabled = false }: RunsViewProps) {
  const embedded = useIsEmbeddedSurface();
  const { activeProject, activeProjectId, activeRepoBinding } = useProjectTabs();
  const [scoreboard, setScoreboard] = useState<ScoreboardRow[]>([]);
  const [runs, setRuns] = useState<RunRow[]>([]);
  const [decision, setDecision] = useState<any>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [fetchedRun, setFetchedRun] = useState<RunRow | null>(null);
  const [runDetailLoading, setRunDetailLoading] = useState(false);
  const [runDetailError, setRunDetailError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [actionBusy, setActionBusy] = useState<'cancel' | 'retry' | null>(null);
  const [highSuccessOnly, setHighSuccessOnly] = useState(false);
  const [runStatusFilter, setRunStatusFilter] = useState<'all' | 'completed' | 'failed'>('all');
  const [scopeToActiveProject, setScopeToActiveProject] = useState(false);
  const refreshGenRef = useRef(0);
  const rewardedRunIds = useRef<Set<string>>(new Set());

  useEffect(() => {
    const applyDeepLink = (target: OrchestrationDeepLinkTarget | null) => {
      if (!target || target.kind !== 'run') return;
      setRunStatusFilter('all');
      setSelectedRunId(target.entityId);
    };
    applyDeepLink(consumeOrchestrationDeepLink('run'));
    const onDeepLink = (ev: Event) => {
      const detail = (ev as CustomEvent<OrchestrationDeepLinkTarget>).detail;
      if (detail?.kind === 'run') {
        applyDeepLink(consumeOrchestrationDeepLink('run') ?? detail);
      }
    };
    window.addEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
    return () => window.removeEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
  }, []);

  const scopeLabel =
    activeProject || activeProjectId || activeRepoBinding
      ? [activeProject?.display_name ?? activeProjectId, activeRepoBinding?.repository_id]
          .filter(Boolean)
          .join(' · ')
      : null;

  const refresh = useCallback(async () => {
    const gen = ++refreshGenRef.current;
    try {
      const sb = await invokeCmd<ScoreboardRow[]>('get_model_scoreboard', { windowDays: SCOREBOARD_WINDOW_DAYS });
      if (gen !== refreshGenRef.current) return;
      setScoreboard(sb);
      const recent = await invokeCmd<RunRow[]>(
        'list_gui_runs',
        scopeToActiveProject && (activeProjectId || activeRepoBinding?.repository_id)
          ? {
              limit: RUNS_LIST_LIMIT,
              ...(activeProjectId ? { projectId: activeProjectId } : {}),
              ...(activeRepoBinding?.repository_id
                ? { repositoryId: activeRepoBinding.repository_id }
                : {}),
            }
          : { limit: RUNS_LIST_LIMIT },
      );
      if (gen !== refreshGenRef.current) return;
      setRuns(recent);
      for (const run of recent) {
        if (isRunCompleted(run.status) && !rewardedRunIds.current.has(run.run_id)) {
          rewardedRunIds.current.add(run.run_id);
          void recordGamifyGuiEvent(
            'workflow_completed',
            { run_id: run.run_id, workflow_name: run.workflow_name },
            { enabled: gamifyEnabled }
          );
        }
      }
      const summary = await invokeCmd<any>('get_routing_summary_live');
      if (gen !== refreshGenRef.current) return;
      setDecision(summary?.decision_preview ?? null);
    } catch (err) {
      if (gen !== refreshGenRef.current) return;
      pushToast({ tone: 'error', title: 'Runs load failed', body: sanitizeErrorForToast(err), cause: 'backend-error' });
    } finally {
      if (gen === refreshGenRef.current) {
        setLoading(false);
      }
    }
  }, [pushToast, gamifyEnabled, scopeToActiveProject, activeProjectId, activeRepoBinding?.repository_id]);

  const scopeKey = `${scopeToActiveProject ? '1' : '0'}:${activeProjectId ?? ''}:${activeRepoBinding?.repository_id ?? ''}`;
  const prevScopeKeyRef = useRef(scopeKey);
  useEffect(() => {
    if (prevScopeKeyRef.current === scopeKey) return;
    prevScopeKeyRef.current = scopeKey;
    setSelectedRunId(null);
    setFetchedRun(null);
    setRunDetailError(null);
  }, [scopeKey]);

  useEffect(() => {
    refresh();
    // Embedded mini-render: one initial fetch only, no repeating poll.
    if (embedded) return;
    const id = setInterval(refresh, RUNS_POLL_MS);
    return () => clearInterval(id);
  }, [refresh, embedded]);

  useEffect(() => {
    if (!selectedRunId) {
      setFetchedRun(null);
      setRunDetailError(null);
      setRunDetailLoading(false);
      return;
    }
    let cancelled = false;
    setFetchedRun(null);
    setRunDetailError(null);
    setRunDetailLoading(true);
    invokeCmd<RunRow | null>('get_gui_run', { runId: selectedRunId })
      .then((row) => {
        if (cancelled) return;
        setFetchedRun(row);
        setRunDetailError(null);
      })
      .catch((err) => {
        if (cancelled) return;
        setFetchedRun(null);
        setRunDetailError(sanitizeErrorForToast(err));
      })
      .finally(() => {
        if (!cancelled) setRunDetailLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedRunId]);

  const handleRunAction = useCallback(
    async (action: 'cancel' | 'retry', run: RunRow) => {
      setActionBusy(action);
      const tool = action === 'cancel' ? 'vox_gui_run_cancel' : 'vox_gui_run_retry';
      try {
        const res = await voxTransport.invokeMcpTool(tool, {
          run_id: run.run_id,
          project_id: run.project_id ?? activeProjectId,
          repository_id: run.repository_id ?? activeRepoBinding?.repository_id,
        });
        if (!res || res.is_error) {
          pushToast({
            tone: 'error',
            title: action === 'cancel' ? 'Cancel run failed' : 'Retry run failed',
            body: extractMcpError(
              res?.result,
              `${tool} returned an error for ${run.run_id}`,
            ),
            cause: 'backend-error',
          });
          return;
        }
        const payload = unwrapMcpEnvelope(res.result) as { run_id?: string } | null;
        pushToast({
          tone: 'ok',
          title: action === 'cancel' ? 'Run cancelled' : 'Run retry queued',
          body: payload?.run_id ? `${payload.run_id}` : run.run_id,
          cause: 'backend-ok',
        });
        await refresh();
      } catch (err) {
        pushToast({
          tone: 'error',
          title: action === 'cancel' ? 'Cancel run failed' : 'Retry run failed',
          body: sanitizeErrorForToast(err),
          cause: 'backend-error',
        });
      } finally {
        setActionBusy(null);
      }
    },
    [activeProjectId, activeRepoBinding?.repository_id, pushToast, refresh],
  );

  const scoreboardCols = [
    { key: 'model_id', header: 'Model' },
    { key: 'task_category', header: 'Cat' },
    { key: 'n_calls', header: 'Calls' },
    { 
      key: 'success_rate', 
      header: 'Ok%', 
      render: (r: ScoreboardRow) => (
        <span className={r.success_rate > 0.9 ? 'text-(--color-status-pass)' : r.success_rate > 0.75 ? 'text-(--color-status-warn)' : 'text-(--color-status-fail)'}>
          {(r.success_rate * 100).toFixed(0)}%
        </span>
      ) 
    },
    { 
      key: 'p50_latency_ms', 
      header: 'p50', 
      render: (r: ScoreboardRow) => <span>{r.p50_latency_ms ? `${(r.p50_latency_ms / 1000).toFixed(1)}s` : '—'}</span> 
    },
    {
      key: 'cost_per_success_usd',
      header: '$/succ',
      render: (r: ScoreboardRow) => <span>{r.cost_per_success_usd != null ? `$${r.cost_per_success_usd.toFixed(4)}` : '—'}</span>
    },
    // No `Q` (quality_score) column: the value is a constant, not a measurement.
    // Its two writers are `success ? 1.0 : 0.0` per call and
    // `COALESCE(AVG(llm_feedback.rating)/5.0, 1.0)` over a table with zero rows
    // (`FeedbackCollector` is constructed nowhere outside its own doctest), so
    // every model scored a flat 1.00 — rendered here in bold brass, the most
    // prominent styling in the table. Restore this column when the completeness
    // gate gives `quality_score` a real definition (plan Task M2); until then a
    // dash would wrongly read as "no data yet" rather than "this measures
    // nothing".
  ];

  const avgSuccess =
    scoreboard.length > 0
      ? scoreboard.reduce((acc, r) => acc + r.success_rate, 0) / scoreboard.length
      : 0;
  const completedCount = runs.filter((r) => isRunCompleted(r.status)).length;
  const failedCount = runs.filter((r) => isRunFailed(r.status)).length;
  const displayedScoreboard = highSuccessOnly
    ? scoreboard.filter((r) => r.success_rate > 0.9)
    : scoreboard;
  const displayedRuns =
    runStatusFilter === 'completed'
      ? runs.filter((r) => isRunCompleted(r.status))
      : runStatusFilter === 'failed'
        ? runs.filter((r) => isRunFailed(r.status))
        : runs;

  const listSelected =
    displayedRuns.find((r) => r.run_id === selectedRunId) ?? displayedRuns[0] ?? null;
  const selectedRun =
    fetchedRun && fetchedRun.run_id === (selectedRunId ?? listSelected?.run_id)
      ? fetchedRun
      : listSelected;
  const missingDetailNotice =
    Boolean(selectedRunId) && !runDetailLoading && !runDetailError && fetchedRun === null;

  const runsCols = [
    { 
      key: 'run_id', 
      header: 'Run ID', 
      render: (r: RunRow) => <span className="font-mono text-text-muted">#{r.run_id}</span> 
    },
    { 
      key: 'workflow_name', 
      header: 'Workflow',
      render: (r: RunRow) => (
        <button
          type="button"
          onClick={() => setSelectedRunId(r.run_id)}
          aria-pressed={selectedRun?.run_id === r.run_id}
          className="hover:text-brass text-left font-medium outline-hidden focus:ring-1 focus:ring-brass/40 rounded-sm px-1 -mx-1"
        >
          {r.workflow_name}
        </button>
      )
    },
    { 
      key: 'status', 
      header: 'Status', 
      render: (r: RunRow) => (
        <StatusPill 
          tone={runStatusTone(r.status)} 
          label={r.status} 
          size="xs" 
        />
      ) 
    },
    { 
      key: 'steps', 
      header: 'Steps', 
      render: (r: RunRow) => <span>{r.completed_steps}/{r.planned_steps}</span> 
    },
  ];

  const progressTotal = selectedRun ? Math.max(0, selectedRun.planned_steps) : 0;
  const progressCompleted = selectedRun ? Math.max(0, selectedRun.completed_steps) : 0;
  const progressPct =
    progressTotal > 0 ? Math.min(100, Math.round((progressCompleted / progressTotal) * 100)) : 0;
  const progressBarTone = selectedRun
    ? isRunFailed(selectedRun.status)
      ? 'bg-(--color-status-fail)'
      : isRunCompleted(selectedRun.status)
        ? 'bg-(--color-status-pass)'
        : 'bg-brass'
    : 'bg-brass';

  return (
    <div className="@container/surface flex min-h-0 min-w-0 flex-col gap-4 p-4">
      {!embedded && (
        <RomanSurfaceHeader
          domainTag="COMPUTE · WORKFLOW TELEMETRY"
          title="Workflow Runs & Model Scoreboard"
          subtitle="Inspect 7-day empirical model success rates, p50 latency, and live workflow step receipts."
          waxSealBadge="TELEMETRY LIVE"
          icon={<Icon.bolt className="size-5 text-text-primary" aria-hidden="true" />}
          gauges={[
            {
              label: 'Models',
              valueText: `${scoreboard.length}`,
              ratio: scoreboard.length > 0 ? Math.max(0, Math.min(1, avgSuccess)) : 0,
              tone: 'gold',
              purpose: 'Mean 7-day empirical model success rate across categories',
              actionHint: highSuccessOnly
                ? 'Click to show all tracked models'
                : 'Click to filter scoreboard to models >90% success',
              active: highSuccessOnly,
              onClick: () => setHighSuccessOnly((v) => !v),
            },
            {
              label: 'Runs',
              valueText: `${completedCount}/${runs.length}`,
              ratio: runs.length > 0 ? completedCount / runs.length : 0,
              tone: 'emerald',
              purpose: 'Completed workflow runs out of loaded recent activity',
              actionHint:
                runStatusFilter === 'completed'
                  ? 'Click to show all workflow runs'
                  : 'Click to filter recent activity to completed runs',
              active: runStatusFilter === 'completed',
              onClick: () =>
                setRunStatusFilter((f) => (f === 'completed' ? 'all' : 'completed')),
            },
            {
              label: 'Failed',
              valueText: `${failedCount}`,
              ratio: runs.length > 0 ? failedCount / runs.length : 0,
              tone: failedCount > 0 ? 'crimson' : 'emerald',
              purpose: 'Workflow runs ending with failure status',
              actionHint:
                runStatusFilter === 'failed'
                  ? 'Click to show all workflow runs'
                  : 'Click to filter recent activity to failed runs',
              active: runStatusFilter === 'failed',
              onClick: () =>
                setRunStatusFilter((f) => (f === 'failed' ? 'all' : 'failed')),
            },
          ]}
        />
      )}
      {scopeLabel && (
        <div className="flex flex-wrap items-center gap-2">
          <span
            data-testid="runs-scope-badge"
            title="Active project context"
            className="inline-flex items-center gap-1.5 rounded-full border border-border-subtle bg-bg-elevated px-2.5 py-0.5 font-mono text-[11px] text-text-secondary"
          >
            <span className="size-1.5 rounded-full bg-brass" aria-hidden="true" />
            Scope: {scopeLabel}
          </span>
          <button
            type="button"
            data-testid="runs-project-scope-toggle"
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
          <span className="text-[11px] text-text-muted">
            {scopeToActiveProject ? 'Server-filtered by project/repo' : 'Workspace-wide run journal'}
          </span>
        </div>
      )}
      {decision && (
        <Glass className="p-3">
          <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-muted">Latest Route Decision</div>
          <div className="mt-1 font-mono text-xs text-text-secondary">{decision.selected_model}</div>
          <div className="text-[11px] text-text-muted mt-1">
            state={decision.discovery_state}
            {decision.intelligence_score != null && ` · intel=${decision.intelligence_score.toFixed(2)}`}
            {decision.efficiency_score != null && ` · eff=${decision.efficiency_score.toFixed(2)}`}
            {decision.latency_score != null && ` · lat=${decision.latency_score.toFixed(2)}`}
          </div>
        </Glass>
      )}

      <BentoGrid preset="hero" className="items-start">
        <BentoCard as="section" span="hero-main" className="gap-3">
          <h2 className="font-display text-sm tracking-widest uppercase text-text-secondary">Model Scoreboard (7d)</h2>
          <BentoScrollRegion ariaLabel="Model scoreboard 7-day results" className="max-h-[32rem]">
            <DataTable
              rows={displayedScoreboard}
              columns={scoreboardCols}
              getRowId={r => `${r.model_id}-${r.task_category}`}
              loading={loading}
              density="compact"
              emptyState={
                <EmptyState
                  variant="no-data"
                  title="No model runs tracked yet"
                  description="Scoreboard data accumulates dynamically once agents complete routing workflows."
                />
              }
            />
          </BentoScrollRegion>
        </BentoCard>

        <BentoCard as="section" span="hero-rail" className="gap-3">
          <h2 className="font-display text-sm tracking-widest uppercase text-text-secondary">Recent Activity</h2>
          <BentoScrollRegion ariaLabel="Recent workflow runs" className="max-h-[24rem]">
            <DataTable
              rows={displayedRuns}
              columns={runsCols}
              getRowId={r => r.run_id}
              loading={loading}
              density="compact"
              emptyState={
                <EmptyState
                  variant="no-data"
                  title="No recent workflows"
                  description="A list of task executions and model calls appears here dynamically."
                />
              }
            />
          </BentoScrollRegion>
          {selectedRun && (
            <Glass size="sm" className="mt-1 rounded-lg border border-border-subtle bg-bg-elevated p-3 space-y-3" data-testid="run-detail-panel">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-muted">Run Details</div>
                  <div className="mt-1 text-xs font-medium text-text-primary break-words">{selectedRun.workflow_name}</div>
                  <div className="font-mono text-[11px] text-text-muted break-all">{selectedRun.run_id}</div>
                </div>
                <StatusPill tone={runStatusTone(selectedRun.status)} label={selectedRun.status} size="xs" />
              </div>

              {runDetailLoading && (
                <div className="text-[11px] text-text-muted">Refreshing run details...</div>
              )}

              {runDetailError && (
                <div
                  role="alert"
                  data-testid="run-detail-error"
                  className="rounded-sm border border-rose-300/30 bg-rose-950/25 px-2.5 py-2 text-[11px] text-rose-200"
                >
                  Failed to load latest run details: {runDetailError}
                  {listSelected ? ' Showing cached list entry.' : ''}
                </div>
              )}

              {missingDetailNotice && (
                <div
                  role="status"
                  data-testid="run-detail-missing"
                  className="rounded-sm border border-border-subtle bg-bg-base px-2.5 py-2 text-[11px] text-text-muted"
                >
                  Detailed record not found for run #{selectedRunId}. Showing cached list entry.
                </div>
              )}

              <div className="space-y-1">
                <div className="flex items-center justify-between text-[11px] text-text-secondary">
                  <span>Progress</span>
                  <span className="font-mono" data-testid="run-progress-label">
                    {progressCompleted}/{progressTotal} steps
                    {progressTotal > 0 ? ` (${progressPct}%)` : ''}
                  </span>
                </div>
                <div
                  role="progressbar"
                  aria-label="Run step progress"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={progressPct}
                  data-testid="run-progress-bar"
                  className="h-2 w-full overflow-hidden rounded-full bg-bg-base ring-1 ring-border-subtle"
                >
                  <div
                    className={`h-full transition-all ${progressBarTone}`}
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
              </div>

              <dl className="grid grid-cols-2 gap-x-3 gap-y-2 text-[11px]">
                <div>
                  <dt className="text-text-muted">Updated</dt>
                  <dd className="text-text-secondary">{new Date(selectedRun.updated_at_ms).toLocaleString()}</dd>
                </div>
                <div>
                  <dt className="text-text-muted">Model</dt>
                  <dd className="font-mono text-text-secondary break-all">{selectedRun.model ?? '—'}</dd>
                </div>
                <div>
                  <dt className="text-text-muted">Cost</dt>
                  <dd className="font-mono text-text-secondary">
                    {selectedRun.cost_usd != null ? `$${selectedRun.cost_usd.toFixed(4)}` : '—'}
                  </dd>
                </div>
                <div>
                  <dt className="text-text-muted">Status</dt>
                  <dd className="font-mono text-text-secondary">{selectedRun.status}</dd>
                </div>
                {selectedRun.project_id && (
                  <div>
                    <dt className="text-text-muted">Project</dt>
                    <dd className="font-mono text-text-secondary break-all">{selectedRun.project_id}</dd>
                  </div>
                )}
                {selectedRun.repository_id && (
                  <div>
                    <dt className="text-text-muted">Repository</dt>
                    <dd className="font-mono text-text-secondary break-all">{selectedRun.repository_id}</dd>
                  </div>
                )}
                {selectedRun.task_id && (
                  <div className="col-span-2">
                    <dt className="text-text-muted">Task</dt>
                    <dd className="mt-0.5">
                      <button
                        type="button"
                        data-testid="run-task-link"
                        onClick={() =>
                          navigateToOrchestrationEntity({
                            kind: 'task',
                            entityId: selectedRun.task_id!,
                            projectId: selectedRun.project_id ?? activeProjectId,
                            repositoryId: selectedRun.repository_id ?? activeRepoBinding?.repository_id,
                            sessionId: selectedRun.session_id,
                          })
                        }
                        className="rounded border border-brass/40 bg-bg-base px-2 py-0.5 font-mono text-[11px] text-brass hover:bg-brass/10"
                      >
                        Open task #{selectedRun.task_id}
                      </button>
                    </dd>
                  </div>
                )}
                {selectedRun.command && (
                  <div className="col-span-2">
                    <dt className="text-text-muted">Command</dt>
                    <dd className="mt-0.5 rounded-sm border border-border-subtle bg-bg-base px-2 py-1 font-mono text-[11px] text-text-secondary break-all">
                      {selectedRun.command}
                    </dd>
                  </div>
                )}
              </dl>

              <section
                data-testid="run-step-timeline"
                aria-label="Step-by-step run execution timeline"
                className="space-y-1.5 border-t border-border-subtle pt-2"
              >
                <div className="font-display text-[11px] tracking-[0.2em] uppercase text-text-muted">
                  Step-by-Step Run Execution Timeline
                </div>
                {Array.isArray(selectedRun.steps) && selectedRun.steps.length > 0 ? (
                  <ol className="flex flex-col gap-1.5">
                    {selectedRun.steps.map((step, idx) => (
                      <li
                        key={step.step_id ?? `${step.index ?? idx}-${step.name ?? step.label ?? 'step'}`}
                        className="rounded-sm border border-border-subtle bg-bg-base px-2 py-1.5 text-[11px]"
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-medium text-text-primary">
                            {`${(step.index ?? idx) + 1}. ${step.name ?? step.label ?? step.step_id ?? 'Step'}`}
                          </span>
                          <StatusPill tone={runStatusTone(step.status)} label={step.status} size="xs" />
                        </div>
                        {typeof step.duration_ms === 'number' && Number.isFinite(step.duration_ms) && (
                          <div className="mt-0.5 font-mono text-[11px] text-text-muted">
                            {step.duration_ms < 1000
                              ? `${step.duration_ms}ms`
                              : `${(step.duration_ms / 1000).toFixed(2)}s`}
                          </div>
                        )}
                        {step.error && (
                          <div className="mt-0.5 font-mono text-[11px] text-(--color-status-fail) break-all">
                            {step.error}
                          </div>
                        )}
                      </li>
                    ))}
                  </ol>
                ) : (
                  <p className="text-[11px] text-text-muted">
                    No step-by-step timeline records emitted for this run.
                  </p>
                )}
              </section>

              {selectedRun.last_error ? (
                <div>
                  <div className="text-[11px] font-medium text-rose-200">Last Error</div>
                  <pre
                    data-testid="run-last-error"
                    className="mt-1 whitespace-pre-wrap rounded-sm border border-rose-300/20 bg-rose-950/20 p-2 font-mono text-[11px] text-rose-200"
                  >
                    {selectedRun.last_error}
                  </pre>
                </div>
              ) : (
                <div className="text-[11px] text-(--color-status-pass)">No recorded error for this run.</div>
              )}

              <div className="space-y-1.5 border-t border-border-subtle pt-2">
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    data-testid="run-retry-btn"
                    disabled={
                      actionBusy !== null ||
                      (!isRunFailed(selectedRun.status) && !isRunCancelled(selectedRun.status))
                    }
                    onClick={() => void handleRunAction('retry', selectedRun)}
                    title="Retry failed or cancelled run via vox_gui_run_retry"
                    className="rounded-md border border-brass/40 bg-brass/15 px-2.5 py-1 text-[11px] font-semibold text-text-primary hover:bg-brass/25 disabled:border-border-subtle disabled:bg-bg-base disabled:text-text-muted disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {actionBusy === 'retry' ? 'Retrying...' : 'Retry Failed Run'}
                  </button>
                  <button
                    type="button"
                    data-testid="run-cancel-btn"
                    disabled={actionBusy !== null || !isRunRunning(selectedRun.status)}
                    onClick={() => void handleRunAction('cancel', selectedRun)}
                    title="Cancel active run via vox_gui_run_cancel"
                    className="rounded-md border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-2.5 py-1 text-[11px] font-semibold text-(--color-status-fail) hover:bg-(--color-status-fail)/20 disabled:border-border-subtle disabled:bg-bg-base disabled:text-text-muted disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {actionBusy === 'cancel' ? 'Cancelling...' : 'Cancel Run'}
                  </button>
                </div>
              </div>
            </Glass>
          )}
        </BentoCard>
      </BentoGrid>
    </div>
  );
}
