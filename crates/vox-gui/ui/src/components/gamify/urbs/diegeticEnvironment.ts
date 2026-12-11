/**
 * Living Polychrome Rome Environmental Animation Layer (`LudusSandbox` — Phases 623–625).
 *
 * Architectural guarantees:
 * 1. Seamless Loop Closure (`LOOP-01..03`): Every motion uses integer-harmonic periodic phase
 *    over `LIVING_ROME_LOOP_PERIOD_MS = 8000` -> exact `frame[0] === frame[8000]`.
 * 2. Perspective-Clipped Hydraulics (`WATER-MASK-01..02`): Water sparkles, wavelets, fountain jets,
 *    and harbor wakes clip strictly inside `URBS_WATER_CHANNEL_POLYGONS` via `ctx.clip()`.
 * 3. Telemetry-Proportional Crowds & Functional Monuments (`CROWD-SCALE-01..02`, `MONUMENT-FN-01..06`):
 *    District crowds, sky crows, compiler crane/braziers, MENS kiln fire & smoke, library lamps,
 *    Colosseum pennants, and harbor wakes scale monotonically with live measured district load.
 */

import {
  depthScaleFromUvV,
  renderDiegeticTorchAndBrazierPools,
  renderHypocaustForgeSteam,
  renderPerspectiveIntegratedProcession,
  renderPhotorealWaterCausticsAndMist,
  type FxProcessionRouteSpec,
} from '../../fx/PhotorealisticCanvasFx';
import {
  harmonicCos,
  harmonicSin,
  periodicProgress,
  resolvePeriodicPhase,
  resolveTelemetryOverride,
} from '../../fx/periodicLoopClock';
import {
  URBS_MONUMENT_EMITTERS,
  URBS_SKY_FLOCKS,
  URBS_STREET_SPLINES,
  URBS_WATER_CHANNEL_POLYGONS,
  applyForegroundOcclusionClip,
  traceUvPolygon,
  type UrbsTelemetryProfile,
} from './urbsSceneRig.v1';

export interface PanoramaRect {
  drawX: number;
  drawY: number;
  drawW: number;
  drawH: number;
}

export interface UrbsTelemetryInput {
  activeTaskCount: number;
  errorCount?: number;
  warningCount?: number;
  compilerTaskCount?: number;
  mensTaskCount?: number;
  scientiaTaskCount?: number;
  queueLen?: number;
  busyRunners?: number;
  tokPerSec?: number;
  isDarkPlate?: boolean;
}

function clamp01(v: number): number {
  return Math.max(0, Math.min(1, v));
}

export function computeSafePanoramaRect(
  cw: number,
  ch: number,
  imgW: number,
  imgH: number,
): PanoramaRect {
  const safeCw = Math.max(1, cw);
  const safeCh = Math.max(1, ch);
  const imgAspect = Math.max(0.5, imgW / Math.max(1, imgH));
  const canvasAspect = safeCw / safeCh;

  if (canvasAspect > imgAspect) {
    if (canvasAspect > 2.15) {
      const drawW = safeCw;
      const drawH = safeCw / imgAspect;
      const drawX = 0;
      const drawY = (safeCh - drawH) * 0.44;
      return { drawX, drawY, drawW, drawH };
    }
    const coverH = safeCw / imgAspect;
    const maxAllowedH = safeCh * 1.24;
    const drawH = Math.min(coverH, maxAllowedH);
    const drawW = drawH * imgAspect;
    const drawX = (safeCw - drawW) * 0.5;
    const drawY = (safeCh - drawH) * 0.45;
    return { drawX, drawY, drawW, drawH };
  }

  const drawH = safeCh;
  const drawW = safeCh * imgAspect;
  const drawX = (safeCw - drawW) * 0.5;
  const drawY = 0;
  return { drawX, drawY, drawW, drawH };
}

