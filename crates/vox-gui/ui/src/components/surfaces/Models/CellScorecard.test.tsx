import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, waitFor, fireEvent, within } from '@testing-library/react';
import React from 'react';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: invokeMock }));

import { CellScorecard, parseCellScorecard } from './CellScorecard';

const SPOKES = ['harness', 'rust', 'vox-lang'];
const SIZES = ['0.8B', '2B', '4B', '9B', '27B'];

const notTrained = (spoke: string, size: string) => ({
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
});

function payload(over: Record<string, Record<string, unknown>> = {}) {
  return {
    schema: 'vox_mens_cell_scorecard_v1',
    spokes: SPOKES,
    sizes: SIZES,
    rows: SIZES.flatMap((size) =>
      SPOKES.map((spoke) => ({ ...notTrained(spoke, size), ...(over[`${spoke}-${size}`] ?? {}) })),
    ),
  };
}

const show = async (p: unknown) => {
  invokeMock.mockResolvedValue(p);
  render(<CellScorecard />);
  await screen.findByRole('table', { name: 'Spoke × size scorecard' });
};
const cell = (spoke: string, size: string) => screen.getByTestId(`cell-scorecard-cell-${spoke}-${size}`);

describe('parseCellScorecard', () => {
  it('accepts_the_backend_shape_and_rejects_everything_else', () => {
    expect(parseCellScorecard(payload())).not.toBe('malformed');
    const bad: unknown[] = [
      null,
      'x',
      { ...payload(), schema: 'other' },
      { ...payload(), rows: undefined },
      { ...payload(), spokes: [1] },
      { ...payload(), rows: [{ size: '2B' }] },
      { ...payload(), rows: [{ ...notTrained('harness', '2B'), attempts: { counted: 'a', cap: 3, logged: 0 } }] },
    ];
    for (const b of bad) expect(parseCellScorecard(b)).toBe('malformed');
  });

  it('downgrades_an_unrecognised_verdict_to_unknown', () => {
    const p = parseCellScorecard(payload({ 'harness-2B': { verdict: 'green' } }));
    if (p === 'malformed') throw new Error('malformed');
    const row = p.rows.find((r) => r.spoke === 'harness' && r.size === '2B')!;
    expect(row.verdict).toBe('unknown');
    expect(row.reason).toBe('unrecognised verdict');
  });
});

