/**
 * Milestone v10.1 — Gigme-Style Collapsible Sidebar, Multi-Account Switcher,
 * Email OTP Auth, and Telemetry Attribution/Consent SSOT CV Flywheel.
 *
 * Run BEFORE baseline:
 *   CV_STAGE=before pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v101-accounts-sidebar-flywheel.spec.ts --project=chromium
 * Run AFTER verification:
 *   CV_STAGE=after pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v101-accounts-sidebar-flywheel.spec.ts --project=chromium
 */

import { expect, test, type Page } from '@playwright/test';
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
const OUT_DIR = join(UI_ROOT, 'artifacts', 'cv-accounts-sidebar-v101');
const STAGE: 'before' | 'after' =
  (process.env.CV_STAGE ?? 'after').toLowerCase() === 'before' ? 'before' : 'after';
const RUN_FLYWHEEL = !process.env.CI || process.env.VOX_CV_FLYWHEEL === '1';

const STATES = [
  { id: 'sidebar-full', surfaceId: 'dashboard' },
  { id: 'sidebar-rail', surfaceId: 'dashboard' },
  { id: 'sidebar-account-menu', surfaceId: 'dashboard' },
  { id: 'settings-accounts', surfaceId: 'settings' },
  { id: 'settings-telemetry', surfaceId: 'settings' },
] as const;

type StateId = (typeof STATES)[number]['id'];
const THEMES = ['arcane', 'slate'] as const;
type ThemeVariant = (typeof THEMES)[number];

