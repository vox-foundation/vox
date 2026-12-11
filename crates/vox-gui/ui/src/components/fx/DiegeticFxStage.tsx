import React, { useEffect, useRef } from 'react';
import {
  renderAtmosphericTelemetryPulse,
  renderDiegeticTorchAndBrazierPools,
  renderPerspectiveIntegratedProcession,
  renderPhotorealWaterCausticsAndMist,
  renderSunlitGodRays,
  type FxMistPoolSpec,
  type FxProcessionRouteSpec,
  type FxWaterChannelSpec,
} from './PhotorealisticCanvasFx';

export type DiegeticFxPreset =
  | 'aqueduct-dag'
  | 'voice-harmonics'
  | 'sunlit-colonnade';

export interface DiegeticFxStageProps {
  preset: DiegeticFxPreset;
  activeBoost?: number;
  intensity?: number;
  className?: string;
  testId?: string;
}

const AQUEDUCT_DAG_CHANNELS: readonly FxWaterChannelSpec[] = [
  {
    uvPoints: [
      [0.04, 0.46],
      [0.32, 0.43],
      [0.64, 0.39],
      [0.95, 0.36],
    ],
    widthPx: 9,
    flowSpeed: 0.42,
    tint: 'turquoise',
  },
  {
    uvPoints: [
      [0.18, 0.68],
      [0.48, 0.64],
      [0.82, 0.59],
    ],
    widthPx: 11,
    flowSpeed: 0.34,
    tint: 'gold',
  },
];

const AQUEDUCT_DAG_POOLS: readonly FxMistPoolSpec[] = [
  { uv: [0.31, 0.56], radiusPx: 26, plumeHeightPx: 34 },
  { uv: [0.76, 0.58], radiusPx: 32, plumeHeightPx: 40 },
];

const AQUEDUCT_DAG_WALKERS: readonly FxProcessionRouteSpec[] = [
  {
    uvPoints: [
      [0.08, 0.38],
      [0.45, 0.35],
      [0.88, 0.32],
    ],
    count: 5,
    caste: 'legionary',
    cyclesPerPeriod: 1,
  },
];

export function DiegeticFxStage({
  preset,
  activeBoost = 1,
  intensity = 1,
  className = '',
  testId = 'diegetic-fx-stage',
}: DiegeticFxStageProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const reducedMotion =
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    let width = 0;
    let height = 0;
    const syncSize = () => {
      const parent = canvas.parentElement;
      if (!parent) return;
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      width = Math.max(1, parent.clientWidth);
      height = Math.max(1, parent.clientHeight);
      if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
        canvas.width = Math.round(width * dpr);
        canvas.height = Math.round(height * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };

    syncSize();
    const ro =
      typeof ResizeObserver !== 'undefined' && canvas.parentElement
        ? new ResizeObserver(() => syncSize())
        : null;
    if (ro && canvas.parentElement) {
      ro.observe(canvas.parentElement);
    }

    let rafId = 0;
    const drawFrame = (nowMs: number) => {
      if (width < 8 || height < 8) {
        syncSize();
      }
      ctx.clearRect(0, 0, width, height);
      const bounds = { x: 0, y: 0, width, height };

      if (preset === 'aqueduct-dag') {
        renderSunlitGodRays(ctx, bounds, nowMs, 0.8 * intensity);
        renderPhotorealWaterCausticsAndMist(
          ctx,
          bounds,
          AQUEDUCT_DAG_CHANNELS,
          AQUEDUCT_DAG_POOLS,
          nowMs,
          intensity,
        );
        renderPerspectiveIntegratedProcession(
          ctx,
          bounds,
          AQUEDUCT_DAG_WALKERS,
          nowMs,
          activeBoost,
        );
        renderDiegeticTorchAndBrazierPools(
          ctx,
          bounds,
          [
            [0.22, 0.34],
            [0.52, 0.31],
            [0.79, 0.33],
          ],
          nowMs,
          activeBoost,
        );
      } else if (preset === 'voice-harmonics') {
        renderSunlitGodRays(ctx, bounds, nowMs, 0.7 * intensity);
        renderAtmosphericTelemetryPulse(
          ctx,
          bounds,
          [
            [
              [0.05, 0.48],
              [0.5, 0.44],
              [0.95, 0.48],
            ],
            [
              [0.05, 0.64],
              [0.5, 0.68],
              [0.95, 0.64],
            ],
          ],
          nowMs,
          '#D4AF37',
        );
      } else {
        renderSunlitGodRays(ctx, bounds, nowMs, 0.75 * intensity);
      }

      if (!reducedMotion) {
        rafId = requestAnimationFrame(drawFrame);
      }
    };

    const onLoopScrub = () => drawFrame(performance.now());
    if (typeof window !== 'undefined') {
      window.addEventListener('vox-loop-scrub', onLoopScrub);
    }

    if (reducedMotion) {
      drawFrame(1200);
    } else {
      rafId = requestAnimationFrame(drawFrame);
    }

    return () => {
      if (rafId) cancelAnimationFrame(rafId);
      if (typeof window !== 'undefined') {
        window.removeEventListener('vox-loop-scrub', onLoopScrub);
      }
      ro?.disconnect();
    };
  }, [preset, activeBoost, intensity]);

  return (
    <canvas
      ref={canvasRef}
      data-testid={testId}
      aria-hidden="true"
      className={`pointer-events-none absolute inset-0 h-full w-full ${className}`}
    />
  );
}
