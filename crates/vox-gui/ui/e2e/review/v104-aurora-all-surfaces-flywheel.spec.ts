/**
 * Milestone v10.4 — Aurora Hills Diegetic Polychrome Rome, Zero Fresco/Dial/Hover-Box Purge,
 * Universal 33-Surface Chat Docking & Multi-Resolution CV Flywheel Audit.
 *
 * Run BEFORE baseline:
 *   CV_STAGE=before pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v104-aurora-all-surfaces-flywheel.spec.ts --project=chromium
 * Run AFTER verification:
 *   CV_STAGE=after pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v104-aurora-all-surfaces-flywheel.spec.ts --project=chromium
 */

import { expect, test, type Page } from '@playwright/test';
import AxeBuilder from '@axe-core/playwright';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { discoverAllGuiSurfacesAndPanels } from '../../src/lib/cvSurfaceDiscovery';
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
const OUT_BASE = join(UI_ROOT, 'artifacts', 'cv-flywheel', 'v104-aurora-polychrome');
const STAGE: 'before' | 'after' =
  (process.env.CV_STAGE ?? 'after').toLowerCase() === 'before' ? 'before' : 'after';
const STAGE_DIR = join(OUT_BASE, STAGE);
const RUN_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';

const DISCOVERY = discoverAllGuiSurfacesAndPanels();
const ALL_SURFACES = DISCOVERY.registeredViewKeys;
const THEMES = ['arcane', 'void'] as const;

const MULTI_RES_SURFACES = [
  'chat',
  'gamify',
  'dashboard',
  'harness',
  'catalog',
  'models',
  'mens',
  'repository',
  'research',
  'explorer',
] as const;

const EXTRA_VIEWPORTS = [
  { id: '1920x1080', width: 1920, height: 1080 },
  { id: '1280x800', width: 1280, height: 800 },
  { id: '960x640', width: 960, height: 640 },
] as const;

