/**
 * Typed mutation helpers for One-Tab-Per-Project capsules.
 *
 * Delegates all persistence to `upsertProjectCapsule` in `./projectTabsRpc`
 * so browser preview rejection and honest MCP error handling remain centralized.
 */

import {
  upsertProjectCapsule,
  type ProjectCapsuleDto,
  type ProjectPriorityTier,
  type ProjectRepoBindingDto,
} from './projectTabsRpc';

export interface CreateProjectCapsuleInput {
  readonly slug: string;
  readonly displayName: string;
  readonly priorityTier?: ProjectPriorityTier;
  readonly rootPath: string;
  readonly repositoryId?: string;
  readonly integrationBookmark?: string;
  readonly scopedInstructions?: string;
  readonly pinnedKbShards?: readonly string[];
}

export interface ProjectContextFieldsPatch {
  readonly scoped_instructions?: string;
  readonly pinned_kb_shards?: readonly string[];
}

function toUpsertPayload(
  capsule: ProjectCapsuleDto,
): Omit<ProjectCapsuleDto, 'preview_reason'> {
  const { preview_reason: _previewReason, ...rest } = capsule;
  return rest;
}

function normalizeSlug(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, '-')
    .replace(/-{2,}/g, '-')
    .replace(/^-+|-+$/g, '');
}

function normalizeShards(shards: readonly string[]): string[] {
  const seen = new Set<string>();
  const result: string[] = [];
  for (const raw of shards) {
    const trimmed = raw.trim();
    if (!trimmed || seen.has(trimmed)) continue;
    seen.add(trimmed);
    result.push(trimmed);
  }
  return result;
}

function normalizeBinding(binding: ProjectRepoBindingDto): ProjectRepoBindingDto {
  const repository_id = binding.repository_id.trim();
  const root_path = binding.root_path.trim();
  const integration_bookmark = binding.integration_bookmark.trim();

  if (!repository_id) {
    throw new Error('Repository ID is required.');
  }
  if (!root_path) {
    throw new Error('Repository root path is required.');
  }
  if (!integration_bookmark) {
    throw new Error('Integration bookmark is required.');
  }

  return {
    ...binding,
    repository_id,
    root_path,
    integration_bookmark,
  };
}

export async function createProjectCapsule(
  input: CreateProjectCapsuleInput,
  existingCapsules?: readonly ProjectCapsuleDto[],
): Promise<ProjectCapsuleDto> {
  const slug = normalizeSlug(input.slug);
  const displayName = input.displayName.trim();
  const rootPath = input.rootPath.trim();

  if (!slug) {
    throw new Error('Project slug is required.');
  }
  if (!displayName) {
    throw new Error('Project display name is required.');
  }
  if (!rootPath) {
    throw new Error('Repository root path is required.');
  }

  const projectId = `proj-${slug}`;
  if (
    existingCapsules?.some(
      (capsule) =>
        normalizeSlug(capsule.slug) === slug || capsule.project_id === projectId,
    )
  ) {
    throw new Error(
      `A project with slug "${slug}" already exists (including archived projects).`,
    );
  }

  const repositoryId = input.repositoryId?.trim() || slug;
  const integrationBookmark =
    input.integrationBookmark?.trim() || `proj/${slug}/integration`;

  const payload: Omit<ProjectCapsuleDto, 'preview_reason'> = {
    project_id: projectId,
    slug,
    display_name: displayName,
    priority_tier: input.priorityTier ?? 'foreground_interactive',
    repo_bindings: [
      {
        repository_id: repositoryId,
        root_path: rootPath,
        access_mode: 'workspace_isolated',
        integration_bookmark: integrationBookmark,
      },
    ],
    scoped_instructions: input.scopedInstructions?.trim() ?? '',
    pinned_kb_shards: input.pinnedKbShards ? normalizeShards(input.pinnedKbShards) : [],
    protected_bookmarks: ['main', integrationBookmark],
    created_at_ms: Date.now(),
    archived: false,
  };

  return upsertProjectCapsule(payload);
}

export async function renameProjectCapsule(
  capsule: ProjectCapsuleDto,
  displayName: string,
): Promise<ProjectCapsuleDto> {
  const trimmed = displayName.trim();
  if (!trimmed) {
    throw new Error('Project display name cannot be empty.');
  }

  const base = toUpsertPayload(capsule);
  return upsertProjectCapsule({
    ...base,
    project_id: capsule.project_id,
    slug: capsule.slug,
    display_name: trimmed,
  });
}

export async function setProjectPriorityTier(
  capsule: ProjectCapsuleDto,
  tier: ProjectPriorityTier,
): Promise<ProjectCapsuleDto> {
  return upsertProjectCapsule({
    ...toUpsertPayload(capsule),
    priority_tier: tier,
  });
}

export async function setProjectArchived(
  capsule: ProjectCapsuleDto,
  archived: boolean,
): Promise<ProjectCapsuleDto> {
  return upsertProjectCapsule({
    ...toUpsertPayload(capsule),
    archived,
  });
}

export async function addOrUpdateRepoBinding(
  capsule: ProjectCapsuleDto,
  binding: ProjectRepoBindingDto,
): Promise<ProjectCapsuleDto> {
  const normalized = normalizeBinding(binding);
  const existingIdx = capsule.repo_bindings.findIndex(
    (entry) => entry.repository_id === normalized.repository_id,
  );
  const nextBindings =
    existingIdx === -1
      ? [...capsule.repo_bindings, normalized]
      : capsule.repo_bindings.map((entry, idx) =>
          idx === existingIdx ? normalized : entry,
        );

  return upsertProjectCapsule({
    ...toUpsertPayload(capsule),
    repo_bindings: nextBindings,
  });
}

export async function removeRepoBinding(
  capsule: ProjectCapsuleDto,
  repositoryId: string,
): Promise<ProjectCapsuleDto> {
  const targetId = repositoryId.trim();
  const nextBindings = capsule.repo_bindings.filter(
    (entry) => entry.repository_id !== targetId,
  );

  if (nextBindings.length === capsule.repo_bindings.length) {
    throw new Error(`Repository "${targetId}" is not bound to this project.`);
  }
  if (nextBindings.length < 1) {
    throw new Error('Cannot remove the last repository binding from a project capsule.');
  }

  return upsertProjectCapsule({
    ...toUpsertPayload(capsule),
    repo_bindings: nextBindings,
  });
}

export async function updateProjectContextFields(
  capsule: ProjectCapsuleDto,
  patch: ProjectContextFieldsPatch,
): Promise<ProjectCapsuleDto> {
  const base = toUpsertPayload(capsule);
  return upsertProjectCapsule({
    ...base,
    scoped_instructions:
      patch.scoped_instructions !== undefined
        ? patch.scoped_instructions
        : base.scoped_instructions,
    pinned_kb_shards:
      patch.pinned_kb_shards !== undefined
        ? normalizeShards(patch.pinned_kb_shards)
        : base.pinned_kb_shards,
  });
}
