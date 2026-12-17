import { test, expect } from '@playwright/test';
import { addMockInitScript } from './lib/tauriMockShared';
import { installTauriMock } from './lib/tauriMock';

test.describe('Loquela Composer Prediction & D-664 Floor', () => {
  test.beforeEach(async ({ page }) => {
    await addMockInitScript(page, installTauriMock, 'chat');
    await page.setViewportSize({ width: 1400, height: 900 });
  });

  test('enforces D-664 default toggles, inserts reply chip, accepts live ghost on Tab, ignores Enter on bare ghost, and dismisses on Escape', async ({
    page,
  }) => {
    await page.goto('/#view=chat');
    await page.waitForSelector('[data-testid="loquela-composer"]', { timeout: 15_000 });

    // Reply chips (13/30 vs 5/30) default ON and render in prediction bar
    const predictionBar = page.getByTestId('loquela-prediction-bar');
    await expect(predictionBar).toBeVisible();
    const modelChip = predictionBar.getByTestId('prediction-chip-model').first();
    await expect(modelChip).toBeVisible();

    // Open PredictionControls and verify D-664 defaults + measured rates from predictStatus
    await page.getByTestId('loquela-prediction-controls-trigger').click();
    const popover = page.getByTestId('loquela-prediction-controls-popover');
    await expect(popover).toBeVisible();
    await expect(popover.getByTestId('prediction-toggle-reply_chips')).toHaveAttribute('aria-checked', 'true');
    await expect(popover.getByTestId('prediction-toggle-next_prompt')).toHaveAttribute('aria-checked', 'false');
    await expect(popover.getByTestId('prediction-toggle-live_ghost')).toHaveAttribute('aria-checked', 'false');
    await expect(popover.getByTestId('prediction-rate-reply_chips')).toContainText('13/30');
    await expect(popover.getByTestId('prediction-rate-next_prompt')).toContainText('3/30');
    await expect(popover.getByTestId('prediction-rate-live_ghost')).toContainText('2/30');

    // Close popover first, then test clicking a reply chip inserts text and emits accepted feedback
    await page.keyboard.press('Escape');
    await expect(popover).toBeHidden();

    const chipLabel = (await modelChip.textContent()) ?? '';
    await modelChip.click();
    const composer = page.locator('#loquela-composer');
    await expect(composer).toHaveValue(chipLabel.trim());

    // Verify predict_feedback was emitted for reply_chips accepted
    await expect.poll(async () => {
      return page.evaluate(() =>
        ((window as any).__TAURI_CALLS__ ?? []).filter(
          (c: any) => c.cmd === 'predict_feedback' && c.args?.kind === 'reply_chips' && c.args?.outcome === 'accepted',
        ).length,
      );
    }).toBeGreaterThanOrEqual(1);

    // Enable Live ghost (experimental) opt-in toggle
    await page.getByTestId('loquela-prediction-controls-trigger').click();
    await page.getByTestId('prediction-toggle-live_ghost').click();
    await expect(page.getByTestId('prediction-toggle-live_ghost')).toHaveAttribute('aria-checked', 'true');
    await page.keyboard.press('Escape');

    // Type draft and wait for live ghost overlay
    await composer.fill('hello ');
    const ghost = page.getByTestId('ghost');
    await expect(ghost).toHaveText('the next word');

    // Tab accepts live ghost into composer
    await composer.press('Tab');
    await expect(composer).toHaveValue('hello the next word');
    await expect(ghost).toHaveCount(0);

    // Mid-cursor Tab does NOT accept invisible live ghost
    await composer.fill('hello ');
    await expect(ghost).toHaveText('the next word');
    await composer.evaluate((el: HTMLTextAreaElement) => el.setSelectionRange(2, 2));
    await composer.press('Tab');
    await expect(composer).toHaveValue('hello ');

    // Type again, show ghost, and verify Escape dismisses without accepting + emits dismissed without prompt text
    await composer.fill('draft ');
    await expect(ghost).toHaveText('the next word');
    await composer.press('Escape');
    await expect(ghost).toHaveCount(0);
    await expect(composer).toHaveValue('draft ');

    await expect.poll(async () => {
      return page.evaluate(() => {
        const calls = ((window as any).__TAURI_CALLS__ ?? []).filter(
          (c: any) => c.cmd === 'predict_feedback' && c.args?.kind === 'live_ghost' && c.args?.outcome === 'dismissed',
        );
        return calls.map((c: any) => Object.keys(c.args).sort().join(','));
      });
    }).toContain('kind,outcome');

    // Type again, show ghost, and verify Enter NEVER accepts bare ghost (submits draft without ghost suffix)
    await composer.fill('submit ');
    await expect(ghost).toHaveText('the next word');
    await composer.press('Enter');
    await expect(composer).toHaveValue('');

    const submittedTurn = await page.evaluate(() =>
      ((window as any).__TAURI_CALLS__ ?? []).find(
        (c: any) => c.cmd === 'chat_turn' && String(c.args?.input?.content ?? '').includes('submit'),
      ),
    );
    expect(String(submittedTurn?.args?.input?.content ?? '')).toContain('submit');
    expect(String(submittedTurn?.args?.input?.content ?? '')).not.toContain('the next word');
  });
});
