import React from 'react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import { TaskCockpit } from './TaskCockpit';
import { __resetTaskLedgerForTests } from '../../../lib/taskLedgerSync';
import { applyHumanStickyEdit, mergeAgentPlanNodes } from '../../../lib/taskStickyMerge';

vi.mock('../../../transport', () => ({
  updatePlanNode: vi.fn(async () => undefined),
  insertPlanNode: vi.fn(async () => undefined),
  approvePlanNodes: vi.fn(async () => undefined),
  hopperMarkDone: vi.fn(async () => undefined),
  hopperCancel: vi.fn(async () => undefined),
  hopperSubmit: vi.fn(async () => undefined),
  provisionParallelWorktrees: vi.fn(async (children: any[]) =>
    children.map((c) => ({ ...c, created: true, status: 'created' })),
  ),
}));

describe('TaskCockpit', () => {
  beforeEach(() => {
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

  it('pin and split controls are present (TASK-02/04)', () => {
    render(
      <TaskCockpit
        planSessionId="s1"
        planVersion={1}
        nodes={[{ node_id: 't1', description: 'Do work', status: 'pending' }]}
      />,
    );
    expect(screen.getByTestId('task-cockpit-pin-t1')).toBeTruthy();
    fireEvent.click(screen.getByTestId('task-cockpit-split-t1'));
    // split records sticky part B — count may stay 1 in PlanPanel until parent re-feeds nodes;
    // pin button still present
    expect(screen.getByTestId('task-cockpit-pin-t1')).toBeTruthy();
  });

  it('opens ParallelBatchConfirm from Run parallel and disables it under Force serial', () => {
    render(
      <TaskCockpit
        planSessionId="s1"
        planVersion={1}
        nodes={[
          { node_id: 't1', description: 'Check backend', status: 'pending' },
          { node_id: 't2', description: 'Check UI', status: 'pending' },
        ]}
      />,
    );
    const runBtn = screen.getByTestId('task-cockpit-run-parallel') as HTMLButtonElement;
    expect(runBtn.disabled).toBe(false);
    fireEvent.click(runBtn);
    expect(screen.getByTestId('parallel-batch-confirm')).toBeTruthy();

    fireEvent.click(screen.getByTestId('task-cockpit-force-serial'));
    expect(runBtn.disabled).toBe(true);
    expect(screen.queryByTestId('parallel-batch-confirm')).toBeNull();
  });
});
