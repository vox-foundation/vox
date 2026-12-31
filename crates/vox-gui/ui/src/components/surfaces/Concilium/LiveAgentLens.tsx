import React, { useEffect, useState } from 'react';
import type {
  ComputeTier,
  ConciliumAgentLane,
  ConciliumPilotActionInput,
} from '../../../types/concilium';
import type { Agent } from '../../../types/dashboard';
import { sanitizeErrorForToast } from '../../../lib/backendGuard';
import { useProjectTabs } from '../../project-tabs/ProjectTabContext';
import { controlSubAgent } from '../SubAgents/subAgentClient';
import { VoxSelect, type VoxSelectOption } from '../../ui/Select';
import { Icon } from '../../ui/Icons';

export interface LiveAgentLensProps {
  lane: ConciliumAgentLane | null;
  legacyAgent?: Agent | null;
  lastActionReceipt?: string | null;
  onPilotAction: (input: ConciliumPilotActionInput) => Promise<void> | void;
  delegatedPrompt?: string | null;
  repositoryId?: string | null;
  worktreePath?: string | null;
  branch?: string | null;
  toolCalls?: string[];
  modifiedFiles?: string[];
  children?: React.ReactNode;
}

function parseModifiedFilesFromDiff(diffText: string | null): string[] {
  if (!diffText) return [];
  const files = new Set<string>();
  for (const line of diffText.split('\n')) {
    const m = /^diff --git a\/(.+?) b\/(.+)$/.exec(line.trim());
    if (m && m[2]) files.add(m[2]);
  }
  return [...files];
}

const COMPUTE_TIER_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'cloud_bandit', label: 'Cloud Bandit (Frontier Router)' },
  { value: 'local_mens_gpu', label: 'Local MENS GPU (Warm KV)' },
  { value: 'populi_quic_peer', label: 'Populi QUIC Peer (iroh Mesh)' },
  { value: 'inline_cpu', label: 'Inline CPU Sandbox' },
];

