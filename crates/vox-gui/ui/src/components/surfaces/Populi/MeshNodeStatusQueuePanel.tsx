import React, { useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowDownToLine,
  Box,
  Pause,
  Play,
  ShieldAlert,
  Trash2,
} from 'lucide-react';
import { cn } from '../../../lib/cn';
import type { PitySchedulerStatusDto } from '../../../transport/projectTabsRpc';
import { PitySchedulerTelemetryStrip } from '../../project-tabs/PitySchedulerTelemetryStrip';
import { WhatWhyTooltip } from '../../project-tabs/WhatWhyTooltip';
import type { MeshDensityMode } from './MeshPoolFilterBar';

export type MeshLifecycleAction =
  | 'pause'
  | 'resume'
  | 'drain'
  | 'quarantine'
  | 'unquarantine'
  | 'remove';

export interface MeshStatusNodeCardData {
  id: string;
  label: string;
  pool: 'local' | 'lan' | 'tailscale' | 'cloud';
  status: 'active' | 'paused' | 'draining' | 'degraded' | 'offline' | 'quarantined';
  isLocalHost?: boolean;
  cpuPct?: number | null;
  vramUsedGb?: number | null;
  vramTotalGb?: number | null;
  memoryFreeGb?: number | null;
  diskFreeGb?: number | null;
  packetLossPct?: number | null;
  rttMs?: number | null;
  loadedModels?: string[];
  healthWarnings?: string[];
}

export interface MeshNodeStatusQueuePanelProps {
  nodes: MeshStatusNodeCardData[];
  density: MeshDensityMode;
  busyNodeId?: string | null;
  pityStatus: PitySchedulerStatusDto | null;
  activeProjectId?: string | null;
  onLifecycleAction: (nodeId: string, action: MeshLifecycleAction) => void;
  onSelectNode?: (nodeId: string) => void;
  className?: string;
}

const SELF_NODE_GUARD_REASON =
  'Self-node guard: the local host cannot be paused, drained, or removed from this panel.';

const POOL_LABELS: Record<MeshStatusNodeCardData['pool'], string> = {
  local: 'Local',
  lan: 'LAN',
  tailscale: 'Tailscale',
  cloud: 'Cloud',
};

const STATUS_BADGE_CLASSES: Record<MeshStatusNodeCardData['status'], string> = {
  active: 'border-success/40 bg-success/10 text-success',
  paused: 'border-warning/40 bg-warning/10 text-warning',
  draining: 'border-brass/40 bg-brass/10 text-brass',
  degraded: 'border-warning/40 bg-warning/10 text-warning',
  offline: 'border-border-subtle bg-bg-elevated text-text-muted',
  quarantined: 'border-danger/40 bg-danger/10 text-danger',
};

function formatPct(value?: number | null): string {
  if (value == null || !Number.isFinite(value)) return '—';
  return `${Math.round(value)}%`;
}

function formatGb(value?: number | null): string {
  if (value == null || !Number.isFinite(value)) return '—';
  return `${value.toFixed(1)} GB`;
}

function formatVram(used?: number | null, total?: number | null): string {
  const hasUsed = used != null && Number.isFinite(used);
  const hasTotal = total != null && Number.isFinite(total);
  if (!hasUsed && !hasTotal) return '—';
  if (hasUsed && hasTotal) return `${used.toFixed(1)} / ${total.toFixed(1)} GB`;
  if (hasTotal) return `— / ${total.toFixed(1)} GB`;
  return `${used!.toFixed(1)} GB`;
}

function formatMs(value?: number | null): string {
  if (value == null || !Number.isFinite(value)) return '—';
  return `${Math.round(value)} ms`;
}

interface NodeActionButtonsProps {
  node: MeshStatusNodeCardData;
  busy: boolean;
  compact?: boolean;
  confirmingRemove: boolean;
  onRequestRemove: (nodeId: string) => void;
  onCancelRemove: () => void;
  onLifecycleAction: (nodeId: string, action: MeshLifecycleAction) => void;
}

