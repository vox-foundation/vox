import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/react';
import React from 'react';
import { GateBadge, parseGateFlag } from './GateBadge';

const flag = (state: string, reason = 'agent_episodes dropped 65/72 to 47/72') => ({
  gate_flag: { state, spoke: 'harness', reason },
});

describe('GateBadge', () => {
  it.each([
    ['failed', 'Gate: FAIL'],
    ['inconclusive', 'Gate: INCONCLUSIVE'],
    ['needs_re_gate', 'Gate: needs re-gate'],
    ['unknown', 'Gate: unknown'],
  ])('shows the text %s as "%s"', (state, text) => {
    render(<GateBadge reports={flag(state)} />);
    expect(screen.getByText(text)).toBeTruthy();
  });

  it('renders nothing for a pass, a null flag (workspace) or no reports', () => {
    for (const reports of [flag('passed'), { gate_flag: null }, null, undefined]) {
      const { container, unmount } = render(<GateBadge reports={reports} />);
      expect(container.innerHTML).toBe('');
      unmount();
    }
  });

  it('treats loaded reports with no gate_flag key as unknown, never a pass', () => {
    for (const reports of [{}, { eval_local: null }]) {
      const { unmount } = render(<GateBadge reports={reports} />);
      expect(screen.getByText('Gate: unknown')).toBeTruthy();
      unmount();
    }
  });

  it.each([
    ['missing state', { gate_flag: { spoke: 'harness', reason: 'x' } }],
    ['unknown state', { gate_flag: { state: 'passing', spoke: null, reason: '' } }],
    ['prototype key as state', { gate_flag: { state: 'constructor', spoke: null, reason: '' } }],
    ['wrong type', { gate_flag: { state: 3 } }],
    ['not an object', { gate_flag: 'passed' }],
  ])('treats a malformed flag (%s) as unknown, never a pass', (_name, reports) => {
    render(<GateBadge reports={reports} />);
    expect(screen.getByText('Gate: unknown')).toBeTruthy();
  });

  it('names the reason in the title and in the accessible description', () => {
    render(<GateBadge reports={flag('failed')} />);
    const badge = screen.getByTestId('gate-flag-badge');
    expect(badge.getAttribute('role')).toBe('status');
    expect(badge.getAttribute('title')).toBe('harness: agent_episodes dropped 65/72 to 47/72');
    const target = document.getElementById(badge.getAttribute('aria-describedby') ?? '');
    expect(target?.textContent).toBe('harness: agent_episodes dropped 65/72 to 47/72');
  });

  it('uses the fail tone for failed and the warn tone for every other state', () => {
    const tone = (state: string) => {
      const { unmount } = render(<GateBadge reports={flag(state)} />);
      const cls = screen.getByTestId('gate-flag-badge').className;
      unmount();
      return cls;
    };
    expect(tone('failed')).toContain('--color-status-fail');
    for (const state of ['inconclusive', 'needs_re_gate', 'unknown']) {
      expect(tone(state)).toContain('--color-status-warn');
    }
  });

  it('parses the IPC value', () => {
    expect(parseGateFlag(undefined)).toBeNull();
    expect(parseGateFlag({ state: 'passed' })).toEqual({ state: 'passed', spoke: null, reason: '' });
    expect(parseGateFlag(7)).toBe('malformed');
  });
});
