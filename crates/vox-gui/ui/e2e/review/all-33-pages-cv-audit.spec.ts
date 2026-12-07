/**
 * Exhaustive All-33-Surface (`SURFACE_REGISTRY`) Dual-Theme (`arcane` + `void`) CV Flywheel Audit.
 * Sharded via `CV_SHARD=forum|foundry-scriptorium|library-observatory` for parallel subagent execution.
 */

import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from '../lib/tauriMock';
import { addMockInitScript } from '../lib/tauriMockShared';
import { addRichMockInitScript } from '../lib/tauriMockRich';
import {
  auditDomQualityInPage,
  auditIconsInPage,
  auditOverflowInPage,
  type DomQualityReport,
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
  type UniversalCvFlywheelVerdict,
  type VisionRubricScores,
} from '../../src/lib/cvFlywheel';

const __dirname = dirname(fileURLToPath(import.meta.url));
const UI_ROOT = join(__dirname, '..', '..');
const RUN_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';

const SHARDS: Record<string, readonly string[]> = {
  forum: [
    'approvals',
    'chat',
    'dashboard',
    'flow',
    'gsd',
    'mesh',
    'needs-you',
    'policies',
    'runs',
    'sub-agents',
    'tasks',
  ],
  'foundry-scriptorium': [
    'browser',
    'catalog',
    'coderabbit',
    'console',
    'explorer',
    'harness',
    'harness-health',
    'repository',
    'skills',
  ],
  'library-observatory': [
    'activity',
    'gamify',
    'memory',
    'mens',
    'mercatus',
    'models',
    'oratio',
    'populi',
    'publications',
    'research',
    'scientia',
    'settings',
    'vox-search',
  ],
};

const SHARD = process.env.CV_SHARD ?? 'forum';
const SURFACES = SHARDS[SHARD];
if (!SURFACES) {
  throw new Error(`Unknown CV_SHARD=${SHARD}. Expected one of: ${Object.keys(SHARDS).join(', ')}`);
}
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-all-pages', SHARD);
const THEMES = ['arcane', 'void'] as const;

interface AuditRecord {
  key: string;
  viewKey: string;
  theme: 'arcane' | 'void';
  mountedView: boolean;
  screenshotPath: string;
  pixelSignals: {
    edgeSharpness: number;
    luminanceContrast: number;
    noiseFloor: number;
    meanLuminance: number;
  };
  domAudit: DomQualityReport & {
    surfaceId: string;
    iconIssueCount: number;
    axeViolations: number;
    axeRuleIds: string[];
  };
  vlmRubric: VisionRubricScores;
  weightedRubricScore: number;
  vlmCritique: VlmSurfaceCritique;
  verdict: UniversalCvFlywheelVerdict;
  hardDefectReasons: string[];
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
      const result = await Promise.race([
        cdp.send('Page.captureScreenshot', { format: 'png' }),
        new Promise<never>((_, reject) =>
          setTimeout(() => reject(new Error('CDP Page.captureScreenshot timed out')), 10_000),
        ),
      ]);
      const buf = Buffer.from(result.data, 'base64');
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

async function settlePaint(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      }),
  );
}