function NodeActionButtons({
  node,
  busy,
  compact = false,
  confirmingRemove,
  onRequestRemove,
  onCancelRemove,
  onLifecycleAction,
}: NodeActionButtonsProps) {
  const isSelf = node.isLocalHost === true;
  const disabled = isSelf || busy;
  const isResumable =
    node.status === 'paused' || node.status === 'draining' || node.status === 'quarantined';
  const isQuarantined = node.status === 'quarantined';
  const toggleAction: MeshLifecycleAction = isResumable ? 'resume' : 'pause';
  const toggleLabel = isResumable ? 'Resume' : 'Pause';
  const quarantineAction: MeshLifecycleAction = isQuarantined ? 'unquarantine' : 'quarantine';
  const quarantineLabel = isQuarantined ? 'Unquarantine' : 'Quarantine';
  const disabledTitle = isSelf
    ? SELF_NODE_GUARD_REASON
    : busy
      ? 'Action in progress for this node.'
      : undefined;

  const btnBase = cn(
    'inline-flex items-center justify-center gap-1 rounded-md border border-border-subtle bg-bg-elevated font-medium text-text-secondary transition-colors',
    'hover:border-border-strong hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
    'disabled:cursor-not-allowed disabled:opacity-50',
    compact ? 'h-7 w-7 px-0 text-[11px]' : 'h-7 px-2.5 text-[11px]',
  );

  if (confirmingRemove && !disabled) {
    return (
      <div className="flex items-center gap-1">
        <button
          type="button"
          data-testid={`mesh-node-${node.id}-confirm-remove`}
          onClick={() => {
            onCancelRemove();
            onLifecycleAction(node.id, 'remove');
          }}
          className="inline-flex h-7 items-center gap-1 rounded-md border border-danger/60 bg-danger/15 px-2 text-[11px] font-semibold text-danger transition-colors hover:bg-danger/25 focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
        >
          <Trash2 className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
          <span>Confirm Remove</span>
        </button>
        <button
          type="button"
          data-testid={`mesh-node-${node.id}-cancel-remove`}
          onClick={onCancelRemove}
          className="inline-flex h-7 items-center rounded-md border border-border-subtle bg-bg-elevated px-2 text-[11px] font-medium text-text-secondary transition-colors hover:border-border-strong hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
        >
          Cancel
        </button>
      </div>
    );
  }

  return (
    <div className={cn('flex items-center', compact ? 'gap-1' : 'flex-wrap gap-1.5')}>
      <button
        type="button"
        disabled={disabled}
        aria-disabled={disabled}
        title={disabledTitle ?? `${toggleLabel} ${node.label}`}
        data-testid={`mesh-node-${node.id}-${toggleAction}`}
        onClick={() => onLifecycleAction(node.id, toggleAction)}
        className={btnBase}
      >
        {isResumable ? (
          <Play className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        ) : (
          <Pause className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        )}
        <span className={compact ? 'sr-only' : undefined}>{toggleLabel}</span>
      </button>

      <button
        type="button"
        disabled={disabled}
        aria-disabled={disabled}
        title={disabledTitle ?? `Drain ${node.label}`}
        data-testid={`mesh-node-${node.id}-drain`}
        onClick={() => onLifecycleAction(node.id, 'drain')}
        className={btnBase}
      >
        <ArrowDownToLine className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        <span className={compact ? 'sr-only' : undefined}>Drain</span>
      </button>

      <button
        type="button"
        disabled={disabled}
        aria-disabled={disabled}
        title={disabledTitle ?? `${quarantineLabel} ${node.label}`}
        data-testid={`mesh-node-${node.id}-${quarantineAction}`}
        onClick={() => onLifecycleAction(node.id, quarantineAction)}
        className={cn(
          btnBase,
          !disabled && isQuarantined
            ? 'border-warning/50 bg-warning/10 text-warning'
            : !disabled && 'hover:border-warning/50 hover:bg-warning/10 hover:text-warning',
        )}
      >
        <ShieldAlert className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        <span className={compact ? 'sr-only' : undefined}>{quarantineLabel}</span>
      </button>

      <button
        type="button"
        disabled={disabled}
        aria-disabled={disabled}
        title={disabledTitle ?? `Remove ${node.label}`}
        data-testid={`mesh-node-${node.id}-remove`}
        onClick={() => onRequestRemove(node.id)}
        className={cn(
          btnBase,
          !disabled && 'hover:border-danger/50 hover:bg-danger/10 hover:text-danger',
        )}
      >
        <Trash2 className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
        <span className={compact ? 'sr-only' : undefined}>Remove</span>
      </button>

      {isSelf && !compact && (
        <WhatWhyTooltip
          term="Self-node guard"
          what="Pause, drain, quarantine, and remove controls are disabled for the local host machine."
          why="Prevents accidentally disconnecting the control plane or stranding active local sessions."
        />
      )}
    </div>
  );
}

/**
 * Displays Mesh / Populi node status cards (detailed) or dense rows (compact) with
 * unprobed-safe telemetry, self-node lifecycle guards, and a live 1s pity-timer queue ticker.
 */