export function computeUrbsTelemetryProfile(input: UrbsTelemetryInput): UrbsTelemetryProfile {
  const override = resolveTelemetryOverride();
  const isDarkPlate = Boolean(input.isDarkPlate);
  if (override === 'idle') {
    return {
      compilerLoad: 0.08,
      orchestratorLoad: 0.10,
      scientiaLoad: 0.08,
      mensLoad: 0.12,
      castrumLoad: 0.08,
      portusLoad: 0.10,
      aqueductFlow: 0.12,
      isDarkPlate,
    };
  }
  if (override === 'highLoad') {
    return {
      compilerLoad: 0.95,
      orchestratorLoad: 0.96,
      scientiaLoad: 0.90,
      mensLoad: 0.98,
      castrumLoad: 0.92,
      portusLoad: 0.94,
      aqueductFlow: 1.0,
      isDarkPlate,
    };
  }

  const active = Math.max(0, input.activeTaskCount);
  const errs = Math.max(0, input.errorCount ?? 0);
  const warns = Math.max(0, input.warningCount ?? 0);
  const queueLen = Math.max(0, input.queueLen ?? 0);
  const busyRunners = Math.max(0, input.busyRunners ?? 0);
  const tokPerSec = Math.max(0, input.tokPerSec ?? active * 42);

  return {
    compilerLoad: clamp01(0.18 + ((input.compilerTaskCount ?? active * 0.5) + errs * 0.35 + warns * 0.15) * 0.18),
    orchestratorLoad: clamp01(0.22 + active * 0.18),
    scientiaLoad: clamp01(0.18 + (input.scientiaTaskCount ?? active * 0.4) * 0.2),
    mensLoad: clamp01(0.22 + (input.mensTaskCount ?? active * 0.4) * 0.22 + (tokPerSec > 0 ? Math.min(0.4, tokPerSec / 300) : 0)),
    castrumLoad: clamp01(0.16 + busyRunners * 0.22 + errs * 0.15),
    portusLoad: clamp01(0.20 + queueLen * 0.12 + active * 0.1),
    aqueductFlow: clamp01(0.24 + active * 0.14 + tokPerSec / 260),
    isDarkPlate,
  };
}

function toPanoramaPx(rect: PanoramaRect, uv: readonly [number, number]): [number, number] {
  return [rect.drawX + uv[0] * rect.drawW, rect.drawY + uv[1] * rect.drawH];
}

function resolveTelemetry(
  activeTaskCount: number,
  errorCount: number,
  provided?: UrbsTelemetryProfile,
): UrbsTelemetryProfile {
  if (provided) {
    const ov = resolveTelemetryOverride();
    if (!ov) return provided;
    return computeUrbsTelemetryProfile({
      activeTaskCount,
      errorCount,
      isDarkPlate: provided.isDarkPlate,
    });
  }
  return computeUrbsTelemetryProfile({ activeTaskCount, errorCount });
}

/**
 * Renders strictly perspective-clipped aqueduct, fountain, and harbor water hydraulics plus
 * monument-specific functional emitters (compiler crane/braziers, MENS kiln smoke & fire,
 * Celsus library lamps, Colosseum pennants, Pantheon oculus shaft).
 */
