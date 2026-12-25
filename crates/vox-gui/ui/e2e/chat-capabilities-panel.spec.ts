import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

/**
 * Chat-Tab Capabilities & Skills Panel E2E checks (v12.6 Phase 716).
 *
 * Run: pnpm exec playwright test e2e/chat-capabilities-panel.spec.ts --project=chromium
 */
test.describe('Chat-Tab Capabilities & Skills Panel', () => {
  test.beforeEach(async ({ page }) => {
    await addMockInitScript(page, installTauriMock, 'chat');
  });

  test('desktop (1400x900) shows collapsed panel with plain-English tooltips and expands cleanly', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1400, height: 900 });
    await page.goto('/');
    await page.waitForSelector('nav', { timeout: 15_000 });

    const toggle = page.getByTestId('chat-capabilities-toggle');
    await expect(toggle).toBeVisible();
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(toggle).toHaveAttribute('title', /What it is:/);
    await expect(toggle).toHaveAttribute('title', /Why it exists:/);

    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');

    const panel = page.getByTestId('chat-capabilities-panel');
    const overflow = await panel.evaluate((el) => el.scrollWidth - el.clientWidth);
    expect(overflow).toBeLessThanOrEqual(1);
  });

  test('narrow split-screen (960x720) expands without horizontal overflow', async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 720 });
    await page.goto('/');
    await page.waitForSelector('nav', { timeout: 15_000 });

    const toggle = page.getByTestId('chat-capabilities-toggle');
    await expect(toggle).toBeVisible();
    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');

    const panel = page.getByTestId('chat-capabilities-panel');
    const overflow = await panel.evaluate((el) => el.scrollWidth - el.clientWidth);
    expect(overflow).toBeLessThanOrEqual(1);
  });
});
