import { describe, expect, it } from 'vitest';
import {
  assertRiskIndependentOfCost,
  selectRouteUnderFreeOnly,
  makePostureReceipt,
} from './freePoolRisk';

describe('freePoolRisk (FREE/RISK)', () => {
  const candidates = [
    { provider: 'openrouter', model: 'x:free', tier: 'free' as const, remainingFree: 1000 },
    { provider: 'local', model: 'mens', tier: 'local' as const },
    { provider: 'openrouter', model: 'gpt-paid', tier: 'paid' as const },
  ];

  it('FREE-01 prefers free then local under free-only', () => {
    const r = selectRouteUnderFreeOnly(candidates, true);
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.pick.tier).toBe('free');
  });

  it('FREE-04 fail-closes paid when free+local exhausted', () => {
    const r = selectRouteUnderFreeOnly(
      [{ provider: 'or', model: 'p', tier: 'paid' }],
      true,
    );
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.reason).toMatch(/refuses paid/i);
  });

  it('falls back to local when free empty', () => {
    const r = selectRouteUnderFreeOnly(
      [
        { provider: 'or', model: 'f', tier: 'free', remainingFree: 0 },
        { provider: 'local', model: 'mens', tier: 'local' },
        { provider: 'or', model: 'p', tier: 'paid' },
      ],
      true,
    );
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.pick.tier).toBe('local');
  });

  it('RISK-03 keeps risk independent of cost', () => {
    const pair = assertRiskIndependentOfCost('autonomous', 'free_only');
    expect(pair.risk).toBe('autonomous');
    expect(pair.cost).toBe('free_only');
  });

  it('RISK-04 posture receipt shape', () => {
    const rec = makePostureReceipt('risk', 'assist', 'agent', 'user dial');
    expect(rec.kind).toBe('risk');
    expect(rec.from).toBe('assist');
    expect(rec.to).toBe('agent');
  });
});