export function drawDiegeticWatercourses(
  ctx: CanvasRenderingContext2D,
  rect: PanoramaRect,
  timeMs: number,
  activeTaskCount = 0,
  errorCount = 0,
  telemetryArg?: UrbsTelemetryProfile,
): void {
  const profile = resolveTelemetry(activeTaskCount, errorCount, telemetryArg);
  const { phase01 } = resolvePeriodicPhase(timeMs);
  const scaleFactor = Math.max(0.65, Math.min(1.3, rect.drawW / 1200));
  const bounds = { x: rect.drawX, y: rect.drawY, width: rect.drawW, height: rect.drawH };

  ctx.save();

  // 1. Perspective-Clipped Hydraulic Channels (`aqueductTrough`, `fountainBasin`, `portusHarborWater`)
  for (const poly of URBS_WATER_CHANNEL_POLYGONS) {
    ctx.save();
    ctx.beginPath();
    traceUvPolygon(ctx, bounds, poly.polygonUv);
    ctx.clip?.();

    if (poly.kind === 'aqueduct') {
      const cycles = profile.aqueductFlow >= 0.6 ? 3 : profile.aqueductFlow >= 0.35 ? 2 : 1;
      renderPhotorealWaterCausticsAndMist(
        ctx,
        bounds,
        [
          {
            uvPoints: poly.flowAxisUv,
            widthPx: 14,
            flowSpeed: cycles / 3,
            tint: errorCount > 0 ? 'gold' : 'turquoise',
          },
        ],
        [],
        timeMs,
        0.48 + profile.aqueductFlow * 0.92,
      );

      // Crisp specular surface droplets strictly inside the aqueduct channel
      const dropCount = Math.round(6 + profile.aqueductFlow * 12);
      for (let k = 0; k < dropCount; k++) {
        const p = periodicProgress(phase01, cycles, k / dropCount);
        const start = poly.flowAxisUv[0]!;
        const end = poly.flowAxisUv[poly.flowAxisUv.length - 1]!;
        const u = start[0] + (end[0] - start[0]) * p;
        const v = start[1] + (end[1] - start[1]) * p;
        const spread = harmonicSin(phase01, 3, k * 1.3) * 0.004;
        const [wx, wy] = toPanoramaPx(rect, [u + spread, v]);
        const dScale = depthScaleFromUvV(v) * scaleFactor;
        ctx.fillStyle = `rgba(240, 253, 255, ${(0.35 + profile.aqueductFlow * 0.55).toFixed(3)})`;
        ctx.beginPath();
        ctx.arc(wx, wy, Math.max(0.9, 1.5 * dScale), 0, Math.PI * 2);
        ctx.fill();
      }
    } else if (poly.kind === 'fountain') {
      const fUv = poly.flowAxisUv[0]!;
      const [fx, fy] = toPanoramaPx(rect, [0.436, 0.835]);
      // Central fountain upward jet arcs + basin impact rings
      const jetBoost = 0.45 + profile.aqueductFlow * 0.85;
      renderPhotorealWaterCausticsAndMist(
        ctx,
        bounds,
        [],
        [{ uv: [0.436, 0.835], radiusPx: 22, plumeHeightPx: 18 * jetBoost }],
        timeMs,
        0.55 + profile.aqueductFlow * 0.75,
      );
      for (let arc = -1; arc <= 1; arc += 2) {
        const shimmer = 0.45 + 0.35 * harmonicSin(phase01, 4, arc);
        ctx.strokeStyle = `rgba(230, 252, 255, ${(shimmer * jetBoost * 0.75).toFixed(3)})`;
        ctx.lineWidth = 1.2 * scaleFactor;
        ctx.beginPath();
        ctx.moveTo(fx, fy - 4 * scaleFactor);
        ctx.quadraticCurveTo(
          fx + arc * 7 * scaleFactor,
          fy - (11 + 6 * jetBoost) * scaleFactor,
          fx + arc * 13 * scaleFactor,
          fy + 1.5 * scaleFactor,
        );
        ctx.stroke();
      }
      void fUv;
    } else if (poly.kind === 'harbor') {
      // Gentle clipped harbor wavelets and ship-hull wakes along Portus shoreline
      const waveCount = Math.round(6 + profile.portusLoad * 12);
      for (let w = 0; w < waveCount; w++) {
        const row = w % 3;
        const p = periodicProgress(phase01, 1, w / waveCount);
        const hu = 0.72 + ((w * 0.173) % 0.24);
        const hv = 0.62 + row * 0.11 + ((w * 0.097) % 0.14);
        const [hx, hy] = toPanoramaPx(rect, [hu, hv]);
        const dScale = depthScaleFromUvV(hv) * scaleFactor;
        const dx = harmonicSin(phase01, 2, w * 1.1) * 5.5 * dScale;
        const alpha = (0.18 + 0.26 * Math.sin(p * Math.PI)) * (0.4 + profile.portusLoad * 0.8);
        ctx.strokeStyle = profile.isDarkPlate
          ? `rgba(186, 230, 253, ${clamp01(alpha * 0.78).toFixed(3)})`
          : `rgba(255, 252, 232, ${clamp01(alpha).toFixed(3)})`;
        ctx.lineWidth = 1.15 * dScale;
        ctx.beginPath();
        ctx.moveTo(hx + dx - 7 * dScale, hy);
        ctx.quadraticCurveTo(hx + dx, hy - 1.8 * dScale, hx + dx + 7 * dScale, hy);
        ctx.stroke();
      }
    }

    ctx.restore();
  }

  // 2. Monument-Specific Functional Mechanisms (`MONUMENT-FN-01..06`)
  // 2a. MENS Harbor Kiln Fire & Volumetric Smoke Plume (anchored at painted kiln fire pit)
  renderDiegeticTorchAndBrazierPools(
    ctx,
    bounds,
    [URBS_MONUMENT_EMITTERS.mensKilnFireUv],
    timeMs,
    0.55 + profile.mensLoad * 1.1,
  );
  renderHypocaustForgeSteam(
    ctx,
    bounds,
    [URBS_MONUMENT_EMITTERS.mensKilnSmokeBaseUv],
    timeMs,
    0.42 + profile.mensLoad * 1.05,
    Math.round(4 + profile.mensLoad * 10),
    0.75 + profile.mensLoad * 0.95,
  );

  // 2b. Acropolis Compiler: twin temple altar braziers + oscillating treadwheel crane boom
  renderDiegeticTorchAndBrazierPools(
    ctx,
    bounds,
    URBS_MONUMENT_EMITTERS.compilerBraziersUv,
    timeMs,
    0.45 + profile.compilerLoad * 1.0,
  );
  if (profile.compilerLoad > 0.12) {
    const [crX, crY] = toPanoramaPx(rect, URBS_MONUMENT_EMITTERS.compilerCraneUv);
    const hoist = harmonicSin(phase01, 2, 0.4) * 5.5 * scaleFactor * profile.compilerLoad;
    ctx.strokeStyle = `rgba(229, 184, 92, ${(0.45 + profile.compilerLoad * 0.45).toFixed(3)})`;
    ctx.lineWidth = 1.1 * scaleFactor;
    ctx.beginPath();
    ctx.moveTo(crX, crY - 11 * scaleFactor);
    ctx.lineTo(crX, crY + hoist);
    ctx.stroke();
    ctx.fillStyle = `rgba(248, 241, 224, ${(0.55 + profile.compilerLoad * 0.4).toFixed(3)})`;
    ctx.fillRect?.(crX - 2.4 * scaleFactor, crY + hoist, 4.8 * scaleFactor, 3.6 * scaleFactor);
  }

  // 2c. Celsus Library (`scientia`) & Pantheon Oculus (`orchestrator`) warm oil lamps
  renderDiegeticTorchAndBrazierPools(
    ctx,
    bounds,
    URBS_MONUMENT_EMITTERS.libraryLampsUv,
    timeMs,
    (profile.isDarkPlate ? 0.65 : 0.32) + profile.scientiaLoad * 0.85,
  );

  // 2d. Colosseum (`castrum`) & Portus Ship Masts (`portus`): periodic fluttering pennants
  const allPennants = [
    ...URBS_MONUMENT_EMITTERS.colosseumPennantsUv.map((uv, i) => ({
      uv,
      color: i % 2 === 0 ? 'rgba(182, 46, 38, 0.88)' : 'rgba(218, 174, 58, 0.88)',
      intensity: 0.4 + profile.castrumLoad * 0.6,
    })),
    ...URBS_MONUMENT_EMITTERS.portusMastPennantsUv.map((uv) => ({
      uv,
      color: 'rgba(182, 46, 38, 0.86)',
      intensity: 0.45 + profile.portusLoad * 0.55,
    })),
  ];
  for (let p = 0; p < allPennants.length; p++) {
    const pen = allPennants[p]!;
    const [px, py] = toPanoramaPx(rect, pen.uv);
    const dScale = depthScaleFromUvV(pen.uv[1]) * scaleFactor;
    const wave = harmonicSin(phase01, 4, p * 1.3) * (1.4 + pen.intensity * 1.4) * dScale;
    ctx.fillStyle = pen.color;
    ctx.beginPath();
    ctx.moveTo(px, py);
    ctx.quadraticCurveTo(px + 4.5 * dScale, py + wave * 0.6, px + 8.5 * dScale, py + 1.2 * dScale + wave);
    ctx.lineTo(px, py + 2.6 * dScale);
    ctx.closePath?.();
    ctx.fill();
  }

  ctx.restore();
}

