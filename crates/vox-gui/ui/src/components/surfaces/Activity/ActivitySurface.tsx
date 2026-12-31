import React, { useEffect, useState, useCallback, useMemo } from 'react';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import {
  consumeOrchestrationDeepLink,
  navigateToOrchestrationEntity,
  ORCHESTRATION_DEEP_LINK_EVENT,
  type OrchestrationDeepLinkTarget,
} from '../../../lib/orchestrationDeepLink';
import { Glass } from '../../ui/Glass';
import { EmptyState } from '../../ui/EmptyState';
import { Icon } from '../../ui/Icons';
import { VoxSelect } from '../../ui/Select';
import { RomanSurfaceHeader } from '../../ui/RomanSurfaceHeader';
import { useIsEmbeddedSurface } from '../../dashboard/EmbeddedSurfaceContext';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import {
  activityQuery,
  listenActivityAppended,
  type ActivityRowDto,
  type ActivityFilterDto as ActivityFilter,
} from '../../../transport';
import { ACTIVITY_REFRESH_DEBOUNCE_MS } from '../../../config/constants';
import type { Toast } from '../../../types/tauri';

export interface ActivityRow extends ActivityRowDto {
  cost_usd?: number | null;
  project_id?: string | null;
  repository_id?: string | null;
  task_id?: string | null;
}

export type { ActivityFilter };

export interface ActivityTimelineProps {
  rows: ActivityRow[];
  highlightedId?: string | null;
}

type TimelineItem =
  | { type: 'single'; row: ActivityRow }
  | {
      type: 'folded';
      rows: ActivityRow[];
      key: string;
      totalCost: number;
      knownCostCount: number;
      agentId: string;
    };

function getCostUsd(row: ActivityRow): number | null {
  if (typeof row.cost_usd === 'number' && Number.isFinite(row.cost_usd)) {
    return row.cost_usd;
  }
  try {
    const parsed = JSON.parse(row.detail_json);
    if (parsed && typeof parsed === 'object') {
      const record = parsed as Record<string, unknown>;
      const nested = record.CostIncurred;
      if (nested && typeof nested === 'object' && 'cost_usd' in nested) {
        const val = (nested as Record<string, unknown>).cost_usd;
        if (typeof val === 'number' && Number.isFinite(val)) return val;
      }
      if ('cost_usd' in record) {
        const val = record.cost_usd;
        if (typeof val === 'number' && Number.isFinite(val)) return val;
      }
    }
  } catch (err) {
    console.warn('ActivitySurface failed to parse detail_json for cost_usd:', err);
  }
  return null;
}

function foldCostRuns(rows: ActivityRow[]): TimelineItem[] {
  const result: TimelineItem[] = [];
  let i = 0;
  while (i < rows.length) {
    const current = rows[i];
    if (current.kind === 'CostIncurred' && current.agent_id) {
      const run: ActivityRow[] = [current];
      let j = i + 1;
      while (j < rows.length) {
        const next = rows[j];
        if (next.kind === 'CostIncurred' && next.agent_id === current.agent_id) {
          run.push(next);
          j++;
        } else {
          break;
        }
      }
      if (run.length >= 3) {
        let totalCost = 0;
        let knownCostCount = 0;
        for (const r of run) {
          const cost = getCostUsd(r);
          if (cost !== null) {
            totalCost += cost;
            knownCostCount += 1;
          }
        }
        result.push({
          type: 'folded',
          rows: run,
          key: `folded-${current.id}-${j}`,
          totalCost,
          knownCostCount,
          agentId: current.agent_id,
        });
        i = j;
      } else {
        for (const r of run) {
          result.push({ type: 'single', row: r });
        }
        i = j;
      }
    } else {
      result.push({ type: 'single', row: current });
      i++;
    }
  }
  return result;
}

