import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, cleanup, waitFor, fireEvent } from '@testing-library/react';
import React from 'react';
import { ProjectTabProvider } from '../../project-tabs/ProjectTabContext';
import type { ProjectCapsuleDto } from '../../../transport/projectTabsRpc';

const RUNS = [
  {
    run_id: 'r1',
    workflow_name: 'build',
    status: 'failed',
    planned_steps: 4,
    completed_steps: 3,
    updated_at_ms: 0,
    last_error: 'step 4 timed out',
    command: 'vox build --release',
    model: 'gemini-3-pro',
    cost_usd: 0.0123,
  },
  {
    run_id: 'r2',
    workflow_name: 'verify',
    status: 'done',
    planned_steps: 2,
    completed_steps: 2,
    updated_at_ms: 1000,
    last_error: null,
    command: 'vox check',
    model: 'gemini-3-flash',
    cost_usd: 0.0021,
  },
];

const PROJECT_CAPSULE: ProjectCapsuleDto = {
  project_id: 'proj-1',
  slug: 'vox-core',
  display_name: 'Vox Core',
  priority_tier: 'foreground_interactive',
  repo_bindings: [
    {
      repository_id: 'repo-main',
      root_path: '/tmp/vox',
      access_mode: 'workspace_isolated',
      integration_bookmark: 'main',
    },
  ],
  scoped_instructions: '',
  pinned_kb_shards: [],
  protected_bookmarks: [],
  created_at_ms: 0,
};

const invokeMock = vi.fn((cmd: string, _args?: unknown) => {
  if (cmd === 'get_model_scoreboard') return Promise.resolve([]);
  if (cmd === 'list_gui_runs') return Promise.resolve(RUNS);
  if (cmd === 'get_routing_summary_live') return Promise.resolve({ decision_preview: null });
  if (cmd === 'get_gui_run') return Promise.resolve(RUNS[0]);
  return Promise.resolve(null);
});
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => invokeMock(cmd, args),
}));

import { RunsView } from './RunsView';
import { RUNS_LIST_LIMIT } from '../../../config/constants';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';

