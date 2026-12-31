import React, { useCallback, useEffect, useRef, useState } from 'react';
import type { Agent } from '../../../types/dashboard';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { unwrapMcpEnvelope } from '../../../lib/mcpToolResult';
import {
  consumeOrchestrationDeepLink,
  ORCHESTRATION_DEEP_LINK_EVENT,
  type OrchestrationDeepLinkTarget,
} from '../../../lib/orchestrationDeepLink';
import { voxTransport } from '../../../transport';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import { ConciliumView } from '../Concilium/ConciliumView';

export interface GraphNode {
  id: string;
  label: string;
  phase: string;
  x: number;
  y: number;
}

export interface GraphEdge {
  from: string;
  to: string;
  flow: number;
}

export interface AgentGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

export interface AgentFlowProps {
  agents: Agent[];
  graph?: AgentGraph;
  onSelect?: (id: string) => void;
  selectedId?: string;
}

interface WorkflowStepRow {
  step_id?: string;
  name?: string;
  status: string;
  duration_ms?: number | null;
  error?: string | null;
}

interface WorkflowSummaryRow {
  workflow_id: string;
  name?: string;
  status: string;
  completed_steps?: number;
  total_steps?: number;
  project_id?: string | null;
  repository_id?: string | null;
  drain_state?: string | null;
  steps?: WorkflowStepRow[];
}

function asNonEmptyString(val: unknown): string | undefined {
  return typeof val === 'string' && val.trim().length > 0 ? val.trim() : undefined;
}

function asFiniteNumber(val: unknown): number | undefined {
  return typeof val === 'number' && Number.isFinite(val) ? val : undefined;
}

function parseWorkflowSteps(raw: unknown): WorkflowStepRow[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter((item): item is Record<string, unknown> => Boolean(item) && typeof item === 'object')
    .map((item) => ({
      step_id:
        asNonEmptyString(item.step_id) ??
        asNonEmptyString(item.activity_id) ??
        asNonEmptyString(item.id),
      name:
        asNonEmptyString(item.name) ??
        asNonEmptyString(item.activity_name) ??
        asNonEmptyString(item.label),
      status: asNonEmptyString(item.status) ?? 'unknown',
      duration_ms: asFiniteNumber(item.duration_ms) ?? null,
      error: asNonEmptyString(item.error) ?? null,
    }));
}

function parseWorkflowSummary(item: unknown): WorkflowSummaryRow | null {
  if (!item || typeof item !== 'object') return null;
  const rec = item as Record<string, unknown>;
  const id =
    asNonEmptyString(rec.workflow_id) ??
    asNonEmptyString(rec.run_id) ??
    asNonEmptyString(rec.id) ??
    asNonEmptyString(rec.hash);
  if (!id) return null;
  return {
    workflow_id: id,
    name: asNonEmptyString(rec.name) ?? asNonEmptyString(rec.workflow_name),
    status: asNonEmptyString(rec.status) ?? 'unknown',
    completed_steps: asFiniteNumber(rec.completed_steps),
    total_steps: asFiniteNumber(rec.total_steps) ?? asFiniteNumber(rec.planned_steps),
    project_id: asNonEmptyString(rec.project_id) ?? null,
    repository_id: asNonEmptyString(rec.repository_id) ?? asNonEmptyString(rec.repo_id) ?? null,
    drain_state: asNonEmptyString(rec.drain_state) ?? null,
    steps: parseWorkflowSteps(rec.steps),
  };
}

function parseWorkflowList(result: unknown): WorkflowSummaryRow[] {
  const data = unwrapMcpEnvelope(result);
  const rawList = Array.isArray(data)
    ? data
    : data && typeof data === 'object' && Array.isArray((data as { runs?: unknown[] }).runs)
      ? (data as { runs: unknown[] }).runs
      : data && typeof data === 'object' && Array.isArray((data as { workflows?: unknown[] }).workflows)
        ? (data as { workflows: unknown[] }).workflows
        : data && typeof data === 'object' && Array.isArray((data as { items?: unknown[] }).items)
          ? (data as { items: unknown[] }).items
          : [];
  return rawList.map(parseWorkflowSummary).filter((row): row is WorkflowSummaryRow => row !== null);
}

function extractMcpError(result: unknown, fallback: string): string {
  if (result && typeof result === 'object' && 'error' in result) {
    const err = (result as { error?: unknown }).error;
    if (typeof err === 'string' && err.trim().length > 0) return err.trim();
  }
  return fallback;
}

/**
 * Durable Workflows (typed MCP `vox_workflow_{list,inspect,signal,drain}`) + Agent Swimlanes (`ConciliumView`).
 */
