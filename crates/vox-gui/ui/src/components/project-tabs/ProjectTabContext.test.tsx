import React from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectCapsuleDto } from '../../transport/projectTabsRpc';
import {
  ProjectTabProvider,
  useHasProjectTabProvider,
  useProjectTabs,
} from './ProjectTabContext';

const mockListProjectCapsules = vi.hoisted(() => vi.fn<() => Promise<ProjectCapsuleDto[]>>());

vi.mock('../../transport/projectTabsRpc', async () => {
  const actual = await vi.importActual<typeof import('../../transport/projectTabsRpc')>(
    '../../transport/projectTabsRpc',
  );
  return {
    ...actual,
    listProjectCapsules: mockListProjectCapsules,
  };
});

const SAMPLE_PROJECTS: readonly ProjectCapsuleDto[] = [
  {
    project_id: 'proj-a',
    slug: 'alpha',
    display_name: 'Alpha',
    priority_tier: 'foreground_interactive',
    repo_bindings: [
      {
        repository_id: 'repo-a1',
        root_path: '/repos/a1',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/a/int',
      },
      {
        repository_id: 'repo-a2',
        root_path: '/repos/a2',
        access_mode: 'read_only',
        integration_bookmark: 'proj/a/int',
      },
    ],
    scoped_instructions: '',
    pinned_kb_shards: [],
    protected_bookmarks: [],
    created_at_ms: 1,
  },
  {
    project_id: 'proj-b',
    slug: 'beta',
    display_name: 'Beta',
    priority_tier: 'active_background',
    repo_bindings: [
      {
        repository_id: 'repo-b1',
        root_path: '/repos/b1',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/b/int',
      },
      {
        repository_id: 'repo-b2',
        root_path: '/repos/b2',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/b/int',
      },
    ],
    scoped_instructions: '',
    pinned_kb_shards: [],
    protected_bookmarks: [],
    created_at_ms: 2,
  },
];

function ProviderProbe() {
  const hasProvider = useHasProjectTabProvider();
  const {
    projects,
    archivedProjects,
    showArchived,
    setShowArchived,
    activeProjectId,
    activeProject,
    activeRepoBinding,
    activeRepoIdByProject,
    setActiveProjectId,
    setActiveRepoId,
    upsertLocalCapsule,
    loading,
    refresh,
  } = useProjectTabs();

  return (
    <div>
      <span data-testid="has-provider">{String(hasProvider)}</span>
      <span data-testid="count">{projects.length}</span>
      <span data-testid="archived-count">{archivedProjects.length}</span>
      <span data-testid="show-archived">{String(showArchived)}</span>
      <span data-testid="loading">{String(loading)}</span>
      <span data-testid="active-project">{activeProjectId ?? 'none'}</span>
      <span data-testid="active-project-name">{activeProject?.display_name ?? 'none'}</span>
      <span data-testid="active-tier">{activeProject?.priority_tier ?? 'none'}</span>
      <span data-testid="active-repo">{activeRepoBinding?.repository_id ?? 'none'}</span>
      <span data-testid="repo-map">{JSON.stringify(activeRepoIdByProject)}</span>
      <button type="button" onClick={() => setActiveProjectId('proj-a')}>
        Select A
      </button>
      <button type="button" onClick={() => setActiveProjectId('proj-b')}>
        Select B
      </button>
      <button type="button" onClick={() => setActiveProjectId('proj-unknown')}>
        Select Unknown
      </button>
      <button type="button" onClick={() => void refresh()}>
        Refresh
      </button>
      <button type="button" onClick={() => setActiveRepoId('proj-a', 'repo-a2')}>
        Repo A2
      </button>
      <button type="button" onClick={() => setActiveRepoId('proj-b', 'repo-b2')}>
        Repo B2
      </button>
      <button type="button" onClick={() => setShowArchived(true)}>
        Show Archived
      </button>
      <button type="button" onClick={() => setShowArchived(false)}>
        Hide Archived
      </button>
      <button
        type="button"
        onClick={() => upsertLocalCapsule({ ...SAMPLE_PROJECTS[0], archived: true })}
      >
        Archive A
      </button>
      <button
        type="button"
        onClick={() =>
          upsertLocalCapsule({
            ...SAMPLE_PROJECTS[0],
            project_id: 'proj-c',
            slug: 'gamma',
            display_name: 'Gamma',
          })
        }
      >
        Add Gamma
      </button>
    </div>
  );
}

