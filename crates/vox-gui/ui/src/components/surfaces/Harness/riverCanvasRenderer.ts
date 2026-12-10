/**
 * Diegetic Castellum Divisorium Hydraulic Renderer (`HarnessRiverPanel` — `v10.5` Phases 622–625).
 *
 * Guarantees:
 * - Zero horizontal water beams crossing dry stone piers or floating white canvas stickers in live UI mode.
 * - Perspective `ctx.clip()` strictly inside `castellumRigForTheme(isDarkTheme)` stone sluice channels.
 * - Integer-harmonic periodic loop closure (`frame[0] === frame[8000]`) driven by `periodicLoopClock`.
 * - Hydraulic flow speed, droplet density, and foam brightness scale monotonically with live `tok/s`,
 *   active tier strands, and open/closed sluice gates.
 */

import type { RiverSnapshot, RiverStrand } from './riverTypes';
import {
  castellumRigForTheme,
  traceCastellumPolygon,
} from './castellumSceneRig.v1';
import {
  computeSafePanoramaRect,
  type PanoramaRect,
} from '../../gamify/urbs/diegeticEnvironment';
import {
  depthScaleFromUvV,
  renderDiegeticTorchAndBrazierPools,
  sampleUvPath,
} from '../../fx/PhotorealisticCanvasFx';
import {
  harmonicSin,
  periodicProgress,
  resolvePeriodicPhase,
  resolveTelemetryOverride,
} from '../../fx/periodicLoopClock';

export const TIER_CFG = {
  fast: { color: '#E5C158', rgb: '229, 193, 88' },
  standard: { color: '#38BDF8', rgb: '56, 189, 248' },
  deep: { color: '#10B981', rgb: '16, 185, 129' },
} as const;

export interface AlluvialControlPoints {
  x0: number;
  y0: number;
  cx1: number;
  cy1: number;
  sx: number;
  sy: number;
  cx2: number;
  cy2: number;
  x1: number;
  y1: number;
}

export interface RenderRiverOptions {
  plateImg?: HTMLImageElement | null;
  isDarkTheme?: boolean;
  sluiceGates?: Record<string, boolean>;
  suppressCanvasBanner?: boolean;
}

/**
 * Computes upper and lower cubic-Bézier segments converging through the
 * central Interceptor/Verification Singularity chokepoint at (width/2, height/2).
 */
export function computeAlluvialControlPoints(
  strand: RiverStrand,
  width: number,
  height: number,
): AlluvialControlPoints {
  const padX = Math.min(24, width * 0.04);
  const usableW = Math.max(40, width - padX * 2);
  const x0 = padX + strand.sourceSlot * usableW;
  const y0 = 18;
  const x1 = padX + strand.targetSlot * usableW;
  const y1 = Math.max(40, height - 18);

  const pinchSpread = Math.min(36, width * 0.06);
  const offset = (strand.sourceSlot - 0.5) * pinchSpread;
  const sx = width / 2 + offset;
  const sy = height / 2;

  return {
    x0,
    y0,
    cx1: x0,
    cy1: y0 + (sy - y0) * 0.62,
    sx,
    sy,
    cx2: x1,
    cy2: sy + (y1 - sy) * 0.38,
    x1,
    y1,
  };
}

function strandStrokeColor(status: RiverStrand['status'], alpha: number): string {
  switch (status) {
    case 'verified':
      return `rgba(${TIER_CFG.deep.rgb}, ${alpha.toFixed(2)})`;
    case 'streaming':
      return `rgba(${TIER_CFG.fast.rgb}, ${alpha.toFixed(2)})`;
    case 'doubted':
      return `rgba(${TIER_CFG.standard.rgb}, ${alpha.toFixed(2)})`;
    case 'cached':
    default:
      return `rgba(224, 247, 250, ${alpha.toFixed(2)})`;
  }
}

