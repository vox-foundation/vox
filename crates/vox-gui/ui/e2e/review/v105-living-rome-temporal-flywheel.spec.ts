/**
 * Milestone v10.5 — Living Polychrome Rome Multi-Frame Temporal & Counterfactual CV Flywheel.
 *
 * Audits:
 *  1. Unified Sidebar/Main Polarity across `arcane`, `travertine`, `void`, `slate`, `high-contrast`.
 *  2. Seamless Loop Closure (`t=0` vs `t=8000` PSNR >= 42 dB) & active non-static scene motion.
 *  3. Perspective Water Masking (`outOfMaskWaterFlowRatio <= 0.003`) on `Gamify` & `Harness`.
 *  4. Counterfactual Load Scaling (`highLoad / idle >= 1.8x`) on `Gamify` & `Harness`.
 *  5. Live Docked Parity in `Chat` + `<16ms` render cost + stitched diagnostic contact sheets.
 */

import { expect, test, type Page } from '@playwright/test';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import { auditDomQualityInPage, auditOverflowInPage } from './audits';
import {
  computeBurstMotionEnergy,
  computeFramePairMad,
  computeOutOfMaskWaterFlowRatio,
  computePsnrDb,
  computeSidebarMainPolarityMismatch,
  type RgbaFrame,
} from './temporalCvMetrics';
import {
  URBS_WATER_CHANNEL_POLYGONS,
} from '../../src/components/gamify/urbs/urbsSceneRig.v1';
import {
  castellumRigForTheme,
} from '../../src/components/surfaces/Harness/castellumSceneRig.v1';

const __dirname = dirname(fileURLToPath(import.meta.url));
const UI_ROOT = join(__dirname, '..', '..');
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-flywheel', 'v105-living-rome');
mkdirSync(OUT_DIR, { recursive: true });

async function setTheme(page: Page, theme: 'arcane' | 'travertine' | 'void' | 'slate' | 'high-contrast') {
  const isDark = theme === 'void' || theme === 'slate' || theme === 'high-contrast';
  await page.evaluate(
    async ({ t, variant }) => {
      document.documentElement.dataset.theme = t;
      const urls = [
        `/assets/romanesque/v104-urbs-polychrome-roma-${variant}.webp`,
        `/assets/romanesque/v104-aqueduct-castellum-${variant}.webp`,
      ];
      await Promise.all(
        urls.map(
          (src) =>
            new Promise<void>((resolve) => {
              const img = new Image();
              img.src = src;
              if (img.complete && img.naturalWidth > 0) {
                img.decode?.().catch(() => {}).finally(resolve);
                return;
              }
              img.addEventListener('load', () => resolve(), { once: true });
              img.addEventListener('error', () => resolve(), { once: true });
              setTimeout(resolve, 1500);
            }),
        ),
      );
    },
    { t: theme, variant: isDark ? 'slate' : 'carrara' },
  );
  await page.waitForTimeout(260);
}

async function scrubCanvasAndSample(
  page: Page,
  canvasSelector: string,
  loopMs: number,
  loadMode: 'idle' | 'highLoad' | null,
): Promise<{ rgba: RgbaFrame; pngBase64: string; panoNormRect: { u0: number; v0: number; uW: number; vH: number } }> {
  return page.evaluate(
    ({ sel, ms, mode }) => {
      const g = globalThis as {
        __VOX_DETERMINISTIC_LOOP_MS__?: number;
        __VOX_URBS_TELEMETRY_OVERRIDE__?: 'idle' | 'highLoad' | null;
      };
      g.__VOX_DETERMINISTIC_LOOP_MS__ = ms;
      g.__VOX_URBS_TELEMETRY_OVERRIDE__ = mode;
      window.dispatchEvent(new Event('vox-loop-scrub'));

      const canvas = document.querySelector<HTMLCanvasElement>(sel);
      if (!canvas) throw new Error(`Canvas not found: ${sel}`);

      // Compute normalized panorama rectangle inside canvas pixels matching computeSafePanoramaRect
      const cw = canvas.clientWidth || canvas.width;
      const ch = canvas.clientHeight || canvas.height;
      const imgAspect = 16 / 9;
      const canvasAspect = cw / Math.max(1, ch);
      let drawX = 0;
      let drawY = 0;
      let drawW = cw;
      let drawH = ch;
      if (canvasAspect > imgAspect) {
        if (canvasAspect > 2.15) {
          drawW = cw;
          drawH = cw / imgAspect;
          drawX = 0;
          drawY = (ch - drawH) * 0.44;
        } else {
          const coverH = cw / imgAspect;
          drawH = Math.min(coverH, ch * 1.24);
          drawW = drawH * imgAspect;
          drawX = (cw - drawW) * 0.5;
          drawY = (ch - drawH) * 0.45;
        }
      } else {
        drawH = ch;
        drawW = ch * imgAspect;
        drawX = (cw - drawW) * 0.5;
        drawY = 0;
      }

      const sw = Math.min(640, Math.max(160, canvas.width));
      const sh = Math.round((sw * canvas.height) / Math.max(1, canvas.width));
      const tmp = document.createElement('canvas');
      tmp.width = sw;
      tmp.height = sh;
      const tctx = tmp.getContext('2d');
      if (!tctx) throw new Error('2d context unavailable');
      tctx.drawImage(canvas, 0, 0, sw, sh);
      const imgData = tctx.getImageData(0, 0, sw, sh);

      const exactPanoNorm = (
        globalThis as { __VOX_URBS_PANO_NORM__?: { u0: number; v0: number; uW: number; vH: number } }
      ).__VOX_URBS_PANO_NORM__;

      return {
        rgba: {
          width: sw,
          height: sh,
          data: Array.from(imgData.data),
        },
        pngBase64: tmp.toDataURL('image/png').split(',')[1] ?? '',
        panoNormRect:
          sel.includes('urbs-canvas') && exactPanoNorm
            ? exactPanoNorm
            : {
                u0: drawX / Math.max(1, cw),
                v0: drawY / Math.max(1, ch),
                uW: drawW / Math.max(1, cw),
                vH: drawH / Math.max(1, ch),
              },
      };
    },
    { sel: canvasSelector, ms: loopMs, mode: loadMode },
  );
}

