/**
 * Typed RPC layer for One-Tab-Per-Project multi-repo capsules, Jujutsu (`jj`)
 * workspace matrices, and pity-timer scheduler telemetry.
 *
 * Strictly routes all backend calls through `voxTransport.invokeMcpTool` via
 * `callHonestMcpTool` (zero raw `invoke`/`listen`). Browser preview mode returns
 * deterministic read-only fixtures tagged with `preview_reason` and rejects
 * mutations honestly instead of claiming fake live writes.
 */

import { backendAvailable } from '../lib/backendGuard';
import { BROWSER_PREVIEW_REASON, callHonestMcpTool } from './t3Wave3Shared';

export type ProjectPriorityTier =
  | 'foreground_interactive'
  | 'active_background'
  | 'scheduled_batch';

export type DispatchTargetKind = 'local_gpu' | 'lan_mesh_peer' | 'cloud_burst';

export type WorkspaceFreshnessKind = 'fresh' | 'stale' | 'conflict' | 'updated';

export interface ProjectRepoBindingDto {
  readonly repository_id: string;
  readonly root_path: string;
  readonly access_mode: 'read_only' | 'workspace_isolated';
  readonly integration_bookmark: string;
  readonly verification_cmd?: string | null;
}

export interface ProjectCapsuleDto {
  readonly project_id: string;
  readonly slug: string;
  readonly display_name: string;
  readonly priority_tier: ProjectPriorityTier;
  readonly repo_bindings: readonly ProjectRepoBindingDto[];
  readonly scoped_instructions: string;
  readonly pinned_kb_shards: readonly string[];
  readonly protected_bookmarks: readonly string[];
  readonly created_at_ms: number;
  readonly archived?: boolean;
  readonly preview_reason?: string;
}

export interface JjDagNodeDto {
  readonly change_id: string;
  readonly commit_id: string;
  readonly description: string;
  readonly bookmarks: readonly string[];
  readonly protected_bookmark: boolean;
  readonly conflict_count: number;
  readonly conflict_sides: readonly string[];
  readonly parent_change_ids: readonly string[];
  readonly is_working_copy: boolean;
}

export interface JjWorkspaceSlotDto {
  readonly project_id: string;
  readonly repository_id: string;
  readonly workspace_name: string;
  readonly agent_slot: string;
  readonly change_id: string;
  readonly commit_id: string;
  readonly op_id: string;
  readonly freshness: WorkspaceFreshnessKind;
  readonly conflict_count: number;
  readonly preview_port?: number | null;
  readonly target_slot?: string | null;
  readonly dag_nodes: readonly JjDagNodeDto[];
  readonly preview_reason?: string;
}

export interface PityScoreBreakdownDto {
  readonly task_id: string;
  readonly project_id: string;
  readonly tier: ProjectPriorityTier;
  readonly base_weight: number;
  readonly wait_ms: number;
  readonly grace_remaining_ms: number;
  readonly pity_bonus: number;
  readonly ceiling_remaining_ms: number;
  readonly ceiling_override: boolean;
  readonly affinity_bonus: number;
  readonly swap_penalty: number;
  readonly total_score: number;
  readonly queue_position: number;
  readonly dispatch_target: DispatchTargetKind;
  readonly model_resident?: string | null;
}

export interface PityQueueEntryDto {
  readonly task_id: string;
  readonly agent_source: 'ui_tab' | 'cli' | 'mcp' | 'cron' | 'sub_agent';
  readonly breakdown: PityScoreBreakdownDto;
}

export interface PitySchedulerStatusDto {
  readonly entries: readonly PityQueueEntryDto[];
  readonly active_local_model?: string | null;
  readonly foreground_share_pct: number;
  readonly preview_reason?: string;
}

const PREVIEW_CAPSULES: readonly ProjectCapsuleDto[] = [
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
        verification_cmd: 'cargo test -p vox-api',
      },
      {
        repository_id: 'vox-web',
        root_path: '/workspace/vox-web',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/alpha/integration',
        verification_cmd: 'pnpm test',
      },
    ],
    scoped_instructions:
      'Keep API contract changes paired with frontend consumer updates inside one atomic jj stack.',
    pinned_kb_shards: ['kb:alpha/api-contract', 'kb:shared/bookmark-firewall'],
    protected_bookmarks: ['main', 'proj/alpha/integration'],
    created_at_ms: 1_766_600_000_000,
    preview_reason: BROWSER_PREVIEW_REASON,
  },
  {
    project_id: 'proj-beta',
    slug: 'beta',
    display_name: 'Beta Shared Lib',
    priority_tier: 'active_background',
    repo_bindings: [
      {
        repository_id: 'vox-api',
        root_path: '/workspace/vox-api',
        access_mode: 'workspace_isolated',
        integration_bookmark: 'proj/beta/integration',
        verification_cmd: 'cargo test -p vox-api',
      },
    ],
    scoped_instructions:
      'Isolate background refactors in anonymous jj revisions; never advance main without passing checks.',
    pinned_kb_shards: ['kb:beta/refactor-rules'],
    protected_bookmarks: ['main', 'proj/beta/integration'],
    created_at_ms: 1_766_600_120_000,
    preview_reason: BROWSER_PREVIEW_REASON,
  },
];