function collectHardDefects(
  dom: AuditRecord['domAudit'],
  mounted: boolean,
  vlmOverallScore: number,
  visualAfterScore: number,
): string[] {
  const reasons: string[] = [];
  if (!mounted) reasons.push('view_not_mounted');
  if (dom.outerOverflowPx > 0) reasons.push(`outerOverflowPx=${dom.outerOverflowPx}`);
  if (dom.scrollHostOverflowPx > 0) reasons.push(`scrollHostOverflowPx=${dom.scrollHostOverflowPx}`);
  if (dom.overlappingControlPairs > 0) reasons.push(`overlappingControlPairs=${dom.overlappingControlPairs}`);
  if (dom.unstyledNativeSelectCount > 0) reasons.push(`unstyledNativeSelectCount=${dom.unstyledNativeSelectCount}`);
  if (dom.lightThemeContrastLeakCount > 0) reasons.push(`lightThemeContrastLeakCount=${dom.lightThemeContrastLeakCount}`);
  if (dom.rawEmojiCount > 0) reasons.push(`rawEmojiCount=${dom.rawEmojiCount}`);
  if (dom.rawBacktickCount > 0) reasons.push(`rawBacktickCount=${dom.rawBacktickCount}`);
  if (dom.duplicateControlGroupCount > 0) reasons.push(`duplicateControlGroupCount=${dom.duplicateControlGroupCount}`);
  if (dom.sidebarTruncatedLabelCount > 0) reasons.push(`sidebarTruncatedLabelCount=${dom.sidebarTruncatedLabelCount}`);
  if (dom.missingSurfaceBackdrop > 0) reasons.push(`missingSurfaceBackdrop=${dom.missingSurfaceBackdrop}`);
  if (dom.skyBlueBrassClashCount > 0) reasons.push(`skyBlueBrassClashCount=${dom.skyBlueBrassClashCount}`);
  if (dom.jargonLeakCount > 0) reasons.push(`jargonLeakCount=${dom.jargonLeakCount}`);
  if (dom.iconIssueCount > 0) reasons.push(`iconIssueCount=${dom.iconIssueCount}`);
  if (dom.axeViolations > 0) reasons.push(`axeViolations=${dom.axeViolations}(${dom.axeRuleIds.join(',')})`);
  if (vlmOverallScore < 0.9) reasons.push(`vlmOverallScore=${vlmOverallScore}`);
  if (visualAfterScore < 0.9) reasons.push(`visualAfterScore=${visualAfterScore}`);
  return reasons;
}

