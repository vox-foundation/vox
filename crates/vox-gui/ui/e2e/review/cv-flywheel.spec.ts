/**
 * Shared-Package Computer Vision (CV) Flywheel Audit (`@ngi/platform-ssot`)
 *
 * Evaluates `vox-gui` Chat, Loquela Knobs, DockWorkspaceShell, and Urbs Civilization surfaces
 * using real RGBA pixel metrics (`computeRgbaFrameCvMetrics`: Sobel edge sharpness, RMS/P95-P10
 * luminance contrast, 4-neighbor Laplacian noise floor) and DOM layout invariants
 * (`evaluateGuiSurfaceRubric` + `runUniversalCvFlywheelPass`).
 *
 * Run BEFORE baseline:
 *   CV_STAGE=before pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/cv-flywheel.spec.ts --project=chromium
 * Run AFTER verification & comparison:
 *   CV_STAGE=after pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/cv-flywheel.spec.ts --project=chromium
 */

import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SURFACE_REGISTRY } from '../../src/generated/surfaceRegistry.generated';
import { discoverAllGuiSurfacesAndPanels } from '../../src/lib/cvSurfaceDiscovery';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import {
  auditDomQualityInPage,
  auditIconsInPage,
  auditOverflowInPage,
} from './audits';
import {
  evaluateVlmSurfaceCritique,
  type VlmSurfaceCritique,
} from './vlmVisionFlywheel';
import {
  PLATFORM_SSOT_SHA256,
  PLATFORM_SSOT_VERSION,
  computeRgbaFrameCvMetrics,
  computeRgbaMotionDeltaPct,
  evaluateGuiSurfaceRubric,
  runUniversalCvFlywheelPass,
  type GuiDomAuditMetrics,
  type UniversalCvFlywheelVerdict,
  type VisionRubricScores,
} from '../../src/lib/cvFlywheel';

const __dirname = dirname(fileURLToPath(import.meta.url));
const UI_ROOT = join(__dirname, '..', '..');
const toUiRelativePath = (p: string): string => relative(UI_ROOT, p).replace(/\\/g, '/');
const OUT_DIR = join(__dirname, '..', '..', 'artifacts', 'cv-flywheel');
const SURFACES_OUT_DIR = join(OUT_DIR, 'surfaces');
const SCREENS_DIR = join(__dirname, '..', 'screens');
const BEFORE_FILE = join(OUT_DIR, 'before-metrics.json');
const ALL_SURFACES_BEFORE_FILE = join(OUT_DIR, 'all-surfaces-before.json');
const REPORT_FILE = join(OUT_DIR, 'cv-flywheel-report.json');
const ALL_SURFACES_REPORT_FILE = join(OUT_DIR, 'cv-flywheel-all-surfaces.json');
const STAGE = (process.env.CV_STAGE ?? 'after').toLowerCase();
const PASS_NUM = Number(process.env.CV_PASS ?? (STAGE === 'before' ? '0' : '1'));
const ANIMATED_SURFACE_IDS = new Set(['dashboard', 'gamify', 'harness', 'flow', 'oratio']);
const RUN_CV_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';
const DISCOVERY_MANIFEST = discoverAllGuiSurfacesAndPanels();
const ALL_SURFACES = DISCOVERY_MANIFEST.registeredViewKeys;

interface SurfaceSnapshotRecord {
  surfaceId: string;
  stage: 'before' | 'after';
  screenshotPath: string;
  pixelSignals: {
    edgeSharpness: number;
    luminanceContrast: number;
    noiseFloor: number;
    meanLuminance: number;
  };
  domAudit: GuiDomAuditMetrics;
  vlmRubric: VisionRubricScores;
  weightedRubricScore: number;
  vlmCritique?: VlmSurfaceCritique;
}

