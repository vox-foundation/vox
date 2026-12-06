/**
 * Milestone v10.0 (`axis-cli-ergonomics-v100`) — Dual-Theme (`arcane` + `void`)
 * Playwright + `@ngi/platform-ssot` CV Flywheel Suite for CLI Ergonomics & Surface Consolidation.
 *
 * Run BEFORE baseline:
 *   VOX_CV_FLYWHEEL=1 CV_STAGE=before /opt/homebrew/bin/timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v100-axis-cli-ergonomics-flywheel.spec.ts --project=chromium
 * Run AFTER verification:
 *   VOX_CV_FLYWHEEL=1 CV_STAGE=after /opt/homebrew/bin/timeout 300s pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v100-axis-cli-ergonomics-flywheel.spec.ts --project=chromium
 */

import { test, expect, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import {
  auditDomQualityInPage,
  auditIconsInPage,
  auditOverflowInPage,
} from './audits';
import {
  conceptArtPlateForSurface,
  evaluateVlmSurfaceCritique,
  type VlmSurfaceCritique,
} from './vlmVisionFlywheel';
import {
  PLATFORM_SSOT_SHA256,
  PLATFORM_SSOT_VERSION,
  computeRgbaFrameCvMetrics,
  evaluateGuiSurfaceRubric,
  runUniversalCvFlywheelPass,
  type GuiDomAuditMetrics,
  type UniversalCvFlywheelVerdict,
  type VisionRubricScores,
} from '../../src/lib/cvFlywheel';

const __dirname = dirname(fileURLToPath(import.meta.url));
const UI_ROOT = join(__dirname, '..', '..');
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-flywheel', 'v102-all-domain-ui-review');
const STAGE: 'before' | 'after' =
  (process.env.CV_STAGE ?? 'after').toLowerCase() === 'before' ? 'before' : 'after';
const RUN_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';

const TARGET_SURFACES = [
  { id: 'catalog', viewKey: 'catalog', selectFirstCatalogCmd: true },
  { id: 'explorer', viewKey: 'explorer' },
  { id: 'repository', viewKey: 'repository' },
  { id: 'harness-health', viewKey: 'harness-health' },
  { id: 'memory', viewKey: 'memory' },
  { id: 'models', viewKey: 'models' },
  { id: 'settings', viewKey: 'settings' },
  { id: 'dashboard', viewKey: 'dashboard', wideSidebar: true },
] as const;

const THEMES = ['arcane', 'void'] as const;

interface V100SurfaceRecord {
  key: string;
  surfaceId: string;
  theme: 'arcane' | 'void';
  stage: 'before' | 'after';
  screenshotPath: string;
  pixelSignals: {
    edgeSharpness: number;
    luminanceContrast: number;
    noiseFloor: number;
    meanLuminance: number;
  };
  domAudit: GuiDomAuditMetrics & {
    surfaceToolbarHeightSpreadPx?: number;
    unreadableSmallFontCount?: number;
    distinctFontFamilyCount?: number;
    distinctFontSizeCount?: number;
    hardUnbeveledEdgeCount?: number;
    skyBlueBrassClashCount?: number;
    missingSurfaceBackdrop?: number;
    friezeBannerAsset?: string;
    hasRecessedTerminalWell?: boolean;
    jargonLeakCount?: number;
    surfaceBackdropAsset?: string;
    surfaceDomain?: string;
  };
  vlmRubric: VisionRubricScores;
  weightedRubricScore: number;
  vlmCritique: VlmSurfaceCritique;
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

async function capturePngFast(page: Page, pngPath: string): Promise<Buffer> {
  try {
    return await page.screenshot({ path: pngPath, animations: 'disabled', timeout: 8_000 });
  } catch {
    const cdp = await page.context().newCDPSession(page);
    try {
      const { data } = await cdp.send('Page.captureScreenshot', { format: 'png' });
      const buf = Buffer.from(data, 'base64');
      writeFileSync(pngPath, buf);
      return buf;
    } finally {
      await cdp.detach().catch(() => {});
    }
  }
}

async function decodePngRgbaInPage(page: Page, pngBuffer: Buffer) {
  const b64 = pngBuffer.toString('base64');
  const raw = await page.evaluate(async (enc) => {
    const res = await fetch(`data:image/png;base64,${enc}`);
    const bmp = await createImageBitmap(await res.blob());
    try {
      const w = Math.max(8, Math.floor(bmp.width * 0.25));
      const h = Math.max(8, Math.floor(bmp.height * 0.25));
      const canvas = document.createElement('canvas');
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext('2d');
      if (!ctx) return { w: 0, h: 0, bytes: [] as number[] };
      ctx.drawImage(bmp, 0, 0, w, h);
      return { w, h, bytes: Array.from(ctx.getImageData(0, 0, w, h).data) };
    } finally {
      bmp.close();
    }
  }, b64);
  return computeRgbaFrameCvMetrics(new Uint8Array(raw.bytes), raw.w, raw.h);
}

async function auditExtendedDom(
  page: Page,
  surfaceId: string,
): Promise<V100SurfaceRecord['domAudit']> {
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
        `[V100-AXE:${surfaceId}]`,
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
  } catch (err) {
    console.error(`[V100-AXE:${surfaceId}] failed`, err);
    axeViolations = 999;
  }

  const domQuality = (await page.evaluate(auditDomQualityInPage, surfaceId)) as ReturnType<
    typeof auditDomQualityInPage
  >;
  const iconIssues = await page.evaluate(auditIconsInPage);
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
    surfaceToolbarHeightSpreadPx: domQuality.surfaceToolbarHeightSpreadPx ?? 0,
    unreadableSmallFontCount: domQuality.unreadableSmallFontCount ?? 0,
    distinctFontFamilyCount: domQuality.distinctFontFamilyCount,
    distinctFontSizeCount: domQuality.distinctFontSizeCount,
    hardUnbeveledEdgeCount: domQuality.hardUnbeveledEdgeCount,
    skyBlueBrassClashCount: domQuality.skyBlueBrassClashCount,
    missingSurfaceBackdrop: domQuality.missingSurfaceBackdrop,
    friezeBannerAsset: domQuality.friezeBannerAsset,
    hasRecessedTerminalWell: domQuality.hasRecessedTerminalWell,
    jargonLeakCount: domQuality.jargonLeakCount,
    surfaceBackdropAsset: domQuality.surfaceBackdropAsset,
    surfaceDomain: domQuality.surfaceDomain,
    axeViolations,
  };
}