export function AgentFlow({ agents, onSelect, selectedId }: AgentFlowProps) {
  const { activeProject, activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id;
  const [tab, setTab] = useState<'workflows' | 'swimlanes'>('swimlanes');
  const [workflows, setWorkflows] = useState<WorkflowSummaryRow[]>([]);
  const [selectedWorkflowId, setSelectedWorkflowId] = useState<string | null>(null);
  const [inspectedWorkflow, setInspectedWorkflow] = useState<WorkflowSummaryRow | null>(null);
  const [statusMessage, setStatusMessage] = useState<string>('');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [workflowRef, setWorkflowRef] = useState<string>('');
  const [signalName, setSignalName] = useState<string>('');
  const [busy, setBusy] = useState(false);
  const autoListedRef = useRef(false);

  const scopeLabel =
    activeProject || activeProjectId || activeRepoBinding
      ? [activeProject?.display_name ?? activeProjectId, activeRepoId]
          .filter(Boolean)
          .join(' · ')
      : null;

  const listWorkflows = useCallback(async () => {
    setBusy(true);
    setErrorMessage(null);
    try {
      const res = await voxTransport.invokeMcpTool('vox_workflow_list', {
        project_id: activeProjectId,
        repository_id: activeRepoId,
      });
      if (!res || res.is_error) {
        const msg = extractMcpError(res?.result, 'vox_workflow_list returned an error');
        setErrorMessage(msg);
        setWorkflows([]);
        return;
      }
      const rows = parseWorkflowList(res.result);
      setWorkflows(rows);
      setStatusMessage(`Loaded ${rows.length} durable workflow(s).`);
    } catch (err) {
      setErrorMessage(`workflow list failed: ${sanitizeErrorForToast(err)}`);
      setWorkflows([]);
    } finally {
      setBusy(false);
    }
  }, [activeProjectId, activeRepoId]);

  const inspectWorkflow = useCallback(
    async (id: string) => {
      const targetId = id.trim();
      if (!targetId) return;
      setSelectedWorkflowId(targetId);
      setWorkflowRef(targetId);
      setBusy(true);
      setErrorMessage(null);
      try {
        const res = await voxTransport.invokeMcpTool('vox_workflow_inspect', {
          run_id: targetId,
          project_id: activeProjectId,
          repository_id: activeRepoId,
        });
        if (!res || res.is_error) {
          setErrorMessage(extractMcpError(res?.result, `vox_workflow_inspect failed for ${targetId}`));
          setInspectedWorkflow(null);
          return;
        }
        const data = unwrapMcpEnvelope(res.result);
        const parsed = parseWorkflowSummary(data);
        if (parsed) {
          setInspectedWorkflow(parsed);
        } else {
          setInspectedWorkflow({
            workflow_id: targetId,
            status: 'unknown',
            steps: [],
          });
        }
        setStatusMessage(`Inspected workflow ${targetId}.`);
      } catch (err) {
        setErrorMessage(`workflow inspect failed: ${sanitizeErrorForToast(err)}`);
        setInspectedWorkflow(null);
      } finally {
        setBusy(false);
      }
    },
    [activeProjectId, activeRepoId],
  );

  const signalWorkflow = useCallback(
    async (id: string, signal: string) => {
      const targetId = id.trim();
      const targetSignal = signal.trim();
      if (!targetId || !targetSignal) return;
      setBusy(true);
      setErrorMessage(null);
      try {
        const res = await voxTransport.invokeMcpTool('vox_workflow_signal', {
          run_id: targetId,
          signal_key: targetSignal,
          project_id: activeProjectId,
          repository_id: activeRepoId,
        });
        if (!res || res.is_error) {
          setErrorMessage(extractMcpError(res?.result, `vox_workflow_signal failed for ${targetId}`));
          return;
        }
        setStatusMessage(`Sent signal "${targetSignal}" to ${targetId}.`);
        await inspectWorkflow(targetId);
      } catch (err) {
        setErrorMessage(`workflow signal failed: ${sanitizeErrorForToast(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeProjectId, activeRepoId, inspectWorkflow],
  );

  const drainWorkflow = useCallback(
    async (id: string) => {
      const targetId = id.trim();
      if (!targetId) return;
      setBusy(true);
      setErrorMessage(null);
      try {
        const res = await voxTransport.invokeMcpTool('vox_workflow_drain', {
          target: targetId,
          project_id: activeProjectId,
          repository_id: activeRepoId,
        });
        if (!res || res.is_error) {
          setErrorMessage(extractMcpError(res?.result, `vox_workflow_drain failed for ${targetId}`));
          return;
        }
        setStatusMessage(`Drain requested for ${targetId}.`);
        await inspectWorkflow(targetId);
      } catch (err) {
        setErrorMessage(`workflow drain failed: ${sanitizeErrorForToast(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeProjectId, activeRepoId, inspectWorkflow],
  );

  useEffect(() => {
    const applyDeepLink = (target: OrchestrationDeepLinkTarget | null) => {
      if (!target || target.kind !== 'workflow') return;
      setTab('workflows');
      setWorkflowRef(target.entityId);
      setSelectedWorkflowId(target.entityId);
      autoListedRef.current = true;
      void listWorkflows();
      void inspectWorkflow(target.entityId);
    };
    applyDeepLink(consumeOrchestrationDeepLink('workflow'));
    const onDeepLink = (ev: Event) => {
      const detail = (ev as CustomEvent<OrchestrationDeepLinkTarget>).detail;
      if (detail?.kind === 'workflow') {
        applyDeepLink(consumeOrchestrationDeepLink('workflow') ?? detail);
      }
    };
    window.addEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
    return () => window.removeEventListener(ORCHESTRATION_DEEP_LINK_EVENT, onDeepLink);
  }, [inspectWorkflow, listWorkflows]);

  useEffect(() => {
    if (tab === 'workflows' && !autoListedRef.current && !busy) {
      autoListedRef.current = true;
      void listWorkflows();
    }
  }, [tab, busy, listWorkflows]);

  const activeInspection =
    inspectedWorkflow && inspectedWorkflow.workflow_id === selectedWorkflowId
      ? inspectedWorkflow
      : workflows.find((w) => w.workflow_id === selectedWorkflowId) ?? null;

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3" data-testid="flow-surface">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2">
        <div className="inline-flex items-center gap-1 rounded-lg border border-border-subtle bg-bg-elevated p-0.5">
          <button
            type="button"
            tabIndex={0}
            data-testid="flow-tab-workflows"
            aria-pressed={tab === 'workflows'}
            onClick={() => setTab('workflows')}
            className={`rounded-md px-3 py-1 font-display text-xs font-semibold ${
              tab === 'workflows' ? 'bg-brass/20 text-text-primary' : 'text-text-secondary hover:text-text-primary'
            }`}
          >
            Durable Workflows
          </button>
          <button
            type="button"
            tabIndex={0}
            data-testid="flow-tab-swimlanes"
            aria-pressed={tab === 'swimlanes'}
            onClick={() => setTab('swimlanes')}
            className={`rounded-md px-3 py-1 font-display text-xs font-semibold ${
              tab === 'swimlanes' ? 'bg-brass/20 text-text-primary' : 'text-text-secondary hover:text-text-primary'
            }`}
          >
            Sub-Agent Swimlanes
          </button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {scopeLabel && (
            <span
              data-testid="flow-scope-badge"
              title="Active project and repository context passed to typed workflow RPCs"
              className="inline-flex items-center gap-1.5 rounded-full border border-border-subtle bg-bg-elevated px-2.5 py-0.5 font-mono text-[11px] text-text-secondary"
            >
              <span className="size-1.5 rounded-full bg-brass" aria-hidden="true" />
              Scope: {scopeLabel}
            </span>
          )}
          <span className="font-mono text-[11px] text-text-muted">vox_workflow_list</span>
        </div>
      </div>

      {tab === 'swimlanes' ? (
        <ConciliumView
          initialFocus="swimlanes"
          legacyAgents={agents}
          selectedAgentId={selectedId}
          onSelectAgent={onSelect}
        />
      ) : (
        <div className="space-y-3 rounded-lg border border-border-subtle bg-bg-surface p-3" data-testid="durable-workflows-panel">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => void listWorkflows()}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              List Workflows
            </button>
            <input
              type="text"
              value={workflowRef}
              onChange={(e) => setWorkflowRef(e.target.value)}
              placeholder="workflow id"
              aria-label="Workflow id"
              className="h-7 rounded-md border border-border-subtle bg-bg-elevated px-2 font-mono text-xs text-text-primary"
            />
            <button
              type="button"
              disabled={busy || !workflowRef.trim()}
              onClick={() => void inspectWorkflow(workflowRef)}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              Inspect
            </button>
            <button
              type="button"
              disabled={busy || !workflowRef.trim()}
              onClick={() => void drainWorkflow(workflowRef)}
              className="rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs font-semibold text-text-primary hover:border-brass disabled:opacity-50"
            >
              Drain
            </button>
            <input
              type="text"
              value={signalName}
              onChange={(e) => setSignalName(e.target.value)}
              placeholder="signal name"
              aria-label="Workflow signal name"
              className="h-7 w-32 rounded-md border border-border-subtle bg-bg-elevated px-2 font-mono text-xs text-text-primary"
            />
            <button
              type="button"
              disabled={busy || !workflowRef.trim() || !signalName.trim()}
              onClick={() => void signalWorkflow(workflowRef, signalName)}
              className="rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-xs font-semibold text-text-primary hover:bg-brass/25 disabled:opacity-50"
            >
              Send Signal
            </button>
          </div>

          {errorMessage && (
            <div
              role="alert"
              data-testid="durable-workflows-error"
              className="rounded-md border border-(--color-status-fail)/40 bg-(--color-status-fail)/10 px-2.5 py-1.5 font-mono text-[11px] text-(--color-status-fail)"
            >
              {errorMessage}
            </div>
          )}

          <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
            <div className="space-y-1.5">
              <div className="font-display text-[11px] uppercase tracking-widest text-text-muted">
                Durable Workflows
              </div>
              {workflows.length === 0 ? (
                <div className="rounded-md border border-border-subtle bg-bg-base p-2.5 text-[11px] text-text-muted">
                  No durable workflows returned for this scope.
                </div>
              ) : (
                <ul className="flex flex-col gap-1.5">
                  {workflows.map((wf) => {
                    const isSelected = selectedWorkflowId === wf.workflow_id;
                    return (
                      <li key={wf.workflow_id} data-testid="workflow-list-row">
                        <button
                          type="button"
                          aria-pressed={isSelected}
                          onClick={() => void inspectWorkflow(wf.workflow_id)}
                          className={`flex w-full items-center justify-between gap-2 rounded-md border px-2.5 py-2 text-left transition-colors ${
                            isSelected
                              ? 'border-brass bg-brass/12 text-text-primary'
                              : 'border-border-subtle bg-bg-elevated text-text-secondary hover:border-brass/40 hover:text-text-primary'
                          }`}
                        >
                          <div className="min-w-0 flex-1">
                            <div className="truncate font-mono text-xs text-text-primary">
                              {wf.name ?? wf.workflow_id}
                            </div>
                            <div className="truncate font-mono text-[11px] text-text-muted">
                              {wf.workflow_id}
                              {wf.drain_state ? ` · drain: ${wf.drain_state}` : ''}
                            </div>
                          </div>
                          <div className="flex shrink-0 items-center gap-2 font-mono text-[11px]">
                            {typeof wf.completed_steps === 'number' && typeof wf.total_steps === 'number' && (
                              <span className="text-text-muted">
                                {wf.completed_steps}/{wf.total_steps}
                              </span>
                            )}
                            <span className="rounded border border-border-subtle bg-bg-base px-1.5 py-0.5 text-text-primary">
                              {wf.status}
                            </span>
                          </div>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )}
            </div>

            <section
              data-testid="workflow-step-inspector"
              aria-label="Workflow step progress inspector"
              className="space-y-2 rounded-md border border-border-subtle bg-bg-base p-2.5"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-display text-[11px] uppercase tracking-widest text-text-muted">
                  Step Progress Inspector
                </span>
                {activeInspection && (
                  <span className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] text-text-primary">
                    {activeInspection.status}
                  </span>
                )}
              </div>
              {activeInspection ? (
                <div className="space-y-2">
                  <div className="font-mono text-[11px] text-text-secondary break-all">
                    {activeInspection.name ? `${activeInspection.name} · ` : ''}
                    {activeInspection.workflow_id}
                  </div>
                  {(activeInspection.project_id || activeInspection.repository_id) && (
                    <div className="font-mono text-[11px] text-text-muted">
                      {[activeInspection.project_id, activeInspection.repository_id]
                        .filter(Boolean)
                        .join(' · ')}
                    </div>
                  )}
                  {Array.isArray(activeInspection.steps) && activeInspection.steps.length > 0 ? (
                    <ol className="flex flex-col gap-1">
                      {activeInspection.steps.map((step, idx) => (
                        <li
                          key={step.step_id ?? `${idx}-${step.name ?? 'step'}`}
                          className="rounded border border-border-subtle bg-bg-surface px-2 py-1 text-[11px]"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="font-mono text-text-primary">
                              {`${idx + 1}. ${step.name ?? step.step_id ?? 'Step'}`}
                            </span>
                            <span className="font-mono text-text-secondary">{step.status}</span>
                          </div>
                          {typeof step.duration_ms === 'number' && (
                            <div className="font-mono text-[11px] text-text-muted">
                              {step.duration_ms}ms
                            </div>
                          )}
                          {step.error && (
                            <div className="font-mono text-[11px] text-(--color-status-fail) break-all">
                              {step.error}
                            </div>
                          )}
                        </li>
                      ))}
                    </ol>
                  ) : (
                    <p className="text-[11px] text-text-muted">
                      No step progress records emitted for this workflow yet.
                    </p>
                  )}
                </div>
              ) : (
                <p className="text-[11px] text-text-muted">
                  Select a workflow row or enter an ID to inspect step progress.
                </p>
              )}
            </section>
          </div>

          {statusMessage && (
            <div
              data-testid="durable-workflows-output"
              className="font-mono text-[11px] text-text-muted"
            >
              {statusMessage}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