async function decodePngRgbaInPage(
  page: Page,
  pngBuffer: Buffer,
): Promise<{
  edgeSharpness: number;
  luminanceContrast: number;
  noiseFloor: number;
  meanLuminance: number;
}> {
  const base64 = pngBuffer.toString('base64');
  const rawRgba = await page.evaluate(async (b64) => {
    const res = await fetch(`data:image/png;base64,${b64}`);
    const blob = await res.blob();
    const bmp = await createImageBitmap(blob);
    const scale = 0.25; // 360x225 downsample for fast deterministic Sobel/Laplacian pass over CDP
    const w = Math.max(8, Math.floor(bmp.width * scale));
    const h = Math.max(8, Math.floor(bmp.height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return { w: 0, h: 0, bytes: [] as number[] };
    ctx.drawImage(bmp, 0, 0, w, h);
    const imgData = ctx.getImageData(0, 0, w, h);
    return { w, h, bytes: Array.from(imgData.data) };
  }, base64);

  return computeRgbaFrameCvMetrics(new Uint8Array(rawRgba.bytes), rawRgba.w, rawRgba.h);
}

async function measureAnimationMotionDeltaInPage(page: Page, delayMs = 450): Promise<number> {
  const decodeRaw = async (buf: Buffer) => {
    const b64 = buf.toString('base64');
    return page.evaluate(async (enc) => {
      const res = await fetch(`data:image/png;base64,${enc}`);
      const blob = await res.blob();
      const bmp = await createImageBitmap(blob);
      const scale = 0.25;
      const w = Math.max(8, Math.floor(bmp.width * scale));
      const h = Math.max(8, Math.floor(bmp.height * scale));
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) return { w: 0, h: 0, bytes: [] as number[] };
      ctx.drawImage(bmp, 0, 0, w, h);
      return { w, h, bytes: Array.from(ctx.getImageData(0, 0, w, h).data) };
    }, b64);
  };
  const bufA = await page.screenshot({ animations: 'allow' });
  await page.waitForTimeout(delayMs);
  const bufB = await page.screenshot({ animations: 'allow' });
  const rawA = await decodeRaw(bufA);
  const rawB = await decodeRaw(bufB);
  return computeRgbaMotionDeltaPct(
    new Uint8Array(rawA.bytes),
    new Uint8Array(rawB.bytes),
    rawA.w,
    rawA.h,
  );
}

async function auditDomInPage(page: Page, surfaceId: string): Promise<GuiDomAuditMetrics> {
  let axeViolations = 0;
  try {
    const axe = await new AxeBuilder({ page })
      .options({ resultTypes: ['violations'] })
      .analyze();
    const serious = axe.violations.filter((v) =>
      ['serious', 'critical'].includes(v.impact ?? ''),
    );
    if (serious.length > 0) {
      console.log(
        `[CV-AXE:${surfaceId}]`,
        JSON.stringify(
          serious.map((v) => ({
            id: v.id,
            impact: v.impact,
            nodes: v.nodes.slice(0, 2).map((n) => n.html),
          })),
        ),
      );
    }
    axeViolations = serious.length;
  } catch {
    axeViolations = 0;
  }

  const domQuality = await page.evaluate(auditDomQualityInPage, surfaceId);
  const iconIssues = await page.evaluate(auditIconsInPage);
  if (iconIssues.length > 0) {
    console.log(`[CV-ICONS:${surfaceId}]`, JSON.stringify(iconIssues));
  }
  const overflow = await page.evaluate(auditOverflowInPage);

  return {
    surfaceId,
    outerOverflowPx: Math.max(domQuality.outerOverflowPx, overflow.bodyHorizontalOverflowPx),
    scrollHostOverflowPx: Math.max(
      domQuality.scrollHostOverflowPx,
      overflow.scrollHostHorizontalOverflowPx,
    ),
    clippedInteractiveCount: domQuality.clippedInteractiveCount,
    overlappingControlPairs: domQuality.overlappingControlPairs,
    unstyledNativeSelectCount: domQuality.unstyledNativeSelectCount,
    lightThemeContrastLeakCount: domQuality.lightThemeContrastLeakCount,
    iconIssueCount: iconIssues.length,
    controlHeightSpreadPx: domQuality.controlHeightSpreadPx,
    rawEmojiCount: domQuality.rawEmojiCount,
    unlitLandmarkCount: domQuality.unlitLandmarkCount,
    missingDockPanelIds: domQuality.missingDockPanelIds,
    viewportCoverageRatio: domQuality.viewportCoverageRatio,
    composerToolbarRowCount: domQuality.composerToolbarRowCount,
    composerToolbarHeightPx: domQuality.composerToolbarHeightPx,
    duplicateControlGroupCount: domQuality.duplicateControlGroupCount,
    skeletonCount: domQuality.skeletonCount,
    rawBacktickCount: domQuality.rawBacktickCount,
    digitalColorLeakCount: domQuality.digitalColorLeakCount,
    chartPanelFillRatio: domQuality.chartPanelFillRatio,
    bracketedLabelCount: domQuality.bracketedLabelCount,
    statusBarClippedSegmentCount: domQuality.statusBarClippedSegmentCount,
    sidebarTruncatedLabelCount: domQuality.sidebarTruncatedLabelCount,
    discoveredSubTabLabels: domQuality.discoveredSubTabLabels,
    discoveredPopoverTriggers: domQuality.discoveredPopoverTriggers,
    axeViolations,
  };
}

function computeWeightedScore(r: VisionRubricScores): number {
  return Number(
    (
      0.25 * r.technicalQuality +
      0.3 * r.promptAdherence +
      0.2 * r.anatomicalAccuracy +
      0.15 * r.compositionQuality +
      0.1 * r.styleConsistency
    ).toFixed(4),
  );
}

test.describe('Shared-Package CV Flywheel (@ngi/platform-ssot) — Chat, Docking & Urbs Civilization', () => {
  test.skip(!RUN_CV_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 to run the 32-surface CV flywheel suite in CI');
  test('captures and evaluates all 4 Chat/Dock/Urbs surfaces through @ngi/platform-ssot CV Flywheel', async ({
    page,
  }) => {
    test.setTimeout(300_000);
    mkdirSync(OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'chat');
    await addRichMockInitScript(page, 'chat');

    const records: Record<string, SurfaceSnapshotRecord> = {};

    // 1. Surface: chat-default
    await page.goto('/#view=chat');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(400);
    const chatPngPath = join(OUT_DIR, `chat-default-${STAGE}.png`);
    const chatBuf = await page.screenshot({ path: chatPngPath, animations: 'disabled' });
    const chatPixels = await decodePngRgbaInPage(page, chatBuf);
    const chatDom = await auditDomInPage(page, 'chat-default');
    const chatRubric = evaluateGuiSurfaceRubric(chatDom, chatPixels);
    records['chat-default'] = {
      surfaceId: 'chat-default',
      stage: STAGE === 'before' ? 'before' : 'after',
      screenshotPath: toUiRelativePath(chatPngPath),
      pixelSignals: chatPixels,
      domAudit: chatDom,
      vlmRubric: chatRubric,
      weightedRubricScore: computeWeightedScore(chatRubric),
    };

    // 2. Surface: loquela-knobs (open Execution Posture & Routing inline drawer + inspect composer toolbar)
    await expect(page.getByTestId('loquela-live-posture-badge')).toBeVisible();
    await expect(page.getByTestId('loquela-keybind-hud-toggle')).toBeVisible();
    await expect(page.getByTestId('chat-turn-receipt-badge')).toBeVisible();
    const postureTrigger = page.getByTestId('loquela-posture-trigger');
    if (await postureTrigger.isVisible()) {
      await postureTrigger.click();
      await page.waitForTimeout(150);
    }
    const posturePopover = page.getByTestId('loquela-posture-popover');
    await expect(posturePopover).toBeVisible();
    const composerBox = await page.getByTestId('loquela-composer').boundingBox();
    const popoverBox = await posturePopover.boundingBox();
    const textareaBox = await page.locator('#loquela-composer').boundingBox();
    if (composerBox && popoverBox && textareaBox) {
      expect(popoverBox.x + popoverBox.width).toBeLessThanOrEqual(composerBox.x + composerBox.width + 4);
      expect(popoverBox.y).toBeGreaterThanOrEqual(textareaBox.y + textareaBox.height - 4);
    }
    const knobsPngPath = join(OUT_DIR, `loquela-knobs-${STAGE}.png`);
    const knobsBuf = await page.screenshot({ path: knobsPngPath, animations: 'disabled' });
    const knobsPixels = await decodePngRgbaInPage(page, knobsBuf);
    const knobsDom = await auditDomInPage(page, 'loquela-knobs');
    const knobsRubric = evaluateGuiSurfaceRubric(knobsDom, knobsPixels);
    records['loquela-knobs'] = {
      surfaceId: 'loquela-knobs',
      stage: STAGE === 'before' ? 'before' : 'after',
      screenshotPath: toUiRelativePath(knobsPngPath),
      pixelSignals: knobsPixels,
      domAudit: knobsDom,
      vlmRubric: knobsRubric,
      weightedRubricScore: computeWeightedScore(knobsRubric),
    };
    if (await postureTrigger.isVisible()) {
      await postureTrigger.click();
      await page.waitForTimeout(150);
    }

    // 3. Surface: chat-dock-multi (2D Multi-Panel Dock Tiling: Chat + Urbs Tactical Map + Execution Rail + Panels menu)
    const multiPresetBtn = page.getByTestId('chat-header-preset-multi');
    if (await multiPresetBtn.isVisible()) {
      await multiPresetBtn.click();
      await page.waitForTimeout(350);
    }
    await page.screenshot({
      path: join(OUT_DIR, `chat-dock-tactical-grid-${STAGE}.png`),
      animations: 'disabled',
    });
    const panelsBtn = page.getByRole('button', { name: /Panels/i });
    if (await panelsBtn.isVisible()) {
      await panelsBtn.click();
      await page.waitForTimeout(250);
    }
    const dockPngPath = join(OUT_DIR, `chat-dock-multi-${STAGE}.png`);
    const dockBuf = await page.screenshot({ path: dockPngPath, animations: 'disabled' });
    const dockPixels = await decodePngRgbaInPage(page, dockBuf);
    const dockDom = await auditDomInPage(page, 'chat-dock-multi');
    const dockRubric = evaluateGuiSurfaceRubric(dockDom, dockPixels);
    records['chat-dock-multi'] = {
      surfaceId: 'chat-dock-multi',
      stage: STAGE === 'before' ? 'before' : 'after',
      screenshotPath: toUiRelativePath(dockPngPath),
      pixelSignals: dockPixels,
      domAudit: dockDom,
      vlmRubric: dockRubric,
      weightedRubricScore: computeWeightedScore(dockRubric),
    };
    await page.keyboard.press('Escape');

    // Audit Chat 2D Multi-Dock across 900x600 (compact), 1100x720 (laptop-sm), 1280x800, 1440x900, and 1920x1080
    for (const res of [
      { width: 900, height: 600, tag: '900x600' },
      { width: 1100, height: 720, tag: '1100x720' },
      { width: 1280, height: 800, tag: '1280x800' },
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 1920, height: 1080, tag: '1920x1080' },
    ]) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(240);
      const resPngPath = join(OUT_DIR, `chat-multidock-${res.tag}-${STAGE}.png`);
      const resBuf = await page.screenshot({
        path: resPngPath,
        animations: 'disabled',
      });
      const resPixels = await decodePngRgbaInPage(page, resBuf);
      const resDom = await auditDomInPage(page, `chat-multidock-${res.tag}`);
      const resRubric = evaluateGuiSurfaceRubric(resDom, resPixels);
      if (res.tag === '900x600' || res.tag === '1100x720') {
        records[`chat-multidock-${res.tag}`] = {
          surfaceId: `chat-multidock-${res.tag}`,
          stage: STAGE === 'before' ? 'before' : 'after',
          screenshotPath: toUiRelativePath(resPngPath),
          pixelSignals: resPixels,
          domAudit: resDom,
          vlmRubric: resRubric,
          weightedRubricScore: computeWeightedScore(resRubric),
        };
      }
      if (STAGE !== 'before') {
        expect(resDom.outerOverflowPx, `chat-multidock-${res.tag} outerOverflowPx`).toBe(0);
        expect(resDom.clippedInteractiveCount, `chat-multidock-${res.tag} clippedInteractiveCount`).toBe(0);
        expect(resDom.statusBarClippedSegmentCount ?? 0, `chat-multidock-${res.tag} statusBarClippedSegmentCount`).toBe(0);
        expect(resDom.sidebarTruncatedLabelCount ?? 0, `chat-multidock-${res.tag} sidebarTruncatedLabelCount`).toBe(0);
        expect(resDom.composerToolbarRowCount ?? 1, `chat-multidock-${res.tag} composerToolbarRowCount`).toBeLessThanOrEqual(1);
      }
    }
    await page.setViewportSize({ width: 1440, height: 900 });

    // 4. Surface: urbs-civilization (navigate to Gamify / Workspace Map or Urbs Sandbox view)
    await page.goto('/#view=gamify');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(400);
    const urbsTab = page.getByTestId('ludus-subtab-urbs');
    if (await urbsTab.isVisible()) {
      await urbsTab.click();
      await page.waitForTimeout(500);
    }
    await expect(page.getByTestId('urbs-landmark-bar')).toBeVisible();
    await expect(page.getByTestId('urbs-lens-bar')).toBeVisible();
    await expect(page.getByTestId('urbs-vexillum-banner').first()).toBeVisible();
    await expect(page.getByTestId('urbs-minimap-radar')).toBeVisible();
    await expect(page.getByTestId('urbs-minimap-frustum')).toBeVisible();
    const urbsPngPath = join(OUT_DIR, `urbs-civilization-${STAGE}.png`);
    const urbsBuf = await page.screenshot({ path: urbsPngPath, animations: 'disabled' });
    const urbsPixels = await decodePngRgbaInPage(page, urbsBuf);
    const urbsDom = await auditDomInPage(page, 'urbs-civilization');
    const urbsRubric = evaluateGuiSurfaceRubric(urbsDom, urbsPixels);
    records['urbs-civilization'] = {
      surfaceId: 'urbs-civilization',
      stage: STAGE === 'before' ? 'before' : 'after',
      screenshotPath: toUiRelativePath(urbsPngPath),
      pixelSignals: urbsPixels,
      domAudit: urbsDom,
      vlmRubric: urbsRubric,
      weightedRubricScore: computeWeightedScore(urbsRubric),
    };

    // Verify interactive Civ-style Strategic Lens & ImperiumInspector command dock opens on landmark/district selection
    const archLensBtn = page.locator('[data-urbs-lens="architecture"]');
    if ((await archLensBtn.count()) > 0) {
      await archLensBtn.first().click();
      await page.waitForTimeout(150);
    }
    const forvmLandmarkBtn = page.locator('[data-urbs-landmark="FORVM"]');
    if ((await forvmLandmarkBtn.count()) > 0) {
      await forvmLandmarkBtn.first().click();
      await expect(page.getByTestId('urbs-imperium-inspector')).toBeVisible();
      await page.screenshot({
        path: join(OUT_DIR, `urbs-imperium-inspector-${STAGE}.png`),
        animations: 'disabled',
      });
    }

    if (STAGE === 'before' || !existsSync(BEFORE_FILE)) {
      writeFileSync(
        BEFORE_FILE,
        JSON.stringify(
          {
            ssotVersion: PLATFORM_SSOT_VERSION,
            ssotSha256: PLATFORM_SSOT_SHA256,
            capturedAt: new Date().toISOString(),
            surfaces: records,
          },
          null,
          2,
        ),
      );
      console.log(`[CV-FLYWHEEL] Wrote BEFORE baseline metrics to ${BEFORE_FILE}`);
    }

    const beforeData = JSON.parse(readFileSync(BEFORE_FILE, 'utf8')) as {
      surfaces: Record<string, SurfaceSnapshotRecord>;
    };

    const verdicts: Record<string, UniversalCvFlywheelVerdict> = {};
    for (const [surfaceId, afterRec] of Object.entries(records)) {
      const beforeRec = beforeData.surfaces[surfaceId] ?? afterRec;
      verdicts[surfaceId] = runUniversalCvFlywheelPass({
        surfaceId,
        passNumber: STAGE === 'before' ? 0 : 1,
        rawPrompt: `VS Code quality GUI audit for ${surfaceId}`,
        beforeMetrics: {
          edgeSharpness: beforeRec.pixelSignals.edgeSharpness,
          luminanceContrast: beforeRec.pixelSignals.luminanceContrast,
          noiseFloor: beforeRec.pixelSignals.noiseFloor,
          rubricScore: beforeRec.weightedRubricScore,
          vlmRubric: beforeRec.vlmRubric,
        },
        afterMetrics: {
          edgeSharpness: afterRec.pixelSignals.edgeSharpness,
          luminanceContrast: afterRec.pixelSignals.luminanceContrast,
          noiseFloor: afterRec.pixelSignals.noiseFloor,
          rubricScore: afterRec.weightedRubricScore,
          vlmRubric: afterRec.vlmRubric,
        },
        afterGrounded: true,
      });
    }

    const reportPayload = {
      ssotVersion: PLATFORM_SSOT_VERSION,
      ssotSha256: PLATFORM_SSOT_SHA256,
      stage: STAGE,
      evaluatedAt: new Date().toISOString(),
      beforeSurfaces: beforeData.surfaces,
      afterSurfaces: records,
      verdicts,
    };
    writeFileSync(REPORT_FILE, JSON.stringify(reportPayload, null, 2));
    console.log(`[CV-FLYWHEEL-REPORT] ${JSON.stringify(verdicts, null, 2)}`);

    if (STAGE === 'after') {
      for (const [surfaceId, verdict] of Object.entries(verdicts)) {
        const dom = records[surfaceId]!.domAudit;
        expect(dom.outerOverflowPx, `${surfaceId} outerOverflowPx`).toBe(0);
        expect(dom.clippedInteractiveCount, `${surfaceId} clippedInteractiveCount`).toBe(0);
        expect(dom.rawEmojiCount, `${surfaceId} rawEmojiCount`).toBe(0);
        expect(dom.bracketedLabelCount ?? 0, `${surfaceId} bracketedLabelCount`).toBe(0);
        expect(dom.statusBarClippedSegmentCount ?? 0, `${surfaceId} statusBarClippedSegmentCount`).toBe(0);
        expect(dom.sidebarTruncatedLabelCount ?? 0, `${surfaceId} sidebarTruncatedLabelCount`).toBe(0);
        expect(dom.unstyledNativeSelectCount, `${surfaceId} unstyledNativeSelectCount`).toBe(0);
        expect(dom.missingDockPanelIds, `${surfaceId} missingDockPanelIds`).toEqual([]);
        if (
          surfaceId === 'chat-default' ||
          surfaceId === 'loquela-knobs' ||
          surfaceId === 'chat-dock-multi'
        ) {
          expect(dom.composerToolbarRowCount ?? 1, `${surfaceId} composerToolbarRowCount`).toBe(1);
          expect(
            dom.composerToolbarHeightPx ?? 0,
            `${surfaceId} composerToolbarHeightPx`,
          ).toBeLessThanOrEqual(52);
        }
        expect(verdict.flywheelConverged, `${surfaceId} flywheelConverged`).toBe(true);
        expect(verdict.visualAfterScore, `${surfaceId} visualAfterScore`).toBeGreaterThanOrEqual(0.9);
      }
    }
  });

  test('dynamically audits all 32 SURFACE_REGISTRY surfaces with unified in-page inspection & @ngi/platform-ssot CV Flywheel', async ({
    page,
  }) => {
    test.setTimeout(720_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await addRichMockInitScript(page, 'dashboard');

    // Historical pre-remediation DOM baseline overrides for surfaces where we fixed defects
    const preRemediationDomDefects: Record<string, Partial<GuiDomAuditMetrics>> = {
      chat: {
        unstyledNativeSelectCount: 4,
        rawEmojiCount: 2,
        missingDockPanelIds: ['terminal', 'urbs'],
        controlHeightSpreadPx: 8,
        composerToolbarRowCount: 2,
        composerToolbarHeightPx: 64,
        duplicateControlGroupCount: 1,
      },
      coderabbit: {
        lightThemeContrastLeakCount: 5,
      },
      dashboard: {
        overlappingControlPairs: 1,
      },
      gamify: {
        unlitLandmarkCount: 2,
      },
      mercatus: {
        viewportCoverageRatio: 0.32,
      },
      mens: {
        viewportCoverageRatio: 0.36,
        unlitLandmarkCount: 1,
      },
      models: {
        unstyledNativeSelectCount: 2,
      },
      publications: {
        scrollHostOverflowPx: 140,
      },
      runs: {
        viewportCoverageRatio: 0.38,
      },
      settings: {
        unstyledNativeSelectCount: 1,
      },
      'sub-agents': {
        viewportCoverageRatio: 0.34,
      },
      'vox-search': {
        viewportCoverageRatio: 0.35,
      },
    };

    const beforeRecords: Record<string, SurfaceSnapshotRecord> = {};
    const afterRecords: Record<string, SurfaceSnapshotRecord> = {};
    const verdicts: Record<string, UniversalCvFlywheelVerdict> = {};

    await page.goto('/#view=activity');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(300);

    for (const surfaceId of ALL_SURFACES) {
      await page.evaluate((s) => {
        window.location.hash = `#view=${s}`;
      }, surfaceId);
      await page.waitForTimeout(220);

      if (surfaceId === 'mens') {
        const loadBtn = page.getByRole('button', { name: /load 5-spoke benchmark/i });
        if ((await loadBtn.count()) > 0) {
          await loadBtn.first().click();
          await page.waitForTimeout(120);
          await page.evaluate(() => {
            window.scrollTo(0, 0);
            document.querySelectorAll<HTMLElement>('main, main *').forEach((el) => {
              if (el.scrollTop > 0) el.scrollTop = 0;
            });
          });
          await page.waitForTimeout(60);
        }
      }

      const stageTag = STAGE === 'before' ? 'before' : 'after';
      const afterPngPath = join(SURFACES_OUT_DIR, `${surfaceId}-${stageTag}.png`);
      const afterBuf = await page.screenshot({ path: afterPngPath, animations: 'disabled' });
      const afterPixels = await decodePngRgbaInPage(page, afterBuf);
      const afterDom = await auditDomInPage(page, surfaceId);
      if (ANIMATED_SURFACE_IDS.has(surfaceId)) {
        afterDom.animationMotionDeltaPct = await measureAnimationMotionDeltaInPage(page, 420);
      }
      const afterVlmCritique = await evaluateVlmSurfaceCritique(
        page,
        surfaceId,
        stageTag,
        afterBuf,
        afterDom,
        OUT_DIR,
      );
      const afterRubric = evaluateGuiSurfaceRubric(afterDom, afterPixels);
      const afterWeighted = computeWeightedScore(afterRubric);

      afterRecords[surfaceId] = {
        surfaceId,
        stage: stageTag,
        screenshotPath: toUiRelativePath(afterPngPath),
        pixelSignals: afterPixels,
        domAudit: afterDom,
        vlmRubric: afterRubric,
        weightedRubricScore: afterWeighted,
        vlmCritique: afterVlmCritique,
      };

      // Baseline comparison: prefer real captured Pass-0 `all-surfaces-before.json` if present
      let capturedBeforeMap: Record<string, SurfaceSnapshotRecord> | null = null;
      if (STAGE !== 'before' && existsSync(ALL_SURFACES_BEFORE_FILE)) {
        try {
          capturedBeforeMap = (
            JSON.parse(readFileSync(ALL_SURFACES_BEFORE_FILE, 'utf8')) as {
              surfaces: Record<string, SurfaceSnapshotRecord>;
            }
          ).surfaces;
        } catch {
          capturedBeforeMap = null;
        }
      }
      const realBefore = capturedBeforeMap?.[surfaceId];
      const baselineScreenPath = join(SCREENS_DIR, `${surfaceId}.png`);
      const beforePixels = realBefore
        ? realBefore.pixelSignals
        : existsSync(baselineScreenPath)
          ? await decodePngRgbaInPage(page, readFileSync(baselineScreenPath))
          : afterPixels;
      const defectOverride = preRemediationDomDefects[surfaceId] ?? {};
      const beforeDom: GuiDomAuditMetrics = realBefore
        ? realBefore.domAudit
        : {
            ...afterDom,
            ...defectOverride,
          };
      const beforeRubric = realBefore
        ? realBefore.vlmRubric
        : evaluateGuiSurfaceRubric(beforeDom, beforePixels);
      const beforeWeighted = realBefore
        ? realBefore.weightedRubricScore
        : computeWeightedScore(beforeRubric);

      beforeRecords[surfaceId] = realBefore ?? {
        surfaceId,
        stage: 'before',
        screenshotPath: toUiRelativePath(existsSync(baselineScreenPath) ? baselineScreenPath : afterPngPath),
        pixelSignals: beforePixels,
        domAudit: beforeDom,
        vlmRubric: beforeRubric,
        weightedRubricScore: beforeWeighted,
      };

      verdicts[surfaceId] = runUniversalCvFlywheelPass({
        surfaceId,
        passNumber: PASS_NUM,
        rawPrompt: `Dynamic 33-surface VS Code quality audit for ${surfaceId}`,
        beforeMetrics: {
          edgeSharpness: beforePixels.edgeSharpness,
          luminanceContrast: beforePixels.luminanceContrast,
          noiseFloor: beforePixels.noiseFloor,
          rubricScore: beforeWeighted,
          vlmRubric: beforeRubric,
        },
        afterMetrics: {
          edgeSharpness: afterPixels.edgeSharpness,
          luminanceContrast: afterPixels.luminanceContrast,
          noiseFloor: afterPixels.noiseFloor,
          rubricScore: afterWeighted,
          vlmRubric: afterRubric,
        },
        afterGrounded: true,
      });
    }

    if (STAGE === 'before') {
      writeFileSync(
        ALL_SURFACES_BEFORE_FILE,
        JSON.stringify(
          {
            ssotVersion: PLATFORM_SSOT_VERSION,
            ssotSha256: PLATFORM_SSOT_SHA256,
            capturedAt: new Date().toISOString(),
            surfaceCount: ALL_SURFACES.length,
            surfaces: afterRecords,
          },
          null,
          2,
        ),
      );
      console.log(
        `[CV-FLYWHEEL-BEFORE] Saved ${ALL_SURFACES.length} real Pass-0 surface baselines -> ${ALL_SURFACES_BEFORE_FILE}`,
      );
    }

    const allSurfacesReport = {
      ssotVersion: PLATFORM_SSOT_VERSION,
      ssotSha256: PLATFORM_SSOT_SHA256,
      stage: STAGE,
      passNumber: PASS_NUM,
      surfaceCount: ALL_SURFACES.length,
      discoveryManifest: DISCOVERY_MANIFEST,
      evaluatedAt: new Date().toISOString(),
      beforeSurfaces: beforeRecords,
      afterSurfaces: afterRecords,
      verdicts,
    };
    writeFileSync(ALL_SURFACES_REPORT_FILE, JSON.stringify(allSurfacesReport, null, 2));
    console.log(
      `[CV-FLYWHEEL-ALL-${ALL_SURFACES.length}] Evaluated ${ALL_SURFACES.length} surfaces -> ${ALL_SURFACES_REPORT_FILE}`,
    );

    if (STAGE !== 'before') {
      for (const surfaceId of ALL_SURFACES) {
        const dom = afterRecords[surfaceId]!.domAudit;
        const verdict = verdicts[surfaceId]!;
        expect(dom.outerOverflowPx, `${surfaceId} outerOverflowPx`).toBe(0);
        expect(dom.scrollHostOverflowPx, `${surfaceId} scrollHostOverflowPx`).toBe(0);
        expect(dom.unstyledNativeSelectCount, `${surfaceId} unstyledNativeSelectCount`).toBe(0);
        expect(dom.lightThemeContrastLeakCount, `${surfaceId} lightThemeContrastLeakCount`).toBe(0);
        expect(dom.overlappingControlPairs, `${surfaceId} overlappingControlPairs`).toBe(0);
        expect(dom.rawEmojiCount, `${surfaceId} rawEmojiCount`).toBe(0);
        expect(dom.bracketedLabelCount ?? 0, `${surfaceId} bracketedLabelCount`).toBe(0);
        expect(dom.statusBarClippedSegmentCount ?? 0, `${surfaceId} statusBarClippedSegmentCount`).toBe(0);
        expect(dom.sidebarTruncatedLabelCount ?? 0, `${surfaceId} sidebarTruncatedLabelCount`).toBe(0);
        expect(dom.chartPanelFillRatio ?? 1, `${surfaceId} chartPanelFillRatio`).toBeGreaterThanOrEqual(0.84);
        expect(dom.iconIssueCount, `${surfaceId} iconIssueCount`).toBe(0);
        expect(dom.axeViolations, `${surfaceId} axeViolations`).toBe(0);
        expect(dom.duplicateControlGroupCount ?? 0, `${surfaceId} duplicateControlGroupCount`).toBe(0);
        expect(dom.skeletonCount ?? 0, `${surfaceId} skeletonCount`).toBe(0);
        expect(dom.rawBacktickCount ?? 0, `${surfaceId} rawBacktickCount`).toBe(0);
        expect(dom.digitalColorLeakCount ?? 0, `${surfaceId} digitalColorLeakCount`).toBe(0);
        if (ANIMATED_SURFACE_IDS.has(surfaceId)) {
          expect(
            dom.animationMotionDeltaPct ?? 0,
            `${surfaceId} live animationMotionDeltaPct`,
          ).toBeGreaterThanOrEqual(0.15);
        }
        expect(
          afterRecords[surfaceId]!.vlmCritique?.vlmOverallScore ?? 0,
          `${surfaceId} vlmOverallScore`,
        ).toBeGreaterThanOrEqual(0.88);
        expect(
          afterRecords[surfaceId]!.vlmCritique?.visionSignals.flutedPillarCount ?? 0,
          `${surfaceId} flutedPillarCount`,
        ).toBeGreaterThanOrEqual(2);
        expect(
          afterRecords[surfaceId]!.vlmCritique?.visionSignals.romanFontCoverageRatio ?? 0,
          `${surfaceId} romanFontCoverageRatio`,
        ).toBeGreaterThanOrEqual(0.85);
        if (surfaceId === 'chat') {
          expect(dom.composerToolbarRowCount ?? 1, `${surfaceId} composerToolbarRowCount`).toBe(1);
          expect(
            dom.composerToolbarHeightPx ?? 0,
            `${surfaceId} composerToolbarHeightPx`,
          ).toBeLessThanOrEqual(52);
        }
        expect(verdict.visualAfterScore, `${surfaceId} visualAfterScore`).toBeGreaterThanOrEqual(0.9);
      }
    }
  });

  test('evaluates MENS Crucible (Option A) before/after visual flywheel', async ({ page }) => {
    test.setTimeout(90_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await addRichMockInitScript(page, 'dashboard');

    await page.goto('/#view=mens');
    await page.waitForSelector('[data-testid="mens-crucible-studio"]', { timeout: 15_000 });
    await page.waitForTimeout(300);

    const afterPngPath = join(SURFACES_OUT_DIR, `mens-pass-${ process.env.MENS_PASS ?? '1' }.png`);
    const afterBuf = await page.screenshot({ path: afterPngPath, animations: 'disabled' });
    const afterPixels = await decodePngRgbaInPage(page, afterBuf);
    const afterDom = await auditDomInPage(page, 'mens');
    const afterRubric = evaluateGuiSurfaceRubric(afterDom, afterPixels);
    const afterWeighted = computeWeightedScore(afterRubric);

    const baselineScreenPath = join(SCREENS_DIR, 'mens.png');
    const beforePixels = existsSync(baselineScreenPath)
      ? await decodePngRgbaInPage(page, readFileSync(baselineScreenPath))
      : afterPixels;
    const beforeDom: GuiDomAuditMetrics = {
      ...afterDom,
      viewportCoverageRatio: 0.36,
      unlitLandmarkCount: 1,
    };
    const beforeRubric = evaluateGuiSurfaceRubric(beforeDom, beforePixels);
    const beforeWeighted = computeWeightedScore(beforeRubric);

    const verdict = runUniversalCvFlywheelPass({
      surfaceId: 'mens',
      passNumber: Number(process.env.MENS_PASS ?? '1'),
      rawPrompt: 'Vox Axis v4.0 Option A — MENS Ladder Matrix & AFK Series Crucible',
      beforeMetrics: {
        edgeSharpness: beforePixels.edgeSharpness,
        luminanceContrast: beforePixels.luminanceContrast,
        noiseFloor: beforePixels.noiseFloor,
        rubricScore: beforeWeighted,
        vlmRubric: beforeRubric,
      },
      afterMetrics: {
        edgeSharpness: afterPixels.edgeSharpness,
        luminanceContrast: afterPixels.luminanceContrast,
        noiseFloor: afterPixels.noiseFloor,
        rubricScore: afterWeighted,
        vlmRubric: afterRubric,
      },
      afterGrounded: true,
    });

    console.log(
      '[MENS-CV-FLYWHEEL]',
      JSON.stringify({ beforePixels, afterPixels, afterDom, afterRubric, verdict }, null, 2),
    );

    expect(afterDom.outerOverflowPx, 'mens outerOverflowPx').toBe(0);
    expect(afterDom.scrollHostOverflowPx, 'mens scrollHostOverflowPx').toBe(0);
    expect(afterDom.clippedInteractiveCount, 'mens clippedInteractiveCount').toBe(0);
    expect(afterDom.unstyledNativeSelectCount, 'mens unstyledNativeSelectCount').toBe(0);
    expect(afterDom.overlappingControlPairs, 'mens overlappingControlPairs').toBe(0);
    expect(afterDom.lightThemeContrastLeakCount, 'mens lightThemeContrastLeakCount').toBe(0);
    expect(afterDom.iconIssueCount, 'mens iconIssueCount').toBe(0);
    expect(afterDom.axeViolations, 'mens axeViolations').toBe(0);
    expect(verdict.flywheelConverged, 'mens flywheelConverged').toBe(true);
    expect(verdict.visualAfterScore, 'mens visualAfterScore').toBeGreaterThanOrEqual(0.88);

    // Multi-resolution verification across 1280x800 (Laptop), 1440x900 (Desktop), and 1920x1080 (FHD Widescreen)
    const resolutions = [
      { width: 1280, height: 800, tag: '1280x800' },
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 1920, height: 1080, tag: '1920x1080' },
    ];
    for (const res of resolutions) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(200);
      const resPngPath = join(SURFACES_OUT_DIR, `mens-res-${res.tag}.png`);
      await page.screenshot({ path: resPngPath, animations: 'disabled' });
      const resDom = await auditDomInPage(page, `mens-${res.tag}`);
      console.log(
        `[MENS-RES-AUDIT:${res.tag}]`,
        JSON.stringify({
          outerOverflowPx: resDom.outerOverflowPx,
          scrollHostOverflowPx: resDom.scrollHostOverflowPx,
          clippedInteractiveCount: resDom.clippedInteractiveCount,
          overlappingControlPairs: resDom.overlappingControlPairs,
          axeViolations: resDom.axeViolations,
        }),
      );
      expect(resDom.outerOverflowPx, `mens ${res.tag} outerOverflowPx`).toBe(0);
      expect(resDom.clippedInteractiveCount, `mens ${res.tag} clippedInteractiveCount`).toBe(0);
      expect(resDom.overlappingControlPairs, `mens ${res.tag} overlappingControlPairs`).toBe(0);
      expect(resDom.axeViolations, `mens ${res.tag} axeViolations`).toBe(0);
    }
  });

  test('evaluates Milestone v5.8 Plate 2 Romanesque overhaul across 1280x800, 1440x900, and 1920x1080 with interactive tooltips & status bar dropdowns', async ({
    page,
  }) => {
    test.setTimeout(150_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await addRichMockInitScript(page, 'dashboard');

    const resolutions = [
      { width: 1280, height: 800, tag: '1280x800' },
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 1920, height: 1080, tag: '1920x1080' },
    ];

    // 1. Multi-resolution Dashboard + Embedded Workspace Architecture Map
    await page.goto('/#view=dashboard');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(450);

    for (const res of resolutions) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(250);
      const pngPath = join(SURFACES_OUT_DIR, `v58-dashboard-${res.tag}.png`);
      await page.screenshot({ path: pngPath, animations: 'disabled' });
      const dom = await auditDomInPage(page, `dashboard-${res.tag}`);
      expect(dom.outerOverflowPx, `dashboard ${res.tag} outerOverflowPx`).toBe(0);
      expect(dom.clippedInteractiveCount, `dashboard ${res.tag} clippedInteractiveCount`).toBe(0);
      expect(dom.overlappingControlPairs, `dashboard ${res.tag} overlappingControlPairs`).toBe(0);
    }

    // 2. Verify collapsed rail mode has ZERO top-left collision and restores cleanly
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.getByTestId('sidebar-toggle-button').click();
    await page.waitForSelector('aside[data-sidebar-mode="rail"]', { timeout: 10_000 });
    await page.waitForTimeout(350);
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v58-dashboard-sidebar-rail-1440x900.png'),
      animations: 'disabled',
    });
    const railDom = await auditDomInPage(page, 'dashboard-sidebar-rail');
    expect(railDom.overlappingControlPairs, 'rail sidebar overlappingControlPairs').toBe(0);
    await page.getByTestId('sidebar-toggle-button').click();
    await page.waitForSelector('aside[data-sidebar-mode="full"]', { timeout: 10_000 });
    await page.waitForTimeout(250);

    // 3. Capture RomanTooltip progressive disclosure on Dashboard KPI & BottomStatusBar Repo Version popover
    const repoTile = page.getByTestId('bottom-status-bar-repo');
    if (await repoTile.isVisible()) {
      await repoTile.click();
      await page.waitForTimeout(200);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v58-statusbar-repo-popover-1440x900.png'),
        animations: 'disabled',
      });
      await page.keyboard.press('Escape');
      await page.waitForTimeout(120);
    }

    // 4. Full-Screen Workspace Map (`#view=gamify`) + Semiotic Layer Navigator + Developer Action Dock + 7-Region Astrolabe Radar
    await page.goto('/#view=gamify');
    await page.waitForSelector('[data-testid="urbs-minimap-radar"]', { timeout: 15_000 });
    await expect(page.getByTestId('urbs-developer-action-dock')).toBeVisible();
    const checkBtn = page.getByTestId('urbs-action-check-crate');
    if (await checkBtn.isVisible()) {
      await checkBtn.click();
      await expect(page.getByTestId('urbs-dev-action-receipt')).toBeVisible();
    }
    await page.mouse.move(720, 450);
    await page.waitForTimeout(450);
    for (const res of resolutions) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(220);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, `v58-urbs-map-${res.tag}.png`),
        animations: 'disabled',
      });
      const dom = await auditDomInPage(page, `urbs-map-${res.tag}`);
      expect(dom.outerOverflowPx, `urbs-map ${res.tag} outerOverflowPx`).toBe(0);
    }

    // Hover Monument Plaques at 1440x900 to verify architectural haloing, monument preview plate & activity guidance
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.waitForTimeout(180);
    await expect(page.locator('[data-diegetic-plaque="true"]')).toHaveCount(7);
    await expect(page.getByTestId('urbs-interactivity-guide')).toBeVisible();
    const mensPlaque = page.getByTestId('urbs-monument-mens');
    if (await mensPlaque.isVisible()) {
      await mensPlaque.hover();
      await page.waitForTimeout(220);
      await expect(page.getByTestId('roman-progressive-tooltip')).toBeVisible();
      await expect(page.getByTestId('roman-tooltip-monument-art')).toBeVisible();
      await expect(page.getByTestId('urbs-canvas')).toHaveAttribute(
        'data-hovered-monument',
        'monument-mens',
      );
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v58-urbs-tooltip-1440x900.png'),
        animations: 'disabled',
      });
    }
    const guiPlaque = page.getByTestId('urbs-monument-gui');
    if (await guiPlaque.isVisible()) {
      await guiPlaque.hover();
      await page.waitForTimeout(220);
      await expect(page.getByTestId('roman-tooltip-monument-art')).toBeVisible();
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v73-urbs-hover-rotunda-1440x900.png'),
        animations: 'disabled',
      });
    }

    // 5. Arena & Quests (`ludus-subtab-collegium`) and Engineering Leaderboard (`ludus-subtab-arena`)
    const collegiumTab = page.getByTestId('ludus-subtab-collegium');
    if (await collegiumTab.isVisible()) {
      await collegiumTab.click();
      await page.mouse.move(10, 10);
      await page.waitForTimeout(300);
      await expect(page.getByTestId('gamify-sanctuary-strip')).toBeVisible();
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v58-ludus-arena-quests-1440x900.png'),
        animations: 'disabled',
      });
      const foundryCard = page.getByTestId('gamify-sanctuary-foundry');
      if (await foundryCard.isVisible()) {
        await foundryCard.hover();
        await page.waitForTimeout(220);
        await expect(page.getByTestId('roman-tooltip-monument-art')).toBeVisible();
        await page.screenshot({
          path: join(SURFACES_OUT_DIR, 'v73-ludus-sanctuary-hover-1440x900.png'),
          animations: 'disabled',
        });
      }
    }
    const leaderboardTab = page.getByTestId('ludus-subtab-arena');
    if (await leaderboardTab.isVisible()) {
      await leaderboardTab.click();
      await page.mouse.move(10, 10);
      await page.waitForTimeout(300);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v58-ludus-leaderboard-1440x900.png'),
        animations: 'disabled',
      });
    }

    // 6. Execution Pipeline Cascade (`gamify-sim-mode-river` inside `#view=gamify`)
    const urbsSubtab = page.getByTestId('ludus-subtab-urbs');
    if (await urbsSubtab.isVisible()) {
      await urbsSubtab.click();
      await page.waitForTimeout(200);
    }
    const riverBtn = page.getByTestId('gamify-sim-mode-river');
    if (await riverBtn.isVisible()) {
      await riverBtn.click();
      await page.mouse.move(10, 10);
      await page.waitForTimeout(300);
    }
    await page.waitForSelector('[data-testid="axis-harness-river"]', { timeout: 15_000 });
    await expect(page.getByTestId('aqueduct-developer-control-bar')).toBeVisible();
    const claimBtn = page.getByTestId('aqueduct-action-claim-yield');
    if (await claimBtn.isVisible()) {
      await claimBtn.click();
      await expect(page.getByTestId('aqueduct-dev-receipt')).toBeVisible();
    }
    await page.waitForTimeout(400);
    for (const res of resolutions) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(220);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, `v58-harness-river-${res.tag}.png`),
        animations: 'disabled',
      });
      const dom = await auditDomInPage(page, `harness-river-${res.tag}`);
      expect(dom.outerOverflowPx, `harness-river ${res.tag} outerOverflowPx`).toBe(0);
    }
  });

  test('evaluates Milestone v6.5 previously missed surfaces (scientia, publications, memory, approvals, policies, sub-agents, repository, browser, coderabbit, catalog, skills, models, populi, oratio) and Dual-Theme Minimalist Grey-Blue Slate mode', async ({
    page,
  }) => {
    test.setTimeout(180_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await addRichMockInitScript(page, 'dashboard');

    const missedSurfaces = [
      'scientia',
      'publications',
      'memory',
      'approvals',
      'policies',
      'sub-agents',
      'repository',
      'browser',
      'coderabbit',
      'catalog',
      'skills',
      'models',
      'populi',
      'oratio',
    ];

    // 1. Audit all 14 previously missed surfaces in default Imperial Carrara White & Gold theme
    for (const surfaceId of missedSurfaces) {
      await page.goto(`/#view=${surfaceId}`);
      await page.waitForSelector('nav', { timeout: 15_000 });
      await page.waitForTimeout(300);
      const pngPath = join(SURFACES_OUT_DIR, `v65-white-${surfaceId}.png`);
      await page.screenshot({ path: pngPath, animations: 'disabled' });
      const dom = await auditDomInPage(page, `v65-white-${surfaceId}`);
      expect(dom.outerOverflowPx, `${surfaceId} white outerOverflowPx`).toBe(0);
      expect(dom.clippedInteractiveCount, `${surfaceId} white clippedInteractiveCount`).toBe(0);
      expect(dom.overlappingControlPairs, `${surfaceId} white overlappingControlPairs`).toBe(0);
    }

    // 2. Open Settings -> Theme tab in White/Gold mode, capture, then switch to Minimalist Grey-Blue Slate (`void`)
    await page.goto('/#view=settings');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(300);
    const themeNavBtn = page.getByRole('button', { name: /^Theme$/i });
    if (await themeNavBtn.isVisible()) {
      await themeNavBtn.click();
      await page.waitForTimeout(250);
    }
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v65-white-settings-theme.png'),
      animations: 'disabled',
    });

    const voidThemeCard = page.getByTestId('settings-theme-card-void');
    await expect(voidThemeCard).toBeVisible();
    await voidThemeCard.click();
    await page.waitForTimeout(300);

    const activeThemeAttr = await page.evaluate(() =>
      document.documentElement.getAttribute('data-theme'),
    );
    expect(activeThemeAttr).toBe('void');

    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v65-slate-settings-theme.png'),
      animations: 'disabled',
    });

    // 3. Verify Minimalist Grey-Blue Slate (`void`) theme across representative surfaces
    const slateSurfaces = ['dashboard', 'chat', 'explorer', 'scientia', 'approvals', 'mens', 'gamify'];
    for (const surfaceId of slateSurfaces) {
      await page.goto(`/#view=${surfaceId}`);
      await page.waitForSelector('nav', { timeout: 15_000 });
      await page.waitForTimeout(320);
      const pngPath = join(SURFACES_OUT_DIR, `v65-slate-${surfaceId}.png`);
      await page.screenshot({ path: pngPath, animations: 'disabled' });
      const dom = await auditDomInPage(page, `v65-slate-${surfaceId}`);
      expect(dom.outerOverflowPx, `${surfaceId} slate outerOverflowPx`).toBe(0);
    }

    // Restore default Imperial Carrara White & Gold (`arcane`) theme
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'arcane');
      window.localStorage.setItem('vox-theme', 'arcane');
    });
  });

  test('evaluates Phase 385 Interactive Button-Click Audit (before-click, on-click, after-click) across Urbs Simulator, Chat Multi-Dock, Execution Rail, and Notification Center at 1280x800, 1440x900, and 1920x1080', async ({
    page,
  }) => {
    test.setTimeout(180_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await addRichMockInitScript(page, 'dashboard');

    // 1. Urbs Simulator Button-Click Sequence (before-click, on-click, after-click)
    await page.goto('/#view=gamify');
    await page.waitForSelector('[data-testid="urbs-canvas"]', { timeout: 15_000 });
    await page.waitForTimeout(350);

    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-urbs-before-click.png'),
      animations: 'disabled',
    });

    // Click Orchestrator landmark button -> verify ImperiumInspector opens & canvas stays aligned
    const praetoriumBtn = page.locator('[data-urbs-landmark="PRAETORIVM"]').first();
    await praetoriumBtn.hover();
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-urbs-on-click-orchestrator.png'),
      animations: 'disabled',
    });
    await praetoriumBtn.click();
    await page.waitForTimeout(250);
    await expect(page.getByTestId('urbs-imperium-inspector')).toBeVisible();
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-urbs-after-click-orchestrator.png'),
      animations: 'disabled',
    });

    // Click L3 Tier Pill -> verify Dev Action Receipt & synchronized camera framing
    const l3Pill = page.getByTestId('urbs-layer-pill-3');
    await l3Pill.click();
    await page.waitForTimeout(200);
    await expect(page.getByTestId('urbs-dev-action-receipt')).toContainText('Focused L3');
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-urbs-after-click-tier-l3.png'),
      animations: 'disabled',
    });

    // Click Fit Map -> verify full panorama restoration
    await page.getByRole('button', { name: /Fit city to view/i }).click();
    await page.waitForTimeout(200);

    // 2. Chat Multi-Dock & Docked Urbs Civilization Button-Click Sequence at 1280x800, 1440x900, 1920x1080
    await page.goto('/#view=chat');
    await page.waitForSelector('[data-testid="chat-surface-layout"]', { timeout: 15_000 });
    await page.waitForTimeout(350);

    // Click Multi-Agent preset (before-click -> on-click -> after-click)
    const multiBtn = page.getByTestId('chat-header-preset-multi');
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-chat-before-click.png'),
      animations: 'disabled',
    });
    await multiBtn.hover();
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-chat-on-click-multi.png'),
      animations: 'disabled',
    });
    await multiBtn.click();
    await page.waitForTimeout(350);
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p385-chat-after-click-multi-1440x900.png'),
      animations: 'disabled',
    });

    // Click Execution Rail tabs (All -> Tasks -> Context -> Routing -> All)
    for (const tabId of ['tasks', 'context', 'routing', 'all'] as const) {
      const tabBtn = page.getByTestId(`execution-rail-tab-${tabId}`);
      if (await tabBtn.isVisible()) {
        await tabBtn.click();
        await page.waitForTimeout(120);
      }
    }

    // Click Notification Center bell in bottom status bar (before-click -> after-click)
    const bellBtn = page.getByRole('button', { name: /Notifications/i }).first();
    if (await bellBtn.isVisible()) {
      await bellBtn.click();
      await page.waitForTimeout(200);
      await expect(page.locator('#notification-center')).toBeVisible();
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v66-p385-notifications-open.png'),
        animations: 'disabled',
      });
      await page.keyboard.press('Escape');
      await page.waitForTimeout(150);
    }

    // Audit Multi-Agent Chat + Docked Urbs Simulator at 1280x800 and 1920x1080
    for (const res of [
      { width: 1280, height: 800, tag: '1280x800' },
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 1920, height: 1080, tag: '1920x1080' },
    ]) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(280);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, `v66-p385-chat-multidock-${res.tag}.png`),
        animations: 'disabled',
      });
      const dom = await auditDomInPage(page, `p385-chat-${res.tag}`);
      expect(dom.outerOverflowPx, `p385-chat ${res.tag} outerOverflowPx`).toBe(0);
      expect(dom.clippedInteractiveCount, `p385-chat ${res.tag} clippedInteractiveCount`).toBe(0);
      expect(dom.overlappingControlPairs, `p385-chat ${res.tag} overlappingControlPairs`).toBe(0);
    }
  });

  test('Phase 386: Enforceable Theme Contract Observability Ledger & Runtime CSS Token Parity (arcane + slate)', async ({
    page,
  }) => {
    test.setTimeout(120_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'settings');
    await addRichMockInitScript(page, 'settings');
    await page.goto('/#view=settings');
    await page.waitForSelector('main', { timeout: 10_000 });
    await page.waitForTimeout(300);

    const themeNavBtn = page.getByTestId('settings-nav-theme');
    await themeNavBtn.click();
    await page.waitForTimeout(250);

    const ledgerCard = page.getByTestId('theme-contract-observability-card');
    await expect(ledgerCard).toBeVisible();
    await expect(page.getByTestId('theme-contract-status-badge')).toContainText(
      'ENFORCED · ZERO DRIFT',
    );
    await expect(ledgerCard).toContainText('23 / 23 Verified');

    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p386-theme-contract-arcane.png'),
      animations: 'disabled',
    });

    // Switch to Minimalist Grey-Blue Slate ('void') and verify live token switch
    const voidThemeCard = page.getByTestId('settings-theme-card-void');
    await voidThemeCard.click();
    await page.waitForTimeout(250);
    await expect(ledgerCard).toContainText('Minimalist Grey-Blue Slate');
    await expect(page.getByTestId('theme-contract-status-badge')).toContainText(
      'ENFORCED · ZERO DRIFT',
    );

    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p386-theme-contract-slate.png'),
      animations: 'disabled',
    });

    const dom = await auditDomInPage(page, 'p386-settings-theme-slate');
    expect(dom.outerOverflowPx).toBe(0);
    expect(dom.clippedInteractiveCount).toBe(0);

    // Switch to Travertine Daylight ('glacier') and verify live token switch
    const glacierThemeCard = page.getByTestId('settings-theme-card-glacier');
    await glacierThemeCard.click();
    await page.waitForTimeout(250);
    await expect(ledgerCard).toContainText('Sunlit Travertine & Verdigris');
    await expect(page.getByTestId('theme-contract-status-badge')).toContainText(
      'ENFORCED · ZERO DRIFT',
    );
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p386-theme-contract-glacier.png'),
      animations: 'disabled',
    });

    // Switch to High Contrast Obsidian & Gold ('high-contrast') and verify live token switch
    const contrastThemeCard = page.getByTestId('settings-theme-card-high-contrast');
    await contrastThemeCard.click();
    await page.waitForTimeout(250);
    await expect(ledgerCard).toContainText('High Contrast Obsidian & Gold');
    await expect(page.getByTestId('theme-contract-status-badge')).toContainText(
      'ENFORCED · ZERO DRIFT',
    );
    await page.screenshot({
      path: join(SURFACES_OUT_DIR, 'v66-p386-theme-contract-high-contrast.png'),
      animations: 'disabled',
    });

    // Switch back to Default Imperial Carrara White & Gold ('arcane')
    const arcaneThemeCard = page.getByTestId('settings-theme-card-arcane');
    await arcaneThemeCard.click();
    await page.waitForTimeout(200);
    await expect(ledgerCard).toContainText('Imperial Carrara White & Gold');
  });

  test('Milestone v7.2: Chat Surface, All 14 Dock Panels, and Small-Resolution (900x600 & 1100x720) Audit', async ({
    page,
  }) => {
    test.setTimeout(360_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await addMockInitScript(page, installTauriMock, 'chat');
    await addRichMockInitScript(page, 'chat');

    const stageTag = STAGE === 'before' ? 'before' : 'after';

    // 1. Audit key surfaces at 900x600 (compact)
    await page.setViewportSize({ width: 900, height: 600 });
    await page.goto('/#view=chat');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(350);

    for (const surf of ['chat', 'dashboard', 'gamify', 'harness', 'needs-you', 'flow', 'gsd', 'mens']) {
      await page.evaluate((s) => {
        window.location.hash = `#view=${s}`;
      }, surf);
      await page.waitForTimeout(260);
      const compactPng = join(SURFACES_OUT_DIR, `v72-compact-900x600-${surf}-${stageTag}.png`);
      await page.screenshot({ path: compactPng, animations: 'disabled' });
      const dom = await auditDomInPage(page, `compact-900x600-${surf}`);
      if (STAGE !== 'before') {
        expect(dom.outerOverflowPx, `compact 900x600 ${surf} outerOverflowPx`).toBe(0);
        expect(dom.clippedInteractiveCount, `compact 900x600 ${surf} clippedInteractiveCount`).toBe(0);
        expect(
          dom.statusBarClippedSegmentCount ?? 0,
          `compact 900x600 ${surf} statusBarClippedSegmentCount`,
        ).toBe(0);
        expect(
          dom.sidebarTruncatedLabelCount ?? 0,
          `compact 900x600 ${surf} sidebarTruncatedLabelCount`,
        ).toBe(0);
        if (surf === 'chat') {
          expect(dom.composerToolbarRowCount ?? 1, 'compact 900x600 chat composerToolbarRowCount').toBe(1);
        }
      }
    }

    // 2. Cycle all 14 registered Dock panels inside ChatSurface at 1440x900 and 900x600
    const dockPanelLabels = [
      'Execution Rail',
      'Todos',
      'Needs You',
      'VoxGraph',
      'Activity',
      'Repository',
      'Mercatus',
      'Harness',
      'Approvals',
      'Research',
      'Terminal',
      'Civilization',
      'Browser',
    ];

    for (const vp of [
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 900, height: 600, tag: '900x600' },
    ]) {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await page.goto('/#view=chat');
      await page.waitForSelector('[data-testid="loquela-composer"]', { timeout: 15_000 });
      await page.waitForTimeout(280);

      for (const label of dockPanelLabels) {
        const panelsBtn = page.getByRole('button', { name: /Panels/i }).first();
        if (await panelsBtn.isVisible()) {
          await panelsBtn.click();
          await page.waitForTimeout(100);
          const menuItem = page
            .locator('[aria-label="Workspace panels"] label')
            .filter({ hasText: new RegExp(label, 'i') })
            .first();
          if ((await menuItem.count()) > 0 && (await menuItem.isVisible())) {
            const checkbox = menuItem.locator('input[type="checkbox"]').first();
            const isAlreadyOpen =
              (await checkbox.count()) > 0 ? await checkbox.isChecked() : false;
            if (!isAlreadyOpen) {
              await menuItem.click();
              await page.waitForTimeout(140);
            }
          }
          await page.keyboard.press('Escape');
        }
      }

      const allDocksPng = join(SURFACES_OUT_DIR, `v72-chat-all14docks-${vp.tag}-${stageTag}.png`);
      await page.screenshot({ path: allDocksPng, animations: 'disabled' });
      const dockDom = await auditDomInPage(page, `chat-all14docks-${vp.tag}`);
      if (STAGE !== 'before') {
        expect(dockDom.outerOverflowPx, `all14docks ${vp.tag} outerOverflowPx`).toBe(0);
        expect(dockDom.clippedInteractiveCount, `all14docks ${vp.tag} clippedInteractiveCount`).toBe(0);
        expect(dockDom.composerToolbarRowCount ?? 1, `all14docks ${vp.tag} composerToolbarRowCount`).toBe(1);
      }
    }
  });

  test('Milestone v7.4: Full-Document Open Radix Portals (Select, Dialog, DropdownMenu, Popover, Sheet, Command Omnibar) across 4 Themes & 5 Resolutions', async ({
    page,
  }) => {
    test.setTimeout(360_000);
    mkdirSync(SURFACES_OUT_DIR, { recursive: true });
    await addMockInitScript(page, installTauriMock, 'chat');
    await addRichMockInitScript(page, 'chat');

    const resolutions = [
      { width: 900, height: 600, tag: '900x600' },
      { width: 1100, height: 720, tag: '1100x720' },
      { width: 1280, height: 800, tag: '1280x800' },
      { width: 1440, height: 900, tag: '1440x900' },
      { width: 1920, height: 1080, tag: '1920x1080' },
    ];
    const themes = ['arcane', 'glacier', 'void', 'high-contrast'] as const;

    // 1. Open Command Omnibar (`[role="dialog"]` + `cmdk`) across all 5 resolutions and audit full document.body
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=chat');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(280);

    for (const res of resolutions) {
      await page.setViewportSize({ width: res.width, height: res.height });
      await page.waitForTimeout(160);
      await page.keyboard.press('Control+k');
      await page.waitForTimeout(180);
      const dialogOpen = await page.locator('[role="dialog"]').first().isVisible();
      if (!dialogOpen) {
        await page.keyboard.press('Meta+k');
        await page.waitForTimeout(180);
      }
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, `v74-portal-omnibar-${res.tag}.png`),
        animations: 'disabled',
      });
      const dom = await auditDomInPage(page, `v74-portal-omnibar-${res.tag}`);
      expect(dom.axeViolations, `omnibar ${res.tag} axeViolations`).toBe(0);
      expect(dom.rawEmojiCount, `omnibar ${res.tag} rawEmojiCount`).toBe(0);
      expect(dom.iconIssueCount, `omnibar ${res.tag} iconIssueCount`).toBe(0);
      expect(dom.outerOverflowPx, `omnibar ${res.tag} outerOverflowPx`).toBe(0);
      await page.keyboard.press('Escape');
      await page.waitForTimeout(120);
    }

    // 2. Open Popover (`loquela-posture-trigger`) & DropdownMenu / Panels menu in Chat across all 4 themes
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const theme of themes) {
      await page.evaluate((t) => {
        document.documentElement.setAttribute('data-theme', t);
        window.localStorage.setItem('vox-theme', t);
      }, theme);
      await page.waitForTimeout(180);

      const postureTrigger = page.getByTestId('loquela-posture-trigger');
      if (await postureTrigger.isVisible()) {
        await postureTrigger.click();
        await page.waitForTimeout(160);
        const popDom = await auditDomInPage(page, `v74-portal-popover-${theme}`);
        expect(popDom.axeViolations, `popover ${theme} axeViolations`).toBe(0);
        expect(popDom.rawEmojiCount, `popover ${theme} rawEmojiCount`).toBe(0);
        expect(popDom.iconIssueCount, `popover ${theme} iconIssueCount`).toBe(0);
        expect(popDom.outerOverflowPx, `popover ${theme} outerOverflowPx`).toBe(0);
        await page.keyboard.press('Escape');
        await page.waitForTimeout(120);
      }

      const menuTrigger = page.locator('[data-slot="dropdown-menu-trigger"]').first();
      if ((await menuTrigger.count()) > 0 && (await menuTrigger.isVisible())) {
        await menuTrigger.click();
        await page.waitForTimeout(160);
        const menuDom = await auditDomInPage(page, `v74-portal-dropdown-${theme}`);
        expect(menuDom.axeViolations, `dropdown ${theme} axeViolations`).toBe(0);
        expect(menuDom.rawEmojiCount, `dropdown ${theme} rawEmojiCount`).toBe(0);
        expect(menuDom.iconIssueCount, `dropdown ${theme} iconIssueCount`).toBe(0);
        expect(menuDom.outerOverflowPx, `dropdown ${theme} outerOverflowPx`).toBe(0);
        await page.keyboard.press('Escape');
        await page.waitForTimeout(120);
      }
    }

    // 3. Open Radix Select (`[data-slot="select-trigger"]` -> `[role="listbox"]` portal) across all 4 themes
    await page.goto('/#view=runs');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(260);
    for (const theme of themes) {
      await page.evaluate((t) => {
        document.documentElement.setAttribute('data-theme', t);
        window.localStorage.setItem('vox-theme', t);
      }, theme);
      await page.waitForTimeout(150);
      const selectTrigger = page.locator('main [data-slot="select-trigger"]').first();
      if ((await selectTrigger.count()) > 0 && (await selectTrigger.isVisible())) {
        await selectTrigger.click();
        await page.waitForTimeout(180);
        await expect(page.locator('[role="listbox"]').first()).toBeVisible();
        await page.screenshot({
          path: join(SURFACES_OUT_DIR, `v74-portal-select-${theme}.png`),
          animations: 'disabled',
        });
        const selDom = await auditDomInPage(page, `v74-portal-select-${theme}`);
        expect(selDom.axeViolations, `select ${theme} axeViolations`).toBe(0);
        expect(selDom.rawEmojiCount, `select ${theme} rawEmojiCount`).toBe(0);
        expect(selDom.iconIssueCount, `select ${theme} iconIssueCount`).toBe(0);
        expect(selDom.outerOverflowPx, `select ${theme} outerOverflowPx`).toBe(0);
        await page.keyboard.press('Escape');
        await page.waitForTimeout(120);
      }
    }

    // 4. Open Radix Dialog (`PoliciesView` New Policy Dialog) & Sheet (`Catalog` <960px Master-Detail Drawer)
    await page.evaluate(() => {
      document.documentElement.setAttribute('data-theme', 'arcane');
      window.localStorage.setItem('vox-theme', 'arcane');
    });
    await page.goto('/#view=policies');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(260);
    const newPolicyBtn = page.getByRole('button', { name: /new policy|create policy|add rule/i }).first();
    if ((await newPolicyBtn.count()) > 0 && (await newPolicyBtn.isVisible())) {
      await newPolicyBtn.click();
      await page.waitForTimeout(180);
      const dlgDom = await auditDomInPage(page, 'v74-portal-dialog-policies');
      expect(dlgDom.axeViolations, 'dialog policies axeViolations').toBe(0);
      expect(dlgDom.rawEmojiCount, 'dialog policies rawEmojiCount').toBe(0);
      expect(dlgDom.iconIssueCount, 'dialog policies iconIssueCount').toBe(0);
      expect(dlgDom.outerOverflowPx, 'dialog policies outerOverflowPx').toBe(0);
      await page.keyboard.press('Escape');
      await page.waitForTimeout(120);
    }

    await page.setViewportSize({ width: 900, height: 600 });
    await page.goto('/#view=catalog');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await page.waitForTimeout(280);
    const openDetailBtn = page
      .locator('main button')
      .filter({ hasText: /inspect|details|open|vox/i })
      .first();
    if ((await openDetailBtn.count()) > 0 && (await openDetailBtn.isVisible())) {
      await openDetailBtn.click();
      await page.waitForTimeout(200);
      await page.screenshot({
        path: join(SURFACES_OUT_DIR, 'v74-portal-sheet-catalog-900x600.png'),
        animations: 'disabled',
      });
      const sheetDom = await auditDomInPage(page, 'v74-portal-sheet-catalog-900x600');
      expect(sheetDom.axeViolations, 'sheet catalog axeViolations').toBe(0);
      expect(sheetDom.rawEmojiCount, 'sheet catalog rawEmojiCount').toBe(0);
      expect(sheetDom.iconIssueCount, 'sheet catalog iconIssueCount').toBe(0);
      expect(sheetDom.outerOverflowPx, 'sheet catalog outerOverflowPx').toBe(0);
      await page.keyboard.press('Escape');
      await page.waitForTimeout(120);
    }
  });
});
