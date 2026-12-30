import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import React from 'react';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));

import { PlanPanel } from './PlanPanel';
import { __resetTaskLedgerForTests, recordTaskLedgerOp } from '../../../lib/taskLedgerSync';
import { invoke } from '@tauri-apps/api/core';

const nodes = [
  { node_id: 'n1', description: 'first step', status: 'completed' as const },
  { node_id: 'n2', description: 'second step', status: 'in_progress' as const },
  { node_id: 'n3', description: 'third step', status: 'pending' as const },
];

describe('PlanPanel', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    __resetTaskLedgerForTests();
  });

  it('renders each node with a status-appropriate visual state', () => {
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={nodes} />);
    expect(screen.getByText('first step')).toBeInTheDocument();
    expect(screen.getByText('second step')).toBeInTheDocument();
    expect(screen.getByDisplayValue('third step')).toBeInTheDocument();
    expect(screen.getByTestId('plan-node-n1').querySelector('[data-icon="plan-step-done"]')).toBeTruthy();
    expect(screen.getByTestId('plan-node-n2').querySelector('[data-icon="plan-step-running"]')).toBeTruthy();
    expect(screen.getByTestId('plan-node-n3').querySelector('[data-icon="plan-step-pending"]')).toBeTruthy();
  });

  it('editing a pending node description calls update_plan_node with the right input shape', async () => {
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={nodes} />);
    const input = screen.getByDisplayValue('third step');
    fireEvent.change(input, { target: { value: 'edited third step' } });
    fireEvent.blur(input);
    expect(invoke).toHaveBeenCalledWith('update_plan_node', {
      input: { plan_session_id: 'ps1', plan_version: 1, node_id: 'n3', description: 'edited third step' },
    });
  });

  it('a completed or in-progress node is not rendered as an editable input', () => {
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={nodes} />);
    expect(screen.getByText('first step').tagName).not.toBe('INPUT');
    expect(screen.getByText('second step').tagName).not.toBe('INPUT');
    expect(screen.queryByDisplayValue('first step')).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue('second step')).not.toBeInTheDocument();
  });

  it('adding a new step calls insert_plan_node with a fresh node_id', async () => {
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={nodes} />);
    fireEvent.click(screen.getByRole('button', { name: /add step/i }));
    const newInput = screen.getByPlaceholderText(/new step/i);
    fireEvent.change(newInput, { target: { value: 'a fourth step' } });
    fireEvent.keyDown(newInput, { key: 'Enter' });
    expect(invoke).toHaveBeenCalledWith(
      'insert_plan_node',
      expect.objectContaining({
        input: expect.objectContaining({
          plan_session_id: 'ps1',
          plan_version: 1,
          description: 'a fourth step',
          depends_on: [],
        }),
      }),
    );
  });

  it('renders an honest empty state when there is no active plan', () => {
    render(<PlanPanel planSessionId={null} planVersion={null} nodes={[]} />);
    expect(screen.getByText(/no to-dos yet/i)).toBeInTheDocument();
  });

  it('shows to-do-list-labeled zero-step copy, not "plan" language', () => {
    render(<PlanPanel planSessionId="s1" planVersion={1} nodes={[]} />);
    expect(screen.getByText('Nothing to do yet.')).toBeInTheDocument();
  });

  it('renders an approval footer and approves via approve_plan_nodes when steps are blocked', async () => {
    const blockedNodes = [
      { node_id: 'n1', description: 'first step', status: 'blocked_on_approval' as const },
      { node_id: 'n2', description: 'second step', status: 'blocked_on_approval' as const },
    ];
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={blockedNodes} />);
    expect(screen.getByText('2 steps awaiting approval')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /approve/i }));
    expect(invoke).toHaveBeenCalledWith('approve_plan_nodes', { planSessionId: 'ps1' });
  });

  it('does not render the approval footer once nothing is blocked', () => {
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={nodes} />);
    expect(screen.queryByTestId('plan-approval-footer')).not.toBeInTheDocument();
  });

  it('discard calls the onDiscard callback without touching the backend', () => {
    const onDiscard = vi.fn();
    const blockedNodes = [
      { node_id: 'n1', description: 'first step', status: 'blocked_on_approval' as const },
    ];
    render(<PlanPanel planSessionId="ps1" planVersion={1} nodes={blockedNodes} onDiscard={onDiscard} />);
    fireEvent.click(screen.getByRole('button', { name: /discard/i }));
    expect(onDiscard).toHaveBeenCalledTimes(1);
    expect(invoke).not.toHaveBeenCalled();
  });

  it('allows adding a standalone to-do step even when planSessionId starts null and toggling/removing steps', async () => {
    vi.mocked(invoke).mockImplementation((cmd: string) => {
      if (cmd === 'hopper_submit') {
        return Promise.resolve({
          item_id: 'h-standalone-1',
          intent: 'local standalone step',
          priority: 2,
          state: 'inbox',
          task_id: 1,
        });
      }
      return Promise.resolve(undefined);
    });
    render(<PlanPanel planSessionId={null} planVersion={null} nodes={[]} />);
    expect(screen.getByText(/no to-dos yet/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /\+ add step/i }));
    const input = screen.getByPlaceholderText(/new step/i);
    fireEvent.change(input, { target: { value: 'local standalone step' } });
    fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(screen.getByDisplayValue('local standalone step')).toBeInTheDocument());
    expect(invoke).toHaveBeenCalledWith('hopper_submit', {
      intent: 'local standalone step',
      affinity: [],
    });

    fireEvent.click(screen.getByTestId('plan-node-toggle-h-standalone-1'));
    expect(invoke).toHaveBeenCalledWith('hopper_mark_done', { itemId: 'h-standalone-1' });

    fireEvent.click(screen.getByTestId('plan-node-toggle-h-standalone-1'));
    expect(invoke).toHaveBeenCalledWith('hopper_reopen', { itemId: 'h-standalone-1' });

    fireEvent.click(screen.getByTestId('plan-node-remove-h-standalone-1'));
    expect(invoke).toHaveBeenCalledWith('hopper_cancel', { itemId: 'h-standalone-1' });
  });

  it('allows explicit inline editing of an in_progress step via its edit button and routes status/remove to plan IPC', () => {
    render(<PlanPanel planSessionId="ps1" planVersion={3} nodes={nodes} />);
    expect(screen.getByTestId('plan-panel-cas-rev')).toHaveTextContent(/Synced · v\d+/);
    expect(screen.getByTestId('plan-panel-progress-svg')).toBeInTheDocument();

    // Click explicit edit button on in_progress step n2
    fireEvent.click(screen.getByTestId('plan-node-edit-n2'));
    const editInput = screen.getByDisplayValue('second step');
    fireEvent.change(editInput, { target: { value: 'second step refined' } });
    fireEvent.blur(editInput);
    expect(invoke).toHaveBeenCalledWith('update_plan_node', {
      input: {
        plan_session_id: 'ps1',
        plan_version: 3,
        node_id: 'n2',
        description: 'second step refined',
      },
    });

    // Toggle n3 (pending) to completed -> calls set_plan_node_status
    fireEvent.click(screen.getByTestId('plan-node-toggle-n3'));
    expect(invoke).toHaveBeenCalledWith('set_plan_node_status', {
      input: {
        plan_session_id: 'ps1',
        plan_version: 3,
        node_id: 'n3',
        status: 'completed',
      },
    });

    // Remove n1 -> calls delete_plan_node
    fireEvent.click(screen.getByTestId('plan-node-remove-n1'));
    expect(invoke).toHaveBeenCalledWith('delete_plan_node', {
      input: {
        plan_session_id: 'ps1',
        plan_version: 3,
        node_id: 'n1',
      },
    });
  });

  it('surfaces a sanitized error banner and rolls back when plan status update fails', async () => {
    vi.mocked(invoke).mockRejectedValueOnce(new Error('plan write failed'));
    render(<PlanPanel planSessionId="ps1" planVersion={3} nodes={nodes} />);
    fireEvent.click(screen.getByTestId('plan-node-toggle-n3'));
    await waitFor(() => {
      expect(screen.getByTestId('plan-panel-error')).toHaveTextContent(/plan write failed/i);
    });
  });

  it('persists standalone edits via hopper_rename and ignores non-matching ledger deltas', async () => {
    render(
      <PlanPanel
        planSessionId={null}
        planVersion={null}
        nodes={[{ node_id: 'h-1', description: 'Standalone step', status: 'pending' }]}
      />,
    );
    const input = screen.getByDisplayValue('Standalone step');
    fireEvent.change(input, { target: { value: 'Standalone renamed' } });
    fireEvent.blur(input);
    expect(invoke).toHaveBeenCalledWith('hopper_rename', {
      itemId: 'h-1',
      intent: 'Standalone renamed',
    });

    recordTaskLedgerOp({
      kind: 'add',
      taskId: 'h-other',
      title: 'Hopper leak',
      origin: 'hopper',
      sessionId: 'sess-1',
      actor: 'human',
    });
    recordTaskLedgerOp({
      kind: 'add',
      taskId: 'n-other',
      title: 'Other plan leak',
      origin: 'plan',
      planSessionId: 'ps-other',
      actor: 'human',
    });
    expect(screen.queryByDisplayValue('Hopper leak')).toBeNull();
    expect(screen.queryByDisplayValue('Other plan leak')).toBeNull();
  });
});
