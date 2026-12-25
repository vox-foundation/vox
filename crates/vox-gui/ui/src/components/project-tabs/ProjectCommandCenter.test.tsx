import React from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  JjWorkspaceSlotDto,
  PitySchedulerStatusDto,
  ProjectCapsuleDto,
} from '../../transport/projectTabsRpc';
import { ProjectTabProvider, useProjectTabs } from './ProjectTabContext';
import { ProjectTabsBar } from './ProjectTabsBar';
import { ProjectCommandCenterPanel } from './ProjectCommandCenterPanel';

const MOCK_CAPSULES: readonly ProjectCapsuleDto[] = [
  {
    project_id: 'proj-alpha',
    slug: 'alpha',
    display_name: 'Alpha Platform',
    priority_tier: 'foreground_interactive',
    repo_bindings: [
      {
        repository_id: 'vox-api',
        root_path: '/repo/vox-api',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/alpha/integration',
      },
      {
        repository_id: 'vox-web',
        root_path: '/repo/vox-web',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/alpha/integration',
      },
    ],
    scoped_instructions: 'Alpha instructions for backend and web.',
    pinned_kb_shards: ['kb:alpha/contract'],
    protected_bookmarks: ['main'],
    created_at_ms: 1,
  },
  {
    project_id: 'proj-beta',
    slug: 'beta',
    display_name: 'Beta Shared',
    priority_tier: 'active_background',
    repo_bindings: [
      {
        repository_id: 'vox-api',
        root_path: '/repo/vox-api',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/beta/integration',
      },
    ],
    scoped_instructions: 'Beta instructions for shared lib.',
    pinned_kb_shards: ['kb:beta/rules'],
    protected_bookmarks: ['main'],
    created_at_ms: 2,
  },
];

const MOCK_WORKSPACES: Record<string, readonly JjWorkspaceSlotDto[]> = {
  'proj-alpha': [
    {
      project_id: 'proj-alpha',
      repository_id: 'vox-api',
      workspace_name: 'ws-alpha-api-s1',
      agent_slot: 's1',
      change_id: 'kqxmtpvz',
      commit_id: 'a1b2c3d4',
      op_id: 'op-alpha-1',
      freshness: 'conflict',
      conflict_count: 1,
      preview_port: 41000,
      target_slot: 'ws-slot-0',
      dag_nodes: [
        {
          change_id: 'kqxmtpvz',
          commit_id: 'a1b2c3d4',
          description: 'Alpha API change',
          bookmarks: ['main'],
          protected_bookmark: true,
          conflict_count: 1,
          conflict_sides: ['left side', 'right side'],
          parent_change_ids: [],
          is_working_copy: true,
        },
      ],
    },
  ],
  'proj-beta': [
    {
      project_id: 'proj-beta',
      repository_id: 'vox-api',
      workspace_name: 'ws-beta-api-s2',
      agent_slot: 's2',
      change_id: 'yzwxuvts',
      commit_id: 'd4c3b2a1',
      op_id: 'op-beta-1',
      freshness: 'fresh',
      conflict_count: 0,
      preview_port: 41010,
      target_slot: 'ws-slot-1',
      dag_nodes: [
        {
          change_id: 'yzwxuvts',
          commit_id: 'd4c3b2a1',
          description: 'Beta shared change',
          bookmarks: [],
          protected_bookmark: false,
          conflict_count: 0,
          conflict_sides: [],
          parent_change_ids: [],
          is_working_copy: true,
        },
      ],
    },
  ],
};

const MOCK_SCHEDULER: PitySchedulerStatusDto = {
  active_local_model: 'qwen3-coder-32b',
  foreground_share_pct: 60,
  entries: [
    {
      task_id: 'task-alpha',
      agent_source: 'ui_tab',
      breakdown: {
        task_id: 'task-alpha',
        project_id: 'proj-alpha',
        tier: 'foreground_interactive',
        base_weight: 100,
        wait_ms: 500,
        grace_remaining_ms: 1500,
        pity_bonus: 0,
        ceiling_remaining_ms: 14500,
        ceiling_override: false,
        affinity_bonus: 25,
        swap_penalty: 0,
        total_score: 125,
        queue_position: 1,
        dispatch_target: 'local_gpu',
      },
    },
  ],
};