export function renderRiverFrame(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  snapshot: RiverSnapshot,
  phaseSec: number,
  options?: RenderRiverOptions,
): void {
  if (width <= 0 || height <= 0) return;

  const isDarkTheme = Boolean(options?.isDarkTheme);
  const rig = castellumRigForTheme(isDarkTheme);
  const { phase01 } = resolvePeriodicPhase(phaseSec * 1000);
  const override = resolveTelemetryOverride();

  ctx.save();
  ctx.clearRect?.(0, 0, width, height);

  // 1. Lock painted Castellum Divisorium plate directly into canvas coordinates when available
  const plateImg = options?.plateImg;
  const hasPlate = Boolean(plateImg && plateImg.complete && plateImg.naturalWidth > 0);
  const panoRect: PanoramaRect = hasPlate
    ? computeSafePanoramaRect(width, height, plateImg!.naturalWidth, plateImg!.naturalHeight)
    : { drawX: 0, drawY: 0, drawW: width, drawH: height };

  if (hasPlate && plateImg) {
    ctx.drawImage?.(plateImg, panoRect.drawX, panoRect.drawY, panoRect.drawW, panoRect.drawH);
  } else {
    const bgGrad = ctx.createLinearGradient?.(0, 0, 0, height);
    if (bgGrad) {
      bgGrad.addColorStop(0, 'rgba(255, 253, 247, 0.04)');
      bgGrad.addColorStop(0.5, 'rgba(56, 189, 248, 0.06)');
      bgGrad.addColorStop(1, 'rgba(16, 185, 129, 0.08)');
      ctx.fillStyle = bgGrad;
      ctx.fillRect?.(0, 0, width, height);
    }
  }

  const bounds = {
    x: panoRect.drawX,
    y: panoRect.drawY,
    width: panoRect.drawW,
    height: panoRect.drawH,
  };
  const scaleFactor = Math.max(0.65, Math.min(1.25, bounds.width / 1000));

  // Derive normalized live load per Cursus tier + override for counterfactual CV scaling
  const totalTok = snapshot.throughputTokPerSec ?? 0;
  const baseLoad =
    override === 'idle'
      ? 0.14
      : override === 'highLoad'
        ? 1.0
        : Math.max(0.28, Math.min(1.0, totalTok / 220 + snapshot.strands.length * 0.04));

  // 2. Perspective-Clipped Hydraulic Water Courses (zero water pixels outside stone sluices!)
  for (let cIdx = 0; cIdx < rig.channels.length; cIdx++) {
    const ch = rig.channels[cIdx]!;
    const gateOpen = options?.sluiceGates ? (options.sluiceGates[ch.gateKey] ?? true) : true;
    const tierLoad =
      override === 'idle'
        ? 0.14
        : override === 'highLoad'
          ? 0.96
          : gateOpen
            ? Math.max(0.32, Math.min(1.0, baseLoad * (1 - cIdx * 0.12)))
            : 0.16;
    const cycles = gateOpen && tierLoad >= 0.55 ? 3 : gateOpen && tierLoad >= 0.3 ? 2 : 1;

    ctx.save();
    ctx.beginPath();
    traceCastellumPolygon(ctx, bounds, ch.polygonUv);
    ctx.clip?.();

    // Soft translucent hydraulic surface sheen (no hard vector wireframe lines)
    const sheenCount = gateOpen ? 2 : 1;
    for (let r = 0; r < sheenCount; r++) {
      const lateralOffset = (r - (sheenCount - 1) / 2) * 0.014;
      const pts = ch.flowLineUv.map(([u, v]) => ({
        x: bounds.x + (u + lateralOffset) * bounds.width,
        y: bounds.y + v * bounds.height,
      }));
      ctx.strokeStyle =
        r === 0
          ? `rgba(186, 230, 253, ${(0.09 + tierLoad * 0.14).toFixed(3)})`
          : `rgba(240, 253, 255, ${(0.08 + tierLoad * 0.12).toFixed(3)})`;
      ctx.lineWidth = (gateOpen ? 3.2 + tierLoad * 2.2 : 1.8) * scaleFactor;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(pts[0]!.x, pts[0]!.y);
      for (let i = 1; i < pts.length; i++) {
        const prev = pts[i - 1]!;
        const cur = pts[i]!;
        const ripple = harmonicSin(phase01, cycles, r + i * 1.1) * (1.2 + tierLoad * 1.4) * scaleFactor;
        ctx.bezierCurveTo(
          prev.x + ripple,
          (prev.y + cur.y) * 0.5,
          cur.x - ripple,
          (prev.y + cur.y) * 0.5,
          cur.x,
          cur.y,
        );
      }
      ctx.stroke();
    }

    // Specular wave crests & foam droplets descending inside the clipped stone channel
    const dropletCount = gateOpen ? Math.round(4 + tierLoad * 12) : 2;
    for (let d = 0; d < dropletCount; d++) {
      const prog = periodicProgress(phase01, cycles, d / dropletCount + cIdx * 0.19);
      const sample = sampleUvPath(bounds, ch.flowLineUv, prog);
      const dScale = depthScaleFromUvV(sample.v) * scaleFactor;
      const jitterX = harmonicSin(phase01, 2, d * 1.5 + cIdx) * 3.8 * dScale;
      const alpha = (0.28 + tierLoad * 0.58) * Math.sin(prog * Math.PI);
      ctx.fillStyle = `rgba(240, 253, 255, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
      ctx.beginPath();
      ctx.ellipse?.(
        sample.x + jitterX,
        sample.y,
        3.2 * dScale,
        1.15 * dScale,
        sample.angle,
        0,
        Math.PI * 2,
      );
      ctx.fill();
      if (d % 2 === 0) {
        ctx.beginPath();
        ctx.arc(sample.x - jitterX * 0.5, sample.y, 1.45 * dScale, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    // Weir waterfall foam & splash halo at spillway crest
    if (ch.waterfallDropUv && gateOpen) {
      const [wx, wy] = [
        bounds.x + ch.waterfallDropUv[0] * bounds.width,
        bounds.y + ch.waterfallDropUv[1] * bounds.height,
      ];
      for (let f = 0; f < Math.round(2 + tierLoad * 4); f++) {
        const life = periodicProgress(phase01, 3, f * 0.25 + cIdx * 0.14);
        const radius = (4 + life * 11 * (0.6 + tierLoad * 0.6)) * scaleFactor;
        const alpha = (1 - life) * (0.26 + tierLoad * 0.42);
        ctx.fillStyle = `rgba(240, 253, 255, ${alpha.toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(wx + harmonicSin(phase01, 2, f) * 4 * scaleFactor, wy + life * 6 * scaleFactor, radius, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    ctx.restore();
  }

  // 3. Lower Foreground Reservoir Basin (strictly clipped inside `lowerTroughPolygonUv`)
  ctx.save();
  ctx.beginPath();
  traceCastellumPolygon(ctx, bounds, rig.lowerTroughPolygonUv);
  ctx.clip?.();

  const lowerCycles = baseLoad >= 0.55 ? 2 : 1;
  const reservoirRipples = Math.round(5 + baseLoad * 12);
  for (let r = 0; r < reservoirRipples; r++) {
    const prog = periodicProgress(phase01, lowerCycles, r / reservoirRipples);
    const sample = sampleUvPath(bounds, rig.lowerTroughFlowUv, prog);
    const dScale = depthScaleFromUvV(sample.v) * scaleFactor;
    const rx = (5.5 + (r % 3) * 3.5) * dScale;
    const ry = rx * 0.34;
    const dy = harmonicSin(phase01, 2, r * 1.3) * 4.5 * dScale;
    const alpha = (0.18 + baseLoad * 0.45) * Math.sin(prog * Math.PI);
    ctx.strokeStyle = isDarkTheme
      ? `rgba(186, 230, 253, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`
      : `rgba(240, 253, 255, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
    ctx.lineWidth = 1.15 * dScale;
    ctx.beginPath();
    ctx.ellipse?.(sample.x, sample.y + dy, rx, ry, -0.14, 0, Math.PI * 2);
    ctx.stroke();
  }

  // Only draw subtle clipped alluvial tracer dots inside the water reservoir when live plate is mounted
  if (hasPlate) {
    for (let i = 0; i < snapshot.strands.length; i++) {
      const strand = snapshot.strands[i]!;
      const p = periodicProgress(phase01, lowerCycles, i * 0.13);
      const sample = sampleUvPath(bounds, rig.lowerTroughFlowUv, p);
      ctx.fillStyle = strandStrokeColor(strand.status, 0.72);
      ctx.beginPath();
      ctx.arc(sample.x, sample.y + ((i % 3) - 1) * 4 * scaleFactor, 1.8 * scaleFactor, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.restore();

  // 4. Nocturnal Castellum Brazier Torch Glow (`slate` plate anchors)
  if (rig.torchAnchorsUv.length > 0) {
    renderDiegeticTorchAndBrazierPools(
      ctx,
      bounds,
      rig.torchAnchorsUv,
      phaseSec * 1000,
      0.55 + baseLoad * 0.9,
    );
  }

  // 5. Legacy headless mock fallback when `plateImg` & `suppressCanvasBanner` are omitted (`riverCanvasRenderer.test.ts`)
  if (!hasPlate && !options?.suppressCanvasBanner) {
    for (let i = 0; i < snapshot.strands.length; i++) {
      const strand = snapshot.strands[i]!;
      const pts = computeAlluvialControlPoints(strand, width, height);
      ctx.strokeStyle = strandStrokeColor(strand.status, 0.22);
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(pts.x0, pts.y0);
      ctx.bezierCurveTo(pts.cx1, pts.cy1, pts.sx, pts.y0 + (pts.sy - pts.y0) * 0.82, pts.sx, pts.sy);
      ctx.bezierCurveTo(pts.sx, pts.sy + (pts.y1 - pts.sy) * 0.18, pts.cx2, pts.cy2, pts.x1, pts.y1);
      ctx.stroke();
    }
    const banner = snapshot.activePhaseBanner || 'ACTIVE';
    ctx.fillStyle = '#1C140C';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillText?.(banner, width / 2, 16);
  }

  ctx.restore();
}