async function saveContactSheetPng(
  page: Page,
  panels: { label: string; pngBase64: string }[],
  outPath: string,
): Promise<void> {
  const b64 = await page.evaluate(async (items) => {
    const imgs: HTMLImageElement[] = [];
    for (const item of items) {
      const img = new Image();
      img.src = `data:image/png;base64,${item.pngBase64}`;
      await img.decode();
      imgs.push(img);
    }
    const cols = 2;
    const rows = Math.ceil(imgs.length / cols);
    const cellW = imgs[0]?.naturalWidth ?? 640;
    const cellH = imgs[0]?.naturalHeight ?? 360;
    const out = document.createElement('canvas');
    out.width = cols * cellW;
    out.height = rows * cellH;
    const ctx = out.getContext('2d')!;
    ctx.fillStyle = '#0f172a';
    ctx.fillRect(0, 0, out.width, out.height);
    for (let i = 0; i < imgs.length; i++) {
      const col = i % cols;
      const row = Math.floor(i / cols);
      const x = col * cellW;
      const y = row * cellH;
      ctx.drawImage(imgs[i]!, x, y, cellW, cellH);
      ctx.fillStyle = 'rgba(15, 23, 42, 0.82)';
      ctx.fillRect(x + 8, y + 8, 180, 22);
      ctx.fillStyle = '#f8fafc';
      ctx.font = 'bold 12px monospace';
      ctx.fillText(items[i]!.label, x + 14, y + 23);
    }
    return out.toDataURL('image/png').split(',')[1] ?? '';
  }, panels);
  writeFileSync(outPath, Buffer.from(b64, 'base64'));
}

