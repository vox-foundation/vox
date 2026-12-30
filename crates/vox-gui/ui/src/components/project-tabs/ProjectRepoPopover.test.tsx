import React from 'react';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ProjectCapsuleDto } from '../../transport/projectTabsRpc';
import { removeRepoBinding } from '../../transport/projectTabsMutationsRpc';
import { ProjectRepoPopover } from './ProjectRepoPopover';
import { ProjectTabProvider, useProjectTabs } from './ProjectTabContext';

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

const TWO_REPO_PROJECT: ProjectCapsuleDto = {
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
    {
      repository_id: 'vox-web',
      root_path: '/workspace/vox-web',
      access_mode: 'read_only',
      integration_bookmark: 'proj/alpha/integration',
    },
  ],
  scoped_instructions: 'Keep contracts synced.',
  pinned_kb_shards: ['kb:alpha/api'],
  protected_bookmarks: ['main'],
  created_at_ms: 100,
};

const ONE_REPO_PROJECT: ProjectCapsuleDto = {
  ...TWO_REPO_PROJECT,
  project_id: 'proj-solo',
  slug: 'solo',
  display_name: 'Solo Repo',
  repo_bindings: [TWO_REPO_PROJECT.repo_bindings[0]],
};

function PopoverHarness({ initial }: { initial: ProjectCapsuleDto }) {
  const { projects, activeRepoBinding } = useProjectTabs();
  const project = projects[0] ?? initial;
  const [open, setOpen] = React.useState(true);
  return (
    <div>
      <span data-testid="active-repo-id">{activeRepoBinding?.repository_id ?? 'none'}</span>
      <span data-testid="project-display-name">{project.display_name}</span>
      <span data-testid="project-archived">{String(project.archived === true)}</span>
      <ProjectRepoPopover
        project={project}
        open={open}
        onOpenChange={setOpen}
        trigger={<button type="button">Settings</button>}
      />
    </div>
  );
}