async function settlePaint(page: import('@playwright/test').Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      }),
  );
}

test.describe('Milestone v10.0 Axis CLI Ergonomics Dual-Theme CV Flywheel', () => {
  test.skip(!RUN_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 in CI to run v10.0 CV flywheel audit');

  test('captures and audits Catalog, Explorer, Harness Health, Repository, Skills & Dashboard in arcane & void themes', async ({
    page,
  }) => {
    test.setTimeout(360_000);
    const stageDir = join(OUT_DIR, STAGE);
    mkdirSync(stageDir, { recursive: true });
    await page.setViewportSize({ width: 1440, height: 900 });
    await addMockInitScript(page, installTauriMock, 'catalog');
    await addRichMockInitScript(page, 'catalog');

    await page.goto('/#view=catalog');
    await page.waitForSelector('nav', { timeout: 15_000 });
    await settlePaint(page);

    const records: Record<string, V100SurfaceRecord> = {};

    for (const theme of THEMES) {
      await page.evaluate((t) => {
        document.documentElement.setAttribute('data-theme', t);
        window.localStorage.setItem('vox-theme', t);
        window.localStorage.setItem('vox-sidebar-mode', 'default');
      }, theme);
      const collapseBtn = page.getByRole('button', { name: /^Collapse (navigation )?sidebar$/ });
      if (await collapseBtn.isVisible().catch(() => false)) {
        await collapseBtn.click().catch(() => {});
      }
      await settlePaint(page);

      for (const spec of TARGET_SURFACES) {
        await page.evaluate((s) => {
          window.location.hash = `#view=${s}`;
        }, spec.viewKey);
        await page
          .locator(`main[data-view="${spec.viewKey}"]`)
          .waitFor({ state: 'visible', timeout: 10_000 });
        await settlePaint(page);

        if ('wideSidebar' in spec && spec.wideSidebar) {
          const expandBtn = page.getByRole('button', { name: /^Expand (navigation )?sidebar$/ });
          if (await expandBtn.isVisible().catch(() => false)) {
            await expandBtn.click().catch(() => {});
            await settlePaint(page);
          }
        }

        if ('selectFirstCatalogCmd' in spec && spec.selectFirstCatalogCmd) {
          const firstItem = page.locator('[data-catalog-path]').first();
          await firstItem.waitFor({ state: 'visible', timeout: 10_000 });
          await firstItem.click();
          await settlePaint(page);
        }

        await page.mouse.move(0, 0);
        await settlePaint(page);

        const key = `${spec.id}-${theme}`;
        const pngPath = join(stageDir, `${key}-${STAGE}.png`);
        const buf = await capturePngFast(page, pngPath);
        const pixelSignals = await decodePngRgbaInPage(page, buf);
        const domAudit = await auditExtendedDom(page, spec.id);
        console.log(
          `[V102-SURFACE] ${STAGE} ${key} domain=${domAudit.surfaceDomain} jargon=${domAudit.jargonLeakCount} ff=${domAudit.distinctFontFamilyCount} fs=${domAudit.distinctFontSizeCount} hard=${domAudit.hardUnbeveledEdgeCount} clash=${domAudit.skyBlueBrassClashCount} noBg=${domAudit.missingSurfaceBackdrop} bg=${domAudit.surfaceBackdropAsset} frieze=${domAudit.friezeBannerAsset}`,
        );
        const vlmCritique = await evaluateVlmSurfaceCritique(
          page,
          spec.id,
          STAGE,
          buf,
          domAudit,
          OUT_DIR,
          conceptArtPlateForSurface(spec.id, theme),
        );
        const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
        records[key] = {
          key,
          surfaceId: spec.id,
          theme,
          stage: STAGE,
          screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
          pixelSignals,
          domAudit,
          vlmRubric,
          weightedRubricScore: computeWeightedScore(vlmRubric),
          vlmCritique,
        };
      }
    }

    const beforeFile = join(OUT_DIR, 'before-metrics.json');
    if (STAGE === 'before') {
      writeFileSync(
        beforeFile,
        JSON.stringify(
          {
            ssotVersion: PLATFORM_SSOT_VERSION,
            ssotSha256: PLATFORM_SSOT_SHA256,
            stage: 'before',
            capturedAt: new Date().toISOString(),
            records,
          },
          null,
          2,
        ),
      );
    } else if (!existsSync(beforeFile)) {
      throw new Error(`Missing baseline metrics at ${beforeFile}; run with CV_STAGE=before first.`);
    }

    const beforeParsed = JSON.parse(readFileSync(beforeFile, 'utf8')) as {
      records: Record<string, V100SurfaceRecord>;
    };

    const verdicts: Record<string, UniversalCvFlywheelVerdict> = {};
    for (const [key, afterRec] of Object.entries(records)) {
      const beforeRec = beforeParsed.records[key] ?? afterRec;
      verdicts[key] = runUniversalCvFlywheelPass({
        surfaceId: key,
        passNumber: STAGE === 'before' ? 0 : 1,
        rawPrompt: `v10.0 Axis CLI Ergonomics & Surface Consolidation audit for ${key}`,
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
        afterDom: afterRec.domAudit,
        afterGrounded: true,
      });
    }

    const reportPath = join(OUT_DIR, `${STAGE}-report.json`);
    writeFileSync(
      reportPath,
      JSON.stringify(
        {
          ssotVersion: PLATFORM_SSOT_VERSION,
          ssotSha256: PLATFORM_SSOT_SHA256,
          stage: STAGE,
          evaluatedAt: new Date().toISOString(),
          records,
          verdicts,
        },
        null,
        2,
      ),
    );
    console.log(`[V100-CV-${STAGE.toUpperCase()}] Wrote ${Object.keys(records).length} records to ${reportPath}`);

    if (STAGE === 'after') {
      for (const theme of THEMES) {
        const bgCatalog = records[`catalog-${theme}`]?.domAudit.surfaceBackdropAsset;
        const bgRepo = records[`repository-${theme}`]?.domAudit.surfaceBackdropAsset;
        const bgMemory = records[`memory-${theme}`]?.domAudit.surfaceBackdropAsset;
        const bgModels = records[`models-${theme}`]?.domAudit.surfaceBackdropAsset;
        expect(bgRepo, `${theme} foundry backdrop differs from scriptorium`).not.toBe(bgCatalog);
        expect(bgMemory, `${theme} library backdrop differs from scriptorium`).not.toBe(bgCatalog);
        expect(bgModels, `${theme} observatory backdrop differs from scriptorium`).not.toBe(bgCatalog);
        expect(bgMemory, `${theme} library backdrop differs from foundry`).not.toBe(bgRepo);
        expect(bgModels, `${theme} observatory backdrop differs from library`).not.toBe(bgMemory);

        const friezes = [
          records[`catalog-${theme}`]?.domAudit.friezeBannerAsset,
          records[`repository-${theme}`]?.domAudit.friezeBannerAsset,
          records[`memory-${theme}`]?.domAudit.friezeBannerAsset,
          records[`models-${theme}`]?.domAudit.friezeBannerAsset,
          records[`dashboard-${theme}`]?.domAudit.friezeBannerAsset,
        ];
        expect(new Set(friezes.filter(Boolean)).size, `${theme} 5 distinct domain friezes`).toBe(5);
      }

      for (const [key, rec] of Object.entries(records)) {
        const dom = rec.domAudit;
        const verdict = verdicts[key]!;
        const beforeRec = beforeParsed.records[key];
        const isStrictV101Core = ['catalog', 'explorer', 'repository', 'harness-health'].includes(rec.surfaceId);
        expect(dom.outerOverflowPx, `${key} outerOverflowPx`).toBe(0);
        expect(dom.scrollHostOverflowPx, `${key} scrollHostOverflowPx`).toBe(0);
        expect(dom.overlappingControlPairs, `${key} overlappingControlPairs`).toBe(0);
        expect(dom.unstyledNativeSelectCount, `${key} unstyledNativeSelectCount`).toBe(0);
        expect(dom.lightThemeContrastLeakCount, `${key} lightThemeContrastLeakCount`).toBe(0);
        expect(dom.rawEmojiCount, `${key} rawEmojiCount`).toBe(0);
        expect(dom.rawBacktickCount ?? 0, `${key} rawBacktickCount`).toBe(0);
        expect(dom.duplicateControlGroupCount ?? 0, `${key} duplicateControlGroupCount`).toBe(0);
        expect(dom.sidebarTruncatedLabelCount ?? 0, `${key} sidebarTruncatedLabelCount`).toBe(0);
        expect(dom.missingSurfaceBackdrop ?? 0, `${key} missingSurfaceBackdrop`).toBe(0);
        expect(dom.skyBlueBrassClashCount ?? 0, `${key} skyBlueBrassClashCount`).toBe(0);
        expect(dom.jargonLeakCount ?? 0, `${key} jargonLeakCount`).toBe(0);
        expect(dom.axeViolations, `${key} axeViolations`).toBe(0);
        if (isStrictV101Core) {
          expect(dom.clippedInteractiveCount, `${key} clippedInteractiveCount`).toBe(0);
          expect(dom.digitalColorLeakCount, `${key} digitalColorLeakCount`).toBe(0);
          expect(dom.unreadableSmallFontCount ?? 0, `${key} unreadableSmallFontCount`).toBe(0);
          expect(dom.distinctFontFamilyCount ?? 0, `${key} distinctFontFamilyCount`).toBeLessThanOrEqual(2);
          expect(dom.distinctFontSizeCount ?? 0, `${key} distinctFontSizeCount`).toBeLessThanOrEqual(5);
          expect(dom.hardUnbeveledEdgeCount ?? 0, `${key} hardUnbeveledEdgeCount`).toBe(0);
          if (['catalog', 'repository', 'harness-health'].includes(rec.surfaceId)) {
            expect(dom.hasRecessedTerminalWell, `${key} hasRecessedTerminalWell`).toBe(true);
          }
        }
        if (rec.surfaceId === 'dashboard') {
          expect(dom.hardUnbeveledEdgeCount ?? 0, `${key} dashboard hardUnbeveledEdgeCount`).toBe(0);
        }
        if (beforeRec && beforeRec.vlmCritique.vlmOverallScore < 0.88) {
          expect(rec.vlmCritique.vlmOverallScore, `${key} VLM improvement over before`).toBeGreaterThan(
            beforeRec.vlmCritique.vlmOverallScore,
          );
        }
        expect(rec.vlmCritique.vlmOverallScore, `${key} vlmOverallScore`).toBeGreaterThanOrEqual(0.9);
        expect(verdict.visualAfterScore, `${key} visualAfterScore`).toBeGreaterThanOrEqual(0.9);
      }
    }
  });
});
