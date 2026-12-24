/**
 * v12.0 Competitive Axis Harness steppers (TASK-05, PAR-06, RISK-05, RIV-05).
 * Uses Tauri mock + full app shell like other Axis e2e specs.
 */
import { test, expect } from '@playwright/test';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';

test.describe('axis competitive harness v12.0', () => {
  test('RISK-05: free-pool strip risk dial emits posture path via routing popover', async ({
    page,
  }) => {
    await addMockInitScript(page, installTauriMock, 'chat');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/');
    const routingBtn = page.getByTestId('bottom-status-bar-routing-trigger');
    await expect(routingBtn).toBeVisible();
    await routingBtn.click();
    const strip = page.getByTestId('free-pool-risk-strip');
    await expect(strip).toBeVisible();
    await page.getByTestId('risk-dial-agent').click();
    await expect(page.getByTestId('risk-dial-agent')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('free-pool-risk-independence')).toContainText(/Risk dial/i);
  });

  test('PAR-06: Sub-Agents batch confirm isolation + lifecycle', async ({ page }) => {
    await addMockInitScript(page, installTauriMock, 'sub-agents');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=sub-agents');
    const batch = page.getByTestId('parallel-batch-confirm');
    await expect(batch).toBeVisible();
    await page.getByTestId('parallel-batch-launch').click();
    await expect(page.getByTestId('parallel-batch-lifecycle')).toContainText(/running|succeeded/i);
  });

  test('TASK-05 / RIV-05: task cockpit chrome and river empty/filter path', async ({ page }) => {
    await addMockInitScript(page, installTauriMock, 'chat');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/#view=chat');
    const cockpit = page.getByTestId('task-cockpit');
    if (!(await cockpit.isVisible())) {
      await page.getByRole('button', { name: 'Panels' }).click();
      const panelsGroup = page.getByRole('group', { name: 'Workspace panels' });
      await expect(panelsGroup).toBeVisible();
      await panelsGroup.getByLabel('To-dos').click();
    }
    await expect(cockpit).toBeVisible();
    await expect(page.getByTestId('task-cockpit-count')).toBeVisible();

    await page.evaluate(() => {
      window.location.hash = '#view=harness';
    });
    const river = page.getByTestId('harness-river');
    await expect(river).toBeVisible();
    await expect(
      page.getByTestId('harness-river-empty').or(page.getByTestId('harness-river-list')),
    ).toBeVisible();
  });
});
