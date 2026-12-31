import React, { useEffect, useRef, useState } from 'react';
import { Glass } from '../ui/Glass';
import { Icon } from '../ui/Icons';
import { formatSpend } from '../../config/budget';
import { useFreshness } from '../../hooks/useFreshness';
import {
  resolveVisibleHudTiles,
  toggleHudTile,
  HUD_TILE_LABELS,
  type HudTilesConfig,
  type HudTileKind,
} from '../../hooks/useHudTiles';
import { INITIAL_KPIS } from '../../data/initialState';
import { WORKBENCH_TABBAR_TRAILING_SLOT_ID } from '../../lib/domIds';
import { routingCardValue, routingHealthProblems } from '../../lib/routingSummary';
import type { RoutingHealth, RoutingSummary } from '../../types/tauri';
import type { MeshNode } from '../surfaces/Mesh/MeshView';
import { StatusBarCluster } from '../common/StatusBarCluster';
import { NotificationCenter } from '../common/NotificationCenter';
import { RepoSwitcherPill, type ActiveRepoBadgeSummary } from './RepoSwitcherPill';
import { BottomStatusBarRoutingPopover } from './BottomStatusBarRoutingPopover';
import type { Notice } from '../../lib/noticeStore';

type KpiState = typeof INITIAL_KPIS;

export interface BottomStatusBarProps {
  kpis: KpiState;
  hudTilesConfig: HudTilesConfig;
  onHudTilesChange: (config: HudTilesConfig) => void;
  onNavigate: (view: string) => void;
  lastOrchEventAt: number | null;
  orchUsesPolling: boolean;
  liveFreshMs: number;
  /** Global routing pick (get_routing_summary_live); a version is shown only when catalog-resolved. */
  routingSummary?: RoutingSummary | null;
  /** Routing health (get_routing_health); the Routing card shows a dot only when it reports a problem. */
  routingHealth?: RoutingHealth | null;
  openrouterSpendUsd?: number | null;
  /** This chat session's spend (get_llm_spend sessionUsd), shown in the Spend popover. */
  sessionSpentUsd?: number | null;
  /** Approvals plus open questions (attention inbox `totalCount`). */
  needsYouCount?: number | null;
  /** Inbox sources that failed to load; the card never shows a clear 0 while any are unknown. */
  needsYouDegraded?: string[];
  meshNodes?: MeshNode[];
  gamifyEnabled?: boolean;
  onOpenAchievements?: () => void;
  onOpenResearchDrawer?: () => void;
  /** Every toast and engine problem the app has kept; the bell is the last item when both are given. */
  notices?: Notice[];
  onMarkAllNoticesRead?: () => void;
  activeRepoSummary?: ActiveRepoBadgeSummary | null;
}

function freshnessClasses(tone: 'live' | 'poll' | 'stale') {
  if (tone === 'live') {
    return {
      pill: 'border-(--color-status-pass)/55 bg-(--color-status-pass)/12 text-(--color-status-pass) font-semibold',
      dot: 'bg-(--color-status-pass) ring-1 ring-brass/80',
      label: 'Live',
      title: 'Live: receiving engine events',
    };
  }
  if (tone === 'poll') {
    return {
      pill: 'border-(--color-status-warn)/35 bg-(--color-status-warn)/10 text-(--color-status-warn) font-semibold',
      dot: 'bg-(--color-status-warn)',
      label: 'Poll',
      title: 'Polling: no event stream, refreshing on a timer',
    };
  }
  return {
    pill: 'border-border-subtle bg-overlay-subtle text-text-muted',
    dot: 'bg-text-muted',
    label: 'Offline',
    title: 'Offline: no engine data recently',
  };
}

