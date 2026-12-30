import React, { useEffect, useState } from 'react';
import { Archive, ArchiveRestore, FolderGit2, Plus, Trash2, X } from 'lucide-react';
import { cn } from '../../lib/cn';
import { sanitizeErrorForToast } from '../../lib/backendGuard';
import {
  addOrUpdateRepoBinding,
  removeRepoBinding,
  renameProjectCapsule,
  setProjectArchived,
  setProjectPriorityTier,
  updateProjectContextFields,
} from '../../transport/projectTabsMutationsRpc';
import type {
  ProjectCapsuleDto,
  ProjectPriorityTier,
  ProjectRepoBindingDto,
} from '../../transport/projectTabsRpc';
import { Popover } from '../ui/Popover';
import { VoxSelect, type VoxSelectOption } from '../ui/Select';
import { useProjectTabs } from './ProjectTabContext';

const PRIORITY_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'foreground_interactive', label: 'Interactive' },
  { value: 'active_background', label: 'Background' },
  { value: 'scheduled_batch', label: 'Batch' },
];

const ACCESS_MODE_OPTIONS: readonly VoxSelectOption[] = [
  { value: 'workspace_isolated', label: 'Workspace isolated' },
  { value: 'read_only', label: 'Read only' },
];

const INPUT_CLASS =
  'w-full rounded-md border border-border-subtle bg-bg-surface px-2 py-1 text-xs text-text-primary placeholder:text-text-muted focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring';

const BUTTON_CLASS =
  'inline-flex shrink-0 items-center justify-center gap-1 rounded-md border border-border-subtle bg-bg-elevated px-2 py-1 text-[11px] font-medium text-text-primary transition-colors hover:border-brass/50 disabled:cursor-not-allowed disabled:opacity-50';

export interface ProjectRepoPopoverProps {
  project: ProjectCapsuleDto;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  trigger: React.ReactNode;
  onSaved?: (updated: ProjectCapsuleDto) => void;
}

interface RepoDraftState {
  repository_id: string;
  root_path: string;
  access_mode: ProjectRepoBindingDto['access_mode'];
  integration_bookmark: string;
  editingExisting: boolean;
}

function emptyRepoDraft(slug: string): RepoDraftState {
  return {
    repository_id: '',
    root_path: '',
    access_mode: 'workspace_isolated',
    integration_bookmark: `proj/${slug}/integration`,
    editingExisting: false,
  };
}

/**
 * Compact accessible settings popover for a single `ProjectCapsuleDto`.
 * Supports inline rename (preserving immutable `slug`), priority tier changes,
 * archive/restore, `1..N` repo bindings management, scoped instructions, and
 * pinned KB shard tags.
 */
