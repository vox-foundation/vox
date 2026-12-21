import React, { useEffect, useState } from 'react';
import {
  RISK_LEVELS,
  type CostPosture,
  type RiskLevel,
  emitPostureReceipt,
  makePostureReceipt,
  selectRouteUnderFreeOnly,
  type RouteCandidate,
} from '../../lib/freePoolRisk';

const COST_OPTIONS: { id: CostPosture; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'local', label: 'Local' },
  { id: 'free_only', label: 'Free only' },
  { id: 'frontier', label: 'Frontier OK' },
];

export interface FreePoolRiskStripProps {
  /** Optional live free remaining tokens by pool label. */
  freeBudgets?: { label: string; remaining: number }[];
  /** Last route explain line. */
  lastRouteExplain?: string | null;
  initialCost?: CostPosture;
  initialRisk?: RiskLevel;
  candidates?: RouteCandidate[];
  onCostChange?: (c: CostPosture) => void;
  onRiskChange?: (r: RiskLevel) => void;
}

/**
 * Product surface for free multi-API + risk dial (v12.0 FREE/RISK).
 * Independent controls; free-only never auto-selects paid.
 */
export function FreePoolRiskStrip({
  freeBudgets = [
    { label: 'OpenRouter :free', remaining: 0 },
    { label: 'Local/MENS', remaining: Number.POSITIVE_INFINITY },
  ],
  lastRouteExplain = null,
  initialCost = 'free_only',
  initialRisk = 'assist',
  candidates = [
    { provider: 'openrouter', model: 'free', tier: 'free', remainingFree: 1 },
    { provider: 'local', model: 'mens', tier: 'local' },
    { provider: 'openrouter', model: 'paid', tier: 'paid' },
  ],
  onCostChange,
  onRiskChange,
}: FreePoolRiskStripProps) {
  const [cost, setCost] = useState<CostPosture>(initialCost);
  const [risk, setRisk] = useState<RiskLevel>(initialRisk);
  const [routeMsg, setRouteMsg] = useState<string>('');

  useEffect(() => {
    const freeOnly = cost === 'free_only';
    const decision = selectRouteUnderFreeOnly(candidates, freeOnly);
    if (decision.ok) {
      setRouteMsg(`${decision.pick.provider}/${decision.pick.model} (${decision.pick.tier})`);
    } else {
      setRouteMsg(decision.reason);
    }
  }, [cost, candidates]);

  const changeCost = (next: CostPosture) => {
    const rec = makePostureReceipt('cost', cost, next, 'Free-pool strip');
    emitPostureReceipt(rec);
    setCost(next);
    onCostChange?.(next);
  };

  const changeRisk = (next: RiskLevel) => {
    const rec = makePostureReceipt('risk', risk, next, 'Risk dial — audit remains on');
    emitPostureReceipt(rec);
    setRisk(next);
    onRiskChange?.(next);
  };

  return (
    <div
      data-testid="free-pool-risk-strip"
      className="flex flex-col gap-2 rounded-md border border-border-subtle bg-overlay-subtle p-2 text-[11px]"
      aria-label="Free pool and risk"
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className="uppercase tracking-[0.08em] text-text-muted">Cost</span>
        {COST_OPTIONS.map((o) => (
          <button
            key={o.id}
            type="button"
            data-testid={`free-pool-cost-${o.id}`}
            aria-pressed={cost === o.id}
            className={`rounded px-2 py-0.5 ${
              cost === o.id ? 'bg-brass/20 text-brass' : 'text-text-muted hover:text-text-secondary'
            }`}
            onClick={() => changeCost(o.id)}
          >
            {o.label}
          </button>
        ))}
      </div>

      <div className="flex flex-wrap items-center gap-2" data-testid="free-pool-budgets">
        <span className="uppercase tracking-[0.08em] text-text-muted">Free pools</span>
        {freeBudgets.map((b) => (
          <span key={b.label} className="font-mono tabular-nums text-text-secondary">
            {b.label}: {b.remaining === Number.POSITIVE_INFINITY ? '∞' : b.remaining}
          </span>
        ))}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <span className="uppercase tracking-[0.08em] text-text-muted">Risk</span>
        {RISK_LEVELS.map((r) => (
          <button
            key={r.id}
            type="button"
            data-testid={`risk-dial-${r.id}`}
            title={r.plain}
            aria-pressed={risk === r.id}
            className={`rounded px-2 py-0.5 ${
              risk === r.id ? 'bg-brass/20 text-brass' : 'text-text-muted hover:text-text-secondary'
            }`}
            onClick={() => changeRisk(r.id)}
          >
            {r.label}
          </button>
        ))}
      </div>

      <p className="font-mono text-[10px] text-text-muted" data-testid="free-pool-route-explain">
        Route: {lastRouteExplain ?? routeMsg}
      </p>
      <p className="text-[10px] text-text-muted" data-testid="free-pool-risk-independence">
        Risk dial does not change cost pool; free-only never picks paid without break-glass.
      </p>
    </div>
  );
}
