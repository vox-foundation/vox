import React from 'react';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ParallelBatchConfirm } from './ParallelBatchConfirm';

const mockHopperSubmit = vi.fn(async () => ({ id: 't1' }));
const mockProvision = vi.fn(async (children: { name: string; worktreePath: string; branch: string }[]) =>
  children.map((c) => ({ ...c, created: true, status: 'created' })),
);

vi.mock('../../../transport', () => ({
  hopperSubmit: (...args: unknown[]) => mockHopperSubmit(...(args as [])),
  provisionParallelWorktrees: (...args: unknown[]) => mockProvision(...(args as [any])),
}));

const kids = [
  { name: 'a', prompt: 'do a', worktreePath: '/tmp/a', branch: 'b-a' },
  { name: 'b', prompt: 'do b', worktreePath: '/tmp/b', branch: 'b-b' },
];

describe('ParallelBatchConfirm', () => {
  beforeEach(() => {
    mockHopperSubmit.mockReset();
    mockHopperSubmit.mockResolvedValue({ id: 't1' });
    mockProvision.mockReset();
    mockProvision.mockImplementation(async (children) =>
      children.map((c) => ({ ...c, created: true, status: 'created' })),
    );
  });

  it('provisions isolated worktrees before launching batch and shows lifecycle', async () => {
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    await waitFor(() => {
      expect(mockProvision).toHaveBeenCalledTimes(1);
      expect(onLaunch).toHaveBeenCalled();
      expect(mockHopperSubmit).toHaveBeenCalledTimes(2);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/succeeded/);
    });
    expect(mockProvision.mock.invocationCallOrder[0]).toBeLessThan(
      mockHopperSubmit.mock.invocationCallOrder[0],
    );
  });

  it('aborts launch and shows error when worktree provisioning fails', async () => {
    mockProvision.mockRejectedValue(new Error('git worktree add failed'));
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    await waitFor(() => {
      expect(screen.getByTestId('parallel-batch-error').textContent).toMatch(/git worktree add failed/);
    });
    expect(onLaunch).not.toHaveBeenCalled();
    expect(mockHopperSubmit).not.toHaveBeenCalled();
  });

  it('blocks launch on shared worktree', () => {
    render(
      <ParallelBatchConfirm
        initialChildren={[
          { name: 'a', prompt: 'x', worktreePath: '/tmp/same', branch: 'b-a' },
          { name: 'b', prompt: 'y', worktreePath: '/tmp/same', branch: 'b-b' },
        ]}
      />,
    );
    expect(screen.getByTestId('parallel-batch-isolation-warn')).toBeTruthy();
    expect(screen.getByTestId('parallel-batch-launch')).toBeDisabled();
  });
});
