/**
 * Modular, Reusable Photorealistic Diegetic FX Engine (`AXIS-FX-01..04`).
 *
 * Provides composable 2D Canvas atmospheric, lighting, hydraulic, and perspective-integrated
 * procession passes shared across `LudusSandbox` (`Urbs`), `Dashboard`, `HarnessRiverPanel`,
 * `AgentFlow`, and `Oratio`.
 *
 * Design invariants (`v10.5` Periodic Living Rome):
 * - Every time-varying harmonic & progress curve derives from `resolvePeriodicPhase(timeMs)`
 *   over `LIVING_ROME_LOOP_PERIOD_MS = 8000`, guaranteeing exact `frame[0] === frame[T]` closure.
 * - Perspective foreshortening (`depthScaleFromUvV`) + aerial-perspective haze integration so
 *   marching legionaries, citizens, and couriers belong physically to painted stone streets.
 * - Zero idle circular rings painted over rooftops (`renderInteractiveMonumentBeaconsAndHalo`
 *   ignites only on hover/selection).
 */

import {
  harmonicCos,
  harmonicSin,
  periodicProgress,
  pingPong01,
  resolvePeriodicPhase,
} from './periodicLoopClock';

export interface FxBoundsRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface FxWaterChannelSpec {
  uvPoints: readonly (readonly [number, number])[];
  widthPx: number;
  flowSpeed: number;
  tint?: 'turquoise' | 'gold' | 'emerald';
}

export interface FxMistPoolSpec {
  uv: readonly [number, number];
  radiusPx: number;
  plumeHeightPx?: number;
}

export interface FxProcessionRouteSpec {
  uvPoints: readonly (readonly [number, number])[];
  count: number;
  caste: 'legionary' | 'senator' | 'scholar' | 'artisan';
  speed?: number;
  cyclesPerPeriod?: number;
}

function clamp01(v: number): number {
  return Math.max(0, Math.min(1, v));
}