interface V104AuditRecord {
  key: string;
  viewKey: string;
  theme: 'arcane' | 'void';
  viewport: { width: number; height: number };
  stage: 'before' | 'after';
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
    const blob = await res.blob();
    const bmp = await createImageBitmap(blob);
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

function collectV104HardDefects(
  dom: V104AuditRecord['domAudit'],
  mounted: boolean,
  vlmOverallScore: number,
  visualAfterScore: number,
): string[] {
  const reasons: string[] = [];
  if (!mounted) reasons.push('view_not_mounted');
  if (dom.outerOverflowPx > 0) reasons.push(`outerOverflowPx=${dom.outerOverflowPx}`);
  if (dom.scrollHostOverflowPx > 0) reasons.push(`scrollHostOverflowPx=${dom.scrollHostOverflowPx}`);
  if (dom.clippedInteractiveCount > 0) reasons.push(`clippedInteractiveCount=${dom.clippedInteractiveCount}`);
  if (dom.overlappingControlPairs > 0) reasons.push(`overlappingControlPairs=${dom.overlappingControlPairs}`);
  if (dom.unstyledNativeSelectCount > 0) reasons.push(`unstyledNativeSelectCount=${dom.unstyledNativeSelectCount}`);
  if (dom.lightThemeContrastLeakCount > 0) reasons.push(`lightThemeContrastLeakCount=${dom.lightThemeContrastLeakCount}`);
  if (dom.rawEmojiCount > 0) reasons.push(`rawEmojiCount=${dom.rawEmojiCount}`);
  if (dom.rawBacktickCount > 0) reasons.push(`rawBacktickCount=${dom.rawBacktickCount}`);
  if (dom.duplicateControlGroupCount > 0) reasons.push(`duplicateControlGroupCount=${dom.duplicateControlGroupCount}`);
  if (dom.sidebarTruncatedLabelCount > 0) reasons.push(`sidebarTruncatedLabelCount=${dom.sidebarTruncatedLabelCount}`);
  if (dom.hoveringTextBoxCount > 0) reasons.push(`hoveringTextBoxCount=${dom.hoveringTextBoxCount}`);
  if (dom.genericFrescoOrDialCount > 0) reasons.push(`genericFrescoOrDialCount=${dom.genericFrescoOrDialCount}`);
  if (dom.headerChromeHeightPx > 56) reasons.push(`headerChromeHeightPx=${dom.headerChromeHeightPx}`);
  if (dom.crampedTextSpreadCount > 0) reasons.push(`crampedTextSpreadCount=${dom.crampedTextSpreadCount}`);
  if (!dom.hasOneClickChatDock) reasons.push('missing_one_click_chat_dock');
  if (dom.iconIssueCount > 0) reasons.push(`iconIssueCount=${dom.iconIssueCount}`);
  if (dom.axeViolations > 0) reasons.push(`axeViolations=${dom.axeViolations}(${dom.axeRuleIds.join(',')})`);
  if (vlmOverallScore < 0.88) reasons.push(`vlmOverallScore=${vlmOverallScore}`);
  if (visualAfterScore < 0.88) reasons.push(`visualAfterScore=${visualAfterScore}`);
  return reasons;
}

async function evaluateCurrentView(
  page: Page,
  key: string,
  viewKey: string,
  theme: 'arcane' | 'void',
  viewport: { width: number; height: number },
  mountedView: boolean,
  beforeLookup: Map<string, V104AuditRecord>,
): Promise<V104AuditRecord> {
  const pngPath = join(STAGE_DIR, `${key}.png`);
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

  const domAudit: V104AuditRecord['domAudit'] = {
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
    STAGE,
    buf,
    domAudit,
    OUT_BASE,
    conceptArtPlateForSurface(viewKey, theme),
  );
  const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
  const weightedRubricScore = computeWeightedScore(vlmRubric);

  const prior = beforeLookup.get(key);
  const verdict = runUniversalCvFlywheelPass({
    surfaceId: key,
    passNumber: STAGE === 'before' ? 0 : 1,
    rawPrompt: `v10.4 Aurora Polychrome Rome audit for ${key}`,
    beforeMetrics: prior
      ? {
          edgeSharpness: prior.pixelSignals.edgeSharpness,
          luminanceContrast: prior.pixelSignals.luminanceContrast,
          noiseFloor: prior.pixelSignals.noiseFloor,
          rubricScore: prior.weightedRubricScore,
          vlmRubric: prior.vlmRubric,
        }
      : {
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

  const hardDefectReasons = collectV104HardDefects(
    domAudit,
    mountedView,
    vlmCritique.vlmOverallScore,
    verdict.visualAfterScore,
  );

  return {
    key,
    viewKey,
    theme,
    viewport,
    stage: STAGE,
    mountedView,
    screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
    pixelSignals,
    domAudit,
    vlmRubric,
    weightedRubricScore,
    vlmCritique,
    verdict,
    hardDefectReasons,
  };
}

test(`v10.4 all-33 surfaces + multi-resolution + universal Chat docking (${STAGE})`, async ({ page }) => {
  test.skip(!RUN_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 in CI to run v10.4 CV flywheel');
  test.setTimeout(540_000);
  mkdirSync(STAGE_DIR, { recursive: true });

  const beforeLookup = new Map<string, V104AuditRecord>();
  const beforeReportPath = join(OUT_BASE, 'before-report.json');
  if (STAGE === 'after' && existsSync(beforeReportPath)) {
    try {
      const parsed = JSON.parse(readFileSync(beforeReportPath, 'utf8')) as { records?: V104AuditRecord[] };
      for (const r of parsed.records ?? []) beforeLookup.set(r.key, r);
    } catch {
      // ignore malformed prior
    }
  }

  await page.setViewportSize({ width: 1440, height: 900 });
  await addMockInitScript(page, installTauriMock, ALL_SURFACES[0] ?? 'dashboard');
  await addRichMockInitScript(page, ALL_SURFACES[0] ?? 'dashboard');

  await page.goto(`/#view=${ALL_SURFACES[0] ?? 'dashboard'}`);
  await page.waitForSelector('nav', { timeout: 15_000 });
  await settlePaint(page);

  const records: V104AuditRecord[] = [];

  // 1. All 33 surfaces across arcane + void at 1440x900
  for (const theme of THEMES) {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.evaluate((t) => {
      document.documentElement.setAttribute('data-theme', t);
      window.localStorage.setItem('vox-theme', t);
    }, theme);
    await settlePaint(page);

    for (const viewKey of ALL_SURFACES) {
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

      const key = `${viewKey}-${theme}-1440x900`;
      const rec = await evaluateCurrentView(
        page,
        key,
        viewKey,
        theme,
        { width: 1440, height: 900 },
        mountedView,
        beforeLookup,
      );
      records.push(rec);
      console.log(
        `[V104:${STAGE}] ${key} hdr=${rec.domAudit.headerChromeHeightPx}px hover=${rec.domAudit.hoveringTextBoxCount} dials=${rec.domAudit.genericFrescoOrDialCount} waste=${rec.domAudit.whitespaceWasteRatio} cramp=${rec.domAudit.crampedTextSpreadCount} dockBtn=${rec.domAudit.hasOneClickChatDock} vlm=${rec.vlmCritique.vlmOverallScore} vis=${rec.verdict.visualAfterScore}`,
      );
    }
  }

  // 2. Multi-resolution sweep on priority surfaces (arcane)
  await page.evaluate(() => {
    document.documentElement.setAttribute('data-theme', 'arcane');
    window.localStorage.setItem('vox-theme', 'arcane');
  });
  for (const vp of EXTRA_VIEWPORTS) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await settlePaint(page);
    for (const viewKey of MULTI_RES_SURFACES) {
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
      const key = `${viewKey}-arcane-${vp.id}`;
      const rec = await evaluateCurrentView(
        page,
        key,
        viewKey,
        'arcane',
        { width: vp.width, height: vp.height },
        mountedView,
        beforeLookup,
      );
      records.push(rec);
      console.log(
        `[V104:${STAGE}:RES] ${key} ov=${rec.domAudit.outerOverflowPx}/${rec.domAudit.scrollHostOverflowPx} clip=${rec.domAudit.clippedInteractiveCount} vlm=${rec.vlmCritique.vlmOverallScore} vis=${rec.verdict.visualAfterScore}`,
      );
    }
  }

  // 3. Universal Chat Docking & Aurora Hills Close-Up Inspection checks
  await page.setViewportSize({ width: 1440, height: 900 });
  let oneClickDockWorked = false;
  let dockedPanelCountInMenu = 0;
  let closeUpOpened = false;

  await page.evaluate(() => {
    window.location.hash = '#view=gamify';
  });
  await page.locator('main[data-view="gamify"]').waitFor({ state: 'visible', timeout: 8_000 }).catch(() => {});
  await settlePaint(page);
  const firstMonument = page.locator('[data-testid^="monument-hit-"]').first();
  if (await firstMonument.isVisible().catch(() => false)) {
    await firstMonument.click();
    await settlePaint(page);
    closeUpOpened = await page.locator('[data-testid="urbs-closeup-node"]').isVisible().catch(() => false);
    if (closeUpOpened) {
      await capturePngFast(page, join(STAGE_DIR, `gamify-closeup-arcane-1440x900.png`));
      const backBtn = page.getByTestId('urbs-closeup-back');
      if (await backBtn.isVisible().catch(() => false)) {
        await backBtn.click();
        await settlePaint(page);
      }
    }
  }

  await page.evaluate(() => {
    window.location.hash = '#view=models';
  });
  await page.locator('main[data-view="models"]').waitFor({ state: 'visible', timeout: 8_000 }).catch(() => {});
  await settlePaint(page);
  const dockInChatBtn = page.getByTestId('topbar-dock-in-chat');
  if (await dockInChatBtn.isVisible().catch(() => false)) {
    await dockInChatBtn.click();
    await page.locator('main[data-view="chat"]').waitFor({ state: 'visible', timeout: 8_000 }).catch(() => {});
    await settlePaint(page);
    oneClickDockWorked = await page.locator('[data-testid="chat-dock-models"]').isVisible().catch(() => false);
  } else {
    await page.evaluate(() => {
      window.location.hash = '#view=chat';
    });
    await page.locator('main[data-view="chat"]').waitFor({ state: 'visible', timeout: 8_000 }).catch(() => {});
    await settlePaint(page);
  }

  const panelsBtn = page.getByRole('button', { name: 'Panels', exact: true });
  if (await panelsBtn.isVisible().catch(() => false)) {
    await panelsBtn.click();
    await settlePaint(page);
    dockedPanelCountInMenu = await page.locator('[aria-label="Workspace panels"] input[type="checkbox"]').count();
    await page.keyboard.press('Escape');
    await settlePaint(page);
  }

  await capturePngFast(page, join(STAGE_DIR, `chat-universal-dock-arcane-1440x900.png`));

  const avg = (vals: number[]) =>
    vals.length > 0 ? Number((vals.reduce((a, b) => a + b, 0) / vals.length).toFixed(4)) : 0;

  const summary = {
    stage: STAGE,
    ssotVersion: PLATFORM_SSOT_VERSION,
    ssotSha256: PLATFORM_SSOT_SHA256,
    evaluatedAt: new Date().toISOString(),
    registeredSurfaceCount: ALL_SURFACES.length,
    dockableSurfaceCount: DISCOVERY.surfaces.filter((s) => s.isDockableInChat).length,
    dockedPanelCountInMenu,
    oneClickDockWorked,
    closeUpOpened,
    captureCount: records.length,
    meanHeaderChromeHeightPx: avg(records.map((r) => r.domAudit.headerChromeHeightPx)),
    meanAboveFoldContentRatio: avg(records.map((r) => r.domAudit.aboveFoldContentRatio)),
    meanWhitespaceWasteRatio: avg(records.map((r) => r.domAudit.whitespaceWasteRatio)),
    totalHoveringTextBoxes: records.reduce((s, r) => s + r.domAudit.hoveringTextBoxCount, 0),
    totalGenericFrescoOrDials: records.reduce((s, r) => s + r.domAudit.genericFrescoOrDialCount, 0),
    totalCrampedTextBlocks: records.reduce((s, r) => s + r.domAudit.crampedTextSpreadCount, 0),
    totalOuterOverflowPx: records.reduce((s, r) => s + r.domAudit.outerOverflowPx, 0),
    totalScrollHostOverflowPx: records.reduce((s, r) => s + r.domAudit.scrollHostOverflowPx, 0),
    totalClippedInteractive: records.reduce((s, r) => s + r.domAudit.clippedInteractiveCount, 0),
    totalAxeViolations: records.reduce((s, r) => s + r.domAudit.axeViolations, 0),
    meanVlmOverallScore: avg(records.map((r) => r.vlmCritique.vlmOverallScore)),
    meanVisualAfterScore: avg(records.map((r) => r.verdict.visualAfterScore)),
    hardDefectCaptureCount: records.filter((r) => r.hardDefectReasons.length > 0).length,
    recordsWithHardDefects: records
      .filter((r) => r.hardDefectReasons.length > 0)
      .map((r) => ({ key: r.key, hardDefectReasons: r.hardDefectReasons })),
  };

  writeFileSync(
    join(OUT_BASE, `${STAGE}-report.json`),
    JSON.stringify({ summary, records }, null, 2),
  );
  writeFileSync(
    join(OUT_BASE, `${STAGE}-summary.json`),
    JSON.stringify(summary, null, 2),
  );
  console.log(`[V104:${STAGE}:SUMMARY]`, JSON.stringify(summary));

  if (STAGE === 'after') {
    expect(summary.dockableSurfaceCount).toBe(ALL_SURFACES.length);
    expect(summary.oneClickDockWorked).toBe(true);
    expect(summary.closeUpOpened).toBe(true);
    expect(summary.recordsWithHardDefects, '[V104:after] hard defects remain').toEqual([]);
  }
});