describe('ProjectRepoPopover', () => {
  beforeEach(() => {
    mockUpsertProjectCapsule.mockReset();
    mockUpsertProjectCapsule.mockImplementation(async (payload) => ({ ...payload }));
  });

  it('renames display_name while preserving immutable project_id and slug', async () => {
    render(
      <ProjectTabProvider initialProjects={[TWO_REPO_PROJECT]} initialActiveProjectId="proj-alpha">
        <PopoverHarness initial={TWO_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    expect(screen.getByTestId('project-popover-slug').textContent).toBe('alpha');

    const nameInput = screen.getByLabelText('Display name');
    fireEvent.change(nameInput, { target: { value: 'Alpha Renamed' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save Name' }));

    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(1);
    });
    const callArg = mockUpsertProjectCapsule.mock.calls[0]?.[0];
    expect(callArg?.project_id).toBe('proj-alpha');
    expect(callArg?.slug).toBe('alpha');
    expect(callArg?.display_name).toBe('Alpha Renamed');
    await waitFor(() => {
      expect(screen.getByTestId('project-display-name').textContent).toBe('Alpha Renamed');
    });
  });

  it('blocks removing the last remaining repository binding cleanly', async () => {
    render(
      <ProjectTabProvider initialProjects={[ONE_REPO_PROJECT]} initialActiveProjectId="proj-solo">
        <PopoverHarness initial={ONE_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    const removeBtn = screen.getByRole('button', { name: 'Remove vox-api' }) as HTMLButtonElement;
    expect(removeBtn.disabled).toBe(true);
    expect(screen.getByText('At least one repository binding is required.')).toBeTruthy();

    await expect(removeRepoBinding(ONE_REPO_PROJECT, 'vox-api')).rejects.toThrow(
      /last repository binding/i,
    );
    expect(mockUpsertProjectCapsule).not.toHaveBeenCalled();
  });

  it('switches active repo target, removes one of multiple repos, and toggles archive', async () => {
    render(
      <ProjectTabProvider initialProjects={[TWO_REPO_PROJECT]} initialActiveProjectId="proj-alpha">
        <PopoverHarness initial={TWO_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: /\/workspace\/vox-web/i }));
    expect(screen.getByTestId('active-repo-id').textContent).toBe('vox-web');

    fireEvent.click(screen.getByRole('button', { name: 'Remove vox-web' }));
    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(1);
    });
    expect(mockUpsertProjectCapsule.mock.calls[0]?.[0].repo_bindings).toHaveLength(1);

    fireEvent.click(screen.getByRole('button', { name: 'Archive' }));
    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(2);
    });
    expect(mockUpsertProjectCapsule.mock.calls[1]?.[0].archived).toBe(true);
  });

  it('adds a repo binding and updates scoped instructions and KB shards', async () => {
    render(
      <ProjectTabProvider initialProjects={[ONE_REPO_PROJECT]} initialActiveProjectId="proj-solo">
        <PopoverHarness initial={ONE_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: 'Add Repo' }));
    fireEvent.change(screen.getByLabelText('Repository ID'), { target: { value: 'vox-docs' } });
    fireEvent.change(screen.getByLabelText('Root path'), {
      target: { value: '/workspace/vox-docs' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save Repo' }));

    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(1);
    });
    expect(mockUpsertProjectCapsule.mock.calls[0]?.[0].repo_bindings).toHaveLength(2);

    fireEvent.change(screen.getByLabelText('Scoped instructions'), {
      target: { value: 'Updated rules.' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save Instructions' }));

    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(2);
    });
    expect(mockUpsertProjectCapsule.mock.calls[1]?.[0].scoped_instructions).toBe('Updated rules.');

    fireEvent.change(screen.getByLabelText('New KB shard'), {
      target: { value: 'kb:solo/notes' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add Shard' }));

    await waitFor(() => {
      expect(mockUpsertProjectCapsule).toHaveBeenCalledTimes(3);
    });
    expect(mockUpsertProjectCapsule.mock.calls[2]?.[0].pinned_kb_shards).toEqual([
      'kb:alpha/api',
      'kb:solo/notes',
    ]);
  });

  it('sanitizes IPC internals when surfacing mutation errors', async () => {
    mockUpsertProjectCapsule.mockRejectedValueOnce(
      new Error('__TAURI_INTERNALS__ invoke failed'),
    );

    render(
      <ProjectTabProvider initialProjects={[TWO_REPO_PROJECT]} initialActiveProjectId="proj-alpha">
        <PopoverHarness initial={TWO_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    fireEvent.click(screen.getByRole('button', { name: 'Save Name' }));

    const alert = await screen.findByRole('alert');
    expect(alert.textContent).toBe('An unexpected error occurred.');
    expect(alert.textContent).not.toMatch(/__TAURI_INTERNALS__|invoke/);
  });

  it('resets draft fields, repo form, and error state when closed and reopened', async () => {
    mockUpsertProjectCapsule.mockRejectedValueOnce(new Error('save failed'));

    render(
      <ProjectTabProvider initialProjects={[TWO_REPO_PROJECT]} initialActiveProjectId="proj-alpha">
        <PopoverHarness initial={TWO_REPO_PROJECT} />
      </ProjectTabProvider>,
    );

    fireEvent.change(screen.getByLabelText('Display name'), { target: { value: 'Unsaved Name' } });
    fireEvent.change(screen.getByLabelText('Scoped instructions'), {
      target: { value: 'Unsaved rules' },
    });
    fireEvent.change(screen.getByLabelText('New KB shard'), { target: { value: 'kb:unsaved' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add Repo' }));
    expect(screen.getByText('Add repository binding')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Save Name' }));
    expect(await screen.findByRole('alert')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Close project settings' }));
    await waitFor(() => {
      expect(screen.queryByRole('region', { name: 'Alpha Platform settings' })).toBeNull();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(
      (screen.getByLabelText('Display name') as HTMLInputElement).value,
    ).toBe('Alpha Platform');
    expect(
      (screen.getByLabelText('Scoped instructions') as HTMLTextAreaElement).value,
    ).toBe('Keep contracts synced.');
    expect((screen.getByLabelText('New KB shard') as HTMLInputElement).value).toBe('');
    expect(screen.queryByText('Add repository binding')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