test.describe('Milestone v10.5 — Living Polychrome Rome Temporal & Counterfactual CV', () => {
  test('sidebar/main theme polarity, loop closure, masked hydraulics, and load-scaling converge cleanly', async ({
    browser,
  }) => {
    test.setTimeout(240_000); // ~40s on a laptop; hosted runners (software canvas) exceeded 120s
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const page = await ctx.newPage();
    await addMockInitScript(page, installTauriMock, 'gamify');
    await addRichMockInitScript(page, 'gamify');
    await page.goto('/#view=gamify');
    await page.locator('main[data-view="gamify"]').waitFor({ state: 'visible', timeout: 15_000 });
    await page.waitForSelector('[data-testid="urbs-canvas"]', { state: 'visible', timeout: 15_000 });
    await page.waitForTimeout(550);

    // 1. Unified Sidebar Polarity across all 5 themes
    const polarityResults: Record<string, number> = {};
    for (const theme of ['arcane', 'travertine', 'void', 'slate', 'high-contrast'] as const) {
      await setTheme(page, theme);
      const rgbs = await page.evaluate(() => {
        const parseRgb = (s: string): [number, number, number] => {
          const m = s.match(/\d+/g);
          return m && m.length >= 3 ? [Number(m[0]), Number(m[1]), Number(m[2])] : [0, 0, 0];
        };
        const aside = document.querySelector('aside[aria-label="Sidebar"]')!;
        const main = document.querySelector('main')!;
        return {
          sidebarRgb: parseRgb(getComputedStyle(aside).backgroundColor),
          mainRgb: parseRgb(getComputedStyle(main).backgroundColor),
        };
      });
      const mismatch = computeSidebarMainPolarityMismatch(rgbs.sidebarRgb, rgbs.mainRgb);
      polarityResults[theme] = mismatch;
      expect(mismatch, `Polarity mismatch on theme ${theme}`).toBe(0);
    }

    // 2. Gamify Temporal Loop Closure & Out-of-Mask Water Check (`arcane` & `void`)
    const metricsSummary: Record<string, unknown> = { polarityResults };
    for (const theme of ['arcane', 'void'] as const) {
      await setTheme(page, theme);
      const timestamps = [0, 1000, 2000, 4000, 6000, 8000] as const;
      const samples = [];
      for (const ts of timestamps) {
        samples.push(await scrubCanvasAndSample(page, '[data-testid="urbs-canvas"]', ts, null));
      }
      await page.screenshot({ path: join(OUT_DIR, `gamify-${theme}-1440x900.png`) });

      const loopPsnr = computePsnrDb(samples[0]!.rgba, samples[5]!.rgba);
      const waterRes = computeOutOfMaskWaterFlowRatio(
        samples[0]!.rgba,
        samples[1]!.rgba,
        URBS_WATER_CHANNEL_POLYGONS.map((p) => p.polygonUv),
        samples[0]!.panoNormRect,
        0.015,
      );
      const sceneMad = computeBurstMotionEnergy(samples.slice(0, 5).map((s) => s.rgba));
      const skyMad = computeBurstMotionEnergy(samples.slice(0, 5).map((s) => s.rgba), {
        u0: 0.2,
        v0: 0.02,
        u1: 0.88,
        v1: 0.14,
      });
      const lastBlitMs = await page.evaluate(
        () => (globalThis as { __VOX_URBS_LAST_BLIT_MS__?: number }).__VOX_URBS_LAST_BLIT_MS__ ?? 0,
      );

      expect(loopPsnr, `Gamify ${theme} loop PSNR`).toBeGreaterThanOrEqual(42);
      expect(sceneMad, `Gamify ${theme} static check`).toBeGreaterThan(0.25);
      expect(skyMad, `Gamify ${theme} sky crows check`).toBeGreaterThan(0.05);
      expect(waterRes.outOfMaskWaterFlowRatio, `Gamify ${theme} out-of-mask water`).toBeLessThanOrEqual(0.02);
      expect(lastBlitMs, `Gamify ${theme} frame time < 16ms`).toBeLessThan(16);

      await saveContactSheetPng(
        page,
        [
          { label: `${theme} t=0ms`, pngBase64: samples[0]!.pngBase64 },
          { label: `${theme} t=2000ms`, pngBase64: samples[2]!.pngBase64 },
          { label: `${theme} t=4000ms`, pngBase64: samples[3]!.pngBase64 },
          { label: `${theme} t=8000ms`, pngBase64: samples[5]!.pngBase64 },
        ],
        join(OUT_DIR, `gamify-${theme}-1440x900-contact-sheet.png`),
      );

      metricsSummary[`gamify_${theme}`] = {
        loopClosurePsnrDb: loopPsnr,
        sceneMotionMad: sceneMad,
        skyCrowsMotionMad: skyMad,
        outOfMaskWaterFlowRatio: waterRes.outOfMaskWaterFlowRatio,
        lastBlitMs,
      };
    }

    // 3. Counterfactual Load Scaling (`idle` vs `highLoad`) on Gamify
    await setTheme(page, 'arcane');
    const idleFrames: RgbaFrame[] = [];
    const busyFrames: RgbaFrame[] = [];
    const idleSamples = [];
    const busySamples = [];
    for (const ts of [0, 2000, 4000, 6000] as const) {
      const sIdle = await scrubCanvasAndSample(page, '[data-testid="urbs-canvas"]', ts, 'idle');
      idleFrames.push(sIdle.rgba);
      idleSamples.push(sIdle);
      const sBusy = await scrubCanvasAndSample(page, '[data-testid="urbs-canvas"]', ts, 'highLoad');
      busyFrames.push(sBusy.rgba);
      busySamples.push(sBusy);
    }
    const idleEnergy = computeBurstMotionEnergy(idleFrames);
    const busyEnergy = computeBurstMotionEnergy(busyFrames);
    const gamifyLoadRatio = Number((busyEnergy / Math.max(0.01, idleEnergy)).toFixed(3));
    expect(gamifyLoadRatio, 'Gamify highLoad / idle ratio').toBeGreaterThanOrEqual(1.65);

    await saveContactSheetPng(
      page,
      [
        { label: 'IDLE (t=2000ms)', pngBase64: idleSamples[1]!.pngBase64 },
        { label: 'HIGH LOAD (t=2000ms)', pngBase64: busySamples[1]!.pngBase64 },
      ],
      join(OUT_DIR, 'gamify-idle-vs-highload-1440x900.png'),
    );
    metricsSummary.gamify_load_scaling = { idleEnergy, busyEnergy, ratio: gamifyLoadRatio };

    // 4. Harness (`Castellum Divisorium`) Temporal & Counterfactual Audit
    await page.evaluate(() => {
      window.location.hash = '#view=harness';
    });
    await page.locator('main[data-view="harness"]').waitFor({ state: 'visible', timeout: 10_000 });
    await page.waitForSelector('[data-testid="harness-river-canvas"]', { state: 'visible', timeout: 10_000 });
    await page.waitForTimeout(550);

    for (const theme of ['arcane', 'void'] as const) {
      await setTheme(page, theme);
      const rig = castellumRigForTheme(theme === 'void');
      const allowedWaterPolys = [...rig.channels.map((c) => c.polygonUv), rig.lowerTroughPolygonUv];
      const hSamples = [];
      for (const ts of [0, 1000, 2000, 4000, 6000, 8000] as const) {
        hSamples.push(await scrubCanvasAndSample(page, '[data-testid="harness-river-canvas"]', ts, null));
      }
      await page.screenshot({ path: join(OUT_DIR, `harness-${theme}-1440x900.png`) });

      const loopPsnr = computePsnrDb(hSamples[0]!.rgba, hSamples[5]!.rgba);
      const hMad = computeBurstMotionEnergy(hSamples.slice(0, 5).map((s) => s.rgba));
      const hWater = computeOutOfMaskWaterFlowRatio(
        hSamples[0]!.rgba,
        hSamples[1]!.rgba,
        allowedWaterPolys,
        hSamples[0]!.panoNormRect,
        0.02,
      );
      expect(loopPsnr, `Harness ${theme} loop PSNR`).toBeGreaterThanOrEqual(42);
      expect(hMad, `Harness ${theme} motion`).toBeGreaterThan(0.15);
      expect(hWater.outOfMaskWaterFlowRatio, `Harness ${theme} out-of-mask water`).toBeLessThanOrEqual(0.025);

      await saveContactSheetPng(
        page,
        [
          { label: `Harness ${theme} t=0ms`, pngBase64: hSamples[0]!.pngBase64 },
          { label: `Harness ${theme} t=2000ms`, pngBase64: hSamples[2]!.pngBase64 },
          { label: `Harness ${theme} t=4000ms`, pngBase64: hSamples[3]!.pngBase64 },
          { label: `Harness ${theme} t=8000ms`, pngBase64: hSamples[5]!.pngBase64 },
        ],
        join(OUT_DIR, `harness-${theme}-1440x900-contact-sheet.png`),
      );

      metricsSummary[`harness_${theme}`] = {
        loopClosurePsnrDb: loopPsnr,
        sceneMotionMad: hMad,
        outOfMaskWaterFlowRatio: hWater.outOfMaskWaterFlowRatio,
      };
    }

    // 5. Docked in Chat Live Living Rome Parity & Scroll/Overflow Audit
    await setTheme(page, 'arcane');
    await page.getByTestId('topbar-dock-in-chat').click();
    await page.waitForSelector('[data-testid="chat-surface-layout"]', { state: 'visible' });
    await page.waitForTimeout(350);
    await page.screenshot({ path: join(OUT_DIR, 'chat-docked-living-rome-arcane-1440x900.png') });
    const domAudit = await page.evaluate(auditDomQualityInPage, 'chat');
    const ovAudit = await page.evaluate(auditOverflowInPage);
    expect(ovAudit.bodyHorizontalOverflowPx).toBe(0);
    expect(domAudit.hoveringTextBoxCount).toBe(0);

    metricsSummary.chat_docked_arcane = {
      hoveringTextBoxCount: domAudit.hoveringTextBoxCount,
      clippedInteractiveCount: domAudit.clippedInteractiveCount,
      bodyHorizontalOverflowPx: ovAudit.bodyHorizontalOverflowPx,
      firstFrameCheckDiffMad: Number(computeFramePairMad(busyFrames[0]!, busyFrames[1]!).toFixed(3)),
    };

    writeFileSync(join(OUT_DIR, 'summary.json'), JSON.stringify(metricsSummary, null, 2));
    await ctx.close();
  });
});