export function MeshNodeStatusQueuePanel({
  nodes,
  density,
  busyNodeId = null,
  pityStatus,
  activeProjectId = null,
  onLifecycleAction,
  onSelectNode,
  className,
}: MeshNodeStatusQueuePanelProps) {
  const [elapsedTickMs, setElapsedTickMs] = useState(0);
  const [confirmingRemoveId, setConfirmingRemoveId] = useState<string | null>(null);
  const hasQueueEntries = (pityStatus?.entries.length ?? 0) > 0;

  useEffect(() => {
    if (!confirmingRemoveId) return;
    const id = window.setTimeout(() => setConfirmingRemoveId(null), 4000);
    return () => window.clearTimeout(id);
  }, [confirmingRemoveId]);

  useEffect(() => {
    setElapsedTickMs(0);
  }, [pityStatus]);

  useEffect(() => {
    if (!hasQueueEntries) return;
    const id = window.setInterval(() => {
      setElapsedTickMs((prev) => prev + 1000);
    }, 1000);
    return () => {
      window.clearInterval(id);
    };
  }, [hasQueueEntries, pityStatus]);

  const livePityStatus = useMemo<PitySchedulerStatusDto | null>(() => {
    if (!pityStatus || pityStatus.entries.length === 0 || elapsedTickMs === 0) {
      return pityStatus;
    }
    return {
      ...pityStatus,
      entries: pityStatus.entries.map((entry) => {
        const nextWaitMs = entry.breakdown.wait_ms + elapsedTickMs;
        const nextCeilingMs = Math.max(0, entry.breakdown.ceiling_remaining_ms - elapsedTickMs);
        return {
          ...entry,
          breakdown: {
            ...entry.breakdown,
            wait_ms: nextWaitMs,
            ceiling_remaining_ms: nextCeilingMs,
            ceiling_override: entry.breakdown.ceiling_override || nextCeilingMs <= 0,
          },
        };
      }),
    };
  }, [pityStatus, elapsedTickMs]);

  return (
    <div className={cn('space-y-2.5', className)} data-testid="mesh-node-status-queue-panel">
      {nodes.length === 0 ? (
        <div className="vox-marble-tablet rounded-lg border border-border-subtle bg-bg-surface p-3 text-center text-xs text-text-muted">
          No mesh nodes match the current filters.
        </div>
      ) : density === 'compact' ? (
        <div
          className="vox-marble-tablet overflow-x-auto rounded-lg border border-border-subtle bg-bg-surface"
          data-testid="mesh-nodes-compact-list"
        >
          <table className="w-full border-collapse text-left text-xs">
            <thead>
              <tr className="border-b border-border-subtle bg-bg-elevated/60 text-[11px] font-medium text-text-muted">
                <th className="px-2.5 py-1.5">Node</th>
                <th className="px-2 py-1.5">Status / Telemetry</th>
                <th className="px-2.5 py-1.5 text-right">Actions</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border-subtle">
              {nodes.map((node) => {
                const isBusy = busyNodeId != null && busyNodeId === node.id;
                const warningCount = node.healthWarnings?.length ?? 0;
                return (
                  <tr
                    key={node.id}
                    data-testid={`mesh-node-row-${node.id}`}
                    className="transition-colors hover:bg-bg-elevated/40"
                  >
                    <td className="px-2.5 py-1.5">
                      <div className="min-w-0 space-y-0.5">
                        <div className="flex flex-wrap items-center gap-1">
                          {onSelectNode ? (
                            <button
                              type="button"
                              onClick={() => onSelectNode(node.id)}
                              className="truncate font-medium text-text-primary hover:text-brass focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                            >
                              {node.label}
                            </button>
                          ) : (
                            <span className="truncate font-medium text-text-primary">{node.label}</span>
                          )}
                          {node.isLocalHost && (
                            <span className="rounded border border-border-subtle bg-bg-elevated px-1 py-0.5 text-[11px] leading-none text-text-muted">
                              Host
                            </span>
                          )}
                          {warningCount > 0 && (
                            <span
                              title={node.healthWarnings!.join(' | ')}
                              className="inline-flex items-center gap-0.5 rounded border border-warning/40 bg-warning/10 px-1 py-0.5 text-[11px] leading-none text-warning"
                            >
                              <AlertTriangle className="size-3 shrink-0" aria-hidden="true" />
                              <span>{warningCount}</span>
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] leading-tight text-text-muted">
                          {POOL_LABELS[node.pool]}
                        </div>
                      </div>
                    </td>
                    <td className="px-2 py-1.5">
                      <div className="space-y-0.5">
                        <span
                          className={cn(
                            'inline-flex rounded border px-1.5 py-0.5 text-[11px] font-medium capitalize leading-none',
                            STATUS_BADGE_CLASSES[node.status],
                          )}
                        >
                          {node.status}
                        </span>
                        <div className="font-mono text-[11px] leading-tight text-text-primary">
                          {formatVram(node.vramUsedGb, node.vramTotalGb)} · {formatMs(node.rttMs)}
                        </div>
                      </div>
                    </td>
                    <td className="px-2.5 py-1.5">
                      <div className="flex justify-end">
                        <NodeActionButtons
                          node={node}
                          busy={isBusy}
                          compact
                          confirmingRemove={confirmingRemoveId === node.id}
                          onRequestRemove={setConfirmingRemoveId}
                          onCancelRemove={() => setConfirmingRemoveId(null)}
                          onLifecycleAction={onLifecycleAction}
                        />
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : (
        <div
          className="grid grid-cols-1 gap-2"
          data-testid="mesh-nodes-detailed-grid"
        >
          {nodes.map((node) => {
            const isBusy = busyNodeId != null && busyNodeId === node.id;
            const metrics: Array<{ label: string; value: string; unprobed: boolean }> = [
              { label: 'CPU', value: formatPct(node.cpuPct), unprobed: node.cpuPct == null },
              {
                label: 'VRAM',
                value: formatVram(node.vramUsedGb, node.vramTotalGb),
                unprobed: node.vramUsedGb == null && node.vramTotalGb == null,
              },
              {
                label: 'RAM',
                value: formatGb(node.memoryFreeGb),
                unprobed: node.memoryFreeGb == null,
              },
              {
                label: 'Disk',
                value: formatGb(node.diskFreeGb),
                unprobed: node.diskFreeGb == null,
              },
              {
                label: 'Loss',
                value: formatPct(node.packetLossPct),
                unprobed: node.packetLossPct == null,
              },
              { label: 'RTT', value: formatMs(node.rttMs), unprobed: node.rttMs == null },
            ];

            return (
              <article
                key={node.id}
                data-testid={`mesh-node-card-${node.id}`}
                className="vox-marble-tablet flex flex-col gap-2 rounded-lg border border-border-subtle bg-bg-surface p-2.5"
              >
                <header className="flex items-center justify-between gap-2">
                  <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                    {onSelectNode ? (
                      <button
                        type="button"
                        onClick={() => onSelectNode(node.id)}
                        className="truncate text-xs font-semibold text-text-primary hover:text-brass focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                      >
                        {node.label}
                      </button>
                    ) : (
                      <h4 className="truncate text-xs font-semibold text-text-primary">
                        {node.label}
                      </h4>
                    )}
                    {node.label !== node.id && (
                      <span className="font-mono text-[11px] text-text-muted">{node.id}</span>
                    )}
                    <span className="text-[11px] text-text-muted">· {POOL_LABELS[node.pool]}</span>
                    {node.isLocalHost && (
                      <span className="inline-flex items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 text-[11px] text-text-muted">
                        <ShieldAlert className="size-3 shrink-0" aria-hidden="true" />
                        <span>Local host</span>
                      </span>
                    )}
                  </div>
                  <span
                    className={cn(
                      'inline-flex shrink-0 rounded border px-1.5 py-0.5 text-[11px] font-medium capitalize',
                      STATUS_BADGE_CLASSES[node.status],
                    )}
                  >
                    {node.status}
                  </span>
                </header>

                <dl className="grid grid-cols-2 gap-1.5">
                  {metrics.map((metric) => (
                    <div
                      key={metric.label}
                      className="flex items-center justify-between gap-1.5 rounded bg-bg-elevated/60 px-2 py-1"
                    >
                      <dt className="text-[11px] text-text-muted">{metric.label}</dt>
                      <dd
                        className="truncate font-mono text-[11px] font-medium text-text-primary"
                        title={metric.unprobed ? 'Unprobed' : undefined}
                      >
                        {metric.value}
                      </dd>
                    </div>
                  ))}
                </dl>

                {node.healthWarnings && node.healthWarnings.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1">
                    {node.healthWarnings.map((warning) => (
                      <span
                        key={warning}
                        className="inline-flex items-center gap-1 rounded border border-warning/40 bg-warning/10 px-1.5 py-0.5 text-[11px] text-warning"
                      >
                        <AlertTriangle className="size-3 shrink-0" strokeWidth={1.75} aria-hidden="true" />
                        <span>{warning}</span>
                      </span>
                    ))}
                  </div>
                )}

                {node.loadedModels && node.loadedModels.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1">
                    {node.loadedModels.map((model) => (
                      <span
                        key={model}
                        className="inline-flex items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] text-text-secondary"
                      >
                        <Box className="size-3 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
                        <span>{model}</span>
                      </span>
                    ))}
                  </div>
                )}

                <footer className="mt-auto border-t border-border-subtle pt-1.5">
                  <NodeActionButtons
                    node={node}
                    busy={isBusy}
                    confirmingRemove={confirmingRemoveId === node.id}
                    onRequestRemove={setConfirmingRemoveId}
                    onCancelRemove={() => setConfirmingRemoveId(null)}
                    onLifecycleAction={onLifecycleAction}
                  />
                </footer>
              </article>
            );
          })}
        </div>
      )}

      <PitySchedulerTelemetryStrip
        status={livePityStatus}
        activeProjectId={activeProjectId ?? null}
      />
    </div>
  );
}
