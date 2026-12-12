/**
 * Phase 663 plan 07: the Training (`mens`) view shows the spoke x size scorecard read from
 * `mens_cell_scorecard`. An untrained cell reads "not trained", never green; counts, logged-not-counted
 * runs, diagnoses and gate states are all text. Mock IPC only. Screenshots land in review-bundle/latest/
 * and are never committed (vox ci evidence-asset-ban).
 *
 * Run: pnpm --dir crates/vox-gui/ui exec playwright test e2e/mens-cell-scorecard.spec.ts --project=chromium
 */
import { test, expect, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installTauriMock } from './lib/tauriMock';
import { addMockInitScript } from './lib/tauriMockShared';
import { addInvokeOverrides } from './lib/invokeOverrides';

const OUT_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'review-bundle', 'latest');

const SPOKES = ['harness', 'rust', 'vox-lang'];
const SIZES = ['0.8B', '2B', '4B', '9B', '27B'];

type Row = Record<string, unknown>;

/** The all-not-trained base payload with per-cell overrides keyed `<spoke>-<size>`. */
function payload(over: Record<string, Row> = {}): Record<string, unknown> {
  return {
    schema: 'vox_mens_cell_scorecard_v1',
    spokes: SPOKES,
    sizes: SIZES,
    rows: SIZES.flatMap((size) =>
      SPOKES.map((spoke) => ({
        spoke,
        size,
        verdict: 'not_trained',
        reason: null,
        attempts: { counted: 0, cap: 3, logged: 0 },
        ended: false,
        exhausted: false,
        diagnosis: null,
        latest_kind: null,
        provisional: null,
        gate_flag: null,
        ...(over[`${spoke}-${size}`] ?? {}),
      })),
    ),
  };
}

const flag = (state: string, reason: string) => ({ state, spoke: 'harness', reason });

async function open(page: Page, responses?: Record<string, unknown>, reject?: string[]): Promise<void> {
  await page.setViewportSize({ width: 1440, height: 900 });
  await addMockInitScript(page, installTauriMock, 'mens');
  if (responses || reject) await addInvokeOverrides(page, { responses, reject });
  await page.goto('/');
}

const cell = (page: Page, spoke: string, size: string) =>
  page.getByTestId(`cell-scorecard-cell-${spoke}-${size}`);

async function shot(page: Page, name: string): Promise<void> {
  await page.getByTestId('cell-scorecard').scrollIntoViewIfNeeded();
  await page.screenshot({ path: join(OUT_DIR, `mens-cell-scorecard-${name}.png`) });
}

