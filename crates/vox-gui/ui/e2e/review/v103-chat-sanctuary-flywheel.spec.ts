/**
 * Milestone v10.3 — Concept-Art Symbol-First Dockable Chat Sanctuary & Responsive Non-Occlusion Flywheel.
 *
 * Captures dual-theme (`arcane` + `void`) across wide (`1440x900`) and compact (`900x600`)
 * viewports, plus docked vs. focus states, comparing against `v103-concept-chat-sanctuary-{carrara,slate}.jpg`.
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
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-chat-v103');
const STAGE: 'before' | 'after' =
  (process.env.CV_STAGE ?? 'after').toLowerCase() === 'before' ? 'before' : 'after';
const RUN_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';

const STATES = [
  { id: 'chat-wide-docked', width: 1440, height: 900, focusPreset: false },
  { id: 'chat-wide-focus', width: 1440, height: 900, focusPreset: true },
  { id: 'chat-compact-900x600', width: 900, height: 600, focusPreset: false },
] as const;

const THEMES = ['arcane', 'void'] as const;

interface ChatAuditRecord {
  key: string;
  stateId: string;
  theme: 'arcane' | 'void';
  stage: 'before' | 'after';
  viewport: { width: number; height: number };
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
    visibleBubbleTextButtonCount: number;
    transcriptWidthPx: number;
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

async function settlePaint(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
      }),
  );
}

test(`captures Chat Sanctuary CV metrics (${STAGE})`, async ({ page }) => {
  test.skip(!RUN_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 in CI to run v10.3 Chat Sanctuary CV flywheel');
  test.setTimeout(360_000);
  const stageDir = join(OUT_DIR, STAGE);
  mkdirSync(stageDir, { recursive: true });
  await addMockInitScript(page, installTauriMock, 'chat');
  await addRichMockInitScript(page, 'chat');

  await page.goto('/#view=chat');
  await page.waitForSelector('nav', { timeout: 15_000 });
  await settlePaint(page);

  const records: Record<string, ChatAuditRecord> = {};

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

    for (const st of STATES) {
      await page.setViewportSize({ width: st.width, height: st.height });
      await settlePaint(page);

      if (st.focusPreset) {
        const focusBtn = page.getByTestId('chat-header-preset-focus');
        if (await focusBtn.isVisible().catch(() => false)) {
          await focusBtn.click().catch(() => {});
        }
      } else {
        const execDock = page.getByTestId('chat-dock-execution-rail');
        if (!(await execDock.isVisible().catch(() => false))) {
          const panelsBtn = page.getByRole('button', { name: 'Panels', exact: true });
          if (await panelsBtn.isVisible().catch(() => false)) {
            await panelsBtn.click().catch(() => {});
            const splitBtn = page.getByTestId('dock-preset-engineering');
            if (await splitBtn.isVisible().catch(() => false)) {
              await splitBtn.click().catch(() => {});
            }
            await page.keyboard.press('Escape').catch(() => {});
          }
        }
      }
      await settlePaint(page);
      await page.mouse.move(0, 0);
      await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur?.());
      await settlePaint(page);

      const key = `${st.id}-${theme}`;
      const pngPath = join(stageDir, `${key}-${STAGE}.png`);
      const buf = await capturePngFast(page, pngPath);
      const pixelSignals = await decodePngRgbaInPage(page, buf);

      let axeViolations = 0;
      try {
        const axe = await new AxeBuilder({ page }).options({ resultTypes: ['violations'] }).analyze();
        axeViolations = axe.violations.filter((v) => ['serious', 'critical'].includes(v.impact ?? '')).length;
      } catch {
        axeViolations = 999;
      }

      const domQuality = (await page.evaluate(auditDomQualityInPage, 'chat')) as DomQualityReport;
      const iconIssues = await page.evaluate(auditIconsInPage);
      const overflow = await page.evaluate(auditOverflowInPage);
      const extraMetrics = await page.evaluate(() => {
        const bubbleBtns = Array.from(
          document.querySelectorAll<HTMLElement>('[data-testid^="chat-turn-"][data-testid*="-btn-"]'),
        ).filter((b) => {
          const rect = b.getBoundingClientRect();
          const st = window.getComputedStyle(b);
          const visibleText = Array.from(b.querySelectorAll('span'))
            .filter((s) => !s.classList.contains('sr-only'))
            .map((s) => s.textContent?.trim() ?? '')
            .join('');
          return rect.width > 0 && st.opacity !== '0' && visibleText.length > 0;
        });
        const transcript = document.querySelector<HTMLElement>('[data-testid="chat-dock-transcript"]');
        return {
          visibleBubbleTextButtonCount: bubbleBtns.length,
          transcriptWidthPx: transcript ? Math.round(transcript.getBoundingClientRect().width) : 0,
        };
      });

      const domAudit: ChatAuditRecord['domAudit'] = {
        ...domQuality,
        surfaceId: 'chat',
        outerOverflowPx: Math.max(domQuality.outerOverflowPx, overflow.bodyHorizontalOverflowPx),
        scrollHostOverflowPx: Math.max(domQuality.scrollHostOverflowPx, overflow.scrollHostHorizontalOverflowPx),
        iconIssueCount: iconIssues.length,
        axeViolations,
        ...extraMetrics,
      };

      const vlmCritique = await evaluateVlmSurfaceCritique(
        page,
        'chat',
        STAGE,
        buf,
        domAudit,
        OUT_DIR,
        conceptArtPlateForSurface('chat', theme),
      );
      const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
      const weightedRubricScore = computeWeightedScore(vlmRubric);

      console.log(
        `[V103-CHAT:${STAGE}] ${key} vlm=${vlmCritique.vlmOverallScore} hard=${domAudit.hardUnbeveledEdgeCount} clipped=${domAudit.clippedInteractiveCount} bubbleTextBtns=${domAudit.visibleBubbleTextButtonCount} txW=${domAudit.transcriptWidthPx} frieze=${domAudit.friezeBannerAsset} axe=${axeViolations}`,
      );

      records[key] = {
        key,
        stateId: st.id,
        theme,
        stage: STAGE,
        viewport: { width: st.width, height: st.height },
        screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
        pixelSignals,
        domAudit,
        vlmRubric,
        weightedRubricScore,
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
  } else if (!existsSync(beforeFile) && process.env.REQUIRE_BEFORE_BASELINE === '1') {
    throw new Error(`Missing baseline at ${beforeFile}`);
  }

  const beforeParsed = existsSync(beforeFile)
    ? (JSON.parse(readFileSync(beforeFile, 'utf8')) as {
        records: Record<string, ChatAuditRecord>;
      })
    : { records: {} as Record<string, ChatAuditRecord> };
  const verdicts: Record<string, UniversalCvFlywheelVerdict> = {};
  for (const [key, rec] of Object.entries(records)) {
    const b = beforeParsed.records[key] ?? rec;
    verdicts[key] = runUniversalCvFlywheelPass({
      surfaceId: key,
      passNumber: STAGE === 'before' ? 0 : 1,
      rawPrompt: `v10.3 Concept-Art Symbol-First Dockable Chat Sanctuary (${key})`,
      beforeMetrics: {
        edgeSharpness: b.pixelSignals.edgeSharpness,
        luminanceContrast: b.pixelSignals.luminanceContrast,
        noiseFloor: b.pixelSignals.noiseFloor,
        rubricScore: b.weightedRubricScore,
        vlmRubric: b.vlmRubric,
      },
      afterMetrics: {
        edgeSharpness: rec.pixelSignals.edgeSharpness,
        luminanceContrast: rec.pixelSignals.luminanceContrast,
        noiseFloor: rec.pixelSignals.noiseFloor,
        rubricScore: rec.weightedRubricScore,
        vlmRubric: rec.vlmRubric,
      },
      afterDom: rec.domAudit,
      afterGrounded: true,
    });
  }

  writeFileSync(
    join(OUT_DIR, `${STAGE}-report.json`),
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

  if (STAGE === 'after') {
    for (const [key, rec] of Object.entries(records)) {
      const dom = rec.domAudit;
      expect(dom.outerOverflowPx, `${key} outerOverflowPx`).toBe(0);
      expect(dom.scrollHostOverflowPx, `${key} scrollHostOverflowPx`).toBe(0);
      expect(dom.clippedInteractiveCount, `${key} clippedInteractiveCount`).toBe(0);
      expect(dom.rawEmojiCount, `${key} rawEmojiCount`).toBe(0);
      expect(dom.hardUnbeveledEdgeCount, `${key} hardUnbeveledEdgeCount`).toBe(0);
      expect(dom.skyBlueBrassClashCount, `${key} skyBlueBrassClashCount`).toBe(0);
      expect(dom.jargonLeakCount, `${key} jargonLeakCount`).toBe(0);
      expect(dom.missingSurfaceBackdrop, `${key} missingSurfaceBackdrop`).toBe(0);
      expect(dom.friezeBannerAsset, `${key} friezeBannerAsset`).toBeTruthy();
      expect(dom.visibleBubbleTextButtonCount, `${key} visibleBubbleTextButtonCount`).toBe(0);
      expect(dom.transcriptWidthPx, `${key} transcriptWidthPx`).toBeGreaterThanOrEqual(420);
      expect(dom.axeViolations, `${key} axeViolations`).toBe(0);
      expect(rec.vlmCritique.vlmOverallScore, `${key} vlmOverallScore`).toBeGreaterThanOrEqual(0.92);
      expect(verdicts[key]!.visualAfterScore, `${key} visualAfterScore`).toBeGreaterThanOrEqual(0.9);
    }
  }
});
