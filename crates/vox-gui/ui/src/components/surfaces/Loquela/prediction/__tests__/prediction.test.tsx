import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, act, renderHook } from '@testing-library/react';
import React from 'react';
import type { PredictStatusDto } from '../../../../../transport';

const { mockPredictStatus, mockPredictComplete, mockPredictFeedback } = vi.hoisted(() => ({
  mockPredictStatus: vi.fn(),
  mockPredictComplete: vi.fn(),
  mockPredictFeedback: vi.fn(() => Promise.resolve()),
}));

vi.mock('../../../../../transport', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../../../../transport')>()),
  predictStatus: (...args: unknown[]) => mockPredictStatus(...args),
  predictComplete: (...args: unknown[]) => mockPredictComplete(...args),
  predictFeedback: (...args: unknown[]) => mockPredictFeedback(...args),
}));

import { deriveRuleChips } from '../ruleChips';
import {
  PREDICTION_PREFS_STORAGE_KEY,
  meetsD664Floor,
  useComposerPrediction,
} from '../useComposerPrediction';
import { ComposerPredictionBar } from '../ComposerPredictionBar';
import { PredictionControls } from '../PredictionControls';

const D664_STATUS: PredictStatusDto = {
  tier: 'local-live',
  tier_reason: 'measured',
  measurement: { live_p95_ms: 224, turn_end_p95_ms: 1110, n: 20, measured_at_unix_ms: 1 },
  budgets: { live_p95_ttft_ms: 280, turn_end_p95_ttft_ms: 1388 },
  benchmark: 'idle',
  cloud_fallback: false,
  sharing_verdict: 'dedicated',
  endpoint_source: 'dedicated_default',
  model: { served_model: 'qwen3.5-0.8b', verified_by: 'served_model_id', revision_verified: false },
  kinds: [
    {
      kind: 'next_prompt',
      enabled: true,
      gate_open: true,
      quality_floor: 'record_only',
      refusal: null,
      offline: { n: 30, passed: 3, pass_rate: 0.1, echo_pass_rate: 0.033, beats_echo: true },
    },
    {
      kind: 'live_ghost',
      enabled: true,
      gate_open: true,
      quality_floor: 'record_only',
      refusal: null,
      offline: { n: 30, passed: 2, pass_rate: 0.067, echo_pass_rate: 0, beats_echo: true },
    },
    {
      kind: 'reply_chips',
      enabled: true,
      gate_open: true,
      quality_floor: 'record_only',
      refusal: null,
      offline: { n: 30, passed: 13, pass_rate: 0.433, echo_pass_rate: 0.167, beats_echo: true },
    },
  ],
};

function installMockStorage() {
  const store: Record<string, string> = {};
  Object.defineProperty(window, 'localStorage', {
    configurable: true,
    value: {
      getItem: (k: string) => store[k] ?? null,
      setItem: (k: string, v: string) => {
        store[k] = v;
      },
      removeItem: (k: string) => {
        delete store[k];
      },
      clear: () => {
        for (const k of Object.keys(store)) delete store[k];
      },
    },
  });
  return store;
}

describe('deriveRuleChips', () => {
  it('derives deterministic origin:rule chips from error and diff conversation states', () => {
    const errChips = deriveRuleChips({
      messages: [{ role: 'assistant', text: 'Build failed with exit code 101', status: 'failed' }],
    });
    expect(errChips.length).toBeGreaterThanOrEqual(2);
    expect(errChips.every((c) => c.origin === 'rule')).toBe(true);
    expect(errChips.some((c) => c.kind === 'error')).toBe(true);

    const diffChips = deriveRuleChips({
      messages: [{ role: 'assistant', text: 'Updated crates/vox-gui/ui and showed diff', status: 'done' }],
    });
    expect(diffChips.every((c) => c.origin === 'rule')).toBe(true);
    expect(diffChips.some((c) => c.kind === 'diff')).toBe(true);
  });

  it('suppresses rule chips while drafting or while task is in progress', () => {
    expect(
      deriveRuleChips({
        messages: [{ role: 'assistant', text: 'Done', status: 'done' }],
        draftText: 'hello',
      }),
    ).toEqual([]);
    expect(
      deriveRuleChips({
        messages: [{ role: 'assistant', text: 'Done', status: 'done' }],
        taskInProgress: true,
      }),
    ).toEqual([]);
  });
});

