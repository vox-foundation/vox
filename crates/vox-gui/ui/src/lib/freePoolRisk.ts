/**
 * Free-pool product surface + risk dial helpers (v12.0 FREE/RISK).
 * Pure UI/policy layer — backend decide()/UsageTracker remain SSOT for live routing.
 */

export type CostPosture = 'auto' | 'local' | 'free_only' | 'frontier';

export type RiskLevel = 'observe' | 'assist' | 'agent' | 'autonomous';

export const RISK_LEVELS: { id: RiskLevel; label: string; plain: string }[] = [
  { id: 'observe', label: 'Observe', plain: 'Read-only suggestions' },
  { id: 'assist', label: 'Assist', plain: 'Edits need your OK' },
  { id: 'agent', label: 'Agent', plain: 'Can edit and run tools in scope' },
  { id: 'autonomous', label: 'Autonomous', plain: 'Highest autonomy — receipts still required' },
];

export type RouteTier = 'free' | 'local' | 'paid' | 'unknown';

export type RouteCandidate = {
  provider: string;
  model: string;
  tier: RouteTier;
  remainingFree?: number | null;
};

/**
 * FREE-01/04: Free-only mode fail-closes paid routes.
 * Exhaust path: free → local → break-glass (caller must not auto-pick paid).
 */
export function selectRouteUnderFreeOnly(
  candidates: RouteCandidate[],
  freeOnly: boolean,
): { ok: true; pick: RouteCandidate } | { ok: false; reason: string } {
  if (!freeOnly) {
    const pick = candidates[0];
    if (!pick) return { ok: false, reason: 'no candidates' };
    return { ok: true, pick };
  }
  const free = candidates.find((c) => c.tier === 'free' && (c.remainingFree == null || c.remainingFree > 0));
  if (free) return { ok: true, pick: free };
  const local = candidates.find((c) => c.tier === 'local');
  if (local) return { ok: true, pick: local };
  const paid = candidates.find((c) => c.tier === 'paid');
  if (paid) {
    return {
      ok: false,
      reason: `Free-only mode refuses paid route ${paid.provider}/${paid.model}; enable break-glass or local model`,
    };
  }
  return { ok: false, reason: 'no free or local candidates' };
}

/** RISK-03: risk level changes must not force paid tier. */
export function assertRiskIndependentOfCost(
  risk: RiskLevel,
  cost: CostPosture,
): { risk: RiskLevel; cost: CostPosture } {
  return { risk, cost };
}

export type PostureReceipt = {
  tsMs: number;
  kind: 'risk' | 'cost';
  from: string;
  to: string;
  note: string;
};

export function makePostureReceipt(
  kind: 'risk' | 'cost',
  from: string,
  to: string,
  note: string,
): PostureReceipt {
  return { tsMs: Date.now(), kind, from, to, note };
}

export const FREE_POOL_RECEIPT_EVENT = 'vox:free-pool-posture-receipt';

export function emitPostureReceipt(receipt: PostureReceipt): void {
  if (typeof window === 'undefined') return;
  window.dispatchEvent(new CustomEvent(FREE_POOL_RECEIPT_EVENT, { detail: receipt }));
}