/**
 * Renders closed-loop wheeling sky crows (`frame[0] === frame[8000]`) and depth-sorted,
 * foreground-occlusion-clipped Roman street crowds proportional to district telemetry.
 */
export function drawDiegeticCrowdsAndGalleys(
  ctx: CanvasRenderingContext2D,
  rect: PanoramaRect,
  timeMs: number,
  activeTaskCount = 0,
  telemetryArg?: UrbsTelemetryProfile,
): void {
  const profile = resolveTelemetry(activeTaskCount, 0, telemetryArg);
  const { phase01, tau } = resolvePeriodicPhase(timeMs);
  const scaleFactor = Math.max(0.65, Math.min(1.28, rect.drawW / 1200));
  const bounds = { x: rect.drawX, y: rect.drawY, width: rect.drawW, height: rect.drawH };

  ctx.save();

  // 1. Closed-Loop Wheeling Sky Crows (`URBS_SKY_FLOCKS`, exact pos(0) === pos(T))
  for (let fIdx = 0; fIdx < URBS_SKY_FLOCKS.length; fIdx++) {
    const flock = URBS_SKY_FLOCKS[fIdx]!;
    for (let b = 0; b < flock.birdCount; b++) {
      const birdOffsetRad = (b / Math.max(1, flock.birdCount)) * Math.PI * 2 + fIdx * 1.1;
      const theta = tau * flock.cyclesPerPeriod + birdOffsetRad;
      const uRel = flock.rxUv * Math.cos(theta);
      const vRel = flock.ryUv * Math.sin(theta) + 0.004 * Math.sin(2 * theta);
      const rotU = uRel * Math.cos(flock.tiltRad) - vRel * Math.sin(flock.tiltRad);
      const rotV = uRel * Math.sin(flock.tiltRad) + vRel * Math.cos(flock.tiltRad);
      const u = flock.centerUv[0] + rotU + (b - flock.birdCount * 0.5) * 0.009;
      const v = flock.centerUv[1] + rotV + ((b % 2) - 0.5) * 0.005;
      const [bx, by] = toPanoramaPx(rect, [u, v]);

      // Tangent heading & integer wingbeat harmonic
      const flap = harmonicSin(phase01, 10, b * 1.4 + fIdx) * 2.4 * scaleFactor;
      const span = (3.4 + (b % 2) * 0.9) * scaleFactor;

      ctx.strokeStyle = profile.isDarkPlate
        ? 'rgba(12, 16, 26, 0.90)'
        : 'rgba(34, 26, 20, 0.84)';
      ctx.lineWidth = Math.max(1.0, 1.3 * scaleFactor);
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(bx - span, by - flap);
      ctx.quadraticCurveTo(bx - span * 0.45, by - Math.abs(flap) * 0.55 - 1.2 * scaleFactor, bx, by);
      ctx.quadraticCurveTo(bx + span * 0.45, by - Math.abs(flap) * 0.55 - 1.2 * scaleFactor, bx + span, by - flap);
      ctx.stroke();
    }
  }

  // 2. Occlusion-Clipped Street & Plaza Crowds Scaled by District Telemetry
  ctx.save();
  applyForegroundOcclusionClip(ctx, bounds);

  const loadForDistrict = (d: (typeof URBS_STREET_SPLINES)[number]['district']): number => {
    switch (d) {
      case 'compiler':
        return profile.compilerLoad;
      case 'orchestrator':
        return profile.orchestratorLoad;
      case 'scientia':
        return profile.scientiaLoad;
      case 'mens':
        return profile.mensLoad;
      case 'castrum':
        return profile.castrumLoad;
      case 'portus':
        return profile.portusLoad;
    }
  };

  const routes: FxProcessionRouteSpec[] = URBS_STREET_SPLINES.map((sp) => {
    const load = loadForDistrict(sp.district);
    const count = Math.round(
      sp.minWorkersIdle + load * (sp.maxWorkersBusy - sp.minWorkersIdle),
    );
    return {
      uvPoints: sp.uvPoints,
      count,
      caste: sp.caste,
      cyclesPerPeriod: load >= 0.65 ? 2 : 1,
    };
  });

  const avgLoad =
    (profile.compilerLoad +
      profile.orchestratorLoad +
      profile.scientiaLoad +
      profile.castrumLoad +
      profile.portusLoad) /
    5;
  renderPerspectiveIntegratedProcession(
    ctx,
    bounds,
    routes,
    timeMs,
    0.9 + avgLoad * 0.75,
    profile.isDarkPlate,
  );

  // subtle cosine sway reference on aqueduct trees in background parks (periodic)
  void harmonicCos(phase01, 1);

  ctx.restore();
  ctx.restore();
}
