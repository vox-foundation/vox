import React from 'react';
import {
  breadcrumbsForView,
  type BreadcrumbSegment,
  resolveNavigation,
  CHILD_ORDER_BY_PARENT,
  labelForNavKey,
} from '../../lib/navigation';
import { useCurrentLang } from '../../hooks/useLanguage';
import { recordGamifyGuiEvent } from '../../lib/gamifyGuiEvents';
import { surfaceAvailability, useBackendStatus } from '../../hooks/useBackendStatus';
import { UNAVAILABLE_REASON_LABEL } from './SurfaceUnavailable';
import { SURFACE_REGISTRY } from '../../generated/surfaceRegistry.generated';
import { RomanTooltip } from '../ui/RomanTooltip';

interface Props {
  viewKey: string;
  onNavigate?: (viewKey: string) => void;
  gamifyEnabled?: boolean;
}

const SUBSECTION_PURPOSE: Record<string, string> = {
  dashboard: 'Executive mission control with live agent KPIs, attention budget, and interactive workspace map.',
  'vox-operations-hub': 'Real-time agent workflow execution graph, active turns, and tool call traces.',
  'vox-task-list': 'Prioritized task queue with bi-directional hopper ledger and status filters.',
  'vox-mesh-topology': 'Distributed Populi QUIC compute mesh nodes, free VRAM, and peer latency.',
  'vox-subagent-tree': 'Hierarchical sub-agent delegation tree, roles, and active worker transcripts.',
  'vox-Ludus-view': 'Interactive Workspace Map, engineering quests, and verified cryptographic leaderboard.',
  'vox-harness-river': '3-tier model cascade and laminar verification pipeline from codegen to gated merge.',
  'vox-mens-training': 'MENS QLoRA model size ladder, 8-spoke training matrix, and Hugging Face hub sync.',
  'vox-model-router': 'Model selection policy, clutch routing weights, and live cost/latency scoreboard.',
  'vox-cost-analytics': 'Token burn, prompt cache savings, and budget caps across local and cloud providers.',
  'vox-git-view': 'Repository commit timeline, worktree status, branch comparison, and checkpoints.',
  'vox-scientia-worth': 'Evidence-grounded deep research, knowledge base facets, and citation verification.',
};

function purposeForView(key: string): string {
  if (SUBSECTION_PURPOSE[key]) return SUBSECTION_PURPOSE[key];
  return `Open the ${labelForNavKey(key)} surface to inspect and control its live workspace state.`;
}