describe('RunsView', () => {
  beforeEach(() => {
    cleanup();
    invokeMock.mockClear();
  });

  it('renders the Recent Activity heading', () => {
    render(<RunsView pushToast={vi.fn()} />);
    expect(screen.getByRole('heading', { level: 2, name: 'Recent Activity' })).toBeTruthy();
  });

  it('every button carries an explicit type="button"', async () => {
    render(<RunsView pushToast={vi.fn()} />);
    await waitFor(() => expect(screen.getAllByText('build').length).toBeGreaterThan(0));
    for (const b of screen.getAllByRole('button')) {
      expect(b.getAttribute('type')).toBe('button');
    }
  });

  it('selecting a run marks it with aria-pressed', async () => {
    render(<RunsView pushToast={vi.fn()} />);
    await waitFor(() => expect(screen.getAllByText('build').length).toBeGreaterThan(0));
    const buildBtn = screen.getAllByText('build')[0].closest('button')!;
    const verifyBtn = screen.getAllByText('verify')[0].closest('button')!;
    expect(buildBtn.getAttribute('aria-pressed')).toBe('true');
    expect(verifyBtn.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(verifyBtn);
    await waitFor(() => {
      expect(verifyBtn.getAttribute('aria-pressed')).toBe('true');
      expect(buildBtn.getAttribute('aria-pressed')).toBe('false');
    });
  });

  it('renders RunsView elements utilizing DataTable key fields', async () => {
    render(<RunsView pushToast={vi.fn()} />);
    await waitFor(() => {
      expect(screen.getByText('No model runs tracked yet')).toBeDefined();
    });
  });

  it('renders runs-scope-badge only when an active project/repo context is present', () => {
    const { unmount } = render(<RunsView pushToast={vi.fn()} />);
    expect(screen.queryByTestId('runs-scope-badge')).toBeNull();
    unmount();

    render(
      <ProjectTabProvider initialProjects={[PROJECT_CAPSULE]} initialActiveProjectId="proj-1">
        <RunsView pushToast={vi.fn()} />
      </ProjectTabProvider>,
    );
    const badge = screen.getByTestId('runs-scope-badge');
    expect(badge.textContent).toContain('Vox Core');
    expect(badge.textContent).toContain('repo-main');
  });

  it('shows progress bar, metadata, last_error, timeline empty state, and Retry Failed Run action', async () => {
    render(<RunsView pushToast={vi.fn()} />);
    await waitFor(() => expect(screen.getByTestId('run-detail-panel')).toBeTruthy());

    const bar = screen.getByTestId('run-progress-bar');
    expect(bar.getAttribute('role')).toBe('progressbar');
    expect(bar.getAttribute('aria-valuenow')).toBe('75');
    expect(screen.getByTestId('run-progress-label').textContent).toContain('3/4 steps');
    expect(screen.getByText('vox build --release')).toBeTruthy();
    expect(screen.getByText('gemini-3-pro')).toBeTruthy();
    expect(screen.getByText('$0.0123')).toBeTruthy();
    expect(screen.getByTestId('run-last-error').textContent).toContain('step 4 timed out');
    expect(screen.getByTestId('run-step-timeline').textContent).toContain('No step-by-step timeline records');

    const retryBtn = screen.getByRole('button', { name: 'Retry Failed Run' });
    const cancelBtn = screen.getByRole('button', { name: 'Cancel Run' });
    expect(retryBtn).not.toBeDisabled();
    expect(cancelBtn).toBeDisabled();
    expect(retryBtn.getAttribute('title')).toMatch(/vox_gui_run_retry/i);
    expect(cancelBtn.getAttribute('title')).toMatch(/vox_gui_run_cancel/i);
  });

  it('surfaces an honest error banner when get_gui_run fails', async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === 'get_model_scoreboard') return Promise.resolve([]);
      if (cmd === 'list_gui_runs') return Promise.resolve(RUNS);
      if (cmd === 'get_routing_summary_live') return Promise.resolve({ decision_preview: null });
      if (cmd === 'get_gui_run') return Promise.reject(new Error('journal offline'));
      return Promise.resolve(null);
    });

    render(<RunsView pushToast={vi.fn()} />);
    await waitFor(() => expect(screen.getAllByText('build').length).toBeGreaterThan(0));
    fireEvent.click(screen.getAllByText('build')[0].closest('button')!);

    await waitFor(() => {
      const errBanner = screen.getByTestId('run-detail-error');
      expect(errBanner.getAttribute('role')).toBe('alert');
      expect(errBanner.textContent).toContain('journal offline');
    });
  });

  it('renders step timeline, attribution, and calls cancel/retry RPCs with toast error handling', async () => {
    const runningRun = {
      run_id: 'r-run',
      workflow_name: 'deploy',
      status: 'running',
      planned_steps: 2,
      completed_steps: 1,
      updated_at_ms: 2000,
      project_id: 'proj-1',
      repository_id: 'repo-main',
      task_id: 'task-7',
      steps: [
        { step_id: 's1', index: 0, name: 'compile', status: 'completed', duration_ms: 420 },
        { step_id: 's2', index: 1, name: 'publish', status: 'running' },
      ],
    };
    const failedRun = { ...RUNS[0] };
    invokeMock.mockImplementation((cmd: string, args: any) => {
      if (cmd === 'get_model_scoreboard') return Promise.resolve([]);
      if (cmd === 'list_gui_runs') return Promise.resolve([failedRun, runningRun]);
      if (cmd === 'get_routing_summary_live') return Promise.resolve({ decision_preview: null });
      if (cmd === 'get_gui_run') return Promise.resolve(args?.runId === 'r-run' ? runningRun : failedRun);
      if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_gui_run_cancel') {
        return Promise.resolve({ is_error: false, result: { data: { cancelled: true } } });
      }
      if (cmd === 'invoke_mcp_tool' && args?.tool === 'vox_gui_run_retry') {
        return Promise.resolve({ is_error: true, result: { error: 'retry backend busy' } });
      }
      return Promise.resolve(null);
    });

    const toasts: any[] = [];
    navigateToOrchestrationEntity({ kind: 'run', entityId: 'r-run' });
    render(<RunsView pushToast={(t) => toasts.push(t)} />);

    await waitFor(() => {
      expect(screen.getByTestId('run-step-timeline').textContent).toContain('1. compile');
      expect(screen.getByTestId('run-step-timeline').textContent).toContain('420ms');
      expect(screen.getByTestId('run-task-link').textContent).toContain('task-7');
    });

    fireEvent.click(screen.getByTestId('run-cancel-btn'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'invoke_mcp_tool',
        expect.objectContaining({
          tool: 'vox_gui_run_cancel',
          args: expect.objectContaining({ run_id: 'r-run' }),
        }),
      );
    });

    fireEvent.click(screen.getAllByText('build')[0].closest('button')!);
    await waitFor(() => expect(screen.getByTestId('run-retry-btn')).not.toBeDisabled());
    fireEvent.click(screen.getByTestId('run-retry-btn'));
    await waitFor(() => {
      expect(invokeMock).toHaveBeenCalledWith(
        'invoke_mcp_tool',
        expect.objectContaining({
          tool: 'vox_gui_run_retry',
          args: expect.objectContaining({ run_id: 'r1' }),
        }),
      );
      expect(toasts.some((t) => t.title === 'Retry run failed' && String(t.body).includes('retry backend busy'))).toBe(true);
    });
    const retryCall = invokeMock.mock.calls.find(
      ([cmd, payload]) => cmd === 'invoke_mcp_tool' && payload?.tool === 'vox_gui_run_retry',
    );
    expect(retryCall?.[1]?.args).not.toHaveProperty('repo_id');
    expect(retryCall?.[1]?.args).toHaveProperty('repository_id');
  });

  it('toggles server-side project/repo scoping on list_gui_runs', async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === 'get_model_scoreboard') return Promise.resolve([]);
      if (cmd === 'list_gui_runs') return Promise.resolve(RUNS);
      if (cmd === 'get_routing_summary_live') return Promise.resolve({ decision_preview: null });
      if (cmd === 'get_gui_run') return Promise.resolve(RUNS[0]);
      return Promise.resolve(null);
    });
    render(
      <ProjectTabProvider initialProjects={[PROJECT_CAPSULE]} initialActiveProjectId="proj-1">
        <RunsView pushToast={vi.fn()} />
      </ProjectTabProvider>,
    );
    const toggle = await screen.findByTestId('runs-project-scope-toggle');
    expect(toggle.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(toggle);
    await waitFor(() => {
      expect(toggle.getAttribute('aria-pressed')).toBe('true');
      expect(invokeMock).toHaveBeenCalledWith('list_gui_runs', {
        limit: RUNS_LIST_LIMIT,
        projectId: 'proj-1',
        repositoryId: 'repo-main',
      });
    });
  });
});