interface V101AuditRecord {
  key: string;
  stateId: StateId;
  theme: ThemeVariant;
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
    axeRuleIds: string[];
    overflow: boolean;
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

async function runDomAndAxeAudit(page: Page, surfaceId: string): Promise<V101AuditRecord['domAudit']> {
  let axeViolations = 0;
  let axeRuleIds: string[] = [];
  try {
    const axe = await new AxeBuilder({ page }).options({ resultTypes: ['violations'] }).analyze();
    const serious = axe.violations.filter((v) => ['serious', 'critical'].includes(v.impact ?? ''));
    axeViolations = serious.length;
    axeRuleIds = serious.map((v) => v.id);
  } catch {
    axeViolations = 999;
    axeRuleIds = ['axe-error'];
  }

  const domQuality = (await page.evaluate(auditDomQualityInPage, surfaceId)) as DomQualityReport;
  const iconIssues = await page.evaluate(auditIconsInPage);
  const overflowReport = await page.evaluate(auditOverflowInPage);
  const outerOverflowPx = Math.max(domQuality.outerOverflowPx, overflowReport.bodyHorizontalOverflowPx);
  const scrollHostOverflowPx = Math.max(
    domQuality.scrollHostOverflowPx,
    overflowReport.scrollHostHorizontalOverflowPx,
  );

  return {
    ...domQuality,
    surfaceId,
    outerOverflowPx,
    scrollHostOverflowPx,
    iconIssueCount: iconIssues.length,
    axeViolations,
    axeRuleIds,
    overflow: outerOverflowPx > 0 || scrollHostOverflowPx > 0,
  };
}

test(`captures v10.1 Accounts & Sidebar CV Flywheel metrics (${STAGE})`, async ({ page }) => {
  test.skip(!RUN_FLYWHEEL, 'set VOX_CV_FLYWHEEL=1 in CI to run v10.1 Accounts & Sidebar CV flywheel');
  test.setTimeout(360_000);

  const stageDir = join(OUT_DIR, STAGE);
  mkdirSync(stageDir, { recursive: true });

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.addInitScript(() => {
    (window as any).__VOX_MOCK_EMAIL_RELAY__ = true;
  });
  await addMockInitScript(page, installTauriMock, 'dashboard');
  await addRichMockInitScript(page, 'dashboard');

  await page.goto('/#view=dashboard');
  await page.waitForSelector('aside[aria-label="Sidebar"]', { timeout: 15_000 });
  await expect(page.getByTestId('sidebar-account-trigger')).toBeVisible();
  await settlePaint(page);

  // Seed a second account so multi-account switcher rows are visible in the account menu & Settings.
  await page.evaluate(() => {
    const store = (window as any).__VOX_MOCK_ACCOUNTS__;
    if (store && Array.isArray(store.accounts) && !store.accounts.some((a: any) => a.id === 'acc_google_1')) {
      store.accounts.push({
        id: 'acc_google_1',
        provider: 'google',
        display_name: 'Ada Lovelace',
        email: 'ada@example.com',
        handle: 'ada',
        avatar_url: null,
        in_place_db: false,
        has_session: true,
        session_status: 'active',
        active: false,
        db_path: '/tmp/accounts/acc_google_1/vox.db',
      });
      window.dispatchEvent(new Event('vox-accounts-changed'));
    }
  });
  await settlePaint(page);

  const records: Record<string, V101AuditRecord> = {};

  for (const theme of THEMES) {
    await page.evaluate((t) => {
      document.documentElement.setAttribute('data-theme', t);
      window.localStorage.setItem('vox-theme', t);
    }, theme);
    await settlePaint(page);

    for (const st of STATES) {
      await page.setViewportSize({ width: 1440, height: 900 });

      if (st.id === 'sidebar-full' || st.id === 'sidebar-rail' || st.id === 'sidebar-account-menu') {
        await page.evaluate(() => {
          window.location.hash = '#view=dashboard';
        });
        await page.waitForSelector('aside[aria-label="Sidebar"]', { timeout: 10_000 });

        const aside = page.locator('aside[aria-label="Sidebar"]');
        const toggleBtn = page.getByTestId('sidebar-toggle-button');
        const currentMode = await aside.getAttribute('data-sidebar-mode');
        const desiredMode = st.id === 'sidebar-rail' ? 'rail' : 'full';
        if (currentMode !== desiredMode) {
          await toggleBtn.click();
          await expect(aside).toHaveAttribute('data-sidebar-mode', desiredMode);
        }

        // Close account menu if open from a prior state.
        const menuOpen = await page.getByTestId('sidebar-account-menu').isVisible().catch(() => false);
        if (menuOpen && st.id !== 'sidebar-account-menu') {
          await page.keyboard.press('Escape');
          await expect(page.getByTestId('sidebar-account-menu')).toHaveCount(0);
        }

        if (st.id === 'sidebar-account-menu') {
          if (!menuOpen) {
            await page.getByTestId('sidebar-account-trigger').click();
          }
          await expect(page.getByTestId('sidebar-account-menu')).toBeVisible();
          await expect(page.getByTestId('sidebar-account-item-acc_tester')).toBeVisible();
          await expect(page.getByTestId('sidebar-account-item-acc_google_1')).toBeVisible();
        } else {
          await page.mouse.move(0, 0);
          await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur?.());
        }
      } else if (st.id === 'settings-accounts') {
        // State 4: settings-accounts
        await page.evaluate(() => {
          window.location.hash = '#view=settings';
        });
        const aside = page.locator('aside[aria-label="Sidebar"]');
        if ((await aside.getAttribute('data-sidebar-mode')) !== 'full') {
          await page.getByTestId('sidebar-toggle-button').click();
          await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
        }

        const accountsNavBtn = page.getByTestId('settings-nav-accounts');
        await expect(accountsNavBtn).toBeVisible({ timeout: 10_000 });
        await accountsNavBtn.click();
        await expect(page.getByTestId('accounts-active-name')).toBeVisible();
        await expect(page.getByTestId('accounts-email-section')).toBeVisible();
        await page.getByTestId('accounts-email-input').fill('grace@example.com');
        await page.getByTestId('accounts-email-send-otp').click();
        await expect(page.getByTestId('accounts-email-otp-input')).toBeVisible();
        await page.mouse.move(0, 0);
        await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur?.());
      } else {
        // State 5: settings-telemetry (close any lingering toast from prior steps)
        const closeToasts = page.locator('[aria-label="Dismiss notification"], button:has-text("Dismiss")');
        const toastCount = await closeToasts.count().catch(() => 0);
        for (let i = 0; i < toastCount; i += 1) {
          await closeToasts.first().click().catch(() => {});
        }
        await page.evaluate(() => {
          window.location.hash = '#view=settings';
        });
        const aside = page.locator('aside[aria-label="Sidebar"]');
        if ((await aside.getAttribute('data-sidebar-mode')) !== 'full') {
          await page.getByTestId('sidebar-toggle-button').click();
          await expect(aside).toHaveAttribute('data-sidebar-mode', 'full');
        }

        const telemetryNavBtn = page.getByTestId('settings-nav-telemetry');
        await expect(telemetryNavBtn).toBeVisible({ timeout: 10_000 });
        await telemetryNavBtn.click();
        const telemetryCard = page.getByTestId('telemetry-account-card');
        await expect(telemetryCard).toBeVisible();
        const toggleBtn = page.getByTestId('telemetry-attribution-toggle');
        if ((await toggleBtn.textContent())?.includes('Enable')) {
          await toggleBtn.click();
        }
        await telemetryCard.scrollIntoViewIfNeeded();
        const previewVisible = await page.getByTestId('telemetry-preview-json').isVisible().catch(() => false);
        if (!previewVisible) {
          await page.getByTestId('telemetry-preview-btn').click();
          await expect(page.getByTestId('telemetry-preview-json')).toBeVisible();
        }
        await page.mouse.move(0, 0);
        await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur?.());
      }

      const dismissBtns = page.locator('[data-testid="toast-stack"] button[aria-label="Dismiss notification"]');
      const nToasts = await dismissBtns.count().catch(() => 0);
      for (let i = 0; i < nToasts; i += 1) {
        await dismissBtns.first().click().catch(() => {});
      }
      await settlePaint(page);

      const key = `${st.id}-${theme}`;
      const pngPath = join(stageDir, `${key}.png`);
      const buf = await capturePngFast(page, pngPath);
      expect(buf.length, `${key} png captured`).toBeGreaterThan(0);

      const pixelSignals = await decodePngRgbaInPage(page, buf);
      const domAudit = await runDomAndAxeAudit(page, st.surfaceId);
      const vlmCritique = await evaluateVlmSurfaceCritique(
        page,
        st.surfaceId,
        STAGE,
        buf,
        domAudit,
        OUT_DIR,
        conceptArtPlateForSurface(st.surfaceId, theme),
      );
      const vlmRubric = evaluateGuiSurfaceRubric(domAudit, pixelSignals);
      const weightedRubricScore = computeWeightedScore(vlmRubric);

      console.log(
        `[V101-CV:${STAGE}] ${key} rubric=${weightedRubricScore} vlm=${vlmCritique.vlmOverallScore} overflow=${domAudit.overflow} axe=${domAudit.axeViolations}`,
      );

      records[key] = {
        key,
        stateId: st.id,
        theme,
        stage: STAGE,
        viewport: { width: 1440, height: 900 },
        screenshotPath: relative(UI_ROOT, pngPath).replace(/\\/g, '/'),
        pixelSignals,
        domAudit,
        vlmRubric,
        weightedRubricScore,
        vlmCritique,
      };

      // Close account menu after capture so subsequent states remain clean.
      if (st.id === 'sidebar-account-menu') {
        await page.keyboard.press('Escape');
      }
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
  }

  const beforeParsed = existsSync(beforeFile)
    ? (JSON.parse(readFileSync(beforeFile, 'utf8')) as {
        records: Record<string, V101AuditRecord>;
      })
    : { records: {} as Record<string, V101AuditRecord> };

  const verdicts: Record<string, UniversalCvFlywheelVerdict> = {};
  for (const [key, rec] of Object.entries(records)) {
    const b = beforeParsed.records[key] ?? rec;
    verdicts[key] = runUniversalCvFlywheelPass({
      surfaceId: key,
      passNumber: STAGE === 'before' ? 0 : 1,
      rawPrompt: `v10.1 Accounts & Sidebar Flywheel (${key})`,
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
      expect(rec.domAudit.axeViolations, `${key} axeViolations (${rec.domAudit.axeRuleIds.join(',')})`).toBe(0);
      expect(rec.domAudit.overflow, `${key} overflow`).toBe(false);
      expect(rec.weightedRubricScore, `${key} weightedRubricScore`).toBeGreaterThanOrEqual(0.9);
    }
  }
});