export function BreadcrumbBar({ viewKey, onNavigate, gamifyEnabled }: Props) {
  const lang = useCurrentLang();
  const segments = breadcrumbsForView(viewKey, lang);
  const { status } = useBackendStatus();
  const availability = surfaceAvailability(status, viewKey);
  if (segments.length === 0 || viewKey === 'chat') return null;

  const { parent, child } = resolveNavigation(viewKey);
  const siblingChildren = CHILD_ORDER_BY_PARENT[parent];

  const renderSegment = (seg: BreadcrumbSegment, index: number) => {
    const isLast = index === segments.length - 1;
    const content = (
      <span className={isLast ? 'text-text-primary font-semibold' : 'text-text-muted font-medium'}>{seg.label}</span>
    );
    if (!isLast && onNavigate) {
      return (
        <RomanTooltip
          key={seg.key}
          title={seg.label}
          purpose={purposeForView(seg.key)}
          actionHint={`Click to return to ${seg.label}`}
          placement="bottom"
        >
          <button
            type="button"
            onClick={() => {
              void recordGamifyGuiEvent(
                'breadcrumb_navigation',
                { from: viewKey, to: seg.key },
                { enabled: gamifyEnabled },
              );
              onNavigate(seg.key);
            }}
            className="rounded-md px-1.5 py-0.5 font-display text-[11px] uppercase tracking-[0.12em] text-text-muted hover:text-text-primary transition whitespace-nowrap"
            aria-label={`Navigate to ${seg.label}`}
          >
            {content}
          </button>
        </RomanTooltip>
      );
    }
    return (
      <span
        key={seg.key}
        className="font-display text-[11px] uppercase tracking-[0.14em]"
        aria-current={isLast ? 'page' : undefined}
      >
        {content}
      </span>
    );
  };

  return (
    <nav
      aria-label="Breadcrumb"
      className="flex h-10 min-h-10 flex-nowrap items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-surface/92 px-2.5 shadow-xs backdrop-blur-sm"
    >
      <div className="flex items-center gap-1.5 min-w-0 shrink-0">
        {segments.map((seg, i) => (
          <React.Fragment key={`${i}:${seg.key}`}>
            {i > 0 && <span className="text-text-muted font-semibold text-[11px]" aria-hidden="true">›</span>}
            {renderSegment(seg, i)}
          </React.Fragment>
        ))}
        {!availability.available && availability.reason && (
          <span data-testid="breadcrumb-unavailable" className="font-display text-[11px] uppercase tracking-wider text-status-fail font-semibold whitespace-nowrap">
            · {UNAVAILABLE_REASON_LABEL[availability.reason]}
          </span>
        )}
      </div>

      {siblingChildren && siblingChildren.length > 1 && (
        <div
          role="tablist"
          data-testid="breadcrumb-child-tabs"
          aria-label={`${labelForNavKey(parent)} subsections`}
          className="hidden xl:flex items-center gap-1 border-l border-border-subtle pl-2.5 overflow-x-auto no-scrollbar min-w-0"
        >
          {siblingChildren.map(subKey => {
            const isCurrent = child === subKey;
            const subLabel = labelForNavKey(subKey);
            return (
              <RomanTooltip
                key={subKey}
                title={subLabel}
                purpose={purposeForView(subKey)}
                actionHint={isCurrent ? 'Currently active surface' : `Click to switch to ${subLabel}`}
                placement="bottom"
              >
                <button
                  type="button"
                  role="tab"
                  data-cv-subsurface={`breadcrumb-tab-${subKey}`}
                  aria-selected={isCurrent}
                  onClick={() => {
                    if (!isCurrent && onNavigate) {
                      void recordGamifyGuiEvent(
                        'breadcrumb_navigation',
                        { from: viewKey, to: subKey },
                        { enabled: gamifyEnabled },
                      );
                      onNavigate(subKey);
                    }
                  }}
                  className={`rounded-md border px-2 py-0.5 font-display text-[11px] uppercase tracking-wider transition whitespace-nowrap ${
                    isCurrent
                      ? 'border-accent-default/70 bg-accent-default/15 text-text-primary font-semibold'
                      : 'border-border-subtle bg-bg-elevated/75 text-text-secondary font-medium hover:border-border-strong hover:text-text-primary'
                  }`}
                >
                  {subLabel}
                </button>
              </RomanTooltip>
            );
          })}
        </div>
      )}

      <div className="ml-auto flex items-center gap-1.5 min-w-0 shrink-0">
        <div id="surface-topbar-kpis-slot" className="hidden lg:flex items-center gap-1 min-w-0" />
        <div id="surface-topbar-actions-slot" className="flex items-center gap-1 shrink-0" />
        <button
          type="button"
          data-testid="topbar-dock-in-chat"
          onClick={() => {
            window.sessionStorage.setItem('vox.pending_chat_dock', viewKey);
            window.dispatchEvent(new CustomEvent('vox:dock-surface-in-chat', { detail: { viewKey } }));
            onNavigate?.('chat');
          }}
          title="Dock this surface inside Chat Workspace"
          aria-label="Dock in Chat"
          className="inline-flex h-7 items-center gap-1 rounded-md border border-border-subtle bg-bg-elevated/85 px-2 font-display text-[11px] font-semibold uppercase tracking-wider text-text-secondary transition hover:border-accent-default hover:text-text-primary shrink-0 cursor-pointer"
        >
          <svg viewBox="0 0 16 16" className="size-3 shrink-0" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
            <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
            <path d="M9.5 2.5v11" />
          </svg>
          <span className="hidden sm:inline">Dock</span>
        </button>
      </div>
    </nav>
  );
}

