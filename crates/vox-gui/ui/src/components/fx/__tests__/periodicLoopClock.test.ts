import { afterEach, describe, expect, it } from 'vitest';
import {
  LIVING_ROME_LOOP_PERIOD_MS,
  harmonicCos,
  harmonicSin,
  periodicProgress,
  pingPong01,
  resolvePeriodicPhase,
} from '../periodicLoopClock';

describe('periodicLoopClock', () => {
  afterEach(() => {
    delete (globalThis as { __VOX_DETERMINISTIC_LOOP_MS__?: number }).__VOX_DETERMINISTIC_LOOP_MS__;
  });

  it('produces identical phase and harmonic values at t=0, t=T, and t=2T', () => {
    const p0 = resolvePeriodicPhase(0);
    const pT = resolvePeriodicPhase(LIVING_ROME_LOOP_PERIOD_MS);
    const p2T = resolvePeriodicPhase(LIVING_ROME_LOOP_PERIOD_MS * 2);

    expect(p0.phase01).toBe(0);
    expect(pT.phase01).toBe(0);
    expect(p2T.phase01).toBe(0);
    expect(harmonicSin(p0.phase01, 3, 0.7)).toBe(harmonicSin(pT.phase01, 3, 0.7));
    expect(harmonicCos(p0.phase01, 5, 1.1)).toBe(harmonicCos(pT.phase01, 5, 1.1));
    expect(periodicProgress(p0.phase01, 2, 0.25)).toBe(periodicProgress(pT.phase01, 2, 0.25));
  });

  it('produces active intermediate motion at T/4 and T/2 and honors __VOX_DETERMINISTIC_LOOP_MS__', () => {
    (globalThis as { __VOX_DETERMINISTIC_LOOP_MS__?: number }).__VOX_DETERMINISTIC_LOOP_MS__ =
      LIVING_ROME_LOOP_PERIOD_MS / 4;
    const pQuarter = resolvePeriodicPhase(99999);
    expect(pQuarter.phase01).toBeCloseTo(0.25, 6);
    expect(harmonicSin(pQuarter.phase01, 1)).toBeCloseTo(1, 6);

    (globalThis as { __VOX_DETERMINISTIC_LOOP_MS__?: number }).__VOX_DETERMINISTIC_LOOP_MS__ =
      LIVING_ROME_LOOP_PERIOD_MS / 2;
    const pHalf = resolvePeriodicPhase(0);
    expect(pingPong01(pHalf.phase01)).toBeCloseTo(1, 6);
    expect(pingPong01(0)).toBe(0);
    expect(pingPong01(1)).toBe(0);
  });
});