export function depthScaleFromUvV(v: number): number {
  const clamped = clamp01(v);
  return 0.42 + 0.84 * Math.pow(clamped, 1.32);
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  const full =
    clean.length === 3
      ? clean
          .split('')
          .map((c) => c + c)
          .join('')
      : clean;
  const n = parseInt(full, 16);
  if (Number.isNaN(n)) return [212, 175, 55];
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function mixRgbWithAerialHaze(
  rgb: readonly [number, number, number],
  hazeAmount: number,
  isDark = false,
): string {
  const target = isDark ? [26, 36, 52] : [238, 229, 212];
  const h = clamp01(hazeAmount);
  const r = Math.round(rgb[0] * (1 - h) + target[0]! * h);
  const g = Math.round(rgb[1] * (1 - h) + target[1]! * h);
  const b = Math.round(rgb[2] * (1 - h) + target[2]! * h);
  return `rgb(${r}, ${g}, ${b})`;
}

export function sampleUvPath(
  bounds: FxBoundsRect,
  uvPoints: readonly (readonly [number, number])[],
  tRaw: number,
): { x: number; y: number; u: number; v: number; angle: number } {
  const t = clamp01(tRaw);
  if (uvPoints.length === 0) {
    return { x: bounds.x, y: bounds.y, u: 0, v: 0, angle: 0 };
  }
  if (uvPoints.length === 1) {
    const p = uvPoints[0]!;
    return {
      x: bounds.x + p[0] * bounds.width,
      y: bounds.y + p[1] * bounds.height,
      u: p[0],
      v: p[1],
      angle: 0,
    };
  }
  const pts = uvPoints.map(([u, v]) => ({
    x: bounds.x + u * bounds.width,
    y: bounds.y + v * bounds.height,
    u,
    v,
  }));
  let totalLen = 0;
  const segLens: number[] = [];
  for (let i = 0; i < pts.length - 1; i++) {
    const dx = pts[i + 1]!.x - pts[i]!.x;
    const dy = pts[i + 1]!.y - pts[i]!.y;
    const len = Math.hypot(dx, dy);
    segLens.push(len);
    totalLen += len;
  }
  if (totalLen <= 0.001) {
    return { x: pts[0]!.x, y: pts[0]!.y, u: pts[0]!.u, v: pts[0]!.v, angle: 0 };
  }
  let target = t * totalLen;
  for (let i = 0; i < segLens.length; i++) {
    const len = segLens[i]!;
    if (target <= len || i === segLens.length - 1) {
      const localT = len > 0.0001 ? clamp01(target / len) : 0;
      const a = pts[i]!;
      const b = pts[i + 1]!;
      return {
        x: a.x + (b.x - a.x) * localT,
        y: a.y + (b.y - a.y) * localT,
        u: a.u + (b.u - a.u) * localT,
        v: a.v + (b.v - a.v) * localT,
        angle: Math.atan2(b.y - a.y, b.x - a.x),
      };
    }
    target -= len;
  }
  const last = pts[pts.length - 1]!;
  return { x: last.x, y: last.y, u: last.u, v: last.v, angle: 0 };
}

/**
 * 1. Sunlit Golden Crepuscular God-Rays (`screen` blend, strictly periodic `frame[0] === frame[T]`).
 */
export function renderSunlitGodRays(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  timeMs: number,
  intensity = 1,
): void {
  if (bounds.width < 16 || bounds.height < 16 || intensity <= 0.01) return;
  ctx.save();
  if ('globalCompositeOperation' in ctx) {
    ctx.globalCompositeOperation = 'screen';
  }
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const hasLinearGrad = typeof ctx.createLinearGradient === 'function';

  const shafts = [
    { u0: 0.14, spread: 0.12, kSway: 1, phase: 0.0, alpha: 0.09 },
    { u0: 0.44, spread: 0.14, kSway: 1, phase: 1.7, alpha: 0.08 },
    { u0: 0.74, spread: 0.11, kSway: 1, phase: 3.1, alpha: 0.07 },
  ];

  for (const s of shafts) {
    const sway = harmonicSin(phase01, s.kSway, s.phase) * 0.018;
    const pulse = 0.84 + 0.16 * harmonicCos(phase01, 2, s.phase);
    const topX = bounds.x + (s.u0 + sway) * bounds.width;
    const topW = s.spread * bounds.width;
    const botShift = bounds.height * 0.36;
    const botW = topW * 1.45;
    const a = clamp01(s.alpha * pulse * intensity);

    if (hasLinearGrad && typeof ctx.closePath === 'function') {
      const grad = ctx.createLinearGradient(topX, bounds.y, topX + botShift, bounds.y + bounds.height);
      grad.addColorStop(0, `rgba(255, 245, 206, ${a.toFixed(3)})`);
      grad.addColorStop(0.55, `rgba(244, 212, 124, ${(a * 0.5).toFixed(3)})`);
      grad.addColorStop(1, 'rgba(244, 212, 124, 0)');
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.moveTo(topX - topW * 0.5, bounds.y);
      ctx.lineTo(topX + topW * 0.5, bounds.y);
      ctx.lineTo(topX + botShift + botW * 0.5, bounds.y + bounds.height);
      ctx.lineTo(topX + botShift - botW * 0.5, bounds.y + bounds.height);
      ctx.closePath();
      ctx.fill();
    }
  }

  ctx.restore();
}

/**
 * 2. Multi-Octave Water Caustics + Rising Waterfall Mist Plumes (integer-harmonic periodic loop).
 */
export function renderPhotorealWaterCausticsAndMist(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  channels: readonly FxWaterChannelSpec[],
  pools: readonly FxMistPoolSpec[],
  timeMs: number,
  intensity = 1,
): void {
  if (bounds.width < 16 || bounds.height < 16 || intensity <= 0.01) return;
  ctx.save();
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const scale = Math.max(0.65, Math.min(1.35, bounds.width / 1100));

  for (let cIdx = 0; cIdx < channels.length; cIdx++) {
    const ch = channels[cIdx]!;
    if (ch.uvPoints.length < 2) continue;
    const pts = ch.uvPoints.map(([u, v]) => ({
      x: bounds.x + u * bounds.width,
      y: bounds.y + v * bounds.height,
      v,
    }));
    const avgV = pts.reduce((acc, p) => acc + p.v, 0) / pts.length;
    const depthW = ch.widthPx * scale * depthScaleFromUvV(avgV);
    const cyclesInt = Math.max(1, Math.min(4, Math.round(ch.flowSpeed * 3)));

    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.strokeStyle =
      ch.tint === 'gold'
        ? `rgba(212, 175, 55, ${clamp01(0.28 * intensity).toFixed(3)})`
        : ch.tint === 'emerald'
          ? `rgba(27, 107, 58, ${clamp01(0.26 * intensity).toFixed(3)})`
          : `rgba(56, 189, 216, ${clamp01(0.24 * intensity).toFixed(3)})`;
    ctx.lineWidth = Math.max(1.4, depthW);
    ctx.beginPath();
    ctx.moveTo(pts[0]!.x, pts[0]!.y);
    for (let i = 1; i < pts.length; i++) {
      const prev = pts[i - 1]!;
      const cur = pts[i]!;
      ctx.quadraticCurveTo(prev.x, prev.y, (prev.x + cur.x) * 0.5, (prev.y + cur.y) * 0.5);
    }
    ctx.lineTo(pts[pts.length - 1]!.x, pts[pts.length - 1]!.y);
    ctx.stroke();

    const waveletCount = Math.max(6, Math.min(18, Math.round(pts.length * 3 * Math.max(0.75, intensity))));
    for (let w = 0; w < waveletCount; w++) {
      const progress = periodicProgress(phase01, cyclesInt, w / waveletCount + cIdx * 0.17);
      const sample = sampleUvPath(bounds, ch.uvPoints, progress);
      const localScale = scale * depthScaleFromUvV(sample.v);
      const env = Math.sin(progress * Math.PI);
      const rx = Math.max(2.6, depthW * 0.56 * (0.75 + 0.35 * env));
      const ry = Math.max(0.75, depthW * 0.14);
      const sway = harmonicSin(phase01, 4, w * 1.7 + cIdx) * depthW * 0.14;
      const wx = sample.x - Math.sin(sample.angle) * sway;
      const wy = sample.y + Math.cos(sample.angle) * sway;
      const glintAlpha = clamp01((0.30 + 0.36 * env) * intensity);

      ctx.fillStyle =
        w % 2 === 0
          ? `rgba(240, 253, 255, ${glintAlpha.toFixed(3)})`
          : `rgba(253, 232, 160, ${(glintAlpha * 0.78).toFixed(3)})`;
      ctx.beginPath();
      ctx.ellipse(wx, wy, rx, ry, sample.angle, 0, Math.PI * 2);
      ctx.fill();

      if (w % 2 === 0) {
        ctx.fillStyle = `rgba(255, 255, 250, ${(glintAlpha * 0.9).toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(wx, wy, Math.max(0.75, 1.15 * localScale), 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  const hasRadial = typeof ctx.createRadialGradient === 'function';
  for (let pIdx = 0; pIdx < pools.length; pIdx++) {
    const pool = pools[pIdx]!;
    const cx = bounds.x + pool.uv[0] * bounds.width;
    const cy = bounds.y + pool.uv[1] * bounds.height;
    const baseR = pool.radiusPx * scale;
    const plumeH = (pool.plumeHeightPx ?? pool.radiusPx * 1.1) * scale;

    for (let ring = 0; ring < 3; ring++) {
      const rp = periodicProgress(phase01, 3, pIdx * 0.37 + ring / 3);
      const rx = baseR * (0.35 + rp * 1.05);
      const ry = rx * 0.44;
      ctx.strokeStyle = `rgba(240, 253, 255, ${clamp01((1 - rp) * 0.54 * intensity).toFixed(3)})`;
      ctx.lineWidth = Math.max(0.9, 1.25 * scale);
      ctx.beginPath();
      ctx.ellipse(cx, cy, rx, ry, 0, 0, Math.PI * 2);
      ctx.stroke();
    }

    for (let puff = 0; puff < 4; puff++) {
      const life = periodicProgress(phase01, 3, puff * 0.25 + pIdx * 0.19);
      const driftX = harmonicSin(phase01, 2, puff * 2.1 + pIdx) * baseR * 0.22;
      const py = cy - life * plumeH;
      const pr = baseR * (0.42 + life * 0.55);
      const alpha = Math.sin(life * Math.PI) * 0.32 * Math.min(1.4, intensity);
      if (hasRadial) {
        const g = ctx.createRadialGradient(cx + driftX, py, 0, cx + driftX, py, pr);
        g.addColorStop(0, `rgba(255, 253, 246, ${clamp01(alpha).toFixed(3)})`);
        g.addColorStop(0.55, `rgba(224, 244, 250, ${clamp01(alpha * 0.52).toFixed(3)})`);
        g.addColorStop(1, 'rgba(224, 244, 250, 0)');
        ctx.fillStyle = g;
      } else {
        ctx.fillStyle = `rgba(255, 253, 246, ${clamp01(alpha * 0.5).toFixed(3)})`;
      }
      ctx.beginPath();
      ctx.arc(cx + driftX, py, pr, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  ctx.restore();
}

/**
 * 3. Warm Flickering Torch & Temple Brazier Light Pools (`screen` blend, periodic).
 */
export function renderDiegeticTorchAndBrazierPools(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  anchorsUv: readonly (readonly [number, number])[],
  timeMs: number,
  activeBoost = 1,
): void {
  if (bounds.width < 16 || bounds.height < 16 || anchorsUv.length === 0) return;
  ctx.save();
  if ('globalCompositeOperation' in ctx) {
    ctx.globalCompositeOperation = 'screen';
  }
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const scale = Math.max(0.65, Math.min(1.35, bounds.width / 1100));
  const hasRadial = typeof ctx.createRadialGradient === 'function';

  for (let i = 0; i < anchorsUv.length; i++) {
    const [u, v] = anchorsUv[i]!;
    const dScale = depthScaleFromUvV(v);
    const x = bounds.x + u * bounds.width;
    const y = bounds.y + v * bounds.height;
    const flicker =
      0.84 +
      0.10 * harmonicSin(phase01, 7, i * 2.1) +
      0.06 * harmonicCos(phase01, 13, i * 3.4);
    const radius = 24 * scale * dScale * flicker * Math.min(1.45, activeBoost);
    const coreAlpha = clamp01(0.36 * flicker * Math.min(1.4, activeBoost));

    if (hasRadial) {
      const grad = ctx.createRadialGradient(x, y, 0, x, y, radius);
      grad.addColorStop(0, `rgba(255, 232, 158, ${coreAlpha.toFixed(3)})`);
      grad.addColorStop(0.45, `rgba(245, 158, 11, ${(coreAlpha * 0.48).toFixed(3)})`);
      grad.addColorStop(1, 'rgba(245, 158, 11, 0)');
      ctx.fillStyle = grad;
    } else {
      ctx.fillStyle = `rgba(255, 214, 120, ${(coreAlpha * 0.4).toFixed(3)})`;
    }
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, Math.PI * 2);
    ctx.fill();

    const emberCount = activeBoost > 1.1 ? 3 : 1;
    for (let e = 0; e < emberCount; e++) {
      const emberLife = periodicProgress(phase01, 5, i * 0.31 + e * 0.33);
      const ex = x + harmonicSin(phase01, 4, i + e * 1.4) * 4 * dScale;
      const ey = y - emberLife * 16 * scale * dScale;
      ctx.fillStyle = `rgba(254, 240, 138, ${((1 - emberLife) * 0.72).toFixed(3)})`;
      ctx.beginPath();
      ctx.arc(ex, ey, Math.max(0.85, 1.35 * scale * dScale), 0, Math.PI * 2);
      ctx.fill();
    }
  }

  ctx.restore();
}

/**
 * 4. Perspective-Integrated Roman Legionary & Citizen Procession (strictly periodic ping-pong closure).
 */
export function renderPerspectiveIntegratedProcession(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  routes: readonly FxProcessionRouteSpec[],
  timeMs: number,
  activeBoost = 1,
  isDark = false,
): void {
  if (bounds.width < 16 || bounds.height < 16) return;
  ctx.save();
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const resScale = Math.max(0.62, Math.min(1.28, bounds.width / 1180));
  const cyclesPerPeriod = activeBoost >= 1.35 ? 2 : 1;

  const drawQueue: {
    x: number;
    y: number;
    v: number;
    dirX: number;
    caste: FxProcessionRouteSpec['caste'];
    stridePhaseRad: number;
    isLeader: boolean;
  }[] = [];

  for (let rIdx = 0; rIdx < routes.length; rIdx++) {
    const route = routes[rIdx]!;
    const routeCycles = route.cyclesPerPeriod ?? cyclesPerPeriod;
    for (let i = 0; i < route.count; i++) {
      const rawProg = periodicProgress(
        phase01,
        routeCycles,
        i / Math.max(1, route.count) + rIdx * 0.13,
      );
      const goingForward = rawProg <= 0.5;
      const uProg = pingPong01(rawProg);
      const sample = sampleUvPath(bounds, route.uvPoints, uProg);
      const dScale = depthScaleFromUvV(sample.v) * resScale;
      const laneOffset = ((i % 2) - 0.5) * 3.4 * dScale;
      const px = sample.x - Math.sin(sample.angle) * laneOffset;
      const py = sample.y + Math.cos(sample.angle) * laneOffset;
      const dirX = (goingForward ? 1 : -1) * (Math.cos(sample.angle) >= 0 ? 1 : -1);

      drawQueue.push({
        x: px,
        y: py,
        v: sample.v,
        dirX,
        caste: route.caste,
        stridePhaseRad: Math.PI * 2 * 10 * routeCycles * phase01 + i * 1.9 + rIdx,
        isLeader: i === 0,
      });
    }
  }

  drawQueue.sort((a, b) => a.y - b.y);

  for (const f of drawQueue) {
    const s = depthScaleFromUvV(f.v) * resScale;
    const haze = clamp01((0.76 - f.v) * 0.42);
    const bobY = Math.abs(Math.sin(f.stridePhaseRad)) * 1.15 * s;
    const stride = Math.sin(f.stridePhaseRad) * 1.45 * s;

    ctx.fillStyle = isDark
      ? `rgba(8, 12, 18, ${(0.48 * (1 - haze * 0.4)).toFixed(3)})`
      : `rgba(38, 27, 16, ${(0.36 * (1 - haze * 0.45)).toFixed(3)})`;
    ctx.beginPath();
    ctx.ellipse(f.x + 2.2 * s, f.y + 0.8 * s, 3.8 * s, 1.35 * s, 0.32, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = mixRgbWithAerialHaze([78, 54, 34], haze, isDark);
    ctx.lineWidth = Math.max(0.85, 1.08 * s);
    ctx.lineCap = 'round';
    ctx.beginPath();
    ctx.moveTo(f.x - 0.7 * s, f.y - 2.4 * s - bobY * 0.4);
    ctx.lineTo(f.x - stride, f.y + 0.6 * s);
    ctx.moveTo(f.x + 0.7 * s, f.y - 2.4 * s - bobY * 0.4);
    ctx.lineTo(f.x + stride, f.y + 0.6 * s);
    ctx.stroke();

    const baseRgb: [number, number, number] =
      f.caste === 'legionary'
        ? [152, 36, 32]
        : f.caste === 'senator'
          ? [245, 238, 222]
          : f.caste === 'scholar'
            ? [194, 144, 46]
            : [148, 98, 52];
    ctx.fillStyle = mixRgbWithAerialHaze(baseRgb, haze, isDark);
    ctx.beginPath();
    ctx.ellipse(f.x, f.y - 4.4 * s - bobY, 2.2 * s, 3.2 * s, 0, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = `rgba(255, 243, 201, ${(0.62 * (1 - haze * 0.35)).toFixed(3)})`;
    ctx.lineWidth = Math.max(0.6, 0.75 * s);
    ctx.beginPath();
    ctx.arc(f.x, f.y - 4.5 * s - bobY, 2.05 * s, Math.PI * 0.95, Math.PI * 1.78);
    ctx.stroke();

    if (f.caste === 'legionary') {
      const sx = f.x + f.dirX * 1.75 * s;
      const sy = f.y - 4.1 * s - bobY;
      ctx.fillStyle = mixRgbWithAerialHaze([194, 146, 48], haze * 0.8, isDark);
      ctx.beginPath();
      ctx.ellipse(sx, sy, 1.25 * s, 2.35 * s, f.dirX * 0.14, 0, Math.PI * 2);
      ctx.fill();
    }

    const headRgb: [number, number, number] =
      f.caste === 'legionary' ? [210, 170, 72] : [226, 188, 150];
    ctx.fillStyle = mixRgbWithAerialHaze(headRgb, haze, isDark);
    ctx.beginPath();
    ctx.arc(f.x, f.y - 8.2 * s - bobY, 1.45 * s, 0, Math.PI * 2);
    ctx.fill();

    if (f.isLeader && (f.caste === 'legionary' || f.caste === 'scholar')) {
      const poleX = f.x + f.dirX * 2.1 * s;
      const poleTopY = f.y - 14.2 * s - bobY;
      ctx.strokeStyle = mixRgbWithAerialHaze([212, 175, 55], haze * 0.6, isDark);
      ctx.lineWidth = Math.max(0.75, 0.95 * s);
      ctx.beginPath();
      ctx.moveTo(poleX, f.y - 1.2 * s - bobY);
      ctx.lineTo(poleX, poleTopY);
      ctx.stroke();

      const flutter = Math.sin(f.stridePhaseRad * 0.8) * 1.2 * s;
      ctx.fillStyle = mixRgbWithAerialHaze(
        f.caste === 'legionary' ? [158, 38, 34] : [197, 155, 39],
        haze * 0.6,
        isDark,
      );
      ctx.beginPath();
      ctx.moveTo(poleX, poleTopY + 1.0 * s);
      ctx.quadraticCurveTo(
        poleX - f.dirX * 2.6 * s,
        poleTopY + 1.8 * s + flutter * 0.5,
        poleX - f.dirX * 4.8 * s,
        poleTopY + 2.5 * s + flutter,
      );
      ctx.lineTo(poleX, poleTopY + 3.8 * s);
      ctx.fill();
    }
  }

  ctx.restore();
}

/**
 * 5. Laminar Telemetry Pulse Filaments (periodic closure `frame[0] === frame[T]`).
 */
export function renderAtmosphericTelemetryPulse(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  conduitsUv: readonly (readonly (readonly [number, number])[])[],
  timeMs: number,
  accentHex = '#D4AF37',
): void {
  if (bounds.width < 16 || bounds.height < 16 || conduitsUv.length === 0) return;
  ctx.save();
  if ('globalCompositeOperation' in ctx) {
    ctx.globalCompositeOperation = 'screen';
  }
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const [r, g, b] = hexToRgb(accentHex);
  const scale = Math.max(0.7, Math.min(1.35, bounds.width / 1000));
  const hasRadial = typeof ctx.createRadialGradient === 'function';

  for (let i = 0; i < conduitsUv.length; i++) {
    const ptsUv = conduitsUv[i]!;
    if (ptsUv.length < 2) continue;
    for (let bead = 0; bead < 2; bead++) {
      const progress = periodicProgress(phase01, 2, i * 0.21 + bead * 0.5);
      const sample = sampleUvPath(bounds, ptsUv, progress);
      const glowR = 11 * scale;
      if (hasRadial) {
        const grad = ctx.createRadialGradient(sample.x, sample.y, 0, sample.x, sample.y, glowR);
        grad.addColorStop(0, 'rgba(255, 250, 224, 0.85)');
        grad.addColorStop(0.4, `rgba(${r}, ${g}, ${b}, 0.48)`);
        grad.addColorStop(1, `rgba(${r}, ${g}, ${b}, 0)`);
        ctx.fillStyle = grad;
      } else {
        ctx.fillStyle = `rgba(${r}, ${g}, ${b}, 0.55)`;
      }
      ctx.beginPath();
      ctx.arc(sample.x, sample.y, glowR, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  ctx.restore();
}

export interface FxMonumentFootprintSpec {
  id: string;
  footprintUv: readonly [number, number];
  plinthUv: readonly [number, number];
  radiusUv: readonly [number, number];
  activityState: 'ready' | 'active' | 'attention' | 'quarantined';
  isHovered?: boolean;
  isSelected?: boolean;
  lensHighlight?: number;
}

/**
 * 6. Interactive Monument Halo (only ignites on hover/selection so idle scenes have 0 rooftop rings).
 */
export function renderInteractiveMonumentBeaconsAndHalo(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  monuments: readonly FxMonumentFootprintSpec[],
  timeMs: number,
): void {
  if (bounds.width < 16 || bounds.height < 16 || monuments.length === 0) return;
  ctx.save();
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const scale = Math.max(0.65, Math.min(1.35, bounds.width / 1180));
  const hasRadial = typeof ctx.createRadialGradient === 'function';

  for (let i = 0; i < monuments.length; i++) {
    const m = monuments[i]!;
    if (!m.isHovered && !m.isSelected) continue;

    const cx = bounds.x + m.footprintUv[0] * bounds.width;
    const cy = bounds.y + m.footprintUv[1] * bounds.height;
    const rx = Math.max(18, m.radiusUv[0] * bounds.width);
    const ry = Math.max(12, m.radiusUv[1] * bounds.height);

    const toneRgb: [number, number, number] =
      m.activityState === 'quarantined' || m.activityState === 'attention'
        ? [217, 119, 6]
        : m.activityState === 'active'
          ? [16, 185, 129]
          : [212, 175, 55];

    const prominence = m.isHovered ? 1.0 : 0.82;
    const haloPulse = 1 + 0.03 * harmonicSin(phase01, 4, i);
    const hRx = rx * haloPulse;
    const hRy = ry * haloPulse;

    if ('globalCompositeOperation' in ctx) {
      ctx.globalCompositeOperation = 'screen';
    }
    const outerR = Math.max(hRx, hRy) * 1.38;
    if (hasRadial) {
      const crownGrad = ctx.createRadialGradient(cx, cy, outerR * 0.12, cx, cy, outerR);
      crownGrad.addColorStop(0, `rgba(255, 251, 226, ${(0.45 * prominence).toFixed(3)})`);
      crownGrad.addColorStop(0.48, `rgba(245, 198, 72, ${(0.28 * prominence).toFixed(3)})`);
      crownGrad.addColorStop(
        0.78,
        `rgba(${toneRgb[0]}, ${toneRgb[1]}, ${toneRgb[2]}, ${(0.15 * prominence).toFixed(3)})`,
      );
      crownGrad.addColorStop(1, 'rgba(212, 175, 55, 0)');
      ctx.fillStyle = crownGrad;
    } else {
      ctx.fillStyle = `rgba(255, 244, 196, ${(0.30 * prominence).toFixed(3)})`;
    }
    ctx.beginPath();
    ctx.ellipse(cx, cy, hRx * 1.32, hRy * 1.28, 0, 0, Math.PI * 2);
    ctx.fill();

    if ('globalCompositeOperation' in ctx) {
      ctx.globalCompositeOperation = 'source-over';
    }
    ctx.strokeStyle = m.isHovered ? 'rgba(255, 248, 210, 0.92)' : 'rgba(234, 196, 82, 0.80)';
    ctx.lineWidth = Math.max(1.5, 2.0 * scale);
    ctx.beginPath();
    ctx.ellipse(cx, cy + hRy * 0.12, hRx * 0.96, hRy * 0.78, 0, 0, Math.PI * 2);
    ctx.stroke();

    const orbitAngle = phase01 * Math.PI * 2 + i;
    const bx = cx + Math.cos(orbitAngle) * hRx * 0.96;
    const by = cy + hRy * 0.12 + Math.sin(orbitAngle) * hRy * 0.78;
    ctx.fillStyle = 'rgba(255, 253, 235, 0.96)';
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(1.8, 2.4 * scale), 0, Math.PI * 2);
    ctx.fill();
  }

  ctx.restore();
}

/**
 * 7. Seamless Volumetric Kiln / Hypocaust Forge Smoke Plumes (`frame[0] === frame[T]`).
 */
export function renderHypocaustForgeSteam(
  ctx: CanvasRenderingContext2D,
  bounds: FxBoundsRect,
  chimneysUv: readonly (readonly [number, number])[],
  timeMs: number,
  intensity = 1,
  puffCount = 6,
  plumeHeightScale = 1,
): void {
  if (bounds.width < 16 || bounds.height < 16 || chimneysUv.length === 0 || intensity <= 0.01) {
    return;
  }
  ctx.save();
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const scale = Math.max(0.65, Math.min(1.3, bounds.width / 1180));
  const hasRadial = typeof ctx.createRadialGradient === 'function';
  const count = Math.max(3, Math.min(16, Math.round(puffCount)));

  for (let c = 0; c < chimneysUv.length; c++) {
    const [u, v] = chimneysUv[c]!;
    const baseX = bounds.x + u * bounds.width;
    const baseY = bounds.y + v * bounds.height;
    for (let p = 0; p < count; p++) {
      const life = periodicProgress(phase01, 2, p / count + c * 0.37);
      const driftX = (life * 9 + harmonicSin(phase01, 2, p * 1.9 + c) * 3.5) * scale;
      const py = baseY - life * 36 * plumeHeightScale * scale;
      const pr = (4.5 + life * 13 * Math.min(1.35, plumeHeightScale)) * scale;
      const alpha = Math.sin(life * Math.PI) * 0.30 * Math.min(1.5, intensity);
      if (hasRadial) {
        const g = ctx.createRadialGradient(baseX + driftX, py, 0, baseX + driftX, py, pr);
        g.addColorStop(0, `rgba(255, 250, 240, ${clamp01(alpha).toFixed(3)})`);
        g.addColorStop(0.58, `rgba(232, 224, 210, ${clamp01(alpha * 0.55).toFixed(3)})`);
        g.addColorStop(1, 'rgba(232, 224, 210, 0)');
        ctx.fillStyle = g;
      } else {
        ctx.fillStyle = `rgba(255, 250, 240, ${clamp01(alpha * 0.45).toFixed(3)})`;
      }
      ctx.beginPath();
      ctx.arc(baseX + driftX, py, pr, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  ctx.restore();
}