export function ProjectRepoPopover({
  project,
  open,
  onOpenChange,
  trigger,
  onSaved,
}: ProjectRepoPopoverProps) {
  const { activeRepoIdByProject, setActiveRepoId, upsertLocalCapsule } = useProjectTabs();

  const [draftName, setDraftName] = useState(project.display_name);
  const [draftInstructions, setDraftInstructions] = useState(project.scoped_instructions);
  const [shardInput, setShardInput] = useState('');
  const [repoFormOpen, setRepoFormOpen] = useState(false);
  const [repoDraft, setRepoDraft] = useState<RepoDraftState>(() => emptyRepoDraft(project.slug));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setShardInput('');
    setRepoFormOpen(false);
    setRepoDraft(emptyRepoDraft(project.slug));
    setError(null);
  }, [open, project.project_id, project.slug]);

  useEffect(() => {
    setDraftName(project.display_name);
  }, [open, project.project_id, project.display_name]);

  useEffect(() => {
    setDraftInstructions(project.scoped_instructions);
  }, [open, project.project_id, project.scoped_instructions]);

  const activeRepoId =
    activeRepoIdByProject[project.project_id] ?? project.repo_bindings[0]?.repository_id ?? null;

  const commit = async (operation: () => Promise<ProjectCapsuleDto>): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      const updated = await operation();
      upsertLocalCapsule(updated);
      onSaved?.(updated);
      return true;
    } catch (err) {
      setError(sanitizeErrorForToast(err));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const handleRename = async (e: React.FormEvent) => {
    e.preventDefault();
    await commit(() => renameProjectCapsule(project, draftName));
  };

  const handlePriorityChange = async (value: string) => {
    await commit(() => setProjectPriorityTier(project, value as ProjectPriorityTier));
  };

  const handleToggleArchive = async () => {
    await commit(() => setProjectArchived(project, project.archived !== true));
  };

  const handleOpenAddRepo = () => {
    setRepoDraft(emptyRepoDraft(project.slug));
    setRepoFormOpen(true);
    setError(null);
  };

  const handleOpenEditRepo = (binding: ProjectRepoBindingDto) => {
    setRepoDraft({
      repository_id: binding.repository_id,
      root_path: binding.root_path,
      access_mode: binding.access_mode,
      integration_bookmark: binding.integration_bookmark,
      editingExisting: true,
    });
    setRepoFormOpen(true);
    setError(null);
  };

  const handleSaveRepo = async (e: React.FormEvent) => {
    e.preventDefault();
    const ok = await commit(() =>
      addOrUpdateRepoBinding(project, {
        repository_id: repoDraft.repository_id,
        root_path: repoDraft.root_path,
        access_mode: repoDraft.access_mode,
        integration_bookmark: repoDraft.integration_bookmark,
      }),
    );
    if (ok) {
      setRepoFormOpen(false);
      setRepoDraft(emptyRepoDraft(project.slug));
    }
  };

  const handleRemoveRepo = async (repositoryId: string) => {
    await commit(() => removeRepoBinding(project, repositoryId));
  };

  const handleSaveInstructions = async () => {
    await commit(() =>
      updateProjectContextFields(project, { scoped_instructions: draftInstructions }),
    );
  };

  const handleAddShard = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = shardInput.trim();
    if (!trimmed) return;
    const ok = await commit(() =>
      updateProjectContextFields(project, {
        pinned_kb_shards: [...project.pinned_kb_shards, trimmed],
      }),
    );
    if (ok) {
      setShardInput('');
    }
  };

  const handleRemoveShard = async (shard: string) => {
    await commit(() =>
      updateProjectContextFields(project, {
        pinned_kb_shards: project.pinned_kb_shards.filter((s) => s !== shard),
      }),
    );
  };

  const canRemoveRepo = project.repo_bindings.length > 1;
  const isArchived = project.archived === true;

  return (
    <Popover
      open={open}
      onOpenChange={onOpenChange}
      trigger={trigger}
      align="right"
      side="bottom"
      className="max-h-[80vh] w-[420px] max-w-[92vw] overflow-y-auto p-3"
    >
      <div
        role="region"
        aria-label={`${project.display_name} settings`}
        className="space-y-3 text-xs text-text-primary"
      >
        <div className="flex items-start justify-between gap-2 border-b border-border-subtle pb-2">
          <div className="min-w-0 space-y-1">
            <div className="flex items-center gap-1.5">
              <FolderGit2 className="size-3.5 shrink-0 text-brass" strokeWidth={1.5} aria-hidden="true" />
              <span className="truncate font-semibold text-text-primary">{project.display_name}</span>
              {isArchived && (
                <span className="rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] text-text-muted">
                  Archived
                </span>
              )}
            </div>
            <div className="flex items-center gap-1.5 text-[11px] text-text-muted">
              <span>Slug:</span>
              <code
                data-testid="project-popover-slug"
                className="rounded bg-bg-elevated px-1 py-0.5 font-mono text-[11px] text-text-secondary"
              >
                {project.slug}
              </code>
            </div>
          </div>

          <button
            type="button"
            onClick={() => onOpenChange(false)}
            aria-label="Close project settings"
            className="inline-flex size-6 shrink-0 items-center justify-center rounded-md text-text-muted transition-colors hover:bg-bg-elevated hover:text-text-primary"
          >
            <X className="size-3.5" strokeWidth={1.5} aria-hidden="true" />
          </button>
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-md border border-[var(--color-status-fail)]/40 bg-[var(--color-status-fail)]/10 px-2 py-1.5 text-[11px] text-[var(--color-status-fail)]"
          >
            {error}
          </div>
        )}

        <form onSubmit={(e) => void handleRename(e)} className="space-y-1">
          <label
            htmlFor={`project-name-${project.project_id}`}
            className="block text-[11px] font-medium text-text-secondary"
          >
            Display name
          </label>
          <div className="flex items-center gap-1.5">
            <input
              id={`project-name-${project.project_id}`}
              type="text"
              value={draftName}
              onChange={(e) => setDraftName(e.target.value)}
              disabled={busy}
              className={INPUT_CLASS}
            />
            <button type="submit" disabled={busy} className={BUTTON_CLASS}>
              Save Name
            </button>
          </div>
        </form>

        <div className="flex items-end justify-between gap-2">
          <div className="min-w-0 flex-1 space-y-1">
            <label
              htmlFor={`project-tier-${project.project_id}`}
              className="block text-[11px] font-medium text-text-secondary"
            >
              Priority tier
            </label>
            <VoxSelect
              id={`project-tier-${project.project_id}`}
              aria-label="Priority tier"
              value={project.priority_tier}
              onValueChange={(val) => void handlePriorityChange(val)}
              options={PRIORITY_OPTIONS}
              disabled={busy}
              size="xs"
            />
          </div>

          <button
            type="button"
            disabled={busy}
            onClick={() => void handleToggleArchive()}
            className={cn(
              BUTTON_CLASS,
              isArchived
                ? 'border-[var(--color-status-pass)]/40 text-[var(--color-status-pass)]'
                : 'border-[var(--color-status-warn)]/40 text-[var(--color-status-warn)]',
            )}
          >
            {isArchived ? (
              <ArchiveRestore className="size-3.5" strokeWidth={1.5} aria-hidden="true" />
            ) : (
              <Archive className="size-3.5" strokeWidth={1.5} aria-hidden="true" />
            )}
            <span>{isArchived ? 'Restore' : 'Archive'}</span>
          </button>
        </div>

        <div className="space-y-2 border-t border-border-subtle pt-2">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[11px] font-medium text-text-secondary">
              Repositories ({project.repo_bindings.length})
            </span>
            <button
              type="button"
              onClick={handleOpenAddRepo}
              disabled={busy}
              className={BUTTON_CLASS}
            >
              <Plus className="size-3" strokeWidth={1.5} aria-hidden="true" />
              <span>Add Repo</span>
            </button>
          </div>

          <div className="space-y-1.5">
            {project.repo_bindings.map((binding) => {
              const isSelected = binding.repository_id === activeRepoId;
              return (
                <div
                  key={binding.repository_id}
                  className={cn(
                    'flex items-start justify-between gap-2 rounded-md border p-2',
                    isSelected
                      ? 'border-brass/50 bg-brass/10'
                      : 'border-border-subtle bg-bg-surface',
                  )}
                >
                  <button
                    type="button"
                    onClick={() => setActiveRepoId(project.project_id, binding.repository_id)}
                    className="min-w-0 flex-1 text-left focus-visible:outline-solid focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-ring"
                  >
                    <div className="flex items-center gap-1.5">
                      <span className="truncate font-mono text-[11px] font-medium text-text-primary">
                        {binding.repository_id}
                      </span>
                      {isSelected && (
                        <span className="rounded bg-brass/20 px-1 text-[11px] text-brass">
                          Active
                        </span>
                      )}
                    </div>
                    <div className="truncate text-[11px] text-text-secondary">{binding.root_path}</div>
                    <div className="truncate font-mono text-[11px] text-text-muted">
                      {binding.access_mode} · {binding.integration_bookmark}
                    </div>
                  </button>

                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleOpenEditRepo(binding)}
                      className={BUTTON_CLASS}
                    >
                      Edit
                    </button>
                    <button
                      type="button"
                      disabled={busy || !canRemoveRepo}
                      onClick={() => void handleRemoveRepo(binding.repository_id)}
                      aria-label={`Remove ${binding.repository_id}`}
                      title={
                        canRemoveRepo
                          ? `Remove ${binding.repository_id}`
                          : 'At least one repository binding is required'
                      }
                      className={cn(
                        BUTTON_CLASS,
                        'px-1.5 text-[var(--color-status-fail)] hover:border-[var(--color-status-fail)]/50',
                      )}
                    >
                      <Trash2 className="size-3" strokeWidth={1.5} aria-hidden="true" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>

          {!canRemoveRepo && (
            <p className="text-[11px] text-text-muted">
              At least one repository binding is required.
            </p>
          )}

          {repoFormOpen && (
            <form
              onSubmit={(e) => void handleSaveRepo(e)}
              className="space-y-2 rounded-md border border-border-subtle bg-bg-elevated p-2"
            >
              <div className="text-[11px] font-medium text-text-primary">
                {repoDraft.editingExisting ? 'Edit repository binding' : 'Add repository binding'}
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <div className="space-y-0.5">
                  <label
                    htmlFor={`repo-id-${project.project_id}`}
                    className="block text-[11px] text-text-secondary"
                  >
                    Repository ID
                  </label>
                  <input
                    id={`repo-id-${project.project_id}`}
                    type="text"
                    value={repoDraft.repository_id}
                    disabled={busy || repoDraft.editingExisting}
                    onChange={(e) =>
                      setRepoDraft((prev) => ({ ...prev, repository_id: e.target.value }))
                    }
                    placeholder="vox-api"
                    className={INPUT_CLASS}
                  />
                </div>
                <div className="space-y-0.5">
                  <label
                    htmlFor={`repo-access-${project.project_id}`}
                    className="block text-[11px] text-text-secondary"
                  >
                    Access mode
                  </label>
                  <VoxSelect
                    id={`repo-access-${project.project_id}`}
                    aria-label="Access mode"
                    value={repoDraft.access_mode}
                    onValueChange={(value) =>
                      setRepoDraft((prev) => ({
                        ...prev,
                        access_mode: value as ProjectRepoBindingDto['access_mode'],
                      }))
                    }
                    options={ACCESS_MODE_OPTIONS}
                    disabled={busy}
                    size="xs"
                  />
                </div>
              </div>
              <div className="space-y-0.5">
                <label
                  htmlFor={`repo-path-${project.project_id}`}
                  className="block text-[11px] text-text-secondary"
                >
                  Root path
                </label>
                <input
                  id={`repo-path-${project.project_id}`}
                  type="text"
                  value={repoDraft.root_path}
                  disabled={busy}
                  onChange={(e) =>
                    setRepoDraft((prev) => ({ ...prev, root_path: e.target.value }))
                  }
                  placeholder="/workspace/vox-api"
                  className={INPUT_CLASS}
                />
              </div>
              <div className="space-y-0.5">
                <label
                  htmlFor={`repo-bookmark-${project.project_id}`}
                  className="block text-[11px] text-text-secondary"
                >
                  Integration bookmark
                </label>
                <input
                  id={`repo-bookmark-${project.project_id}`}
                  type="text"
                  value={repoDraft.integration_bookmark}
                  disabled={busy}
                  onChange={(e) =>
                    setRepoDraft((prev) => ({ ...prev, integration_bookmark: e.target.value }))
                  }
                  placeholder={`proj/${project.slug}/integration`}
                  className={INPUT_CLASS}
                />
              </div>
              <div className="flex items-center justify-end gap-1.5">
                <button
                  type="button"
                  onClick={() => setRepoFormOpen(false)}
                  disabled={busy}
                  className={BUTTON_CLASS}
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={busy}
                  className={cn(BUTTON_CLASS, 'border-brass/50 bg-brass/15 text-brass')}
                >
                  Save Repo
                </button>
              </div>
            </form>
          )}
        </div>

        <div className="space-y-1 border-t border-border-subtle pt-2">
          <div className="flex items-center justify-between gap-2">
            <label
              htmlFor={`project-instructions-${project.project_id}`}
              className="text-[11px] font-medium text-text-secondary"
            >
              Scoped instructions
            </label>
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleSaveInstructions()}
              className={BUTTON_CLASS}
            >
              Save Instructions
            </button>
          </div>
          <textarea
            id={`project-instructions-${project.project_id}`}
            rows={3}
            value={draftInstructions}
            disabled={busy}
            onChange={(e) => setDraftInstructions(e.target.value)}
            className={cn(INPUT_CLASS, 'resize-y leading-snug')}
          />
        </div>

        <div className="space-y-1.5 border-t border-border-subtle pt-2">
          <span className="block text-[11px] font-medium text-text-secondary">
            Pinned KB shards
          </span>
          <div className="flex flex-wrap gap-1">
            {project.pinned_kb_shards.length === 0 ? (
              <span className="text-[11px] text-text-muted">No pinned shards.</span>
            ) : (
              project.pinned_kb_shards.map((shard) => (
                <span
                  key={shard}
                  className="inline-flex items-center gap-1 rounded border border-border-subtle bg-bg-elevated px-1.5 py-0.5 font-mono text-[11px] text-text-secondary"
                >
                  <span>{shard}</span>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleRemoveShard(shard)}
                    aria-label={`Remove shard ${shard}`}
                    className="inline-flex items-center text-text-muted hover:text-text-primary"
                  >
                    <X className="size-3" strokeWidth={1.5} aria-hidden="true" />
                  </button>
                </span>
              ))
            )}
          </div>
          <form onSubmit={(e) => void handleAddShard(e)} className="flex items-center gap-1.5">
            <input
              type="text"
              aria-label="New KB shard"
              value={shardInput}
              disabled={busy}
              onChange={(e) => setShardInput(e.target.value)}
              placeholder="kb:project/topic"
              className={INPUT_CLASS}
            />
            <button type="submit" disabled={busy || !shardInput.trim()} className={BUTTON_CLASS}>
              Add Shard
            </button>
          </form>
        </div>
      </div>
    </Popover>
  );
}