export function ActivityTimeline({ rows, highlightedId = null }: ActivityTimelineProps) {
  const [expandedKeys, setExpandedKeys] = useState<Record<string, boolean>>({});

  const toggleExpand = (key: string) => {
    setExpandedKeys((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const getKindColorClass = (kind: string) => {
    switch (kind) {
      case 'AgentSpawned':
      case 'TaskStarted':
      case 'TaskCompleted':
      case 'WorkflowStarted':
      case 'WorkflowCompleted':
        return 'border-border-strong bg-bg-elevated text-(--color-status-pass)';
      case 'TaskFailed':
      case 'WorkflowFailed':
        return 'border-border-strong bg-bg-elevated text-(--color-status-fail)';
      case 'BudgetAlert':
      case 'AttentionBudgetAlert':
      case 'ConflictDetected':
        return 'border-border-strong bg-bg-elevated text-(--color-status-warn)';
      case 'CostIncurred':
        return 'border-border-strong bg-bg-elevated text-text-primary';
      default:
        return 'border-border-strong bg-bg-surface text-text-primary';
    }
  };

  const getIcon = (kind: string) => {
    switch (kind) {
      case 'AgentSpawned':
      case 'TaskStarted':
      case 'WorkflowStarted':
        return <Icon.bolt className="size-4" />;
      case 'TaskCompleted':
      case 'WorkflowCompleted':
        return <Icon.check className="size-4" />;
      case 'TaskFailed':
      case 'WorkflowFailed':
        return <Icon.x className="size-4" />;
      case 'BudgetAlert':
      case 'AttentionBudgetAlert':
      case 'ConflictDetected':
        return <Icon.alert className="size-4" />;
      case 'CostIncurred':
        return <Icon.cpu className="size-4" />;
      default:
        return <Icon.alert className="size-4" />;
    }
  };

  const items = foldCostRuns(rows);

  return (
    <div className="flex flex-col gap-3">
      {items.map((item) => {
        if (item.type === 'single') {
          const row = item.row;
          const detailKey = `detail-${row.id}`;
          const hasDetail = Boolean(row.detail_json && row.detail_json.trim() && row.detail_json.trim() !== '{}');
          const isDetailExpanded = !!expandedKeys[detailKey];
          let formattedDetail = row.detail_json;
          if (isDetailExpanded && hasDetail) {
            try {
              formattedDetail = JSON.stringify(JSON.parse(row.detail_json), null, 2);
            } catch {
              formattedDetail = row.detail_json;
            }
          }
          const isHighlighted =
            highlightedId !== null &&
            (String(row.id) === highlightedId || row.task_id === highlightedId);
          const costUsd = getCostUsd(row);
          return (
            <div
              key={row.id}
              data-testid="activity-row"
              data-highlighted={isHighlighted ? 'true' : undefined}
              className={`vox-marble-tablet flex flex-col gap-2 p-3 rounded-lg border text-xs leading-relaxed transition-colors ${getKindColorClass(
                row.kind
              )} ${isHighlighted ? 'ring-2 ring-brass/70' : ''}`}
            >
              <div className="flex items-start gap-4">
                <div className="flex items-center justify-center p-1.5 rounded-sm bg-bg-surface border border-border-strong">
                  {getIcon(row.kind)}
                </div>
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2 mb-1 flex-wrap">
                    <span className="font-semibold uppercase tracking-wider text-[11px]">
                      {row.kind}
                    </span>
                    <span className="text-text-secondary">
                      {new Date(row.ts_ms).toLocaleTimeString()}
                    </span>
                    {costUsd !== null && (
                      <span
                        data-testid="activity-cost-badge"
                        className="px-2 py-0.5 rounded-sm bg-bg-surface border border-border-strong font-mono text-[11px] text-text-primary"
                      >
                        ${costUsd.toFixed(4)}
                      </span>
                    )}
                    {row.project_id && (
                      <span
                        data-testid="activity-project-badge"
                        className="px-2 py-0.5 rounded-sm bg-bg-surface border border-border-strong font-mono text-[11px] text-text-secondary"
                      >
                        Project: {row.project_id}
                      </span>
                    )}
                    {row.repository_id && (
                      <span
                        data-testid="activity-repo-badge"
                        className="px-2 py-0.5 rounded-sm bg-bg-surface border border-border-strong font-mono text-[11px] text-text-secondary"
                      >
                        Repo: {row.repository_id}
                      </span>
                    )}
                    {row.task_id && (
                      <button
                        type="button"
                        data-testid="activity-task-link"
                        onClick={() =>
                          navigateToOrchestrationEntity({
                            kind: 'task',
                            entityId: row.task_id!,
                            projectId: row.project_id,
                            repositoryId: row.repository_id,
                            sessionId: row.session_id,
                          })
                        }
                        className="px-2 py-0.5 rounded-sm bg-bg-surface border border-brass/40 font-mono text-[11px] text-brass hover:bg-brass/10"
                      >
                        Task: {row.task_id}
                      </button>
                    )}
                    {row.agent_id && (
                      <button
                        type="button"
                        data-testid="activity-agent-link"
                        onClick={() =>
                          navigateToOrchestrationEntity({
                            kind: 'agent',
                            entityId: row.agent_id!,
                            projectId: row.project_id,
                            repositoryId: row.repository_id,
                            sessionId: row.session_id,
                          })
                        }
                        className="px-2 py-0.5 rounded-sm bg-bg-surface border border-border-strong text-[11px] font-medium text-text-primary hover:border-brass/50 hover:text-brass"
                      >
                        Agent: {row.agent_id}
                      </button>
                    )}
                    {hasDetail && (
                      <button
                        type="button"
                        data-testid="activity-row-detail-toggle"
                        aria-expanded={isDetailExpanded}
                        onClick={() => toggleExpand(detailKey)}
                        className="ml-auto rounded border border-border-strong bg-bg-surface px-2 py-0.5 font-mono text-[11px] text-text-secondary hover:bg-bg-elevated hover:text-text-primary"
                      >
                        {isDetailExpanded ? 'Hide Details' : 'Details'}
                      </button>
                    )}
                  </div>
                  <p className="text-text-primary font-semibold">{row.summary}</p>
                </div>
              </div>
              {isDetailExpanded && hasDetail && (
                <pre
                  data-testid="activity-row-detail-json"
                  className="max-h-48 overflow-auto rounded border border-border-subtle bg-bg-base/90 p-2 font-mono text-[11px] text-text-secondary"
                >
                  {formattedDetail}
                </pre>
              )}
            </div>
          );
        } else {
          const isExpanded = !!expandedKeys[item.key];
          return (
            <div
              key={item.key}
              data-testid="activity-row"
              className={`vox-marble-tablet flex flex-col gap-2 p-3 rounded-lg border text-xs leading-relaxed transition-colors ${getKindColorClass(
                'CostIncurred'
              )}`}
            >
              <div className="flex items-start gap-4">
                <div className="flex items-center justify-center p-1.5 rounded-sm bg-bg-surface border border-border-strong">
                  {getIcon('CostIncurred')}
                </div>
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2 mb-1 flex-wrap">
                    <span className="font-semibold uppercase tracking-wider text-[11px]">
                      CostIncurred (Folded)
                    </span>
                    <span className="text-text-secondary">
                      {new Date(item.rows[0].ts_ms).toLocaleTimeString()}
                    </span>
                    {item.agentId && (
                      <span className="px-2 py-0.5 rounded-sm bg-bg-surface border border-border-strong text-[11px] font-medium text-text-primary">
                        Agent: {item.agentId}
                      </span>
                    )}
                  </div>
                  <div className="flex items-center justify-between gap-4">
                    <p className="text-text-primary font-semibold">
                      {item.knownCostCount > 0
                        ? `spent $${item.totalCost.toFixed(4)} (${item.rows.length} calls)`
                        : `cost unavailable (${item.rows.length} calls)`}
                    </p>
                    <button
                      type="button"
                      data-slot="button"
                      onClick={() => toggleExpand(item.key)}
                      className="h-7 px-2.5 rounded border border-border-strong bg-bg-surface hover:bg-bg-elevated text-[11px] text-text-primary font-semibold transition-colors"
                      data-testid="fold-toggle"
                    >
                      {isExpanded ? 'Hide' : 'Expand'}
                    </button>
                  </div>
                </div>
              </div>
              {isExpanded && (
                <div className="pl-12 pr-2 py-1 flex flex-col gap-1.5 border-t border-border-subtle mt-1">
                  {item.rows.map((row) => (
                    <div
                      key={row.id}
                      className="flex items-center justify-between text-[11px] text-text-secondary hover:text-text-primary py-0.5"
                    >
                      <span className="truncate">{row.summary}</span>
                      <span className="text-text-muted ml-2 whitespace-nowrap">
                        {new Date(row.ts_ms).toLocaleTimeString()}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          );
        }
      })}
    </div>
  );
}

export interface ActivitySurfaceProps {
  pushToast: (t: Toast) => void;
  gamifyEnabled?: boolean;
}

export function ActivitySurface({ pushToast }: ActivitySurfaceProps) {
  const embedded = useIsEmbeddedSurface();
  const { activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id ?? null;
  const [rows, setRows] = useState<ActivityRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [agentFilter, setAgentFilter] = useState<string>('');
  const [kindFilter, setKindFilter] = useState<string>('');
  const [sessionFilter, setSessionFilter] = useState<string>('');
  const [taskFilter, setTaskFilter] = useState<string>('');
  const [projectScope, setProjectScope] = useState<'active' | 'all'>('all');
  const [repoScope, setRepoScope] = useState<'active' | 'all'>('all');
  const [highlightedId, setHighlightedId] = useState<string | null>(null);

  useEffect(() => {
    const applyDeepLink = (target: OrchestrationDeepLinkTarget | null) => {
      if (!target || target.kind !== 'activity') return;
      setHighlightedId(target.entityId);
      if (target.sessionId) setSessionFilter(target.sessionId);
      if (target.projectId && activeProjectId && target.projectId !== activeProjectId) {
        setProjectScope('all');
      }
    };
    applyDeepLink(consumeOrchestrationDeepLink('activity'));
    const onDeepLink = (ev: Event) => {
      const detail = (ev as CustomEvent<OrchestrationDeepLinkTarget>).detail;
      if (detail?.kind === 'activity') {
        applyDeepLink(consumeOrchestrationDeepLink('activity') ?? detail);
      }
    };
    window.addEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
    return () => window.removeEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
  }, [activeProjectId]);

  const fetchLogs = useCallback(async () => {
    setLoading(true);
    try {
      const filter: ActivityFilter & {
        project_id?: string | null;
        repository_id?: string | null;
        task_id?: string | null;
      } = {
        agent_id: agentFilter === '' ? null : agentFilter,
        kind: kindFilter === '' ? null : kindFilter,
        session_id: sessionFilter.trim() === '' ? null : sessionFilter.trim(),
        project_id: projectScope === 'active' && activeProjectId ? activeProjectId : null,
        repository_id: repoScope === 'active' && activeRepoId ? activeRepoId : null,
        task_id: taskFilter.trim() === '' ? null : taskFilter.trim(),
        limit: 50,
        before_id: null,
      };
      const res = await activityQuery(filter);
      // activityQuery is typed ActivityRowDto[], but a backend/IPC (or the visual-audit
      // mock) can yield null/undefined; never let a non-array reach state (rows.map()).
      setRows(Array.isArray(res) ? (res as ActivityRow[]) : []);
    } catch (err) {
      pushToast({
        tone: 'warn',
        title: 'Query Failed',
        body: sanitizeErrorForToast(err),
        cause: 'backend-error',
      });
    } finally {
      setLoading(false);
    }
  }, [agentFilter, kindFilter, sessionFilter, taskFilter, projectScope, repoScope, activeProjectId, activeRepoId, pushToast]);

  useEffect(() => {
    void fetchLogs();
  }, [fetchLogs]);

  useEffect(() => {
    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        void fetchLogs();
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    return () => document.removeEventListener('visibilitychange', onVisibility);
  }, [fetchLogs]);

  // Reactive updates on "vox://activity-appended", which the GUI bridge emits for every activity-loggable
  // event and replay frame (crates/vox-gui/src/commands/event_annotate.rs).
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    // listen() rejects when the Tauri event bridge is unavailable (bare
    // browser, tests, headless capture) — guard so nothing leaks an
    // unhandled rejection and cleanup still resolves.
    const unlistenPromise = listenActivityAppended(() => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        void fetchLogs();
      }, ACTIVITY_REFRESH_DEBOUNCE_MS);
    }).catch((err) => {
      console.warn('ActivitySurface event listener unavailable:', err);
      return undefined;
    });
    return () => {
      clearTimeout(timer);
      void unlistenPromise.then((unlisten) => unlisten?.());
    };
  }, [fetchLogs]);

  const displayedRows = useMemo(() => {
    return rows.filter((r) => {
      if (projectScope === 'active' && activeProjectId && r.project_id !== activeProjectId) {
        return false;
      }
      if (repoScope === 'active' && activeRepoId && r.repository_id !== activeRepoId) {
        return false;
      }
      if (sessionFilter.trim() && r.session_id !== sessionFilter.trim()) {
        return false;
      }
      if (taskFilter.trim() && r.task_id !== taskFilter.trim()) {
        return false;
      }
      return true;
    });
  }, [rows, projectScope, repoScope, activeProjectId, activeRepoId, sessionFilter, taskFilter]);

  // Extract unique agents and kinds from current rows to populate filter lists dynamically
  const uniqueAgents = Array.from(
    new Set(rows.map((r) => r.agent_id).filter((id): id is string => !!id))
  ).sort();

  const uniqueKinds = Array.from(new Set(rows.map((r) => r.kind))).sort();

  return (
    <div className={`flex flex-col h-full gap-3 ${embedded ? 'p-1.5' : 'p-4'} text-text-primary`}>
      {embedded ? (
        <div
          data-testid="activity-embedded-summary-bar"
          className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2"
        >
          <span className="font-display text-xs font-bold uppercase tracking-wider text-text-primary">
            Agent Activity Timeline
          </span>
          <span className="font-mono text-[11px] text-text-secondary">
            {rows.length} events · {uniqueAgents.length} agents · Live event-driven sync
          </span>
        </div>
      ) : (
        <RomanSurfaceHeader
          domainTag="OPERATIONS · ACTIVITY"
          title="Agent Activity Timeline"
          subtitle="Durable log of high-signal events emitted across agent orchestrations."
          waxSealBadge="TRACE LEDGER"
          headingLevel={2}
          icon={<Icon.bolt className="size-5 text-text-primary" />}
          gauges={[
            {
              label: 'EVENTS',
              valueText: `${rows.length}`,
              ratio: Math.max(0, Math.min(1, rows.length / 50)),
              tone: 'gold',
              purpose: 'Captured orchestration events in current window',
            },
            {
              label: 'AGENTS',
              valueText: `${uniqueAgents.length}`,
              ratio: Math.max(0, Math.min(1, uniqueAgents.length / 10)),
              tone: 'emerald',
              purpose: 'Distinct active agent actors in timeline',
            },
          ]}
        />
      )}

      <div className="vox-recessed-console-frame flex-1 flex flex-col gap-3 p-3 min-h-0">
      <Glass className="vox-recessed-tablet flex items-center gap-3 p-3 flex-wrap border-border-strong bg-bg-elevated">
        <div className="flex flex-col gap-1 min-w-[120px]">
          <label
            htmlFor="activity-agent-filter"
            className="text-[11px] uppercase font-bold tracking-wider text-text-muted"
          >
            Agent
          </label>
          <VoxSelect
            id="activity-agent-filter"
            value={agentFilter}
            aria-label="Agent"
            onValueChange={setAgentFilter}
            options={[
              { value: '', label: 'All Agents' },
              ...uniqueAgents.map((id) => ({ value: id, label: id })),
            ]}
            className="h-8 bg-bg-elevated border-border-subtle text-xs text-text-primary"
          />
        </div>

        <div className="flex flex-col gap-1 min-w-[150px]">
          <label
            htmlFor="activity-kind-filter"
            className="text-[11px] uppercase font-bold tracking-wider text-text-muted"
          >
            Event Type
          </label>
          <VoxSelect
            id="activity-kind-filter"
            value={kindFilter}
            aria-label="Event Type"
            onValueChange={setKindFilter}
            options={[
              { value: '', label: 'All Kinds' },
              ...uniqueKinds.map((kind) => ({ value: kind, label: kind })),
            ]}
            className="h-8 bg-bg-elevated border-border-subtle text-xs text-text-primary"
          />
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] uppercase font-bold tracking-wider text-text-muted">
            Project Scope
          </span>
          <div
            role="group"
            aria-label="Project scope"
            data-testid="activity-scope-toggle"
            className="inline-flex h-8 items-center gap-1 rounded border border-border-subtle bg-bg-surface p-0.5"
          >
            <button
              type="button"
              disabled={!activeProjectId}
              aria-pressed={projectScope === 'active'}
              title={activeProjectId ? `Filter to project ${activeProjectId}` : 'No active project selected'}
              onClick={() => setProjectScope('active')}
              className={`h-full rounded px-2 text-[11px] font-semibold transition-colors disabled:opacity-40 disabled:cursor-not-allowed ${
                projectScope === 'active'
                  ? 'bg-brass/20 text-text-primary'
                  : 'text-text-secondary hover:text-text-primary'
              }`}
            >
              Active Project
            </button>
            <button
              type="button"
              aria-pressed={projectScope === 'all'}
              onClick={() => setProjectScope('all')}
              className={`h-full rounded px-2 text-[11px] font-semibold transition-colors ${
                projectScope === 'all'
                  ? 'bg-brass/20 text-text-primary'
                  : 'text-text-secondary hover:text-text-primary'
              }`}
            >
              All Projects
            </button>
          </div>
        </div>

        <div className="flex flex-col gap-1 min-w-[120px]">
          <label
            htmlFor="activity-session-filter"
            className="text-[11px] uppercase font-bold tracking-wider text-text-muted"
          >
            Session
          </label>
          <input
            id="activity-session-filter"
            type="text"
            value={sessionFilter}
            onChange={(e) => setSessionFilter(e.target.value)}
            placeholder="All sessions"
            className="h-8 rounded border border-border-subtle bg-bg-elevated px-2 text-xs text-text-primary placeholder:text-text-muted focus:border-brass focus:outline-hidden"
          />
        </div>

        <div className="flex flex-col gap-1 min-w-[110px]">
          <label
            htmlFor="activity-task-filter"
            className="text-[11px] uppercase font-bold tracking-wider text-text-muted"
          >
            Task ID
          </label>
          <input
            id="activity-task-filter"
            type="text"
            value={taskFilter}
            onChange={(e) => setTaskFilter(e.target.value)}
            placeholder="All tasks"
            className="h-8 rounded border border-border-subtle bg-bg-elevated px-2 text-xs text-text-primary placeholder:text-text-muted focus:border-brass focus:outline-hidden"
          />
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] uppercase font-bold tracking-wider text-text-muted">
            Repo Scope
          </span>
          <button
            type="button"
            disabled={!activeRepoId}
            aria-pressed={repoScope === 'active'}
            data-testid="activity-repo-scope-toggle"
            onClick={() => setRepoScope((prev) => (prev === 'active' ? 'all' : 'active'))}
            className={`h-8 rounded border px-2.5 text-[11px] font-semibold transition-colors disabled:opacity-40 disabled:cursor-not-allowed ${
              repoScope === 'active'
                ? 'border-brass/40 bg-brass/20 text-text-primary'
                : 'border-border-subtle bg-bg-surface text-text-secondary hover:text-text-primary'
            }`}
          >
            {repoScope === 'active' && activeRepoId ? `Repo: ${activeRepoId}` : 'All Repos'}
          </button>
        </div>

        <div
          data-testid="activity-live-sync-pill"
          title="Automatically syncs on vox://activity-appended and tab focus without manual polling"
          className="inline-flex h-8 items-center gap-1.5 rounded border border-border-subtle bg-bg-surface px-2.5 font-mono text-[11px] text-text-secondary mt-auto"
        >
          <span className="size-2 rounded-full bg-(--color-status-pass)" aria-hidden="true" />
          <span>{loading ? 'Syncing…' : `Live auto-sync · ${displayedRows.length} events`}</span>
        </div>
      </Glass>

      <div className="flex-1 overflow-y-auto pr-1">
        {loading && displayedRows.length === 0 ? (
          <div className="flex justify-center items-center py-20">
            <Icon.alert className="animate-spin text-text-muted size-8" />
          </div>
        ) : displayedRows.length === 0 ? (
          <EmptyState
            variant="no-data"
            title="No Activity Logged"
            description="No high-signal agent events match your current filter settings."
          />
        ) : (
          <ActivityTimeline rows={displayedRows} highlightedId={highlightedId} />
        )}
      </div>
      </div>
    </div>
  );
}