test(`audits all ${SURFACES.length} surfaces in shard "${SHARD}" across arcane and void themes`, async ({
  page,
}) => {
  test.skip(!RUN_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 in CI to run 33-surface CV flywheel audit');
  test.setTimeout(540_000);
  mkdirSync(OUT_DIR, { recursive: true });
  await page.setViewportSize({ width: 1440, height: 900 });
  await addMockInitScript(page, installTauriMock, SURFACES[0]);
  await addRichMockInitScript(page, SURFACES[0]);

  await page.goto(`/#view=${SURFACES[0]}`);
  await page.waitForSelector('nav', { timeout: 15_000 });
  await settlePaint(page);

  const records: AuditRecord[] = [];

  for (const theme of THEMES) {
    await page.evaluate((t) => {
      document.documentElement.setAttribute('data-theme', t);
      window.localStorage.setItem('vox-theme', t);
      window.localStorage.setItem('vox-sidebar-mode', 'default');
    }, theme);
    const collapseBtn = page.getByRole('button', { name: /^Collapse (navigation )?sidebar$/ });
    if (
      (await collapseBtn.isVisible().catch(() => false)) &&
      (await collapseBtn.isEnabled().catch(() => false))
    ) {
      await collapseBtn.click().catch(() => {});
    }
    await settlePaint(page);

    for (const viewKey of SURFACES) {
      await page.evaluate((s) => {
        window.location.hash = `#view=${s}`;
      }, viewKey);

      let mountedView = false;
      try {
        await page.locator(`main[data-view="${viewKey}"]`).waitFor({ state: 'visible', timeout: 8_000 });
        mountedView = true;
      } catch {
        mountedView = await page.locator('main').isVisible().catch(() => false);
      }
      await settlePaint(page);

      if (viewKey === 'catalog') {
        const firstItem = page.locator('[data-catalog-path]').first();
        if (await firstItem.isVisible().catch(() => false)) {
          await firstItem.click().catch(() => {});
          await settlePaint(page);
        }
      }

      await page.mouse.move(0, 0);
      await settlePaint(page);

      const key = `${viewKey}-${theme}`;
      const pngPath = join(OUT_DIR, `${key}.png`);
      const buf = await capturePngFast(page, pngPath);
      const pixelSignals = await decodePngRgbaInPage(page, buf);

      let axeViolations = 0;
      let axeRuleIds: string[] = [];
      try {
        const axe = await new AxeBuilder({ page }).options({ resultTypes: ['violations'] }).analyze();
        const serious = axe.violations.filter((v) => ['serious', 'critical'].includes(v.impact ?? ''));
        axeViolations = serious.length;
        axeRuleIds = serious.map((v) => v.id);
      } catch {
        axeViolations = 999;
        axeRuleIds = ['axe-eval-error'];
      }

      const domQuality = (await page.evaluate(auditDomQualityInPage, viewKey)) as DomQualityReport;
      const iconIssues = await page.evaluate(auditIconsInPage);
      const overflow = await page.evaluate(auditOverflowInPage);

      const domAudit: AuditRecord['domAudit'] = {
        ...domQuality,
        surfaceId: viewKey,
        outerOverflowPx: Math.max(domQuality.outerOverflowPx, overflow.bodyHorizontalOverflowPx),
        scrollHostOverflowPx: Math.max(domQuality.scrollHostOverflowPx, overflow.scrollHostHorizontalOverflowPx),
        iconIssueCount: iconIssues.length,
        axeViolations,
        axeRuleIds,
      };

      const vlmCritique = await evaluateVlmSurfaceCritique(
        page,
        viewKey,
        'after',
        buf,
        domAudit,
        OUT_DIR,
        conceptArtPlateForSurface(viewKey, theme),
      );
      const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
      const weightedRubricScore = computeWeightedScore(vlmRubric);
      const verdict = runUniversalCvFlywheelPass({
        surfaceId: key,
        passNumber: 1,
        rawPrompt: `Exhaustive 33-surface CV flywheel audit for ${key}`,
        beforeMetrics: {
          edgeSharpness: pixelSignals.edgeSharpness,
          luminanceContrast: pixelSignals.luminanceContrast,
          noiseFloor: pixelSignals.noiseFloor,
          rubricScore: weightedRubricScore,
          vlmRubric,
        },
        afterMetrics: {
          edgeSharpness: pixelSignals.edgeSharpness,
          luminanceContrast: pixelSignals.luminanceContrast,
          noiseFloor: pixelSignals.noiseFloor,
          rubricScore: weightedRubricScore,
          vlmRubric,
        },
        afterDom: domAudit,
        afterGrounded: true,
      });

      const hardDefectReasons = collectHardDefects(
        domAudit,
        mountedView,
        vlmCritique.vlmOverallScore,
        verdict.visualAfterScore,
      );

      console.log(
        `[ALL33:${SHARD}] ${key} domain=${domAudit.surfaceDomain} vlm=${vlmCritique.vlmOverallScore} vis=${verdict.visualAfterScore} clipped=${domAudit.clippedInteractiveCount} small=${domAudit.unreadableSmallFontCount} hard=${domAudit.hardUnbeveledEdgeCount} clash=${domAudit.skyBlueBrassClashCount} jargon=${domAudit.jargonLeakCount} bg=${domAudit.surfaceBackdropAsset} frieze=${domAudit.friezeBannerAsset} defects=[${hardDefectReasons.join(';')}]`,
      );

      records.push({
        key,
        viewKey,
        theme,
        mountedView,
        screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
        pixelSignals,
        domAudit,
        vlmRubric,
        weightedRubricScore,
        vlmCritique,
        verdict,
        hardDefectReasons,
      });
    }
  }

  const recordsWithHardDefects = records
    .filter((r) => r.hardDefectReasons.length > 0)
    .map((r) => ({
      key: r.key,
      hardDefectReasons: r.hardDefectReasons,
    }));

  const reportPath = join(OUT_DIR, 'report.json');
  writeFileSync(
    reportPath,
    JSON.stringify(
      {
        shard: SHARD,
        ssotVersion: PLATFORM_SSOT_VERSION,
        ssotSha256: PLATFORM_SSOT_SHA256,
        surfaceCount: SURFACES.length,
        captureCount: records.length,
        evaluatedAt: new Date().toISOString(),
        recordsWithHardDefects,
        records,
      },
      null,
      2,
    ),
  );
  console.log(`[ALL33:${SHARD}] Wrote ${records.length} captures -> ${reportPath}`);
  expect(recordsWithHardDefects, `[ALL33:${SHARD}] hard defects found`).toEqual([]);
});
