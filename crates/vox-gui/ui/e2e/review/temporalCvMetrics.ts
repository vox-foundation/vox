/**
 * Pure RGBA Temporal & Counterfactual Computer-Vision Metrics (`TEMPORAL-CV-01..05`).
 *
 * Evaluates lossless RGBA buffers from Playwright canvas captures for:
 *  1. Loop Closure PSNR (`frame[0]` vs `frame[T]`, target >= 42 dB).
 *  2. ROI Motion Energy / Mean Absolute Temporal Difference (proving `isStaticScene === false`).
 *  3. Out-of-Mask Water Leakage (`outOfMaskWaterFlowRatio <= 0.003` outside registered polygons).
 *  4. Sidebar-vs-Main Luminance Polarity Alignment (`sidebarMainPolarityMismatch === 0`).
 *  5. Counterfactual Load Scaling (`motionEnergy(highLoad) / motionEnergy(idle) >= 1.8`).
 */

import { pointInUvPolygon, type UvPoint } from '../../src/components/gamify/urbs/urbsSceneRig.v1';

export interface RgbaFrame {
  width: number;
  height: number;
  data: Uint8ClampedArray | number[];
}

export interface NormRect {
  u0: number;
  v0: number;
  u1: number;
  v1: number;
}

export function relativeLuminanceFromRgb(r: number, g: number, b: number): number {
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
}

export function computeSidebarMainPolarityMismatch(
  sidebarRgb: readonly [number, number, number],
  mainRgb: readonly [number, number, number],
): 0 | 1 {
  const sidebarLight = relativeLuminanceFromRgb(...sidebarRgb) > 0.35;
  const mainLight = relativeLuminanceFromRgb(...mainRgb) > 0.35;
  return sidebarLight === mainLight ? 0 : 1;
}

export function computePsnrDb(a: RgbaFrame, b: RgbaFrame): number {
  if (a.width !== b.width || a.height !== b.height || a.width <= 0 || a.height <= 0) {
    return 0;
  }
  const len = Math.min(a.data.length, b.data.length);
  if (len < 4) return 0;
  let mseSum = 0;
  let count = 0;
  for (let i = 0; i < len; i += 4) {
    const dr = (a.data[i]! - b.data[i]!) || 0;
    const dg = (a.data[i + 1]! - b.data[i + 1]!) || 0;
    const db = (a.data[i + 2]! - b.data[i + 2]!) || 0;
    mseSum += dr * dr + dg * dg + db * db;
    count += 3;
  }
  const mse = mseSum / Math.max(1, count);
  if (mse <= 1e-9) return 99.0;
  return Number((10 * Math.log10((255 * 255) / mse)).toFixed(3));
}

export function computeFramePairMad(
  a: RgbaFrame,
  b: RgbaFrame,
  roi: NormRect = { u0: 0, v0: 0, u1: 1, v1: 1 },
): number {
  if (a.width !== b.width || a.height !== b.height || a.width <= 0 || a.height <= 0) {
    return 0;
  }
  const xStart = Math.max(0, Math.floor(roi.u0 * a.width));
  const xEnd = Math.min(a.width, Math.ceil(roi.u1 * a.width));
  const yStart = Math.max(0, Math.floor(roi.v0 * a.height));
  const yEnd = Math.min(a.height, Math.ceil(roi.v1 * a.height));
  let diffSum = 0;
  let pxCount = 0;
  for (let y = yStart; y < yEnd; y++) {
    for (let x = xStart; x < xEnd; x++) {
      const idx = (y * a.width + x) * 4;
      const d =
        Math.abs((a.data[idx] ?? 0) - (b.data[idx] ?? 0)) +
        Math.abs((a.data[idx + 1] ?? 0) - (b.data[idx + 1] ?? 0)) +
        Math.abs((a.data[idx + 2] ?? 0) - (b.data[idx + 2] ?? 0));
      diffSum += d / 3;
      pxCount++;
    }
  }
  return pxCount > 0 ? Number((diffSum / pxCount).toFixed(4)) : 0;
}

