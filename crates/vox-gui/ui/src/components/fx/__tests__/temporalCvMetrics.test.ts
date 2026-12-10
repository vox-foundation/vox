import { describe, expect, it } from 'vitest';
import {
  computeBurstMotionEnergy,
  computeOutOfMaskWaterFlowRatio,
  computePsnrDb,
  computeSidebarMainPolarityMismatch,
} from '../../../../e2e/review/temporalCvMetrics';

describe('temporalCvMetrics', () => {
  it('detects sidebar/main dark-vs-light polarity mismatch and exact match', () => {
    // Dark navy sidebar vs light Carrara main -> mismatch = 1
    expect(computeSidebarMainPolarityMismatch([28, 36, 49], [250, 246, 238])).toBe(1);
    // Light Carrara sidebar vs light Carrara main -> mismatch = 0
    expect(computeSidebarMainPolarityMismatch([245, 239, 226], [250, 246, 238])).toBe(0);
    // Dark slate sidebar vs dark basalt main -> mismatch = 0
    expect(computeSidebarMainPolarityMismatch([11, 17, 32], [15, 19, 24])).toBe(0);
  });

  it('computes high PSNR for identical frames and flags out-of-mask cyan rays', () => {
    const w = 40;
    const h = 40;
    const a = new Uint8ClampedArray(w * h * 4).fill(120);
    const b = new Uint8ClampedArray(a);

    expect(computePsnrDb({ width: w, height: h, data: a }, { width: w, height: h, data: b })).toBe(99);

    const waterPoly: readonly (readonly [number, number])[] = [
      [0.4, 0.2],
      [0.6, 0.2],
      [0.6, 0.8],
      [0.4, 0.8],
    ];

    // Inside water channel cyan sparkle at (u=0.5, v=0.5) => pixel (20, 20)
    const inIdx = (20 * w + 20) * 4;
    b[inIdx] = 100;
    b[inIdx + 1] = 230;
    b[inIdx + 2] = 250;

    const cleanRes = computeOutOfMaskWaterFlowRatio(
      { width: w, height: h, data: a },
      { width: w, height: h, data: b },
      [waterPoly],
    );
    expect(cleanRes.outOfMaskWaterFlowRatio).toBe(0);

    // Out-of-mask roof ray at (u=0.1, v=0.1) => pixel (4, 4)
    const outIdx = (4 * w + 4) * 4;
    b[outIdx] = 90;
    b[outIdx + 1] = 225;
    b[outIdx + 2] = 250;

    const leakRes = computeOutOfMaskWaterFlowRatio(
      { width: w, height: h, data: a },
      { width: w, height: h, data: b },
      [waterPoly],
    );
    expect(leakRes.outOfMaskWaterFlowRatio).toBeGreaterThan(0.4);
    expect(
      computeBurstMotionEnergy([
        { width: w, height: h, data: a },
        { width: w, height: h, data: b },
      ]),
    ).toBeGreaterThan(0);
  });
});
