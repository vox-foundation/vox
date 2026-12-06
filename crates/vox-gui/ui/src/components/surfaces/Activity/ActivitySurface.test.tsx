import { render, screen, act, waitFor } from '@testing-library/react';
import { describe, it, expect, vi, afterEach } from 'vitest';
import { ActivityTimeline, ActivitySurface } from './ActivitySurface';
import * as transport from '../../../transport';
import React from 'react';

describe('ActivityTimeline', () => {
  it('renders rows newest-first with kind + summary', () => {
    render(<ActivityTimeline rows={[
      { id: 2, ts_ms: 2000, agent_id: 'A1', kind: 'TaskCompleted', summary: 'done', detail_json: '{}' },
      { id: 1, ts_ms: 1000, agent_id: 'A1', kind: 'AgentSpawned', summary: 'spawned', detail_json: '{}' },
    ]} />);
    const items = screen.getAllByTestId('activity-row');
    expect(items[0]).toHaveTextContent('TaskCompleted');
    expect(items[1]).toHaveTextContent('AgentSpawned');
  });

  it('folds 3 or more consecutive CostIncurred rows for the same agent', () => {
    render(<ActivityTimeline rows={[
      { id: 4, ts_ms: 4000, agent_id: 'A1', kind: 'TaskCompleted', summary: 'done', detail_json: '{}' },
      { id: 3, ts_ms: 3000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $0.0100 via anthropic/claude-opus', detail_json: '{"CostIncurred": {"cost_usd": 0.01}}' },
      { id: 2, ts_ms: 2000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $0.0200 via anthropic/claude-opus', detail_json: '{"CostIncurred": {"cost_usd": 0.02}}' },
      { id: 1, ts_ms: 1000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $0.0300 via anthropic/claude-opus', detail_json: '{"CostIncurred": {"cost_usd": 0.03}}' },
    ]} />);
    expect(screen.getByText(/spent \$0\.0600/)).toBeInTheDocument();
    expect(screen.getByText(/\(3 calls\)/)).toBeInTheDocument();
    const items = screen.getAllByTestId('activity-row');
    expect(items.length).toBe(2); // 1 TaskCompleted + 1 Folded CostIncurred
  });
});

describe('ActivitySurface', () => {
  afterEach(() => vi.restoreAllMocks());

  it('names both filter selects distinctly, matching their visible labels (a11y)', async () => {
    vi.spyOn(transport, 'activityQuery').mockResolvedValue([]);
    vi.spyOn(transport, 'listenActivityAppended').mockResolvedValue(() => {});
    vi.spyOn(transport, 'listenAgentEvents').mockResolvedValue(() => {});

    render(<ActivitySurface pushToast={vi.fn()} />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.getByRole('combobox', { name: 'Agent' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Event Type' })).toBeInTheDocument();
    expect(screen.getAllByRole('combobox')).toHaveLength(2);
  });

  it('mounts and unmounts without unhandled rejections when listen() rejects', async () => {
    vi.spyOn(transport, 'activityQuery').mockResolvedValue([]);
    vi.spyOn(transport, 'listenActivityAppended').mockRejectedValue(new Error('event bridge unavailable'));
    vi.spyOn(transport, 'listenAgentEvents').mockRejectedValue(new Error('event bridge unavailable'));

    const { unmount } = render(<ActivitySurface pushToast={() => {}} />);
    await waitFor(() => expect(screen.getByText(/agent activity timeline/i)).toBeInTheDocument());
    unmount();
    await new Promise((r) => setTimeout(r, 0));
  });
});
