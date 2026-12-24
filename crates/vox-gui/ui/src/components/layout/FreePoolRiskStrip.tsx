import React, { useEffect, useRef, useState } from 'react';
import {
  RISK_LEVELS,
  type CostPosture,
  type RiskLevel,
  emitPostureReceipt,
  makePostureReceipt,
  selectRouteUnderFreeOnly,
  type RouteCandidate,
} from '../../lib/freePoolRisk';
import {
  getFreePoolBudgets,
  setSessionChatPosture,
  voxTransport,
} from '../../transport';

const COST_OPTIONS: { id: CostPosture; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'local', label: 'Local' },
  { id: 'free_only', label: 'Free only' },
  { id: 'frontier', label: 'Frontier OK' },
];

const DEFAULT_FREE_BUDGETS: { label: string; remaining: number }[] = [
  { label: 'OpenRouter :free', remaining: 0 },
  { label: 'Local/MENS', remaining: Number.POSITIVE_INFINITY },
];

const DEFAULT_CANDIDATES: RouteCandidate[] = [
  { provider: 'openrouter', model: 'free', tier: 'free', remainingFree: 1 },
  { provider: 'local', model: 'mens', tier: 'local' },
  { provider: 'openrouter', model: 'paid', tier: 'paid' },
];

export interface FreePoolRiskStripProps {
  /** Optional live free remaining tokens by pool label. */
  freeBudgets?: { label: string; remaining: number }[];
  /** Last route explain line. */
  lastRouteExplain?: string | null;
  initialCost?: CostPosture;
  initialRisk?: RiskLevel;
  candidates?: RouteCandidate[];
  /** Active chat session for posture RPC (RISK-02/04). */
  sessionId?: string | null;
  /** When true, poll explain_routing for FREE-03 live explain. */
  liveExplain?: boolean;
  onCostChange?: (c: CostPosture) => void;
  onRiskChange?: (r: RiskLevel) => void;
}

/**
 * Product surface for free multi-API + risk dial (v12.0 FREE/RISK).
 * Independent controls; free-only never auto-selects paid.
 */
export function FreePoolRiskStrip({
  freeBudgets = DEFAULT_FREE_BUDGETS,
  lastRouteExplain = null,
  initialCost = 'free_only',
  initialRisk = 'assist',
  candidates = DEFAULT_CANDIDATES,
  sessionId = null,
  liveExplain = true,
  onCostChange,
  onRiskChange,
}: FreePoolRiskStripProps) {
  const [cost, setCost] = useState<CostPosture>(initialCost);
  const [risk, setRisk] = useState<RiskLevel>(initialRisk);
  const [routeMsg, setRouteMsg] = useState<string>('');
  const [liveBudgets, setLiveBudgets] = useState(freeBudgets);
  const [liveCandidates, setLiveCandidates] = useState<RouteCandidate[]>(candidates);
  const [budgetSource, setBudgetSource] = useState<string | null>(null);
  const trackerLoadedRef = useRef(false);

  useEffect(() => {
    setLiveBudgets(freeBudgets);
  }, [freeBudgets]);

  useEffect(() => {
    setLiveCandidates(candidates);
  }, [candidates]);

  useEffect(() => {
    const freeOnly = cost === 'free_only';
    const decision = selectRouteUnderFreeOnly(liveCandidates, freeOnly);
    if (decision.ok) {
      setRouteMsg(`${decision.pick.provider}/${decision.pick.model} (${decision.pick.tier})`);
    } else {
      setRouteMsg('reason' in decision ? decision.reason : 'no route available');
    }
  }, [cost, liveCandidates]);

  // FREE-02: bind UsageTracker remaining quotas when backend is available.
  useEffect(() => {
    if (!liveExplain) return;
    let cancelled = false;
    void getFreePoolBudgets()
      .then((res) => {
        if (cancelled || !res || !Array.isArray(res.pools) || res.pools.length === 0) return;
        trackerLoadedRef.current = true;
        setBudgetSource(res.source);
        if (freeBudgets === DEFAULT_FREE_BUDGETS) {
          setLiveBudgets(
            res.pools.map((p) => ({
              label: p.label,
              remaining: p.unlimited ? Number.POSITIVE_INFINITY : p.remaining,
            })),
          );
        }
        if (candidates === DEFAULT_CANDIDATES) {
          setLiveCandidates(
            res.pools.map((p) => ({
              provider: p.provider,
              model: p.model,
              tier: p.tier === 'cloud' ? 'paid' : p.tier,
              remainingFree: p.unlimited ? Number.POSITIVE_INFINITY : p.remaining,
            })),
          );
        }
      })
      .catch(() => {
        /* offline / mock — keep local fallback */
      });
    return () => {
      cancelled = true;
    };
  }, [liveExplain, freeBudgets, candidates]);

  // FREE-03: live routing explain when backend is available.
  useEffect(() => {
    if (!liveExplain) return;
    let cancelled = false;
    const mode = cost === 'free_only' ? 'free' : cost === 'local' ? 'local' : cost === 'frontier' ? 'frontier' : 'auto';
    void voxTransport.explainRouting(mode, 'axis free-pool strip', 1)
      .then((ex) => {
        if (cancelled || !ex) return;
        const chosen =
          typeof ex.chosen === 'string'
            ? ex.chosen
            : ex.chosen && typeof ex.chosen === 'object'
              ? JSON.stringify(ex.chosen)
              : 'n/a';
        setRouteMsg(`explain: ${chosen} (${ex.mode}; ${ex.total_models} models)`);
        // Only fall back to candidate-count proxy when UsageTracker budgets did not load.
        if (!trackerLoadedRef.current) {
          const freeCount = Array.isArray(ex.candidates)
            ? ex.candidates.filter((c) => {
                const s = typeof c === 'string' ? c : JSON.stringify(c);
                return /:free|free.?tier|local/i.test(s);
              }).length
            : 0;
          setLiveBudgets((prev) =>
            prev.map((b) =>
              b.label.toLowerCase().includes('openrouter')
                ? { ...b, remaining: freeCount }
                : b,
            ),
          );
        }
      })
      .catch(() => {
        /* offline / mock — keep local policy message */
      });
    return () => {
      cancelled = true;
    };
  }, [cost, liveExplain]);

  const changeCost = (next: CostPosture) => {
    const rec = makePostureReceipt('cost', cost, next, 'Free-pool strip');
    emitPostureReceipt(rec);
    setCost(next);
    onCostChange?.(next);
    const tier =
      next === 'free_only' ? 'free' : next === 'local' ? 'local' : next === 'frontier' ? 'frontier' : null;
    void setSessionChatPosture(sessionId, {
      tier,
      mode: next === 'free_only' ? 'free_only' : next,
    }).catch(() => {});
  };

  const changeRisk = (next: RiskLevel) => {
    const rec = makePostureReceipt('risk', risk, next, 'Risk dial — audit remains on');
    emitPostureReceipt(rec);
    setRisk(next);
    onRiskChange?.(next);
    // RISK-02/04: posture RPC + river receipt; never couples to paid models.
    void setSessionChatPosture(sessionId, { risk: next }).catch(() => {});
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

      <div className="flex flex-wrap items-center gap-2" data-testid="free-pool-budgets" data-source={budgetSource ?? 'default'}>
        <span className="uppercase tracking-[0.08em] text-text-muted">Free pools</span>
        {liveBudgets.map((b) => (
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