describe('D-664-floor & useComposerPrediction', () => {
  beforeEach(() => {
    installMockStorage();
    mockPredictStatus.mockReset().mockResolvedValue(D664_STATUS);
    mockPredictComplete.mockReset().mockImplementation((_sid: string, kind: string) => {
      if (kind === 'reply_chips') {
        return Promise.resolve({
          status: 'ok',
          kind: 'reply_chips',
          chips: ['Yes, go ahead', 'Show me the diff first'],
        });
      }
      if (kind === 'next_prompt') {
        return Promise.resolve({
          status: 'ok',
          kind: 'next_prompt',
          text: 'Run the tests and report failures.',
        });
      }
      return Promise.resolve({
        status: 'ok',
        kind: 'live_ghost',
        text: 'the next word',
      });
    });
    mockPredictFeedback.mockReset().mockResolvedValue(undefined);
  });

  afterEach(() => {
    vi.clearAllMocks();
  });

  it('enforces D-664-floor: reply_chips ON (13/30 vs 5/30), next_prompt and live_ghost OFF by default', async () => {
    expect(meetsD664Floor(D664_STATUS.kinds[2])).toBe(true);
    expect(meetsD664Floor(D664_STATUS.kinds[0])).toBe(false);
    expect(meetsD664Floor(D664_STATUS.kinds[1])).toBe(false);

    const { result } = renderHook(() =>
      useComposerPrediction({
        sessionId: 'sess-1',
        draftText: '',
        messages: [{ role: 'assistant', text: 'Checked the diff', status: 'done' }],
      }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.toggles).toEqual({
      reply_chips: true,
      next_prompt: false,
      live_ghost: false,
    });

    await waitFor(() =>
      expect(result.current.chips.some((c) => c.origin === 'model' && c.label === 'Yes, go ahead')).toBe(
        true,
      ),
    );
    expect(mockPredictComplete).toHaveBeenCalledWith('sess-1', 'reply_chips');
    expect(mockPredictComplete).not.toHaveBeenCalledWith('sess-1', 'next_prompt');
    expect(mockPredictComplete).not.toHaveBeenCalledWith('sess-1', 'live_ghost', expect.anything());
  });

  it('persists opt-in toggles in localStorage and emits accepted/dismissed without prompt text', async () => {
    const { result, rerender } = renderHook(
      ({ draftText }: { draftText: string }) =>
        useComposerPrediction({
          sessionId: 'sess-2',
          draftText,
          messages: [{ role: 'assistant', text: 'Updated file', status: 'done' }],
        }),
      { initialProps: { draftText: '' } },
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());

    act(() => {
      result.current.setKindToggle('live_ghost', true);
    });
    expect(JSON.parse(window.localStorage.getItem(PREDICTION_PREFS_STORAGE_KEY) || '{}')).toEqual({
      live_ghost: true,
    });

    rerender({ draftText: 'hello ' });
    await waitFor(() => expect(result.current.liveGhost).toBe('the next word'));
    expect(result.current.shownCounts.live_ghost).toBeGreaterThanOrEqual(1);

    act(() => {
      result.current.dismissKind('live_ghost');
    });
    expect(result.current.liveGhost).toBe('');
    expect(mockPredictFeedback).toHaveBeenCalledWith('live_ghost', 'dismissed');
    expect(mockPredictFeedback).toHaveBeenCalledWith('live_ghost', 'dismissed');
    expect(mockPredictFeedback.mock.calls[0]).toHaveLength(2);
  });

  it('keeps origin:rule chips enabled when model reply_chips fail D-664 floor unless user disables chips', async () => {
    mockPredictStatus.mockResolvedValue({
      ...D664_STATUS,
      kinds: D664_STATUS.kinds.map((k) =>
        k.kind === 'reply_chips'
          ? { ...k, offline: { n: 30, passed: 5, pass_rate: 0.167, echo_pass_rate: 0.167, beats_echo: false } }
          : k,
      ),
    });

    const { result } = renderHook(() =>
      useComposerPrediction({
        sessionId: 'sess-3',
        draftText: '',
        messages: [{ role: 'assistant', text: 'Test failed with error', status: 'failed' }],
      }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.toggles.reply_chips).toBe(false);
    expect(result.current.chips.length).toBeGreaterThan(0);
    expect(result.current.chips.every((c) => c.origin === 'rule')).toBe(true);

    act(() => {
      result.current.setKindToggle('reply_chips', false);
    });
    expect(result.current.chips).toEqual([]);
  });

  it('does not double-increment shownCounts when refreshStatus() re-runs while suggestions are visible', async () => {
    const { result } = renderHook(() =>
      useComposerPrediction({
        sessionId: 'sess-refresh',
        draftText: '',
        messages: [{ role: 'assistant', text: 'Checked the diff', status: 'done' }],
      }),
    );

    await waitFor(() => expect(result.current.shownCounts.reply_chips).toBe(1));

    await act(async () => {
      await result.current.refreshStatus(false);
    });
    await act(async () => {
      await result.current.refreshStatus(false);
    });

    expect(result.current.shownCounts.reply_chips).toBe(1);
  });
});

describe('ComposerPredictionBar & PredictionControls UI', () => {
  it('renders chips, next-prompt chip, and measured rates in PredictionControls', () => {
    const onAcceptChip = vi.fn();
    const onToggleKind = vi.fn();
    render(
      React.createElement(
        'div',
        null,
        React.createElement(ComposerPredictionBar, {
          chips: [{ id: 'c1', label: 'Yes, go ahead', prompt: 'Yes, go ahead', origin: 'model', kind: 'reply' }],
          nextPrompt: 'Run the tests',
          onAcceptChip,
          onAcceptNextPrompt: vi.fn(),
          onDismissChips: vi.fn(),
          onDismissNextPrompt: vi.fn(),
        }),
        React.createElement(PredictionControls, {
          status: D664_STATUS,
          toggles: { reply_chips: true, next_prompt: false, live_ghost: false },
          onToggleKind,
        }),
      ),
    );

    fireEvent.click(screen.getByTestId('prediction-chip-model'));
    expect(onAcceptChip).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId('loquela-prediction-controls-trigger'));
    expect(screen.getByText('Reply chips')).toBeTruthy();
    expect(screen.getByText('Next prompt (experimental)')).toBeTruthy();
    expect(screen.getByText('Live ghost (experimental)')).toBeTruthy();
    expect(screen.getByTestId('prediction-rate-reply_chips').textContent).toContain('13/30');
    expect(screen.getByTestId('prediction-rate-next_prompt').textContent).toContain('3/30');
    expect(screen.getByTestId('prediction-rate-live_ghost').textContent).toContain('2/30');

    fireEvent.click(screen.getByTestId('prediction-toggle-live_ghost'));
    expect(onToggleKind).toHaveBeenCalledWith('live_ghost', true);
  });

  it('shows exact >= margin comparison and refusal reason even when disabled by refusal', () => {
    const refusedStatus: PredictStatusDto = {
      ...D664_STATUS,
      kinds: D664_STATUS.kinds.map((k) =>
        k.kind === 'reply_chips'
          ? {
              ...k,
              enabled: false,
              refusal: 'budget_exceeded',
              offline: { n: 30, passed: 13, pass_rate: 0.433, echo_pass_rate: 0.167, beats_echo: true },
            }
          : k,
      ),
    };

    render(
      React.createElement(PredictionControls, {
        status: refusedStatus,
        toggles: { reply_chips: false, next_prompt: false, live_ghost: false },
        onToggleKind: vi.fn(),
      }),
    );

    fireEvent.click(screen.getByTestId('loquela-prediction-controls-trigger'));
    const rateText = screen.getByTestId('prediction-rate-reply_chips').textContent ?? '';
    expect(rateText).toContain('13/30');
    expect(rateText).toContain('+27% >= 15%');
    expect(rateText).toContain('Paused (budget_exceeded)');
  });
});
