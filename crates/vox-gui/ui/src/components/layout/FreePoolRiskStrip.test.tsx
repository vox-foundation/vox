import React from 'react';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/react';
import { FREE_POOL_RECEIPT_EVENT } from '../../lib/freePoolRisk';

vi.mock('../../transport', () => ({
  voxTransport: {
    explainRouting: vi.fn(async () => null),
  },
  setSessionChatPosture: vi.fn(async () => undefined),
}));

import { FreePoolRiskStrip } from './FreePoolRiskStrip';

describe('FreePoolRiskStrip', () => {
  it('renders free pools and free-only default', () => {
    render(<FreePoolRiskStrip liveExplain={false} />);
    expect(screen.getByTestId('free-pool-risk-strip')).toBeTruthy();
    expect(screen.getByTestId('free-pool-cost-free_only').getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByTestId('free-pool-budgets').textContent).toMatch(/OpenRouter/);
  });

  it('emits risk dial receipt', () => {
    const spy = vi.fn();
    window.addEventListener(FREE_POOL_RECEIPT_EVENT, spy as EventListener);
    render(<FreePoolRiskStrip liveExplain={false} />);
    fireEvent.click(screen.getByTestId('risk-dial-agent'));
    expect(spy).toHaveBeenCalled();
    window.removeEventListener(FREE_POOL_RECEIPT_EVENT, spy as EventListener);
  });

  it('shows refuse message when free-only and only paid candidates', () => {
    render(
      <FreePoolRiskStrip
        liveExplain={false}
        candidates={[{ provider: 'or', model: 'paid', tier: 'paid' }]}
        initialCost="free_only"
      />,
    );
    expect(screen.getByTestId('free-pool-route-explain').textContent).toMatch(/refuses paid/i);
  });
});