function Segment({
  testId,
  label,
  value,
  onClick,
  expanded,
  buttonRef,
  ariaLabel,
  badge,
  displayClass,
  className = '',
  valueMaxWidthClass = 'max-w-[18ch] xl:max-w-[36ch]',
}: {
  testId: string;
  label: string;
  value: string;
  onClick: () => void;
  /** Screen-reader text that leads the accessible name, before the visible label and value. */
  ariaLabel?: string;
  badge?: React.ReactNode;
  /** Set only on a card that opens a popover. */
  expanded?: boolean;
  buttonRef?: React.Ref<HTMLButtonElement>;
  displayClass?: string;
  className?: string;
  valueMaxWidthClass?: string;
}) {
  return (
    <button
      ref={buttonRef}
      type="button"
      data-testid={testId}
      onClick={onClick}
      aria-haspopup={expanded === undefined ? undefined : 'dialog'}
      aria-expanded={expanded}
      className={`${displayClass ?? 'inline-flex'} shrink-0 items-center gap-1 whitespace-nowrap rounded-md px-1.5 py-0.5 text-[11px] text-text-muted hover:bg-overlay-subtle hover:text-text-secondary transition ${className}`}
    >
      {ariaLabel && <span className="sr-only">{ariaLabel}: </span>}
      <span data-card-label className="uppercase tracking-[0.08em] text-text-muted">{label}</span>
      <span
        data-card-value
        title={value}
        className={`inline-block ${valueMaxWidthClass} truncate align-bottom font-mono tabular-nums text-text-secondary`}
      >
        {value}
      </span>
      {badge}
    </button>
  );
}

