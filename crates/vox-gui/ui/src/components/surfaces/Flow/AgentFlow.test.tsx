import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, fireEvent, waitFor, cleanup } from '@testing-library/react';
import React from 'react';
import { AgentFlow } from './AgentFlow';
import { ProjectTabProvider } from '../../project-tabs/ProjectTabContext';
import { navigateToOrchestrationEntity } from '../../../lib/orchestrationDeepLink';
import { voxTransport } from '../../../transport';
import type { ProjectCapsuleDto } from '../../../transport/projectTabsRpc';
import type { Agent } from '../../../types/dashboard';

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

const base = {
  id: 'a1',
  codename: 'Falcon',
  phase: 'Executing',
  task: 'compile',
  progress: 0.5,
  cost: 1,
  budget: 5,
  eta: '2m',
  skill: 'compiler',
} as Agent;

const agents: Agent[] = [base];

describe('AgentFlow (Mode 1 Concilium Swimlanes Consolidation)', () => {
  beforeEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('renders nodes as keyboard-operable buttons', () => {
    render(<AgentFlow agents={agents} />);
    const nodes = screen.getAllByRole('button');
    expect(nodes.length).toBeGreaterThan(0);
    for (const n of nodes) {
      expect(n.getAttribute('tabindex')).toBe('0');
    }
  });

  it('selects a node via keyboard (Enter)', () => {
    const onSelect = vi.fn();
    render(<AgentFlow agents={agents} onSelect={onSelect} />);
    const node = screen.getByRole('button', { name: /Falcon/i });
    fireEvent.keyDown(node, { key: 'Enter' });
    expect(onSelect).toHaveBeenCalledWith('a1');
  });

  it('exposes the inspector progress as a progressbar', () => {
    render(<AgentFlow agents={agents} selectedId="a1" />);
    const bar = screen.getByRole('progressbar', { name: /progress/i });
    expect(bar.getAttribute('aria-valuenow')).toBe('50');
  });

  it('omits the progressbar when progress is null', () => {
    render(<AgentFlow agents={[{ ...base, progress: null, budget: 5 }]} selectedId="a1" />);
    expect(screen.queryByRole('progressbar')).toBeNull();
    expect(screen.getByTestId('agent-inspector-progress')).toHaveTextContent('…');
  });

  it('renders the inspector without crashing when budget is null (chat-category tasks have no budget)', () => {
    const noBudgetAgents: Agent[] = [{ ...agents[0]!, budget: null }];
    render(<AgentFlow agents={noBudgetAgents} selectedId="a1" />);
    expect(screen.getByText('—')).toBeInTheDocument();
  });

  it('allows the header title to shrink and the legend row to wrap on narrow panels', () => {
    render(<AgentFlow agents={agents} />);
    const heading = screen.getByText(/Agent topology/i);
    const titleContainer = heading.parentElement?.parentElement;
    expect(titleContainer?.className).toContain('min-w-0');

    const legend = screen.getByText('Planning').closest('div');
    expect(legend?.className).toContain('flex-wrap');
  });

  it('renders flow-scope-badge only when an active project/repo context is present', () => {
    const { unmount } = render(<AgentFlow agents={agents} />);
    expect(screen.queryByTestId('flow-scope-badge')).toBeNull();
    unmount();

    render(
      <ProjectTabProvider initialProjects={[PROJECT_CAPSULE]} initialActiveProjectId="proj-1">
        <AgentFlow agents={agents} />
      </ProjectTabProvider>,
    );
    const badge = screen.getByTestId('flow-scope-badge');
    expect(badge.textContent).toContain('Vox Core');
    expect(badge.textContent).toContain('repo-main');
  });

  it('loads typed workflows scoped by project/repo, inspects steps, signals, and drains', async () => {
    const mcpSpy = vi.spyOn(voxTransport, 'invokeMcpTool').mockImplementation(async (tool, args) => {
      if (tool === 'vox_workflow_list') {
        return {
          is_error: false,
          result: {
            data: {
              scope: 'workspace',
              runs: [
                {
                  run_id: 'wf-abc123',
                  workflow_name: 'Nightly Verify',
                  status: 'running',
                  completed_steps: 1,
                  planned_steps: 2,
                },
              ],
            },
          },
        };
      }
      if (tool === 'vox_workflow_inspect') {
        return {
          is_error: false,
          result: {
            data: {
              run_id: String(args?.run_id ?? 'wf-abc123'),
              workflow_name: 'Nightly Verify',
              status: 'running',
              steps: [
                { activity_id: 's1', activity_name: 'build', status: 'completed', duration_ms: 150 },
                { activity_id: 's2', activity_name: 'test', status: 'running' },
              ],
            },
          },
        };
      }
      if (tool === 'vox_workflow_signal') {
        return { is_error: false, result: { data: { recorded: true } } };
      }
      if (tool === 'vox_workflow_drain') {
        return { is_error: false, result: { data: { draining: true } } };
      }
      return { is_error: false, result: null };
    });

    render(
      <ProjectTabProvider initialProjects={[PROJECT_CAPSULE]} initialActiveProjectId="proj-1">
        <AgentFlow agents={agents} />
      </ProjectTabProvider>,
    );
    expect(mcpSpy).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId('flow-tab-workflows'));
    await waitFor(() => {
      expect(screen.getByTestId('workflow-list-row').textContent).toContain('Nightly Verify');
    });
    expect(mcpSpy).toHaveBeenCalledWith('vox_workflow_list', {
      project_id: 'proj-1',
      repository_id: 'repo-main',
    });

    fireEvent.click(screen.getByRole('button', { name: /Nightly Verify/i }));
    await waitFor(() => {
      expect(screen.getByTestId('workflow-step-inspector').textContent).toContain('1. build');
    });
    expect(mcpSpy).toHaveBeenCalledWith('vox_workflow_inspect', {
      run_id: 'wf-abc123',
      project_id: 'proj-1',
      repository_id: 'repo-main',
    });

    fireEvent.change(screen.getByLabelText('Workflow signal name'), { target: { value: 'resume' } });
    fireEvent.click(screen.getByRole('button', { name: 'Send Signal' }));
    await waitFor(() => {
      expect(mcpSpy).toHaveBeenCalledWith('vox_workflow_signal', {
        run_id: 'wf-abc123',
        signal_key: 'resume',
        project_id: 'proj-1',
        repository_id: 'repo-main',
      });
    });

    fireEvent.click(screen.getByRole('button', { name: 'Drain' }));
    await waitFor(() => {
      expect(mcpSpy).toHaveBeenCalledWith('vox_workflow_drain', {
        target: 'wf-abc123',
        project_id: 'proj-1',
        repository_id: 'repo-main',
      });
    });

    fireEvent.click(screen.getByTestId('flow-tab-swimlanes'));
    fireEvent.click(screen.getByTestId('flow-tab-workflows'));
    expect(mcpSpy.mock.calls.filter(([tool]) => tool === 'vox_workflow_list')).toHaveLength(1);
  });

  it('surfaces real RPC errors and rejections, and consumes workflow deep links', async () => {
    const mcpSpy = vi.spyOn(voxTransport, 'invokeMcpTool').mockResolvedValueOnce({
      is_error: true,
      result: { error: 'workflow ledger unavailable' },
    });
    const { unmount } = render(<AgentFlow agents={agents} />);
    fireEvent.click(screen.getByTestId('flow-tab-workflows'));
    await waitFor(() => {
      const err = screen.getByTestId('durable-workflows-error');
      expect(err.getAttribute('role')).toBe('alert');
      expect(err.textContent).toContain('workflow ledger unavailable');
    });
    unmount();

    mcpSpy.mockImplementation(async (tool) => {
      if (tool === 'vox_workflow_list') throw new Error('daemon unreachable');
      return {
        is_error: false,
        result: { data: { workflow_id: 'wf-deep', status: 'idle', steps: [] } },
      };
    });
    navigateToOrchestrationEntity({ kind: 'workflow', entityId: 'wf-deep' });
    render(<AgentFlow agents={agents} />);
    await waitFor(() => {
      expect(screen.getByTestId('durable-workflows-error').textContent).toContain('daemon unreachable');
      expect(screen.getByTestId('workflow-step-inspector').textContent).toContain('wf-deep');
    });
  });
});