describe('CellScorecard', () => {
  beforeEach(() => invokeMock.mockReset());

  it('a_not_trained_cell_says_not_trained_and_nothing_else', async () => {
    await show(payload());
    const c = cell('harness', '2B');
    expect(c.textContent).toBe('not trained');
    expect(screen.queryByText('Gate: pass')).toBeNull();
    expect(screen.queryByTestId('gate-flag-badge')).toBeNull();
  });

  it('a_passed_cell_shows_gate_pass_and_counts', async () => {
    await show(
      payload({
        'harness-2B': {
          verdict: 'passed',
          attempts: { counted: 1, cap: 3, logged: 0 },
          gate_flag: { state: 'passed', spoke: 'harness', reason: '' },
        },
      }),
    );
    const c = within(cell('harness', '2B'));
    expect(c.getByText('Gate: pass')).toBeTruthy();
    expect(c.getByText('1/3')).toBeTruthy();
    expect(cell('harness', '2B').textContent).not.toContain('logged');
  });

  it('a_pass_from_a_capped_or_incomplete_run_is_never_a_plain_green_pass', async () => {
    const passed = (provisional: string | null, latest_kind: string) => ({
      verdict: 'passed',
      attempts: { counted: 0, cap: 3, logged: 1 },
      latest_kind,
      provisional,
      gate_flag: { state: 'passed', spoke: 'harness', reason: '' },
    });
    await show(
      payload({
        'harness-0.8B': passed('capped', 'capped'),
        'harness-2B': passed('incomplete', 'incomplete'),
        'harness-27B': passed('ended', 'trained'),
        'rust-0.8B': passed('something-new', 'regate'),
      }),
    );
    const want: Array<[string, string, string]> = [
      ['harness', '0.8B', 'pass (capped run, not counted)'],
      ['harness', '2B', 'pass (incomplete run, not counted)'],
      ['harness', '27B', 'pass (cell ended by a capacity limit)'],
      ['rust', '0.8B', 'pass (unverified run, not counted)'],
    ];
    for (const [spoke, size, text] of want) {
      const c = within(cell(spoke, size));
      const q = c.getByTestId('cell-scorecard-provisional');
      expect(q.textContent).toBe(text);
      expect(q.className).toContain('status-warn');
      expect(q.className).not.toContain('status-pass');
      expect(c.queryByText('Gate: pass')).toBeNull();
    }
  });

  it('a_provisional_marker_on_a_non_pass_never_hides_the_gate_state', async () => {
    await show(
      payload({
        'harness-27B': {
          verdict: 'failed',
          provisional: 'capped',
          gate_flag: { state: 'failed', spoke: 'harness', reason: 'x' },
        },
        'harness-2B': { verdict: 'passed', provisional: 7, gate_flag: { state: 'passed', spoke: 'harness', reason: '' } },
      }),
    );
    expect(within(cell('harness', '27B')).getByText('Gate: FAIL')).toBeTruthy();
    expect(within(cell('harness', '27B')).queryByTestId('cell-scorecard-provisional')).toBeNull();
    // An unreadable qualifier fails closed.
    expect(within(cell('harness', '2B')).getByText('Gate: unknown')).toBeTruthy();
  });

  it('the_real_seeded_harness_ledgers_show_only_the_counted_2b_pass_as_green', async () => {
    // Rows built from the tracked ledgers: the entry kind and the receipt verdict come from the
    // files; a pass whose run was not a counted trained attempt carries the capped qualifier the
    // backend derives (asserted against the real workspace in the Rust scorecard tests).
    const dir = resolve(process.cwd(), '../../../contracts/mens/attempt-ledger/harness') + '/';
    const over: Record<string, Record<string, unknown>> = {};
    for (const size of ['0.8B', '2B', '4B', '9B', '27B']) {
      const ledger = JSON.parse(readFileSync(`${dir}${size}.v1.json`, 'utf8'));
      const e = ledger.entries[ledger.entries.length - 1];
      const state = e.receipt.verdict === 'pass' ? 'passed' : 'failed';
      over[`harness-${size}`] = {
        verdict: state,
        attempts: { counted: e.kind === 'trained' ? 1 : 0, cap: 3, logged: e.kind === 'trained' ? 0 : 1 },
        latest_kind: e.kind,
        provisional: state === 'passed' && e.kind !== 'trained' ? e.kind : null,
        gate_flag: { state, spoke: 'harness', reason: '' },
      };
    }
    await show(payload(over));
    for (const size of ['0.8B', '4B', '9B']) {
      const c = within(cell('harness', size));
      expect(c.queryByText('Gate: pass')).toBeNull();
      expect(c.getByTestId('cell-scorecard-provisional').textContent).toBe('pass (capped run, not counted)');
    }
    expect(within(cell('harness', '2B')).getByText('Gate: pass')).toBeTruthy();
    expect(within(cell('harness', '27B')).getByText('Gate: FAIL')).toBeTruthy();
    expect(within(cell('harness', '27B')).queryByText('Gate: pass')).toBeNull();
  });

  it('logged_runs_are_shown_as_not_counted', async () => {
    await show(
      payload({
        'harness-0.8B': {
          verdict: 'no_receipt',
          attempts: { counted: 0, cap: 3, logged: 1 },
          latest_kind: 'capped',
        },
      }),
    );
    const text = cell('harness', '0.8B').textContent ?? '';
    expect(text).toContain('0/3 · 1 logged (not counted)');
    expect(text).toContain('latest run: capped (not counted)');
    expect(text).not.toContain('Gate: pass');
  });

  it('exhausted_and_ended_markers_use_the_payload_cap', async () => {
    await show(
      payload({
        'harness-27B': { verdict: 'failed', attempts: { counted: 5, cap: 5, logged: 0 }, exhausted: true,
          gate_flag: { state: 'failed', spoke: 'harness', reason: 'x' } },
        'rust-27B': { verdict: 'no_receipt', attempts: { counted: 1, cap: 3, logged: 0 }, ended: true },
      }),
    );
    expect(cell('harness', '27B').textContent).toContain('EXHAUSTED: 5/5');
    expect(cell('rust', '27B').textContent).toContain('ENDED: capacity limit');
  });

  it('diagnosis_is_shown_with_cause_fields_and_summary_title', async () => {
    await show(
      payload({
        'harness-27B': {
          verdict: 'failed',
          gate_flag: { state: 'failed', spoke: 'harness', reason: 'x' },
          diagnosis: { class: 'hyperparameters', cause_fields: ['steps', 'lora_alpha'], summary: 'too few steps' },
        },
      }),
    );
    const d = screen.getByText('diagnosis: hyperparameters (steps, lora_alpha)');
    expect(d.getAttribute('title')).toBe('too few steps');
  });

  it('failed_inconclusive_stale_and_unknown_use_the_gate_badge', async () => {
    const f = (state: string) => ({ verdict: state, gate_flag: { state, spoke: 'harness', reason: `${state} reason` } });
    await show(
      payload({
        'harness-0.8B': f('failed'),
        'harness-2B': f('inconclusive'),
        'harness-27B': f('needs_re_gate'),
        'rust-0.8B': {
          verdict: 'unknown',
          reason: 'ledger unreadable',
          attempts: null,
          gate_flag: null,
        },
      }),
    );
    expect(within(cell('harness', '0.8B')).getByText('Gate: FAIL')).toBeTruthy();
    expect(within(cell('harness', '2B')).getByText('Gate: INCONCLUSIVE')).toBeTruthy();
    expect(within(cell('harness', '27B')).getByText('Gate: needs re-gate')).toBeTruthy();
    const u = cell('rust', '0.8B');
    expect(within(u).getByText('Gate: unknown')).toBeTruthy();
    expect(within(u).getByTestId('gate-flag-badge').getAttribute('title')).toContain('ledger unreadable');
    expect(u.textContent).not.toMatch(/\d\/\d/);
  });

  it('a_row_with_a_malformed_gate_flag_is_unknown_never_a_pass', async () => {
    await show(payload({ 'harness-2B': { verdict: 'passed', gate_flag: { state: 3 } } }));
    expect(within(cell('harness', '2B')).getByText('Gate: unknown')).toBeTruthy();
    expect(screen.queryByText('Gate: pass')).toBeNull();
  });

  it('cells_are_addressable_and_the_grid_is_a_labelled_table', async () => {
    await show(payload());
    expect(cell('harness', '27B')).toBeTruthy();
    const heads = screen.getAllByRole('columnheader').map((h) => h.textContent);
    expect(heads).toEqual(['Size', ...SPOKES]);
    const rowHeads = screen.getAllByRole('rowheader').map((h) => h.textContent);
    expect(rowHeads).toEqual(SIZES);
  });

  it('failures_show_unavailable_and_no_table', async () => {
    invokeMock.mockRejectedValue(new Error('boom'));
    const { unmount } = render(<CellScorecard />);
    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toBe('Scorecard unavailable: boom');
    expect(screen.queryByRole('table')).toBeNull();
    unmount();

    invokeMock.mockResolvedValue({ nope: true });
    render(<CellScorecard />);
    expect((await screen.findByRole('alert')).textContent).toMatch(/^Scorecard unavailable:/);
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('shows_loading_then_reloads_on_refresh_and_token_change', async () => {
    invokeMock.mockResolvedValue(payload());
    const { rerender } = render(<CellScorecard reloadToken={0} />);
    expect(screen.getByText('Loading scorecard…')).toBeTruthy();
    await screen.findByRole('table');
    expect(invokeMock).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: 'Refresh' }));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledTimes(2));
    rerender(<CellScorecard reloadToken={1} />);
    await waitFor(() => expect(invokeMock).toHaveBeenCalledTimes(3));
    expect(invokeMock).toHaveBeenCalledWith('mens_cell_scorecard');
  });
});
