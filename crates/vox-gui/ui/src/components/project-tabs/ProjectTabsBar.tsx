import React, { useState } from 'react';
import { Archive, FolderGit2, Plus, Settings } from 'lucide-react';
import { sanitizeErrorForToast } from '../../lib/backendGuard';
import { cn } from '../../lib/cn';
import { createProjectCapsule } from '../../transport/projectTabsMutationsRpc';
import type { ProjectPriorityTier } from '../../transport/projectTabsRpc';
import { Popover } from '../ui/Popover';
import { VoxSelect, type VoxSelectOption } from '../ui/Select';
import { ProjectRepoPopover } from './ProjectRepoPopover';
import { useProjectTabs } from './ProjectTabContext';
import { WhatWhyTooltip } from './WhatWhyTooltip';

const TIER_LABELS: Record<ProjectPriorityTier, string> = {
  foreground_interactive: 'Interactive',
  active_background: 'Background',
  scheduled_batch: 'Batch',
};

const TIER_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'foreground_interactive', label: 'Interactive' },
  { value: 'active_background', label: 'Background' },
  { value: 'scheduled_batch', label: 'Batch' },
];

const TIER_CLASSES: Record<ProjectPriorityTier, string> = {
  foreground_interactive: 'border-brass/40 bg-brass/10 text-brass',
  active_background: 'border-border-subtle bg-bg-elevated text-text-secondary',
  scheduled_batch: 'border-border-subtle bg-bg-surface text-text-muted',
};

const INPUT_CLASS =
  'w-full rounded-md border border-border-subtle bg-bg-surface px-2 py-1 text-xs text-text-primary placeholder:text-text-muted focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring';

export interface ProjectTabsBarProps {
  /** Map of project_id -> total conflict count across attached repos. */
  conflictCounts?: Readonly<Record<string, number>>;
  onNewProject?: () => void;
  className?: string;
}

/**
 * Top-level One-Tab-Per-Project strip (`1 Tab = 1 Logical Project = 1..N Repos`).
 * Eliminates nested file-tab clutter while surfacing repo count, conflict dot,
 * and priority tier per project capsule.
 */
