import { render, screen, act, waitFor, fireEvent } from '@testing-library/react';
import { describe, it, expect, vi, afterEach } from 'vitest';
import { ActivityTimeline, ActivitySurface } from './ActivitySurface';
import { ProjectTabProvider } from '../../project-tabs/ProjectTabContext';
import type { ProjectCapsuleDto } from '../../../transport/projectTabsRpc';
import { navigateToOrchestrationEntity, consumeOrchestrationDeepLink } from '../../../lib/orchestrationDeepLink';
import * as transport from '../../../transport';
import React from 'react';

const PROJECT_A: ProjectCapsuleDto = {
  project_id: 'proj-a',
  slug: 'proj-a',
  display_name: 'Project A',
  priority_tier: 'foreground_interactive',
  repo_bindings: [],
  scoped_instructions: '',
  pinned_kb_shards: [],
  protected_bookmarks: [],
  created_at_ms: 0,
};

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

  it('prefers numeric row.cost_usd over summary strings and avoids fake $0 when missing', () => {
    const { unmount } = render(<ActivityTimeline rows={[
      { id: 3, ts_ms: 3000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $9.9999', cost_usd: 0.01, detail_json: '{}' },
      { id: 2, ts_ms: 2000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $9.9999', cost_usd: 0.02, detail_json: '{}' },
      { id: 1, ts_ms: 1000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $9.9999', cost_usd: 0.03, detail_json: '{}' },
    ]} />);
    expect(screen.getByText(/spent \$0\.0600/)).toBeInTheDocument();
    unmount();

    render(<ActivityTimeline rows={[
      { id: 3, ts_ms: 3000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $1.2345', detail_json: '{}' },
      { id: 2, ts_ms: 2000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $1.2345', detail_json: '{}' },
      { id: 1, ts_ms: 1000, agent_id: 'A1', kind: 'CostIncurred', summary: 'Cost incurred: $1.2345', detail_json: '{}' },
    ]} />);
    expect(screen.getByText(/cost unavailable \(3 calls\)/)).toBeInTheDocument();
    expect(screen.queryByText(/\$0\.0000/)).toBeNull();
  });

  it('renders project/repo/task badges and deep-links task button', () => {
    render(<ActivityTimeline rows={[
      {
        id: 10,
        ts_ms: 5000,
        agent_id: 'agent-1',
        session_id: 'sess-1',
        project_id: 'proj-a',
        repository_id: 'repo-main',
        task_id: 'task-99',
        kind: 'TaskStarted',
        summary: 'started task',
        detail_json: '{}',
      },
    ]} />);
    expect(screen.getByTestId('activity-project-badge').textContent).toContain('proj-a');
    expect(screen.getByTestId('activity-repo-badge').textContent).toContain('repo-main');
    fireEvent.click(screen.getByTestId('activity-task-link'));
    expect(consumeOrchestrationDeepLink('task')).toEqual({
      kind: 'task',
      entityId: 'task-99',
      projectId: 'proj-a',
      repositoryId: 'repo-main',
      sessionId: 'sess-1',
    });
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

  it('filters rows when toggling Active Project vs All Projects and consumes activity deep link', async () => {
    vi.spyOn(transport, 'activityQuery').mockResolvedValue([
      {
        id: 1,
        ts_ms: 1000,
        project_id: 'proj-a',
        repository_id: 'repo-a',
        kind: 'TaskStarted',
        summary: 'alpha event',
        detail_json: '{}',
      },
      {
        id: 2,
        ts_ms: 2000,
        project_id: 'proj-b',
        repository_id: 'repo-b',
        kind: 'TaskCompleted',
        summary: 'beta event',
        detail_json: '{}',
      },
    ] as any);
    vi.spyOn(transport, 'listenActivityAppended').mockResolvedValue(() => {});
    vi.spyOn(transport, 'listenAgentEvents').mockResolvedValue(() => {});

    navigateToOrchestrationEntity({ kind: 'activity', entityId: '2', projectId: 'proj-b' });

    render(
      <ProjectTabProvider initialProjects={[PROJECT_A]} initialActiveProjectId="proj-a">
        <ActivitySurface pushToast={vi.fn()} />
      </ProjectTabProvider>,
    );

    await waitFor(() => {
      expect(screen.getByText('alpha event')).toBeInTheDocument();
      expect(screen.getByText('beta event')).toBeInTheDocument();
    });
    expect(screen.getByText('beta event').closest('[data-testid="activity-row"]')?.getAttribute('data-highlighted')).toBe('true');

    fireEvent.click(screen.getByRole('button', { name: 'Active Project' }));
    await waitFor(() => {
      expect(screen.getByText('alpha event')).toBeInTheDocument();
      expect(screen.queryByText('beta event')).toBeNull();
    });

    fireEvent.click(screen.getByRole('button', { name: 'All Projects' }));
    await waitFor(() => {
      expect(screen.getByText('beta event')).toBeInTheDocument();
    });
  });
});