const restoreMock = vi.fn().mockResolvedValue({
  repository_id: 'vox-api',
  restored_op_id: 'op-alpha-1',
  change_id: 'kqxmtpvz',
});

vi.mock('../../transport/projectTabsRpc', () => ({
  listProjectCapsules: vi.fn(async () => MOCK_CAPSULES),
  fetchJjWorkspaceStatus: vi.fn(async (projectId?: string) =>
    projectId ? MOCK_WORKSPACES[projectId] ?? [] : [],
  ),
  fetchPitySchedulerStatus: vi.fn(async () => MOCK_SCHEDULER),
  restoreJjCheckpoint: (...args: unknown[]) => restoreMock(...args),
}));

function Harness() {
  const { activeProjectId } = useProjectTabs();
  return (
    <>
      <ProjectTabsBar conflictCounts={{ 'proj-alpha': 1 }} />
      <ProjectCommandCenterPanel activeProjectId={activeProjectId} />
    </>
  );
}

describe('ProjectCommandCenter', () => {
  beforeEach(() => {
    restoreMock.mockClear();
  });

  it('switches scoped instructions, workspaces, and Change IDs atomically across tabs', async () => {
    render(
      <ProjectTabProvider initialProjects={MOCK_CAPSULES} initialActiveProjectId="proj-alpha">
        <Harness />
      </ProjectTabProvider>,
    );

    expect(await screen.findByText('Alpha instructions for backend and web.')).toBeTruthy();
    expect(screen.getAllByText('ws-alpha-api-s1').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByTestId('project-conflict-dot-alpha')).toBeTruthy();
    expect(screen.getByText('1 conflict')).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: /Beta Shared/i }));

    await waitFor(() => {
      expect(screen.getByText('Beta instructions for shared lib.')).toBeTruthy();
    });
    expect(screen.getAllByText('ws-beta-api-s2').length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText('yzwxuvts')).toBeTruthy();
  });

  it('gates op restore behind a confirmation dialog and invokes restoreJjCheckpoint', async () => {
    render(
      <ProjectTabProvider initialProjects={MOCK_CAPSULES} initialActiveProjectId="proj-alpha">
        <Harness />
      </ProjectTabProvider>,
    );

    const restoreBtn = await screen.findByRole('button', { name: /Restore Checkpoint/i });
    fireEvent.click(restoreBtn);
    expect(screen.getByRole('alertdialog', { name: /Confirm restore checkpoint/i })).toBeTruthy();
    expect(restoreMock).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: /Confirm Restore/i }));
    await waitFor(() => {
      expect(restoreMock).toHaveBeenCalledWith('vox-api', 'op-alpha-1');
    });
  });

  it('exposes What & Why tooltip triggers and maintains WCAG 2.5.3 label containment', async () => {
    render(
      <ProjectTabProvider initialProjects={MOCK_CAPSULES} initialActiveProjectId="proj-alpha">
        <Harness />
      </ProjectTabProvider>,
    );

    await screen.findAllByText('ws-alpha-api-s1');
    expect(screen.getByRole('button', { name: 'About Bookmark Firewall' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'About op restore' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'About Pity Timer' })).toBeTruthy();

    // WCAG 2.5.3: any button with an aria-label must include its visible text.
    for (const btn of screen.getAllByRole('button')) {
      const aria = btn.getAttribute('aria-label');
      const visible = (btn.textContent ?? '').trim();
      if (aria && visible) {
        expect(aria.toLowerCase()).toContain(visible.toLowerCase());
      }
    }
  });

  it('hides ProjectTabsBar when no project capsules exist and onNewProject is omitted', () => {
    const { container } = render(
      <ProjectTabProvider initialProjects={[]}>
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );
    expect(container.querySelector('[data-slot="project-tabs-bar"]')).toBeNull();
  });
});
