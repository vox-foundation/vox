import React from 'react';
import { Cloud, Cpu, Gauge, Network } from 'lucide-react';
import { cn } from '../../lib/cn';
import type {
  DispatchTargetKind,
  PitySchedulerStatusDto,
} from '../../transport/projectTabsRpc';
import { BentoCard } from '../ui/BentoGrid';
import { WhatWhyTooltip } from './WhatWhyTooltip';

const TARGET_META: Record<
  DispatchTargetKind,
  { label: string; Icon: React.ComponentType<{ className?: string; strokeWidth?: number }> }
> = {
  local_gpu: { label: 'Local GPU', Icon: Cpu },
  lan_mesh_peer: { label: 'LAN Mesh Peer', Icon: Network },
  cloud_burst: { label: 'Cloud Burst', Icon: Cloud },
};

export interface PitySchedulerTelemetryStripProps {
  status: PitySchedulerStatusDto | null;
  activeProjectId: string | null;
  className?: string;
}

/**
 * Live queue position, monotonic pity-timer bonus, starvation ceiling countdown,
 * VRAM model-affinity indicator, and dispatch target badge.
 */
export function PitySchedulerTelemetryStrip({
  status,
  activeProjectId,
  className,
}: PitySchedulerTelemetryStripProps) {
  const entries = status?.entries ?? [];
  const fgShare = status?.foreground_share_pct ?? 0;

  return (
    <BentoCard as="section" className={cn('gap-3', className)} aria-label="Pity-timer scheduler telemetry">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <Gauge className="size-4 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
          <h3 className="text-sm font-medium text-text-primary">Pity-Timer Scheduler</h3>
          <WhatWhyTooltip
            term="Pity Timer"
            what="Adds monotonic wait-time aging bonus and a hard starvation ceiling while keeping VRAM model affinity."
            why="Prevents foreground project bursts from starving background tabs or thrashing GPU model swaps."
          />
        </div>
        <div className="flex items-center gap-2 font-mono text-[11px] text-text-muted">
          {status?.active_local_model && <span>resident: {status.active_local_model}</span>}
          <span>FG share: {fgShare}%</span>
        </div>
      </div>

      {entries.length === 0 ? (
        <p className="text-xs text-text-muted">Scheduler queue is idle.</p>
      ) : (
        <div className="space-y-2">
          {entries.map((entry) => {
            const b = entry.breakdown;
            const target = TARGET_META[b.dispatch_target];
            const TargetIcon = target.Icon;
            const totalWindow = Math.max(1, b.wait_ms + b.ceiling_remaining_ms);
            const pct = Math.min(100, Math.round((b.wait_ms / totalWindow) * 100));
            const isActiveProj = activeProjectId != null && b.project_id === activeProjectId;
            return (
              <div
                key={entry.task_id}
                className={cn(
                  'space-y-1.5 rounded-lg border p-2.5 text-xs',
                  isActiveProj
                    ? 'border-brass/40 bg-brass/5'
                    : 'border-border-subtle bg-bg-elevated/40',
                )}
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5 font-mono text-[11px]">
                    <span className="font-medium text-text-primary">#{b.queue_position}</span>
                    <span className="text-text-secondary">{entry.task_id}</span>
                    <span className="rounded bg-bg-surface px-1 py-0.5 text-[10px] text-text-muted">
                      {entry.agent_source}
                    </span>
                    {b.ceiling_override && (
                      <span className="rounded border border-warning/40 bg-warning/10 px-1 py-0.5 text-[10px] text-warning">
                        ceiling override
                      </span>
                    )}
                  </div>
                  <span className="inline-flex items-center gap-1 rounded border border-border-subtle bg-bg-surface px-1.5 py-0.5 font-mono text-[10px] text-text-secondary">
                    <TargetIcon className="size-3 shrink-0" strokeWidth={1.5} />
                    <span>{target.label}</span>
                  </span>
                </div>

                <div className="h-1.5 w-full overflow-hidden rounded-full bg-bg-surface">
                  <div
                    className={cn(
                      'h-full rounded-full transition-all',
                      b.ceiling_override ? 'bg-warning' : 'bg-brass',
                    )}
                    style={{ width: `${pct}%` }}
                  />
                </div>

                <div className="flex flex-wrap items-center gap-3 font-mono text-[10px] text-text-muted">
                  <span>score {b.total_score.toFixed(1)}</span>
                  <span>pity +{b.pity_bonus.toFixed(1)}</span>
                  <span>ceiling {Math.ceil(b.ceiling_remaining_ms / 1000)}s</span>
                  <span>affinity +{b.affinity_bonus}</span>
                  {b.swap_penalty > 0 && <span>swap -{b.swap_penalty}</span>}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </BentoCard>
  );
}
