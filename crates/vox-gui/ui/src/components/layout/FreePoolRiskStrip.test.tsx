import React from 'react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { FREE_POOL_RECEIPT_EVENT } from '../../lib/freePoolRisk';

const mockGetFreePoolBudgets = vi.fn(async () => null);
const mockExplainRouting = vi.fn(async () => null);

vi.mock('../../transport', () => ({
  getFreePoolBudgets: () => mockGetFreePoolBudgets(),
  voxTransport: {
    explainRouting: () => mockExplainRouting(),
  },
  setSessionChatPosture: vi.fn(async () => undefined),
}));

import { FreePoolRiskStrip } from './FreePoolRiskStrip';

describe('FreePoolRiskStrip', () => {
  beforeEach(() => {
    mockGetFreePoolBudgets.mockReset();
    mockGetFreePoolBudgets.mockResolvedValue(null);
    mockExplainRouting.mockReset();
    mockExplainRouting.mockResolvedValue(null);
  });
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

  it('binds live UsageTracker budgets and falls back to local when free pool is empty', async () => {
    mockGetFreePoolBudgets.mockResolvedValue({
      source: 'usage_tracker',
      freeOnlyRefusesPaid: true,
      pools: [
        {
          provider: 'openrouter',
          model: ':free',
          label: 'OpenRouter :free',
          tier: 'free',
          callsUsed: 50,
          dailyLimit: 50,
          remaining: 0,
          unlimited: false,
          costToday: 0,
          rateLimited: false,
        },
        {
          provider: 'ollama',
          model: '*',
          label: 'Local/MENS',
          tier: 'local',
          callsUsed: 0,
          dailyLimit: 4294967295,
          remaining: 4294967295,
          unlimited: true,
          costToday: 0,
          rateLimited: false,
        },
      ],
    });
    render(<FreePoolRiskStrip liveExplain />);
    await waitFor(() => {
      expect(screen.getByTestId('free-pool-budgets').getAttribute('data-source')).toBe('usage_tracker');
      expect(screen.getByTestId('free-pool-budgets').textContent).toContain('OpenRouter :free: 0');
      expect(screen.getByTestId('free-pool-budgets').textContent).toContain('Local/MENS: ∞');
      expect(screen.getByTestId('free-pool-route-explain').textContent).toContain('ollama/* (local)');
    });
  });

  it('refuses paid route when UsageTracker reports free pool empty and no local pool', async () => {
    mockGetFreePoolBudgets.mockResolvedValue({
      source: 'usage_tracker',
      freeOnlyRefusesPaid: true,
      pools: [
        {
          provider: 'openrouter',
          model: ':free',
          label: 'OpenRouter :free',
          tier: 'free',
          callsUsed: 50,
          dailyLimit: 50,
          remaining: 0,
          unlimited: false,
          costToday: 0,
          rateLimited: true,
        },
        {
          provider: 'openai',
          model: '*',
          label: 'openai',
          tier: 'cloud',
          callsUsed: 1,
          dailyLimit: 100,
          remaining: 99,
          unlimited: false,
          costToday: 0.02,
          rateLimited: false,
        },
      ],
    });
    render(<FreePoolRiskStrip liveExplain initialCost="free_only" />);
    await waitFor(() => {
      expect(screen.getByTestId('free-pool-route-explain').textContent).toMatch(/refuses paid/i);
    });
  });
});