const PREVIEW_WORKSPACES: readonly JjWorkspaceSlotDto[] = [
  {
    project_id: 'proj-alpha',
    repository_id: 'vox-api',
    workspace_name: 'ws-alpha-vox-api-s1',
    agent_slot: 's1',
    change_id: 'kqxmtpvz',
    commit_id: 'a91f4c02',
    op_id: '0f93b21e',
    freshness: 'conflict',
    conflict_count: 1,
    preview_port: 41000,
    target_slot: 'ws-slot-0',
    dag_nodes: [
      {
        change_id: 'kqxmtpvz',
        commit_id: 'a91f4c02',
        description: 'Expose pity score telemetry endpoint',
        bookmarks: [],
        protected_bookmark: false,
        conflict_count: 1,
        conflict_sides: ['tab-alpha: return breakdown', 'tab-beta: return raw score'],
        parent_change_ids: ['mnpzqrst'],
        is_working_copy: true,
      },
      {
        change_id: 'mnpzqrst',
        commit_id: '7c22d910',
        description: 'Base API schema',
        bookmarks: ['main', 'proj/alpha/integration'],
        protected_bookmark: true,
        conflict_count: 0,
        conflict_sides: [],
        parent_change_ids: [],
        is_working_copy: false,
      },
    ],
    preview_reason: BROWSER_PREVIEW_REASON,
  },
  {
    project_id: 'proj-alpha',
    repository_id: 'vox-web',
    workspace_name: 'ws-alpha-vox-web-s1',
    agent_slot: 's1',
    change_id: 'rvlwkxyz',
    commit_id: '33be1944',
    op_id: '9e12a405',
    freshness: 'fresh',
    conflict_count: 0,
    preview_port: 41010,
    target_slot: 'ws-slot-1',
    dag_nodes: [
      {
        change_id: 'rvlwkxyz',
        commit_id: '33be1944',
        description: 'Render pity countdown strip',
        bookmarks: [],
        protected_bookmark: false,
        conflict_count: 0,
        conflict_sides: [],
        parent_change_ids: ['pqrstuvw'],
        is_working_copy: true,
      },
      {
        change_id: 'pqrstuvw',
        commit_id: '11aa0900',
        description: 'Command center layout baseline',
        bookmarks: ['main'],
        protected_bookmark: true,
        conflict_count: 0,
        conflict_sides: [],
        parent_change_ids: [],
        is_working_copy: false,
      },
    ],
    preview_reason: BROWSER_PREVIEW_REASON,
  },
  {
    project_id: 'proj-beta',
    repository_id: 'vox-api',
    workspace_name: 'ws-beta-vox-api-s2',
    agent_slot: 's2',
    change_id: 'yzwxuvts',
    commit_id: '55cc8201',
    op_id: '4d01e882',
    freshness: 'stale',
    conflict_count: 0,
    preview_port: 41020,
    target_slot: 'ws-slot-2',
    dag_nodes: [
      {
        change_id: 'yzwxuvts',
        commit_id: '55cc8201',
        description: 'Refactor error formatter',
        bookmarks: [],
        protected_bookmark: false,
        conflict_count: 0,
        conflict_sides: [],
        parent_change_ids: ['mnpzqrst'],
        is_working_copy: true,
      },
    ],
    preview_reason: BROWSER_PREVIEW_REASON,
  },
];

const PREVIEW_SCHEDULER: PitySchedulerStatusDto = {
  active_local_model: 'qwen3-coder-32b',
  foreground_share_pct: 64,
  entries: [
    {
      task_id: 'task-101',
      agent_source: 'ui_tab',
      breakdown: {
        task_id: 'task-101',
        project_id: 'proj-alpha',
        tier: 'foreground_interactive',
        base_weight: 100,
        wait_ms: 400,
        grace_remaining_ms: 1600,
        pity_bonus: 0,
        ceiling_remaining_ms: 14600,
        ceiling_override: false,
        affinity_bonus: 25,
        swap_penalty: 0,
        total_score: 125,
        queue_position: 1,
        dispatch_target: 'local_gpu',
        model_resident: 'qwen3-coder-32b',
      },
    },
    {
      task_id: 'task-102',
      agent_source: 'cli',
      breakdown: {
        task_id: 'task-102',
        project_id: 'proj-beta',
        tier: 'active_background',
        base_weight: 40,
        wait_ms: 11200,
        grace_remaining_ms: 0,
        pity_bonus: 42,
        ceiling_remaining_ms: 3800,
        ceiling_override: false,
        affinity_bonus: 0,
        swap_penalty: 10,
        total_score: 72,
        queue_position: 2,
        dispatch_target: 'lan_mesh_peer',
        model_resident: 'qwen3-14b',
      },
    },
  ],
  preview_reason: BROWSER_PREVIEW_REASON,
};