export function ProjectTabsBar({
  conflictCounts,
  onNewProject,
  className,
}: ProjectTabsBarProps) {
  const {
    projects,
    archivedProjects,
    showArchived,
    setShowArchived,
    activeProjectId,
    activeProject,
    setActiveProjectId,
    upsertLocalCapsule,
  } = useProjectTabs();

  const [settingsProjectId, setSettingsProjectId] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [newSlug, setNewSlug] = useState('');
  const [newDisplayName, setNewDisplayName] = useState('');
  const [newRootPath, setNewRootPath] = useState('');
  const [newTier, setNewTier] = useState<ProjectPriorityTier>('foreground_interactive');
  const [createBusy, setCreateBusy] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);

  const resetCreateForm = () => {
    setNewSlug('');
    setNewDisplayName('');
    setNewRootPath('');
    setNewTier('foreground_interactive');
    setCreateError(null);
  };

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreateBusy(true);
    setCreateError(null);
    try {
      const created = await createProjectCapsule(
        {
          slug: newSlug,
          displayName: newDisplayName,
          rootPath: newRootPath,
          priorityTier: newTier,
        },
        [...projects, ...archivedProjects],
      );
      upsertLocalCapsule(created);
      setActiveProjectId(created.project_id);
      setCreateOpen(false);
      resetCreateForm();
    } catch (err) {
      setCreateError(sanitizeErrorForToast(err));
    } finally {
      setCreateBusy(false);
    }
  };

  const newProjectTrigger = (
    <button
      type="button"
      onClick={onNewProject ? onNewProject : undefined}
      className="inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border border-border-subtle bg-bg-elevated px-2 py-0.5 text-[11px] text-text-secondary transition-colors hover:border-brass/50 hover:text-text-primary disabled:opacity-50"
    >
      <Plus className="size-3 shrink-0" strokeWidth={1.5} aria-hidden="true" />
      <span>New Project</span>
    </button>
  );

  const isActiveSettingsOpen =
    activeProject !== null && settingsProjectId === activeProject.project_id;

  return (
    <div
      data-slot="project-tabs-bar"
      className={cn(
        'flex h-7 min-w-0 items-center justify-between gap-2 border-b border-border-subtle bg-bg-surface/90 px-2.5 py-0.5',
        className,
      )}
    >
      <div
        role="tablist"
        aria-label="Project tabs"
        className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto"
      >
        {projects.map((project, index) => {
          const isActive = project.project_id === activeProjectId;
          const conflicts = conflictCounts?.[project.project_id] ?? 0;
          const repoCount = project.repo_bindings.length;
          return (
            <button
              key={project.project_id}
              type="button"
              role="tab"
              aria-selected={isActive}
              tabIndex={isActive ? 0 : -1}
              data-project-tab={project.slug}
              onClick={() => setActiveProjectId(project.project_id)}
              onKeyDown={(e) => {
                if (projects.length === 0) return;
                let nextIdx: number | null = null;
                if (e.key === 'ArrowRight') nextIdx = (index + 1) % projects.length;
                else if (e.key === 'ArrowLeft')
                  nextIdx = (index - 1 + projects.length) % projects.length;
                else if (e.key === 'Home') nextIdx = 0;
                else if (e.key === 'End') nextIdx = projects.length - 1;
                if (nextIdx !== null) {
                  e.preventDefault();
                  const next = projects[nextIdx];
                  if (next) {
                    setActiveProjectId(next.project_id);
                    const tablist = e.currentTarget.closest('[role="tablist"]');
                    const tabs = tablist?.querySelectorAll<HTMLButtonElement>('[role="tab"]');
                    tabs?.[nextIdx]?.focus();
                  }
                }
              }}
              className={cn(
                'inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border px-2 py-0.5 text-xs leading-none transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
                isActive
                  ? 'border-brass/50 bg-bg-elevated font-medium text-text-primary shadow-sm'
                  : 'border-transparent bg-transparent text-text-secondary hover:border-border-subtle hover:bg-bg-elevated/60 hover:text-text-primary',
                project.archived === true && 'opacity-75',
              )}
            >
              <FolderGit2 className="size-3 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
              <span>{project.display_name}</span>
              <span className="rounded bg-bg-surface px-1 font-mono text-[11px] leading-tight text-text-muted">
                {repoCount}
              </span>
              <span
                className={cn(
                  'rounded border px-1 font-mono text-[11px] leading-tight',
                  TIER_CLASSES[project.priority_tier],
                )}
              >
                {TIER_LABELS[project.priority_tier]}
              </span>
              {project.archived === true && (
                <span className="rounded border border-border-subtle bg-bg-surface px-1 font-mono text-[11px] leading-tight text-text-muted">
                  Archived
                </span>
              )}
              {conflicts > 0 && (
                <span
                  data-testid={`project-conflict-dot-${project.slug}`}
                  title={`${conflicts} active jj conflict${conflicts === 1 ? '' : 's'}`}
                  className="inline-flex size-2 shrink-0 rounded-full bg-danger"
                />
              )}
            </button>
          );
        })}
      </div>

      <div className="flex shrink-0 items-center gap-1">
        {archivedProjects.length > 0 && (
          <button
            type="button"
            aria-pressed={showArchived}
            onClick={() => setShowArchived(!showArchived)}
            className={cn(
              'inline-flex h-6 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border px-1.5 py-0.5 text-[11px] transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
              showArchived
                ? 'border-brass/50 bg-brass/10 text-brass'
                : 'border-border-subtle bg-bg-elevated text-text-secondary hover:border-brass/40 hover:text-text-primary',
            )}
          >
            <Archive className="size-3" strokeWidth={1.5} aria-hidden="true" />
            <span>{`Archived (${archivedProjects.length})`}</span>
          </button>
        )}
        {activeProject && (
          <ProjectRepoPopover
            project={activeProject}
            open={isActiveSettingsOpen}
            onOpenChange={(nextOpen) =>
              setSettingsProjectId(nextOpen ? activeProject.project_id : null)
            }
            trigger={
              <button
                type="button"
                data-project-settings={activeProject.slug}
                aria-label={`Configure ${activeProject.display_name}`}
                className={cn(
                  'inline-flex size-6 shrink-0 items-center justify-center rounded-md border border-transparent text-text-muted transition-colors hover:border-border-subtle hover:bg-bg-elevated hover:text-text-primary focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
                  isActiveSettingsOpen && 'border-brass/50 bg-bg-elevated text-text-primary',
                )}
              >
                <Settings className="size-3.5" strokeWidth={1.5} aria-hidden="true" />
              </button>
            }
          />
        )}
        <WhatWhyTooltip
          term="Project Tabs"
          what="One top-level tab groups 1..N repositories, scoped instructions, jj workspaces, and queue priority."
          why="Replaces nested file/terminal tab sprawl so parallel agents stay isolated per project."
          side="bottom"
        />
        {onNewProject ? (
          newProjectTrigger
        ) : (
          <Popover
            open={createOpen}
            onOpenChange={(nextOpen) => {
              setCreateOpen(nextOpen);
              if (!nextOpen) resetCreateForm();
            }}
            align="right"
            side="bottom"
            className="w-[320px] max-w-[92vw] p-3"
            trigger={newProjectTrigger}
          >
            <form
              onSubmit={(e) => void handleCreateSubmit(e)}
              aria-label="Create project"
              className="space-y-2.5 text-xs text-text-primary"
            >
              <div className="font-semibold text-text-primary">New project capsule</div>
              {createError && (
                <div
                  role="alert"
                  className="rounded-md border border-[var(--color-status-fail)]/40 bg-[var(--color-status-fail)]/10 px-2 py-1.5 text-[11px] text-[var(--color-status-fail)]"
                >
                  {createError}
                </div>
              )}
              <div className="space-y-1">
                <label htmlFor="new-project-slug" className="block text-[11px] text-text-secondary">
                  Slug
                </label>
                <input
                  id="new-project-slug"
                  type="text"
                  value={newSlug}
                  disabled={createBusy}
                  onChange={(e) => setNewSlug(e.target.value)}
                  placeholder="payments-platform"
                  className={INPUT_CLASS}
                />
              </div>
              <div className="space-y-1">
                <label htmlFor="new-project-name" className="block text-[11px] text-text-secondary">
                  Display name
                </label>
                <input
                  id="new-project-name"
                  type="text"
                  value={newDisplayName}
                  disabled={createBusy}
                  onChange={(e) => setNewDisplayName(e.target.value)}
                  placeholder="Payments Platform"
                  className={INPUT_CLASS}
                />
              </div>
              <div className="space-y-1">
                <label htmlFor="new-project-path" className="block text-[11px] text-text-secondary">
                  Repository path
                </label>
                <input
                  id="new-project-path"
                  type="text"
                  value={newRootPath}
                  disabled={createBusy}
                  onChange={(e) => setNewRootPath(e.target.value)}
                  placeholder="/workspace/payments"
                  className={INPUT_CLASS}
                />
              </div>
              <div className="space-y-1">
                <label htmlFor="new-project-tier" className="block text-[11px] text-text-secondary">
                  Priority tier
                </label>
                <VoxSelect
                  id="new-project-tier"
                  aria-label="New project priority tier"
                  value={newTier}
                  onValueChange={(value) => setNewTier(value as ProjectPriorityTier)}
                  options={TIER_OPTIONS}
                  disabled={createBusy}
                  size="xs"
                />
              </div>
              <div className="flex items-center justify-end gap-1.5 pt-1">
                <button
                  type="button"
                  disabled={createBusy}
                  onClick={() => {
                    setCreateOpen(false);
                    resetCreateForm();
                  }}
                  className="inline-flex items-center rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-[11px] text-text-secondary hover:text-text-primary disabled:opacity-50"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={createBusy}
                  className="inline-flex items-center rounded-md border border-brass/50 bg-brass/15 px-2.5 py-1 text-[11px] font-medium text-brass hover:bg-brass/25 disabled:opacity-50"
                >
                  Create Project
                </button>
              </div>
            </form>
          </Popover>
        )}
      </div>
    </div>
  );
}
