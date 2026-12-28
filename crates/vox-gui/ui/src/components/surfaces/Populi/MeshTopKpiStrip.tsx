import React from 'react';
import { Activity, Cpu, GitBranch, Layers, Server } from 'lucide-react';
import { WhatWhyTooltip } from '../../project-tabs/WhatWhyTooltip';
import { cn } from '../../../lib/cn';

export interface MeshTopKpiStripProps {
  vramUsedGb: number | null;
  vramTotalGb: number | null;
  nodesOnline: number;
  nodesTotal: number;
  avgLatencyMs: number | null;
  routingMode: string;
  activeJobs: number | null;
  className?: string;
}

interface KpiItem {
  id: string;
  label: string;
  value: string;
  valueToneClass?: string;
  icon: React.ReactNode;
  tooltip: {
    term: string;
    what: string;
    why: string;
  };
}

function formatVram(usedGb: number | null, totalGb: number | null): string {
  if (usedGb === null || totalGb === null) {
    return '—';
  }
  return `${usedGb.toFixed(1)} / ${totalGb.toFixed(1)} GB`;
}

function formatLatency(avgLatencyMs: number | null): string {
  if (avgLatencyMs === null) {
    return '—';
  }
  return `${Math.round(avgLatencyMs)}ms`;
}

export function MeshTopKpiStrip({
  vramUsedGb,
  vramTotalGb,
  nodesOnline,
  nodesTotal,
  avgLatencyMs,
  routingMode,
  activeJobs,
  className,
}: MeshTopKpiStripProps) {
  const items: KpiItem[] = [
    {
      id: 'vram',
      label: 'VRAM',
      value: formatVram(vramUsedGb, vramTotalGb),
      valueToneClass:
        vramUsedGb !== null && vramTotalGb !== null ? 'text-text-primary' : 'text-text-muted',
      icon: <Cpu className="size-3.5 shrink-0 text-brass" aria-hidden="true" />,
      tooltip: {
        term: 'VRAM',
        what: 'Allocated GPU memory across online mesh workers relative to total reported capacity.',
        why: 'Prevents out-of-memory scheduling faults when placing large inference or training workloads.',
      },
    },
    {
      id: 'nodes-online',
      label: 'Nodes Online',
      value: `${nodesOnline} / ${nodesTotal}`,
      valueToneClass:
        nodesOnline > 0
          ? 'text-[var(--color-success,var(--color-status-pass))]'
          : 'text-text-muted',
      icon: <Server className="size-3.5 shrink-0 text-brass" aria-hidden="true" />,
      tooltip: {
        term: 'Nodes Online',
        what: 'Count of reachable compute nodes responding to health probes out of registered peers.',
        why: 'Confirms fleet availability before dispatching distributed jobs across local or remote hosts.',
      },
    },
    {
      id: 'avg-latency',
      label: 'Avg Latency',
      value: formatLatency(avgLatencyMs),
      valueToneClass: avgLatencyMs !== null ? 'text-text-primary' : 'text-text-muted',
      icon: <Activity className="size-3.5 shrink-0 text-brass" aria-hidden="true" />,
      tooltip: {
        term: 'Avg Latency',
        what: 'Mean measured round-trip time across connected mesh nodes, or a dash when no probe exists.',
        why: 'Highlights transport bottlenecks so interactive inference stays on low-latency peers.',
      },
    },
    {
      id: 'routing-mode',
      label: 'Routing Mode',
      value: routingMode.trim().length > 0 ? routingMode : '—',
      valueToneClass: 'text-brass',
      icon: <GitBranch className="size-3.5 shrink-0 text-brass" aria-hidden="true" />,
      tooltip: {
        term: 'Routing Mode',
        what: 'Active scheduler policy governing how requests are placed across local, LAN, and cloud peers.',
        why: 'Balances latency, cost, and privacy constraints without requiring manual per-request targeting.',
      },
    },
    {
      id: 'active-jobs',
      label: 'Jobs Active',
      value: activeJobs !== null ? String(activeJobs) : '—',
      valueToneClass: activeJobs !== null ? 'text-text-primary' : 'text-text-muted',
      icon: <Layers className="size-3.5 shrink-0 text-brass" aria-hidden="true" />,
      tooltip: {
        term: 'Jobs Active',
        what: 'Number of currently executing mesh workloads reported by the coordinator.',
        why: 'Shows live cluster saturation and helps diagnose queue contention.',
      },
    },
  ];

  return (
    <section
      data-testid="mesh-top-kpi-strip"
      aria-label="Mesh cluster key performance indicators"
      className={cn(
        'vox-marble-tablet flex min-h-[44px] flex-wrap items-center justify-between gap-x-4 gap-y-1.5 rounded-lg border border-border-subtle bg-bg-surface px-3 py-1.5',
        className,
      )}
    >
      {items.map((item) => (
        <div
          key={item.id}
          role="group"
          aria-label={`${item.label}: ${item.value}`}
          data-testid={`mesh-kpi-${item.id}`}
          className="flex min-w-0 items-center gap-2 rounded-md bg-bg-elevated/60 px-2.5 py-1"
        >
          {item.icon}
          <div className="flex items-baseline gap-1.5">
            <span className="text-[11px] font-medium tracking-wide text-text-secondary">
              {item.label}
            </span>
            <span
              data-testid={`mesh-kpi-${item.id}-value`}
              className={cn('text-xs font-semibold tabular-nums', item.valueToneClass)}
            >
              {item.value}
            </span>
          </div>
          <WhatWhyTooltip
            term={item.tooltip.term}
            what={item.tooltip.what}
            why={item.tooltip.why}
            side="bottom"
          />
        </div>
      ))}
    </section>
  );
}
