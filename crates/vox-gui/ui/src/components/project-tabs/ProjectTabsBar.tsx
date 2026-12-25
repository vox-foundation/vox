import React from 'react';
import { FolderGit2, Plus } from 'lucide-react';
import { cn } from '../../lib/cn';
import type { ProjectPriorityTier } from '../../transport/projectTabsRpc';
import { useProjectTabs } from './ProjectTabContext';
import { WhatWhyTooltip } from './WhatWhyTooltip';

const TIER_LABELS: Record<ProjectPriorityTier, string> = {
  foreground_interactive: 'Interactive',
  active_background: 'Background',
  scheduled_batch: 'Batch',
};

const TIER_CLASSES: Record<ProjectPriorityTier, string> = {
  foreground_interactive: 'border-brass/40 bg-brass/10 text-brass',
  active_background: 'border-border-subtle bg-bg-elevated text-text-secondary',
  scheduled_batch: 'border-border-subtle bg-bg-surface text-text-muted',
};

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
  const { projects, activeProjectId, setActiveProjectId } = useProjectTabs();

  if (projects.length === 0 && !onNewProject) {
    return null;
  }

  return (
    <div
      data-slot="project-tabs-bar"
      className={cn(
        'flex min-w-0 items-center justify-between gap-2 border-b border-border-subtle bg-bg-surface/90 px-3 py-1.5',
        className,
      )}
    >
      <div
        role="tablist"
        aria-label="Project tabs"
        className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto"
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
                    const btn = e.currentTarget.parentElement?.querySelector<HTMLButtonElement>(
                      `[data-project-tab="${next.slug}"]`,
                    );
                    btn?.focus();
                  }
                }
              }}
              className={cn(
                'inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-lg border px-2.5 py-1 text-xs transition-colors focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring',
                isActive
                  ? 'border-brass/50 bg-bg-elevated font-medium text-text-primary shadow-sm'
                  : 'border-transparent bg-transparent text-text-secondary hover:border-border-subtle hover:bg-bg-elevated/60 hover:text-text-primary',
              )}
            >
              <FolderGit2 className="size-3.5 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
              <span>{project.display_name}</span>
              <span className="rounded bg-bg-surface px-1 py-0.5 font-mono text-[10px] text-text-muted">
                {repoCount}
              </span>
              <span
                className={cn(
                  'rounded border px-1.5 py-0.5 font-mono text-[10px]',
                  TIER_CLASSES[project.priority_tier],
                )}
              >
                {TIER_LABELS[project.priority_tier]}
              </span>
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

      <div className="flex shrink-0 items-center gap-1.5">
        <WhatWhyTooltip
          term="Project Tabs"
          what="One top-level tab groups 1..N repositories, scoped instructions, jj workspaces, and queue priority."
          why="Replaces nested file/terminal tab sprawl so parallel agents stay isolated per project."
          side="bottom"
        />
        <button
          type="button"
          onClick={onNewProject}
          disabled={!onNewProject}
          className="inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-lg border border-border-subtle bg-bg-elevated px-2 py-1 text-xs text-text-secondary transition-colors hover:border-brass/50 hover:text-text-primary disabled:opacity-50"
        >
          <Plus className="size-3.5 shrink-0" strokeWidth={1.5} aria-hidden="true" />
          <span>New Project</span>
        </button>
      </div>
    </div>
  );
}
