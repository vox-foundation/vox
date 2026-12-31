import React from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { ParallelBatchConfirm } from './ParallelBatchConfirm';
import { voxTransport } from '../../../transport';

vi.mock('../../../transport', () => ({
  voxTransport: {
    invokeMcpTool: vi.fn(),
  },
}));

const invokeMock = vi.mocked(voxTransport.invokeMcpTool);

const kids = [
  { name: 'a', prompt: 'do a', worktreePath: '/tmp/a', branch: 'b-a' },
  { name: 'b', prompt: 'do b', worktreePath: '/tmp/b', branch: 'b-b' },
];

describe('ParallelBatchConfirm', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('launches isolated batch via vox_subagent_batch_spawn and shows running lifecycle', async () => {
    invokeMock.mockResolvedValue({ is_error: false, result: { success: true, data: { children: [] } } });
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith('vox_subagent_batch_spawn', {
        children: [
          { name: 'a', prompt: 'do a', worktree_path: '/tmp/a', branch: 'b-a' },
          { name: 'b', prompt: 'do b', worktree_path: '/tmp/b', branch: 'b-b' },
        ],
        project_id: undefined,
        repository_id: undefined,
      });
      expect(onLaunch).toHaveBeenCalledWith(kids);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/a: running/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/b: running/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).not.toMatch(/succeeded/);
    });
  });

  it('marks children failed and displays error when vox_subagent_batch_spawn rejects', async () => {
    invokeMock.mockRejectedValue(new Error('READ_ONLY_REPO: denied'));
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    await waitFor(() => {
      expect(screen.getByTestId('parallel-batch-error').textContent).toMatch(/READ_ONLY_REPO/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/a: failed/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/b: failed/);
      expect(onLaunch).not.toHaveBeenCalled();
    });
  });

  it('marks children failed when vox_subagent_batch_spawn returns is_error envelope', async () => {
    invokeMock.mockResolvedValue({ is_error: true, result: 'non-git repo' });
    const onLaunch = vi.fn();
    render(<ParallelBatchConfirm initialChildren={kids} onLaunch={onLaunch} />);
    fireEvent.click(screen.getByTestId('parallel-batch-launch'));
    await waitFor(() => {
      expect(screen.getByTestId('parallel-batch-error').textContent).toMatch(/non-git repo/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/a: failed/);
      expect(screen.getByTestId('parallel-batch-lifecycle').textContent).toMatch(/b: failed/);
      expect(onLaunch).not.toHaveBeenCalled();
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