test.describe('MENS cell scorecard', () => {
  test.beforeAll(() => mkdirSync(OUT_DIR, { recursive: true }));

  test('not-trained: the default mock shows 15 untrained cells and no pass', async ({ page }) => {
    await open(page);
    const table = page.getByRole('table', { name: 'Spoke × size scorecard' });
    await expect(table).toBeVisible();
    await expect(table.getByText('not trained', { exact: true })).toHaveCount(15);
    await expect(table.getByText('Gate: pass')).toHaveCount(0);
    await expect(table.getByTestId('gate-flag-badge')).toHaveCount(0);
    await expect(page.getByTestId('cell-scorecard').getByRole('button', { name: 'Refresh' })).toBeEnabled();
    await shot(page, 'not-trained');
  });

  test('trained-1-of-3-pass: a receipt-backed pass shows Gate: pass and 1/3', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'harness-2B': {
          verdict: 'passed',
          attempts: { counted: 1, cap: 3, logged: 0 },
          gate_flag: flag('passed', ''),
        },
      }),
    });
    const c = cell(page, 'harness', '2B');
    await expect(c).toContainText('Gate: pass');
    await expect(c).toContainText('1/3');
    await expect(cell(page, 'harness', '0.8B')).toHaveText('not trained');
    await expect(cell(page, 'rust', '2B')).toHaveText('not trained');
    await shot(page, 'trained-1-of-3-pass');
  });

  test('exhausted-3-of-3-diagnosed: shows EXHAUSTED and the diagnosis with cause fields', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'rust-9B': {
          verdict: 'failed',
          attempts: { counted: 3, cap: 3, logged: 0 },
          exhausted: true,
          gate_flag: flag('failed', 'verdict failed: agent_episodes dropped'),
          diagnosis: {
            class: 'hyperparameters',
            cause_fields: ['steps', 'lora_alpha'],
            summary: 'Too few optimizer steps for the data size',
          },
        },
      }),
    });
    const c = cell(page, 'rust', '9B');
    await expect(c).toContainText('EXHAUSTED: 3/3');
    await expect(c).toContainText('diagnosis: hyperparameters (steps, lora_alpha)');
    await expect(c.getByText(/^diagnosis:/)).toHaveAttribute('title', 'Too few optimizer steps for the data size');
    await shot(page, 'exhausted-3-of-3-diagnosed');
  });

  test('capacity-limit-ended: shows ENDED: capacity limit', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'vox-lang-27B': {
          verdict: 'no_receipt',
          attempts: { counted: 2, cap: 3, logged: 0 },
          ended: true,
          diagnosis: { class: 'capacity_limit', cause_fields: [], summary: 'The base model is too small' },
        },
      }),
    });
    const c = cell(page, 'vox-lang', '27B');
    await expect(c).toContainText('ENDED: capacity limit');
    await expect(c).toContainText('diagnosis: capacity_limit');
    await expect(c).not.toContainText('Gate: pass');
    await shot(page, 'capacity-limit-ended');
  });

  test('capped-not-counted: a logged run does not count and is not a pass', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'harness-0.8B': {
          verdict: 'no_receipt',
          attempts: { counted: 0, cap: 3, logged: 1 },
          latest_kind: 'capped',
        },
      }),
    });
    const c = cell(page, 'harness', '0.8B');
    await expect(c).toContainText('0/3');
    await expect(c).toContainText('1 logged (not counted)');
    await expect(c).toContainText('latest run: capped (not counted)');
    await expect(c).not.toContainText('Gate: pass');
    await shot(page, 'capped-not-counted');
  });

  test('capped-pass: a gate pass on a capped run is amber and says not counted, never plain green', async ({
    page,
  }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'harness-0.8B': {
          verdict: 'passed',
          attempts: { counted: 0, cap: 3, logged: 1 },
          latest_kind: 'capped',
          provisional: 'capped',
          gate_flag: flag('passed', ''),
        },
        'harness-2B': {
          verdict: 'passed',
          attempts: { counted: 1, cap: 3, logged: 0 },
          latest_kind: 'trained',
          gate_flag: flag('passed', ''),
        },
        'harness-27B': {
          verdict: 'failed',
          attempts: { counted: 0, cap: 3, logged: 1 },
          latest_kind: 'capped',
          gate_flag: flag('failed', 'verdict failed: agent_episodes dropped'),
        },
      }),
    });
    const capped = cell(page, 'harness', '0.8B');
    await expect(capped.getByTestId('cell-scorecard-provisional')).toHaveText('pass (capped run, not counted)');
    await expect(capped).not.toContainText('Gate: pass');
    await expect(capped).toContainText('0/3 · 1 logged (not counted)');
    await expect(cell(page, 'harness', '2B')).toContainText('Gate: pass');
    await expect(cell(page, 'harness', '27B').getByTestId('gate-flag-badge')).toHaveText('Gate: FAIL');
    await shot(page, 'capped-pass');
  });

  test('needs-re-gate: a stale receipt shows Gate: needs re-gate', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'harness-4B': {
          verdict: 'needs_re_gate',
          attempts: { counted: 1, cap: 3, logged: 0 },
          gate_flag: flag('needs_re_gate', 'bound input changed: suites.condense.report_blake3'),
        },
      }),
    });
    await expect(cell(page, 'harness', '4B').getByTestId('gate-flag-badge')).toHaveText('Gate: needs re-gate');
    await shot(page, 'needs-re-gate');
  });

  test('failed: a failing gate shows Gate: FAIL with its diagnosis and no pass', async ({ page }) => {
    await open(page, {
      mens_cell_scorecard: payload({
        'harness-27B': {
          verdict: 'failed',
          attempts: { counted: 1, cap: 3, logged: 0 },
          gate_flag: flag('failed', 'verdict failed: agent_episodes dropped from 65/72 to 47/72'),
          diagnosis: {
            class: 'hyperparameters',
            cause_fields: ['steps', 'lora_alpha', 'seq_len'],
            summary: 'Under-trained: 44 optimizer steps',
          },
        },
      }),
    });
    const c = cell(page, 'harness', '27B');
    await expect(c.getByTestId('gate-flag-badge')).toHaveText('Gate: FAIL');
    await expect(c).toContainText('diagnosis: hyperparameters (steps, lora_alpha, seq_len)');
    await expect(c).not.toContainText('Gate: pass');
    await shot(page, 'failed');
  });

  test('unavailable: a malformed payload shows the alert and no table', async ({ page }) => {
    await open(page, { mens_cell_scorecard: { schema: 'vox_mens_cell_scorecard_v1', spokes: SPOKES } });
    await expect(page.getByRole('alert').filter({ hasText: 'Scorecard unavailable:' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Spoke × size scorecard' })).toHaveCount(0);
    await shot(page, 'unavailable');
  });

  test('rejected: a failing command shows the same alert, never an empty grid', async ({ page }) => {
    await open(page, undefined, ['mens_cell_scorecard']);
    await expect(page.getByRole('alert').filter({ hasText: 'Scorecard unavailable:' })).toBeVisible();
    await expect(page.getByRole('table', { name: 'Spoke × size scorecard' })).toHaveCount(0);
    await shot(page, 'rejected');
  });
});
