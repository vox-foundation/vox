import { test, expect } from '@playwright/test';
import { installOperatorShellMock } from './lib/operatorShellMock';

/**
 * Retired CodeRabbit review panel — verifies legacy deep link redirects cleanly to Policies.
 *
 * Run: pnpm exec playwright test e2e/coderabbit.spec.ts --project=chromium
 */
test.describe('CodeRabbit review panel (retired)', () => {
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(installOperatorShellMock, { initialView: 'coderabbit' });
    await page.setViewportSize({ width: 1400, height: 900 });
  });

  test('retired coderabbit route redirects to policies surface', async ({ page }) => {
    await page.goto('/#view=coderabbit');
    await page.waitForSelector('nav', { timeout: 15_000 });

    await expect(page.getByTestId('active-surface')).toHaveAttribute('data-view', 'policies');
    await expect(page.getByRole('navigation', { name: /policy tree/i })).toBeVisible({ timeout: 15_000 });
  });
});
