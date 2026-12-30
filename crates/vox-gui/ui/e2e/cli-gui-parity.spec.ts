import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

/**
 * Milestone v12.5 CLI ↔ GUI Parity & Surface Honesty E2E spec.
 *
 * Run: pnpm --dir crates/vox-gui/ui exec playwright test e2e/cli-gui-parity.spec.ts --project=chromium
 */
test.describe('CLI ↔ GUI parity and surface honesty (v12.5)', () => {
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await addMockInitScript(page, installTauriMock, 'dashboard');
    await page.setViewportSize({ width: 1440, height: 900 });
  });

  test('retired coderabbit redirects to policies and mercatus redirects to models', async ({ page }) => {
    await page.goto('/#view=coderabbit');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByRole('navigation', { name: /policy tree/i })).toBeVisible({ timeout: 15_000 });

    await page.goto('/#view=mercatus');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByTestId('models-costs-pricing-card')).toBeVisible({ timeout: 15_000 });
  });

  test('flow renders Durable Workflows and Sub-Agents tabs', async ({ page }) => {
    await page.goto('/#view=flow');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByTestId('flow-surface')).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId('flow-tab-workflows')).toBeVisible();
    await expect(page.getByTestId('flow-tab-swimlanes')).toBeVisible();

    await page.getByTestId('flow-tab-workflows').click();
    await expect(page.getByTestId('durable-workflows-panel')).toBeVisible();
  });

  test('models renders Model Costs & Pricing card', async ({ page }) => {
    await page.goto('/#view=models');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByTestId('models-costs-pricing-card')).toBeVisible({ timeout: 15_000 });
  });

  test('explorer renders parity strip', async ({ page }) => {
    await page.goto('/#view=explorer');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await expect(page.getByTestId('explorer-parity-strip')).toBeVisible({ timeout: 15_000 });
  });

  test('harness-health renders GUI <-> CLI Claims Audit card', async ({ page }) => {
    await page.goto('/#view=harness-health');
    await page.waitForSelector('nav', { timeout: 20_000 });
    await page.getByRole('tab', { name: 'Code Audits & CI' }).click();
    await expect(page.getByText('GUI <-> CLI Claims Audit')).toBeVisible({ timeout: 15_000 });
  });
});