describe('ProjectTabContext', () => {
  beforeEach(() => {
    mockListProjectCapsules.mockReset();
  });

  it('reports useHasProjectTabProvider accurately inside and outside provider', () => {
    const outside = render(<ProviderProbe />);
    expect(screen.getByTestId('has-provider').textContent).toBe('false');
    outside.unmount();

    render(
      <ProjectTabProvider initialProjects={[]}>
        <ProviderProbe />
      </ProjectTabProvider>,
    );
    expect(screen.getByTestId('has-provider').textContent).toBe('true');
    // Explicit initialProjects={[]} stays untouched (no auto-seed).
    expect(screen.getByTestId('count').textContent).toBe('0');
    expect(mockListProjectCapsules).not.toHaveBeenCalled();
  });

  it('auto-seeds a default editable project tab when listProjectCapsules resolves empty', async () => {
    mockListProjectCapsules.mockResolvedValueOnce([]);

    render(
      <ProjectTabProvider>
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    await waitFor(() => {
      expect(screen.getByTestId('count').textContent).toBe('1');
    });
    expect(screen.getByTestId('active-project').textContent).not.toBe('none');
    expect(screen.getByTestId('active-tier').textContent).toBe('foreground_interactive');
    expect(screen.getByTestId('active-repo').textContent).toBe('none');
  });

  it('isolates activeRepoIdByProject and activeRepoBinding per project', () => {
    render(
      <ProjectTabProvider initialProjects={SAMPLE_PROJECTS} initialActiveProjectId="proj-a">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    expect(screen.getByTestId('active-repo').textContent).toBe('repo-a1');

    fireEvent.click(screen.getByText('Repo A2'));
    expect(screen.getByTestId('active-repo').textContent).toBe('repo-a2');

    fireEvent.click(screen.getByText('Select B'));
    expect(screen.getByTestId('active-repo').textContent).toBe('repo-b1');

    fireEvent.click(screen.getByText('Repo B2'));
    expect(screen.getByTestId('active-repo').textContent).toBe('repo-b2');

    fireEvent.click(screen.getByText('Select A'));
    expect(screen.getByTestId('active-repo').textContent).toBe('repo-a2');
    expect(JSON.parse(screen.getByTestId('repo-map').textContent ?? '{}')).toEqual({
      'proj-a': 'repo-a2',
      'proj-b': 'repo-b2',
    });
  });

  it('does not mask an explicitly selected unknown activeProjectId', () => {
    render(
      <ProjectTabProvider initialProjects={SAMPLE_PROJECTS} initialActiveProjectId="proj-a">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByText('Select Unknown'));
    expect(screen.getByTestId('active-project').textContent).toBe('proj-unknown');
    expect(screen.getByTestId('active-project-name').textContent).toBe('none');
  });

  it('ignores stale refresh responses when a newer refresh supersedes them', async () => {
    let resolveFirst!: (rows: ProjectCapsuleDto[]) => void;
    let resolveSecond!: (rows: ProjectCapsuleDto[]) => void;
    mockListProjectCapsules
      .mockImplementationOnce(
        () => new Promise<ProjectCapsuleDto[]>((resolve) => { resolveFirst = resolve; }),
      )
      .mockImplementationOnce(
        () => new Promise<ProjectCapsuleDto[]>((resolve) => { resolveSecond = resolve; }),
      );

    render(
      <ProjectTabProvider initialProjects={SAMPLE_PROJECTS} initialActiveProjectId="proj-a">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByText('Refresh'));
    fireEvent.click(screen.getByText('Refresh'));

    resolveSecond([SAMPLE_PROJECTS[1]]);
    await waitFor(() => {
      expect(screen.getByTestId('count').textContent).toBe('1');
      expect(screen.getByTestId('active-project').textContent).toBe('proj-b');
      expect(screen.getByTestId('loading').textContent).toBe('false');
    });

    resolveFirst([SAMPLE_PROJECTS[0]]);
    await waitFor(() => {
      expect(screen.getByTestId('count').textContent).toBe('1');
      expect(screen.getByTestId('active-project').textContent).toBe('proj-b');
    });
  });

  it('filters archived projects unless showArchived is enabled', () => {
    const withArchived: readonly ProjectCapsuleDto[] = [
      SAMPLE_PROJECTS[0],
      { ...SAMPLE_PROJECTS[1], archived: true },
    ];

    render(
      <ProjectTabProvider initialProjects={withArchived} initialActiveProjectId="proj-a">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    expect(screen.getByTestId('count').textContent).toBe('1');
    expect(screen.getByTestId('archived-count').textContent).toBe('1');
    expect(screen.getByTestId('show-archived').textContent).toBe('false');

    fireEvent.click(screen.getByText('Show Archived'));
    expect(screen.getByTestId('count').textContent).toBe('2');
    expect(screen.getByTestId('show-archived').textContent).toBe('true');

    fireEvent.click(screen.getByText('Hide Archived'));
    expect(screen.getByTestId('count').textContent).toBe('1');
  });

  it('supports upsertLocalCapsule for creating and archiving active projects', () => {
    render(
      <ProjectTabProvider initialProjects={SAMPLE_PROJECTS} initialActiveProjectId="proj-a">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByText('Add Gamma'));
    expect(screen.getByTestId('count').textContent).toBe('3');

    fireEvent.click(screen.getByText('Archive A'));
    expect(screen.getByTestId('count').textContent).toBe('2');
    expect(screen.getByTestId('archived-count').textContent).toBe('1');
    expect(screen.getByTestId('active-project').textContent).toBe('proj-b');
  });

  it('never retains or leaks an archived activeProjectId when showArchived is false', async () => {
    const withArchived: readonly ProjectCapsuleDto[] = [
      SAMPLE_PROJECTS[0],
      { ...SAMPLE_PROJECTS[1], archived: true },
    ];
    mockListProjectCapsules.mockResolvedValueOnce([...withArchived]);

    render(
      <ProjectTabProvider initialProjects={withArchived} initialActiveProjectId="proj-b">
        <ProviderProbe />
      </ProjectTabProvider>,
    );

    // Initially showArchived is false, so archived proj-b must not leak.
    expect(screen.getByTestId('active-project').textContent).toBe('none');
    expect(screen.getByTestId('active-project-name').textContent).toBe('none');

    // Refreshing while showArchived is false selects the visible project instead of retaining proj-b.
    fireEvent.click(screen.getByText('Refresh'));
    await waitFor(() => {
      expect(screen.getByTestId('active-project').textContent).toBe('proj-a');
      expect(screen.getByTestId('active-project-name').textContent).toBe('Alpha');
    });

    // Toggling showArchived on allows selecting proj-b; hiding it stops leaking proj-b.
    fireEvent.click(screen.getByText('Show Archived'));
    fireEvent.click(screen.getByText('Select B'));
    expect(screen.getByTestId('active-project').textContent).toBe('proj-b');

    fireEvent.click(screen.getByText('Hide Archived'));
    expect(screen.getByTestId('active-project').textContent).toBe('none');
    expect(screen.getByTestId('active-project-name').textContent).toBe('none');
  });
});
