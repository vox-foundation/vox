import React from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectCapsuleDto } from '../../transport/projectTabsRpc';
import { ProjectTabProvider } from './ProjectTabContext';
import { ProjectTabsBar } from './ProjectTabsBar';

const mockUpsertProjectCapsule = vi.hoisted(() =>
  vi.fn<(capsule: Omit<ProjectCapsuleDto, 'preview_reason'>) => Promise<ProjectCapsuleDto>>(),
);

vi.mock('../../transport/projectTabsRpc', async () => {
  const actual = await vi.importActual<typeof import('../../transport/projectTabsRpc')>(
    '../../transport/projectTabsRpc',
  );
  return {
    ...actual,
    upsertProjectCapsule: mockUpsertProjectCapsule,
  };
});

const SAMPLE_CAPSULES: readonly ProjectCapsuleDto[] = [
  {
    project_id: 'proj-alpha',
    slug: 'alpha',
    display_name: 'Alpha Platform',
    priority_tier: 'foreground_interactive',
    repo_bindings: [
      {
        repository_id: 'vox-api',
        root_path: '/workspace/vox-api',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/alpha/integration',
      },
    ],
    scoped_instructions: 'Alpha rules.',
    pinned_kb_shards: [],
    protected_bookmarks: ['main'],
    created_at_ms: 1,
  },
  {
    project_id: 'proj-beta',
    slug: 'beta',
    display_name: 'Beta Archived',
    priority_tier: 'active_background',
    repo_bindings: [
      {
        repository_id: 'vox-web',
        root_path: '/workspace/vox-web',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/beta/integration',
      },
    ],
    scoped_instructions: 'Beta rules.',
    pinned_kb_shards: [],
    protected_bookmarks: ['main'],
    created_at_ms: 2,
    archived: true,
  },
];

describe('ProjectTabsBar', () => {
  beforeEach(() => {
    mockUpsertProjectCapsule.mockReset();
    mockUpsertProjectCapsule.mockImplementation(async (payload) => ({ ...payload }));
  });

  it('renders only role="tab" children inside role="tablist" and places settings gear outside', () => {
    render(
      <ProjectTabProvider initialProjects={[SAMPLE_CAPSULES[0]]} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    const tablist = screen.getByRole('tablist', { name: 'Project tabs' });
    const tab = screen.getByRole('tab', { name: /Alpha Platform/i });
    const gear = screen.getByRole('button', { name: 'Configure Alpha Platform' });

    expect(tablist.children.length).toBeGreaterThan(0);
    for (const child of Array.from(tablist.children)) {
      expect(child.getAttribute('role')).toBe('tab');
    }
    expect(tablist.contains(gear)).toBe(false);
    expect(tab.contains(gear)).toBe(false);

    fireEvent.click(gear);
    expect(screen.getByRole('region', { name: 'Alpha Platform settings' })).toBeTruthy();
  });

  it('rejects creating a project with a duplicate slug (including archived projects)', async () => {
    render(
      <ProjectTabProvider initialProjects={SAMPLE_CAPSULES} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: 'New Project' }));

    fireEvent.change(screen.getByLabelText('Slug'), { target: { value: 'beta' } });
    fireEvent.change(screen.getByLabelText('Display name'), { target: { value: 'Beta Again' } });
    fireEvent.change(screen.getByLabelText('Repository path'), {
      target: { value: '/workspace/beta-again' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create Project' }));

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toMatch(/already exists/i);
    expect(mockUpsertProjectCapsule).not.toHaveBeenCalled();
  });

  it('moves keyboard focus between role="tab" buttons with arrow keys', () => {
    render(
      <ProjectTabProvider
        initialProjects={[
          SAMPLE_CAPSULES[0],
          { ...SAMPLE_CAPSULES[1], archived: false },
        ]}
        initialActiveProjectId="proj-alpha"
      >
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    const alphaTab = screen.getByRole('tab', { name: /Alpha Platform/i });
    const betaTab = screen.getByRole('tab', { name: /Beta Archived/i });
    alphaTab.focus();
    fireEvent.keyDown(alphaTab, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(betaTab);
  });

  it('creates a new project capsule from the inline New Project popover', async () => {
    render(
      <ProjectTabProvider initialProjects={[SAMPLE_CAPSULES[0]]} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: 'New Project' }));

    fireEvent.change(screen.getByLabelText('Slug'), { target: { value: 'gamma-svc' } });
    fireEvent.change(screen.getByLabelText('Display name'), { target: { value: 'Gamma Service' } });
    fireEvent.change(screen.getByLabelText('Repository path'), {
      target: { value: '/workspace/gamma' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create Project' }));

    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(1);
    });
    expect(mockUpsertProjectCapsule.mock.calls[0]?.[0]).toMatchObject({
      project_id: 'proj-gamma-svc',
      slug: 'gamma-svc',
      display_name: 'Gamma Service',
      priority_tier: 'foreground_interactive',
    });

    expect(await screen.findByRole('tab', { name: /Gamma Service/i })).toBeTruthy();
  });

  it('uses external onNewProject handler when provided', () => {
    const onNewProject = vi.fn();
    render(
      <ProjectTabProvider initialProjects={[SAMPLE_CAPSULES[0]]} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar onNewProject={onNewProject} />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: 'New Project' }));
    expect(onNewProject).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('form', { name: 'Create project' })).toBeNull();
  });

  it('shows Archived (N) toggle and reveals archived tabs when toggled', () => {
    render(
      <ProjectTabProvider initialProjects={SAMPLE_CAPSULES} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    expect(screen.queryByRole('tab', { name: /Beta Archived/i })).toBeNull();
    const toggle = screen.getByRole('button', { name: 'Archived (1)' });
    expect(toggle.getAttribute('aria-pressed')).toBe('false');

    fireEvent.click(toggle);
    expect(toggle.getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('tab', { name: /Beta Archived/i })).toBeTruthy();

    fireEvent.click(toggle);
    expect(screen.queryByRole('tab', { name: /Beta Archived/i })).toBeNull();
  });

  it('uses text-[11px] or larger for tab badges', () => {
    const { container } = render(
      <ProjectTabProvider initialProjects={[SAMPLE_CAPSULES[0]]} initialActiveProjectId="proj-alpha">
        <ProjectTabsBar />
      </ProjectTabProvider>,
    );

    expect(container.querySelector('.text-\\[10px\\]')).toBeNull();
  });
});
