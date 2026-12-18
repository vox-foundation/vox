import React, { useLayoutEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { RomanBrassGauge, RomanTooltip } from './RomanTooltip';
import { useIsEmbeddedSurface } from '../dashboard/EmbeddedSurfaceContext';

export interface RomanSurfaceGaugeSpec {
  label: string;
  valueText: string;
  ratio: number;
  tone?: 'gold' | 'emerald' | 'crimson';
  purpose?: string;
  actionHint?: string;
  active?: boolean;
  onClick?: () => void;
}

export interface RomanSurfaceHeaderProps {
  /** Domain or category prefix, e.g. "COMPUTE", "MARKET", "WORKSPACE", "COMMANDS", "KNOWLEDGE" */
  domainTag: string;
  /** Primary readable humanist title */
  title: string;
  /** Concise subtitle explaining the surface */
  subtitle?: string;
  /** Optional crimson wax-seal status badge label (e.g. "LIVE SYNC", "VERIFIED", "SANDBOXED") */
  waxSealBadge?: string;
  /** Optional icon inside the embossed circular bronze medallion */
  icon?: React.ReactNode;
  /** Optional semicircular brass telemetry gauges shown in the frieze header */
  gauges?: readonly RomanSurfaceGaugeSpec[];
  /** Optional right-hand interactive controls / filter pills / actions */
  actions?: React.ReactNode;
  /** Optional heading level override (default 1; pass 2 when surface tests expect h2) */
  headingLevel?: 1 | 2;
  /** Optional DOM id on the rendered heading element */
  headingId?: string;
  className?: string;
}

/**
 * Domain-varied Romanesque Architectural Framing Relief (`<RomanFlutedPillar>`).
 * Avoids repeating identical fluted columns on every page by adapting the architectural motif
 * to `variant` (`laurel` acanthus & olive-laurel relief, `rosette` cast brass astrolabe seal,
 * `mosaic` opus sectile gold geometric inlay, or `column` fluted Carrara marble pilaster).
 */
export function RomanFlutedPillar(_props: {
  side: 'left' | 'right';
  variant?: 'column' | 'laurel' | 'rosette' | 'mosaic';
  className?: string;
}) {
  return null;
}

/**
 * Architectural Surface Header (`<RomanSurfaceHeader>`).
 * Portals compact KPIs and surface actions into the single 40px `BreadcrumbBar` when mounted inside
 * `AppShell`, leaving 0px of redundant banner/frieze/column chrome over the workspace. Falls back to
 * a compact single-line `h-8` bar when embedded inside a Chat dock pane or standalone unit test.
 */
export function RomanSurfaceHeader({
  domainTag: _domainTag,
  title,
  subtitle: _subtitle,
  waxSealBadge,
  icon: _icon,
  gauges,
  actions,
  headingLevel = 1,
  headingId,
  className = '',
}: RomanSurfaceHeaderProps) {
  void _domainTag;
  void _icon;
  const HeadingTag = headingLevel === 2 ? 'h2' : 'h1';
  const embedded = useIsEmbeddedSurface();
  const [slots, setSlots] = useState<{ kpis: HTMLElement | null; actions: HTMLElement | null }>({
    kpis: null,
    actions: null,
  });

  useLayoutEffect(() => {
    if (embedded) {
      setSlots({ kpis: null, actions: null });
      return;
    }
    setSlots({
      kpis: document.getElementById('surface-topbar-kpis-slot'),
      actions: document.getElementById('surface-topbar-actions-slot'),
    });
  }, [embedded]);

  const badgeUpper = waxSealBadge?.toUpperCase() ?? '';
  const isErrorSeal =
    badgeUpper.includes('FAIL') ||
    badgeUpper.includes('ERROR') ||
    badgeUpper.includes('DENIED') ||
    badgeUpper.includes('CRITICAL') ||
    badgeUpper.includes('QUARANTINE');

  const interactiveGauges = gauges?.filter((g) => Boolean(g.onClick)) ?? [];
  const passiveGauges = gauges?.filter((g) => !g.onClick) ?? [];

  const renderGaugeChip = (g: RomanSurfaceGaugeSpec) => (
    <RomanBrassGauge
      key={g.label}
      label={g.label}
      valueText={g.valueText}
      ratio={g.ratio}
      tone={g.tone}
      purpose={g.purpose}
      actionHint={g.actionHint}
      active={g.active}
      onClick={g.onClick}
    />
  );

  const badgeNode = waxSealBadge ? (
    <RomanWaxSealBadge label={waxSealBadge} tone={isErrorSeal ? 'crimson' : 'emerald'} />
  ) : null;
  const subtitleNode = subtitle ? <p className="sr-only">{subtitle}</p> : null;

  if (!embedded && (slots.actions || slots.kpis)) {
    return (
      <>
        <HeadingTag id={headingId} className="sr-only">
          {title}
        </HeadingTag>
        {subtitleNode}
        {slots.kpis && passiveGauges.length > 0
          ? createPortal(<>{passiveGauges.map(renderGaugeChip)}</>, slots.kpis)
          : null}
        {slots.actions && (interactiveGauges.length > 0 || badgeNode || actions)
          ? createPortal(
              <div className="flex items-center gap-1 min-w-0">
                {interactiveGauges.map(renderGaugeChip)}
                {badgeNode}
                {actions}
              </div>,
              slots.actions,
            )
          : null}
      </>
    );
  }

  const hasContent = Boolean((gauges && gauges.length > 0) || badgeNode || actions);
  if (!hasContent) {
    return (
      <>
        <HeadingTag id={headingId} className="sr-only">
          {title}
        </HeadingTag>
        {subtitleNode}
      </>
    );
  }

  return (
    <header
      className={`flex min-h-8 flex-wrap items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-surface/85 px-2.5 py-1 ${className}`}
    >
      <div className="flex min-w-0 items-center gap-2">
        <HeadingTag
          id={headingId}
          className="font-display text-xs font-semibold tracking-wider text-text-primary truncate"
        >
          {title}
        </HeadingTag>
        {subtitleNode}
        {badgeNode}
      </div>
      <div className="flex min-w-0 max-w-full flex-wrap items-center gap-1.5">
        {gauges?.map(renderGaugeChip)}
        {actions}
      </div>
    </header>
  );
}

/**
 * Compact semantic status badge (`<RomanWaxSealBadge>`).
 */
export function RomanWaxSealBadge({
  label,
  tone = 'emerald',
  className = '',
}: {
  label: string;
  tone?: 'crimson' | 'emerald' | 'gold';
  className?: string;
}) {
  const palette =
    tone === 'emerald'
      ? 'border-status-pass/45 bg-status-pass/12 text-status-pass'
      : tone === 'gold'
        ? 'border-accent-default/45 bg-accent-default/12 text-text-primary'
        : 'border-status-fail/45 bg-status-fail/12 text-status-fail';

  const dot =
    tone === 'emerald'
      ? 'bg-status-pass'
      : tone === 'gold'
        ? 'bg-accent-default'
        : 'bg-status-fail';

  return (
    <span
      className={`inline-flex h-5 items-center gap-1 rounded-full border px-2 font-mono text-[9px] font-semibold uppercase tracking-wider whitespace-nowrap ${palette} ${className}`}
    >
      <span className={`size-1.5 rounded-full shrink-0 ${dot}`} aria-hidden="true" />
      <span>{label}</span>
    </span>
  );
}