export function LiveAgentLens({
  lane,
  legacyAgent,
  lastActionReceipt,
  onPilotAction,
  delegatedPrompt,
  repositoryId,
  worktreePath,
  branch,
  toolCalls,
  modifiedFiles,
  children,
}: LiveAgentLensProps) {
  const { activeProjectId, activeRepoBinding } = useProjectTabs();
  const activeRepoId = activeRepoBinding?.repository_id ?? null;
  const [steerDirective, setSteerDirective] = useState('');
  const [controlBusy, setControlBusy] = useState<string | null>(null);
  const [controlError, setControlError] = useState<string | null>(null);
  const [diffPreview, setDiffPreview] = useState<string | null>(null);
  const laneAgentId = lane?.agent_id ?? null;

  useEffect(() => {
    setSteerDirective('');
    setControlError(null);
    setDiffPreview(null);
    setControlBusy(null);
  }, [laneAgentId]);

  const handleSubAgentControl = async (action: 'pause' | 'resume' | 'cancel' | 'diff') => {
    if (!lane) return;
    setControlBusy(action);
    setControlError(null);
    try {
      const payload = await controlSubAgent({
        agent_id: lane.agent_id,
        action,
        project_id: activeProjectId ?? null,
        repository_id: activeRepoId,
      });
      if (action === 'diff') {
        const formatted =
          typeof payload === 'string'
            ? payload
            : payload == null
              ? 'No diff output returned.'
              : JSON.stringify(payload, null, 2);
        setDiffPreview(formatted);
      }
    } catch (err) {
      setControlError(sanitizeErrorForToast(err));
    } finally {
      setControlBusy(null);
    }
  };

  if (!lane) {
    return (
      <aside
        data-slot="concilium-agent-lens"
        data-testid="concilium-agent-lens"
        aria-label="Live Agent Lens inspector"
        className="flex flex-1 flex-col gap-3 rounded-xl border border-border-strong bg-bg-surface p-3.5 text-text-secondary"
      >
        <p className="font-mono text-xs text-text-muted">
          Select a worker swimlane to inspect live W3C traceparent spans and pilot controls.
        </p>
      </aside>
    );
  }

  const laneMeta = lane as (ConciliumAgentLane & {
    prompt?: string | null;
    repository_id?: string | null;
    worktree_path?: string | null;
    branch?: string | null;
    tool_calls?: string[];
    modified_files?: string[];
  });
  const resolvedPrompt = delegatedPrompt ?? laneMeta.prompt ?? null;
  const resolvedRepoId = repositoryId ?? laneMeta.repository_id ?? activeRepoId ?? null;
  const resolvedWorktreePath = worktreePath ?? laneMeta.worktree_path ?? null;
  const resolvedBranch = branch ?? laneMeta.branch ?? null;
  const resolvedToolCalls =
    toolCalls && toolCalls.length > 0
      ? toolCalls
      : Array.isArray(laneMeta.tool_calls) && laneMeta.tool_calls.length > 0
        ? laneMeta.tool_calls
        : lane.spans
            .filter((s) => s.kind === 'tool_call' || s.kind === 'writing')
            .map((s) => `${s.label}${s.detail ? ` · ${s.detail}` : ''} (${s.duration_ms}ms)`);
  const parsedDiffFiles = parseModifiedFilesFromDiff(diffPreview);
  const resolvedModifiedFiles =
    modifiedFiles && modifiedFiles.length > 0
      ? modifiedFiles
      : Array.isArray(laneMeta.modified_files) && laneMeta.modified_files.length > 0
        ? laneMeta.modified_files
        : parsedDiffFiles;

  const tokenRatio =
    lane.max_tokens > 0 ? Math.min(100, Math.round((lane.used_tokens / lane.max_tokens) * 100)) : 0;

  const handleSteerClick = () => {
    const directive =
      steerDirective.trim() || `Prioritize current slice on ${lane.file_lock_prefix ?? 'workspace'}`;
    void onPilotAction({
      action: 'steer_agent',
      agent_id: lane.agent_id,
      channel: '#main',
      directive,
    });
    setSteerDirective('');
  };

  return (
    <aside
      data-slot="concilium-agent-lens"
      data-testid="concilium-agent-lens"
      aria-label="Live Agent Lens inspector"
      className="flex flex-1 flex-col gap-3 rounded-xl border border-border-strong bg-bg-surface p-3.5 text-text-primary shadow-sm"
    >
      <div className="flex flex-wrap items-start justify-between gap-2 border-b border-border-subtle pb-2.5">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <span className="rounded-md border border-brass/45 bg-brass/15 px-1.5 py-0.5 font-display text-[11px] font-bold uppercase tracking-widest text-text-primary">
              LIVE AGENT LENS
            </span>
            <h3 className="truncate font-mono text-sm font-bold text-text-primary">
              {lane.roster_name}
            </h3>
            <span className="font-mono text-[11px] text-text-muted">({lane.agent_id})</span>
          </div>
          <p className="mt-1 font-mono text-[11px] text-text-secondary">{lane.current_action}</p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 font-mono text-[11px]">
          <span className="rounded border border-border-strong bg-bg-elevated px-2 py-0.5 uppercase text-text-primary">
            {lane.status}
          </span>
          <span className="rounded border border-[var(--color-status-pass)]/45 bg-[var(--color-status-pass)]/12 px-2 py-0.5 text-text-primary">
            {lane.tok_per_sec} tok/s
          </span>
        </div>
      </div>

      <div className="grid grid-cols-2 gap-2 font-mono text-[11px] sm:grid-cols-4">
        <div className="rounded-lg border border-border-subtle bg-bg-elevated p-2">
          <div className="text-[11px] uppercase text-text-muted">Model &amp; Node</div>
          <div className="mt-0.5 truncate font-bold text-text-primary">{lane.model_id}</div>
          <div className="truncate text-[11px] text-text-muted">{lane.node_id}</div>
        </div>
        <div className="rounded-lg border border-border-subtle bg-bg-elevated p-2">
          <div className="text-[11px] uppercase text-text-muted">Workspace &amp; Lock</div>
          <div className="mt-0.5 font-bold text-text-primary">jj {lane.workspace_mode}</div>
          <div className="truncate text-[11px] text-text-secondary">
            {lane.file_lock_prefix ?? 'no exclusive lock'}
          </div>
        </div>
        <div className="rounded-lg border border-border-subtle bg-bg-elevated p-2">
          <div className="text-[11px] uppercase text-text-muted">Token Window</div>
          <div className="mt-0.5 font-bold text-text-primary">
            {lane.used_tokens.toLocaleString()} / {lane.max_tokens.toLocaleString()}
          </div>
          <div className="text-[11px] text-text-secondary">{tokenRatio}% utilized</div>
        </div>
        <div className="rounded-lg border border-border-subtle bg-bg-elevated p-2">
          <div className="text-[11px] uppercase text-text-muted">KV-Cache Prefix</div>
          <div className="mt-0.5 font-bold text-text-primary">
            {lane.kv_cache_hit_pct != null ? `${lane.kv_cache_hit_pct}% warm` : 'N/A'}
          </div>
          <div className="text-[11px] text-text-muted">
            {lane.parked_since_seq != null ? `Parked #seq-${lane.parked_since_seq}` : 'Active stream'}
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-2 rounded-lg border border-border-subtle bg-bg-elevated p-2.5 font-mono text-[11px] sm:grid-cols-2">
        <div className="min-w-0">
          <div className="text-[11px] uppercase text-text-muted">Repository</div>
          <div data-testid="live-agent-lens-repo" className="truncate font-bold text-text-primary">
            {resolvedRepoId ?? 'unbound'}
          </div>
        </div>
        <div className="min-w-0">
          <div className="text-[11px] uppercase text-text-muted">Worktree &amp; Branch</div>
          <div data-testid="live-agent-lens-worktree" className="break-all text-text-primary">
            {resolvedWorktreePath ?? 'no isolated worktree'}
            {resolvedBranch ? ` (${resolvedBranch})` : ''}
          </div>
        </div>
        <div className="sm:col-span-2">
          <div className="text-[11px] uppercase text-text-muted">Delegated Prompt</div>
          <div data-testid="live-agent-lens-prompt" className="mt-0.5 whitespace-pre-wrap break-words text-text-secondary">
            {resolvedPrompt ?? 'No delegated prompt captured.'}
          </div>
        </div>
        <div>
          <div className="text-[11px] uppercase text-text-muted">Live Tool-Call Stream</div>
          {resolvedToolCalls.length === 0 ? (
            <div data-testid="live-agent-lens-tool-calls" className="text-text-muted">
              No tool calls recorded yet.
            </div>
          ) : (
            <ul data-testid="live-agent-lens-tool-calls" className="mt-0.5 space-y-0.5 text-text-primary">
              {resolvedToolCalls.slice(-8).map((entry, idx) => (
                <li key={`${lane.agent_id}-tc-${idx}`} className="truncate">
                  {entry}
                </li>
              ))}
            </ul>
          )}
        </div>
        <div>
          <div className="text-[11px] uppercase text-text-muted">Modified Files</div>
          {resolvedModifiedFiles.length === 0 ? (
            <div data-testid="live-agent-lens-modified-files" className="text-text-muted">
              No modified files reported.
            </div>
          ) : (
            <ul data-testid="live-agent-lens-modified-files" className="mt-0.5 space-y-0.5 text-text-primary">
              {resolvedModifiedFiles.slice(0, 12).map((filePath) => (
                <li key={filePath} className="truncate">
                  {filePath}
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>

      {legacyAgent && (
        <div className="rounded-lg border border-border-subtle bg-bg-elevated p-2.5 font-mono text-[11px]">
          <div className="grid grid-cols-4 gap-2">
            <div>
              <div className="text-[11px] uppercase text-text-muted">Cost</div>
              <div className="font-bold text-text-primary">${(legacyAgent.cost ?? 0).toFixed(2)}</div>
            </div>
            <div>
              <div className="text-[11px] uppercase text-text-muted">Budget</div>
              <div className="font-bold text-text-primary">
                {legacyAgent.budget != null ? `$${legacyAgent.budget.toFixed(2)}` : '—'}
              </div>
            </div>
            <div>
              <div className="text-[11px] uppercase text-text-muted">ETA</div>
              <div className="font-bold text-text-primary">{legacyAgent.eta}</div>
            </div>
            <div>
              <div className="text-[11px] uppercase text-text-muted">Skill</div>
              <div className="font-bold text-text-primary">{legacyAgent.skill ?? '—'}</div>
            </div>
          </div>
          <div className="mt-2">
            <div className="flex items-center justify-between text-[11px] uppercase text-text-muted">
              <span>Progress</span>
              <span data-testid="agent-inspector-progress" className="font-bold text-text-primary">
                {legacyAgent.progress != null
                  ? `${Math.max(0, Math.min(100, Math.round(legacyAgent.progress * 100)))}%`
                  : '…'}
              </span>
            </div>
            {legacyAgent.progress != null && (() => {
              const pct = Math.max(0, Math.min(100, Math.round(legacyAgent.progress * 100)));
              return (
                <div
                  role="progressbar"
                  aria-label={`${lane.roster_name} progress`}
                  aria-valuenow={pct}
                  aria-valuemin={0}
                  aria-valuemax={100}
                  className="mt-1 h-1.5 overflow-hidden rounded-full bg-overlay-subtle"
                >
                  <div className="h-full bg-brass" style={{ width: `${pct}%` }} />
                </div>
              );
            })()}
          </div>
        </div>
      )}

      <div
        data-slot="concilium-pilot-controls"
        className="space-y-2.5 rounded-lg border border-border-subtle bg-bg-elevated p-2.5"
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-display text-[11px] font-bold uppercase tracking-widest text-text-primary">
            Operator Pilot Controls (4 Actions)
          </span>
          {lastActionReceipt && (
            <span
              data-testid="concilium-pilot-receipt"
              className="rounded border border-[var(--color-status-pass)]/45 bg-[var(--color-status-pass)]/12 px-2 py-0.5 font-mono text-[11px] text-text-primary"
            >
              {lastActionReceipt}
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-stretch gap-2">
          <button
            type="button"
            tabIndex={0}
            data-slot="button"
            data-testid="pilot-park-agent"
            onClick={() =>
              void onPilotAction({
                action: 'park_agent',
                agent_id: lane.agent_id,
              })
            }
            className="inline-flex min-w-0 flex-1 basis-[130px] items-center justify-center gap-1.5 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1.5 text-center font-display text-[11px] font-bold uppercase tracking-wider leading-tight text-text-primary hover:border-brass whitespace-normal"
          >
            <Icon.pause className="size-3 shrink-0 text-text-secondary" aria-hidden="true" />
            <span>Park (0 tok/s)</span>
          </button>

          <button
            type="button"
            tabIndex={0}
            data-slot="button"
            data-testid="pilot-fork-agent"
            onClick={() =>
              void onPilotAction({
                action: 'fork_agent',
                agent_id: lane.agent_id,
                fork_name: `${lane.roster_name.replace(/^@/, '')}-fork`,
                workspace_mode: 'share',
              })
            }
            className="inline-flex min-w-0 flex-1 basis-[170px] items-center justify-center gap-1.5 rounded-md border border-[var(--color-status-pass)]/50 bg-[var(--color-status-pass)]/15 px-2.5 py-1.5 text-center font-display text-[11px] font-bold uppercase tracking-wider leading-tight text-text-primary hover:border-[var(--color-status-pass)] whitespace-normal"
          >
            <Icon.branch className="size-3 shrink-0 text-[var(--color-status-pass)]" aria-hidden="true" />
            <span>Fork Warm Context (jj share)</span>
          </button>

          <div className="flex min-w-0 flex-1 basis-[170px] items-center gap-1.5">
            <VoxSelect
              aria-label="Swap Compute Tier"
              data-testid="pilot-swap-compute-select"
              value={lane.compute_tier}
              options={COMPUTE_TIER_OPTIONS}
              size="xs"
              onValueChange={(nextTier) =>
                void onPilotAction({
                  action: 'swap_agent_compute',
                  agent_id: lane.agent_id,
                  target_tier: nextTier as ComputeTier,
                })
              }
              className="w-full border-border-strong bg-bg-surface font-display text-[11px] text-text-primary"
            />
          </div>
        </div>

        <div className="flex items-center gap-2">
          <input
            type="text"
            data-slot="input"
            data-testid="pilot-steer-input"
            aria-label={`Steer @${lane.roster_name.replace(/^@/, '')}`}
            value={steerDirective}
            onChange={(e) => setSteerDirective(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                handleSteerClick();
              }
            }}
            placeholder={`Steer @${lane.roster_name.replace(/^@/, '')} directive...`}
            className="min-w-0 flex-1 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1 font-mono text-[11px] text-text-primary placeholder:text-text-muted focus:border-brass focus:outline-hidden"
          />
          <button
            type="button"
            tabIndex={0}
            data-slot="button"
            data-testid="pilot-steer-agent"
            onClick={handleSteerClick}
            className="inline-flex shrink-0 items-center gap-1.5 rounded-md border border-brass/60 bg-brass/20 px-2.5 py-1 font-display text-[11px] font-bold uppercase tracking-wider text-text-primary hover:bg-brass/30"
          >
            <Icon.send className="size-3" aria-hidden="true" />
            <span>Steer @agent</span>
          </button>
        </div>
        <div className="flex flex-wrap items-center gap-2 border-t border-border-subtle pt-2">
          <button
            type="button"
            tabIndex={0}
            data-testid="subagent-control-pause"
            disabled={controlBusy !== null}
            onClick={() => void handleSubAgentControl('pause')}
            className="inline-flex items-center gap-1 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1 font-mono text-[11px] text-text-primary hover:border-brass disabled:opacity-50"
          >
            <Icon.pause className="size-3" aria-hidden="true" />
            <span>Pause</span>
          </button>
          <button
            type="button"
            tabIndex={0}
            data-testid="subagent-control-resume"
            disabled={controlBusy !== null}
            onClick={() => void handleSubAgentControl('resume')}
            className="inline-flex items-center gap-1 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1 font-mono text-[11px] text-text-primary hover:border-(--color-status-pass) disabled:opacity-50"
          >
            <Icon.play className="size-3" aria-hidden="true" />
            <span>Resume</span>
          </button>
          <button
            type="button"
            tabIndex={0}
            data-testid="subagent-control-cancel"
            disabled={controlBusy !== null}
            onClick={() => void handleSubAgentControl('cancel')}
            className="inline-flex items-center gap-1 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1 font-mono text-[11px] text-text-primary hover:border-(--color-status-fail) disabled:opacity-50"
          >
            <Icon.x className="size-3" aria-hidden="true" />
            <span>Cancel</span>
          </button>
          <button
            type="button"
            tabIndex={0}
            data-testid="subagent-control-diff"
            disabled={controlBusy !== null}
            onClick={() => void handleSubAgentControl('diff')}
            className="inline-flex items-center gap-1 rounded-md border border-border-strong bg-bg-surface px-2.5 py-1 font-mono text-[11px] text-text-primary hover:border-brass disabled:opacity-50"
          >
            <Icon.file className="size-3" aria-hidden="true" />
            <span>{controlBusy === 'diff' ? 'Loading Diff...' : 'Inspect Diff'}</span>
          </button>
        </div>

        {controlError && (
          <div
            role="alert"
            data-testid="subagent-control-error"
            className="rounded border border-(--color-status-fail)/35 bg-(--color-status-fail)/10 px-2 py-1 font-mono text-[11px] text-(--color-status-fail)"
          >
            {controlError}
          </div>
        )}

        {diffPreview != null && (
          <div className="rounded border border-border-subtle bg-bg-base p-2">
            <div className="mb-1 flex items-center justify-between gap-2">
              <span className="font-mono text-[11px] uppercase tracking-wider text-text-muted">
                Sub-Agent Diff Preview
              </span>
              <button
                type="button"
                tabIndex={0}
                onClick={() => setDiffPreview(null)}
                className="font-mono text-[11px] text-text-muted hover:text-text-primary"
              >
                Dismiss
              </button>
            </div>
            <pre
              data-testid="subagent-diff-preview"
              className="max-h-48 overflow-auto rounded bg-bg-elevated p-2 font-mono text-[11px] text-text-primary"
            >
              {diffPreview}
            </pre>
          </div>
        )}
      </div>

      {children && (
        <div className="border-t border-border-subtle pt-2.5 font-mono text-xs">{children}</div>
      )}
    </aside>
  );
}