export function BottomStatusBar({
  kpis,
  hudTilesConfig,
  onHudTilesChange,
  onNavigate,
  lastOrchEventAt,
  orchUsesPolling,
  liveFreshMs,
  routingSummary = null,
  routingHealth = null,
  openrouterSpendUsd = null,
  sessionSpentUsd = null,
  needsYouCount = null,
  needsYouDegraded = [],
  meshNodes,
  gamifyEnabled = false,
  onOpenAchievements,
  onOpenResearchDrawer,
  notices,
  onMarkAllNoticesRead,
  activeRepoSummary = null,
}: BottomStatusBarProps) {
  const tone = useFreshness(lastOrchEventAt, {
    freshMs: liveFreshMs,
    usesPolling: orchUsesPolling,
  });
  const fresh = freshnessClasses(tone);
  const visible = resolveVisibleHudTiles(hudTilesConfig);

  // One popover at a time: Configure, Spend detail, or Routing & local runtime.
  const [openPanel, setOpenPanel] = useState<'configure' | 'spend' | 'routing' | null>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const spendTriggerRef = useRef<HTMLButtonElement>(null);
  const routingTriggerRef = useRef<HTMLButtonElement>(null);
  const scrollTimer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(scrollTimer.current), []);

  useEffect(() => {
    if (openPanel === null) return;
    const activeTrigger =
      openPanel === 'spend'
        ? spendTriggerRef
        : openPanel === 'routing'
          ? routingTriggerRef
          : triggerRef;
    const onOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (panelRef.current?.contains(target)) return;
      if (activeTrigger.current?.contains(target)) return;
      setOpenPanel(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenPanel(null);
        activeTrigger.current?.focus();
      }
    };
    document.addEventListener('mousedown', onOutside);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onOutside);
      document.removeEventListener('keydown', onKey);
    };
  }, [openPanel]);

  const budget = kpis.budgetBurn;
  // A cap only when the daemon reported a positive one: never `/ $0`, never the fallback placeholder.
  const spendValue = formatSpend(budget.value, budget.source === 'daemon' ? budget.cap : null);
  const usd = (v: number | null) => (v == null || Number.isNaN(v) ? 'unknown' : `$${v.toFixed(2)}`);
  const agentsN = kpis.activeAgents.value;
  const engineValue = `${agentsN} ${agentsN === 1 ? 'agent' : 'agents'} · ${kpis.queueDepth.value} queued`;
  // Mesh has one source (vox_mesh_nodes via useMeshNodes); until it answers, show a dash, not a second count.
  const meshValue =
    meshNodes == null
      ? '—'
      : `${meshNodes.filter((n) => n.status === 'online').length}/${meshNodes.length} online`;

  const routingProblems = routingHealthProblems(routingHealth);

  const renderSegment = (kind: HudTileKind): React.ReactNode => {
    const label = HUD_TILE_LABELS[kind];
    switch (kind) {
      case 'active_agents':
        return (
          <Segment
            key={kind}
            testId="bottom-status-bar-engine"
            label={label}
            value={engineValue}
            valueMaxWidthClass="max-w-[12ch] min-[1180px]:max-w-none"
            onClick={() => onNavigate('agents')}
          />
        );
      case 'budget_burn':
        return (
          <Segment
            key={kind}
            testId="bottom-status-bar-spend"
            label={label}
            value={spendValue}
            expanded={openPanel === 'spend'}
            buttonRef={spendTriggerRef}
            onClick={() => setOpenPanel((p) => (p === 'spend' ? null : 'spend'))}
          />
        );
      case 'mesh_peers':
        return (
          <Segment
            key={kind}
            testId="bottom-status-bar-mesh"
            label={label}
            value={meshValue}
            displayClass="hidden min-[1480px]:inline-flex"
            onClick={() => onNavigate('mesh')}
          />
        );
      case 'active_model':
        return (
          <span key={kind} className="hidden min-[1280px]:inline-flex shrink-0 items-center">
            <Segment
              testId="bottom-status-bar-routing"
              label={label}
              value={routingCardValue(routingSummary)}
              ariaLabel="Open routing details"
              valueMaxWidthClass="max-w-[12ch] min-[1560px]:max-w-[24ch] 2xl:max-w-[32ch]"
              badge={
                routingProblems > 0 ? (
                  <span
                    role="img"
                    data-testid="bottom-status-bar-routing-health"
                    aria-label={`Routing health: ${routingProblems} ${routingProblems === 1 ? 'problem' : 'problems'}`}
                    className="size-1.5 shrink-0 rounded-full"
                    style={{ background: 'var(--color-status-warn)' }}
                  />
                ) : null
              }
              onClick={() => {
                onNavigate('models');
                // ponytail: one timed retry for a surface that mounts after navigation; a ref handshake if it ever misses.
                window.clearTimeout(scrollTimer.current);
                scrollTimer.current = window.setTimeout(() => document.getElementById('routing-panel')?.scrollIntoView?.({ block: 'start' }), 150);
              }}
            />
            <button
              ref={routingTriggerRef}
              type="button"
              data-testid="bottom-status-bar-routing-trigger"
              aria-label="Routing & local runtime popover"
              aria-haspopup="dialog"
              aria-expanded={openPanel === 'routing'}
              onClick={() => setOpenPanel((p) => (p === 'routing' ? null : 'routing'))}
              className="inline-flex shrink-0 items-center rounded p-0.5 text-text-muted hover:bg-overlay-subtle hover:text-text-secondary"
            >
              <Icon.chevronUp className="size-3 shrink-0" aria-hidden="true" />
            </button>
          </span>
        );
      case 'pending_approvals':
        return (
          <Segment
            key={kind}
            testId="bottom-status-bar-needs-you"
            label={label}
            value={
              needsYouDegraded.length > 0
                ? `${(needsYouCount ?? 0) > 0 ? needsYouCount : '—'} · couldn't load ${needsYouDegraded.join(', ')}`
                : String(needsYouCount ?? 0)
            }
            displayClass={
              (needsYouCount ?? 0) === 0 && needsYouDegraded.length === 0
                ? 'hidden min-[1181px]:inline-flex'
                : 'hidden min-[1040px]:inline-flex'
            }
            onClick={() => onNavigate('needs-you')}
          />
        );
      default:
        return null;
    }
  };

  return (
    <Glass
      data-testid="bottom-status-bar"
      role="status"
      aria-label="Operator status"
      className="vox-footer-frieze relative z-(--z-shell-chrome) flex h-7 w-full items-center gap-1 p-0 px-3 rounded-none border-x-0 border-b-0 shadow-none text-[11px] text-text-muted"
    >
      <div className="relative flex min-w-0 flex-1 items-center">
        <div className="flex min-w-0 flex-1 items-center gap-0.5 overflow-hidden">
          {visible.map((kind) => renderSegment(kind))}
        </div>
        {openPanel === 'spend' ? (
          <div
            ref={panelRef}
            role="dialog"
            aria-label="Spend detail"
            data-testid="bottom-status-bar-spend-popover"
            className="absolute bottom-full left-0 z-(--z-popover) mb-1 w-64 rounded-lg border border-border-subtle bg-bg-base p-3 shadow-2xl"
          >
            <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 text-[11px]">
              <dt className="text-text-muted">Engine total</dt>
              <dd className="font-mono tabular-nums text-text-secondary">{spendValue}</dd>
              <dt className="text-text-muted">OpenRouter</dt>
              <dd className="font-mono tabular-nums text-text-secondary">{usd(openrouterSpendUsd)}</dd>
              <dt className="text-text-muted">This session</dt>
              <dd className="font-mono tabular-nums text-text-secondary">{usd(sessionSpentUsd)}</dd>
              <dt className="text-text-muted">Local models</dt>
              <dd className="font-mono tabular-nums text-text-secondary">not metered</dd>
            </dl>
            <button
              type="button"
              onClick={() => {
                setOpenPanel(null);
                onNavigate('settings');
              }}
              className="mt-2 w-full rounded-lg border border-border-subtle px-2 py-1 text-[11px] text-text-secondary hover:bg-overlay-subtle"
            >
              Budget settings
            </button>
          </div>
        ) : null}
        {openPanel === 'routing' ? (
          <BottomStatusBarRoutingPopover
            panelRef={panelRef}
            routingSummary={routingSummary}
            routingHealth={routingHealth}
            onClose={() => setOpenPanel(null)}
            onOpenModels={() => onNavigate('models')}
          />
        ) : null}
      </div>
      {gamifyEnabled && onOpenAchievements && (
        <button
          type="button"
          data-testid="achievements-trigger"
          aria-label="Open achievements"
          onClick={onOpenAchievements}
          className="inline-flex shrink-0 items-center justify-center rounded-lg px-1.5 py-0.5 text-brass hover:bg-overlay-subtle hover:text-text-primary transition"
        >
          <Icon.trophy className="size-3.5" aria-hidden="true" />
        </button>
      )}
      <StatusBarCluster onOpenDrawer={onOpenResearchDrawer} />
      <RepoSwitcherPill activeRepoSummary={activeRepoSummary} onNavigate={onNavigate} />
      <div className="relative shrink-0">
        <button
          ref={triggerRef}
          type="button"
          onClick={() => setOpenPanel((p) => (p === 'configure' ? null : 'configure'))}
          aria-expanded={openPanel === 'configure'}
          aria-label="Configure status bar"
          className="inline-flex items-center gap-0.5 rounded-lg px-1.5 py-0.5 text-[11px] text-text-muted hover:bg-overlay-subtle hover:text-text-secondary transition"
        >
          <span className="max-[979px]:sr-only">Configure </span>
          <Icon.chevronDown className="size-3 shrink-0" aria-hidden="true" />
        </button>
        {openPanel === 'configure' ? (
          <div
            ref={panelRef}
            className="absolute bottom-full right-0 z-(--z-popover) mb-1 w-56 rounded-lg border border-border-subtle bg-bg-base p-2 shadow-2xl"
          >
            {hudTilesConfig.tiles.map((tile) => (
              <label
                key={tile.id}
                className="flex items-center gap-2 rounded-sm px-2 py-1 text-[11px] text-text-secondary hover:bg-overlay-subtle"
              >
                <input
                  type="checkbox"
                  checked={tile.enabled}
                  onChange={(e) =>
                    onHudTilesChange(toggleHudTile(hudTilesConfig, tile.id, e.target.checked))
                  }
                  className="accent-brass rounded-sm border-border-subtle bg-bg-base text-brass focus:ring-brass/40 focus:ring-offset-bg-base size-3.5"
                />
                {HUD_TILE_LABELS[tile.kind]}
              </label>
            ))}
          </div>
        ) : null}
      </div>
      <div
        data-testid="bottom-status-bar-freshness"
        title={fresh.title}
        className={`ml-auto inline-flex shrink-0 items-center gap-1.5 rounded-lg border px-2 py-0.5 ${fresh.pill}`}
      >
        <span className={`size-1.5 rounded-full ${fresh.dot}`} />
        <span className="uppercase tracking-[0.08em] max-[639px]:sr-only">{fresh.label}</span>
      </div>

      <div
        id={WORKBENCH_TABBAR_TRAILING_SLOT_ID}
        data-testid={WORKBENCH_TABBAR_TRAILING_SLOT_ID}
        className="ml-2 flex shrink-0 items-center"
      />
      {notices && onMarkAllNoticesRead ? (
        <NotificationCenter notices={notices} onMarkAllRead={onMarkAllNoticesRead} />
      ) : null}
    </Glass>
  );
}
