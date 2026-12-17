/**
 * Phase 662 plan 07: the Training (`mens`) view flags a failing, inconclusive, stale or unknown
 * adapter gate with one text badge, and shows nothing for a pass. Mock IPC only. Screenshots land in
 * review-bundle/latest/ and are never committed (vox ci evidence-asset-ban).
 *
 * Run: pnpm --dir crates/vox-gui/ui exec playwright test e2e/mens-gate-badge.spec.ts --project=chromium
 */
import { test, expect, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';
import { addInvokeOverrides } from './lib/invokeOverrides';

const OUT_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'review-bundle', 'latest');

const CASES = [
  {
    state: 'failed',
    text: 'Gate: FAIL',
    reason: 'verdict failed: agent_episodes dropped from 65/72 to 47/72',
  },
  {
    state: 'inconclusive',
    text: 'Gate: INCONCLUSIVE',
    reason: 'verdict inconclusive: design power 0.76 is below 0.80',
  },
  {
    state: 'needs_re_gate',
    text: 'Gate: needs re-gate',
    reason: 'bound input changed: suites.condense.report_blake3 (re-run `vox mens eval-gate --spoke harness`)',
  },
  {
    state: 'unknown',
    text: 'Gate: unknown',
    reason: 'missing base pin: adapter_card.json has no base_hf_id',
  },
] as const;

async function openReports(page: Page, gateFlag: unknown): Promise<void> {
  await page.setViewportSize({ width: 1440, height: 900 });
  await addMockInitScript(page, installTauriMock, 'mens');
  await addInvokeOverrides(page, {
    responses: {
      mens_run_reports: {
        eval_local: null,
        gate_receipt: null,
        collateral_damage: null,
        gate_flag: gateFlag,
      },
    },
  });
  await page.goto('/');
  const runDir = page.getByLabel('Run directory');
  await runDir.fill('mens/runs/example-run');
  await runDir.blur();
}

test.describe('MENS gate badge', () => {
  test.beforeAll(() => mkdirSync(OUT_DIR, { recursive: true }));

  for (const c of CASES) {
    test(`${c.state} shows "${c.text}" with the reason`, async ({ page }) => {
      await openReports(page, { state: c.state, spoke: 'harness', reason: c.reason });
      const badge = page.getByTestId('gate-flag-badge');
      await expect(badge).toHaveText(c.text);
      await expect(badge).toHaveAccessibleDescription(`harness: ${c.reason}`);
      await expect(badge).toHaveAttribute('title', `harness: ${c.reason}`);
      await badge.scrollIntoViewIfNeeded();
      await page.screenshot({ path: join(OUT_DIR, `mens-gate-badge-${c.state}.png`) });
    });
  }

  test('unreadable gate data shows unknown, never nothing', async ({ page }) => {
    await openReports(page, { bogus: true });
    await expect(page.getByTestId('gate-flag-badge')).toHaveText('Gate: unknown');
  });

  test('reports with no gate_flag key show unknown, never nothing', async ({ page }) => {
    await openReports(page, undefined);
    await expect(page.getByTestId('gate-flag-badge')).toHaveText('Gate: unknown');
  });

  test('a passing gate shows no badge', async ({ page }) => {
    await openReports(page, { state: 'passed', spoke: 'harness', reason: '' });
    await expect(page.getByTestId('gate-receipt-status').or(page.getByText('No gate_receipt.json'))).toBeVisible();
    await expect(page.getByTestId('gate-flag-badge')).toHaveCount(0);
  });
});
