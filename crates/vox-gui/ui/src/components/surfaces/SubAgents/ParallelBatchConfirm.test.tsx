import React from 'react';
import { describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ParallelBatchConfirm } from './ParallelBatchConfirm';

vi.mock('../../../transport', () => ({
  hopperSubmit: vi.fn(async () => ({ id: 't1' })),
}));

const kids = [
  { name: 'a', prompt: 'do a', worktreePath: '/tmp/a', branch: 'b-a' },
  { name: 'b', prompt: 'do b', worktreePath: '/tmp/b', branch: 'b-b' },
];

describe('ParallelBatchConfirm', () => {
  it('launches isolated batch and shows lifecycle', async () => {
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    expect(onLaunch).toHaveBeenCalled();
    expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/running|succeeded/);
    await waitFor(() => {
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/succeeded/);
    });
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