export function computeBurstMotionEnergy(
  frames: readonly RgbaFrame[],
  roi?: NormRect,
): number {
  if (frames.length < 2) return 0;
  let total = 0;
  const base = frames[0]!;
  for (let i = 1; i < frames.length; i++) {
    total += computeFramePairMad(base, frames[i]!, roi);
  }
  return Number((total / (frames.length - 1)).toFixed(4));
}

function pointNearAnyUvPolygon(
  u: number,
  v: number,
  polygons: readonly (readonly UvPoint[])[],
  padUv: number,
): boolean {
  for (const poly of polygons) {
    if (pointInUvPolygon(u, v, poly)) return true;
    if (padUv > 0) {
      if (
        pointInUvPolygon(u + padUv, v, poly) ||
        pointInUvPolygon(u - padUv, v, poly) ||
        pointInUvPolygon(u, v + padUv, poly) ||
        pointInUvPolygon(u, v - padUv, poly)
      ) {
        return true;
      }
    }
  }
  return false;
}

/**
 * Measures fraction of active cyan/turquoise water-motion pixels across two frames
 * that land OUTSIDE registered water channel polygons (with small AA pad `0.012`).
 */
export function computeOutOfMaskWaterFlowRatio(
  frameA: RgbaFrame,
  frameB: RgbaFrame,
  waterPolygonsUv: readonly (readonly UvPoint[])[],
  panoNormRect: { u0: number; v0: number; uW: number; vH: number } = {
    u0: 0,
    v0: 0,
    uW: 1,
    vH: 1,
  },
  padUv = 0.012,
): { outOfMaskWaterFlowRatio: number; totalWaterMotionPixels: number; outOfMaskPixels: number } {
  const w = Math.min(frameA.width, frameB.width);
  const h = Math.min(frameA.height, frameB.height);
  if (w <= 0 || h <= 0) {
    return { outOfMaskWaterFlowRatio: 0, totalWaterMotionPixels: 0, outOfMaskPixels: 0 };
  }
  let totalWaterMotionPixels = 0;
  let outOfMaskPixels = 0;

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const idx = (y * w + x) * 4;
      const rA = frameA.data[idx] ?? 0;
      const gA = frameA.data[idx + 1] ?? 0;
      const bA = frameA.data[idx + 2] ?? 0;
      const rB = frameB.data[idx] ?? 0;
      const gB = frameB.data[idx + 1] ?? 0;
      const bB = frameB.data[idx + 2] ?? 0;
      const deltaC = Math.abs(gB - gA) + Math.abs(bB - bA);
      // Classify cyan/turquoise hydraulic motion (blue channel strictly leads red channel,
      // excluding dark sky crow silhouettes moving over blue sky)
      const brighterB = bA >= bB ? bA : bB;
      const brighterG = bA >= bB ? gA : gB;
      const brighterR = bA >= bB ? rA : rB;
      const darkerLuma = Math.min(rA + gA + bA, rB + gB + bB) / 3;
      const isCyanWaterDelta =
        deltaC > 28 &&
        brighterG >= 145 &&
        brighterB >= 165 &&
        brighterB > brighterR + 24 &&
        brighterG > brighterR + 18 &&
        brighterG >= brighterB - 32 &&
        darkerLuma > 55;
      if (!isCyanWaterDelta) continue;

      totalWaterMotionPixels++;
      const canvasU = (x + 0.5) / w;
      const canvasV = (y + 0.5) / h;
      const panoU = (canvasU - panoNormRect.u0) / Math.max(1e-6, panoNormRect.uW);
      const panoV = (canvasV - panoNormRect.v0) / Math.max(1e-6, panoNormRect.vH);
      if (!pointNearAnyUvPolygon(panoU, panoV, waterPolygonsUv, padUv)) {
        outOfMaskPixels++;
      }
    }
  }

  const ratio =
    totalWaterMotionPixels > 0
      ? Number((outOfMaskPixels / totalWaterMotionPixels).toFixed(4))
      : 0;
  return {
    outOfMaskWaterFlowRatio: ratio,
    totalWaterMotionPixels,
    outOfMaskPixels,
  };
}
