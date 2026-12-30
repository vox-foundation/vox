import React from 'react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { TaskCockpit } from './TaskCockpit';
import { __resetTaskLedgerForTests } from '../../../lib/taskLedgerSync';
import { applyHumanStickyEdit, mergeAgentPlanNodes } from '../../../lib/taskStickyMerge';
import { hopperRename, hopperSubmit, insertPlanNode, updatePlanNode } from '../../../transport';

vi.mock('../../../transport', () => ({
  updatePlanNode: vi.fn(async () => undefined),
  insertPlanNode: vi.fn(async () => undefined),
  setPlanNodeStatus: vi.fn(async () => undefined),
  deletePlanNode: vi.fn(async () => true),
  approvePlanNodes: vi.fn(async () => undefined),
  hopperMarkDone: vi.fn(async () => undefined),
  hopperReopen: vi.fn(async () => undefined),
  hopperRename: vi.fn(async () => undefined),
  hopperCancel: vi.fn(async () => undefined),
  hopperSubmit: vi.fn(async () => ({
    item_id: 'h-split-1',
    intent: 'Split work (part B)',
    priority: 1,
    state: 'inbox',
    task_id: 9,
  })),
}));

describe('TaskCockpit', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    __resetTaskLedgerForTests();
  });

  it('always shows task list chrome when empty (TASK-01)', () => {
    render(
      <TaskCockpit planSessionId={null} planVersion={null} nodes={[]} alwaysOn />,
    );
    expect(screen.getByTestId('task-cockpit')).toBeTruthy();
    expect(screen.getByTestId('task-cockpit-empty-hint')).toBeTruthy();
    expect(screen.getByText('Task list')).toBeTruthy();
  });

  it('keeps human title after simulated agent replan merge (TASK-03/05)', () => {
    let reg = applyHumanStickyEdit({}, 'a', { title: 'Human sticky' });
    const agentReplan = [
      { node_id: 'a', description: 'Agent wants this', status: 'pending' as const },
    ];
    const merged = mergeAgentPlanNodes(agentReplan, reg);
    render(
      <TaskCockpit
        planSessionId="s1"
        planVersion={1}
        nodes={merged}
        stickyRegistry={reg}
        onStickyRegistryChange={(n) => {
          reg = n;
        }}
      />,
    );
    expect(screen.getByDisplayValue('Human sticky')).toBeTruthy();
  });

  it('pin and split controls persist split sibling to plan store when planSessionId is set (TASK-02/04)', async () => {
    render(
      <TaskCockpit
        planSessionId="s1"
        planVersion={2}
        nodes={[{ node_id: 't1', description: 'Do work', status: 'pending' }]}
      />,
    );
    expect(screen.getByTestId('task-cockpit-pin-t1')).toBeTruthy();
    fireEvent.click(screen.getByTestId('task-cockpit-split-t1'));
    await waitFor(() => {
      expect(updatePlanNode).toHaveBeenCalledWith('s1', 2, 't1', 'Do work (part A)');
      expect(insertPlanNode).toHaveBeenCalledWith(
        's1',
        2,
        expect.stringMatching(/^t1-split-/),
        'Do work (part B)',
        [],
      );
    });
    expect(screen.getByTestId('task-cockpit-pin-t1')).toBeTruthy();
  });

  it('persists split sibling and part A rename to hopper store with sessionId, guards double-click, and shows error on failure', async () => {
    let resolveSplit!: (v: unknown) => void;
    vi.mocked(hopperSubmit).mockImplementationOnce(
      () => new Promise((res) => { resolveSplit = res; }) as any,
    );
    render(
      <TaskCockpit
        planSessionId={null}
        planVersion={null}
        sessionId="chat-1"
        nodes={[{ node_id: 't1', description: 'Solo work', status: 'pending' }]}
      />,
    );
    fireEvent.click(screen.getByTestId('task-cockpit-split-t1'));
    fireEvent.click(screen.getByTestId('task-cockpit-split-t1'));
    expect(hopperSubmit).toHaveBeenCalledTimes(1);
    expect(hopperSubmit).toHaveBeenCalledWith('Solo work (part B)', [], 'chat-1');
    resolveSplit({
      item_id: 'h-split-1',
      intent: 'Solo work (part B)',
      priority: 1,
      state: 'inbox',
      task_id: 9,
    });
    await waitFor(() => {
      expect(hopperRename).toHaveBeenCalledWith('t1', 'Solo work (part A)');
    });

    vi.mocked(hopperSubmit).mockRejectedValueOnce(new Error('split failed'));
    fireEvent.click(screen.getByTestId('task-cockpit-split-t1'));
    await waitFor(() => {
      expect(screen.getByTestId('task-cockpit-error')).toHaveTextContent(/split failed/i);
    });
  });
});