export async function listProjectCapsules(): Promise<ProjectCapsuleDto[]> {
  if (!backendAvailable()) {
    return [...PREVIEW_CAPSULES];
  }
  return callHonestMcpTool<
    ProjectCapsuleDto[] | { capsules?: ProjectCapsuleDto[] },
    ProjectCapsuleDto[]
  >('vox_project_capsule_list', {}, (data) => {
    if (Array.isArray(data)) return data;
    if (data && Array.isArray(data.capsules)) return data.capsules;
    return null;
  });
}

export async function upsertProjectCapsule(
  capsule: Omit<ProjectCapsuleDto, 'preview_reason'>,
): Promise<ProjectCapsuleDto> {
  if (!backendAvailable()) {
    throw new Error(
      `Cannot persist project capsule in browser preview (${BROWSER_PREVIEW_REASON}).`,
    );
  }
  return callHonestMcpTool<
    ProjectCapsuleDto & { path?: string },
    ProjectCapsuleDto
  >(
    'vox_project_capsule_upsert',
    { ...capsule },
    (data) => {
      if (data && typeof data.slug === 'string') {
        return { ...capsule, ...data };
      }
      return null;
    },
  );
}

export async function fetchJjWorkspaceStatus(
  projectId?: string,
): Promise<JjWorkspaceSlotDto[]> {
  if (!backendAvailable()) {
    return projectId
      ? PREVIEW_WORKSPACES.filter((w) => w.project_id === projectId)
      : [...PREVIEW_WORKSPACES];
  }
  return callHonestMcpTool<
    JjWorkspaceSlotDto[] | { workspaces?: JjWorkspaceSlotDto[] },
    JjWorkspaceSlotDto[]
  >(
    'vox_jj_workspace_status',
    projectId ? { project_id: projectId } : {},
    (data) => {
      if (Array.isArray(data)) return data;
      if (data && Array.isArray(data.workspaces)) return data.workspaces;
      return null;
    },
  );
}

export async function restoreJjCheckpoint(
  repositoryId: string,
  opId: string,
): Promise<{ repository_id: string; restored_op_id: string; change_id: string }> {
  if (!backendAvailable()) {
    throw new Error(
      `Cannot restore jj checkpoint in browser preview (${BROWSER_PREVIEW_REASON}).`,
    );
  }
  return callHonestMcpTool<
    {
      repository_id?: string;
      restored_op_id?: string;
      op_id?: string;
      restored?: boolean;
      change_id?: string;
      revision?: { change_id?: { 0?: string } | string };
    },
    { repository_id: string; restored_op_id: string; change_id: string }
  >(
    'vox_jj_op_restore',
    { repository_id: repositoryId, op_id: opId },
    (data) => {
      if (!data) return null;
      const restoredOp = data.restored_op_id ?? data.op_id;
      if (!restoredOp) return null;
      const revChange =
        typeof data.revision?.change_id === 'string'
          ? data.revision.change_id
          : data.change_id ?? '';
      return {
        repository_id: data.repository_id ?? repositoryId,
        restored_op_id: restoredOp,
        change_id: revChange,
      };
    },
  );
}

type RawPityItem =
  | PityQueueEntryDto
  | PityScoreBreakdownDto;

function isPityQueueEntry(item: RawPityItem): item is PityQueueEntryDto {
  return typeof item === 'object' && item !== null && 'breakdown' in item;
}

export async function fetchPitySchedulerStatus(): Promise<PitySchedulerStatusDto> {
  if (!backendAvailable()) {
    return { ...PREVIEW_SCHEDULER, entries: [...PREVIEW_SCHEDULER.entries] };
  }
  return callHonestMcpTool<
    Partial<PitySchedulerStatusDto> & { items?: RawPityItem[] },
    PitySchedulerStatusDto
  >(
    'vox_scheduler_queue_status',
    {},
    (data) => {
      if (!data) return null;
      if (Array.isArray(data.entries)) {
        return {
          active_local_model: data.active_local_model ?? null,
          foreground_share_pct: data.foreground_share_pct ?? 0,
          entries: data.entries,
        };
      }
      if (Array.isArray(data.items)) {
        return {
          active_local_model: data.active_local_model ?? null,
          foreground_share_pct: data.foreground_share_pct ?? 0,
          entries: data.items.map((item) =>
            isPityQueueEntry(item)
              ? item
              : {
                  task_id: item.task_id,
                  agent_source: 'mcp',
                  breakdown: item,
                },
          ),
        };
      }
      return null;
    },
  );
}
