import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, act, renderHook } from '@testing-library/react';
import React from 'react';
import { isGhostAcceptKey, isGhostDismissKey, resolveGhostKeyDecision } from '../isGhostAcceptKey';
import { GhostTextOverlay } from '../GhostTextOverlay';
import { useGhostRequest } from '../useGhostRequest';

describe('isGhostAcceptKey & resolveGhostKeyDecision', () => {
  it('accepts Tab whenever ghost text is non-empty and unmodified', () => {
    expect(
      isGhostAcceptKey({
        key: 'Tab',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 2,
        selectionEnd: 2,
      }),
    ).toBe(true);

    expect(
      isGhostAcceptKey({
        key: 'Tab',
        ghost: '',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe(false);

    expect(
      isGhostAcceptKey({
        key: 'Tab',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
        shiftKey: true,
      }),
    ).toBe(false);
  });

  it('accepts ArrowRight ONLY when selectionStart === selectionEnd && selectionEnd === value.length', () => {
    expect(
      isGhostAcceptKey({
        key: 'ArrowRight',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe(true);

    // Mid-buffer caret must not accept ghost
    expect(
      isGhostAcceptKey({
        key: 'ArrowRight',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 3,
        selectionEnd: 3,
      }),
    ).toBe(false);

    // Non-collapsed selection ending at value.length must not accept ghost
    expect(
      isGhostAcceptKey({
        key: 'ArrowRight',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 2,
        selectionEnd: 6,
      }),
    ).toBe(false);

    expect(
      isGhostAcceptKey({
        key: 'ArrowRight',
        ghost: '',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe(false);
  });

  it('never accepts bare ghost text on Enter', () => {
    expect(
      isGhostAcceptKey({
        key: 'Enter',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe(false);

    expect(
      resolveGhostKeyDecision({
        key: 'Enter',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe('ignore');
  });

  it('dismisses active ghost on Escape', () => {
    expect(isGhostDismissKey({ key: 'Escape', ghost: 'world' })).toBe(true);
    expect(isGhostDismissKey({ key: 'Escape', ghost: '' })).toBe(false);
    expect(
      resolveGhostKeyDecision({
        key: 'Escape',
        ghost: 'world',
        value: 'hello ',
        selectionStart: 6,
        selectionEnd: 6,
      }),
    ).toBe('dismiss');
  });
});

describe('GhostTextOverlay', () => {
  it('renders inline mode with data-testid="ghost" and respects keepMounted', () => {
    const { rerender } = render(
      React.createElement(GhostTextOverlay, { ghost: '', mode: 'inline', keepMounted: true }),
    );
    expect(screen.getByTestId('ghost').textContent).toBe('');

    rerender(
      React.createElement(GhostTextOverlay, {
        ghost: ' --json',
        mode: 'inline',
        keepMounted: true,
        visible: true,
      }),
    );
    expect(screen.getByTestId('ghost').textContent).toBe(' --json');
  });

  it('renders overlay mode with invisible prefix and data-testid="ghost"', () => {
    render(
      React.createElement(GhostTextOverlay, {
        ghost: 'the next word',
        prefix: 'hello ',
        mode: 'overlay',
        visible: true,
      }),
    );
    const ghostEl = screen.getByTestId('ghost');
    expect(ghostEl.textContent).toBe('the next word');
    expect(ghostEl.previousElementSibling?.className).toContain('invisible');
    expect(ghostEl.previousElementSibling?.textContent).toBe('hello ');
  });
});

describe('useGhostRequest', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('debounces requests, cancels superseded requests, and ignores stale completions', async () => {
    let resolveFirst: ((v: { text: string }) => void) | undefined;
    let resolveSecond: ((v: { text: string }) => void) | undefined;
    const cancelSpy = vi.fn();
    const abortedSignals: boolean[] = [];

    const fetcher = vi.fn(
      ({ signal, onCancel }: { signal: AbortSignal; onCancel: (cb: () => void) => void }) => {
        onCancel(() => cancelSpy(signal.aborted));
        signal.addEventListener('abort', () => abortedSignals.push(signal.aborted));
        return new Promise<{ text: string }>((resolve) => {
          if (!resolveFirst) resolveFirst = resolve;
          else resolveSecond = resolve;
        });
      },
    );

    const { result, rerender } = renderHook(
      ({ queryKey }: { queryKey: string }) =>
        useGhostRequest({
          enabled: true,
          queryKey,
          debounceMs: 50,
          fetcher,
        }),
      { initialProps: { queryKey: 'hel' } },
    );

    await act(async () => {
      vi.advanceTimersByTime(50);
    });
    expect(fetcher).toHaveBeenCalledTimes(1);

    // Supersede with newer queryKey while first request is still in flight
    rerender({ queryKey: 'hello ' });
    expect(cancelSpy).toHaveBeenCalledWith(true);
    expect(abortedSignals).toEqual([true]);

    await act(async () => {
      vi.advanceTimersByTime(50);
    });
    expect(fetcher).toHaveBeenCalledTimes(2);

    // Late resolution of first request must not overwrite
    await act(async () => {
      resolveFirst?.({ text: 'stale' });
    });
    expect(result.current.data).toBeNull();

    // Resolution of latest request updates state
    await act(async () => {
      resolveSecond?.({ text: 'world' });
    });
    expect(result.current.data).toEqual({ text: 'world' });

    // Dismiss clears data immediately
    act(() => {
      result.current.dismiss();
    });
    expect(result.current.data).toBeNull();
  });
});
