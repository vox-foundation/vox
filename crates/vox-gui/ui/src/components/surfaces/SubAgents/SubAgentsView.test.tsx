import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import React from 'react';
const fetchTreeMock = vi.fn();
const listenActivityMock = vi.fn();
vi.mock('./subAgentClient', () => ({
  fetchTree: (...a: unknown[]) => fetchTreeMock(...a),
  listenActivity: (...a: unknown[]) => listenActivityMock(...a),
}));
import { SubAgentsView } from './SubAgentsView';
import { SubAgentActivityStream } from './SubAgentActivityStream';
import { toFlow } from './SubAgentGraph';
import { useSubAgentStore } from './subAgentStore';
import type { SubAgentNode } from './types';

describe('SubAgentsView (Mode 1 Concilium Consolidation)', () => {
  beforeEach(() => {
    useSubAgentStore.getState().reset();
    fetchTreeMock.mockReset();
    fetchTreeMock.mockResolvedValue([
      {
        windowId: 'w1',
        parentWindowId: null,
        title: 'planner',
        skill: 'plan',
        model: { id: 'sonnet', maxTokens: 200000, toolCapable: true },
        status: 'running',
        usedTokens: 1000,
        depth: 0,
        children: [],
      },
    ]);
    listenActivityMock.mockReset();
    listenActivityMock.mockRejectedValue(new Error('not tauri'));
  });

  it('loads the tree into Concilium swimlanes and selecting a node shows its title and activity stream', async () => {
    const { container } = render(<SubAgentsView pushToast={() => {}} />);
    expect(container.querySelector('[data-slot="concilium-view"]')).not.toBeNull();
    await waitFor(() => expect(screen.getAllByText('planner').length).toBeGreaterThanOrEqual(1));
    fireEvent.click(screen.getAllByText('planner')[0]!);
    await waitFor(() => expect(screen.getByLabelText('activity for w1')).toBeDefined());
    expect(screen.getAllByText('planner').length).toBeGreaterThanOrEqual(2);
    expect(screen.queryByLabelText('committed set for w1')).toBeNull();
  });

  it('does not render the dead overrule control on selection', async () => {
    render(<SubAgentsView pushToast={() => {}} />);
    await waitFor(() => expect(screen.getAllByText('planner').length).toBeGreaterThanOrEqual(1));
    fireEvent.click(screen.getAllByText('planner')[0]!);
    await waitFor(() => expect(screen.getByLabelText('activity for w1')).toBeDefined());
    expect(screen.queryByLabelText('overrule note')).toBeNull();
  });

  it('unlistens immediately when unmounted before listenActivity resolves (leak guard)', async () => {
    const unlisten = vi.fn();
    let resolveListen!: (u: () => void) => void;
    listenActivityMock.mockReset();
    listenActivityMock.mockImplementation(
      () =>
        new Promise<() => void>((res) => {
          resolveListen = res;
        }),
    );
    const { unmount } = render(<SubAgentsView pushToast={() => {}} />);
    unmount();
    resolveListen(unlisten);
    await waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
  });

  it('SubAgentActivityStream renders selected window events and retrieval pulls', () => {
    const s = useSubAgentStore.getState();
    s.pushEvent('w2', { id: 1, timestamp_ms: 1, kind: { type: 'task_started' } });
    s.pushEvent('w2', { id: 2, timestamp_ms: 2, kind: { type: 'context_pull', hash: 'abc', from_window: 'w1' } });
    render(<SubAgentActivityStream windowId="w2" />);
    expect(screen.getByText('task_started')).toBeInTheDocument();
    expect(screen.getByText(/pulled abc from w1/i)).toBeInTheDocument();
  });

  it('SubAgentGraph.toFlow produces a node per window and an edge per parent link', () => {
    const tree: SubAgentNode[] = [{
      windowId: 'w1', parentWindowId: null, title: 'root', skill: null,
      model: { id: 'm', maxTokens: 1, toolCapable: true }, status: 'running', usedTokens: 0, depth: 0,
      children: [{ windowId: 'w2', parentWindowId: 'w1', title: 'child', skill: null,
        model: { id: 'm', maxTokens: 1, toolCapable: true }, status: 'idle', usedTokens: 0, depth: 1, children: [] }],
    }];
    const { nodes, edges } = toFlow(tree);
    expect(nodes.map((n) => n.id).sort()).toEqual(['w1', 'w2']);
    expect(edges).toEqual([{ id: 'w1-w2', source: 'w1', target: 'w2' }]);
  });
});
